//! Native controls and one AppKit-owned RGBA canvas bitmap.
use super::SequenceView;
use objc2::{AnyThread, MainThreadOnly, class, msg_send, rc::Retained, runtime::AnyObject, sel};
use objc2_app_kit::{
    NSBitmapImageRep, NSColor, NSControl, NSDeviceRGBColorSpace, NSImageScaling, NSImageView,
    NSRectFill, NSTextField, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, ns_string};
use std::ptr;
use trazempo_pose::graph::Canvas;
use trazempo_viewer::RenderResult;

pub(super) const GRAPHITE: u32 = 0x121417;
pub(super) const PANEL: u32 = 0x1b1e23;
pub(super) const EDGE: u32 = 0x30353b;
pub(super) const TEXT: u32 = 0xe5e9ee;
pub(super) const MUTED: u32 = 0xadb6c1;
pub(super) const MINT: u32 = 0xa0e0c6;
pub(super) const ERROR: u32 = 0xffb8a8;

pub(super) fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

pub(super) fn color(rgb: u32) -> Retained<NSColor> {
    let c = |shift: u32| f64::from((rgb >> shift) & 255) / 255.;
    NSColor::colorWithSRGBRed_green_blue_alpha(c(16), c(8), c(0), 1.)
}

pub(super) fn fill(rgb: u32, frame: NSRect) {
    color(rgb).setFill();
    NSRectFill(frame);
}

pub(super) fn label(parent: &NSView, text: &str, size: f64, rgb: u32) -> Retained<NSTextField> {
    let field = NSTextField::labelWithString(&NSString::from_str(text), parent.mtm());
    let weight: f64 = if size >= 15. { 0.23 } else { 0. };
    unsafe {
        let font: Retained<AnyObject> =
            msg_send![class!(NSFont), systemFontOfSize: size, weight: weight];
        let _: () = msg_send![&field, setFont: &*font];
    }
    field.setTextColor(Some(&color(rgb)));
    parent.addSubview(&field);
    field
}

pub(super) fn text(field: &NSTextField, value: &str) {
    let value = NSString::from_str(value);
    field.setStringValue(&value);
    field.setToolTip(Some(&value));
}

fn configure(root: &SequenceView, control: &NSControl, name: &str, tag: isize) {
    let name = NSString::from_str(name);
    control.setTag(tag);
    control.setToolTip(Some(&name));
    unsafe {
        control.setTarget(Some(root));
        control.setAction(Some(sel!(sequenceControl:)));
        let _: () = msg_send![control, setAccessibilityLabel: &*name];
    }
}

pub(super) fn button(
    root: &SequenceView,
    parent: &NSView,
    title: &str,
    name: &str,
    tag: isize,
) -> Retained<NSControl> {
    let control: Retained<NSControl> = unsafe {
        msg_send![class!(NSButton), buttonWithTitle: &*NSString::from_str(title), target: root, action: sel!(sequenceControl:)]
    };
    configure(root, &control, name, tag);
    parent.addSubview(&control);
    control
}

pub(super) fn field(root: &SequenceView, name: &str, tag: isize) -> Retained<NSTextField> {
    let field = NSTextField::textFieldWithString(ns_string!(""), root.mtm());
    configure(root, &field, name, tag);
    unsafe {
        let cell: Retained<AnyObject> = msg_send![&field, cell];
        let _: () = msg_send![&cell, setSendsActionOnEndEditing: false];
    }
    root.addSubview(&field);
    field
}

pub(super) fn field_value(field: &NSTextField) -> String {
    field
        .currentEditor()
        .map_or_else(|| field.stringValue(), |editor| editor.string())
        .to_string()
}

pub(super) fn popup(root: &SequenceView, items: &[&str], tag: isize) -> Retained<NSControl> {
    let control: Retained<NSControl> = unsafe {
        let allocated: objc2::rc::Allocated<NSControl> = msg_send![class!(NSPopUpButton), alloc];
        msg_send![allocated, initWithFrame: NSRect::ZERO, pullsDown: false]
    };
    configure(root, &control, "Incoming transition type", tag);
    for title in items {
        unsafe {
            let _: () = msg_send![&control, addItemWithTitle: &*NSString::from_str(title)];
        }
    }
    root.addSubview(&control);
    control
}

pub(super) fn slider(root: &SequenceView, tag: isize) -> Retained<NSControl> {
    let control: Retained<NSControl> = unsafe {
        msg_send![class!(NSSlider), sliderWithValue: 0.0f64, minValue: 0.0f64, maxValue: 1.0f64, target: root, action: sel!(sequenceControl:)]
    };
    configure(root, &control, "Seek global frame", tag);
    // Render on release, not at every intermediate drag position.
    control.setContinuous(false);
    root.addSubview(&control);
    control
}

pub(super) struct Preview {
    pub(super) view: Retained<NSImageView>,
    bitmap: Retained<NSBitmapImageRep>,
    layer: crate::desktop::surface::Layer,
    bytes: usize,
}

impl Preview {
    pub(super) fn new(canvas: Canvas, parent: &NSView) -> RenderResult<Self> {
        let w = canvas.width as isize;
        let h = canvas.height as isize;
        let row = w.checked_mul(4).ok_or("invalid preview width")?;
        let bytes = row
            .checked_mul(h)
            .filter(|&n| n > 0)
            .ok_or("invalid preview size")? as usize;
        // Null planes request AppKit-owned packed, premultiplied RGBA8.
        let bitmap = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(), ptr::null_mut(), w, h, 8, 4, true, false, NSDeviceRGBColorSpace, row, 32,
            )
        }.ok_or("cannot allocate the sequence preview bitmap")?;
        if bitmap.bytesPerRow() != row || bitmap.bitmapData().is_null() {
            return Err("invalid sequence preview bitmap storage".into());
        }
        let view = NSImageView::initWithFrame(NSImageView::alloc(parent.mtm()), NSRect::ZERO);
        view.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        // Layer::mount reads its first surface immediately, before the first seek.
        unsafe { ptr::write_bytes(bitmap.bitmapData(), 0, bytes) };
        let layer = crate::desktop::surface::Layer::mount(&view, &bitmap)?;
        unsafe {
            let _: () =
                msg_send![&view, setAccessibilityLabel: ns_string!("Sequence canvas preview")];
        }
        parent.addSubview(&view);
        Ok(Self {
            view,
            bitmap,
            layer,
            bytes,
        })
    }

    pub(super) fn fit(&self, width: f64, height: f64) {
        let w = self.bitmap.pixelsWide() as f64;
        let h = self.bitmap.pixelsHigh() as f64;
        let scale = (width / w).min(height / h);
        self.view.setFrame(rect(
            16. + (width - w * scale) / 2.,
            89. + (height - h * scale) / 2.,
            w * scale,
            h * scale,
        ));
    }

    pub(super) fn present(&self, rgba: &[u8]) -> RenderResult<()> {
        if rgba.len() != self.bytes {
            return Err("renderer returned a raster with the wrong size".into());
        }
        // AppKit owns the validated destination and all accesses are on the main thread.
        unsafe { ptr::copy_nonoverlapping(rgba.as_ptr(), self.bitmap.bitmapData(), self.bytes) };
        self.layer.present(&self.bitmap)?;
        self.view.setHidden(false);
        Ok(())
    }
}

pub(super) fn confirm_discard() -> bool {
    unsafe {
        let alert: Retained<AnyObject> = msg_send![class!(NSAlert), new];
        let _: () = msg_send![&alert, setMessageText: ns_string!("Close without saving a copy?")];
        let _: () = msg_send![&alert, setInformativeText: ns_string!("Changes since opening or last saving a copy will be lost. The original sequence and its shots will not be changed.")];
        let cancel: Retained<AnyObject> =
            msg_send![&alert, addButtonWithTitle: ns_string!("Keep Editing")];
        let _: () = msg_send![&cancel, setKeyEquivalent: ns_string!("\u{1b}")];
        let _: Retained<AnyObject> =
            msg_send![&alert, addButtonWithTitle: ns_string!("Discard Changes")];
        let response: isize = msg_send![&alert, runModal];
        response == 1001
    }
}
