#![cfg(target_os = "macos")]

#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;
#[allow(dead_code)]
#[path = "editor_characters/fixture.rs"]
mod fixture;

use std::{fs, path::PathBuf, process::Command};
use trazempo_pose::graph::{AdjustmentProperty, Graph};
use trazempo_viewer::graph_playback::write_frames;
use workspace::{Workspace, project::OpenedProject};

const HAND: &str = "courier--near_hand-fist";
const OTHER: &str = "courier_copy--near_hand-fist";
const FAR: &str = "courier--far_hand-fist";
const OLD: &str = r#"{ "version":3, "nodes":[ {"id":"courier","deltas":{"x":[[0,2,"hold"]]}} ] }"#;
const PATH: &str = r#"[{"op":"move_to","to":[0,0]},{"op":"line_to","to":[8,0]},{"op":"line_to","to":[0,5]},{"op":"close"}]"#;

fn scene_with_wrists() -> String {
    let scene = fixture::scene();
    let (nodes, _) = scene.rsplit_once("]}").unwrap();
    let draws = [HAND, OTHER, FAR, "courier--near_boot-fist"].map(|id| {
        let parent = id.strip_suffix("-fist").unwrap();
        format!(r#"{{"id":"{id}","parent":"{parent}","order":1,"shape":{{"fill":[255,0,255,255],"geometry":{{"kind":"path","commands":[{{"op":"move_to","to":[0,0]}},{{"op":"line_to","to":[4,0]}},{{"op":"line_to","to":[0,4]}},{{"op":"close"}}]}}}}}}"#)
    });
    format!("{nodes},{}]}}", draws.join(","))
}

fn graph() -> Graph {
    Graph::parse(scene_with_wrists().as_bytes())
        .unwrap()
        .with_adjustments(Some(OLD.as_bytes()))
        .unwrap()
}

fn sidecar(id: &str, start: u32, end: u32, commands: &str) -> String {
    format!(r#"{{"version":3,"nodes":[{{"id":"courier","deltas":{{"x":[[0,2,"hold"]]}}}},{{"id":"{id}","deltas":{{}},"wrist_path":{{"start":{start},"end":{end},"commands":{commands}}}}}]}}"#)
}

#[test]
fn sidecar_replaces_geometry_only_in_its_half_open_interval_in_preview_and_export() {
    let original = graph();
    let edited = original
        .with_adjustments(Some(sidecar(HAND, 2, 4, PATH).as_bytes()))
        .unwrap();
    let mut workspace = Workspace::new(&edited).unwrap();
    let mut baseline = Workspace::new(&original).unwrap();
    let mut export = Vec::new();
    write_frames(&edited, &mut export).unwrap();
    for (frame, pixels) in export.chunks_exact(fixture::WIDTH * fixture::HEIGHT * 4).enumerate() {
        let seconds = frame as f64 / 4.;
        let active = (2..4).contains(&frame);
        let shape = |g: &Graph, id| g.sample_shape(id, seconds).unwrap().unwrap().into_owned();
        assert_eq!(shape(&original, HAND) != shape(&edited, HAND), active);
        assert_eq!(shape(&original, HAND).fill(), shape(&edited, HAND).fill());
        for id in [OTHER, FAR] {
            assert_eq!(shape(&original, id), shape(&edited, id));
        }
        for (before, after) in original.sample(seconds).unwrap().iter().zip(edited.sample(seconds).unwrap()) {
            assert_eq!(before.world_transform, after.world_transform);
            assert_eq!(before.world_opacity, after.world_opacity);
        }
        workspace.seek_frame(frame as u32);
        baseline.seek_frame(frame as u32);
        assert_eq!(fixture::pixels(&mut workspace), pixels);
        assert_eq!(fixture::pixels(&mut baseline) != pixels, active);
    }
    assert_eq!(export.len(), fixture::WIDTH * fixture::HEIGHT * 4 * 8);
    assert_eq!(original.adjustment_bytes(), Some(OLD.as_bytes()));
}

#[test]
fn invalid_sidecar_targets_intervals_and_geometry_are_rejected() {
    let original = graph();
    for (target, start, end, path, error) in [
        (HAND, 4, 2, PATH, "expected 0 <= start < end within the shot"),
        (HAND, 2, 2, PATH, "expected 0 <= start < end within the shot"),
        (HAND, 7, 9, PATH, "expected 0 <= start < end within the shot"),
        (HAND, 2, 4, "[]", "each path subpath must start with move_to and contain a segment"),
        (HAND, 2, 4, &PATH.replace("8,0", "10001,0"), "shape coordinates must be within ±10000"),
        ("courier--near_hand", 2, 4, PATH, "expected a path directly under an arm wrist"),
        ("courier--near_boot-fist", 2, 4, PATH, "expected a path directly under an arm wrist"),
        ("missing", 2, 4, PATH, "expected a path directly under an arm wrist"),
    ] {
        let rejected = original.with_adjustments(Some(sidecar(target, start, end, path).as_bytes()));
        assert!(rejected.unwrap_err().to_string().ends_with(error), "{target} {start}..{end}: {error}");
        assert_eq!(original.adjustment_bytes(), Some(OLD.as_bytes()));
    }
    assert!(original.with_adjustments(Some(sidecar(HAND, 7, 8, PATH).as_bytes())).is_ok());
}

#[test]
fn selected_wrist_commits_one_undoable_edit_and_save_copy_preserves_the_source() {
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) { fs::remove_dir_all(&self.0).unwrap(); }
    }
    let dir = Command::new("mktemp").arg("-d")
        .arg(std::env::temp_dir().join("hand-swap.XXXXXXXX")).output().unwrap();
    assert!(dir.status.success() && dir.stderr.is_empty());
    let dir = Scratch(PathBuf::from(String::from_utf8(dir.stdout).unwrap().trim()));
    let source = dir.0.join("shot");
    fs::create_dir(&source).unwrap();
    let scene = scene_with_wrists();
    fs::write(source.join("graph.json"), &scene).unwrap();
    fs::write(source.join("graph-edits.json"), OLD).unwrap();
    let project = OpenedProject::open(&source).unwrap();
    let mut workspace = project.workspace().unwrap();
    workspace.seek_frame(2);
    let before = fixture::pixels(&mut workspace);
    assert_eq!(workspace.swap_hand_drawing("2", "4", PATH).unwrap_err().to_string(), "Select a wrist path first.");
    fixture::select(&mut workspace, HAND);
    for (start, end, path) in [("-1", "4", PATH), ("2", "9", PATH), ("2", "4", "[]")] {
        assert!(workspace.swap_hand_drawing(start, end, path).is_err());
        assert_eq!(workspace.committed_graph().adjustment_bytes(), Some(OLD.as_bytes()));
        assert_eq!(workspace.history_availability(), (false, false));
        assert_eq!(fixture::pixels(&mut workspace), before);
    }
    assert!(workspace.swap_hand_drawing("2", "4", PATH).unwrap());
    assert!(!workspace.swap_hand_drawing("2", "4", PATH).unwrap());
    let after = fixture::pixels(&mut workspace);
    assert_ne!(after, before);
    assert!(workspace.undo().unwrap());
    assert_eq!(fixture::pixels(&mut workspace), before);
    assert!(workspace.swap_hand_drawing("2", "2", PATH).is_err());
    assert_eq!(workspace.history_availability(), (false, true));
    assert!(workspace.redo().unwrap());
    assert_eq!(fixture::pixels(&mut workspace), after);

    workspace.toggle_comparison().unwrap();
    let mut generated = Workspace::new(project.graph()).unwrap();
    generated.seek_frame(2);
    generated.toggle_comparison().unwrap();
    assert_eq!(fixture::pixels(&mut workspace), fixture::pixels(&mut generated));
    assert!(workspace.swap_hand_drawing("3", "5", PATH).is_err());
    let copy = project.save_copy(&workspace).unwrap();
    assert_ne!(copy, source);
    let reopened = OpenedProject::open(&copy).unwrap();
    let mut reopened = reopened.workspace().unwrap();
    reopened.seek_frame(2);
    assert_eq!(fixture::pixels(&mut reopened), after);
    let committed = reopened.committed_graph();
    assert_eq!(committed.wrist_path_interval(HAND), Some(2..4));
    assert_eq!(committed.edit_motion("courier"), project.graph().edit_motion("courier"));
    // Removing the only pose key on a row must not drop its wrist override.
    let key = committed.with_adjustment_key(HAND, AdjustmentProperty::X, 0., 1.).unwrap();
    let deleted = key.with_deleted_adjustment_key(HAND, AdjustmentProperty::X, 0.).unwrap();
    assert_eq!(deleted.wrist_path_interval(HAND), Some(2..4));
    assert_eq!(fs::read_to_string(source.join("graph.json")).unwrap(), scene);
    assert_eq!(fs::read_to_string(source.join("graph-edits.json")).unwrap(), OLD);
    assert!(!source.join("editor-history.bin").exists());
}
