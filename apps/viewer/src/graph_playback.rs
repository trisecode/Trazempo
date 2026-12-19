//! Common frame scheduling and raster paths for version-3 preview and export.

use crate::{
    RenderResult,
    audio_transport::{AudioError, AudioTransport, Position, State},
    graph_stage::GraphStage,
};
use std::{io::Write, path::Path, time::Duration};
use trazempo_pose::{
    audio_mix::{Mixer, SAMPLE_RATE},
    graph::{Canvas, Graph},
};

const NANOS_PER_SECOND: u64 = 1_000_000_000;

/// Load a graph project and report each orphaned edit once, before rendering.
pub fn load_graph(project: &Path) -> RenderResult<Graph> {
    let graph = Graph::load(project)
        .map_err(|error| format!("cannot load {}: {error}", project.display()))?;
    for warning in graph.warnings() {
        eprintln!("warning: {warning}");
    }
    Ok(graph)
}

struct FrameSchedule {
    fps: u32,
    duration: f64,
    count: u32,
}

impl FrameSchedule {
    fn new(graph: &Graph) -> Self {
        let fps = graph.fps();
        let duration = graph.duration();
        let mut schedule = Self {
            fps,
            duration,
            count: (duration * f64::from(fps)).ceil() as u32,
        };
        // Compare against the actual sample grid: multiplying by FPS can round
        // across an integer boundary, e.g. 1.1 * 100 is just above 110.
        if schedule.seconds(schedule.count - 1) >= duration {
            schedule.count -= 1;
        } else if schedule.seconds(schedule.count) < duration {
            schedule.count += 1;
        }
        schedule
    }

    fn seconds(&self, frame: u32) -> f64 {
        f64::from(frame) / f64::from(self.fps)
    }

    fn audio_sample(&self, frame: u32) -> u64 {
        (u64::from(frame) * u64::from(SAMPLE_RATE)).div_ceil(u64::from(self.fps))
    }

    fn audio_duration(&self) -> u64 {
        let samples = (self.duration * f64::from(SAMPLE_RATE)).ceil() as u64;
        // A sub-sample final exposure can start after the last sample of the
        // mix. Pad by one sample in that case so even that picture is seekable.
        samples.max(self.audio_sample(self.count - 1) + 1)
    }

    fn frame_at_sample(&self, sample: u64) -> u32 {
        let frame = sample * u64::from(self.fps) / u64::from(SAMPLE_RATE);
        frame.min(u64::from(self.count - 1)) as u32
    }

    fn remaining(&self, base: u32) -> Duration {
        Duration::from_secs_f64(self.duration - self.seconds(base))
    }
}

/// Write tightly packed, top-down premultiplied RGBA8 at the graph's native size.
/// Each frame samples `index / fps`, strictly before the graph duration.
pub fn write_frames(graph: &Graph, mut output: impl Write) -> RenderResult<()> {
    let schedule = FrameSchedule::new(graph);
    let mut stage = GraphStage::new(graph)?;
    for frame in 0..schedule.count {
        output.write_all(stage.render(schedule.seconds(frame))?)?;
    }
    output.flush()?;
    Ok(())
}

/// Native-canvas preview using the same frames as export. Starts paused at zero.
pub struct GraphPreview<'a> {
    stage: GraphStage<'a>,
    schedule: FrameSchedule,
    frame: u32,
    // Monotonic clock origin and frame at that origin. No cumulative timer drift.
    anchor: Option<(Duration, u32)>,
    // Back first samples elapsed time, then steps. Keep the recovered cursor
    // across that transport tick, but never across another editor update.
    recovery_frame: Option<u32>,
    audio: Option<PreviewAudio>,
}

struct PreviewAudio {
    transport: AudioTransport,
    position: Position,
    // A pause racing the native terminal callback may need run-loop turns even
    // though the controls already show Play. Seek discards that pending session.
    may_have_pending_pause: bool,
    error: Option<String>,
}

impl<'a> GraphPreview<'a> {
    pub fn new(graph: &'a Graph) -> RenderResult<Self> {
        Ok(Self {
            stage: GraphStage::new(graph)?,
            schedule: FrameSchedule::new(graph),
            frame: 0,
            anchor: None,
            recovery_frame: None,
            audio: None,
        })
    }

    /// Install a paused audio clock for the graph's timeline. Graph-only
    /// clients keep the monotonic clock by never calling this method.
    pub fn enable_audio(
        &mut self,
        mixer: &Mixer,
        create: impl FnOnce(&Mixer, u64) -> Result<AudioTransport, AudioError>,
    ) -> Result<(), AudioError> {
        let mut transport = create(mixer, self.schedule.audio_duration())?;
        let position = transport.position();
        self.audio = Some(PreviewAudio {
            transport,
            position,
            may_have_pending_pause: false,
            error: None,
        });
        self.anchor = None;
        self.recovery_frame = None;
        self.frame = self.schedule.frame_at_sample(position.frame);
        Ok(())
    }

    /// Observe the device again without moving the presented picture. A probe
    /// can call this after rasterization and pair it with that rendered frame.
    pub fn sample_audio_position(&mut self) -> Option<Position> {
        Some(self.audio.as_mut()?.transport.position())
    }

    pub fn take_audio_error(&mut self) -> Option<String> {
        self.audio.as_mut()?.error.take()
    }

    pub fn editor_deadline(&self, now: Duration) -> Option<Duration> {
        let Some(audio) = &self.audio else {
            return self.deadline();
        };
        let wait = match audio.position.state {
            State::Playing => {
                let boundary = if self.frame < self.schedule.count - 1 {
                    self.schedule.audio_sample(self.frame + 1)
                } else {
                    self.schedule.audio_duration()
                };
                let remaining = boundary.saturating_sub(audio.position.frame);
                let nanos = (u128::from(remaining) * u128::from(NANOS_PER_SECOND))
                    .div_ceil(u128::from(SAMPLE_RATE));
                // Keep the normal 4 ms ceiling, but poll sooner near an
                // exposure boundary. Bound retries if the device stalls.
                Duration::from_nanos(nanos.clamp(1_000_000, 4_000_000) as u64)
            }
            State::Paused if audio.may_have_pending_pause => Duration::from_millis(16),
            _ => return None,
        };
        // A wakeup asks for a fresh device observation; it never advances time.
        Some(now.saturating_add(wait))
    }

    fn poll_audio(&mut self) -> bool {
        let Some(audio) = &mut self.audio else {
            return false;
        };
        let position = audio.transport.position();
        if position.state == State::Failed && audio.position.state != State::Failed {
            audio.error = Some("Audio playback failed.".into());
        }
        if position.state != State::Paused {
            audio.may_have_pending_pause = false;
        }
        audio.position = position;
        self.frame = self.schedule.frame_at_sample(position.frame);
        true
    }

    /// An editor jump is a paused seek, including when audio was playing or
    /// awaiting a terminal callback. Returns false for a graph-only preview.
    pub fn seek_audio_frame(&mut self, target: u32) -> bool {
        let Some(audio) = &mut self.audio else {
            return false;
        };
        let sample = self.schedule.audio_sample(target.min(self.schedule.count - 1));
        audio.transport.pause();
        audio.may_have_pending_pause = false;
        if let Err(error) = audio.transport.seek(sample) {
            audio.error = Some(format!("Audio playback failed: {error}"));
        }
        self.poll_audio()
    }

    pub fn frame_count(&self) -> u32 {
        self.schedule.count
    }

    pub fn frame(&self) -> u32 {
        self.frame
    }

    pub fn playing(&self) -> bool {
        self.audio.as_ref().map_or(self.anchor.is_some(), |audio| {
            audio.position.state == State::Playing
        })
    }

    pub fn toggle(&mut self, now: Duration) {
        self.recovery_frame = None;
        if let Some(audio) = &mut self.audio {
            // Act on the state displayed by the controls. Pause racing EOF
            // must not be reinterpreted as a request to start a new pass.
            let result = match audio.position.state {
                State::Playing => {
                    audio.transport.pause();
                    audio.may_have_pending_pause = true;
                    Ok(())
                }
                State::Completed => audio.transport.restart(),
                State::Paused | State::Failed => audio.transport.resume(),
            };
            if let Err(error) = result {
                audio.may_have_pending_pause = false;
                audio.error = Some(format!("Audio playback failed: {error}"));
            }
            self.poll_audio();
            return;
        }
        if self.playing() {
            self.tick(now);
            self.anchor = None;
        } else {
            if self.frame == self.frame_count() - 1 {
                self.frame = 0;
            }
            self.anchor = Some((now, self.frame));
        }
    }

    /// Give the editor one pending frame per event-loop turn after a brief stall.
    /// Keep the original clock: overdue deadlines request an immediate next turn.
    /// Long stalls, pause and the end of the clip still use elapsed time directly.
    pub fn tick_editor(&mut self, now: Duration) {
        self.recovery_frame = None;
        if self.poll_audio() {
            return;
        }
        let previous = self.frame;
        self.tick(now);
        // At 24 fps the editor can recover at most three missed frames (125 ms).
        // Bound the lag in time as well for projects with slower frame rates.
        let advance = self.frame.saturating_sub(previous);
        if self.playing() && (2..=4).contains(&advance) && (advance - 1) * 8 <= self.schedule.fps {
            self.frame = previous + 1;
            self.recovery_frame = Some(self.frame);
        }
    }

    pub fn tick(&mut self, now: Duration) {
        if self.poll_audio() {
            return;
        }
        if let Some((start, base)) = self.anchor {
            let elapsed = now.saturating_sub(start);
            let last = self.frame_count() - 1;
            if elapsed >= self.schedule.remaining(base) {
                self.frame = last;
                self.anchor = None;
            } else {
                let steps = elapsed.as_nanos() * u128::from(self.schedule.fps)
                    / u128::from(NANOS_PER_SECOND);
                self.frame = (u128::from(base) + steps).min(u128::from(last)) as u32;
            }
        }
    }

    pub fn step(&mut self, forward: bool) {
        if let Some(audio) = &mut self.audio {
            audio.transport.pause();
            self.poll_audio();
            let target = if forward {
                self.frame + 1
            } else {
                self.frame.saturating_sub(1)
            };
            self.seek_audio_frame(target);
            return;
        }
        self.anchor = None;
        let displayed = self.recovery_frame.take().unwrap_or(self.frame);
        self.frame = if forward {
            (self.frame + 1).min(self.frame_count() - 1)
        } else {
            displayed.saturating_sub(1)
        };
    }

    pub fn restart(&mut self) {
        if self.seek_audio_frame(0) {
            return;
        }
        self.recovery_frame = None;
        self.anchor = None;
        self.frame = 0;
    }

    /// Next frame or end-of-clip wakeup, in the same clock as `tick` and `toggle`.
    pub fn deadline(&self) -> Option<Duration> {
        self.anchor.map(|(start, base)| {
            let steps = u64::from(self.frame - base + 1);
            let nanos = (steps * NANOS_PER_SECOND).div_ceil(u64::from(self.schedule.fps));
            start.saturating_add(Duration::from_nanos(nanos).min(self.schedule.remaining(base)))
        })
    }

    /// Native pixels before scaling or compositing into the window.
    pub fn render(&mut self) -> RenderResult<&[u8]> {
        self.stage.render(self.schedule.seconds(self.frame))
    }
}

/// Return `[x, y, width, height]` of the aspect-preserving fit in a viewport.
pub fn fit_canvas(canvas: Canvas, (width, height): (f64, f64)) -> [f64; 4] {
    let (w, h) = (f64::from(canvas.width), f64::from(canvas.height));
    let scale = (width / w).min(height / h);
    let (w, h) = (w * scale, h * scale);
    [(width - w) * 0.5, (height - h) * 0.5, w, h]
}
