#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{fs, path::PathBuf, process::Command};
use workspace::{Workspace, project::OpenedProject, properties::Property};

const SCENE: &str = r#"{"version":3,"canvas":{"width":8,"height":4},"duration":4,"fps":24,
    "nodes":[{"id":"wing","parent":null,"order":0,
    "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[2,2]},"fill":[255,0,0,255]}}]}"#;
const EDITS: &str = r#"{"version":3,"nodes":[{"id":"wing","deltas":{"x":[[0,1,"hold"]]}}]}"#;
const HISTORY: &str = "editor-history.bin";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let output = Command::new("mktemp").arg("-d").output().unwrap();
        assert!(output.status.success());
        Self(PathBuf::from(
            String::from_utf8(output.stdout).unwrap().trim_end(),
        ))
    }

    fn project(&self, name: &str, edits: Option<&str>) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir(&path).unwrap();
        fs::write(path.join("graph.json"), SCENE).unwrap();
        if let Some(edits) = edits {
            fs::write(path.join("graph-edits.json"), edits).unwrap();
        }
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn x(ws: &Workspace) -> f64 {
    ws.local_values().unwrap()[0]
}

#[test]
fn copies_keep_both_directions_and_the_absent_adjustment_snapshot() {
    let scratch = Scratch::new();
    let source = scratch.project("wing", None);
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    ws.select_row(0);
    ws.seek_frame(48);
    assert!(ws.edit_value(Property::X, "1.25").unwrap());
    assert!(ws.edit_value(Property::X, "2.5").unwrap());
    assert!(ws.undo().unwrap());
    let mut expected = [0; 8 * 4 * 4];
    ws.copy_frame(&mut expected).unwrap();
    ws.toggle_comparison().unwrap();
    let copy = opened.save_copy(&ws).unwrap();
    let copied = OpenedProject::open(&copy).unwrap();
    let mut ws = copied.workspace().unwrap();
    ws.select_row(0);
    ws.seek_frame(48);
    assert_eq!(x(&ws), 1.25);
    let mut actual = [0; 8 * 4 * 4];
    ws.copy_frame(&mut actual).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(ws.history_availability(), (true, true));
    assert!(ws.redo().unwrap());
    assert_eq!(x(&ws), 2.5);
    assert!(ws.undo().unwrap());
    assert_eq!(x(&ws), 1.25);
    assert!(ws.undo().unwrap());
    assert_eq!(x(&ws), 0.);
    let second = copied.save_copy(&ws).unwrap();
    assert!(!second.join("graph-edits.json").exists());
    let reopened = OpenedProject::open(&second).unwrap();
    let mut ws = reopened.workspace().unwrap();
    ws.select_row(0);
    assert_eq!(ws.history_availability(), (false, true));
    assert!(!ws.undo().unwrap());
    assert!(ws.redo().unwrap());
    assert_eq!(x(&ws), 1.25);
    assert!(ws.redo().unwrap());
    assert_eq!(x(&ws), 2.5);
    assert!(!ws.redo().unwrap());
    assert_eq!(fs::read_dir(&source).unwrap().count(), 1);
    assert_eq!(
        fs::read(source.join("graph.json")).unwrap(),
        SCENE.as_bytes()
    );
}

#[test]
fn invalid_history_never_changes_the_authoritative_pose() {
    let scratch = Scratch::new();
    let source = scratch.project("wing", Some(EDITS));
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    ws.select_row(0);
    assert_eq!(x(&ws), 1.);
    assert_eq!(ws.history_availability(), (false, false));
    assert!(ws.edit_value(Property::X, "3").unwrap());
    let copy = opened.save_copy(&ws).unwrap();
    let history = fs::read(copy.join(HISTORY)).unwrap();
    let edits = fs::read_to_string(copy.join("graph-edits.json")).unwrap();
    let mut corrupted = history.clone();
    let key = b"[0,1,\"hold\"]";
    let offset = corrupted
        .windows(key.len())
        .position(|bytes| bytes == key)
        .unwrap();
    corrupted[offset + 3] = b'9'; // A different but still valid graph adjustment.
    let original = Some(edits.as_str());
    let truncated = &history[..history.len() - 1];
    let oversized = vec![0; 4 * 1024 * 1024 + 1];
    let modified_scene = format!("{SCENE}\n");
    let modified_edits = format!("{edits}\n");
    for (name, scene, adjustments, history) in [
        ("truncated", SCENE, original, truncated),
        ("corrupted", SCENE, original, &corrupted),
        ("oversized", SCENE, original, &oversized),
        ("other-graph", modified_scene.as_str(), original, &history),
        (
            "other-edits",
            SCENE,
            Some(modified_edits.as_str()),
            &history,
        ),
        ("absent-edits", SCENE, None, &history),
    ] {
        let expected = if adjustments.is_some() { 3. } else { 0. };
        let path = scratch.project(name, adjustments);
        fs::write(path.join("graph.json"), scene).unwrap();
        fs::write(path.join(HISTORY), history).unwrap();
        let opened = OpenedProject::open(&path).unwrap();
        let mut ws = opened.workspace().unwrap();
        ws.select_row(0);
        assert_eq!(x(&ws), expected, "{name}");
        assert_eq!(ws.history_availability(), (false, false), "{name}");
        assert!(!ws.undo().unwrap());
        assert!(!ws.redo().unwrap());
        assert_eq!(x(&ws), expected);
        assert_eq!(fs::read(path.join(HISTORY)).unwrap(), history);
        assert_eq!(fs::read(path.join("graph.json")).unwrap(), scene.as_bytes());
        match adjustments {
            Some(edits) => assert_eq!(
                fs::read_to_string(path.join("graph-edits.json")).unwrap(),
                edits
            ),
            None => assert!(!path.join("graph-edits.json").exists()),
        }
    }
}

#[test]
fn copies_preserve_the_nearest_history_when_the_entry_limit_is_exceeded() {
    let scratch = Scratch::new();
    let source = scratch.project("wing", None);
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    ws.select_row(0);
    for i in 1..=34 {
        assert!(ws.edit_value(Property::X, &i.to_string()).unwrap());
    }
    assert_eq!(ws.history_availability(), (true, false));
    let copy = opened.save_copy(&ws).unwrap();
    let reopened = OpenedProject::open(&copy).unwrap();
    let mut ws = reopened.workspace().unwrap();
    ws.select_row(0);
    assert_eq!(x(&ws), 34.);
    for i in (2..34).rev() {
        assert!(ws.undo().unwrap());
        assert_eq!(x(&ws), f64::from(i));
    }
    assert!(!ws.undo().unwrap());
    assert_eq!(x(&ws), 2.);
}
