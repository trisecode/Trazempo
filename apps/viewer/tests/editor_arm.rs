#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{fs, path::PathBuf};
use trazempo_pose::Point;
use trazempo_viewer::graph_stage::GraphStage;
use workspace::{
    editing::{manual_keys::KeyEdit, project_selection_handles, Handle},
    project::OpenedProject,
    properties::Property,
    ViewTransform, Workspace, Zoom,
};

const SCENE: &[u8] = br#"{
    "version":3,"canvas":{"width":120,"height":80},"duration":2,"fps":1,
    "nodes":[
        {"id":"rig","parent":null,"order":0,"motion":{
            "x":[[0,100,"hold"]],"y":[[0,35,"hold"]],
            "rotation":[[0,90,"hold"]],"scale":[[0,2,"hold"]]}},
        {"id":"outer","parent":"rig","order":0,
            "arm":{"shoulder":[0,0],"lengths":[8,10],"bend":"clockwise"},
            "motion":{"y":[[0,18,"hold"]]}},
        {"id":"arm","parent":"outer","order":0,"socket":"forearm",
            "arm":{"shoulder":[0,0],"lengths":[8,10],"bend":"counterclockwise"},
            "motion":{"x":[[0,16,"hold"],[0.5,12,"hold"]],"y":[[0,0,"hold"],[0.5,6,"hold"]]}},
        {"id":"hand","parent":"arm","order":0,"socket":"wrist"},
        {"id":"cup","parent":"hand","order":0,
            "shape":{"geometry":{"kind":"rect","origin":[-2,-2],"size":[4,4]},"fill":[255,0,0,255]}}
    ]
}"#;

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn screen(view: &ViewTransform, Point(x, y): Point) -> (f64, f64) {
    (
        view.image[0] + x * view.scale,
        view.image[1] + y * view.scale,
    )
}

fn canvas_wrist(x: f64, y: f64) -> Point {
    let fraction = (18. / x.hypot(y)).min(1.);
    Point(84. - 2. * x * fraction, 35. - 2. * y * fraction)
}

fn near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-8, "{actual} != {expected}");
}

fn assert_cup(ws: &mut Workspace, view: &ViewTransform, wrist: Point, missed: Point) -> Vec<u8> {
    let mut pixels = vec![0; 120 * 80 * 4];
    ws.copy_frame(&mut pixels).unwrap();
    let mut stage = GraphStage::new(ws.current_graph()).unwrap();
    let frame = ws.preview.frame();
    assert!(
        pixels == stage.render(f64::from(frame)).unwrap(),
        "raster parity at frame {frame}"
    );
    let pixel = |Point(x, y): Point| {
        let i = 4 * (y.floor() as usize * 120 + x.floor() as usize);
        &pixels[i..i + 4]
    };
    assert_eq!(pixel(wrist), &[255, 0, 0, 255]);
    assert_eq!(pixel(missed), &[0; 4]);
    ws.pick(view, screen(view, missed)).unwrap();
    assert_eq!(ws.selected_id(), None);
    ws.pick(view, screen(view, wrist)).unwrap();
    assert_eq!(ws.selected_id(), Some("cup"));
    let bounds = ws.selection_bounds().unwrap().unwrap();
    // Selection bounds count pixels touched by the 8×8 rendered square.
    let extent = |center: f64| {
        let center = f64::from(center as f32);
        let start = (center - 4.).floor();
        (start, (center + 4.).ceil() - start)
    };
    let (x, w) = extent(wrist.0);
    let (y, h) = extent(wrist.1);
    assert_eq!(bounds, [x, y, w, h]);
    pixels
}

#[test]
fn socket_arm_target_tracks_the_cursor_and_round_trips_an_edited_pose() {
    let dir = std::env::temp_dir().join(format!("trazempo-editor-arm-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let scratch = Scratch(dir);
    let source = scratch.0.join("source");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("graph.json"), SCENE).unwrap();
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    let view = Zoom::default().transform(ws.canvas(), (400., 280.));
    let first = canvas_wrist(16., 0.);
    let second = canvas_wrist(12., 6.);
    let initial = assert_cup(&mut ws, &view, first, second);
    assert!(!ws.selected_is_arm_target());
    // Normal picking and ordinary shape edits are not redirected to the arm.
    assert!(ws.edit_value(Property::Rotation, "15").unwrap());
    assert_eq!(ws.local_values().unwrap()[2], 15.);
    assert!(ws.undo().unwrap());
    ws.seek_frame(1);
    let generated = assert_cup(&mut ws, &view, second, first);
    assert!(initial != generated);
    assert!(ws.select_arm_target());
    assert_eq!(ws.selected_id(), Some("arm"));
    let layers = ws.layers();
    let outer = layers.iter().position(|(id, _)| *id == "outer").unwrap();
    for toggle in [Workspace::toggle_lock, Workspace::toggle_hidden] {
        toggle(&mut ws, outer);
        assert_eq!(ws.selected_id(), None);
        ws.pick(&view, screen(&view, second)).unwrap();
        assert_eq!(ws.selected_id(), None);
        assert!(!ws.select_arm_target());
        assert!(ws.handle_pivot().unwrap().is_none());
        toggle(&mut ws, outer);
        ws.pick(&view, screen(&view, second)).unwrap();
        assert!(ws.select_arm_target());
    }
    let handles =
        project_selection_handles(&view, ws.handle_pivot().unwrap().unwrap(), true).unwrap();
    let start = handles.center(Handle::Move);
    let expected = screen(&view, second);
    near(start.0, expected.0);
    near(start.1, expected.1);
    let target = Point(44., 11.); // local (20, 12), beyond the 18-unit reach
    assert!(ws.begin_drag(view, start).unwrap());
    assert!(ws.drag_to(screen(&view, target)).unwrap());
    let Point(x, y) = ws.handle_pivot().unwrap().unwrap();
    near(x, target.0);
    near(y, target.1);
    assert!(ws.finish_drag());
    near(ws.manual_keys(Property::X)[0].1, 8.);
    near(ws.manual_keys(Property::Y)[0].1, 6.);
    let joints = ws
        .committed_graph()
        .sample_arm("arm", 1.)
        .unwrap()
        .unwrap()
        .joints;
    let length = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    near(length(joints.shoulder, joints.elbow), 8.);
    near(length(joints.elbow, joints.wrist), 10.);
    let outside = canvas_wrist(20., 12.);
    let dragged = assert_cup(&mut ws, &view, outside, target);
    assert!(ws.select_arm_target());
    assert!(ws.undo().unwrap());
    assert!(assert_cup(&mut ws, &view, second, outside) == generated);
    assert!(ws.select_arm_target());
    assert!(ws.redo().unwrap());
    assert!(assert_cup(&mut ws, &view, outside, target) == dragged);
    assert!(ws.select_arm_target());

    assert!(ws.edit_value(Property::X, "10").unwrap());
    near(ws.manual_keys(Property::X)[0].1, -2.);
    let manual = canvas_wrist(10., 12.);
    let edited = assert_cup(&mut ws, &view, manual, second);
    assert!(ws.select_arm_target());
    ws.toggle_comparison().unwrap();
    assert!(ws.handle_pivot().unwrap().is_none());
    assert!(assert_cup(&mut ws, &view, second, manual) == generated);
    assert!(ws.select_arm_target());
    let saved = opened.save_copy(&ws).unwrap();
    assert_eq!(fs::read(source.join("graph.json")).unwrap(), SCENE);
    assert_eq!(fs::read_dir(&source).unwrap().count(), 1);
    ws.toggle_comparison().unwrap();
    let Point(x, y) = ws.handle_pivot().unwrap().unwrap();
    near(x, manual.0);
    near(y, manual.1);
    assert!(assert_cup(&mut ws, &view, manual, second) == edited);

    let reopened = OpenedProject::open(&saved).unwrap();
    let mut copy = reopened.workspace().unwrap();
    copy.seek_frame(1);
    assert!(assert_cup(&mut copy, &view, manual, second) == edited);
    assert!(copy.select_arm_target());
    assert!(copy.undo().unwrap());
    assert!(assert_cup(&mut copy, &view, outside, target) == dragged);
}

#[test]
fn controller_does_not_offer_rotation_or_scale_edits() {
    let graph = trazempo_pose::graph::Graph::parse(SCENE).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    let view = Zoom::default().transform(ws.canvas(), (400., 280.));
    ws.pick(&view, screen(&view, canvas_wrist(16., 0.)))
        .unwrap();
    assert!(ws.select_arm_target());
    for property in [Property::Rotation, Property::Scale] {
        assert!(!ws.can_edit_property(property));
        for error in [
            ws.edit_value(property, "10").unwrap_err(),
            ws.edit_key(property, KeyEdit::Add).unwrap_err(),
        ] {
            assert_eq!(
                error.to_string(),
                "Arm targets do not support rotation or scale."
            );
        }
    }
    assert!(ws.committed_graph().adjustment_bytes().is_none());
    assert_eq!(ws.history_availability(), (false, false));
    let handles =
        project_selection_handles(&view, ws.handle_pivot().unwrap().unwrap(), true).unwrap();
    assert!(handles.kinds() == [Handle::Move]);
    for kind in [Handle::Rotate, Handle::Scale] {
        assert!(!ws.begin_drag(view, handles.center(kind)).unwrap());
    }
}
