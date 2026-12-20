//! Editor-only visibility, painted-pixel probes, and selection outlines.
use super::{draw_shape, sampled_shape, LAYER_BUDGET_PIXELS};
use crate::RenderResult;
use skia_safe::{surfaces, AlphaType, Color, ColorType, ImageInfo, Matrix};
use std::borrow::Cow;
use trazempo_pose::graph::{Canvas, Graph, SampledNode, Transform};

type Draw<'a> = (SampledNode<'a>, bool);

#[derive(Clone, Copy)]
enum ShapeSource<'a> {
    Authored,
    Sampled(&'a Graph, f64),
}

/// Composite authored shapes into the editor's own bitmap, never the export buffer.
pub fn render<'a>(
    size: Canvas,
    pixels: &mut [u8],
    entries: impl IntoIterator<Item = Draw<'a>>,
) -> RenderResult<()> {
    render_with(size, pixels, entries, ShapeSource::Authored)
}

/// Composite visible shapes sampled from the same graph and time as the entries.
pub fn render_at<'a>(
    graph: &'a Graph,
    seconds: f64,
    pixels: &mut [u8],
    entries: impl IntoIterator<Item = Draw<'a>>,
) -> RenderResult<()> {
    render_with(
        graph.canvas(),
        pixels,
        entries,
        ShapeSource::Sampled(graph, seconds),
    )
}

fn render_with<'a>(
    size: Canvas,
    pixels: &mut [u8],
    entries: impl IntoIterator<Item = Draw<'a>>,
    shapes: ShapeSource<'a>,
) -> RenderResult<()> {
    let info = ImageInfo::new(
        (size.width as i32, size.height as i32),
        ColorType::RGBA8888,
        AlphaType::Premul,
        None,
    );
    let mut surface = surfaces::wrap_pixels(&info, pixels, Some(size.width as usize * 4), None)
        .ok_or("cannot wrap editor canvas pixels")?;
    draw_sampled(surface.canvas(), entries, layer_budget(size), shapes)
}

/// Test native pixel coverage of authored shapes, in reverse draw order.
pub fn pick(
    scene: &[SampledNode<'_>],
    point: (f64, f64),
    selectable: impl Fn(usize) -> bool,
    parent: impl Fn(usize) -> Option<usize>,
) -> RenderResult<Option<usize>> {
    pick_with(scene, point, selectable, parent, ShapeSource::Authored)
}

/// Test native pixel coverage using shapes from the same graph and time as
/// the sampled transforms and nested opacity in `scene`.
pub fn pick_at<'a>(
    graph: &'a Graph,
    seconds: f64,
    scene: &[SampledNode<'a>],
    point: (f64, f64),
    selectable: impl Fn(usize) -> bool,
    parent: impl Fn(usize) -> Option<usize>,
) -> RenderResult<Option<usize>> {
    pick_with(
        scene,
        point,
        selectable,
        parent,
        ShapeSource::Sampled(graph, seconds),
    )
}

fn pick_with<'a>(
    scene: &[SampledNode<'a>],
    point: (f64, f64),
    selectable: impl Fn(usize) -> bool,
    parent: impl Fn(usize) -> Option<usize>,
    shapes: ShapeSource<'a>,
) -> RenderResult<Option<usize>> {
    let info = ImageInfo::new((1, 1), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut probe =
        surfaces::raster(&info, None, None).ok_or("cannot allocate editor hit pixel")?;
    let mut chain = Vec::new();
    for (row, entry) in scene.iter().enumerate().rev() {
        if !selectable(row) || entry.node.shape().is_none() || entry.world_opacity as f32 == 0. {
            continue;
        }
        chain.clear();
        chain.extend(std::iter::successors(Some(row), |&i| parent(i)));
        let canvas = probe.canvas();
        canvas.reset_matrix();
        canvas.translate((-point.0.floor() as f32, -point.1.floor() as f32));
        draw_sampled(
            canvas,
            chain.iter().rev().map(|&i| (scene[i], i == row)),
            LAYER_BUDGET_PIXELS,
            shapes,
        )?;
        let pixel = probe.peek_pixels().ok_or("cannot read editor hit pixel")?;
        if pixel.bytes().ok_or("empty editor hit pixel")?[3] != 0 {
            return Ok(Some(row));
        }
    }
    Ok(None)
}

/// Bounds of visible authored paint in the selected node or subtree, inside the canvas.
pub fn bounds<'a>(
    size: Canvas,
    entries: impl IntoIterator<Item = Draw<'a>>,
) -> RenderResult<Option<[f64; 4]>> {
    bounds_with(size, entries, ShapeSource::Authored)
}

/// Bounds of visible paint, using shapes from the same graph and time as the entries.
pub fn bounds_at<'a>(
    graph: &'a Graph,
    seconds: f64,
    entries: impl IntoIterator<Item = Draw<'a>>,
) -> RenderResult<Option<[f64; 4]>> {
    bounds_with(
        graph.canvas(),
        entries,
        ShapeSource::Sampled(graph, seconds),
    )
}

fn bounds_with<'a>(
    size: Canvas,
    entries: impl IntoIterator<Item = Draw<'a>>,
    shapes: ShapeSource<'a>,
) -> RenderResult<Option<[f64; 4]>> {
    let (w, h) = (size.width as usize, size.height as usize);
    let info = ImageInfo::new(
        (w as i32, h as i32),
        ColorType::Alpha8,
        AlphaType::Premul,
        None,
    );
    let mut mask =
        surfaces::raster(&info, None, None).ok_or("cannot allocate editor selection mask")?;
    draw_sampled(mask.canvas(), entries, layer_budget(size), shapes)?;
    let pixmap = mask
        .peek_pixels()
        .ok_or("cannot read editor selection mask")?;
    let bytes = pixmap.bytes().ok_or("empty editor selection mask")?;
    let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
    for (y, row) in bytes.chunks(pixmap.row_bytes()).enumerate() {
        let row = &row[..w];
        if let Some(x) = row.iter().position(|&a| a != 0) {
            left = left.min(x);
            right = right.max(row.iter().rposition(|&a| a != 0).unwrap() + 1);
            top = top.min(y);
            bottom = y + 1;
        }
    }
    Ok((left < right).then(|| {
        [
            left as f64,
            top as f64,
            (right - left) as f64,
            (bottom - top) as f64,
        ]
    }))
}

// Isolated raster pass: omitted rows are invisible, and entries marked false
// retain ancestor opacity without painting that ancestor's own shape.
fn draw_sampled<'a>(
    canvas: &skia_safe::Canvas,
    entries: impl IntoIterator<Item = Draw<'a>>,
    max_layers: usize,
    shapes: ShapeSource<'a>,
) -> RenderResult<()> {
    let base = canvas.local_to_device_as_3x3();
    canvas.clear(Color::TRANSPARENT);
    let mut layers = Vec::new();
    for (entry, paints_shape) in entries {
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
        if entry.world_opacity as f32 == 0. || (xx == 0. && yx == 0.) {
            continue;
        }
        let opacity = entry.local_opacity as f32;
        if opacity < 1. {
            if layers.len() == max_layers {
                return Err("graph opacity layers exceed raster memory budget".into());
            }
            canvas.reset_matrix();
            canvas.save_layer_alpha_f(None, opacity);
            layers.push(entry.depth);
        }
        let shape = match (paints_shape, shapes) {
            (false, _) => None,
            (true, ShapeSource::Authored) => entry.node.shape().map(Cow::Borrowed),
            (true, ShapeSource::Sampled(graph, seconds)) => {
                sampled_shape(graph, entry.node, seconds)?
            }
        };
        if let Some(shape) = shape {
            canvas.set_matrix(&base.into());
            canvas.concat(&Matrix::new_all(
                xx as f32, xy as f32, tx as f32, yx as f32, yy as f32, ty as f32, 0., 0., 1.,
            ));
            match shapes {
                ShapeSource::Authored => draw_shape(canvas, &shape),
                ShapeSource::Sampled(graph, _) => super::draw_painted_shape(
                    canvas,
                    &shape,
                    super::StylePaint::for_node(graph, entry.node),
                ),
            }
        }
    }
    canvas.restore_to_count(1);
    Ok(())
}

fn layer_budget(size: Canvas) -> usize {
    LAYER_BUDGET_PIXELS / (size.width as usize * size.height as usize)
}
