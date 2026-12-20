//! AppKit adapter: native controls and display-only composition of the graph raster.
use super::workspace::{
    editing::project_selection_handles, project::OpenedProject, Layout, Rect, ViewTransform,
    Workspace, Zoom, ZoomAction,
};
#[path = "desktop/camera_ui.rs"]
mod camera_ui;
#[path = "character_ui.rs"]
mod character_ui;
#[path = "editing_ui.rs"]
mod editing_ui;
#[path = "export_ui.rs"]
mod export_ui;
#[path = "desktop/facing.rs"]
mod facing;
#[cfg(test)]
#[path = "desktop/facing/layout_tests.rs"]
mod facing_layout_tests;
#[path = "desktop/style.rs"]
mod style;
#[cfg(test)]
#[path = "desktop/style/layout_tests.rs"]
mod style_layout_tests;
#[path = "input.rs"]
mod input;
#[path = "key_controls.rs"]
mod key_controls;
#[path = "key_panel.rs"]
mod key_panel;
#[path = "panel_context.rs"]
mod panel_context;
// Only the opt-in examples call these probes; production does not drive synthetic input.
#[allow(dead_code)]
#[path = "playback_probe.rs"]
pub(crate) mod playback_probe;
#[allow(dead_code)]
#[path = "../../../examples/editor-selection/mouse.rs"]
pub(crate) mod selection_probe;
#[path = "selection_ui.rs"]
mod selection_ui;
#[path = "timeline_ui.rs"]
mod timeline_ui;
use super::workspace::timeline::{AudioRetry, Transport};
use editing_ui::{property_for_sender, EditAction, EditingUi};
use export_ui::ExportUi;
use objc2::{
    class, define_class, msg_send,
    rc::{autoreleasepool, Retained},
    runtime::{AnyObject, Sel},
    sel, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBitmapImageRep, NSColor,
    NSControl, NSDeviceRGBColorSpace, NSEvent, NSEventMask, NSEventType, NSImage, NSImageScaling,
    NSImageView, NSMenu, NSMenuItem, NSRectFill, NSTextField, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{
    ns_string, NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize, NSString,
};
use playback_probe::{Disabled, Drive, EventSample, Probe, Sample, Stamps};
use selection_ui::SelectionUi;
use std::{
    cell::{Cell, OnceCell},
    path::{Path, PathBuf},
    ptr,
    time::{Duration, Instant},
};
use timeline_ui::{AudioAction, ContactsCommand, LaneAction, LanePointer, TimelineView};
use trazempo_pose::{
    audio_mix::Mixer,
    graph::{Canvas, Graph, VERSION},
    Point,
};
use trazempo_viewer::{
    audio_transport::{AudioError, AudioTransport},
    RenderResult,
};

const GRAPHITE: u32 = 0x121417;
const PANEL: u32 = 0x1b1e23;
const EDGE: u32 = 0x30353b;
const TEXT: u32 = 0xe5e9ee;
const MUTED: u32 = 0xadb6c1;
const MINT: u32 = 0xa0e0c6;
const LAYERS_HEADER_HEIGHT: f64 = 68.;

fn layers_header_frames([x, y, _, _]: Rect) -> [Rect; 3] {
    [
        [x + 16., y + 1., 88., 16.],
        [x + 16., y + 17., 112., 16.],
        [x + 16., y + 36., 86., 28.],
    ]
}

fn layers_list_frame([x, y, w, h]: Rect) -> Rect {
    [x, y + LAYERS_HEADER_HEIGHT, w, (h - LAYERS_HEADER_HEIGHT - 8.).max(0.)]
}

struct Controls {
    canvas: Canvas,
    zoom: Cell<Zoom>,
    clip: Retained<NSView>,
    image: Retained<NSImageView>,
    bitmap: Retained<NSBitmapImageRep>,
    canvas_layer: Option<surface::Layer>,
    guides: Retained<camera_ui::Guides>,
    selection: SelectionUi,
    layers_header: [Retained<NSTextField>; 2],
    marker_bounds: Cell<Option<Rect>>,
    layer_action: Cell<Option<isize>>,
    handle_anchor: Cell<Option<(Point, bool)>>,
    inspector: Retained<NSView>,
    editing: EditingUi,
    edit_action: Cell<Option<EditAction>>,
    character_action: Cell<Option<character_ui::Action>>,
    key_action: Cell<Option<key_panel::Command>>,
    audio_action: Cell<Option<AudioAction>>,
    contacts_action: Cell<Option<ContactsCommand>>,
    audio_retry: AudioRetry,
    compare: Retained<NSControl>,
    warning: Option<Retained<NSControl>>,
    export: ExportUi,
    quitting: Cell<bool>,
    timeline: Retained<TimelineView>,
    transport: Cell<Option<Transport>>,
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

        #[unsafe(method(changeValue:))]
        fn change_value(&self, sender: &NSTextField) {
            if let (Some(ui), Some(property)) = (self.ivars().get(), property_for_sender(sender)) {
                ui.edit_action.set(Some(EditAction::Value(property, sender.stringValue().to_string())));
            }
        }

        #[unsafe(method(characterCommand:))]
        fn character_command(&self, sender: &NSControl) {
            if let Some(ui) = self.ivars().get() {
                ui.character_action.set(character_ui::Action::from_button(sender.tag()));
            }
        }

        #[unsafe(method(changeCharacterScale:))]
        fn change_character_scale(&self, sender: &NSTextField) {
            if let Some(ui) = self.ivars().get() {
                ui.character_action.set(Some(character_ui::Action::Scale {
                    head: sender.tag() == 0,
                    text: sender.stringValue().to_string(),
                }));
            }
        }

        #[unsafe(method(performCommand:))]
        fn perform_command(&self, sender: &NSControl) {
            if let Some(ui) = self.ivars().get() {
                ui.edit_action.set(Some(match sender.tag() {
                    0 => EditAction::Undo,
                    1 => EditAction::Redo,
                    2 => EditAction::Compare,
                    3 => EditAction::SaveCopy,
                    5 => EditAction::Facing,
                    6 => EditAction::Style,
                    _ => EditAction::Warnings,
                }));
            }
        }

        #[unsafe(method(exportMedia:))]
        fn export_media(&self, _: &NSControl) {
            if let Some(ui) = self.ivars().get() {
                ui.export.requested.set(true);
            }
        }

        #[unsafe(method(copyLayerName:))]
        fn copy_layer_name(&self, item: &NSMenuItem) {
            panel_context::copy_layer_name(item);
        }

        #[unsafe(method(copyExportPath:))]
        fn copy_export_path(&self, _: &NSControl) {
            if let Some(ui) = self.ivars().get() {
                ui.export.copy_path();
            }
        }

        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _: &NSApplication) -> usize {
            if let Some(ui) = self.ivars().get() {
                ui.quitting.set(true);
            }
            if let Some(window) = self.window() {
                window.close();
            }
            // NSTerminateCancel: exit through the event loop and reap any export job.
            0
        }

        #[unsafe(method(editManualKey:))]
        fn edit_manual_key(&self, sender: &NSControl) {
            if let Some(ui) = self.ivars().get() {
                ui.key_action.set(key_panel::Command::from_tag(sender.tag()));
            }
        }

        #[unsafe(method(audioTimelineCommand:))]
        fn audio_timeline_command(&self, sender: &NSControl) {
            if let Some(ui) = self.ivars().get() {
                ui.audio_action.set(AudioAction::from_sender(sender));
            }
        }

        #[unsafe(method(contactsTimelineCommand:))]
        fn contacts_timeline_command(&self, sender: &NSControl) {
            if let Some(ui) = self.ivars().get() {
                ui.contacts_action.set(ui.timeline.contact_control(sender));
            }
        }

        #[unsafe(method(changeTransport:))]
        fn change_transport(&self, sender: &NSControl) {
            if let Some(ui) = self.ivars().get() {
                ui.transport.set(Some(match sender.tag() {
                    0 => Transport::Back,
                    1 => Transport::Toggle,
                    _ => Transport::Next,
                }));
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
        let audio = self.ivars().get().map_or(0., |ui| ui.timeline.audio_height());
        Layout::with_audio_lanes(w, h, audio)
    }

    fn viewport(&self, ui: &Controls) -> ViewTransform {
        let [_, _, w, h] = self.layout().viewport;
        ui.zoom.get().transform(ui.canvas, (w, h))
    }

    fn arrange(&self) {
        let Some(ui) = self.ivars().get() else { return };
        let layout = self.layout();
        let [_, _, w, h] = layout.viewport;
        ui.clip.setFrame(rect(layout.viewport));
        let transform = ui.zoom.get().transform(ui.canvas, (w, h));
        ui.image.setFrame(rect(transform.image));
        ui.guides.arrange(w, h, &transform);
        ui.selection.marker.setFrame(rect([0., 0., w, h]));
        position_marker(ui, &transform);
        let [heading, shortcuts, facing] = layers_header_frames(layout.layers);
        ui.layers_header[0].setFrame(rect(heading));
        ui.layers_header[1].setFrame(rect(shortcuts));
        ui.editing.arrange_layers_actions(facing, style::button_frame(facing));
        ui.selection.scroll.setFrame(rect(layers_list_frame(layout.layers)));
        let inspector_body = ui.editing.character.arrange(layout.inspector);
        ui.inspector.setFrame(rect(inspector_body));
        ui.export.arrange(layout.inspector);
        ui.timeline.arrange(layout.timeline);
        if let Some(warning) = &ui.warning {
            warning.setFrame(rect([layout.inspector[0] + 8., 10., 204., 28.]));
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

    fn apply_actions(
        &self,
        input: &mut input::Input,
        window: &NSWindow,
        ws: &mut Workspace,
        project: &OpenedProject,
        now: Duration,
    ) -> RenderResult<()> {
        let ui = self.ivars().get().unwrap();
        // Save Copy is the only command that can open the disk-audio recovery dialog.
        let action = ui.edit_action.take();
        let save = matches!(action, Some(EditAction::SaveCopy));
        if !save {
            ui.edit_action.set(action);
        }
        if save {
            ui.editing.end_field_edit(window);
            ui.timeline.end_key_fields(window);
        }
        if matches!(ui.transport.get(), Some(Transport::Toggle))
            && ws.dialogue_retry().unwrap_or(&ui.audio_retry).should_retry_play(ws)
        {
            match ws.desktop_audio(&ui.audio_retry, false)? {
                Some(error) => ui.timeline.audio_feedback(&format!("Playback is silent: {error}. Play retries.")),
                None => ui.timeline.audio_feedback("Audio playback restored."),
            }
        }
        if let Some(command) = ui.contacts_action.take() {
            self.apply_contacts_action(command, ws)?;
        }
        input.actions(self, window, ws, project, now);
        if save {
            match save_native_copy(project, ws, confirm_disk_audio) {
                Ok(Some(path)) => alert("Copy saved", &path.display().to_string()),
                Ok(None) => {}
                Err(error) => alert("Could not save a copy", &error.to_string()),
            }
        }
        if let Some(action) = ui.character_action.take() {
            ui.editing.end_field_edit(window);
            ui.timeline.end_key_fields(window);
            ui.editing.character.perform(action, self, ui, ws);
        }
        if let Some(action) = ui.audio_action.take() {
            self.apply_audio_action(action, ws)?;
        }
        Ok(())
    }

    fn apply_audio_action(&self, action: AudioAction, ws: &mut Workspace) -> RenderResult<()> {
        let ui = self.ivars().get().unwrap();
        let timeline = &ui.timeline;
        match timeline.audio_action(action, ws) {
            Ok(true) if matches!(action, AudioAction::Dialogue(_)) => {
                if let Err(error) = input::refresh_edit(self, ws) {
                    ui.editing.feedback(Some(&error.to_string()), "");
                }
            }
            Ok(true) => {
                if let Some(error) = ws.desktop_audio(&ui.audio_retry, true)? {
                    timeline.audio_feedback(&format!("Audio edit kept; playback is silent: {error}. Play retries."));
                }
                timeline.sync_audio_lanes(ws);
            }
            Ok(false) => {}
            Err(error) => timeline.audio_feedback(&error.to_string()),
        }
        Ok(())
    }

    fn apply_lane_action(&self, action: LaneAction, ws: &mut Workspace) -> RenderResult<()> {
        match action {
            LaneAction::Audio(action) => self.apply_audio_action(action, ws),
            LaneAction::Contacts(command) => self.apply_contacts_action(command, ws),
        }
    }

    fn apply_contacts_action(&self, command: ContactsCommand, ws: &mut Workspace) -> RenderResult<()> {
        let ui = self.ivars().get().unwrap();
        match ui.timeline.contacts_action(command, ws) {
            Ok(changed) => {
                // A paused offset, undo or regeneration can change the bitmap
                // without moving the playhead. The transport won't redraw it.
                if changed {
                    input::refresh_edit(self, ws)?;
                }
                ui.timeline.sync_lanes(ws);
            },
            Err(error) => ui.timeline.contacts_feedback(&error.to_string()),
        }
        Ok(())
    }

    fn audio_event(&self, window: &NSWindow, ws: &mut Workspace, event: &NSEvent) -> RenderResult<bool> {
        let ui = self.ivars().get().unwrap();
        if !window.isKeyWindow() || event.windowNumber() != window.windowNumber() || ws.dragging() {
            return Ok(false);
        }
        let kind = event.r#type();
        if kind == NSEventType::KeyDown && event.keyCode() == 53 {
            return Ok(ui.timeline.cancel_lane_drag());
        }
        if !matches!(kind, NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged | NSEventType::LeftMouseUp) {
            return Ok(false);
        }
        let point = self.convertPoint_fromView(event.locationInWindow(), None);
        if kind == NSEventType::LeftMouseDown {
            let origin = ui.timeline.frame().origin;
            ui.timeline.end_contacts_fields(window, point.y - origin.y);
        }
        let pointer = ui.timeline.lane_pointer(kind, point);
        if matches!(pointer, LanePointer::Miss) {
            return Ok(false);
        }
        if kind == NSEventType::LeftMouseDown {
            ui.editing.end_field_edit(window);
            ui.timeline.end_key_fields(window);
        }
        if let LanePointer::Commit(action) = pointer {
            self.apply_lane_action(action, ws)?;
        }
        Ok(true)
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
        ] {
            fill(EDGE, rule);
        }
    }
}

fn position_marker(ui: &Controls, transform: &ViewTransform) {
    ui.selection.marker.update(
        ui.marker_bounds
            .get()
            .and_then(|r| transform.visible_bounds(r)),
        ui.handle_anchor
            .get()
            .and_then(|(p, arm_target)| project_selection_handles(transform, p, arm_target)),
    );
}

fn refresh_selection(root: &EditorView, ws: &Workspace, reveal: bool) -> RenderResult<()> {
    let ui = root.ivars().get().unwrap();
    ui.selection.sync(ws, reveal);
    ui.guides.setHidden(!ws.camera_selected());
    ui.timeline.sync_lanes(ws);
    refresh_pose(root, ws)
}

fn refresh_pose(root: &EditorView, ws: &Workspace) -> RenderResult<()> {
    let ui = root.ivars().get().unwrap();
    let bounds = ws.selection_bounds();
    ui.marker_bounds
        .set(bounds.as_ref().ok().copied().flatten());
    ui.handle_anchor
        .set(ws.handle_pivot()?.map(|p| (p, ws.selected_is_arm_target())));
    position_marker(ui, &root.viewport(ui));
    ui.editing.sync(ws);
    ui.timeline.sync_key_panel(ws);
    bounds.map(|_| ())
}

#[path = "desktop/surface.rs"]
pub(crate) mod surface;

fn refresh_raster(ui: &Controls, ws: &mut Workspace) -> RenderResult<()> {
    refresh_prepared(ui, ws, None)
}

fn refresh_prepared(
    ui: &Controls, ws: &mut Workspace, prepared: Option<&mut crate::workspace::prefetch::Frames>,
) -> RenderResult<()> {
    copy_frame_to_bitmap(&ui.bitmap, ws, prepared)?;
    if let Some(layer) = &ui.canvas_layer {
        return layer.present(&ui.bitmap);
    }
    if let Some(image) = ui.image.image() {
        image.recache();
    }
    NSView::setNeedsDisplay(&ui.image, true);
    Ok(())
}

fn copy_frame_to_bitmap(
    rep: &NSBitmapImageRep, ws: &mut Workspace,
    prepared: Option<&mut crate::workspace::prefetch::Frames>,
) -> RenderResult<()> {
    let canvas = ws.canvas();
    let len = (canvas.width * canvas.height * 4) as usize;
    let dest = rep.bitmapData();
    if dest.is_null() {
        return Err("invalid editor canvas buffer".into());
    }
    // AppKit owns this packed bitmap; drawing and writes are main-thread only.
    let rgba = unsafe { std::slice::from_raw_parts_mut(dest, len) };
    if prepared.is_some_and(|frames| frames.copy_ready(ws, rgba)) { return Ok(()); }
    ws.copy_frame(rgba)
}

pub(crate) fn open_workspace(
    project: &OpenedProject,
    create: impl FnOnce(&Mixer, u64) -> Result<AudioTransport, AudioError>,
) -> RenderResult<(Workspace<'_>, Option<String>)> {
    let mut workspace = project.workspace()?;
    let warning = project.prepare_audio(&mut workspace, create).err();
    Ok((workspace, warning))
}

pub fn run(project: &OpenedProject, path: &Path) -> RenderResult<()> {
    run_loop(project, path, &mut Disabled)
}

pub(crate) fn run_loop<P: Probe>(
    project: &OpenedProject,
    path: &Path,
    probe: &mut P,
) -> RenderResult<()> {
    let graph = project.graph();
    let output = if project.has_contacts() {
        AudioTransport::for_contact_preview
    } else {
        AudioTransport::new
    };
    let (mut workspace, audio_warning) = if P::ENABLED {
        (project.workspace_with_audio(output)?, None)
    } else {
        open_workspace(project, output)?
    };
    if P::ENABLED {
        probe.startup("workspace")?;
    }
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().ok_or("editor must run on the main thread")?;
        let app = NSApplication::sharedApplication(mtm);
        let policy = if P::ENABLED {
            NSApplicationActivationPolicy::Accessory
        } else {
            NSApplicationActivationPolicy::Regular
        };
        if !app.setActivationPolicy(policy) {
            return Err("cannot activate the macOS editor".into());
        }
        install_menu(&app, mtm);
        app.finishLaunching();
        if P::ENABLED {
            probe.startup("appkit_launch")?;
        }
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
        let root = mount_workspace(frame, &mut workspace, graph, &name, mtm, probe)?;
        if P::ENABLED {
            probe.startup("mount")?;
        }
        window.setContentView(Some(&root));
        root.arrange();
        // Complete the mounted controls' native layout before presenting the workspace.
        root.layoutSubtreeIfNeeded();
        window.center();
        // AppKit keeps a weak delegate; `root` outlives the event loop.
        unsafe {
            let _: () = msg_send![&app, setDelegate: &*root];
        }
        let offscreen = P::ENABLED && !probe.visible();
        if P::ENABLED {
            if !offscreen {
                window.orderFrontRegardless();
            }
        } else {
            window.makeKeyAndOrderFront(None);
            app.activate();
            if let Some(warning) = project.opaque_dialogue_warning() {
                alert("Dialogue companion not recognized", warning);
            }
            if let Some(warning) = &audio_warning {
                alert("Audio unavailable — preview is silent", warning);
            }
        }
        // Submit the initial layer changes once. Otherwise Core Animation can
        // commit them during the first timed wait in our manually driven loop,
        // even though AppKit layout is already current. This does not fetch events.
        unsafe {
            let _: () = msg_send![class!(CATransaction), flush];
        }
        if P::ENABLED {
            probe.startup("window_ready")?;
        }
        let ui = root.ivars().get().unwrap();
        let clock = Instant::now();
        let mut shown = (0, false);
        let mut input = input::Input::default();
        let mut export = None;
        while !ui.quitting.get()
            && (offscreen || window.isVisible() || window.isMiniaturized() || app.isHidden())
        {
            let done = autoreleasepool(|_| -> RenderResult<bool> {
                if P::ENABLED
                    && (window.isVisible() == offscreen
                        || window.isMiniaturized()
                        || app.isHidden())
                {
                    return Err("benchmark window is not in the requested visibility state".into());
                }
                let now = clock.elapsed();
                let mut stamps = if P::ENABLED {
                    Some(Stamps::default())
                } else {
                    None
                };
                if workspace.preview.playing() && (window.isMiniaturized() || app.isHidden()) {
                    workspace.preview.toggle(now);
                }
                workspace.preview.tick_editor(now);
                if P::ENABLED {
                    let stamps = stamps.as_mut().unwrap();
                    stamps.begin = now;
                    stamps.tick = clock.elapsed();
                }
                if !window.isKeyWindow() {
                    ui.timeline.cancel_lane_drag();
                }
                input.refresh::<P>(&root, &window, &mut workspace, &mut shown, &mut stamps);
                ui.timeline.sync_dialogue_mode(&workspace);
                ui.timeline.sync_contacts_mode(&workspace);
                if let Some(error) = workspace.preview.take_audio_error() {
                    ui.editing.feedback(Some(&error), "");
                }
                let export_requested = P::ENABLED && ui.export.requested.get();
                if P::ENABLED {
                    stamps.as_mut().unwrap().refresh = clock.elapsed();
                }
                ui.export.update(&mut export, project, &workspace);
                if P::ENABLED {
                    stamps.as_mut().unwrap().export = clock.elapsed();
                }
                ui.timeline
                    .update(workspace.preview.frame(), workspace.preview.playing());
                if P::ENABLED {
                    stamps.as_mut().unwrap().timeline = clock.elapsed();
                }
                app.updateWindows();
                if P::ENABLED {
                    let mut stamps = stamps.unwrap();
                    stamps.windows = clock.elapsed();
                    match probe.observe(Sample {
                        shown: shown.0,
                        playing: workspace.preview.playing(),
                        export_requested,
                        export_active: export.is_some(),
                        stamps,
                    })? {
                        Drive::Wait => {}
                        Drive::Finish => return Ok(true),
                        Drive::Play { export } => {
                            drive_controls(&app, &root, export)?;
                            let at = clock.elapsed();
                            root.apply_actions(&mut input, &window, &mut workspace, project, at)?;
                            if !workspace.preview.playing() {
                                return Err("native Play action did not start playback".into());
                            }
                            probe.play(at, clock.elapsed())?;
                            return Ok(false);
                        }
                    }
                }
                let export_wake = export.as_ref().map(|_| now + Duration::from_millis(100));
                let deadline = workspace
                    .preview
                    .editor_deadline(now)
                    .into_iter()
                    .chain(export_wake)
                    .min();
                let until = deadline.map_or_else(NSDate::distantFuture, |at| {
                    NSDate::dateWithTimeIntervalSinceNow(
                        at.saturating_sub(clock.elapsed()).as_secs_f64(),
                    )
                });
                let wait_begin = if P::ENABLED {
                    clock.elapsed()
                } else {
                    Duration::ZERO
                };
                let event = app.nextEventMatchingMask_untilDate_inMode_dequeue(
                    NSEventMask::Any,
                    Some(&until),
                    unsafe { NSDefaultRunLoopMode },
                    true,
                );
                let wait_end = if P::ENABLED {
                    clock.elapsed()
                } else {
                    Duration::ZERO
                };
                if let Some(event) = event.as_ref() {
                    if !root.audio_event(&window, &mut workspace, event)?
                        && !input.intercept(&root, &window, &mut workspace, event, clock.elapsed())
                    {
                        app.sendEvent(event);
                    }
                    root.apply_actions(&mut input, &window, &mut workspace, project, clock.elapsed())?;
                }
                if P::ENABLED {
                    probe.early_event(EventSample {
                        wait_begin,
                        wait_end,
                        dispatch_end: clock.elapsed(),
                        received: event.is_some(),
                    });
                }
                Ok(false)
            })?;
            if P::ENABLED && done {
                return Ok(());
            }
        }
        drop(export);
        if P::ENABLED {
            return Err("editor closed before the benchmark completed".into());
        }
        Ok(())
    })
}

fn drive_controls(app: &NSApplication, root: &EditorView, export: bool) -> RenderResult<()> {
    let ui = root.ivars().get().unwrap();
    let play = ui
        .timeline
        .subviews()
        .iter()
        .find_map(|view| {
            let control = view.downcast::<NSControl>().ok()?;
            let action: Option<Sel> = unsafe { msg_send![&control, action] };
            (action == Some(sel!(changeTransport:)) && control.tag() == 1).then_some(control)
        })
        .ok_or("native Play control not found")?;
    let send = |control: &NSControl, action| -> RenderResult<()> {
        let sent: bool = unsafe { msg_send![app, sendAction: action, to: root, from: control] };
        if !sent {
            return Err(format!("could not dispatch {action:?}").into());
        }
        Ok(())
    };
    send(&play, sel!(changeTransport:))?;
    if export {
        send(&ui.export.button, sel!(exportMedia:))?;
    }
    Ok(())
}

fn mount_workspace<P: Probe>(
    frame: Rect,
    workspace: &mut Workspace,
    graph: &Graph,
    name: &str,
    mtm: MainThreadMarker,
    probe: &mut P,
) -> RenderResult<Retained<EditorView>> {
    let root = EditorView::new(frame, mtm);
    let canvas = graph.canvas();
    let count = workspace.preview.frame_count();
    let bitmap = canvas_bitmap(canvas)?;
    // Use the same staged raster for frame zero and subsequent updates, instead
    // of rendering through a separate preview surface before the first update.
    if P::ENABLED {
        probe.startup("initial_raster_begin")?;
    }
    copy_frame_to_bitmap(&bitmap, workspace, None)?;
    if P::ENABLED {
        probe.startup("initial_raster_end")?;
    }
    let clip = NSView::initWithFrame(NSView::alloc(mtm), rect([0.; 4]));
    clip.setClipsToBounds(true);
    root.addSubview(&clip);
    let image = image_view(canvas, &bitmap, mtm);
    let canvas_layer = if workspace.contacts().is_some() && workspace.audio_document().is_some() {
        Some(surface::Layer::mount(&image, &bitmap)?)
    } else {
        None
    };
    clip.addSubview(&image);
    let guides = camera_ui::Guides::new(mtm);
    clip.addSubview(&guides);

    label(&root, "Trazempo", [16., 14., 82., 23.], 16., TEXT);
    let command = |title: &str, name, tag, frame| {
        let control = button(&root, title, name, sel!(performCommand:));
        control.setTag(tag);
        control.setFrame(rect(frame));
        root.addSubview(&control);
        control
    };
    let compare = command(
        "Compare: Edited",
        "Switch to generated-only Original",
        2,
        [108., 10., 146., 28.],
    );
    command(
        "Save Copy",
        "Save edited project to a new sibling",
        3,
        [262., 10., 104., 28.],
    );
    let missing = graph.warnings().count();
    let warning = (missing > 0).then(|| {
        command(
            &format!("Warning: Missing IDs ({missing})"),
            "Show missing edit targets",
            4,
            [0.; 4],
        )
    });
    let layers_header = [
        label(&root, "LAYERS", [0.; 4], 11., MINT),
        label(&root, "H Hide  ·  L Lock", [0.; 4], 11., MUTED),
    ];
    let inspector_body = EditorView::new([0., 0., 206., 484.], mtm);
    let inspector = scroll_view(&root, &inspector_body, false);
    label(
        &inspector_body,
        "PROJECT",
        [16., 289., 186., 18.],
        10.,
        MUTED,
    );
    panel_context::readout(
        &inspector_body,
        "Project name",
        name,
        [16., 311., 186., 22.],
        16.,
        TEXT,
    );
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
        let y = 347. + i as f64 * 25.;
        label(&inspector_body, key, [16., y, 75., 20.], 12., MUTED);
        label(&inspector_body, value, [93., y, 111., 20.], 12., TEXT);
    }
    let selection = SelectionUi::new(&root, &clip, &inspector_body, workspace);
    let editing = EditingUi::new(&root, &inspector_body);
    editing.sync(workspace);
    let timeline = TimelineView::new(&root, workspace, graph.fps());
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
        canvas_layer,
        guides,
        selection,
        layers_header,
        marker_bounds: Cell::new(None),
        layer_action: Cell::new(None),
        handle_anchor: Cell::new(None),
        inspector,
        editing,
        edit_action: Cell::new(None),
        character_action: Cell::new(None),
        key_action: Cell::new(None),
        audio_action: Cell::new(None),
        contacts_action: Cell::new(None),
        audio_retry: AudioRetry::default(),
        compare,
        warning,
        export: ExportUi::new(&root),
        quitting: Cell::new(false),
        timeline,
        transport: Cell::new(None),
        buttons,
        scale,
    });
    Ok(root)
}

fn scroll_view(root: &EditorView, body: &EditorView, horizontal: bool) -> Retained<NSView> {
    // NSScrollView is available at runtime without enabling additional bindings.
    let view: Retained<NSView> = unsafe { msg_send![class!(NSScrollView), new] };
    unsafe {
        let _: () = msg_send![&view, setDrawsBackground: false];
        let _: () = msg_send![&view, setHasHorizontalScroller: horizontal];
        let _: () = msg_send![&view, setHasVerticalScroller: true];
        let _: () = msg_send![&view, setAutohidesScrollers: true];
        let _: () = msg_send![&view, setDocumentView: body];
    }
    root.addSubview(&view);
    view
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

fn label(parent: &NSView, text: &str, frame: Rect, size: f64, rgb: u32) -> Retained<NSTextField> {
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

pub(crate) fn save_native_copy(
    project: &OpenedProject,
    workspace: &Workspace,
    confirm: impl FnOnce(&str) -> bool,
) -> RenderResult<Option<PathBuf>> {
    const CHANGED: &str = "audio.json changed since open; reopen the project";
    match project.save_copy(workspace) {
        Ok(path) => Ok(Some(path)),
        Err(error) => {
            // Save Copy wraps project staging errors with the source path.
            let message = error.to_string();
            if !message.starts_with("cannot save audio for ")
                || !message.strip_suffix(CHANGED).is_some_and(|prefix| prefix.ends_with(": "))
            {
                return Err(error);
            }
            if confirm(CHANGED) {
                project.save_copy_with_relinked_audio(workspace).map(Some)
            } else {
                Ok(None)
            }
        }
    }
}

fn confirm_disk_audio(_: &str) -> bool {
    unsafe {
        let alert: Retained<AnyObject> = msg_send![class!(NSAlert), new];
        let _: () = msg_send![&alert, setMessageText: ns_string!("Audio changed on disk")];
        let _: () = msg_send![&alert, setInformativeText: ns_string!("Save a copy using validated audio from disk instead of your audio edits in this session? Your session edits will remain open either way.")];
        let cancel: Retained<AnyObject> = msg_send![&alert, addButtonWithTitle: ns_string!("Cancel")];
        let _: () = msg_send![&cancel, setKeyEquivalent: ns_string!("\u{1b}")];
        let _: Retained<AnyObject> = msg_send![&alert, addButtonWithTitle: ns_string!("Save Copy with Disk Audio")];
        let response: isize = msg_send![&alert, runModal];
        response == 1001 // NSAlertSecondButtonReturn: never the default Cancel.
    }
}

fn alert(title: &str, detail: &str) {
    // NSAlert is available at runtime without adding AppKit bindings.
    unsafe {
        let alert: Retained<AnyObject> = msg_send![class!(NSAlert), new];
        let _: () = msg_send![&alert, setMessageText: &*NSString::from_str(title)];
        let _: () = msg_send![&alert, setInformativeText: &*NSString::from_str(detail)];
        let _: isize = msg_send![&alert, runModal];
    }
}

fn canvas_bitmap(canvas: Canvas) -> RenderResult<Retained<NSBitmapImageRep>> {
    let (w, h) = (canvas.width as isize, canvas.height as isize);
    // Null planes request AppKit-owned, packed premultiplied RGBA8 storage.
    unsafe { NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
        NSBitmapImageRep::alloc(), ptr::null_mut(), w, h, 8, 4, true, false, NSDeviceRGBColorSpace, w * 4, 32,
    ) }.ok_or_else(|| "cannot allocate the editor canvas bitmap".into())
}

fn image_view(
    canvas: Canvas,
    rep: &NSBitmapImageRep,
    mtm: MainThreadMarker,
) -> Retained<NSImageView> {
    let size = NSSize::new(f64::from(canvas.width), f64::from(canvas.height));
    let image = NSImage::initWithSize(NSImage::alloc(), size);
    image.addRepresentation(rep);
    let view = NSImageView::initWithFrame(NSImageView::alloc(mtm), rect([0.; 4]));
    view.setImageScaling(NSImageScaling::ScaleAxesIndependently);
    view.setImage(Some(&image));
    view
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
    let edit = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Edit"));
    unsafe {
        for (title, action, shortcut) in [
            (ns_string!("Copy"), sel!(copy:), ns_string!("c")),
            (ns_string!("Select All"), sel!(selectAll:), ns_string!("a")),
        ] {
            edit.addItemWithTitle_action_keyEquivalent(title, Some(action), shortcut);
        }
        bar.addItemWithTitle_action_keyEquivalent(ns_string!("Edit"), None, ns_string!(""))
            .setSubmenu(Some(&edit));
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
