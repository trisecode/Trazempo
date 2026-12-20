use super::{animation::present, node_index, visual_link, GraphError, Node, NodeMotion, Transform};
use crate::{
    ik::{solve_with_joint_limits, ElbowSide, TwoLinkPose},
    Point,
};
use serde::{de, Deserialize, Deserializer};

fn bend<'de, D: Deserializer<'de>>(d: D) -> Result<ElbowSide, D::Error> {
    match String::deserialize(d)?.as_str() {
        "clockwise" => Ok(ElbowSide::Clockwise),
        "counterclockwise" => Ok(ElbowSide::Counterclockwise),
        other => Err(de::Error::unknown_variant(
            other,
            &["clockwise", "counterclockwise"],
        )),
    }
}

/// Rest geometry of a two-link arm. The shoulder is in the direct parent's
/// frame; lengths are in the solve frame (see `Graph::sample_arm`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Arm {
    #[serde(deserialize_with = "finite_pair")]
    pub shoulder: [f64; 2],
    /// Upper and forearm lengths, respectively.
    #[serde(deserialize_with = "finite_pair")]
    pub lengths: [f64; 2],
    #[serde(deserialize_with = "bend")]
    pub bend: ElbowSide,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(from = "ArmFields")]
pub(super) struct ArmRecord {
    pub(super) geometry: Arm,
    pub(super) joint_limits: Option<[f64; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArmFields {
    #[serde(deserialize_with = "finite_pair")]
    shoulder: [f64; 2],
    #[serde(deserialize_with = "finite_pair")]
    lengths: [f64; 2],
    #[serde(deserialize_with = "bend")]
    bend: ElbowSide,
    #[serde(default, deserialize_with = "present")]
    joint_limits: Option<[f64; 2]>,
}

impl From<ArmFields> for ArmRecord {
    fn from(fields: ArmFields) -> Self {
        Self {
            geometry: Arm {
                shoulder: fields.shoulder,
                lengths: fields.lengths,
                bend: fields.bend,
            },
            joint_limits: fields.joint_limits,
        }
    }
}

fn finite_pair<'de, D: Deserializer<'de>>(d: D) -> Result<[f64; 2], D::Error> {
    let values = <[f64; 2]>::deserialize(d)?;
    if !values.into_iter().all(f64::is_finite) {
        return Err(de::Error::custom(
            "arm coordinates and lengths must be finite",
        ));
    }
    Ok(values)
}

/// An arm's requested target and solved joints in the same solve frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmSample {
    pub target: [f64; 2],
    pub joints: TwoLinkPose,
}

impl ArmSample {
    /// Whether the solved wrist equals the requested target, including any allowed
    /// stretch. False when the solver clamps to a reach or joint limit.
    pub fn is_reachable(&self) -> bool {
        self.joints.wrist == self.target
    }
}

impl Arm {
    fn extend(self, target: [f64; 2], cap: f64) -> Option<(TwoLinkPose, f64)> {
        let [sx, sy] = self.shoulder;
        let [upper, lower] = self.lengths;
        let (dx, dy) = (target[0] - sx, target[1] - sy);
        let distance = dx.hypot(dy);
        let rest = upper + lower;
        if distance < rest {
            return None;
        }
        // Validated graph coordinates and lengths bound these calculations.
        // Solve the straight case directly: rounded scaled lengths can appear
        // to form a tiny triangle or put a reachable wrist past reach.
        let stretch = (distance / rest).min(cap);
        let reach = rest * cap;
        let along = |length| {
            [
                (dx / distance).mul_add(length, sx),
                (dy / distance).mul_add(length, sy),
            ]
        };
        let wrist = if distance <= reach {
            target
        } else {
            along(reach)
        };
        Some((
            TwoLinkPose {
                shoulder: self.shoulder,
                elbow: along(upper * stretch),
                wrist,
            },
            stretch,
        ))
    }
}

impl Node {
    pub(super) fn sample_arm(
        &self,
        target: Transform,
        hip: Option<Transform>,
    ) -> Result<Option<(ArmSample, f64)>, GraphError> {
        let Some(mut arm) = self.arm().copied() else {
            return Ok(None);
        };
        let mirrored = hip.is_some_and(Transform::reverses_handedness);
        if let Some(hip) = hip {
            let [x, y] = arm.shoulder;
            let Point(x, y) = hip.map_point(Point(x, y));
            arm.shoulder = [x, y];
        }
        // Solve in the authored handedness, including the solver's +X fallback
        // when target and shoulder coincide. Reflecting just the bend is not enough.
        let mut target = [target.tx, target.ty];
        if mirrored {
            arm.shoulder[0] = -arm.shoulder[0];
            target[0] = -target[0];
        }
        let (mut joints, stretch) = match self
            .max_stretch()
            .filter(|&cap| cap > 1.)
            .and_then(|cap| arm.extend(target, cap))
        {
            Some(extended) => extended,
            None => (
                solve_with_joint_limits(
                    arm.shoulder,
                    target,
                    arm.lengths,
                    arm.bend,
                    self.joint_limits(),
                )
                .map_err(|_| {
                    GraphError::Invalid(format!("node '{}' arm pose is unrepresentable", self.id()))
                })?,
                1.,
            ),
        };
        if mirrored {
            target[0] = -target[0];
            joints.shoulder[0] = -joints.shoulder[0];
            joints.elbow[0] = -joints.elbow[0];
            joints.wrist[0] = -joints.wrist[0];
        }
        Ok(Some((ArmSample { target, joints }, stretch)))
    }
}

/// The joint frame inherited by a direct child of an arm controller.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(variant_identifier, rename_all = "lowercase")]
pub enum Socket {
    Upper,
    Forearm,
    Wrist,
}

impl Socket {
    pub(super) fn transform(self, sample: ArmSample) -> Transform {
        let TwoLinkPose {
            shoulder,
            elbow,
            wrist,
        } = sample.joints;
        let (joint, end) = match self {
            Self::Upper => (shoulder, Some(elbow)),
            Self::Forearm => (elbow, Some(wrist)),
            Self::Wrist => (wrist, None),
        };
        let (cos, sin) = end.map_or((1., 0.), |end| {
            let (dx, dy) = (end[0] - joint[0], end[1] - joint[1]);
            let length = dx.hypot(dy);
            (dx / length, dy / length)
        });
        // The arm node's origin is the requested target, not the solved wrist.
        Transform {
            xx: cos,
            xy: -sin,
            tx: joint[0] - sample.target[0],
            yx: sin,
            yy: cos,
            ty: joint[1] - sample.target[1],
        }
    }
}

pub(super) fn validate(node: &Node, nodes: &[Node]) -> Result<(), GraphError> {
    let invalid = |message| GraphError::Invalid(format!("node '{}' {message}", node.id()));
    if let Some(cap) = node.max_stretch() {
        if node.arm().is_none() {
            return Err(invalid("max_stretch requires an arm"));
        }
        if !(1. ..=8.).contains(&cap) {
            return Err(invalid("max_stretch must be in [1, 8]"));
        }
    }
    if node.parent_space_target.is_some() && node.arm().is_none() {
        return Err(invalid("parent_space_target requires an arm"));
    }
    if node.parent_space_target() {
        let parent = node
            .parent()
            .and_then(|id| node_index(nodes, id))
            .ok_or_else(|| invalid("parent_space_target requires a parent"))?;
        let parent = visual_link::source(&nodes[parent], nodes);
        if parent.arm().is_some() || parent.socket().is_some() {
            return Err(invalid(
                "parent_space_target requires a non-arm, non-socket parent",
            ));
        }
        if node.max_stretch().is_some() {
            return Err(invalid(
                "parent_space_target cannot be combined with max_stretch",
            ));
        }
        if node.socket().is_some() {
            return Err(invalid(
                "parent_space_target cannot be combined with socket",
            ));
        }
    }
    if let Some(arm) = node.arm() {
        if let Some([min, max]) = node.joint_limits() {
            if !(0. <= min && min < max && max <= 180.) {
                return Err(invalid("joint_limits must satisfy 0 <= min < max <= 180"));
            }
            if node.max_stretch().is_some_and(|cap| cap > 1.) {
                return Err(invalid("joint_limits cannot be combined with max_stretch above 1"));
            }
        }
        if node.shape().is_some() || node.pivot() != crate::Point(0., 0.) {
            return Err(invalid(
                "arm controller must be a group with an origin pivot",
            ));
        }
        if !arm
            .shoulder
            .into_iter()
            .all(|v| (-10_000. ..=10_000.).contains(&v))
            || !arm
                .lengths
                .into_iter()
                .all(|v| (0.001..=10_000.).contains(&v))
        {
            return Err(invalid("arm shoulder or lengths exceed supported limits"));
        }
        if let Some(motion) = node.motion() {
            validate_motion(node.id(), motion)?;
        }
    }
    if node.socket().is_some()
        && !node
            .parent()
            .and_then(|id| node_index(nodes, id))
            .is_some_and(|i| visual_link::source(&nodes[i], nodes).arm().is_some())
    {
        return Err(invalid("socket requires a direct parent with an arm"));
    }
    Ok(())
}

pub(super) fn validate_motion(id: &str, motion: &NodeMotion) -> Result<(), GraphError> {
    if motion.rotation.is_some() || motion.scale.is_some() {
        return Err(GraphError::Invalid(format!(
            "node '{id}' arm controller does not support rotation or scale"
        )));
    }
    Ok(())
}
