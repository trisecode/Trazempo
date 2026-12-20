use super::{Graph, GraphError, Node, Object, Transform, node_index};
use crate::Point;
use serde::{Deserialize, Deserializer, Serialize};
use std::sync::Arc;

const MAX_TURNS: usize = 256;

/// The authored profile and half turns of a regular group.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Facing {
    pub initial: Direction,
    #[serde(deserialize_with = "turn_objects")]
    pub turns: Vec<Turn>,
}

/// The direction of a body profile, independent of its movement or eye target.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", try_from = "String")]
pub enum Direction {
    Left,
    Right,
}

impl TryFrom<String> for Direction {
    type Error = &'static str;

    fn try_from(direction: String) -> Result<Self, Self::Error> {
        match direction.as_str() {
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            _ => Err("direction must be left or right"),
        }
    }
}

/// One reversal of profile; start and duration are in scene seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    pub start: f64,
    pub duration: f64,
    pub support: Support,
}

/// The supporting foot at the start of a half turn.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", try_from = "String")]
pub enum Support {
    Near,
    Far,
}

impl TryFrom<String> for Support {
    type Error = &'static str;

    fn try_from(support: String) -> Result<Self, Self::Error> {
        match support.as_str() {
            "near" => Ok(Self::Near),
            "far" => Ok(Self::Far),
            _ => Err("support must be near or far"),
        }
    }
}

fn turn_objects<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Turn>, D::Error> {
    Vec::<Object<Turn>>::deserialize(d)
        .map(|objects| objects.into_iter().map(|Object(turn)| turn).collect())
}

impl Facing {
    /// Resolve the destination profile at the midpoint, even on a direct seek.
    pub(super) fn direction_at(&self, seconds: f64) -> Direction {
        let passed = self
            .turns
            .partition_point(|turn| seconds >= turn.start + turn.duration / 2.);
        match (self.initial, passed % 2) {
            (Direction::Left, 0) | (Direction::Right, 1) => Direction::Left,
            _ => Direction::Right,
        }
    }

    /// Local orientation hook: the base motion (including translation) acts on
    /// this frame, keeping the already translated group pivot fixed.
    pub(super) fn profile_transform(&self, seconds: f64, Point(px, _): Point) -> Option<Transform> {
        (self.direction_at(seconds) == Direction::Left).then_some(Transform {
            tx: 2. * px,
            ..Transform::REFLECT_X
        })
    }
}

fn invalid(node: &Node, message: &str) -> GraphError {
    GraphError::Invalid(format!("node '{}' facing {message}", node.id()))
}

pub(super) fn validate(node: &Node, facing: Option<&Facing>, duration: f64) -> Result<(), GraphError> {
    match facing {
        Some(facing) => validate_override(node, Some(facing), duration),
        None => Ok(()),
    }
}

pub(super) fn validate_override(
    node: &Node,
    facing: Option<&Facing>,
    duration: f64,
) -> Result<(), GraphError> {
    if node.shape().is_some()
        || node.arm().is_some()
        || node.socket().is_some()
        || node.visual_link().is_some()
    {
        return Err(invalid(node, "requires a regular group"));
    }
    let Some(facing) = facing else {
        return Ok(());
    };
    if facing.turns.len() > MAX_TURNS {
        return Err(invalid(node, "supports at most 256 turns"));
    }
    let mut previous_end = 0.;
    for turn in &facing.turns {
        let end = turn.start + turn.duration;
        if !(0. <= turn.start && turn.start < end && end <= duration) {
            return Err(invalid(
                node,
                "turn must have positive duration and fit in the scene",
            ));
        }
        if turn.start < previous_end {
            return Err(invalid(node, "turns must be ordered and cannot overlap"));
        }
        previous_end = end;
    }
    Ok(())
}

impl Graph {
    /// Replace a regular group's authored facing in a new validated snapshot.
    /// `None` removes the field; existing node IDs, adjustments and contacts
    /// are kept. The graph does not write the authored project to disk.
    pub fn with_facing(&self, id: &str, facing: Option<Facing>) -> Result<Self, GraphError> {
        let index = node_index(&self.nodes, id)
            .ok_or_else(|| GraphError::Invalid(format!("missing node '{id}'")))?;
        let node = &self.nodes[index];
        validate(node, facing.as_ref(), self.duration)?;
        let mut snapshot = self.clone();
        snapshot.set_facing_at(index, facing.map(Arc::new));
        Ok(snapshot)
    }

    /// Write a facing override into a new adjustment snapshot without touching the scene.
    /// `None` selects implicit right, even if the source group has an authored facing.
    pub fn with_facing_adjustment(
        &self,
        id: &str,
        facing: Option<Facing>,
    ) -> Result<Self, GraphError> {
        let index = node_index(&self.nodes, id)
            .ok_or_else(|| GraphError::Invalid(format!("missing node '{id}'")))?;
        let node = &self.nodes[index];
        validate_override(node, facing.as_ref(), self.duration)?;
        if node.facing() == facing.as_ref() {
            return Ok(self.clone());
        }
        let source = self
            .facing_base
            .get(&index)
            .map_or_else(|| node.facing(), Option::as_deref);
        let adjustment = (facing.as_ref() != source).then_some(facing);
        let bytes = super::edits::update_facing(self.adjustment_bytes(), id, adjustment)?;
        self.with_adjustments(Some(&bytes))
    }

    pub(super) fn set_facing_at(&mut self, index: usize, facing: Option<Arc<Facing>>) {
        if self.nodes[index].facing() != facing.as_deref() {
            Arc::make_mut(&mut self.nodes)[index].facing = facing.map(Object);
        }
    }
}
