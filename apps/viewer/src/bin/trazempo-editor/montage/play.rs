//! Montage playback follows one absolute 48 kHz cursor, driven by audio
//! output for audible mixes or by a monotonic clock for silence.
#[path = "play/frames.rs"]
mod frames;

use std::path::Path;
use trazempo_pose::{
    audio_mix::SAMPLE_RATE,
    sequence::{Sequence, SequenceMix},
};
use trazempo_viewer::{
    RenderResult,
    audio_transport::{AudioError, AudioTransport, State},
};

use frames::Frames;

type Picture = (u64, Vec<u8>);

pub(crate) struct Playback {
    // Drop the audio session before waiting for an in-flight render to stop.
    audio: Option<AudioTransport>,
    frames: Option<Frames>,
    fps: u32,
    end: u64,
    // Start of each uninterrupted source/composition span; empty for audible mixes.
    fallback_starts: Vec<u64>,
    displayed: u64,
    cursor: u64,
    finished: bool,
}

impl Playback {
    #[cfg_attr(test, allow(dead_code))] // Headless tests inject a device instead.
    pub(crate) fn start(root: &Path, sequence: &Sequence, global: u64) -> RenderResult<Self> {
        Self::open(root, sequence, global, AudioTransport::for_sequence)
    }

    #[cfg(test)]
    pub(crate) fn start_with_output(
        root: &Path,
        sequence: &Sequence,
        global: u64,
        now: impl Fn() -> std::time::Instant + 'static,
        output: impl FnOnce(&[u8]) -> Result<Box<dyn trazempo_viewer::audio_transport::Output>, AudioError>,
    ) -> RenderResult<Self> {
        Self::open(root, sequence, global, |mix| {
            AudioTransport::with_sequence_clock(mix, now, output)
        })
    }

    #[cfg(test)]
    #[allow(dead_code)] // The headless integration target scripts queue arrivals.
    pub(crate) fn control_pictures(
        &mut self,
        limit: usize,
    ) -> std::sync::mpsc::SyncSender<(u64, Result<Vec<u8>, String>)> {
        let (frames, ready, _) = Frames::controlled_queue(limit);
        self.frames = Some(frames);
        ready
    }

    fn open(
        root: &Path,
        sequence: &Sequence,
        global: u64,
        create: impl FnOnce(&SequenceMix) -> Result<AudioTransport, AudioError>,
    ) -> RenderResult<Self> {
        let clock = sequence.clock();
        let end = clock.frame_count();
        if global >= end {
            return Err("frame outside sequence".into());
        }
        let fps = sequence.fps();
        let cursor = sample_boundary(global, fps);
        super::preview::preflight(sequence, false, || Ok(()))?;
        let mix = sequence.audio_mix(root)?;
        let mut fallback_starts = Vec::new();
        // Match the transport's whole-mix silence policy, not the current shot.
        if mix.stats().peak == 0.0 {
            for (index, shot) in sequence.shots().iter().enumerate() {
                let start = clock.shot_start(index).expect("indexed shot");
                fallback_starts.push(start);
                if let Some(transition) = shot.transition() {
                    // Overlaps cannot intersect, so these boundaries stay sorted.
                    fallback_starts.push(start + u64::from(transition.frames));
                }
            }
        }
        let mut frames = if global + 1 < end {
            Some(Frames::spawn(sequence, global + 1, end)?)
        } else {
            None
        };
        let mut audio = create(&mix)?;
        if let Some(frames) = &mut frames {
            frames.prime()?;
        }
        audio.seek(cursor)?;
        audio.resume()?;
        Ok(Self {
            audio: Some(audio),
            frames,
            fps,
            end,
            fallback_starts,
            displayed: global,
            cursor,
            finished: false,
        })
    }

    pub(crate) fn poll(&mut self) -> RenderResult<Option<Picture>> {
        if self.finished {
            return Ok(None);
        }
        let Some(audio) = &mut self.audio else {
            return Ok(None);
        };
        let position = audio.position();
        self.cursor = position.frame;
        if position.state == State::Failed {
            return self.stop("sequence audio playback failed".into());
        }
        // Completion is at the exclusive end; still present the last
        // valid frame if no poll caught it yet.
        let target = frame_at_sample(self.cursor, self.fps).min(self.end - 1);
        let mut result = None;
        if target > self.displayed {
            let Some(frames) = &mut self.frames else {
                return self.stop("sequence render worker unavailable".into());
            };
            let spans = self.fallback_starts.partition_point(|&start| start <= target);
            let earliest = self.fallback_starts[..spans]
                .last()
                .map_or(target, |&start| start.max(self.displayed + 1));
            match frames.take(target, earliest) {
                Ok(Some(picture)) => {
                    self.displayed = picture.0;
                    result = Some(picture);
                }
                Ok(None) => {},
                Err(error) => return self.stop(error),
            }
        }
        self.finished = position.state == State::Completed && self.displayed == self.end - 1;
        if self.finished {
            self.frames = None;
        }
        Ok(result)
    }

    pub(crate) fn finished(&self) -> bool {
        self.finished
    }

    #[allow(dead_code)] // Observed by playback instrumentation.
    pub(crate) fn cursor(&self) -> u64 {
        self.cursor
    }

    fn stop<T>(&mut self, error: Box<dyn std::error::Error>) -> RenderResult<T> {
        self.audio = None;
        self.frames = None;
        Err(error)
    }
}

// The sequence mixer rounds absolute frame boundaries to the nearest sample,
// ties to even. At fractional rates, plain sample * fps / 48 kHz can be one
// picture behind at boundaries rounded down.
fn sample_boundary(global: u64, fps: u32) -> u64 {
    let numerator = global * u64::from(SAMPLE_RATE);
    let denominator = u64::from(fps);
    let whole = numerator / denominator;
    let remainder = 2 * (numerator % denominator);
    whole + u64::from(remainder > denominator || (remainder == denominator && whole % 2 != 0))
}

fn frame_at_sample(sample: u64, fps: u32) -> u64 {
    let whole = sample * u64::from(fps) / u64::from(SAMPLE_RATE);
    whole + u64::from(sample_boundary(whole + 1, fps) <= sample)
}
