//! Native read-only text and clipboard actions shared by the editor panels.
use super::*;
use objc2_app_kit::NSMenuItem;

pub(super) fn readout(
    parent: &NSView,
    name: &str,
    text: &str,
    frame: Rect,
    size: f64,
    rgb: u32,
) -> Retained<NSTextField> {
    let field = label(parent, text, frame, size, rgb);
    field.setSelectable(true);
    unsafe {
        let _: () = msg_send![&field, setAccessibilityLabel: &*NSString::from_str(name)];
        let cell: Retained<AnyObject> = msg_send![&field, cell];
        let _: () = msg_send![&cell, setUsesSingleLineMode: true];
        let _: () = msg_send![&cell, setScrollable: true];
    }
    field
}

pub(super) fn set_readout(field: &NSTextField, value: &str) {
    let value = NSString::from_str(value);
    if field.stringValue() != value {
        field.setStringValue(&value);
        field.setToolTip(Some(&value));
    }
}

pub(super) fn set_button_title(button: &NSControl, title: &str) {
    // Buttons are represented as NSControl by the shared button factory.
    unsafe {
        let old: Retained<NSString> = msg_send![button, title];
        if old.to_string() != title {
            let title = NSString::from_str(title);
            let _: () = msg_send![button, setTitle: &*title];
            let _: () = msg_send![button, setAccessibilityLabel: &*title];
            button.setToolTip(Some(&title));
        }
    }
}

pub(super) fn layer_copy_menu(root: &EditorView, layer: &NSView, id: &str) {
    let menu = NSMenu::initWithTitle(NSMenu::alloc(root.mtm()), ns_string!("Layer"));
    unsafe {
        let item = menu.addItemWithTitle_action_keyEquivalent(
            ns_string!("Copy Layer Name"),
            Some(sel!(copyLayerName:)),
            ns_string!(""),
        );
        let _: () = msg_send![&item, setTarget: root];
        let _: () = msg_send![&item, setRepresentedObject: &*NSString::from_str(id)];
        let _: () = msg_send![layer, setMenu: &*menu];
    }
}

pub(super) fn copy_layer_name(item: &NSMenuItem) {
    let name: Retained<NSString> = unsafe { msg_send![item, representedObject] };
    copy_text(&name);
}

pub(super) fn copy_text(text: &NSString) {
    unsafe {
        let pasteboard: Retained<AnyObject> = msg_send![class!(NSPasteboard), generalPasteboard];
        let _: isize = msg_send![&pasteboard, clearContents];
        let _: bool =
            msg_send![&pasteboard, setString: text, forType: ns_string!("public.utf8-plain-text")];
    }
}
