//! Stateless pose evaluation and validated scene/edits persistence.

mod pose;
pub mod timeline;
#[cfg(feature = "persistence")]
mod project;

pub use pose::{Action, Adjustment, JOINTS, Joint, JointPose, Point, Pose, Rig, Track};
#[cfg(feature = "persistence")]
pub use project::{Project, ProjectError};
