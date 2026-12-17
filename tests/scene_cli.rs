#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use trazempo_pose::{Joint, Point, Project};

const HELP: &str = "Usage: pose [save DIR | load DIR | --help]\n\nNo arguments  Print the built-in greeting SVG.\nsave DIR      Save scene.json and edits.json in a new directory.\nload DIR      Print the saved greeting SVG; missing edits.json means no edits.\n";
const BAD_ARGS: &str = "error: expected save DIR, load DIR, or --help\n";

type Snapshot = Vec<(PathBuf, Vec<u8>)>;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "trazempo-{}-{nonce}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn run(args: &[&str]) -> Output {
    let scratch = Scratch::new();
    let output = Command::new(env!("CARGO_BIN_EXE_pose"))
        .current_dir(&scratch.0)
        .args(args)
        .output()
        .unwrap();
    assert!(fs::read_dir(&scratch.0).unwrap().next().is_none());
    output
}

fn in_dir(command: &str, dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pose"))
        .arg(command)
        .arg(dir)
        .output()
        .unwrap()
}

fn success(output: Output) -> Vec<u8> {
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stderr, b"");
    output.stdout
}

fn assert_rejected(output: Output, error: &str) {
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert_eq!(output.stderr, error.as_bytes());
}

fn snapshot(dir: &Path) -> Snapshot {
    let mut files: Snapshot = fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (entry.file_name().into(), fs::read(entry.path()).unwrap())
        })
        .collect();
    files.sort();
    files
}

fn write_json(dir: &Path, name: &str, value: &Value) {
    fs::write(dir.join(name), serde_json::to_vec(value).unwrap()).unwrap();
}

#[test]
fn help_and_argument_errors() {
    assert_eq!(success(run(&["--help"])), HELP.as_bytes());
    for args in [
        &["surprise"][..],
        &["save"],
        &["load"],
        &["--help", "extra"],
        &["save", "a", "b"],
    ] {
        assert_rejected(run(args), BAD_ARGS);
    }
}

#[test]
fn greeting_round_trips_and_existing_directories_are_never_overwritten() {
    let scratch = Scratch::new();
    let dir = scratch.0.join("new project");
    assert_eq!(success(in_dir("save", &dir)), b"");
    let saved = snapshot(&dir);
    assert_eq!(
        saved
            .iter()
            .map(|(path, _)| path.as_path())
            .collect::<Vec<_>>(),
        [Path::new("edits.json"), Path::new("scene.json")]
    );
    assert_eq!(success(in_dir("load", &dir)), success(run(&[])));
    assert_rejected(
        in_dir("save", &dir),
        "error: save directory already exists\n",
    );
    assert_eq!(snapshot(&dir), saved);

    let empty = scratch.0.join("existing-empty");
    fs::create_dir(&empty).unwrap();
    assert_rejected(
        in_dir("save", &empty),
        "error: save directory already exists\n",
    );
    assert!(snapshot(&empty).is_empty());
}

fn svg(dir: &Path) -> String {
    let before = snapshot(dir);
    let svg = String::from_utf8(success(in_dir("load", dir))).unwrap();
    assert_eq!(snapshot(dir), before);
    svg
}

fn animations(svg: &str) -> Vec<&str> {
    svg.lines()
        .filter(|line| line.contains("<animateTransform "))
        .collect()
}

#[test]
fn saved_duration_retimes_the_same_midpoint_correction() {
    let scratch = Scratch::new();
    let dir = scratch.0.join("project");
    assert_eq!(success(in_dir("save", &dir)), b"");
    let default = svg(&dir);
    let path = dir.join("scene.json");
    let mut scene: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    scene["duration"] = json!(4.0);
    write_json(&dir, "scene.json", &scene);
    let retimed = svg(&dir);
    assert_eq!(retimed, default.replace("4s", "8s").replace("2s", "4s"));
    let retimed = animations(&retimed);
    assert!(retimed[2].contains("values=\"-8;13;-7;14;-8\""));
    assert!(retimed[5].contains("values=\"-8;13;3;23;3.5;14;-8\""));
}

#[test]
fn edits_can_be_changed_ignored_or_removed_without_changing_the_scene() {
    let scratch = Scratch::new();
    let dir = scratch.0.join("project");
    assert_eq!(success(in_dir("save", &dir)), b"");
    let scene = fs::read(dir.join("scene.json")).unwrap();
    let path = dir.join("edits.json");
    let mut edits: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    edits[0]["rotation"][1][1] = json!(15.0);
    write_json(&dir, "edits.json", &edits);
    let changed = svg(&dir);
    assert!(animations(&changed)[5].contains("values=\"-8;13;3;8;3.5;14;-8\""));
    assert!(!changed.contains("+30° wrist accent"));

    edits[0]["action"] = json!("other-action");
    write_json(&dir, "edits.json", &edits);
    let unmatched = svg(&dir);
    let unedited = animations(&unmatched);
    assert_eq!(&unedited[..3], &unedited[3..6]);
    write_json(&dir, "edits.json", &json!([]));
    assert_eq!(svg(&dir), unmatched);
    fs::remove_file(&path).unwrap();
    assert_eq!(svg(&dir), unmatched);
    assert_eq!(fs::read(dir.join("scene.json")).unwrap(), scene);
}

#[test]
fn loaded_pose_seeks_directly_and_keeps_parent_pivots() {
    let dir = Scratch::new();
    let (mut scene, edits) = fixture();
    write_json(&dir.0, "edits.json", &edits);
    let mut midpoints = Vec::new();
    for duration in [2.0, 4.0] {
        scene["duration"] = json!(duration);
        write_json(&dir.0, "scene.json", &scene);
        let project = Project::load(&dir.0).unwrap();
        assert_eq!(project.duration(), duration);
        let action = project.action();
        let rig = project.rig();
        let adjustments = project.adjustments();
        let halfway = duration / 2.0;
        let corrected = action.evaluate(&rig, halfway, project.duration(), &adjustments);
        let base = action.evaluate(&rig, halfway, project.duration(), &[]);
        assert_eq!(base.local(Joint::Wrist).degrees, 0.0);
        assert_eq!(
            corrected.local(Joint::Wrist).degrees - base.local(Joint::Wrist).degrees,
            30.0
        );
        assert_eq!(corrected.world(Joint::Wrist).pivot, Point(8.0, 5.0));
        assert_eq!(
            corrected.world(Joint::Wrist).pivot,
            base.world(Joint::Wrist).pivot
        );
        assert_eq!(
            action
                .evaluate(&rig, duration, project.duration(), &adjustments)
                .local(Joint::Wrist)
                .degrees,
            30.0
        );
        assert_eq!(
            action.evaluate(&rig, halfway, project.duration(), &adjustments),
            corrected
        );
        midpoints.push(corrected);
    }
    assert_eq!(midpoints[0], midpoints[1]);
    let loaded = svg(&dir.0);
    assert!(loaded.contains(r#"transform="translate(8 12)""#));
    assert!(animations(&loaded)[2].contains(r#"values="-30;30""#));

    fs::remove_file(dir.0.join("edits.json")).unwrap();
    let base = Project::load(&dir.0).unwrap();
    assert!(base.adjustments().is_empty());
    assert_eq!(
        base.action()
            .evaluate(&base.rig(), 2.0, base.duration(), &base.adjustments())
            .local(Joint::Wrist)
            .degrees,
        0.0
    );
}

fn fixture() -> (Value, Value) {
    (
        json!({
            "character": "test-robot", "action": "test-action", "duration": 2,
            "pivots": [[8, 12], [0, -4], [0, -3]],
            "rotation": [[], [], [[0, -30], [1, 30]]],
        }),
        json!([{
            "character": "test-robot", "action": "test-action", "joint": "wrist",
            "rotation": [[0, 0], [0.5, 30], [1, 0]],
        }]),
    )
}

fn rejects_files(scene: &str, edits: &str, message: &str) {
    let dir = Scratch::new();
    fs::write(dir.0.join("scene.json"), scene).unwrap();
    fs::write(dir.0.join("edits.json"), edits).unwrap();
    fs::write(dir.0.join("keep.txt"), b"not part of the project").unwrap();
    let before = snapshot(&dir.0);
    assert_rejected(in_dir("load", &dir.0), &format!("error: {message}\n"));
    assert_eq!(snapshot(&dir.0), before);
}

macro_rules! rejects {
    ($name:ident, $message:literal, |$scene:ident, $edits:ident| $mutate:expr) => {
        #[test]
        fn $name() {
            #[allow(unused_mut)]
            let (mut $scene, mut $edits) = fixture();
            $mutate;
            rejects_files(&$scene.to_string(), &$edits.to_string(), $message);
        }
    };
}

rejects!(
    rejects_zero_duration,
    "duration must be in [0.001, 3600] seconds",
    |scene, edits| scene["duration"] = json!(0)
);
rejects!(
    rejects_excessive_duration,
    "duration must be in [0.001, 3600] seconds",
    |scene, edits| scene["duration"] = json!(3601)
);
rejects!(
    rejects_excessive_pivot,
    "pivot coordinates must be within ±10000",
    |scene, edits| scene["pivots"][1][1] = json!(-10001)
);
rejects!(
    rejects_invalid_scene_identity,
    "invalid scene identity",
    |scene, edits| scene["character"] = json!("")
);
rejects!(
    rejects_invalid_edit_identity,
    "invalid edit identity",
    |scene, edits| edits[0]["action"] = json!("two words")
);
rejects!(
    rejects_out_of_range_key_time,
    "scene key times must be strictly increasing in [0, 1]",
    |scene, edits| scene["rotation"][2][1][0] = json!(1.1)
);
rejects!(
    rejects_repeated_key_time,
    "scene key times must be strictly increasing in [0, 1]",
    |scene, edits| scene["rotation"][2][1][0] = json!(0)
);
rejects!(
    rejects_decreasing_edit_time,
    "edit key times must be strictly increasing in [0, 1]",
    |scene, edits| edits[0]["rotation"][2][0] = json!(0.25)
);
rejects!(
    rejects_excessive_angle,
    "edit angles must be within ±3600 degrees",
    |scene, edits| edits[0]["rotation"][1][1] = json!(3601)
);
rejects!(
    rejects_unknown_joint,
    "invalid JSON in edits.json",
    |scene, edits| edits[0]["joint"] = json!("neck")
);

rejects!(
    rejects_positional_scene,
    "invalid JSON in scene.json",
    |scene, edits| scene = json!([
        scene["character"],
        scene["action"],
        scene["pivots"],
        scene["duration"],
        scene["rotation"]
    ])
);
rejects!(
    rejects_positional_edit,
    "invalid JSON in edits.json",
    |scene, edits| edits[0] = json!([
        edits[0]["character"],
        edits[0]["action"],
        edits[0]["joint"],
        edits[0]["rotation"]
    ])
);
rejects!(
    rejects_joint_object,
    "invalid JSON in edits.json",
    |scene, edits| edits[0]["joint"] = json!({"wrist": null})
);
rejects!(
    rejects_unknown_scene_field,
    "invalid JSON in scene.json",
    |scene, edits| scene["extra"] = json!(true)
);
rejects!(
    rejects_unknown_edit_field,
    "invalid JSON in edits.json",
    |scene, edits| edits[0]["extra"] = json!(true)
);

#[test]
fn rejects_duplicate_scene_and_edit_fields() {
    let (scene, edits) = fixture();
    let scene = scene.to_string();
    let edits = edits.to_string();
    let duplicate_scene = format!("{{\"duration\":2,{}", &scene[1..]);
    let duplicate_edits = format!("[{{\"joint\":\"wrist\",{}", &edits[2..]);
    rejects_files(&duplicate_scene, &edits, "invalid JSON in scene.json");
    rejects_files(&scene, &duplicate_edits, "invalid JSON in edits.json");
}

#[test]
fn malformed_or_nonfinite_json_does_not_change_the_project() {
    let (scene, edits) = fixture();
    rejects_files("{", &edits.to_string(), "invalid JSON in scene.json");
    let infinite = scene
        .to_string()
        .replace("\"duration\":2", "\"duration\":1e400");
    assert_ne!(infinite, scene.to_string());
    rejects_files(&infinite, &edits.to_string(), "invalid JSON in scene.json");
    rejects_files(&scene.to_string(), "null", "invalid JSON in edits.json");
}

#[test]
fn motion_respects_property_bounds() {
    for (property, value) in [("wrist", 3601), ("opacity", 2)] {
        let dir = Scratch::new();
        let (mut scene, _) = fixture();
        scene["motion"] = json!({(property): [[0, value, "linear"]]});
        write_json(&dir.0, "scene.json", &scene);
        let before = snapshot(&dir.0);
        assert_rejected(
            in_dir("load", &dir.0),
            "error: motion keys exceed supported limits\n",
        );
        assert_eq!(snapshot(&dir.0), before);
    }
}
#[test]
fn coordinate_corrections_are_not_angles() {
    let dir = Scratch::new();
    let (scene, _) = fixture();
    let edits = json!([{"character":scene["character"],"action":scene["action"],"property":"x","delta":[[0,4000]]}]);
    write_json(&dir.0, "scene.json", &scene);
    let svg = success(in_dir("load", &dir.0));
    write_json(&dir.0, "edits.json", &edits);
    let before = snapshot(&dir.0);
    assert_eq!(success(in_dir("load", &dir.0)), svg);
    assert_eq!(
        Project::load(&dir.0).unwrap().sample(1.).translation.0,
        4000.
    );
    assert_eq!(snapshot(&dir.0), before);
}
