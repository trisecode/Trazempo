#![cfg(feature = "persistence")]

use serde_json::{json, Value};
use trazempo_pose::{
    graph::{AdjustmentProperty, ArmSample, Geometry, Graph, GraphError, PathCommand, SampledNode},
    Point,
};

const HIP: &str = "lead--hip";
const LEG: &str = "lead--leg";
const FOOT: &str = "lead--foot";
const SKIN: &str = "lead--skin";

fn scene() -> Value {
    json!({"version":3, "canvas":{"width":1920,"height":1080}, "duration":2, "fps":24,
    "nodes":[
        {"id":"stage", "parent":null, "order":0, "motion":{"x":[[0,22,"hold"]]}},
        {"id":"lead", "parent":"stage", "order":0, "motion":{"x":[[0,700,"hold"]],
            "y":[[0,300,"hold"]], "rotation":[[0,90,"hold"]], "scale":[[0,2,"hold"]]}},
        {"id":HIP, "parent":"lead", "order":0, "pivot":[4,2],
            "motion":{"x":[[0,105,"linear"],[1,130,"hold"]], "y":[[0,95,"linear"],[1,100,"hold"]],
                "rotation":[[0,0,"linear"],[0.5,30,"linear"],[1,-15,"hold"]],
                "scale":[[0,1,"linear"],[0.5,1.25,"linear"],[1,0.85,"hold"]]}},
        {"id":LEG, "parent":HIP, "order":0, "parent_space_target":true,
            "arm":{"shoulder":[8,-4], "lengths":[50,40], "bend":"clockwise"},
            "motion":{"x":[[0,118,"hold"],[0.375,118,"linear"],[0.625,154,"hold"]],
                "y":[[0,158,"hold"],[0.375,158,"linear"],[0.5,136,"linear"],[0.625,158,"hold"]]}},
        {"id":"lead--thigh", "parent":LEG, "order":0, "socket":"upper"},
        {"id":"lead--shin", "parent":LEG, "order":1, "socket":"forearm"},
        {"id":FOOT, "parent":LEG, "order":2, "socket":"wrist"},
        {"id":SKIN, "parent":LEG, "order":3,
            "shape":{"geometry":{"kind":"path","commands":[
                {"op":"move_to","to":[0,0]}, {"op":"line_to","to":[0,0]},
                {"op":"line_to","to":[12,0]}]}, "stroke":{"color":[0,0,0,255],"width":1}},
            "deform":{"anchors":["upper","forearm","wrist"]}}
    ]})
}

fn parse(doc: &Value) -> Result<Graph, GraphError> {
    Graph::parse(doc.to_string().as_bytes())
}

fn node<'s, 'g>(samples: &'s [SampledNode<'g>], id: &str) -> &'s SampledNode<'g> {
    samples.iter().find(|p| p.node.id() == id).unwrap()
}

fn close(Point(x, y): Point, Point(a, b): Point) {
    assert!((x - a).hypot(y - b) <= 1e-9, "({x}, {y}) != ({a}, {b})");
}

fn check_geometry(g: &Graph, seconds: f64, solve_frame: &str) -> ArmSample {
    let arm = g.sample_arm(LEG, seconds).unwrap().unwrap();
    let samples = g.sample(seconds).unwrap();
    let frame = node(&samples, solve_frame).world_transform;
    let joint = |[x, y]: [f64; 2]| frame.map_point(Point(x, y));
    let world = |id, point| node(&samples, id).world_transform.map_point(point);
    let shoulder = world(HIP, Point(8., -4.));
    let elbow = joint(arm.joints.elbow);
    let wrist = joint(arm.joints.wrist);
    close(joint(arm.joints.shoulder), shoulder);
    close(world(LEG, Point(0., 0.)), joint(arm.target));
    close(world("lead--thigh", Point(0., 0.)), shoulder);
    close(world("lead--shin", Point(0., 0.)), elbow);
    close(world(FOOT, Point(0., 0.)), wrist);
    let toe = joint([arm.joints.wrist[0] + 12., arm.joints.wrist[1]]);
    close(world(FOOT, Point(12., 0.)), toe);
    let local_foot = node(&samples, FOOT).local_transform;
    let local_leg = node(&samples, LEG).local_transform;
    for (p, expected) in [(Point(0., 0.), wrist), (Point(12., 0.), toe)] {
        close(
            world(HIP, local_leg.map_point(local_foot.map_point(p))),
            expected,
        );
    }

    let shape = g.sample_shape(SKIN, seconds).unwrap().unwrap();
    let Geometry::Path { commands } = shape.geometry() else {
        panic!("expected leg path")
    };
    let [PathCommand::MoveTo { to: hip }, PathCommand::LineTo { to: knee }, PathCommand::LineTo { to: foot }] =
        commands.as_slice()
    else {
        panic!("expected three anchors")
    };
    for (point, expected) in [(*hip, shoulder), (*knee, elbow), (*foot, toe)] {
        close(world(SKIN, point), expected);
    }
    arm
}

#[test]
fn weight_transfer_lift_step_and_replant_at_24_fps_and_subframes_after_hip_edits() {
    let graph = parse(&scene()).unwrap();
    let mut edited = parse(&scene()).unwrap();
    for (property, delta) in [
        (AdjustmentProperty::X, 3.),
        (AdjustmentProperty::Y, -2.),
        (AdjustmentProperty::Rotation, 12.),
        (AdjustmentProperty::Scale, 0.1),
    ] {
        edited = edited
            .with_adjustment_key(HIP, property, 0., delta)
            .unwrap();
    }
    assert_ne!(
        graph.sample_arm(LEG, 0.75).unwrap(),
        edited.sample_arm(LEG, 0.75).unwrap()
    );
    for g in [&graph, &edited] {
        for tick in (-1i32..=193).rev() {
            let seconds = f64::from(tick) / (4. * f64::from(g.fps()));
            let [x, y] = match tick {
                ..=72 => [118., 158.],
                120.. => [154., 158.],
                t => [
                    118. + f64::from(t - 72) * 0.75,
                    136. + f64::from((t - 96).abs()) * (22. / 24.),
                ],
            };
            let arm = check_geometry(g, seconds, "lead");
            close(Point(arm.target[0], arm.target[1]), Point(x, y));
            let [wx, wy] = arm.joints.wrist;
            close(Point(wx, wy), Point(x, y));
            assert!(arm.is_reachable());
            let samples = g.sample(seconds).unwrap();
            close(
                node(&samples, FOOT)
                    .world_transform
                    .map_point(Point(0., 0.)),
                Point(722. - 2. * y, 300. + 2. * x),
            );
            for (id, length, end) in [
                ("lead--thigh", 50., "lead--shin"),
                ("lead--shin", 40., FOOT),
            ] {
                close(
                    node(&samples, id)
                        .world_transform
                        .map_point(Point(length, 0.)),
                    node(&samples, end).world_transform.map_point(Point(0., 0.)),
                );
            }
        }
    }
    assert_eq!(graph.adjustment_bytes(), None);
}

#[test]
fn clamps_both_reach_limits_and_applies_target_edits_in_plant_space() {
    let mut doc = scene();
    doc["nodes"][2]["motion"] = json!({});
    doc["nodes"][3]["motion"] = json!({"x":[[0,18,"hold"]], "y":[[0,-4,"hold"]]});
    let graph = parse(&doc).unwrap();
    for (dx, x, solved) in [
        (-8., 10., 18.),
        (0., 18., 18.),
        (80., 98., 98.),
        (90., 108., 98.),
    ] {
        let edited = graph
            .with_adjustment_key(LEG, AdjustmentProperty::X, 0., dx)
            .unwrap();
        let arm = check_geometry(&edited, 0.5, "lead");
        assert_eq!(arm.target, [x, -4.]);
        assert_eq!(arm.joints.wrist, [solved, -4.]);
        assert_eq!(arm.is_reachable(), x == solved);
    }
}

#[test]
fn rejects_unsupported_records_and_collapsed_hip_samples() {
    let doc = scene();
    for (path, value, reason) in [
        (
            "/nodes/3/parent",
            json!(null),
            "node 'lead--leg' parent_space_target requires a parent",
        ),
        (
            "/nodes/3/max_stretch",
            json!(2),
            "node 'lead--leg' parent_space_target cannot be combined with max_stretch",
        ),
        (
            "/nodes/3/socket",
            json!("wrist"),
            "node 'lead--leg' parent_space_target cannot be combined with socket",
        ),
        (
            "/nodes/4/parent_space_target",
            json!(true),
            "node 'lead--thigh' parent_space_target requires an arm",
        ),
    ] {
        let mut invalid = doc.clone();
        let node = invalid
            .pointer_mut(path.rsplit_once('/').unwrap().0)
            .unwrap();
        node[path.rsplit_once('/').unwrap().1] = value;
        assert_eq!(parse(&invalid).unwrap_err().to_string(), reason);
    }
    let mut socket_parent = doc.clone();
    socket_parent["nodes"][1]["motion"] = json!({});
    socket_parent["nodes"][1]["arm"] = doc["nodes"][3]["arm"].clone();
    socket_parent["nodes"][2]["socket"] = json!("wrist");
    assert_eq!(
        parse(&socket_parent).unwrap_err().to_string(),
        "node 'lead--leg' parent_space_target requires a non-arm, non-socket parent"
    );
    for value in [json!(null), json!("true"), json!(1)] {
        let mut invalid = doc.clone();
        invalid["nodes"][3]["parent_space_target"] = value;
        assert!(matches!(parse(&invalid), Err(GraphError::Json(_))));
    }
    let graph = parse(&doc).unwrap();
    let rejected_pose = graph
        .with_adjustment_key(HIP, AdjustmentProperty::Scale, 0., -1.)
        .unwrap();
    for error in [
        rejected_pose.sample(0.).unwrap_err(),
        rejected_pose.sample_arm(LEG, 0.).unwrap_err(),
        rejected_pose.sample_shape(SKIN, 0.).unwrap_err(),
    ] {
        assert_eq!(
            error.to_string(),
            "node 'lead--leg' parent_space_target requires a representable inverse hip transform"
        );
    }
    assert!(graph.sample(0.).is_ok());
    assert_eq!(graph.adjustment_bytes(), None);
}

#[test]
fn historical_fixed_and_stretch_controllers_still_inherit_the_hip_frame() {
    let mut doc = scene();
    doc["nodes"][3]["motion"] = json!({"x":[[0,108,"hold"]], "y":[[0,-4,"hold"]]});
    doc["nodes"][3]
        .as_object_mut()
        .unwrap()
        .remove("parent_space_target");
    let arm = check_geometry(&parse(&doc).unwrap(), 1., HIP);
    assert_eq!(arm.target, [108., -4.]);
    assert_eq!(arm.joints.wrist, [98., -4.]);
    assert!(!arm.is_reachable());
    doc["nodes"][3]["parent_space_target"] = json!(false);
    doc["nodes"][3]["max_stretch"] = json!(2);
    let arm = check_geometry(&parse(&doc).unwrap(), 1., HIP);
    assert_eq!(arm.target, [108., -4.]);
    assert!(arm.is_reachable());
}
