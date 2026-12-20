//! Contacts lane overlay and native controls; mutations go through Workspace.
use super::*;
#[cfg(test)]
use super::{audio::HEIGHT as AUDIO_HEIGHT, dialogue::HEIGHT as DIALOGUE_HEIGHT};
use crate::workspace::contacts as lane;
use trazempo_viewer::contacts::{ContactState, Contacts, Edit};

const HEADER: f64 = 31.;
const ROW: f64 = 22.;
const BAR: f64 = 12.;
pub(super) const HEIGHT: f64 = HEADER + ROW + 3.;
const ORIGINAL: &str = "Original · switch to Edited";
const PLAYING: &str = "Pause to edit contacts";
const UNREACHED: u32 = 0xe09090;

fn bars_visible(mode: Option<&str>) -> bool {
    mode != Some(ORIGINAL)
}

#[derive(Clone)]
pub(in crate::desktop) enum Command {
    Undo,
    Redo,
    Regenerate,
    Offset { id: String, values: [String; 2] },
    Drag { id: String, t0: f64, t1: f64, seek: u32 },
    Seek(u32),
}

impl Command {
    pub(in crate::desktop) fn from_sender(sender: &NSControl) -> Option<Self> {
        Some(match sender.tag() {
            0 => Self::Undo,
            1 => Self::Redo,
            2 => Self::Regenerate,
            _ => return None,
        })
    }
}

pub(in crate::desktop) enum Pointer {
    Miss,
    Consumed,
    Commit(Command),
}

#[derive(Clone)]
struct Drag {
    id: String,
    zone: lane::Zone,
    from: f64,
    click_id: String,
}

pub(super) struct ContactsUi {
    rows: RefCell<Vec<ContactState>>,
    unreachable: RefCell<std::collections::HashSet<String>>,
    selected: RefCell<Option<String>>,
    drag: RefCell<Option<Drag>>,
    mode: Cell<Option<&'static str>>,
    note: Retained<NSTextField>,
    dx: Retained<NSTextField>,
    dy: Retained<NSTextField>,
    buttons: [Retained<NSControl>; 3],
    top: f64,
}

/// The lane starts exactly where the audio stack ends: the fixed audio rows
/// plus the dialogue strip only when the project actually carries one.
fn top(audio_height: f64) -> f64 {
    lane_y(PROPERTIES.len()) + 4. + audio_height
}

fn coincident<'a>(mut ids: impl Iterator<Item = &'a str> + Clone, selected: Option<&str>, moved: bool) -> Option<&'a str> {
    let first = ids.clone().next();
    if let Some(id) = ids.find(|id| Some(*id) == selected) {
        if moved { return Some(id); }
        return ids.next().or(first);
    }
    first
}

impl ContactsUi {
    fn band(&self) -> std::ops::Range<f64> {
        self.top + HEADER..self.top + HEADER + ROW
    }

    fn bar_y(&self) -> f64 {
        self.top + HEADER + (ROW - BAR) / 2.
    }
}

fn frame_at(ruler: Ruler, seconds: f64) -> u32 {
    (seconds * f64::from(ruler.fps())).round() as u32
}

impl ContactsUi {
    pub fn new(root: &EditorView, view: &TimelineView, ws: &Workspace, audio_height: f64) -> Self {
        let top = top(audio_height);
        label(view, "CONTACTS", [16., top + 8., 64., 17.], 11., GOLD);
        let buttons = [
            (0, "Undo Contacts", "Undo the last contact edit", 84., 112.),
            (1, "Redo Contacts", "Redo the last undone contact edit", 198., 112.),
            (2, "Regenerate", "Replace generated contacts from copied contacts JSON; keep manual contacts", 462., 114.),
        ].map(|(tag, title, name, x, width)| {
            let control = button(root, title, name, sel!(contactsTimelineCommand:));
            control.setTag(tag);
            control.setFrame(rect([x, top + 2., width, 26.]));
            view.addSubview(&control);
            control
        });
        label(view, "Offset", [322., top + 8., 42., 17.], 11., MUTED);
        let dx = offset_field(root, view, "Contact offset X in pixels", "dx", [364., top + 4., 44., 21.]);
        let dy = offset_field(root, view, "Contact offset Y in pixels", "dy", [410., top + 4., 44., 21.]);
        let ui = Self {
            rows: RefCell::new(Vec::new()),
            unreachable: RefCell::default(),
            selected: RefCell::new(None),
            drag: RefCell::new(None),
            mode: Cell::new(None),
            note: label(view, "", [584., top + 7., 194., 19.], 11., TEXT),
            dx,
            dy,
            buttons,
            top,
        };
        let ruler = ws.ruler(0.);
        ui.sync(ws, ruler);
        ui.update_mode(ws, ruler);
        ui
    }

    // Capture both the selection and field values during the AppKit callback.
    // A click can select another bar before the event loop applies the command.
    pub fn offset_command(&self) -> Option<Command> {
        Some(Command::Offset {
            id: self.selected.borrow().clone()?,
            values: [&self.dx, &self.dy].map(|field| field.stringValue().to_string()),
        })
    }

    pub fn editing_offset(&self) -> bool {
        [&self.dx, &self.dy].into_iter().any(|field| {
            let editor: *mut objc2::runtime::AnyObject = unsafe { msg_send![&**field, currentEditor] };
            !editor.is_null()
        })
    }

    pub fn band_contains(&self, y: f64) -> bool {
        self.band().contains(&y)
    }

    pub fn sync(&self, ws: &Workspace, ruler: Ruler) {
        if let Some(contacts) = ws.contacts() {
            self.rows.replace(contacts.effective().to_vec());
            self.refresh_reach(ws);
        }
        self.details(ruler);
    }

    fn refresh_reach(&self, ws: &Workspace) {
        let mut warnings = self.unreachable.borrow_mut();
        warnings.clear();
        for row in self.rows.borrow().iter() {
            let contact = &row.contact;
            if ws.contact_unreachable(&contact.id).unwrap_or_else(|| contact.exceeds_reach()) {
                warnings.insert(contact.id.clone());
            }
        }
    }

    pub fn update_mode(&self, ws: &Workspace, ruler: Ruler) -> bool {
        let mode = if ws.is_original() {
            Some(ORIGINAL)
        } else if ws.preview.playing() {
            Some(PLAYING)
        } else {
            None
        };
        let previous = self.mode.replace(mode);
        if previous == mode {
            return false;
        }
        self.drag.borrow_mut().take();
        if mode.is_none() { self.refresh_reach(ws); }
        self.details(ruler);
        // Native controls invalidate themselves. Starting playback does not
        // change any bar, so don't repaint the waveform on the audio deadline.
        mode.is_none() || bars_visible(previous) != bars_visible(mode)
    }

    fn details(&self, ruler: Ruler) {
        let enabled = self.mode.get().is_none();
        for button in &self.buttons {
            button.setEnabled(enabled);
        }
        let selected = self.selected.borrow().clone();
        let row = selected
            .as_ref()
            .and_then(|id| self.rows.borrow().iter().find(|row| &row.contact.id == id).cloned());
        self.dx.setEnabled(enabled && row.is_some());
        self.dy.setEnabled(enabled && row.is_some());
        if let Some(row) = &row {
            let offset = row.contact.offset.map(|value| format!("{value}"));
            for (field, value) in [(&self.dx, offset[0].as_str()), (&self.dy, offset[1].as_str())] {
                if field.stringValue().to_string() != value {
                    field.setStringValue(&NSString::from_str(value));
                }
            }
        }
        if let Some(mode) = self.mode.get() {
            self.feedback(mode);
        } else if let Some(row) = &row {
            let contact = &row.contact;
            let mut status = format!(
                "{} · {} · {} hand · frames {}–{} · offset ({}, {})",
                contact.id, contact.grip, contact.hand.key(),
                frame_at(ruler, contact.t0), frame_at(ruler, contact.t1),
                contact.offset[0], contact.offset[1],
            );
            if self.unreachable.borrow().contains(&contact.id) {
                status = format!("Unreachable · {status}");
            }
            self.feedback(&status);
        } else {
            self.feedback("Select a bar. Drag to move, edges to trim.");
        }
    }

    pub fn feedback(&self, message: &str) {
        let text = NSString::from_str(message);
        self.note.setStringValue(&text);
        self.note.setToolTip(Some(&text));
    }

    pub fn cancel(&self, ruler: Ruler) -> bool {
        let taken = self.drag.borrow_mut().take().is_some();
        if taken {
            self.details(ruler);
        }
        taken
    }

    pub fn pointer(&self, ruler: Ruler, kind: NSEventType, x: f64, y: f64) -> Pointer {
        if self.mode.get().is_some() {
            return Pointer::Miss;
        }
        if kind == NSEventType::LeftMouseDown {
            if !self.band().contains(&y) {
                return Pointer::Miss;
            }
            let Some((index, zone)) = lane::hit(ruler, &self.rows.borrow(), x) else {
                return Pointer::Miss;
            };
            // Repeated clicks cycle coincident two-hand grips and handoffs.
            let rows = self.rows.borrow();
            let hit = &rows[index].contact;
            let same_interval = |c: &&ContactState| c.contact.t0 == hit.t0 && c.contact.t1 == hit.t1;
            let ids = rows.iter().filter(same_interval).map(|row| row.contact.id.as_str());
            let selected = self.selected.borrow().clone();
            let click_id = coincident(ids.clone(), selected.as_deref(), false).unwrap().to_owned();
            let drag_id = coincident(ids, selected.as_deref(), true).unwrap();
            let contact = rows.iter().find(|row| row.contact.id == drag_id).unwrap().contact.clone();
            drop(rows);
            self.selected.replace(Some(contact.id.clone()));
            self.drag.borrow_mut().replace(Drag { id: contact.id.clone(), zone, from: x, click_id });
            self.details(ruler);
            return Pointer::Commit(Command::Seek(lane::seek_frame(ruler, &contact, x)));
        }
        let Some(drag) = self.drag.borrow().clone() else {
            return Pointer::Miss;
        };
        if kind == NSEventType::LeftMouseDragged {
            self.drag_note(ruler, &drag, x);
            return Pointer::Consumed;
        }
        self.drag.borrow_mut().take();
        if (x - drag.from).abs() < 1. {
            self.selected.replace(Some(drag.click_id));
            self.details(ruler);
            return Pointer::Consumed;
        }
        let rows = self.rows.borrow();
        let row = rows.iter().find(|row| row.contact.id == drag.id).cloned();
        drop(rows);
        let Some(row) = row else {
            return Pointer::Miss;
        };
        let (t0, t1) = match drag.zone {
            lane::Zone::Body => {
                lane::move_target(ruler, &row.contact, x - drag.from)
                    .unwrap_or((row.contact.t0, row.contact.t1))
            }
            zone => lane::trim_target(ruler, &row.contact, zone, x),
        };
        self.details(ruler);
        if (t0, t1) == (row.contact.t0, row.contact.t1) {
            return Pointer::Consumed;
        }
        Pointer::Commit(Command::Drag {
            seek: lane::seek_between(ruler, t0, t1, x),
            id: drag.id,
            t0,
            t1,
        })
    }

    fn drag_note(&self, ruler: Ruler, drag: &Drag, x: f64) {
        let rows = self.rows.borrow();
        let Some(row) = rows.iter().find(|row| row.contact.id == drag.id) else {
            return;
        };
        let text = match drag.zone {
            lane::Zone::Body => lane::move_target(ruler, &row.contact, x - drag.from).map(|(t0, t1)| {
                format!(
                    "Release to move {} to frames {}–{}. Esc cancels.",
                    drag.id, frame_at(ruler, t0), frame_at(ruler, t1)
                )
            }),
            lane::Zone::Start => {
                let (t0, _) = lane::trim_target(ruler, &row.contact, drag.zone, x);
                Some(format!(
                    "Release to start {} at frame {}. Esc cancels.",
                    drag.id, frame_at(ruler, t0)
                ))
            }
            lane::Zone::End => {
                let (_, t1) = lane::trim_target(ruler, &row.contact, drag.zone, x);
                Some(format!(
                    "Release to end {} at frame {}. Esc cancels.",
                    drag.id, frame_at(ruler, t1)
                ))
            }
        };
        drop(rows);
        self.feedback(text.as_deref().unwrap_or("Esc cancels."));
    }

    pub fn apply(&self, ruler: Ruler, command: Command, ws: &mut Workspace) -> RenderResult<bool> {
        if let Some(mode) = self.mode.get() {
            return Err(mode.into());
        }
        let result = match command {
            Command::Undo | Command::Redo => {
                let undo = matches!(command, Command::Undo);
                let changed = if undo { ws.undo_contacts() } else { ws.redo_contacts() };
                self.feedback(match (undo, changed) {
                    (true, true) => "Contact edit undone.",
                    (false, true) => "Contact edit redone.",
                    (true, false) => "No contact edit to undo.",
                    (false, false) => "No contact edit to redo.",
                });
                Ok(changed)
            }
            Command::Regenerate => {
                let duration = ws.duration();
                let proposal: Option<Retained<NSString>> = unsafe {
                    let pasteboard: Retained<AnyObject> = msg_send![class!(NSPasteboard), generalPasteboard];
                    msg_send![&*pasteboard, stringForType: ns_string!("public.utf8-plain-text")]
                };
                let text = proposal.ok_or("Copy a contacts JSON proposal first.")?.to_string();
                let proposal = Contacts::from_json(text.as_bytes(), duration)?;
                let generated = proposal.effective().iter().map(|row| row.contact.clone()).collect();
                let changed = ws.edit_contacts(Edit::Regenerate(generated))?;
                self.feedback(if changed {
                    "Proposal applied; manual contacts kept."
                } else {
                    "Proposal matches current contacts."
                });
                Ok(changed)
            }
            Command::Offset { id, values } => {
                let parse = |text: &str| -> RenderResult<f64> {
                    let text = text.trim();
                    if text.is_empty() { return Ok(0.); }
                    text.parse::<f64>().ok().filter(|value| value.is_finite())
                        .ok_or_else(|| "Offset must be a finite number.".into())
                };
                let (dx, dy) = (parse(&values[0])?, parse(&values[1])?);
                let changed = ws.edit_contacts(Edit::Offset { id: &id, offset: [dx, dy] })?;
                self.feedback(if changed { "Offset applied." } else { "Offset unchanged." });
                Ok(changed)
            }
            Command::Drag { id, t0, t1, seek } => {
                let changed = ws.edit_contacts(Edit::Time { id: &id, t0, t1 })?;
                ws.seek_frame(seek);
                let status = if changed {
                    format!("Contact {} spans frames {}–{}.", id, frame_at(ruler, t0), frame_at(ruler, t1))
                } else {
                    "Interval unchanged.".into()
                };
                self.feedback(&status);
                Ok(changed)
            }
            Command::Seek(frame) => {
                ws.seek_frame(frame);
                Ok(false)
            }
        };
        self.sync(ws, ruler);
        result
    }

    pub fn paint(&self, view: &TimelineView, ruler: Ruler) {
        if !bars_visible(self.mode.get()) || !view.needsToDrawRect(rect([
            0., self.top, view.bounds().size.width, HEIGHT,
        ])) {
            return;
        }
        let left = ruler.x(0.);
        let right = ruler.x(1.);
        fill(EDGE, [left, self.top + HEADER + ROW - 1., right - left, 1.]);
        let selected = self.selected.borrow().clone();
        for row in self.rows.borrow().iter() {
            let (x0, x1) = lane::bar(ruler, &row.contact);
            if !view.needsToDrawRect(rect([x0 - 1., self.bar_y() - 1., (x1 - x0) + 2., BAR + 2.])) {
                continue;
            }
            let active = selected.as_deref() == Some(row.contact.id.as_str());
            let ink = if self.unreachable.borrow().contains(&row.contact.id) {
                UNREACHED
            } else if active {
                TEXT
            } else if row.manual {
                GOLD
            } else {
                MINT
            };
            fill(ink, [x0, self.bar_y(), x1 - x0, BAR]);
            if active {
                color(ink).setFill();
                objc2_app_kit::NSFrameRectWithWidth(rect([x0, self.bar_y(), x1 - x0, BAR]), 1.);
            }
            draw_text(&row.contact.grip, [x0 + 3., self.bar_y() + 1.], GRAPHITE);
        }
    }
}

fn offset_field(
    root: &EditorView,
    view: &TimelineView,
    title: &str,
    hint: &str,
    frame: [f64; 4],
) -> Retained<NSTextField> {
    let field = NSTextField::textFieldWithString(ns_string!(""), root.mtm());
    field.setFrame(rect(frame));
    let title = NSString::from_str(title);
    field.setTag(3);
    field.setToolTip(Some(&title));
    unsafe {
        field.setTarget(Some(root));
        field.setAction(Some(sel!(contactsTimelineCommand:)));
        let _: () = msg_send![&field, setPlaceholderString: &*NSString::from_str(hint)];
        let cell: Retained<AnyObject> = msg_send![&field, cell];
        let _: () = msg_send![&cell, setSendsActionOnEndEditing: true];
        let _: () = msg_send![&field, setAccessibilityLabel: &*title];
    }
    view.addSubview(&field);
    field
}

fn draw_text(text: &str, [x, y]: [f64; 2], rgb: u32) {
    unsafe {
        let font: Retained<AnyObject> = msg_send![class!(NSFont), systemFontOfSize: 9.];
        let attributes: Retained<AnyObject> = msg_send![class!(NSMutableDictionary), new];
        let _: () = msg_send![&attributes, setObject: &*font, forKey: ns_string!("NSFont")];
        let _: () = msg_send![&attributes, setObject: &*color(rgb), forKey: ns_string!("NSColor")];
        let _: () = msg_send![
            &*NSString::from_str(text),
            drawAtPoint: NSPoint::new(x, y),
            withAttributes: &*attributes
        ];
    }
}

#[cfg(test)]
mod contact_gestures {
    use super::*;

    #[test]
    fn stationary_click_cycles_but_drag_keeps_the_selected_hand() {
        let ids = ["near", "far"];
        let pick = |selected, moved| coincident(ids.into_iter(), selected, moved);
        assert_eq!(pick(None, false), Some("near"));
        assert_eq!(pick(Some("near"), true), Some("near"));
        assert_eq!(pick(Some("near"), false), Some("far"));
        assert_eq!(pick(Some("far"), true), Some("far"));
        assert_eq!(pick(Some("far"), false), Some("near"));
    }

    #[test]
    fn play_keeps_the_same_bars_and_only_comparison_hides_them() {
        assert!(bars_visible(None));
        assert!(bars_visible(Some(PLAYING)));
        assert!(!bars_visible(Some(ORIGINAL)));
    }

    #[test]
    fn silent_contacts_start_immediately_after_the_properties() {
        assert_eq!(top(0.), lane_y(PROPERTIES.len()) + 4.);
        assert_eq!(top(AUDIO_HEIGHT) - top(0.), AUDIO_HEIGHT);
        assert_eq!(top(AUDIO_HEIGHT + DIALOGUE_HEIGHT) - top(AUDIO_HEIGHT), DIALOGUE_HEIGHT);
    }
}
