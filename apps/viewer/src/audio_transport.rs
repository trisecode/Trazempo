//! Standalone 48 kHz preview transport. Audible playback follows the macOS
//! audio player; a proven-silent sequence needs no audio device.

#[cfg(target_os = "macos")]
mod macos;

use std::{fmt, time::Instant};
use trazempo_pose::{
    audio_mix::{Frame, MixError, Mixer, SAMPLE_RATE},
    sequence::SequenceMix,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Paused,
    Playing,
    Completed,
    Failed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Position {
    pub state: State,
    /// Media sample frame. `Completed` uses the exclusive end of the timeline.
    pub frame: u64,
}

#[derive(Debug)]
pub enum AudioError {
    TooLong,
    Allocation,
    Mix(MixError),
    Initialize,
    Play,
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong => f.write_str("preview exceeds the RIFF/WAV size limit"),
            Self::Allocation => f.write_str("cannot allocate the preview WAV buffer"),
            Self::Mix(error) => write!(f, "cannot render preview audio: {error}"),
            Self::Initialize => f.write_str("cannot initialize the macOS audio player"),
            Self::Play => f.write_str("cannot start the macOS audio player"),
        }
    }
}

impl std::error::Error for AudioError {}

/// Observation from a single output session, independent of any wall clock.
#[derive(Clone, Copy, Debug, Default)]
pub enum Clock {
    /// Media offset in seconds reported by the output device.
    Time(f64),
    #[default]
    Waiting,
    Finished,
    Failed,
}

/// Single-session output seam. The transport never starts a second session
/// before halting the first. A failed start must leave no active session.
pub trait Output {
    fn start(&mut self, frame: u64) -> Result<(), AudioError>;
    fn clock(&self) -> Clock;
    /// Freeze and discard the session, or preserve it while awaiting terminal status.
    fn try_pause(&mut self) -> Option<Clock> {
        (!matches!(self.clock(), Clock::Waiting)).then(|| self.halt())
    }
    /// Freeze the cursor, report its last observation and discard the session.
    fn halt(&mut self) -> Clock;
}

/// Single-clock transport for a fixed mix and timeline, owned by one thread.
/// Keep the macOS run loop serviced on that thread for completion delivery.
pub struct AudioTransport {
    output: Option<Box<dyn Output>>,
    duration: u64,
    position: Position,
    pause_pending: bool,
}

impl AudioTransport {
    /// Render the given timeline length, padding or cutting the mix as needed.
    /// Creating the transport does not start or prepare the output device.
    #[cfg(target_os = "macos")]
    pub fn new(mixer: &Mixer, duration_frames: u64) -> Result<Self, AudioError> {
        Self::with_output(mixer, duration_frames, macos::Player::new)
    }

    /// Start contact previews at a scheduled device time so the window can
    /// finish its play transition before the first sample. No padding is mixed.
    #[cfg(target_os = "macos")]
    pub fn for_contact_preview(mixer: &Mixer, frames: u64) -> Result<Self, AudioError> {
        Self::with_output(mixer, frames, macos::Player::for_contact_preview)
    }

    /// Preview the exported sequence mix. Schedule a cold-device lead at any
    /// seek point only when the mix can produce nonzero samples.
    #[cfg(target_os = "macos")]
    pub fn for_sequence(mix: &SequenceMix) -> Result<Self, AudioError> {
        Self::with_sequence_output(mix, macos::Player::for_sequence)
    }

    /// Same sequence policy with a replaceable device for audible mixes.
    pub fn with_sequence_output(
        mix: &SequenceMix,
        output: impl FnOnce(&[u8]) -> Result<Box<dyn Output>, AudioError>,
    ) -> Result<Self, AudioError> {
        Self::with_sequence_clock(mix, Instant::now, output)
    }

    /// Same sequence policy with a controllable monotonic clock for silence.
    pub fn with_sequence_clock(
        mix: &SequenceMix,
        now: impl Fn() -> Instant + 'static,
        output: impl FnOnce(&[u8]) -> Result<Box<dyn Output>, AudioError>,
    ) -> Result<Self, AudioError> {
        let duration = mix.duration_frames();
        // Peak is measured over the fully assembled mix, not inferred from a
        // sidecar or the starting shot. Never switch clocks in mid-sequence.
        if mix.stats().peak == 0.0 {
            return Self::with_source(duration, || Ok(Box::new(Silent {
                now, duration, start: None,
            })));
        }
        Self::with_mix(duration, |start, out| mix.render_block(start, out), output)
    }

    /// Build the same transport with another output, e.g. a deterministic clock.
    /// The factory receives a complete stereo PCM16 WAV and is skipped for zero frames.
    pub fn with_output(
        mixer: &Mixer,
        duration_frames: u64,
        output: impl FnOnce(&[u8]) -> Result<Box<dyn Output>, AudioError>,
    ) -> Result<Self, AudioError> {
        Self::with_mix(duration_frames, |start, out| mixer.render_block(start, out), output)
    }

    fn with_mix(
        duration_frames: u64,
        render: impl FnMut(u64, &mut [Frame]) -> Result<(), MixError>,
        output: impl FnOnce(&[u8]) -> Result<Box<dyn Output>, AudioError>,
    ) -> Result<Self, AudioError> {
        Self::with_source(duration_frames, || output(&render_wav(duration_frames, render)?))
    }

    fn with_source(
        duration_frames: u64,
        create: impl FnOnce() -> Result<Box<dyn Output>, AudioError>,
    ) -> Result<Self, AudioError> {
        if duration_frames > u64::from((u32::MAX - 36) / FRAME_BYTES) {
            return Err(AudioError::TooLong);
        }
        let mut transport = Self {
            output: None,
            duration: duration_frames,
            pause_pending: false,
            position: Position {
                state: State::Paused,
                frame: 0,
            },
        };
        if duration_frames > 0 {
            transport.output = Some(create()?);
        } else {
            transport.position.state = State::Completed;
        }
        Ok(transport)
    }

    pub fn position(&mut self) -> Position {
        if self.pause_pending {
            self.pause_session();
        } else if self.position.state == State::Playing {
            let clock = self.active().clock();
            self.observe(clock);
            if self.position.state != State::Playing {
                self.active().halt();
            }
        }
        self.position
    }

    /// Start at the current cursor. A pending pause is polled without starting playback.
    pub fn resume(&mut self) -> Result<(), AudioError> {
        let was_pending = self.pause_pending;
        let Position { state, frame } = self.position();
        if was_pending {
            return Ok(());
        }
        if matches!(state, State::Paused | State::Failed) {
            self.active().start(frame)?;
            self.position.state = State::Playing;
        }
        Ok(())
    }

    pub fn pause(&mut self) {
        if self.position.state == State::Playing {
            self.pause_session();
        }
    }

    fn pause_session(&mut self) {
        let clock = self.active().try_pause();
        self.pause_pending = clock.is_none();
        self.position.state = State::Paused;
        if let Some(clock) = clock {
            self.observe(clock);
        }
    }

    /// Clamp to the timeline, resuming only if the transport was playing and
    /// the target is before EOF. Seeking back from EOF leaves it paused.
    pub fn seek(&mut self, frame: u64) -> Result<(), AudioError> {
        let play = self.position().state == State::Playing;
        self.reset_to(frame);
        if play { self.resume() } else { Ok(()) }
    }

    /// Discard any playback in progress and start a fresh pass from frame zero.
    pub fn restart(&mut self) -> Result<(), AudioError> {
        self.reset_to(0);
        self.resume()
    }

    fn active(&mut self) -> &mut dyn Output {
        self.output
            .as_deref_mut()
            .expect("nonempty timeline has output")
    }

    fn reset_to(&mut self, frame: u64) {
        if self.position.state == State::Playing || self.pause_pending {
            self.active().halt();
        }
        self.pause_pending = false;
        self.position.frame = frame.min(self.duration);
        self.position.state = if frame >= self.duration {
            State::Completed
        } else {
            State::Paused
        };
    }

    fn observe(&mut self, clock: Clock) {
        match clock {
            Clock::Time(seconds) if seconds.is_finite() => {
                let frame = (seconds * f64::from(SAMPLE_RATE)).round() as u64;
                self.position.frame = self.position.frame.max(frame.min(self.duration - 1));
            }
            Clock::Finished => {
                self.position = Position {
                    state: State::Completed,
                    frame: self.duration,
                }
            }
            Clock::Failed => self.position.state = State::Failed,
            Clock::Waiting | Clock::Time(_) => {}
        }
    }
}

impl Drop for AudioTransport {
    fn drop(&mut self) {
        if self.position.state == State::Playing || self.pause_pending {
            self.active().halt();
        }
    }
}

/// A silent session has no hardware deadline. Start only when the caller has
/// primed its first picture, and expose the same absolute sample/EOF contract.
struct Silent<N> {
    now: N,
    duration: u64,
    start: Option<(Instant, u64)>,
}

impl<N: Fn() -> Instant> Output for Silent<N> {
    fn start(&mut self, frame: u64) -> Result<(), AudioError> {
        assert!(self.start.is_none());
        self.start = Some(((self.now)(), frame));
        Ok(())
    }

    fn clock(&self) -> Clock {
        let (start, frame) = self.start.expect("playing silent session");
        let elapsed = (self.now)().saturating_duration_since(start);
        let samples = elapsed.as_nanos() * u128::from(SAMPLE_RATE) / 1_000_000_000;
        let absolute = u128::from(frame) + samples;
        if absolute >= u128::from(self.duration) {
            Clock::Finished
        } else {
            Clock::Time(absolute as f64 / f64::from(SAMPLE_RATE))
        }
    }

    fn halt(&mut self) -> Clock {
        let clock = self.clock();
        self.start = None;
        clock
    }
}

const FRAME_BYTES: u32 = 4;

fn render_wav(
    frames: u64,
    mut render: impl FnMut(u64, &mut [Frame]) -> Result<(), MixError>,
) -> Result<Vec<u8>, AudioError> {
    let data_bytes = frames as u32 * FRAME_BYTES;
    let mut wav = Vec::new();
    wav.try_reserve_exact(44 + data_bytes as usize)
        .map_err(|_| AudioError::Allocation)?;
    wav.extend(b"RIFF");
    wav.extend((36 + data_bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes()); // PCM
    wav.extend(2u16.to_le_bytes()); // stereo
    wav.extend(SAMPLE_RATE.to_le_bytes());
    wav.extend((SAMPLE_RATE * FRAME_BYTES).to_le_bytes());
    wav.extend((FRAME_BYTES as u16).to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(data_bytes.to_le_bytes());

    let mut pcm = [[0i16; 2]; 4096];
    let mut frame = 0;
    while frame < frames {
        let block = &mut pcm[..((frames - frame) as usize).min(4096)];
        render(frame, block).map_err(AudioError::Mix)?;
        for &[left, right] in block.iter() {
            wav.extend(left.to_le_bytes());
            wav.extend(right.to_le_bytes());
        }
        frame += block.len() as u64;
    }
    Ok(wav)
}
