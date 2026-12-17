#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use std::{fs, io, path::PathBuf, process::Command};
use trazempo_pose::graph::{Graph, GraphError};

const EMPTY: &str =
    r#"{"version":3,"canvas":{"width":1920,"height":1080},"duration":4,"fps":24,"nodes":[]}"#;
const MAX_BYTES: usize = 1024 * 1024;
const MAX_NODES: usize = 4096;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let output = Command::new("mktemp").arg("-d").output().unwrap();
        assert!(output.status.success(), "{output:?}");
        let dir = Self(String::from_utf8(output.stdout).unwrap().trim_end().into());
        fs::write(dir.0.join("scene.json"), b"legacy scene").unwrap();
        fs::write(dir.0.join("edits.json"), b"legacy edits").unwrap();
        dir
    }

    fn load_unchanged(&self) -> Result<Graph, GraphError> {
        let snapshot = || {
            let mut files: Vec<_> = fs::read_dir(&self.0)
                .unwrap()
                .map(|entry| {
                    let entry = entry.unwrap();
                    let mtime = entry.metadata().unwrap().modified().unwrap();
                    (entry.file_name(), fs::read(entry.path()).unwrap(), mtime)
                })
                .collect();
            files.sort();
            files
        };
        let before = snapshot();
        let result = Graph::load(&self.0);
        assert_eq!(snapshot(), before);
        result
    }

    fn reject(&self, input: impl AsRef<[u8]>, message: &str) {
        let input = input.as_ref();
        fs::write(self.0.join("graph.json"), input).unwrap();
        for result in [Graph::parse(input), self.load_unchanged()] {
            assert_eq!(
                result.unwrap_err().to_string(),
                message,
                "{input_len} bytes",
                input_len = input.len()
            );
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn scene(nodes: Value) -> Value {
    let mut scene: Value = serde_json::from_str(EMPTY).unwrap();
    scene["nodes"] = nodes;
    scene
}

fn ids(graph: &Graph) -> Vec<&str> {
    graph.draw_order().map(|node| node.id()).collect()
}

#[test]
fn layers_walk_parent_first_in_sibling_order_independent_of_input_order() {
    let dir = Scratch::new();
    let mut input = scene(json!([
        {"id":"hand", "parent":"arm", "order":-100},
        {"id":"title", "parent":null, "order":3},
        {"id":"body", "parent":"actor", "order":2},
        {"id":"arm", "parent":"actor", "order":2},
        {"id":"base", "parent":null, "order":-1},
        {"id":"actor", "parent":null, "order":1}
    ]));
    fs::write(dir.0.join("graph.json"), input.to_string()).unwrap();
    let loaded = dir.load_unchanged().unwrap();
    assert_eq!(
        (loaded.canvas().width, loaded.canvas().height),
        (1920, 1080)
    );
    assert_eq!((loaded.duration(), loaded.fps()), (4.0, 24));
    let expected = ["base", "actor", "arm", "hand", "body", "title"];
    assert_eq!(ids(&loaded), expected);
    assert_eq!(loaded.node("hand").unwrap().parent(), Some("arm"));
    assert_eq!(loaded.node("actor").unwrap().parent(), None);
    assert_eq!(loaded.node("arm").unwrap().order(), 2);
    assert!(loaded.node("Actor").is_none());

    input["nodes"].as_array_mut().unwrap().reverse();
    assert_eq!(
        ids(&Graph::parse(input.to_string().as_bytes()).unwrap()),
        expected
    );
    input["nodes"][0]["order"] = json!(4);
    let reordered = Graph::parse(input.to_string().as_bytes()).unwrap();
    assert_eq!(
        ids(&reordered),
        ["base", "title", "actor", "arm", "hand", "body"]
    );
    assert_eq!(
        reordered.node("hand").unwrap(),
        loaded.node("hand").unwrap()
    );
}

#[test]
fn missing_graph_never_falls_back_to_legacy_files() {
    let error = Scratch::new().load_unchanged().unwrap_err();
    assert_eq!(error.to_string(), "cannot read graph.json");
    assert!(matches!(error, GraphError::Read(error) if error.kind() == io::ErrorKind::NotFound));
}

#[test]
fn rejects_duplicate_ids_dangling_parents_and_cycles_without_writing() {
    let dir = Scratch::new();
    for (nodes, message) in [
        (
            json!([{"id":"a","parent":null,"order":0},{"id":"a","parent":null,"order":1}]),
            "duplicate node id 'a'",
        ),
        (
            json!([{"id":"a","parent":"missing","order":0}]),
            "node 'a' refers to missing parent 'missing'",
        ),
        (
            json!([{"id":"a","parent":"a","order":0}]),
            "graph contains a parent cycle",
        ),
        (
            json!([{"id":"root","parent":null,"order":0},{"id":"a","parent":"b","order":0},{"id":"b","parent":"a","order":0}]),
            "graph contains a parent cycle",
        ),
    ] {
        dir.reject(scene(nodes).to_string(), message);
    }
    dir.reject(
        EMPTY.replace(
            "[]",
            r#"[{"id":"a","parent":null,"order":0},{"id":"\u0061","parent":null,"order":0}]"#,
        ),
        "duplicate node id 'a'",
    );
}

#[test]
fn requires_strict_named_json_fields_and_types() {
    let dir = Scratch::new();
    for input in [
        "[3,{\"width\":1920,\"height\":1080},4,24,[]]".into(),
        EMPTY.replace("{\"width\":1920,\"height\":1080}", "[1920,1080]"),
        EMPTY.replace("[]", "[[\"a\",null,0]]"),
        EMPTY.replace("\"version\":3,", ""),
        EMPTY.replace("\"version\":3", "\"version\":3,\"version\":3"),
        EMPTY.replace("\"width\":1920", "\"width\":1920,\"width\":1920"),
        EMPTY.replace(
            "[]",
            r#"[{"id":"a","parent":null,"parent":null,"order":0}]"#,
        ),
        EMPTY.replace("[]", r#"[{"id":"a","order":0}]"#),
        EMPTY.replace("[]", r#"[{"id":"a","parent":0,"order":0}]"#),
        EMPTY.replace("[]", r#"[{"id":1,"parent":null,"order":0}]"#),
        EMPTY.replace("[]", r#"[{"id":"a","parent":null,"order":2147483648}]"#),
        EMPTY.replace("[]", r#"[{"id":"a","parent":null,"order":0,"extra":0}]"#),
        EMPTY.replace("\"width\":1920", "\"width\":1920,\"extra\":0"),
        EMPTY.replace("\"fps\":24", "\"fps\":24,\"extra\":0"),
        EMPTY.replace("\"fps\":24", "\"fps\":24.5"),
        EMPTY.replace("\"duration\":4", "\"duration\":1e400"),
        EMPTY.replace("[]", "null"),
        format!("{EMPTY} null"),
        "{".into(),
    ] {
        dir.reject(input, "invalid JSON in graph.json");
    }
    dir.reject([0xff], "invalid JSON in graph.json");
}

#[test]
fn checks_version_metadata_and_id_bounds() {
    let dir = Scratch::new();
    for (field, replacement, message) in [
        (
            "\"version\":3",
            "\"version\":2",
            "unsupported graph version 2 (expected 3)",
        ),
        (
            "\"version\":3",
            "\"version\":4",
            "unsupported graph version 4 (expected 3)",
        ),
        (
            "\"width\":1920",
            "\"width\":0",
            "canvas dimensions must be in [1, 8192] pixels",
        ),
        (
            "\"height\":1080",
            "\"height\":8193",
            "canvas dimensions must be in [1, 8192] pixels",
        ),
        (
            "\"duration\":4",
            "\"duration\":0.0009",
            "duration must be in [0.001, 3600] seconds",
        ),
        (
            "\"duration\":4",
            "\"duration\":3601",
            "duration must be in [0.001, 3600] seconds",
        ),
        ("\"fps\":24", "\"fps\":0", "fps must be in [1, 240]"),
        ("\"fps\":24", "\"fps\":241", "fps must be in [1, 240]"),
    ] {
        dir.reject(EMPTY.replace(field, replacement), message);
    }
    for id in ["", "two words", "é", &"a".repeat(65)] {
        dir.reject(scene(json!([{"id":id,"parent":null,"order":0}])).to_string(), "node ids and parent references must be 1–64 ASCII letters, digits, hyphens or underscores");
    }
    dir.reject(
        scene(json!([{"id":"a","parent":"bad/path","order":0}])).to_string(),
        "node ids and parent references must be 1–64 ASCII letters, digits, hyphens or underscores",
    );

    let id = "aA0-_".repeat(12) + "bc12";
    let input = scene(json!([{"id":id,"parent":null,"order":i32::MIN}]))
        .to_string()
        .replace("\"width\":1920", "\"width\":1")
        .replace("\"height\":1080", "\"height\":8192")
        .replace("\"fps\":24", "\"fps\":240")
        .replace("\"duration\":4", "\"duration\":0.001");
    let graph = Graph::parse(input.as_bytes()).unwrap();
    assert_eq!((graph.canvas().width, graph.canvas().height), (1, 8192));
    assert_eq!((graph.duration(), graph.fps()), (0.001, 240));
    assert_eq!(graph.node(&id).unwrap().order(), i32::MIN);

    let input = input
        .replace("\"duration\":0.001", "\"duration\":3600")
        .replace("\"fps\":240", "\"fps\":1")
        .replace("-2147483648", "2147483647");
    let graph = Graph::parse(input.as_bytes()).unwrap();
    assert_eq!((graph.duration(), graph.fps()), (3600.0, 1));
    assert_eq!(graph.node(&id).unwrap().order(), i32::MAX);
}

#[test]
fn enforces_byte_limit_in_parse_and_load() {
    let dir = Scratch::new();
    let mut bytes = EMPTY.as_bytes().to_vec();
    bytes.resize(MAX_BYTES, b' ');
    assert!(ids(&Graph::parse(&bytes).unwrap()).is_empty());
    fs::write(dir.0.join("graph.json"), &bytes).unwrap();
    assert!(ids(&dir.load_unchanged().unwrap()).is_empty());
    bytes.push(b' ');
    dir.reject(bytes, "graph.json exceeds 1 MiB");
}

#[test]
fn handles_the_longest_possible_chain_and_rejects_one_more_node() {
    let dir = Scratch::new();
    let mut nodes: Vec<_> = (0..MAX_NODES)
        .rev()
        .map(|i| json!({"id":format!("n{i}"), "parent":i.checked_sub(1).map(|p| format!("n{p}")), "order":0}))
        .collect();
    let input = scene(json!(nodes)).to_string();
    let graph = Graph::parse(input.as_bytes()).unwrap();
    let mut walk = graph.draw_order();
    assert_eq!(walk.len(), MAX_NODES);
    for i in 0..MAX_NODES {
        assert_eq!(walk.next().unwrap().id(), format!("n{i}"));
    }
    assert!(walk.next().is_none());
    nodes.push(json!({"id":"extra","parent":null,"order":0}));
    dir.reject(
        scene(json!(nodes)).to_string(),
        "graph supports at most 4096 nodes",
    );
}
