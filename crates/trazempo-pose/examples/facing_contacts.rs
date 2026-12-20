//! Sample detached production graphs: `cargo run -p trazempo-pose --example facing_contacts
//! -- RIGHT.json LEFT.json WINDOWS.json`. The fixture writer is examples/test_facing_contacts.py.

#[cfg(feature = "persistence")]
mod probe {
    use serde::{Deserialize, Serialize};
    use std::{collections::BTreeSet, env, error::Error, fs};
    use trazempo_pose::{
        Point,
        graph::{Geometry, Graph, SampledNode, Transform},
    };

    const HZ: f64 = 96.;
    const EPS: f64 = 1e-7;
    const SIDES: [&str; 2] = ["near", "far"];

    #[derive(Deserialize)]
    struct Window {
        label: String,
        actor: String,
        side: String,
        grip: String,
        start: f64,
        end: f64,
    }

    #[derive(Default, Serialize)]
    struct Report<'a> {
        label: &'a str,
        samples: usize,
        joint_samples: usize,
        unreachable: usize,
        right_grip_px: f64,
        left_grip_px: f64,
        wrist_drift_px: f64,
        plant_px: f64,
    }

    impl Report<'_> {
        fn passes(&self) -> bool {
            self.unreachable == 0
                && [
                    self.right_grip_px,
                    self.left_grip_px,
                    self.wrist_drift_px,
                    self.plant_px,
                ]
                .into_iter()
                .all(|value| value <= 1.)
        }
    }

    fn frame(nodes: &[SampledNode<'_>], id: &str) -> Transform {
        nodes
            .iter()
            .find(|n| n.node.id() == id)
            .unwrap_or_else(|| panic!("missing {id}"))
            .world_transform
    }

    fn origin(nodes: &[SampledNode<'_>], id: &str) -> Point {
        frame(nodes, id).map_point(Point(0., 0.))
    }

    fn distance(Point(x, y): Point, Point(u, v): Point) -> f64 {
        (x - u).hypot(y - v)
    }

    fn valid_joint(graph: &Graph, id: &str, t: f64) -> bool {
        let node = graph.node(id).unwrap();
        let pose = graph.sample_arm(id, t).unwrap().unwrap();
        let [upper, lower] = node.arm().unwrap().lengths;
        let [min, max] = node.joint_limits().unwrap();
        let [s, e, w] = [pose.joints.shoulder, pose.joints.elbow, pose.joints.wrist]
            .map(|[x, y]| Point(x, y));
        let cos = (upper * upper + lower * lower - distance(s, w).powi(2)) / (2. * upper * lower);
        let angle = cos.clamp(-1., 1.).acos().to_degrees();
        pose.is_reachable()
            && (distance(s, e) - upper).abs() <= EPS
            && (distance(e, w) - lower).abs() <= EPS
            && (min - EPS..=max + EPS).contains(&angle)
    }

    fn reflected(frame: Transform) -> bool {
        frame.xx * frame.yy - frame.xy * frame.yx < 0.
    }

    fn rect(graph: &Graph, id: &str) -> (Point, Point) {
        let Geometry::Rect { origin, size } = graph.node(id).unwrap().shape().unwrap().geometry() else {
            panic!("{id} is not a rectangle");
        };
        (*origin, *size)
    }

    fn audit<'a>(right: &Graph, left: &Graph, window: &'a Window) -> Report<'a> {
        let mut report = Report {
            label: &window.label,
            ..Report::default()
        };
        let Window {
            actor, side, grip, start, end, ..
        } = window;
        assert!(0. <= *start && start < end && *end <= right.duration());
        let internal = (start * HZ).floor() as u64 + 1..(end * HZ).ceil() as u64;
        let sample_times = std::iter::once(*start)
            .chain(internal.map(|i| i as f64 / HZ))
            .chain(std::iter::once(*end));
        let (Point(x, y), Point(w, h)) = rect(right, grip);
        let center = Point(x + w / 2., y + h / 2.);
        let ids = |suffix| SIDES.map(|side| format!("{actor}--{side}_{suffix}"));
        let hands = ids("hand");
        let grip_side = SIDES.iter().position(|s| s == side).unwrap();
        let joints = [ids("arm"), ids("leg")];
        let boots = ids("boot");
        let soles = [ids("heel"), ids("toe")];
        let torso = format!("{actor}--torso");
        let initial = [right.sample(*start).unwrap(), left.sample(*start).unwrap()];
        let floor_y = frame(&initial[0], "floor").map_point(rect(right, "floor").0).1;
        for t in sample_times {
            let frames = [right.sample(t).unwrap(), left.sample(t).unwrap()];
            let grip_positions = frames.each_ref().map(|f| frame(f, grip).map_point(center));
            assert_eq!(grip_positions[0], grip_positions[1], "{grip} moved at {t}s");
            let wrists = frames.each_ref().map(|f| hands.each_ref().map(|id| origin(f, id)));
            report.samples += 1;
            report.right_grip_px = report.right_grip_px.max(distance(wrists[0][grip_side], grip_positions[0]));
            report.left_grip_px = report.left_grip_px.max(distance(wrists[1][grip_side], grip_positions[1]));
            for (a, b) in wrists[0].into_iter().zip(wrists[1]) {
                report.wrist_drift_px = report.wrist_drift_px.max(distance(a, b));
            }
            for boot in &boots {
                report.plant_px = report.plant_px.max(distance(origin(&frames[0], boot), origin(&frames[1], boot)));
            }
            for (i, (graph, nodes)) in [right, left].into_iter().zip(&frames).enumerate() {
                assert_eq!(reflected(frame(nodes, &torso)), i == 1, "{actor} at {t}s");
                for boot in &boots {
                    assert_eq!(reflected(frame(nodes, boot)), i == 1, "{boot} at {t}s");
                }
                for id in joints.iter().flatten() {
                    report.joint_samples += 1;
                    report.unreachable += usize::from(!valid_joint(graph, id, t));
                }
                for id in soles.iter().flatten() {
                    let sole = origin(nodes, id);
                    report.plant_px = report.plant_px
                        .max((sole.1 - floor_y).abs())
                        .max(distance(sole, origin(&initial[i], id)));
                }
            }
        }
        report
    }

    // Compare both wrists through the unheld beats: the rebase is a shot edit,
    // not a runtime contact that jumps at grip boundaries.
    fn audit_take(right: &Graph, left: &Graph, windows: &[Window]) -> Result<(usize, f64), Box<dyn Error>> {
        let actors: BTreeSet<_> = windows.iter().map(|w| &w.actor).collect();
        let hands: Vec<_> = actors.iter()
            .flat_map(|actor| SIDES.map(|side| format!("{actor}--{side}_hand")))
            .collect();
        let mut count = 0;
        let mut worst: f64 = 0.;
        for t in (0..(right.duration() * HZ).ceil() as u64)
            .map(|tick| tick as f64 / HZ)
            .chain(std::iter::once(right.duration()))
        {
            let r = right.sample(t)?;
            let l = left.sample(t)?;
            for hand in &hands {
                count += 1;
                worst = worst.max(distance(origin(&r, hand), origin(&l, hand)));
            }
        }
        Ok((count, worst))
    }

    pub fn run() -> Result<(), Box<dyn Error>> {
        let args: Vec<_> = env::args_os().skip(1).collect();
        let [right, left, windows] = args.as_slice() else {
            return Err("usage: facing_contacts RIGHT.json LEFT.json WINDOWS.json".into());
        };
        let right = Graph::parse(&fs::read(right)?)?;
        let left = Graph::parse(&fs::read(left)?)?;
        let windows: Vec<Window> = serde_json::from_slice(&fs::read(windows)?)?;
        assert_eq!(right.duration(), left.duration());
        assert!(!windows.is_empty());
        let reports: Vec<_> = windows.iter().map(|w| audit(&right, &left, w)).collect();
        let (wrist_pairs, take_wrist_drift_px) = audit_take(&right, &left, &windows)?;
        println!("{}", serde_json::json!({
            "windows": reports, "wrist_pairs": wrist_pairs, "take_wrist_drift_px": take_wrist_drift_px,
        }));
        if reports.iter().all(Report::passes) && take_wrist_drift_px <= 1. {
            Ok(())
        } else {
            Err("contact, plant or joint limit failed".into())
        }
    }
}

#[cfg(feature = "persistence")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    probe::run()
}

#[cfg(not(feature = "persistence"))]
fn main() {
    eprintln!("facing_contacts requires the persistence feature");
    std::process::exit(1);
}
