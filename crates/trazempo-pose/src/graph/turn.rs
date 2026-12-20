//! Project a reusable two-leg profile rig through a stateless half turn.
use super::{ArmSample, Direction, Graph, Node, Support, Transform, Turn};
use crate::Point;

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Near,
    Far,
}

impl Side {
    fn other(self) -> Self {
        match self {
            Self::Near => Self::Far,
            Self::Far => Self::Near,
        }
    }

    fn sign(self) -> f64 {
        match self {
            Self::Near => 1.,
            Self::Far => -1.,
        }
    }

    fn index(self) -> usize {
        usize::from(self == Self::Far)
    }

    fn from_role(role: &str) -> Option<(Self, &str)> {
        role.strip_prefix("near_")
            .map(|part| (Self::Near, part))
            .or_else(|| role.strip_prefix("far_").map(|part| (Self::Far, part)))
    }
}

fn mix(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
}

fn ease(u: f64) -> f64 {
    let u = u.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

struct HalfTurn<'a> {
    cue: &'a Turn,
    u: f64,
    second_step: bool,
    profile: f64,
    pivot: f64,
    hip: &'a Node,
    legs: [&'a Node; 2],
    leg_span: f64,
    hip_span: f64,
}

impl HalfTurn<'_> {
    fn opening(&self) -> f64 {
        (std::f64::consts::PI * self.u).sin().powi(2)
    }

    fn support(&self) -> Side {
        match self.cue.support {
            Support::Near => Side::Near,
            Support::Far => Side::Far,
        }
    }

    fn project_x(&self, x: f64, profile: f64) -> f64 {
        self.pivot + (x - self.pivot) * profile
    }

    fn initial_profile(&self) -> f64 {
        if self.second_step {
            -self.profile
        } else {
            self.profile
        }
    }

    fn planted_points(&self, graph: &Graph, first_side: Side) -> (Point, Point) {
        let start = self.cue.start / graph.duration;
        let end = (self.cue.start + self.cue.duration) / graph.duration;
        let a = graph.sample_base_motion(self.legs[first_side.index()], start).0;
        let b = graph.sample_base_motion(self.legs[first_side.other().index()], end).0;
        let profile = self.initial_profile();
        (
            Point(self.project_x(a.tx, profile), a.ty),
            Point(self.project_x(b.tx, -profile), b.ty),
        )
    }

    fn ankle(&self, graph: &Graph, side: Side) -> Point {
        // IDs still denote the dominant profile, not physical sides. Exchange
        // their spatial paths at front, rather than reflecting a planted ankle.
        let physical = if self.second_step { side.other() } else { side };
        let (Point(mut ax, mut ay), Point(mut bx, mut by)) = self.planted_points(graph, physical);
        let (start, end) = self.planted_points(graph, self.support());
        let (free, landing) = self.planted_points(graph, self.support().other());
        let span = start.0 - free.0;
        let clearance = span.abs().min((end.0 - landing.0).abs()).min(self.leg_span * 0.32);
        // At the pivot the incoming foot's final landing may still be occupied.
        // Plant it short, move the original support, then finish the landing.
        // Keep the ordinary two steps when the landing already has at least
        // half the stance clearance; do not move an unoccupied contact.
        let step = if (start.0 - landing.0) * span.signum() < 0.5 * clearance {
            let intermediate = Point(start.0 - span.signum() * clearance, free.1);
            if physical == self.support() {
                (self.u - 0.5) * 4.
            } else if self.u < 0.5 {
                Point(bx, by) = intermediate;
                self.u * 2.
            } else {
                Point(ax, ay) = intermediate;
                (self.u - 0.75) * 4.
            }
        } else if physical == self.support() {
            2. * self.u - 1.
        } else {
            2. * self.u
        };
        let swing = step.clamp(0., 1.);
        let lift = (std::f64::consts::PI * swing).sin().powi(2);
        // Even a symmetric stance (equal start and landing X) swings outward.
        let outward = self.initial_profile() * physical.sign();
        let x = mix(ax, bx, ease(swing)) + outward * self.leg_span * 0.042 * lift;
        let y = mix(ay, by, ease(swing)) - self.leg_span * 0.075 * lift;
        Point(self.project_x(x, self.profile), y)
    }
}

impl Graph {
    fn body_turn<'a>(&'a self, actor: &str, seconds: f64) -> Option<HalfTurn<'a>> {
        let root = self.node(actor)?;
        let facing = root.facing()?;
        let index = facing.turns.partition_point(|cue| cue.start < seconds);
        let cue = facing.turns.get(index.checked_sub(1)?)?;
        let end = cue.start + cue.duration;
        if seconds >= end {
            return None;
        }
        let hip = self.node(&format!("{actor}--hip"))?;
        let torso = self.node(&format!("{actor}--torso"))?;
        let near = self.node(&format!("{actor}--near_leg"))?;
        let far = self.node(&format!("{actor}--far_leg"))?;
        if hip.parent() != Some(actor)
            || torso.parent() != Some(hip.id())
            || [near, far].into_iter().any(|leg| {
                leg.parent() != Some(hip.id()) || !leg.parent_space_target()
            })
        {
            return None;
        }
        let (a, b) = (near.arm()?, far.arm()?);
        let profile = match facing.direction_at(seconds) {
            Direction::Left => -1.,
            Direction::Right => 1.,
        };
        Some(HalfTurn {
            cue,
            u: ((seconds - cue.start) / cue.duration).clamp(0., 1.),
            second_step: seconds >= cue.start + cue.duration / 2.,
            profile,
            pivot: root.pivot().0,
            hip,
            legs: [near, far],
            leg_span: (a.lengths.iter().sum::<f64>() + b.lengths.iter().sum::<f64>()) * 0.5,
            hip_span: (a.shoulder[0] - b.shoulder[0]).abs(),
        })
    }

    pub(super) fn turn_body(
        &self,
        node: &Node,
        seconds: f64,
        progress: f64,
        mut local: Transform,
    ) -> Transform {
        let Some((actor, role)) = node.id().rsplit_once("--") else {
            return local;
        };
        let sided = Side::from_role(role);
        if !matches!(role, "hip" | "torso")
            && !sided.is_some_and(|(_, part)| matches!(part, "leg" | "shoulder" | "arm" | "boot"))
        {
            return local;
        }
        let Some(turn) = self.body_turn(actor, seconds) else {
            return local;
        };
        let open = turn.opening();
        match (role, sided) {
            ("hip", _) => {
                // Interpolate the *displayed* hip relative to the instance pivot.
                // Switching the root's profile then no longer moves an offset hip.
                let from = turn.initial_profile();
                let yaw = (std::f64::consts::PI * turn.u).cos() * from;
                let x = turn.project_x(local.tx, yaw);
                let (Point(first, _), _) = turn.planted_points(self, turn.support());
                let (_, Point(second, _)) = turn.planted_points(self, turn.support().other());
                let stand_x = mix(first, second, ease((turn.u - 0.32) / 0.36));
                let lean = ((stand_x - x) * 0.25).clamp(-turn.leg_span * 0.08, turn.leg_span * 0.08);
                local.tx = turn.project_x(x + open * lean, turn.profile);
                local.ty += open * turn.leg_span * 0.065;
                narrow_tilt(&mut local, 1. - open, 1.);
            }
            ("torso", _) => {
                local.tx *= 1. - open;
                narrow_tilt(&mut local, 1. - open, 1. + 0.38 * open);
            }
            (_, Some((side, "leg"))) if node.id() == turn.legs[side.index()].id() => {
                Point(local.tx, local.ty) = turn.ankle(self, side);
            }
            (_, Some((side, "shoulder"))) => {
                let peer = if side == Side::Near { "far" } else { "near" };
                if let Some(other) = self.node(&format!("{actor}--{peer}_shoulder")) {
                    let other = self.sample_base_motion(other, progress).0;
                    let half_chest = (turn.hip_span * 1.4).max(turn.leg_span * 0.09);
                    local.tx = mix(local.tx, side.sign() * half_chest, open);
                    local.ty = mix(local.ty, (local.ty + other.ty) * 0.5, open);
                }
            }
            (_, Some((side, "arm"))) if !node.parent_space_target() => {
                if let Some(arm) = node.arm() {
                    let reach = arm.lengths.iter().sum::<f64>();
                    local.tx = mix(local.tx, side.sign() * reach * 0.21, open);
                    local.ty = mix(local.ty, reach * 0.83, open);
                }
            }
            (_, Some((_, "boot"))) => {
                // Yaw foreshortens the toe without adding a pitch that would
                // push the sole through the ankle's horizontal contact plane.
                narrow_tilt(&mut local, 1. - open, 1. - 0.32 * open);
                // The ankle isn't the centre of an asymmetric shoe. Align the
                // projected footprint at frontal before exchanging visible sides.
                let prefix = node.id().strip_suffix("boot").unwrap();
                let marker = |part: &str| {
                    self.node(&format!("{prefix}{part}"))
                        .filter(|n| n.parent() == Some(node.id()))
                        .map(|n| self.sample_base_motion(n, progress).0.tx)
                };
                if let (Some(heel), Some(toe)) = (marker("heel"), marker("toe")) {
                    local.tx -= local.xx * open * (heel + toe) * 0.5;
                }
            }
            _ => {}
        }
        local
    }

    pub(super) fn turn_solve_hip(&self, node: &Node, seconds: f64, hip: Transform) -> Transform {
        let Some((actor, role)) = node.id().rsplit_once("--") else {
            return hip;
        };
        let Some((side, "leg")) = Side::from_role(role) else {
            return hip;
        };
        let Some(turn) = self.body_turn(actor, seconds) else {
            return hip;
        };
        if node.parent() != Some(turn.hip.id()) {
            return hip;
        }
        let [x, y] = node.arm().expect("plant-space controller").shoulder;
        let open = turn.opening();
        hip.compose(Transform {
            tx: (side.sign() * turn.hip_span * 0.66 - x) * open,
            ty: -y * open,
            ..Transform::IDENTITY
        })
    }

    pub(super) fn turn_joint_projection(&self, node: &Node, seconds: f64, pose: &mut ArmSample) {
        let Some((actor, role)) = node.id().rsplit_once("--") else {
            return;
        };
        if !Side::from_role(role).is_some_and(|(_, part)| matches!(part, "arm" | "leg")) {
            return;
        }
        let Some(turn) = self.body_turn(actor, seconds) else {
            return;
        };
        // At frontal the hinge bends in depth. Project its offset onto the
        // shoulder–wrist axis so the knee and elbow don't jump left-to-right
        // when the two visible sides exchange. Preserve the solved wrist.
        let [sx, sy] = pose.joints.shoulder;
        let [wx, wy] = pose.joints.wrist;
        let [ex, ey] = pose.joints.elbow;
        let length = (wx - sx).hypot(wy - sy);
        if length > 0. {
            let (ux, uy) = ((wx - sx) / length, (wy - sy) / length);
            let open = turn.opening();
            let along = (ex - sx) * ux + (ey - sy) * uy;
            // Keep both projected socket axes defined even when the triangle
            // with unequal links would project the elbow onto an end joint.
            let along = mix(along, along.clamp(length * 0.02, length * 0.98), open);
            let lateral = ((ex - sx) * uy - (ey - sy) * ux) * (1. - open);
            pose.joints.elbow = [sx + along * ux + lateral * uy, sy + along * uy - lateral * ux];
        }
    }
}

// These reusable rigid parts begin with uniform authored scale. Unroll their
// profile tilt towards the shared frontal plane before the dominant switch.
fn narrow_tilt(local: &mut Transform, tilt: f64, width: f64) {
    let scale = local.xx.hypot(local.yx);
    let angle = local.yx.atan2(local.xx) * tilt;
    let (sin, cos) = angle.sin_cos();
    local.xx = scale * cos * width;
    local.yx = scale * sin * width;
    local.xy = -scale * sin;
    local.yy = scale * cos;
}
