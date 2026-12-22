use super::*;

// Alternate curved grip for Vela's cartoon fist in node-local pixels.
// The wrist join and paint remain the original drawing's.
const ROUNDED_GRIP: &str = concat!(
    r#"[{"op":"move_to","to":[-7,-9]},{"op":"line_to","to":[7,-10]},"#,
    r#"{"op":"quad_to","control":[17,-20],"to":[28,-14]},"#,
    r#"{"op":"cubic_to","control1":[41,-13],"control2":[46,-6],"to":[42,1]},"#,
    r#"{"op":"cubic_to","control1":[39,14],"control2":[21,14],"to":[13,10]},"#,
    r#"{"op":"quad_to","control":[2,7],"to":[-7,9]},{"op":"close"}]"#,
);

pub(super) fn edit(root: &EditorView, ws: &mut Workspace) -> RenderResult<bool> {
    let id = ws.hand_drawing_target().ok_or("Select a wrist path first.")?;
    let frame = ws.preview.frame();
    let frames = ws.committed_graph().wrist_path_interval(id).unwrap_or(frame..frame + 1);
    let mtm = root.mtm();
    let view = NSView::initWithFrame(NSView::alloc(mtm), rect([0., 0., 428., 92.]));
    let field = |name, value: &str, y| {
        let name = NSString::from_str(name);
        let field = NSTextField::textFieldWithString(&NSString::from_str(value), mtm);
        let caption = NSTextField::labelWithString(&name, mtm);
        caption.setFrame(rect([0., y + 2., 140., 20.]));
        field.setFrame(rect([144., y, 284., 24.]));
        unsafe { let _: () = msg_send![&field, setAccessibilityLabel: &*name]; }
        view.addSubview(&caption);
        view.addSubview(&field);
        field
    };
    let start = field("First local frame", &frames.start.to_string(), 64.);
    let end = field("End (not included)", &frames.end.to_string(), 34.);
    let preset = matches!(id, "vela--near_hand-fist" | "vela--far_hand-fist");
    let commands = field("Path commands", if preset { ROUNDED_GRIP } else { "" }, 4.);
    let hint = if preset {
        "Use the supplied Rounded Grip or paste a node-local JSON path command array."
    } else {
        "Paste a node-local JSON path command array."
    };
    unsafe {
        start.setNextKeyView(Some(&end));
        end.setNextKeyView(Some(&commands));
        let alert: Retained<AnyObject> = msg_send![class!(NSAlert), new];
        let title = NSString::from_str(&format!("Swap Hand Drawing — {id}"));
        let _: () = msg_send![&alert, setMessageText: &*title];
        let _: () = msg_send![&alert, setInformativeText: &*NSString::from_str(hint)];
        let _: () = msg_send![&alert, setAccessoryView: &*view];
        let _: Retained<AnyObject> = msg_send![&alert, addButtonWithTitle: ns_string!("Apply")];
        let cancel: Retained<AnyObject> = msg_send![&alert, addButtonWithTitle: ns_string!("Cancel")];
        let _: () = msg_send![&cancel, setKeyEquivalent: ns_string!("\u{1b}")];
        loop {
            let response: isize = msg_send![&alert, runModal];
            if response != 1000 { // NSAlertFirstButtonReturn
                return Ok(false);
            }
            let window: Retained<NSWindow> = msg_send![&alert, window];
            let _ = window.makeFirstResponder(None);
            if ws.hand_drawing_target() != Some(id) {
                return Err("The selected wrist path changed.".into());
            }
            match ws.swap_hand_drawing(
                &start.stringValue().to_string(),
                &end.stringValue().to_string(),
                &commands.stringValue().to_string(),
            ) {
                Ok(changed) => return Ok(changed),
                Err(error) => {
                    let _: () = msg_send![&alert, setInformativeText: &*NSString::from_str(&error.to_string())];
                    let _: () = msg_send![&alert, layout];
                }
            }
        }
    }
}
