//! AppKit controls used by the timeline's manual-key panel.
use super::*;

pub(super) struct Popup(pub Retained<NSControl>);

impl Popup {
    pub fn new(root: &EditorView, parent: &NSView, title: &str, tag: isize, frame: Rect) -> Self {
        let control: Retained<NSControl> = unsafe {
            let allocated: objc2::rc::Allocated<NSControl> =
                msg_send![class!(NSPopUpButton), alloc];
            msg_send![allocated, initWithFrame: rect(frame), pullsDown: false]
        };
        configure(root, &control, title, tag);
        parent.addSubview(&control);
        Self(control)
    }

    pub fn items(&self, titles: impl IntoIterator<Item = impl AsRef<str>>) {
        unsafe {
            let _: () = msg_send![&self.0, removeAllItems];
            for title in titles {
                let _: () =
                    msg_send![&self.0, addItemWithTitle: &*NSString::from_str(title.as_ref())];
            }
        }
    }

    pub fn index(&self) -> usize {
        let index: isize = unsafe { msg_send![&self.0, indexOfSelectedItem] };
        index.max(0) as usize
    }

    pub fn select(&self, index: usize) {
        unsafe {
            let _: () = msg_send![&self.0, selectItemAtIndex: index as isize];
        }
    }
}

pub(super) fn key_button(
    root: &EditorView,
    parent: &NSView,
    title: &str,
    name: &str,
    tag: isize,
    frame: Rect,
) -> Retained<NSControl> {
    let control = button(root, title, name, sel!(editManualKey:));
    control.setTag(tag);
    control.setFrame(rect(frame));
    parent.addSubview(&control);
    control
}

pub(super) fn field(
    root: &EditorView,
    parent: &NSView,
    title: &str,
    hint: &str,
    tag: isize,
    frame: Rect,
) -> Retained<NSTextField> {
    let field = NSTextField::textFieldWithString(ns_string!(""), root.mtm());
    field.setFrame(rect(frame));
    configure(root, &field, title, tag);
    unsafe {
        let _: () = msg_send![&field, setPlaceholderString: &*NSString::from_str(hint)];
        let cell: Retained<AnyObject> = msg_send![&field, cell];
        let _: () = msg_send![&cell, setSendsActionOnEndEditing: false];
    }
    parent.addSubview(&field);
    field
}

fn configure(root: &EditorView, control: &NSControl, title: &str, tag: isize) {
    let title = NSString::from_str(title);
    control.setTag(tag);
    control.setToolTip(Some(&title));
    unsafe {
        control.setTarget(Some(root));
        control.setAction(Some(sel!(editManualKey:)));
        let _: () = msg_send![control, setAccessibilityLabel: &*title];
    }
}
