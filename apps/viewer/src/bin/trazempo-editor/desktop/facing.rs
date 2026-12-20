//! AppKit dialogs for the selected profile character. The workspace owns edits.
use super::*;
use editing_ui::display_number;
use trazempo_pose::graph::{Direction, Support, Turn};

#[path = "facing/form.rs"]
mod form;
use form::Edit;

const APPLY: isize = 1000; // NSAlertFirstButtonReturn
const REMOVE: isize = 1002; // NSAlertThirdButtonReturn (after Cancel)

pub(super) fn target<'a>(ws: &Workspace<'a>) -> Result<&'a str, &'static str> {
    form::editable_actor(ws.is_original(), ws.preview.playing(), ws.dragging(), || {
        ws.character_selection().map(|selection| selection.root_id)
    })
}

pub(super) fn edit(root: &EditorView, ws: &mut Workspace) -> Result<bool, String> {
    let id = target(ws)?;
    let current = ws.character_facing(id);
    let turns = current
        .as_ref()
        .map_or(&[][..], |facing| facing.turns.as_slice());
    let mtm = root.mtm();
    let title = format!("Facing — {id}");
    let view = accessory(mtm, 30.);
    let items = ["Initial direction".into(), "Add a turn…".into()]
        .into_iter()
        .chain(turns.iter().enumerate().map(|(i, turn)| {
            format!(
                "Turn {}: {} s · {} s · {} foot",
                i + 1,
                display_number(turn.start),
                display_number(turn.duration),
                support_title(turn.support),
            )
        }));
    let choices = popup(mtm, items, 0);
    row(&view, "Edit", 0., &choices);
    let picker = dialog(
        &title,
        "Choose the initial direction or a half turn to edit.",
        &view,
        &["Continue", "Cancel"],
    );
    if response(&picker) != APPLY {
        return Ok(false);
    }

    let mut submit = |edit: Edit<'_>| {
        // Modal dialogs do not retarget the edit to another character.
        if target(ws)? != id {
            return Err("The selected character changed.".into());
        }
        form::apply(current.as_ref(), edit, |facing| ws.set_character_facing(id, facing))
    };
    match choice(&choices) {
        0 => {
            let view = accessory(mtm, 30.);
            let initial = current
                .as_ref()
                .map_or(Direction::Right, |facing| facing.initial);
            let direction = popup(
                mtm,
                ["Left", "Right"],
                isize::from(initial == Direction::Right),
            );
            row(&view, "Initial direction", 0., &direction);
            let alert = dialog(
                &title,
                "Set the initial body profile. Existing turns are kept.",
                &view,
                &["Apply", "Cancel"],
            );
            retry(&alert, |action| {
                (action == APPLY).then(|| {
                    let selected = if choice(&direction) == 0 {
                        Direction::Left
                    } else {
                        Direction::Right
                    };
                    submit(Edit::Initial(selected))
                })
            })
        }
        1 => turn_dialog(mtm, &title, None, &mut submit),
        item if item >= 2 => {
            let index = (item - 2) as usize;
            let turn = turns.get(index).ok_or("That turn is no longer available.")?;
            turn_dialog(mtm, &title, Some((index, turn)), &mut submit)
        }
        _ => Ok(false),
    }
}

fn turn_dialog(
    mtm: MainThreadMarker,
    title: &str,
    existing: Option<(usize, &Turn)>,
    mut submit: impl FnMut(Edit<'_>) -> Result<bool, String>,
) -> Result<bool, String> {
    let view = accessory(mtm, 94.);
    let seconds_field = |value: Option<f64>| {
        let text = value.map_or_else(String::new, display_number);
        NSTextField::textFieldWithString(&NSString::from_str(&text), mtm)
    };
    let start = seconds_field(existing.map(|(_, turn)| turn.start));
    let duration = seconds_field(existing.map(|(_, turn)| turn.duration));
    let far = existing.is_some_and(|(_, turn)| turn.support == Support::Far);
    let support = popup(mtm, ["Near", "Far"], isize::from(far));
    row(&view, "Start (seconds)", 64., &start);
    row(&view, "Duration (seconds)", 32., &duration);
    row(&view, "Supporting foot", 0., &support);
    let (help, buttons): (_, &[_]) = if let Some((index, _)) = existing {
        (format!("Edit turn {}.", index + 1), &["Apply", "Cancel", "Remove Turn"])
    } else {
        ("Add a half turn.".into(), &["Apply", "Cancel"])
    };
    let alert = dialog(title, &help, &view, buttons);
    retry(&alert, |action| match action {
        APPLY => Some(submit(Edit::SaveTurn {
            index: existing.map(|(index, _)| index),
            start: &start.stringValue().to_string(),
            duration: &duration.stringValue().to_string(),
            support: if choice(&support) == 0 { Support::Near } else { Support::Far },
        })),
        REMOVE => existing.map(|(index, _)| submit(Edit::RemoveTurn(index))),
        _ => None,
    })
}

fn accessory(mtm: MainThreadMarker, height: f64) -> Retained<NSView> {
    NSView::initWithFrame(NSView::alloc(mtm), rect([0., 0., 378., height]))
}

fn row(view: &NSView, name: &str, y: f64, control: &NSControl) {
    let name = NSString::from_str(name);
    let label = NSTextField::labelWithString(&name, view.mtm());
    label.setFrame(rect([0., y + 6., 132., 19.]));
    control.setFrame(rect([136., y + 3., 242., 24.]));
    unsafe {
        let _: () = msg_send![control, setAccessibilityLabel: &*name];
    }
    view.addSubview(&label);
    view.addSubview(control);
}

fn popup(
    _mtm: MainThreadMarker,
    items: impl IntoIterator<Item = impl AsRef<str>>,
    selected: isize,
) -> Retained<NSControl> {
    // NSPopUpButton and NSAlert are used at runtime, like the other editor dialogs.
    unsafe {
        let allocated: objc2::rc::Allocated<NSControl> = msg_send![class!(NSPopUpButton), alloc];
        let popup: Retained<NSControl> =
            msg_send![allocated, initWithFrame: rect([0.; 4]), pullsDown: false];
        for item in items {
            let _: () = msg_send![&popup, addItemWithTitle: &*NSString::from_str(item.as_ref())];
        }
        let _: () = msg_send![&popup, selectItemAtIndex: selected];
        popup
    }
}

fn choice(popup: &NSControl) -> isize {
    unsafe { msg_send![popup, indexOfSelectedItem] }
}

fn support_title(support: Support) -> &'static str {
    match support {
        Support::Near => "Near",
        Support::Far => "Far",
    }
}

fn dialog(title: &str, hint: &str, view: &NSView, buttons: &[&str]) -> Retained<AnyObject> {
    unsafe {
        let alert: Retained<AnyObject> = msg_send![class!(NSAlert), new];
        let _: () = msg_send![&alert, setMessageText: &*NSString::from_str(title)];
        let _: () = msg_send![&alert, setInformativeText: &*NSString::from_str(hint)];
        let _: () = msg_send![&alert, setAccessoryView: view];
        for &name in buttons {
            let button: Retained<AnyObject> =
                msg_send![&alert, addButtonWithTitle: &*NSString::from_str(name)];
            if name == "Cancel" {
                let _: () = msg_send![&button, setKeyEquivalent: ns_string!("\u{1b}")];
            }
        }
        alert
    }
}

fn response(alert: &AnyObject) -> isize {
    unsafe { msg_send![alert, runModal] }
}

fn retry(
    alert: &AnyObject,
    mut submit: impl FnMut(isize) -> Option<Result<bool, String>>,
) -> Result<bool, String> {
    loop {
        let action = response(alert);
        // Commit the native text editor before reading its control's value.
        let window: Retained<NSWindow> = unsafe { msg_send![alert, window] };
        let _ = window.makeFirstResponder(None);
        match submit(action) {
            None => return Ok(false),
            Some(Ok(changed)) => return Ok(changed),
            Some(Err(message)) => unsafe {
                let _: () = msg_send![alert, setInformativeText: &*NSString::from_str(&message)];
                let _: () = msg_send![alert, layout];
            },
        }
    }
}
