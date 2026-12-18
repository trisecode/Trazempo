//! Dense, headless proof with the native graph runtime, including socket artwork.
use std::{collections::HashMap, env, io::{self, Write}};
use trazempo_pose::{Point, graph::{Graph, SampledNode}};

const FPS: usize = 24;
const FRAMES: usize = 200;
const SUB: usize = 16;
const FLOOR: f64 = 620.;
const N: usize = FRAMES * SUB;
const EPS: f64 = 1e-7;
const LIMBS: [&str; 4] = ["near_arm", "far_arm", "near_leg", "far_leg"];

fn sub(Point(x, y): Point, Point(a, b): Point) -> Point { Point(x - a, y - b) }
fn cross(Point(x, y): Point, Point(a, b): Point) -> f64 { x*b - y*a }
fn length(Point(x, y): Point) -> f64 { x.hypot(y) }
fn gap(a: Point, b: Point) -> f64 { length(sub(a, b)) }
fn angle(a: Point, b: Point) -> f64 { cross(a, b).atan2(a.0*b.0 + a.1*b.1).to_degrees() }
fn frame(tick: usize) -> f64 { tick as f64 / SUB as f64 }

#[derive(Clone, Copy, Debug, PartialEq)]
struct Limb {
    joints: [Point; 3],
    interior: f64,
    link_error: f64,
    socket_error: f64,
    target_error: f64,
    reachable: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Sample {
    limbs: [Limb; 4],
    boots: [[Point; 2]; 2], // near then far, heel then toe
    palm: Point,
    request: Point,
    hip: Point,
    balance: Point,
    torso_pitch: f64,
    shoulder_slide: f64,
}

fn sample(graph: &Graph, tick: usize) -> Sample {
    let time = frame(tick)/FPS as f64;
    let nodes: HashMap<_, SampledNode<'_>> = graph.sample(time).unwrap().into_iter()
        .map(|n| (n.node.id(), n)).collect();
    let origin = |id: &str| nodes[id].world_transform.map_point(Point(0., 0.));
    let actor = |id: &str| origin(&format!("actor--{id}"));
    let torso = nodes["actor--torso"].world_transform;
    let hip = actor("hip");
    let limbs = std::array::from_fn(|i| {
        let name = LIMBS[i];
        let side = if i % 2 == 0 { "near" } else { "far" };
        let leg = i >= 2;
        let art = if leg { "boot" } else { "hand" };
        let id = format!("actor--{name}");
        let controller = &nodes[id.as_str()];
        let ik = graph.sample_arm(&id, time).unwrap().unwrap();
        let map = |[x, y]: [f64; 2]| controller.world_transform.map_point(Point(x-ik.target[0], y-ik.target[1]));
        let joints = [ik.joints.shoulder, ik.joints.elbow, ik.joints.wrist].map(map);
        let [root, hinge, distal] = joints;
        let (u, v) = (sub(hinge, root), sub(distal, hinge));
        let limits = if leg { [25., 178.] } else { [30., 175.] };
        let lengths = if leg { [139., 132.] } else { [104., 96.] };
        assert_eq!(controller.node.joint_limits(), Some(limits));
        assert_eq!(controller.node.arm().unwrap().lengths, lengths);
        let interior = 180. - angle(u, v).abs();
        assert!((limits[0]-EPS..=limits[1]+EPS).contains(&interior), "{name} f{}: interior {interior}", frame(tick));
        assert!(cross(sub(distal, root), u) * if leg { -1. } else { 1. } > 0., "{name} lost bend");
        let link_error = (length(u)-lengths[0]).abs().max((length(v)-lengths[1]).abs());
        let socket_error = joints.into_iter().zip([format!("{name}-upper"), format!("{name}-lower"), format!("{side}_{art}")])
            .map(|(joint, socket)| gap(joint, actor(&socket))).fold(0., f64::max);
        assert!(link_error < EPS && socket_error < EPS, "{name} f{}: link/socket {link_error}/{socket_error}", frame(tick));
        Limb { joints, interior, link_error, socket_error, target_error: gap(distal, map(ik.target)), reachable: ik.is_reachable() }
    });
    Sample {
        limbs,
        boots: [[actor("near_heel"), actor("near_toe")], [actor("far_heel"), actor("far_toe")]],
        palm: actor("palm_pad"), request: origin("request"), hip,
        balance: torso.map_point(Point(0., -75.)),
        torso_pitch: angle(Point(0., -1.), sub(torso.map_point(Point(0., -100.)), hip)),
        shoulder_slide: gap(actor("shoulder"), actor("torso")),
    }
}

fn load_samples(path: &std::ffi::OsStr) -> Vec<Sample> {
    let graph = Graph::load(path.as_ref()).unwrap();
    assert_eq!((graph.canvas().width, graph.canvas().height, graph.fps(), graph.duration()),
               (900, 680, FPS as u32, FRAMES as f64/FPS as f64));
    let poses: Vec<_> = (0..N).map(|tick| sample(&graph, tick)).collect();
    for tick in (0..N).rev() {
        assert_eq!(sample(&graph, tick), poses[tick], "seek mismatch f{}", frame(tick));
    }
    poses
}

fn inspect(samples: &[Sample], compensated: bool, mut out: impl Write) -> io::Result<()> {
    let mode = if compensated { "compensated" } else { "neutral-only" };
    let (mut marker, mut drift, mut clearance, mut peak, mut ankle, mut wrist): (f64, f64, f64, f64, f64, f64) = (0., 0., 0., 0., 0., 0.);
    let (mut load_margin, mut max_link, mut max_socket) = (f64::INFINITY, 0_f64, 0_f64);
    let mut interior = [(180_f64, 0_f64); 4];
    let mut clamps = 0;
    let mut hold_max = [0_f64; 3];
    for (tick, s) in samples.iter().enumerate() {
        let f = frame(tick);
        let error = gap(s.palm, s.request);
        marker = marker.max(error);
        let arm = s.limbs[0];
        let wrist_pitch = angle(sub(arm.joints[2], arm.joints[1]), sub(s.palm, arm.joints[2]));
        wrist = wrist.max(wrist_pitch.abs());
        for (i, limb) in s.limbs.iter().enumerate() {
            let [root, hinge, distal] = limb.joints;
            assert!((!compensated && i == 0) || (limb.reachable && limb.target_error < EPS),
                    "{mode} {} f{f}: native clamp {}px", LIMBS[i], limb.target_error);
            clamps += usize::from(!limb.reachable);
            max_link = max_link.max(limb.link_error);
            max_socket = max_socket.max(limb.socket_error);
            interior[i].0 = interior[i].0.min(limb.interior);
            interior[i].1 = interior[i].1.max(limb.interior);
            if tick != 0 {
                let previous = samples[tick - 1].limbs[i].joints;
                for j in 0..3 { peak = peak.max(gap(previous[j], limb.joints[j])); }
            }
            writeln!(out, "{mode},{f},{},{},{},{},{},{},{},{},{:.9},{:.9},{:.9}",
                     LIMBS[i], root.0, root.1, hinge.0, hinge.1, distal.0, distal.1,
                     limb.interior, limb.target_error, limb.link_error, limb.socket_error)?;
        }
        for (i, (start, end, x)) in [(19., 29., 514.), (62., 72., 607.), (165., 181., 708.)].into_iter().enumerate() {
            if (start..=end).contains(&f) {
                assert!(gap(s.request, Point(x, 251.)) < EPS);
                hold_max[i] = hold_max[i].max(error);
                if compensated || i == 0 { assert!(error < EPS && arm.reachable, "{mode} f{f}: hold misses"); }
                else { assert!(!arm.reachable && error > 15., "{mode} f{f}: expected clamp and marker miss, got {error}"); }
            }
        }
        for (i, [heel, toe]) in s.boots.into_iter().enumerate() {
            let sole = sub(toe, heel);
            let pitch = angle(Point(1., 0.), sole);
            let shin = sub(s.limbs[i+2].joints[2], s.limbs[i+2].joints[1]);
            let ankle_angle = angle(shin, Point(-sole.1, sole.0));
            let air = FLOOR - heel.1.max(toe.1);
            assert!(air >= -EPS && ankle_angle.abs() < 60., "{mode} boot {i} f{f}: clearance={air}, ankle={ankle_angle}");
            ankle = ankle.max(ankle_angle.abs());
            if i == 0 { clearance = clearance.max(air); }
            let flat = |heel_x| {
                assert!(pitch.abs() < EPS, "boot {i} must be flat f{f}");
                gap(heel, Point(heel_x, FLOOR)).max(gap(toe, Point(heel_x+69., FLOOR)))
            };
            let d = if i == 1 { flat(248.) }
                else if !compensated || f <= 107. { flat(333.) }
                else if f <= 118. {
                    assert!(pitch > 0. && heel.1 < toe.1);
                    gap(toe, Point(402., FLOOR))
                } else if f < 138. {
                    assert!(air > 0., "near sole did not release f{f}");
                    0.
                } else if f < 146. {
                    assert!(pitch < 0. && heel.1 > toe.1);
                    gap(heel, Point(455., FLOOR))
                } else { flat(455.) };
            assert!(d <= 1., "{mode} boot {i} f{f}: planted drift {d}px");
            drift = drift.max(d);
        }
        if compensated && (102. ..=118.).contains(&f) {
            let margin = (s.balance.0 - 248.).min(317. - s.balance.0);
            assert!(margin > 8., "balance has not moved over far sole f{f}");
            load_margin = load_margin.min(margin);
        }
    }
    if compensated {
        assert_eq!(clamps, 0);
        assert!(marker <= 1. && clearance >= 35. && peak < 2. && wrist < 40.,
                "compensated: marker={marker}, clearance={clearance}, peak per subframe={peak}, wrist={wrist}");
        assert!(gap(samples[24*SUB].hip, samples[0].hip) < EPS);
        let lean = &samples[67*SUB];
        assert!(gap(lean.hip, samples[0].hip) < EPS && lean.torso_pitch > 15. && lean.shoulder_slide > 15.);
        assert!(samples[170*SUB].hip.0-samples[0].hip.0 > 100.);
        eprintln!("{mode}: horizontal balance proxy clears support edges by ≥{load_margin:.6}px f102–118, toe roll starts after f107, toe-off f118, heel strike f138, flat f146");
    } else {
        assert!(clamps > 0 && clearance < EPS && samples.iter().all(|s| s.hip == samples[0].hip));
    }
    eprintln!("{mode}: {N} timestamps, {} limb rows, exact reverse seek, clamps={clamps}", N*4);
    eprintln!("{mode}: max palm marker error={marker:.6}px, holds={hold_max:.6?}px, planted drift={drift:.6}px, clearance={clearance:.6}px");
    eprintln!("{mode}: max link/socket error={max_link:.3e}/{max_socket:.3e}px, max joint step={peak:.6}px per 1/{SUB} frame, wrist/ankle angle (abs)={wrist:.3}/{ankle:.3}deg");
    eprintln!("{mode}: interior ranges (near arm, far arm, near leg, far leg)={interior:.3?}deg");
    Ok(())
}

fn main() -> io::Result<()> {
    let paths: Vec<_> = env::args_os().skip(1).collect();
    assert_eq!(paths.len(), 2, "usage: reach-probe COMPENSATED_PROJECT NEUTRAL_PROJECT");
    let reach = load_samples(&paths[0]);
    let control = load_samples(&paths[1]);
    assert!(reach.iter().zip(&control).all(|(a, b)| a.request == b.request));
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out, "mode,frame,limb,root_x,root_y,hinge_x,hinge_y,distal_x,distal_y,interior_deg,target_error_px,link_error_px,socket_error_px")?;
    inspect(&reach, true, &mut out)?;
    inspect(&control, false, &mut out)?;
    out.flush()
}
