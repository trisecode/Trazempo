//! Mounted editor input diagnostic, kept out of the production event loop.
use super::*;
use objc2::ClassType;
use objc2_app_kit::{NSEvent, NSEventModifierFlags};

// Only the second ruler pass simulates key eligibility. In hidden mode the app never orders
// the window and AppKit's actual key-window and activation state stay unchanged.
define_class!(
    #[unsafe(super(NSWindow))]
    #[name = "TrazempoSelectionProbeWindow"]
    #[thread_kind = MainThreadOnly]
    #[ivars = Cell<bool>]
    struct ProbeWindow;

    impl ProbeWindow {
        #[unsafe(method(isKeyWindow))]
        fn is_key(&self) -> bool {
            self.ivars().get() || unsafe { msg_send![super(self), isKeyWindow] }
        }
    }
);

const NOW: Duration = Duration::from_secs(1);

struct Trial<'a> {
    app: &'a NSApplication,
    window: &'a ProbeWindow,
    root: &'a EditorView,
    project: &'a OpenedProject,
    ws: Workspace<'a>,
    input: input::Input,
    shown: (u32, bool),
    visible: bool,
}

pub(crate) fn run(path: &Path, visible: bool) -> RenderResult<()> {
    let project = OpenedProject::open(path)?;
    autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().ok_or("selection probe must run on the main thread")?;
        let app = NSApplication::sharedApplication(mtm);
        let policy = if visible {
            NSApplicationActivationPolicy::Regular
        } else {
            NSApplicationActivationPolicy::Prohibited
        };
        if app.activationPolicy() != policy && !app.setActivationPolicy(policy) {
            return Err("cannot set AppKit activation policy".into());
        }
        app.finishLaunching();
        let mut native_actions = 0;
        for (width, height) in [Layout::MIN_SIZE, (1200., 760.)] {
            for selected in [false, true] {
                println!("\n=== {width:.0}x{height:.0} selected={selected} ===");
                let frame = [0., 0., width, height];
                let window: Retained<ProbeWindow> = unsafe {
                    msg_send![super(ProbeWindow::alloc(mtm).set_ivars(Cell::new(false))),
                        initWithContentRect: rect(frame),
                        styleMask: NSWindowStyleMask::Titled | NSWindowStyleMask::Closable
                            | NSWindowStyleMask::Miniaturizable | NSWindowStyleMask::Resizable,
                        backing: NSBackingStoreType::Buffered, defer: false]
                };
                // `window` is retained by Rust through the explicit close below.
                unsafe { window.setReleasedWhenClosed(false) };
                let mut ws = project.workspace()?;
                let root =
                    mount_workspace(frame, &mut ws, project.graph(), "Owl", mtm, &mut Disabled)?;
                window.setContentView(Some(&root));
                root.arrange();
                root.layoutSubtreeIfNeeded();
                if visible {
                    window.center();
                    window.makeKeyAndOrderFront(None);
                    app.activate();
                    let limit = std::time::Instant::now() + Duration::from_secs(3);
                    while !window.isKeyWindow() || !app.isActive() {
                        if std::time::Instant::now() >= limit {
                            return Err("window did not acquire focus".into());
                        }
                        if let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
                            NSEventMask::Any,
                            Some(&NSDate::dateWithTimeIntervalSinceNow(0.02)),
                            unsafe { NSDefaultRunLoopMode },
                            true,
                        ) {
                            app.sendEvent(&event);
                        }
                    }
                    window.displayIfNeeded();
                }
                let mut trial = Trial {
                    visible,
                    app: &app,
                    window: &window,
                    root: &root,
                    project: &project,
                    ws,
                    input: input::Input::default(),
                    shown: (0, false),
                };
                let result = trial.exercise((width, height), selected);
                window.close();
                native_actions += result?;
            }
        }
        println!(
            "\nAppKit sendEvent: {native_actions}/16 transport actions delivered. Missing actions are unverified, not passes."
        );
        if visible && native_actions != 16 {
            return Err("incomplete windowed action delivery".into());
        }
        println!(
            "No selection change for any tested transport or ruler event; positive canvas picks verified."
        );
        Ok(())
    })
}

impl Trial<'_> {
    fn exercise(&mut self, size: (f64, f64), selected: bool) -> RenderResult<usize> {
        if self.window.windowNumber() <= 0
            || self.root.size() != size
            || self.ws.preview.frame_count() != 96
        {
            return Err("expected a mounted editor window and the 96-frame edited owl".into());
        }
        self.check_window()?;
        let starting_selection = selected.then_some("sky-star-1");
        if selected {
            self.pick_star(632., 201., "sky-star-1")?;
        }
        let [_, timeline_y, _, _] = self.root.layout().timeline;
        let mut actions = 0;
        for (name, x, tag, action, playing, expected) in [
            ("Play", 219., 1, "Toggle", false, (24, true)),
            ("Pause", 219., 1, "Toggle", true, (24, false)),
            ("Next 1", 299., 2, "Next", false, (25, false)),
            ("Back 1", 139., 0, "Back", false, (23, false)),
        ] {
            self.prepare(playing);
            let received = self.click(name, NSPoint::new(x, timeline_y + 22.), Some(tag))?;
            let expected = match received {
                Some(actual) if actual == action => {
                    actions += 1;
                    expected
                }
                None => (24, playing),
                other => {
                    return Err(format!("{name}: expected {action}, received {other:?}").into());
                }
            };
            self.expect(name, expected, starting_selection)?;
        }
        let timeline = &self.root.ivars().get().unwrap().timeline;
        let ruler = self.ws.ruler(timeline.ruler_width());
        for simulate_key in [false, true] {
            if self.visible && simulate_key {
                continue;
            }
            self.prepare(true);
            let label = if simulate_key {
                "ruler (key predicate only)"
            } else {
                "ruler"
            };
            self.window.ivars().set(simulate_key);
            let result = (|| -> RenderResult<()> {
                for (kind, frame) in [
                    (NSEventType::LeftMouseDown, 32),
                    (NSEventType::LeftMouseDragged, 48),
                    (NSEventType::LeftMouseUp, 72),
                ] {
                    let point = NSPoint::new(ruler.frame_x(frame), timeline_y + 71.);
                    if self
                        .mouse(label, point, &self.event(kind, point), None)?
                        .is_some()
                    {
                        return Err("ruler dispatched a transport button action".into());
                    }
                    let expected = if self.visible || simulate_key {
                        (frame, false)
                    } else {
                        (24, true)
                    };
                    self.expect(label, expected, starting_selection)?;
                }
                Ok(())
            })();
            self.window.ivars().set(false);
            result?;
        }
        self.prepare(false);
        self.pick_star(784., 245., "sky-star-3")?;
        self.pick_star(711., 105., "sky-star-2")?;
        Ok(actions)
    }

    fn prepare(&mut self, playing: bool) {
        let ui = self.root.ivars().get().unwrap();
        self.ws.seek_frame(24);
        if self.ws.preview.playing() != playing {
            self.ws.preview.toggle(NOW);
        }
        self.input.refresh::<Disabled>(
            self.root,
            self.window,
            &mut self.ws,
            &mut self.shown,
            &mut None,
        );
        ui.timeline
            .update(self.ws.preview.frame(), self.ws.preview.playing());
    }

    fn pick_star(&mut self, x: f64, y: f64, id: &str) -> RenderResult<()> {
        let view = self.root.viewport(self.root.ivars().get().unwrap());
        let [vx, vy, _, _] = self.root.layout().viewport;
        let [ix, iy, _, _] = view.image;
        let point = NSPoint::new(vx + ix + x * view.scale, vy + iy + y * view.scale);
        if self.click(id, point, None)?.is_some() {
            return Err("canvas pick dispatched a transport button action".into());
        }
        self.expect(id, (self.ws.preview.frame(), false), Some(id))
    }

    fn expect(
        &self,
        label: &str,
        expected: (u32, bool),
        selection: Option<&str>,
    ) -> RenderResult<()> {
        let actual = (self.ws.preview.frame(), self.ws.preview.playing());
        if actual != expected || self.ws.selected_id() != selection {
            return Err(format!("{label}: expected (frame, playing)={expected:?}, selection={selection:?}; got {actual:?}, {:?}", self.ws.selected_id()).into());
        }
        Ok(())
    }

    fn click(
        &mut self,
        label: &str,
        point: NSPoint,
        tag: Option<isize>,
    ) -> RenderResult<Option<&'static str>> {
        // Queue both events in AppKit, not at the OS level. When NSButton
        // tracks synchronously in sendEvent it can dequeue the release.
        for kind in [NSEventType::LeftMouseUp, NSEventType::LeftMouseDown] {
            self.app.postEvent_atStart(&self.event(kind, point), true);
        }
        let down = self
            .dequeue(NSEventMask::LeftMouseDown)
            .ok_or("missing queued mouse-down")?;
        let mut action = self.mouse(label, point, &down, tag)?;
        if let Some(up) = self.dequeue(NSEventMask::LeftMouseUp) {
            if let Some(on_up) = self.mouse(label, point, &up, None)? {
                if action.replace(on_up).is_some() {
                    return Err("more than one transport action for a click".into());
                }
            }
        } else {
            println!("{label} up consumed inside AppKit");
        }
        Ok(action)
    }

    fn dequeue(&self, mask: NSEventMask) -> Option<Retained<NSEvent>> {
        self.app.nextEventMatchingMask_untilDate_inMode_dequeue(
            mask,
            Some(&NSDate::distantPast()),
            unsafe { NSDefaultRunLoopMode },
            true,
        )
    }

    fn event(&self, kind: NSEventType, point: NSPoint) -> Retained<NSEvent> {
        let location = self.root.convertPoint_toView(point, None);
        unsafe {
            msg_send![NSEvent::class(), mouseEventWithType: kind,
                location: location, modifierFlags: NSEventModifierFlags::empty(),
                timestamp: 0.0_f64, windowNumber: self.window.windowNumber(),
                context: ptr::null::<AnyObject>(), eventNumber: 1_isize, clickCount: 1_isize,
                pressure: if kind == NSEventType::LeftMouseUp { 0.0_f32 } else { 1.0_f32 }]
        }
    }

    fn mouse(
        &mut self,
        label: &str,
        point: NSPoint,
        event: &NSEvent,
        expected_tag: Option<isize>,
    ) -> RenderResult<Option<&'static str>> {
        self.check_window()?;
        let ui = self.root.ivars().get().unwrap();
        let location = event.locationInWindow();
        let root_point = self.root.convertPoint_fromView(location, None);
        if event.windowNumber() != self.window.windowNumber()
            || (point.x - root_point.x)
                .abs()
                .max((point.y - root_point.y).abs())
                > 1e-6
        {
            return Err("synthetic event did not round-trip through window coordinates".into());
        }
        // The root is the window's mounted content view throughout this call.
        let parent = unsafe { self.root.superview() }.ok_or("missing editor superview")?;
        let hit = self
            .root
            .hitTest(parent.convertPoint_fromView(location, None));
        let control = hit.as_ref().and_then(|v| v.downcast_ref::<NSControl>());
        let selector: Option<Sel> = control.and_then(|c| unsafe { msg_send![c, action] });
        let target = hit.as_ref().map(|v| v.class().name());
        let tag = control.map(NSControl::tag);
        let [x, y, _, _] = self.root.layout().viewport;
        let viewport = (root_point.x - x, root_point.y - y);
        let pixel = self.root.viewport(ui).canvas_point(viewport);
        let before = (
            self.ws.preview.frame(),
            self.ws.preview.playing(),
            self.ws.selected_id(),
        );
        let intercepted = self
            .input
            .intercept(self.root, self.window, &mut self.ws, event, NOW);
        if !intercepted {
            self.app.sendEvent(event);
        }
        // Observe queued actions before the same controller consumes them.
        let transport = ui.transport.take();
        let action = match transport {
            Some(Transport::Back) => Some("Back"),
            Some(Transport::Toggle) => Some("Toggle"),
            Some(Transport::Next) => Some("Next"),
            None => None,
        };
        ui.transport.set(transport);
        let layer = ui.layer_action.get();
        let edit = ui.edit_action.take();
        let unexpected = (
            layer.is_some(),
            edit.is_some(),
            ui.key_action.get().is_some(),
            ui.export.requested.get(),
        );
        ui.edit_action.set(edit);
        let safe = unexpected == (false, false, false, false);
        if safe {
            self.input
                .actions(self.root, self.window, &mut self.ws, self.project, NOW);
        }
        println!(
            "{label} {kind:?} window=({:.2},{:.2}) root=({:.2},{:.2}) viewport=({:.2},{:.2}) pixel={pixel:?} hit={target:?}/{selector:?}/{tag:?} intercepted={intercepted} transport={action:?} layer={layer:?} actions(layer,edit,key,export)={unexpected:?} before={before:?} after={:?}",
            location.x,
            location.y,
            root_point.x,
            root_point.y,
            viewport.0,
            viewport.1,
            (
                self.ws.preview.frame(),
                self.ws.preview.playing(),
                self.ws.selected_id()
            ),
            kind = event.r#type()
        );
        if !safe {
            return Err("unexpected action; not executed by the offscreen probe".into());
        }
        if let Some(expected_tag) = expected_tag {
            if intercepted
                || pixel.is_some()
                || selector != Some(sel!(changeTransport:))
                || tag != Some(expected_tag)
            {
                return Err(format!("{label}: click missed transport tag {expected_tag}").into());
            }
        }
        self.check_window()?;
        Ok(action)
    }

    fn check_window(&self) -> RenderResult<()> {
        if self.visible {
            if !self.window.isVisible() || !self.window.isKeyWindow() || !self.app.isActive() {
                return Err("lost key window".into());
            }
            return Ok(());
        }
        if self.window.isVisible() || self.app.isActive() || self.app.keyWindow().is_some() {
            Err("AppKit probe must stay hidden, inactive and unfocused".into())
        } else {
            Ok(())
        }
    }
}
