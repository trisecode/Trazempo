use trazempo_pose::{JOINTS, Joint, Point};
use trazempo_viewer::{Canvas, Frame};

#[derive(Clone, Copy, PartialEq)]
pub struct Viewport {
    points: (f64, f64),
    pub pixels: (u32, u32),
}

impl Viewport {
    pub fn new((width, height): (f64, f64), scale: f64) -> Option<Self> {
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        // Keep the viewport aspect ratio if the backing size hits Canvas's cap.
        let scale = scale.min(4096.0 / width.max(height));
        let px = |length: f64| (length * scale).round().max(1.0) as u32;
        Some(Self {
            points: (width, height),
            pixels: (px(width), px(height)),
        })
    }

    pub fn canvas(self) -> Canvas {
        Canvas::new(self.pixels.0, self.pixels.1).expect("viewport sizes fit Canvas")
    }

    pub fn pixels_per_point(self) -> (f64, f64) {
        (
            f64::from(self.pixels.0) / self.points.0,
            f64::from(self.pixels.1) / self.points.1,
        )
    }

    pub fn contains(self, Point(x, y): Point) -> bool {
        (0.0..self.points.0).contains(&x) && (0.0..self.points.1).contains(&y)
    }

    pub fn hit(self, frame: &Frame, point: Point) -> Option<Joint> {
        if !self.contains(point) {
            return None;
        }
        let Point(x, y) = point;
        let (sx, sy) = self.pixels_per_point();
        let canvas = self.canvas();
        JOINTS
            .into_iter()
            .zip(&frame.links)
            .filter_map(|(joint, link)| {
                let Point(px, py) = canvas.pixel_point(link.pivot);
                // NSImageView uses bottom-up points. Skia uses top-down pixels.
                let distance = (px / sx - x).hypot(self.points.1 - py / sy - y);
                (distance <= 12.0).then_some((joint, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(joint, _)| joint)
    }
}
