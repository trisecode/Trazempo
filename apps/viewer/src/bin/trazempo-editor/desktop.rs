//! AppKit adapter: native controls and display-only composition of the graph raster.
use super::workspace::{Layout, Rect, ViewTransform, Workspace, Zoom, ZoomAction};
#[path = "selection_ui.rs"]
mod selection_ui;
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::{AnyObject, Sel},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBitmapImageRep, NSColor,
    NSControl, NSDeviceRGBColorSpace, NSEventMask, NSEventType, NSImage, NSImageScaling,
    NSImageView, NSMenu, NSRectFill, NSTextField, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{
    NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize, NSString, ns_string,
};
use selection_ui::SelectionUi;
use std::{
    cell::{Cell, OnceCell},
    path::Path,
    ptr,
};
use trazempo_pose::graph::{Canvas, Graph, VERSION};
use trazempo_viewer::RenderResult;

const GRAPHITE: u32 = 0x121417;
const PANEL: u32 = 0x1b1e23;
const EDGE: u32 = 0x30353b;
const TEXT: u32 = 0xe5e9ee;
const MUTED: u32 = 0xadb6c1;
const MINT: u32 = 0xa0e0c6;

struct Controls {
    canvas: Canvas,
    zoom: Cell<Zoom>,
    clip: Retained<NSView>,
    image: Retained<NSImageView>,
    bitmap: Retained<NSBitmapImageRep>,
    selection: SelectionUi,
    marker_bounds: Cell<Option<Rect>>,
    layer_action: Cell<Option<isize>>,
    inspector: Retained<EditorView>,
    timeline: Retained<EditorView>,
    last: u32,
    marks: Vec<(u32, Retained<NSTextField>)>,
    buttons: [Retained<NSControl>; 3],
    scale: Retained<NSTextField>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[name = "TrazempoWorkspaceView"]
    #[thread_kind = MainThreadOnly]
    #[ivars = OnceCell<Controls>]
    struct EditorView;

    impl EditorView {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }

        #[unsafe(method(resizeSubviewsWithOldSize:))]
        fn resize(&self, _: NSSize) { self.arrange(); }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) { self.paint(); }

        #[unsafe(method(changeLayer:))]
        fn change_layer(&self, sender: &NSControl) {
            if let Some(ui) = self.ivars().get() {
                ui.layer_action.set(Some(sender.tag()));
            }
        }

        #[unsafe(method(changeZoom:))]
        fn change_zoom(&self, sender: &NSControl) {
            if let Some(ui) = self.ivars().get() {
                let mut zoom = ui.zoom.get();
                zoom.apply(match sender.tag() {
                    0 => ZoomAction::Out,
                    1 => ZoomAction::In,
                    _ => ZoomAction::Fit,
                });
                ui.zoom.set(zoom);
                self.arrange();
            }
        }
    }
);

impl EditorView {
    fn new(frame: Rect, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(OnceCell::new());
        unsafe { msg_send![super(this), initWithFrame: rect(frame)] }
    }

    fn size(&self) -> (f64, f64) {
        let size = self.bounds().size;
        (size.width, size.height)
    }

    fn layout(&self) -> Layout {
        let (w, h) = self.size();
        Layout::new(w, h)
    }

    fn arrange(&self) {
        let Some(ui) = self.ivars().get() else { return };
        let (width, _) = self.size();
        let layout = self.layout();
        let [_, _, w, h] = layout.viewport;
        ui.clip.setFrame(rect(layout.viewport));
        let transform = ui.zoom.get().transform(ui.canvas, (w, h));
        ui.image.setFrame(rect(transform.image));
        ui.selection.marker.setFrame(rect([0., 0., w, h]));
        position_marker(ui, &transform);
        ui.selection
            .scroll
            .setFrame(rect([0., 84., layout.layers[2], (h - 44.).max(0.)]));
        ui.inspector.setFrame(rect(layout.inspector));
        ui.timeline.setFrame(rect(layout.timeline));
        for (frame, label) in &ui.marks {
            label.setFrame(rect([ruler_x(*frame, ui.last, width) - 8., 79., 58., 17.]));
        }
        let x = layout.inspector[0] - 185.;
        for (i, button) in ui.buttons.iter().enumerate() {
            button.setFrame(rect([
                x + i as f64 * 34.,
                10.,
                if i == 2 { 46. } else { 32. },
                28.,
            ]));
        }
        ui.scale.setFrame(rect([x + 123., 16., 59., 18.]));
        ui.scale.setStringValue(&NSString::from_str(&format!(
            "{:.0}%",
            transform.scale * 100.
        )));
        self.setNeedsDisplay(true);
    }

    fn paint(&self) {
        let Some(ui) = self.ivars().get() else { return };
        let (w, h) = self.size();
        let layout = self.layout();
        let [vx, vy, vw, vh] = layout.viewport;
        let [ix, iy, iw, ih] = ui.zoom.get().transform(ui.canvas, (vw, vh)).image;
        fill(GRAPHITE, [0., 0., w, h]);
        for pane in [
            layout.layers,
            layout.inspector,
            layout.timeline,
            [0., 0., w, 48.],
        ] {
            fill(PANEL, pane);
        }
        // Matte follows the image but never paints outside the canvas pane.
        fill(
            0x272c32,
            [vx + ix.max(0.), vy + iy.max(0.), iw.min(vw), ih.min(vh)],
        );
        let y = layout.timeline[1];
        for rule in [
            [0., 47., w, 1.],
            [vx - 1., vy, 1., vh],
            [vx + vw, vy, 1., vh],
            [0., y, w, 1.],
            [24., y + 72., w - 72., 1.],
        ] {
            fill(EDGE, rule);
        }
        for frame in (0..=ui.last).step_by(ui.last.div_ceil(96).max(1) as usize) {
            fill(EDGE, [ruler_x(frame, ui.last, w), y + 68., 1., 4.]);
        }
        for (frame, _) in &ui.marks {
            fill(
                if *frame == 0 { MINT } else { MUTED },
                [ruler_x(*frame, ui.last, w), y + 61., 1., 12.],
            );
        }
    }
}

fn position_marker(ui: &Controls, transform: &ViewTransform) {
    ui.selection.marker.update(
        ui.marker_bounds
            .get()
            .and_then(|r| transform.visible_bounds(r)),
    );
}

fn refresh_selection(root: &EditorView, ws: &Workspace, reveal: bool) -> RenderResult<()> {
    let ui = root.ivars().get().unwrap();
    ui.selection.sync(ws, reveal);
    ui.marker_bounds.set(ws.selection_bounds()?);
    let [_, _, w, h] = root.layout().viewport;
    position_marker(ui, &ui.zoom.get().transform(ui.canvas, (w, h)));
    Ok(())
}

fn ruler_x(frame: u32, last: u32, width: f64) -> f64 {
    24. + (width - 72.) * f64::from(frame) / f64::from(last.max(1))
}

pub fn run(graph: &Graph, project: &Path) -> RenderResult<()> {
    let mut workspace = Workspace::new(graph)?;
    let name = project
        .file_name()
        .unwrap_or(project.as_os_str())
        .to_string_lossy();
    autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().ok_or("editor must run on the main thread")?;
        let app = NSApplication::sharedApplication(mtm);
        if !app.setActivationPolicy(NSApplicationActivationPolicy::Regular) {
            return Err("cannot activate the macOS editor".into());
        }
        install_menu(&app, mtm);
        app.finishLaunching();
        let frame = [0., 0., 1200., 760.];
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect(frame),
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            let appearance: Option<Retained<AnyObject>> = msg_send![class!(NSAppearance), appearanceNamed: ns_string!("NSAppearanceNameDarkAqua")];
            let _: () = msg_send![&window, setAppearance: appearance.as_deref()];
            window
        };
        let (w, h) = Layout::MIN_SIZE;
        window.setContentMinSize(NSSize::new(w, h));
        window.setTitle(&NSString::from_str(&format!("{name} — Trazempo Editor")));
        let root = EditorView::new(frame, mtm);
        let canvas = graph.canvas();
        let count = workspace.preview.frame_count();
        let pixels = workspace.preview.render()?;
        let clip = NSView::initWithFrame(NSView::alloc(mtm), rect([0.; 4]));
        clip.setClipsToBounds(true);
        root.addSubview(&clip);
        let (image, bitmap) = image_view(canvas, pixels, mtm)?;
        clip.addSubview(&image);

        label(&root, "Trazempo", [16., 14., 82., 23.], 16., TEXT);
        label(&root, "GRAPH WORKSPACE", [108., 17., 150., 16.], 10., MUTED);
        label(&root, "LAYERS", [16., 61., 64., 19.], 11., MINT);
        label(
            &root,
            "H Hide  ·  L Lock",
            [82., 61., 120., 19.],
            11.,
            MUTED,
        );
        let inspector = EditorView::new([0.; 4], mtm);
        root.addSubview(&inspector);
        label(&inspector, "INSPECTOR", [16., 13., 186., 19.], 11., MINT);
        label(&inspector, "PROJECT", [16., 47., 186., 18.], 10., MUTED);
        label(&inspector, &name, [16., 67., 186., 22.], 16., TEXT);
        for (i, (key, value)) in [
            ("Format", format!("Graph v{VERSION}")),
            ("Canvas", format!("{} × {} px", canvas.width, canvas.height)),
            ("Duration", format!("{} s", graph.duration())),
            ("Frame rate", format!("{} fps", graph.fps())),
            ("Frames", count.to_string()),
        ]
        .iter()
        .enumerate()
        {
            let y = 108. + i as f64 * 27.;
            label(&inspector, key, [16., y, 75., 20.], 12., MUTED);
            label(&inspector, value, [93., y, 111., 20.], 12., TEXT);
        }
        let selection = SelectionUi::new(&root, &clip, &inspector, &workspace);
        let timeline = EditorView::new([0.; 4], mtm);
        root.addSubview(&timeline);
        label(&timeline, "TIMELINE", [16., 13., 80., 19.], 11., MINT);
        label(
            &timeline,
            &format!("Frame 0 / {}   ·   {} fps", count - 1, graph.fps()),
            [108., 13., 238., 19.],
            12.,
            MUTED,
        );
        let last = count - 1;
        let marks = (0..last)
            .step_by(last.div_ceil(6).max(1) as usize)
            .chain([last])
            .map(|frame| {
                (
                    frame,
                    label(&timeline, &frame.to_string(), [0.; 4], 11., MUTED),
                )
            })
            .collect();
        let buttons = [("−", "Zoom out"), ("+", "Zoom in"), ("Fit", "Fit canvas")]
            .map(|(title, name)| button(&root, title, name, sel!(changeZoom:)));
        for (i, button) in buttons.iter().enumerate() {
            button.setTag(i as isize);
            root.addSubview(button);
        }
        let scale = label(&root, "", [0.; 4], 12., MINT);
        let _ = root.ivars().set(Controls {
            canvas,
            zoom: Cell::new(Zoom::default()),
            clip,
            image,
            bitmap,
            selection,
            marker_bounds: Cell::new(None),
            layer_action: Cell::new(None),
            inspector,
            timeline,
            last,
            marks,
            buttons,
            scale,
        });
        window.setContentView(Some(&root));
        root.arrange();
        window.center();
        window.makeKeyAndOrderFront(None);
        app.activate();
        while window.isVisible() || window.isMiniaturized() || app.isHidden() {
            autoreleasepool(|_| {
                app.updateWindows();
                let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
                    NSEventMask::Any,
                    Some(&NSDate::distantFuture()),
                    unsafe { NSDefaultRunLoopMode },
                    true,
                ) else {
                    return Ok::<_, Box<dyn std::error::Error>>(());
                };
                app.sendEvent(&event);
                let ui = root.ivars().get().unwrap();
                if event.r#type() == NSEventType::LeftMouseDown
                    && event.windowNumber() == window.windowNumber()
                {
                    let p = root.convertPoint_fromView(event.locationInWindow(), None);
                    let [x, y, w, h] = root.layout().viewport;
                    if p.x >= x && p.x < x + w && p.y >= y && p.y < y + h {
                        workspace
                            .pick(&ui.zoom.get().transform(canvas, (w, h)), (p.x - x, p.y - y))?;
                        return refresh_selection(&root, &workspace, true);
                    }
                }
                if let Some(tag) = ui.layer_action.take() {
                    if ui.selection.apply(tag, &mut workspace) {
                        let len = (canvas.width * canvas.height * 4) as usize;
                        // AppKit owns this packed bitmap; all drawing and access are on the main thread.
                        let rgba =
                            unsafe { std::slice::from_raw_parts_mut(ui.bitmap.bitmapData(), len) };
                        workspace.render_layers(rgba)?;
                        if let Some(image) = ui.image.image() {
                            image.recache();
                        }
                        NSView::setNeedsDisplay(&ui.image, true);
                    }
                    refresh_selection(&root, &workspace, tag < 0 || tag % 3 == 0)?;
                }
                Ok(())
            })?;
        }
        Ok(())
    })
}

fn button(root: &EditorView, title: &str, name: &str, action: Sel) -> Retained<NSControl> {
    let control: Retained<NSControl> = unsafe {
        msg_send![class!(NSButton),
        buttonWithTitle: &*NSString::from_str(title), target: root, action: action]
    };
    let name = NSString::from_str(name);
    unsafe {
        let _: () = msg_send![&control, setAccessibilityLabel: &*name];
    }
    control.setToolTip(Some(&name));
    control
}

fn label(
    parent: &EditorView,
    text: &str,
    frame: Rect,
    size: f64,
    rgb: u32,
) -> Retained<NSTextField> {
    let text = NSString::from_str(text);
    let label = NSTextField::labelWithString(&text, parent.mtm());
    let weight: f64 = if size == 11. || size >= 16. { 0.23 } else { 0. };
    unsafe {
        let font: Retained<AnyObject> =
            msg_send![class!(NSFont), systemFontOfSize: size, weight: weight];
        let _: () = msg_send![&label, setFont: &*font];
    }
    label.setTextColor(Some(&color(rgb)));
    label.setToolTip(Some(&text));
    label.setFrame(rect(frame));
    parent.addSubview(&label);
    label
}

fn image_view(
    canvas: Canvas,
    rgba: &[u8],
    mtm: MainThreadMarker,
) -> RenderResult<(Retained<NSImageView>, Retained<NSBitmapImageRep>)> {
    let (w, h) = (canvas.width as isize, canvas.height as isize);
    // Null planes request AppKit-owned, packed premultiplied RGBA8 storage.
    let rep = unsafe { NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
        NSBitmapImageRep::alloc(), ptr::null_mut(), w, h, 8, 4, true, false, NSDeviceRGBColorSpace, w * 4, 32,
    ) }.ok_or("cannot allocate the editor canvas bitmap")?;
    let dest = rep.bitmapData();
    if dest.is_null() || rgba.len() != (w * h * 4) as usize {
        return Err("invalid editor canvas buffer".into());
    }
    unsafe { ptr::copy_nonoverlapping(rgba.as_ptr(), dest, rgba.len()) };
    let size = NSSize::new(w as f64, h as f64);
    let image = NSImage::initWithSize(NSImage::alloc(), size);
    image.addRepresentation(&rep);
    let view = NSImageView::initWithFrame(NSImageView::alloc(mtm), rect([0.; 4]));
    view.setImageScaling(NSImageScaling::ScaleAxesIndependently);
    view.setImage(Some(&image));
    Ok((view, rep))
}

fn install_menu(app: &NSApplication, mtm: MainThreadMarker) {
    let bar = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!(""));
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Trazempo Editor"));
    unsafe {
        menu.addItemWithTitle_action_keyEquivalent(
            ns_string!("Quit Trazempo Editor"),
            Some(sel!(terminate:)),
            ns_string!("q"),
        );
        bar.addItemWithTitle_action_keyEquivalent(ns_string!(""), None, ns_string!(""))
            .setSubmenu(Some(&menu));
    }
    app.setMainMenu(Some(&bar));
}

fn rect([x, y, w, h]: Rect) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

fn color(rgb: u32) -> Retained<NSColor> {
    let channel = |shift: u32| f64::from((rgb >> shift) & 255) / 255.;
    NSColor::colorWithSRGBRed_green_blue_alpha(channel(16), channel(8), channel(0), 1.)
}

fn fill(rgb: u32, bounds: Rect) {
    color(rgb).setFill();
    NSRectFill(rect(bounds));
}
