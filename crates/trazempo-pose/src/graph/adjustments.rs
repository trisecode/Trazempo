use super::{Graph, GraphError, edits, keys::KeyEdit};
use crate::timeline::Channel;
use std::{collections::BTreeMap, sync::Arc};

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
        if self.node(id).is_none() {
            return Err(GraphError::Invalid(format!(
                "graph edit targets missing node '{id}'"
            )));
        }
        let property = match property {
            AdjustmentProperty::X => "x",
            AdjustmentProperty::Y => "y",
            AdjustmentProperty::Rotation => "rotation",
            AdjustmentProperty::Scale => "scale",
            AdjustmentProperty::Opacity => "opacity",
        };
        let mut nodes: BTreeMap<_, _> = self
            .edits
            .iter()
            .map(|(id, motion)| {
                let channels = [
                    ("x", &motion.x),
                    ("y", &motion.y),
                    ("rotation", &motion.rotation),
                    ("scale", &motion.scale),
                    ("opacity", &motion.opacity),
                ];
                let deltas: BTreeMap<_, _> = channels
                    .into_iter()
                    .filter_map(|(field, channel)| channel.as_ref().map(|c| (field, c)))
                    .collect();
                (id.as_str(), deltas)
            })
            .collect();
        let deltas = nodes.entry(id).or_default();
        let mut keys = deltas
            .get(property)
            .map_or_else(Vec::new, |channel| channel.keys().to_vec());
        if !edit.apply(&mut keys)? {
            return self.with_adjustments(self.adjustment_bytes());
        }
        let channel;
        if keys.is_empty() {
            deltas.remove(property);
            if deltas.is_empty() {
                nodes.remove(id);
            }
        } else {
            channel = Channel::new(keys).map_err(|message| GraphError::Invalid(message.into()))?;
            deltas.insert(property, &channel);
        }
        self.with_adjustments(Some(&edits::encode(nodes)?))
    }
}
