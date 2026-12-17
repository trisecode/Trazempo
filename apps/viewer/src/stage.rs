//! Shared 16:9 stage. Keep decorations outside the character opacity layer.
use crate::{Frame, RenderResult};
use skia_safe::{AlphaType, Color, ColorType, ImageInfo, Rect, surfaces};
use trazempo_pose::{JOINTS, Point, motion::CharacterFrame};

#[path = "bin/scout-frames/draw.rs"]
mod draw;
#[path = "bin/scout-frames/landscape.rs"]
mod landscape;
#[path = "bin/scout-frames/scout.rs"]
mod scout;

const ORIGIN: Point = Point(149., 171.);
fn unit((width, height): (u32, u32)) -> f64 {
    (width as f64 * 9. / 16.).min(height as f64) / 320.
}

/// Map back to the legacy 320-unit hit-test space, including letterboxing.
pub fn handles(frame: &CharacterFrame, pixels: (u32, u32)) -> Frame {
    let ratio = unit(pixels) * 320. / pixels.0.min(pixels.1) as f64;
    Frame {
        links: JOINTS.map(|j| {
            let mut link = frame.world(j, ORIGIN);
            link.pivot = Point(
                160. + (link.pivot.0 - ORIGIN.0) * ratio,
                160. + (link.pivot.1 - ORIGIN.1) * ratio,
            );
            link
        }),
    }
}

fn info(w: u32, h: u32) -> ImageInfo {
    ImageInfo::new(
        (w as i32, h as i32),
        ColorType::RGBA8888,
        AlphaType::Opaque,
        None,
    )
}

pub struct Stage {
    landscape: landscape::Landscape,
    pixels: (u32, u32),
    rgba: Vec<u8>,
}
impl Stage {
    pub fn new((w, h): (u32, u32)) -> RenderResult<Self> {
        crate::Canvas::new(w, h)?;
        Ok(Self {
            landscape: landscape::Landscape::new(&info(1920, 1080))?,
            pixels: (w, h),
            rgba: vec![0; w as usize * h as usize * 4],
        })
    }

    pub fn render(
        &mut self,
        frame: &CharacterFrame,
        time: f32,
        annotate: impl FnOnce(&skia_safe::Canvas),
    ) -> RenderResult<&[u8]> {
        let (w, h) = self.pixels;
        let mut surface =
            surfaces::wrap_pixels(&info(w, h), &mut self.rgba, Some(w as usize * 4), None)
                .ok_or("cannot wrap stage pixels")?;
        let c = surface.canvas();
        c.clear(Color::from_rgb(14, 24, 41));
        c.save();
        let scale = unit(self.pixels) as f32 / 3.375;
        c.translate((w as f32 * 0.5 - 960. * scale, h as f32 * 0.5 - 540. * scale));
        c.scale((scale, scale));
        c.clip_rect(Rect::from_wh(1920., 1080.), None, false);
        self.landscape.draw(c, time);
        if frame.opacity > 0. && frame.scale > 0. {
            c.save_layer_alpha_f(None, frame.opacity as f32);
            c.translate((
                960. + 3.375 * frame.translation.0 as f32,
                540. + 3.375 * frame.translation.1 as f32,
            ));
            let size = 3.375 * frame.scale as f32;
            c.scale((size, size));
            c.rotate((frame.degrees % 360.) as f32, None);
            c.translate((-(ORIGIN.0 as f32), -(ORIGIN.1 as f32)));
            let local = Frame {
                links: JOINTS.map(|j| frame.pose.world(j)),
            };
            scout::keyed(c, time, &local);
            c.restore();
        }
        self.landscape.foreground(c, time, 0.);
        c.restore();
        annotate(c);
        drop(surface);
        Ok(&self.rgba)
    }

    /// Preserve the original ten-second procedural walk and camera.
    pub fn walk(&mut self, frame: &Frame, t: f64) -> RenderResult<&[u8]> {
        let (w, h) = self.pixels;
        let mut surface =
            surfaces::wrap_pixels(&info(w, h), &mut self.rgba, Some(w as usize * 4), None)
                .ok_or("cannot wrap Scout frame buffer")?;
        let canvas = surface.canvas();
        canvas.scale((w as f32 / 1920., h as f32 / 1080.));
        // Preserve the legacy camera's f64 time calculation before rasterization.
        let push = draw::ease(((t - 3.45) / 5.9) as f32);
        let t = t as f32;
        let zoom = 1.0 + 0.24 * push;
        canvas.translate((980.0 * (1.0 - zoom), 520.0 * (1.0 - zoom)));
        canvas.scale((zoom, zoom));
        self.landscape.draw(canvas, t);
        scout::draw(canvas, t, frame);
        self.landscape.foreground(canvas, t, push);
        drop(surface);
        Ok(&self.rgba)
    }
}
