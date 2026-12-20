//! Routes AppKit events to the editor controller without storing project data in views.
use super::*;
use objc2_app_kit::NSEvent;
use std::time::Duration;

#[derive(Default)]
pub(super) struct Input {
    scrubbing: bool,
    prepared: Option<crate::workspace::prefetch::Frames>,
}

// Submit the opening pose with the playing controls during the device lead.
// Subsequent polls at the same sample must not trigger another redraw.
fn needs_picture(shown: (u32, bool), next: (u32, bool), layered: bool) -> bool {
    shown.0 != next.0 || (layered && shown == (0, false) && next == (0, true))
}

impl Input {
    pub fn refresh<P: Probe>(
        &mut self,
        root: &EditorView,
        window: &NSWindow,
        ws: &mut Workspace,
        shown: &mut (u32, bool),
        stamps: &mut Option<Stamps>,
    ) {
        let ui = root.ivars().get().unwrap();
        if ws.dragging() && (!window.isKeyWindow() || ws.drag_view_changed(root.viewport(ui))) {
            cancel_drag(root, ws);
        }
        let (frame, playing) = (ws.preview.frame(), ws.preview.playing());
        if !playing || self.prepared.as_ref().is_some_and(|frames| !frames.matches(ws)) {
            self.prepared = None;
        }
        if needs_picture(*shown, (frame, playing), ui.canvas_layer.is_some()) {
            let started = playback_probe::raster_start::<P>();
            let raster = refresh_prepared(ui, ws, self.prepared.as_mut());
            if P::ENABLED {
                stamps.as_mut().unwrap().raster_cost = started.unwrap().elapsed();
            }
            if let Err(error) = raster {
                self.prepared = None;
                ws.seek_frame(shown.0);
                report(ui, refresh_pose(root, ws));
                ui.editing
                    .feedback(Some(&format!("Frame {frame} unavailable: {error}")), "");
                *shown = (shown.0, false);
                return;
            }
        }
        if (frame, playing) != *shown {
            ui.editing.end_field_edit(window);
            if playing != shown.1 {
                ui.editing.context(ws);
            }
            report(ui, refresh_pose(root, ws));
            *shown = (frame, playing);
        }
    }

    pub fn intercept(
        &mut self,
        root: &EditorView,
        window: &NSWindow,
        ws: &mut Workspace,
        event: &NSEvent,
        now: Duration,
    ) -> bool {
        let ui = root.ivars().get().unwrap();
        let kind = event.r#type();
        if kind == NSEventType::KeyDown
            && event.keyCode() == 53
            && ws.dragging()
            && window.isKeyWindow()
        {
            cancel_drag(root, ws);
            return true;
        }
        if !matches!(
            kind,
            NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged | NSEventType::LeftMouseUp
        ) || event.windowNumber() != window.windowNumber()
        {
            return false;
        }
        let p = root.convertPoint_fromView(event.locationInWindow(), None);
        let [x, y, _, _] = root.layout().viewport;
        let point = (p.x - x, p.y - y);
        if ws.dragging() && kind != NSEventType::LeftMouseDown {
            let result = ws.drag_to(point);
            let ending = kind == NSEventType::LeftMouseUp;
            let rejected = ws.drag_rejected();
            let committed = ending && ws.finish_drag();
            if let Err(error) = &result {
                ui.editing.feedback(Some(&error.to_string()), "");
            } else if committed {
                ui.editing
                    .feedback(None, "Adjustment keyed at the current frame.");
            } else if ending && !rejected {
                ui.editing.context(ws);
            } else if !rejected {
                ui.editing
                    .feedback(None, "Release to key this pose. Esc cancels.");
            }
            if ending || matches!(result, Ok(true)) {
                report(ui, refresh_edit(root, ws));
            }
            return true;
        }
        if kind == NSEventType::LeftMouseDown {
            self.scrubbing = window.isKeyWindow() && ui.timeline.ruler_hit(p.x, p.y);
            if self.scrubbing {
                ui.editing.end_field_edit(window);
                ui.timeline.end_key_fields(window);
            }
        }
        if self.scrubbing {
            ws.scrub(ui.timeline.ruler_width(), p.x, now);
            self.scrubbing = kind != NSEventType::LeftMouseUp;
            return true;
        }
        let view = root.viewport(ui);
        if kind != NSEventType::LeftMouseDown || !view.in_viewport(point) {
            return false;
        }
        ui.editing.end_field_edit(window);
        ui.timeline.end_key_fields(window);
        if window.isKeyWindow() {
            match ws.begin_drag(view, point) {
                Ok(true) => {
                    ui.editing.sync(ws);
                    ui.timeline.sync_key_panel(ws);
                    ui.editing
                        .feedback(None, "Release to key this pose. Esc cancels.");
                    return true;
                }
                Err(error) => {
                    ui.editing.feedback(Some(&error.to_string()), "");
                    return true;
                }
                Ok(false) => {}
            }
        }
        let result = ws
            .pick(&view, point)
            .and_then(|()| refresh_selection(root, ws, true));
        ui.editing.context(ws);
        report(ui, result);
        false
    }

    pub fn actions(
        &mut self,
        root: &EditorView,
        window: &NSWindow,
        ws: &mut Workspace,
        project: &OpenedProject,
        now: Duration,
    ) {
        let ui = root.ivars().get().unwrap();
        if let Some(action) = ui.transport.take() {
            ui.editing.end_field_edit(window);
            ui.timeline.end_key_fields(window);
            if ws.dragging() {
                cancel_drag(root, ws);
            }
            self.prepared = if matches!(action, Transport::Toggle) && !ws.preview.playing()
                && ws.contacts().is_some() && ws.audio_document().is_some()
            {
                crate::workspace::prefetch::Frames::start(ws)
            } else { None };
            ws.transport(action, now);
            ui.editing.context(ws);
        }
        if let Some(tag) = ui.layer_action.take() {
            ui.editing.end_field_edit(window);
            ui.timeline.end_key_fields(window);
            if ws.dragging() {
                cancel_drag(root, ws);
            }
            let redraw = ui.selection.apply(tag, ws);
            ui.editing.context(ws);
            let result = if redraw {
                refresh_raster(ui, ws)
            } else {
                Ok(())
            }
            .and_then(|()| refresh_selection(root, ws, tag < 0 || tag % 3 == 0));
            report(ui, result);
        }
        if let Some(command) = ui.key_action.take() {
            ui.editing.end_field_edit(window);
            if ui.timeline.key_command(command, window, ws) {
                report(ui, refresh_edit(root, ws));
            }
        }
        if let Some(action) = ui.edit_action.take() {
            ui.editing.end_field_edit(window);
            ui.timeline.end_key_fields(window);
            let (result, success) = match action {
                EditAction::Value(property, text) => (
                    ws.edit_value(property, &text),
                    "Adjustment keyed at the current frame.",
                ),
                EditAction::Undo => (ws.undo(), "Adjustment undone."),
                EditAction::Redo => (ws.redo(), "Adjustment redone."),
                EditAction::Facing => (
                    facing::edit(root, ws).map_err(Into::into),
                    "Character facing updated.",
                ),
                EditAction::Style => (
                    style::edit(root, ws).map_err(Into::into),
                    "Character style updated.",
                ),
                EditAction::Compare => {
                    let result = ws.toggle_comparison().and_then(|()| refresh_edit(root, ws));
                    let (title, hint) = if ws.is_original() {
                        (
                            ns_string!("Compare: Original"),
                            ns_string!("Switch to Edited"),
                        )
                    } else {
                        (
                            ns_string!("Compare: Edited"),
                            ns_string!("Switch to generated-only Original"),
                        )
                    };
                    unsafe {
                        let _: () = msg_send![&ui.compare, setTitle: title];
                        let _: () = msg_send![&ui.compare, setAccessibilityLabel: hint];
                    }
                    ui.compare.setToolTip(Some(hint));
                    ui.editing.context(ws);
                    report(ui, result);
                    return;
                }
                EditAction::SaveCopy => {
                    match project.save_copy(ws) {
                        Ok(path) => alert("Copy saved", &path.display().to_string()),
                        Err(error) => alert("Could not save a copy", &error.to_string()),
                    }
                    return;
                }
                EditAction::Warnings => {
                    let warnings = project.graph().warnings().collect::<Vec<_>>().join("\n");
                    alert(
                        "Missing edit targets",
                        &format!("These adjustments are retained but not applied:\n\n{warnings}"),
                    );
                    return;
                }
            };
            match result {
                Ok(true) => {
                    ui.editing.feedback(None, success);
                    report(ui, refresh_edit(root, ws));
                }
                Ok(false) => ui.editing.sync(ws),
                Err(error) => {
                    ui.editing.sync(ws);
                    ui.editing.feedback(Some(&error.to_string()), "");
                }
            }
        }
    }
}

fn cancel_drag(root: &EditorView, ws: &mut Workspace) {
    let ui = root.ivars().get().unwrap();
    if ws.cancel_drag() {
        ui.editing.feedback(None, "Drag canceled. Pose unchanged.");
        report(ui, refresh_edit(root, ws));
    }
}

pub(super) fn refresh_edit(root: &EditorView, ws: &mut Workspace) -> RenderResult<()> {
    let ui = root.ivars().get().unwrap();
    refresh_raster(ui, ws)?;
    ui.timeline.sync_lanes(ws);
    refresh_pose(root, ws)
}

fn report(ui: &Controls, result: RenderResult<()>) {
    if let Err(error) = result {
        ui.editing.feedback(Some(&error.to_string()), "");
    }
}

#[test]
fn present_opening_pose_only_on_a_stationary_layer_start() {
    assert!(needs_picture((0, false), (0, true), true));
    assert!(!needs_picture((0, true), (0, true), true));
    assert!(!needs_picture((0, false), (0, true), false));
    assert!(!needs_picture((6, false), (6, true), true));
    assert!(needs_picture((6, false), (7, true), false));
    assert!(needs_picture((7, true), (0, false), true));
}
