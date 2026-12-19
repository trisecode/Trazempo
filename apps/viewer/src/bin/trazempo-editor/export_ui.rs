//! AppKit export confirmation and progress feedback.
use super::*;
use crate::workspace::export::ExportJob;

pub(super) struct ExportUi {
    pub button: Retained<NSControl>,
    pub requested: Cell<bool>,
    audio: Retained<NSControl>,
    status: Retained<NSTextField>,
    path: Retained<NSTextField>,
    copy: Retained<NSControl>,
    shown: Cell<Option<(u32, u32)>>,
}

impl ExportUi {
    pub const BUTTON_FRAME: Rect = [368., 10., 64., 28.];
    pub const FOOTER_HEIGHT: f64 = 79.;

    pub fn new(root: &EditorView) -> Self {
        let control = button(
            root,
            "Export",
            "Export committed edits as PNG and MP4, with WAV when including audio",
            sel!(exportMedia:),
        );
        control.setFrame(rect(Self::BUTTON_FRAME));
        root.addSubview(&control);
        // NSButton is already available at runtime through the shared toolbar
        // controls. Let AppKit track the checkbox state without a callback.
        let audio: Retained<NSControl> = unsafe {
            msg_send![class!(NSButton),
                checkboxWithTitle: ns_string!("Include Audio in Export"),
                target: Option::<&AnyObject>::None,
                action: Option::<Sel>::None]
        };
        unsafe {
            let _: () = msg_send![&audio, setState: 1isize];
        }
        audio.setToolTip(Some(ns_string!(
            "Add AAC audio and mix.wav if the project has audio. Uncheck to export video without audio."
        )));
        root.addSubview(&audio);
        let status = label(root, "", [0.; 4], 11., MUTED);
        status.setMaximumNumberOfLines(3);
        status.setSelectable(true);
        unsafe {
            let cell: Retained<AnyObject> = msg_send![&status, cell];
            let _: () = msg_send![&cell, setWraps: true];
        }
        let path = panel_context::readout(root, "Export folder path", "", [0.; 4], 11., MINT);
        let copy = button(
            root,
            "Copy Path",
            "Copy full export folder path",
            sel!(copyExportPath:),
        );
        root.addSubview(&copy);
        path.setHidden(true);
        copy.setHidden(true);
        Self {
            button: control,
            audio,
            status,
            path,
            copy,
            requested: Cell::new(false),
            shown: Cell::new(None),
        }
    }

    pub fn arrange(&self, [x, y, w, h]: Rect) {
        let top = y + h - Self::FOOTER_HEIGHT;
        self.audio.setFrame(rect([x + 12., top, w - 24., 22.]));
        self.status
            .setFrame(rect([x + 12., top + 27., w - 24., 49.]));
        self.copy.setFrame(rect([x + w - 98., top + 24., 88., 24.]));
        self.path.setFrame(rect([x + 12., top + 50., w - 24., 20.]));
    }

    pub fn update(&self, job: &mut Option<ExportJob>, project: &OpenedProject, ws: &Workspace) {
        if self.requested.replace(false) && job.is_none() {
            let state: isize = unsafe { msg_send![&self.audio, state] };
            let start = if let Some(warning) = project.opaque_dialogue_warning() {
                if !confirm_opaque_export(warning) {
                    self.feedback("Export canceled. No files were written.", false);
                    return;
                }
                project.start_export_omitting_opaque_dialogue(ws, state == 1)
            } else if state == 1 {
                project.start_export(ws)
            } else {
                project.start_silent_export(ws)
            };
            match start {
                Ok(started) => {
                    self.shown.set(None);
                    self.button.setEnabled(false);
                    self.audio.setEnabled(false);
                    *job = Some(started);
                }
                Err(error) => self.feedback(&format!("Export failed: {error}"), true),
            }
        }
        let Some(active) = job.as_mut() else { return };
        if let Some(result) = active.poll() {
            match result {
                Ok(path) => {
                    self.feedback("Exported to", false);
                    panel_context::set_readout(&self.path, &path.to_string_lossy());
                    self.path.setHidden(false);
                    self.copy.setHidden(false);
                }
                Err(error) => self.feedback(&format!("Export failed: {error}"), true),
            }
            *job = None;
            self.button.setEnabled(true);
            self.audio.setEnabled(true);
            return;
        }
        let (done, total) = active.progress();
        if self.shown.replace(Some((done, total))) != Some((done, total)) {
            let message = if done == total {
                format!("Exporting {done}/{total} frames · Finalizing MP4…")
            } else {
                format!("Exporting {done}/{total} frames…")
            };
            self.feedback(&message, false);
        }
    }

    pub fn copy_path(&self) {
        if !self.path.isHidden() {
            panel_context::copy_text(&self.path.stringValue());
        }
    }

    fn feedback(&self, text: &str, error: bool) {
        self.path.setHidden(true);
        self.copy.setHidden(true);
        let text = NSString::from_str(text);
        self.status.setStringValue(&text);
        self.status.setToolTip(Some(&text));
        self.status
            .setTextColor(Some(&color(if error { 0xffcc84 } else { MINT })));
    }
}

fn confirm_opaque_export(warning: &str) -> bool {
    // Keep Cancel as the default; each new export needs explicit confirmation.
    let detail = NSString::from_str(&format!(
        "{warning} Export will not animate lips from this file. The Include Audio setting still applies."
    ));
    unsafe {
        let alert: Retained<AnyObject> = msg_send![class!(NSAlert), new];
        let _: () = msg_send![&alert, setMessageText: ns_string!("Export without lip sync?")];
        let _: () = msg_send![&alert, setInformativeText: &*detail];
        let cancel: Retained<AnyObject> = msg_send![&alert, addButtonWithTitle: ns_string!("Cancel")];
        let _: () = msg_send![&cancel, setKeyEquivalent: ns_string!("\u{1b}")];
        let _: Retained<AnyObject> =
            msg_send![&alert, addButtonWithTitle: ns_string!("Export Without Lip Sync")];
        let response: isize = msg_send![&alert, runModal];
        response == 1001 // NSAlertSecondButtonReturn.
    }
}
