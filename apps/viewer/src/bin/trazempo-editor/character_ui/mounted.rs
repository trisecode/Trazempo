// Compiled only by target/v07/inspector/proof.py, as a child of a scratch
// copy of desktop.rs. Never activates the app or orders the window onscreen.
use super::*;
use objc2_foundation::NSObjectProtocol;

pub fn verify() -> RenderResult<()> {
    let path = std::env::args_os().nth(1).unwrap();
    let path = Path::new(&path);
    let pair = path.ends_with("t7-profile-pair");
    let mtm = MainThreadMarker::new().expect("AppKit requires the main thread");
    autoreleasepool(|_| {
        let app = NSApplication::sharedApplication(mtm);
        assert_eq!(app.windows().count(), 0);
        let project = OpenedProject::open(path)?;
        let mut ws = project.workspace()?;
        let frame = [0., 0., 1200., 760.];
        let root = mount_workspace(frame, &mut ws, project.graph(), "Character study", mtm, &mut Disabled)?;
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm), rect(frame), NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered, true,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setContentView(Some(&root));
        root.arrange();
        root.layoutSubtreeIfNeeded();
        let ui = root.ivars().get().unwrap();
        let mut input = input::Input::default();
        let mut shown = (0, false);
        let mut send = |ws: &mut Workspace, name, text: Option<&str>, now| {
            let control = find(&root, name);
            assert!(control.isEnabled(), "{name:?} is disabled");
            if let Some(text) = text {
                control.clone().downcast::<NSTextField>().unwrap().setStringValue(&NSString::from_str(text));
            }
            unsafe {
                let action: Sel = msg_send![&control, action];
                let target: Retained<AnyObject> = msg_send![&control, target];
                assert!(app.sendAction_to_from(action, Some(&target), Some(&control)));
            }
            root.apply_actions(&mut input, &window, ws, &project, now);
            input.refresh::<Disabled>(&root, &window, ws, &mut shown, &mut None);
            ui.timeline.update(ws.preview.frame(), ws.preview.playing());
            assert!(!window.isVisible() && !window.isKeyWindow() && !app.isActive());
        };
        let value = |name| find(&root, name).downcast::<NSTextField>().unwrap().stringValue().to_string();
        let pixels = || unsafe {
            let count = (ui.canvas.width * ui.canvas.height * 4) as usize;
            std::slice::from_raw_parts(ui.bitmap.bitmapData(), count).to_vec()
        };
        let at = Duration::ZERO;
        let before = pixels();
        send(&mut ws, "courier--coat", None, at);
        assert_eq!(ws.selected_id(), Some("courier--coat"));
        send(&mut ws, "Character", None, at);
        assert_eq!(ws.selected_id(), Some("courier--coat"));
        assert_eq!(value("Character instance"), "courier");
        assert_eq!(value("Character edit scope"), "Local overrides · Edited");
        send(&mut ws, "Select Instance", None, at);
        assert_eq!(ws.selected_id(), Some("courier"));
        assert!(!find(&root, "Select Instance").isEnabled());
        assert!(!find(&root, "Apply Pose").isEnabled());
        assert!(!find(&root, "Undo").isEnabled());
        send(&mut ws, "courier--near_arm", None, at);
        let sampled = ws.local_values().unwrap();
        send(&mut ws, "Capture Pose", None, at);
        assert_eq!(value("Captured pose"), "courier · Frame 0");
        assert!(!find(&root, "Undo").isEnabled());
        assert!(ui.inspector.isHidden());
        let head = value("Head scale (×)");
        let torso = value("Torso scale (×)");
        send(&mut ws, "Head scale (×)", Some("1.2"), at);
        assert_eq!(value("Head scale (×)"), "1.2");
        assert_eq!(value("Torso scale (×)"), torso);
        let scaled_head = pixels();
        assert!(scaled_head != before);
        send(&mut ws, "Torso scale (×)", Some("0.95"), at);
        assert_eq!(value("Torso scale (×)"), "0.95");
        let scaled = pixels();
        assert!(scaled != scaled_head);
        send(&mut ws, "Hide Pocket", None, at);
        let edited = pixels();
        assert!(edited != scaled);
        assert!(find(&root, "Show Pocket").isEnabled());
        send(&mut ws, "Undo", None, at);
        assert_eq!(pixels(), scaled);
        send(&mut ws, "Torso scale (×)", Some("0"), at);
        assert_eq!(value("Inspector status"), "Character scales must be greater than zero.");
        assert_eq!(value("Torso scale (×)"), "0.95");
        assert!(find(&root, "Undo").isEnabled() && find(&root, "Redo").isEnabled());
        assert_eq!(pixels(), scaled);
        send(&mut ws, "Head scale (×)", Some("NaN"), at);
        assert_eq!(value("Inspector status"), "Scale must be a finite number.");
        assert_eq!(value("Head scale (×)"), "1.2");
        assert_eq!(pixels(), scaled);
        assert!(find(&root, "Undo").isEnabled() && find(&root, "Redo").isEnabled());
        send(&mut ws, "Lock courier--pocket-stitch", None, at);
        send(&mut ws, "Hide Pocket", None, at);
        assert_eq!(value("Inspector status"), "Character control 'courier--pocket-stitch' is hidden or locked.");
        assert_eq!(pixels(), scaled);
        assert!(find(&root, "Undo").isEnabled() && find(&root, "Redo").isEnabled());
        send(&mut ws, "Lock courier--pocket-stitch", None, at);
        send(&mut ws, "Redo", None, at);
        assert_eq!(pixels(), edited);
        if pair {
            let stride = ui.canvas.width as usize * 4;
            assert!(edited.chunks_exact(stride).zip(before.chunks_exact(stride)).all(|(a, b)| a[1500 * 4..] == b[1500 * 4..]),
                "editing the courier changed the witness side of the canvas");
            send(&mut ws, "witness--coat", None, at);
            assert_eq!(value("Character instance"), "witness");
            assert_eq!(value("Head scale (×)"), head);
            assert_eq!(value("Torso scale (×)"), torso);
            assert!(find(&root, "Hide Pocket").isEnabled());
            send(&mut ws, "courier--coat", None, at);
        }

        send(&mut ws, "Switch to generated-only Original", None, at);
        assert_eq!(value("Character edit scope"), "Template · Read-only");
        assert_eq!(value("Head scale (×)"), head);
        assert_eq!(pixels(), before);
        for name in ["Head scale (×)", "Torso scale (×)", "Hide Pocket", "Apply Pose", "Undo", "Redo"] {
            assert!(!find(&root, name).isEnabled(), "{name} in Original");
        }
        assert!(find(&root, "Capture Pose").isEnabled());
        send(&mut ws, "Switch to Edited", None, at);
        assert_eq!(pixels(), edited);
        send(&mut ws, "Play or pause", None, at);
        assert!(ws.preview.playing());
        for name in ["Head scale (×)", "Show Pocket", "Capture Pose", "Apply Pose", "Undo"] {
            assert!(!find(&root, name).isEnabled(), "{name} during Play");
        }
        ws.preview.tick_editor(Duration::from_millis(500));
        send(&mut ws, "Play or pause", None, Duration::from_millis(500));
        assert!(!ws.preview.playing());
        send(&mut ws, "Next frame", None, Duration::from_millis(500));
        let destination = ws.preview.frame();
        assert!(destination > 1);
        assert_eq!(value("Captured pose"), "courier · Frame 0");
        let motion = pixels();
        assert!(motion != edited);
        send(&mut ws, "courier--near_arm", None, at);
        assert_ne!(&ws.local_values().unwrap()[..2], &sampled[..2]);
        send(&mut ws, "Apply Pose", None, at);
        assert_eq!(ws.preview.frame(), destination);
        assert_eq!(ws.selected_id(), Some("courier--near_arm"));
        let restored = ws.local_values().unwrap();
        assert!((restored[0] - sampled[0]).abs() < 1e-8 && (restored[1] - sampled[1]).abs() < 1e-8);
        assert_eq!(value("Head scale (×)"), "1.2");
        assert_eq!(value("Torso scale (×)"), "0.95");
        assert!(find(&root, "Show Pocket").isEnabled());
        let applied = pixels();
        assert!(applied != motion);
        send(&mut ws, "Undo", None, at);
        assert_eq!(pixels(), motion);
        send(&mut ws, "Redo", None, at);
        assert_eq!(pixels(), applied);

        send(&mut ws, "ground", None, at);
        assert_eq!(value("Character instance"), "No profile instance");
        assert!(!find(&root, "Select Instance").isEnabled());
        assert!(!find(&root, "Head scale (×)").isEnabled());
        send(&mut ws, "Apply Pose", None, at);
        assert_eq!(value("Inspector status"), "Select a T3 profile character instance.");
        assert_eq!(pixels(), applied);
        assert_eq!(ws.selected_id(), Some("ground"));
        for (width, height) in [(1200., 760.), Layout::MIN_SIZE] {
            root.setFrameSize(NSSize::new(width, height));
            root.arrange();
            root.layoutSubtreeIfNeeded();
            check_layout(&root);
        }
        send(&mut ws, "Layer", None, at);
        assert!(!ui.inspector.isHidden());
        assert_eq!(value("Selected layer ID"), "ground");
        let x = find(&root, "X (px)").downcast::<NSTextField>().unwrap();
        let original = x.stringValue().to_string().parse::<f64>().unwrap();
        send(&mut ws, "X (px)", Some(&(original + 1.).to_string()), at);
        assert_eq!(value("X (px)"), (original + 1.).to_string());
        send(&mut ws, "Undo", None, at);
        assert_eq!(pixels(), applied);
        send(&mut ws, "Character", None, at);
        assert_eq!(value("Captured pose"), "courier · Frame 0");
        window.close();
        println!("{}: native selection, two scales, pocket, capture/apply at frame {destination}, Play/Pause/Next, error atomicity, compare, shared history, layer path, layout at 840×540 and 1200×760; never visible or key", path.display());
        Ok(())
    })
}

fn find(root: &NSView, name: &str) -> Retained<NSControl> {
    fn by_name(view: &NSView, name: &str) -> Option<Retained<NSControl>> {
        for child in view.subviews().iter().filter(|child| !child.isHidden()) {
            if let Ok(control) = child.clone().downcast::<NSControl>() {
                let label: Option<Retained<NSString>> = unsafe { msg_send![&control, accessibilityLabel] };
                if label.is_some_and(|label| label.to_string() == name) {
                    return Some(control);
                }
            }
            if let Some(control) = by_name(&child, name) {
                return Some(control);
            }
        }
        None
    }
    by_name(root, name).unwrap_or_else(|| panic!("missing mounted control {name:?}"))
}

fn check_layout(root: &EditorView) {
    let mode = find(root, "Layer");
    let scope = find(root, "Character edit scope");
    let status = find(root, "Inspector status");
    let body = unsafe { scope.superview() }.unwrap();
    let clip = unsafe { body.superview() }.unwrap();
    let scroll = unsafe { clip.superview() }.unwrap();
    let visible: NSRect = unsafe { msg_send![&scroll, documentVisibleRect] };
    let children: Vec<_> = body.subviews().iter().filter(|v| !v.isHidden()).collect();
    for (i, view) in children.iter().enumerate() {
        let a = view.frame();
        assert!(a.origin.x >= 0. && a.origin.x + a.size.width <= visible.size.width, "horizontal clip: {a:?} / {visible:?}");
        assert!(a.origin.y >= 0. && a.origin.y + a.size.height <= body.bounds().size.height);
        for other in &children[i+1..] {
            let b = other.frame();
            assert!(!intersects(a, b), "overlapping character controls: {a:?} / {b:?}");
        }
        if let Ok(control) = view.clone().downcast::<NSControl>() {
            let cell: Retained<AnyObject> = unsafe { msg_send![&control, cell] };
            let text: NSSize = unsafe { msg_send![&cell, cellSize] };
            // The status deliberately wraps and selectable IDs can scroll horizontally.
            if view.isKindOfClass(class!(NSButton)) {
                assert!(text.width <= a.size.width && text.height <= a.size.height, "button clipping: {text:?} / {a:?}");
            }
        }
    }
    assert!(!intersects(mode.frame(), scroll.frame()));
    assert!(scroll.frame().origin.y + scroll.frame().size.height <= root.layout().timeline[1] - ExportUi::FOOTER_HEIGHT);
    let _ = body.scrollRectToVisible(status.frame());
    let visible: NSRect = unsafe { msg_send![&scroll, documentVisibleRect] };
    assert!(visible.origin.y <= status.frame().origin.y);
    assert!(visible.origin.y + visible.size.height >= status.frame().origin.y + status.frame().size.height);
}

fn intersects(a: NSRect, b: NSRect) -> bool {
    a.origin.x < b.origin.x + b.size.width && b.origin.x < a.origin.x + a.size.width
        && a.origin.y < b.origin.y + b.size.height && b.origin.y < a.origin.y + a.size.height
}
