use crate::desktop::{
    ExportUi, LAYERS_HEADER_HEIGHT, Layout, Rect, layers_header_frames, layers_list_frame, style,
};

fn inside([x, y, w, h]: Rect, [left, top, width, height]: Rect) -> bool {
    w > 0. && h > 0. && x >= left && y >= top && x + w <= left + width && y + h <= top + height
}

fn overlap([x, y, w, h]: Rect, [a, b, c, d]: Rect) -> bool {
    x < a + c && a < x + w && y < b + d && b < y + h
}

#[test]
fn style_and_facing_stay_clear_of_toolbar_and_layer_tree() {
    for (width, height) in [Layout::MIN_SIZE, (1200., 760.)] {
        let layout = Layout::new(width, height);
        let [x, y, w, _] = layout.layers;
        let header = [x, y, w, LAYERS_HEADER_HEIGHT];
        let [heading, shortcuts, facing] = layers_header_frames(layout.layers);
        let style = style::button_frame(facing);
        let list = layers_list_frame(layout.layers);
        assert!(inside(list, layout.layers));
        let controls = [heading, shortcuts, facing, style];
        for (i, frame) in controls.into_iter().enumerate() {
            assert!(inside(frame, header), "clipped at {width}×{height}: {frame:?}");
            for other in controls[..i].iter().copied().chain([ExportUi::BUTTON_FRAME, list]) {
                assert!(!overlap(frame, other), "collision at {width}×{height}: {frame:?} / {other:?}");
            }
        }
    }
}
