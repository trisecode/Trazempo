//! Shared Trazempo greeting drawing and synchronous offscreen renderers for macOS.

mod art;
pub mod audio_transport;
// The contacts sidecar model lives beside its editor; expose it like dialogue.
#[path = "bin/trazempo-editor/contacts.rs"]
pub mod contacts;
pub mod dialogue;
pub mod graph_playback;
pub mod graph_stage;
mod skia;
pub mod stage;
mod vello;

pub use skia::Skia;
pub use vello::Vello;

use ::vello::kurbo::{Affine, Vec2};
use std::{error::Error, path::Path};
use trazempo_pose::{Adjustment, JOINTS, JointPose, Point, Project, ProjectError};

pub type RenderResult<T> = Result<T, Box<dyn Error>>;

/// Owns a validated scene; sampling never reads or writes project files.
pub struct Wave(Project);

impl From<Project> for Wave {
    fn from(project: Project) -> Self {
        Self(project)
    }
}

impl Wave {
    pub fn load(directory: &Path) -> Result<Self, ProjectError> {
        Project::load(directory).map(Self)
    }

    pub fn duration(&self) -> f64 {
        self.0.duration()
    }

    pub fn project(&self) -> &Project {
        &self.0
    }

    /// Seek in seconds using the engine's hold-at-ends semantics.
    pub fn sample(&self, elapsed: f64) -> Frame {
        self.sample_with(elapsed, &self.0.adjustments())
    }

    /// Sample with an explicit set of corrections, for preview and comparison.
    pub fn sample_with(&self, elapsed: f64, adjustments: &[Adjustment<'_>]) -> Frame {
        let project = &self.0;
        let pose =
            project
                .action()
                .evaluate(&project.rig(), elapsed, project.duration(), adjustments);
        Frame {
            links: JOINTS.map(|joint| pose.world(joint)),
        }
    }
}

pub struct Frame {
    /// Shoulder, elbow and wrist in SVG world coordinates.
    pub links: [JointPose; 3],
}

impl Frame {
    fn transform(&self, link: Option<usize>) -> Affine {
        link.map_or(Affine::IDENTITY, |index| {
            let joint = self.links[index];
            Affine::translate((joint.pivot.0, joint.pivot.1))
                * Affine::rotate(joint.degrees.to_radians())
        })
    }
}

#[derive(Clone, Copy)]
pub struct Canvas {
    width: u32,
    height: u32,
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> RenderResult<Self> {
        if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) {
            return Err("canvas dimensions must be in 1..=4096".into());
        }
        Ok(Self { width, height })
    }

    fn transform(self) -> Affine {
        let side = f64::from(self.width.min(self.height));
        let origin = Vec2::new(f64::from(self.width) - side, f64::from(self.height) - side);
        Affine::translate(origin * 0.5) * Affine::scale(side / 320.0)
    }

    /// Map a point from SVG world coordinates to top-down canvas pixels.
    pub fn pixel_point(self, Point(x, y): Point) -> Point {
        let p = self.transform() * ::vello::kurbo::Point::new(x, y);
        Point(p.x, p.y)
    }

    fn row_bytes(self) -> usize {
        self.width as usize * 4
    }

    fn rgba_buffer(self) -> Vec<u8> {
        vec![0; self.row_bytes() * self.height as usize]
    }
}

#[derive(Debug, Default)]
pub struct PixelDifference {
    channels: u64,
    absolute_error: u64,
    pixels_over_16: u64,
    pub max_channel_error: u8,
}

impl PixelDifference {
    pub fn add(&mut self, a: &[u8], b: &[u8]) -> RenderResult<()> {
        if a.is_empty() || a.len() != b.len() || !a.len().is_multiple_of(4) {
            return Err("pixel comparison requires equal, nonempty RGBA buffers".into());
        }
        self.channels += a.len() as u64;
        for (a, b) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
            let errors: [u8; 4] = std::array::from_fn(|i| a[i].abs_diff(b[i]));
            let max = errors.into_iter().max().unwrap();
            self.absolute_error += errors.into_iter().map(u64::from).sum::<u64>();
            self.pixels_over_16 += u64::from(max > 16);
            self.max_channel_error = self.max_channel_error.max(max);
        }
        Ok(())
    }

    pub fn mean_absolute_channel_error(&self) -> f64 {
        self.absolute_error as f64 / self.channels.max(1) as f64
    }

    pub fn pixels_over_16_ratio(&self) -> f64 {
        4.0 * self.pixels_over_16 as f64 / self.channels.max(1) as f64
    }
}

pub fn pixel_difference(a: &[u8], b: &[u8]) -> RenderResult<PixelDifference> {
    let mut difference = PixelDifference::default();
    difference.add(a, b)?;
    Ok(difference)
}
