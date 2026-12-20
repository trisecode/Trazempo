use super::{DrawEntry, Graph, GraphError, Node, Object, edits, node_index};
use serde::{Deserialize, Deserializer, Serialize, de::value::StrDeserializer};
use std::sync::Arc;

/// A drawing preset, independent of motion and rig data.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ArtStyle {
    #[serde(deserialize_with = "deserialize_keyword")]
    pub preset: StylePreset,
    #[serde(default)]
    pub texture: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StylePreset {
    Cartoon,
    Anime,
    Minimal,
}

/// The authored paint category of a drawable shape.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PaintRole {
    Skin,
    Hair,
    Cloth,
    Metal,
    Detail,
    Ground,
    Prop,
    Background,
}

// Do not accept serde's externally tagged object form for JSON enum values.
fn deserialize_keyword<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<T, D::Error> {
    let value = String::deserialize(d)?;
    T::deserialize(StrDeserializer::new(&value))
}

pub(super) fn deserialize_paint_role<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<PaintRole>, D::Error> {
    deserialize_keyword(d).map(Some)
}

pub(super) fn validate(node: &Node) -> Result<(), GraphError> {
    if node.paint_role().is_some() && node.shape().is_none() {
        return Err(GraphError::Invalid(format!(
            "node '{}' paint_role requires a shape",
            node.id()
        )));
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Resolution {
    Pending(Option<usize>),
    Visiting,
    Resolved(Option<ArtStyle>),
}

pub(super) fn resolve(nodes: &[Node], draw_order: &[DrawEntry]) -> Arc<[Option<ArtStyle>]> {
    if !nodes.iter().any(|node| node.style().is_some()) {
        return Arc::default();
    }
    // Each node has at most one style predecessor; it need not draw first.
    let mut states = vec![Resolution::Resolved(None); nodes.len()];
    for entry in draw_order {
        let node = &nodes[entry.index];
        states[entry.index] = if let Some(style) = node.style() {
            Resolution::Resolved(Some(style))
        } else {
            let predecessor = match node.visual_link() {
                Some(id) => Some(node_index(nodes, id).expect("validated visual link")),
                None => entry.parent.map(|parent| draw_order[parent].index),
            };
            Resolution::Pending(predecessor)
        };
    }
    let mut path = Vec::new();
    for start in 0..nodes.len() {
        let mut next = Some(start);
        let style = loop {
            let Some(index) = next else { break None };
            match states[index] {
                Resolution::Resolved(style) => break style,
                // An ancestry edge can return to a visual link even though the
                // hierarchy and the visual links are each validated separately.
                Resolution::Visiting => break None,
                Resolution::Pending(predecessor) => {
                    states[index] = Resolution::Visiting;
                    path.push(index);
                    next = predecessor;
                }
            }
        };
        for index in path.drain(..) {
            states[index] = Resolution::Resolved(style);
        }
    }
    states
        .into_iter()
        .map(|state| match state {
            Resolution::Resolved(style) => style,
            _ => unreachable!("all style paths resolved"),
        })
        .collect()
}

impl Node {
    /// A skinned outline has no single rigid local material frame.
    pub fn has_deformation(&self) -> bool {
        self.deform.is_some()
    }

    /// The shape's explicit paint role; roles are not inherited.
    pub fn paint_role(&self) -> Option<PaintRole> {
        self.paint_role
    }

    /// This snapshot's explicit style on the node, without inheritance.
    pub fn style(&self) -> Option<ArtStyle> {
        self.style.as_ref().map(|Object(style)| *style)
    }
}

impl Graph {
    /// The first explicit style from this node, following its visual source
    /// instead of its parent when linked. An unknown ID or a path without an
    /// explicit style returns `None`, retaining the original appearance.
    pub fn effective_style(&self, id: &str) -> Option<ArtStyle> {
        if self.effective_styles.is_empty() {
            return None;
        }
        let index = node_index(&self.nodes, id)?;
        self.effective_styles[index]
    }

    /// Return a graph with this node's explicit style replaced or cleared.
    /// The receiver and its files, motion, and adjustment data are unchanged.
    pub fn with_style(&self, id: &str, style: Option<ArtStyle>) -> Result<Self, GraphError> {
        let index = node_index(&self.nodes, id).ok_or_else(|| {
            GraphError::Invalid(format!("graph edit targets missing node '{id}'"))
        })?;
        let mut snapshot = self.clone();
        if snapshot.set_style_at(index, style) {
            snapshot.refresh_styles();
        }
        Ok(snapshot)
    }

    /// Edit the sidecar's explicit style without changing the authored scene.
    /// `None` clears the node's explicit style so it can inherit. Setting the
    /// authored value removes the override, leaving other adjustments intact.
    pub fn with_style_adjustment(
        &self,
        id: &str,
        style: Option<ArtStyle>,
    ) -> Result<Self, GraphError> {
        let index = node_index(&self.nodes, id).ok_or_else(|| {
            GraphError::Invalid(format!("graph edit targets missing node '{id}'"))
        })?;
        let current = self.nodes[index].style();
        let authored = self.style_base.get(&index).copied().unwrap_or(current);
        let adjustment = (style != authored).then_some(style);
        if self.edits.get(id).and_then(|edit| edit.style) == adjustment {
            return if current == style {
                Ok(self.clone())
            } else {
                self.with_adjustments(self.adjustment_bytes())
            };
        }
        let bytes = edits::update_style(self.adjustment_bytes(), id, adjustment)?;
        self.with_adjustments(Some(&bytes))
    }

    pub(super) fn set_style_at(&mut self, index: usize, style: Option<ArtStyle>) -> bool {
        if self.nodes[index].style() == style {
            return false;
        }
        Arc::make_mut(&mut self.nodes)[index].style = style.map(Object);
        true
    }

    pub(super) fn refresh_styles(&mut self) {
        self.effective_styles = resolve(&self.nodes, &self.draw_order);
    }
}
