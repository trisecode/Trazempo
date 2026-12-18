#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use std::{fs, path::PathBuf};
use trazempo_pose::graph::{AdjustmentProperty as Property, Graph, GraphError, SampledNode};

fn document() -> Value {
    let sleeve = |id, parent| {
        json!({"id":id,"parent":parent,"order":1,
            "shape":{"geometry":{"kind":"path","commands":[
                {"op":"move_to","to":[0,0]}, {"op":"line_to","to":[2,1]},
                {"op":"line_to","to":[0,0]}]}, "stroke":{"color":[4,5,6,255],"width":2}},
            "deform":{"anchors":["upper","forearm","wrist"]}})
    };
    json!({"version":3,"canvas":{"width":320,"height":200},"duration":2,"fps":24,"nodes":[
        {"id":"hip","parent":null,"order":0,"motion":{"x":[[0,100,"hold"]]}},
        {"id":"torso","parent":"hip","order":30,"pivot":[1,2],"motion":{
            "x":[[0,1,"linear"],[1,9,"hold"]],"rotation":[[0,10,"linear"],[1,30,"hold"]],
            "opacity":[[0,1,"linear"],[1,0.5,"hold"]]}},
        {"id":"far_shoulder","parent":"torso","order":-10,"motion":{"y":[[0,-8,"hold"]]}},
        {"id":"far_arm","parent":"far_shoulder","order":0,
            "arm":{"shoulder":[1,2],"lengths":[5,4],"bend":"clockwise"},"max_stretch":2,
            "motion":{"x":[[0,8,"hold"]],"y":[[0,2,"hold"]]}},
        {"id":"far_hand","parent":"far_arm","order":2,"socket":"wrist","pivot":[2,0],
            "motion":{"rotation":[[0,45,"hold"]]}},
        sleeve("source_sleeve", "far_arm"),
        {"id":"rear_torso","parent":"hip","order":0,"visual_link":"torso"},
        {"id":"rear_shoulder","parent":"rear_torso","order":-10,"visual_link":"far_shoulder"},
        {"id":"rear_arm","parent":"rear_shoulder","order":0,"visual_link":"far_arm"},
        {"id":"rear_hand","parent":"rear_arm","order":2,"visual_link":"far_hand"},
        sleeve("rear_sleeve", "rear_arm"),
        {"id":"body","parent":"hip","order":12}
    ]})
}

fn parse(document: &Value) -> Result<Graph, GraphError> {
    Graph::parse(document.to_string().as_bytes())
}

fn node<'a>(entries: &[SampledNode<'a>], id: &str) -> SampledNode<'a> {
    *entries.iter().find(|entry| entry.node.id() == id).unwrap()
}

const PAIRS: [(&str, &str); 4] = [
    ("torso", "rear_torso"),
    ("far_shoulder", "rear_shoulder"),
    ("far_arm", "rear_arm"),
    ("far_hand", "rear_hand"),
];

fn assert_matches_sources(graph: &Graph, seconds: f64) {
    let frame = graph.sample(seconds).unwrap();
    for (source, visual) in PAIRS {
        let (source, visual) = (node(&frame, source), node(&frame, visual));
        assert_eq!(source.local_transform, visual.local_transform);
        assert_eq!(source.world_transform, visual.world_transform);
        assert_eq!(source.local_opacity, visual.local_opacity);
        assert_eq!(source.world_opacity, visual.world_opacity);
    }
    assert_eq!(
        graph.sample_shape("source_sleeve", seconds).unwrap(),
        graph.sample_shape("rear_sleeve", seconds).unwrap()
    );
}

#[test]
fn source_channels_and_solved_geometry_follow_semantic_edits_without_reordering() {
    let graph = parse(&document()).unwrap();
    let paint = graph.draw_order().map(|n| n.id()).collect::<Vec<_>>();
    assert_eq!(paint, ["hip", "rear_torso", "rear_shoulder", "rear_arm", "rear_sleeve", "rear_hand",
        "body", "torso", "far_shoulder", "far_arm", "source_sleeve", "far_hand"]);
    assert!(graph.node("rear_arm").unwrap().arm().is_none());
    assert!(graph.sample_arm("rear_arm", 1.).unwrap().is_none());
    for seconds in [0., 0.5, 1., 2.] {
        assert_matches_sources(&graph, seconds);
    }
    let before = graph.sample(1.).unwrap();
    for (source, visual, property, delta) in [
        ("torso", "rear_torso", Property::Scale, 0.4),
        ("torso", "rear_torso", Property::Opacity, -0.5),
        ("far_shoulder", "rear_shoulder", Property::Y, -5.),
        ("far_arm", "rear_arm", Property::X, 30.),
        ("far_hand", "rear_hand", Property::Rotation, 20.),
    ] {
        let edited = graph.with_adjustment_key(source, property, 0.5, delta).unwrap();
        assert_matches_sources(&edited, 1.);
        let after = edited.sample(1.).unwrap();
        let (old, new) = (node(&before, visual), node(&after, visual));
        if property == Property::Opacity {
            assert_ne!(new.world_opacity, old.world_opacity);
        } else {
            assert_ne!(new.world_transform, old.world_transform);
        }
        assert_eq!(node(&before, "body"), node(&after, "body"));
        if source == "far_arm" {
            let before = graph.sample_arm(source, 1.).unwrap().unwrap();
            let after = edited.sample_arm(source, 1.).unwrap().unwrap();
            assert!(before.is_reachable());
            assert!(!after.is_reachable());
            assert_ne!(before.joints.wrist, after.joints.wrist);
            assert_ne!(graph.sample_shape("rear_sleeve", 1.).unwrap(),
                edited.sample_shape("rear_sleeve", 1.).unwrap());
        }
        assert!(edited.edit_motion(visual).is_none());
    }
}

#[test]
fn link_uses_local_values_and_its_own_parent_not_the_source_world() {
    let mut doc = document();
    doc["nodes"][6]["parent"] = json!(null);
    let graph = parse(&doc).unwrap();
    let entries = graph.sample(1.).unwrap();
    let (source, visual) = (node(&entries, "torso"), node(&entries, "rear_torso"));
    assert_eq!(source.local_transform, visual.local_transform);
    assert_eq!(visual.world_transform, visual.local_transform);
    assert_eq!(source.world_transform.tx, visual.world_transform.tx + 100.);
}

#[test]
fn a_socket_on_a_visual_arm_uses_the_same_controller_when_linked_back() {
    let mut doc = document();
    doc["nodes"].as_array_mut().unwrap().extend([
        json!({"id":"cuff","parent":"rear_arm","order":2,"socket":"wrist",
            "motion":{"x":[[0,3,"hold"]]}}),
        json!({"id":"cuff_in_front","parent":"far_arm","order":2,"visual_link":"cuff"}),
    ]);
    let graph = parse(&doc).unwrap();
    let frame = graph.sample(1.).unwrap();
    assert_eq!(node(&frame, "cuff").world_transform, node(&frame, "cuff_in_front").world_transform);
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn sidecar_undo_redo_and_reopen_recompute_the_visual_branch() {
    let dir = std::env::temp_dir().join(format!("trazempo-visual-link-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let dir = Scratch(dir);
    let original = document().to_string();
    let path = dir.0.join("graph.json");
    fs::write(&path, &original).unwrap();
    let graph = Graph::load(&dir.0).unwrap();
    let edited = graph.with_adjustment_key("far_arm", Property::Y, 0.5, 4.).unwrap();
    let undone = edited.with_adjustments(graph.adjustment_bytes()).unwrap();
    assert_eq!(undone.sample(1.).unwrap(), graph.sample(1.).unwrap());
    let sidecar = edited.adjustment_bytes().unwrap();
    let redone = undone.with_adjustments(Some(sidecar)).unwrap();
    assert_eq!(redone.sample(1.).unwrap(), edited.sample(1.).unwrap());
    fs::write(dir.0.join("graph-edits.json"), sidecar).unwrap();
    let reopened = Graph::load(&dir.0).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    assert_eq!(reopened.adjustment_bytes().unwrap(), sidecar);
    assert_eq!(reopened.sample(1.).unwrap(), edited.sample(1.).unwrap());
    assert_matches_sources(&reopened, 1.);
    assert_ne!(node(&reopened.sample(1.).unwrap(), "rear_hand").world_transform,
        node(&undone.sample(1.).unwrap(), "rear_hand").world_transform);
}

#[test]
fn rejects_invalid_links_and_adjustments_to_visual_nodes() {
    let cases = [
        ("/nodes/6/visual_link", json!("bad.id"), "visual_link ID"),
        ("/nodes/6/visual_link", json!("absent"), "missing visual_link source 'absent'"),
        ("/nodes/6/visual_link", json!("rear_torso"), "cannot link to itself"),
        ("/nodes/6/visual_link", json!("rear_shoulder"), "cannot link to a visual link"),
        ("/nodes/9/parent", json!("rear_shoulder"), "requires the source socket's arm as its parent"),
        ("/nodes/3/parent_space_target", json!(true), "cannot use a parent_space_target source"),
        ("/nodes/6/motion", json!({}), "visual_link cannot override source motion or rig fields"),
        ("/nodes/6/pivot", json!([0,0]), "visual_link cannot override source motion or rig fields"),
    ];
    for (path, value, expected) in cases {
        let mut doc = document();
        let (parent, key) = path.rsplit_once('/').unwrap();
        doc.pointer_mut(parent).unwrap()[key] = value;
        let Err(GraphError::Invalid(message)) = parse(&doc) else {
            panic!("expected Invalid for {path}");
        };
        assert!(message.contains(expected), "{path}: {message}");
    }
    for value in [Value::Null, json!(["torso"]), json!(true)] {
        let mut doc = document();
        doc["nodes"][6]["visual_link"] = value;
        assert!(matches!(parse(&doc), Err(GraphError::Json(_))));
    }
    let graph = parse(&document()).unwrap();
    let edits = br#"{"version":3,"nodes":[{"id":"rear_torso","deltas":{"x":[[0,1,"hold"]]}}]}"#;
    let message = "graph edit targets visual link 'rear_torso'; edit its source 'torso' instead";
    assert_eq!(graph.with_adjustments(Some(edits)).unwrap_err().to_string(), message);
    assert_eq!(graph.with_adjustment_key("rear_torso", Property::X, 0., 1.).unwrap_err().to_string(), message);
    assert!(graph.adjustment_bytes().is_none());
    assert_matches_sources(&graph, 1.);
}

#[test]
fn unknown_node_field_keeps_the_pre_link_diagnostic() {
    // The first node of the edited character-pair snapshot, with a misspelled field.
    let bytes = br#"{"version": 3, "canvas": {"width": 320, "height": 180}, "duration": 1, "fps": 2, "nodes": [{"id": "left", "parent": null, "order": 0, "motion": {"x": [[0.0, 80, "hold"]], "y": [[0.0, 108, "hold"]]}, "visble": false}]}"#;
    let error = Graph::parse(bytes).unwrap_err();
    assert_eq!(error.to_string(), "invalid JSON in graph.json");
    let GraphError::Json(source) = error else {
        panic!("expected JSON error");
    };
    assert!(source.is_data());
    assert_eq!((source.line(), source.column()), (1, 207));
    assert_eq!(source.to_string(), "unknown field `visble`, expected one of `id`, `parent`, `order`, `pivot`, `motion`, `shape`, `arm`, `max_stretch`, `parent_space_target`, `socket`, `deform` at line 1 column 207");
}

#[test]
fn diagnostic_compatibility_leaves_user_text_and_other_errors_alone() {
    let bytes = br#"{"version":3,"canvas":{"width":320,"height":180},"duration":1,"fps":2,"nodes":[{"id":"left","parent":null,"order":0,"key, `visual_link` at line 9 column 9":false}]}"#;
    let GraphError::Json(error) = Graph::parse(bytes).unwrap_err() else {
        panic!("expected JSON error");
    };
    assert_eq!(error.to_string(), format!(
        "unknown field `key, `visual_link` at line 9 column 9`, expected one of `id`, `parent`, `order`, `pivot`, `motion`, `shape`, `arm`, `max_stretch`, `parent_space_target`, `socket`, `deform` at line 1 column {}",
        bytes.iter().rposition(|&b| b == b':').unwrap()
    ));

    let bytes = br#"{"version":3,"canvas":{"width":320,"height":180,"visble":false},"duration":1,"fps":2,"nodes":[]}"#;
    let GraphError::Json(error) = Graph::parse(bytes).unwrap_err() else {
        panic!("expected JSON error");
    };
    assert_eq!(error.to_string(), "unknown field `visble`, expected `width` or `height` at line 1 column 56");
}

#[test]
fn unlinked_visual_nodes_keep_their_independent_tracks() {
    let mut doc = document();
    doc["nodes"].as_array_mut().unwrap().drain(6..11);
    doc["nodes"].as_array_mut().unwrap().push(json!({
        "id":"rear_torso","parent":"hip","order":0,"motion":{"x":[[0,8,"hold"]]}
    }));
    let graph = parse(&doc).unwrap();
    let edited = graph.with_adjustment_key("torso", Property::X, 0., 3.).unwrap();
    let before = graph.sample(0.).unwrap();
    let after = edited.sample(0.).unwrap();
    assert_eq!(node(&before, "rear_torso"), node(&after, "rear_torso"));
    assert_ne!(node(&before, "torso").world_transform, node(&after, "torso").world_transform);
}
