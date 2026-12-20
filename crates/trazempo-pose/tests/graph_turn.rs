use serde_json::{Value, json};
use trazempo_pose::{
    Point,
    graph::{Graph, SampledNode},
};

fn rig(initial: &str, turns: Value) -> Graph {
    fixture(initial, turns, false)
}

fn fixture(initial: &str, turns: Value, sole_markers: bool) -> Graph {
    stance(initial, turns, sole_markers, 46, -23)
}

fn stance(initial: &str, turns: Value, sole_markers: bool, near: i32, far: i32) -> Graph {
    let mut nodes = vec![
        json!({"id":"dancer","parent":null,"order":0,"pivot":[4,0],
            "motion":{"x":[[0,320,"hold"]],"y":[[0,45,"hold"]],"scale":[[0,1.25,"hold"]]},
            "facing":{"initial":initial,"turns":turns}}),
        json!({"id":"dancer--hip","parent":"dancer","order":0,
            "motion":{"x":[[0,20,"hold"]],"y":[[0,100,"hold"]]}}),
        json!({"id":"dancer--torso","parent":"dancer--hip","order":30}),
        json!({"id":"dancer--rear_torso","parent":"dancer--hip","order":0,
            "visual_link":"dancer--torso"}),
    ];
    for (side, x, shoulder, hip_x, order) in [("near", near, 5, 8, 2), ("far", far, 16, -9, 1)] {
        let id = |role| format!("dancer--{side}_{role}");
        if sole_markers {
            for (marker, x) in [("heel", -22), ("toe", 47)] {
                nodes.push(json!({"id":id(marker),"parent":id("boot"),"order":0,
                    "motion":{"x":[[0,x,"hold"]],"y":[[0,24,"hold"]]}}));
            }
        }
        nodes.extend([
            json!({"id":id("leg"),"parent":"dancer--hip","order":order,"parent_space_target":true,
                "motion":{"x":[[0,x,"hold"]],"y":[[0,271,"hold"]]},
                "arm":{"shoulder":[hip_x,0],"lengths":[95,95],"bend":"counterclockwise","joint_limits":[25,178]}}),
            json!({"id":id("knee"),"parent":id("leg"),"order":0,"socket":"forearm"}),
            json!({"id":id("boot"),"parent":id("leg"),"order":1,"socket":"wrist"}),
            json!({"id":id("shoulder"),"parent":"dancer--torso","order":order,
                "motion":{"x":[[0,shoulder,"hold"]],"y":[[0,-78,"hold"]]}}),
            json!({"id":id("arm"),"parent":id("shoulder"),"order":0,
                "motion":{"x":[[0,8,"hold"]],"y":[[0,103,"hold"]]},
                "arm":{"shoulder":[0,0],"lengths":[60,53],"bend":"clockwise","joint_limits":[30,175]}}),
            json!({"id":id("hand"),"parent":id("arm"),"order":0,"socket":"wrist"}),
        ]);
    }
    let graph = json!({"version":3,"duration":4,"fps":24,"canvas":{"width":640,"height":480},"nodes":nodes});
    Graph::parse(graph.to_string().as_bytes()).unwrap()
}

fn sample<'a, 'g>(frame: &'a [SampledNode<'g>], part: &str) -> &'a SampledNode<'g> {
    let id = format!("dancer--{part}");
    frame.iter().find(|n| n.node.id() == id).unwrap()
}

fn point(frame: &[SampledNode<'_>], part: &str, p: Point) -> Point {
    sample(frame, part).world_transform.map_point(p)
}

fn origin(frame: &[SampledNode<'_>], part: &str) -> Point {
    point(frame, part, Point(0., 0.))
}

fn close(a: Point, b: Point, tolerance: f64) {
    assert!((a.0 - b.0).hypot(a.1 - b.1) < tolerance, "{a:?} != {b:?}");
}

#[test]
fn turn_plants_then_transfers_support_without_crossing_the_floor() {
    for (initial, support) in [("right", "near"), ("right", "far"), ("left", "near"), ("left", "far")] {
        let graph = rig(initial, json!([{"start":1,"duration":2,"support":support}]));
        let free = if support == "near" { "far" } else { "near" };
        let support = format!("{support}_boot");
        let free = format!("{free}_boot");
        let sole = |frame: &[SampledNode<'_>], boot| point(frame, boot, Point(0., 24.));
        let before = graph.sample(1.).unwrap();
        let after = graph.sample(3.).unwrap();
        let floor = sole(&before, &support).1;
        for i in 0..=192 {
            let t = f64::from(i) / 96.;
            let frame = graph.sample(1. + t).unwrap();
            if t < 1. {
                close(sole(&frame, &support), sole(&before, &support), 1e-8);
            } else {
                close(sole(&frame, &support), sole(&after, &support), 1e-8);
            }
            for boot in [&support, &free] {
                for x in [-22., 47.] {
                    let y = point(&frame, boot, Point(x, 24.)).1;
                    assert!(y <= floor + 1e-8, "{initial}, {boot} goes below floor at {t}: {y} > {floor}");
                }
            }
        }
        for seconds in [1.5, 2.5] {
            let frame = graph.sample(seconds).unwrap();
            assert!(sole(&frame, &free).1 < floor - 3.);
            assert!(origin(&frame, "hip").1 > origin(&before, "hip").1 + 4.);
        }
        let frame = graph.sample(2.).unwrap();
        close(sole(&frame, &support), sole(&after, &support), 1e-8);
        close(sole(&frame, &free), sole(&before, &support), 1e-8);
    }
}

#[test]
fn front_opens_chest_and_limbs_and_seeks_without_a_midpoint_snap() {
    for initial in ["right", "left"] {
        let graph = rig(initial, json!([{"start":1,"duration":1.5,"support":"near"},
            {"start":2.5,"duration":1.5,"support":"far"}]));
        for mid in [1.75, 3.25] {
            let before = graph.sample(mid - 1e-5).unwrap();
            let front = graph.sample(mid).unwrap();
            let after = graph.sample(mid + 1e-5).unwrap();
            let hip = origin(&front, "hip");
            let chest = sample(&front, "torso").world_transform;
            assert!(chest.xx.abs() > 1.4);
            assert_eq!(chest, sample(&front, "rear_torso").world_transform);
            let near = origin(&front, "near_hand").0 - hip.0;
            let far = origin(&front, "far_hand").0 - hip.0;
            assert!(near * far < -400., "hands must spread around the hip: {near}, {far}");
            assert!((origin(&front, "near_boot").0 - origin(&front, "far_boot").0).abs() > 50.);
            for part in ["hip", "torso"] {
                close(origin(&before, part), origin(&after, part), 0.005);
            }
            for part in ["boot", "knee", "shoulder", "hand"] {
                close(origin(&before, &format!("near_{part}")), origin(&after, &format!("far_{part}")), 0.01);
                close(origin(&before, &format!("far_{part}")), origin(&after, &format!("near_{part}")), 0.01);
            }
            assert_eq!(graph.sample(mid).unwrap(), front);
            assert_eq!(graph.sample(mid - 1e-5).unwrap(), before);
            assert_eq!(graph.sample(mid + 1e-5).unwrap(), after);
        }
    }
}

#[test]
fn a_turn_keeps_both_authored_t3_endpoints() {
    for (initial, destination) in [("right", "left"), ("left", "right")] {
        let graph = rig(initial, json!([{"start":1,"duration":2,"support":"far"}]));
        for (t, expected) in [(0., initial), (1., initial), (3., destination), (4., destination)] {
            let profile = rig(expected, json!([]));
            for (active, static_pose) in graph.sample(t).unwrap().into_iter().zip(profile.sample(t).unwrap()) {
                assert_eq!(active.node.id(), static_pose.node.id());
                assert_eq!(active.world_transform, static_pose.world_transform);
                assert_eq!(active.world_opacity, static_pose.world_opacity);
            }
        }
    }
}

#[test]
fn asymmetric_footprint_has_no_sideways_pop_at_frontal() {
    for initial in ["left", "right"] {
        let graph = fixture(initial, json!([{"start":1,"duration":2,"support":"near"}]), true);
        let before = graph.sample(2. - 1e-8).unwrap();
        let front = graph.sample(2.).unwrap();
        for (a, b) in [("near", "far"), ("far", "near")] {
            for (x, y) in [("heel", "toe"), ("toe", "heel")] {
                close(origin(&before, &format!("{a}_{x}")), origin(&front, &format!("{b}_{y}")), 1e-6);
            }
        }
    }
}

#[test]
fn pivot_foot_has_room_for_the_incoming_step() {
    for direction in ["right", "left"] {
        for (support, near, far) in [("near", 4, -56), ("far", 64, 4)] {
            let graph = stance(direction, json!([{"start":1,"duration":2,"support":support}]), true, near, far);
            for i in 0..=192 {
                let t = 1. + i as f64 / 96.;
                let frame = graph.sample(t).unwrap();
                let a = origin(&frame, "near_boot");
                let b = origin(&frame, "far_boot");
                assert!((a.0-b.0).abs() > 40., "{direction} {support} {t}: {a:?} {b:?}");
                assert!((a.1.max(b.1) - (45.+1.25*271.)).abs() < 1e-6);
            }
        }
    }
}
