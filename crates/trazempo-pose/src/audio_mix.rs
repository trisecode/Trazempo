//! In-memory mixer for 48 kHz stereo PCM. Prepare one immutable [`Mixer`] for a
//! set of track controls, then use it for both playback blocks and export.

use std::{fmt, ops::Range, sync::Arc};

pub const SAMPLE_RATE: u32 = 48_000;
/// One stereo sample frame, in left/right order.
pub type Frame = [i16; 2];

#[derive(Clone)]
pub struct Clip {
    /// Decoded 48 kHz PCM, shared with other clips without copying samples.
    pub samples: Arc<[Frame]>,
    /// Nonempty, half-open interval of sample frames within `samples`.
    pub source: Range<usize>,
    /// Absolute timeline sample frame at which `source.start` plays.
    pub start: u64,
    /// Number of fade-in frames. Starts at zero and reaches unity just after the fade.
    pub fade_in: usize,
    /// Number of fade-out frames. Mirrors fade-in and ends at zero on the last frame.
    /// The two lengths may not sum to more than the trimmed clip length.
    pub fade_out: usize,
}

#[derive(Clone)]
pub struct Track {
    pub clips: Vec<Clip>,
    /// Finite linear gain in `[0, 4]`, default 1.
    pub gain: f64,
    /// A muted track never contributes, even if soloed.
    pub mute: bool,
    /// If any track is soloed (even if muted), non-solo tracks do not contribute.
    pub solo: bool,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            clips: Vec::new(),
            gain: 1.0,
            mute: false,
            solo: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MixStats {
    /// Largest absolute channel value after mixing and before attenuation, in PCM units.
    pub peak: f64,
    /// Constant linear output gain, 1 unless either signed PCM limit would be exceeded.
    pub gain: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MixError {
    Gain,
    SourceRange,
    Fades,
    TimelineOverflow,
}

impl fmt::Display for MixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Gain => "track gain must be finite and in [0, 4]",
            Self::SourceRange => "clip source range must be nonempty and within its buffer",
            Self::Fades => "clip fades must fit within the trimmed source range",
            Self::TimelineOverflow => "timeline end exceeds u64 sample frames",
        })
    }
}
impl std::error::Error for MixError {}

const BLOCK: usize = 1024;

struct ActiveClip {
    clip: Clip,
    start: u64,
    end: u64,
    // Position within the original clip at `start`, preserving its fade phase.
    offset: usize,
    gain: f64,
}

/// Validated audio with track controls resolved, but no output attenuation yet.
#[derive(Default)]
pub(crate) struct MixInput {
    clips: Vec<ActiveClip>,
    duration: u64,
}

impl MixInput {
    pub(crate) fn new(tracks: Vec<Track>) -> Result<Self, MixError> {
        let any_solo = tracks.iter().any(|track| track.solo);
        let mut clips = Vec::new();
        let mut duration = 0;
        for track in tracks {
            if !(0.0..=4.0).contains(&track.gain) {
                return Err(MixError::Gain);
            }
            let audible = !track.mute && (!any_solo || track.solo) && track.gain != 0.0;
            for clip in track.clips {
                if clip.source.is_empty() || clip.source.end > clip.samples.len() {
                    return Err(MixError::SourceRange);
                }
                let len = clip.source.len();
                if clip.fade_in > len || clip.fade_out > len - clip.fade_in {
                    return Err(MixError::Fades);
                }
                let end = clip
                    .start
                    .checked_add(len as u64)
                    .ok_or(MixError::TimelineOverflow)?;
                duration = duration.max(end);
                if audible {
                    clips.push(ActiveClip {
                        start: clip.start,
                        clip,
                        end,
                        offset: 0,
                        gain: track.gain,
                    });
                }
            }
        }
        clips.sort_by_key(|active| active.start);
        Ok(Self { clips, duration })
    }

    /// Copy the audible intersections of a bounded source window into the
    /// destination. The sample buffers are shared, and new edges do not fade.
    #[cfg(feature = "persistence")]
    pub(crate) fn append_window(&mut self, input: &Self, source: u64, dest: Range<u64>) {
        let source_end = source + (dest.end - dest.start);
        for active in input.clips.iter().take_while(|clip| clip.start < source_end) {
            let start = active.start.max(source);
            let end = active.end.min(source_end);
            if start < end {
                self.clips.push(ActiveClip {
                    clip: active.clip.clone(),
                    start: dest.start + (start - source),
                    end: dest.start + (end - source),
                    offset: active.offset + (start - active.start) as usize,
                    gain: active.gain,
                });
            }
        }
        self.duration = self.duration.max(dest.end);
    }
}

/// Validated mix with a preflighted peak and no playback cursor.
pub struct Mixer {
    clips: Vec<ActiveClip>,
    duration: u64,
    stats: MixStats,
}

impl Mixer {
    /// Validate all tracks and clips (including inaudible ones), then measure the
    /// audible mix. Rebuild after edits. Equal-start clips sum in input order.
    pub fn new(tracks: Vec<Track>) -> Result<Self, MixError> {
        Ok(Self::from_input(MixInput::new(tracks)?))
    }

    pub(crate) fn from_input(mut input: MixInput) -> Self {
        input.clips.sort_by_key(|active| active.start);
        let stats = Self::preflight(&input.clips);
        Self {
            clips: input.clips,
            duration: input.duration,
            stats,
        }
    }

    /// Maximum exclusive clip end (including muted clips), or zero for no clips.
    pub fn duration_frames(&self) -> u64 {
        self.duration
    }

    pub fn stats(&self) -> MixStats {
        self.stats
    }

    /// Overwrite `out` from an absolute sample frame, filling gaps with silence.
    /// Independent of calls and block size. Samples round to nearest, ties away
    /// from zero. An overflowing exclusive end leaves `out` unchanged.
    pub fn render_block(&self, mut start: u64, out: &mut [Frame]) -> Result<(), MixError> {
        start
            .checked_add(out.len() as u64)
            .ok_or(MixError::TimelineOverflow)?;
        let mut scratch = [[0.0; 2]; BLOCK];
        for block in out.chunks_mut(BLOCK) {
            let mixed = &mut scratch[..block.len()];
            Self::accumulate(&self.clips, start, mixed);
            for (out, frame) in block.iter_mut().zip(mixed) {
                *out = frame.map(|sample| (sample * self.stats.gain).round() as i16);
            }
            start += block.len() as u64;
        }
        Ok(())
    }

    fn preflight(clips: &[ActiveClip]) -> MixStats {
        let mut scratch = [[0.0; 2]; BLOCK];
        let (mut positive, mut negative) = (0.0_f64, 0.0_f64);
        let end = clips.iter().map(|clip| clip.end).max().unwrap_or(0);
        let mut next = clips.iter().peekable();
        let mut active: Vec<&ActiveClip> = Vec::new();
        let mut start = 0;
        // A long bed can connect thousands of otherwise separate shot clips.
        // Visit only the clips intersecting each block, skipping silent gaps.
        while start < end {
            if active.is_empty() {
                start = start.max(next.peek().expect("remaining audible interval").start);
            }
            let block_end = end.min(start.saturating_add(BLOCK as u64));
            while let Some(clip) = next.next_if(|clip| clip.start < block_end) {
                active.push(clip);
            }
            let mixed = &mut scratch[..(block_end - start) as usize];
            Self::accumulate(active.iter().copied(), start, mixed);
            for &sample in mixed.iter().flatten() {
                positive = positive.max(sample);
                negative = negative.max(-sample);
            }
            active.retain(|clip| clip.end > block_end);
            start = block_end;
        }
        MixStats {
            peak: positive.max(negative),
            gain: 1.0_f64
                .min(f64::from(i16::MAX) / positive)
                .min(-f64::from(i16::MIN) / negative),
        }
    }

    fn accumulate<'a>(
        clips: impl IntoIterator<Item = &'a ActiveClip>,
        start: u64,
        out: &mut [[f64; 2]],
    ) {
        out.fill([0.0; 2]);
        let end = start + out.len() as u64;
        for active in clips {
            if active.start >= end {
                break;
            }
            let clip = &active.clip;
            for timeline in start.max(active.start)..end.min(active.end) {
                let offset = active.offset + (timeline - active.start) as usize;
                let tail = clip.source.len() - 1 - offset;
                let fade = if offset < clip.fade_in {
                    offset as f64 / clip.fade_in as f64
                } else if tail < clip.fade_out {
                    tail as f64 / clip.fade_out as f64
                } else {
                    1.0
                };
                let scale = active.gain * fade;
                let [left, right] = clip.samples[clip.source.start + offset];
                let dest = &mut out[(timeline - start) as usize];
                dest[0] += f64::from(left) * scale;
                dest[1] += f64::from(right) * scale;
            }
        }
    }
}
