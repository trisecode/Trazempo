#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use trazempo_pose::{
    graph::{Canvas, Graph},
    sequence::Sequence,
};

const LIMIT: usize = 1024 * 1024;
const GRAPH: &str =
    r#"{"version":3,"canvas":{"width":8,"height":4},"duration":0.26,"fps":10,"nodes":[]}"#;
const ONE_SHOT: &str = r#"{"version":1,"canvas":{"width":8,"height":4},"fps":10,"shots":[{"id":"shot","project":"source","in_frame":0,"out_frame":3}]}"#;

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir()
                .join(format!("trazempo-sequence-{}-{id}", std::process::id()));
            match fs::create_dir(&root) {
                Ok(()) => break Self(root),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test project: {e}"),
            }
        }
    }

    fn source(&self, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let dir = self.0.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("graph.json"), bytes).unwrap();
        dir
    }

    fn manifest(&self, bytes: impl AsRef<[u8]>) {
        fs::write(self.0.join("sequence.json"), bytes).unwrap();
    }

    fn reject(&self, bytes: impl AsRef<[u8]>, expected: &str) {
        let bytes = bytes.as_ref();
        self.manifest(bytes);
        assert_rejected(&self.0, expected);
        assert_eq!(fs::read(self.0.join("sequence.json")).unwrap(), bytes);
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn assert_rejected(root: &Path, expected: &str) {
    let message = Sequence::open(root).unwrap_err().to_string();
    assert!(
        message.contains(expected),
        "expected {expected:?}, got {message:?}"
    );
}

fn manifest() -> Value {
    serde_json::from_str(ONE_SHOT).unwrap()
}

#[test]
fn opens_ordered_shots_without_changing_existing_projects() {
    let root = Project::new();
    let a = root.source("shots/café", GRAPH);
    let b = root.source("source", GRAPH.replace("0.26", "0.3"));
    let standalone = Graph::load(&b).unwrap();
    let mut data = manifest();
    data["shots"] = json!([
        {"id":"z-first_1", "project":"shots/café", "in_frame":2, "out_frame":3},
        {"id":"A", "project":"source", "in_frame":0, "out_frame":3},
        {"id":"a", "project":"shots/café", "in_frame":0, "out_frame":2}
    ]);
    let bytes = data.to_string();
    root.manifest(&bytes);
    let sequence = Sequence::open(&root.0).unwrap();
    assert_eq!(sequence.canvas(), Canvas { width: 8, height: 4 });
    assert_eq!(sequence.fps(), 10);
    let shots: Vec<_> = sequence
        .shots()
        .iter()
        .map(|shot| {
            (shot.id(), shot.project_dir(), shot.in_frame(), shot.out_frame())
        })
        .collect();
    let (a, b) = (a.canonicalize().unwrap(), b.canonicalize().unwrap());
    assert_eq!(
        shots,
        [
            ("z-first_1", a.as_path(), 2, 3),
            ("A", b.as_path(), 0, 3),
            ("a", a.as_path(), 0, 2),
        ]
    );
    assert_eq!(fs::read_to_string(root.0.join("sequence.json")).unwrap(), bytes);
    assert_eq!(fs::read_to_string(a.join("graph.json")).unwrap(), GRAPH);
    assert_eq!(
        fs::read_to_string(b.join("graph.json")).unwrap(),
        GRAPH.replace("0.26", "0.3")
    );
    assert_eq!(fs::read_dir(&a).unwrap().count(), 1);
    assert_eq!(fs::read_dir(&b).unwrap().count(), 1);
    let reopened = Graph::load(&b).unwrap();
    assert_eq!(reopened.canvas(), standalone.canvas());
    assert_eq!(reopened.fps(), standalone.fps());
    assert_eq!(reopened.duration(), standalone.duration());
}

#[test]
fn requires_named_objects_and_strict_fields_at_each_level() {
    let root = Project::new();
    root.source("source", GRAPH);
    for (from, to, error) in [
        (r#""version":1"#, r#""version":1,"extra":0"#, "unknown field `extra`"),
        (r#""width":8"#, r#""width":8,"extra":0"#, "unknown field `extra`"),
        (r#""version":1"#, r#""version":1,"version":1"#, "duplicate field `version`"),
        (r#""width":8"#, r#""width":8,"width":8"#, "duplicate field `width`"),
        (r#""in_frame":0"#, r#""in_frame":0,"in_frame":0"#, "duplicate field `in_frame`"),
        (r#""out_frame":3"#, r#""out_frame":3,"extra":0"#, "unknown field `extra`"),
        (r#"{"width":8,"height":4}"#, "[8,4]", "a JSON object"),
        (
            r#"{"id":"shot","project":"source","in_frame":0,"out_frame":3}"#,
            r#"["shot","source",0,3]"#,
            "a JSON object",
        ),
    ] {
        root.reject(ONE_SHOT.replace(from, to), error);
    }
    root.reject(r#"[1,{"width":8,"height":4},10,[]]"#, "a JSON object");
    root.reject(ONE_SHOT.replace(",\"out_frame\":3", ""), "missing field `out_frame`");
    root.reject(
        ONE_SHOT.replace("\"version\":1", "\"version\":2"),
        "unsupported sequence version 2",
    );
    root.reject([0xff], "invalid JSON");
}

#[test]
fn enforces_shot_count_and_ascii_ids() {
    let root = Project::new();
    root.source("source", GRAPH);
    let mut data = manifest();
    for id in ["".into(), "x".repeat(65), "café".into(), "a.b".into(), "a b".into()] {
        data["shots"][0]["id"] = json!(id);
        root.reject(data.to_string(), "invalid shot ID");
    }
    let first = json!({"id":"a_".repeat(32), "project":"source", "in_frame":0, "out_frame":3});
    data["shots"] = json!([first, first]);
    root.reject(data.to_string(), "duplicate shot ID");
    data["shots"] = json!([]);
    root.reject(data.to_string(), "1..=4096 shots");

    let mut shots: Vec<_> = (0..4095)
        .map(|i| json!({"id": i.to_string(), "project":"source", "in_frame":0, "out_frame":3}))
        .collect();
    shots.push(first.clone());
    data["shots"] = json!(shots);
    root.manifest(data.to_string());
    let sequence = Sequence::open(&root.0).unwrap();
    assert_eq!(sequence.shots().len(), 4096);
    assert_eq!(sequence.shots()[4095].id(), first["id"].as_str().unwrap());
    shots.push(json!({"id":"one_more", "project":"source", "in_frame":0, "out_frame":3}));
    data["shots"] = json!(shots);
    root.reject(data.to_string(), "1..=4096 shots");
}

#[test]
fn enforces_half_open_local_frame_bounds() {
    let root = Project::new();
    root.source("source", GRAPH);
    let mut data = manifest();
    for (start, end) in [(0, 0), (1, 1), (2, 1), (0, 4), (3, 4)] {
        data["shots"][0]["in_frame"] = json!(start);
        data["shots"][0]["out_frame"] = json!(end);
        root.reject(data.to_string(), "out_frame <= 3");
    }
    for (field, value) in [
        ("in_frame", json!(-1)),
        ("out_frame", json!(1.5)),
        ("out_frame", json!(u64::MAX)),
    ] {
        let mut data = manifest();
        data["shots"][0][field] = value;
        root.reject(data.to_string(), "invalid JSON");
    }
}

fn check_sample_grid(duration: &str, fps: u32, count: u32) {
    let root = Project::new();
    let graph = GRAPH
        .replace("0.26", duration)
        .replace("\"fps\":10", &format!("\"fps\":{fps}"));
    root.source("source", graph);
    let mut data = manifest();
    data["fps"] = json!(fps);
    data["shots"][0]["in_frame"] = json!(count - 1);
    data["shots"][0]["out_frame"] = json!(count);
    root.manifest(data.to_string());
    let sequence = Sequence::open(&root.0).unwrap();
    let shot = &sequence.shots()[0];
    assert_eq!((shot.in_frame(), shot.out_frame()), (count - 1, count));

    data["shots"][0]["out_frame"] = json!(count + 1);
    root.reject(data.to_string(), &format!("out_frame <= {count}"));
}

#[test]
fn sample_grid_excludes_the_endpoint_when_product_rounds_up() {
    // The rounded product is above 110, but frame 110 samples at the endpoint.
    check_sample_grid("1.1", 100, 110);
}

#[test]
fn sample_grid_keeps_the_last_exposure_when_product_rounds_down() {
    // The product rounds to 1, but frame 1 is just before the endpoint.
    check_sample_grid("0.33333333333333337", 3, 2);
}

#[test]
fn rejects_invalid_project_path_components_and_non_directories() {
    let root = Project::new();
    root.source("source", GRAPH);
    let mut data = manifest();
    for path in [
        "", ".", "..", "./source", "source/../source", "source//nested", "source/",
        "/source", "source\\nested", "C:source", "source/\u{0}", "source\n", "source\u{85}",
    ] {
        data["shots"][0]["project"] = json!(path);
        root.reject(data.to_string(), "invalid project path");
    }
    fs::write(root.0.join("plain-file"), []).unwrap();
    for path in ["plain-file", "missing"] {
        data["shots"][0]["project"] = json!(path);
        root.reject(data.to_string(), "project directory");
    }
    assert_eq!(fs::read_to_string(root.0.join("source/graph.json")).unwrap(), GRAPH);
}

#[cfg(unix)]
#[test]
fn rejects_symlinks_on_paths_to_manifest_and_graph_files() {
    use std::os::unix::fs::symlink;

    let root = Project::new();
    let dir = root.source("real/source", GRAPH);
    let mut data = manifest();
    symlink(&dir, root.0.join("source")).unwrap();
    root.reject(ONE_SHOT, "project directory");
    symlink(root.0.join("real"), root.0.join("linked-parent")).unwrap();
    data["shots"][0]["project"] = json!("linked-parent/source");
    root.reject(data.to_string(), "project directory");
    fs::create_dir(root.0.join("linked-graph")).unwrap();
    symlink(dir.join("graph.json"), root.0.join("linked-graph/graph.json")).unwrap();
    data["shots"][0]["project"] = json!("linked-graph");
    root.reject(data.to_string(), "expected regular file");
    let corrections = root.0.join("corrections.json");
    fs::write(&corrections, r#"{"version":3,"nodes":[]}"#).unwrap();
    symlink(&corrections, dir.join("graph-edits.json")).unwrap();
    assert!(Graph::load(&dir).is_ok());
    data["shots"][0]["project"] = json!("real/source");
    root.reject(data.to_string(), "expected regular file");
    assert_eq!(fs::read_to_string(dir.join("graph.json")).unwrap(), GRAPH);

    let other = Project::new();
    symlink(root.0.join("sequence.json"), other.0.join("sequence.json")).unwrap();
    assert_rejected(&other.0, "expected regular file");
    symlink(&root.0, other.0.join("linked-root")).unwrap();
    assert_rejected(&other.0.join("linked-root/"), "sequence root");
}

#[test]
fn uses_native_graph_validation_and_requires_matching_canvas_and_fps() {
    let root = Project::new();
    fs::create_dir(root.0.join("source")).unwrap();
    root.reject(ONE_SHOT, "graph.json");
    for (graph, expected) in [
        (GRAPH.replace("\"version\":3", "\"version\":2"), "unsupported graph version 2"),
        (
            GRAPH.replace("\"nodes\":[]", r#""nodes":[{"id":"x","order":0,"parent":"y"}]"#),
            "missing parent",
        ),
        (GRAPH.replace("\"width\":8", "\"width\":9"), "canvas mismatch"),
        (GRAPH.replace("\"height\":4", "\"height\":5"), "canvas mismatch"),
        (GRAPH.replace("\"fps\":10", "\"fps\":9"), "fps mismatch"),
        (format!("{GRAPH}{}", " ".repeat(LIMIT)), "graph.json exceeds 1 MiB"),
    ] {
        let dir = root.source("source", &graph);
        root.reject(ONE_SHOT, expected);
        assert_eq!(fs::read_to_string(dir.join("graph.json")).unwrap(), graph);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    }
}

#[test]
fn validates_graph_edits_with_the_native_loader_without_rewriting_them() {
    let root = Project::new();
    let graph = GRAPH.replace("\"nodes\":[]", r#""nodes":[{"id":"x","order":0,"parent":null}]"#);
    let dir = root.source("source", &graph);
    let sidecar = dir.join("graph-edits.json");
    let edits = r#"{"version":3,"nodes":[{"id":"x","deltas":{"x":[[0,2,"hold"]]}}]}"#;
    fs::write(&sidecar, edits).unwrap();
    root.manifest(ONE_SHOT);
    let sequence = Sequence::open(&root.0).unwrap();
    let source = Graph::load(sequence.shots()[0].project_dir()).unwrap();
    assert_eq!(source.sample(0.0).unwrap()[0].local_transform.tx, 2.0);
    assert_eq!(fs::read_to_string(&sidecar).unwrap(), edits);

    for (invalid, expected) in [
        (edits.replace("\"version\":3", "\"version\":2"), "unsupported graph-edits version 2"),
        (edits.replace("\"deltas\"", "\"unknown\""), "invalid JSON in graph-edits.json"),
        (format!("{edits}{}", " ".repeat(LIMIT)), "graph-edits.json exceeds 1 MiB"),
    ] {
        fs::write(&sidecar, &invalid).unwrap();
        root.reject(ONE_SHOT, expected);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), invalid);
        assert_eq!(fs::read_to_string(dir.join("graph.json")).unwrap(), graph);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    }
}

#[test]
fn bounds_manifest_reads_at_one_mib() {
    let root = Project::new();
    root.source("source", GRAPH);
    assert_rejected(&root.0, "sequence.json");
    let mut bytes = ONE_SHOT.as_bytes().to_vec();
    bytes.resize(LIMIT, b' ');
    root.manifest(&bytes);
    assert_eq!(Sequence::open(&root.0).unwrap().shots().len(), 1);
    bytes.push(b' ');
    root.reject(&bytes, "sequence.json exceeds 1 MiB");
}

#[test]
fn global_clock_resolves_every_exposure_in_either_direction() {
    let root = Project::new();
    root.source("wide", GRAPH.replace("0.26", "3.0").replace("fps\":10", "fps\":24"));
    root.source("detail", fs::read(root.0.join("wide/graph.json")).unwrap());
    let mut data = manifest();
    data["fps"] = json!(24);
    data["shots"] = json!([
        {"id":"a","project":"wide","in_frame":0,"out_frame":72},
        {"id":"b","project":"detail","in_frame":0,"out_frame":72},
        {"id":"repeat","project":"wide","in_frame":32,"out_frame":35},
        {"id":"single","project":"detail","in_frame":71,"out_frame":72}
    ]);
    root.manifest(data.to_string());
    let sequence = Sequence::open(&root.0).unwrap();
    let clock = sequence.clock();
    assert_eq!(clock.frame_count(), 148);
    assert_eq!(clock.resolve(148), None);
    assert_eq!(clock.resolve(u64::MAX), None);
    for frame in (0..148).chain((0..148).rev()) {
        let expected = match frame {
            0..=71 => (0, frame),
            72..=143 => (1, frame - 72),
            144..=146 => (2, frame - 144 + 32),
            _ => (3, 71),
        };
        let hit = clock.resolve(frame).unwrap();
        assert_eq!((hit.shot_index, u64::from(hit.local_frame)), expected);
    }
}
