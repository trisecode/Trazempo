#![cfg(feature = "persistence")]

use serde_json::{json, Value};
use trazempo_pose::{
    graph::{AdjustmentProperty, Graph, GraphError, SampledNode, Transform},
    Point,
};

fn parse(nodes: Value) -> Result<Graph, GraphError> {
    Graph::parse(
        &serde_json::to_vec(&json!({
            "version": 3, "canvas": {"width": 320, "height": 200},
            "duration": 2, "fps": 24, "nodes": nodes
        }))
        .unwrap(),
    )
}

fn controller() -> Value {
    json!({
        "id": "actor--arm", "parent": null, "order": 0,
        "arm": {"shoulder": [2, 3], "lengths": [5, 5], "bend": "clockwise"},
        "motion": {"x": [[0, 6, "linear"], [1, 10, "hold"]], "y": [[0, 3, "hold"]]}
    })
}

fn close(Point(x, y): Point, Point(a, b): Point) {
    assert!((x - a).hypot(y - b) < 1e-12, "({x}, {y}) != ({a}, {b})");
}

#[test]
fn sockets_compose_under_transformed_parent_and_keep_local_motion() {
    let mut arm = controller();
    arm["parent"] = json!("actor");
    arm["motion"]["opacity"] = json!([[0, 0.5, "hold"]]);
    let graph = parse(json!([
        {"id":"actor", "parent":null, "order":0,
         "motion":{"x":[[0,100,"hold"]], "y":[[0,50,"hold"]],
                   "rotation":[[0,90,"hold"]], "scale":[[0,2,"linear"],[1,0,"hold"]],
                   "opacity":[[0,0.5,"hold"]]}},
        arm,
        {"id":"actor--upper", "parent":"actor--arm", "order":0, "socket":"upper"},
        {"id":"actor--forearm", "parent":"actor--arm", "order":1, "socket":"forearm"},
        {"id":"actor--hand", "parent":"actor--arm", "order":2, "socket":"wrist",
         "motion":{"x":[[0,1,"hold"]], "rotation":[[0,90,"hold"]]}},
        {"id":"actor--cup", "parent":"actor--hand", "order":0,
         "motion":{"x":[[0,2,"hold"]]}},
        {"id":"actor--label", "parent":"actor--arm", "order":3}
    ]))
    .unwrap();
    let pose = graph.sample(0.).unwrap();
    assert_eq!(
        pose.iter().map(|p| p.depth).collect::<Vec<_>>(),
        [0, 1, 2, 2, 2, 3, 2]
    );
    let world = |i: usize, point| pose[i].world_transform.map_point(point);
    let elbow = Point(100. - 2. * (3. + 21_f64.sqrt()), 58.);
    close(world(2, Point(0., 0.)), Point(94., 54.));
    close(world(2, Point(5., 0.)), elbow);
    close(world(3, Point(0., 0.)), elbow);
    close(world(3, Point(5., 0.)), Point(94., 62.));
    close(world(4, Point(0., 0.)), Point(94., 64.));
    close(world(5, Point(0., 0.)), Point(90., 64.));
    close(world(6, Point(0., 0.)), Point(94., 62.));
    assert_eq!(pose[5].world_opacity, 0.25);
    let arm = graph.sample_arm("actor--arm", 0.).unwrap().unwrap();
    assert_eq!(arm.target, [6., 3.]);
    assert_eq!(arm.joints.shoulder, [2., 3.]);
    close(
        Point(arm.joints.elbow[0], arm.joints.elbow[1]),
        Point(4., 3. + 21_f64.sqrt()),
    );
    assert_eq!(arm.joints.wrist, [6., 3.]);
    close(
        graph.sample(2.).unwrap()[5]
            .world_transform
            .map_point(Point(0., 0.)),
        Point(100., 50.),
    );
}

#[test]
fn target_sidecar_does_not_become_the_clamped_wrist() {
    let mut arm = controller();
    arm["arm"]["bend"] = json!("counterclockwise");
    let graph = parse(json!([
        arm,
        {"id":"hand", "parent":"actor--arm", "order":0, "socket":"wrist"},
        {"id":"upper", "parent":"actor--arm", "order":1, "socket":"upper"}
    ]))
    .unwrap();
    close(
        graph.sample(1.).unwrap()[2]
            .world_transform
            .map_point(Point(5., 0.)),
        Point(5., -1.),
    );
    let bytes = br#"{"version":3,"nodes":[{"id":"actor--arm","deltas":{"x":[[0,24,"hold"]]}}]}"#;
    let adjusted = graph.with_adjustments(Some(bytes)).unwrap();
    let edited = adjusted
        .with_adjustment_key("actor--arm", AdjustmentProperty::Y, 0.5, 40.)
        .unwrap();
    for (candidate, [x, y], [wx, wy]) in [
        (&adjusted, [32., 3.], [12., 3.]),
        (&edited, [32., 43.], [8., 11.]),
    ] {
        let pose = candidate.sample(1.).unwrap();
        let arm = candidate.sample_arm("actor--arm", 1.).unwrap().unwrap();
        assert_eq!(arm.target, [x, y]);
        assert_eq!(arm.joints.shoulder, [2., 3.]);
        close(
            Point(arm.joints.wrist[0], arm.joints.wrist[1]),
            Point(wx, wy),
        );
        assert_eq!(
            pose[0].local_transform.map_point(Point(0., 0.)),
            Point(x, y)
        );
        close(
            pose[1].world_transform.map_point(Point(0., 0.)),
            Point(wx, wy),
        );
        close(
            pose[1].world_transform.map_point(Point(1., 0.)),
            Point(wx + 1., wy),
        );
        assert_eq!(candidate.sample_arm("hand", 1.).unwrap(), None);
    }
    assert_eq!(adjusted.adjustment_bytes(), Some(bytes.as_slice()));
    assert_eq!(graph.adjustment_bytes(), None);
    assert_eq!(
        graph.sample(1.).unwrap()[1].local_transform,
        Transform::IDENTITY
    );
}

#[test]
fn invalid_arm_and_socket_records_are_rejected() {
    for value in [
        json!(null),
        json!([[2, 3], [5, 5], "clockwise"]),
        json!({"shoulder":[0,0],"lengths":[5,5],"bend":"left"}),
        json!({"shoulder":[0,0],"lengths":[5,5],"bend":"clockwise","target":"hand"}),
    ] {
        let mut node = controller();
        node["arm"] = value;
        assert!(matches!(parse(json!([node])), Err(GraphError::Json(_))));
    }
    for (field, value) in [
        ("lengths", json!([0, 5])),
        ("lengths", json!([5, 10001])),
        ("shoulder", json!([10001, 0])),
    ] {
        let mut node = controller();
        node["arm"][field] = value;
        assert!(
            matches!(parse(json!([node])), Err(GraphError::Invalid(_))),
            "{field}"
        );
    }
    for (field, value) in [
        ("pivot", json!([1, 0])),
        (
            "shape",
            json!({"geometry":{"kind":"rect","origin":[0,0],"size":[5,5]},"fill":[0,0,0,255]}),
        ),
        ("motion", json!({"rotation":[[0,0,"hold"]]})),
        ("motion", json!({"scale":[[0,1,"hold"]]})),
    ] {
        let mut node = controller();
        node[field] = value;
        assert!(
            matches!(parse(json!([node])), Err(GraphError::Invalid(_))),
            "{field}"
        );
    }
    for parent in [json!(null), json!("plain")] {
        assert!(matches!(
            parse(json!([
                {"id":"plain", "parent":null, "order":0},
                {"id":"socket", "parent":parent, "order":1, "socket":"upper"}
            ])),
            Err(GraphError::Invalid(_))
        ));
    }
    for socket in [json!(null), json!("elbow")] {
        assert!(matches!(
            parse(json!([
                controller(), {"id":"child", "parent":"actor--arm", "order":0, "socket":socket}
            ])),
            Err(GraphError::Json(_))
        ));
    }
}

#[test]
fn rejects_rotation_and_scale_on_arm_without_dropping_orphan_or_ordinary_tracks() {
    let graph = parse(json!([
        controller(), {"id":"plain", "parent":null, "order":1}
    ]))
    .unwrap();
    let bytes = br#"{"version":3,"nodes":[{"id":"plain","deltas":{"scale":[[0,1,"hold"]]}},{"id":"orphan","deltas":{"rotation":[[0,-10,"hold"]]}}]}"#;
    let candidate = graph.with_adjustments(Some(bytes)).unwrap();
    for (property, key) in [
        (AdjustmentProperty::Rotation, "rotation"),
        (AdjustmentProperty::Scale, "scale"),
    ] {
        let rejected =
            json!({"version":3,"nodes":[{"id":"actor--arm","deltas":{(key):[[0,1,"hold"]]}}]});
        assert!(matches!(
            candidate.with_adjustments(Some(rejected.to_string().as_bytes())),
            Err(GraphError::Invalid(_))
        ));
        assert!(matches!(
            candidate.with_adjustment_key("actor--arm", property, 0., 1.),
            Err(GraphError::Invalid(_))
        ));
        assert_eq!(candidate.adjustment_bytes(), Some(bytes.as_slice()));
        assert_eq!(
            candidate.warnings().collect::<Vec<_>>(),
            ["graph edit targets missing node 'orphan'"]
        );
        assert_eq!(candidate.sample(0.).unwrap()[1].world_transform.xx, 2.);
    }
}

#[test]
fn legacy_sample_and_sidecar_remain_exact() {
    let graph = parse(json!([
        {"id":"root", "parent":null, "order":0,
         "motion":{"scale":[[0,2,"hold"]], "opacity":[[0,0.5,"hold"]]}},
        {"id":"child", "parent":"root", "order":0, "pivot":[3,4],
         "motion":{"x":[[0,1,"hold"]], "scale":[[0,0,"hold"]]}}
    ]))
    .unwrap();
    let bytes = br#" { "version": 3, "nodes": [{"id":"child", "deltas":{"y":[[0,2,"hold"]]}}]} "#;
    let adjusted = graph.with_adjustments(Some(bytes)).unwrap();
    assert_eq!(adjusted.adjustment_bytes(), Some(bytes.as_slice()));
    assert_eq!(
        adjusted.sample(1.).unwrap()[1],
        SampledNode {
            node: adjusted.node("child").unwrap(),
            depth: 1,
            local_transform: Transform {
                xx: 0.,
                xy: -0.,
                tx: 4.,
                yx: 0.,
                yy: 0.,
                ty: 6.
            },
            world_transform: Transform {
                xx: 0.,
                xy: 0.,
                tx: 8.,
                yx: 0.,
                yy: 0.,
                ty: 12.
            },
            local_opacity: 1.,
            world_opacity: 0.5,
        }
    );
}

#[test]
fn bend_and_socket_require_json_strings() {
    for bend in [
        json!({"clockwise": null}),
        json!({"counterclockwise": null}),
    ] {
        let mut arm = controller();
        arm["arm"]["bend"] = bend;
        assert!(matches!(parse(json!([arm])), Err(GraphError::Json(_))));
    }
    for socket in [
        json!({"upper": null}),
        json!({"forearm": null}),
        json!({"wrist": null}),
    ] {
        assert!(matches!(
            parse(json!([
                controller(),
                {"id":"hand","parent":"actor--arm","order":0,"socket":socket}
            ])),
            Err(GraphError::Json(_))
        ));
    }
}
