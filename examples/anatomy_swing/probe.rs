//! Headless native comparison: baked angles/contact vs direct target chords.
use std::{env, io::{self, Write}};
use trazempo_pose::{Point, graph::Graph};

type P = [f64; 2];
type Pose = [P; 3];
const SIDES: [&str; 2] = ["left", "right"];
const FPS: f64 = 24.;
const SUB: usize = 16;
const EPS: f64 = 1e-7;
fn sub(a: P, b: P) -> P { [a[0] - b[0], a[1] - b[1]] }
fn add(a: P, b: P) -> P { [a[0] + b[0], a[1] + b[1]] }
fn length(a: P) -> f64 { a[0].hypot(a[1]) }
fn cross(a: P, b: P) -> f64 { a[0] * b[1] - a[1] * b[0] }
fn unit(deg: f64, size: f64) -> P {
    let (s, c) = deg.to_radians().sin_cos();
    [c * size, s * size]
}
fn expected(side: usize, heading: f64, interior: f64) -> Pose {
    let (root, h, sign) = if side == 0 { ([168., 109.], 180. - heading, -1.) }
                          else { ([232., 109.], heading, 1.) };
    let elbow = add(root, unit(h, 64.));
    [root, elbow, add(elbow, unit(h - sign * (180. - interior), 52.))]
}
fn sample(graph: &Graph, frame: f64) -> [Pose; 2] {
    let t = frame / FPS;
    let nodes = graph.sample(t).unwrap();
    std::array::from_fn(|i| {
        let side = SIDES[i];
        let name = format!("study--{side}_arm");
        let node = nodes.iter().find(|n| n.node.id() == name).unwrap();
        let arm = graph.sample_arm(&name, t).unwrap().unwrap();
        assert_eq!(node.node.joint_limits(), Some([30., 175.]));
        assert!(arm.is_reachable(), "{side} f{frame}: native clamp {arm:?}");
        let pose = [arm.joints.shoulder, arm.joints.elbow, arm.joints.wrist].map(|p| {
            let [x, y] = sub(p, arm.target);
            let Point(x, y) = node.world_transform.map_point(Point(x, y));
            [x, y]
        });
        let [root, elbow, wrist] = pose;
        let u = sub(elbow, root);
        let v = sub(wrist, elbow);
        let interior = 180. - cross(u, v).atan2(u[0] * v[0] + u[1] * v[1]).to_degrees().abs();
        assert!((length(u) - 64.).abs() < EPS && (length(v) - 52.).abs() < EPS);
        assert!((30. ..=175.).contains(&interior));
        assert!(cross(sub(wrist, root), u) * if i == 0 { -1. } else { 1. } > 0.);
        for (p, id) in pose.into_iter().zip([format!("{side}-upper"), format!("{side}-forearm"),
                                             format!("study--{side}_wrist")]) {
            let socket = nodes.iter().find(|n| n.node.id() == id).unwrap();
            let Point(x, y) = socket.world_transform.map_point(Point(0., 0.));
            assert!(length(sub(p, [x, y])) < EPS, "{side} f{frame}: socket gap");
        }
        pose
    })
}
fn pose_gap(a: Pose, b: Pose) -> f64 {
    a.into_iter().zip(b).map(|(p, q)| length(sub(p, q))).fold(0., f64::max)
}
fn switch(graph: &Graph, f: f64, step: f64) -> (f64, f64) {
    let (before, at, after) = (sample(graph, f - step), sample(graph, f), sample(graph, f + step));
    let (mut gap, mut jump): (f64, f64) = (0., 0.);
    for i in 0..2 { for joint in [1, 2] {
        let l = sub(at[i][joint], before[i][joint]);
        let r = sub(after[i][joint], at[i][joint]);
        gap = gap.max(length(l)).max(length(r));
        jump = jump.max(length(sub(l, r)) * FPS / step);
    }}
    (gap, jump)
}
fn main() -> io::Result<()> {
    let paths: Vec<_> = env::args_os().skip(1).collect();
    assert_eq!(paths.len(), 2, "usage: probe BAKED_PROJECT DIRECT_PROJECT");
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out, "mode,frame,side,shoulder_x,shoulder_y,elbow_x,elbow_y,wrist_x,wrist_y")?;
    for (path, mode) in paths.iter().zip(["baked", "direct"]) {
        let graph = Graph::load(path.as_ref()).unwrap();
        assert_eq!((graph.fps(), graph.duration()), (24, 64. / FPS));
        let frame = |t: usize| t as f64 / SUB as f64;
        let rows: Vec<_> = (0..=64 * SUB).map(|t| sample(&graph, frame(t))).collect();
        let n = rows.len();
        for t in (0..n).rev().chain((0..n).map(|i| (i * 257 + 379) % n)) {
            assert_eq!(sample(&graph, frame(t)), rows[t], "{mode} seek f{}", frame(t));
        }
        for f in [16., 24., 40., 47.] {
            let (_, coarse) = switch(&graph, f, 1. / SUB as f64);
            let (gap, fine) = switch(&graph, f, 1. / 512.);
            if mode == "baked" {
                assert!(gap < 0.02 && fine < 0.25 && fine <= coarse * 0.25 + 1e-6, "f{f}: {gap}, {fine}, {coarse}");
            } else if f == 24. || f == 40. {
                assert!(fine > 30., "direct control unexpectedly smooth at f{f}: {fine}");
            }
            eprintln!("{mode} f{f}: step={gap:.6}px velocity mismatch coarse={coarse:.6} fine={fine:.6}px/s");
        }
        for i in 0..2 {
            let (start, contact, end) = (expected(i, 105., 142.), expected(i, 18., 125.), expected(i, 97., 150.));
            let (mut arc_in, mut arc_out, mut peak, mut distance, mut fk_error, mut contact_error) = (0_f64, 0_f64, 0_f64, 0., 0_f64, 0_f64);
            for (tick, &joints) in rows.iter().enumerate() {
                let f = frame(tick);
                let pose = joints[i];
                let [root, elbow, wrist] = pose;
                let (a, b) = if f <= 24. { (start[2], contact[2]) } else { (contact[2], end[2]) };
                let chord = sub(b, a);
                let arc = cross(chord, sub(wrist, a)).abs() / length(chord);
                if f <= 24. { arc_in = arc_in.max(arc); } else { arc_out = arc_out.max(arc); }
                if (24. ..=40.).contains(&f) { contact_error = contact_error.max(pose_gap(pose, contact)); }
                if f == 0. || f >= 63. { assert!(pose_gap(pose, if f == 0. { start } else { end }) < EPS); }
                if tick > 0 {
                    let step = length(sub(wrist, rows[tick - 1][i][2]));
                    distance += step;
                    peak = peak.max(step * FPS * SUB as f64);
                }
                if mode == "baked" && (f <= 16. || (47. ..=63.).contains(&f)) {
                    let u = if f <= 16. { f / 24. } else { (f - 40.) / 23. };
                    let w = u * u * (3. - 2. * u);
                    let (h, a) = if f <= 16. { (105. - 87. * w, 142. - 17. * w) }
                                 else { (18. + 79. * w, 125. + 25. * w) };
                    fk_error = fk_error.max(pose_gap(pose, expected(i, h, a)));
                }
                writeln!(out, "{mode},{f},{},{},{},{},{},{},{}", SIDES[i], root[0], root[1], elbow[0], elbow[1], wrist[0], wrist[1])?;
            }
            assert!(contact_error < EPS);
            if mode == "baked" { assert!(arc_in > 20. && arc_out > 20. && fk_error < 0.25); }
            else { assert!(arc_in < EPS && arc_out < EPS); }
            let approx = if mode == "baked" { format!("{fk_error:.6}px") } else { "n/a".into() };
            eprintln!("{mode} {}: {n} timestamps, arcs={arc_in:.4}/{arc_out:.4}px travel={distance:.4}px peak={peak:.4}px/s FK error={approx} contact error={contact_error:.9}px", SIDES[i]);
        }
    }
    out.flush()
}
