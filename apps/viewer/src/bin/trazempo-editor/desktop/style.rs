//! Native appearance picker; only Apply creates a workspace history entry.
use super::*;
use trazempo_pose::graph::{ArtStyle, StylePreset};

const APPLY: isize = 1000; // NSAlertFirstButtonReturn

const fn preset(preset: StylePreset, texture: bool) -> Option<ArtStyle> {
    Some(ArtStyle { preset, texture })
}

const CHOICES: [(&str, Option<ArtStyle>); 7] = [
    ("Inherit", None),
    ("Modern Cartoon", preset(StylePreset::Cartoon, false)),
    ("Modern Cartoon + Texture", preset(StylePreset::Cartoon, true)),
    ("Flat-Shaded Anime", preset(StylePreset::Anime, false)),
    ("Flat-Shaded Anime + Texture", preset(StylePreset::Anime, true)),
    ("Minimalist Vector", preset(StylePreset::Minimal, false)),
    ("Minimalist Vector + Texture", preset(StylePreset::Minimal, true)),
];

pub(super) fn button_frame([x, y, w, h]: Rect) -> Rect {
    [x + w + 8., y, w, h]
}

pub(super) fn edit(root: &EditorView, ws: &mut Workspace) -> Result<bool, String> {
    let id = ws.style_target()?;
    let current = ws.character_style(id);
    let selected = CHOICES.iter().position(|&(_, style)| style == current).unwrap_or(0);
    let accessory = NSView::initWithFrame(NSView::alloc(root.mtm()), rect([0., 0., 330., 30.]));
    let caption = NSTextField::labelWithString(ns_string!("Style"), root.mtm());
    caption.setFrame(rect([0., 5., 60., 20.]));
    accessory.addSubview(&caption);
    // Use AppKit's native alert and popup without changing crate feature flags.
    let (alert, popup) = unsafe {
        let allocated: objc2::rc::Allocated<NSControl> = msg_send![class!(NSPopUpButton), alloc];
        let popup: Retained<NSControl> = msg_send![allocated,
            initWithFrame: rect([64., 3., 266., 24.]), pullsDown: false];
        let _: () = msg_send![&popup, setAccessibilityLabel: ns_string!("Character style")];
        for (name, _) in CHOICES {
            let _: () = msg_send![&popup, addItemWithTitle: &*NSString::from_str(name)];
        }
        let _: () = msg_send![&popup, selectItemAtIndex: selected as isize];
        accessory.addSubview(&popup);

        let alert: Retained<AnyObject> = msg_send![class!(NSAlert), new];
        let title = NSString::from_str(&format!("Style — {id}"));
        let help = ns_string!("Apply to preview the style on this character. Inherit removes its explicit style.");
        let _: () = msg_send![&alert, setMessageText: &*title];
        let _: () = msg_send![&alert, setInformativeText: help];
        let _: () = msg_send![&alert, setAccessoryView: &*accessory];
        let _: Retained<AnyObject> = msg_send![&alert, addButtonWithTitle: ns_string!("Apply and Preview")];
        let cancel: Retained<AnyObject> = msg_send![&alert, addButtonWithTitle: ns_string!("Cancel")];
        let _: () = msg_send![&cancel, setKeyEquivalent: ns_string!("\u{1b}")];
        (alert, popup)
    };
    let action: isize = unsafe { msg_send![&alert, runModal] };
    if action != APPLY {
        return Ok(false);
    }
    let index: isize = unsafe { msg_send![&popup, indexOfSelectedItem] };
    let &(_, style) = CHOICES.get(index as usize).ok_or("Choose a character style.")?;
    if ws.style_target()? != id {
        return Err("The selected character changed.".into());
    }
    ws.set_character_style(id, style)
}
