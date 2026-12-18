#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{fs, path::PathBuf, process::Command};
use trazempo_pose::graph::Canvas;
use trazempo_viewer::graph_playback::load_graph;
use workspace::{
    Layout, Workspace, Zoom, ZoomAction, project::OpenedProject, properties::Property,
};

const LANDSCAPE: Canvas = Canvas {
    width: 8,
    height: 4,
};
const PORTRAIT: Canvas = Canvas {
    width: 4,
    height: 8,
};

const EDITOR: &str = env!("CARGO_BIN_EXE_trazempo-editor");
const SCENE: &str = r#"{"version":3,"canvas":{"width":8,"height":4},"duration":4,"fps":24,
    "nodes":[{"id":"left-wing","parent":"owl","order":0,
        "motion":{"x":[[0,0,"hold"],[0.5,4,"hold"],[0.98,6,"hold"]]},
        "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[2,2]},"fill":[255,0,0,128]}},
        {"id":"owl","parent":null,"order":0},{"id":"sky","parent":null,"order":-1}]}"#;
const EDITS: &str = r#"{"version":3,"nodes":[{"id":"left-wing","deltas":{"y":[[0,1,"hold"]]}}]}"#;

struct Project(PathBuf);

impl Project {
    fn new(case: &str, scene: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("trazempo-editor-{case}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let project = Self(dir);
        fs::write(project.0.join("graph.json"), scene).unwrap();
        fs::write(project.0.join("graph-edits.json"), EDITS).unwrap();
        project
    }

    fn assert_unchanged(&self, scene: &str) {
        assert_eq!(fs::read_dir(&self.0).unwrap().count(), 2);
        assert_eq!(
            fs::read_to_string(self.0.join("graph.json")).unwrap(),
            scene
        );
        assert_eq!(
            fs::read_to_string(self.0.join("graph-edits.json")).unwrap(),
            EDITS
        );
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn resize_preserves_the_four_panes_and_recenters_fit() {
    let large = Layout::new(1200., 760.);
    let small = Layout::new(840., 540.);
    assert_eq!(large.layers, [0., 48., 212., 528.]);
    assert_eq!(large.viewport, [213., 48., 766., 528.]);
    assert_eq!(large.inspector, [980., 48., 220., 528.]);
    assert_eq!(large.timeline, [0., 576., 1200., 184.]);
    assert_eq!(small.layers, [0., 48., 212., 308.]);
    assert_eq!(small.viewport, [213., 48., 406., 308.]);
    assert_eq!(small.inspector, [620., 48., 220., 308.]);
    assert_eq!(small.timeline, [0., 356., 840., 184.]);
    let fit = Zoom::default();
    assert_eq!(
        fit.transform(LANDSCAPE, (766., 528.)).image,
        [20., 82.5, 726., 363.]
    );
    assert_eq!(
        fit.transform(LANDSCAPE, (406., 308.)).image,
        [20., 62.5, 366., 183.]
    );
    assert_eq!(
        fit.transform(PORTRAIT, (240., 240.)).image,
        [70., 20., 100., 200.]
    );
    let (w, h) = Layout::MIN_SIZE;
    assert_eq!(Layout::new(w, h).viewport, small.viewport);
}

#[test]
fn zoom_stays_centered_and_mapping_rejects_bars_and_clipped_pixels() {
    let mut zoom = Zoom::default();
    let transform = |zoom: Zoom, width| zoom.transform(LANDSCAPE, (width, 100.));
    let fit = transform(zoom, 200.);
    assert_eq!(fit.scale, 15.);
    assert_eq!(fit.canvas_point((40., 20.)), Some((0., 0.)));
    assert_eq!(fit.canvas_point((100., 35.)), Some((4., 1.)));
    assert_eq!(fit.canvas_point((160., 20.)), None);
    assert_eq!(fit.canvas_point((100., 19.)), None);
    for _ in 0..20 {
        zoom.apply(ZoomAction::In);
    }
    let enlarged = transform(zoom, 200.);
    assert!(enlarged.image[0] < 0.);
    assert!(enlarged.image[1] < 0.);
    assert_eq!(enlarged.canvas_point((100., 50.)), Some((4., 2.)));
    assert_eq!(enlarged.canvas_point((-1., 50.)), None);
    assert_eq!(enlarged.canvas_point((200., 50.)), None);
    assert_eq!(
        enlarged.visible_bounds([0., 0., 8., 4.]),
        Some([0., 0., 200., 100.])
    );
    assert_eq!(enlarged.visible_bounds([0., 0., 1., 1.]), None);
    assert_eq!(
        transform(zoom, 240.).canvas_point((120., 50.)),
        Some((4., 2.))
    );
    zoom.apply(ZoomAction::In);
    assert_eq!(transform(zoom, 200.).image, enlarged.image);
    zoom.apply(ZoomAction::Fit);
    assert_eq!(transform(zoom, 200.).image, fit.image);
    zoom.apply(ZoomAction::Out);
    let reduced = transform(zoom, 200.);
    assert!(reduced.image[2] < fit.image[2]);
    assert_eq!(reduced.canvas_point((100., 50.)), Some((4., 2.)));
    for _ in 0..20 {
        zoom.apply(ZoomAction::Out);
    }
    let smallest = transform(zoom, 200.).image;
    assert!(smallest[2] > 0. && smallest[2] < reduced.image[2]);
    zoom.apply(ZoomAction::Out);
    assert_eq!(transform(zoom, 200.).image, smallest);
}

#[test]
fn workspace_shows_actual_project_and_matches_native_export_pixels() {
    let project = Project::new("parity", SCENE);
    let graph = load_graph(&project.0).unwrap();
    let mut workspace = Workspace::new(&graph).unwrap();
    assert_eq!(
        workspace.layers(),
        [("sky", 0), ("owl", 0), ("left-wing", 1)]
    );
    assert_eq!(
        (workspace.preview.frame(), workspace.preview.frame_count()),
        (0, 96)
    );
    let export = Command::new(env!("CARGO_BIN_EXE_graph-frames"))
        .arg(&project.0)
        .output()
        .unwrap();
    assert_eq!(export.status.code(), Some(0));
    assert!(export.stderr.is_empty());
    assert_eq!(export.stdout.len(), 96 * 8 * 4 * 4);
    let native = workspace.preview.render().unwrap();
    assert_eq!(native, &export.stdout[..8 * 4 * 4]);
    assert_eq!(&native[..4], &[0; 4]);
    assert_eq!(&native[8 * 4..8 * 4 + 4], &[128, 0, 0, 128]);
    let mut pixels = vec![0; 8 * 4 * 4];
    let stride = pixels.len();
    assert_ne!(
        export.stdout[..stride],
        export.stdout[48 * stride..49 * stride]
    );
    assert_ne!(
        export.stdout[48 * stride..49 * stride],
        export.stdout[95 * stride..]
    );
    for frame in [95, 48, 1, 0] {
        let x = workspace.ruler(840.).x(f64::from(frame) / 96.);
        workspace.scrub(840., x, std::time::Duration::ZERO);
        assert_eq!(workspace.preview.frame(), frame);
        workspace.render_layers(&mut pixels).unwrap();
        let offset = frame as usize * pixels.len();
        assert_eq!(pixels, export.stdout[offset..offset + pixels.len()]);
    }
    project.assert_unchanged(SCENE);
}

#[test]
fn comparison_shows_only_generated_tracks_without_changing_frame_or_history() {
    let source = trazempo_pose::graph::Graph::parse(SCENE.as_bytes())
        .unwrap()
        .with_adjustments(Some(EDITS.as_bytes()))
        .unwrap();
    let mut ws = Workspace::new(&source).unwrap();
    ws.seek_frame(48);
    ws.select_row(2);
    assert!(ws.edit_value(Property::Y, "2").unwrap());
    assert!(ws.edit_value(Property::X, "2").unwrap());
    assert!(ws.undo().unwrap());
    let mut edited = [0; 8 * 4 * 4];
    ws.copy_frame(&mut edited).unwrap();
    let edit_bytes = ws.committed_graph().adjustment_bytes().unwrap().to_vec();
    let view = Zoom::default().transform(LANDSCAPE, (300., 280.));
    let pivot = ws.handle_pivot().unwrap().unwrap();
    let controls = workspace::editing::project_handles(&view, pivot).unwrap();
    let point = controls.center(workspace::editing::Handle::Move);
    assert!(ws.begin_drag(view, point).unwrap());
    assert!(ws.drag_to((point.0, point.1 - view.scale)).unwrap());
    ws.toggle_comparison().unwrap();
    assert!(ws.is_original());
    assert!(!ws.finish_drag());
    assert!(ws.handle_pivot().unwrap().is_none());
    assert!(!ws.begin_drag(view, point).unwrap());
    assert_eq!(ws.local_values().unwrap()[..2], [4., 0.]);
    assert!(ws.lanes().unwrap().iter().all(|l| l.adjusted.is_empty()));
    for failure in [ws.edit_value(Property::Y, "1"), ws.undo(), ws.redo()] {
        assert_eq!(
            failure.unwrap_err().to_string(),
            "Switch to Edited to make adjustments."
        );
    }
    assert_eq!(
        ws.committed_graph().adjustment_bytes(),
        Some(edit_bytes.as_slice())
    );
    let mut original = [0; 8 * 4 * 4];
    ws.copy_frame(&mut original).unwrap();
    let generated = source.with_adjustments(None).unwrap();
    let mut expected = Workspace::new(&generated).unwrap();
    expected.seek_frame(48);
    let mut generated_pixels = [0; 8 * 4 * 4];
    expected.copy_frame(&mut generated_pixels).unwrap();
    assert_eq!(original, generated_pixels);
    assert_ne!(original, edited);
    ws.toggle_comparison().unwrap();
    assert!(!ws.is_original());
    assert_eq!(
        (ws.preview.frame(), ws.selected_id()),
        (48, Some("left-wing"))
    );
    assert_eq!(ws.history_availability(), (true, true));
    assert_eq!(ws.local_values().unwrap()[..2], [4., 2.]);
    ws.copy_frame(&mut original).unwrap();
    assert_eq!(original, edited);
    assert!(ws.redo().unwrap());
    assert_eq!(ws.local_values().unwrap()[..2], [2., 2.]);
}

#[test]
fn save_copy_keeps_opened_bytes_and_committed_pose_across_collisions_and_reopen() {
    let scratch = Project::new("save-copy", SCENE);
    let source = scratch.0.join("owl");
    let graph_path = source.join("graph.json");
    let sidecar = source.join("graph-edits.json");
    let edits = EDITS.replace("[0,1,\"hold\"]", "[0,1,\"hold\"],[0.5,2,\"hold\"]");
    let edits = edits.strip_suffix("]}").unwrap().to_owned()
        + r#",{"id":"missing","deltas":{"x":[[0.5,7,"hold"]]}}]}"#;
    fs::create_dir(&source).unwrap();
    fs::write(&graph_path, SCENE).unwrap();
    fs::write(&sidecar, &edits).unwrap();
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    let warning = "graph edit targets missing node 'missing'";
    assert_eq!(opened.graph().warnings().collect::<Vec<_>>(), [warning]);
    let first = opened.save_copy(&ws).unwrap();
    assert_eq!(
        first,
        fs::canonicalize(&source)
            .unwrap()
            .with_file_name("owl-edited")
    );
    assert_eq!(
        fs::read(first.join("graph-edits.json")).unwrap(),
        edits.as_bytes()
    );
    assert_eq!(fs::read_dir(&first).unwrap().count(), 2);

    let occupied = source.with_file_name("owl-edited-2");
    fs::create_dir(&occupied).unwrap();
    let link = source.with_file_name("owl-edited-3");
    std::os::unix::fs::symlink(&source, &link).unwrap();
    // The opened graph, not the version currently on disk, must be saved.
    let regenerated = SCENE
        .replace("\"duration\":4", "\"duration\":8")
        .replace("\"order\":-1", "\"order\":1");
    fs::write(&graph_path, &regenerated).unwrap();
    ws.seek_frame(48);
    ws.select_row(2);
    assert!(ws.edit_value(Property::X, "3").unwrap());
    let committed = ws.committed_graph().adjustment_bytes().unwrap().to_vec();
    ws.toggle_comparison().unwrap();
    let saved = opened.save_copy(&ws).unwrap();
    assert_eq!(saved, first.with_file_name("owl-edited-4"));
    assert_eq!(
        fs::read(saved.join("graph.json")).unwrap(),
        SCENE.as_bytes()
    );
    assert_eq!(fs::read(saved.join("graph-edits.json")).unwrap(), committed);
    assert_eq!(fs::read(&graph_path).unwrap(), regenerated.as_bytes());
    assert_eq!(fs::read(&sidecar).unwrap(), edits.as_bytes());
    assert_eq!(fs::read_dir(&source).unwrap().count(), 2);
    assert_eq!(
        opened
            .publish_copy(Some(b"invalid"), None)
            .unwrap_err()
            .to_string(),
        "invalid JSON in graph-edits.json"
    );
    assert!(!source.with_file_name("owl-edited-5").exists());
    assert_eq!(fs::read_dir(&occupied).unwrap().count(), 0);
    assert_eq!(fs::read_link(&link).unwrap(), source);
    assert_eq!(
        fs::read(first.join("graph-edits.json")).unwrap(),
        edits.as_bytes()
    );
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 7); // no staging residue

    let reopened = OpenedProject::open(&saved).unwrap();
    assert_eq!(reopened.graph().warnings().collect::<Vec<_>>(), [warning]);
    assert_eq!(
        reopened
            .graph()
            .edit_motion("missing")
            .unwrap()
            .x
            .as_ref()
            .unwrap()
            .sample(0.5),
        7.
    );
    let mut again = reopened.workspace().unwrap();
    again.select_row(2);
    again.seek_frame(48);
    assert_eq!(again.local_values().unwrap()[..2], [3., 2.]);
    assert_eq!(again.preview.frame_count(), 96);
    assert_eq!(again.history_availability(), (true, false));
    assert!(again.undo().unwrap());
    assert_eq!(again.local_values().unwrap()[..2], [4., 2.]);
    assert_eq!(
        again.committed_graph().adjustment_bytes(),
        Some(edits.as_bytes())
    );
    let new_graph = trazempo_pose::graph::Graph::parse(regenerated.as_bytes())
        .unwrap()
        .with_adjustments(Some(&committed))
        .unwrap();
    let mut retimed = Workspace::new(&new_graph).unwrap();
    assert_eq!(retimed.layers(), [("owl", 0), ("left-wing", 1), ("sky", 0)]);
    assert_eq!(retimed.preview.frame_count(), 192);
    retimed.select_row(1);
    retimed.seek_frame(96);
    assert_eq!(retimed.local_values().unwrap()[..2], [3., 2.]);
}

#[test]
fn cli_help_and_rejections_do_not_start_appkit() {
    let usage = "Usage: trazempo-editor PROJECT\n";
    for flag in ["-h", "--help"] {
        let output = Command::new(EDITOR).arg(flag).output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            output.stdout,
            format!(
                "{usage}\nOpen a v3 graph project on macOS. Use −, +, or Fit to frame the canvas.\nClick the canvas or layer tree to select. Use H and L to hide or lock layers in the editor.\nDrag the timeline ruler to seek, or use Back 1, Play / Pause, and Next 1.\n\
                 While paused, drag the canvas handles or enter local values in the Inspector.\n\
                 Open Character in the Inspector to select an instance, key local scales or pocket visibility, and capture or apply a body pose.\n\
                 Open Manual Keys in the timeline to add, move, delete, or set the outgoing curve of a manual property key.\n\
                 Press Esc to cancel a drag. Use Undo / Redo to step through adjustment history.\n\
                 Use Compare to view the generated-only pose, and Save Copy to save edits and recent history in a new sibling.\n"
            )
            .as_bytes()
        );
        assert!(output.stderr.is_empty());
    }
    for args in [&[][..], &["--unknown"], &["project", "extra"]] {
        let output = Command::new(EDITOR).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert_eq!(output.stderr, usage.as_bytes());
    }
    let invalid = SCENE.replace("\"version\":3", "\"version\":2");
    let project = Project::new("invalid", &invalid);
    let output = Command::new(EDITOR).arg(&project.0).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        output.stderr,
        format!(
            "error: cannot load {}: unsupported graph version 2 (expected 3)\n",
            project.0.display()
        )
        .as_bytes()
    );
    project.assert_unchanged(&invalid);
}
