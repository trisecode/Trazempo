use super::{node_index, GraphError, Node, NodeMotion, Transform};
use crate::ik::{solve_two_link, ElbowSide, TwoLinkPose};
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

/// Fixed two-link arm geometry in the controller's parent frame.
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

fn finite_pair<'de, D: Deserializer<'de>>(d: D) -> Result<[f64; 2], D::Error> {
    let values = <[f64; 2]>::deserialize(d)?;
    if !values.into_iter().all(f64::is_finite) {
        return Err(de::Error::custom(
            "arm coordinates and lengths must be finite",
        ));
    }
    Ok(values)
}

/// An arm's requested target and solved joints in the same parent frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmSample {
    pub target: [f64; 2],
    pub joints: TwoLinkPose,
}

impl Arm {
    pub(super) fn sample(self, id: &str, local: Transform) -> Result<ArmSample, GraphError> {
        let target = [local.tx, local.ty];
        let joints = solve_two_link(self.shoulder, target, self.lengths, self.bend)
            .map_err(|_| GraphError::Invalid(format!("node '{id}' arm pose is unrepresentable")))?;
        Ok(ArmSample { target, joints })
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
    if let Some(arm) = node.arm() {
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
            .is_some_and(|i| nodes[i].arm().is_some())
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
