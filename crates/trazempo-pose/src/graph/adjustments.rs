use super::{
    arm, edits,
    keys::{Change, KeyEdit},
    visual_link, Graph, GraphError,
};
use crate::timeline::Channel;
use std::sync::Arc;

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

    /// Build a graph with the supplied v3 sidecar, or no adjustments for `None`.
    /// The receiver and the filesystem are unchanged.
    pub fn with_adjustments(&self, bytes: Option<&[u8]>) -> Result<Self, GraphError> {
        let edits = bytes.map(edits::parse).transpose()?.unwrap_or_default();
        for (id, motion) in &edits {
            if let Some(node) = self.node(id) {
                visual_link::validate_adjustment(node)?;
                if node.arm().is_some() {
                    arm::validate_motion(id, motion)?;
                }
            }
        }
        Ok(Self {
            canvas: self.canvas,
            duration: self.duration,
            fps: self.fps,
            nodes: Arc::clone(&self.nodes),
            draw_order: self.draw_order.clone(),
            edits,
            adjustment_bytes: bytes.map(<[u8]>::to_vec),
        })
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
