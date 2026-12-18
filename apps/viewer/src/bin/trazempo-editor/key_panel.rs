//! A compact manual-key editor beside the timeline ruler.
use super::*;
use crate::workspace::{
    editing::manual_keys::KeyEdit,
    properties::{property_name, Property, PROPERTIES},
};
use key_controls::{field, key_button, Popup};
use std::cell::RefCell;
use trazempo_pose::timeline::{Curve, Key};

#[path = "key_curve_ui.rs"]
mod key_curve_ui;
use key_curve_ui::CurveEditor;

pub(super) const WIDTH: f64 = 376.;
const ARM_PROPERTY_BLOCKER: &str = "Arm targets do not support rotation or scale. Choose X or Y.";

#[derive(Clone, Copy)]
#[repr(isize)]
pub(super) enum Command {
    Toggle,
    Property,
    Pick,
    Add,
    Move,
    Delete,
    Curve,
    Apply,
}

impl Command {
    pub fn from_tag(tag: isize) -> Option<Self> {
        use Command::*;
        [Toggle, Property, Pick, Add, Move, Delete, Curve, Apply]
            .get(tag as usize)
            .copied()
    }
}

pub(super) struct KeyPanel {
    pub view: Retained<EditorView>,
    object: Retained<NSTextField>,
    playhead: Retained<NSTextField>,
    property: Popup,
    key: Popup,
    add: Retained<NSControl>,
    destination: Retained<NSTextField>,
    move_key: Retained<NSControl>,
    delete: Retained<NSControl>,
    curve: CurveEditor,
    status: Retained<NSTextField>,
    scope: Cell<(Option<usize>, Property)>,
    times: RefCell<Vec<f64>>,
    selected: Cell<Option<Key<f64>>>,
    blocker: Cell<Option<&'static str>>,
}

impl KeyPanel {
    pub fn new(root: &EditorView, parent: &NSView) -> Self {
        let view = EditorView::new([0.; 4], root.mtm());
        label(&view, "Object:", [10., 0., 43., 16.], 11., MUTED);
        let object = panel_context::readout(
            &view,
            "Manual key object ID",
            "No selection",
            [53., 0., 203., 16.],
            11.,
            TEXT,
        );
        let playhead = label(&view, "", [264., 0., 102., 16.], 11., MUTED);
        let property = Popup::new(
            root,
            &view,
            "Manual key property",
            Command::Property as isize,
            [8., 16., 108., 26.],
        );
        property.items(PROPERTIES.map(property_name));
        let key = Popup::new(
            root,
            &view,
            "Manual key time",
            Command::Pick as isize,
            [120., 16., 246., 26.],
        );
        key.items(["No manual keys"]);
        let action = |title, name, command: Command, frame| {
            key_button(root, &view, title, name, command as isize, frame)
        };
        let add = action(
            "Add at Playhead",
            "Add a manual key at the playhead without changing its pose",
            Command::Add,
            [8., 43., 132., 26.],
        );
        let destination = field(
            root,
            &view,
            "Destination frame (whole number)",
            "Frame #",
            Command::Move as isize,
            [146., 46., 66., 21.],
        );
        let move_key = action(
            "Move",
            "Move the manual key to the destination frame",
            Command::Move,
            [217., 43., 68., 26.],
        );
        let delete = action(
            "Delete",
            "Delete the selected manual key",
            Command::Delete,
            [290., 43., 76., 26.],
        );
        let curve = CurveEditor::new(root, &view);
        let status = label(&view, "", [10., 118., 355., 27.], 11., MUTED);
        status.setMaximumNumberOfLines(2);
        status.setSelectable(true);
        unsafe {
            let cell: Retained<AnyObject> = msg_send![&status, cell];
            let _: () = msg_send![&cell, setWraps: true];
        }
        view.setHidden(true);
        parent.addSubview(&view);
        Self {
            view,
            object,
            playhead,
            property,
            key,
            add,
            destination,
            move_key,
            delete,
            curve,
            status,
            scope: Cell::new((None, Property::X)),
            times: RefCell::default(),
            selected: Cell::new(None),
            blocker: Cell::new(None),
        }
    }

    pub fn highlight(&self) -> Option<(usize, f64)> {
        if self.view.isHidden() {
            return None;
        }
        Some((self.property.index(), self.selected.get()?.0))
    }

    pub fn end_fields(&self, window: &NSWindow) {
        if self.destination.currentEditor().is_some() || self.curve.has_field_editor() {
            let _ = window.makeFirstResponder(None);
        }
    }

    pub fn sync(&self, ws: &Workspace) {
        if self.view.isHidden() {
            return;
        }
        let property = PROPERTIES[self.property.index()];
        let scope = (ws.selected_row(), property);
        let changed = self.scope.replace(scope) != scope;
        if changed {
            panel_context::set_readout(&self.object, ws.selected_id().unwrap_or("No selection"));
        }
        panel_context::set_readout(&self.playhead, &format!("Playhead: {}", ws.preview.frame()));
        let keys = ws.manual_keys(property);
        let mut times = self.times.borrow_mut();
        let times_changed = !times.iter().copied().eq(keys.iter().map(|key| key.0));
        if times_changed {
            self.key.items(
                std::iter::once(if keys.is_empty() {
                    "No manual keys".into()
                } else {
                    "Select manual key…".into()
                })
                .chain(
                    keys.iter()
                        .enumerate()
                        .map(|(i, key)| key_title(ws, i, key.0)),
                ),
            );
            *times = keys.iter().map(|key| key.0).collect();
        }
        drop(times);
        let previous = if changed {
            None
        } else {
            self.selected.get().map(|key| key.0)
        };
        let key_changed = self.select(ws, previous);
        let blocker = if ws.is_original() {
            Some("Original comparison · Switch to Edited to edit keys.")
        } else if ws.preview.playing() {
            Some("Pause playback to edit keys.")
        } else if ws.dragging() {
            Some("Finish or cancel the drag to edit keys.")
        } else if scope.0.is_none() {
            Some("Select a visible, unlocked layer to edit keys.")
        } else if !ws.can_edit_property(property) {
            Some(ARM_PROPERTY_BLOCKER)
        } else {
            None
        };
        if self.blocker.replace(blocker) != blocker
            || changed
            || times_changed
            || key_changed
            || self.status.stringValue().is_empty()
        {
            self.feedback(
                false,
                blocker.unwrap_or(
                    "Choose a property and add at the playhead, or select a manual key.",
                ),
            );
        }
        self.enable();
    }

    fn select(&self, ws: &Workspace, time: Option<f64>) -> bool {
        let keys = ws.manual_keys(PROPERTIES[self.property.index()]);
        let index = keys.iter().position(|key| Some(key.0) == time);
        let item = index.map_or(0, |i| i + 1);
        if self.key.index() != item {
            self.key.select(item);
        }
        let selected = index.map(|i| keys[i]);
        let changed = self.selected.replace(selected) != selected;
        if changed {
            self.curve
                .show_value(selected.map_or(Curve::Linear, |key| key.2));
            self.destination.setStringValue(ns_string!(""));
        }
        changed
    }

    fn enable(&self) {
        let active = self.blocker.get().is_none();
        let selected = self.selected.get().is_some();
        self.property
            .0
            .setEnabled(active || self.blocker.get() == Some(ARM_PROPERTY_BLOCKER));
        self.key
            .0
            .setEnabled(active && !self.times.borrow().is_empty());
        self.add.setEnabled(active);
        self.destination.setEnabled(active && selected);
        self.move_key.setEnabled(active && selected);
        self.delete.setEnabled(active && selected);
        self.curve.sync(selected, active && selected);
    }

    pub fn perform(&self, command: Command, ws: &mut Workspace) -> bool {
        match command {
            Command::Toggle => return false,
            Command::Pick => {
                let time = self
                    .key
                    .index()
                    .checked_sub(1)
                    .and_then(|i| self.times.borrow().get(i).copied());
                self.select(ws, time);
                self.feedback(
                    false,
                    if time.is_some() {
                        "The outgoing curve shapes the segment to the next manual key."
                    } else {
                        "Select a manual key to move, delete, or edit its curve."
                    },
                );
            }
            Command::Curve => self.feedback(
                false,
                if self.curve.is_bezier() {
                    "Bézier controls: x (time) 0–1, y (weight) −10–10."
                } else {
                    "Click Apply Curve to change the selected key."
                },
            ),
            Command::Property => {}
            _ => match self.apply_edit(command, ws) {
                Ok((changed, time, status)) => {
                    self.sync(ws);
                    self.select(ws, time);
                    self.enable();
                    self.feedback(false, if changed { status } else { "Key unchanged." });
                    return changed;
                }
                Err(error) => self.feedback(true, &error.to_string()),
            },
        }
        self.sync(ws);
        false
    }

    fn apply_edit(
        &self,
        command: Command,
        ws: &mut Workspace,
    ) -> RenderResult<(bool, Option<f64>, &'static str)> {
        let time = || {
            self.selected
                .get()
                .map(|key| key.0)
                .ok_or("Select a manual key first.")
        };
        let (edit, selected, success) = match command {
            Command::Add => (
                KeyEdit::Add,
                Some(ws.key_time(ws.preview.frame())),
                "Manual key added at the playhead.",
            ),
            Command::Move => {
                let frame = self
                    .destination
                    .stringValue()
                    .to_string()
                    .trim()
                    .parse()
                    .map_err(|_| "Enter a whole destination frame.")?;
                (
                    KeyEdit::Move {
                        time: time()?,
                        frame,
                    },
                    Some(ws.key_time(frame)),
                    "Manual key moved.",
                )
            }
            Command::Delete => (
                KeyEdit::Delete { time: time()? },
                None,
                "Manual key deleted.",
            ),
            Command::Apply => {
                let time = time()?;
                (
                    KeyEdit::SetCurve {
                        time,
                        curve: self.curve.value()?,
                    },
                    Some(time),
                    "Outgoing curve applied.",
                )
            }
            _ => unreachable!(),
        };
        Ok((
            ws.edit_key(PROPERTIES[self.property.index()], edit)?,
            selected,
            success,
        ))
    }

    fn feedback(&self, error: bool, text: &str) {
        let text = NSString::from_str(text);
        self.status.setStringValue(&text);
        self.status.setToolTip(Some(&text));
        self.status
            .setTextColor(Some(&color(if error { 0xffcc84 } else { MUTED })));
    }
}

fn key_title(ws: &Workspace, index: usize, time: f64) -> String {
    let position = time / ws.key_time(1);
    let frame = position.round() as u32;
    if frame < ws.preview.frame_count() && ws.key_time(frame) == time {
        format!("{} · Frame {frame}", index + 1)
    } else {
        format!("{} · Off-grid ({position:.4} fr)", index + 1)
    }
}
