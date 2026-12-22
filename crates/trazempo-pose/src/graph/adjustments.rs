use super::{
    Geometry, Graph, GraphError, Object, PathCommand, Socket, arm, edits, facing,
    keys::{Change, KeyEdit},
    node_index, shapes::validate_path, visual_link,
};
use crate::timeline::Channel;
use std::{collections::BTreeMap, ops::Range, sync::Arc};

/// A property with an additive manual adjustment track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdjustmentProperty {
    X,
    Y,
    Rotation,
    Scale,
    Opacity,
}

impl Graph {
    /// Exact validated sidecar bytes, or `None` if this graph has no sidecar.
    pub fn adjustment_bytes(&self) -> Option<&[u8]> {
        self.adjustment_bytes.as_deref()
    }

    /// Replace all prior adjustments with the supplied v3 sidecar. `None`
    /// removes them. The receiver and the filesystem are unchanged.
    pub fn with_adjustments(&self, bytes: Option<&[u8]>) -> Result<Self, GraphError> {
        let edits = bytes.map(edits::parse).transpose()?.unwrap_or_default();
        let mut unclaimed_facing = (*self.facing_base).clone();
        let mut facing_base = BTreeMap::new();
        let mut unclaimed_styles = (*self.style_base).clone();
        let mut style_base = BTreeMap::new();
        let mut style_changed = false;
        let mut snapshot = self.clone();
        for (id, edit) in &edits {
            if let Some(path) = &edit.wrist_path {
                self.validate_wrist_path(id, path)?;
            }
            let Some(index) = node_index(&self.nodes, id) else {
                continue;
            };
            let node = &self.nodes[index];
            // A style-only row, unlike a pose edit, may target a visual link.
            if edit.style.is_none() || edit.facing.is_some() || !edit.deltas.is_empty() {
                visual_link::validate_adjustment(node)?;
            }
            if node.arm().is_some() {
                arm::validate_motion(id, &edit.deltas)?;
            }
            if let Some(facing) = &edit.facing {
                facing::validate_override(node, facing.as_ref(), self.duration)?;
                let original = unclaimed_facing.remove(&index).unwrap_or_else(|| {
                    node.facing.as_ref().map(|Object(facing)| Arc::clone(facing))
                });
                if original.as_deref() != facing.as_ref() {
                    facing_base.insert(index, original);
                }
                if node.facing() != facing.as_ref() {
                    snapshot.set_facing_at(index, facing.clone().map(Arc::new));
                }
            }
            if let Some(style) = edit.style {
                let original = unclaimed_styles
                    .remove(&index)
                    .unwrap_or_else(|| node.style());
                style_base.insert(index, original);
                style_changed |= snapshot.set_style_at(index, style);
            }
        }
        // Restore only the overridden fields, not entire nodes: a runtime
        // bake may have independently changed these nodes or their descendants.
        for (index, original) in unclaimed_facing {
            snapshot.set_facing_at(index, original);
        }
        for (index, original) in unclaimed_styles {
            style_changed |= snapshot.set_style_at(index, original);
        }
        if style_changed {
            snapshot.refresh_styles();
        }
        snapshot.facing_base = Arc::new(facing_base);
        snapshot.style_base = Arc::new(style_base);
        snapshot.adjustment_bytes = bytes.map(Arc::from);
        snapshot.edits = Arc::new(edits);
        Ok(snapshot)
    }

    /// Whether this node is a replaceable, instance-local wrist path.
    pub fn is_wrist_path(&self, id: &str) -> bool {
        let Some(node) = self.node(id) else { return false };
        node.deform.is_none()
            && node.visual_link().is_none()
            && matches!(node.shape().map(|s| s.geometry()), Some(Geometry::Path { .. }))
            && node.parent().and_then(|id| self.node(id)).is_some_and(|wrist| {
                wrist.socket() == Some(Socket::Wrist)
                    && wrist.visual_link().is_none()
                    && wrist.parent().and_then(|id| self.node(id)).is_some_and(|arm| {
                        arm.arm().is_some() && !arm.parent_space_target()
                    })
            })
    }

    /// The one local-frame interval currently overriding this drawing.
    pub fn wrist_path_interval(&self, id: &str) -> Option<Range<u32>> {
        let path = self.edits.get(id)?.wrist_path.as_ref()?;
        Some(path.start..path.end)
    }

    /// Replace the path command array on one wrist drawing for `[start, end)`.
    /// Paint, rig, transforms, and any other adjustment are preserved.
    pub fn with_wrist_path(
        &self,
        id: &str,
        frames: Range<u32>,
        commands: Vec<PathCommand>,
    ) -> Result<Self, GraphError> {
        let path = edits::WristPath { start: frames.start, end: frames.end, commands };
        if self.edits.get(id).and_then(|edit| edit.wrist_path.as_ref()) == Some(&path) {
            return Ok(self.clone());
        }
        self.validate_wrist_path(id, &path)?;
        let bytes = edits::update_wrist_path(self.adjustment_bytes(), id, path)?;
        self.with_adjustments(Some(&bytes))
    }

    fn validate_wrist_path(&self, id: &str, path: &edits::WristPath) -> Result<(), GraphError> {
        let invalid = |message| GraphError::Invalid(format!("node '{id}' wrist path: {message}"));
        if !self.is_wrist_path(id) {
            return Err(invalid("expected a path directly under an arm wrist"));
        }
        // Validate the last included exposure, matching the renderers' sample grid.
        if path.start >= path.end || f64::from(path.end - 1) / f64::from(self.fps()) >= self.duration() {
            return Err(invalid("expected 0 <= start < end within the shot"));
        }
        validate_path(&path.commands).map_err(invalid)
    }

    /// Insert or replace one additive delta key on an existing node.
    /// A replacement at exactly the same normalized time keeps its curve;
    /// a new key uses linear interpolation. No files are read or written.
    pub fn with_adjustment_key(
        &self,
        id: &str,
        property: AdjustmentProperty,
        time: f64,
        delta: f64,
    ) -> Result<Self, GraphError> {
        self.edit_adjustment_key(id, property, KeyEdit::Upsert(time, delta))
    }

    pub(super) fn edit_adjustment_key(
        &self,
        id: &str,
        property: AdjustmentProperty,
        edit: KeyEdit,
    ) -> Result<Self, GraphError> {
        let node = self.node(id).ok_or_else(|| {
            GraphError::Invalid(format!("graph edit targets missing node '{id}'"))
        })?;
        visual_link::validate_adjustment(node)?;
        let motion = self.edit_motion(id);
        let (field, channel) = match property {
            AdjustmentProperty::X => ("x", motion.and_then(|m| m.x.as_ref())),
            AdjustmentProperty::Y => ("y", motion.and_then(|m| m.y.as_ref())),
            AdjustmentProperty::Rotation => ("rotation", motion.and_then(|m| m.rotation.as_ref())),
            AdjustmentProperty::Scale => ("scale", motion.and_then(|m| m.scale.as_ref())),
            AdjustmentProperty::Opacity => ("opacity", motion.and_then(|m| m.opacity.as_ref())),
        };
        let mut keys = channel.map_or_else(Vec::new, |channel| channel.keys().to_vec());
        let change = edit.apply(&mut keys)?;
        if let Change::Unchanged = change {
            return self.with_adjustments(self.adjustment_bytes());
        }
        let channel = (!keys.is_empty())
            .then(|| Channel::new(keys))
            .transpose()
            .map_err(|message| GraphError::Invalid(message.into()))?;
        let bytes = edits::update(self.adjustment_bytes(), id, field, channel.as_ref(), change)?;
        self.with_adjustments(Some(&bytes))
    }
}
