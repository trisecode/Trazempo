#[cfg(feature = "persistence")]
use serde::{Deserialize, Serialize};

/// Pivots are in SVG coordinates (positive y points down).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "persistence", derive(Deserialize, Serialize))]
pub struct Point(pub f64, pub f64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "persistence", derive(Deserialize, Serialize))]
#[cfg_attr(feature = "persistence", serde(rename_all = "lowercase"))]
pub enum Joint {
    Shoulder,
    Elbow,
    Wrist,
}
pub const JOINTS: [Joint; 3] = [Joint::Shoulder, Joint::Elbow, Joint::Wrist];

pub struct Rig<'a> {
    pub character: &'a str,
    /// Ordered by JOINTS, each relative to its parent (shoulder to scene).
    pub pivots: [Point; 3],
}

/// (Normalized time, degrees) pairs, with finite angles and strictly
/// increasing times in [0, 1]. An empty track is neutral.
pub type Track<'a> = &'a [(f64, f64)];

pub struct Action<'a> {
    pub id: &'a str,
    pub rotation: [Track<'a>; 3],
}

#[derive(PartialEq)]
pub struct Adjustment<'a> {
    pub character: &'a str,
    pub action: &'a str,
    pub joint: Joint,
    pub rotation: Track<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointPose {
    pub pivot: Point,
    pub degrees: f64,
}

#[derive(Debug, PartialEq)]
pub struct Pose([JointPose; 3]);

impl Pose {
    pub fn local(&self, joint: Joint) -> JointPose {
        self.0[joint as usize]
    }

    /// Compose parent rotation before translating to the child's pivot.
    pub fn world(&self, joint: Joint) -> JointPose {
        let mut world = self.local(Joint::Shoulder);
        for local in self.0.iter().take(joint as usize + 1).skip(1) {
            let (sin, cos) = world.degrees.to_radians().sin_cos();
            let Point(x, y) = local.pivot;
            world.pivot.0 += cos * x - sin * y;
            world.pivot.1 += sin * x + cos * y;
            world.degrees += local.degrees;
        }
        world
    }
}

impl Adjustment<'_> {
    /// Whether the edit belongs to this character and action.
    pub fn applies_to(&self, rig: &Rig<'_>, action: &Action<'_>) -> bool {
        self.character == rig.character && self.action == action.id
    }
}

pub(crate) fn interpolate(track: Track<'_>, progress: f64) -> f64 {
    let next = track.partition_point(|&(time, _)| time <= progress);
    if next == 0 {
        return track.first().map_or(0.0, |&(_, angle)| angle);
    }
    let (start, from) = track[next - 1];
    let Some(&(end, to)) = track.get(next) else {
        return from;
    };
    let fraction = (progress - start) / (end - start);
    from * (1.0 - fraction) + to * fraction
}

impl Action<'_> {
    /// Evaluate independently of previous samples. Times are in seconds;
    /// elapsed must be finite and duration finite and positive. Outside the
    /// action interval the end poses are held. Angles are linear in authored
    /// degrees, not wrapped to the shortest arc.
    pub fn evaluate(
        &self,
        rig: &Rig<'_>,
        elapsed: f64,
        duration: f64,
        adjustments: &[Adjustment<'_>],
    ) -> Pose {
        assert!(elapsed.is_finite() && duration.is_finite() && duration > 0.0);
        let progress = (elapsed / duration).clamp(0.0, 1.0);
        Pose(JOINTS.map(|joint| {
            let index = joint as usize;
            let adjustment: f64 = adjustments
                .iter()
                .filter(|edit| edit.joint == joint && edit.applies_to(rig, self))
                .map(|edit| interpolate(edit.rotation, progress))
                .sum();
            JointPose {
                pivot: rig.pivots[index],
                degrees: interpolate(self.rotation[index], progress) + adjustment,
            }
        }))
    }

    /// Every breakpoint in the composed pose, including both endpoints.
    /// Between consecutive breakpoints all local rotations are linear.
    pub fn key_times(&self, rig: &Rig<'_>, adjustments: &[Adjustment<'_>]) -> Vec<f64> {
        let tracks = self.rotation.into_iter().chain(
            adjustments
                .iter()
                .filter(|edit| edit.applies_to(rig, self))
                .map(|edit| edit.rotation),
        );
        let mut times = vec![0.0, 1.0];
        times.extend(tracks.flatten().map(|&(time, _)| time));
        times.sort_by(f64::total_cmp);
        times.dedup();
        times
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Joint::{Elbow, Shoulder, Wrist};

    const RIG: Rig<'_> = Rig {
        character: "test-robot",
        pivots: [Point(8.0, 12.0), Point(0.0, -4.0), Point(0.0, -3.0)],
    };
    const WAVE: Action<'_> = Action {
        id: "test-wave",
        rotation: [
            &[(0.0, 0.0), (1.0, 180.0)],
            &[(0.0, -90.0), (1.0, 90.0)],
            &[(0.0, -30.0), (1.0, 30.0)],
        ],
    };
    const EDIT: Adjustment<'_> = Adjustment {
        character: "test-robot",
        action: "test-wave",
        joint: Wrist,
        rotation: &[(0.0, 0.0), (0.5, 30.0), (1.0, 0.0)],
    };

    #[test]
    fn interpolates_at_arbitrary_times_without_playback_state() {
        let first = WAVE.evaluate(&RIG, 0.5, 2.0, &[]);
        assert_eq!(
            JOINTS.map(|joint| first.local(joint).degrees),
            [45.0, -45.0, -15.0]
        );
        assert_eq!(
            WAVE.evaluate(&RIG, 2.0, 2.0, &[]).local(Shoulder).degrees,
            180.0
        );
        assert_eq!(WAVE.evaluate(&RIG, 0.5, 2.0, &[]), first);
    }

    #[test]
    fn world_pivots_follow_parent_translation_and_rotation() {
        let frame = WAVE.evaluate(&RIG, 0.5, 2.0, &[]);
        assert_eq!(JOINTS.map(|joint| frame.local(joint).pivot), RIG.pivots);
        let diagonal = 8.0_f64.sqrt();
        for (joint, x, y, angle) in [
            (Elbow, 8.0 + diagonal, 12.0 - diagonal, 0.0),
            (Wrist, 8.0 + diagonal, 9.0 - diagonal, -15.0),
            (Shoulder, 8.0, 12.0, 45.0),
        ] {
            let world = frame.world(joint);
            assert!((world.pivot.0 - x).abs() < 1e-12, "{joint:?} x: {world:?}");
            assert!((world.pivot.1 - y).abs() < 1e-12, "{joint:?} y: {world:?}");
            assert_eq!(world.degrees, angle, "{joint:?}");
        }
    }

    #[test]
    fn adjustment_is_retimed_in_normalized_time_and_removable() {
        let base = WAVE.evaluate(&RIG, 1.0, 2.0, &[]);
        let corrected = WAVE.evaluate(&RIG, 1.0, 2.0, &[EDIT]);
        assert_eq!(
            corrected.local(Wrist).degrees - base.local(Wrist).degrees,
            30.0
        );
        assert_eq!(corrected, WAVE.evaluate(&RIG, 2.0, 4.0, &[EDIT]));
        assert_eq!(WAVE.evaluate(&RIG, 2.0, 4.0, &[]), base);
        assert_eq!(corrected.world(Wrist).pivot, base.world(Wrist).pivot);
        for joint in [Shoulder, Elbow] {
            assert_eq!(corrected.local(joint), base.local(joint));
        }
        let quarter = WAVE.evaluate(&RIG, 0.5, 2.0, &[EDIT]);
        assert_eq!(
            quarter.local(Wrist).degrees - WAVE.evaluate(&RIG, 0.5, 2.0, &[]).local(Wrist).degrees,
            15.0
        );
    }

    #[test]
    fn adjustment_requires_matching_character_and_action_and_targets_its_joint() {
        let other_rig = Rig {
            character: "another-robot",
            ..RIG
        };
        let other_action = Action {
            id: "another-action",
            ..WAVE
        };
        let base = WAVE.evaluate(&RIG, 1.0, 2.0, &[]);
        assert_eq!(WAVE.evaluate(&other_rig, 1.0, 2.0, &[EDIT]), base);
        assert_eq!(other_action.evaluate(&RIG, 1.0, 2.0, &[EDIT]), base);
        let moved = WAVE.evaluate(
            &RIG,
            1.0,
            2.0,
            &[Adjustment {
                joint: Elbow,
                ..EDIT
            }],
        );
        assert_eq!(moved.local(Elbow).degrees - base.local(Elbow).degrees, 30.0);
        assert_eq!(moved.local(Wrist), base.local(Wrist));
    }
}
