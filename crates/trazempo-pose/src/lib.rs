//! Stateless pose evaluation and validated scene/edits persistence.

#[cfg(feature = "persistence")]
pub mod graph;
pub mod ik;
pub mod motion;
mod pose;
pub mod timeline;

#[cfg(feature = "persistence")]
mod project;

pub use pose::{Action, Adjustment, JOINTS, Joint, JointPose, Point, Pose, Rig, Track};
#[cfg(feature = "persistence")]
pub use project::{Project, ProjectError};
