//! Native layer controls and the clipped, display-only selection overlay.
use super::*;
use crate::workspace::TargetKind;
use objc2_app_kit::{NSControlSize, NSFrameRectWithWidth, NSTextAlignment};

const SELECT_PARENT: isize = -1;
const SELECT_TARGET: isize = -2;

struct Row {
    id: String,
    select: Retained<NSControl>,
    hide: Retained<NSControl>,
    lock: Retained<NSControl>,
}

pub(super) struct SelectionUi {
    pub scroll: Retained<NSView>,
    pub marker: Retained<Marker>,
    body: Retained<EditorView>,
    rows: Vec<Row>,
    id: Retained<NSTextField>,
    parent: Retained<NSControl>,
    target: Retained<NSControl>,
    selected: Cell<Option<usize>>,
}

impl SelectionUi {
    pub fn new(root: &EditorView, clip: &NSView, inspector: &EditorView, ws: &Workspace) -> Self {
        let layers = ws.layers();
        let mut width: f64 = 194.;
        let height = 8. + 24. * layers.len().max(1) as f64;
        let body = EditorView::new([0., 0., width, height], root.mtm());
        if layers.is_empty() {
            label(
                &body,
                "No layers in this project",
                [16., 0., 174., 20.],
                12.,
                MUTED,
            );
        }
        let rows = layers
            .into_iter()
            .enumerate()
            .map(|(i, (id, depth))| {
                let (x, y) = (62. + 12. * depth as f64, 24. * i as f64);
                let tag = 3 * i as isize;
                let select = layer_button(root, &body, id, id, tag, [x, y, 0., 22.]);
                unsafe {
                    let _: () = msg_send![&select, setBordered: false];
                }
                select.setAlignment(NSTextAlignment::Left);
                select.sizeToFit();
                let w = select.frame().size.width + 20.; // room for the selection chevron
                select.setFrame(rect([x, y, w, 22.]));
                panel_context::layer_copy_menu(root, &select, id);
                width = width.max(x + w + 4.);
                let hide = layer_button(
                    root,
                    &body,
                    "H",
                    &format!("Hide {id}"),
                    tag + 1,
                    [6., y, 25., 22.],
                );
                let lock = layer_button(
                    root,
                    &body,
                    "L",
                    &format!("Lock {id}"),
                    tag + 2,
                    [32., y, 25., 22.],
                );
                for control in [&hide, &lock] {
                    control.setControlSize(NSControlSize::Small);
                    // NSButtonTypePushOnPushOff; the native highlight reflects the effective flag.
                    unsafe {
                        let _: () = msg_send![control, setButtonType: 1usize];
                    }
                }
                Row {
                    id: id.into(),
                    select,
                    hide,
                    lock,
                }
            })
            .collect();
        body.setFrameSize(NSSize::new(width, height));
        let scroll = scroll_view(root, &body, true);
        let id = panel_context::readout(
            inspector,
            "Selected layer ID",
            "No selection",
            [16., 4., 186., 20.],
            12.,
            TEXT,
        );
        let parent = layer_button(
            root,
            inspector,
            "Select Parent",
            "Select Parent",
            SELECT_PARENT,
            [16., 26., 112., 23.],
        );
        parent.setEnabled(false);
        let target = layer_button(
            root,
            inspector,
            TargetKind::Arm.title(),
            "Select nearest arm target",
            SELECT_TARGET,
            [128., 26., 88., 23.],
        );
        target.setHidden(true);
        let marker = Marker::new(root.mtm());
        clip.addSubview(&marker);
        Self {
            scroll,
            marker,
            body,
            rows,
            id,
            parent,
            target,
            selected: Cell::new(None),
        }
    }

    /// Returns whether the visible raster needs refreshing.
    pub fn apply(&self, tag: isize, ws: &mut Workspace) -> bool {
        if tag == SELECT_PARENT {
            ws.select_parent();
            return false;
        }
        if tag == SELECT_TARGET {
            ws.select_arm_target();
            return false;
        }
        let row = tag as usize / 3;
        let (_, inherited) = ws.flags(row);
        let repaint = match tag % 3 {
            1 if !inherited.hidden => {
                ws.toggle_hidden(row);
                true
            }
            2 if !inherited.locked => {
                ws.toggle_lock(row);
                false
            }
            0 => {
                ws.select_row(row);
                return false;
            }
            _ => return false,
        };
        for (i, row) in self.rows.iter().enumerate() {
            let (own, inherited) = ws.flags(i);
            row.select
                .setEnabled(!own.hidden && !own.locked && !inherited.hidden && !inherited.locked);
            for (control, flag, ancestor) in [
                (&row.hide, own.hidden, inherited.hidden),
                (&row.lock, own.locked, inherited.locked),
            ] {
                control.setEnabled(!ancestor);
                unsafe {
                    let _: () = msg_send![control, setState: isize::from(flag || ancestor)];
                }
            }
        }
        repaint
    }

    pub fn sync(&self, ws: &Workspace, reveal: bool) {
        let selected = ws.selected_row();
        let previous = self.selected.replace(selected);
        if previous != selected {
            for (index, highlighted) in [(previous, false), (selected, true)] {
                let Some(i) = index else { continue };
                let row = &self.rows[i];
                let title = if highlighted {
                    format!("▸ {}", row.id)
                } else {
                    row.id.clone()
                };
                unsafe {
                    let _: () = msg_send![&row.select, setTitle: &*NSString::from_str(&title)];
                    let _: () = msg_send![&row.select, setContentTintColor: &*color(if highlighted { MINT } else { TEXT })];
                }
            }
        }
        if let Some(i) = selected.filter(|_| reveal) {
            let row = self.rows[i].select.frame();
            let _ = self.body.scrollRectToVisible(rect([
                row.origin.x,
                row.origin.y,
                row.size.width.min(90.),
                row.size.height,
            ]));
        }
        panel_context::set_readout(&self.id, ws.selected_id().unwrap_or("No selection"));
        self.parent.setEnabled(ws.selected_parent().is_some());
        let target = ws.target_ancestor_kind();
        if let Some(kind) = target {
            let title = NSString::from_str(kind.title());
            let hint = NSString::from_str(match kind {
                TargetKind::Arm => "Select nearest arm target",
                TargetKind::Foot => "Select nearest planted foot target",
            });
            unsafe {
                let _: () = msg_send![&self.target, setTitle: &*title];
                let _: () = msg_send![&self.target, setAccessibilityLabel: &*hint];
            }
            self.target.setToolTip(Some(&hint));
        }
        self.target.setHidden(target.is_none());
    }
}

fn layer_button(
    root: &EditorView,
    parent: &EditorView,
    title: &str,
    name: &str,
    tag: isize,
    frame: Rect,
) -> Retained<NSControl> {
    let control = button(root, title, name, sel!(changeLayer:));
    control.setTag(tag);
    control.setFrame(rect(frame));
    parent.addSubview(&control);
    control
}

#[derive(Default)]
pub(super) struct MarkerDrawing(Cell<(Option<Rect>, Option<editing_ui::Handles>)>);

impl MarkerDrawing {
    fn update(&self, bounds: Option<Rect>, handles: Option<editing_ui::Handles>) -> bool {
        let next = (bounds, handles);
        // An empty or unchanged transparent overlay must not dirty the viewport.
        self.0.replace(next) != next
    }
}

define_class!(
    #[unsafe(super(NSView))]
    #[name = "TrazempoSelectionMarker"]
    #[thread_kind = MainThreadOnly]
    #[ivars = MarkerDrawing]
    pub(super) struct Marker;

    impl Marker {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) {
            let (bounds, handles) = self.ivars().0.get();
            if let Some([x, y, w, h]) = bounds {
                let frame = rect([x - 1., y - 1., w + 2., h + 2.]);
                color(GRAPHITE).setFill();
                NSFrameRectWithWidth(frame, 3.);
                color(MINT).setFill();
                NSFrameRectWithWidth(rect([x, y, w.max(1.), h.max(1.)]), 1.);
            }
            if let Some(handles) = handles {
                editing_ui::paint_handles(handles);
            }
        }
    }
);

impl Marker {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(MarkerDrawing::default());
        unsafe { msg_send![super(this), initWithFrame: rect([0.; 4])] }
    }

    pub fn update(&self, bounds: Option<Rect>, handles: Option<editing_ui::Handles>) {
        if self.ivars().update(bounds, handles) {
            self.setNeedsDisplay(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_marker_dirties_only_changed_drawing() {
        let drawing = MarkerDrawing::default();
        assert!(!drawing.update(None, None), "unselected startup must not redraw the empty overlay");
        let bounds = Some([1., 2., 10., 20.]);
        let transform = Zoom::default().transform(Canvas { width: 100, height: 100 }, (100., 100.));
        let handles = project_selection_handles(&transform, Point(50., 50.), false);
        assert!(handles.is_some());
        assert!(drawing.update(bounds, handles), "selection added");
        assert!(!drawing.update(bounds, handles), "same selected pose");
        assert!(drawing.update(bounds, None), "Play hides handles even if the bounds are unchanged");
        assert!(!drawing.update(bounds, None), "stable playback bounds");
        assert!(drawing.update(Some([2., 2., 10., 20.]), None), "moving selection");
        assert!(drawing.update(None, None), "clearing must erase the old drawing");
        assert!(!drawing.update(None, None), "already clear");
    }
}
