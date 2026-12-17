use super::viewport::Viewport;
use skia_safe::{Canvas, Color, Paint, Rect};
use trazempo_pose::{JOINTS, Joint, Point};
use trazempo_viewer::Frame;

pub fn draw(target: &Canvas, frame: &Frame, view: Viewport, selected: Option<Joint>) {
    let canvas = view.canvas();
    let (sx, sy) = view.pixels_per_point();
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    for active in [false, true] {
        for (joint, link) in JOINTS.into_iter().zip(&frame.links) {
            if (selected == Some(joint)) != active {
                continue;
            }
            let Point(x, y) = canvas.pixel_point(link.pivot);
            let mut ring = |radius: f64, color| {
                let rx = sx * radius;
                let ry = sy * radius;
                paint.set_color(color);
                target.draw_oval(
                    Rect::new(
                        (x - rx) as f32,
                        (y - ry) as f32,
                        (x + rx) as f32,
                        (y + ry) as f32,
                    ),
                    &paint,
                );
            };
            let (radius, fill) = if active {
                (8.0, Color::from_rgb(105, 246, 208))
            } else {
                (5.0, Color::WHITE)
            };
            ring(radius + 2.0, Color::from_rgb(11, 19, 32));
            ring(radius, fill);
        }
    }
}
