#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use trazempo_pose::graph::{
    AdjustmentProperty, ArtStyle, DialogueClip, Direction, Facing, Graph, GraphError, StylePreset,
};

const ANIME: ArtStyle = ArtStyle {
    preset: StylePreset::Anime,
    texture: false,
};
const CARTOON: ArtStyle = ArtStyle {
    preset: StylePreset::Cartoon,
    texture: false,
};
const MINIMAL: ArtStyle = ArtStyle {
    preset: StylePreset::Minimal,
    texture: true,
};

fn scene() -> Graph {
    Graph::parse(br#"{
        "version":3,"canvas":{"width":32,"height":32},"duration":1,"fps":24,"nodes":[
            {"id":"stage","parent":null,"order":0,"style":{"preset":"anime"}},
            {"id":"actor","parent":"stage","order":0,"style":{"preset":"cartoon"}},
            {"id":"costume","parent":"actor","order":0,
             "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[2,2]},"fill":[1,2,3,255]},
             "paint_role":"cloth"},
            {"id":"copy","parent":null,"order":0,"visual_link":"costume"},
            {"id":"other","parent":null,"order":1}
        ]
    }"#).unwrap()
}

#[test]
fn sidecar_replay_replaces_all_prior_styles_and_resolves_links() {
    let authored = scene();
    let original = authored.with_style("other", Some(MINIMAL)).unwrap();
    assert_eq!(original.adjustment_bytes(), None);
    let first = br#"{"version":3,"nodes":[
        {"id":"actor","deltas":{},"style":null},
        {"id":"copy","deltas":{},"style":{"preset":"minimal","texture":true}}
    ]}"#;
    let second = br#"{"version":3,"nodes":[
        {"id":"costume","deltas":{},"style":{"preset":"anime"}}
    ]}"#;
    let adjusted = original.with_adjustments(Some(first)).unwrap();
    assert_eq!(adjusted.adjustment_bytes(), Some(first.as_slice()));
    assert_eq!(adjusted.node("actor").unwrap().style(), None);
    assert_eq!(adjusted.node("copy").unwrap().style(), Some(MINIMAL));
    assert_eq!(adjusted.effective_style("costume"), Some(ANIME));
    assert_eq!(adjusted.effective_style("copy"), Some(MINIMAL));
    assert_eq!(adjusted.effective_style("other"), Some(MINIMAL));

    let replaced = adjusted.with_adjustments(Some(second)).unwrap();
    assert_eq!(replaced.adjustment_bytes(), Some(second.as_slice()));
    assert_eq!(replaced.node("actor").unwrap().style(), Some(CARTOON));
    assert_eq!(replaced.node("copy").unwrap().style(), None);
    assert_eq!(replaced.node("copy").unwrap().visual_link(), Some("costume"));
    assert_eq!(replaced.node("costume").unwrap().paint_role(), authored.node("costume").unwrap().paint_role());
    assert_eq!(replaced.effective_style("copy"), Some(ANIME));

    let redone = replaced.with_adjustments(Some(first)).unwrap();
    assert_eq!(redone.node("costume").unwrap().style(), None);
    assert_eq!(redone.effective_style("copy"), Some(MINIMAL));
    let cleared = redone.with_adjustments(None).unwrap();
    assert_eq!(cleared.adjustment_bytes(), None);
    for node in original.draw_order() {
        assert_eq!(cleared.node(node.id()), Some(node));
        assert_eq!(cleared.effective_style(node.id()), original.effective_style(node.id()));
    }
    assert_eq!(authored.effective_style("copy"), Some(CARTOON));
}

#[test]
fn style_sidecar_rejects_malformed_objects_without_changing_the_snapshot() {
    let original = scene();
    for fields in [
        r#""style":"anime""#,
        r#""style":["anime",false]"#,
        r#""style":{"preset":"oil"}"#,
        r#""style":{"preset":{"anime":null}}"#,
        r#""style":{"preset":"anime","texture":null}"#,
        r#""style":{"preset":"anime","texture":false,"texture":true}"#,
        r#""style":{"preset":"anime"},"style":null"#,
    ] {
        let bytes = format!(r#"{{"version":3,"nodes":[{{"id":"actor","deltas":{{}},{fields}}}]}}"#);
        let error = original.with_adjustments(Some(bytes.as_bytes())).unwrap_err();
        assert_eq!(error.to_string(), "invalid JSON in graph-edits.json");
        assert!(matches!(error, GraphError::EditsJson(source) if source.is_data()));
        assert_eq!(original.adjustment_bytes(), None);
        assert_eq!(original.effective_style("copy"), Some(CARTOON));
    }
}

#[test]
fn linked_style_does_not_make_manual_motion_edits_on_links_valid() {
    let original = scene();
    for fields in [
        r#""deltas":{}"#,
        r#""deltas":{"x":[[0,2,"hold"]]},"style":{"preset":"anime"}"#,
    ] {
        let bytes = format!(r#"{{"version":3,"nodes":[{{"id":"copy",{fields}}}]}}"#);
        assert_eq!(
            original.with_adjustments(Some(bytes.as_bytes())).unwrap_err().to_string(),
            "graph edit targets visual link 'copy'; edit its source 'costume' instead"
        );
        assert_eq!(original.adjustment_bytes(), None);
        assert_eq!(original.effective_style("copy"), Some(CARTOON));
    }
}

fn sidecar(graph: &Graph) -> Value {
    serde_json::from_slice(graph.adjustment_bytes().unwrap()).unwrap()
}

#[test]
fn style_api_persists_inheritance_and_elides_authored_values() {
    let original = scene();
    let no_op = original.with_style_adjustment("actor", Some(CARTOON)).unwrap();
    assert!(no_op.shares_sampling_state(&original));
    assert_eq!(no_op.adjustment_bytes(), None);
    let no_op = original.with_style_adjustment("costume", None).unwrap();
    assert!(no_op.shares_sampling_state(&original));
    assert_eq!(no_op.adjustment_bytes(), None);

    let preview = original.with_style_adjustment("actor", Some(MINIMAL)).unwrap();
    assert_eq!(preview.effective_style("copy"), Some(MINIMAL));
    assert_eq!(preview.effective_style("other"), None);
    assert_eq!(sidecar(&preview), json!({"version":3,"nodes":[
        {"id":"actor","deltas":{},"style":{"preset":"minimal","texture":true}}
    ]}));
    let cleared = preview.with_style_adjustment("actor", None).unwrap();
    assert_eq!(sidecar(&cleared)["nodes"][0]["style"], Value::Null);
    assert_eq!(cleared.node("actor").unwrap().style(), None);
    assert_eq!(cleared.effective_style("copy"), Some(ANIME));
    for snapshot in [&preview, &cleared] {
        let reopened = scene().with_adjustments(snapshot.adjustment_bytes()).unwrap();
        assert_eq!(reopened.adjustment_bytes(), snapshot.adjustment_bytes());
        assert_eq!(reopened.node("actor"), snapshot.node("actor"));
        assert_eq!(reopened.effective_style("copy"), snapshot.effective_style("copy"));
    }

    let redundant = br#"{"version":3,"nodes":[{"id":"actor","deltas":{},"style":{"preset":"cartoon"}}]}"#;
    for edited in [cleared, original.with_adjustments(Some(redundant)).unwrap()] {
        let restored = edited.with_style_adjustment("actor", Some(CARTOON)).unwrap();
        assert_eq!(sidecar(&restored), json!({"version":3,"nodes":[]}));
        assert_eq!(restored.node("actor"), original.node("actor"));
        assert_eq!(restored.effective_style("copy"), Some(CARTOON));
    }
    assert_eq!(
        preview.with_style_adjustment("Actor", None).unwrap_err().to_string(),
        "graph edit targets missing node 'Actor'"
    );
    assert_eq!(preview.effective_style("copy"), Some(MINIMAL));
    assert_eq!(original.adjustment_bytes(), None);
    assert_eq!(original.effective_style("copy"), Some(CARTOON));
}

#[test]
fn style_edits_share_rows_with_facing_and_keys_without_resetting_live_pose() {
    let mut nodes = vec![
        json!({"id":"actor","parent":null,"order":0,"style":{"preset":"cartoon"}}),
        json!({"id":"actor_viseme","parent":"actor","order":0}),
        json!({"id":"actor_viseme--profile-pip","parent":"actor_viseme","order":0}),
        json!({"id":"arm","parent":"actor","order":0,"motion":{"x":[[0,3,"hold"]],"y":[[0,3,"hold"]]},
            "arm":{"shoulder":[0,0],"lengths":[5,4],"bend":"clockwise"}}),
        json!({"id":"prop","parent":null,"order":1}),
        json!({"id":"grip","parent":"prop","order":0,"shape":{
            "geometry":{"kind":"rect","origin":[1,1],"size":[2,2]},"fill":[0,0,0,255]}}),
    ];
    for key in ["rest", "legacy", "MBP", "F", "A", "EI", "O", "U", "L"] {
        let parent = if matches!(key, "rest" | "legacy") {
            "actor_viseme"
        } else {
            "actor_viseme--profile-pip"
        };
        nodes.push(json!({"id":format!("actor_viseme--{key}"),"parent":parent,"order":0}));
    }
    let original = Graph::parse(json!({
        "version":3,"canvas":{"width":32,"height":32},"duration":1,"fps":24,"nodes":nodes
    }).to_string().as_bytes()).unwrap();
    let contact = original.bind_wrist_contact("arm", "prop", "grip", 0.125..0.875, [0., 0.]).unwrap();
    let left = Facing { initial: Direction::Left, turns: vec![] };
    let ready = original.with_wrist_contacts([contact].into())
        .with_facing_adjustment("actor", Some(left.clone())).unwrap()
        .with_adjustment_key("actor", AdjustmentProperty::X, 0., 1.).unwrap()
        .with_dialogue("actor", &[DialogueClip { timeline: 0..24_000, keys: &[(0, "A")] }]).unwrap();
    let styled = ready.with_style_adjustment("actor", Some(MINIMAL)).unwrap();
    let restored = styled.with_style_adjustment("actor", Some(CARTOON)).unwrap();
    let old_row = &sidecar(&ready)["nodes"][0];
    let styled_row = &sidecar(&styled)["nodes"][0];
    assert_eq!(styled_row["facing"], old_row["facing"]);
    assert_eq!(styled_row["deltas"], old_row["deltas"]);
    assert_eq!(restored.adjustment_bytes(), ready.adjustment_bytes());
    assert_eq!(styled.edit_motion("actor"), ready.edit_motion("actor"));
    assert_eq!(styled.node("actor").unwrap().facing(), Some(&left));
    assert_eq!(styled.effective_style("actor_viseme--A"), Some(MINIMAL));
    assert_eq!(restored.effective_style("actor_viseme--A"), Some(CARTOON));

    let sample_time = 0.25;
    let frame = ready.sample(sample_time).unwrap();
    assert_eq!(frame.iter().find(|node| node.node.id() == "actor_viseme--MBP").unwrap().world_opacity, 0.);
    let arm = ready.sample_arm("arm", sample_time).unwrap().unwrap();
    assert_eq!(arm.target, [-1., 2.]); // The contact, not the authored [3, 3] target.
    for snapshot in [&styled, &restored] {
        assert_eq!(snapshot.sample_arm("arm", sample_time).unwrap(), Some(arm.clone()));
        for (before, after) in frame.iter().zip(snapshot.sample(sample_time).unwrap()) {
            assert_eq!(after.node.id(), before.node.id());
            assert_eq!(after.local_transform, before.local_transform);
            assert_eq!(after.world_transform, before.world_transform);
            assert_eq!(after.local_opacity, before.local_opacity);
            assert_eq!(after.world_opacity, before.world_opacity);
        }
    }

    let faced = styled.with_facing_adjustment("actor", None).unwrap();
    let no_key = faced.with_deleted_adjustment_key("actor", AdjustmentProperty::X, 0.).unwrap();
    let no_facing = styled
        .with_deleted_adjustment_key("actor", AdjustmentProperty::X, 0.).unwrap()
        .with_facing_adjustment("actor", None).unwrap();
    let style_only = json!({"version":3,"nodes":[
        {"id":"actor","deltas":{},"style":{"preset":"minimal","texture":true}}
    ]});
    for snapshot in [&no_key, &no_facing] {
        assert_eq!(sidecar(snapshot), style_only);
        assert_eq!(snapshot.node("actor").unwrap().facing(), None);
        assert_eq!(snapshot.effective_style("actor_viseme--A"), Some(MINIMAL));
    }
    assert_eq!(ready.node("actor").unwrap().facing(), Some(&left));
}
