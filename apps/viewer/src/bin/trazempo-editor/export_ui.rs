//! AppKit export feedback stays separate from editing and never opens a modal.
use super::*;
use crate::workspace::export::ExportJob;

pub(super) struct ExportUi {
    pub button: Retained<NSControl>,
    pub requested: Cell<bool>,
    status: Retained<NSTextField>,
    path: Retained<NSTextField>,
    copy: Retained<NSControl>,
    shown: Cell<Option<(u32, u32)>>,
}

impl ExportUi {
    pub const BUTTON_FRAME: Rect = [368., 10., 64., 28.];
    pub const FOOTER_HEIGHT: f64 = 57.;

    pub fn new(root: &EditorView) -> Self {
        let control = button(
            root,
            "Export",
            "Export committed edits as PNG and MP4",
            sel!(exportMedia:),
        );
        control.setFrame(rect(Self::BUTTON_FRAME));
        root.addSubview(&control);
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
            status,
            path,
            copy,
            requested: Cell::new(false),
            shown: Cell::new(None),
        }
    }

    pub fn arrange(&self, [x, y, w, h]: Rect) {
        let top = y + h - Self::FOOTER_HEIGHT;
        self.status
            .setFrame(rect([x + 12., top + 5., w - 24., 49.]));
        self.copy.setFrame(rect([x + w - 98., top + 2., 88., 24.]));
        self.path.setFrame(rect([x + 12., top + 28., w - 24., 20.]));
    }

    pub fn update(&self, job: &mut Option<ExportJob>, project: &OpenedProject, ws: &Workspace) {
        if self.requested.replace(false) && job.is_none() {
            match project.start_export(ws) {
                Ok(started) => {
                    self.shown.set(None);
                    self.button.setEnabled(false);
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
