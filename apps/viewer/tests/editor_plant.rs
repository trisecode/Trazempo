#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{fs, path::PathBuf, process::Command};
use trazempo_pose::{Point, graph::Graph};
use trazempo_viewer::graph_stage::GraphStage;
use workspace::{
    ViewTransform, Workspace, Zoom,
    editing::{Handle, manual_keys::KeyEdit, project_selection_handles},
    project::OpenedProject,
    properties::Property,
};

const SCENE: &str = r#"{
    "version":3,"canvas":{"width":192,"height":128},"duration":2,"fps":1,
    "nodes":[
        {"id":"stage","parent":null,"order":0,"motion":{
            "x":[[0,148,"hold"]],"y":[[0,38,"hold"]],
            "rotation":[[0,90,"hold"]],"scale":[[0,2,"hold"]]}},
        {"id":"rig","parent":"stage","order":0,"motion":{
            "x":[[0,10,"hold"]],"y":[[0,6,"hold"]],
            "rotation":[[0,90,"hold"]],"scale":[[0,1.5,"hold"]]}},
        {"id":"hip","parent":"rig","order":0,"motion":{
            "x":[[0,7,"linear"],[0.5,9,"hold"]],"y":[[0,4,"hold"]],
            "rotation":[[0,0,"linear"],[0.5,90,"hold"]],"scale":[[0,1.5,"hold"]]}},
        {"id":"pelvis","parent":"hip","order":0,
            "shape":{"geometry":{"kind":"rect","origin":[-1,-1],"size":[2,2]},"fill":[0,255,0,255]}},
        {"id":"leg","parent":"hip","order":1,"parent_space_target":true,
            "arm":{"shoulder":[2,0],"lengths":[10,12],"bend":"clockwise"},
            "motion":{"x":[[0,5,"hold"]],"y":[[0,-12,"hold"]]}},
        {"id":"ankle","parent":"leg","order":0,"socket":"wrist"},
        {"id":"shoe","parent":"ankle","order":0,
            "shape":{"geometry":{"kind":"rect","origin":[-1,-1],"size":[2,2]},"fill":[0,0,255,255]}},
        {"id":"arm","parent":"hip","order":2,
            "arm":{"shoulder":[0,0],"lengths":[8,10],"bend":"counterclockwise"},
            "motion":{"x":[[0,2,"hold"]],"y":[[0,8,"hold"]]}},
        {"id":"hand","parent":"arm","order":0,"socket":"wrist",
            "shape":{"geometry":{"kind":"rect","origin":[-1,-1],"size":[2,2]},"fill":[255,0,0,255]}}
    ]
}"#;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let output = Command::new("mktemp").arg("-d").output().unwrap();
        assert!(output.status.success());
        Self(String::from_utf8(output.stdout).unwrap().trim_end().into())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn plant(x: f64, y: f64) -> Point {
    // Two quarter turns, combined scale 3, and composed translation (136, 58).
    Point(136. - 3. * x, 58. - 3. * y)
}

fn screen(view: ViewTransform, Point(x, y): Point) -> (f64, f64) {
    (view.image[0] + view.scale * x, view.image[1] + view.scale * y)
}

fn near(Point(x, y): Point, Point(a, b): Point) {
    assert!((x - a).hypot(y - b) < 1e-8, "({x}, {y}) != ({a}, {b})");
}

fn raster(ws: &mut Workspace) -> Vec<u8> {
    let canvas = ws.canvas();
    let mut pixels = vec![0; (canvas.width * canvas.height * 4) as usize];
    ws.copy_frame(&mut pixels).unwrap();
    let mut stage = GraphStage::new(ws.current_graph()).unwrap();
    assert!(pixels == stage.render(f64::from(ws.preview.frame())).unwrap());
    pixels
}

fn pixel(pixels: &[u8], Point(x, y): Point) -> &[u8] {
    let i = 4 * (y as usize * 192 + x as usize);
    &pixels[i..i + 4]
}

fn pick(ws: &mut Workspace, view: ViewTransform, point: Point, id: &str) {
    ws.pick(&view, screen(view, point)).unwrap();
    assert_eq!(ws.selected_id(), Some(id));
}

#[test]
fn planted_foot_target_only_offers_translation() {
    let graph = Graph::parse(SCENE.as_bytes()).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    let view = Zoom::default().transform(ws.canvas(), (480., 320.));
    let requested = plant(5., -12.);
    pick(&mut ws, view, requested, "shoe");
    assert_eq!(ws.target_ancestor_kind().unwrap().title(), "Foot Target");
    assert!(ws.select_arm_target());
    assert_eq!(ws.selected_id(), Some("leg"));
    let pivot = ws.handle_pivot().unwrap().unwrap();
    near(pivot, requested);
    let handles = project_selection_handles(&view, pivot, ws.selected_is_arm_target()).unwrap();
    assert!(handles.kinds() == [Handle::Move]);
    let before = raster(&mut ws);
    for (property, kind) in [
        (Property::Rotation, Handle::Rotate),
        (Property::Scale, Handle::Scale),
    ] {
        assert!(!ws.can_edit_property(property));
        assert!(!ws.begin_drag(view, handles.center(kind)).unwrap());
        for err in [
            ws.edit_value(property, "10").unwrap_err(),
            ws.edit_key(property, KeyEdit::Add).unwrap_err(),
        ] {
            assert_eq!(
                err.to_string(),
                "Foot targets do not support rotation or scale."
            );
        }
    }
    assert_eq!(ws.history_availability(), (false, false));
    assert!(ws.committed_graph().adjustment_bytes().is_none());
    assert!(raster(&mut ws) == before);
}

#[test]
fn hip_foot_and_hand_edits_share_one_rig_and_round_trip() {
    let scratch = Scratch::new();
    let source = scratch.0.join("source");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("graph.json"), SCENE).unwrap();
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    let view = Zoom::default().transform(ws.canvas(), (480., 320.));
    let held = plant(5., -12.);
    let blue = [0, 0, 255, 255];
    assert_eq!(pixel(&raster(&mut ws), held), &blue);
    ws.seek_frame(1);
    let original = raster(&mut ws);
    assert_eq!(pixel(&original, held), &blue);

    pick(&mut ws, view, plant(9., 4.), "pelvis");
    ws.select_parent();
    assert_eq!(ws.selected_id(), Some("hip"));
    assert!(ws.edit_value(Property::X, "14").unwrap());
    let hip_edited = raster(&mut ws);
    assert_eq!(pixel(&hip_edited, plant(14., 4.)), &[0, 255, 0, 255]);
    assert_eq!(pixel(&hip_edited, plant(9., 4.)), &[0; 4]);
    assert_eq!(pixel(&hip_edited, held), &blue);
    assert!(hip_edited != original);

    let foot = plant(9., -9.);
    let outside = plant(-12., -14.);
    pick(&mut ws, view, held, "shoe");
    assert!(ws.select_arm_target());
    assert_eq!(ws.selected_id(), Some("leg"));
    assert!(ws.begin_drag(view, screen(view, held)).unwrap());
    assert!(ws.drag_to(screen(view, outside)).unwrap());
    near(ws.handle_pivot().unwrap().unwrap(), outside);
    let leg = ws.current_graph().sample_arm("leg", 1.).unwrap().unwrap();
    assert!(!leg.is_reachable());
    let [x, y] = leg.joints.wrist;
    let clamped = raster(&mut ws);
    assert_eq!(pixel(&clamped, outside), &[0; 4]);
    assert_eq!(pixel(&clamped, plant(x, y)), &blue);
    assert!(ws.drag_to(screen(view, foot)).unwrap());
    assert!(ws.finish_drag());
    near(ws.handle_pivot().unwrap().unwrap(), foot);
    let values = ws.local_values().unwrap();
    near(Point(values[0], values[1]), Point(9., -9.));
    let foot_edited = raster(&mut ws);
    assert_eq!(pixel(&foot_edited, foot), &blue);
    assert_eq!(pixel(&foot_edited, held), &[0; 4]);

    let hand_before = plant(2., 7.);
    let hand_after = plant(2., 17.5);
    pick(&mut ws, view, hand_before, "hand");
    assert_eq!(ws.target_ancestor_kind().unwrap().title(), "Arm Target");
    assert!(ws.select_arm_target());
    assert_eq!(ws.selected_id(), Some("arm"));
    assert!(ws.edit_value(Property::X, "9").unwrap());
    near(ws.handle_pivot().unwrap().unwrap(), hand_after);
    let edited = raster(&mut ws);
    assert_eq!(pixel(&edited, hand_after), &[255, 0, 0, 255]);
    assert_eq!(pixel(&edited, hand_before), &[0; 4]);
    assert_eq!(pixel(&edited, foot), &blue);

    for expected in [&foot_edited, &hip_edited, &original] {
        assert!(ws.undo().unwrap());
        assert!(raster(&mut ws) == *expected);
    }
    assert!(!ws.undo().unwrap());
    for expected in [&hip_edited, &foot_edited, &edited] {
        assert!(ws.redo().unwrap());
        assert!(raster(&mut ws) == *expected);
    }
    assert!(!ws.redo().unwrap());
    ws.toggle_comparison().unwrap();
    assert_eq!(ws.preview.frame(), 1);
    assert!(ws.handle_pivot().unwrap().is_none());
    assert!(raster(&mut ws) == original);
    let saved = opened.save_copy(&ws).unwrap();
    assert_eq!(
        fs::read_to_string(source.join("graph.json")).unwrap(),
        SCENE
    );
    assert_eq!(fs::read_dir(&source).unwrap().count(), 1);
    ws.toggle_comparison().unwrap();
    assert!(raster(&mut ws) == edited);

    let reopened = OpenedProject::open(&saved).unwrap();
    let mut copy = reopened.workspace().unwrap();
    ws.seek_frame(0);
    assert!(raster(&mut copy) == raster(&mut ws));
    copy.seek_frame(1);
    assert!(raster(&mut copy) == edited);
    assert!(copy.undo().unwrap());
    assert!(raster(&mut copy) == foot_edited);
    assert!(copy.redo().unwrap());
    assert!(raster(&mut copy) == edited);
}

#[test]
fn collapsed_hip_leaves_the_last_valid_pose_and_history() {
    let graph = Graph::parse(SCENE.as_bytes()).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    let view = Zoom::default().transform(ws.canvas(), (480., 320.));
    ws.seek_frame(1);
    pick(&mut ws, view, plant(9., 4.), "pelvis");
    ws.select_parent();
    assert!(ws.edit_value(Property::X, "14").unwrap());
    assert!(ws.edit_value(Property::Y, "5").unwrap());
    assert!(ws.undo().unwrap());
    let committed = raster(&mut ws);
    let adjustments = ws.committed_graph().adjustment_bytes().unwrap().to_vec();
    let error = "node 'leg' parent_space_target requires a representable inverse hip transform";
    assert_eq!(
        ws.edit_value(Property::Scale, "0").unwrap_err().to_string(),
        error
    );
    assert!(raster(&mut ws) == committed);

    let pivot = ws.handle_pivot().unwrap().unwrap();
    let handles = project_selection_handles(&view, pivot, false).unwrap();
    let start = handles.center(Handle::Scale);
    assert!(ws.begin_drag(view, start).unwrap());
    assert!(ws.drag_to((start.0 + 8., start.1)).unwrap());
    let last_valid = raster(&mut ws);
    assert!(last_valid != committed);
    assert_eq!(
        ws.drag_to(handles.center(Handle::Move)).unwrap_err().to_string(),
        error
    );
    assert!(ws.drag_rejected());
    assert!(raster(&mut ws) == last_valid);
    assert!(!ws.finish_drag());
    assert!(raster(&mut ws) == committed);
    assert_eq!(
        ws.committed_graph().adjustment_bytes().unwrap(),
        adjustments
    );
    assert_eq!(ws.history_availability(), (true, true));
    assert!(ws.redo().unwrap());
    assert_eq!(ws.local_values().unwrap()[1], 5.);
}

#[test]
fn root_hip_uses_scene_coordinates_for_foot_target() {
    let graph = Graph::parse(
        br#"{"version":3,"canvas":{"width":48,"height":32},"duration":1,"fps":1,"nodes":[
            {"id":"hip","parent":null,"order":0,"motion":{"x":[[0,6,"hold"]],"y":[[0,4,"hold"]],
                "rotation":[[0,90,"hold"]],"scale":[[0,2,"hold"]]}},
            {"id":"leg","parent":"hip","order":0,"parent_space_target":true,
                "arm":{"shoulder":[0,0],"lengths":[10,12],"bend":"clockwise"},
                "motion":{"x":[[0,16,"hold"]],"y":[[0,12,"hold"]]}}
        ]}"#,
    )
    .unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    let view = Zoom::default().transform(ws.canvas(), (120., 80.));
    ws.select_row(1);
    let start = Point(16., 12.);
    near(ws.handle_pivot().unwrap().unwrap(), start);
    assert!(ws.begin_drag(view, screen(view, start)).unwrap());
    assert!(ws.drag_to(screen(view, Point(19., 16.))).unwrap());
    assert!(ws.finish_drag());
    assert!(ws.edit_value(Property::Y, "18").unwrap());
    near(ws.handle_pivot().unwrap().unwrap(), Point(19., 18.));
}
