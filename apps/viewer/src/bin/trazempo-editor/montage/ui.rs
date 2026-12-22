//! Native AppKit montage workspace. AppKit submits commands; the controller owns edits.
#[path = "ui/controller.rs"]
mod controller;
#[path = "ui/native.rs"]
mod native;
#[path = "ui/navigation.rs"]
mod navigation;
#[path = "ui/timeline.rs"]
mod timeline;
#[path = "ui/transport.rs"]
mod transport;

use super::preview;
use controller::{Controller, Edit};
use native::*;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::AnyObject,
    sel,
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSControl, NSEventMask,
    NSEventModifierFlags, NSMenu, NSTextField, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSDefaultRunLoopMode, NSNotification, NSRect, NSSize, NSString, ns_string};
use std::{
    cell::{Cell, OnceCell},
    path::Path,
};
use timeline::Timeline;
use trazempo_pose::sequence::{Composition, Exposure, Transition, TransitionKind};
use trazempo_viewer::RenderResult;

const SEEK: isize = 0;
const SCRUB: isize = 1;
const BACK: isize = 2;
const NEXT: isize = 3;
const TRIM: isize = 4;
const TRANSITION: isize = 5;
const TRANSITION_TYPE: isize = 6;
const LEFT: isize = 7;
const RIGHT: isize = 8;
const UNDO: isize = 9;
const REDO: isize = 10;
const SAVE: isize = 11;
const PLAY: isize = 12;
const MOVIE: isize = 13;
const OPEN_SHOT: isize = 14;
const REPLACE_SOURCE: isize = 15;
const SELECT_SHOT: isize = 100;
const TRANSITIONS: [&str; 3] = ["Cut", "Fade to Black", "Dissolve"];

struct Controls {
    title: Retained<NSTextField>,
    project: Retained<NSTextField>,
    saved: Retained<NSTextField>,
    play: Retained<NSControl>,
    movie: Retained<NSControl>,
    undo: Retained<NSControl>,
    redo: Retained<NSControl>,
    save: Retained<NSControl>,
    preview: Preview,
    preview_error: Retained<NSTextField>,
    exposure: Retained<NSTextField>,
    inspector: Retained<NSTextField>,
    shot: Retained<NSTextField>,
    left: Retained<NSControl>,
    right: Retained<NSControl>,
    trim: Retained<NSTextField>,
    in_label: Retained<NSTextField>,
    out_label: Retained<NSTextField>,
    trim_in: Retained<NSTextField>,
    trim_out: Retained<NSTextField>,
    apply_trim: Retained<NSControl>,
    transition: Retained<NSTextField>,
    transition_help: Retained<NSTextField>,
    kind: Retained<NSControl>,
    duration_label: Retained<NSTextField>,
    duration: Retained<NSTextField>,
    apply_transition: Retained<NSControl>,
    source: Retained<NSTextField>,
    replacement: Retained<NSTextField>,
    open_shot: Retained<NSControl>,
    replace_source: Retained<NSControl>,
    status: Retained<NSTextField>,
    timeline_title: Retained<NSTextField>,
    seek: Retained<NSTextField>,
    ruler: Retained<NSControl>,
    back: Retained<NSControl>,
    next: Retained<NSControl>,
    timeline: Timeline,
}

#[derive(Default)]
struct ViewState {
    controls: OnceCell<Controls>,
    command: Cell<Option<isize>>,
    dirty: Cell<bool>,
    closed: Cell<bool>,
    confirming: Cell<bool>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[name = "TrazempoSequenceEditorView"]
    #[thread_kind = MainThreadOnly]
    #[ivars = ViewState]
    struct SequenceView;

    impl SequenceView {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }

        #[unsafe(method(resizeSubviewsWithOldSize:))]
        fn resize(&self, _: NSSize) { self.arrange(); }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: NSRect) { self.paint(); }

        #[unsafe(method(sequenceControl:))]
        fn action(&self, sender: &NSControl) { self.ivars().command.set(Some(sender.tag())); }

        #[unsafe(method(sequenceUndo:))]
        fn undo(&self, _: &AnyObject) { self.ivars().command.set(Some(UNDO)); }

        #[unsafe(method(sequenceRedo:))]
        fn redo(&self, _: &AnyObject) { self.ivars().command.set(Some(REDO)); }

        #[unsafe(method(sequenceSave:))]
        fn save(&self, _: &AnyObject) { self.ivars().command.set(Some(SAVE)); }

        #[unsafe(method(sequenceClose:))]
        fn close(&self, _: &AnyObject) {
            if let Some(window) = self.window() { window.performClose(None); }
        }

        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, _: &NSWindow) -> bool {
            let state = self.ivars();
            if !state.dirty.get() {
                true
            } else if state.confirming.replace(true) {
                false
            } else {
                let discard = confirm_discard();
                state.confirming.set(false);
                discard
            }
        }

        #[unsafe(method(windowWillClose:))]
        fn will_close(&self, _: &NSNotification) { self.ivars().closed.set(true); }

        #[unsafe(method(applicationShouldTerminate:))]
        fn terminate(&self, _: &NSApplication) -> usize {
            if let Some(window) = self.window() { window.performClose(None); }
            0 // NSTerminateCancel: the window delegate closes our manual event loop.
        }
    }
);

impl SequenceView {
    fn new(
        frame: NSRect,
        session: &Controller,
        mtm: MainThreadMarker,
    ) -> RenderResult<Retained<Self>> {
        let view: Retained<Self> = unsafe {
            msg_send![super(Self::alloc(mtm).set_ivars(ViewState::default())), initWithFrame: frame]
        };
        let ui = Controls::new(&view, session)?;
        assert!(view.ivars().controls.set(ui).is_ok());
        Ok(view)
    }

    fn ui(&self) -> &Controls {
        self.ivars()
            .controls
            .get()
            .expect("mounted sequence editor")
    }

    fn arrange(&self) {
        let Some(ui) = self.ivars().controls.get() else {
            return;
        };
        let NSSize {
            width: w,
            height: h,
        } = self.bounds().size;
        let x = w - 318.;
        let timeline_y = h - 158.;
        ui.title.setFrame(rect(18., 11., 270., 23.));
        ui.project.setFrame(rect(19., 34., w - 541., 18.));
        ui.saved.setFrame(rect(19., 55., w - 38., 18.));
        ui.play.setFrame(rect(w - 505., 14., 104., 30.));
        ui.movie.setFrame(rect(w - 397., 14., 129., 30.));
        ui.undo.setFrame(rect(w - 264., 14., 65., 30.));
        ui.redo.setFrame(rect(w - 195., 14., 65., 30.));
        ui.save.setFrame(rect(w - 124., 14., 108., 30.));

        ui.preview.fit(x - 48., timeline_y - 122.);
        ui.preview_error.setFrame(rect(26., 107., x - 68., 22.));
        ui.exposure
            .setFrame(rect(18., timeline_y - 26., x - 42., 20.));

        ui.inspector.setFrame(rect(x, 94., 288., 20.));
        ui.shot.setFrame(rect(x, 124., 296., 20.));
        ui.left.setFrame(rect(x - 2., 153., 118., 30.));
        ui.right.setFrame(rect(x + 119., 153., 118., 30.));
        ui.trim.setFrame(rect(x, 200., 295., 20.));
        ui.in_label.setFrame(rect(x, 225., 87., 17.));
        ui.out_label.setFrame(rect(x + 100., 225., 90., 17.));
        ui.trim_in.setFrame(rect(x, 246., 87., 23.));
        ui.trim_out.setFrame(rect(x + 100., 246., 87., 23.));
        ui.apply_trim.setFrame(rect(x + 194., 242., 107., 30.));
        ui.transition.setFrame(rect(x, 292., 295., 20.));
        ui.transition_help.setFrame(rect(x, 314., 296., 20.));
        ui.kind.setFrame(rect(x - 2., 343., 176., 26.));
        ui.duration_label.setFrame(rect(x + 186., 329., 110., 16.));
        ui.duration.setFrame(rect(x + 186., 344., 106., 23.));
        ui.apply_transition.setFrame(rect(x - 2., 376., 157., 30.));
        ui.source.setFrame(rect(x, 421., 296., 20.));
        ui.replacement.setFrame(rect(x, 447., 292., 23.));
        ui.open_shot.setFrame(rect(x - 2., 478., 108., 30.));
        ui.replace_source.setFrame(rect(x + 116., 478., 147., 30.));

        ui.status.setFrame(rect(18., h - 29., w - 38., 20.));
        ui.timeline_title
            .setFrame(rect(18., timeline_y + 13., 72., 20.));
        ui.back.setFrame(rect(92., timeline_y + 8., 36., 29.));
        ui.seek.setFrame(rect(134., timeline_y + 12., 116., 22.));
        ui.next.setFrame(rect(254., timeline_y + 8., 36., 29.));
        ui.ruler
            .setFrame(rect(304., timeline_y + 12., w - 322., 23.));
        ui.timeline
            .scroll
            .setFrame(rect(14., timeline_y + 42., w - 28., 82.));
        self.setNeedsDisplay(true);
    }

    fn paint(&self) {
        let NSSize {
            width: w,
            height: h,
        } = self.bounds().size;
        fill(GRAPHITE, self.bounds());
        fill(PANEL, rect(0., 0., w, 80.));
        fill(PANEL, rect(w - 334., 80., 334., h - 238.));
        fill(PANEL, rect(0., h - 158., w, 158.));
        fill(0x0d0f11, rect(16., 89., w - 366., h - 280.));
        for rule in [
            rect(0., 79., w, 1.),
            rect(w - 335., 80., 1., h - 238.),
            rect(0., h - 159., w, 1.),
            rect(0., h - 38., w, 1.),
        ] {
            fill(EDGE, rule);
        }
    }

    fn refresh(&self, session: &Controller, inspector: bool, reveal: bool) {
        let ui = self.ui();
        let sequence = session.sequence();
        let clock = sequence.clock();
        let last = clock.frame_count().saturating_sub(1);
        if inspector {
            let shot = &sequence.shots()[session.selected];
            text(
                &ui.shot,
                &format!(
                    "{} of {} · {}",
                    session.selected + 1,
                    sequence.shots().len(),
                    shot.id()
                ),
            );
            let path = shot.project_dir();
            let relative = path.strip_prefix(session.root()).unwrap_or(path);
            text(&ui.source, &format!("Source: {}", relative.display()));
            text(&ui.replacement, "");
            text(&ui.trim_in, &shot.in_frame().to_string());
            text(&ui.trim_out, &shot.out_frame().to_string());
            let (kind, frames) = shot.transition().map_or((0, 3), |t| {
                (
                    match t.kind {
                        TransitionKind::FadeBlack => 1,
                        TransitionKind::Dissolve => 2,
                    },
                    t.frames,
                )
            });
            unsafe {
                let _: () = msg_send![&ui.kind, selectItemAtIndex: kind as isize];
            }
            text(&ui.duration, &frames.to_string());
            ui.kind.setEnabled(session.selected > 0);
            ui.duration.setEnabled(session.selected > 0 && kind != 0);
            ui.apply_transition.setEnabled(session.selected > 0);
            text(
                &ui.transition_help,
                if session.selected == 0 {
                    "The first shot has no incoming transition."
                } else {
                    "Overlap from the previous shot."
                },
            );
            ui.left.setEnabled(session.selected > 0);
            ui.right
                .setEnabled(session.selected + 1 < sequence.shots().len());
            ui.timeline.sync(sequence, session.selected, reveal);
            unsafe {
                let _: () = msg_send![&ui.ruler, setMaxValue: last.max(1) as f64];
            }
            ui.ruler.setEnabled(last != 0);
        }
        self.position(session);
        match super::render(sequence, session.global).and_then(|rgba| ui.preview.present(&rgba)) {
            Ok(()) => ui.preview_error.setHidden(true),
            Err(error) => {
                ui.preview.view.setHidden(true);
                text(&ui.preview_error, &format!("Preview unavailable: {error}"));
                ui.preview_error.setHidden(false);
            }
        }
    }

    fn position(&self, session: &Controller) {
        let ui = self.ui();
        let sequence = session.sequence();
        let clock = sequence.clock();
        let last = clock.frame_count() - 1;
        ui.back.setEnabled(session.global > 0);
        ui.next.setEnabled(session.global < last);
        ui.ruler.setDoubleValue(session.global as f64);
        if ui.seek.currentEditor().is_none() {
            ui.seek
                .setStringValue(&NSString::from_str(&session.global.to_string()));
        }
        let expose = |value: Exposure| {
            format!(
                "{} · local {}",
                sequence.shots()[value.shot_index].id(),
                value.local_frame
            )
        };
        let picture = match clock.composition(session.global) {
            Some(Composition::Single(shot)) => expose(shot),
            Some(Composition::Blend(blend)) => {
                format!("{} → {}", expose(blend.outgoing), expose(blend.incoming))
            }
            None => "No exposure".into(),
        };
        text(
            &ui.exposure,
            &format!(
                "Global {} / {last} · {} fps    |    {picture}",
                session.global,
                sequence.fps()
            ),
        );
    }

    fn command(
        &self,
        window: &NSWindow,
        session: &mut Controller,
        command: isize,
    ) -> Result<(), String> {
        let ui = self.ui();
        if command == TRANSITION_TYPE {
            ui.duration
                .setEnabled(ui.kind.isEnabled() && ui.kind_index() != 0);
            return Ok(());
        }
        if command == SAVE {
            let path = session
                .save()
                .map_err(|error| format!("Could not save a copy: {error}"))?;
            text(&ui.saved, &format!("Last saved copy: {}", path.display()));
            self.ivars().dirty.set(false);
            ui.feedback(
                "Copy saved. The original sequence and source shots were not changed.",
                false,
            );
            return Ok(());
        }
        if command == OPEN_SHOT {
            let source = session.sequence().shots()[session.selected].project_dir();
            preview::open_source(source)
                .map_err(|error| format!("Could not open the shot: {error}"))?;
            let mut child = std::env::current_exe()
                .and_then(|exe| std::process::Command::new(exe).arg(source).spawn())
                .map_err(|error| format!("Could not open the shot editor: {error}"))?;
            // The graph editor owns its own AppKit event loop. Reap it without
            // blocking the montage or coupling either window's lifetime.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            ui.feedback("Opened the source in a separate shot editor.", false);
            return Ok(());
        }
        let seek = || navigation::frame::<u64>(&field_value(&ui.seek), "Global frame");
        let trim = || -> Result<_, String> {
            Ok(Edit::Trim(
                navigation::frame::<u32>(&field_value(&ui.trim_in), "Trim in")?,
                navigation::frame::<u32>(&field_value(&ui.trim_out), "Trim out")?,
            ))
        };
        let transition = || {
            let kind = match ui.kind_index() {
                1 => TransitionKind::FadeBlack,
                2 => TransitionKind::Dissolve,
                _ => return Ok(Edit::Transition(None)),
            };
            let frames = navigation::frame::<u32>(&field_value(&ui.duration), "Overlap duration")?;
            Ok::<_, String>(Edit::Transition(Some(Transition { kind, frames })))
        };
        let commit_fields = || {
            if [&ui.seek, &ui.trim_in, &ui.trim_out, &ui.duration, &ui.replacement]
                .iter()
                .any(|field| field.currentEditor().is_some())
            {
                window.makeFirstResponder(None);
            }
        };
        let (edit, success) = match command {
            SEEK => {
                let frame = seek()?;
                let last = session.sequence().clock().frame_count().saturating_sub(1);
                if frame > last {
                    return Err(format!("Global frame must be between 0 and {last}."));
                }
                commit_fields();
                session.seek(frame);
                self.refresh(session, false, false);
                ui.feedback("", false);
                return Ok(());
            }
            SCRUB | BACK | NEXT => {
                commit_fields();
                match command {
                    SCRUB => session.seek(ui.ruler.doubleValue().round() as u64),
                    BACK => session.step(-1),
                    _ => session.step(1),
                }
                self.refresh(session, false, false);
                return Ok(());
            }
            TRIM => (trim()?, "Trim applied."),
            TRANSITION => (transition()?, "Transition applied."),
            REPLACE_SOURCE => (
                Edit::ReplaceSource(field_value(&ui.replacement)),
                "Source replaced. Save Copy to keep this montage change.",
            ),
            LEFT => (Edit::Move(-1), "Shot moved earlier."),
            RIGHT => (Edit::Move(1), "Shot moved later."),
            UNDO => (Edit::Undo, "Edit undone."),
            REDO => (Edit::Redo, "Edit redone."),
            value if value >= SELECT_SHOT => {
                commit_fields();
                session.select((value - SELECT_SHOT) as usize);
                self.refresh(session, true, true);
                ui.feedback("", false);
                return Ok(());
            }
            _ => return Ok(()),
        };
        if session.edit(edit)? {
            commit_fields();
            self.ivars().dirty.set(session.dirty());
            self.refresh(session, true, true);
            ui.feedback(success, false);
        } else {
            let message = match command {
                UNDO => "Nothing to undo.",
                REDO => "Nothing to redo.",
                REPLACE_SOURCE => "The selected shot already uses this source.",
                _ => "Shot is already at the end of the timeline in that direction.",
            };
            ui.feedback(message, false);
        }
        Ok(())
    }
}

impl Controls {
    fn new(root: &SequenceView, session: &Controller) -> RenderResult<Self> {
        let name = session
            .root()
            .file_name()
            .unwrap_or(session.root().as_os_str())
            .to_string_lossy();
        let saved = label(
            root,
            "Save Copy creates a new project. The original stays unchanged.",
            11.,
            MUTED,
        );
        saved.setSelectable(true);
        let replacement = field(
            root,
            "Replacement source folder inside the montage",
            REPLACE_SOURCE,
        );
        replacement.setPlaceholderString(Some(ns_string!("Paste the saved shot folder path")));
        Ok(Self {
            title: label(root, "Sequence Editor", 17., TEXT),
            project: label(root, &name, 12., MUTED),
            saved,
            play: button(root, root, "Play", "Play or pause the montage", PLAY),
            movie: button(
                root,
                root,
                "Export MP4",
                "Export or cancel the montage movie",
                MOVIE,
            ),
            undo: button(root, root, "Undo", "Undo sequence edit", UNDO),
            redo: button(root, root, "Redo", "Redo sequence edit", REDO),
            save: button(
                root,
                root,
                "Save Copy",
                "Save a new sequence project copy",
                SAVE,
            ),
            preview: Preview::new(session.sequence().canvas(), root)?,
            preview_error: label(root, "", 13., ERROR),
            exposure: label(root, "", 12., TEXT),
            inspector: label(root, "Shot Inspector", 15., TEXT),
            shot: label(root, "", 13., MINT),
            left: button(
                root,
                root,
                "← Move Left",
                "Move selected shot earlier",
                LEFT,
            ),
            right: button(
                root,
                root,
                "Move Right →",
                "Move selected shot later",
                RIGHT,
            ),
            trim: label(root, "Trim · Source Frames", 15., TEXT),
            in_label: label(root, "In (inclusive)", 11., MUTED),
            out_label: label(root, "Out (exclusive)", 11., MUTED),
            trim_in: field(root, "Trim in: inclusive source frame", TRIM),
            trim_out: field(root, "Trim out: exclusive source frame", TRIM),
            apply_trim: button(
                root,
                root,
                "Apply Trim",
                "Apply the selected shot’s trim",
                TRIM,
            ),
            transition: label(root, "Incoming Transition", 15., TEXT),
            transition_help: label(root, "", 11., MUTED),
            kind: popup(root, &TRANSITIONS, TRANSITION_TYPE),
            duration_label: label(root, "Overlap frames", 11., MUTED),
            duration: field(
                root,
                "Incoming transition overlap duration in frames",
                TRANSITION,
            ),
            apply_transition: button(
                root,
                root,
                "Apply Transition",
                "Apply the incoming transition",
                TRANSITION,
            ),
            source: label(root, "", 12., MUTED),
            replacement,
            open_shot: button(root, root, "Open Shot", "Open the selected source shot", OPEN_SHOT),
            replace_source: button(
                root,
                root,
                "Replace Source",
                "Replace the selected shot source",
                REPLACE_SOURCE,
            ),
            status: label(
                root,
                "Select a shot to edit. Drag the ruler or enter a global frame to seek.",
                12.,
                MUTED,
            ),
            timeline_title: label(root, "Timeline", 15., TEXT),
            back: button(root, root, "‹", "Back one frame", BACK),
            seek: field(root, "Global frame: enter a frame and press Return", SEEK),
            next: button(root, root, "›", "Forward one frame", NEXT),
            ruler: slider(root, SCRUB),
            timeline: Timeline::new(root, session.sequence().shots().len()),
        })
    }

    fn kind_index(&self) -> isize {
        unsafe { msg_send![&self.kind, indexOfSelectedItem] }
    }

    fn feedback(&self, message: &str, error: bool) {
        text(&self.status, message);
        self.status
            .setTextColor(Some(&color(if error { ERROR } else { MUTED })));
    }
}

fn install_menu(app: &NSApplication, view: &SequenceView, mtm: MainThreadMarker) {
    let bar = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!(""));
    let app_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Trazempo Editor"));
    let file = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("File"));
    let edit = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Edit"));
    unsafe {
        app_menu.addItemWithTitle_action_keyEquivalent(
            ns_string!("Quit Trazempo Editor"),
            Some(sel!(terminate:)),
            ns_string!("q"),
        );
        for (menu, title, action, key, shift) in [
            (&file, "Save Copy", sel!(sequenceSave:), "s", false),
            (&file, "Close Window", sel!(sequenceClose:), "w", false),
            (&edit, "Undo Sequence Edit", sel!(sequenceUndo:), "z", false),
            (&edit, "Redo Sequence Edit", sel!(sequenceRedo:), "z", true),
        ] {
            let item = menu.addItemWithTitle_action_keyEquivalent(
                &NSString::from_str(title),
                Some(action),
                &NSString::from_str(key),
            );
            item.setTarget(Some(view));
            if shift {
                item.setKeyEquivalentModifierMask(
                    NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
                );
            }
        }
        for (title, action, key) in [
            ("Copy", sel!(copy:), "c"),
            ("Paste", sel!(paste:), "v"),
            ("Select All", sel!(selectAll:), "a"),
        ] {
            edit.addItemWithTitle_action_keyEquivalent(
                &NSString::from_str(title),
                Some(action),
                &NSString::from_str(key),
            );
        }
        for (title, menu) in [
            (ns_string!(""), &app_menu),
            (ns_string!("File"), &file),
            (ns_string!("Edit"), &edit),
        ] {
            bar.addItemWithTitle_action_keyEquivalent(title, None, ns_string!(""))
                .setSubmenu(Some(menu));
        }
    }
    app.setMainMenu(Some(&bar));
}

pub(super) fn run(root: &Path) -> RenderResult<()> {
    let mut session = Controller::open(root)?;
    autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().ok_or("sequence editor must run on the main thread")?;
        let app = NSApplication::sharedApplication(mtm);
        if !app.setActivationPolicy(NSApplicationActivationPolicy::Regular) {
            return Err("cannot activate the macOS sequence editor".into());
        }
        let frame = rect(0., 0., 1180., 750.);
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
            window.setReleasedWhenClosed(false);
            let appearance: Option<Retained<AnyObject>> = msg_send![class!(NSAppearance), appearanceNamed: ns_string!("NSAppearanceNameDarkAqua")];
            let _: () = msg_send![&window, setAppearance: appearance.as_deref()];
            window
        };
        window.setContentMinSize(NSSize::new(990., 690.));
        window.setTitle(ns_string!("Sequence Editor — Trazempo"));
        let view = SequenceView::new(frame, &session, mtm)?;
        install_menu(&app, &view, mtm);
        app.finishLaunching();
        window.setContentView(Some(&view));
        view.arrange();
        view.refresh(&session, true, false);
        window.recalculateKeyViewLoop();
        window.center();
        // Both delegate pointers are weak; the retained view outlives the loop.
        unsafe {
            let _: () = msg_send![&window, setDelegate: &*view];
            let _: () = msg_send![&app, setDelegate: &*view];
        }
        window.makeKeyAndOrderFront(None);
        app.activate();
        let mut transport = transport::Transport::default();
        while !view.ivars().closed.get() {
            autoreleasepool(|_| {
                transport.update(&view, &mut session);
                app.updateWindows();
                let until = transport.deadline();
                if let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(
                    NSEventMask::Any,
                    Some(&until),
                    unsafe { NSDefaultRunLoopMode },
                    true,
                ) {
                    app.sendEvent(&event);
                }
                if !view.ivars().closed.get()
                    && let Some(command) = view.ivars().command.take()
                {
                    if let Err(error) = transport.command(&view, &window, &mut session, command) {
                        view.ui().feedback(&error.to_string(), true);
                    }
                }
            });
        }
        unsafe {
            let _: () = msg_send![&app, setDelegate: None::<&AnyObject>];
            let _: () = msg_send![&window, setDelegate: None::<&AnyObject>];
        }
        app.setMainMenu(None);
        Ok(())
    })
}
