//! Integer exposure lookup, independent of playback direction and wall time.
use super::{Blend, Sequence, Shot};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Exposure {
    /// Index into `Sequence::shots()`, not an index of unique source projects.
    pub shot_index: usize,
    /// Absolute exposure in the source project, including its trim offset.
    pub local_frame: u32,
}

/// The source layers for one global frame.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Composition {
    Single(Exposure),
    /// Both local frames advance even at the endpoints of the transition.
    Blend(Blend),
}

#[derive(Debug)]
pub struct SequenceClock<'a> {
    shots: &'a [Shot],
    starts: Vec<u64>,
    ends: Vec<u64>,
}

impl Sequence {
    /// Build the timeline index once per montage. No graph or media reads are needed.
    pub fn clock(&self) -> SequenceClock<'_> {
        let mut end = 0;
        let mut starts = Vec::with_capacity(self.shots.len());
        let mut ends = Vec::with_capacity(self.shots.len());
        for shot in &self.shots {
            let start = end - u64::from(shot.overlap_frames());
            // At most 4096 nonempty u32 ranges fit comfortably in u64.
            end = start + u64::from(shot.trimmed_frames());
            starts.push(start);
            ends.push(end);
        }
        SequenceClock {
            shots: &self.shots,
            starts,
            ends,
        }
    }
}

impl SequenceClock<'_> {
    /// The sum of trimmed lengths minus the overlap frames.
    pub fn frame_count(&self) -> u64 {
        self.ends.last().copied().unwrap_or(0)
    }

    /// First global frame of the shot's trimmed range, including its overlap.
    pub fn shot_start(&self, index: usize) -> Option<u64> {
        self.starts.get(index).copied()
    }

    /// Resolve a frame with one source exposure. A hard cut belongs to the
    /// incoming shot. Returns `None` during overlaps or at and beyond EOF;
    /// use [Self::composition] to distinguish the two.
    pub fn resolve(&self, global: u64) -> Option<Exposure> {
        match self.composition(global)? {
            Composition::Single(exposure) => Some(exposure),
            Composition::Blend(_) => None,
        }
    }

    /// Locate one or two exposures in O(log shots), with no held frame at EOF.
    pub fn composition(&self, global: u64) -> Option<Composition> {
        // Ends are nondecreasing, even when two shots share an end. The first
        // ending after `global` is the earliest active shot. Validation ensures
        // at most one successor can overlap it at that frame.
        let index = self.ends.partition_point(|&end| end <= global);
        self.shots.get(index)?;
        let outgoing = self.exposure(index, global);
        let next = index + 1;
        if let (Some(transition), Some(offset)) = (
            self.shots.get(next).and_then(Shot::transition),
            self.shot_start(next).and_then(|start| global.checked_sub(start)),
        ) {
            let incoming = self.exposure(next, global);
            return Some(Composition::Blend(Blend::new(
                outgoing, incoming, transition, offset as u32,
            )));
        }
        Some(Composition::Single(outgoing))
    }

    pub(super) fn hard_cut(&self, global: u64) -> Option<(Exposure, Exposure)> {
        // A hard cut may be adjacent to a blend, including a blend that starts
        // at the same frame. Its endpoint is still the pure cut exposure.
        let index = self.starts.partition_point(|&start| start < global);
        if self.shot_start(index)? != global || self.shots[index].transition().is_some() {
            return None;
        }
        let previous = index.checked_sub(1)?;
        Some((
            self.exposure(previous, global.checked_sub(1)?),
            self.exposure(index, global),
        ))
    }

    fn exposure(&self, index: usize, global: u64) -> Exposure {
        Exposure {
            shot_index: index,
            local_frame: self.shots[index].in_frame() + (global - self.starts[index]) as u32,
        }
    }
}
