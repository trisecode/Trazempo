#![cfg(feature = "persistence")]

use serde_json::json;
use std::{
    fs, io,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use trazempo_pose::sequence::{Composition, Exposure, Sequence, SequenceEditor, Transition, TransitionKind};

const GRAPH: &str = r#"{"version":3,"canvas":{"width":8,"height":4},"duration":1.0,"fps":24,"nodes":[]}"#;
const DISSOLVE: Transition = Transition { kind: TransitionKind::Dissolve, frames: 4 };
const FADE: Transition = Transition { kind: TransitionKind::FadeBlack, frames: 3 };

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!("trazempo-sequence-edit-{}-{id}", std::process::id()));
            match fs::create_dir(&root) {
                Ok(()) => break Self(root),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test project: {e}"),
            }
        };
        fs::create_dir(root.0.join("a")).unwrap();
        fs::write(root.0.join("a/graph.json"), GRAPH).unwrap();
        fs::write(root.0.join("sequence.json"), json!({
            "version": 1, "canvas": {"width": 8, "height": 4}, "fps": 24,
            "shots": [
                {"id": "a", "project": "a", "in_frame": 0, "out_frame": 5},
                {"id": "b", "project": "a", "in_frame": 2, "out_frame": 10,
                 "transition": {"kind": "dissolve", "frames": 4}},
                {"id": "c", "project": "a", "in_frame": 4, "out_frame": 13},
                {"id": "d", "project": "a", "in_frame": 8, "out_frame": 10}
            ]
        }).to_string()).unwrap();
        root
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn timeline(sequence: &Sequence) -> Vec<(&str, u32, u32, Option<Transition>)> {
    sequence.shots().iter().map(|s| (s.id(), s.in_frame(), s.out_frame(), s.transition())).collect()
}

#[test]
fn moves_trim_and_incoming_transition_are_reversible_and_use_the_new_clock() {
    let project = Project::new();
    let manifest = fs::read(project.0.join("sequence.json")).unwrap();
    let mut editor = SequenceEditor::open(&project.0).unwrap();
    assert_eq!(editor.root(), project.0.canonicalize().unwrap());
    let snapshot = editor.sequence().clone();
    assert_eq!(snapshot.clock().frame_count(), 20);
    assert!(!editor.undo());
    assert!(!editor.redo());

    editor.move_shot(2, 0).unwrap();
    assert_eq!(timeline(editor.sequence()), [
        ("c", 4, 13, None), ("a", 0, 5, None), ("b", 2, 10, Some(DISSOLVE)), ("d", 8, 10, None),
    ]);
    editor.trim(0, 12, 24).unwrap();
    editor.set_transition(1, Some(FADE)).unwrap_err(); // 3 + 4 cannot fit in a's five frames.
    editor.set_transition(2, None).unwrap();
    editor.set_transition(1, Some(FADE)).unwrap();
    let clock = editor.sequence().clock();
    assert_eq!(clock.frame_count(), 24);
    assert_eq!(clock.resolve(0), Some(Exposure { shot_index: 0, local_frame: 12 }));
    let Some(Composition::Blend(blend)) = clock.composition(10) else { panic!("expected overlap") };
    assert_eq!(blend.transition(), FADE);
    assert_eq!(blend.offset(), 1);
    assert_eq!(blend.outgoing, Exposure { shot_index: 0, local_frame: 22 });
    assert_eq!(blend.incoming, Exposure { shot_index: 1, local_frame: 1 });
    assert_eq!(clock.resolve(23), Some(Exposure { shot_index: 3, local_frame: 9 }));
    assert_eq!(clock.composition(24), None);

    let after = editor.sequence().clone();
    for _ in 0..4 { assert!(editor.undo()); }
    assert!(!editor.undo());
    assert_eq!(timeline(editor.sequence()), timeline(&snapshot));
    for _ in 0..4 { assert!(editor.redo()); }
    assert!(!editor.redo());
    assert_eq!(timeline(editor.sequence()), timeline(&after));
    assert_eq!(timeline(&snapshot), timeline(&Sequence::open(&project.0).unwrap()));
    assert_eq!(fs::read(project.0.join("sequence.json")).unwrap(), manifest);
    assert_eq!(fs::read_to_string(project.0.join("a/graph.json")).unwrap(), GRAPH);
}

#[test]
fn rejection_and_no_ops_do_not_change_snapshot_or_history() {
    let project = Project::new();
    let manifest = fs::read(project.0.join("sequence.json")).unwrap();
    let mut editor = SequenceEditor::open(&project.0).unwrap();
    let before = editor.sequence().clone();
    editor.trim(3, 8, 11).unwrap();
    assert!(editor.undo());

    for (result, expected) in [
        (editor.move_shot(4, 0), "shot index 4 out of bounds"),
        (editor.move_shot(0, 4), "shot index 4 out of bounds"),
        (editor.move_shot(1, 0), "first shot cannot have an incoming transition"),
        (editor.move_shot(3, 1), "exceed 2 trimmed frames"),
        (editor.trim(4, 0, 1), "shot index 4 out of bounds"),
        (editor.trim(0, 1, 1), "out_frame <= 24"),
        (editor.trim(0, 0, 25), "out_frame <= 24"),
        (editor.trim(1, 2, 5), "exceed 3 trimmed frames"),
        (editor.set_transition(4, None), "shot index 4 out of bounds"),
        (editor.set_transition(0, Some(FADE)), "first shot cannot have an incoming transition"),
        (editor.set_transition(1, Some(Transition { frames: 2, ..DISSOLVE })), "requires at least 3 frames"),
        (editor.set_transition(1, Some(Transition { frames: 4, ..FADE })), "requires an odd frame count"),
        (editor.set_transition(3, Some(FADE)), "exceed 2 trimmed frames"),
    ] {
        let message = result.unwrap_err().to_string();
        assert!(message.contains(expected), "expected {expected:?}, got {message:?}");
    }
    editor.move_shot(1, 1).unwrap();
    editor.trim(1, 2, 10).unwrap();
    editor.set_transition(1, Some(DISSOLVE)).unwrap();
    assert_eq!(timeline(editor.sequence()), timeline(&before));
    assert!(!editor.undo());
    assert!(editor.redo());
    assert_eq!(editor.sequence().shots()[3].out_frame(), 11);
    assert!(!editor.redo());
    assert_eq!(fs::read(project.0.join("sequence.json")).unwrap(), manifest);
    assert_eq!(fs::read_to_string(project.0.join("a/graph.json")).unwrap(), GRAPH);
}

#[test]
fn keeps_only_the_latest_32_edits_and_discards_redo_on_a_new_edit() {
    let project = Project::new();
    let mut editor = SequenceEditor::open(&project.0).unwrap();
    for step in 0..40 {
        let (start, end) = if step % 2 == 0 { (0, 5) } else { (1, 6) };
        editor.trim(3, start, end).unwrap();
    }
    for _ in 0..32 { assert!(editor.undo()); }
    assert!(!editor.undo());
    assert_eq!(timeline(editor.sequence())[3], ("d", 1, 6, None));
    assert!(editor.redo());
    assert_eq!(timeline(editor.sequence())[3], ("d", 0, 5, None));
    editor.trim(3, 7, 10).unwrap();
    assert!(!editor.redo());
    assert!(editor.undo());
    assert_eq!(timeline(editor.sequence())[3], ("d", 0, 5, None));
    assert!(editor.redo());
    assert_eq!(timeline(editor.sequence())[3], ("d", 7, 10, None));
}
