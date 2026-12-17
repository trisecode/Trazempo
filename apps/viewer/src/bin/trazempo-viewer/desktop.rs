//! Native presentation of the shared Skia/Metal readback. AppKit owns the window
//! and the frame images; the renderer never holds a pointer into AppKit.

use super::playback::{FPS, Playback};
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
use std::{ptr, time::Instant};
use trazempo_viewer::{Canvas, RenderResult, Skia, Wave};

pub fn run(wave: Wave, project: &str) -> RenderResult<()> {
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

        const FOOTER: f64 = 42.0;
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

        let hints = NSTextField::labelWithString(
            ns_string!("Space  Play / Pause     ·     ← / →  Step     ·     R  Restart"),
            mtm,
        );
        hints.setFrame(rect(0.0, 10.0, size.width, 22.0));
        hints.setAutoresizingMask(width);
        hints.setAlignment(NSTextAlignment::Center);
        hints.setTextColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
            0.78, 0.86, 0.92, 1.0,
        )));
        content.addSubview(&hints);
        window.setContentView(Some(&content));
        window.center();

        let mut playback = Playback::new(wave.duration());
        let mut renderer = Presentation::default();
        renderer.draw(&image, window.backingScaleFactor(), &wave, &playback)?;
        window.setTitle(&title(project, &playback));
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
                if window.isVisible() {
                    renderer.draw(&image, window.backingScaleFactor(), &wave, &playback)?;
                }
                let status = (playback.frame(), playback.playing());
                if status != shown_status {
                    window.setTitle(&title(project, &playback));
                    shown_status = status;
                }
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
                ) && (!window.isKeyWindow() || !handle_key(&event, &mut playback, clock))
                {
                    app.sendEvent(&event);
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

fn handle_key(event: &NSEvent, playback: &mut Playback, clock: Instant) -> bool {
    let shortcuts = NSEventModifierFlags::Command
        | NSEventModifierFlags::Control
        | NSEventModifierFlags::Option;
    if event.r#type() != NSEventType::KeyDown || event.modifierFlags().intersects(shortcuts) {
        return false;
    }
    let Some(key) = event.charactersIgnoringModifiers() else {
        return false;
    };
    match key.to_string().as_str() {
        " " => {
            if !event.isARepeat() {
                playback.toggle(clock.elapsed());
            }
        }
        "r" | "R" => playback.restart(),
        key if key.chars().map(u32::from).eq([NSLeftArrowFunctionKey]) => playback.step(false),
        key if key.chars().map(u32::from).eq([NSRightArrowFunctionKey]) => playback.step(true),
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
    size: (u32, u32),
    frame: u32,
}

impl Presentation {
    fn draw(
        &mut self,
        view: &NSImageView,
        scale: f64,
        wave: &Wave,
        playback: &Playback,
    ) -> RenderResult<()> {
        let points = view.bounds().size;
        if points.width <= 0.0 || points.height <= 0.0 {
            return Ok(());
        }
        // Preserve the aspect ratio even if the native backing exceeds Canvas's cap.
        let scale = scale.min(4096.0 / points.width.max(points.height));
        let pixels = |length: f64| (length * scale).round().max(1.0) as u32;
        let size = (pixels(points.width), pixels(points.height));
        if size != self.size {
            self.renderer = Some(Skia::new(Canvas::new(size.0, size.1)?)?);
        } else if self.frame == playback.frame() {
            return Ok(());
        }
        let rgba = self
            .renderer
            .as_mut()
            .unwrap()
            .render(&wave.sample(playback.seconds()))?;
        let image = frame_image(size, points, rgba)?;
        view.setImage(Some(&image));
        self.frame = playback.frame();
        self.size = size;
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
