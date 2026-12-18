//! Sample the actual native v3 graph at 16 ticks per exposure, without a window.
use std::{collections::HashMap, env, fs};
use trazempo_pose::{Point, graph::{Geometry, Graph, PathCommand, SampledNode}};

const SUB: usize = 16;
const FPS: u32 = 24;
const EPS: f64 = 1e-7;
const FLOOR: f64 = 648.;

fn delta(Point(x, y): Point, Point(a, b): Point) -> Point { Point(x-a, y-b) }
fn len(Point(x, y): Point) -> f64 { x.hypot(y) }
fn cross(Point(x, y): Point, Point(a, b): Point) -> f64 { x*b-y*a }
fn angle(a: Point, b: Point) -> f64 { cross(a, b).atan2(a.0*b.0+a.1*b.1).to_degrees() }

#[derive(Clone, Copy, Debug)]
struct Bounds { left: f64, top: f64, right: f64, bottom: f64 }

impl Bounds {
    fn empty() -> Self {
        Self { left: f64::INFINITY, top: f64::INFINITY,
               right: f64::NEG_INFINITY, bottom: f64::NEG_INFINITY }
    }
    fn add(&mut self, Point(x, y): Point, pad: f64) {
        self.left = self.left.min(x-pad);
        self.right = self.right.max(x+pad);
        self.top = self.top.min(y-pad);
        self.bottom = self.bottom.max(y+pad);
    }
    fn margin(self) -> f64 { self.left.min(self.top).min(960.-self.right).min(720.-self.bottom) }
}

fn bounds(graph: &Graph, node: SampledNode<'_>, time: f64) -> Bounds {
    let shape = graph.sample_shape(node.node.id(), time).unwrap().unwrap();
    let pad = shape.stroke().map_or(0., |stroke| stroke.width/2.);
    let mut bounds = Bounds::empty();
    let mut add = |p| bounds.add(node.world_transform.map_point(p), pad);
    match shape.geometry() {
        Geometry::Rect { origin: Point(x, y), size: Point(w, h) } |
        Geometry::Ellipse { origin: Point(x, y), size: Point(w, h) } => {
            for p in [Point(*x,*y), Point(x+w,*y), Point(*x,y+h), Point(x+w,y+h)] { add(p); }
        }
        Geometry::Line { from, to } => { add(*from); add(*to); }
        Geometry::Path { commands } => for &command in commands {
            // Both strokes and Bezier curves stay inside this padded control hull.
            match command {
                PathCommand::MoveTo { to } | PathCommand::LineTo { to } => add(to),
                PathCommand::QuadTo { control, to } => { add(control); add(to); }
                PathCommand::CubicTo { control1, control2, to } => { add(control1); add(control2); add(to); }
                PathCommand::Close {} => (),
            }
        },
        Geometry::Text { .. } => panic!("unexpected text in the study"),
    }
    bounds
}

struct Sample<'a> { graph: &'a Graph, nodes: HashMap<&'a str, SampledNode<'a>>, time: f64 }

impl Sample<'_> {
    fn origin(&self, id: &str) -> Point {
        self.nodes[format!("actor--{id}").as_str()].world_transform.map_point(Point(0., 0.))
    }
    fn frame(&self) -> f64 { self.time * FPS as f64 }
    fn limb(&self, side: &str, leg: bool) -> (f64, Point, Point) {
        let stem = format!("{side}_{}", if leg { "leg" } else { "arm" });
        let id = format!("actor--{stem}");
        let controller = self.nodes[id.as_str()];
        let ik = self.graph.sample_arm(&id, self.time).unwrap().unwrap();
        let map = |[x,y]: [f64;2]| controller.world_transform.map_point(Point(x-ik.target[0], y-ik.target[1]));
        let [root, hinge, end, target] = [ik.joints.shoulder, ik.joints.elbow, ik.joints.wrist, ik.target].map(map);
        let kind = if leg { "boot" } else { "hand" };
        let upper = delta(hinge, root);
        let lower = delta(end, hinge);
        let bend = cross(delta(end, root), upper);
        let interior = 180. - angle(upper, lower).abs();
        let limits = if leg { [25., 178.] } else { [30., 175.] };
        let f = self.frame();
        assert!(ik.is_reachable() && len(delta(end, target)) < EPS,
                "{stem} f{f}: unreachable, target miss {} px", len(delta(end, target)));
        assert_eq!(controller.node.joint_limits(), Some(limits));
        assert!((limits[0]..=limits[1]).contains(&interior), "{stem} f{f}: interior {interior}");
        assert_eq!(bend < 0., leg, "{stem} f{f}: flipped bend");
        for (actual, rest) in [len(upper), len(lower)].into_iter().zip(controller.node.arm().unwrap().lengths) {
            assert!((actual-rest).abs() < EPS, "{stem} f{f}: link length changed");
        }
        assert!(len(delta(end, self.origin(&format!("{side}_{kind}")))) < EPS,
                "{stem} f{f}: art split at the socket");
        (interior, end, lower)
    }
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    assert_eq!(args.len(), 2, "usage: upper-probe punch|hammer PATH/graph.json");
    let hammer = match args[0].as_str() { "hammer" => true, "punch" => false, _ => panic!("bad take") };
    let count = if hammer { 108 } else { 84 };
    let graph = Graph::parse(&fs::read(&args[1]).unwrap()).unwrap();
    assert_eq!((graph.canvas().width, graph.canvas().height, graph.fps(), graph.duration()),
               (960, 720, FPS, count as f64 / FPS as f64));
    let seconds = |tick| tick as f64 / (FPS as usize * SUB) as f64;
    let sequence: Vec<_> = (0..count*SUB).map(|tick| graph.sample(seconds(tick)).unwrap()).collect();
    let mut extrema = [[(f64::INFINITY, f64::NEG_INFINITY); 2]; 2];
    let mut wrists: [f64; 2] = [0.; 2];
    let mut grips: [f64; 2] = [0.; 2];
    let mut drift: f64 = 0.;
    let mut ankles: f64 = 0.;
    let mut max_step: f64 = 0.;
    let mut min_margin = f64::INFINITY;
    let mut high_clearance = f64::INFINITY;
    let mut punches = vec![];
    let mut hammers = vec![];
    let mut strike_gaps = vec![];
    let mut hips = vec![];
    let mut shoulders = vec![];
    for (tick, transforms) in sequence.iter().enumerate() {
        let s = Sample { graph: &graph, nodes: transforms.iter().map(|n| (n.node.id(), *n)).collect(),
                         time: seconds(tick) };
        let frame = s.frame();
        hips.push(s.origin("hip"));
        shoulders.push(s.origin(if hammer { "torso" } else { "shoulder" }));
        for (i, side) in ["near", "far"].into_iter().enumerate() {
            for (j, leg) in [false, true].into_iter().enumerate() {
                let (interior, end, lower) = s.limb(side, leg);
                let (low, high) = &mut extrema[i][j];
                *low = low.min(interior);
                *high = high.max(interior);
                if leg {
                    let heel_x = if hammer { [487., 333.] } else { [488., 334.] }[i];
                    let heel = s.origin(&format!("{side}_heel"));
                    let toe = s.origin(&format!("{side}_toe"));
                    let sole = delta(toe, heel);
                    let ankle = angle(lower, Point(-sole.1, sole.0)).abs();
                    let gap = len(delta(heel, Point(heel_x,FLOOR))).max(len(delta(toe, Point(heel_x+69.,FLOOR))));
                    assert!(gap < EPS && ankle < 60., "{side} f{frame}: sole drift {gap}, ankle {ankle}");
                    drift = drift.max(gap);
                    ankles = ankles.max(ankle);
                } else {
                    let marker = if hammer { "palm_grip" } else { "knuckles" };
                    let palm = s.origin(&format!("{side}_{marker}"));
                    let axis = delta(palm, end);
                    let wrist = angle(lower, axis).abs();
                    wrists[i] = wrists[i].max(wrist);
                    assert!(wrist <= if hammer { 27. } else { 14. }, "{side} f{frame}: wrist angle {wrist}");
                    if hammer {
                        let grip = s.origin(&format!("{side}_hammer_grip"));
                        let shaft = delta(s.origin("far_hammer_grip"), s.origin("near_hammer_grip"));
                        let shaft_angle = angle(shaft, axis);
                        let gap = len(delta(palm, grip));
                        grips[i] = grips[i].max(gap);
                        assert!(gap <= 1. && (55. ..=115.).contains(&shaft_angle),
                                "{side} f{frame}: grip drift {gap}, grip/shaft angle {shaft_angle}");
                    } else if i == 0 { punches.push(palm); }
                }
            }
        }
        for &node in transforms {
            if node.node.shape().is_none() || node.node.id() == "paper" { continue; }
            let bb = bounds(&graph, node, s.time);
            let margin = bb.margin();
            min_margin = min_margin.min(margin);
            assert!(margin > 12., "{} f{frame}: clipped {:?}", node.node.id(), bb);
            if node.node.id() == "actor--steel-head" {
                let block = bounds(&graph, s.nodes["block"], s.time);
                if bb.right >= block.left && bb.left <= block.right {
                    assert!(bb.bottom <= block.top + EPS,
                            "f{frame}: steel enters block by {} px", bb.bottom-block.top);
                }
                strike_gaps.push(block.top-bb.bottom);
                if (43*SUB..=48*SUB).contains(&tick) {
                    let hair = bounds(&graph, s.nodes["actor--hair"], s.time);
                    let clearance = hair.top-bb.bottom;
                    assert!(clearance > 6., "f{frame}: high steel silhouette clears the head by only {clearance} px");
                    high_clearance = high_clearance.min(clearance);
                }
            }
        }
        if hammer {
            let face = s.origin("face_left");
            hammers.push(s.origin("hammer"));
            if tick == 57*SUB {
                let face_end = s.origin("face_right");
                assert!((face.1-493.25).abs() < EPS && (face_end.1-493.25).abs() < EPS);
                assert!(624. < face.0 && face.0 < face_end.0 && face_end.0 < 745.);
            }
        }
        if tick > 0 {
            for (a,b) in transforms.iter().zip(&sequence[tick-1]) {
                // Bound every node's transform-frame displacement, plus its local
                // +100 x and y axes, so rotations as well as translations are tested.
                for point in [Point(0.,0.), Point(100.,0.), Point(0.,100.)] {
                    let step = len(delta(a.world_transform.map_point(point), b.world_transform.map_point(point)));
                    assert!(step <= 12., "{} f{frame}: jump {step} px/tick", a.node.id());
                    max_step = max_step.max(step);
                }
            }
        }
    }
    for (tick, sample) in sequence.iter().enumerate().rev() {
        assert_eq!(graph.sample(seconds(tick)).unwrap(), *sample, "reverse seek at tick {tick}");
    }

    let at = |frame: usize| frame * SUB;
    if hammer {
        let mm = |frame| hammers[at(frame)];
        let gap = |frame| strike_gaps[at(frame)];
        assert!(mm(0).1-mm(43).1 > 150. && hips[at(57)].0-hips[at(48)].0 > 45.);
        assert!(gap(56)>45. && gap(57).abs()<EPS && gap(59)>35.);
        assert!(len(delta(mm(0), mm(count-1))) < EPS, "carry did not recover");
        println!("high_steel_above_hair_min_px={high_clearance:.6}");
        println!("raise_px={:.6}\nstrike_frame=57\nstrike_gap_px={:.9}\nlast_exposure_drop_px={:.6}\nrebound_clearance_px={:.6}",
                 mm(0).1-mm(43).1, gap(57), gap(56)-gap(57), gap(59));
        println!("near_grip_max_px={:.9}\nfar_grip_max_px={:.9}", grips[0], grips[1]);
    } else {
        let p = |frame| punches[at(frame)];
        let hip = |frame| hips[at(frame)];
        let shoulder = |frame| shoulders[at(frame)];
        assert!(p(0).0-p(24).0>35. && hip(30).0-hip(26).0>22.);
        assert!(shoulder(32).0-hip(32).0 > shoulder(30).0-hip(30).0+6.);
        assert!(p(35).0-p(31).0>100. && p(35).0-p(42).0>120.);
        assert!(len(delta(p(0), p(count-1))) < EPS, "fist did not return to guard");
        println!("extension_frame=35\nchamber_px={:.6}\nsnap_px_over_four_exposures={:.6}\nrecoil_px={:.6}",
                 p(0).0-p(24).0, p(35).0-p(31).0, p(35).0-p(42).0);
    }
    println!("frames={count}\ntimestamps={}\nlimb_samples={}\nreverse_seek=exact\nunreachable_samples=0",
             count*SUB, count*SUB*4);
    println!("near_wrist_max_deg={:.6}\nfar_wrist_max_deg={:.6}\nankle_max_deg={ankles:.6}", wrists[0], wrists[1]);
    println!("sole_drift_max_px={drift:.9}\ncanvas_margin_min_px={min_margin:.6}\ncontinuity_max_px_per_tick={max_step:.6}");
    for (i, side) in ["near", "far"].into_iter().enumerate() {
        for (j, kind) in ["elbow", "knee"].into_iter().enumerate() {
            let (lo, hi) = extrema[i][j];
            println!("{side}_{kind}_interior_min_deg={lo:.6}\n{side}_{kind}_interior_max_deg={hi:.6}");
        }
    }
}
