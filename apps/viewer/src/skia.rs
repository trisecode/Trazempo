use crate::{
    Canvas, Frame, RenderResult,
    art::{self, Rgb},
};
use ::vello::kurbo::{Affine, BezPath, PathEl};
use objc2::rc::autoreleasepool;
use objc2_metal::{MTLCreateSystemDefaultDevice, MTLDevice};
use skia_safe::{
    AlphaType, Color, Color4f, ColorType, ImageInfo, Matrix, Paint, Path, PathBuilder, Surface,
    TileMode,
    gpu::{self, DirectContext},
    gradient::{self, Colors, Gradient, Interpolation},
};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {}

pub struct Skia {
    surface: Surface,
    _context: DirectContext,
    canvas: Canvas,
    info: ImageInfo,
    layers: Vec<(Path, Paint, Option<usize>)>,
    pixels: Vec<u8>,
}

impl Skia {
    pub fn new(canvas: Canvas) -> RenderResult<Self> {
        autoreleasepool(|_| Self::setup(canvas))
    }

    fn setup(canvas: Canvas) -> RenderResult<Self> {
        let device = MTLCreateSystemDefaultDevice().ok_or("no default Metal device")?;
        let queue = device
            .newCommandQueue()
            .ok_or("cannot create Metal queue")?;
        // Both handles are live typed Metal objects. BackendContext retains them,
        // and Ganesh takes its own references when creating the direct context.
        let backend = unsafe {
            gpu::mtl::BackendContext::new(
                std::ptr::from_ref(&*device).cast(),
                std::ptr::from_ref(&*queue).cast(),
            )
        };
        let mut context = gpu::direct_contexts::make_metal(&backend, None)
            .ok_or("cannot create Skia Metal context")?;
        let info = ImageInfo::new(
            (canvas.width as i32, canvas.height as i32),
            ColorType::RGBA8888,
            AlphaType::Premul,
            None,
        );
        let surface = gpu::surfaces::render_target(
            &mut context,
            gpu::Budgeted::Yes,
            &info,
            None,
            gpu::SurfaceOrigin::TopLeft,
            None,
            None,
            None,
        )
        .ok_or("cannot create Skia Metal render target")?;
        let layers = art::scout()
            .into_iter()
            .map(|layer| {
                let mut paint = Paint::default();
                paint.set_anti_alias(true);
                match layer.paint {
                    art::Paint::Solid(rgb) => {
                        paint.set_color(color(rgb));
                    }
                    art::Paint::Chassis(top, bottom) => {
                        let stops = [color(art::LIGHT).into(), color(art::STEEL).into()];
                        let gradient = Gradient::new(
                            Colors::new_evenly_spaced(&stops, TileMode::Clamp, None),
                            Interpolation::default(),
                        );
                        paint.set_shader(
                            gradient::shaders::linear_gradient(
                                ((0., top as f32), (0., bottom as f32)),
                                &gradient,
                                None,
                            )
                            .ok_or("cannot create chassis gradient")?,
                        );
                    }
                }
                Ok((path(layer.path), paint, layer.link))
            })
            .collect::<RenderResult<_>>()?;
        Ok(Self {
            surface,
            _context: context,
            canvas,
            info,
            layers,
            pixels: canvas.rgba_buffer(),
        })
    }

    /// Render and wait for tightly packed, top-down RGBA8 pixels.
    pub fn render(&mut self, frame: &Frame) -> RenderResult<&[u8]> {
        self.render_annotated(frame, |_| {})
    }

    pub fn render_annotated(
        &mut self,
        frame: &Frame,
        annotate: impl FnOnce(&skia_safe::Canvas),
    ) -> RenderResult<&[u8]> {
        autoreleasepool(|_| self.draw(frame, annotate))?;
        Ok(&self.pixels)
    }

    fn draw(
        &mut self,
        frame: &Frame,
        annotate: impl FnOnce(&skia_safe::Canvas),
    ) -> RenderResult<()> {
        let target = self.surface.canvas();
        target.clear(Color4f::from(color(art::BACKGROUND)));
        let viewport = self.canvas.transform();
        for (path, paint, link) in &self.layers {
            target.save();
            target.concat(&matrix(viewport * frame.transform(*link)));
            target.draw_path(path, paint);
            target.restore();
        }
        annotate(target);
        // Ganesh's synchronous read_pixels flushes and waits for the readback.
        if !self.surface.read_pixels(
            &self.info,
            &mut self.pixels,
            self.canvas.row_bytes(),
            (0, 0),
        ) {
            return Err("Skia Metal readback failed".into());
        }
        Ok(())
    }
}

fn matrix(transform: Affine) -> Matrix {
    let [a, b, c, d, x, y] = transform.as_coeffs().map(|value| value as f32);
    Matrix::new_all(a, c, x, b, d, y, 0., 0., 1.)
}

fn path(path: BezPath) -> Path {
    let mut builder = PathBuilder::new();
    let point = |p: ::vello::kurbo::Point| (p.x as f32, p.y as f32);
    for element in path {
        match element {
            PathEl::MoveTo(p) => builder.move_to(point(p)),
            PathEl::LineTo(p) => builder.line_to(point(p)),
            PathEl::QuadTo(a, b) => builder.quad_to(point(a), point(b)),
            PathEl::CurveTo(a, b, c) => builder.cubic_to(point(a), point(b), point(c)),
            PathEl::ClosePath => builder.close(),
        };
    }
    builder.detach()
}

fn color([r, g, b]: Rgb) -> Color {
    Color::from_rgb(r, g, b)
}
