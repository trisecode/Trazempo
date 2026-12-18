use super::{
    animation::present,
    node_index,
    shapes::{path_commands, validate_path},
    visual_link, ArmSample, Geometry, GraphError, Node, Object, PathCommand, Shape, Socket,
};
use serde::Deserialize;
use std::mem::discriminant;

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Deform {
    anchors: Vec<Socket>,
    #[serde(default, deserialize_with = "present")]
    bend: Option<Object<Bend>>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Bend {
    angles: [f64; 2],
    #[serde(deserialize_with = "path_commands")]
    commands: Vec<PathCommand>,
}

pub(super) fn validate(node: &Node, nodes: &[Node]) -> Result<(), GraphError> {
    let Some(Object(deform)) = &node.deform else {
        return Ok(());
    };
    let invalid = |reason| GraphError::Invalid(format!("node '{}' deform {reason}", node.id()));
    if !node
        .parent()
        .and_then(|id| node_index(nodes, id))
        .is_some_and(|i| visual_link::source(&nodes[i], nodes).arm().is_some())
    {
        return Err(invalid("requires a direct parent with an arm"));
    }
    if visual_link::source(node, nodes).socket().is_some() {
        return Err(invalid("cannot be combined with socket"));
    }
    let Some(Geometry::Path { commands }) = node.shape().map(Shape::geometry) else {
        return Err(invalid("requires a path shape"));
    };
    let points: usize = commands
        .iter()
        .copied()
        .map(|mut cmd| cmd.points_mut().count())
        .sum();
    if deform.anchors.len() != points {
        return Err(invalid("requires one anchor per path point"));
    }
    if let Some(Object(bend)) = &deform.bend {
        let [start, end] = bend.angles;
        if !(0. <= start && start < end && end <= 180.) {
            return Err(invalid("angles must satisfy 0 <= start < end <= 180"));
        }
        validate_path(&bend.commands).map_err(invalid)?;
        if commands.len() != bend.commands.len()
            || commands
                .iter()
                .zip(&bend.commands)
                .any(|(a, b)| discriminant(a) != discriminant(b))
        {
            return Err(invalid("bend commands must have the same path topology"));
        }
    }
    Ok(())
}

impl Deform {
    pub(super) fn sample(&self, shape: &Shape, arm: ArmSample, stretch: f64) -> Shape {
        let Geometry::Path { commands } = shape.geometry() else {
            unreachable!("validated deformation has path geometry");
        };
        let upper = Socket::Upper.transform(arm);
        let forearm = Socket::Forearm.transform(arm);
        let wrist = Socket::Wrist.transform(arm);
        let bend = self.bend.as_ref().map(|Object(bend)| {
            // Directions of the two +X axes: 0° in line, 180° when folded back.
            let cross = upper.xx * forearm.yx - upper.yx * forearm.xx;
            let dot = upper.xx * forearm.xx + upper.yx * forearm.yx;
            let angle = cross.abs().atan2(dot).to_degrees();
            let [start, end] = bend.angles;
            (bend, ((angle - start) / (end - start)).clamp(0., 1.))
        });
        let mut anchors = self.anchors.iter();
        let commands = commands
            .iter()
            .copied()
            .enumerate()
            .map(|(i, mut command)| {
                let (mut alternate, t) =
                    bend.map_or((None, 0.), |(bend, t)| (Some(bend.commands[i]), t));
                let mut alternate_points = alternate.iter_mut().flat_map(PathCommand::points_mut);
                for point in command.points_mut() {
                    if let Some(other) = alternate_points.next() {
                        point.0 = (1. - t) * point.0 + t * other.0;
                        point.1 = (1. - t) * point.1 + t * other.1;
                    }
                    let anchor = anchors.next().expect("validated point count");
                    if stretch > 1. && *anchor != Socket::Wrist {
                        point.0 *= stretch;
                    }
                    let frame = match anchor {
                        Socket::Upper => upper,
                        Socket::Forearm => forearm,
                        Socket::Wrist => wrist,
                    };
                    *point = frame.map_point(*point);
                }
                command
            })
            .collect();
        shape.with_path_commands(commands)
    }
}
