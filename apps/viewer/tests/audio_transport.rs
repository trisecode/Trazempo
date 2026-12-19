use std::{cell::RefCell, rc::Rc};
use trazempo_pose::audio_mix::{Clip, Mixer, Track};
use trazempo_viewer::audio_transport::{AudioError, AudioTransport, Clock, Output, State};

#[derive(Default)]
struct Device {
    clock: Clock,
    active: bool,
    fail_start: bool,
    calls: Vec<Call>,
}

#[derive(Debug, PartialEq)]
enum Call {
    Start(u64),
    Halt,
}

struct Fake(Rc<RefCell<Device>>);

impl Output for Fake {
    fn start(&mut self, frame: u64) -> Result<(), AudioError> {
        let mut device = self.0.borrow_mut();
        assert!(!device.active, "overlapping device sessions");
        device.calls.push(Call::Start(frame));
        if device.fail_start {
            return Err(AudioError::Play);
        }
        device.clock = Clock::Waiting;
        device.active = true;
        Ok(())
    }

    fn clock(&self) -> Clock {
        let device = self.0.borrow();
        assert!(device.active);
        device.clock
    }

    fn halt(&mut self) -> Clock {
        let mut device = self.0.borrow_mut();
        assert!(device.active);
        device.calls.push(Call::Halt);
        device.active = false;
        device.clock
    }
}

fn transport() -> (AudioTransport, Rc<RefCell<Device>>) {
    let mixer = Mixer::new(vec![]).unwrap();
    let device = Rc::new(RefCell::new(Device::default()));
    let transport =
        AudioTransport::with_output(&mixer, 48_000, |_| Ok(Box::new(Fake(Rc::clone(&device)))))
            .unwrap();
    (transport, device)
}

fn position(transport: &mut AudioTransport, state: State, frame: u64) {
    let actual = transport.position();
    assert_eq!((actual.state, actual.frame), (state, frame));
}

#[test]
fn pause_uses_device_cursor_and_resume_does_not_start_twice() {
    let (mut transport, device) = transport();
    position(&mut transport, State::Paused, 0);
    assert!(device.borrow().calls.is_empty());
    transport.resume().unwrap();
    transport.resume().unwrap();
    device.borrow_mut().clock = Clock::Time(0.25);
    position(&mut transport, State::Playing, 12_000);
    device.borrow_mut().clock = Clock::Time(0.5);
    transport.pause();
    transport.pause();
    position(&mut transport, State::Paused, 24_000);
    transport.resume().unwrap();
    position(&mut transport, State::Playing, 24_000);
    drop(transport);
    let device = device.borrow();
    assert!(!device.active);
    assert_eq!(
        device.calls,
        [Call::Start(0), Call::Halt, Call::Start(24_000), Call::Halt]
    );
}

#[test]
fn seek_replaces_the_playing_session_and_preserves_pause() {
    let (mut transport, device) = transport();
    transport.seek(8_000).unwrap();
    position(&mut transport, State::Paused, 8_000);
    assert!(device.borrow().calls.is_empty());
    transport.resume().unwrap();
    device.borrow_mut().clock = Clock::Time(0.75);
    transport.seek(2_000).unwrap();
    position(&mut transport, State::Playing, 2_000);
    transport.seek(36_000).unwrap();
    position(&mut transport, State::Playing, 36_000);
    transport.seek(u64::MAX).unwrap();
    position(&mut transport, State::Completed, 48_000);
    transport.resume().unwrap();
    transport.seek(1).unwrap();
    position(&mut transport, State::Paused, 1);
    assert_eq!(
        device.borrow().calls,
        [
            Call::Start(8_000),
            Call::Halt,
            Call::Start(2_000),
            Call::Halt,
            Call::Start(36_000),
            Call::Halt
        ]
    );
}

#[test]
fn completion_waits_for_the_device_and_restart_works_repeatedly() {
    let (mut transport, device) = transport();
    for _ in 0..2 {
        transport.restart().unwrap();
        device.borrow_mut().clock = Clock::Time(0.999_99);
        position(&mut transport, State::Playing, 47_999);
        device.borrow_mut().clock = Clock::Waiting;
        position(&mut transport, State::Playing, 47_999);
        device.borrow_mut().clock = Clock::Finished;
        position(&mut transport, State::Completed, 48_000);
        transport.pause();
        transport.resume().unwrap();
        position(&mut transport, State::Completed, 48_000);
    }
    transport.restart().unwrap();
    device.borrow_mut().clock = Clock::Time(0.75);
    transport.restart().unwrap();
    position(&mut transport, State::Playing, 0);
    drop(transport);
    assert_eq!(
        device.borrow().calls,
        [
            Call::Start(0),
            Call::Halt,
            Call::Start(0),
            Call::Halt,
            Call::Start(0),
            Call::Halt,
            Call::Start(0),
            Call::Halt
        ]
    );
}

#[test]
fn failed_output_is_not_reported_as_completion_and_can_be_retried() {
    let (mut transport, device) = transport();
    transport.resume().unwrap();
    device.borrow_mut().clock = Clock::Time(0.5);
    position(&mut transport, State::Playing, 24_000);
    device.borrow_mut().clock = Clock::Failed;
    position(&mut transport, State::Failed, 24_000);
    device.borrow_mut().fail_start = true;
    assert!(matches!(transport.resume(), Err(AudioError::Play)));
    position(&mut transport, State::Failed, 24_000);
    device.borrow_mut().fail_start = false;
    transport.resume().unwrap();
    position(&mut transport, State::Playing, 24_000);
    drop(transport);
    assert_eq!(
        device.borrow().calls,
        [
            Call::Start(0),
            Call::Halt,
            Call::Start(24_000),
            Call::Start(24_000),
            Call::Halt
        ]
    );
}

#[test]
fn pause_preserves_a_pending_terminal_callback_without_replaying() {
    for (prior, terminal, state, end) in [
        (None, Clock::Finished, State::Completed, 48_000),
        (Some(0.75), Clock::Finished, State::Completed, 48_000),
        (Some(0.25), Clock::Failed, State::Failed, 12_000),
    ] {
        let (mut transport, device) = transport();
        transport.resume().unwrap();
        let mut frame = 0;
        if let Some(seconds) = prior {
            frame = (48_000.0 * seconds) as u64;
            device.borrow_mut().clock = Clock::Time(seconds);
            position(&mut transport, State::Playing, frame);
        }
        device.borrow_mut().clock = Clock::Waiting;
        transport.pause();
        transport.resume().unwrap();
        position(&mut transport, State::Paused, frame);
        assert_eq!(device.borrow().calls, [Call::Start(0)]);

        device.borrow_mut().clock = terminal;
        transport.resume().unwrap();
        position(&mut transport, state, end);
        assert_eq!(device.borrow().calls, [Call::Start(0), Call::Halt]);
    }
}

#[test]
fn seek_or_restart_can_discard_an_unsettled_pause() {
    for restart in [false, true] {
        let (mut transport, device) = transport();
        transport.resume().unwrap();
        transport.pause(); // No callback (e.g. interruption), not EOF.
        position(&mut transport, State::Paused, 0);
        assert_eq!(device.borrow().calls, [Call::Start(0)]);
        if restart {
            transport.restart().unwrap();
            position(&mut transport, State::Playing, 0);
            assert_eq!(
                device.borrow().calls,
                [Call::Start(0), Call::Halt, Call::Start(0)]
            );
        } else {
            transport.seek(24_000).unwrap();
            position(&mut transport, State::Paused, 24_000);
            assert_eq!(device.borrow().calls, [Call::Start(0), Call::Halt]);
        }
    }
}

#[test]
fn canonical_wav_uses_mixer_frames_at_a_block_boundary_and_pads_or_crops() {
    let mixer = Mixer::new(vec![Track {
        clips: vec![Clip {
            samples: [[1, 2], [0x1234, -2], [3, 4]].into(),
            source: 0..3,
            start: 4095,
            fade_in: 0,
            fade_out: 0,
        }],
        ..Track::default()
    }])
    .unwrap();
    for frames in [4097, 4100] {
        AudioTransport::with_output(&mixer, frames, |wav| {
            let pcm_bytes = frames as u32 * 4;
            assert_eq!(&wav[..4], b"RIFF");
            assert_eq!(&wav[4..8], &(pcm_bytes + 36).to_le_bytes());
            assert_eq!(
                &wav[8..36],
                b"WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0"
            );
            assert_eq!(&wav[36..40], b"data");
            assert_eq!(&wav[40..44], &pcm_bytes.to_le_bytes());
            assert_eq!(wav.len(), 44 + pcm_bytes as usize);
            assert!(wav[44..44 + 4095 * 4].iter().all(|&byte| byte == 0));
            let mut expected = vec![1, 0, 2, 0, 0x34, 0x12, 0xfe, 0xff];
            if frames == 4100 {
                expected.extend([3, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            }
            assert_eq!(&wav[44 + 4095 * 4..], expected);
            Ok(Box::new(Fake(Rc::default())))
        })
        .unwrap();
    }
}

#[cfg(target_os = "macos")]
#[test]
fn macos_construction_and_paused_seek_do_not_start_output() {
    let mixer = Mixer::new(vec![]).unwrap();
    let mut transport = AudioTransport::new(&mixer, 48_000).unwrap();
    transport.seek(24_000).unwrap();
    position(&mut transport, State::Paused, 24_000);
}

#[test]
fn zero_length_and_riff_overflow_skip_output_creation() {
    let mixer = Mixer::new(vec![]).unwrap();
    let mut transport =
        AudioTransport::with_output(&mixer, 0, |_| panic!("no output for zero frames")).unwrap();
    transport.restart().unwrap();
    transport.seek(1).unwrap();
    transport.pause();
    position(&mut transport, State::Completed, 0);

    let first_too_large = u64::from((u32::MAX - 36) / 4) + 1;
    for frames in [first_too_large, u64::MAX] {
        assert!(matches!(
            AudioTransport::with_output(&mixer, frames, |_| panic!("no output for invalid size")),
            Err(AudioError::TooLong)
        ));
    }
}
