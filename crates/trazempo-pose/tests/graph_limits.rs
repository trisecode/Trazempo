#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use trazempo_pose::{
    Point,
    graph::{AdjustmentProperty, Arm, ArmSample, Graph, GraphError},
    ik::{ElbowSide, solve_two_link},
};

fn arm(lengths: [f64; 2], target: [f64; 2]) -> Value {
    json!({"id":"limb", "parent":null, "order":0,
        "arm":{"shoulder":[0,0], "lengths":lengths, "bend":"clockwise"},
        "motion":{"x":[[0,target[0],"hold"]], "y":[[0,target[1],"hold"]]}})
}

fn parse(nodes: Value) -> Result<Graph, GraphError> {
    Graph::parse(
        json!({"version":3, "canvas":{"width":100,"height":100}, "duration":1,"fps":24,
            "nodes":nodes})
        .to_string()
        .as_bytes(),
    )
}

fn sample(graph: &Graph) -> ArmSample {
    graph.sample_arm("limb", 0.).unwrap().unwrap()
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-10, "{actual} != {expected}");
}

fn geometry(sample: ArmSample, lengths: [f64; 2], radius: f64, side: f64) -> f64 {
    let [sx, sy] = sample.joints.shoulder;
    let [ex, ey] = sample.joints.elbow;
    let [wx, wy] = sample.joints.wrist;
    let (ux, uy, lx, ly) = (sx - ex, sy - ey, wx - ex, wy - ey);
    close(ux.hypot(uy), lengths[0]);
    close(lx.hypot(ly), lengths[1]);
    close((wx - sx).hypot(wy - sy), radius);
    assert!(side * (ux * ly - uy * lx) > 0., "{sample:?}");
    (ux * ly - uy * lx).abs().atan2(ux * lx + uy * ly).to_degrees()
}

#[test]
fn public_arm_and_sample_keep_their_original_literal_shapes() {
    let arm = Arm {
        shoulder: [0., 0.],
        lengths: [3., 4.],
        bend: ElbowSide::Clockwise,
    };
    let target = [4., 0.];
    let joints = solve_two_link(arm.shoulder, target, arm.lengths, arm.bend).unwrap();
    assert!(ArmSample { target, joints }.is_reachable());
    assert!(
        !ArmSample {
            target: [8., 0.],
            joints,
        }
        .is_reachable()
    );
}

#[test]
fn limits_hold_at_and_outside_boundaries_on_both_bend_sides() {
    let min = 13_f64.sqrt();
    for (bend, sign) in [("clockwise", 1.), ("counterclockwise", -1.)] {
        for (x, radius, expected) in [
            (0., min, false),
            (min, min, true),
            (4., 4., true),
            (5., 5., true),
            (6., 5., false),
            (8., 5., false),
        ] {
            let mut node = arm([3., 4.], [x, 0.]);
            node["arm"]["bend"] = json!(bend);
            node["arm"]["joint_limits"] = json!([60, 90]);
            let graph = parse(json!([node])).unwrap();
            let result = sample(&graph);
            assert_eq!(result.target, [x, 0.]);
            assert_eq!(result.is_reachable(), expected);
            if expected {
                assert_eq!(result.joints.wrist, result.target);
            }
            let angle = geometry(result, [3., 4.], radius, sign);
            assert!((60. - 1e-10..=90. + 1e-10).contains(&angle));
        }
    }
}

#[test]
fn exact_boundary_targets_are_reachable_and_limits_are_public() {
    for (angle, lengths, radius) in [
        (60., [10., 10.], 10_f64),
        (90., [5., 12.], 13.),
        (120., [3., 5.], 7.),
    ] {
        check_boundary(lengths, [0., angle], radius, radius.next_up(), angle);
        check_boundary(lengths, [angle, 180.], radius, radius.next_down(), angle);
    }
}

#[test]
fn exact_60_degree_upper_limit_in_both_solve_frames() {
    check_boundary([3., 8.], [0., 60.], 7., 7_f64.next_up(), 60.);
}

#[test]
fn scaled_exact_sixty_degree_boundaries() {
    let s = 1. + 2_f64.powi(-26);
    let r = 7. * s;
    check_boundary([5. * s, 8. * s], [60., 180.], r, r.next_down(), 60.);
    check_boundary([3. * s, 8. * s], [0., 60.], r, r.next_up(), 60.);
}

#[test]
fn exact_60_degree_lower_limit_in_both_solve_frames() {
    check_boundary([5., 8.], [60., 180.], 7., 7_f64.next_down(), 60.);
}

fn check_boundary(lengths: [f64; 2], limits: [f64; 2], radius: f64, outside: f64, angle: f64) {
    let mut reachability = Vec::new();
    for parent_space in [false, true] {
        for target in [radius, outside] {
            let mut node = arm(lengths, [target, 0.]);
            node["arm"]["joint_limits"] = json!(limits);
            let nodes = if parent_space {
                node["parent"] = json!("hip");
                node["parent_space_target"] = json!(true);
                json!([{"id":"hip", "parent":null, "order":0}, node])
            } else {
                json!([node])
            };
            let graph = parse(nodes).unwrap();
            assert_eq!(graph.node("limb").unwrap().joint_limits(), Some(limits));
            let result = sample(&graph);
            assert_eq!(result.target, [target, 0.]);
            close(geometry(result, lengths, radius, 1.), angle);
            reachability.push((result.is_reachable(), result.joints.wrist[0]));
        }
    }
    assert_eq!(
        reachability,
        [(true, radius), (false, radius), (true, radius), (false, radius)],
        "{lengths:?} {limits:?}: exact and adjacent outside in arm and plant space",
    );
}

#[test]
fn rejects_non_pairs_and_nonfinite_or_unordered_angles() {
    let mut node = arm([3., 4.], [4., 0.]);
    for value in [
        json!(null), json!(2), json!(false), json!("[0,180]"),
        json!({"min":0,"max":180}), json!([]), json!([90]), json!([0,90,180]),
        json!([0,"180"]), json!([null,90]), json!([true,90]), json!([[0],90]),
    ] {
        node["arm"]["joint_limits"] = value.clone();
        let error = parse(json!([node])).unwrap_err();
        assert!(matches!(error, GraphError::Json(_)), "{value}: {error:?}");
    }
    for value in [json!([-1,180]), json!([0,181]), json!([90,90]), json!([180,0])] {
        node["arm"]["joint_limits"] = value.clone();
        assert_eq!(parse(json!([node])).unwrap_err().to_string(),
            "node 'limb' joint_limits must satisfy 0 <= min < max <= 180");
    }
    node["arm"]["joint_limits"] = json!([0,"oversized"]);
    let bad = json!({"version":3, "canvas":{"width":100,"height":100}, "duration":1,
        "fps":24, "nodes":[node]}).to_string().replace("\"oversized\"", "1e400");
    assert!(matches!(Graph::parse(bad.as_bytes()), Err(GraphError::Json(_))));
}

#[test]
fn omitted_limits_preserve_fixed_and_elastic_behavior() {
    for x in [0., 1., 3., 7., 10., 14., 15.] {
        let mut node = arm([3., 4.], [x, 0.]);
        let legacy = parse(json!([node])).unwrap();
        assert_eq!(legacy.node("limb").unwrap().joint_limits(), None);
        let fixed = sample(&legacy);
        assert_eq!(fixed.joints,
            solve_two_link([0., 0.], [x, 0.], [3., 4.], ElbowSide::Clockwise).unwrap());
        assert_eq!(fixed.target, [x, 0.]);
        assert_eq!(fixed.is_reachable(), (1. ..=7.).contains(&x));
        node["max_stretch"] = json!(2);
        let elastic = sample(&parse(json!([node])).unwrap());
        if x >= 7. {
            assert_eq!(elastic.target, [x, 0.]);
            assert_eq!(elastic.joints.wrist, [x.min(14.), 0.]);
            close(elastic.joints.elbow[0], 3. * x.min(14.) / 7.);
            assert_eq!(elastic.is_reachable(), x <= 14.);
        } else {
            assert_eq!(elastic, fixed);
        }
        node["arm"]["joint_limits"] = json!([0, 180]);
        assert_eq!(parse(json!([node])).unwrap_err().to_string(),
            "node 'limb' joint_limits cannot be combined with max_stretch above 1");
        node["max_stretch"] = json!(1);
        assert_eq!(sample(&parse(json!([node])).unwrap()), fixed);
    }
}

#[test]
fn reports_the_f151_fold_even_though_it_is_within_triangle_reach() {
    let mut node = arm([87., 77.], [6.534, 8.712]); // 10.89 px from the shoulder.
    let legacy = sample(&parse(json!([node])).unwrap());
    assert!(legacy.is_reachable());
    assert!(geometry(legacy, [87., 77.], 10.89, 1.) < 4.);
    node["arm"]["joint_limits"] = json!([30, 170]);
    let limited = sample(&parse(json!([node])).unwrap());
    assert_eq!(limited.target, legacy.target);
    assert!(!limited.is_reachable());
    let radius = (87_f64.powi(2) + 77_f64.powi(2) - 2. * 87. * 77. * 30_f64.to_radians().cos()).sqrt();
    close(geometry(limited, [87., 77.], radius, 1.), 30.);
    close(limited.joints.wrist[0], 0.6 * radius);
    close(limited.joints.wrist[1], 0.8 * radius);
}

#[test]
fn near_collinear_limits_keep_bend_even_when_the_radius_rounds_to_natural_reach() {
    for (radius, limits, angle, minimum) in [
        (1., [0.000_000_1, 90.], 0.000_000_1, true),
        (7., [90., 179.999_999_9], 179.999_999_9, false),
    ] {
        for direction in [1., -1.] {
            let x = radius * direction;
            let mut node = arm([4., 3.], [x, 0.]);
            node["arm"]["joint_limits"] = json!(limits);
            let result = sample(&parse(json!([node])).unwrap());
            let inside = if (direction > 0.) == minimum {
                x.next_up()
            } else {
                x.next_down()
            };
            assert_eq!(result.target, [x, 0.]);
            assert_eq!(result.joints.wrist, [inside, 0.]);
            assert!(!result.is_reachable());
            close(geometry(result, [4., 3.], radius, 1.), angle);
        }
    }
}

#[test]
fn plant_space_limits_recompute_after_hip_and_target_edits() {
    let mut leg = arm([3., 4.], [10., 26.]);
    leg["parent"] = json!("hip");
    leg["parent_space_target"] = json!(true);
    leg["arm"]["shoulder"] = json!([2,0]);
    leg["arm"]["joint_limits"] = json!([90, 150]);
    let graph = parse(json!([
        {"id":"hip","parent":null,"order":0,"motion":{"x":[[0,10,"hold"]],
            "y":[[0,20,"hold"]],"scale":[[0,2,"hold"]],"rotation":[[0,90,"hold"]]}},
        leg, {"id":"ankle","parent":"limb","order":0,"socket":"wrist"}
    ])).unwrap();
    let moved_hip = graph.with_adjustment_key("hip", AdjustmentProperty::Y, 0., -3.).unwrap();
    let moved_foot = moved_hip.with_adjustment_key("limb", AdjustmentProperty::Y, 0., 5.).unwrap();
    let max = (25. + 12. * 3_f64.sqrt()).sqrt();
    for (g, sy, ty, r, reachable) in [(&graph, 24., 26., 5., false),
        (&moved_hip, 21., 26., 5., true), (&moved_foot, 21., 31., max, false)] {
        let result = sample(g);
        assert_eq!(result.target, [10., ty]);
        assert_eq!(result.joints.shoulder, [10., sy]);
        assert_eq!(result.is_reachable(), reachable);
        geometry(result, [3., 4.], r, 1.);
        let samples = g.sample(0.).unwrap();
        let origin = |id| samples.iter().find(|entry| entry.node.id() == id).unwrap()
            .world_transform.map_point(Point(0., 0.));
        assert_eq!(origin("limb"), Point(10., ty));
        let Point(x, y) = origin("ankle");
        close(x, 10.);
        close(y, sy + r);
    }
    assert_eq!(graph.adjustment_bytes(), None);
    let reopened = graph.with_adjustments(moved_foot.adjustment_bytes()).unwrap();
    assert_eq!(sample(&reopened), sample(&moved_foot));
}
