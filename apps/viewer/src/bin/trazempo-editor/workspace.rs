//! AppKit-independent project state and top-down, logical-point geometry.
use std::{borrow::Cow, collections::HashMap};
use trazempo_pose::graph::{Canvas, Graph};
use trazempo_viewer::{
    RenderResult,
    graph_playback::{GraphPreview, fit_canvas},
    graph_stage::editor as raster,
};

#[path = "workspace/audio.rs"]
mod audio;
#[path = "workspace/prefetch.rs"]
pub(crate) mod prefetch;
#[path = "workspace/characters.rs"]
pub mod characters;
#[path = "workspace/contacts.rs"]
pub(crate) mod contacts;
#[path = "workspace/dialogue.rs"]
mod dialogue;
#[path = "editing.rs"]
pub mod editing;
#[path = "export.rs"]
pub mod export;
#[path = "workspace/facing.rs"]
mod facing;
#[path = "workspace/hand_swap.rs"]
mod hand_swap;
#[path = "history.rs"]
mod history;
#[path = "project.rs"]
pub mod project;
#[path = "properties.rs"]
pub mod properties;
#[path = "workspace/style.rs"]
mod style;
#[path = "timeline.rs"]
pub mod timeline;

pub type Rect = [f64; 4];

pub struct Layout {
    pub layers: Rect,
    pub viewport: Rect,
    pub inspector: Rect,
    pub timeline: Rect,
}

impl Layout {
    pub const MIN_SIZE: (f64, f64) = (840., 540.);

    pub fn new(width: f64, height: f64) -> Self {
        let (top, bottom, left, right) = (48., 184., 212., 220.);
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

#[derive(Clone, Copy, PartialEq)]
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
    pub fn in_viewport(&self, (x, y): (f64, f64)) -> bool {
        let [_, _, w, h] = self.viewport;
        (0. ..w).contains(&x) && (0. ..h).contains(&y)
    }

    /// Convert a visible viewport point to top-down native canvas pixels.
    pub fn canvas_point(&self, (x, y): (f64, f64)) -> Option<(f64, f64)> {
        let inside = |[l, t, w, h]: Rect| x >= l && x < l + w && y >= t && y < t + h;
        let [left, top, _, _] = self.image;
        (self.in_viewport((x, y)) && inside(self.image))
            .then(|| ((x - left) / self.scale, (y - top) / self.scale))
    }

    /// Output frame and thirds in viewport points. The native pane clips the
    /// rules without moving them when the image extends past the viewport.
    pub fn framing_guides(&self) -> Option<[Rect; 8]> {
        let [x, y, w, h] = self.image;
        let line = 1_f64.min(w / 3.).min(h / 3.);
        (line > 0.).then(|| {
            [
                [x, y, w, line],
                [x, y + h - line, w, line],
                [x, y, line, h],
                [x + w - line, y, line, h],
                [x + w / 3. - line / 2., y, line, h],
                [x + w * 2. / 3. - line / 2., y, line, h],
                [x, y + h / 3. - line / 2., w, line],
                [x, y + h * 2. / 3. - line / 2., w, line],
            ]
        })
    }

    pub fn visible_bounds(&self, [x, y, w, h]: Rect) -> Option<Rect> {
        let [left, top, _, _] = self.image;
        let [_, _, vw, vh] = self.viewport;
        let s = self.scale;
        let (l, t) = ((left + s * x).max(0.), (top + s * y).max(0.));
        let (r, b) = ((left + s * (x + w)).min(vw), (top + s * (y + h)).min(vh));
        (r > l && b > t).then_some([l, t, r - l, b - t])
    }
}

#[derive(Clone, Copy, Default)]
pub struct LayerFlags {
    pub hidden: bool,
    pub locked: bool,
}

impl LayerFlags {
    pub fn selectable(self) -> bool {
        !self.hidden && !self.locked
    }
}

struct Layer<'a> {
    id: &'a str,
    parent: Option<usize>,
    depth: usize,
    own: LayerFlags,
    effective: LayerFlags,
}

#[derive(Clone, Copy)]
pub enum TargetKind {
    Arm,
    Foot,
}

impl TargetKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Arm => "Arm Target",
            Self::Foot => "Foot Target",
        }
    }
}

pub struct Workspace<'a> {
    pub preview: GraphPreview<'a>,
    graph: &'a Graph,
    edits: editing::Edits,
    audio: Option<audio::History>,
    playback: Option<audio::Playback<'a>>,
    // The validated disk baseline may differ from the project's initial open.
    initialized_audio: Option<project::AudioSnapshot>,
    dialogue: Option<dialogue::Score>,
    contacts: Option<contacts::Lane>,
    original: Option<Graph>,
    scratch: Vec<u8>,
    layers: Vec<Layer<'a>>,
    selected: Option<usize>,
}

impl<'a> Workspace<'a> {
    pub fn new(graph: &'a Graph) -> RenderResult<Self> {
        let mut rows = HashMap::new();
        let mut layers: Vec<Layer> = Vec::new();
        for node in graph.draw_order() {
            let parent = node.parent().map(|id| rows[id]);
            rows.insert(node.id(), layers.len());
            layers.push(Layer {
                id: node.id(),
                parent,
                depth: parent.map_or(0, |i: usize| layers[i].depth + 1),
                own: LayerFlags::default(),
                effective: LayerFlags::default(),
            });
        }
        Ok(Self {
            preview: GraphPreview::new(graph)?,
            graph,
            edits: editing::Edits::default(),
            audio: None,
            playback: None,
            initialized_audio: None,
            dialogue: None,
            contacts: None,
            original: None,
            scratch: Vec::new(),
            layers,
            selected: None,
        })
    }

    pub fn current_graph(&self) -> &Graph {
        self.original
            .as_ref()
            .or_else(|| self.edits.current())
            .unwrap_or_else(|| self.edited_base())
    }

    pub fn committed_graph(&self) -> &Graph {
        self.edits.committed().unwrap_or_else(|| self.edited_base())
    }

    pub(crate) fn display_graph(&self) -> Cow<'_, Graph> {
        let graph = self.current_graph();
        if self.is_original() {
            Cow::Borrowed(graph)
        } else {
            self.with_contact_graph(graph)
        }
    }

    fn edited_base(&self) -> &Graph {
        self.dialogue.as_ref().map_or(self.graph, |score| &score.base)
    }

    pub fn is_original(&self) -> bool {
        self.original.is_some()
    }

    pub fn toggle_comparison(&mut self) -> RenderResult<()> {
        let original = (!self.is_original())
            .then(|| self.graph.with_adjustments(None))
            .transpose()?;
        let next = match original.as_ref() {
            Some(graph) => Cow::Borrowed(graph),
            None => self.with_contact_graph(
                self.edits.committed().unwrap_or_else(|| {
                    self.dialogue.as_ref().map_or(self.graph, |score| &score.base)
                }),
            ),
        };
        validate_raster(&next, &self.layers, self.preview.frame(), &mut self.scratch)?;
        drop(next);
        self.cancel_drag();
        self.original = original;
        Ok(())
    }

    pub fn canvas(&self) -> Canvas {
        self.graph.canvas()
    }

    pub fn layers(&self) -> Vec<(&'a str, usize)> {
        self.layers
            .iter()
            .map(|layer| (layer.id, layer.depth))
            .collect()
    }

    pub fn selected_row(&self) -> Option<usize> {
        self.selected
    }

    pub fn selected_id(&self) -> Option<&'a str> {
        self.selected.map(|i| self.layers[i].id)
    }

    /// Camera2D is represented by ordinary groups, not a graph node kind.
    pub fn camera_selected(&self) -> bool {
        let Some((stem, "anchor" | "lens" | "focus")) =
            self.selected_id().and_then(|id| id.rsplit_once("--"))
        else {
            return false;
        };
        let mut parent = None;
        for role in ["anchor", "lens", "focus"] {
            let Some(node) = self.graph.node(&format!("{stem}--{role}")) else {
                return false;
            };
            if node.parent() != parent
                || node.shape().is_some()
                || node.arm().is_some()
                || node.visual_link().is_some()
            {
                return false;
            }
            parent = Some(node.id());
        }
        true
    }

    pub fn selected_parent(&self) -> Option<usize> {
        self.selected.and_then(|i| self.layers[i].parent)
    }

    pub fn select_parent(&mut self) {
        if let Some(i) = self.selected_parent() {
            self.select_row(i);
        }
    }

    fn target_ancestor(&self) -> Option<usize> {
        std::iter::successors(self.selected_parent(), |&i| self.layers[i].parent)
            .find(|&i| self.target_kind(i).is_some() && self.layers[i].effective.selectable())
    }

    pub fn target_ancestor_kind(&self) -> Option<TargetKind> {
        self.target_ancestor().and_then(|row| self.target_kind(row))
    }

    pub fn select_arm_target(&mut self) -> bool {
        let Some(row) = self.target_ancestor() else {
            return false;
        };
        self.select_row(row);
        true
    }

    pub fn selected_is_arm_target(&self) -> bool {
        self.selected_target_kind().is_some()
    }

    pub fn selected_target_kind(&self) -> Option<TargetKind> {
        self.selected_row().and_then(|row| self.target_kind(row))
    }

    fn target_kind(&self, row: usize) -> Option<TargetKind> {
        let node = self.graph.node(self.layers[row].id)?;
        node.arm()?;
        Some(if node.parent_space_target() {
            TargetKind::Foot
        } else {
            TargetKind::Arm
        })
    }

    pub fn select_row(&mut self, row: usize) {
        self.cancel_drag();
        if self.layers[row].effective.selectable() {
            self.selected = Some(row);
        }
    }

    pub fn pick(&mut self, view: &ViewTransform, point: (f64, f64)) -> RenderResult<()> {
        self.cancel_drag();
        self.selected = match view.canvas_point(point) {
            Some(point) => {
                let graph = self.display_graph();
                let seconds = self.seconds();
                raster::pick_at(
                    &graph,
                    seconds,
                    &graph.sample(seconds)?,
                    point,
                    |i| self.layers[i].effective.selectable(),
                    |i| self.layers[i].parent,
                )?
            }
            None => None,
        };
        Ok(())
    }

    pub fn flags(&self, row: usize) -> (LayerFlags, LayerFlags) {
        (self.layers[row].own, self.inherited(row))
    }

    pub fn toggle_hidden(&mut self, row: usize) {
        self.layers[row].own.hidden ^= true;
        self.refresh_flags();
    }

    pub fn toggle_lock(&mut self, row: usize) {
        self.layers[row].own.locked ^= true;
        self.refresh_flags();
    }

    pub fn render_layers(&self, pixels: &mut [u8]) -> RenderResult<()> {
        render(
            &self.display_graph(),
            &self.layers,
            self.preview.frame(),
            pixels,
        )
    }

    /// Stage the native view's frame so a failed sample never replaces its bitmap.
    pub fn copy_frame(&mut self, pixels: &mut [u8]) -> RenderResult<()> {
        let mut scratch = std::mem::take(&mut self.scratch);
        let result = resize_raster(self.canvas(), &mut scratch)
            .and_then(|()| self.render_layers(&mut scratch));
        if result.is_ok() {
            pixels.copy_from_slice(&scratch);
        }
        self.scratch = scratch;
        result
    }

    pub fn selection_bounds(&self) -> RenderResult<Option<Rect>> {
        let Some(row) = self.selected else {
            return Ok(None);
        };
        let graph = self.display_graph();
        let seconds = self.seconds();
        let entries = graph.sample(seconds)?;
        let ancestors: Vec<_> =
            std::iter::successors(self.selected_parent(), |&i| self.layers[i].parent).collect();
        let children = entries[row + 1..]
            .iter()
            .take_while(|e| e.depth > entries[row].depth);
        let subtree = std::iter::once(&entries[row])
            .chain(children)
            .enumerate()
            .filter(|(i, _)| !self.layers[row + i].effective.hidden)
            .map(|(_, &entry)| (entry, true));
        raster::bounds_at(
            &graph,
            seconds,
            ancestors
                .into_iter()
                .rev()
                .map(|i| (entries[i], false))
                .chain(subtree),
        )
    }

    fn seconds(&self) -> f64 {
        f64::from(self.preview.frame()) / f64::from(self.graph.fps())
    }

    fn inherited(&self, row: usize) -> LayerFlags {
        self.layers[row]
            .parent
            .map_or_else(LayerFlags::default, |i| self.layers[i].effective)
    }

    fn refresh_flags(&mut self) {
        self.cancel_drag();
        for i in 0..self.layers.len() {
            let (own, inherited) = self.flags(i);
            self.layers[i].effective = LayerFlags {
                hidden: own.hidden || inherited.hidden,
                locked: own.locked || inherited.locked,
            };
        }
        self.selected = self
            .selected
            .filter(|&i| self.layers[i].effective.selectable());
    }
}

fn render(graph: &Graph, layers: &[Layer<'_>], frame: u32, pixels: &mut [u8]) -> RenderResult<()> {
    let seconds = f64::from(frame) / f64::from(graph.fps());
    let sample = graph.sample(seconds)?;
    let entries = sample
        .into_iter()
        .zip(layers)
        .filter(|(_, layer)| !layer.effective.hidden)
        .map(|(entry, _)| (entry, true));
    raster::render_at(graph, seconds, pixels, entries)
}

fn validate_raster(
    graph: &Graph,
    layers: &[Layer<'_>],
    frame: u32,
    scratch: &mut Vec<u8>,
) -> RenderResult<()> {
    resize_raster(graph.canvas(), scratch)?;
    render(graph, layers, frame, scratch)
}

fn resize_raster(canvas: Canvas, scratch: &mut Vec<u8>) -> RenderResult<()> {
    let len = canvas.width as usize * canvas.height as usize * 4;
    if scratch.len() != len {
        scratch.try_reserve_exact(len)?;
        scratch.resize(len, 0);
    }
    Ok(())
}
