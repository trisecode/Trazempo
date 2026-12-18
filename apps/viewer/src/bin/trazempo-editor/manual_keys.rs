//! Explicit edits to exact manual key times; generated motion is never writable here.
use super::super::{
    properties::{track, Property},
    Workspace,
};
use trazempo_pose::timeline::{Curve, Key};
use trazempo_viewer::RenderResult;

#[derive(Clone, Copy)]
pub enum KeyEdit {
    Add,
    Move { time: f64, frame: u32 },
    Delete { time: f64 },
    SetCurve { time: f64, curve: Curve },
}

impl Workspace<'_> {
    pub fn manual_keys(&self, property: Property) -> &[Key<f64>] {
        self.selected_id()
            .and_then(|id| self.current_graph().edit_motion(id))
            .and_then(|motion| track(motion, property))
            .map_or(&[], |channel| channel.keys())
    }

    pub fn key_time(&self, frame: u32) -> f64 {
        f64::from(frame) / f64::from(self.graph.fps()) / self.graph.duration()
    }

    pub fn edit_key(&mut self, property: Property, edit: KeyEdit) -> RenderResult<bool> {
        self.require_paused()?;
        if self.dragging() {
            return Err("Finish or cancel the drag before editing keys.".into());
        }
        let id = self
            .selected_id()
            .ok_or("Select an unlocked layer to edit keys.")?;
        self.require_property(property)?;
        let graph = self.current_graph();
        let candidate = match edit {
            KeyEdit::Add => {
                let frame = self.preview.frame();
                let time = self.key_time(frame);
                // Copy the sampled delta, not the clamped final property. The
                // authored contribution and the engine's clamps remain unchanged.
                let delta = graph
                    .edit_motion(id)
                    .and_then(|motion| track(motion, property))
                    .map_or(0., |channel| channel.sample(time));
                graph
                    .with_inserted_adjustment_key(id, property, time, delta)
                    .map_err(|error| format!("Cannot add at frame {frame}: {error}"))?
            }
            KeyEdit::Move { time, frame } => {
                let last = self.preview.frame_count() - 1;
                if frame > last {
                    return Err(format!("Destination frame must be between 0 and {last}.").into());
                }
                graph
                    .with_moved_adjustment_key(id, property, time, self.key_time(frame))
                    .map_err(|error| format!("Cannot move to frame {frame}: {error}"))?
            }
            KeyEdit::Delete { time } => graph.with_deleted_adjustment_key(id, property, time)?,
            KeyEdit::SetCurve { time, curve } => {
                if self
                    .manual_keys(property)
                    .iter()
                    .any(|key| key.0 == time && key.2 == curve)
                {
                    return Ok(false);
                }
                graph.with_adjustment_curve(id, property, time, curve)?
            }
        };
        if candidate.adjustment_bytes() == graph.adjustment_bytes() {
            return Ok(false);
        }
        self.validate_edit(&candidate)?;
        self.edits.commit(candidate);
        Ok(true)
    }
}
