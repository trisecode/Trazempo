#![cfg(feature = "persistence")]

use serde_json::{json, Value};
use trazempo_pose::{
    graph::{AdjustmentProperty, Geometry, Graph, GraphError, PathCommand, Shape},
    Point,
};

fn document(sleeve: Value) -> Value {
    json!({"version":3, "canvas":{"width":320,"height":200}, "duration":2, "fps":24,
        "nodes":[{"id":"arm","parent":null,"order":0,
            "arm":{"shoulder":[0,0],"lengths":[5,5],"bend":"clockwise"},
            "motion":{"x":[[0,6,"hold"],[1,0,"hold"]]}}, sleeve]})
}

fn parse(sleeve: Value) -> Result<Graph, GraphError> {
    Graph::parse(document(sleeve).to_string().as_bytes())
}

fn sleeve() -> Value {
    json!({"id":"sleeve","parent":"arm","order":0,
        "motion":{"x":[[0,1,"hold"]]},
        "shape":{"geometry":{"kind":"path","commands":[
            {"op":"move_to","to":[0,0]},
            {"op":"quad_to","control":[0,0],"to":[5,0]},
            {"op":"cubic_to","control1":[1,2],"control2":[0,0],"to":[0,0]},
            {"op":"line_to","to":[5,0]}, {"op":"close"}]},
            "fill":[1,2,3,255], "stroke":{"color":[4,5,6,255],"width":2}},
        "deform":{"anchors":["upper","forearm","forearm","wrist","forearm","wrist","upper"]}})
}

fn commands(shape: &Shape) -> &[PathCommand] {
    let Geometry::Path { commands } = shape.geometry() else {
        panic!("expected path");
    };
    commands
}

fn close(Point(x, y): Point, Point(a, b): Point) {
    assert!((x - a).hypot(y - b) < 1e-10, "({x}, {y}) != ({a}, {b})");
}

#[test]
fn ordinary_path_stays_borrowed_and_follows_the_requested_target() {
    let mut node = sleeve();
    node.as_object_mut().unwrap().remove("deform");
    let graph = parse(node)
        .unwrap()
        .with_adjustment_key("arm", AdjustmentProperty::X, 0., 20.)
        .unwrap();
    let shape = graph.sample_shape("sleeve", 0.).unwrap().unwrap();
    assert!(std::ptr::eq(
        &*shape,
        graph.node("sleeve").unwrap().shape().unwrap()
    ));
    assert_eq!(
        graph.sample(0.).unwrap()[1]
            .world_transform
            .map_point(Point(0., 0.)),
        Point(27., 0.)
    );
    assert!(graph.sample_shape("arm", 0.).unwrap().is_none());
    assert!(graph.sample_shape("missing", 0.).unwrap().is_none());
    assert_eq!(
        graph
            .sample_shape("sleeve", f64::NAN)
            .unwrap_err()
            .to_string(),
        "sample time must be finite"
    );
}

#[test]
fn anchors_follow_solved_joints_after_target_and_sleeve_edits() {
    let graph = parse(sleeve()).unwrap();
    let edited = graph
        .with_adjustment_key("arm", AdjustmentProperty::X, 0., 14.)
        .unwrap()
        .with_adjustment_key("arm", AdjustmentProperty::Y, 0., 15.)
        .unwrap()
        .with_adjustment_key("sleeve", AdjustmentProperty::Y, 0., 2.)
        .unwrap();
    for (g, [tx, ty], elbow, wrist, y) in [
        (&graph, [6., 0.], Point(3., 4.), Point(6., 0.), 0.),
        (&edited, [20., 15.], Point(4., 3.), Point(8., 6.), 2.),
    ] {
        let shape = g.sample_shape("sleeve", 0.).unwrap().unwrap();
        let authored = g.node("sleeve").unwrap().shape().unwrap();
        assert!(!std::ptr::eq(&*shape, authored));
        assert_eq!(shape.fill(), authored.fill());
        assert_eq!(shape.stroke(), authored.stroke());
        let [PathCommand::MoveTo { to: start }, PathCommand::QuadTo { control, to }, PathCommand::CubicTo {
            control1,
            control2,
            to: end,
        }, PathCommand::LineTo { to: line }, PathCommand::Close {}] = commands(&shape)
        else {
            panic!("deformation changed command topology");
        };
        let world = g.sample(0.).unwrap()[1].world_transform;
        for (&local, Point(x, py)) in [
            (start, Point(0., 0.)),
            (control, elbow),
            (to, wrist),
            (control1, Point(wrist.0 + 1., wrist.1 + 2.)),
            (control2, elbow),
            (end, wrist),
            (line, elbow),
        ] {
            close(local, Point(x - tx, py - ty));
            close(world.map_point(local), Point(x + 1., py + y));
        }
    }
    assert!(graph.adjustment_bytes().is_none());
}

fn morph() -> Value {
    let mut node = sleeve();
    let mut second = node["shape"]["geometry"]["commands"].clone();
    second[1]["control"] = json!([8, -4]);
    second[2]["control1"] = json!([5, 10]);
    second[2]["control2"] = json!([-4, 8]);
    second[2]["to"] = json!([2, 4]);
    node["deform"]["bend"] = json!({"angles":[30,150],"commands":second});
    node
}

#[test]
fn solved_bend_interpolates_bezier_controls_and_clamps_both_ends() {
    let mut node = morph();
    node["deform"]["anchors"] = json!(vec!["wrist"; 7]);
    let mut source = document(node);
    source["nodes"][0]["motion"]["x"] = json!([
        [0, 10, "hold"],
        [0.5, 50_f64.sqrt(), "hold"],
        [1, 0, "hold"]
    ]);
    let graph = Graph::parse(source.to_string().as_bytes()).unwrap();
    for (time, progress) in [(-1., 0.), (1., 0.5), (3., 1.)] {
        let shape = graph.sample_shape("sleeve", time).unwrap().unwrap();
        let [_, PathCommand::QuadTo { control, .. }, PathCommand::CubicTo {
            control1,
            control2,
            to,
        }, ..] = commands(&shape)
        else {
            panic!("expected Bézier segments");
        };
        close(*control, Point(8. * progress, -4. * progress));
        close(*control1, Point(1. + 4. * progress, 2. + 8. * progress));
        close(*control2, Point(-4. * progress, 8. * progress));
        close(*to, Point(2. * progress, 4. * progress));
    }
}

#[test]
fn malformed_deformations_do_not_load() {
    for (path, value, expected) in [
        ("/parent", json!(null), "direct parent with an arm"),
        (
            "/shape/geometry",
            json!({"kind":"rect","origin":[0,0],"size":[1,1]}),
            "requires a path shape",
        ),
        (
            "/deform/anchors",
            json!(["upper"]),
            "one anchor per path point",
        ),
        (
            "/deform/anchors",
            json!(vec!["upper"; 8]),
            "one anchor per path point",
        ),
        (
            "/deform/bend/angles",
            json!([90, 90]),
            "0 <= start < end <= 180",
        ),
        (
            "/deform/bend/angles",
            json!([-1, 90]),
            "0 <= start < end <= 180",
        ),
        (
            "/deform/bend/angles",
            json!([0, 181]),
            "0 <= start < end <= 180",
        ),
        (
            "/deform/bend/commands/2",
            json!({"op":"line_to","to":[0,0]}),
            "same path topology",
        ),
        (
            "/deform/bend/commands",
            json!([{"op":"move_to","to":[0,0]},{"op":"line_to","to":[1,0]}]),
            "same path topology",
        ),
        (
            "/deform/bend/commands/2/control1",
            json!([10001, 0]),
            "shape coordinates must be within ±10000",
        ),
        (
            "/deform/bend/commands/0",
            json!({"op":"line_to","to":[0,0]}),
            "must start with move_to",
        ),
    ] {
        let mut node = morph();
        *node.pointer_mut(path).unwrap() = value;
        let Err(GraphError::Invalid(message)) = parse(node) else {
            panic!("expected Invalid for {path}")
        };
        assert!(message.contains(expected), "{path}: {message}");
    }
    let mut node = sleeve();
    node["socket"] = json!("wrist");
    let error = parse(node).unwrap_err();
    assert_eq!(
        error.to_string(),
        "node 'sleeve' deform cannot be combined with socket"
    );
    for (path, value) in [
        ("/deform", json!(null)),
        ("/deform", json!([[]])),
        ("/deform/anchors/0", json!("elbow")),
        ("/deform/anchors/0", json!(0)),
        ("/deform/anchors/0", json!({"upper":null})),
        ("/deform/bend", json!(null)),
        ("/deform/bend/angles", json!(["0", 180])),
        ("/deform/bend/angles", json!([0])),
        ("/deform/bend/commands/1/control", json!([0, "x"])),
    ] {
        let mut node = morph();
        *node.pointer_mut(path).unwrap() = value;
        assert!(matches!(parse(node), Err(GraphError::Json(_))), "{path}");
    }
    let nonfinite = document(morph())
        .to_string()
        .replace("[30,150]", "[30,1e400]");
    assert!(matches!(
        Graph::parse(nonfinite.as_bytes()),
        Err(GraphError::Json(_))
    ));
}
