#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use std::{
    fs, io,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use trazempo_pose::{
    Point,
    graph::{AdjustmentProperty as Property, Graph},
    sequence::{
        AnchorBinding, CheckScope, ContactBinding, ContactKind, ContactPair, CutBindings, CutSide,
        Exposure, PointBinding, Sequence, WorldFrame,
    },
};

const MANIFEST: &str = r#"{"version":1,"canvas":{"width":320,"height":180},"fps":10,
    "shots":[{"id":"wide","project":"out","in_frame":2,"out_frame":4},
             {"id":"detail","project":"in","in_frame":6,"out_frame":9}]}"#;
const CORRECTIONS: &str = r#"{"version":3,"nodes":[{"id":"in-parcel","deltas":{"x":[[0,3,"hold"]]}}]}"#;

fn scene(tag: &str, outgoing: bool, camera: bool) -> Value {
    let id = |name: &str| format!("{tag}-{name}");
    let node = |name, parent, motion| {
        json!({"id":id(name),"parent":parent,"order":0,"motion":motion})
    };
    let focus = camera.then(|| id("camera--focus"));
    let (key, root_x, root_y, dx, dy, parcel_x) = if outgoing {
        (0.3, 10, 5, 0, 0, 15)
    } else {
        (0.6, 8, 8, 2, -3, 12)
    };
    let mut nodes = vec![
        node("actor", json!(focus), json!({"x":[[0,99,"hold"],[key,root_x,"hold"],[key+0.1,42,"hold"]],"y":[[0,root_y,"hold"]]})),
        node("stage", json!(focus), json!({})),
        json!({"id":id("arm"),"parent":id("actor"),"order":0,
               "motion":{"x":[[0,8+dx,"hold"]],"y":[[0,dy,"hold"]]},
               "arm":{"shoulder":[dx,dy],"lengths":[2,3],"bend":"clockwise"}}),
        json!({"id":id("hand"),"parent":id("arm"),"order":0,"socket":"wrist"}),
        node("foot", json!(id("actor")), json!({"x":[[0,1+dx,"hold"]],"y":[[0,4+dy,"hold"]]})),
        node("parcel", json!(id("stage")), json!({"x":[[0,parcel_x,"hold"]],"y":[[0,5,"hold"]]})),
        node("grip", json!(id("parcel")), json!({"x":[[0,1,"hold"]],"y":[[0,2,"hold"]]})),
        node("support", json!(id("stage")), json!({"x":[[0,13,"hold"]],"y":[[0,10,"hold"]]})),
        node("hud", Value::Null, json!({})),
    ];
    if camera {
        let (x, y, scale, angle) = if outgoing { (40, 80, 0.25, 0) } else { (-120, 35, 3., 90) };
        nodes.extend([
            node("camera--anchor", Value::Null, json!({"x":[[0,x,"hold"]],"y":[[0,y,"hold"]]})),
            node("camera--lens", json!(id("camera--anchor")), json!({"scale":[[0,scale,"hold"]],"rotation":[[0,angle,"hold"]]})),
            node("camera--focus", json!(id("camera--lens")), json!({"x":[[0,-8,"hold"]],"y":[[0,-4,"hold"]]})),
        ]);
    }
    json!({"version":3,"canvas":{"width":320,"height":180},"duration":1,"fps":10,"nodes":nodes})
}

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("trazempo-continuity-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(err) => panic!("cannot create fixture directory: {err}"),
            }
        }
    }

    fn fixture(&self, incoming_camera: bool) -> (Sequence, Graph, Graph) {
        for (tag, outgoing, camera) in [("out", true, true), ("in", false, incoming_camera)] {
            fs::create_dir(self.0.join(tag)).unwrap();
            fs::write(self.0.join(tag).join("graph.json"), scene(tag, outgoing, camera).to_string()).unwrap();
        }
        fs::write(self.0.join("sequence.json"), MANIFEST).unwrap();
        fs::write(self.0.join("in/graph-edits.json"), CORRECTIONS).unwrap();
        let sequence = Sequence::open(&self.0).unwrap();
        let graphs: Vec<_> = sequence.shots().iter().map(|shot| Graph::load(shot.project_dir()).unwrap()).collect();
        let [out, incoming] = graphs.try_into().unwrap();
        (sequence, out, incoming)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

const fn point(node: &str, x: f64, y: f64) -> PointBinding<'_> {
    PointBinding { node, local: Point(x, y) }
}

const ANCHORS: [AnchorBinding<'static>; 2] = [
    AnchorBinding { name: "parcel corner", outgoing: point("out-parcel", 2., -1.), incoming: point("in-parcel", 2., -1.) },
    AnchorBinding { name: "palm", outgoing: point("out-hand", 1., 2.), incoming: point("in-hand", 1., 2.) },
];
const CONTACTS: [ContactBinding<'static>; 2] = [
    ContactBinding {
        name: "parcel hold", kind: ContactKind::HandGrip,
        outgoing: ContactPair { limb: point("out-hand", 1., 2.), surface: point("out-grip", 0., 0.) },
        incoming: ContactPair { limb: point("in-hand", 1., 2.), surface: point("in-grip", 0., 0.) },
    },
    ContactBinding {
        name: "planted foot", kind: ContactKind::FootSupport,
        outgoing: ContactPair { limb: point("out-foot", 2., 1.), surface: point("out-support", 0., 0.) },
        incoming: ContactPair { limb: point("in-foot", 2., 1.), surface: point("in-support", 0., 0.) },
    },
];

fn bindings(incoming_camera: bool) -> CutBindings<'static> {
    CutBindings {
        outgoing: WorldFrame { roots: &["out-actor", "out-stage"], camera_focus: Some("out-camera--focus") },
        incoming: WorldFrame { roots: &["in-actor", "in-stage"], camera_focus: incoming_camera.then_some("in-camera--focus") },
        anchors: &ANCHORS,
        contacts: &CONTACTS,
    }
}

fn edit(graph: &Graph, node: &str, property: Property, value: f64) -> Graph {
    graph.with_adjustment_key(node, property, 0., value).unwrap()
}

fn close(actual: Point, expected: Point) {
    assert!((actual.0 - expected.0).hypot(actual.1 - expected.1) < 1e-9, "{actual:?} != {expected:?}");
}

#[test]
fn trimmed_cut_keeps_world_motion_and_uses_corrected_socket_and_sidecar() {
    for camera in [true, false] {
        let project = Project::new();
        let (sequence, out, incoming) = project.fixture(camera);
        let corrected_camera = edit(&out, "out-camera--focus", Property::Y, 11.);
        let report = sequence
            .verify_cut(2, [&corrected_camera, &incoming], &bindings(camera), 1e-9)
            .unwrap();
        assert_eq!(report.outgoing, Exposure { shot_index: 0, local_frame: 3 });
        assert_eq!(report.incoming, Exposure { shot_index: 1, local_frame: 6 });
        assert!(report.within_tolerance());
        assert_eq!(report.checks.len(), 6);
        for (check, (name, scope, expected)) in report.checks.iter().zip([
            ("parcel corner", CheckScope::Anchor, Point(17., 4.)),
            ("palm", CheckScope::Anchor, Point(16., 7.)),
            ("parcel hold", CheckScope::Contact(ContactKind::HandGrip, CutSide::Outgoing), Point(16., 7.)),
            ("parcel hold", CheckScope::Contact(ContactKind::HandGrip, CutSide::Incoming), Point(16., 7.)),
            ("planted foot", CheckScope::Contact(ContactKind::FootSupport, CutSide::Outgoing), Point(13., 10.)),
            ("planted foot", CheckScope::Contact(ContactKind::FootSupport, CutSide::Incoming), Point(13., 10.)),
        ]) {
            assert_eq!((check.name.as_str(), check.scope), (name, scope));
            close(check.first, expected);
            close(check.second, expected);
            assert!(check.distance_px <= 1e-9 && check.within_tolerance);
        }
        assert_eq!(fs::read_to_string(project.0.join("sequence.json")).unwrap(), MANIFEST);
        assert_eq!(fs::read_to_string(project.0.join("in/graph-edits.json")).unwrap(), CORRECTIONS);
        for (tag, outgoing, wrapped, file_count) in [("out", true, true, 1), ("in", false, camera, 2)] {
            assert_eq!(fs::read_to_string(project.0.join(tag).join("graph.json")).unwrap(), scene(tag, outgoing, wrapped).to_string());
            assert_eq!(fs::read_dir(project.0.join(tag)).unwrap().count(), file_count);
        }
        assert_eq!(fs::read_dir(&project.0).unwrap().count(), 3);
        drop(project);
        assert!(sequence
            .verify_cut(2, [&corrected_camera, &incoming], &bindings(camera), 1e-9)
            .unwrap()
            .within_tolerance());
    }
}

#[test]
fn reports_world_drift_and_measures_both_contacts_on_each_side() {
    let project = Project::new();
    let (sequence, out, incoming) = project.fixture(true);
    let shifted = edit(&incoming, "in-parcel", Property::X, 5.);
    let report = sequence.verify_cut(2, [&out, &shifted], &bindings(true), 1.).unwrap();
    assert!(!report.within_tolerance());
    assert!((report.checks[0].distance_px - 2.).abs() < 1e-9);
    assert!(!report.checks[0].within_tolerance);
    assert!(report.checks[1].within_tolerance);

    let out_grip = edit(&out, "out-grip", Property::X, 0.75);
    let out_both = edit(&out_grip, "out-support", Property::Y, 2.);
    let in_grip = edit(&incoming, "in-grip", Property::X, 3.);
    let in_both = edit(&in_grip, "in-support", Property::Y, 4.);
    let report = sequence.verify_cut(2, [&out_both, &in_both], &bindings(true), 0.75).unwrap();
    assert!(!report.within_tolerance());
    for (check, (distance, within)) in report.checks.iter().zip([
        (0., true), (0., true), (0.75, true), (3., false), (2., false), (4., false),
    ]) {
        assert!((check.distance_px - distance).abs() < 1e-9, "{check:?}");
        assert_eq!(check.within_tolerance, within, "{check:?}");
    }
    assert_eq!(report.checks[2].distance_px, 0.75);
    let report = sequence.verify_cut(2, [&out_both, &in_both], &bindings(true), 0.749).unwrap();
    assert!(!report.checks[2].within_tolerance);
}

#[test]
fn rejects_bad_boundaries_and_bindings_instead_of_returning_a_report() {
    let project = Project::new();
    let (sequence, out, incoming) = project.fixture(true);
    let why = |frame, graphs: [&Graph; 2], bindings: &CutBindings<'_>, tolerance| {
        sequence.verify_cut(frame, graphs, bindings, tolerance).unwrap_err().to_string()
    };
    let valid = bindings(true);
    for frame in [0, 1, 3, 4, 5, u64::MAX] {
        assert_eq!(why(frame, [&out, &incoming], &valid, 1.), format!("global frame {frame} is not a cut"));
    }
    for tolerance in [-1., f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(why(2, [&out, &incoming], &valid, tolerance), "continuity tolerance must be finite and nonnegative");
    }
    for (binding, reason) in [
        (point("missing", 0., 0.), "outgoing: missing node \"missing\""),
        (point("out-hud", 0., 0.), "outgoing: node \"out-hud\" is outside the declared world roots"),
        (point("out-parcel", f64::NAN, 0.), "outgoing: point on node \"out-parcel\" must be finite"),
        (point("out-parcel", 0., f64::INFINITY), "outgoing: point on node \"out-parcel\" must be finite"),
    ] {
        let anchors = [AnchorBinding { outgoing: binding, ..ANCHORS[0] }];
        assert_eq!(why(2, [&out, &incoming], &CutBindings { anchors: &anchors, ..valid }, 1.), reason);
    }
    for (incoming_frame, reason) in [
        (WorldFrame { roots: &["missing"], ..valid.incoming }, "incoming: missing node \"missing\""),
        (WorldFrame { camera_focus: Some("missing"), ..valid.incoming }, "incoming: missing node \"missing\""),
        (WorldFrame { camera_focus: None, ..valid.incoming }, "incoming: world root \"in-actor\" must have parent None"),
        (WorldFrame { camera_focus: Some("in-camera--lens"), ..valid.incoming }, "incoming: world root \"in-actor\" must have parent Some(\"in-camera--lens\")"),
    ] {
        assert_eq!(why(2, [&out, &incoming], &CutBindings { incoming: incoming_frame, ..valid }, 1.), reason);
    }
    let empty = CutBindings { anchors: &[], contacts: &[], ..valid };
    assert_eq!(why(2, [&out, &incoming], &empty, 1.), "cut has no anchor or contact bindings");
    let no_roots = CutBindings {
        outgoing: WorldFrame { roots: &[], ..valid.outgoing },
        ..valid
    };
    assert_eq!(why(2, [&out, &incoming], &no_roots, 1.), "outgoing: world roots must not be empty");

    let mut short_source = scene("in", false, true);
    short_source["duration"] = json!(0.6);
    let too_short = Graph::parse(short_source.to_string().as_bytes()).unwrap();
    assert_eq!(why(2, [&out, &too_short], &valid, 1.), "incoming: graph does not match the shot canvas, fps and frame range");
    for node in ["out-camera--lens", "out-actor", "out-hand"] {
        let collapsed = edit(&out, node, Property::Scale, -1.);
        let affected = if node == "out-camera--lens" { "out-camera--focus" } else { node };
        assert_eq!(why(2, [&collapsed, &incoming], &valid, 1.), format!("outgoing: node {affected:?} has a singular transform"));
    }
    let max = f64::MAX;
    let far = [AnchorBinding {
        outgoing: point("out-parcel", max, 0.),
        incoming: point("in-parcel", -max, 0.),
        ..ANCHORS[0]
    }];
    let unwrapped_in = Graph::parse(scene("in", false, false).to_string().as_bytes()).unwrap();
    let far_cut = CutBindings { anchors: &far, ..bindings(false) };
    assert_eq!(why(2, [&out, &unwrapped_in], &far_cut, 1.), "Anchor \"parcel corner\": distance must be finite");
    let scaled = edit(&out, "out-parcel", Property::Scale, 1.);
    assert_eq!(why(2, [&scaled, &unwrapped_in], &far_cut, 1.), "outgoing: world point on node \"out-parcel\" must be finite");

    assert_eq!(fs::read_to_string(project.0.join("sequence.json")).unwrap(), MANIFEST);
    assert_eq!(fs::read_to_string(project.0.join("in/graph-edits.json")).unwrap(), CORRECTIONS);
}
