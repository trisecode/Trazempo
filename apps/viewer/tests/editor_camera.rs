#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{fs, path::PathBuf, time::SystemTime};
use trazempo_pose::{graph::Graph, timeline::{Curve, Key}, Point};
use trazempo_viewer::graph_stage::GraphStage;
use workspace::{
    editing::manual_keys::KeyEdit, project::OpenedProject, properties::Property, ViewTransform,
    Workspace, Zoom, ZoomAction,
};

const SCENE: &[u8] = include_bytes!("editor_camera/scene.json");
const ANCHOR: &str = "shot--anchor";
const LENS: &str = "shot--lens";
const FOCUS: &str = "shot--focus";
const WITNESS: &str = "witness--focus";

fn select(ws: &mut Workspace, id: &str) {
    let row = ws.layers().iter().position(|(name, _)| *name == id).unwrap();
    ws.select_row(row);
    assert_eq!(ws.selected_id(), Some(id));
}

fn screen(view: &ViewTransform, (x, y): (f64, f64)) -> (f64, f64) {
    (
        view.image[0] + view.scale * x,
        view.image[1] + view.scale * y,
    )
}

fn raster(ws: &mut Workspace) -> Vec<u8> {
    let mut rgba = vec![0; 120 * 80 * 4];
    ws.copy_frame(&mut rgba).unwrap();
    let seconds = f64::from(ws.preview.frame()) / 2.;
    let mut export = GraphStage::new(ws.current_graph()).unwrap();
    assert!(rgba == export.render(seconds).unwrap(), "export parity at {seconds}s");
    rgba
}

fn pixel(rgba: &[u8], x: usize, y: usize) -> &[u8] {
    &rgba[(y * 120 + x) * 4..][..4]
}

#[test]
fn guides_follow_the_output_edges_and_thirds_without_changing_the_frame() {
    let graph = Graph::parse(SCENE).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    let mut zoom = Zoom::default();
    let fit = zoom.transform(ws.canvas(), (160., 120.));
    assert!(!ws.camera_selected());
    let frame = raster(&mut ws);
    let grid = [
        [20., 20., 120., 1.],
        [20., 99., 120., 1.],
        [20., 20., 1., 80.],
        [139., 20., 1., 80.],
        [59.5, 20., 1., 80.],
        [99.5, 20., 1., 80.],
        [20., 20. + 80. / 3. - 0.5, 120., 1.],
        [20., 20. + 80. * 2. / 3. - 0.5, 120., 1.],
    ];
    for id in [ANCHOR, LENS, FOCUS] {
        select(&mut ws, id);
        assert!(ws.camera_selected());
        assert!(raster(&mut ws) == frame, "camera selection never changes pixels");
    }
    assert_eq!(fit.framing_guides(), Some(grid));
    zoom.apply(ZoomAction::In);
    zoom.apply(ZoomAction::In);
    let cropped = zoom.transform(ws.canvas(), (160., 120.));
    let rules = cropped.framing_guides().unwrap();
    // The native view clips these rules; the left edge is not moved into view.
    assert_eq!(rules[2], [-13.75, -2.5, 1., 125.]);
    assert_eq!(rules[4], [48.25, -2.5, 1., 125.]);
    select(&mut ws, WITNESS);
    assert!(!ws.camera_selected());
    assert!(raster(&mut ws) == frame);
    assert_eq!(ws.history_availability(), (false, false));
    assert!(ws.committed_graph().adjustment_bytes().is_none());
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn native_key_controls_save_and_reopen_camera_adjustments_and_history() {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap();
    let dir = std::env::temp_dir().join(format!(
        "editor-camera-{}-{}",
        std::process::id(), now.as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let scratch = Scratch(dir);
    let source = scratch.0.join("source");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("graph.json"), SCENE).unwrap();
    let project = OpenedProject::open(&source).unwrap();
    let mut ws = project.workspace().unwrap();
    ws.seek_frame(1);
    let original = raster(&mut ws);
    select(&mut ws, WITNESS);
    assert!(ws.edit_value(Property::X, "14").unwrap());
    let witness_keys = ws.manual_keys(Property::X).to_vec();

    for (id, property, value, delta) in [
        (ANCHOR, Property::X, "66", 6.),
        (LENS, Property::Scale, "1.75", -0.25),
        (LENS, Property::Rotation, "-80", 10.),
        (FOCUS, Property::X, "-26", -2.),
    ] {
        select(&mut ws, id);
        assert!(ws.edit_value(property, value).unwrap());
        assert_eq!(ws.manual_keys(property), &[Key(0.25, delta, Curve::Linear)]);
    }
    assert!(ws.edit_key(Property::X, KeyEdit::SetCurve { time: 0.25, curve: Curve::Hold }).unwrap());
    let edited = raster(&mut ws);
    assert!(edited != original);
    ws.toggle_comparison().unwrap();
    assert!(raster(&mut ws) == original);
    assert!(ws.manual_keys(Property::X).is_empty());
    let saved = project.save_copy(&ws).unwrap();
    for path in [source.join("graph.json"), saved.join("graph.json")] {
        assert_eq!(fs::read(path).unwrap(), SCENE);
    }
    assert_eq!(fs::read_dir(&source).unwrap().count(), 1);

    let reopened = OpenedProject::open(&saved).unwrap();
    let mut copy = reopened.workspace().unwrap();
    copy.seek_frame(1);
    assert!(raster(&mut copy) == edited);
    select(&mut copy, WITNESS);
    assert_eq!(copy.manual_keys(Property::X), witness_keys);
    select(&mut copy, FOCUS);
    assert_eq!(copy.manual_keys(Property::X), &[Key(0.25, -2., Curve::Hold)]);
    assert!(copy.undo().unwrap());
    assert_eq!(copy.manual_keys(Property::X), &[Key(0.25, -2., Curve::Linear)]);
    assert!(copy.undo().unwrap());
    assert!(copy.manual_keys(Property::X).is_empty());
    assert!(raster(&mut copy) != edited);
    assert!(copy.redo().unwrap());
    assert!(raster(&mut copy) == edited);
}

#[test]
fn picking_and_dragging_the_right_wrist_inverts_camera_zoom_and_roll() {
    let graph = Graph::parse(SCENE).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    ws.seek_frame(1);
    let mut zoom = Zoom::default();
    zoom.apply(ZoomAction::In);
    let view = zoom.transform(ws.canvas(), (280., 200.));
    // At 2× and −90° node rotation, projection is (60 + 2(y−12), 40 − 2(x−24)).
    let before = raster(&mut ws);
    assert_eq!(pixel(&before, 56, 60), [255, 0, 0, 255]);
    assert_eq!(pixel(&before, 64, 20), [0, 255, 0, 255]);
    assert_eq!(pixel(&before, 14, 6), [0, 0, 255, 255]);
    for (point, hand, arm) in [
        ((56., 60.), "left-hand", "left-arm"),
        ((64., 20.), "right-hand", "right-arm"),
    ] {
        ws.pick(&view, screen(&view, point)).unwrap();
        assert_eq!(ws.selected_id(), Some(hand));
        assert!(ws.select_arm_target());
        assert_eq!(ws.selected_id(), Some(arm));
    }
    assert!(ws.begin_drag(view, screen(&view, (64., 20.))).unwrap());
    assert!(ws.drag_to(screen(&view, (68., 28.))).unwrap());
    assert!(ws.finish_drag());
    for (property, delta) in [(Property::X, -4.), (Property::Y, 2.)] {
        let &[Key(time, value, Curve::Linear)] = ws.manual_keys(property) else {
            panic!("expected one drag key");
        };
        assert_eq!(time, 0.25);
        assert!((value - delta).abs() < 1e-8);
    }
    let Point(x, y) = ws.handle_pivot().unwrap().unwrap();
    assert!((x - 68.).abs() < 1e-8 && (y - 28.).abs() < 1e-8);
    let after = raster(&mut ws);
    assert_eq!(pixel(&after, 68, 28), [0, 255, 0, 255]);
    assert_eq!(pixel(&after, 64, 20), [0; 4]);
    for (x, y) in [(56, 60), (14, 6)] {
        assert_eq!(pixel(&after, x, y), pixel(&before, x, y));
    }
    for id in ["left-arm", WITNESS, ANCHOR, LENS, FOCUS] {
        select(&mut ws, id);
        assert!(ws.manual_keys(Property::X).is_empty());
        assert!(ws.manual_keys(Property::Y).is_empty());
    }
    assert!(ws.undo().unwrap());
    assert!(raster(&mut ws) == before);
}
