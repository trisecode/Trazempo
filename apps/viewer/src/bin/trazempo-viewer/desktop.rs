//! Native presentation of the shared Skia/Metal readback. AppKit owns the window
//! and the frame images; the renderer never holds a pointer into AppKit.

use super::{
    editor::Editor,
    handles,
    playback::{FPS, Playback},
    viewport::Viewport,
};
use objc2::{
    AnyThread, MainThreadMarker, MainThreadOnly,
    rc::{Retained, autoreleasepool},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSAutoresizingMaskOptions, NSBackingStoreType,
    NSBitmapImageRep, NSColor, NSDeviceRGBColorSpace, NSEvent, NSEventMask, NSEventModifierFlags,
    NSEventType, NSImage, NSImageScaling, NSImageView, NSLeftArrowFunctionKey, NSMenu,
    NSRightArrowFunctionKey, NSTextAlignment, NSTextField, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{
    NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize, NSString, ns_string,
};
use std::{path::Path, ptr, time::Instant};
use trazempo_pose::Point;
use trazempo_viewer::{RenderResult, Skia, Wave};

pub fn run(wave: Wave, project: &Path) -> RenderResult<()> {
    autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().ok_or("viewer must run on the main thread")?;
        let app = NSApplication::sharedApplication(mtm);
        if !app.setActivationPolicy(NSApplicationActivationPolicy::Regular) {
            return Err("cannot activate the macOS viewer".into());
        }
        install_menu(&app, mtm);
        app.finishLaunching();

        let size = NSSize::new(740.0, 640.0);
        let window = unsafe {
            // Buffered backing and the selected standard window styles are valid together.
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect(0.0, 0.0, size.width, size.height),
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable,
                NSBackingStoreType::Buffered,
                false,
            );
            // Rust owns the retained window; AppKit must not release it on close.
            window.setReleasedWhenClosed(false);
            window
        };
        window.setContentMinSize(NSSize::new(400.0, 280.0));
        window.setBackgroundColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
            0.043, 0.075, 0.125, 1.0,
        )));

        const FOOTER: f64 = 82.0;
        let content =
            NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, size.width, size.height));
        let image = NSImageView::initWithFrame(
            NSImageView::alloc(mtm),
            rect(0.0, FOOTER, size.width, size.height - FOOTER),
        );
        let width = NSAutoresizingMaskOptions::ViewWidthSizable;
        image.setAutoresizingMask(width | NSAutoresizingMaskOptions::ViewHeightSizable);
        image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        content.addSubview(&image);

        let label = |text, y| {
            let label = NSTextField::labelWithString(text, mtm);
            label.setFrame(rect(8.0, y, size.width - 16.0, 20.0));
            label.setAutoresizingMask(width);
            label.setAlignment(NSTextAlignment::Center);
            label.setTextColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
                0.78, 0.86, 0.92, 1.0,
            )));
            content.addSubview(&label);
            label
        };
        label(
            ns_string!("Space Play / Pause   ·   ← / → Step   ·   R Restart"),
            60.0,
        );
        label(
            ns_string!("⌘Z Undo   ·   ⇧⌘Z Redo   ·   C Compare   ·   ⌘S Save Copy"),
            41.0,
        );
        let mode = label(ns_string!(""), 22.0);
        let feedback = label(ns_string!(""), 3.0);
        feedback.setSelectable(true);
        window.setContentView(Some(&content));
        window.center();

        let name = project
            .file_name()
            .unwrap_or(project.as_os_str())
            .to_string_lossy();
        let mut playback = Playback::new(wave.duration());
        let mut editor = Editor::new(wave, project.to_path_buf());
        let mut renderer = Presentation::default();
        let mut notice = String::new();
        renderer.draw(&image, window.backingScaleFactor(), &editor, &playback)?;
        window.setTitle(&title(&name, &playback));
        window.makeKeyAndOrderFront(None);
        app.activate();

        let clock = Instant::now();
        let mut shown_status = (playback.frame(), playback.playing());
        while window.isVisible() || window.isMiniaturized() || app.isHidden() {
            autoreleasepool(|_| -> RenderResult<()> {
                let now = clock.elapsed();
                if playback.playing() && (window.isMiniaturized() || app.isHidden()) {
                    playback.toggle(now);
                }
                playback.tick(now);
                if editor.dragging()
                    && (!window.isKeyWindow() || window.isMiniaturized() || app.isHidden())
                {
                    editor.cancel();
                    renderer.invalidate();
                }
                if window.isVisible() {
                    renderer.draw(&image, window.backingScaleFactor(), &editor, &playback)?;
                }
                let status = (playback.frame(), playback.playing());
                if status != shown_status {
                    window.setTitle(&title(&name, &playback));
                    shown_status = status;
                }
                let hint = if editor.comparing() {
                    "Comparison: corrections hidden · Press C to edit"
                } else if playback.playing() {
                    "Pause to edit a joint"
                } else {
                    match editor.selected() {
                        Some(trazempo_pose::Joint::Shoulder) => {
                            "Shoulder selected · Drag to rotate · Esc cancels"
                        }
                        Some(trazempo_pose::Joint::Elbow) => {
                            "Elbow selected · Drag to rotate · Esc cancels"
                        }
                        Some(trazempo_pose::Joint::Wrist) => {
                            "Wrist selected · Drag to rotate · Esc cancels"
                        }
                        None => "Drag a joint to rotate · Esc cancels",
                    }
                };
                update_label(&mode, hint);
                update_label(&feedback, &notice);
                app.updateWindows();
                let until = playback
                    .deadline()
                    .map_or_else(NSDate::distantFuture, |at| {
                        NSDate::dateWithTimeIntervalSinceNow(
                            at.saturating_sub(clock.elapsed()).as_secs_f64(),
                        )
                    });
                // AppKit exports the initialized default mode for normal event dispatch.
                if let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
                    NSEventMask::Any,
                    Some(&until),
                    unsafe { NSDefaultRunLoopMode },
                    true,
                ) {
                    let handled = window.isKeyWindow()
                        && (handle_key(&event, &mut playback, clock, &mut editor, &mut notice)
                            || (!playback.playing()
                                && event.windowNumber() == window.windowNumber()
                                && renderer.viewport.is_some_and(|view| {
                                    handle_mouse(
                                        &event,
                                        |point| view_point(&image, point),
                                        view,
                                        playback.seconds(),
                                        &mut editor,
                                        &mut notice,
                                    )
                                })));
                    if handled {
                        renderer.invalidate();
                    } else {
                        app.sendEvent(&event);
                    }
                }
                Ok(())
            })?;
        }
        Ok(())
    })
}

fn install_menu(app: &NSApplication, mtm: MainThreadMarker) {
    let bar = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!(""));
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Trazempo Viewer"));
    unsafe {
        // Standard NSApplication action; a nil target uses the responder chain.
        menu.addItemWithTitle_action_keyEquivalent(
            ns_string!("Quit Trazempo Viewer"),
            Some(sel!(terminate:)),
            ns_string!("q"),
        );
        let item = bar.addItemWithTitle_action_keyEquivalent(ns_string!(""), None, ns_string!(""));
        item.setSubmenu(Some(&menu));
    }
    app.setMainMenu(Some(&bar));
}

fn update_label(label: &NSTextField, text: &str) {
    let value = NSString::from_str(text);
    if label.stringValue() != value {
        label.setStringValue(&value);
        label.setToolTip(Some(&value));
    }
}

pub(super) fn handle_key(
    event: &NSEvent,
    playback: &mut Playback,
    clock: Instant,
    editor: &mut Editor,
    notice: &mut String,
) -> bool {
    use NSEventModifierFlags as Mods;
    let modifiers = event.modifierFlags();
    if event.r#type() != NSEventType::KeyDown || modifiers.intersects(Mods::Control | Mods::Option)
    {
        return false;
    }
    let Some(key) = event.charactersIgnoringModifiers() else {
        return false;
    };
    let key = key.to_string();
    if modifiers.contains(Mods::Command) {
        match key.as_str() {
            "s" if !modifiers.contains(Mods::Shift) => {
                if !event.isARepeat() {
                    editor.cancel();
                    *notice = match editor.save() {
                        Ok(path) => format!("Saved: {}", path.display()),
                        Err(error) => format!("Not saved: {error}"),
                    };
                }
            }
            "z" | "Z" => {
                if !event.isARepeat() {
                    if modifiers.contains(Mods::Shift) {
                        editor.redo();
                    } else {
                        editor.undo();
                    }
                }
            }
            _ => return false,
        }
        return true;
    }
    match key.as_str() {
        "c" | "C" => {
            if !event.isARepeat() {
                editor.toggle_compare();
            }
        }
        "\u{1b}" if editor.dragging() => editor.cancel(),
        " " => {
            if !event.isARepeat() {
                editor.cancel();
                playback.toggle(clock.elapsed());
            }
        }
        "r" | "R" => {
            editor.cancel();
            playback.restart();
        }
        key if key.chars().map(u32::from).eq([NSLeftArrowFunctionKey]) => {
            editor.cancel();
            playback.step(false);
        }
        key if key.chars().map(u32::from).eq([NSRightArrowFunctionKey]) => {
            editor.cancel();
            playback.step(true);
        }
        _ => return false,
    }
    true
}

fn view_point(image: &NSImageView, point: NSPoint) -> Point {
    let bounds = image.bounds();
    let local = image.convertPoint_fromView(point, None);
    let y = local.y - bounds.origin.y;
    Point(
        local.x - bounds.origin.x,
        if image.isFlipped() {
            bounds.size.height - y
        } else {
            y
        },
    )
}

pub(super) fn handle_mouse(
    event: &NSEvent,
    convert: impl FnOnce(NSPoint) -> Point,
    view: Viewport,
    seconds: f64,
    editor: &mut Editor,
    notice: &mut String,
) -> bool {
    let kind = event.r#type();
    if !matches!(
        kind,
        NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged | NSEventType::LeftMouseUp
    ) {
        return false;
    }
    let point = convert(event.locationInWindow());
    let Point(x, _) = point;
    match kind {
        NSEventType::LeftMouseDown if !editor.comparing() && view.contains(point) => {
            editor.press(view, point, seconds);
        }
        NSEventType::LeftMouseDragged if editor.dragging() => editor.drag_to(x),
        NSEventType::LeftMouseUp if editor.dragging() => {
            editor.drag_to(x);
            if let Err(error) = editor.finish() {
                *notice = format!("Correction rejected: {error}");
            }
        }
        _ => return false,
    }
    true
}

fn title(project: &str, playback: &Playback) -> Retained<NSString> {
    let state = if playback.playing() {
        "Playing"
    } else {
        "Paused"
    };
    NSString::from_str(&format!(
        "{state}  ·  Frame {} / {}  ·  {FPS} fps  —  {project}",
        playback.frame(),
        playback.last_frame(),
    ))
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

#[derive(Default)]
struct Presentation {
    renderer: Option<Skia>,
    stage: Option<trazempo_viewer::stage::Stage>,
    viewport: Option<Viewport>,
    shown: Option<(u32, bool)>,
}

impl Presentation {
    fn invalidate(&mut self) {
        self.shown = None;
    }

    fn draw(
        &mut self,
        view: &NSImageView,
        scale: f64,
        editor: &Editor,
        playback: &Playback,
    ) -> RenderResult<()> {
        let points = view.bounds().size;
        let Some(viewport) = Viewport::new((points.width, points.height), scale) else {
            return Ok(());
        };
        let state = (playback.frame(), playback.playing());
        if self.viewport == Some(viewport) && self.shown == Some(state) {
            return Ok(());
        }
        if self.viewport.map(|v| v.pixels) != Some(viewport.pixels) {
            if editor.has_motion() {
                self.stage = Some(trazempo_viewer::stage::Stage::new(viewport.pixels)?);
            } else {
                self.renderer = Some(Skia::new(viewport.canvas())?);
            }
        }
        let rgba = if let Some(stage) = &mut self.stage {
            let character = editor.character(playback.seconds());
            stage.render(&character, playback.seconds() as f32, |target| {
                if !playback.playing() && character.opacity > 0. && character.scale > 0. {
                    let frame = trazempo_viewer::stage::handles(&character, viewport.pixels);
                    handles::draw(target, &frame, viewport, editor.selected());
                }
            })?
        } else {
            let frame = editor.sample(playback.seconds());
            let renderer = self.renderer.as_mut().unwrap();
            if playback.playing() {
                renderer.render(&frame)?
            } else {
                renderer.render_annotated(&frame, |target| {
                    handles::draw(target, &frame, viewport, editor.selected())
                })?
            }
        };
        let image = frame_image(viewport.pixels, points, rgba)?;
        view.setImage(Some(&image));
        self.shown = Some(state);
        self.viewport = Some(viewport);
        Ok(())
    }
}

fn frame_image(
    (width, height): (u32, u32),
    points: NSSize,
    rgba: &[u8],
) -> RenderResult<Retained<NSImage>> {
    let width = width as isize;
    let height = height as isize;
    let rep = unsafe {
        // A null planes pointer asks AppKit for an owned, packed RGBA buffer.
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), ptr::null_mut(), width, height, 8, 4, true, false,
            NSDeviceRGBColorSpace, width * 4, 32,
        )
    }.ok_or("cannot allocate an AppKit frame image")?;
    let dest = rep.bitmapData();
    if dest.is_null() || rgba.len() != (width * height * 4) as usize {
        return Err("invalid AppKit frame buffer".into());
    }
    // The representation has width*height*4 writable bytes, independent of Skia's buffer.
    unsafe { ptr::copy_nonoverlapping(rgba.as_ptr(), dest, rgba.len()) };
    rep.setSize(points);
    let image = NSImage::initWithSize(NSImage::alloc(), points);
    image.addRepresentation(&rep);
    Ok(image)
}
