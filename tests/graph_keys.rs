#![cfg(feature = "persistence")]

use std::{fs, path::PathBuf, process::Command};
use trazempo_pose::{
    graph::{AdjustmentProperty as Property, Graph},
    timeline::{Curve, Key},
};

const SCENE: &[u8] = br#"{"version":3,"canvas":{"width":32,"height":32},"duration":4,"fps":24,
"nodes":[{"id":"hand","parent":null,"order":0,"motion":{"x":[[0,10,"hold"]]}},
{"id":"body","parent":null,"order":1}]}"#;
const SIDECAR: &[u8] = br#"{ "version":3,"nodes":[
    {"id":"missing","deltas":{"opacity":[[0,-0.125,{"bezier":[0.25,1,0.75,0]}]]}},
    {"id":"hand","deltas":{"x":[[0,0,"ease_in"],[0.5,8,"ease_out"],[1,16,"hold"]],"y":[[0,7,"hold"]]}},
    {"id":"body","deltas":{"scale":[[0,0.5,"hold"]]}}
] }"#;
const BEZIER: Curve = Curve::Bezier([0.25, -0.5, 0.75, 0.5]);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let output = Command::new("mktemp").arg("-d").output().unwrap();
        assert!(output.status.success(), "{output:?}");
        Self(String::from_utf8(output.stdout).unwrap().trim_end().into())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn x_keys(graph: &Graph) -> &[Key<f64>] {
    graph
        .edit_motion("hand")
        .unwrap()
        .x
        .as_ref()
        .unwrap()
        .keys()
}

fn x_at(graph: &Graph, seconds: f64) -> f64 {
    graph.sample(seconds).unwrap()[0].local_transform.tx
}

#[test]
fn edits_manual_keys_then_reopens_and_samples_each_curve() {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("graph.json"), SCENE).unwrap();
    fs::write(scratch.0.join("graph-edits.json"), SIDECAR).unwrap();
    let original = Graph::load(&scratch.0).unwrap();
    let inserted = original
        .with_inserted_adjustment_key("hand", Property::X, 0.3, 4.)
        .unwrap();
    assert_eq!(x_keys(&inserted)[1], Key(0.3, 4., Curve::Linear));
    assert_eq!(x_at(&inserted, 0.6), 11.);
    let moved = inserted
        .with_adjustment_curve("hand", Property::X, 0.3, BEZIER)
        .unwrap()
        .with_moved_adjustment_key("hand", Property::X, 0.3, 0.75)
        .unwrap();
    assert_eq!(
        x_keys(&moved),
        &[
            Key(0., 0., Curve::EaseIn),
            Key(0.5, 8., Curve::EaseOut),
            Key(0.75, 4., BEZIER),
            Key(1., 16., Curve::Hold)
        ]
    );
    assert_eq!(x_at(&moved, 3.5), 15.5);
    let copy = scratch.0.join("copy");
    fs::create_dir(&copy).unwrap();
    fs::write(copy.join("graph.json"), SCENE).unwrap();
    let assert_reopens = |graph: &Graph, seconds| {
        fs::write(
            copy.join("graph-edits.json"),
            graph.adjustment_bytes().unwrap(),
        )
        .unwrap();
        let reopened = Graph::load(&copy).unwrap();
        assert_eq!(reopened.adjustment_bytes(), graph.adjustment_bytes());
        assert_eq!(x_keys(&reopened), x_keys(graph));
        assert_eq!(
            reopened.sample(seconds).unwrap(),
            graph.sample(seconds).unwrap()
        );
    };
    for (curve, seconds, expected) in [
        (Curve::Linear, 2.25, 17.),
        (Curve::Hold, 2.25, 18.),
        (Curve::EaseIn, 2.25, 17.75),
        (Curve::EaseOut, 2.25, 16.25),
        (Curve::EaseInOut, 2.25, 17.375),
        (BEZIER, 2.5, 17.5),
    ] {
        let edited = moved
            .with_adjustment_curve("hand", Property::X, 0.5, curve)
            .unwrap();
        assert_eq!(x_at(&edited, seconds), expected);
        assert_reopens(&edited, seconds);
    }
    let deleted = moved
        .with_deleted_adjustment_key("hand", Property::X, 0.5)
        .unwrap();
    assert_eq!(
        x_keys(&deleted),
        &[
            Key(0., 0., Curve::EaseIn),
            Key(0.75, 4., BEZIER),
            Key(1., 16., Curve::Hold)
        ]
    );
    assert_eq!(x_at(&deleted, 1.5), 11.);
    assert_reopens(&deleted, 1.5);
    for graph in [&inserted, &moved, &deleted] {
        assert_eq!(graph.node("hand"), original.node("hand"));
        assert_eq!(
            graph.edit_motion("hand").unwrap().y,
            original.edit_motion("hand").unwrap().y
        );
        for id in ["body", "missing"] {
            assert_eq!(graph.edit_motion(id), original.edit_motion(id));
        }
        assert_eq!(
            graph.warnings().collect::<Vec<_>>(),
            ["graph edit targets missing node 'missing'"]
        );
    }
    assert_eq!(original.adjustment_bytes(), Some(SIDECAR));
    assert_eq!(fs::read(scratch.0.join("graph.json")).unwrap(), SCENE);
    assert_eq!(
        fs::read(scratch.0.join("graph-edits.json")).unwrap(),
        SIDECAR
    );
}

#[test]
fn accepts_endpoints_and_omits_the_track_when_its_last_key_is_deleted() {
    let original = Graph::parse(SCENE).unwrap();
    let inserted = original
        .with_inserted_adjustment_key("hand", Property::X, 0., 3.)
        .unwrap();
    let moved = inserted
        .with_moved_adjustment_key("hand", Property::X, 0., 1.)
        .unwrap();
    assert_eq!(x_keys(&moved), &[Key(1., 3., Curve::Linear)]);
    assert_eq!(x_at(&moved, 4.), 13.);
    let deleted = moved
        .with_deleted_adjustment_key("hand", Property::X, 1.)
        .unwrap();
    assert!(deleted.edit_motion("hand").is_none());
    assert_eq!(deleted.sample(4.).unwrap(), original.sample(4.).unwrap());
    assert_eq!(original.adjustment_bytes(), None);
}

#[test]
fn collisions_and_invalid_edits_leave_the_snapshot_untouched() {
    let original = Graph::parse(SCENE)
        .unwrap()
        .with_adjustments(Some(SIDECAR))
        .unwrap();
    let pose = original.sample(2.).unwrap();
    let same = original
        .with_moved_adjustment_key("hand", Property::X, 0.5, 0.5)
        .unwrap();
    assert_eq!(same.adjustment_bytes(), Some(SIDECAR));
    let insert =
        |time, delta| original.with_inserted_adjustment_key("hand", Property::X, time, delta);
    let move_key = |from, to| original.with_moved_adjustment_key("hand", Property::X, from, to);
    let curve = |time, curve| original.with_adjustment_curve("hand", Property::X, time, curve);
    let delete = |id, time| original.with_deleted_adjustment_key(id, Property::Opacity, time);
    let collision = "manual adjustment key already exists at normalized time 0.5";
    let missing = "no manual adjustment key at normalized time 0.25";
    let time_error = "expected finite keys with strictly increasing times in [0, 1]";
    for (result, expected) in [
        (insert(0.5, 99.), collision),
        (move_key(0., 0.5), collision),
        (move_key(0.25, 0.75), missing),
        (curve(0.25, Curve::Hold), missing),
        (
            delete("hand", 0.),
            "no manual adjustment key at normalized time 0",
        ),
        (
            delete("missing", 0.),
            "graph edit targets missing node 'missing'",
        ),
        (insert(-0.01, 0.), time_error),
        (move_key(0., 1.01), time_error),
        (move_key(0., f64::NAN), time_error),
        (
            insert(0.25, 10_001.),
            "node 'hand' edit delta 'x' exceeds supported limits",
        ),
        (
            curve(0.5, Curve::Bezier([-0.5, 0., 1., 1.])),
            "expected finite Bezier controls with time handles in [0, 1]",
        ),
        (
            curve(0.5, Curve::Bezier([0., 0., 1., 11.])),
            "node 'hand' edit delta 'x' exceeds supported limits",
        ),
    ] {
        assert_eq!(result.unwrap_err().to_string(), expected);
        assert_eq!(original.adjustment_bytes(), Some(SIDECAR));
        assert_eq!(original.sample(2.).unwrap(), pose);
    }
}

#[test]
fn existing_upsert_still_replaces_only_the_delta() {
    let original = Graph::parse(SCENE)
        .unwrap()
        .with_inserted_adjustment_key("hand", Property::X, 0., 1.)
        .unwrap()
        .with_adjustment_curve("hand", Property::X, 0., BEZIER)
        .unwrap();
    let replaced = original
        .with_adjustment_key("hand", Property::X, 0., 2.)
        .unwrap();
    assert_eq!(x_keys(&replaced), &[Key(0., 2., BEZIER)]);
    assert_eq!(x_keys(&original), &[Key(0., 1., BEZIER)]);
}
