//! Native, seek-order-independent checks for the 1080p salt duel.
use std::{collections::HashMap, env, fs, path::Path};
use trazempo_pose::{Point, graph::{Geometry, Graph, PathCommand, SampledNode}};

const SUB: usize = 16;
const FRAMES: usize = 192;
const SCALE: f64 = 1.43;
const FLOOR: f64 = 648. * SCALE;
const EPS: f64 = 1e-7;
const SIDES: [&str; 2] = ["near", "far"];
const ACTORS: [&str; 2] = ["courier", "bearer"];
const SLAM: usize = 48;
const PUNCH: usize = 84;
const SWEEP: usize = 139;

fn delta(Point(x,y): Point, Point(a,b): Point) -> Point { Point(x-a, y-b) }
fn length(Point(x,y): Point) -> f64 { x.hypot(y) }
fn dist(a: Point, b: Point) -> f64 { length(delta(a,b)) }
fn cross(Point(x,y): Point, Point(a,b): Point) -> f64 { x*b-y*a }
fn angle(a: Point, b: Point) -> f64 { cross(a,b).atan2(a.0*b.0+a.1*b.1).to_degrees() }

#[derive(Clone, Copy, Debug)]
struct Bounds { left: f64, top: f64, right: f64, bottom: f64 }

impl Bounds {
    fn empty() -> Self {
        Self {left:f64::INFINITY, top:f64::INFINITY, right:f64::NEG_INFINITY, bottom:f64::NEG_INFINITY}
    }
    fn include(&mut self, Point(x,y): Point, pad: f64) {
        self.left = self.left.min(x-pad);
        self.top = self.top.min(y-pad);
        self.right = self.right.max(x+pad);
        self.bottom = self.bottom.max(y+pad);
    }
    fn merge(&mut self, other: Self) {
        self.include(Point(other.left, other.top), 0.);
        self.include(Point(other.right, other.bottom), 0.);
    }
    fn margin(self) -> f64 { self.left.min(self.top).min(1920.-self.right).min(1080.-self.bottom) }
}

struct Paint { points: Vec<Point>, pad: f64 }

impl Paint {
    fn bounds(&self) -> Bounds {
        let mut bb = Bounds::empty();
        for &p in &self.points { bb.include(p,self.pad); }
        bb
    }
    fn separation(&self, other: &Self) -> f64 {
        // Project the control hulls onto screen axes and every potential hull
        // edge normal. A positive projected gap certifies true paint clearance,
        // even for a diagonal hammer whose screen-aligned box is very wide.
        let project = |axis: Point| {
            let span = |shape: &Self| {
                shape.points.iter().map(|p| p.0*axis.0+p.1*axis.1).fold(
                    (f64::INFINITY,f64::NEG_INFINITY), |(lo,hi),p| (lo.min(p),hi.max(p)))
            };
            let (a,b) = span(self);
            let (c,d) = span(other);
            (c-b).max(a-d)-self.pad-other.pad
        };
        let mut best = project(Point(1.,0.)).max(project(Point(0.,1.)));
        // Most painted pieces are already far apart on the screen axes.
        if best > 26. { return best; }
        for pts in [&self.points,&other.points] {
            for (i,&a) in pts.iter().enumerate() {
                for &b in &pts[i+1..] {
                    let d = delta(b,a);
                    let norm = length(d);
                    if norm > EPS { best = best.max(project(Point(-d.1/norm,d.0/norm))); }
                }
            }
        }
        best
    }
}

fn paint(graph: &Graph, time: f64, node: &SampledNode) -> Paint {
    let shape = graph.sample_shape(node.node.id(), time).unwrap().unwrap();
    let pad = shape.stroke().map_or(0., |s| s.width*SCALE/2.);
    let mut points = Vec::new();
    let mut add = |p| points.push(node.world_transform.map_point(p));
    match shape.geometry() {
        Geometry::Rect { origin: Point(x,y), size: Point(w,h) } |
        Geometry::Ellipse { origin: Point(x,y), size: Point(w,h) } => {
            for p in [Point(*x,*y), Point(x+w,*y), Point(*x,y+h), Point(x+w,y+h)] { add(p); }
        }
        Geometry::Line { from, to } => { add(*from); add(*to); }
        Geometry::Path { commands } => for &command in commands {
            // Every Bezier segment stays inside the padded control hull.
            match command {
                PathCommand::MoveTo {to} | PathCommand::LineTo {to} => add(to),
                PathCommand::QuadTo {control,to} => { add(control); add(to); }
                PathCommand::CubicTo {control1,control2,to} => { add(control1); add(control2); add(to); }
                PathCommand::Close {} => (),
            }
        },
        Geometry::Text {..} => panic!("unexpected actor text"),
    }
    Paint {points,pad}
}

type Lookup<'a> = HashMap<&'a str, &'a SampledNode<'a>>;

fn origin(nodes: &Lookup, actor: &str, part: &str) -> Point {
    nodes[format!("{actor}--{part}").as_str()].world_transform.map_point(Point(0.,0.))
}

struct Plant { id: String, a: f64, b: f64, point: Point }

impl Plant {
    fn parse(line: &str) -> Self {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [actor, side, label, a, b, x, y] = fields[..] else { panic!("invalid plant row"); };
        Self {id: format!("{actor}--{side}_{label}"), a: a.parse().unwrap(), b: b.parse().unwrap(),
              point: Point(x.parse().unwrap(), y.parse().unwrap())}
    }
}

#[derive(Default)]
struct Stats {
    drift: f64, contact_samples: usize, grips: [f64;2], wrists: [f64;2], ankle: f64,
    axes: [f64;2], link: f64, run_flight_ticks: usize, step: f64,
}

impl Stats {
    fn limbs(&mut self, graph: &Graph, nodes: &Lookup, time: f64, f: f64) {
        for (actor_index, actor) in ACTORS.into_iter().enumerate() {
            let sign = if actor_index == 0 { 1. } else { -1. };
            for (i, side) in SIDES.into_iter().enumerate() {
                let at = |part| origin(nodes, actor, &format!("{side}_{part}"));
                for leg in [false,true] {
                    let id = format!("{actor}--{side}_{}", if leg { "leg" } else { "arm" });
                    let node = nodes[id.as_str()];
                    let ik = graph.sample_arm(&id, time).unwrap().unwrap();
                    assert_eq!(node.node.max_stretch(), None);
                    assert_eq!(node.node.parent_space_target(), leg);
                    let limits = if leg { [25.,178.] } else { [30.,175.] };
                    assert_eq!(node.node.joint_limits(), Some(limits));
                    let map = |[x,y]: [f64;2]| node.world_transform.map_point(Point(x-ik.target[0],y-ik.target[1]));
                    let [root, hinge, end] = [ik.joints.shoulder,ik.joints.elbow,ik.joints.wrist].map(map);
                    let (upper,lower) = (delta(hinge,root),delta(end,hinge));
                    assert!(ik.is_reachable(), "{id} f{f}: clamped by {}px", dist(end,map(ik.target)));
                    let interior = 180.-angle(upper,lower).abs();
                    assert!((limits[0]-EPS..=limits[1]+EPS).contains(&interior), "{id} f{f}: bend {interior}");
                    assert!(cross(delta(end,root),upper)*sign*if leg { -1. } else { 1. } > EPS,
                            "{id} f{f}: wrong bend branch");
                    for (v, rest) in [upper,lower].into_iter().zip(node.node.arm().unwrap().lengths) {
                        let error = (length(v)-rest*SCALE).abs();
                        assert!(error < EPS, "{id} f{f}: stretch {error}");
                        self.link = self.link.max(error);
                    }
                    assert!(dist(end, at(if leg {"boot"} else {"hand"})) < EPS, "{id} f{f}: split socket");
                    if leg {
                        let (heel,toe) = (at("heel"),at("toe"));
                        let sole = delta(toe,heel);
                        let boot = angle(lower,Point(-sign*sole.1,sign*sole.0)).abs();
                        assert!(boot <= 72., "{id} f{f}: ankle angle {boot}");
                        assert!(heel.1.max(toe.1) <= FLOOR+EPS, "{id} f{f}: floor penetration {}", heel.1.max(toe.1)-FLOOR);
                        self.ankle = self.ankle.max(boot);
                    } else {
                        let palm = at(if actor_index == 0 {"knuckles"} else {"palm_grip"});
                        let axis = delta(palm,end);
                        let flex = angle(lower,axis).abs();
                        let max_flex = if actor_index == 0 { 14. } else { 32. };
                        assert!(flex <= max_flex, "{id} f{f}: wrist flexion {flex}");
                        self.wrists[actor_index] = self.wrists[actor_index].max(flex);
                        if actor_index == 1 {
                            let grip = dist(palm, at("hammer_grip"));
                            assert!(grip <= 1., "{id} f{f}: palm detached by {grip}px");
                            self.grips[i] = self.grips[i].max(grip);
                            let shaft = delta(origin(nodes,actor,"far_hammer_grip"),origin(nodes,actor,"near_hammer_grip"));
                            let relative = angle(shaft,axis).abs();
                            assert!((41. ..=116.).contains(&relative), "{id} f{f}: grip axis {relative}");
                            self.axes[0] = if self.axes[0] == 0. {relative} else {self.axes[0].min(relative)};
                            self.axes[1] = self.axes[1].max(relative);
                        }
                    }
                }
            }
        }
        let mut courier_air = f64::INFINITY;
        for side in SIDES {
            let heel = origin(nodes,"courier",&format!("{side}_heel"));
            let toe = origin(nodes,"courier",&format!("{side}_toe"));
            courier_air = courier_air.min(FLOOR-heel.1.max(toe.1));
        }
        if (8. ..28.).contains(&f) && courier_air > 1. { self.run_flight_ticks += 1; }
    }
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let [project, contacts] = args.as_slice() else { panic!("usage: probe PROJECT CONTACTS.tsv"); };
    let graph = Graph::load(Path::new(project)).unwrap();
    assert_eq!((graph.canvas().width,graph.canvas().height,graph.fps(),graph.duration()), (1920,1080,24,8.));
    let plants: Vec<_> = fs::read_to_string(contacts).unwrap().lines().map(Plant::parse).collect();
    let count = FRAMES*SUB;
    let time = |tick| tick as f64/(24*SUB) as f64;
    let sequence: Vec<_> = (0..count).map(|i| graph.sample(time(i)).unwrap()).collect();
    let mut stats = Stats::default();
    let (mut margin, mut ground, mut dodge, mut slam_clear) = (f64::INFINITY,f64::INFINITY,f64::INFINITY,f64::INFINITY);
    let (mut strike_gap, mut pre_slam_gap, mut punch_gap, mut punch_before) = (0.,0.,0.,0.);
    let (mut dodge_balance, mut dodge_drop, mut sweep_overlap, mut recoil) = (0.,0.,0.,0.);
    let (mut slam_pair,mut sweep_pair) = ((0.,"",""),(0.,"",""));
    for (tick, sample) in sequence.iter().enumerate() {
        let f = tick as f64/SUB as f64;
        let nodes: Lookup = sample.iter().map(|n| (n.node.id(),n)).collect();
        stats.limbs(&graph, &nodes, time(tick), f);
        for p in plants.iter().filter(|p| (p.a..=p.b).contains(&f)) {
            let error = dist(nodes[p.id.as_str()].world_transform.map_point(Point(0.,0.)),p.point);
            assert!(error <= 1., "{} f{f}: planted drift {error}px", p.id);
            stats.drift = stats.drift.max(error);
            stats.contact_samples += 1;
        }

        let mut hammer = Bounds::empty();
        let mut courier = Vec::new();
        for n in sample.iter().filter(|n| n.node.shape().is_some()) {
            let id = n.node.id();
            if !id.starts_with("courier--") && !id.starts_with("bearer--") {continue;}
            let shape = paint(&graph,time(tick),n);
            let b = shape.bounds();
            assert!(b.margin() > 12., "{id} f{f}: clipped {b:?}");
            margin = margin.min(b.margin());
            if id.starts_with("courier--") { courier.push((id,shape)); }
            if ["bearer--steel-head", "bearer--ash-haft"].contains(&id) { hammer.merge(b); }
        }
        let g = FLOOR - hammer.bottom;
        assert!(g >= -EPS, "f{f}: hammer penetrates floor by {}px", -g);
        ground = ground.min(g);
        // Test each weapon component against each real padded paint hull.
        if (42. ..=53.).contains(&f) || (135. ..=147.).contains(&f) {
            for id in ["bearer--steel-head", "bearer--ash-haft"] {
                let weapon = paint(&graph,time(tick),nodes[id]);
                for (part,piece) in &courier {
                    let separation = weapon.separation(piece);
                    if f >= 135. && separation < dodge {
                        dodge = separation;
                        sweep_pair = (f,id,part);
                    } else if f < 135. && separation < slam_clear {
                        slam_clear = separation;
                        slam_pair = (f,id,part);
                    }
                }
            }
        }
        if tick == SLAM*SUB { strike_gap = g; }
        if tick == (SLAM-1)*SUB { pre_slam_gap = g; }
        if tick == PUNCH*SUB || tick == (PUNCH-2)*SUB {
            let d = dist(origin(&nodes,"courier","near_knuckles"),origin(&nodes,"bearer","chest-contact"));
            if tick == PUNCH*SUB { punch_gap = d; } else { punch_before = d; }
        }
        if tick == (PUNCH+5)*SUB {
            let prior = sequence[PUNCH*SUB].iter().find(|n| n.node.id()=="bearer--chest-contact").unwrap();
            recoil = origin(&nodes,"bearer","chest-contact").0-prior.world_transform.map_point(Point(0.,0.)).0;
        }
        if tick == SWEEP*SUB {
            let hip = origin(&nodes,"courier","hip");
            let center = nodes["courier--torso"].world_transform.map_point(Point(0.,-76.));
            let midfoot = SIDES.into_iter().map(|s| ["heel","toe"].map(|m| origin(&nodes,"courier",&format!("{s}_{m}")).0)
                .into_iter().sum::<f64>()).sum::<f64>()/4.;
            dodge_balance = (center.0-midfoot).abs();
            dodge_drop = hip.1-sequence[126*SUB].iter().find(|n| n.node.id()=="courier--hip").unwrap()
                .world_transform.map_point(Point(0.,0.)).1;
            let steel = paint(&graph,time(tick),nodes["bearer--steel-head"]).bounds();
            let skull = paint(&graph,time(tick),nodes["courier--head"]).bounds();
            sweep_overlap = steel.right.min(skull.right)-steel.left.max(skull.left);
        }

        if tick > 0 {
            for (a,b) in sample.iter().zip(&sequence[tick-1]).filter(|(n,_)| n.node.id().starts_with("courier--") || n.node.id().starts_with("bearer--")) {
                let jump = [Point(0.,0.),Point(100.,0.),Point(0.,100.)].into_iter().map(|p|
                    dist(a.world_transform.map_point(p),b.world_transform.map_point(p))).fold(0.,f64::max);
                assert!(jump <= 19., "{} f{f}: discontinuity {jump}px/tick", a.node.id());
                stats.step = stats.step.max(jump);
            }
        }
    }

    println!("frames={FRAMES}\nnative_timestamps={count}\nlimb_samples={}\ncontact_samples={}\nclamps=0\nelbow_or_knee_flips=0", count*8, stats.contact_samples);
    println!("max_plant_drift_px={:.6}\nnear_grip_max_px={:.6}\nfar_grip_max_px={:.6}",stats.drift,stats.grips[0],stats.grips[1]);
    println!("max_courier_wrist_deg={:.4}\nmax_bearer_wrist_deg={:.4}\nmax_ankle_deg={:.4}\nshaft_axis_min_deg={:.4}\nshaft_axis_max_deg={:.4}",stats.wrists[0],stats.wrists[1],stats.ankle,stats.axes[0],stats.axes[1]);
    println!("link_error_max_px={:.12}\nmax_actor_step_px_per_tick={:.4}\nmin_canvas_margin_px={margin:.4}\nmin_hammer_floor_gap_px={ground:.6}",stats.link,stats.step);
    println!("slam_frame={SLAM}\nslam_gap_px={strike_gap:.4}\npre_slam_floor_gap_px={pre_slam_gap:.4}\nslam_hull_clearance_px={slam_clear:.4}");
    println!("punch_frame={PUNCH}\npunch_contact_px={punch_gap:.4}\npunch_gap_two_frames_before_px={punch_before:.4}\nbearer_post_punch_recoil_px={recoil:.4}");
    println!("sweep_frame={SWEEP}\nsweep_hull_clearance_px={dodge:.4}\nsweep_skull_x_overlap_px={sweep_overlap:.4}\ndodge_pelvis_drop_px={dodge_drop:.4}\ndodge_torso_to_midfoot_px={dodge_balance:.4}\nrun_flight_ticks={}",stats.run_flight_ticks);
    println!("slam_closest_pair={slam_pair:?}\nsweep_closest_pair={sweep_pair:?}");
    assert!(strike_gap <= 1. && pre_slam_gap > 40. && slam_clear > 8., "slam did not arrive clear at f{SLAM}");
    assert!(punch_gap <= 1. && punch_before > 40. && recoil > 12., "punch/contact/reaction timing");
    assert!(dodge > 8. && sweep_overlap > 25. && dodge_drop > 140. && dodge_balance < 24., "unclear centered dodge");
    assert!((10..=100).contains(&stats.run_flight_ticks), "run needs brief flight, not hovering");
    for (tick, prior) in sequence.iter().enumerate().rev() {
        assert_eq!(graph.sample(time(tick)).unwrap(), *prior, "reverse seek f{}", tick as f64/SUB as f64);
    }
    println!("reverse_seek=exact");
}
