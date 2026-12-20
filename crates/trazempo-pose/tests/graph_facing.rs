#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use trazempo_pose::{
    Point,
    graph::{
        AdjustmentProperty, Direction, Facing, Geometry, Graph, GraphError, PathCommand,
        SampledNode, Support, Turn,
    },
};

fn document(nodes: Value) -> Value {
    json!({"version":3,"canvas":{"width":320,"height":200},"duration":2,"fps":24,"nodes":nodes})
}

fn parse(doc: &Value) -> Result<Graph, GraphError> {
    Graph::parse(doc.to_string().as_bytes())
}

fn with_value(doc: &Value, index: usize, value: Value) -> Value {
    let mut doc = doc.clone();
    doc["nodes"][index]["facing"] = value;
    doc
}

fn left() -> Value {
    json!({"initial":"left","turns":[]})
}

fn node<'a>(frame: &[SampledNode<'a>], id: &str) -> SampledNode<'a> {
    *frame.iter().find(|entry| entry.node.id() == id).unwrap()
}

fn world(frame: &[SampledNode<'_>], id: &str, point: Point) -> Point {
    node(frame, id).world_transform.map_point(point)
}

fn close(Point(x, y): Point, Point(a, b): Point) {
    assert!((x - a).hypot(y - b) < 1e-9, "({x}, {y}) != ({a}, {b})");
}

fn profile_scene() -> Value {
    document(json!([
        {"id":"camera","parent":null,"order":0,"motion":{"rotation":[[0,90,"hold"]],
            "x":[[0,200,"hold"]],"y":[[0,100,"hold"]],"scale":[[0,2,"hold"]]}},
        {"id":"actor","parent":"camera","order":1,"pivot":[4,2],"motion":{
            "x":[[0,12,"linear"],[1,20,"hold"]],"y":[[0,3,"hold"]],
            "rotation":[[0,-90,"hold"]],"scale":[[0,1.5,"hold"]]}},
        {"id":"head","parent":"actor","order":0,"motion":{"x":[[0,3,"hold"]],
            "rotation":[[0,20,"hold"]],"opacity":[[0,0.8,"hold"]]}},
        {"id":"arm","parent":"actor","order":1,"motion":{"x":[[0,6,"hold"]],"y":[[0,3,"hold"]]},
            "arm":{"shoulder":[1,2],"lengths":[5,4],"bend":"clockwise"}},
        {"id":"hand","parent":"arm","order":0,"socket":"wrist"},
        {"id":"shoe","parent":"actor","order":2,"motion":{"x":[[0,3,"hold"]],"y":[[0,8,"hold"]]},
            "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[2,1]},"fill":[0,0,0,255]}},
        {"id":"rear","parent":"camera","order":0,"visual_link":"actor"},
        {"id":"rear_arm","parent":"rear","order":1,"visual_link":"arm"},
        {"id":"rear_hand","parent":"rear_arm","order":0,"visual_link":"hand"},
        {"id":"background","parent":"camera","order":2,"motion":{"x":[[0,-22,"hold"]]}}
    ]))
}

#[test]
fn dominant_profile_switches_at_each_midpoint_without_moving_the_pivot_or_scene() {
    let doc = profile_scene();
    let legacy = parse(&doc).unwrap();
    let faced = parse(&with_value(
        &doc,
        1,
        json!({"initial":"right","turns":[
            {"start":0.25,"duration":0.5,"support":"near"},
            {"start":0.75,"duration":1.25,"support":"far"}
        ]}),
    ))
    .unwrap();
    let expected_ids = [
        "camera",
        "rear",
        "rear_arm",
        "rear_hand",
        "actor",
        "head",
        "arm",
        "hand",
        "shoe",
        "background",
    ];
    assert_eq!(
        faced.draw_order().map(|n| n.id()).collect::<Vec<_>>(),
        expected_ids
    );
    assert_eq!(
        legacy.draw_order().map(|n| n.id()).collect::<Vec<_>>(),
        expected_ids
    );
    for (seconds, mirror) in [
        (3., false),
        (0.5, true),
        (0.5_f64.next_down(), false),
        (1.375, false),
        (-1., false),
        (1.375_f64.next_down(), true),
        (0.75, true),
    ] {
        let baseline = legacy.sample(seconds).unwrap();
        let frame = faced.sample(seconds).unwrap();
        let pivot = world(&baseline, "actor", Point(4., 2.));
        close(world(&frame, "actor", Point(4., 2.)), pivot);
        for id in [
            "actor",
            "head",
            "arm",
            "hand",
            "shoe",
            "rear",
            "rear_arm",
            "rear_hand",
            "background",
            "camera",
        ] {
            for p in [Point(0., 0.), Point(3., -5.), Point(-2., 1.)] {
                let Point(x, y) = world(&baseline, id, p);
                let x = if mirror && !["camera", "background"].contains(&id) {
                    2. * pivot.0 - x
                } else {
                    x
                };
                close(world(&frame, id, p), Point(x, y));
            }
            assert_eq!(
                node(&frame, id).world_opacity,
                node(&baseline, id).world_opacity
            );
        }
        for (source, link) in [
            ("actor", "rear"),
            ("arm", "rear_arm"),
            ("hand", "rear_hand"),
        ] {
            assert_eq!(
                node(&frame, link).local_transform,
                node(&frame, source).local_transform
            );
            assert_eq!(
                node(&frame, link).world_transform,
                node(&frame, source).world_transform
            );
        }
        assert_eq!(
            faced.sample_arm("arm", seconds).unwrap(),
            legacy.sample_arm("arm", seconds).unwrap()
        );
        assert_eq!(faced.sample_arm("rear_arm", seconds).unwrap(), None);
        assert_eq!(
            faced.sample_shape("shoe", seconds).unwrap(),
            legacy.sample_shape("shoe", seconds).unwrap()
        );
    }
}

#[test]
fn facing_requires_strict_records_on_regular_groups() {
    let doc = profile_scene();
    for bad in [
        json!(null),
        json!(["left", []]),
        json!({"initial":"left"}),
        json!({"turns":[]}),
        json!({"initial":"Left","turns":[]}),
        json!({"initial":{"left":null},"turns":[]}),
        json!({"initial":"left","turns":null}),
        json!({"initial":"left","turns":[],"unknown":true}),
        json!({"initial":"left","turns":[[0,1,"near"]]}),
        json!({"initial":"left","turns":[null]}),
        json!({"initial":"left","turns":[{"start":0,"duration":1}]}),
        json!({"initial":"left","turns":[{"start":0,"duration":1,"support":"middle"}]}),
        json!({"initial":"left","turns":[{"start":0,"duration":1,"support":{"near":null}}]}),
        json!({"initial":"left","turns":[{"start":0,"duration":1,"support":"far","to":"right"}]}),
    ] {
        assert!(
            matches!(
                parse(&with_value(&doc, 1, bad.clone())),
                Err(GraphError::Json(_))
            ),
            "{bad}"
        );
    }
    let valid = with_value(&doc, 1, left()).to_string();
    let duplicate = valid.replace(
        "\"initial\":\"left\"",
        "\"initial\":\"left\",\"initial\":\"right\"",
    );
    assert!(matches!(
        Graph::parse(duplicate.as_bytes()),
        Err(GraphError::Json(_))
    ));
    for (index, id) in [(3, "arm"), (4, "hand"), (5, "shoe"), (6, "rear")] {
        assert_eq!(
            parse(&with_value(&doc, index, left()))
                .unwrap_err()
                .to_string(),
            format!("node '{id}' facing requires a regular group")
        );
    }
}

#[test]
fn validates_turn_counts_and_scene_seconds_in_authored_order() {
    let doc = profile_scene();
    let cue = |start, duration| json!({"start":start,"duration":duration,"support":"near"});
    let turns = |turns: Vec<Value>| with_value(&doc, 1, json!({"initial":"left","turns":turns}));
    let dense: Vec<_> = (0..256)
        .map(|i| cue(f64::from(i) / 128., 1. / 128.))
        .collect();
    assert!(parse(&turns(dense.clone())).is_ok());
    let mut excess = dense;
    excess.push(cue(0., 0.5));
    assert_eq!(
        parse(&turns(excess)).unwrap_err().to_string(),
        "node 'actor' facing supports at most 256 turns"
    );
    for bad in [
        cue(-0.25, 0.5),
        cue(0., 0.),
        cue(1., -0.5),
        cue(1.5, 0.75),
        cue(2., f64::EPSILON),
    ] {
        assert_eq!(
            parse(&turns(vec![bad])).unwrap_err().to_string(),
            "node 'actor' facing turn must have positive duration and fit in the scene"
        );
    }
    for bad in [
        vec![cue(0.5, 0.5), cue(0.75, 0.5)],
        vec![cue(1., 0.25), cue(0., 0.25)],
    ] {
        assert_eq!(
            parse(&turns(bad)).unwrap_err().to_string(),
            "node 'actor' facing turns must be ordered and cannot overlap"
        );
    }
}

fn contact_scene() -> Value {
    document(json!([
        {"id":"scene","parent":null,"order":0,"motion":{"rotation":[[0,90,"hold"]],"scale":[[0,2,"hold"]]}},
        {"id":"actor","parent":"scene","order":0,"pivot":[2,-1],
            "motion":{"x":[[0,10,"hold"]],"y":[[0,20,"hold"]]}},
        {"id":"arm","parent":"actor","order":0,"motion":{"x":[[0,5,"hold"]],"y":[[0,4,"hold"]]},
            "arm":{"shoulder":[2,0],"lengths":[5,4],"bend":"clockwise"}},
        {"id":"hand","parent":"arm","order":0,"socket":"wrist"},
        {"id":"prop","parent":"scene","order":1,"pivot":[2,0],
            "motion":{"x":[[0,14,"hold"]],"y":[[0,24,"hold"]]}},
        {"id":"grip","parent":"prop","order":0,
            "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[2,2]},"fill":[0,0,0,255]}}
    ]))
}

fn contact_pose(graph: &Graph, target: [f64; 2]) {
    let contact = graph
        .bind_wrist_contact("arm", "prop", "grip", 0.25..1.75, [-1., -1.])
        .unwrap();
    assert_eq!(graph.wrist_contact_unreachable(&contact, 0.75), Some(false));
    let graph = graph.with_wrist_contacts([contact].into());
    let frame = graph.sample(0.75).unwrap();
    close(
        world(&frame, "hand", Point(0., 0.)),
        world(&frame, "prop", Point(0., 0.)),
    );
    let arm = graph.sample_arm("arm", 0.75).unwrap().unwrap();
    close(
        Point(arm.target[0], arm.target[1]),
        Point(target[0], target[1]),
    );
    assert!(arm.is_reachable());
}

#[test]
fn contacts_invert_a_mirrored_parent_and_follow_a_mirrored_prop() {
    let doc = contact_scene();
    contact_pose(&parse(&doc).unwrap(), [4., 4.]);
    let doc = with_value(&doc, 1, left());
    contact_pose(&parse(&doc).unwrap(), [0., 4.]);
    contact_pose(&parse(&with_value(&doc, 4, left())).unwrap(), [-4., 4.]);
}

#[test]
fn facing_snapshots_keep_absence_wire_values_edits_and_live_contacts() {
    let original = parse(&contact_scene()).unwrap();
    assert_eq!(original.node("actor").unwrap().facing(), None);
    let contact = original
        .bind_wrist_contact("arm", "prop", "grip", 0.25..1.75, [-1., -1.])
        .unwrap();
    let original = original
        .with_wrist_contacts([contact].into())
        .with_adjustment_key("actor", AdjustmentProperty::X, 0., 1.)
        .unwrap();
    let facing = Facing {
        initial: Direction::Left,
        turns: vec![Turn {
            start: 1.,
            duration: 0.5,
            support: Support::Far,
        }],
    };
    let encoded = serde_json::to_value(&facing).unwrap();
    assert_eq!(
        encoded,
        json!({"initial":"left","turns":[{"start":1.,"duration":0.5,"support":"far"}]})
    );
    assert_eq!(
        serde_json::from_value::<Facing>(encoded.clone()).unwrap(),
        facing
    );
    let faced = original.with_facing("actor", Some(facing.clone())).unwrap();
    assert_eq!(faced.node("actor").unwrap().facing(), Some(&facing));
    let from_wire = parse(&with_value(&contact_scene(), 1, encoded)).unwrap();
    assert_eq!(from_wire.node("actor").unwrap().facing(), Some(&facing));
    assert_eq!(original.node("actor").unwrap().facing(), None);
    assert_eq!(faced.adjustment_bytes(), original.adjustment_bytes());
    assert!(!faced.shares_sampling_state(&original));
    assert!(
        faced
            .with_facing("actor", Some(facing))
            .unwrap()
            .shares_sampling_state(&faced)
    );
    let removed = faced.with_facing("actor", None).unwrap();
    assert_eq!(removed.node("actor").unwrap().facing(), None);
    assert_eq!(
        removed.sample(0.75).unwrap(),
        original.sample(0.75).unwrap()
    );
    for graph in [&original, &faced, &removed] {
        let frame = graph.sample(0.75).unwrap();
        close(
            world(&frame, "hand", Point(0., 0.)),
            world(&frame, "prop", Point(0., 0.)),
        );
        close(world(&frame, "actor", Point(2., -1.)), Point(-38., 26.));
    }
    let invalid = Facing {
        initial: Direction::Right,
        turns: vec![Turn {
            start: 0.,
            duration: f64::INFINITY,
            support: Support::Near,
        }],
    };
    assert!(matches!(
        original.with_facing("actor", Some(invalid)),
        Err(GraphError::Invalid(_))
    ));
    assert!(matches!(
        original.with_facing(
            "grip",
            Some(Facing {
                initial: Direction::Left,
                turns: vec![]
            })
        ),
        Err(GraphError::Invalid(_))
    ));
    assert!(matches!(
        original.with_facing("missing", None),
        Err(GraphError::Invalid(_))
    ));
    assert_eq!(original.node("actor").unwrap().facing(), None);
    assert_eq!(removed.adjustment_bytes(), original.adjustment_bytes());
}

#[test]
fn planted_leg_retains_its_target_and_mirrors_knee_shoe_and_path() {
    let mut doc = contact_scene();
    doc["nodes"].as_array_mut().unwrap().extend([
        json!({"id":"leg","parent":"actor","order":1,"parent_space_target":true,
            "motion":{"x":[[0,12,"hold"]],"y":[[0,24,"hold"]]},
            "arm":{"shoulder":[4,0],"lengths":[5,4],"bend":"clockwise"}}),
        json!({"id":"shin","parent":"leg","order":0,"socket":"forearm"}),
        json!({"id":"foot","parent":"leg","order":1,"socket":"wrist"}),
        json!({"id":"trouser","parent":"leg","order":2,"deform":{"anchors":["upper","forearm","wrist"]},
            "shape":{"geometry":{"kind":"path","commands":[{"op":"move_to","to":[0,1]},
                {"op":"line_to","to":[0,1]},{"op":"line_to","to":[2,1]}]},"stroke":{"color":[0,0,0,255],"width":1}}})
    ]);
    let facing = left();
    let legacy = parse(&doc).unwrap();
    let faced = parse(&with_value(&doc, 1, facing.clone())).unwrap();
    for (graph, shoulder_x) in [(&legacy, 14.), (&faced, 10.)] {
        let arm = graph.sample_arm("leg", 1.).unwrap().unwrap();
        assert_eq!(arm.target, [12., 24.]);
        assert_eq!(arm.joints.shoulder, [shoulder_x, 20.]);
        assert!(arm.is_reachable());
    }
    let right = legacy.sample(1.).unwrap();
    let left = faced.sample(1.).unwrap();
    // The stage's 90° turn converts an actor-space X reflection into world Y.
    let mirror = |Point(x, y)| Point(x, 48. - y);
    for (id, point) in [
        ("shin", Point(0., 1.)),
        ("shin", Point(2., 0.)),
        ("foot", Point(0., 0.)),
        ("foot", Point(2., 1.)),
    ] {
        close(world(&left, id, point), mirror(world(&right, id, point)));
    }
    let path_points = |g: &Graph| {
        let path = g.sample_shape("trouser", 1.).unwrap().unwrap();
        let Geometry::Path { commands } = path.geometry() else {
            panic!("expected path")
        };
        let [
            PathCommand::MoveTo { to: a },
            PathCommand::LineTo { to: b },
            PathCommand::LineTo { to: c },
        ] = commands.as_slice()
        else {
            panic!("expected three anchors")
        };
        [*a, *b, *c]
    };
    for (r, l) in path_points(&legacy).into_iter().zip(path_points(&faced)) {
        close(
            world(&left, "trouser", l),
            mirror(world(&right, "trouser", r)),
        );
    }
    let leg_origin = node(&left, "leg").local_transform.map_point(Point(0., 0.));
    close(
        world(&left, "actor", leg_origin),
        world(&left, "leg", Point(0., 0.)),
    );

    // Both hip axes are representable even when their product underflows.
    doc["nodes"][1]["motion"]["scale"] = json!([[0, 1e-200, "hold"]]);
    let legacy = parse(&doc).unwrap();
    let faced = parse(&with_value(&doc, 1, facing)).unwrap();
    let right = legacy.sample(1.).unwrap();
    let left = faced.sample(1.).unwrap();
    close(
        world(&left, "shin", Point(0., 0.)),
        mirror(world(&right, "shin", Point(0., 0.))),
    );
    close(
        world(&left, "foot", Point(2., 1.)),
        mirror(world(&right, "foot", Point(2., 1.))),
    );
}

#[test]
fn coincident_plant_reflects_the_fallback_axis_even_with_limits() {
    let mut doc = json!({"version":3,"duration":2,"fps":24,"canvas":{"width":160,"height":120},
        "nodes":[{"id":"hip","parent":null,"order":0,
                  "motion":{"x":[[0,60,"hold"]],"y":[[0,45,"hold"]]}},
                 {"id":"leg","parent":"hip","order":0,"parent_space_target":true,
                  "arm":{"shoulder":[0,0],"lengths":[20,20],"bend":"clockwise"},
                  "motion":{"x":[[0,60,"hold"]],"y":[[0,45,"hold"]]}},
                 {"id":"knee","parent":"leg","order":0,"socket":"forearm"},
                 {"id":"boot","parent":"leg","order":1,"socket":"wrist"}]});
    for limited in [false, true] {
        if limited {
            doc["nodes"][1]["arm"]["lengths"] = json!([25, 20]);
            doc["nodes"][1]["arm"]["joint_limits"] = json!([25, 178]);
        }
        let right = Graph::parse(doc.to_string().as_bytes()).unwrap();
        let mut reflected = doc.clone();
        reflected["nodes"][0]["facing"] = json!({"initial":"left","turns":[]});
        let left = Graph::parse(reflected.to_string().as_bytes()).unwrap();
        let (a, b) = (right.sample(0.).unwrap(), left.sample(0.).unwrap());
        for i in [2, 3] {
            let Point(x, y) = a[i].world_transform.map_point(Point(0., 0.));
            let Point(u, v) = b[i].world_transform.map_point(Point(0., 0.));
            assert!(
                (u + x - 120.).abs() < 1e-9 && (v - y).abs() < 1e-9,
                "{x},{y} vs {u},{v}"
            );
        }
    }
}
