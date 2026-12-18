//! Sample the isolated contact study with the actual v3 runtime (not Python IK).
use std::{collections::HashMap, env, fs, io::{self, Write}};
use trazempo_pose::{Point, graph::{Graph, SampledNode}};

const FRAMES: usize = 120;
const FPS: usize = 24;
const SUBFRAMES: usize = 16;
const FLOOR: f64 = 648.;
const PX: f64 = 1.;
const EPS: f64 = 1e-7;

fn sub(Point(x, y): Point, Point(a, b): Point) -> Point { Point(x - a, y - b) }
fn cross(Point(x, y): Point, Point(a, b): Point) -> f64 { x * b - y * a }
fn length(Point(x, y): Point) -> f64 { x.hypot(y) }
fn angle(a: Point, b: Point) -> f64 { cross(a, b).atan2(a.0 * b.0 + a.1 * b.1).to_degrees() }

struct Sample<'a> {
    graph: &'a Graph,
    nodes: HashMap<&'a str, SampledNode<'a>>,
    tick: usize,
}

impl Sample<'_> {
    fn time(&self) -> f64 { self.tick as f64 / (FPS * SUBFRAMES) as f64 }
    fn frame(&self) -> f64 { self.tick as f64 / SUBFRAMES as f64 }

    fn origin(&self, id: &str) -> Point {
        self.nodes[format!("study--{id}").as_str()].world_transform.map_point(Point(0., 0.))
    }

    fn row(&self, side: &str, leg: bool) -> String {
        let part = if leg { "leg" } else { "arm" };
        let stem = format!("{side}_{part}");
        let controller = &self.nodes[format!("study--{stem}").as_str()];
        let ik = self.graph.sample_arm(controller.node.id(), self.time()).unwrap().unwrap();
        let world = controller.world_transform;
        // Controller origin is the requested target, *not* the solved joint.
        let map = |[x, y]: [f64; 2]| world.map_point(Point(x - ik.target[0], y - ik.target[1]));
        let [root, hinge, distal] = [ik.joints.shoulder, ik.joints.elbow, ik.joints.wrist].map(map);
        let target = map(ik.target);
        let art = if leg { "boot" } else { "hand" };
        let socket_gap = [(root, format!("{stem}-upper")), (hinge, format!("{stem}-lower")),
                          (distal, format!("{side}_{art}"))].into_iter()
            .map(|(q, socket)| length(sub(q, self.origin(&socket))))
            .fold(0., f64::max);
        let target_gap = length(sub(distal, target));
        let frame = self.frame();
        let who = format!("{stem} f{frame}");
        assert!(ik.is_reachable() && target_gap < EPS && socket_gap < EPS,
                "{who}: reach/socket {target_gap}/{socket_gap}");
        let upper = sub(hinge, root);
        let lower = sub(distal, hinge);
        let actual_lengths = [length(upper), length(lower)];
        let link_gap = actual_lengths.into_iter().zip(controller.node.arm().unwrap().lengths)
            .map(|(actual, rest)| (actual - rest).abs()).fold(0., f64::max);
        let interior = 180. - angle(upper, lower).abs();
        let limits = if leg { [25., 178.] } else { [30., 175.] };
        assert_eq!(controller.node.joint_limits(), Some(limits), "{who}: T2 limits");
        assert!(link_gap < EPS && (limits[0]..=limits[1]).contains(&interior),
                "{who}: link error {link_gap}, interior {interior}");
        let bend = cross(sub(distal, root), upper);
        assert!(if leg { bend < 0. } else { bend > 0. }, "{who}: bend reversed");

        let (phase, a, b, artwork, relative, drift, clear, shaft_vs_art) = if leg {
            self.boot(side, lower)
        } else {
            let palm = self.origin(&format!("{side}_palm_grip"));
            let grip = self.origin(&format!("{side}_hammer_grip"));
            let palm_axis = sub(palm, distal);
            let wrist = angle(lower, palm_axis);
            let gap = length(sub(palm, grip));
            let shaft = sub(self.origin("far_hammer_grip"), self.origin("near_hammer_grip"));
            let shaft_angle = angle(palm_axis, shaft).abs();
            assert!(gap <= PX && wrist.abs() <= 20. && (58. ..=123.).contains(&shaft_angle),
                    "{who}: palm drift {gap}, wrist {wrist}, palm vs shaft {shaft_angle}");
            let phase = if frame <= 26. { "low" } else if (51. ..=64.).contains(&frame) { "chest" }
                else if frame >= 90. { "high" } else { "transfer" };
            (phase, palm, grip, angle(Point(1., 0.), palm_axis), wrist, gap, f64::NAN, shaft_angle)
        };
        let mut cols = vec![self.tick.to_string(), frame.to_string(), side.into(), part.into(), phase.into()];
        for Point(x, y) in [root, hinge, distal, target, a, b] {
            cols.extend([x.to_string(), y.to_string()]);
        }
        for value in [interior, artwork, relative, drift, clear, shaft_vs_art, target_gap, socket_gap, link_gap] {
            cols.push(if value.is_nan() { String::new() } else { value.to_string() });
        }
        cols.join(",")
    }

    fn boot(&self, side: &str, shin: Point) -> (&'static str, Point, Point, f64, f64, f64, f64, f64) {
        let heel = self.origin(&format!("{side}_heel"));
        let toe = self.origin(&format!("{side}_toe"));
        let sole = sub(toe, heel);
        let pitch = angle(Point(1., 0.), sole);
        // At neutral the sole points 90° counterclockwise from the incoming shin.
        let ankle = angle(shin, Point(-sole.1, sole.0));
        let clearance = FLOOR - heel.1.max(toe.1);
        let frame = self.frame();
        let heel_drift = |x| length(sub(heel, Point(x, FLOOR)));
        let toe_drift = |x| length(sub(toe, Point(x, FLOOR)));
        let (phase, drift) = match (side, frame) {
            ("far", _) => ("support", heel_drift(341.).max(toe_drift(410.))),
            (_, f) if f < 13. => ("approach", f64::NAN),
            (_, f) if f < 26. => ("heel", heel_drift(474.)),
            (_, f) if f <= 72. => ("flat", heel_drift(474.).max(toe_drift(543.))),
            (_, f) if f <= 94. => ("toe", toe_drift(543.)),
            _ => ("lift", f64::NAN),
        };
        assert!(clearance >= -EPS && (drift.is_nan() || drift <= PX) && ankle.abs() < 60.,
                "{side} boot f{frame}: {phase}, clearance {clearance}, drift {drift}, ankle {ankle}");
        match phase {
            "heel" => assert!(pitch < 0. && toe.1 < heel.1, "heel does not lead f{frame}"),
            "toe" => assert!(pitch > 0. && heel.1 < toe.1, "toe does not lead f{frame}"),
            "flat" | "support" => assert!(pitch.abs() < EPS, "flat sole pitched f{frame}"),
            _ => assert!(clearance > 0., "{phase}: sole did not release f{frame}"),
        }
        (phase, heel, toe, pitch, ankle, drift, clearance, f64::NAN)
    }
}

fn rows(graph: &Graph, tick: usize) -> Vec<String> {
    let seconds = tick as f64 / (FPS * SUBFRAMES) as f64;
    let nodes = graph.sample(seconds).unwrap().into_iter().map(|n| (n.node.id(), n)).collect();
    let sample = Sample { graph, nodes, tick };
    ["near", "far"].into_iter().flat_map(|side|
        [false, true].map(|leg| sample.row(side, leg))).collect()
}

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args_os().collect();
    assert_eq!(args.len(), 2, "usage: anatomy_contact_probe PATH/graph.json");
    let graph = Graph::parse(&fs::read(&args[1])?).unwrap();
    assert_eq!((graph.canvas().width, graph.canvas().height, graph.fps(), graph.duration()),
               (960, 720, FPS as u32, FRAMES as f64 / FPS as f64));
    let measurements: Vec<_> = (0..FRAMES*SUBFRAMES).map(|tick| rows(&graph, tick)).collect();
    for tick in (0..measurements.len()).rev() {
        assert_eq!(rows(&graph, tick), measurements[tick], "seek disagreement at tick {tick}");
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out, "tick,frame,side,part,phase,root_x,root_y,hinge_x,hinge_y,distal_x,distal_y,target_x,target_y,a_x,a_y,b_x,b_y,interior,art_deg,relative_deg,drift_px,clearance_px,shaft_vs_art_deg,target_gap_px,socket_gap_px,link_gap_px")?;
    for row in measurements.into_iter().flatten() { writeln!(out, "{row}")?; }
    out.flush()
}
