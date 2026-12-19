//! Cached source-clock marks for one visible placement, independent of AppKit.
use super::Ruler;
use crate::workspace::Rect;
use std::ops::Range;
use trazempo_pose::audio_project::{PlacementId, PlacementView};
use trazempo_viewer::{RenderResult, dialogue::{Dialogue, Mark, MarkState}};

/// Decode an offline proposal without importing its overrides or touching other clips.
pub fn replacement(
    score: &Dialogue, clip: &str, bytes: &[u8], asset_frames: impl FnMut(&str) -> Option<u64>,
) -> RenderResult<Vec<Mark>> {
    let proposal = Dialogue::from_json(bytes, asset_frames)?;
    let current = score.bindings().find(|b| b.clip_id == clip).ok_or("Select a dialogue mark first.")?;
    let next = proposal.bindings().find(|b| {
        b.clip_id == clip && b.character_id == current.character_id && b.transcript == current.transcript
    }).ok_or("Proposal must match the selected clip, character and transcript.")?;
    Ok(next.generated.clone())
}

pub const MARK_REACH: f64 = 4.;

/// Rectangles relative to the mark's x anchor and the waveform row's top.
pub fn tick_rects(row: &MarkState, selected: bool) -> impl Iterator<Item = Rect> {
    let (stem, cap) = if selected {
        ([0., 4., 2., 7.], Some([-3., 1., 7., 3.]))
    } else {
        ([0., 2., 1., if row.manual { 8. } else { 6. }], row.locked.then_some([-2., 2., 5., 3.]))
    };
    [Some(stem), cap].into_iter().flatten()
}

pub struct Marks {
    pub clip: String,
    pub actor: String,
    pub rows: Vec<MarkState>,
    source: Range<u64>,
    start: u64,
}

impl Marks {
    pub fn new(score: &Dialogue, placement: PlacementView<'_>) -> Option<Self> {
        let PlacementId::Clip(clip) = placement.id else { return None };
        let binding = score.bindings().find(|binding| binding.clip_id == clip)?;
        let rows = score.effective(clip)?;
        let first = rows.partition_point(|row| row.mark.source_sample < placement.source.start);
        let end = rows.partition_point(|row| row.mark.source_sample < placement.source.end);
        Some(Self {
            clip: clip.into(), actor: binding.character_id.clone(), rows: rows[first..end].to_vec(),
            source: placement.source, start: placement.start,
        })
    }

    pub fn sample(&self, source: u64) -> u64 {
        self.start + (source - self.source.start)
    }

    pub fn visible(&self, ruler: Ruler, left: f64, right: f64) -> &[MarkState] {
        let x = |row: &MarkState| ruler.audio_x(self.sample(row.mark.source_sample));
        let first = self.rows.partition_point(|row| x(row) < left);
        let end = self.rows.partition_point(|row| x(row) <= right);
        &self.rows[first..end.max(first)]
    }

    pub fn hit(&self, ruler: Ruler, x: f64, row_y: f64, selected: Option<&str>) -> Option<&MarkState> {
        let candidates = self.visible(ruler, x - MARK_REACH, (x + MARK_REACH).min(ruler.x(1.)));
        let offset = |row: &MarkState| x - ruler.audio_x(self.sample(row.mark.source_sample));
        let is_selected = |row: &MarkState| selected == Some(row.mark.id.as_str());
        // The selected tick is painted on top. Target it first when the mouse
        // is on its actual ink; elsewhere keep the normal nearest-mark behavior.
        candidates.iter().find(|row| {
            is_selected(row) && tick_rects(row, true).any(|[left, top, w, h]| {
                (left..left + w).contains(&offset(row)) && (top..top + h).contains(&row_y)
            })
        }).or_else(|| {
            candidates.iter().filter(|row| {
                tick_rects(row, is_selected(row)).any(|[_, top, _, h]| (top..top + h).contains(&row_y))
            }).min_by(|a, b| offset(a).abs().total_cmp(&offset(b).abs()))
        })
    }

    pub fn move_target(&self, ruler: Ruler, source: u64, points: f64) -> Option<u64> {
        (points.abs() >= 2.).then(|| {
            let remaining = (ruler.audio_samples().floor() as u64).saturating_sub(self.start);
            let last = self.source.end.min(self.source.start.saturating_add(remaining.max(1))) - 1;
            source.saturating_add_signed(ruler.sample_delta(points, f64::INFINITY))
                .clamp(self.source.start, last)
        })
    }
}
