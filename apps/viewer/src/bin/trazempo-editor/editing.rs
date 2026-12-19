//! Validated snapshot transactions for the v3 graph workspace.
use super::{
    history::Stacks,
    properties::{value_at, with_value, Property, PROPERTIES},
    TargetKind, ViewTransform, Workspace,
};
use trazempo_pose::{
    graph::{Graph, Transform},
    Point,
};
use trazempo_viewer::RenderResult;

#[path = "gesture.rs"]
mod gesture;
#[path = "manual_keys.rs"]
pub mod manual_keys;
use gesture::Gesture;
pub use gesture::{Handle, Handles};

/// Read-only feedback from the displayed playhead pose, in the target's solve space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TargetPose {
    pub limits: Option<[f64; 2]>,
    pub angle: f64,
    pub requested: [f64; 2],
    pub solved: [f64; 2],
    pub reachable: bool,
}

#[derive(Default)]
pub(super) struct Edits {
    committed: Option<Graph>,
    pub(super) history: Stacks,
    drag: Option<Drag>,
}

struct Drag {
    gesture: Gesture,
    last: (f64, f64),
    valid: bool,
    draft: Option<Graph>,
}

impl Edits {
    pub(super) fn current(&self) -> Option<&Graph> {
        self.drag
            .as_ref()
            .and_then(|drag| drag.draft.as_ref())
            .or(self.committed.as_ref())
    }

    pub(super) fn committed(&self) -> Option<&Graph> {
        self.committed.as_ref()
    }

    pub(super) fn commit(&mut self, graph: Graph) {
        self.history.undo.push(self.committed.replace(graph));
        self.history.redo.clear();
    }

    // A dialogue/audio transaction changes the base, not the stored manual deltas.
    pub(super) fn replace_rebaked(&mut self, graph: Option<Graph>) {
        self.committed = graph;
    }
}

impl Workspace<'_> {
    pub fn can_edit_property(&self, property: Property) -> bool {
        !(self.selected_is_arm_target() && matches!(property, Property::Rotation | Property::Scale))
    }

    fn require_property(&self, property: Property) -> RenderResult<()> {
        if self.can_edit_property(property) {
            Ok(())
        } else if matches!(self.selected_target_kind(), Some(TargetKind::Foot)) {
            Err("Foot targets do not support rotation or scale.".into())
        } else {
            Err("Arm targets do not support rotation or scale.".into())
        }
    }

    pub fn local_values(&self) -> Option<[f64; 5]> {
        let id = self.selected_id()?;
        let graph = self.current_graph();
        let progress = self.seconds() / graph.duration();
        Some(PROPERTIES.map(|property| value_at(graph, id, progress, property)))
    }

    pub fn selected_target_pose(&self) -> RenderResult<Option<TargetPose>> {
        let Some(id) = self.selected_id() else {
            return Ok(None);
        };
        let graph = self.display_graph();
        let Some(sample) = graph.sample_arm(id, self.seconds())? else {
            return Ok(None);
        };
        let joints = sample.joints;
        let direction = |[x, y]: [f64; 2]| {
            let (x, y) = (x - joints.elbow[0], y - joints.elbow[1]);
            let scale = x.abs().max(y.abs());
            (x / scale, y / scale)
        };
        let (ux, uy) = direction(joints.shoulder);
        let (vx, vy) = direction(joints.wrist);
        // atan2 preserves accuracy at both ends of the interior angle range.
        let angle = (ux * vy - uy * vx)
            .abs()
            .atan2(ux * vx + uy * vy)
            .to_degrees();
        Ok(Some(TargetPose {
            limits: graph.node(id).and_then(|node| node.joint_limits()),
            angle,
            requested: sample.target,
            solved: joints.wrist,
            reachable: sample.is_reachable(),
        }))
    }

    pub fn edit_value(&mut self, property: Property, text: &str) -> RenderResult<bool> {
        self.require_paused()?;
        if self.dragging() {
            return Err("Finish or cancel the drag before editing a value.".into());
        }
        let id = self
            .selected_id()
            .ok_or("Select an unlocked layer to edit.")?;
        self.require_property(property)?;
        let value = text.trim().parse::<f64>().unwrap_or(f64::NAN);
        let seconds = self.seconds();
        let Some(graph) = with_value(self.current_graph(), id, seconds, property, value)? else {
            return Ok(false);
        };
        self.validate_edit(&graph)?;
        self.edits.commit(graph);
        Ok(true)
    }

    pub fn begin_drag(&mut self, view: ViewTransform, point: (f64, f64)) -> RenderResult<bool> {
        if self.dragging() {
            return Ok(false);
        }
        let Some((world_pivot, parent)) = self.handle_pose()? else {
            return Ok(false);
        };
        let Some(handles) =
            project_selection_handles(&view, world_pivot, self.selected_is_arm_target())
        else {
            return Ok(false);
        };
        let Some(kind) = handles.hit(&view, point) else {
            return Ok(false);
        };
        let gesture = Gesture::new(
            view,
            kind,
            parent,
            point,
            handles.center(Handle::Move),
            self.local_values().unwrap(),
        )?;
        self.edits.drag = Some(Drag {
            gesture,
            last: point,
            valid: true,
            draft: None,
        });
        Ok(true)
    }

    pub fn dragging(&self) -> bool {
        self.edits.drag.is_some()
    }

    pub fn drag_rejected(&self) -> bool {
        self.edits.drag.as_ref().is_some_and(|drag| !drag.valid)
    }

    pub fn drag_view_changed(&self, view: ViewTransform) -> bool {
        self.edits
            .drag
            .as_ref()
            .is_some_and(|drag| drag.gesture.view != view)
    }

    pub fn drag_to(&mut self, point: (f64, f64)) -> RenderResult<bool> {
        let Some(mut drag) = self.edits.drag.take() else {
            return Ok(false);
        };
        let result = self.update_drag(&mut drag, point);
        self.edits.drag = Some(drag);
        result
    }

    fn update_drag(&mut self, drag: &mut Drag, point: (f64, f64)) -> RenderResult<bool> {
        if point == drag.last {
            return Ok(false);
        }
        drag.last = point;
        drag.valid = false;
        if !point.0.is_finite() || !point.1.is_finite() {
            return Err("Drag coordinates must be finite.".into());
        }
        let Some(id) = self.selected_id() else {
            return Ok(false);
        };
        let seconds = self.seconds();
        // Rebuild from the pre-gesture snapshot on every event. X and Y are
        // staged together; neither becomes visible if the other is rejected.
        let base = self.current_graph();
        let mut candidate = None;
        for (property, desired, original) in drag.gesture.values(point) {
            if (desired - original).abs() <= 1e-10 {
                continue;
            }
            if let Some(graph) = with_value(
                candidate.as_ref().unwrap_or(base),
                id,
                seconds,
                property,
                desired,
            )? {
                candidate = Some(graph);
            }
        }
        if let Some(graph) = &candidate {
            self.validate_edit(graph)?;
        }
        let changed = drag.draft.is_some() || candidate.is_some();
        drag.draft = candidate;
        drag.valid = true;
        Ok(changed)
    }

    pub fn finish_drag(&mut self) -> bool {
        if let Some(Drag {
            valid: true,
            draft: Some(graph),
            ..
        }) = self.edits.drag.take()
        {
            self.edits.commit(graph);
            true
        } else {
            false
        }
    }

    pub fn cancel_drag(&mut self) -> bool {
        self.edits.drag.take().is_some()
    }

    pub fn history_availability(&self) -> (bool, bool) {
        let history = &self.edits.history;
        (!history.undo.is_empty(), !history.redo.is_empty())
    }

    pub fn undo(&mut self) -> RenderResult<bool> {
        self.restore(false)
    }

    pub fn redo(&mut self) -> RenderResult<bool> {
        self.restore(true)
    }

    fn restore(&mut self, redo: bool) -> RenderResult<bool> {
        self.require_paused()?;
        if self.dragging() {
            return Err("Finish or cancel the drag before using history.".into());
        }
        let edits = &mut self.edits;
        let (from, to) = if redo {
            (&mut edits.history.redo, &mut edits.history.undo)
        } else {
            (&mut edits.history.undo, &mut edits.history.redo)
        };
        let Some(snapshot) = from.last() else {
            return Ok(false);
        };
        let base = self.dialogue.as_ref().map_or(self.graph, |score| &score.base);
        // History stores manual deltas; its baked mouth timing may be stale.
        let rebaked = match (self.dialogue.as_ref(), snapshot) {
            (Some(_), Some(graph)) => Some(base.with_adjustments(graph.adjustment_bytes())?),
            _ => None,
        };
        // Validate at the current frame, not the frame where the action began.
        super::validate_raster(
            rebaked.as_ref().or(snapshot.as_ref()).unwrap_or(base),
            &self.layers,
            self.preview.frame(),
            &mut self.scratch,
        )?;
        let snapshot = from.pop().unwrap();
        to.push(std::mem::replace(&mut edits.committed, rebaked.or(snapshot)));
        Ok(true)
    }

    pub(super) fn require_paused(&self) -> RenderResult<()> {
        if self.is_original() {
            Err("Switch to Edited to make adjustments.".into())
        } else if self.preview.playing() {
            Err("Pause playback to edit.".into())
        } else {
            Ok(())
        }
    }

    pub(super) fn validate_edit(&mut self, graph: &Graph) -> RenderResult<()> {
        let graph = self.with_contact_graph(graph);
        super::validate_raster(&graph, &self.layers, self.preview.frame(), &mut self.scratch)
    }

    pub fn handle_pivot(&self) -> RenderResult<Option<Point>> {
        Ok(self.handle_pose()?.map(|(pivot, _)| pivot))
    }

    fn handle_pose(&self) -> RenderResult<Option<(Point, Transform)>> {
        if self.is_original() || self.preview.playing() {
            return Ok(None);
        }
        let Some(row) = self.selected_row() else {
            return Ok(None);
        };
        let graph = self.display_graph();
        let entries = graph.sample(self.seconds())?;
        let entry = entries[row];
        let parent = if entry.node.parent_space_target() {
            // X/Y are absolute in the hip parent's frame, not hip-local.
            self.selected_parent()
                .and_then(|hip| self.layers[hip].parent)
                .map_or(Transform::IDENTITY, |plant| entries[plant].world_transform)
        } else if entry.node.arm().is_some() {
            // Controller motion is translation-only. Its sampled linear basis
            // is exactly the inherited basis, including a parent's socket.
            entry.world_transform
        } else {
            self.selected_parent()
                .map_or(Transform::IDENTITY, |p| entries[p].world_transform)
        };
        // A controller's origin is the requested point, not the solved socket.
        Ok(Some((
            entry.world_transform.map_point(entry.node.pivot()),
            parent,
        )))
    }
}

pub fn project_handles(view: &ViewTransform, Point(x, y): Point) -> Option<Handles> {
    let [left, top, _, _] = view.image;
    Handles::new((left + view.scale * x, top + view.scale * y), view)
}

pub fn project_selection_handles(
    view: &ViewTransform,
    pivot: Point,
    arm_target: bool,
) -> Option<Handles> {
    project_handles(view, pivot).map(|handles| handles.translation_only(arm_target))
}
