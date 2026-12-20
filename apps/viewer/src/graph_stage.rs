//! CPU rasterization of version-3 vector graphs, independent of legacy art.

use crate::RenderResult;
use skia_safe::{
    paint::{Cap, Join},
    surfaces, AlphaType, Canvas, Color, ColorType, ImageInfo, Matrix, Paint, PaintStyle,
    PathBuilder, PathFillType, Rect,
};
use std::borrow::Cow;
use trazempo_pose::{
    graph::{Geometry, Graph, GraphError, Node, PathCommand, Shape, Transform},
    Point,
};

pub mod editor;
mod style;

use style::StylePaint;

// Each active opacity layer can cost one full-size RGBA buffer. Limit their
// total worst-case size to 256 MiB, separate from the base buffer.
const LAYER_BUDGET_PIXELS: usize = 8192 * 8192;

fn sampled_shape<'a>(
    graph: &'a Graph,
    node: &'a Node,
    seconds: f64,
) -> Result<Option<Cow<'a, Shape>>, GraphError> {
    let Some(shape) = node.shape() else {
        return Ok(None);
    };
    // Only child paths can deform. Other shapes need no graph lookup.
    if node.parent().is_some() && matches!(shape.geometry(), Geometry::Path { .. }) {
        return graph.sample_shape(node.id(), seconds);
    }
    Ok(Some(Cow::Borrowed(shape)))
}

/// Reusable offscreen surface for a validated graph's native canvas dimensions.
pub struct GraphStage<'a> {
    graph: &'a Graph,
    info: ImageInfo,
    row_bytes: usize,
    rgba: Vec<u8>,
    styles: Vec<Option<StylePaint>>,
}

impl<'a> GraphStage<'a> {
    pub fn new(graph: &'a Graph) -> RenderResult<Self> {
        let size = graph.canvas();
        let row_bytes = size.width as usize * 4;
        let byte_count = row_bytes * size.height as usize;
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(byte_count)?;
        rgba.resize(byte_count, 0);
        let info = ImageInfo::new(
            (size.width as i32, size.height as i32),
            ColorType::RGBA8888,
            AlphaType::Premul,
            None,
        );
        Ok(Self {
            graph,
            info,
            row_bytes,
            rgba,
            styles: graph
                .draw_order()
                .map(|node| StylePaint::for_node(graph, node))
                .collect(),
        })
    }

    /// Render over transparent black; returns tightly packed, top-down,
    /// premultiplied RGBA8. An opaque backdrop can be authored as a root shape.
    pub fn render(&mut self, seconds: f64) -> RenderResult<&[u8]> {
        let sampled = self.graph.sample(seconds)?;
        let max_layers = LAYER_BUDGET_PIXELS / (self.rgba.len() / 4);
        let mut surface =
            surfaces::wrap_pixels(&self.info, &mut self.rgba, Some(self.row_bytes), None)
                .ok_or("cannot wrap graph stage pixels")?;
        let canvas = surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        let mut layers = Vec::new();
        // Sampling returns the same draw order used to resolve instance paint
        // once, so animation frames need no style or role lookup.
        for (index, entry) in sampled.into_iter().enumerate() {
            while layers.last().is_some_and(|&depth| depth >= entry.depth) {
                canvas.restore();
                layers.pop();
            }
            let Transform {
                xx,
                xy,
                tx,
                yx,
                yy,
                ty,
            } = entry.world_transform;
            let opacity = entry.local_opacity as f32;
            if entry.world_opacity as f32 == 0. || (xx == 0. && yx == 0.) {
                continue;
            }
            if opacity < 1. {
                if layers.len() == max_layers {
                    canvas.restore_to_count(1);
                    return Err("graph opacity layers exceed raster memory budget".into());
                }
                // Composite the node's shape and its whole subtree once.
                canvas.reset_matrix();
                canvas.save_layer_alpha_f(None, opacity);
                layers.push(entry.depth);
            }
            if let Some(shape) = sampled_shape(self.graph, entry.node, seconds)? {
                // Use the sampled f64 composition rather than recomposing in Skia.
                canvas.reset_matrix();
                canvas.concat(&Matrix::new_all(
                    xx as f32, xy as f32, tx as f32, yx as f32, yy as f32, ty as f32, 0., 0., 1.,
                ));
                draw_painted_shape(canvas, &shape, self.styles[index]);
            }
        }
        canvas.restore_to_count(1);
        drop(surface);
        Ok(&self.rgba)
    }
}

fn point(Point(x, y): Point) -> (f32, f32) {
    (x as f32, y as f32)
}

fn paint([r, g, b, a]: [u8; 4]) -> Paint {
    let mut paint = Paint::default();
    paint
        .set_color(Color::from_argb(a, r, g, b))
        .set_anti_alias(true);
    paint
}

fn draw_shape(canvas: &Canvas, shape: &Shape) {
    draw_painted_shape(canvas, shape, None);
}

fn draw_painted_shape(canvas: &Canvas, shape: &Shape, style: Option<StylePaint>) {
    let paints = |bounds| {
        let fill = shape.fill().map(|color| match style.zip(bounds) {
            Some((style, bounds)) => style.fill(color, bounds),
            None => paint(color),
        });
        let stroke = shape.stroke().map(|stroke| {
            let (mut paint, weight, cap, join) = match style {
                Some(style) => style.ink(shape, stroke.color),
                None => (paint(stroke.color), 1., Cap::Round, Join::Round),
            };
            paint
                .set_style(PaintStyle::Stroke)
                .set_stroke_width(stroke.width as f32 * weight)
                .set_stroke_cap(cap)
                .set_stroke_join(join);
            paint
        });
        fill.into_iter().chain(stroke)
    };
    match shape.geometry() {
        Geometry::Line { from, to } => {
            for paint in paints(None) {
                canvas.draw_line(point(*from), point(*to), &paint);
            }
        }
        Geometry::Ellipse {
            origin: Point(x, y),
            size: Point(w, h),
        }
        | Geometry::Rect {
            origin: Point(x, y),
            size: Point(w, h),
        } => {
            let rect = Rect::from_xywh(*x as f32, *y as f32, *w as f32, *h as f32);
            for paint in paints(Some(rect)) {
                if matches!(shape.geometry(), Geometry::Ellipse { .. }) {
                    canvas.draw_oval(rect, &paint);
                } else {
                    canvas.draw_rect(rect, &paint);
                }
            }
        }
        geometry @ Geometry::Text { .. } => {
            let mut path = PathBuilder::new();
            path.set_fill_type(PathFillType::EvenOdd);
            for mut contour in geometry.text_outlines().unwrap() {
                if let Some(start) = contour.next() {
                    path.move_to(point(start));
                    for vertex in contour {
                        path.line_to(point(vertex));
                    }
                    path.close();
                }
            }
            let path = path.detach();
            for paint in paints(None) {
                canvas.draw_path(&path, &paint);
            }
        }
        Geometry::Path { commands } => {
            let mut path = PathBuilder::new();
            for command in commands {
                match *command {
                    PathCommand::MoveTo { to } => path.move_to(point(to)),
                    PathCommand::LineTo { to } => path.line_to(point(to)),
                    PathCommand::QuadTo { control, to } => path.quad_to(point(control), point(to)),
                    PathCommand::CubicTo {
                        control1,
                        control2,
                        to,
                    } => path.cubic_to(point(control1), point(control2), point(to)),
                    PathCommand::Close {} => path.close(),
                };
            }
            let path = path.detach();
            for paint in paints(style.map(|_| *path.bounds())) {
                canvas.draw_path(&path, &paint);
            }
        }
    }
}
