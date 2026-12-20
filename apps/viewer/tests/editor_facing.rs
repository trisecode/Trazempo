#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;
#[allow(dead_code)]
#[path = "editor_characters/fixture.rs"]
mod fixture;

use fixture::{HEIGHT, WIDTH, pixels, scene, select};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    thread,
    time::{Duration, Instant},
};
use trazempo_pose::graph::{Direction, Facing, Support, Turn};
use workspace::{
    Workspace, editing::manual_keys::KeyEdit, project::OpenedProject, properties::Property,
};

const LEGACY: &str = r#"{ "version": 3, "nodes": [
    {"id":"courier","deltas": {"x": [[0, 3, "hold"]]}},
    {"id":"absent","deltas": {"y": [[0, 1, "hold"]]}}
]}"#;
const AUTHORED: &str = r#""facing":{"initial":"left","turns":[]},"#;
const MASKED: &str = r#"{"version":3,"nodes":[{"id":"courier","deltas":{},"facing":null}]}"#;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        Self(PathBuf::from(
            String::from_utf8(ok(Command::new("mktemp").arg("-d").output().unwrap()))
                .unwrap()
                .trim_end(),
        ))
    }

    fn project(&self, graph: &str, edits: &str) -> PathBuf {
        let path = self.0.join("scene");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("graph.json"), graph).unwrap();
        fs::write(path.join("graph-edits.json"), edits).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn ok(output: Output) -> Vec<u8> {
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    output.stdout
}

fn left() -> Facing {
    Facing {
        initial: Direction::Left,
        turns: vec![],
    }
}

fn cue(start: f64, duration: f64, support: Support) -> Turn {
    Turn { start, duration, support }
}

fn turn() -> Facing {
    Facing {
        initial: Direction::Right,
        turns: vec![cue(0.25, 0.5, Support::Near)],
    }
}

fn authored_scene() -> String {
    scene().replace(r#""id":"courier","#, &format!(r#""id":"courier",{AUTHORED}"#))
}

fn frame(ws: &mut Workspace<'_>, index: u32) -> Vec<u8> {
    ws.seek_frame(index);
    pixels(ws)
}

fn source_unchanged(source: &Path, graph: &str, edits: &str) {
    assert_eq!(fs::read(source.join("graph.json")).unwrap(), graph.as_bytes());
    assert_eq!(fs::read(source.join("graph-edits.json")).unwrap(), edits.as_bytes());
    assert_eq!(fs::read_dir(source).unwrap().count(), 2);
}

#[test]
fn direction_and_turn_timing_and_support_change_the_committed_preview_and_undo_as_one() {
    let graph = fixture::graph();
    let mut ws = Workspace::new(&graph).unwrap();
    let baseline = frame(&mut ws, 2);
    assert_eq!(ws.character_facing("courier"), None);
    assert!(!ws.set_character_facing("courier", None).unwrap());
    assert!(ws.set_character_facing("courier", Some(left())).unwrap());
    assert_eq!(ws.character_facing("courier"), Some(left()));
    assert_ne!(frame(&mut ws, 2), baseline);

    let initial_turn = turn();
    assert!(ws.set_character_facing("courier", Some(initial_turn.clone())).unwrap());
    let midpoint = frame(&mut ws, 2);
    let mut revised = initial_turn.clone();
    revised.turns[0] = cue(0.5, 1.5, Support::Far);
    assert!(ws.set_character_facing("courier", Some(revised.clone())).unwrap());
    assert_eq!(ws.character_facing("courier"), Some(revised.clone()));
    assert_eq!(ws.committed_graph().node("courier").unwrap().facing(), Some(&revised));
    assert_ne!(frame(&mut ws, 2), midpoint);
    assert!(ws.undo().unwrap());
    assert_eq!(ws.character_facing("courier"), Some(initial_turn));
    assert_eq!(frame(&mut ws, 2), midpoint);
    assert!(ws.redo().unwrap());
    assert_eq!(ws.character_facing("courier"), Some(revised));
}

#[test]
fn invalid_targets_and_turns_and_original_and_noops_do_not_change_history() {
    let scene = scene();
    let scratch = Scratch::new();
    let source = scratch.project(&scene, LEGACY);
    let project = OpenedProject::open(&source).unwrap();
    let mut ws = project.workspace().unwrap();
    assert!(ws.set_character_facing("courier", Some(left())).unwrap());
    assert!(ws.set_character_facing("courier", Some(turn())).unwrap());
    assert!(ws.undo().unwrap());
    let before = frame(&mut ws, 2);
    let sidecar = ws.committed_graph().adjustment_bytes().unwrap().to_vec();

    for id in ["", "Courier", "courier--hip", "courier--stray", "courier_extra", "stage"] {
        assert_eq!(ws.set_character_facing(id, Some(left())), Err("Choose a character instance ID.".into()));
        assert_eq!(ws.character_facing(id), None);
    }
    let bounds = "turn must have positive duration and fit in the scene";
    for (turns, error) in [
        (vec![cue(-0.25, 0.5, Support::Near)], bounds),
        (vec![cue(0.25, 0., Support::Near)], bounds),
        (vec![cue(0.25, f64::NAN, Support::Near)], bounds),
        (vec![cue(1.75, 0.5, Support::Far)], bounds),
        (vec![turn().turns[0].clone(); 2], "turns must be ordered and cannot overlap"),
        (vec![turn().turns[0].clone(); 257], "supports at most 256 turns"),
    ] {
        assert_eq!(
            ws.set_character_facing("courier", Some(Facing { initial: Direction::Left, turns })),
            Err(format!("node 'courier' facing {error}")),
        );
    }
    assert!(!ws.set_character_facing("courier", Some(left())).unwrap());
    ws.toggle_comparison().unwrap();
    assert_eq!(ws.character_facing("courier"), None);
    assert_eq!(ws.set_character_facing("courier", Some(turn())), Err("Switch to Edited to make adjustments.".into()));
    ws.toggle_comparison().unwrap();
    assert_eq!(ws.history_availability(), (true, true));
    assert_eq!(ws.committed_graph().adjustment_bytes(), Some(sidecar.as_slice()));
    assert_eq!(frame(&mut ws, 2), before);
    assert!(ws.redo().unwrap());
    assert_eq!(ws.character_facing("courier"), Some(turn()));
    assert!(ws.undo().unwrap());
    assert!(ws.undo().unwrap());
    assert_eq!(ws.committed_graph().adjustment_bytes(), Some(LEGACY.as_bytes()));
    assert!(!ws.undo().unwrap());
    source_unchanged(&source, &scene, LEGACY);
}

#[test]
fn copy_reopens_facing_and_both_history_directions_without_changing_manual_corrections() {
    let scene = authored_scene();
    let scratch = Scratch::new();
    let source = scratch.project(&scene, LEGACY);
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    assert_eq!(ws.character_facing("courier"), Some(left()));
    assert!(ws.set_character_facing("courier", None).unwrap());
    assert_eq!(ws.character_facing("courier"), None);
    assert!(ws.set_character_facing("courier", Some(turn())).unwrap());
    assert!(ws.undo().unwrap());
    let committed = frame(&mut ws, 2);
    ws.toggle_comparison().unwrap();
    assert_eq!(ws.character_facing("courier"), Some(left()));
    let copy = opened.save_copy(&ws).unwrap();
    assert_eq!(fs::read(copy.join("graph.json")).unwrap(), scene.as_bytes());
    let reopened = OpenedProject::open(&copy).unwrap();
    let mut ws = reopened.workspace().unwrap();
    assert_eq!(ws.character_facing("courier"), None);
    assert_eq!(frame(&mut ws, 2), committed);
    assert_eq!(ws.history_availability(), (true, true));
    assert_eq!(
        reopened.graph().warnings().collect::<Vec<_>>(),
        ["graph edit targets missing node 'absent'"]
    );
    let adjustments = ws.committed_graph().adjustment_bytes().unwrap();
    let original_delta = br#"{"x": [[0, 3, "hold"]]}"#;
    assert!(adjustments.windows(original_delta.len()).any(|window| window == original_delta));
    assert!(ws.undo().unwrap());
    assert_eq!(ws.character_facing("courier"), Some(left()));
    assert_eq!(ws.committed_graph().adjustment_bytes(), Some(LEGACY.as_bytes()));
    assert!(ws.redo().unwrap());
    assert_eq!(ws.character_facing("courier"), None);
    assert!(ws.redo().unwrap());
    assert_eq!(ws.character_facing("courier"), Some(turn()));

    // Ordinary motion-key history on the same node still works after a facing edit.
    select(&mut ws, "courier");
    assert_eq!(ws.local_values().unwrap()[0], 19.);
    assert!(ws.edit_value(Property::X, "22").unwrap());
    assert_eq!(ws.local_values().unwrap()[0], 22.);
    assert_eq!(ws.character_facing("courier"), Some(turn()));
    assert!(ws.undo().unwrap());
    assert_eq!(ws.local_values().unwrap()[0], 19.);
    assert!(ws.edit_key(Property::X, KeyEdit::Delete { time: 0. }).unwrap());
    assert!(ws.manual_keys(Property::X).is_empty());
    assert_eq!(ws.local_values().unwrap()[0], 16.);
    assert_eq!(ws.character_facing("courier"), Some(turn()));
    source_unchanged(&source, &scene, LEGACY);
}

#[test]
fn silent_export_uses_the_committed_facing_and_corrections_not_original() {
    let scene = scene();
    let scratch = Scratch::new();
    let source = scratch.project(&scene, LEGACY);
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    assert!(ws.set_character_facing("courier", Some(turn())).unwrap());
    let expected = (0..8).flat_map(|i| frame(&mut ws, i)).collect::<Vec<_>>();
    ws.toggle_comparison().unwrap();
    assert_ne!(frame(&mut ws, 2), expected[2 * WIDTH * HEIGHT * 4..3 * WIDTH * HEIGHT * 4]);
    let mut job = opened.start_silent_export(&ws).unwrap();
    let start = Instant::now();
    let media = loop {
        if let Some(result) = job.poll() { break result.unwrap(); }
        assert!(start.elapsed() < Duration::from_secs(20), "silent export timed out");
        thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(job.progress(), (8, 8));
    assert!(media.join("graph.mp4").metadata().unwrap().len() > 0);
    assert!(!media.join("mix.wav").exists());
    let pngs = ok(Command::new("ffmpeg")
        .current_dir(&media)
        .args(["-nostdin", "-v", "error", "-start_number", "0", "-i", "frames/%03d.png"])
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])
        .output()
        .unwrap());
    let premultiplied = pngs.chunks_exact(4).flat_map(|p| {
        let premul = |i: usize| ((u16::from(p[i]) * u16::from(p[3]) + 127) / 255) as u8;
        [premul(0), premul(1), premul(2), p[3]]
    }).collect::<Vec<_>>();
    assert_eq!(premultiplied, expected);
    source_unchanged(&source, &scene, LEGACY);
}

#[test]
fn opening_a_facing_override_can_mask_authored_direction_without_touching_the_template() {
    let scene = authored_scene();
    let scratch = Scratch::new();
    let source = scratch.project(&scene, MASKED);
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    assert_eq!(ws.character_facing("courier"), None);
    ws.toggle_comparison().unwrap();
    assert_eq!(ws.character_facing("courier"), Some(left()));
    source_unchanged(&source, &scene, MASKED);
}
