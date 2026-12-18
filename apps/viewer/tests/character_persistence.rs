//! End-to-end graph v3 round trip through the Python SDK and native Workspace.
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};
use trazempo_pose::graph::Graph;
use workspace::{
    Workspace, characters::CharacterScope, project::OpenedProject, properties::Property,
};

const SCENE: &str = "graph.json";
const EDITS: &str = "graph-edits.json";
const HISTORY: &str = "editor-history.bin";
const COAT: &str = "courier--coat";
const HAND: &str = "courier--near_hand";
const MISSING: &str = "graph edit targets missing node 'courier--pocket-stitch'";

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let temp = env::temp_dir();
        let output = Command::new("mktemp")
            .args(["-d", "trazempo-persistence.XXXXXXXX"])
            .current_dir(&temp)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let directory = String::from_utf8(output.stdout).unwrap();
        Self(temp.join(directory.trim_end()).canonicalize().unwrap())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("remove private persistence test scratch");
    }
}

fn python(step: &str, path: &Path) {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo = manifest.parent().unwrap().parent().unwrap();
    let pythonpath = env::join_paths([repo.join("sdk/python"), repo.join("examples")]).unwrap();
    let output = Command::new("python3")
        .arg("-B")
        .arg(manifest.join("tests/character_persistence/prove.py"))
        .arg(step)
        .arg(path)
        .env("PYTHONPATH", pythonpath)
        .current_dir(path)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        output.status.success(),
        "Python {step}: {}\n{stdout}{stderr}",
        output.status
    );
    assert_eq!(stderr, "", "Python {step}");
    print!("{stdout}");
}

fn select(ws: &mut Workspace<'_>, id: &str) {
    let row = ws
        .layers()
        .iter()
        .position(|(name, _)| *name == id)
        .unwrap_or_else(|| panic!("no layer {id}"));
    ws.select_row(row);
    assert_eq!(ws.selected_id(), Some(id));
}

fn character(ws: &mut Workspace<'_>, id: &str) -> (f64, f64, Option<bool>) {
    select(ws, id);
    let selected = ws.character_selection().unwrap();
    assert_eq!(selected.root_id, id.split_once("--").unwrap().0);
    (
        selected.head_scale,
        selected.torso_scale,
        selected.pocket_visible,
    )
}

fn rotation(ws: &mut Workspace<'_>, id: &str) -> f64 {
    select(ws, id);
    ws.local_values().unwrap()[2]
}

fn pixels(ws: &Workspace<'_>) -> Vec<u8> {
    let c = ws.current_graph().canvas();
    let mut rgba = vec![0; c.width as usize * c.height as usize * 4];
    ws.render_layers(&mut rgba).unwrap();
    rgba
}

fn witness_unchanged(base: &Graph, edited: &Graph) {
    for frame in 0..(base.duration() * f64::from(base.fps())) as u32 {
        let seconds = f64::from(frame) / f64::from(base.fps());
        let witness = |graph: &Graph| {
            graph
                .sample(seconds)
                .unwrap()
                .into_iter()
                .filter(|n| n.node.id() == "witness" || n.node.id().starts_with("witness--"))
                .map(|n| (n.node.id().to_owned(), n.world_transform, n.world_opacity))
                .collect::<Vec<_>>()
        };
        let original = witness(base);
        assert!(original.len() > 20);
        assert_eq!(witness(edited), original, "witness frame {frame}");
    }
}

fn save_and_reopen(root: &Path) -> (Vec<u8>, Vec<u8>) {
    let source = root.join("source");
    let scene = fs::read(source.join(SCENE)).unwrap();
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    assert_eq!(ws.preview.frame_count(), 8);
    assert_eq!(character(&mut ws, COAT), (1., 1., Some(true)));
    assert_eq!(rotation(&mut ws, HAND), 20.);
    let pose = ws.capture_character_pose().unwrap();

    ws.seek_frame(2);
    assert_eq!(rotation(&mut ws, HAND), 60.);
    let original = pixels(&ws);
    select(&mut ws, COAT);
    assert!(ws.set_character_proportions(Some(1.25), Some(1.125)).unwrap());
    ws.seek_frame(6);
    assert!(ws.set_character_proportions(Some(1.125), None).unwrap());
    ws.seek_frame(2);
    assert!(ws.set_character_pocket_visible(false).unwrap());
    assert!(ws.apply_character_pose(&pose).unwrap());
    assert_eq!(rotation(&mut ws, HAND), 20.);
    assert_eq!(rotation(&mut ws, "courier--torso"), 0.);
    select(&mut ws, COAT);
    assert!(ws.set_character_pocket_visible(true).unwrap());
    assert!(ws.undo().unwrap()); // Persist non-empty Undo and Redo stacks.
    assert_eq!(ws.history_availability(), (true, true));
    let edited = pixels(&ws);
    assert!(edited != original);
    witness_unchanged(opened.graph(), ws.committed_graph());

    ws.toggle_comparison().unwrap();
    assert_eq!(character(&mut ws, COAT), (1., 1., Some(true)));
    assert_eq!(
        ws.character_selection().unwrap().scope,
        CharacterScope::ReadOnlyTemplate
    );
    assert!(pixels(&ws) == original);
    // Save Copy must use committed edits even while showing Original.
    let saved = opened.save_copy(&ws).unwrap();
    assert_eq!(saved, root.join("source-edited"));
    assert_eq!(fs::read(saved.join(SCENE)).unwrap(), scene);
    assert_eq!(fs::read(source.join(SCENE)).unwrap(), scene);
    assert!(!source.join(EDITS).exists() && !source.join(HISTORY).exists());
    let sidecar = fs::read(saved.join(EDITS)).unwrap();
    let history = fs::read(saved.join(HISTORY)).unwrap();

    let reopened = OpenedProject::open(&saved).unwrap();
    let mut ws = reopened.workspace().unwrap();
    assert_eq!((ws.preview.frame(), ws.selected_id()), (0, None));
    assert_eq!(ws.history_availability(), (true, true));
    ws.seek_frame(2);
    assert_eq!(character(&mut ws, COAT), (1.25, 1.125, Some(false)));
    assert_eq!(character(&mut ws, "witness--coat"), (1., 1., Some(true)));
    assert!(pixels(&ws) == edited);
    assert!(ws.redo().unwrap());
    assert_eq!(character(&mut ws, COAT), (1.25, 1.125, Some(true)));
    assert!(ws.undo().unwrap());
    assert!(ws.undo().unwrap()); // One undo restores both pose channels, not the pocket/scales.
    assert_eq!(rotation(&mut ws, HAND), 60.);
    assert_eq!(rotation(&mut ws, "courier--torso"), 8.);
    assert_eq!(character(&mut ws, COAT), (1.25, 1.125, Some(false)));
    assert!(ws.redo().unwrap());
    assert!(pixels(&ws) == edited);
    println!("Save Copy/reopen: source and generated graph bytes identical; committed pixels and both history directions restored");
    (sidecar, history)
}

fn check_regeneration(root: &Path, sidecar: &[u8], old_history: &[u8]) {
    let fresh = OpenedProject::open(&root.join("fresh")).unwrap();
    let path = root.join("regenerated");
    let regen = OpenedProject::open(&path).unwrap();
    assert_eq!(regen.graph().adjustment_bytes(), Some(sidecar));
    assert_eq!(regen.graph().warnings().count(), 0);
    assert!(!path.join(HISTORY).exists());
    witness_unchanged(fresh.graph(), regen.graph());
    let mut ws = regen.workspace().unwrap();
    assert_eq!(ws.preview.frame_count(), 12);
    assert_eq!(ws.history_availability(), (false, false));
    for (frame, scale) in [(3, 1.25), (6, 1.1875), (9, 1.125)] {
        ws.seek_frame(frame);
        assert_eq!(character(&mut ws, COAT), (scale, 1.125, Some(false)));
    }
    select(&mut ws, "courier--head");
    let keys: Vec<_> = ws.manual_keys(Property::Scale).iter().map(|k| (k.0, k.1)).collect();
    assert_eq!(keys, [(0.25, 0.25), (0.75, 0.125)]);
    ws.seek_frame(3);
    assert_eq!(rotation(&mut ws, HAND), 30.); // New 70° base + saved −40°.
    select(&mut ws, HAND);
    let keys: Vec<_> = ws
        .manual_keys(Property::Rotation)
        .iter()
        .map(|k| (k.0, k.1))
        .collect();
    assert_eq!(keys, [(0.25, -40.)]);
    let edited = pixels(&ws);
    ws.toggle_comparison().unwrap();
    assert_eq!(rotation(&mut ws, HAND), 70.);
    assert_eq!(character(&mut ws, COAT), (1., 1., Some(true)));
    assert!(pixels(&ws) != edited);

    // Inject a known-good but nonmatching envelope without changing either authoritative file.
    let history_path = path.join(HISTORY);
    fs::write(&history_path, old_history).unwrap();
    let stale = OpenedProject::open(&path).unwrap();
    let mut ws = stale.workspace().unwrap();
    ws.seek_frame(3);
    assert_eq!(ws.history_availability(), (false, false));
    assert!(!ws.undo().unwrap() && !ws.redo().unwrap());
    assert!(pixels(&ws) == edited);
    assert_eq!(fs::read(history_path).unwrap(), old_history);
    assert_eq!(stale.graph().adjustment_bytes(), Some(sidecar));
    println!("Regeneration: scales keyed at 0.25/0.75 (frames 3/9); 70° − 40° = 30°; stale Undo and Redo ignored");

    let missing = OpenedProject::open(&root.join("missing")).unwrap();
    assert_eq!(missing.graph().warnings().collect::<Vec<_>>(), [MISSING]);
    assert_eq!(missing.graph().adjustment_bytes(), Some(sidecar));
    let mut ws = missing.workspace().unwrap();
    ws.seek_frame(3);
    assert_eq!(character(&mut ws, COAT), (1.25, 1.125, None));
    assert_eq!(rotation(&mut ws, HAND), 30.);
    let before = pixels(&ws);
    let error = ws.set_character_pocket_visible(true).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Character 'courier' is missing control 'pocket-stitch'."
    );
    assert_eq!(ws.committed_graph().adjustment_bytes(), Some(sidecar));
    assert_eq!(ws.history_availability(), (false, false));
    assert!(pixels(&ws) == before);
    println!("Missing control: native warning names the orphan; pocket edit rejected atomically; other overrides active");
}

#[test]
fn sdk_pair_survives_native_save_reopen_and_regeneration() {
    let scratch = Scratch::new();
    python("generate", &scratch.0);
    let (edits, history) = save_and_reopen(&scratch.0);
    python("regenerate", &scratch.0);
    check_regeneration(&scratch.0, &edits, &history);
    python("render", &scratch.0);
}
