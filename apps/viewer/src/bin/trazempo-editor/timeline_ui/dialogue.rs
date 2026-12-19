//! Dialogue marker overlay and native controls; mutations go through Workspace.
use super::{*, audio::{Action, Pointer}};
use crate::{desktop::key_controls::Popup, workspace::timeline::dialogue::{Marks, replacement, tick_rects}};
use trazempo_pose::audio_project::PlacementView;
use trazempo_viewer::dialogue::{Edit, MarkState, Viseme};

pub(super) use crate::workspace::timeline::dialogue::MARK_REACH;

pub(super) const HEIGHT: f64 = 32.;
const ORIGINAL: &str = "Original · switch to Edited";

#[derive(Clone, Copy)]
pub(in crate::desktop) enum Command {
    Previous,
    Next,
    Change(Viseme),
    Lock,
    Undo,
    Redo,
    Regenerate,
    Release(f64),
}

impl Command {
    pub(in crate::desktop) fn from_sender(sender: &NSControl) -> Option<Self> {
        Some(match sender.tag() {
            4 => Self::Previous,
            5 => Self::Next,
            6 => Self::Lock,
            7 => Self::Undo,
            8 => Self::Redo,
            9 => {
                let index: isize = unsafe { msg_send![sender, indexOfSelectedItem] };
                Self::Change(*Viseme::ALL.get(index as usize)?)
            }
            10 => Self::Regenerate,
            _ => return None,
        })
    }
}

pub(super) struct DialogueUi {
    rows: RefCell<Vec<Option<Marks>>>,
    selected: RefCell<Option<(String, String)>>,
    drag: Cell<Option<(f64, f64)>>,
    mode: Cell<Option<&'static str>>,
    note: Retained<NSTextField>,
    shape: Popup,
    buttons: [Retained<NSControl>; 6],
}

impl DialogueUi {
    pub fn new(root: &EditorView, view: &TimelineView, y: f64) -> Self {
        label(view, "VISEMES", [16., y + 7., 66., 18.], 11., GOLD);
        let buttons = [
            (4, "‹ Mark", "Previous visible viseme mark on this clip", 84., 68.),
            (5, "Mark ›", "Next visible viseme mark on this clip", 154., 68.),
            (6, "Lock", "Lock or unlock selected viseme", 309., 74.),
            (7, "Undo", "Undo the last dialogue edit", 385., 64.),
            (8, "Redo", "Redo the last undone dialogue edit", 451., 64.),
            (10, "Paste Proposal", "Replace generated visemes from copied dialogue JSON; keep corrections", 517., 114.),
        ].map(|(tag, title, name, x, width)| {
            let control = button(root, title, name, sel!(audioTimelineCommand:));
            control.setTag(tag);
            control.setFrame(rect([x, y + 2., width, 26.]));
            view.addSubview(&control);
            control
        });
        let shape = Popup::new(root, view, "Viseme shape", 9, [226., y + 2., 79., 26.]);
        unsafe { shape.0.setAction(Some(sel!(audioTimelineCommand:))) };
        shape.items(Viseme::ALL.map(Viseme::key));
        Self {
            rows: RefCell::new(Vec::new()), selected: RefCell::new(None), drag: Cell::new(None),
            mode: Cell::new(None), note: label(view, "", [637., y + 7., 189., 18.], 11., TEXT),
            shape, buttons,
        }
    }

    pub fn sync<'a>(&self, ws: &Workspace, ruler: Ruler, placements: impl Iterator<Item = PlacementView<'a>>) {
        if let Some(score) = ws.dialogue() {
            self.rows.replace(placements.map(|p| Marks::new(score, p)).collect());
        }
        self.update_mode(ws, ruler);
        self.details(ruler);
    }

    pub fn update_mode(&self, ws: &Workspace, ruler: Ruler) -> bool {
        let mode = if ws.is_original() { Some(ORIGINAL) }
            else if ws.preview.playing() { Some("Pause to edit visemes") } else { None };
        if self.mode.replace(mode) == mode { return false; }
        self.drag.set(None);
        self.details(ruler);
        true
    }

    fn selection<'a>(&self, rows: &'a [Option<Marks>], ruler: Ruler) -> Option<(&'a Marks, usize)> {
        let selected = self.selected.borrow();
        let (clip, id) = selected.as_ref()?;
        let marks = rows.iter().flatten().find(|m| &m.clip == clip)?;
        let index = marks.visible(ruler, ruler.x(0.), ruler.x(1.)).iter().position(|row| &row.mark.id == id)?;
        Some((marks, index))
    }

    pub fn feedback(&self, message: &str) {
        let text = NSString::from_str(message);
        self.note.setStringValue(&text);
        self.note.setToolTip(Some(&text));
    }

    fn details(&self, ruler: Ruler) {
        let rows = self.rows.borrow();
        let selection = self.selection(&rows, ruler);
        let current = selection.map(|(marks, i)| &marks.rows[i]);
        let enabled = self.mode.get().is_none();
        let locked = current.is_some_and(|row| row.locked);
        self.shape.0.setEnabled(enabled && current.is_some() && !locked);
        self.shape.select(current.and_then(|row| Viseme::ALL.iter().position(|&v| v == row.mark.viseme)).unwrap_or(0));
        let title = if locked { ns_string!("Unlock") } else { ns_string!("Lock") };
        unsafe { let _: () = msg_send![&self.buttons[2], setTitle: title]; }
        self.buttons[0].setEnabled(enabled && selection.is_some_and(|(_, i)| i > 0));
        self.buttons[1].setEnabled(enabled && selection.is_some_and(|(marks, i)| i + 1 < marks.visible(ruler, ruler.x(0.), ruler.x(1.)).len()));
        self.buttons[2].setEnabled(enabled && current.is_some());
        self.buttons[3].setEnabled(enabled);
        self.buttons[4].setEnabled(enabled);
        self.buttons[5].setEnabled(enabled && current.is_some());
        if let Some(mode) = self.mode.get() {
            self.feedback(mode);
        } else if let (Some((marks, _)), Some(row)) = (selection, current) {
            let status = if row.locked { "Locked" } else if row.manual { "Manual" } else { "Generated" };
            self.feedback(&format!("{} / {} · {status} · {}", marks.actor, row.mark.viseme.key(), row.mark.source_sample));
        } else {
            self.feedback("Select a mark above the waveform");
        }
    }

    pub fn cancel(&self, ruler: Ruler) -> bool {
        if self.drag.take().is_none() { return false; }
        self.details(ruler);
        true
    }

    pub fn pointer(&self, ruler: Ruler, kind: NSEventType, position: Option<(usize, f64)>, x: f64) -> Option<Pointer> {
        if self.mode.get() == Some(ORIGINAL) { return None; }
        if kind == NSEventType::LeftMouseDown {
            let (slot, row_y) = position?;
            let rows = self.rows.borrow();
            let marks = rows.get(slot)?.as_ref()?;
            let row = {
                let selected = self.selected.borrow();
                let id = selected.as_ref().filter(|(clip, _)| *clip == marks.clip).map(|(_, id)| id.as_str());
                marks.hit(ruler, x, row_y, id)?
            };
            if self.mode.get().is_some() { return Some(Pointer::Consumed); }
            self.selected.replace(Some((marks.clip.clone(), row.mark.id.clone())));
            self.drag.set(Some((x, x)));
            self.details(ruler);
        } else if let Some((from, _)) = self.drag.get() {
            if kind == NSEventType::LeftMouseUp {
                self.drag.set(None);
                return Some(Pointer::Commit(Action::Dialogue(Command::Release(x - from))));
            }
            self.drag.set(Some((from, x)));
            let target = self.selection(&self.rows.borrow(), ruler).and_then(|(marks, i)| {
                let row = &marks.rows[i];
                (!row.locked).then(|| marks.move_target(ruler, row.mark.source_sample, x - from)).flatten()
            });
            if let Some(sample) = target {
                self.feedback(&format!("Release at source {sample} · Esc cancels"));
            } else {
                self.details(ruler);
            }
        }
        self.drag.get().map(|_| Pointer::Consumed)
    }

    pub fn apply(&self, ruler: Ruler, command: Command, ws: &mut Workspace) -> RenderResult<bool> {
        if let Some(mode) = self.mode.get() { return Err(mode.into()); }
        let rows = self.rows.borrow();
        if matches!(command, Command::Undo | Command::Redo) {
            return if matches!(command, Command::Undo) { ws.undo_dialogue() } else { ws.redo_dialogue() };
        }
        let Some((marks, i)) = self.selection(&rows, ruler) else { return Ok(false) };
        let row = &marks.rows[i];
        let id = row.mark.id.as_str();
        match command {
            Command::Previous | Command::Next => {
                let rows = marks.visible(ruler, ruler.x(0.), ruler.x(1.));
                let index = if matches!(command, Command::Previous) { i.checked_sub(1) } else { Some(i + 1) };
                let Some(next) = index.and_then(|index| rows.get(index)) else { return Ok(false) };
                self.selected.replace(Some((marks.clip.clone(), next.mark.id.clone())));
                ws.seek_frame(ruler.frame_at_or_after_sample(marks.sample(next.mark.source_sample)));
                Ok(true)
            }
            Command::Release(delta) => {
                let mut sample = row.mark.source_sample;
                if !row.locked && let Some(target) = marks.move_target(ruler, sample, delta) {
                    ws.edit_dialogue(&marks.clip, Edit::Move { id, source_sample: target })?;
                    sample = target;
                }
                ws.seek_frame(ruler.frame_at_or_after_sample(marks.sample(sample)));
                Ok(true)
            }
            Command::Change(viseme) => ws.edit_dialogue(&marks.clip, Edit::Change { id, viseme }),
            Command::Lock => ws.edit_dialogue(&marks.clip, Edit::Lock { id, locked: !row.locked }),
            Command::Regenerate => {
                let proposal: Option<Retained<NSString>> = unsafe {
                    let pasteboard: Retained<AnyObject> = msg_send![class!(NSPasteboard), generalPasteboard];
                    msg_send![&*pasteboard, stringForType: ns_string!("public.utf8-plain-text")]
                };
                let text = proposal.ok_or("Copy a dialogue JSON proposal first.")?.to_string();
                let generated = replacement(ws.dialogue().unwrap(), &marks.clip, text.as_bytes(), |id| {
                    ws.audio_document()?.voice_clip(id).map(|clip| clip.asset_frames)
                })?;
                ws.edit_dialogue(&marks.clip, Edit::Regenerate(generated))
            }
            Command::Undo | Command::Redo => unreachable!(),
        }
    }

    pub fn paint(&self, ruler: Ruler, slot: usize, y: f64, dirty: NSRect) {
        if self.mode.get() == Some(ORIGINAL) { return; }
        let rows = self.rows.borrow();
        let Some(marks) = rows.get(slot).and_then(Option::as_ref) else { return };
        let selected = self.selected.borrow();
        let selected = selected.as_ref().filter(|(clip, _)| *clip == marks.clip);
        let mut active = None;
        let left = (dirty.origin.x - MARK_REACH).max(ruler.x(0.));
        let right = (dirty.origin.x + dirty.size.width + MARK_REACH).min(ruler.x(1.));
        for row in marks.visible(ruler, left, right) {
            let x = ruler.audio_x(marks.sample(row.mark.source_sample));
            if selected.is_some_and(|(_, id)| *id == row.mark.id) {
                active = Some((x, row));
            } else {
                paint_tick(row, false, x, y);
            }
        }
        if let Some((x, row)) = active {
            paint_tick(row, true, x, y);
            if let Some((from, to)) = self.drag.get()
                && !row.locked && let Some(sample) = marks.move_target(ruler, row.mark.source_sample, to - from)
            {
                fill(GOLD, [ruler.audio_x(marks.sample(sample)), y + 2., 2., 17.]);
            }
        }
    }
}

fn paint_tick(row: &MarkState, selected: bool, x: f64, y: f64) {
    let ink = if selected { TEXT } else if row.manual || row.locked { GOLD } else { MINT };
    for [left, top, w, h] in tick_rects(row, selected) {
        fill(ink, [x + left, y + top, w, h]);
    }
}
