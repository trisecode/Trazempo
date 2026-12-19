//! Contacts lane state and AppKit-free interval geometry. Edits stay in a
//! session-only model stack and never touch the graph or the audio mix.
use super::{Workspace, timeline::Ruler};
use trazempo_viewer::{
    RenderResult,
    contacts::{Contact, ContactState, Contacts, Edit},
};

pub(super) struct Lane {
    model: Contacts,
}

/// One interval maps to a whole bar; drags snap to whole frames.
pub const EDGE: f64 = 5.;
/// Below this pointer travel a body drag is a click, not a move.
pub const DRAG_MIN: f64 = 2.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    Start,
    Body,
    End,
}

/// Visible span of an interval, clamped to the ruler's progress range.
pub fn bar(ruler: Ruler, contact: &Contact) -> (f64, f64) {
    let left = ruler.time_x(contact.t0).max(ruler.x(0.));
    let right = ruler.time_x(contact.t1).min(ruler.x(1.)).max(left);
    (left, right)
}

/// Narrowest containing bar wins, so shared grips stay individually selectable.
/// Narrow bars are all body: zoom in to trim them by their edges.
pub fn hit(ruler: Ruler, contacts: &[ContactState], x: f64) -> Option<(usize, Zone)> {
    let mut best: Option<(usize, Zone, f64)> = None;
    for (index, row) in contacts.iter().enumerate() {
        let (left, right) = bar(ruler, &row.contact);
        if !(left..=right).contains(&x) || right == left {
            continue;
        }
        let width = right - left;
        let zone = if width <= 2. * EDGE {
            Zone::Body
        } else if x < left + EDGE {
            Zone::Start
        } else if x > right - EDGE {
            Zone::End
        } else {
            Zone::Body
        };
        let better = best.is_none_or(|(_, _, best_width)| width < best_width);
        if better {
            best = Some((index, zone, width));
        }
    }
    best.map(|(index, zone, _)| (index, zone))
}

/// Move both ends by the same pointer travel, snapped to whole frames and
/// clamped to the scene. The frame span is preserved for drag continuity.
pub fn move_target(ruler: Ruler, contact: &Contact, delta: f64) -> Option<(f64, f64)> {
    (delta.abs() >= DRAG_MIN).then(|| {
        let fps = f64::from(ruler.fps());
        let span = ((contact.t1 - contact.t0) * fps).round().max(1.) as i64;
        let total = i64::from(ruler.total_frames());
        let start = i64::from(ruler.frame_at(ruler.time_x(contact.t0) + delta));
        let start = start.clamp(0, (total - span).max(0));
        (f64::from(start as u32) / fps, f64::from((start + span) as u32) / fps)
    })
}

/// Trim one end to the frame under the pointer, keeping the interval nonempty.
pub fn trim_target(ruler: Ruler, contact: &Contact, zone: Zone, x: f64) -> (f64, f64) {
    let fps = f64::from(ruler.fps());
    let frame = f64::from(ruler.frame_at(x)) / fps;
    let min_span = 1. / fps;
    match zone {
        Zone::Start => (frame.min(contact.t1 - min_span), contact.t1),
        Zone::End => (contact.t0, frame.max(contact.t0 + min_span)),
        Zone::Body => (contact.t0, contact.t1),
    }
}

/// The frame a click seeks to, clamped into the interval's frame span.
pub fn seek_frame(ruler: Ruler, contact: &Contact, x: f64) -> u32 {
    seek_between(ruler, contact.t0, contact.t1, x)
}

pub fn seek_between(ruler: Ruler, t0: f64, t1: f64, x: f64) -> u32 {
    let fps = f64::from(ruler.fps());
    let span = ((t1 - t0) * fps).round().max(1.) as u32;
    let last = ruler.total_frames().saturating_sub(1);
    let start = ruler.frame_at(ruler.time_x(t0)).min(last);
    let click = ruler.frame_at(x);
    click.clamp(start, (start + span - 1).min(last))
}

impl Workspace<'_> {
    pub fn contacts(&self) -> Option<&Contacts> {
        self.contacts.as_ref().map(|lane| &lane.model)
    }

    /// The scene duration every contact interval must fit.
    pub fn duration(&self) -> f64 {
        self.graph.duration()
    }

    pub(super) fn initialize_contacts(&mut self, model: Contacts) {
        self.contacts = Some(Lane { model });
    }

    /// Returns false for an unchanged edit. Errors and no-ops leave history intact.
    pub fn edit_contacts(&mut self, edit: Edit<'_>) -> RenderResult<bool> {
        if self.contacts.is_none() {
            return Ok(false);
        }
        self.require_paused()?;
        if self.dragging() {
            return Err("Finish or cancel the drag before editing contacts.".into());
        }
        let lane = self.contacts.as_mut().unwrap();
        Ok(lane.model.apply(edit)?)
    }

    pub fn undo_contacts(&mut self) -> bool {
        self.contacts.as_mut().is_some_and(|lane| lane.model.undo())
    }

    pub fn redo_contacts(&mut self) -> bool {
        self.contacts.as_mut().is_some_and(|lane| lane.model.redo())
    }
}
