//! Assert contacts, joint anatomy and conservative painted bounds on the native graph.
use std::{collections::HashMap, env, fs};
use trazempo_pose::{Point, graph::{Geometry, Graph, PathCommand}};

const SUB: usize = 16;
const FLOOR: f64 = 648.;
const EPS: f64 = 1e-7;
const SIDES: [&str; 2] = ["near", "far"];

fn sub(Point(x, y): Point, Point(a, b): Point) -> Point { Point(x-a, y-b) }
fn cross(Point(x, y): Point, Point(a, b): Point) -> f64 { x*b-y*a }
fn length(Point(x, y): Point) -> f64 { x.hypot(y) }
fn gap(a: Point, b: Point) -> f64 { length(sub(a, b)) }
fn angle(a: Point, b: Point) -> f64 { cross(a, b).atan2(a.0*b.0+a.1*b.1).to_degrees() }

#[derive(Clone, Copy)]
struct Plant { side: usize, strike: f64, flat: f64, roll: f64, off: f64, heel: f64 }

fn hull(geom: &Geometry) -> Vec<Point> {
    match geom {
        Geometry::Line { from, to } => vec![*from, *to],
        Geometry::Ellipse { origin: Point(x,y), size: Point(w,h) }
        | Geometry::Rect { origin: Point(x,y), size: Point(w,h) } =>
            vec![Point(*x,*y), Point(x+w,*y), Point(*x,y+h), Point(x+w,y+h)],
        Geometry::Path { commands } => commands.iter().flat_map(|c| match *c {
            PathCommand::MoveTo { to } | PathCommand::LineTo { to } => vec![to],
            PathCommand::QuadTo { control, to } => vec![control, to],
            PathCommand::CubicTo { control1, control2, to } => vec![control1, control2, to],
            PathCommand::Close {} => vec![],
        }).collect(),
        Geometry::Text { .. } => panic!("unexpected text in figure"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Limb {
    joints: [Point; 3], interior: f64, art_angle: f64, end: [Point; 2],
}

#[derive(Debug, PartialEq)]
struct Pose { limbs: [Limb; 4], hip: Point, balance: Point, camera: Point, bounds: [f64; 4] }

fn sample(graph: &Graph, f: f64) -> Pose {
    let time = f / 24.;
    let nodes: HashMap<_, _> = graph.sample(time).unwrap().into_iter().map(|n| (n.node.id(), n)).collect();
    let origin = |id: &str| nodes[id].world_transform.map_point(Point(0., 0.));
    let actor = |id: &str| origin(&format!("actor--{id}"));
    let hip = actor("hip");
    let camera = if nodes.contains_key("camera") { origin("camera") } else { Point(0., 0.) };
    if nodes.contains_key("camera") {
        assert!(gap(origin("ground-mark-0"), camera) < EPS);
    }
    let limbs = std::array::from_fn(|i| {
        let side = SIDES[i % 2];
        let leg = i >= 2;
        let kind = if leg { "leg" } else { "arm" };
        let id = format!("actor--{side}_{kind}");
        let node = &nodes[id.as_str()];
        let ik = graph.sample_arm(&id, time).unwrap().unwrap();
        let map = |[x,y]: [f64;2]| node.world_transform.map_point(Point(x-ik.target[0], y-ik.target[1]));
        let joints = [ik.joints.shoulder, ik.joints.elbow, ik.joints.wrist].map(map);
        let [root, hinge, distal] = joints;
        let (a,b) = (sub(hinge,root), sub(distal,hinge));
        let interior = 180. - angle(a,b).abs();
        let lengths = if leg { [139.,132.] } else { [104.,96.] };
        let limits = if leg { [25.,178.] } else { [30.,175.] };
        assert_eq!(node.node.joint_limits(), Some(limits));
        assert!((limits[0]-EPS..=limits[1]+EPS).contains(&interior), "{id} f{f}: {interior} deg");
        assert!(ik.is_reachable() && gap(distal,map(ik.target)) < EPS, "{id} f{f}: target residual {}px", gap(distal,map(ik.target)));
        assert!(cross(sub(distal,root),a) * if leg { -1. } else { 1. } > EPS, "{id} f{f}: bend reversed");
        assert!((length(a)-lengths[0]).abs() < EPS && (length(b)-lengths[1]).abs() < EPS, "{id} f{f}: length changed");
        let socket = actor(&format!("{side}_{}", if leg { "boot" } else { "hand" }));
        assert!(gap(distal,socket) < EPS, "{id} f{f}: floating cuff");
        let end = if leg { [actor(&format!("{side}_heel")), actor(&format!("{side}_toe"))] }
            else { [socket, actor(&format!("{side}_palm_grip"))] };
        let axis = sub(end[1], end[0]);
        let art_angle = angle(b, if leg { Point(-axis.1, axis.0) } else { axis });
        assert!(art_angle.abs() < if leg { 63. } else { 26. }, "{id} f{f}: wrist/boot angle {art_angle}");
        Limb { joints, interior, art_angle, end }
    });
    let mut bounds = [f64::INFINITY,f64::INFINITY,f64::NEG_INFINITY,f64::NEG_INFINITY];
    for (&id, node) in nodes.iter().filter(|(id,n)| id.starts_with("actor--") && n.node.shape().is_some()) {
        let shape = graph.sample_shape(id,time).unwrap().unwrap();
        let pad = shape.stroke().map_or(0., |s| s.width*0.5);
        for p in hull(shape.geometry()) {
            let Point(x,y) = node.world_transform.map_point(p);
            bounds = [bounds[0].min(x-pad),bounds[1].min(y-pad),bounds[2].max(x+pad),bounds[3].max(y+pad)];
        }
    }
    assert!(bounds[0] >= 0. && bounds[1] >= 0. && bounds[2] <= 960. && bounds[3] <= 720., "f{f}: clipped art {bounds:?}");
    let balance = nodes["actor--torso"].world_transform.map_point(Point(0.,-76.));
    Pose { limbs, hip, balance, camera, bounds }
}

fn report_stance(name: &str, angles: &mut [f64]) {
    angles.sort_by(f64::total_cmp);
    let quantile = |p: usize| angles[(angles.len()-1)*p/100];
    println!("{name} planted knees (n={} limb samples): min/p10/p50/p90/max = {:.2}/{:.2}/{:.2}/{:.2}/{:.2} deg",
             angles.len(), quantile(0), quantile(10), quantile(50), quantile(90), quantile(100));
}

fn report_squat(poses: &[Pose]) {
    for (phase, f) in [("rest",0),("descent",42),("bottom",64),("return",90),("settled",119)] {
        let pose = &poses[f*SUB];
        let midfoot = (pose.limbs[2].end[0].0 + pose.limbs[2].end[1].0
                     + pose.limbs[3].end[0].0 + pose.limbs[3].end[1].0)/4.;
        let pitch = angle(Point(0.,-1.), sub(pose.balance,pose.hip));
        println!("squat {phase} f{f}: midfoot x={midfoot:.2}px, hip-midfoot={:+.2}px, torso-midfoot={:+.2}px, torso pitch={pitch:.2}deg, hip y={:.2}px",
                 pose.hip.0-midfoot, pose.balance.0-midfoot, pose.hip.1);
    }
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let [name, path, contacts] = args.as_slice() else { panic!("usage: probe STUDY PROJECT CONTACTS.tsv") };
    let walk = name == "walk";
    let graph = Graph::load(path.as_ref()).unwrap();
    let frames = if walk { 136 } else { 120 };
    assert_eq!((graph.canvas().width,graph.canvas().height,graph.fps(),graph.duration()), (960,720,24,frames as f64/24.));
    let plants: Vec<_> = fs::read_to_string(contacts).unwrap().lines().map(|line| {
        let values: Vec<f64> = line.split_whitespace().map(|x| x.parse().unwrap()).collect();
        let [side,strike,flat,roll,off,heel] = values[..] else { panic!("invalid plant row") };
        Plant { side: side as usize, strike, flat, roll, off, heel }
    }).collect();
    let mut drift = 0_f64;
    let mut step = 0_f64;
    let mut bend = [[180_f64,0_f64]; 4];
    let mut art_angles = [0_f64;4];
    let mut painted = [960_f64,720_f64,0_f64,0_f64];
    let mut air = [0_usize; 2];
    let mut max_air = 0_f64;
    let mut balance = f64::INFINITY;
    let mut contra = 0;
    let (mut walk_knees, mut run_knees) = (Vec::new(), Vec::new());
    let mut poses: Vec<Pose> = Vec::new();
    for tick in 0..frames*SUB {
        let f = tick as f64/SUB as f64;
        let pose = sample(&graph,f);
        let mut both_air = f64::INFINITY;
        for (i, limb) in pose.limbs.iter().enumerate() {
            bend[i] = [bend[i][0].min(limb.interior),bend[i][1].max(limb.interior)];
            art_angles[i] = art_angles[i].max(limb.art_angle.abs());
            if let Some(prev) = poses.last() {
                for (a,b) in limb.joints.iter().chain(limb.end.iter()).zip(prev.limbs[i].joints.iter().chain(prev.limbs[i].end.iter())) {
                    let jump = gap(*a,*b).max(gap(sub(*a,pose.camera),sub(*b,prev.camera)));
                    assert!(jump < 4.5,"limb {i} f{f}: discontinuity {jump}px per subframe");
                    step = step.max(jump);
                }
            }
            if i < 2 { continue; }
            let [heel,toe] = limb.end.map(|p| sub(p,pose.camera));
            let clearance = FLOOR - heel.1.max(toe.1);
            assert!(clearance >= -EPS,"boot {i} f{f}: ground penetration {clearance}px");
            both_air = both_air.min(clearance);
            for p in plants.iter().filter(|p| p.side == i-2 && (p.strike..=p.off).contains(&f)) {
                let hd = gap(heel,Point(p.heel,FLOOR));
                let td = gap(toe,Point(p.heel+69.,FLOOR));
                let d = if f < p.flat { hd } else if f <= p.roll { hd.max(td) } else { td };
                assert!(d <= 1.,"boot {i} f{f}: plant drift {d}px");
                drift = drift.max(d);
                if walk && f < 60. { walk_knees.push(limb.interior); }
                if walk && f >= 92. { run_knees.push(limb.interior); }
                if walk && f == p.strike {
                    assert!(toe.1 < heel.1-10., "f{f}: strike is not heel-first");
                    let arm = &pose.limbs[i-2];
                    let other = &pose.limbs[1-(i-2)];
                    assert!(arm.joints[2].0-arm.joints[0].0 < other.joints[2].0-other.joints[0].0-60., "f{f}: no opposed arm swing");
                    contra += 1;
                }
                if walk && f == p.off { assert!(heel.1 < toe.1-20., "f{f}: no toe-off"); }
            }
        }
        if walk {
            if f < 77. { assert!(both_air <= 1., "f{f}: premature flight"); }
            if both_air > 1. { air[0] += 1; }
            if f >= 92. && both_air > 1. { air[1] += 1; }
            max_air = max_air.max(both_air);
        } else {
            let left = pose.limbs[2].end[0].0.min(pose.limbs[3].end[0].0);
            let right = pose.limbs[2].end[1].0.max(pose.limbs[3].end[1].0);
            balance = balance.min((pose.balance.0-left).min(right-pose.balance.0));
            assert!(balance > 12.,"f{f}: balance proxy too close to edge: {balance}px");
        }
        for (i,v) in pose.bounds.iter().enumerate() {
            painted[i] = if i < 2 { painted[i].min(*v) } else { painted[i].max(*v) };
        }
        poses.push(pose);
    }
    for (tick,pose) in poses.iter().enumerate().rev() {
        assert_eq!(sample(&graph,tick as f64/SUB as f64),*pose,"reverse seek mismatch at tick {tick}");
    }
    println!("{name}: {frames} frames, {} native timestamps at 1/{SUB} frame, {} limb samples, exact reverse seek, zero clamps",poses.len(),poses.len()*4);
    println!("worst planted drift {drift:.4}px; max joint/landmark step {step:.4}px per subframe (world and screen)");
    println!("limb interior ranges (near arm, far arm, near knee, far knee) {bend:.2?} deg; max wrist/ankle angles {art_angles:.2?} deg");
    println!("painted bounds (left, top, right, bottom; conservative path hulls) {painted:.2?} px");
    if walk {
        assert!(air[1] > 80 && max_air > 12. && contra >= 9);
        println!("{} subframes with both soles >1px clear ({} at full run), max simultaneous sole clearance {max_air:.2}px; {contra} counter-swung heel strikes",air[0],air[1]);
        report_stance("walk f0–<60", &mut walk_knees);
        report_stance("run f92–end", &mut run_knees);
    } else {
        let low = &poses[64*SUB];
        assert!(low.hip.1-poses[0].hip.1 > 120. && bend[2][0] < 70. && bend[3][0] < 70.);
        assert!(gap(poses[0].hip,poses.last().unwrap().hip) < EPS);
        println!("squat bottom at f64: hip ({:.2},{:.2}), knees {:.2}/{:.2} deg; min torso/hip balance-proxy support margin {balance:.2}px",low.hip.0,low.hip.1,low.limbs[2].interior,low.limbs[3].interior);
        report_squat(&poses);
    }
}
