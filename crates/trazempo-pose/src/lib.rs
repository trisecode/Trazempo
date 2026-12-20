//! Stateless pose evaluation, validated scene/edits persistence, and audio mixing.

pub mod audio_mix;
#[cfg(feature = "persistence")]
pub mod audio_project;
#[cfg(feature = "persistence")]
pub mod graph;
pub mod ik;
pub mod motion;
mod pose;
#[cfg(feature = "persistence")]
pub mod sequence;
pub mod timeline;

#[cfg(feature = "persistence")]
mod project;

pub use pose::{Action, Adjustment, JOINTS, Joint, JointPose, Point, Pose, Rig, Track};
#[cfg(feature = "persistence")]
pub use project::{Project, ProjectError};
