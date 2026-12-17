#![cfg(feature = "persistence")]

use trazempo_pose::{
    graph::{AdjustmentProperty as Property, Graph},
    timeline::{Curve, Key},
};

const SCENE: &[u8] = br#"{"version":3,"canvas":{"width":8,"height":8},"duration":4,"fps":24,
    "nodes":[{"id":"wing","parent":null,"order":0},{"id":"body","parent":null,"order":1}]}"#;
const LIMIT: usize = 1024 * 1024;

#[test]
fn replacement_uses_only_the_delta_bytes_at_the_sidecar_limit() {
    // Escaped names and reordered fields are valid. The compact integer tokens
    // in every unrelated track would expand if serialized as floats again.
    let mut edits = String::from(
        r#"{"nodes":[{"id":"body","deltas":{"x":[[0,0,"hold"]]}},{"deltas":{"\u0078":[[5e-1,1,{"bezier":[0,0,1,1]}],[1,0,"hold"]],"y":[[0,-0,"hold"]]},"id":"w\u0069ng"}"#,
    );
    let orphan_track = (0..256)
        .map(|i| format!(r#"[{:.8},0,"hold"]"#, f64::from(i) / 256.))
        .collect::<Vec<_>>()
        .join(",");
    let tail = r#"],"version":3}"#;
    for i in 0..256 {
        let row = format!(r#",{{"id":"orphan-{i}","deltas":{{"y":[{orphan_track}]}}}}"#);
        if edits.len() + row.len() + tail.len() > LIMIT {
            break;
        }
        edits.push_str(&row);
    }
    assert!(edits.len() > LIMIT - 8192);
    edits.push_str(tail);
    edits.extend(std::iter::repeat_n(' ', LIMIT - edits.len()));
    let graph = Graph::parse(SCENE)
        .unwrap()
        .with_adjustments(Some(edits.as_bytes()))
        .unwrap();
    let edited = graph
        .with_adjustment_key("wing", Property::X, 0.5, 2.)
        .unwrap();
    let expected = edits.replacen("[5e-1,1,", "[5e-1,2,", 1);
    assert_eq!(edited.adjustment_bytes().unwrap().len(), LIMIT);
    assert!(edited.adjustment_bytes() == Some(expected.as_bytes()));
    assert!(graph.adjustment_bytes() == Some(edits.as_bytes()));
    assert_eq!(
        edited
            .edit_motion("wing")
            .unwrap()
            .x
            .as_ref()
            .unwrap()
            .keys()[0],
        Key(0.5, 2., Curve::Bezier([0., 0., 1., 1.]))
    );
    // Adjustment key times are normalized; sample takes seconds.
    let midpoint_seconds = graph.duration() * 0.5;
    assert_eq!(midpoint_seconds, 2.0);
    assert_eq!(
        edited.sample(midpoint_seconds).unwrap()[0]
            .local_transform
            .tx,
        2.
    );
    assert_eq!(
        graph.sample(midpoint_seconds).unwrap()[0]
            .local_transform
            .tx,
        1.
    );
    assert_eq!(
        edited.sample(graph.duration()).unwrap()[0]
            .local_transform
            .tx,
        0.
    );
    assert!(edited.warnings().count() > 100);
}

#[test]
fn deleting_a_compact_key_always_frees_space_for_recovery() {
    let track = (0..32)
        .map(|i| format!(r#"[{},0,"hold"]"#, i as f64 / 32.))
        .collect::<Vec<_>>()
        .join(",");
    let mut edits =
        format!(r#"{{"version":3,"nodes":[{{"id":"wing","deltas":{{"x":[{track}]}}}}]}}"#);
    edits.extend(std::iter::repeat_n(' ', LIMIT - edits.len()));
    let graph = Graph::parse(SCENE)
        .unwrap()
        .with_adjustments(Some(edits.as_bytes()))
        .unwrap();
    let edited = graph
        .with_deleted_adjustment_key("wing", Property::X, 0.5)
        .unwrap();
    let expected = edits.replace(r#"[0.5,0,"hold"],"#, "");
    assert!(edited.adjustment_bytes() == Some(expected.as_bytes()));
    assert!(graph.adjustment_bytes() == Some(edits.as_bytes()));
}

#[test]
fn add_and_curve_use_outer_padding_before_rejecting_growth() {
    let mut edits = String::from(
        r#"{"version":3,"nodes":[{"id":"wing","deltas":{"x":[[0,0,"hold"]],"y":[[0,1,"hold"]]}}]}"#,
    );
    edits.extend(std::iter::repeat_n(' ', LIMIT - edits.len()));
    let graph = Graph::parse(SCENE)
        .unwrap()
        .with_adjustments(Some(edits.as_bytes()))
        .unwrap();
    let added = graph
        .with_inserted_adjustment_key("wing", Property::X, 0.5, 3.)
        .unwrap();
    let curved = added
        .with_adjustment_curve("wing", Property::X, 0., Curve::Bezier([0., 0., 1., 1.]))
        .unwrap();
    assert_eq!(
        curved
            .edit_motion("wing")
            .unwrap()
            .x
            .as_ref()
            .unwrap()
            .keys()[0]
            .2,
        Curve::Bezier([0., 0., 1., 1.])
    );
    assert_eq!(curved.sample(2.).unwrap()[0].local_transform.tx, 3.);
    for g in [&added, &curved] {
        let bytes = g.adjustment_bytes().unwrap();
        assert!(bytes.len() <= LIMIT);
        assert!(
            std::str::from_utf8(bytes)
                .unwrap()
                .contains(r#""y":[[0,1,"hold"]]"#)
        );
    }
    assert!(graph.adjustment_bytes() == Some(edits.as_bytes()));
}
