//! Native inspector actions for SDK profile characters. Graph v3 stores the
//! expanded nodes, not the Python template or its semantic role map.
use super::{
    Workspace,
    properties::{Property, value_at, with_value},
};
use trazempo_pose::graph::{Graph, Node, Socket};
use trazempo_viewer::RenderResult;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharacterScope {
    LocalOverrides,
    ReadOnlyTemplate,
}

#[derive(Clone, Copy, Debug)]
pub struct CharacterSelection<'a> {
    pub root_id: &'a str,
    pub scope: CharacterScope,
    /// Local uniform scales. Head is relative to the torso; torso also scales
    /// the attached arms and head, but not the hip or legs.
    pub head_scale: f64,
    pub torso_scale: f64,
    /// Local keyed visibility, independent of layer flags. `None` if the
    /// painter doesn't provide both standard pocket details.
    pub pocket_visible: Option<bool>,
}

/// A detached sample of the profile's body pose channels, in their native
/// controller spaces. It does not carry root placement, scale, or appearance.
#[derive(Clone, Debug)]
pub struct CharacterPose(Vec<f64>);

#[derive(Clone, Copy)]
enum Kind {
    Group,
    Joint(Socket),
    Arm,
    Leg,
    Art,
}

impl Kind {
    fn matches(self, node: &Node) -> bool {
        let plain = node.arm().is_none() && node.socket().is_none();
        match self {
            Self::Group => plain && node.shape().is_none(),
            Self::Joint(socket) => {
                node.shape().is_none() && node.arm().is_none() && node.socket() == Some(socket)
            }
            Self::Arm | Self::Leg => {
                node.arm().is_some()
                    && node.socket().is_none()
                    && node.parent_space_target() == matches!(self, Self::Leg)
            }
            Self::Art => plain && node.shape().is_some(),
        }
    }
}

use Kind::{Arm, Art, Group, Joint, Leg};
use Property::{Opacity, Rotation, Scale, X, Y};
use Socket::{Forearm, Upper, Wrist};

const XY: &[Property] = &[X, Y];
const ROT: &[Property] = &[Rotation];
const TRANSFORM: &[Property] = &[X, Y, Rotation];
type Role = (&'static str, &'static str, Kind, &'static [Property]);
const CORE: &[Role] = &[
    ("hip", "", Group, TRANSFORM),
    ("torso", "hip", Group, ROT),
    ("head", "torso", Group, ROT),
    ("face", "head", Group, &[]),
];
// A parent ID starting with '_' is on the same side as its child.
const LIMBS: &[Role] = &[
    ("shoulder", "torso", Group, TRANSFORM),
    ("arm", "_shoulder", Arm, XY),
    ("elbow", "_arm", Joint(Forearm), &[]),
    ("hand", "_arm", Joint(Wrist), ROT),
    ("palm", "_hand", Group, &[]),
    ("leg", "hip", Leg, XY),
    ("root", "_leg", Joint(Upper), &[]),
    ("knee", "_leg", Joint(Forearm), &[]),
    ("boot", "_leg", Joint(Wrist), ROT),
    ("heel", "_boot", Group, &[]),
    ("toe", "_boot", Group, &[]),
];

struct Rig<'a> {
    graph: &'a Graph,
    root: &'a str,
}

type PoseChannels<'a> = Vec<(&'a str, Property)>;

impl<'a> Rig<'a> {
    fn id(&self, local: &str) -> String {
        format!("{}--{local}", self.root)
    }

    fn control(&self, local: &str, parent: &str, kind: Kind) -> RenderResult<&'a str> {
        let node = self
            .graph
            .node(&self.id(local))
            .ok_or_else(|| format!("Character '{}' is missing control '{local}'.", self.root))?;
        let expected = if parent.is_empty() {
            self.root.to_owned()
        } else {
            self.id(parent)
        };
        if !kind.matches(node) || node.parent() != Some(expected.as_str()) {
            return Err(
                format!("Character '{}' has incompatible control '{local}'.", self.root).into(),
            );
        }
        Ok(node.id())
    }

    fn channels(&self) -> RenderResult<PoseChannels<'a>> {
        let mut channels = Vec::new();
        for &(local, parent, kind, properties) in CORE {
            let id = self.control(local, parent, kind)?;
            channels.extend(properties.iter().map(|&property| (id, property)));
        }
        for side in ["near", "far"] {
            for &(local, parent, kind, properties) in LIMBS {
                let id = if parent.starts_with('_') {
                    self.control(&format!("{side}_{local}"), &format!("{side}{parent}"), kind)?
                } else {
                    self.control(&format!("{side}_{local}"), parent, kind)?
                };
                channels.extend(properties.iter().map(|&property| (id, property)));
            }
        }
        Ok(channels)
    }

    fn pocket(&self) -> RenderResult<[&'a str; 2]> {
        Ok([
            self.control("map-pocket", "torso", Art)?,
            self.control("pocket-stitch", "torso", Art)?,
        ])
    }
}

impl<'a> Workspace<'a> {
    fn character_rig(&self) -> RenderResult<(Rig<'a>, usize)> {
        let no_instance = "Select a T3 profile character instance.";
        let mut row = self.selected_row().ok_or(no_instance)?;
        let namespace_of = |id: &'a str| id.split_once("--").map(|(prefix, _)| prefix);
        let id = self.layers[row].id;
        let root = namespace_of(id).unwrap_or(id);
        if !root.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
            return Err(no_instance.into());
        }
        while self.layers[row].id != root {
            if namespace_of(self.layers[row].id) != Some(root) {
                return Err(no_instance.into());
            }
            row = self.layers[row].parent.ok_or(no_instance)?;
        }
        let rig = Rig {
            graph: self.graph,
            root,
        };
        if !self.layers[row].effective.selectable()
            || !self.graph.node(root).is_some_and(|node| Group.matches(node))
            || self.graph.node(&rig.id("hip")).is_none()
        {
            return Err(no_instance.into());
        }
        Ok((rig, row))
    }

    /// Inspect the selected instance, even when selection is on its artwork.
    pub fn character_selection(&self) -> Option<CharacterSelection<'a>> {
        let (rig, _) = self.character_rig().ok()?;
        rig.channels().ok()?;
        let graph = self.current_graph();
        let time = self.key_time(self.preview.frame());
        let value = |id, property| value_at(graph, id, time, property);
        Some(CharacterSelection {
            root_id: rig.root,
            scope: if self.is_original() {
                CharacterScope::ReadOnlyTemplate
            } else {
                CharacterScope::LocalOverrides
            },
            head_scale: value(&rig.id("head"), Scale),
            torso_scale: value(&rig.id("torso"), Scale),
            pocket_visible: rig
                .pocket()
                .ok()
                .map(|ids| ids.into_iter().any(|id| value(id, Opacity) > 0.)),
        })
    }

    /// Promote the existing selection to its instance root, without changing it on failure.
    pub fn select_character_instance(&mut self) -> bool {
        let Ok((rig, row)) = self.character_rig() else {
            return false;
        };
        if rig.channels().is_err() {
            return false;
        }
        self.select_row(row);
        true
    }

    /// Set either or both absolute local scales at the current frame (`None` leaves a scale alone).
    pub fn set_character_proportions(
        &mut self,
        head_scale: Option<f64>,
        torso_scale: Option<f64>,
    ) -> RenderResult<bool> {
        self.require_character_edit()?;
        let (rig, _) = self.character_rig()?;
        rig.channels()?;
        let mut changes = Vec::new();
        for (local, parent, value) in [("head", "torso", head_scale), ("torso", "hip", torso_scale)]
        {
            if let Some(value) = value {
                if value <= 0. {
                    return Err("Character scales must be greater than zero.".into());
                }
                changes.push((rig.control(local, parent, Group)?, Scale, value));
            }
        }
        self.apply_character_values(changes)
    }

    /// Key both standard pocket detail opacities, not the editor's layer flags.
    pub fn set_character_pocket_visible(&mut self, visible: bool) -> RenderResult<bool> {
        self.require_character_edit()?;
        let (rig, _) = self.character_rig()?;
        rig.channels()?;
        let opacity = if visible { 1. } else { 0. };
        self.apply_character_values(rig.pocket()?.map(|id| (id, Opacity, opacity)))
    }

    /// Capture the displayed pose while paused, including generated-only comparison.
    pub fn capture_character_pose(&self) -> RenderResult<CharacterPose> {
        if self.preview.playing() {
            return Err("Pause playback to capture a pose.".into());
        }
        if self.dragging() {
            return Err("Finish or cancel the drag before capturing a pose.".into());
        }
        let (rig, _) = self.character_rig()?;
        let graph = self.current_graph();
        let time = self.key_time(self.preview.frame());
        Ok(CharacterPose(
            rig.channels()?
                .into_iter()
                .map(|(id, property)| value_at(graph, id, time, property))
                .collect(),
        ))
    }

    /// Apply to the selected compatible profile at the current frame. Like
    /// other local keys, these interpolate with adjacent keys; this is not retargeting.
    pub fn apply_character_pose(&mut self, pose: &CharacterPose) -> RenderResult<bool> {
        self.require_character_edit()?;
        let (rig, _) = self.character_rig()?;
        let channels = rig.channels()?;
        self.apply_character_values(
            channels
                .into_iter()
                .zip(&pose.0)
                .map(|((id, property), &value)| (id, property, value)),
        )
    }

    fn require_character_edit(&self) -> RenderResult<()> {
        self.require_paused()?;
        if self.dragging() {
            return Err("Finish or cancel the drag before editing a character.".into());
        }
        Ok(())
    }

    fn apply_character_values(
        &mut self,
        changes: impl IntoIterator<Item = (&'a str, Property, f64)>,
    ) -> RenderResult<bool> {
        let base = self.committed_graph();
        let seconds = self.seconds();
        let mut candidate = None;
        for (id, property, value) in changes {
            if !self
                .layers
                .iter()
                .any(|layer| layer.id == id && layer.effective.selectable())
            {
                return Err(format!("Character control '{id}' is hidden or locked.").into());
            }
            if let Some(next) = with_value(
                candidate.as_ref().unwrap_or(base),
                id,
                seconds,
                property,
                value,
            )? {
                candidate = Some(next);
            }
        }
        let Some(candidate) = candidate else {
            return Ok(false);
        };
        self.validate_edit(&candidate)?;
        self.edits.commit(candidate);
        Ok(true)
    }
}
