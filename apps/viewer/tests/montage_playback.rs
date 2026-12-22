#[path = "../src/bin/trazempo-editor/montage/play.rs"]
mod play;
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/montage/preview.rs"]
mod preview;
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{
    cell::{Cell, RefCell},
    fs,
    io::{ErrorKind, Write},
    path::PathBuf,
    process::{Command, Stdio},
    rc::Rc,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};
use trazempo_pose::{audio_mix::SAMPLE_RATE, sequence::Sequence};
use trazempo_viewer::audio_transport::{AudioError, Clock, Output};

use play::Playback;

struct Fixture(PathBuf);
impl Fixture {
    fn new(fps: u32) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let project = loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("montage-playback-{}-{id}", std::process::id()));
            match fs::create_dir(&dir) {
                Ok(()) => break Self(dir),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("could not create playback fixture: {e}"),
            }
        };
        for (shot, x, color) in [("a", 0, "255,0,0,255"), ("b", 1, "0,255,0,255"), ("c", 2, "0,0,255,255")] {
            let dir = project.0.join(shot);
            fs::create_dir(&dir).unwrap();
            fs::write(dir.join("graph.json"), format!(r#"{{"version":3,"canvas":{{"width":4,"height":4}},"duration":1,"fps":{fps},
                "nodes":[{{"id":"box","parent":null,"order":0,"motion":{{"x":[[0,{x},"hold"]]}},
                "shape":{{"geometry":{{"kind":"rect","origin":[0,0],"size":[1,1]}},"fill":[{color}]}}}}]}}"#)).unwrap();
        }
        fs::write(project.0.join("a/graph-edits.json"), r#"{"version":3,"nodes":[{"id":"box","deltas":{"y":[[0,1,"hold"]]}}]}"#).unwrap();
        fs::write(project.0.join("sequence.json"), format!(r#"{{"version":1,"canvas":{{"width":4,"height":4}},"fps":{fps},"shots":[
            {{"id":"first","project":"a","in_frame":1,"out_frame":3}},
            {{"id":"second","project":"b","in_frame":3,"out_frame":8}},
            {{"id":"third","project":"c","in_frame":2,"out_frame":6,"transition":{{"kind":"dissolve","frames":3}}}}]}}"#)).unwrap();
        project
    }

    fn write_cut_audio(&self) {
        let frames = [[111i16, -11], [222, -22]];
        let mut wav = b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\x08\0\0\0".to_vec();
        wav.extend(frames.into_iter().flatten().flat_map(i16::to_le_bytes));
        let mut hash = Command::new("/usr/bin/shasum")
            .args(["-a", "256"])
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        hash.stdin.take().unwrap().write_all(&wav).unwrap();
        let output = hash.wait_with_output().unwrap();
        assert!(output.status.success());
        let digest = std::str::from_utf8(&output.stdout[..64]).unwrap();
        let media = self.0.join("audio-assets");
        fs::create_dir(&media).unwrap();
        fs::write(media.join(format!("{digest}.wav")), wav).unwrap();
        fs::write(self.0.join("audio.json"), format!(r#"{{"version":1,"sample_rate":48000,
            "assets":[{{"id":"pcm","prepared_sha256":"{digest}","sample_frames":2}}],
            "tracks":[{{"id":"bed","kind":"music","gain":1,"mute":false,"solo":false}}],
            "clips":[{{"id":"cut","track_id":"bed","asset_id":"pcm","start":3999,"source_start":0,"source_end":2}}]}}"#)).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[derive(Debug, PartialEq)]
enum Call { Start(u64), Halt }

#[derive(Default)]
struct Device {
    clock: Clock,
    active: bool,
    calls: Vec<Call>,
}

struct Fake(Rc<RefCell<Device>>);
impl Output for Fake {
    fn start(&mut self, frame: u64) -> Result<(), AudioError> {
        let mut device = self.0.borrow_mut();
        assert!(!device.active);
        device.clock = Clock::Waiting;
        device.active = true;
        device.calls.push(Call::Start(frame));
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
        device.active = false;
        device.calls.push(Call::Halt);
        device.clock
    }
}

fn with_device(project: &Fixture, sequence: &Sequence, global: u64) -> (Playback, Rc<RefCell<Device>>) {
    let device = Rc::new(RefCell::new(Device::default()));
    let mix = sequence.audio_mix(&project.0).unwrap();
    let playback = Playback::start_with_output(&project.0, sequence, global, Instant::now, |wav| {
        let frames = mix.duration_frames() as usize;
        let mut expected = vec![[0i16; 2]; frames];
        mix.render_block(0, &mut expected).unwrap();
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[24..28], &SAMPLE_RATE.to_le_bytes());
        assert_eq!(wav[44..], expected.into_iter().flatten().flat_map(i16::to_le_bytes).collect::<Vec<_>>());
        Ok(Box::new(Fake(Rc::clone(&device))))
    }).unwrap();
    (playback, device)
}

fn sample(device: &RefCell<Device>, sample: u64) {
    device.borrow_mut().clock = Clock::Time(sample as f64 / f64::from(SAMPLE_RATE));
}

fn next(play: &mut Playback) -> (u64, Vec<u8>) {
    // The device is fixed at one sample; wall time is only a deadlock watchdog.
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(frame) = play.poll().unwrap() { return frame; }
        assert!(Instant::now() < deadline, "no frame at sample {}", play.cursor());
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn matches_synchronous_preview_across_cut_blend_and_eof() {
    let project = Fixture::new(24);
    project.write_cut_audio();
    let sequence = Sequence::open(&project.0).unwrap();
    let mut cut = [[0; 2]; 2];
    sequence.audio_mix(&project.0).unwrap().render_block(3999, &mut cut).unwrap();
    assert_eq!(cut, [[111, -11], [222, -22]]);
    let (mut play, device) = with_device(&project, &sequence, 0);
    assert_eq!(device.borrow().calls, [Call::Start(0)]);
    assert_eq!(play.cursor(), 0);
    assert_eq!(play.poll().unwrap(), None);
    assert!(!play.finished());
    let count = sequence.clock().frame_count();
    assert_eq!(count, 8);
    for global in 1..count - 1 {
        sample(&device, global * 2000 - 1);
        assert_eq!(play.poll().unwrap(), None);
        assert_eq!(play.cursor(), global * 2000 - 1);
        sample(&device, global * 2000);
        assert_eq!(next(&mut play), (global, preview::render(&sequence, global).unwrap()));
        assert_eq!(play.cursor(), global * 2000);
        assert_eq!(play.poll().unwrap(), None);
        assert!(!play.finished());
    }
    // Even if the device reports completion without another Time observation,
    // deliver the last real picture, not a hold outside the sequence.
    device.borrow_mut().clock = Clock::Finished;
    assert_eq!(next(&mut play), (7, preview::render(&sequence, 7).unwrap()));
    assert_eq!(play.cursor(), 16_000);
    assert!(play.finished());
    assert_eq!(play.poll().unwrap(), None);
    drop(play);
    assert_eq!(device.borrow().calls, [Call::Start(0), Call::Halt]);
    assert!(!device.borrow().active);
}

#[test]
fn silent_mix_advances_without_opening_audio_output() {
    let project = Fixture::new(24);
    let sequence = Sequence::open(&project.0).unwrap();
    let epoch = Instant::now();
    let now = Rc::new(Cell::new(epoch));
    let start = |global| {
        let now = Rc::clone(&now);
        Playback::start_with_output(&project.0, &sequence, global, move || now.get(), |_| {
            panic!("silent sequence opened an audio output")
        }).unwrap()
    };
    let set_sample = |base, samples: u64| {
        now.set(base + Duration::from_nanos(
            (samples * 1_000_000_000).div_ceil(u64::from(SAMPLE_RATE)),
        ));
    };

    let mut play = start(1);
    assert_eq!(play.poll().unwrap(), None);
    assert_eq!(play.cursor(), 2000);
    assert!(!play.finished());
    set_sample(epoch, 1999);
    assert_eq!(play.poll().unwrap(), None);
    assert_eq!(play.cursor(), 3999);
    set_sample(epoch, 2000);
    assert_eq!(next(&mut play), (2, preview::render(&sequence, 2).unwrap()));
    assert_eq!(play.cursor(), 4000);

    // The GUI pauses by discarding the session. A fresh Play starts at
    // the held picture; neither an old epoch nor time spent paused counts.
    drop(play);
    let mut play = start(2);
    assert_eq!(play.poll().unwrap(), None);
    assert_eq!(play.cursor(), 4000);
    drop(play); // Cancel again before the first new picture.
    let restarted = epoch + Duration::from_secs(7);
    now.set(restarted);
    let mut play = start(2);
    assert_eq!(play.poll().unwrap(), None);
    assert_eq!(play.cursor(), 4000);
    for frame in 3..=7 {
        set_sample(restarted, (frame - 2) * 2000);
        assert_eq!(next(&mut play), (frame, preview::render(&sequence, frame).unwrap()));
        assert_eq!(play.cursor(), frame * 2000);
        assert!(!play.finished());
    }
    set_sample(restarted, 12_000);
    assert_eq!(play.poll().unwrap(), None);
    assert_eq!(play.cursor(), 16_000);
    assert!(play.finished());
    let mut replay = start(0);
    assert_eq!(replay.poll().unwrap(), None);
    assert_eq!(replay.cursor(), 0);
    assert!(!replay.finished());
}

#[test]
fn silent_lag_advances_only_within_the_due_source_span_and_closes_at_eof() {
    let project = Fixture::new(24);
    let sequence = Sequence::open(&project.0).unwrap();
    let epoch = Instant::now();
    let clock = Rc::new(Cell::new(epoch));
    let tick = Rc::clone(&clock);
    let mut play = Playback::start_with_output(&project.0, &sequence, 0, move || tick.get(), |_| {
        panic!("silent sequence opened an audio output")
    }).unwrap();
    let ready = play.control_pictures(2);
    let picture = |frame| (frame, preview::render(&sequence, frame).unwrap());
    let complete = |frame| ready.send((frame, Ok(picture(frame).1))).unwrap();
    let advance = |frame: u64| {
        clock.set(epoch + Duration::from_nanos((frame * 1_000_000_000).div_ceil(24)));
    };

    complete(1);
    advance(3); // The cut at 2 has passed; 1 belongs to the outgoing shot.
    assert_eq!(play.poll().unwrap(), None);
    complete(2);
    assert_eq!(play.poll().unwrap(), Some(picture(2)));
    assert_eq!(play.cursor(), 6000); // Clock is at 3; picture and index are both 2.
    assert_eq!(play.poll().unwrap(), None);

    complete(3);
    advance(4); // Don't advance using a single-source frame during the blend.
    assert_eq!(play.poll().unwrap(), None);
    complete(4);
    complete(5);
    advance(6);
    assert_eq!(play.poll().unwrap(), Some(picture(5)));

    complete(6);
    advance(8); // EOF is exclusive. Never substitute the last blend for 7.
    assert_eq!(play.poll().unwrap(), None);
    assert!(!play.finished());
    complete(7);
    assert_eq!(play.poll().unwrap(), Some(picture(7)));
    assert_eq!(play.cursor(), 16_000);
    assert!(play.finished());
    assert_eq!(play.poll().unwrap(), None);
    assert!(ready.send((8, Ok(Vec::new()))).is_err());
}

#[test]
fn fractional_start_and_drop_preserve_the_device_sample_grid() {
    let project = Fixture::new(29);
    project.write_cut_audio();
    let sequence = Sequence::open(&project.0).unwrap();
    let (mut play, device) = with_device(&project, &sequence, 1);
    // Round-to-nearest matches the mix, including boundaries below g/fps.
    assert_eq!(device.borrow().calls, [Call::Start(1655)]);
    assert_eq!(play.cursor(), 1655);
    assert_eq!(play.poll().unwrap(), None);
    sample(&device, 3310 - 1);
    assert_eq!(play.poll().unwrap(), None);
    sample(&device, 3310);
    assert_eq!(next(&mut play), (2, preview::render(&sequence, 2).unwrap()));
    assert_eq!(play.cursor(), 3310);
    // A UI stall can move the device arbitrarily far ahead. Never show stale
    // queued pictures; the exact new global frame takes precedence.
    sample(&device, 11586);
    assert_eq!(next(&mut play), (7, preview::render(&sequence, 7).unwrap()));
    assert_eq!(play.cursor(), 11586);
    assert!(!play.finished());
    drop(play);
    assert_eq!(device.borrow().calls, [Call::Start(1655), Call::Halt]);
    assert!(!device.borrow().active);

    // A new start may reuse the frozen picture, and dropping during device
    // lead must cancel playback without waiting for a terminal callback.
    let (mut play, waiting) = with_device(&project, &sequence, 7);
    assert_eq!(waiting.borrow().calls, [Call::Start(11586)]);
    assert_eq!(play.poll().unwrap(), None);
    assert!(!play.finished());
    drop(play);
    assert_eq!(waiting.borrow().calls, [Call::Start(11586), Call::Halt]);
    assert!(!waiting.borrow().active);
}

#[test]
fn missing_next_shot_and_device_failure_allow_clean_restart() {
    let project = Fixture::new(24);
    project.write_cut_audio();
    let sequence = Sequence::open(&project.0).unwrap();
    let manifest = fs::read(project.0.join("sequence.json")).unwrap();
    let graph = project.0.join("b/graph.json");
    let source = fs::read(&graph).unwrap();
    fs::remove_file(&graph).unwrap();
    let error = Playback::start_with_output(&project.0, &sequence, 1, Instant::now, |_| {
        Ok(Box::new(Fake(Rc::default())))
    }).err().expect("missing next graph must prevent the session from starting");
    assert!(error.to_string().contains("graph.json"), "{error}");
    assert!(error.to_string().contains("frame 2"), "{error}");
    assert!(!graph.exists());
    assert_eq!(fs::read(project.0.join("sequence.json")).unwrap(), manifest);
    fs::write(&graph, &source).unwrap();
    let (mut play, device) = with_device(&project, &sequence, 1);
    sample(&device, 3500);
    assert_eq!(play.poll().unwrap(), None);
    device.borrow_mut().clock = Clock::Failed;
    assert_eq!(play.poll().unwrap_err().to_string(), "sequence audio playback failed");
    assert_eq!(play.cursor(), 3500);
    assert!(!play.finished());
    assert_eq!(device.borrow().calls, [Call::Start(2000), Call::Halt]);
    assert!(!device.borrow().active);
    drop(play);
    let (mut replay, device) = with_device(&project, &sequence, 1);
    sample(&device, 4000);
    assert_eq!(next(&mut replay), (2, preview::render(&sequence, 2).unwrap()));
    assert_eq!(fs::read(&graph).unwrap(), source);
    assert_eq!(fs::read(project.0.join("sequence.json")).unwrap(), manifest);
}

#[test]
fn late_missing_shot_prevents_start_even_beyond_the_queue() {
    let project = Fixture::new(24);
    project.write_cut_audio();
    let manifest = project.0.join("sequence.json");
    let mut text = fs::read_to_string(&manifest).unwrap();
    text = text.replace("\"out_frame\":3}", "\"out_frame\":9}");
    fs::write(&manifest, &text).unwrap();
    let sequence = Sequence::open(&project.0).unwrap();
    assert_eq!(sequence.clock().shot_start(1), Some(8));
    fs::remove_file(project.0.join("b/graph.json")).unwrap();
    let err = Playback::start_with_output(&project.0, &sequence, 0, Instant::now, |_| {
        panic!("audio created despite missing shot")
    }).err().expect("missing graph past lookahead");
    assert!(err.to_string().contains("frame 8"));
    assert_eq!(fs::read_to_string(manifest).unwrap(), text);
}
