use super::{ArmSample, Graph, GraphError, Node, Object, Shape, visual_link};
use crate::{
    timeline::{Channel, Curve},
    Point,
};
use serde::{de, Deserialize, Deserializer};
use std::{
    borrow::Cow,
    collections::{BTreeMap, btree_map::Entry},
};

const MAX_KEYS: usize = 256;
const PIXELS: f64 = 10_000.;
const DEGREES: f64 = 3_600.;
const BEZIER_Y: f64 = 10.;

/// Optional per-node channels with keys in normalized scene time.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct NodeMotion {
    #[serde(default, deserialize_with = "present")]
    pub x: Option<Channel<f64>>,
    #[serde(default, deserialize_with = "present")]
    pub y: Option<Channel<f64>>,
    #[serde(default, deserialize_with = "present")]
    pub rotation: Option<Channel<f64>>,
    #[serde(default, deserialize_with = "present")]
    pub scale: Option<Channel<f64>>,
    #[serde(default, deserialize_with = "present")]
    pub opacity: Option<Channel<f64>>,
}

// An optional field can be omitted, but an explicit value must have the right type.
pub(super) fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

pub(super) fn deserialize_pivot<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<Point>, D::Error> {
    let pivot = Point::deserialize(d)?;
    if !pivot.0.is_finite() || !pivot.1.is_finite() {
        return Err(de::Error::custom("pivot coordinates must be finite"));
    }
    Ok(Some(pivot))
}

pub(super) fn validate(node: &Node) -> Result<(), GraphError> {
    let Point(px, py) = node.pivot();
    if ![px, py]
        .into_iter()
        .all(|v| (-PIXELS..=PIXELS).contains(&v))
    {
        return Err(GraphError::Invalid(format!(
            "node '{}' pivot coordinates must be within ±{PIXELS}",
            node.id()
        )));
    }
    if let Some(field) = node
        .motion()
        .and_then(|motion| motion.invalid_channel(false))
    {
        return Err(GraphError::Invalid(format!(
            "node '{}' motion '{field}' exceeds supported limits",
            node.id()
        )));
    }
    Ok(())
}

impl NodeMotion {
    pub(super) fn is_empty(&self) -> bool {
        [&self.x, &self.y, &self.rotation, &self.scale, &self.opacity]
            .into_iter()
            .all(Option::is_none)
    }

    pub(super) fn invalid_channel(&self, is_delta: bool) -> Option<&'static str> {
        for (field, channel, min, max) in [
            ("x", &self.x, -PIXELS, PIXELS),
            ("y", &self.y, -PIXELS, PIXELS),
            ("rotation", &self.rotation, -DEGREES, DEGREES),
            ("scale", &self.scale, 0., PIXELS),
            ("opacity", &self.opacity, 0., 1.),
        ] {
            let range = (if is_delta { -max } else { min })..=max;
            if let Some(channel) = channel {
                let keys = channel.keys();
                if keys.len() > MAX_KEYS
                    || keys.iter().any(|key| {
                        !range.contains(&key.1)
                            || matches!(key.2, Curve::Bezier([_, y1, _, y2])
                        if y1.abs() > BEZIER_Y || y2.abs() > BEZIER_Y)
                    })
                {
                    return Some(field);
                }
            }
        }
        None
    }
}

/// An affine transform in row order with an implicit final row `[0, 0, 1]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub xx: f64,
    pub xy: f64,
    pub tx: f64,
    pub yx: f64,
    pub yy: f64,
    pub ty: f64,
}

impl Transform {
    pub const IDENTITY: Self = Self {
        xx: 1.,
        xy: 0.,
        tx: 0.,
        yx: 0.,
        yy: 1.,
        ty: 0.,
    };

    pub(super) const REFLECT_X: Self = Self {
        xx: -1.,
        ..Self::IDENTITY
    };

    pub fn map_point(self, Point(x, y): Point) -> Point {
        Point(
            self.xx * x + self.xy * y + self.tx,
            self.yx * x + self.yy * y + self.ty,
        )
    }

    /// Apply the child matrix first, then the parent (`self`).
    pub(super) fn compose(self, child: Self) -> Self {
        let Point(tx, ty) = self.map_point(Point(child.tx, child.ty));
        Self {
            xx: self.xx * child.xx + self.xy * child.yx,
            xy: self.xx * child.xy + self.xy * child.yy,
            tx,
            yx: self.yx * child.xx + self.yy * child.yx,
            yy: self.yx * child.xy + self.yy * child.yy,
            ty,
        }
    }

    // Express the target origin and the parent-space basis in this frame.
    pub(super) fn relative_translation(self, target: Self) -> Option<Self> {
        let (dx, dy) = (target.tx - self.tx, target.ty - self.ty);
        let local = if self.xx == self.yy && self.xy == -self.yx {
            // Keep the legacy arithmetic for uniform scale and rotation.
            let scale = self.xx.hypot(self.yx);
            let (cos, sin) = (self.xx / scale, self.yx / scale);
            Self {
                xx: cos / scale,
                xy: sin / scale,
                tx: (cos * dx + sin * dy) / scale,
                yx: -sin / scale,
                yy: cos / scale,
                ty: (-sin * dx + cos * dy) / scale,
            }
        } else {
            let ([a, b, c, d], scale) = self.normalized_basis();
            let det = a * d - b * c;
            let (xx, xy, yx, yy) = (d / det, -b / det, -c / det, a / det);
            Self {
                xx: xx / scale,
                xy: xy / scale,
                tx: (xx * dx + xy * dy) / scale,
                yx: yx / scale,
                yy: yy / scale,
                ty: (yx * dx + yy * dy) / scale,
            }
        };
        [local.xx, local.xy, local.tx, local.yx, local.yy, local.ty]
            .into_iter()
            .all(f64::is_finite)
            .then_some(local)
    }

    pub(super) fn reverses_handedness(self) -> bool {
        let ([a, b, c, d], _) = self.normalized_basis();
        a * d - b * c < 0.
    }

    // Normalize before taking a determinant so a valid reflection cannot round
    // down to zero handedness when both axes have a very small uniform scale.
    fn normalized_basis(self) -> ([f64; 4], f64) {
        let basis = [self.xx, self.xy, self.yx, self.yy];
        let scale = basis.into_iter().map(f64::abs).fold(0., f64::max);
        (basis.map(|value| value / scale), scale)
    }

    pub(super) fn fits_f32(self) -> bool {
        [self.xx, self.xy, self.tx, self.yx, self.yy, self.ty]
            .into_iter()
            .all(|v| v.abs() <= f64::from(f32::MAX))
    }
}

impl NodeMotion {
    fn sample(
        base: Option<&Self>,
        deltas: Option<&Self>,
        Point(px, py): Point,
        progress: f64,
    ) -> (Transform, f64) {
        if base.is_none() && deltas.is_none() {
            return (Transform::IDENTITY, 1.);
        }
        let sample = |track: fn(&Self) -> &Option<Channel<f64>>, default| {
            let channel = |motion| track(motion).as_ref();
            let base = base
                .and_then(channel)
                .map_or(default, |c| c.sample(progress));
            deltas
                .and_then(channel)
                .map_or(base, |c| base + c.sample(progress))
        };
        let (sin, cos) = sample(|m| &m.rotation, 0.).to_radians().sin_cos();
        let scale = sample(|m| &m.scale, 1.).max(0.);
        let (s, c) = (sin * scale, cos * scale);
        // T(translation) * T(pivot) * R(rotation) * S(scale) * T(-pivot).
        let local = Transform {
            xx: c,
            xy: -s,
            tx: sample(|m| &m.x, 0.) + (1. - c) * px + s * py,
            yx: s,
            yy: c,
            ty: sample(|m| &m.y, 0.) + (1. - c) * py - s * px,
        };
        (local, sample(|m| &m.opacity, 1.).clamp(0., 1.))
    }
}

/// A node's sampled properties, with local values for nested drawing and
/// composed values for drawing directly in scene coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampledNode<'a> {
    pub node: &'a Node,
    /// Root depth is zero; each child adds one level.
    pub depth: usize,
    pub local_transform: Transform,
    pub world_transform: Transform,
    pub local_opacity: f64,
    pub world_opacity: f64,
}

struct SolvedArm {
    sample: ArmSample,
    stretch: f64,
    local_transform: Transform,
    plant_transform: Option<Transform>,
}

impl SolvedArm {
    fn frame_sample(&self) -> ArmSample {
        let mut sample = self.sample;
        if self.plant_transform.is_some_and(Transform::reverses_handedness) {
            // The public joints are in plant space. Socket offsets and path
            // anchors must instead use the reflected basis of the arm node.
            sample.target[0] = -sample.target[0];
            sample.joints.shoulder[0] = -sample.joints.shoulder[0];
            sample.joints.elbow[0] = -sample.joints.elbow[0];
            sample.joints.wrist[0] = -sample.joints.wrist[0];
        }
        sample
    }
}

impl Graph {
    /// Sample just this node's shape, borrowing static geometry and owning a
    /// deformed path. Does not sample the forest. Use the same seconds as
    /// `sample` and apply the node's sampled transform to the result as usual.
    pub fn sample_shape(
        &self,
        id: &str,
        seconds: f64,
    ) -> Result<Option<Cow<'_, Shape>>, GraphError> {
        let progress = self.sample_progress(seconds)?;
        let node = self.node(id);
        if let Some(node) = node {
            if let Some(Object(deform)) = &node.deform {
                let parent = self.node(node.parent().unwrap()).expect("validated deform parent");
                let source = visual_link::source(parent, &self.nodes);
                let target = self.sample_local_motion(source, seconds, progress).0;
                let arm = self
                    .sample_arm_node(source, seconds, progress, target)?
                    .expect("deform requires an arm parent");
                let shape = node.shape().expect("deform requires a path shape");
                return Ok(Some(Cow::Owned(deform.sample(
                    shape,
                    arm.frame_sample(),
                    arm.stretch,
                ))));
            }
        }
        let Some(shape) = node.and_then(Node::shape) else {
            return Ok(None);
        };
        if let Some(path) = self.edits.get(id).and_then(|edit| edit.wrist_path.as_ref()) {
            let fps = f64::from(self.fps());
            if (f64::from(path.start) / fps..f64::from(path.end) / fps).contains(&seconds) {
                return Ok(Some(Cow::Owned(shape.with_path_commands(path.commands.clone()))));
            }
        }
        Ok(Some(Cow::Borrowed(shape)))
    }

    /// Sample one arm in its parent frame (its inherited socket frame, if any).
    /// With `parent_space_target`, the solve frame is the parent's parent,
    /// or the scene if the parent is a root. Returns `None` for a missing arm.
    pub fn sample_arm(&self, id: &str, seconds: f64) -> Result<Option<ArmSample>, GraphError> {
        let progress = self.sample_progress(seconds)?;
        let Some(node) = self.node(id).filter(|node| node.arm().is_some()) else {
            return Ok(None);
        };
        let target = self.sample_local_motion(node, seconds, progress).0;
        Ok(self.sample_arm_node(node, seconds, progress, target)?.map(|arm| arm.sample))
    }

    fn sample_arm_node(
        &self,
        node: &Node,
        seconds: f64,
        progress: f64,
        target: Transform,
    ) -> Result<Option<SolvedArm>, GraphError> {
        let (local_transform, hip, target, plant_transform) = if node.parent_space_target() {
            let hip = self.node(node.parent().unwrap()).expect("validated hip");
            let hip = self
                .sample_local_motion(visual_link::source(hip, &self.nodes), seconds, progress)
                .0;
            let local = hip.relative_translation(target).ok_or_else(|| {
                GraphError::Invalid(format!(
                    "node '{}' parent_space_target requires a representable inverse hip transform",
                    node.id()
                ))
            })?;
            let (local, plant) = if hip.reverses_handedness() {
                // Preserve the planted origin without cancelling the profile of
                // its attached artwork when bypassing the hip transform.
                (
                    local.compose(Transform::REFLECT_X),
                    target.compose(Transform::REFLECT_X),
                )
            } else {
                (local, target)
            };
            let solve_hip = self.turn_solve_hip(node, seconds, hip);
            (local, Some(solve_hip), target, Some(plant))
        } else {
            let target = self.contact_target(node, seconds, progress, target);
            (target, None, target, None)
        };
        Ok(node
            .sample_arm(target, hip)?
            .map(|(mut sample, stretch)| {
                self.turn_joint_projection(node, seconds, &mut sample);
                SolvedArm {
                    sample,
                    stretch,
                    local_transform,
                    plant_transform,
                }
            }))
    }

    /// Sample in draw order, independently of earlier samples. Finite seconds
    /// outside the scene hold its endpoints; unrepresentable arm poses or world
    /// matrices fail the entire sample before data is returned to the renderer.
    pub fn sample(&self, seconds: f64) -> Result<Vec<SampledNode<'_>>, GraphError> {
        let progress = self.sample_progress(seconds)?;
        let mut sampled: Vec<SampledNode<'_>> = Vec::with_capacity(self.draw_order.len());
        let mut arms = BTreeMap::new();
        for entry in self.draw_order.iter() {
            let node = &self.nodes[entry.index];
            let source = visual_link::source(node, &self.nodes);
            let (target, local_opacity) = self.sample_local_motion(source, seconds, progress);
            let (mut local_transform, plant_transform) = if source.arm().is_some() {
                // A rear visual branch can draw before its semantic arm. Solve
                // on first use and share the result by controller ID, not draw order.
                let arm = match arms.entry(source.id()) {
                    Entry::Occupied(entry) => entry.into_mut(),
                    Entry::Vacant(entry) => entry.insert(
                        self.sample_arm_node(source, seconds, progress, target)?.expect("checked arm"),
                    ),
                };
                (arm.local_transform, arm.plant_transform)
            } else {
                (target, None)
            };
            let (world_transform, world_opacity) = match entry.parent {
                Some(index) => {
                    let parent = &sampled[index];
                    if let Some(socket) = source.socket() {
                        let parent_source = visual_link::source(parent.node, &self.nodes);
                        local_transform = socket
                            .transform(arms[parent_source.id()].frame_sample())
                            .compose(local_transform);
                    }
                    let world = if let Some(plant_transform) = plant_transform {
                        // Compose directly in plant space, avoiding hip * inverse(hip).
                        self.draw_order[index].parent.map_or(plant_transform, |plant| {
                            sampled[plant].world_transform.compose(plant_transform)
                        })
                    } else {
                        parent.world_transform.compose(local_transform)
                    };
                    (world, parent.world_opacity * local_opacity)
                }
                None => (local_transform, local_opacity),
            };
            if !world_transform.fits_f32() {
                return Err(GraphError::Invalid(format!(
                    "node '{}' world transform exceeds finite f32 range",
                    node.id()
                )));
            }
            sampled.push(SampledNode {
                node,
                depth: entry.depth,
                local_transform,
                world_transform,
                local_opacity,
                world_opacity,
            });
        }
        Ok(sampled)
    }

    pub(super) fn sample_progress(&self, seconds: f64) -> Result<f64, GraphError> {
        if !seconds.is_finite() {
            return Err(GraphError::Invalid("sample time must be finite".into()));
        }
        Ok(seconds.clamp(0., self.duration) / self.duration)
    }

    pub(super) fn sample_base_motion(&self, node: &Node, progress: f64) -> (Transform, f64) {
        NodeMotion::sample(node.motion(), self.edit_motion(node.id()), node.pivot(), progress)
    }

    pub(super) fn sample_local_motion(
        &self,
        node: &Node,
        seconds: f64,
        progress: f64,
    ) -> (Transform, f64) {
        let seconds = seconds.clamp(0., self.duration);
        let (base, opacity) = self.sample_base_motion(node, progress);
        let local = node
            .facing()
            .and_then(|facing| facing.profile_transform(seconds, node.pivot()))
            .map_or(base, |profile| base.compose(profile));
        let local = self.turn_body(node, seconds, progress, local);
        self.turn_art(node, seconds, local, opacity)
    }
}
