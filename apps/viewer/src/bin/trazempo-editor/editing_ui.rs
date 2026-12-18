//! Native local-value fields, history controls, and transform handles.
use super::*;
pub(super) use crate::workspace::editing::Handles;
use crate::workspace::{
    editing::Handle,
    properties::{property_name, Property, PROPERTIES},
    TargetKind,
};
use objc2_app_kit::{NSFrameRectWithWidth, NSTextAlignment};

const GOLD: u32 = 0xffcc84;

pub(super) enum EditAction {
    Value(Property, String),
    Undo,
    Redo,
    Compare,
    SaveCopy,
    Warnings,
}

pub(super) struct EditingUi {
    fields: [Retained<NSTextField>; 5],
    history: [Retained<NSControl>; 2],
    status: Retained<NSTextField>,
    target: TargetReadout,
}

impl EditingUi {
    pub fn new(root: &EditorView, inspector: &EditorView) -> Self {
        label(
            inspector,
            "LOCAL VALUES  ·  ENTER TO APPLY",
            [16., 92., 188., 16.],
            10.,
            MINT,
        );
        let fields: [Retained<NSTextField>; 5] = std::array::from_fn(|i| {
            let name = property_name(PROPERTIES[i]);
            let caption = match PROPERTIES[i] {
                Property::X => "X (px)",
                Property::Y => "Y (px)",
                Property::Rotation => "Rotation (°)",
                Property::Scale => "Scale (×)",
                Property::Opacity => "Opacity (0–1)",
            };
            let y = 111. + i as f64 * 22.;
            label(inspector, caption, [16., y + 2., 98., 18.], 12., MUTED);
            let field = NSTextField::textFieldWithString(ns_string!(""), root.mtm());
            field.setAlignment(NSTextAlignment::Right);
            field.setFrame(rect([112., y, 90., 21.]));
            field.setTag(i as isize);
            field.setToolTip(Some(&NSString::from_str(&format!(
                "Local {name} — Enter to apply"
            ))));
            unsafe {
                field.setTarget(Some(root));
                field.setAction(Some(sel!(changeValue:)));
                let _: () = msg_send![&field, setAccessibilityLabel: &*NSString::from_str(caption)];
                let cell: Retained<AnyObject> = msg_send![&field, cell];
                let _: () = msg_send![&cell, setSendsActionOnEndEditing: false];
            }
            inspector.addSubview(&field);
            field
        });
        for pair in fields.windows(2) {
            // Both ends remain retained by the same inspector for its lifetime.
            unsafe { pair[0].setNextKeyView(Some(&pair[1])) };
        }
        let history = ["Undo", "Redo"].map(|title| {
            let undo = title == "Undo";
            let control = button(root, title, title, sel!(performCommand:));
            control.setTag(isize::from(!undo));
            control.setFrame(rect([if undo { 16. } else { 112. }, 224., 90., 26.]));
            inspector.addSubview(&control);
            control
        });
        let status = label(inspector, "", [16., 262., 188., 44.], 11., MUTED);
        status.setMaximumNumberOfLines(3);
        status.setSelectable(true);
        unsafe {
            let cell: Retained<AnyObject> = msg_send![&status, cell];
            let _: () = msg_send![&cell, setWraps: true];
        }
        let ui = Self {
            fields,
            history,
            status,
            target: TargetReadout::new(inspector),
        };
        ui.feedback(None, "Select a layer to edit its pose.");
        ui
    }

    pub fn sync(&self, ws: &Workspace) {
        let pose = ws.local_values();
        let idle = !ws.is_original() && !ws.dragging() && !ws.preview.playing();
        for (i, field) in self.fields.iter().enumerate() {
            field.setEnabled(idle && pose.is_some() && ws.can_edit_property(PROPERTIES[i]));
            let text = pose.map_or(String::new(), |values| display_number(values[i]));
            if field.stringValue().to_string() != text {
                field.setStringValue(&NSString::from_str(&text));
            }
        }
        let (undo, redo) = ws.history_availability();
        self.history[0].setEnabled(idle && undo);
        self.history[1].setEnabled(idle && redo);
        self.target.sync(ws);
    }

    pub fn end_field_edit(&self, window: &NSWindow) {
        if self
            .fields
            .iter()
            .any(|field| field.currentEditor().is_some())
        {
            let _ = window.makeFirstResponder(None);
        }
    }

    pub fn context(&self, ws: &Workspace) {
        let hint = if ws.is_original() {
            "Original comparison · Switch to Edited to make adjustments."
        } else if ws.preview.playing() {
            "Pause playback to edit."
        } else if ws.selected_id().is_none() {
            "Select a layer to edit its pose."
        } else {
            match ws.selected_target_kind() {
                Some(TargetKind::Arm) => "+ Move arm target · X/Y\nDrag the handle · Esc cancels",
                Some(TargetKind::Foot) => {
                    "+ Move foot target · Plant-space X/Y\nDrag the handle · Esc cancels"
                }
                None => "+ Move   ○ Rotate   □ Scale\nDrag a handle · Esc cancels",
            }
        };
        self.feedback(None, hint);
    }

    pub fn feedback(&self, error: Option<&str>, success: &str) {
        let message = NSString::from_str(error.unwrap_or(success));
        self.status.setStringValue(&message);
        self.status.setToolTip(Some(&message));
        self.status
            .setTextColor(Some(&color(if error.is_some() { GOLD } else { MUTED })));
    }
}

struct TargetReadout {
    rows: [Retained<NSTextField>; 5],
    project_rows: Vec<(Retained<NSView>, NSPoint)>,
    base_height: f64,
}

impl TargetReadout {
    const TOP: f64 = 310.;
    const ROW_HEIGHT: f64 = 16.;

    fn new(inspector: &EditorView) -> Self {
        // Keep the existing edit controls and action feedback in place. Only
        // the project metadata below them moves when the target rows are shown.
        let project_rows = inspector
            .subviews()
            .iter()
            .filter_map(|view| {
                let origin = view.frame().origin;
                (origin.y >= Self::TOP).then_some((view, origin))
            })
            .collect();
        let rows = [
            "Target reachability",
            "Solved joint angle",
            "Authored joint range",
            "Requested target coordinates",
            "Solved target coordinates",
        ];
        let rows = std::array::from_fn(|i| {
            let field = panel_context::readout(
                inspector,
                rows[i],
                "",
                [16., Self::TOP + Self::ROW_HEIGHT * i as f64, 186., Self::ROW_HEIGHT],
                11.,
                TEXT,
            );
            field.setHidden(true);
            field
        });
        Self {
            rows,
            project_rows,
            base_height: inspector.frame().size.height,
        }
    }

    fn sync(&self, ws: &Workspace) {
        let kind = ws.selected_target_kind();
        let visible = kind.is_some();
        if self.rows[0].isHidden() == visible {
            for row in &self.rows {
                row.setHidden(!visible);
            }
            let shift = if visible {
                Self::ROW_HEIGHT * self.rows.len() as f64
            } else {
                0.
            };
            for (view, origin) in &self.project_rows {
                view.setFrameOrigin(NSPoint::new(origin.x, origin.y + shift));
            }
            // The inspector still owns these rows and only the main thread changes them.
            if let Some(body) = unsafe { self.rows[0].superview() } {
                body.setFrameSize(NSSize::new(
                    body.frame().size.width,
                    self.base_height + shift,
                ));
            }
        }
        let Some(kind) = kind else { return };
        let (joint, space) = match kind {
            TargetKind::Arm => ("Elbow", "Parent space"),
            TargetKind::Foot => ("Knee", "Plant space"),
        };
        let (lines, warning) = match ws.selected_target_pose() {
            Ok(Some(pose)) => {
                let state = if pose.reachable { "Reachable" } else { "Unreachable" };
                let range = pose.limits.map_or_else(
                    || "No authored limits".into(),
                    |[min, max]| format!("Range: {min}°–{max}°"),
                );
                let coords = |label, [x, y]: [f64; 2]| format!("{label}: {x:.1}, {y:.1} px");
                (
                    [
                        format!("{state} · {space}"),
                        format!("{joint} angle: {:.1}°", pose.angle),
                        range,
                        coords("Requested", pose.requested),
                        coords("Solved", pose.solved),
                    ],
                    !pose.reachable,
                )
            }
            _ => (
                ["Target pose unavailable".into(), String::new(), String::new(), String::new(), String::new()],
                true,
            ),
        };
        for (row, line) in self.rows.iter().zip(lines) {
            panel_context::set_readout(row, &line);
        }
        self.rows[0].setTextColor(Some(&color(if warning { GOLD } else { TEXT })));
    }
}

fn display_number(value: f64) -> String {
    if value == 0. {
        return "0".into();
    }
    // Do not round a value the user may submit again as a new key.
    if value.abs() < 0.001 {
        format!("{value:e}")
    } else {
        value.to_string()
    }
}

pub(super) fn property_for_sender(field: &NSTextField) -> Option<Property> {
    PROPERTIES.get(field.tag() as usize).copied()
}

pub(super) fn paint_handles(handles: Handles) {
    let (x, y) = handles.center(Handle::Move);
    let (_, ry) = handles.center(Handle::Rotate);
    let (sx, _) = handles.center(Handle::Scale);
    if handles.kinds().len() > 1 {
        fill(MINT, [x - 0.5, y.min(ry), 1., (ry - y).abs()]);
        fill(MINT, [x.min(sx), y - 0.5, (sx - x).abs(), 1.]);
    }
    for &kind in handles.kinds() {
        let (x, y) = handles.center(kind);
        let square = [x - 8., y - 8., 16., 16.];
        if kind == Handle::Scale {
            fill(GRAPHITE, square);
            color(MINT).setFill();
            NSFrameRectWithWidth(rect([x - 6., y - 6., 12., 12.]), 2.);
            continue;
        }
        let circle = |bounds: Rect, rgb| unsafe {
            let path: Retained<AnyObject> =
                msg_send![class!(NSBezierPath), bezierPathWithOvalInRect: rect(bounds)];
            color(rgb).setFill();
            let _: () = msg_send![&path, fill];
        };
        circle(square, GRAPHITE);
        circle([x - 6., y - 6., 12., 12.], MINT);
        if kind == Handle::Move {
            fill(GRAPHITE, [x - 3., y - 0.5, 6., 1.]);
            fill(GRAPHITE, [x - 0.5, y - 3., 1., 6.]);
        } else {
            circle([x - 4., y - 4., 8., 8.], GRAPHITE);
        }
    }
}
