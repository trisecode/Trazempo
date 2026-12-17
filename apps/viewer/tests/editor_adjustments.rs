#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::time::Duration;
use trazempo_pose::{Point, graph::Graph, timeline::Curve};
use workspace::{
    ViewTransform, Workspace, Zoom, ZoomAction,
    editing::{Handle, Handles, project_handles},
    properties::Property,
    timeline::Transport,
};

const SCENE: &[u8] = br#"{
    "version":3,"canvas":{"width":120,"height":120},"duration":4,"fps":24,
    "nodes":[
        {"id":"owl","parent":null,"order":0,"motion":{
            "x":[[0,60,"hold"]],"y":[[0,35,"hold"]],"rotation":[[0,90,"hold"]],
            "scale":[[0,2,"hold"]],"opacity":[[0,0.5,"hold"]]}},
        {"id":"wing","parent":"owl","order":0,"pivot":[4,3],"motion":{
            "x":[[0,10,"hold"]],"y":[[0,5,"hold"]],"rotation":[[0,0,"hold"],[0.5,40,"hold"]]},
            "shape":{"geometry":{"kind":"rect","origin":[3,2],"size":[10,8]},"fill":[255,0,0,255]}},
        {"id":"tip","parent":"wing","order":0,"motion":{"x":[[0,12,"hold"]]},
            "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[3,3]},"fill":[0,255,0,255]}}
    ]
}"#;
const EXISTING: &[u8] = br#"{ "version": 3, "nodes": [
    {"id":"wing","deltas":{"rotation":[[0.5,5,{"bezier":[0.25,0.1,0.75,0.9]}]]}},
    {"id":"absent","deltas":{"y":[[0,8,"hold"]]}}
]}"#;
const NOW: Duration = Duration::ZERO;

fn wing_at_48(graph: &Graph) -> Workspace<'_> {
    let mut ws = Workspace::new(graph).unwrap();
    let ruler = ws.ruler(840.);
    ws.scrub(840., ruler.x(0.5), NOW);
    assert_eq!(ws.preview.frame(), 48);
    ws.select_row(1);
    ws
}

fn near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

fn handles(ws: &Workspace, view: &ViewTransform) -> Option<Handles> {
    ws.handle_pivot()
        .unwrap()
        .and_then(|pivot| project_handles(view, pivot))
}

fn pivot(ws: &Workspace) -> Point {
    let samples = ws.current_graph().sample(2.).unwrap();
    samples[1]
        .world_transform
        .map_point(samples[1].node.pivot())
}

#[test]
fn inspector_edits_five_local_values_at_frame_48_without_losing_loaded_keys() {
    let source = Graph::parse(SCENE)
        .unwrap()
        .with_adjustments(Some(EXISTING))
        .unwrap();
    let mut ws = wing_at_48(&source);
    assert_eq!(ws.local_values(), Some([10., 5., 45., 1., 1.]));
    for (property, input) in [
        (Property::X, "12"),
        (Property::Y, "-7"),
        (Property::Rotation, " 425 "),
        (Property::Scale, "0"),
        (Property::Opacity, "0.25"),
    ] {
        assert!(ws.edit_value(property, input).unwrap());
    }
    assert_eq!(ws.local_values(), Some([12., -7., 425., 0., 0.25]));
    let lanes = ws.lanes().unwrap();
    for (lane, expected) in lanes.iter().zip([2., -12., 385., -1., -0.75]) {
        assert_eq!(lane.adjusted.len(), 1);
        assert_eq!((lane.adjusted[0].0, lane.adjusted[0].1), (0.5, expected));
    }
    assert_eq!(
        lanes[2].adjusted[0].2,
        Curve::Bezier([0.25, 0.1, 0.75, 0.9])
    );
    assert_eq!(lanes[2].generated[1].1, 40.);
    let pose = ws.current_graph().sample(2.).unwrap();
    assert_eq!(pose[1].world_opacity, 0.125);
    assert_eq!(pose[1].local_transform.xx, 0.);
    assert_eq!(ws.current_graph().warnings().count(), 1);
    assert_eq!(ws.history_availability(), (true, false));
    let edited = ws.current_graph().adjustment_bytes().unwrap().to_vec();
    for _ in 0..5 {
        assert!(ws.undo().unwrap());
    }
    assert!(!ws.undo().unwrap());
    assert_eq!(ws.current_graph().adjustment_bytes(), Some(EXISTING));
    assert_eq!(ws.local_values(), Some([10., 5., 45., 1., 1.]));
    assert_eq!(ws.history_availability(), (false, true));
    for _ in 0..5 {
        assert!(ws.redo().unwrap());
    }
    assert!(!ws.redo().unwrap());
    assert_eq!(
        ws.current_graph().adjustment_bytes(),
        Some(edited.as_slice())
    );
    assert_eq!(source.adjustment_bytes(), Some(EXISTING));
    assert_eq!(ws.preview.frame(), 48);
    assert_eq!(ws.selected_id(), Some("wing"));
}

#[test]
fn invalid_text_limits_and_deltas_keep_pose_and_redo() {
    let source = Graph::parse(SCENE).unwrap();
    let mut ws = wing_at_48(&source);
    assert!(ws.edit_value(Property::Rotation, "70").unwrap());
    assert!(ws.undo().unwrap());
    for (property, value, expected) in [
        (Property::X, "", "X must be a finite number."),
        (Property::Y, "NaN", "Y must be a finite number."),
        (
            Property::Rotation,
            "inf",
            "Rotation must be a finite number.",
        ),
        (
            Property::Rotation,
            "3601",
            "Rotation must be between -3600 and 3600.",
        ),
        (Property::Scale, "-1", "Scale must be between 0 and 10000."),
        (Property::Opacity, "1.1", "Opacity must be between 0 and 1."),
    ] {
        assert_eq!(
            ws.edit_value(property, value).unwrap_err().to_string(),
            expected
        );
        assert!(ws.current_graph().adjustment_bytes().is_none());
        assert_eq!(ws.local_values(), Some([10., 5., 40., 1., 1.]));
        assert_eq!(ws.history_availability(), (false, true));
    }
    let result = ws.edit_value(Property::X, "-10000"); // desired is in range, but delta is not
    assert!(result.unwrap_err().to_string().contains("supported limits"));
    assert!(ws.current_graph().adjustment_bytes().is_none());
    assert_eq!(ws.history_availability(), (false, true));
    assert!(ws.redo().unwrap());
    assert_eq!(ws.local_values().unwrap()[2], 70.);
    assert!(ws.undo().unwrap());
    assert!(ws.edit_value(Property::Opacity, "0").unwrap());
    assert_eq!(ws.history_availability(), (true, false));
}

#[test]
fn handles_use_pivot_and_inverse_parent_at_fit_and_zoom() {
    let source = Graph::parse(SCENE).unwrap();
    for zoomed in [false, true] {
        let mut zoom = Zoom::default();
        if zoomed {
            zoom.apply(ZoomAction::In);
            zoom.apply(ZoomAction::In);
        }
        let mut ws = wing_at_48(&source);
        let view = zoom.transform(ws.canvas(), (300., 280.));
        let controls = handles(&ws, &view).unwrap();
        let (x, y) = controls.center(Handle::Move);
        let [left, top, _, _] = view.image;
        near(x, left + 44. * view.scale);
        near(y, top + 63. * view.scale);
        let mut before = vec![0; 120 * 120 * 4];
        ws.render_layers(&mut before).unwrap();
        assert!(ws.begin_drag(view, (x, y)).unwrap());
        assert!(
            ws.drag_to((x - 4. * view.scale, y + 6. * view.scale))
                .unwrap()
        );
        assert!(
            ws.drag_to((x - 8. * view.scale, y + 10. * view.scale))
                .unwrap()
        );
        assert_eq!(ws.history_availability(), (false, false));
        assert!(ws.finish_drag());
        near(ws.local_values().unwrap()[0], 15.);
        near(ws.local_values().unwrap()[1], 9.);
        assert_eq!(ws.lanes().unwrap()[0].adjusted.len(), 1);
        assert_eq!(ws.lanes().unwrap()[1].adjusted.len(), 1);
        let mut after = vec![0; before.len()];
        ws.render_layers(&mut after).unwrap();
        assert_ne!(before, after);
        assert!(ws.undo().unwrap());
        ws.render_layers(&mut after).unwrap();
        assert_eq!(before, after);
        assert!(!ws.undo().unwrap());
        assert!(ws.redo().unwrap());

        let fixed = pivot(&ws);
        let controls = handles(&ws, &view).unwrap();
        let (cx, cy) = controls.center(Handle::Move);
        let (rx, ry) = controls.center(Handle::Rotate);
        assert!(ws.begin_drag(view, (rx, ry)).unwrap());
        assert!(ws.drag_to((cx - (ry - cy), cy + (rx - cx))).unwrap());
        assert!(ws.finish_drag());
        near(ws.local_values().unwrap()[2], 130.);
        near(pivot(&ws).0, fixed.0);
        near(pivot(&ws).1, fixed.1);

        let (sx, sy) = handles(&ws, &view).unwrap().center(Handle::Scale);
        assert!(ws.begin_drag(view, (sx, sy)).unwrap());
        assert!(ws.drag_to((2. * sx - cx, 2. * sy - cy)).unwrap());
        assert!(ws.finish_drag());
        near(ws.local_values().unwrap()[3], 2.);
        near(pivot(&ws).0, fixed.0);
        near(pivot(&ws).1, fixed.1);
    }
}

#[test]
fn cancellation_and_editor_guards_preserve_history_selection_and_clipping() {
    let source = Graph::parse(SCENE).unwrap();
    let mut ws = wing_at_48(&source);
    let view = Zoom::default().transform(ws.canvas(), (300., 280.));
    assert!(ws.edit_value(Property::Rotation, "80").unwrap());
    assert!(ws.undo().unwrap());
    let (x, y) = handles(&ws, &view).unwrap().center(Handle::Move);
    assert!(ws.begin_drag(view, (x, y)).unwrap());
    assert!(!ws.finish_drag());
    assert_eq!(ws.history_availability(), (false, true));
    assert!(ws.begin_drag(view, (x, y)).unwrap());
    assert!(ws.drag_to((x, y + 20.)).unwrap());
    assert!(ws.cancel_drag());
    assert!(!ws.finish_drag());
    assert!(ws.current_graph().adjustment_bytes().is_none());
    assert_eq!(ws.history_availability(), (false, true));
    assert!(ws.begin_drag(view, (x, y)).unwrap());
    assert!(ws.drag_to((x, y + 20.)).unwrap());
    assert!(ws.drag_to((x, y + 1e9)).is_err());
    assert!(!ws.finish_drag());
    assert!(ws.current_graph().adjustment_bytes().is_none());
    assert_eq!(ws.history_availability(), (false, true));
    assert!(ws.begin_drag(view, (x, y)).unwrap());
    ws.transport(Transport::Next, NOW);
    assert!(!ws.finish_drag());
    assert_eq!(ws.preview.frame(), 49);
    ws.transport(Transport::Toggle, NOW);
    assert!(handles(&ws, &view).is_none());
    assert!(ws.edit_value(Property::X, "25").is_err());
    assert!(ws.redo().is_err());
    ws.transport(Transport::Toggle, NOW);
    ws.toggle_lock(0);
    assert_eq!(ws.selected_id(), None);
    assert!(handles(&ws, &view).is_none());
    assert!(ws.edit_value(Property::X, "25").is_err());
    ws.toggle_lock(0);
    ws.select_row(1);
    assert!(ws.edit_value(Property::X, "1000").unwrap());
    assert!(handles(&ws, &view).is_none());
    assert!(!ws.begin_drag(view, (-1., y)).unwrap());
    assert_eq!(ws.selected_id(), Some("wing"));
}

#[test]
fn graph_sample_rejection_does_not_change_the_raster_or_history() {
    let mut nodes = vec![];
    for i in 0..=9 {
        let parent = if i == 0 {
            "null".into()
        } else {
            format!("\"n{}\"", i - 1)
        };
        let scale = if i < 9 { 10000 } else { 1 };
        nodes.push(format!(r#"{{"id":"n{i}","parent":{parent},"order":0,"motion":{{"scale":[[0,{scale},"hold"]]}}}}"#));
    }
    let scene = format!(
        r#"{{"version":3,"canvas":{{"width":4,"height":4}},"duration":4,"fps":24,"nodes":[{}]}}"#,
        nodes.join(",")
    );
    let source = Graph::parse(scene.as_bytes()).unwrap();
    let mut ws = Workspace::new(&source).unwrap();
    ws.select_row(9);
    let mut pixels = [255; 4 * 4 * 4];
    ws.copy_frame(&mut pixels).unwrap();
    let before = pixels;
    assert_eq!(
        ws.edit_value(Property::Scale, "1000")
            .unwrap_err()
            .to_string(),
        "node 'n9' world transform exceeds finite f32 range"
    );
    assert_eq!(ws.local_values(), Some([0., 0., 0., 1., 1.]));
    assert_eq!(ws.history_availability(), (false, false));
    assert!(ws.lanes().unwrap()[3].adjusted.is_empty());
    ws.copy_frame(&mut pixels).unwrap();
    assert_eq!(pixels, before);
}

#[test]
fn rotation_crosses_angle_wrap_and_scale_can_reopen_a_collapsed_layer() {
    let source = Graph::parse(SCENE).unwrap();
    let mut ws = wing_at_48(&source);
    let view = Zoom::default().transform(ws.canvas(), (300., 280.));
    let controls = handles(&ws, &view).unwrap();
    let (x, y) = controls.center(Handle::Move);
    let (rx, ry) = controls.center(Handle::Rotate);
    let r = y - ry;
    assert!(ws.begin_drag(view, (rx, ry)).unwrap());
    for _ in 0..2 {
        for point in [(x + r, y), (x, y + r), (x - r, y), (x, y - r)] {
            assert!(ws.drag_to(point).unwrap());
        }
    }
    assert!(ws.finish_drag());
    near(ws.local_values().unwrap()[2], 760.);
    assert!(ws.edit_value(Property::Scale, "0").unwrap());
    let (sx, sy) = handles(&ws, &view).unwrap().center(Handle::Scale);
    assert!(ws.begin_drag(view, (sx, sy)).unwrap());
    assert!(ws.drag_to((2. * sx - x, sy)).unwrap());
    assert!(ws.finish_drag());
    near(ws.local_values().unwrap()[3], 1.);

    ws.select_parent();
    assert!(ws.edit_value(Property::Scale, "0").unwrap());
    ws.select_row(1);
    let target = handles(&ws, &view).unwrap().center(Handle::Move);
    assert_eq!(
        ws.begin_drag(view, target).unwrap_err().to_string(),
        "Cannot drag: parent scale is zero."
    );
    assert!(!ws.finish_drag());
}
