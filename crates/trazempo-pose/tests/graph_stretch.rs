#![cfg(feature = "persistence")]

use serde_json::{json, Value};
use trazempo_pose::{
    graph::{AdjustmentProperty, Geometry, Graph, GraphError, PathCommand},
    Point,
};

fn controller() -> Value {
    json!({"id":"arm","parent":null,"order":0,
        "arm":{"shoulder":[2,3],"lengths":[3,7],"bend":"clockwise"},
        "motion":{"x":[[0,8,"hold"]],"y":[[0,3,"hold"]]}})
}

fn parse(nodes: Value) -> Result<Graph, GraphError> {
    Graph::parse(
        json!({"version":3,"canvas":{"width":100,"height":100},
        "duration":1,"fps":24,"nodes":nodes})
        .to_string()
        .as_bytes(),
    )
}

fn close([x, y]: [f64; 2], [a, b]: [f64; 2]) {
    assert!((x - a).hypot(y - b) < 1e-10, "({x}, {y}) != ({a}, {b})");
}

#[test]
fn validates_controller_only_ratio_and_rejects_explicit_null() {
    let mut arm = controller();
    for value in [json!(null), json!(true), json!("2"), json!([]), json!({})] {
        arm["max_stretch"] = value;
        assert!(matches!(parse(json!([arm])), Err(GraphError::Json(_))));
    }
    for ratio in [0.999, 8.001] {
        arm["max_stretch"] = json!(ratio);
        assert_eq!(
            parse(json!([arm])).unwrap_err().to_string(),
            "node 'arm' max_stretch must be in [1, 8]"
        );
    }
    let plain = json!({"id":"plain","parent":null,"order":0,"max_stretch":2});
    assert_eq!(
        parse(json!([plain])).unwrap_err().to_string(),
        "node 'plain' max_stretch requires an arm"
    );
    for ratio in [1., 1.5, 8.] {
        arm["max_stretch"] = json!(ratio);
        assert!(parse(json!([arm])).is_ok());
    }
}

#[test]
fn extension_is_proportional_continuous_and_capped() {
    let mut arm = controller();
    let fixed = parse(json!([arm])).unwrap();
    arm["max_stretch"] = json!(1);
    let unity = parse(json!([arm])).unwrap();
    for (time, x) in [(0., -4.), (0.5, 0.), (1., 40.)] {
        let sample = |g: &Graph| {
            g.with_adjustment_key("arm", AdjustmentProperty::X, time, x)
                .unwrap()
                .sample_arm("arm", time)
                .unwrap()
                .unwrap()
        };
        assert_eq!(sample(&fixed), sample(&unity));
    }
    for side in ["clockwise", "counterclockwise"] {
        arm["arm"]["bend"] = json!(side);
        arm["max_stretch"] = json!(2);
        // Diagonal past natural reach (hypot(11, 11) is not an integer).
        arm["motion"] = json!({"x":[[0,8,"linear"],[0.25,11.999999,"linear"],
            [0.5,12,"linear"],[0.75,13,"linear"],[1,17,"hold"]],
            "y":[[0,3,"hold"],[0.75,14,"hold"],[1,23,"hold"]]});
        let graph = parse(json!([arm])).unwrap();
        let pose = |t| graph.sample_arm("arm", t).unwrap().unwrap().joints;
        let bend = if side == "clockwise" { 1. } else { -1. };
        for t in [0., 0.25] {
            assert!((pose(t).elbow[1] - 3.) * bend > 0.);
        }
        assert!((pose(0.25).elbow[1] - 3.).abs() < 0.003);
        close(pose(0.5).elbow, [5., 3.]);
        close(pose(0.75).elbow, [5.3, 6.3]);
        assert_eq!(pose(0.75).wrist, [13., 14.]);
        close(pose(1.).elbow, [5.6, 7.8]);
        close(pose(1.).wrist, [14., 19.]);
    }
}

#[test]
fn edited_anchors_stretch_along_links_without_scaling_sockets_or_strokes() {
    let mut arm = controller();
    arm["max_stretch"] = json!(2);
    let graph = parse(json!([arm,
        {"id":"wrist","parent":"arm","order":0,"socket":"wrist"},
        {"id":"upper","parent":"arm","order":0,"socket":"upper"},
        {"id":"sleeve","parent":"arm","order":0,
         "shape":{"geometry":{"kind":"path","commands":[
             {"op":"move_to","to":[0,0]},
             {"op":"cubic_to","control1":[3,2],"control2":[7,2],"to":[1,0]}]},
             "stroke":{"color":[40,50,60,255],"width":2}},
         "deform":{"anchors":["upper","upper","forearm","wrist"],
             "bend":{"angles":[0,90],"commands":[{"op":"move_to","to":[0,0]},
             {"op":"cubic_to","control1":[3,9],"control2":[7,9],"to":[1,0]}]}}}
    ]))
    .unwrap();
    for (delta, elbow, wrist) in [(9., 6.5, 17.), (30., 8., 22.)] {
        let edited = graph
            .with_adjustment_key("arm", AdjustmentProperty::X, 0., delta)
            .unwrap();
        let shape = edited.sample_shape("sleeve", 0.).unwrap().unwrap();
        assert_eq!(
            shape.stroke(),
            graph.node("sleeve").unwrap().shape().unwrap().stroke()
        );
        let Geometry::Path { commands } = shape.geometry() else {
            panic!("expected path")
        };
        let [PathCommand::MoveTo { to: start }, PathCommand::CubicTo {
            control1,
            control2,
            to,
        }] = commands.as_slice()
        else {
            panic!("expected cubic")
        };
        let nodes = edited.sample(0.).unwrap();
        let map = |id, point| {
            let Point(x, y) = nodes
                .iter()
                .find(|p| p.node.id() == id)
                .unwrap()
                .world_transform
                .map_point(point);
            [x, y]
        };
        for (local, expected) in [
            (start, [2., 3.]),
            (control1, [elbow, 5.]),
            (control2, [wrist, 5.]),
            (to, [wrist + 1., 3.]),
        ] {
            close(map("sleeve", *local), expected);
        }
        close(map("upper", Point(1., 1.)), [3., 4.]);
        close(map("wrist", Point(1., 1.)), [wrist + 1., 4.]);
    }
    assert_eq!(
        graph.sample_arm("arm", 0.).unwrap().unwrap().joints.wrist,
        [8., 3.]
    );
    assert_eq!(graph.adjustment_bytes(), None);
}
