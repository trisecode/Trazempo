//! Assemble source and sequence-root audio on the absolute sequence clock.

use super::{Sequence, SequenceError, resolve_root};
use crate::{
    audio_mix::{Frame, MixError, MixInput, MixStats, Mixer, SAMPLE_RATE},
    audio_project::load_mix_input,
};
use std::{
    collections::{HashMap, hash_map::Entry},
    ops::Range,
    path::Path,
};

/// The half-open interval owned by one shot for both local audio and lip marks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioOwnership {
    /// Index into `Sequence::shots()`, even when shots share a project.
    pub shot_index: usize,
    pub global_frames: Range<u64>,
    pub local_frames: Range<u32>,
    pub global_samples: Range<u64>,
    /// Absolute sample frame in the source project corresponding to the first
    /// global sample. Use the global span's length, not an independently
    /// rounded local end, to avoid gaps or overlaps at fractional boundaries.
    pub local_start_sample: u64,
}

impl AudioOwnership {
    /// Map an absolute source sample (such as a lip mark) into the montage.
    /// Returns `None` for marks trimmed away by this shot's ownership window.
    pub fn map_local_sample(&self, sample: u64) -> Option<u64> {
        let offset = sample.checked_sub(self.local_start_sample)?;
        let global = self.global_samples.start.checked_add(offset)?;
        self.global_samples.contains(&global).then_some(global)
    }
}

/// Prepared 48 kHz stereo mix. Render the same absolute blocks for editor
/// playback or export; there is no playback cursor or allocation for silence.
pub struct SequenceMix {
    mixer: Mixer,
    ownership: Vec<AudioOwnership>,
    duration: u64,
}

impl SequenceMix {
    /// Number of stereo sample frames through sequence EOF, including silence.
    pub fn duration_frames(&self) -> u64 {
        self.duration
    }

    /// Peak and constant output attenuation of the whole montage.
    pub fn stats(&self) -> MixStats {
        self.mixer.stats()
    }

    /// One local ownership interval per shot, in manifest order.
    pub fn ownership(&self) -> &[AudioOwnership] {
        &self.ownership
    }

    /// Overwrite `out` starting at an absolute sample frame. Gaps and positions
    /// at or beyond sequence EOF render as silence.
    pub fn render_block(&self, start: u64, out: &mut [Frame]) -> Result<(), MixError> {
        self.mixer.render_block(start, out)
    }
}

impl Sequence {
    /// Prepare global audio from `root/audio.json` and local audio from each
    /// source project's sidecar. Pass the root used to open the sequence.
    /// Missing sidecars are silent; present ones must be valid, even if their
    /// audio is outside the trim or inaudible. Track controls are scoped to
    /// each sidecar. The global bed plays through overlaps without restarting.
    ///
    /// The incoming shot owns audio from `shot_start + transition.frames / 2`.
    /// Frame boundaries round to the nearest sample, ties to even, on the
    /// absolute clock. Rebuild after changes to the montage or audio sidecars.
    pub fn audio_mix(&self, root: &Path) -> Result<SequenceMix, SequenceError> {
        let root = resolve_root(root)?;
        let clock = self.clock();
        let duration = boundary(clock.frame_count(), self.fps());
        let mut boundaries: Vec<_> = self
            .shots()
            .iter()
            .enumerate()
            .map(|(i, shot)| {
                let start = clock.shot_start(i).expect("indexed sequence shot");
                (start, start + u64::from(shot.overlap_frames() / 2))
            })
            .collect();
        boundaries.push((clock.frame_count(), clock.frame_count()));

        let mut mix = MixInput::default();
        if let Some(bed) = load(&root)? {
            mix.append_window(&bed, 0, 0..duration);
        }
        let mut ownership: Vec<AudioOwnership> = Vec::with_capacity(self.shots().len());
        let last_use: HashMap<_, _> = self
            .shots()
            .iter()
            .enumerate()
            .map(|(i, shot)| (shot.project_dir(), i))
            .collect();
        let mut sources = HashMap::new();
        for (i, shot) in self.shots().iter().enumerate() {
            let (shot_start, start) = boundaries[i];
            let end = boundaries[i + 1].1;
            // Transition validation keeps both owner boundaries inside the trim.
            let local = |global| shot.in_frame() + (global - shot_start) as u32;
            let local_frames = local(start)..local(end);
            let global_samples = boundary(start, self.fps())..boundary(end, self.fps());
            let dir = shot.project_dir();
            // A split must sound identical to its unsplit source. Carry the
            // sample phase instead of rounding a second source boundary.
            let local_start_sample = match ownership.last() {
                Some(prev)
                    if self.shots()[prev.shot_index].project_dir() == dir
                        && prev.local_frames.end == local_frames.start =>
                {
                    prev.local_start_sample + (prev.global_samples.end - prev.global_samples.start)
                }
                _ => boundary(u64::from(local_frames.start), self.fps()),
            };
            let input = match sources.entry(dir) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => entry.insert(load(dir)?),
            };
            if let Some(input) = input {
                mix.append_window(input, local_start_sample, global_samples.clone());
            }
            // The mix owns the Arc buffers it uses; release other media when
            // this project will not appear again.
            if last_use[dir] == i {
                sources.remove(dir);
            }
            ownership.push(AudioOwnership {
                shot_index: i,
                global_frames: start..end,
                local_frames,
                global_samples,
                local_start_sample,
            });
        }
        Ok(SequenceMix {
            mixer: Mixer::from_input(mix),
            ownership,
            duration,
        })
    }
}

fn load(dir: &Path) -> Result<Option<MixInput>, SequenceError> {
    load_mix_input(dir).map_err(|source| SequenceError::Audio {
        project: dir.to_owned(),
        source,
    })
}

fn boundary(frame: u64, fps: u32) -> u64 {
    // At most 4096 u32 frame counts; the product comfortably fits u64.
    let numerator = frame * u64::from(SAMPLE_RATE);
    let denominator = u64::from(fps);
    let whole = numerator / denominator;
    let doubled_remainder = 2 * (numerator % denominator);
    whole
        + u64::from(
            doubled_remainder > denominator || (doubled_remainder == denominator && whole % 2 == 1),
        )
}
