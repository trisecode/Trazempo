//! A character's outer transform and optional replacement joint channels.
use crate::{Action, Adjustment, Joint, JointPose, Point, Pose, Rig, timeline::Channel};

type Track = Option<Channel<f64>>;
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "persistence",
    derive(serde::Deserialize, serde::Serialize),
    serde(deny_unknown_fields)
)]
pub struct Motion {
    pub x: Track,
    pub y: Track,
    pub rotation: Track,
    pub scale: Track,
    pub opacity: Track,
    pub shoulder: Track,
    pub elbow: Track,
    pub wrist: Track,
}

pub struct CharacterFrame {
    pub pose: Pose,
    pub translation: Point,
    pub degrees: f64,
    pub scale: f64,
    pub opacity: f64,
}

impl Motion {
    /// Sample authored joint channels before applying normalized local adjustments.
    pub fn evaluate(
        &self,
        rig: &Rig<'_>,
        action: &Action<'_>,
        elapsed: f64,
        duration: f64,
        edits: &[Adjustment<'_>],
    ) -> CharacterFrame {
        let t = (elapsed / duration).clamp(0., 1.);
        let sample =
            |track: &Track, fallback| track.as_ref().map_or(fallback, |channel| channel.sample(t));
        let mut rotation = action.rotation;
        let mut samples = [[(0., 0.)]; 3];
        for ((channel, slot), key) in [&self.shoulder, &self.elbow, &self.wrist]
            .into_iter()
            .zip(&mut rotation)
            .zip(&mut samples)
        {
            if let Some(channel) = channel {
                key[0].1 = channel.sample(t);
                *slot = key;
            }
        }
        let pose = Action {
            id: action.id,
            rotation,
        }
        .evaluate(rig, elapsed, duration, edits);
        CharacterFrame {
            pose,
            translation: Point(sample(&self.x, 0.), sample(&self.y, 0.)),
            degrees: sample(&self.rotation, 0.),
            scale: sample(&self.scale, 1.).max(0.),
            opacity: sample(&self.opacity, 1.).clamp(0., 1.),
        }
    }
}

impl CharacterFrame {
    /// The drawing supplies the character origin in its own coordinate system.
    pub fn world(&self, joint: Joint, origin: Point) -> JointPose {
        let local = self.pose.world(joint);
        let (s, c) = self.degrees.to_radians().sin_cos();
        let x = (local.pivot.0 - origin.0) * self.scale;
        let y = (local.pivot.1 - origin.1) * self.scale;
        JointPose {
            pivot: Point(
                origin.0 + self.translation.0 + c * x - s * y,
                origin.1 + self.translation.1 + s * x + c * y,
            ),
            degrees: self.degrees + local.degrees,
        }
    }
}
