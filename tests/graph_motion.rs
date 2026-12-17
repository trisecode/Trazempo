#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Command};
use trazempo_pose::{
    Point,
    graph::{Graph, SampledNode, Transform},
    timeline::Curve,
};

fn scene(nodes: Value) -> String {
    json!({"version":3, "canvas":{"width":1920,"height":1080}, "duration":4, "fps":24, "nodes":nodes}).to_string()
}

fn parse(nodes: Value) -> Graph {
    Graph::parse(scene(nodes).as_bytes()).unwrap()
}

#[test]
fn accepts_motion_and_pivots_without_changing_draw_order() {
    let graph = parse(json!([
        {"id":"hand", "parent":"actor", "order":-3, "pivot":[2,3], "motion":{"rotation":[[0,90,"hold"]]}},
        {"id":"actor", "parent":null, "order":0, "motion":{"x":[[0,10,"ease_in"],[1,30,"linear"]]}},
        {"id":"title", "parent":null, "order":1}
    ]));
    assert_eq!(
        graph.draw_order().map(|node| node.id()).collect::<Vec<_>>(),
        ["actor", "hand", "title"]
    );
    let hand = graph.node("hand").unwrap();
    assert_eq!(hand.parent(), Some("actor"));
    assert_eq!(hand.pivot(), Point(2., 3.));
    let key = hand.motion().unwrap().rotation.as_ref().unwrap().keys()[0];
    assert_eq!((key.0, key.1, key.2), (0., 90., Curve::Hold));
}

#[test]
fn rejects_out_of_bounds_motion_and_pivots() {
    for (fields, message) in [
        (
            json!({"pivot":[0,10001]}),
            "pivot coordinates must be within ±10000",
        ),
        (
            json!({"motion":{"x":[[0,-10001,"linear"]]}}),
            "motion 'x' exceeds supported limits",
        ),
        (
            json!({"motion":{"y":[[0,10001,"linear"]]}}),
            "motion 'y' exceeds supported limits",
        ),
        (
            json!({"motion":{"rotation":[[0,3601,"linear"]]}}),
            "motion 'rotation' exceeds supported limits",
        ),
        (
            json!({"motion":{"scale":[[0,-1,"linear"]]}}),
            "motion 'scale' exceeds supported limits",
        ),
        (
            json!({"motion":{"scale":[[0,10001,"linear"]]}}),
            "motion 'scale' exceeds supported limits",
        ),
        (
            json!({"motion":{"opacity":[[0,1.01,"linear"]]}}),
            "motion 'opacity' exceeds supported limits",
        ),
        (
            json!({"motion":{"x":[[0,0,{"bezier":[0,11,1,1]}]]}}),
            "motion 'x' exceeds supported limits",
        ),
        (
            json!({"motion":{"x":(0..=256).map(|i| json!([f64::from(i)/256.,0,"linear"])).collect::<Vec<_>>()}}),
            "motion 'x' exceeds supported limits",
        ),
    ] {
        let mut node = json!({"id":"a", "parent":null, "order":0});
        node.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        let error = Graph::parse(scene(json!([node])).as_bytes()).unwrap_err();
        assert_eq!(error.to_string(), format!("node 'a' {message}"));
    }
    let keys: Vec<_> = (0..256)
        .map(|i| json!([f64::from(i) / 255., 10000, "linear"]))
        .collect();
    parse(
        json!([{"id":"a", "parent":null, "order":0, "pivot":[-10000,10000], "motion":{
            "x":keys, "y":[[0,-10000,"linear"]], "rotation":[[0,-3600,{"bezier":[0,-10,1,10]}],[1,3600,"linear"]],
            "scale":[[0,0,"hold"],[1,10000,"linear"]], "opacity":[[0,0,"linear"],[1,1,"linear"]]
        }}]),
    );
}

#[test]
fn requires_named_motion_and_valid_timeline_keys_without_writing() {
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    let output = Command::new("mktemp").arg("-d").output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let dir = Scratch(String::from_utf8(output.stdout).unwrap().trim_end().into());
    fs::write(dir.0.join("scene.json"), b"legacy scene").unwrap();
    fs::write(dir.0.join("edits.json"), b"legacy edits").unwrap();
    let graph_path = dir.0.join("graph.json");
    let snapshot = || {
        let mut entries: Vec<_> = fs::read_dir(&dir.0)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                (
                    entry.file_name(),
                    fs::read(entry.path()).unwrap(),
                    entry.metadata().unwrap().modified().unwrap(),
                )
            })
            .collect();
        entries.sort();
        entries
    };
    for fields in [
        r#""pivot":null"#,
        r#""pivot":[0]"#,
        r#""pivot":[0,0,0]"#,
        r#""pivot":[0,1e400]"#,
        r#""pivot":[0,0],"pivot":[0,0]"#,
        r#""motion":null"#,
        r#""motion":[null,null,null,null,null]"#,
        r#""motion":{},"motion":{}"#,
        r#""motion":{"x":null}"#,
        r#""motion":{"x":[],"x":[[0,0,"linear"]]}"#,
        r#""motion":{"x":[[0,0,"linear"]],"x":[[0,0,"linear"]]}"#,
        r#""motion":{"shoulder":[[0,0,"linear"]]}"#,
        r#""motion":{"x":[]}"#,
        r#""motion":{"x":[[0,0]]}"#,
        r#""motion":{"x":[[0,0,"linear",0]]}"#,
        r#""motion":{"x":[[0,1e400,"linear"]]}"#,
        r#""motion":{"x":[[0,0,"linear"],[0,1,"linear"]]}"#,
        r#""motion":{"x":[[1,0,"linear"],[0,1,"linear"]]}"#,
        r#""motion":{"x":[[-0.1,0,"linear"]]}"#,
        r#""motion":{"x":[[1.1,0,"linear"]]}"#,
        r#""motion":{"x":[[0,0,"step"]]}"#,
        r#""motion":{"x":[[0,0,{"bezier":[-0.1,0,1,1]}]]}"#,
    ] {
        let input = scene(json!([])).replace(
            "[]",
            &format!(r#"[{{"id":"a","parent":null,"order":0,{fields}}}]"#),
        );
        fs::write(&graph_path, &input).unwrap();
        let before = snapshot();
        for result in [Graph::parse(input.as_bytes()), Graph::load(&dir.0)] {
            assert_eq!(
                result.unwrap_err().to_string(),
                "invalid JSON in graph.json",
                "{fields}"
            );
        }
        assert_eq!(snapshot(), before, "{fields}");
    }
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-10, "{actual} != {expected}");
}

fn mapped(transform: Transform, point: Point, expected: Point) {
    let Point(x, y) = transform.map_point(point);
    close(x, expected.0);
    close(y, expected.1);
}

#[test]
fn samples_two_independent_characters_and_composes_parent_first() {
    let graph = parse(json!([
        {"id":"right-arm", "parent":"right", "order":0, "motion":{"y":[[0,7,"linear"]]}},
        {"id":"right", "parent":null, "order":0, "motion":{"x":[[0,-10,{"bezier":[0,0,1,1]}],[1,-50,"linear"]]}},
        {"id":"left-arm", "parent":"left", "order":0, "pivot":[3,1], "motion":{
            "x":[[0,6,"linear"]], "y":[[0,2,"linear"]], "rotation":[[0,-90,"linear"]], "opacity":[[0,0.4,"linear"]]
        }},
        {"id":"left", "parent":null, "order":0, "pivot":[2,3], "motion":{
            "x":[[0.25,0,"ease_in"],[0.75,40,"linear"]], "y":[[0,-4,"linear"],[1,12,"linear"]],
            "rotation":[[0,90,"hold"],[1,-90,"linear"]], "scale":[[0,1,"ease_out"],[1,3,"linear"]], "opacity":[[0,0.5,"linear"]]
        }}
    ]));
    let frame = graph.sample(2.).unwrap();
    assert_eq!(
        frame
            .iter()
            .map(|entry| (entry.node.id(), entry.depth))
            .collect::<Vec<_>>(),
        [("left", 0), ("left-arm", 1), ("right", 0), ("right-arm", 1)]
    );
    let [left, arm, right, right_arm] = &frame[..] else {
        unreachable!()
    };
    mapped(left.local_transform, Point(2., 3.), Point(12., 7.));
    mapped(left.local_transform, Point(3., 3.), Point(12., 9.5));
    assert_eq!(left.local_transform, left.world_transform);
    assert_eq!((left.local_opacity, left.world_opacity), (0.5, 0.5));
    mapped(arm.local_transform, Point(3., 1.), Point(9., 3.));
    mapped(arm.world_transform, Point(3., 1.), Point(12., 24.5));
    mapped(arm.world_transform, Point(1., 0.), Point(7., 22.));
    assert_eq!((arm.local_opacity, arm.world_opacity), (0.4, 0.2));
    mapped(right.world_transform, Point(0., 0.), Point(-30., 0.));
    mapped(right_arm.local_transform, Point(0., 0.), Point(0., 7.));
    mapped(right_arm.world_transform, Point(0., 0.), Point(-30., 7.));
    assert_eq!((right_arm.local_opacity, right_arm.world_opacity), (1., 1.));
    assert_eq!(graph.sample(-1.).unwrap(), graph.sample(0.).unwrap());
    assert_eq!(graph.sample(5.).unwrap(), graph.sample(4.).unwrap());
    mapped(
        graph.sample(1.).unwrap()[0].world_transform,
        Point(2., 3.),
        Point(2., 3.),
    );
    mapped(
        graph.sample(3.).unwrap()[0].world_transform,
        Point(2., 3.),
        Point(42., 11.),
    );
    mapped(
        graph.sample(4.).unwrap()[0].world_transform,
        Point(3., 3.),
        Point(42., 12.),
    );
    assert_eq!(graph.sample(2.).unwrap(), frame);
}

#[test]
fn samples_variable_length_chains_iteratively_and_preserves_static_nodes() {
    for count in [1usize, 5, 4096] {
        let nodes: Vec<_> = (0..count).rev().map(|i| {
            let mut node = json!({"id":format!("n{i}"), "parent":i.checked_sub(1).map(|p| format!("n{p}")), "order":0});
            if i % 2 == 0 { node["motion"] = json!({"x":[[0,1,"hold"]]}); }
            node
        }).collect();
        let graph = parse(json!(nodes));
        let frame = graph.sample(1.).unwrap();
        assert_eq!(frame.len(), count);
        for (i, (sample, node)) in frame.iter().zip(graph.draw_order()).enumerate() {
            let SampledNode {
                local_transform,
                world_transform,
                depth,
                local_opacity,
                world_opacity,
                ..
            } = *sample;
            assert!(std::ptr::eq(node, sample.node));
            assert_eq!(depth, i);
            assert_eq!((local_opacity, world_opacity), (1., 1.));
            mapped(
                local_transform,
                Point(1., 2.),
                Point(if i % 2 == 0 { 2. } else { 1. }, 2.),
            );
            mapped(
                world_transform,
                Point(1., 2.),
                Point((i / 2 + 2) as f64, 2.),
            );
        }
    }
    let graph = parse(
        json!([{"id":"plain", "parent":null, "order":0}, {"id":"empty-motion", "parent":null, "order":1, "motion":{}}]),
    );
    for sample in graph.sample(2.).unwrap() {
        assert_eq!(sample.node.pivot(), Point(0., 0.));
        assert_eq!(sample.local_transform, Transform::IDENTITY);
        assert_eq!(sample.world_transform, Transform::IDENTITY);
        assert_eq!((sample.local_opacity, sample.world_opacity), (1., 1.));
    }
    assert!(parse(json!([])).sample(2.).unwrap().is_empty());
}

#[test]
fn preserves_curve_overshoot_but_clamps_opacity_and_negative_scale() {
    let graph = parse(json!([
        {"id":"over", "parent":null, "order":0, "motion":{
            "x":[[0,0,{"bezier":[0,3,1,3]}],[1,1,"linear"]],
            "scale":[[0,1,{"bezier":[0,3,1,3]}],[1,0,"linear"]],
            "opacity":[[0,0,{"bezier":[0,3,1,3]}],[1,1,"linear"]]
        }},
        {"id":"under", "parent":null, "order":1, "motion":{
            "opacity":[[0,0,{"bezier":[0,-3,1,-3]}],[1,1,"linear"]],
            "y":[[0,0,"ease_in_out"],[1,16,"linear"]]
        }}
    ]));
    let frame = graph.sample(2.).unwrap();
    mapped(frame[0].local_transform, Point(42., 42.), Point(2.375, 0.));
    assert_eq!(frame[0].local_opacity, 1.);
    assert_eq!(frame[1].local_opacity, 0.);
    mapped(
        graph.sample(1.).unwrap()[1].local_transform,
        Point(0., 0.),
        Point(0., 2.5),
    );
}

#[test]
fn rejects_non_finite_times_and_world_transform_overflow_at_sample_time() {
    let nodes: Vec<_> = (0..10usize)
        .map(|i| {
            json!({
                "id":format!("n{i}"), "parent":i.checked_sub(1).map(|p| format!("n{p}")), "order":0,
                "motion":{"scale":[[0,1,"linear"],[1,10000,"linear"]]}
            })
        })
        .collect();
    let graph = parse(json!(nodes));
    for seconds in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            graph.sample(seconds).unwrap_err().to_string(),
            "sample time must be finite"
        );
    }
    assert!(graph.sample(0.).is_ok());
    assert_eq!(
        graph.sample(4.).unwrap_err().to_string(),
        "node 'n9' world transform exceeds finite f32 range"
    );
    assert!(graph.sample(0.).is_ok());
}
