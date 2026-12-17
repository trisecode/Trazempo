#![cfg(feature = "persistence")]

use serde_json::json;
use std::{fs, path::PathBuf, process::Command};
use trazempo_pose::{
    Point,
    graph::{AdjustmentProperty as Property, Graph},
    timeline::{Curve, Key},
};

const SCENE: &[u8] = br#"{"version":3,"canvas":{"width":32,"height":32},"duration":4,"fps":24,
"nodes":[{"id":"hand","parent":null,"order":0,"pivot":[1,2],"motion":{
"x":[[0,10,"linear"],[1,14,"hold"]],"opacity":[[0,0.75,"hold"]]}},
{"id":"body","parent":null,"order":1}]}"#;

#[test]
fn previews_five_additive_properties_at_the_current_frame() {
    let original = Graph::parse(SCENE).unwrap();
    let mut edited = original.with_adjustments(None).unwrap();
    let seconds = 48. / f64::from(original.fps());
    let progress = seconds / original.duration();
    for (property, delta) in [
        (Property::X, 3.),
        (Property::Y, 4.),
        (Property::Rotation, 90.),
        (Property::Scale, 1.),
        (Property::Opacity, -0.25),
    ] {
        edited = edited
            .with_adjustment_key("hand", property, progress, delta)
            .unwrap();
    }
    let pose = edited.sample(seconds).unwrap()[0];
    let transform = pose.local_transform;
    assert_eq!(transform.map_point(Point(1., 2.)), Point(16., 6.));
    assert_eq!(transform.map_point(Point(2., 2.)), Point(16., 8.));
    assert_eq!(pose.local_opacity, 0.5);
    assert_eq!(pose.node.motion(), original.node("hand").unwrap().motion());
    assert_eq!(original.sample(seconds).unwrap()[0].local_transform.tx, 12.);
    assert_eq!(original.adjustment_bytes(), None);
}

#[test]
fn replacement_and_history_keep_curves_other_edits_and_source_files() {
    let output = Command::new("mktemp").arg("-d").output().unwrap();
    assert!(output.status.success(), "{output:?}");
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    let scratch = Scratch(String::from_utf8(output.stdout).unwrap().trim_end().into());
    let graph_file = scratch.0.join("graph.json");
    let edits_file = scratch.0.join("graph-edits.json");
    let sidecar = br#"{ "version":3,"nodes":[
        {"id":"missing","deltas":{"opacity":[[0,-0.125,"hold"]]}},
        {"id":"hand","deltas":{"x":[[0,0,"ease_in"],[0.5,2,{"bezier":[0.25,1.5,0.75,-0.5]}],[1,4,"hold"]],"y":[[0,7,"hold"]]}},
        {"id":"body","deltas":{"scale":[[0,0.5,"hold"]]}}
    ] }"#;
    fs::write(&graph_file, SCENE).unwrap();
    fs::write(&edits_file, sidecar).unwrap();
    let original = Graph::load(&scratch.0).unwrap();
    let before = original.adjustment_bytes();
    assert_eq!(before, Some(sidecar.as_slice()));
    let edited = original
        .with_adjustment_key("hand", Property::X, 0.5, 6.)
        .unwrap()
        .with_adjustment_key("hand", Property::X, 0.25, 1.)
        .unwrap();
    let hand = edited.edit_motion("hand").unwrap();
    assert_eq!(
        hand.x.as_ref().unwrap().keys(),
        &[
            Key(0., 0., Curve::EaseIn),
            Key(0.25, 1., Curve::Linear),
            Key(0.5, 6., Curve::Bezier([0.25, 1.5, 0.75, -0.5])),
            Key(1., 4., Curve::Hold),
        ]
    );
    assert_eq!(hand.y, original.edit_motion("hand").unwrap().y);
    for id in ["body", "missing"] {
        assert_eq!(edited.edit_motion(id), original.edit_motion(id));
    }
    assert_eq!(
        edited.warnings().collect::<Vec<_>>(),
        ["graph edit targets missing node 'missing'"]
    );
    assert_eq!(edited.sample(2.).unwrap()[0].local_transform.tx, 18.);
    let undone = edited.with_adjustments(before).unwrap();
    assert_eq!(undone.adjustment_bytes(), Some(sidecar.as_slice()));
    assert_eq!(undone.sample(2.).unwrap(), original.sample(2.).unwrap());
    let redone = undone.with_adjustments(edited.adjustment_bytes()).unwrap();
    assert_eq!(redone.adjustment_bytes(), edited.adjustment_bytes());
    assert_eq!(redone.sample(3.).unwrap(), edited.sample(3.).unwrap());
    let clean = redone.with_adjustments(None).unwrap();
    assert_eq!(clean.adjustment_bytes(), None);
    assert!(clean.edit_motion("hand").is_none());
    assert!(clean.warnings().next().is_none());
    assert_eq!(
        clean.sample(2.).unwrap(),
        Graph::parse(SCENE).unwrap().sample(2.).unwrap()
    );
    assert_eq!(fs::read(&graph_file).unwrap(), SCENE);
    assert_eq!(fs::read(&edits_file).unwrap(), sidecar);
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 2);

    let copy = scratch.0.join("reopen");
    fs::create_dir(&copy).unwrap();
    fs::copy(&graph_file, copy.join("graph.json")).unwrap();
    let snapshot = edited.adjustment_bytes().unwrap();
    fs::write(copy.join("graph-edits.json"), snapshot).unwrap();
    let reopened = Graph::load(&copy).unwrap();
    assert_eq!(reopened.adjustment_bytes(), edited.adjustment_bytes());
    assert_eq!(reopened.sample(3.).unwrap(), edited.sample(3.).unwrap());
}

#[test]
fn invalid_candidates_leave_the_validated_snapshot_intact() {
    let keys: Vec<_> = (0..256)
        .map(|i| json!([f64::from(i) / 255., 0, "hold"]))
        .collect();
    let bytes = json!({"version":3,"nodes":[{"id":"hand","deltas":{"x":keys}},
                                           {"id":"missing","deltas":{}}]})
    .to_string();
    let original = Graph::parse(SCENE)
        .unwrap()
        .with_adjustments(Some(bytes.as_bytes()))
        .unwrap();
    let reject = |id, property, time, delta| {
        original
            .with_adjustment_key(id, property, time, delta)
            .err()
            .expect("candidate must be rejected")
            .to_string()
    };
    assert_eq!(
        reject("missing", Property::X, 0., 1.),
        "graph edit targets missing node 'missing'"
    );
    for (time, delta) in [(-0.1, 1.), (1.1, 1.), (f64::NAN, 1.), (1., f64::INFINITY)] {
        assert_eq!(
            reject("hand", Property::X, time, delta),
            "expected finite keys with strictly increasing times in [0, 1]"
        );
    }
    for (property, time, delta, field) in [
        (Property::X, 0.5, 0., "x"), // The 257th key, not an out-of-range value.
        (Property::Y, 1., 10_001., "y"),
        (Property::Rotation, 1., -3_601., "rotation"),
        (Property::Scale, 1., -10_001., "scale"),
        (Property::Opacity, 1., 1.01, "opacity"),
    ] {
        assert_eq!(
            reject("hand", property, time, delta),
            format!("node 'hand' edit delta '{field}' exceeds supported limits")
        );
    }
    let malformed = original.with_adjustments(Some(b"{}"));
    assert_eq!(
        malformed.unwrap_err().to_string(),
        "invalid JSON in graph-edits.json"
    );
    let replaced = original
        .with_adjustment_key("hand", Property::X, 1., 10_000.)
        .unwrap();
    let x_track = &replaced.edit_motion("hand").unwrap().x;
    assert_eq!(x_track.as_ref().unwrap().keys().len(), 256);
    assert_eq!(replaced.sample(4.).unwrap()[0].local_transform.tx, 10_014.);
    assert_eq!(original.adjustment_bytes(), Some(bytes.as_bytes()));
    assert_eq!(original.sample(4.).unwrap()[0].local_transform.tx, 14.);
}
