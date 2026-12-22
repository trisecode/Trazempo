//! Native Character inspector for instance-local keys and one in-memory body pose.
use super::*;
use crate::workspace::characters::{CharacterPose, CharacterScope};
use editing_ui::{
    display_number, history_buttons, set_feedback, status_field, sync_history, value_field,
};

#[path = "character_ui/hand_swap.rs"]
mod hand_swap;

const TOGGLE: isize = 0;
const SELECT: isize = 1;
const POCKET: isize = 2;
const CAPTURE: isize = 3;
const APPLY: isize = 4;
const HAND_SWAP: isize = 5;

pub(super) enum Action {
    Toggle,
    Select,
    Pocket,
    Capture,
    Apply,
    HandSwap,
    Scale { head: bool, text: String },
}

impl Action {
    pub fn from_button(tag: isize) -> Option<Self> {
        Some(match tag {
            TOGGLE => Self::Toggle,
            SELECT => Self::Select,
            POCKET => Self::Pocket,
            CAPTURE => Self::Capture,
            APPLY => Self::Apply,
            HAND_SWAP => Self::HandSwap,
            _ => return None,
        })
    }
}

struct Captured {
    pose: CharacterPose,
    source: String,
}

pub(super) struct CharacterUi {
    heading: Retained<NSTextField>,
    mode: Retained<NSControl>,
    scroll: Retained<NSView>,
    instance: Retained<NSTextField>,
    scope: Retained<NSTextField>,
    select: Retained<NSControl>,
    scales: [Retained<NSTextField>; 2],
    pocket: Retained<NSControl>,
    capture: Retained<NSControl>,
    apply: Retained<NSControl>,
    source: Retained<NSTextField>,
    hand_swap: Retained<NSControl>,
    history: [Retained<NSControl>; 2],
    status: Retained<NSTextField>,
    captured: std::cell::RefCell<Option<Captured>>,
}

impl CharacterUi {
    pub const HEADER_HEIGHT: f64 = 32.;

    pub fn new(root: &EditorView) -> Self {
        let heading = label(root, "INSPECTOR", [0.; 4], 11., MINT);
        let mode = button(root, "Character", "Character", sel!(characterCommand:));
        mode.setTag(TOGGLE);
        root.addSubview(&mode);
        let body = EditorView::new([0., 0., 206., 292.], root.mtm());
        let scroll = scroll_view(root, &body, false);
        scroll.setHidden(true);
        let command = |title, name, tag, frame| {
            let control = button(root, title, name, sel!(characterCommand:));
            control.setTag(tag);
            control.setFrame(rect(frame));
            body.addSubview(&control);
            control
        };
        let readout = |name, text, y, rgb| {
            panel_context::readout(&body, name, text, [16., y, 186., 18.], 12., rgb)
        };
        let instance = readout("Character instance", "No profile instance", 3., TEXT);
        let scope = readout("Character edit scope", "Local overrides · Edited", 22., MINT);
        let select = command("Select Instance", "Select Instance", SELECT, [16., 42., 186., 24.]);
        let scales = ["Head scale (×)", "Torso scale (×)"].map(|caption| {
            let head = caption.starts_with("Head");
            let y = if head { 70. } else { 94. };
            label(&body, caption, [16., y + 2., 94., 18.], 12., MUTED);
            value_field(
                root,
                &body,
                caption,
                "Absolute local scale — Return to key at the current frame",
                [112., y, 90., 21.],
                isize::from(!head),
                sel!(changeCharacterScale:),
            )
        });
        // Both controls have the same lifetime and stay in native keyboard order.
        unsafe { scales[0].setNextKeyView(Some(&scales[1])) };
        let pocket = command("Pocket unavailable", "Pocket unavailable", POCKET, [16., 118., 186., 24.]);
        let capture = command("Capture", "Capture Pose", CAPTURE, [16., 146., 91., 24.]);
        let apply = command("Apply", "Apply Pose", APPLY, [112., 146., 90., 24.]);
        let source = readout("Captured pose", "No captured pose", 173., MUTED);
        let hand_swap = command("Swap Hand Drawing…", "Swap Hand Drawing", HAND_SWAP, [16., 192., 186., 24.]);
        let history = history_buttons(root, &body, 220.);
        let status = status_field(&body, 249., 42.);
        Self {
            heading,
            mode,
            scroll,
            instance,
            scope,
            select,
            scales,
            pocket,
            capture,
            apply,
            source,
            hand_swap,
            history,
            status,
            captured: Default::default(),
        }
    }

    pub fn arrange(&self, [x, y, w, h]: Rect) -> Rect {
        self.heading.setFrame(rect([x + 16., y + 9., 91., 19.]));
        self.mode.setFrame(rect([x + 111., y + 4., 91., 24.]));
        let body = [x, y + Self::HEADER_HEIGHT, w, (h - Self::HEADER_HEIGHT - ExportUi::FOOTER_HEIGHT).max(0.)];
        self.scroll.setFrame(rect(body));
        body
    }

    fn visible(&self) -> bool {
        !self.scroll.isHidden()
    }

    pub fn sync(&self, ws: &Workspace) {
        if !self.visible() {
            return;
        }
        let selection = ws.character_selection();
        let idle = !ws.preview.playing() && !ws.dragging();
        let original = selection.map_or(ws.is_original(), |selection| {
            selection.scope == CharacterScope::ReadOnlyTemplate
        });
        let local = idle && !original;
        panel_context::set_readout(
            &self.instance,
            selection.map_or("No profile instance", |selection| selection.root_id),
        );
        panel_context::set_readout(
            &self.scope,
            if original { "Template · Read-only" } else { "Local overrides · Edited" },
        );
        self.select.setEnabled(!ws.dragging() && selection.is_some_and(|s| Some(s.root_id) != ws.selected_id()));
        for (field, head) in self.scales.iter().zip([true, false]) {
            field.setEnabled(local && selection.is_some());
            let value = selection.map_or(String::new(), |s| {
                display_number(if head { s.head_scale } else { s.torso_scale })
            });
            if field.stringValue().to_string() != value {
                field.setStringValue(&NSString::from_str(&value));
            }
        }
        let pocket = selection.and_then(|s| s.pocket_visible);
        self.pocket.setEnabled(local && pocket.is_some());
        panel_context::set_button_title(&self.pocket, match pocket {
            Some(true) => "Hide Pocket",
            Some(false) => "Show Pocket",
            None => "Pocket unavailable",
        });
        // A selected but incompatible rig may still dispatch a pose action so
        // the workspace can report the exact missing or incompatible control.
        let selected = ws.selected_id().is_some();
        self.capture.setEnabled(idle && selected);
        let captured = self.captured.borrow();
        self.apply.setEnabled(local && selected && captured.is_some());
        panel_context::set_readout(&self.source, captured.as_ref().map_or("No captured pose", |c| &c.source));
        self.hand_swap.setEnabled(local && ws.hand_drawing_target().is_some());
        sync_history(&self.history, ws, local);
    }

    pub fn is_editing_field(&self) -> bool {
        self.visible() && self.scales.iter().any(|field| field.currentEditor().is_some())
    }

    pub fn context(&self, ws: &Workspace) {
        if self.visible() {
            let hint = if ws.preview.playing() {
                "Pause playback to edit or capture."
            } else if ws.is_original() {
                "Compare → Edited to make local changes."
            } else if ws.hand_drawing_target().is_some() {
                "Swap the selected wrist path over a shot-local frame range."
            } else if ws.character_selection().is_none() {
                "Select a profile character or one of its layers."
            } else {
                "Return to key scales here. Seek to apply a captured pose."
            };
            self.feedback(None, hint);
        }
    }

    pub fn feedback(&self, error: Option<&str>, success: &str) {
        if self.visible() {
            set_feedback(&self.status, error, success);
            if error.is_some() {
                // At minimum height the status is below the controls.
                let _ = self.status.scrollRectToVisible(self.status.bounds());
            }
        }
    }

    pub fn perform(&self, action: Action, root: &EditorView, ui: &Controls, ws: &mut Workspace) {
        if let Action::Toggle = action {
            let open = !self.visible();
            ui.inspector.setHidden(open);
            self.scroll.setHidden(!open);
            panel_context::set_button_title(&self.mode, if open { "Layer" } else { "Character" });
            self.heading.setStringValue(if open { ns_string!("CHARACTER") } else { ns_string!("INSPECTOR") });
            self.sync(ws);
            self.context(ws);
            return;
        }
        if !self.visible() {
            return;
        }
        // Report backend errors here (without creating a history entry or
        // refreshing the raster when the backend rejects an action).
        let swap = matches!(&action, Action::HandSwap);
        let result = match action {
            Action::Toggle => unreachable!(),
            Action::Select => {
                let result = if ws.select_character_instance() {
                    refresh_selection(root, ws, true).map(|()| "Instance selected.")
                } else {
                    Err("Select a T3 profile character instance.".into())
                };
                return self.finish(ws, result);
            }
            Action::Capture => {
                let result = ws.capture_character_pose().map(|pose| {
                    let instance = ws.character_selection().expect("captured profile instance");
                    let source = format!("{} · Frame {}", instance.root_id, ws.preview.frame());
                    self.captured.replace(Some(Captured { pose, source }));
                    "Body pose captured."
                });
                return self.finish(ws, result);
            }
            Action::Scale { head, text } => {
                let scale = text.trim().parse::<f64>().ok().filter(|value| value.is_finite());
                let Some(scale) = scale else {
                    return self.finish(ws, Err("Scale must be a finite number.".into()));
                };
                ws.set_character_proportions(head.then_some(scale), (!head).then_some(scale))
            }
            Action::Pocket => match ws.character_selection().and_then(|s| s.pocket_visible) {
                Some(visible) => ws.set_character_pocket_visible(!visible),
                None => Err("Pocket appearance is unavailable for this instance.".into()),
            },
            Action::HandSwap => hand_swap::edit(root, ws),
            Action::Apply => match self.captured.borrow().as_ref() {
                Some(captured) => ws.apply_character_pose(&captured.pose),
                None => Err("Capture a body pose before applying it.".into()),
            },
        };
        let result = result.and_then(|changed| {
            if changed {
                refresh_raster(ui, ws)?;
                refresh_selection(root, ws, false)?;
                Ok(if swap { "Hand drawing swapped." } else { "Local adjustment keyed at the current frame." })
            } else {
                Ok(if swap { "No hand drawing change." } else { "No change at the current frame." })
            }
        });
        self.finish(ws, result);
    }

    fn finish(&self, ws: &Workspace, result: RenderResult<&str>) {
        self.sync(ws);
        match result {
            Ok(message) => self.feedback(None, message),
            Err(error) => self.feedback(Some(&error.to_string()), ""),
        }
    }
}
