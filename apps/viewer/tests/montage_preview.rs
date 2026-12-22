#[path = "../src/bin/trazempo-editor/montage/preview.rs"]
mod preview;
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/montage/ui/controller.rs"]
mod controller;
#[path = "../src/bin/trazempo-editor/montage/ui/navigation.rs"]
mod navigation;

use controller::{Controller, Edit};
use std::{fs, path::PathBuf};
use trazempo_pose::{graph::Graph, sequence::{Exposure, Sequence, SequenceError}};

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn preview_uses_saved_adjustments_and_both_local_exposures() {
    let root = std::env::temp_dir().join(format!("montage-preview-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let _fixture = Fixture(root.clone());
    let scene = r#"{"version":3,"canvas":{"width":4,"height":4},"duration":1,"fps":8,
        "nodes":[{"id":"box","parent":null,"order":0,
        "motion":{"x":[[0,0,"hold"],[0.5,2,"hold"]]},
        "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[1,1]},"fill":[255,0,0,255]}}]}"#;
    let edits = r#"{"version":3,"nodes":[{"id":"box","deltas":{"y":[[0,1,"hold"]]}}]}"#;
    for name in ["a", "b"] {
        let dir = root.join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("graph.json"), scene).unwrap();
    }
    fs::write(root.join("a/graph-edits.json"), edits).unwrap();
    fs::write(root.join("sequence.json"), r#"{"version":1,"canvas":{"width":4,"height":4},"fps":8,"shots":[
        {"id":"first","project":"a","in_frame":3,"out_frame":8},
        {"id":"next","project":"b","in_frame":0,"out_frame":4,"transition":{"kind":"dissolve","frames":3}}]}"#).unwrap();
    let sequence = Sequence::open(&root).unwrap();
    preview::preflight(&sequence, false, || Ok(())).unwrap();
    let mut renderer = preview::Renderer::new();
    for (frame, pixels) in [
        (0, vec![(4, 255)]),
        (1, vec![(6, 255)]),
        (3, vec![(0, 128), (6, 128)]),
        (5, vec![(0, 255)]),
        (0, vec![(4, 255)]),
    ] {
        let mut expected = vec![0; 64];
        for (index, alpha) in pixels {
            expected[index * 4..index * 4 + 4].copy_from_slice(&[alpha, 0, 0, alpha]);
        }
        assert_eq!(renderer.render(&sequence, frame).unwrap(), expected);
        assert_eq!(
            preview::render(&sequence, frame).unwrap(),
            expected,
            "frame {frame}"
        );
    }
    assert!(preview::render(&sequence, 6).is_err());
    assert!(renderer.render(&sequence, 6).is_err());
    fs::remove_file(root.join("b/graph.json")).unwrap();
    assert!(preview::Renderer::new().render(&sequence, 3).is_err());
    assert_eq!(
        fs::read_to_string(root.join("a/graph-edits.json")).unwrap(),
        edits
    );
}

const ORIGINAL: &str = r#"{"version":3,"canvas":{"width":4,"height":4},"duration":1,"fps":8,
    "nodes":[{"id":"box","parent":null,"order":0,
    "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[1,1]},"fill":[255,0,0,255]}}]}"#;
const CORRECTED: &str = r#"{"version":3,"nodes":[{"id":"box","deltas":{"y":[[0,1,"hold"]]}}]}"#;
const MANIFEST: &str = r#"{"version":1,"canvas":{"width":4,"height":4},"fps":8,"shots":[
    {"id":"lead","project":"original","in_frame":0,"out_frame":4},
    {"id":"welcome","project":"original","in_frame":2,"out_frame":7,"transition":{"kind":"dissolve","frames":3}}]}"#;

fn replacement_fixture(case: &str) -> (Fixture, PathBuf) {
    let scratch = std::env::temp_dir().join(format!("montage-{case}-{}", std::process::id()));
    fs::create_dir(&scratch).unwrap();
    let fixture = Fixture(scratch.clone());
    let root = scratch.join("montage");
    for name in ["original", "original-edited"] {
        fs::create_dir_all(root.join(name)).unwrap();
        let graph = if name == "original" {
            ORIGINAL.to_owned()
        } else {
            ORIGINAL.replace("\"duration\":1", "\"duration\":0.875")
        };
        fs::write(root.join(name).join("graph.json"), graph).unwrap();
    }
    fs::write(root.join("original-edited/graph-edits.json"), CORRECTED).unwrap();
    fs::write(root.join("sequence.json"), MANIFEST).unwrap();
    (fixture, root.canonicalize().unwrap())
}

#[test]
fn replace_source_preserves_exposures_and_replays_through_history_and_save_copy() {
    let (_fixture, root) = replacement_fixture("replace");
    let mut session = Controller::open(&root).unwrap();
    session.select(1);
    session.seek(5);
    let original = session.sequence().clone();
    let before = session.save().unwrap();
    assert_eq!(Sequence::open(&before).unwrap().shots()[1].project_dir(), before.join("original"));
    assert!(!before.join("original-edited").exists());

    let check = |s: &Sequence, project: &std::path::Path, pixel: usize| {
        let shot = &s.shots()[1];
        assert_eq!(shot.project_dir(), project);
        let previous = &original.shots()[1];
        assert_eq!((shot.id(), shot.in_frame(), shot.out_frame(), shot.transition()),
                   (previous.id(), 2, 7, previous.transition()));
        let clock = s.clock();
        assert_eq!((s.canvas(), s.fps(), clock.frame_count()), (original.canvas(), 8, 6));
        for (global, local) in [(4, 5), (5, 6)] {
            assert_eq!(clock.resolve(global), Some(Exposure { shot_index: 1, local_frame: local }));
            let mut expected = vec![0; 64];
            expected[pixel..pixel + 4].copy_from_slice(&[255, 0, 0, 255]);
            assert_eq!(preview::render(s, global).unwrap(), expected);
        }
        assert_eq!(preview::render(s, 0).unwrap(), preview::render(&original, 0).unwrap());
    };
    check(session.sequence(), &root.join("original"), 0);
    let replacement = root.join("original-edited");
    assert!(session.edit(Edit::ReplaceSource(replacement.to_str().unwrap().into())).unwrap());
    assert_eq!((session.selected, session.global, session.dirty()), (1, 5, true));
    check(session.sequence(), &replacement, 16);
    assert_eq!(
        session.edit(Edit::Trim(2, 8)).unwrap_err(),
        "shot \"welcome\": expected 0 <= in_frame < out_frame <= 7"
    );
    assert!(session.edit(Edit::Undo).unwrap());
    assert_eq!((session.selected, session.global, session.dirty()), (1, 5, false));
    check(session.sequence(), &root.join("original"), 0);
    assert!(session.edit(Edit::Redo).unwrap());
    assert_eq!((session.selected, session.global, session.dirty()), (1, 5, true));
    check(session.sequence(), &replacement, 16);
    let saved = session.save().unwrap();
    assert!(!session.dirty());
    assert_eq!((session.selected, session.global), (1, 5));
    check(&Sequence::open(&saved).unwrap(), &saved.join("original-edited"), 16);
    assert_eq!(fs::read_to_string(root.join("sequence.json")).unwrap(), MANIFEST);
    assert_eq!(fs::read_to_string(root.join("original/graph.json")).unwrap(), ORIGINAL);
    assert_eq!(fs::read_to_string(replacement.join("graph-edits.json")).unwrap(), CORRECTED);
}

#[test]
fn invalid_replacement_and_current_source_leave_history_and_project_unchanged() {
    use std::os::unix::fs::symlink;
    let (fixture, root) = replacement_fixture("refuse");
    for (name, graph) in [
        ("fps", ORIGINAL.replace("\"fps\":8", "\"fps\":6")),
        ("canvas", ORIGINAL.replace("\"width\":4", "\"width\":6")),
        ("short", ORIGINAL.replace("\"duration\":1", "\"duration\":0.75")),
        ("bad-graph", "{".into()),
    ] {
        fs::create_dir(root.join(name)).unwrap();
        fs::write(root.join(name).join("graph.json"), graph).unwrap();
    }
    symlink(root.join("original-edited"), root.join("linked")).unwrap();
    symlink(root.join("original/graph.json"), root.join("original-edited/contacts.json")).unwrap();
    let mut session = Controller::open(&root).unwrap();
    session.select(1);
    session.seek(5);
    assert!(session.edit(Edit::Trim(2, 8)).unwrap());
    assert!(session.edit(Edit::Undo).unwrap());
    for (project, expected) in [
        ("fps", "shot \"welcome\": fps mismatch".into()),
        ("canvas", "shot \"welcome\": canvas mismatch".into()),
        ("short", "shot \"welcome\": expected 0 <= in_frame < out_frame <= 6".into()),
        ("bad-graph", SequenceError::Graph {
            project: root.join("bad-graph"),
            source: Graph::load(&root.join("bad-graph")).err().unwrap(),
        }.to_string()),
        ("../original", "shot \"welcome\": invalid project path \"../original\"".into()),
        ("./original", "shot \"welcome\": invalid project path \"./original\"".into()),
        ("linked", format!("expected real project directory: {}", root.join("linked").display())),
        ("original-edited", format!("expected a regular file: {}", root.join("original-edited/contacts.json").display())),
        (fixture.0.to_str().unwrap(), "Choose a source directory inside the montage folder.".into()),
    ] {
        let actual = session.edit(Edit::ReplaceSource(project.into())).unwrap_err();
        assert_eq!(actual, expected, "{project}");
        assert_eq!((session.selected, session.global, session.dirty()), (1, 5, false));
        assert_eq!(session.sequence().shots()[1].project_dir(), root.join("original"));
        assert_eq!(session.sequence().shots()[1].out_frame(), 7);
    }
    assert!(!session.edit(Edit::ReplaceSource("original".into())).unwrap());
    assert!(!session.edit(Edit::Undo).unwrap());
    assert!(session.edit(Edit::Redo).unwrap());
    assert_eq!(session.sequence().shots()[1].out_frame(), 8);
    assert!(!session.edit(Edit::Redo).unwrap());
    assert!(session.edit(Edit::Transition(None)).unwrap());
    assert!(session.edit(Edit::Move(-1)).unwrap());
    assert_eq!((session.selected, session.sequence().shots()[0].id()), (0, "welcome"));
    assert_eq!(session.sequence().shots()[0].transition(), None);
    assert_eq!(fs::read_to_string(root.join("sequence.json")).unwrap(), MANIFEST);
    assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), 1);
}

#[test]
fn editor_routes_invalid_sequence_before_starting_appkit() {
    let root = std::env::temp_dir().join(format!("montage-open-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let _fixture = Fixture(root.clone());
    let manifest = root.join("sequence.json");
    fs::write(&manifest, "{").unwrap();
    let expected = Sequence::open(&root).unwrap_err().to_string();
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_trazempo-editor"))
        .arg(&root)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert_eq!(result.stdout, b"");
    assert_eq!(
        String::from_utf8(result.stderr).unwrap(),
        format!("error: {expected}\n")
    );
    assert_eq!(fs::read_to_string(manifest).unwrap(), "{");
    assert_eq!(fs::read_dir(root).unwrap().count(), 1);
}
