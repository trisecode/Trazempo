#![cfg(feature = "persistence")]

use serde_json::json;
use std::{fs, path::PathBuf, process::Command};
use trazempo_pose::{Point, graph::Graph};

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        let output = Command::new("mktemp").arg("-d").output().unwrap();
        assert!(output.status.success(), "{output:?}");
        Self(String::from_utf8(output.stdout).unwrap().trim_end().into())
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn edits_follow_ids_and_progress_before_composition() {
    let project = Project::new();
    let sidecar = br#"{"version":3,"nodes":[
        {"id":"hand","deltas":{"x":[[0,0,"linear"],[1,8,"hold"]],"y":[[0,2,"hold"]],
        "rotation":[[0,90,"hold"]],"scale":[[0,1,"hold"]],"opacity":[[0,-0.25,"hold"]]}},
        {"id":"removed","deltas":{"x":[[0,900,"hold"]]}}
    ]}"#;
    let graph_file = project.0.join("graph.json");
    let edits_file = project.0.join("graph-edits.json");
    fs::write(&edits_file, sidecar).unwrap();
    for (duration, order, base, absent) in [(4, 0, 3., false), (8, 2, 8., true)] {
        let mut nodes = vec![
            json!({"id":"body","parent":null,"order":order,"motion":{
                "scale":[[0,2,"hold"]],"opacity":[[0,0.5,"hold"]]}}),
            json!({"id":"hand","parent":"body","order":0,"pivot":[1,1],"motion":{
                "x":[[0,base,"hold"]],"opacity":[[0,0.5,"hold"]]}}),
            json!({"id":"untouched","parent":null,"order":1}),
        ];
        if absent {
            nodes.reverse();
        } else {
            nodes.push(json!({"id":"removed","parent":null,"order":3}));
        }
        let raw = json!({"version":3,"canvas":{"width":32,"height":32},
                        "duration":duration,"fps":24,"nodes":nodes})
        .to_string();
        fs::write(&graph_file, &raw).unwrap();
        let graph = Graph::load(&project.0).unwrap();
        let frame = graph.sample(f64::from(duration) / 2.).unwrap();
        let expected = if absent {
            vec!["untouched", "body", "hand"]
        } else {
            vec!["body", "hand", "untouched", "removed"]
        };
        assert_eq!(
            frame.iter().map(|item| item.node.id()).collect::<Vec<_>>(),
            expected
        );
        let hand = frame.iter().find(|item| item.node.id() == "hand").unwrap();
        let point = hand.world_transform.map_point(Point(2., 1.));
        assert!((point.0 - 2. * (base + 5.)).abs() < 1e-10);
        assert!((point.1 - 10.).abs() < 1e-10);
        assert_eq!((hand.local_opacity, hand.world_opacity), (0.25, 0.125));
        let parsed = Graph::parse(raw.as_bytes()).unwrap();
        let baseline = parsed.sample(0.).unwrap();
        let untouched = |items: &[trazempo_pose::graph::SampledNode<'_>]| {
            let item = items
                .iter()
                .find(|item| item.node.id() == "untouched")
                .unwrap();
            (item.world_transform, item.world_opacity)
        };
        assert_eq!(untouched(&frame), untouched(&baseline));
        assert_eq!(
            graph.warnings().collect::<Vec<_>>(),
            if absent {
                vec!["graph edit targets missing node 'removed'"]
            } else {
                vec![]
            }
        );
        if !absent {
            assert_eq!(frame.last().unwrap().world_transform.tx, 900.);
        }
        assert_eq!(fs::read(&edits_file).unwrap(), sidecar);
        assert_eq!(fs::read_to_string(&graph_file).unwrap(), raw);
    }
}

#[test]
fn rejects_malformed_or_unbounded_edits_even_for_missing_nodes() {
    let project = Project::new();
    let graph =
        br#"{"version":3,"canvas":{"width":1,"height":1},"duration":4,"fps":24,"nodes":[]}"#;
    let graph_file = project.0.join("graph.json");
    let sidecar = project.0.join("graph-edits.json");
    fs::write(&graph_file, graph).unwrap();
    let row = |id: &str, deltas| json!({"id":id,"deltas":deltas});
    let file = |nodes| json!({"version":3,"nodes":nodes}).to_string();
    let keys: Vec<_> = (0..=256)
        .map(|i| json!([f64::from(i) / 256., 0, "hold"]))
        .collect();
    let rows: Vec<_> = (0..4097)
        .map(|i| row(&format!("n{i}"), json!({})))
        .collect();
    for (input, error) in [
        (" ".repeat(1024 * 1024 + 1), "graph-edits.json exceeds 1 MiB"),
        (file(json!(rows)), "graph-edits.json supports at most 4096 node entries"),
        (r#"{"version":2,"nodes":[]}"#.into(), "unsupported graph-edits version 2 (expected 3)"),
        (file(json!([row("bad id",json!({}))])), "invalid graph edit node id 'bad id'"),
        (file(json!([row("gone",json!({})),row("gone",json!({}))])), "duplicate graph edit node id 'gone'"),
        (file(json!([row("gone",json!({"scale":[[0,-10001,"hold"]]}))])), "node 'gone' edit delta 'scale' exceeds supported limits"),
        (file(json!([row("gone",json!({"x":keys}))])), "node 'gone' edit delta 'x' exceeds supported limits"),
        (file(json!([row("gone",json!({"opacity":[[0,1.01,"hold"]]}))])), "node 'gone' edit delta 'opacity' exceeds supported limits"),
        (file(json!([row("gone",json!({"x":[[0,0,{"bezier":[0,11,1,0]}]]}))])), "node 'gone' edit delta 'x' exceeds supported limits"),
        (r#"{"version":3,"nodes":[{"id":"gone","deltas":{"x":[[0,-1e400,"hold"]]}}]}"#.into(), "invalid JSON in graph-edits.json"),
        (r#"{"version":3,"nodes":[{"id":"gone","deltas":{"x":[[1.1,0,"hold"]]}}]}"#.into(), "invalid JSON in graph-edits.json"),
        (r#"{"version":3,"nodes":[{"id":"gone","deltas":{"x":[[0,0,"hold"],[0,1,"hold"]]}}]}"#.into(), "invalid JSON in graph-edits.json"),
        (r#"{"version":3,"nodes":[{"id":"gone","deltas":{"fill":[[0,0,"hold"]]}}]}"#.into(), "invalid JSON in graph-edits.json"),
        (r#"{"version":3,"nodes":[{"id":"gone","deltas":{"x":[[0,0,"hold"]],"x":[[0,1,"hold"]]}}]}"#.into(), "invalid JSON in graph-edits.json"),
        (r#"{"version":3,"nodes":[["gone",{}]]}"#.into(), "invalid JSON in graph-edits.json"),
    ] {
        fs::write(&sidecar, &input).unwrap();
        assert_eq!(Graph::load(&project.0).unwrap_err().to_string(), error);
        assert_eq!(fs::read_to_string(&sidecar).unwrap(), input);
        assert_eq!(fs::read(&graph_file).unwrap(), graph);
    }
}
