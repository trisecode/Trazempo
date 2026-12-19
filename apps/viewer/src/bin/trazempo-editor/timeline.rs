//! Editor timeline: ruler geometry mapped to the preview's exported frame grid.
use super::{
    Workspace,
    properties::{PROPERTIES, track},
};
use std::time::Duration;
use trazempo_pose::{graph::NodeMotion, timeline::Key};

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
        self.cancel_drag();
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
        self.seek_frame(target);
    }

    pub fn seek_frame(&mut self, target: u32) {
        self.cancel_drag();
        if self.preview.seek_audio_frame(target) {
            return;
        }
        // Move the existing preview cursor without sampling intermediate poses.
        // A long backward seek can start at zero when it is closer.
        if self.preview.playing() || target < self.preview.frame() / 2 {
            self.preview.restart();
        }
        let current = self.preview.frame();
        for _ in 0..current.abs_diff(target) {
            self.preview.step(target > current);
        }
    }

    pub fn lanes(&self) -> Option<[Lane<'_>; 5]> {
        let graph = self.current_graph();
        let node = graph.node(self.selected_id()?)?;
        let generated = keys(node.motion());
        let adjusted = keys(graph.edit_motion(node.id()));
        Some(std::array::from_fn(|i| Lane {
            generated: generated[i],
            adjusted: adjusted[i],
        }))
    }
}

fn keys(motion: Option<&NodeMotion>) -> [&[Key<f64>]; 5] {
    PROPERTIES.map(|property| {
        motion
            .and_then(|m| track(m, property))
            .map_or(&[][..], |c| c.keys())
    })
}
