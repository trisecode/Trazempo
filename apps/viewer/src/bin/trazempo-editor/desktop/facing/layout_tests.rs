//! Offscreen geometry: use the same frames as the native control layout.
use super::{ExportUi, LAYERS_HEADER_HEIGHT, Layout, Rect, layers_header_frames};

fn inside([x, y, w, h]: Rect, [left, top, width, height]: Rect) -> bool {
    w > 0. && h > 0. && x >= left && y >= top && x + w <= left + width && y + h <= top + height
}

fn overlap([x, y, w, h]: Rect, [a, b, c, d]: Rect) -> bool {
    x < a + c && a < x + w && y < b + d && b < y + h
}

fn check((width, height): (f64, f64)) {
    let layout = Layout::new(width, height);
    let [heading, shortcuts, facing] = layers_header_frames(layout.layers);
    let export = ExportUi::BUTTON_FRAME;
    let window = [0., 0., width, height];
    assert!(inside(facing, window), "Facing is clipped: {facing:?}");
    assert!(inside(export, window), "Export is clipped: {export:?}");
    assert!(
        !overlap(facing, export),
        "Facing {facing:?} and Export {export:?} overlap at {width}×{height}"
    );
    let [x, y, w, _] = layout.layers;
    let header = [x, y, w, LAYERS_HEADER_HEIGHT];
    assert!(inside(header, layout.layers));
    for (name, frame) in [("Heading", heading), ("Shortcuts", shortcuts), ("Facing", facing)] {
        assert!(inside(frame, header), "{name} is outside the Layers header");
    }
    assert!(!overlap(facing, heading) && !overlap(facing, shortcuts));
    assert!(!overlap(heading, shortcuts));
}

#[test]
fn facing_and_export_coexist_at_minimum_size() {
    check(Layout::MIN_SIZE);
}

#[test]
fn facing_and_export_coexist_at_standard_size() {
    check((1200., 760.));
}
