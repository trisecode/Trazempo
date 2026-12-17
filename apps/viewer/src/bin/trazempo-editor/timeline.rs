//! Editor timeline: ruler geometry mapped to the preview's exported frame grid.
use super::Workspace;
use std::time::Duration;
use trazempo_pose::{graph::NodeMotion, timeline::Key};

pub const PROPERTIES: [&str; 5] = ["X", "Y", "Rotation", "Scale", "Opacity"];

pub struct Lane<'a> {
    pub generated: &'a [Key<f64>],
    pub adjusted: &'a [Key<f64>],
}

pub enum Transport {
    Back,
    Toggle,
    Next,
}

#[derive(Clone, Copy)]
pub struct Ruler {
    width: f64,
    samples: f64,
    last: u32,
}

impl Ruler {
    pub fn resize(&mut self, width: f64) {
        self.width = width;
    }

    pub fn x(&self, progress: f64) -> f64 {
        84. + (self.width - 124.).max(1.) * progress
    }

    pub fn frame_x(&self, frame: u32) -> f64 {
        self.x(f64::from(frame) / self.samples)
    }

    fn frame_at(&self, x: f64) -> u32 {
        let progress = (x - self.x(0.)) / (self.x(1.) - self.x(0.));
        (progress * self.samples)
            .round()
            .clamp(0., f64::from(self.last)) as u32
    }
}

impl<'a> Workspace<'a> {
    pub fn ruler(&self, width: f64) -> Ruler {
        Ruler {
            width,
            samples: self.graph.duration() * f64::from(self.graph.fps()),
            last: self.preview.frame_count() - 1,
        }
    }

    pub fn transport(&mut self, action: Transport, now: Duration) {
        match action {
            Transport::Toggle => self.preview.toggle(now),
            Transport::Back | Transport::Next => {
                self.preview.tick(now);
                self.preview.step(matches!(action, Transport::Next));
            }
        }
    }

    pub fn scrub(&mut self, width: f64, x: f64, now: Duration) {
        let target = self.ruler(width).frame_at(x);
        if self.preview.playing() {
            self.preview.toggle(now);
        }
        // Move the existing preview cursor without sampling intermediate poses.
        // A long backward seek can start at zero when it is closer.
        if target < self.preview.frame() / 2 {
            self.preview.restart();
        }
        let current = self.preview.frame();
        for _ in 0..current.abs_diff(target) {
            self.preview.step(target > current);
        }
    }

    pub fn lanes(&self) -> Option<[Lane<'a>; 5]> {
        let node = self.graph.node(self.selected_id()?)?;
        let keys = |motion: Option<&'a NodeMotion>| {
            motion.map_or([&[][..]; 5], |m| {
                [&m.x, &m.y, &m.rotation, &m.scale, &m.opacity]
                    .map(|channel| channel.as_ref().map(|c| c.keys()).unwrap_or_default())
            })
        };
        let generated = keys(node.motion());
        let adjusted = keys(self.graph.edit_motion(node.id()));
        Some(std::array::from_fn(|i| Lane {
            generated: generated[i],
            adjusted: adjusted[i],
        }))
    }
}
