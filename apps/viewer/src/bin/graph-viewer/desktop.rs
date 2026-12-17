//! AppKit only presents the graph's native, premultiplied raster frame.

use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, rc::autoreleasepool, sel};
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
use trazempo_pose::graph::{Canvas, Graph};
use trazempo_viewer::{
    RenderResult,
    graph_playback::{GraphPreview, fit_canvas},
};

const FOOTER: f64 = 32.;

pub fn run(graph: &Graph, project: &Path) -> RenderResult<()> {
    let mut preview = GraphPreview::new(graph)?;
    autoreleasepool(|_| {
        let initial_frame = preview.render()?;
        let mtm = MainThreadMarker::new().ok_or("viewer must run on the main thread")?;
        let app = NSApplication::sharedApplication(mtm);
        if !app.setActivationPolicy(NSApplicationActivationPolicy::Regular) {
            return Err("cannot activate the macOS viewer".into());
        }
        install_menu(&app, mtm);
        app.finishLaunching();

        let size = NSSize::new(840., 560.);
        let frame = NSRect::new(NSPoint::new(0., 0.), size);
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                frame,
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable,
                NSBackingStoreType::Buffered,
                false,
            );
            // The retained Rust handle, not AppKit, owns the window on close.
            window.setReleasedWhenClosed(false);
            window
        };
        window.setContentMinSize(NSSize::new(400., 280.));
        window.setBackgroundColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
            0.043, 0.075, 0.125, 1.,
        )));
        let content = NSView::initWithFrame(NSView::alloc(mtm), frame);

        let width = NSAutoresizingMaskOptions::ViewWidthSizable;
        let image = NSImageView::initWithFrame(NSImageView::alloc(mtm), frame);
        image.setAutoresizingMask(width | NSAutoresizingMaskOptions::ViewHeightSizable);
        // Preserve aspect during AppKit's native live resize as well as our layout pass.
        image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        content.addSubview(&image);

        let label = NSTextField::labelWithString(
            ns_string!("Space Play / Pause   ·   ← / → Step   ·   R Restart"),
            mtm,
        );
        label.setFrame(NSRect::new(
            NSPoint::new(8., 6.),
            NSSize::new(size.width - 16., 20.),
        ));
        label.setAutoresizingMask(width);
        label.setAlignment(NSTextAlignment::Center);
        label.setTextColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
            0.78, 0.86, 0.92, 1.,
        )));
        content.addSubview(&label);
        window.setContentView(Some(&content));
        window.center();

        let canvas = graph.canvas();
        let fit = |size: NSSize| {
            let [x, y, w, h] = fit_canvas(canvas, (size.width, (size.height - FOOTER).max(0.)));
            NSRect::new(NSPoint::new(x, y + FOOTER), NSSize::new(w, h))
        };
        image.setFrame(fit(content.bounds().size));
        present(&image, canvas, initial_frame)?;
        let name = project
            .file_name()
            .unwrap_or(project.as_os_str())
            .to_string_lossy();
        let update_title = |frame: u32, playing: bool, last: u32| {
            let state = if playing { "Playing" } else { "Paused" };
            window.setTitle(&NSString::from_str(&format!(
                "{name} — {frame}/{last} · {} fps · {state}",
                graph.fps()
            )));
        };
        let last = preview.frame_count() - 1;
        update_title(0, false, last);
        window.makeKeyAndOrderFront(None);
        app.activate();

        let clock = Instant::now();
        let mut shown = (0, false);
        while window.isVisible() || window.isMiniaturized() || app.isHidden() {
            autoreleasepool(|_| -> RenderResult<()> {
                let now = clock.elapsed();
                if preview.playing() && (window.isMiniaturized() || app.isHidden()) {
                    preview.toggle(now);
                }
                preview.tick(now);
                let status = (preview.frame(), preview.playing());
                if status.0 != shown.0 {
                    present(&image, canvas, preview.render()?)?;
                }
                if status != shown {
                    update_title(status.0, status.1, last);
                    shown = status;
                }
                let target = fit(content.bounds().size);
                if image.frame() != target {
                    image.setFrame(target);
                }
                app.updateWindows();

                let until = preview.deadline().map_or_else(NSDate::distantFuture, |at| {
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
                    if !window.isKeyWindow() || !handle_key(&event, &mut preview, clock) {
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
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Graph Viewer"));
    unsafe {
        // Standard NSApplication action; a nil target uses the responder chain.
        menu.addItemWithTitle_action_keyEquivalent(
            ns_string!("Quit Graph Viewer"),
            Some(sel!(terminate:)),
            ns_string!("q"),
        );
        let item = bar.addItemWithTitle_action_keyEquivalent(ns_string!(""), None, ns_string!(""));
        item.setSubmenu(Some(&menu));
    }
    app.setMainMenu(Some(&bar));
}

fn handle_key(event: &NSEvent, preview: &mut GraphPreview<'_>, clock: Instant) -> bool {
    use NSEventModifierFlags as Mods;
    if event.r#type() != NSEventType::KeyDown
        || event
            .modifierFlags()
            .intersects(Mods::Command | Mods::Control | Mods::Option)
    {
        return false;
    }
    let Some(key) = event.charactersIgnoringModifiers() else {
        return false;
    };
    let key = key.to_string();
    let is_key = |code| key.chars().map(u32::from).eq([code]);
    match key.as_str() {
        " " => {
            if !event.isARepeat() {
                preview.toggle(clock.elapsed());
            }
        }
        "r" | "R" => preview.restart(),
        _ if is_key(NSLeftArrowFunctionKey) || is_key(NSRightArrowFunctionKey) => {
            preview.tick(clock.elapsed());
            preview.step(is_key(NSRightArrowFunctionKey));
        }
        _ => return false,
    }
    true
}

fn present(view: &NSImageView, canvas: Canvas, rgba: &[u8]) -> RenderResult<()> {
    let (width, height) = (canvas.width as isize, canvas.height as isize);
    let rep = unsafe {
        // Null planes request an AppKit-owned buffer. The default bitmap format
        // for these inputs is packed 8-bit RGBA with alpha last and premultiplied.
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), ptr::null_mut(), width, height, 8, 4, true, false,
            NSDeviceRGBColorSpace, width * 4, 32,
        )
    }.ok_or("cannot allocate an AppKit graph frame image")?;
    let dest = rep.bitmapData();
    if dest.is_null() || rgba.len() != (width * height * 4) as usize {
        return Err("invalid AppKit graph frame buffer".into());
    }
    // The representation has width*height*4 writable bytes, separate from Skia's buffer.
    unsafe { ptr::copy_nonoverlapping(rgba.as_ptr(), dest, rgba.len()) };
    let size = NSSize::new(f64::from(canvas.width), f64::from(canvas.height));
    rep.setSize(size);
    let image = NSImage::initWithSize(NSImage::alloc(), size);
    image.addRepresentation(&rep);
    view.setImage(Some(&image));
    Ok(())
}
