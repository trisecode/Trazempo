#![cfg(feature = "persistence")]

use serde_json::json;
use trazempo_pose::graph::{AdjustmentProperty, DialogueClip, Direction, Facing, Graph};

#[test]
fn replacing_facing_or_motion_adjustments_preserves_the_baked_pose() {
    let mut nodes = vec![
        json!({"id":"actor","parent":null,"order":0}),
        json!({"id":"actor_viseme","parent":"actor","order":0}),
        json!({"id":"actor_viseme--profile-pip","parent":"actor_viseme","order":0}),
    ];
    for key in ["rest", "legacy", "MBP", "F", "A", "EI", "O", "U", "L"] {
        let parent = if matches!(key, "rest" | "legacy") {
            "actor_viseme"
        } else {
            "actor_viseme--profile-pip"
        };
        nodes.push(json!({"id":format!("actor_viseme--{key}"),"parent":parent,"order":0}));
    }
    let original = Graph::parse(&serde_json::to_vec(&json!({
        "version":3,"canvas":{"width":16,"height":16},"duration":1,"fps":24,"nodes":nodes,
    })).unwrap()).unwrap();
    let left = Facing {
        initial: Direction::Left,
        turns: vec![],
    };
    let oriented = original.with_facing_adjustment("actor", Some(left.clone())).unwrap();
    let posed = oriented.with_dialogue("actor", &[DialogueClip {
        timeline: 0..24_000,
        keys: &[(0, "A")],
    }]).unwrap();
    let opacity = |graph: &Graph| {
        graph.sample(0.25).unwrap().into_iter()
            .find(|sample| sample.node.id() == "actor_viseme--MBP").unwrap().world_opacity
    };
    assert_eq!(opacity(&original), 1.);
    assert_eq!(opacity(&posed), 0.);

    let moved = posed.with_adjustment_key("actor", AdjustmentProperty::X, 0., 3.).unwrap();
    assert_eq!(moved.node("actor").unwrap().facing(), Some(&left));
    assert_eq!(opacity(&moved), 0.);
    let cleared = moved.with_facing_adjustment("actor", None).unwrap();
    assert_eq!(cleared.node("actor").unwrap().facing(), None);
    assert_eq!(cleared.edit_motion("actor"), moved.edit_motion("actor"));
    assert_eq!(opacity(&cleared), 0.);
}

#[test]
fn manual_key_does_not_reset_another_instances_authored_profile() {
    let graph = Graph::parse(br#"{"version":3,"canvas":{"width":16,"height":16},"duration":1,"fps":24,
        "nodes":[{"id":"courier","parent":null,"order":0},{"id":"courier_copy","parent":null,"order":1}]}"#).unwrap();
    let left = Facing { initial: Direction::Left, turns: vec![] };
    let edited = graph.with_facing_adjustment("courier", Some(left.clone())).unwrap()
        .with_facing("courier_copy", Some(left.clone())).unwrap()
        .with_adjustment_key("courier", AdjustmentProperty::Y, 0., 2.).unwrap();
    assert_eq!(edited.node("courier_copy").unwrap().facing(), Some(&left));
    assert_eq!(edited.node("courier").unwrap().facing(), Some(&left));
    let original = edited.with_adjustments(None).unwrap();
    assert_eq!(original.node("courier_copy").unwrap().facing(), Some(&left));
    assert_eq!(original.node("courier").unwrap().facing(), None);
}
