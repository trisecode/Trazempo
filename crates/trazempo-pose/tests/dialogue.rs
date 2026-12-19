#![cfg(feature = "persistence")]

use serde_json::json;
use std::collections::BTreeSet;
use trazempo_pose::{
    graph::{DialogueClip, Graph},
    timeline::Curve::{EaseInOut, Hold},
};

fn scene() -> Graph {
    let mut nodes = vec![json!({"id":"cast", "parent":null, "order":0})];
    for root in ["pip", "vela"] {
        let namespace = format!("{root}_viseme");
        let bank = format!("{namespace}--profile-oro");
        nodes.extend([
            json!({"id":root, "parent":"cast", "order":0}),
            json!({"id":namespace, "parent":root, "order":0}),
            json!({"id":bank, "parent":namespace, "order":2}),
        ]);
        for name in ["rest", "legacy", "MBP", "F", "A", "EI", "O", "U", "L"] {
            let parent = if matches!(name, "rest" | "legacy") { &namespace } else { &bank };
            nodes.push(json!({"id":format!("{namespace}--{name}"), "parent":parent,
                "order":0, "motion":{"x":[[0, 3, "hold"]],"opacity":[[0, 0.4, "hold"]]}}));
        }
        nodes.push(json!({"id":format!("{root}_expr"), "parent":format!("{namespace}--rest"),
            "order":0,"motion":{"opacity":[[0, 0.6,"hold"]]}}));
    }
    Graph::parse(&serde_json::to_vec(&json!({"version":3,"canvas":{"width":16,"height":16},
        "duration":1,"fps":24,"nodes":nodes})).unwrap()).unwrap()
}

fn opacity(graph: &Graph, id: &str, sample: u64) -> f64 {
    graph.sample(sample as f64 / 48_000.).unwrap().into_iter()
        .find(|entry| entry.node.id() == id).unwrap().world_opacity
}

#[test]
fn rebakes_only_one_actors_base_opacity_and_matches_t6() {
    let edits = br#"{"version":3,"nodes":[{"id":"pip_viseme--A","deltas":{"opacity":[[0,-0.25,"hold"]]}}]}"#;
    let original = scene().with_adjustments(Some(edits)).unwrap();
    let clips = [
        DialogueClip { timeline: 30_000..48_000, keys: &[(30_000, "L"), (31_000, "EI")] },
        DialogueClip { timeline: 2_000..30_000, keys: &[
            (5_000, "MBP"), (8_000, "A"), (10_000, "A"), (12_000, "F"), (13_000, "A"),
            (18_000, "O"), (22_000, "F"), (25_000, "MBP"),
        ] },
    ];
    let baked = original.with_dialogue("pip", &clips).unwrap();
    assert_eq!(baked.adjustment_bytes(), Some(edits.as_slice()));
    assert_eq!(original.edit_motion("pip_viseme--A"), baked.edit_motion("pip_viseme--A"));
    for (before, after) in original.draw_order().zip(baked.draw_order()) {
        assert_eq!(before.id(), after.id());
        if before.id().starts_with("pip_viseme--") && !before.id().contains("profile-") {
            assert_eq!(before.motion().unwrap().x, after.motion().unwrap().x);
        } else {
            assert_eq!(before, after);
        }
    }
    let keys = baked.node("pip_viseme--A").unwrap().motion().unwrap().opacity.as_ref().unwrap().keys();
    assert_eq!(keys.iter().map(|k| ((k.0 * 48_000.).round() as u64, k.2)).collect::<Vec<_>>(), [
        (0, Hold), (5_000, Hold), (8_000, Hold), (15_000, EaseInOut), (18_000, Hold),
        (20_500, EaseInOut), (22_000, Hold), (25_000, Hold), (30_000, Hold),
        (30_500, EaseInOut), (31_000, Hold), (48_000, Hold),
    ]);
    for (id, at, expected) in [
        ("pip_expr", 4_999, 0.6), ("pip_viseme--MBP", 7_999, 1.),
        ("pip_viseme--A", 12_000, 0.75), ("pip_viseme--A", 16_500, 0.25),
        ("pip_viseme--O", 16_500, 0.5), ("pip_viseme--MBP", 29_999, 1.),
        ("pip_viseme--L", 30_000, 1.), ("pip_expr", 48_000, 0.6),
        ("pip_viseme--legacy", 0, 0.), ("vela_viseme--A", 12_000, 0.4),
    ] {
        assert!((opacity(&baked, id, at) - expected).abs() < 1e-12, "{id} at {at}");
    }
    assert_eq!(opacity(&original, "pip_viseme--legacy", 0), 0.4);
    let rest = baked.with_dialogue("pip", &[]).unwrap();
    assert_eq!(opacity(&rest, "pip_viseme--legacy", 0), 1.);
    assert_eq!(opacity(&rest, "pip_expr", 24_000), 0.6);
    assert_eq!(opacity(&baked, "pip_viseme--legacy", 0), 0.);
}

#[test]
fn protected_f_survives_jitter_and_holds_without_anticipation() {
    let original = scene();
    let clips = [DialogueClip {
        timeline: 0..9_000,
        keys: &[(4_000, "A"), (6_000, "F"), (7_500, "A")],
    }];
    let baked = original.with_dialogue_protected("pip", &clips, &BTreeSet::from([6_000])).unwrap();
    assert_eq!(opacity(&baked, "pip_viseme--F", 6_000), 1.);
    assert_eq!(opacity(&baked, "pip_viseme--F", 5_999), 0.);
    assert_eq!(opacity(&baked, "pip_viseme--F", 7_499), 1.);
    assert_eq!(opacity(&baked, "pip_viseme--F", 7_500), 0.);
    let automatic = original.with_dialogue("pip", &clips).unwrap();
    assert_eq!(opacity(&automatic, "pip_viseme--F", 6_000), 0.);
    assert_eq!(opacity(&original, "pip_viseme--F", 6_000), 0.4);
}

#[test]
fn rejects_invalid_scores_and_missing_artwork_without_mutating_graph() {
    let graph = scene();
    let clip = |keys| DialogueClip { timeline: 0..1_000, keys };
    let oversized = [(0, "rest"); 4097];
    let dense: Vec<_> = (0..256).map(|i| (i, if i % 2 == 0 { "rest" } else { "MBP" })).collect();
    let too_many = vec![clip(&[]); 129];
    for (clips, message) in [
        (&too_many[..], "dialogue supports at most 128 clips and 4096 marks"),
        (&[clip(&oversized)][..], "dialogue supports at most 128 clips and 4096 marks"),
        (&[clip(&dense)], "node 'pip_viseme--rest' motion 'opacity' exceeds supported limits"),
        (&[clip(&[(0, "a")])], "unknown dialogue viseme \"a\""),
        (&[clip(&[(10, "A"), (10, "F")])], "dialogue marks must increase within their clip"),
        (&[clip(&[(1_000, "A")])], "dialogue marks must increase within their clip"),
        (&[clip(&[]), clip(&[])], "dialogue clips must not overlap"),
        (&[DialogueClip { timeline: 0..48_001, keys: &[] }], "dialogue clips must be nonempty and fit the scene"),
        (&[DialogueClip { timeline: 0..0, keys: &[] }], "dialogue clips must be nonempty and fit the scene"),
    ] {
        assert_eq!(graph.with_dialogue("pip", clips).unwrap_err().to_string(), message);
        assert!(graph.draw_order().eq(scene().draw_order()));
        assert_eq!(graph.adjustment_bytes(), None);
    }
    assert_eq!(graph.with_dialogue("cast", &[clip(&[(0, "A")])]).unwrap_err().to_string(),
        "invalid or missing viseme artwork for root \"cast\"");
    assert_eq!(graph.with_dialogue("missing", &[]).unwrap_err().to_string(),
        "unknown dialogue root \"missing\"");
    assert!(graph.with_dialogue("cast", &[]).unwrap().draw_order().eq(graph.draw_order()));
}
