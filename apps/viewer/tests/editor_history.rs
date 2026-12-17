#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{fs, path::PathBuf, process::Command, time::Duration};
use trazempo_pose::{
    graph::Graph,
    timeline::{Curve, Key},
};
use workspace::{
    Workspace, editing::manual_keys::KeyEdit, project::OpenedProject, properties::Property,
    timeline::Transport,
};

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
fn overflow_rejection_preserves_pose_history_and_disk_and_explains_recovery() {
    let scratch = Scratch::new();
    let mut edits = String::from(
        r#"{"version":3,"nodes":[{"id":"wing","deltas":{"x":[[0,1,"hold"]],"y":[[0,0,"hold"]]}},{"id":"orphan","deltas":{"x":[[0,0,"hold"]]}}]}"#,
    );
    // Fill the unrelated orphan track, not reclaimable document padding.
    let orphan_value = edits.rfind("0,\"hold\"").unwrap();
    let remaining = 1024 * 1024 - edits.len();
    edits.insert_str(orphan_value + 1, &format!(".{}", "0".repeat(remaining - 1)));
    assert_eq!(edits.len(), 1024 * 1024);
    let source = scratch.project("full", Some(&edits));
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    ws.select_row(0);
    let reject = |ws: &mut Workspace| {
        assert_eq!(
            ws.edit_value(Property::X, "10000").unwrap_err().to_string(),
            "1 MiB limit. Delete unused keys and retry."
        );
    };
    reject(&mut ws);
    assert!(ws.edit_value(Property::X, "2").unwrap());
    assert!(ws.edit_value(Property::Y, "1").unwrap());
    assert!(ws.undo().unwrap());
    let snapshot = opened.save_copy(&ws).unwrap();
    let before = ["graph.json", "graph-edits.json", HISTORY]
        .map(|file| (file, fs::read(snapshot.join(file)).unwrap()));
    let saved = OpenedProject::open(&snapshot).unwrap();
    let mut ws = saved.workspace().unwrap();
    ws.select_row(0);
    let mut pixels = [0; 8 * 4 * 4];
    ws.copy_frame(&mut pixels).unwrap();
    let pose = ws.local_values();
    assert_eq!(x(&ws), 2.);
    assert_eq!(ws.history_availability(), (true, true));
    reject(&mut ws);
    assert_eq!(ws.local_values(), pose);
    assert_eq!(ws.history_availability(), (true, true));
    let mut after_pixels = [0; 8 * 4 * 4];
    ws.copy_frame(&mut after_pixels).unwrap();
    assert_eq!(after_pixels, pixels);
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 2);
    let copy = saved.save_copy(&ws).unwrap();
    for (file, bytes) in before {
        assert_eq!(fs::read(snapshot.join(file)).unwrap(), bytes);
        assert_eq!(fs::read(copy.join(file)).unwrap(), bytes);
    }
    assert_eq!(
        fs::read(source.join("graph-edits.json")).unwrap(),
        edits.as_bytes()
    );
    assert!(
        ws.edit_key(Property::Y, KeyEdit::Delete { time: 0. })
            .unwrap()
    );
    assert!(ws.edit_value(Property::X, "10000").unwrap());
    assert_eq!(x(&ws), 10000.);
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

#[test]
fn manual_key_add_samples_the_pose_and_move_uses_exact_time() {
    let graph = Graph::parse(SCENE.replace(
        "\"order\":0,",
        "\"order\":0,\"motion\":{\"x\":[[0,2,\"linear\"],[0.5,6,\"hold\"]]},",
    ).as_bytes()).unwrap().with_adjustments(Some(br#"{"version":3,"nodes":[{"id":"wing","deltas":{"x":[[0.255,1,"ease_in"],[0.75,4,"hold"]]}}]}"#)).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    ws.select_row(0);
    ws.seek_frame(48);
    let value = x(&ws);
    assert!(value > 6.);
    assert_eq!(ws.manual_keys(Property::X)[0].0, 0.255);
    assert!(ws.edit_key(Property::X, KeyEdit::Add).unwrap());
    assert_eq!(x(&ws), value);
    let Key(time, delta, curve) = ws.manual_keys(Property::X)[1];
    assert_eq!((time, curve), (0.5, Curve::Linear));
    assert!((delta - (value - 6.)).abs() < 1e-12);
    let snapshot = ws.committed_graph().adjustment_bytes().unwrap().to_vec();
    assert!(
        ws.edit_key(Property::X, KeyEdit::Add)
            .unwrap_err()
            .to_string()
            .contains("already exists")
    );
    assert!(
        ws.edit_key(
            Property::X,
            KeyEdit::Move {
                time: 0.255,
                frame: 48
            }
        )
        .unwrap_err()
        .to_string()
        .contains("already exists")
    );
    assert_eq!(
        ws.edit_key(
            Property::X,
            KeyEdit::Move {
                time: 0.255,
                frame: 96
            }
        )
        .unwrap_err()
        .to_string(),
        "Destination frame must be between 0 and 95."
    );
    assert!(
        ws.edit_key(Property::X, KeyEdit::Delete { time: 0. })
            .is_err()
    ); // Generated only.
    assert!(
        !ws.edit_key(
            Property::X,
            KeyEdit::Move {
                time: 0.5,
                frame: 48
            }
        )
        .unwrap()
    );
    assert_eq!(
        ws.committed_graph().adjustment_bytes(),
        Some(snapshot.as_slice())
    );
    assert!(
        ws.edit_key(
            Property::X,
            KeyEdit::Move {
                time: 0.255,
                frame: 36
            }
        )
        .unwrap()
    );
    assert_eq!(
        ws.manual_keys(Property::X)[0],
        Key(0.375, 1., Curve::EaseIn)
    );
    assert_eq!(
        ws.lanes().unwrap()[0].generated,
        [Key(0., 2., Curve::Linear), Key(0.5, 6., Curve::Hold)]
    );
    assert!(ws.undo().unwrap());
    assert_eq!(
        ws.committed_graph().adjustment_bytes(),
        Some(snapshot.as_slice())
    );
    assert!(ws.undo().unwrap());
    assert_eq!(
        ws.committed_graph().adjustment_bytes(),
        graph.adjustment_bytes()
    );
    assert!(!ws.undo().unwrap());
}

#[test]
fn manual_key_curves_and_deleting_only_y_survive_save_and_reopen() {
    let scratch = Scratch::new();
    let edits = r#"{"version":3,"nodes":[{"id":"wing","deltas":{"x":[[0,0,"linear"],[0.5,8,"hold"]],"y":[[0.255,2,"hold"]]}},{"id":"orphan","deltas":{"x":[[0,0,"hold"]]}}]}"#;
    let source = scratch.project("keys", Some(edits));
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    ws.select_row(0);
    ws.seek_frame(12);
    assert_eq!(x(&ws), 2.);
    for (curve, expected) in [
        (Curve::Hold, 0.),
        (Curve::EaseIn, 0.5),
        (Curve::EaseOut, 3.5),
        (Curve::EaseInOut, 1.25),
        (Curve::Linear, 2.),
    ] {
        assert!(
            ws.edit_key(Property::X, KeyEdit::SetCurve { time: 0., curve })
                .unwrap()
        );
        assert_eq!(x(&ws), expected);
    }
    assert!(
        !ws.edit_key(
            Property::X,
            KeyEdit::SetCurve {
                time: 0.,
                curve: Curve::Linear
            }
        )
        .unwrap()
    );
    let curve = Curve::Bezier([0.25, -0.5, 0.75, 1.25]);
    let set_curve = KeyEdit::SetCurve { time: 0., curve };
    assert!(ws.edit_key(Property::X, set_curve).unwrap());
    let before_delete = ws.committed_graph().adjustment_bytes().unwrap().to_vec();
    assert!(
        ws.edit_key(
            Property::X,
            KeyEdit::SetCurve {
                time: 0.,
                curve: Curve::Bezier([1.1, 0., 0.5, 0.])
            }
        )
        .is_err()
    );
    assert_eq!(
        ws.committed_graph().adjustment_bytes(),
        Some(before_delete.as_slice())
    );
    let expected = x(&ws);
    assert_ne!(expected, 2.);
    assert!(
        ws.edit_key(Property::Y, KeyEdit::Delete { time: 0.255 })
            .unwrap()
    );
    assert!(ws.manual_keys(Property::Y).is_empty());
    let copy = opened.save_copy(&ws).unwrap();
    let sidecar = fs::read_to_string(copy.join("graph-edits.json")).unwrap();
    assert_eq!(
        sidecar,
        std::str::from_utf8(&before_delete)
            .unwrap()
            .replace(r#","y":[[0.255,2,"hold"]]"#, "")
    );
    let reopened = OpenedProject::open(&copy).unwrap();
    let sample = reopened.graph().sample(0.5).unwrap()[0].local_transform;
    assert_eq!(sample.tx, expected);
    assert_eq!(sample.ty, 0.);
    let mut ws = reopened.workspace().unwrap();
    ws.select_row(0);
    ws.seek_frame(12);
    assert_eq!(ws.history_availability(), (true, false));
    assert_eq!(x(&ws), expected);
    assert_eq!(
        ws.manual_keys(Property::X),
        [Key(0., 0., curve), Key(0.5, 8., Curve::Hold)]
    );
    assert!(ws.manual_keys(Property::Y).is_empty());
    assert!(ws.undo().unwrap());
    assert_eq!(
        ws.committed_graph().adjustment_bytes(),
        Some(before_delete.as_slice())
    );
    assert_eq!(ws.local_values().unwrap()[1], 2.);
    assert!(ws.redo().unwrap());
    assert_eq!(ws.local_values().unwrap()[1], 0.);
    assert_eq!(x(&ws), expected);
    assert_eq!(
        fs::read_to_string(source.join("graph-edits.json")).unwrap(),
        edits
    );
    assert_eq!(
        fs::read_to_string(source.join("graph.json")).unwrap(),
        SCENE
    );
}

#[test]
fn manual_key_edits_respect_lock_playback_and_comparison() {
    let graph = Graph::parse(SCENE.as_bytes())
        .unwrap()
        .with_adjustments(Some(EDITS.as_bytes()))
        .unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    ws.select_row(0);
    let delete = KeyEdit::Delete { time: 0. };
    ws.toggle_lock(0);
    assert!(ws.manual_keys(Property::X).is_empty());
    assert_eq!(
        ws.edit_key(Property::X, delete).unwrap_err().to_string(),
        "Select an unlocked layer to edit keys."
    );
    ws.toggle_lock(0);
    ws.select_row(0);
    ws.transport(Transport::Toggle, Duration::ZERO);
    assert_eq!(
        ws.edit_key(Property::X, delete).unwrap_err().to_string(),
        "Pause playback to edit."
    );
    ws.transport(Transport::Toggle, Duration::ZERO);
    ws.toggle_comparison().unwrap();
    assert!(ws.manual_keys(Property::X).is_empty());
    assert_eq!(
        ws.edit_key(Property::X, delete).unwrap_err().to_string(),
        "Switch to Edited to make adjustments."
    );
    assert_eq!(
        ws.committed_graph().adjustment_bytes(),
        graph.adjustment_bytes()
    );
    assert_eq!(ws.history_availability(), (false, false));
}
