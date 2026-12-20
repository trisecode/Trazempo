//! Native transport and a lightweight ruler with fixed per-property lanes.
use super::*;
use crate::workspace::{
    properties::{PROPERTIES, property_name},
    timeline::Ruler,
};
use key_panel::{Command, KeyPanel, WIDTH};
use std::cell::RefCell;

#[path = "timeline_ui/audio.rs"]
mod audio;
pub(super) use audio::{Action as AudioAction, Pointer as AudioPointer};
#[path = "timeline_ui/dialogue.rs"]
mod dialogue;
#[path = "timeline_ui/contacts.rs"]
mod contacts;
pub(super) use contacts::Command as ContactsCommand;

/// Pointer results across every custom timeline lane below the ruler.
#[derive(Clone)]
pub(in crate::desktop) enum LaneAction {
    Audio(AudioAction),
    Contacts(ContactsCommand),
}

pub(in crate::desktop) enum LanePointer {
    Miss,
    Consumed,
    Commit(LaneAction),
}

const GOLD: u32 = 0xffcc84;
const RULER_Y: f64 = 76.;
const PLAYHEAD_Y: f64 = RULER_Y - 16.;
const LANE_Y: f64 = 80.;
const LANE_HEIGHT: f64 = 20.;

pub(super) struct Timeline {
    ruler: Cell<Ruler>,
    ruler_width: Cell<f64>,
    last: u32,
    fps: u32,
    marks: Vec<(u32, Retained<NSTextField>)>,
    play: Retained<NSControl>,
    counter: Retained<NSTextField>,
    hint: Retained<NSTextField>,
    properties: [Retained<NSTextField>; PROPERTIES.len()],
    status: Cell<(u32, bool)>,
    selected: Cell<Option<usize>>,
    // Each source occupies its own subrow, including keys at the same time.
    keys: RefCell<Vec<(usize, f64, bool)>>,
    key_panel: KeyPanel,
    show_keys: Retained<NSControl>,
    audio: Option<audio::AudioUi>,
    contacts: Option<contacts::ContactsUi>,
}

impl Timeline {
    fn property_playhead_bottom(&self) -> f64 {
        if self.selected.get().is_some() {
            lane_y(PROPERTIES.len())
        } else {
            LANE_Y
        }
    }

    fn playhead_bottom(&self) -> f64 {
        if self.audio.is_some() {
            lane_y(PROPERTIES.len()) + 4. + audio::HEIGHT
        } else {
            self.property_playhead_bottom()
        }
    }

    /// The contacts lane stacks below the audio rows when the project carries
    /// a sidecar; the whole stack reserves layout space below the key panel.
    fn contacts_height(&self) -> f64 {
        self.contacts.as_ref().map_or(0., |_| contacts::HEIGHT)
    }
}

define_class!(
    #[unsafe(super(NSView))]
    #[name = "TrazempoTimelineView"]
    #[thread_kind = MainThreadOnly]
    #[ivars = OnceCell<Timeline>]
    pub(super) struct TimelineView;

    impl TimelineView {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }

        #[unsafe(method(drawRect:))]
        fn draw(&self, dirty: NSRect) { self.paint(dirty); }
    }
);

impl TimelineView {
    pub fn new(root: &EditorView, ws: &Workspace, fps: u32) -> Retained<Self> {
        let view: Retained<Self> = unsafe {
            msg_send![super(Self::alloc(root.mtm()).set_ivars(OnceCell::new())), initWithFrame: rect([0.; 4])]
        };
        label(&view, "TIMELINE", [16., 13., 80., 19.], 11., MINT);
        let mut play = None;
        for (tag, (title, name)) in [
            ("Back 1", "Previous frame"),
            ("Play", "Play or pause"),
            ("Next 1", "Next frame"),
        ]
        .into_iter()
        .enumerate()
        {
            let control = button(root, title, name, sel!(changeTransport:));
            control.setTag(tag as isize);
            control.setFrame(rect([100. + tag as f64 * 80., 8., 78., 28.]));
            view.addSubview(&control);
            if tag == 1 {
                play = Some(control);
            }
        }
        let last = ws.preview.frame_count() - 1;
        let counter = label(&view, "", [346., 13., 199., 19.], 12., TEXT);
        set_counter(&counter, 0, last, fps);
        counter.setToolTip(None);
        label(&view, "■ Generated", [551., 13., 84., 19.], 11., MINT)
            .setToolTip(Some(ns_string!("Generated keys (upper row) · read-only")));
        label(&view, "▬ Manual", [639., 13., 77., 19.], 11., GOLD)
            .setToolTip(Some(ns_string!("Manual adjustment keys (lower row)")));
        let show_keys = button(
            root,
            "Manual Keys",
            "Show manual key editor",
            sel!(editManualKey:),
        );
        show_keys.setTag(Command::Toggle as isize);
        show_keys.setFrame(rect([727., 8., 104., 28.]));
        view.addSubview(&show_keys);
        let key_panel = KeyPanel::new(root, &view);
        let hint = label(
            &view,
            "Select a layer to see its property tracks.",
            [16., 90., 415., 20.],
            12.,
            MUTED,
        );
        let properties = std::array::from_fn(|i| {
            let field = label(
                &view,
                property_name(PROPERTIES[i]),
                [16., lane_y(i) + 1., 68., 18.],
                11.,
                MUTED,
            );
            field.setHidden(true);
            field
        });
        let marks = (0..last)
            .step_by(last.div_ceil(6).max(1) as usize)
            .chain([last])
            .map(|frame| (frame, label(&view, &frame.to_string(), [0.; 4], 11., MUTED)))
            .collect();
        let audio = audio::AudioUi::new(root, &view, ws);
        let contacts = ws.contacts().is_some().then(|| contacts::ContactsUi::new(root, &view, ws, audio.as_ref().map_or(0., audio::AudioUi::height)));
        let _ = view.ivars().set(Timeline {
            ruler: Cell::new(ws.ruler(0.)),
            ruler_width: Cell::new(0.),
            last,
            fps,
            marks,
            play: play.unwrap(),
            counter,
            hint,
            properties,
            status: Cell::new((0, false)),
            selected: Cell::new(None),
            keys: RefCell::new(Vec::new()),
            key_panel,
            show_keys,
            audio,
            contacts,
        });
        root.addSubview(&view);
        view
    }

    pub fn arrange(&self, frame: Rect) {
        let ui = self.ivars().get().unwrap();
        self.setFrame(rect(frame));
        let width = if ui.key_panel.view.isHidden() {
            frame[2]
        } else {
            frame[2] - WIDTH
        };
        self.cancel_lane_drag();
        ui.key_panel
            .view
            .setFrame(rect([width, 39., WIDTH, frame[3] - 39. - self.audio_height()]));
        ui.ruler_width.set(width);
        let mut ruler = ui.ruler.get();
        ruler.resize(width);
        ui.ruler.set(ruler);
        for (frame, label) in &ui.marks {
            label.setFrame(rect([ruler.frame_x(*frame) - 6., 42., 48., 17.]));
        }
        self.setNeedsDisplay(true);
    }

    pub fn ruler_width(&self) -> f64 {
        self.ivars().get().unwrap().ruler_width.get()
    }

    pub fn ruler_hit(&self, x: f64, y: f64) -> bool {
        let ui = self.ivars().get().unwrap();
        (ui.key_panel.view.isHidden() || x < self.ruler_width())
            && (39. ..LANE_Y).contains(&(y - self.frame().origin.y))
    }

    pub fn audio_height(&self) -> f64 {
        let ui = self.ivars().get().unwrap();
        ui.audio.as_ref().map_or(0., audio::AudioUi::height) + ui.contacts_height()
    }

    pub fn cancel_lane_drag(&self) -> bool {
        let ui = self.ivars().get().unwrap();
        let mut changed = ui.audio.as_ref().is_some_and(|audio| audio.cancel(ui.ruler.get()));
        if let Some(contacts) = &ui.contacts {
            changed |= contacts.cancel(ui.ruler.get());
        }
        if changed { self.setNeedsDisplay(true); }
        changed
    }

    /// Route lane pointers: the contacts band wins its own strip below the
    /// audio rows; everything else keeps the audio/dialogue behavior.
    /// Clicking anywhere in the lane commits a pending offset edit: the
    /// timeline view never becomes first responder, so AppKit would otherwise
    /// leave the field editing open and swallow the value.
    pub fn contact_control(&self, sender: &NSControl) -> Option<ContactsCommand> {
        if sender.tag() == 3 {
            self.ivars().get()?.contacts.as_ref()?.offset_command()
        } else {
            ContactsCommand::from_sender(sender)
        }
    }

    pub fn end_contacts_fields(&self, window: &NSWindow, y: f64) {
        let Some(contacts) = &self.ivars().get().unwrap().contacts else { return };
        if contacts.band_contains(y) && contacts.editing_offset() {
            unsafe { let _: bool = msg_send![window, makeFirstResponder: None::<&NSView>]; }
        }
    }

    pub fn lane_pointer(&self, kind: NSEventType, p: NSPoint) -> LanePointer {
        let ui = self.ivars().get().unwrap();
        let frame = self.frame();
        let (x, y) = (p.x - frame.origin.x, p.y - frame.origin.y);
        if let Some(contacts) = &ui.contacts {
            match contacts.pointer(ui.ruler.get(), kind, x, y) {
                contacts::Pointer::Miss => {}
                contacts::Pointer::Consumed => {
                    self.setNeedsDisplay(true);
                    return LanePointer::Consumed;
                }
                contacts::Pointer::Commit(command) => {
                    self.setNeedsDisplay(true);
                    return LanePointer::Commit(LaneAction::Contacts(command));
                }
            }
        }
        let result = ui.audio.as_ref().map_or(AudioPointer::Miss, |audio| {
            audio.pointer(ui.ruler.get(), kind, x, y)
        });
        if !matches!(result, AudioPointer::Miss) {
            self.setNeedsDisplay(true);
        }
        match result {
            AudioPointer::Miss => LanePointer::Miss,
            AudioPointer::Consumed => LanePointer::Consumed,
            AudioPointer::Commit(action) => LanePointer::Commit(LaneAction::Audio(action)),
        }
    }

    pub fn contacts_action(&self, command: ContactsCommand, ws: &mut Workspace) -> RenderResult<bool> {
        let ui = self.ivars().get().unwrap();
        let Some(contacts) = ui.contacts.as_ref() else { return Ok(false) };
        let result = contacts.apply(ui.ruler.get(), command, ws);
        self.setNeedsDisplay(true);
        result
    }

    pub fn contacts_feedback(&self, text: &str) {
        if let Some(contacts) = self.ivars().get().unwrap().contacts.as_ref() {
            contacts.feedback(text);
        }
    }

    pub fn sync_contacts_mode(&self, ws: &Workspace) {
        let ui = self.ivars().get().unwrap();
        if ui.contacts.as_ref().is_some_and(|contacts| contacts.update_mode(ws, ui.ruler.get())) {
            self.setNeedsDisplay(true);
        }
    }

    pub fn sync_dialogue_mode(&self, ws: &Workspace) {
        let ui = self.ivars().get().unwrap();
        if ui.audio.as_ref().is_some_and(|audio| audio.update_dialogue_mode(ws, ui.ruler.get())) {
            self.setNeedsDisplay(true);
        }
    }

    pub fn audio_action(&self, action: AudioAction, ws: &mut Workspace) -> RenderResult<bool> {
        let ui = self.ivars().get().unwrap();
        let Some(audio) = ui.audio.as_ref() else { return Ok(false) };
        let result = audio.apply(ui.ruler.get(), action, ws);
        self.setNeedsDisplay(true);
        result
    }

    pub fn sync_audio_lanes(&self, ws: &Workspace) {
        let ui = self.ivars().get().unwrap();
        if let Some(audio) = ui.audio.as_ref() {
            audio.sync(ws, ui.ruler.get());
            self.setNeedsDisplay(true);
        }
    }

    pub fn audio_feedback(&self, text: &str) {
        if let Some(audio) = self.ivars().get().unwrap().audio.as_ref() {
            audio.feedback(text);
        }
    }

    pub fn sync_key_panel(&self, ws: &Workspace) {
        let panel = &self.ivars().get().unwrap().key_panel;
        let highlight = panel.highlight();
        panel.sync(ws);
        // The panel's own controls invalidate themselves. Only a changed
        // key highlight needs the timeline's custom drawing to be refreshed.
        if panel.highlight() != highlight {
            self.setNeedsDisplay(true);
        }
    }

    pub fn end_key_fields(&self, window: &NSWindow) {
        self.ivars().get().unwrap().key_panel.end_fields(window);
    }

    pub fn key_command(&self, command: Command, window: &NSWindow, ws: &mut Workspace) -> bool {
        let ui = self.ivars().get().unwrap();
        self.end_key_fields(window);
        if matches!(command, Command::Toggle) {
            let opening = ui.key_panel.view.isHidden();
            ui.key_panel.view.setHidden(!opening);
            let (title, name) = if opening {
                (
                    ns_string!("Hide Keys"),
                    ns_string!("Hide manual key editor"),
                )
            } else {
                (
                    ns_string!("Manual Keys"),
                    ns_string!("Show manual key editor"),
                )
            };
            unsafe {
                let _: () = msg_send![&ui.show_keys, setTitle: title];
                let _: () = msg_send![&ui.show_keys, setAccessibilityLabel: name];
            }
            ui.show_keys.setToolTip(Some(name));
            let frame = self.frame();
            self.arrange([
                frame.origin.x,
                frame.origin.y,
                frame.size.width,
                frame.size.height,
            ]);
            self.sync_key_panel(ws);
            return false;
        }
        if ui.key_panel.view.isHidden() {
            return false;
        }
        let changed = ui.key_panel.perform(command, ws);
        self.setNeedsDisplay(true);
        changed
    }

    pub fn update(&self, frame: u32, playing: bool) {
        let ui = self.ivars().get().unwrap();
        let (previous, was_playing) = ui.status.replace((frame, playing));
        let opening = playing && !was_playing && frame == 0
            && ui.contacts.is_some() && ui.audio.is_some();
        if previous != frame || opening {
            set_counter(&ui.counter, frame, ui.last, ui.fps);
            if opening {
                objc2_app_kit::NSView::setNeedsDisplay(&ui.counter, true);
            }
            let ruler = ui.ruler.get();
            // Repaint both cursor footprints, including the old cap. AppKit
            // clips the existing drawing to these strips and any other damage.
            for position in [previous, frame] {
                let x = ruler.frame_x(position);
                self.setNeedsDisplayInRect(rect([
                    x - 4.,
                    PLAYHEAD_Y - 1.,
                    9.,
                    ui.playhead_bottom() - PLAYHEAD_Y + 2.,
                ]));
            }
        }
        if was_playing != playing {
            let title = if playing {
                ns_string!("Pause")
            } else {
                ns_string!("Play")
            };
            unsafe {
                let _: () = msg_send![&ui.play, setTitle: title];
            }
        }
    }

    pub fn sync_lanes(&self, ws: &Workspace) {
        let ui = self.ivars().get().unwrap();
        if let Some(contacts) = &ui.contacts {
            contacts.sync(ws, ui.ruler.get());
        }
        let selected = ws.selected_row();
        if ui.selected.replace(selected).is_none() && selected.is_none() {
            return;
        }
        ui.hint.setHidden(selected.is_some());
        for field in &ui.properties {
            field.setHidden(selected.is_none());
        }
        let mut keys = ui.keys.borrow_mut();
        keys.clear();
        if let Some(lanes) = ws.lanes() {
            for (i, lane) in lanes.iter().enumerate() {
                keys.extend(lane.generated.iter().map(|key| (i, key.0, false)));
                keys.extend(lane.adjusted.iter().map(|key| (i, key.0, true)));
            }
        }
        self.setNeedsDisplay(true);
    }

    fn paint(&self, dirty: NSRect) {
        let Some(ui) = self.ivars().get() else { return };
        let ruler = ui.ruler.get();
        if !ui.key_panel.view.isHidden() {
            fill(EDGE, [self.ruler_width(), 40., 1., 137.]);
        }
        let (left, width) = (ruler.x(0.), ruler.x(1.) - ruler.x(0.));
        fill(EDGE, [left, RULER_Y, width, 1.]);
        for frame in (0..=ui.last).step_by(ui.last.div_ceil(96).max(1) as usize) {
            fill(EDGE, [ruler.frame_x(frame), RULER_Y - 5., 1., 5.]);
        }
        for (frame, _) in &ui.marks {
            fill(MUTED, [ruler.frame_x(*frame), RULER_Y - 13., 1., 13.]);
        }
        if ui.selected.get().is_some() {
            for i in 0..PROPERTIES.len() {
                fill(EDGE, [left, lane_y(i) + LANE_HEIGHT - 1., width, 1.]);
            }
        }
        let x = ruler.frame_x(ui.status.get().0);
        let bottom = ui.property_playhead_bottom();
        fill(TEXT, [x, PLAYHEAD_Y, 1., bottom - PLAYHEAD_Y]);
        fill(TEXT, [x - 3., PLAYHEAD_Y, 7., 4.]);
        if let Some(audio) = &ui.audio {
            audio.paint(self, ruler, dirty);
            fill(TEXT, [x, bottom, 1., ui.playhead_bottom() - bottom]);
        }
        if let Some(contacts) = &ui.contacts {
            contacts.paint(self, ruler);
        }
        for &(i, time, adjusted) in ui.keys.borrow().iter() {
            let (y, w, h, rgb) = if adjusted {
                (12., 8., 4., GOLD)
            } else {
                (3., 6., 6., MINT)
            };
            fill(rgb, [ruler.x(time) - w * 0.5, lane_y(i) + y, w, h]);
        }
        if let Some((lane, time)) = ui.key_panel.highlight() {
            color(TEXT).setFill();
            objc2_app_kit::NSFrameRectWithWidth(
                rect([ruler.x(time) - 6., lane_y(lane) + 10., 12., 8.]),
                1.,
            );
        }
    }
}

fn lane_y(i: usize) -> f64 {
    LANE_Y + i as f64 * LANE_HEIGHT
}

fn set_counter(label: &NSTextField, frame: u32, last: u32, fps: u32) {
    let value = NSString::from_str(&format!("Frame {frame} / {last}   ·   {fps} fps"));
    label.setStringValue(&value);
}
