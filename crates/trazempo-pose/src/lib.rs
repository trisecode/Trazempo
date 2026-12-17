//! Stateless pose evaluation and validated scene/edits persistence.

mod pose;
mod project;

pub use pose::{Action, Adjustment, JOINTS, Joint, JointPose, Point, Pose, Rig, Track};
pub use project::{Project, ProjectError};
