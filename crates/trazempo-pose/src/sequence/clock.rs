//! Integer exposure lookup, independent of playback direction and wall time.
use super::{Sequence, Shot};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Exposure {
    /// Index into `Sequence::shots()`, not an index of unique source projects.
    pub shot_index: usize,
    /// Absolute exposure in the source project, including its trim offset.
    pub local_frame: u32,
}

#[derive(Debug)]
pub struct SequenceClock<'a> {
    shots: &'a [Shot],
    ends: Vec<u64>,
}

impl Sequence {
    /// Build the cut index once per montage. No graph or media reads are needed.
    pub fn clock(&self) -> SequenceClock<'_> {
        let mut end = 0;
        let ends = self
            .shots
            .iter()
            .map(|shot| {
                // At most 4096 nonempty u32 ranges fit comfortably in u64.
                end += u64::from(shot.out_frame - shot.in_frame);
                end
            })
            .collect();
        SequenceClock {
            shots: &self.shots,
            ends,
        }
    }
}

impl SequenceClock<'_> {
    pub fn frame_count(&self) -> u64 {
        self.ends.last().copied().unwrap_or(0)
    }

    /// A cut belongs to the incoming shot. EOF is not a held last frame.
    pub fn resolve(&self, global: u64) -> Option<Exposure> {
        let shot_index = self.ends.partition_point(|&end| end <= global);
        let shot = self.shots.get(shot_index)?;
        let remaining = self.ends[shot_index] - global;
        Some(Exposure {
            shot_index,
            local_frame: shot.out_frame - remaining as u32,
        })
    }
}
