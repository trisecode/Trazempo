use std::{
    cell::Cell,
    ffi::c_void,
    sync::atomic::{AtomicU8, Ordering::Relaxed},
};

use objc2::{
    AnyThread, DefinedClass, class, define_class, msg_send,
    rc::{Allocated, Retained, autoreleasepool},
    runtime::{AnyClass, AnyObject, NSObject},
};
use trazempo_pose::audio_mix::SAMPLE_RATE;

use super::{AudioError, Clock, Output};

#[link(name = "AVFAudio", kind = "framework")]
unsafe extern "C" {
    // Reference the class symbol directly so the framework cannot be dead stripped.
    #[link_name = "OBJC_CLASS_$_AVAudioPlayer"]
    static PLAYER_CLASS: AnyClass;
}

const WAITING: u8 = 0;
const FINISHED: u8 = 1;
const FAILED: u8 = 2;

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "TrazempoAudioTransportDelegate"]
    #[ivars = AtomicU8]
    struct Delegate;

    impl Delegate {
        #[unsafe(method(audioPlayerDidFinishPlaying:successfully:))]
        fn did_finish(&self, _player: &AnyObject, success: bool) {
            self.ivars().fetch_max(if success { FINISHED } else { FAILED }, Relaxed);
        }

        #[unsafe(method(audioPlayerDecodeErrorDidOccur:error:))]
        fn decode_error(&self, _player: &AnyObject, _error: Option<&AnyObject>) {
            self.ivars().store(FAILED, Relaxed);
        }
    }
);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Timing {
    Immediate,
    Contact,
    Sequence,
}

impl Timing {
    fn uses_lead(self, frame: u64) -> bool {
        self == Self::Contact && frame == 0
    }
}

pub(super) struct Player {
    active: Option<Session>,
    timing: Timing,
    data: Retained<AnyObject>,
}

impl Player {
    pub(super) fn new(wav: &[u8]) -> Result<Box<dyn Output>, AudioError> {
        Self::create(wav, Timing::Immediate)
    }

    pub(super) fn for_contact_preview(wav: &[u8]) -> Result<Box<dyn Output>, AudioError> {
        Self::create(wav, Timing::Contact)
    }

    pub(super) fn for_sequence(wav: &[u8]) -> Result<Box<dyn Output>, AudioError> {
        Self::create(wav, Timing::Sequence)
    }

    fn create(wav: &[u8], timing: Timing) -> Result<Box<dyn Output>, AudioError> {
        // NSData copies the slice before returning; no Rust buffer is borrowed by AVFAudio.
        let data: Option<Retained<AnyObject>> = autoreleasepool(|_| unsafe {
            let allocated: Allocated<AnyObject> = msg_send![class!(NSData), alloc];
            msg_send![allocated, initWithBytes: wav.as_ptr().cast::<c_void>(), length: wav.len()]
        });
        let data = data.ok_or(AudioError::Allocation)?;
        Ok(Box::new(Self { data, active: None, timing }))
    }
}

struct Session {
    player: Retained<AnyObject>,
    scheduled: Cell<Option<f64>>,
    // The player has only a weak delegate reference. Each start gets a fresh
    // delegate so a delayed old completion cannot affect a new play/seek.
    delegate: Retained<Delegate>,
}

impl Session {
    fn terminal(&self) -> Clock {
        match self.delegate.ivars().load(Relaxed) {
            FINISHED => Clock::Finished,
            FAILED => Clock::Failed,
            _ => Clock::Waiting,
        }
    }

    fn is_playing(&self) -> bool {
        unsafe { msg_send![&self.player, isPlaying] }
    }

    fn time(&self) -> Clock {
        Clock::Time(unsafe { msg_send![&self.player, currentTime] })
    }

    fn device_time(&self) -> f64 {
        unsafe { msg_send![&self.player, deviceCurrentTime] }
    }

    fn awaiting_lead(&self) -> bool {
        if let Some(deadline) = self.scheduled.get() {
            if self.device_time() >= deadline {
                self.scheduled.set(None);
            } else {
                return true;
            }
        }
        false
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Synchronously stop and release the old playback queue before returning.
        unsafe {
            let _: () = msg_send![&self.player, setDelegate: None::<&AnyObject>];
            let _: () = msg_send![&self.player, stop];
        }
    }
}

// AVAudioPlayer device seconds, not the editor clock. Never adjust the
// sample cursor: the actual output, including its EOF, remains authoritative.
fn start_deadline(timing: Timing, frame: u64, device: f64) -> Option<f64> {
    // playAtTime itself blocked for 708 ms on a cold device, after prepareToPlay.
    // Leave time for device startup and for AppKit to present the play transition.
    (timing.uses_lead(frame) && device.is_finite()).then_some(device + 1.5)
}

impl Output for Player {
    fn start(&mut self, frame: u64) -> Result<(), AudioError> {
        assert!(self.active.is_none());
        let session = autoreleasepool(|_| unsafe {
            // These messages match AVAudioPlayer.h. All objects and init returns
            // follow ObjC retain conventions through objc2.
            let allocated: Allocated<AnyObject> = msg_send![&PLAYER_CLASS, alloc];
            let mut error = std::ptr::null_mut::<AnyObject>();
            let player: Option<Retained<AnyObject>> = msg_send![allocated,
                initWithData: &*self.data, error: &mut error as *mut *mut AnyObject];
            let player = player.ok_or(AudioError::Initialize)?;
            let delegate: Retained<Delegate> = msg_send![
                super(Delegate::alloc().set_ivars(AtomicU8::new(WAITING))),
                init
            ];
            let session = Session { player, delegate, scheduled: Cell::new(None) };
            let _: () = msg_send![&session.player, setDelegate: &*session.delegate];
            let _: () = msg_send![&session.player, setNumberOfLoops: 0isize];
            let _: () =
                msg_send![&session.player, setCurrentTime: frame as f64 / f64::from(SAMPLE_RATE)];
            let started: bool = if self.timing.uses_lead(frame) {
                let ready: bool = msg_send![&session.player, prepareToPlay];
                if !ready { return Err(AudioError::Play); }
                let deadline = start_deadline(self.timing, frame, session.device_time())
                    .ok_or(AudioError::Play)?;
                session.scheduled.set(Some(deadline));
                msg_send![&session.player, playAtTime: deadline]
            } else {
                if self.timing == Timing::Sequence {
                    let ready: bool = msg_send![&session.player, prepareToPlay];
                    if !ready { return Err(AudioError::Play); }
                }
                msg_send![&session.player, play]
            };
            if started {
                Ok(session)
            } else {
                Err(AudioError::Play)
            }
        })?;
        self.active = Some(session);
        Ok(())
    }

    fn clock(&self) -> Clock {
        let session = self.active.as_ref().expect("playing session");
        match session.terminal() {
            // A scheduled player can claim to be playing before its deadline.
            // Hold the actual seek sample until the audio device starts.
            Clock::Waiting if self.timing == Timing::Sequence && session.awaiting_lead() => {
                Clock::Waiting
            }
            Clock::Waiting if session.is_playing() => session.time(),
            terminal => terminal,
        }
    }

    fn try_pause(&mut self) -> Option<Clock> {
        let session = self.active.as_ref().expect("playing session");
        // A scheduled player can still report isPlaying=false. Cancel it
        // immediately instead of leaving a pending pause that could sound.
        if let Some(deadline) = session.scheduled.get() {
            if session.device_time() < deadline {
                let state = session.terminal();
                self.active = None;
                return Some(state);
            }
        }
        let was_playing = session.is_playing();
        if was_playing {
            let _: () = unsafe { msg_send![&session.player, pause] };
        }
        let clock = match session.terminal() {
            Clock::Waiting if was_playing => session.time(),
            // isPlaying can turn false before the delegate reports why.
            Clock::Waiting => return None,
            terminal => terminal,
        };
        self.active = None;
        Some(clock)
    }

    fn halt(&mut self) -> Clock {
        let clock = self.try_pause().unwrap_or_default();
        self.active = None;
        clock
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserve_immediate_graph_and_zero_only_contact_start() {
        assert_eq!(start_deadline(Timing::Immediate, 0, 10.), None);
        assert_eq!(start_deadline(Timing::Contact, 1, 10.), None);
        assert_eq!(start_deadline(Timing::Contact, 0, 10.), Some(11.5));
        assert_eq!(start_deadline(Timing::Contact, 0, f64::NAN), None);
    }

    #[test]
    fn sequence_starts_without_fixed_deadline_at_zero_and_after_seek() {
        assert_eq!(start_deadline(Timing::Sequence, 0, 10.), None);
        assert_eq!(start_deadline(Timing::Sequence, 48_000, 10.), None);
        assert_eq!(start_deadline(Timing::Sequence, 48_000, f64::NAN), None);
    }
}
