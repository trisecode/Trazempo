//! AppKit-independent project state and top-down, logical-point geometry.
use std::collections::HashMap;
use trazempo_pose::graph::{Canvas, Graph};
use trazempo_viewer::{
    RenderResult,
    graph_playback::{GraphPreview, fit_canvas},
};

pub type Rect = [f64; 4];

pub struct Layout {
    pub layers: Rect,
    pub viewport: Rect,
    pub inspector: Rect,
    pub timeline: Rect,
}

impl Layout {
    pub const MIN_SIZE: (f64, f64) = (840., 460.);

    pub fn new(width: f64, height: f64) -> Self {
        let (top, bottom, left, right) = (48., 104., 212., 220.);
        let middle = (height - top - bottom).max(0.);
        Self {
            layers: [0., top, left, middle],
            viewport: [left + 1., top, (width - left - right - 2.).max(0.), middle],
            inspector: [width - right, top, right, middle],
            timeline: [0., top + middle, width, bottom],
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Zoom(i8);

pub enum ZoomAction {
    In,
    Out,
    Fit,
}

pub struct ViewTransform {
    pub image: Rect,
    pub scale: f64,
    viewport: Rect,
}

impl Zoom {
    pub fn apply(&mut self, action: ZoomAction) {
        self.0 = match action {
            ZoomAction::In => (self.0 + 1).min(8),
            ZoomAction::Out => (self.0 - 1).max(-8),
            ZoomAction::Fit => 0,
        };
    }

    pub fn transform(self, canvas: Canvas, (width, height): (f64, f64)) -> ViewTransform {
        let [_, _, fitted_w, fitted_h] =
            fit_canvas(canvas, ((width - 40.).max(0.), (height - 40.).max(0.)));
        let factor = 1.25_f64.powi(i32::from(self.0));
        let (w, h) = (fitted_w * factor, fitted_h * factor);
        ViewTransform {
            image: [(width - w) * 0.5, (height - h) * 0.5, w, h],
            scale: w / f64::from(canvas.width),
            viewport: [0., 0., width, height],
        }
    }
}

impl ViewTransform {
    /// Convert a visible viewport point to top-down native canvas pixels.
    #[allow(dead_code)] // Used by the next canvas interaction slice.
    pub fn canvas_point(&self, (x, y): (f64, f64)) -> Option<(f64, f64)> {
        let inside = |[l, t, w, h]: Rect| x >= l && x < l + w && y >= t && y < t + h;
        let [left, top, _, _] = self.image;
        (inside(self.viewport) && inside(self.image))
            .then(|| ((x - left) / self.scale, (y - top) / self.scale))
    }
}

pub struct Workspace<'a> {
    pub preview: GraphPreview<'a>,
    graph: &'a Graph,
}

impl<'a> Workspace<'a> {
    pub fn new(graph: &'a Graph) -> RenderResult<Self> {
        Ok(Self {
            preview: GraphPreview::new(graph)?,
            graph,
        })
    }

    pub fn layers(&self) -> Vec<(&'a str, usize)> {
        let mut depths = HashMap::new();
        self.graph
            .draw_order()
            .map(|node| {
                let depth = node.parent().map_or(0, |parent| depths[parent] + 1);
                depths.insert(node.id(), depth);
                (node.id(), depth)
            })
            .collect()
    }
}
