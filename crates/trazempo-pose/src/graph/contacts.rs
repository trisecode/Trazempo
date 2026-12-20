//! Runtime wrist constraints, resolved against scene IDs without changing authored keys.
use super::{Geometry, Graph, Node, Transform, visual_link};
use crate::Point;
use std::{ops::Range, sync::Arc};

/// A validated binding between a normal arm and a prop's rectangular grip marker.
#[derive(Clone, Debug)]
pub struct WristContact {
    arm: String,
    prop: String,
    grip: String,
    center: Point,
    interval: Range<f64>,
    offset: [f64; 2],
}

impl Graph {
    /// Bind a grip marker directly below its prop. Support ordinary affine
    /// ancestors (including a camera), not IK/socket-driven prop hierarchies.
    pub fn bind_wrist_contact(
        &self,
        arm: &str,
        prop: &str,
        grip: &str,
        interval: Range<f64>,
        offset: [f64; 2],
    ) -> Option<WristContact> {
        let arm = self.node(arm)?;
        let grip = self.node(grip)?;
        if arm.arm().is_none()
            || arm.parent_space_target()
            || arm.socket().is_some()
            || grip.parent() != Some(prop)
            || !self.rigid_lineage(arm.parent())
            || !self.rigid_lineage(Some(grip.id()))
            || !(0. <= interval.start
                && interval.start < interval.end
                && interval.end <= self.duration)
            || !offset.into_iter().all(f64::is_finite)
        {
            return None;
        }
        let Geometry::Rect {
            origin: Point(x, y),
            size: Point(w, h),
        } = grip.shape()?.geometry() else {
            return None;
        };
        Some(WristContact {
            arm: arm.id().into(),
            prop: prop.into(),
            grip: grip.id().into(),
            center: Point(x + w / 2., y + h / 2.),
            interval,
            offset,
        })
    }

    /// Snapshot an ordered runtime layer, with later constraints taking priority.
    /// Use bindings from this graph or a version with the same forest.
    pub fn with_wrist_contacts(&self, wrist_contacts: Arc<[WristContact]>) -> Self {
        Self {
            wrist_contacts,
            ..self.clone()
        }
    }

    /// Check the full requested grip at a specific time, independently of the
    /// blend and any competing correction. A singular frame is unreachable.
    pub fn wrist_contact_unreachable(&self, contact: &WristContact, seconds: f64) -> Option<bool> {
        let seconds = seconds.clamp(contact.interval.start, contact.interval.end);
        let progress = self.sample_progress(seconds).ok()?;
        let arm = self.node(&contact.arm)?;
        let Some(target) = self.grip_in_parent(arm, contact, seconds, progress) else {
            return Some(true);
        };
        let solved = arm.sample_arm(target, None).ok().flatten();
        Some(!solved.is_some_and(|(pose, _)| pose.is_reachable()))
    }

    pub(super) fn contact_target(
        &self,
        node: &Node,
        seconds: f64,
        progress: f64,
        mut target: Transform,
    ) -> Transform {
        let seconds = seconds.clamp(0., self.duration);
        let fps = f64::from(self.fps);
        for contact in self.wrist_contacts.iter().filter(|c| c.arm == node.id()) {
            // Blend only between an exact boundary and its preceding exposure.
            // A 7.3 s release at 24 fps must still hold fully at frame 175.
            let previous = |t: f64| ((t * fps).ceil() - 1.) / fps;
            let start = contact.interval.start;
            let end = contact.interval.end;
            let weight = if seconds >= end || seconds <= previous(start) {
                0.
            } else if seconds < start {
                (seconds - previous(start)) / (start - previous(start))
            } else if seconds > previous(end).max(start) {
                (end - seconds) / (end - previous(end).max(start))
            } else {
                1.
            };
            if weight <= 0. {
                continue;
            }
            if let Some(grip) = self.grip_in_parent(node, contact, seconds, progress) {
                if weight == 1. {
                    target.tx = grip.tx;
                    target.ty = grip.ty;
                } else {
                    target.tx += (grip.tx - target.tx) * weight;
                    target.ty += (grip.ty - target.ty) * weight;
                }
            }
        }
        target
    }

    fn grip_in_parent(
        &self,
        arm: &Node,
        contact: &WristContact,
        seconds: f64,
        progress: f64,
    ) -> Option<Transform> {
        let parent = self.rigid_frame(arm.parent(), seconds, progress)?;
        let prop = self.rigid_frame(Some(&contact.prop), seconds, progress)?;
        let grip = self.rigid_frame(Some(&contact.grip), seconds, progress)?;
        let Point(x, y) = grip.map_point(contact.center);
        let [dx, dy] = contact.offset;
        let world = Transform {
            tx: x + prop.xx * dx + prop.xy * dy,
            ty: y + prop.yx * dx + prop.yy * dy,
            ..Transform::IDENTITY
        };
        let local = parent.relative_translation(world)?;
        local.fits_f32().then_some(local)
    }

    fn rigid_lineage<'a>(&'a self, mut id: Option<&'a str>) -> bool {
        while let Some(node) = id.and_then(|id| self.node(id)) {
            let source = visual_link::source(node, &self.nodes);
            if source.arm().is_some() || source.socket().is_some() {
                return false;
            }
            id = node.parent();
        }
        id.is_none()
    }

    fn rigid_frame<'a>(
        &'a self,
        mut id: Option<&'a str>,
        seconds: f64,
        progress: f64,
    ) -> Option<Transform> {
        let mut world = Transform::IDENTITY;
        while let Some(key) = id {
            let node = self.node(key)?;
            let source = visual_link::source(node, &self.nodes);
            world = self
                .sample_local_motion(source, seconds, progress)
                .0
                .compose(world);
            id = node.parent();
        }
        Some(world)
    }
}
