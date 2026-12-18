//! Measure native wrist excursion separately on extension and recovery.
use std::{env, fs, path::Path};
use trazempo_pose::{Point, graph::Graph};

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let [project, manifest] = args.as_slice() else {
        panic!("usage: punch PROJECT MANIFEST");
    };
    let graph = Graph::load(Path::new(project)).unwrap();
    let manifest = fs::read_to_string(manifest).unwrap();
    let (mut punch, mut recover, mut contact) = (None, None, None);
    for line in manifest.lines() {
        let cols: Vec<_> = line.split('\t').collect();
        let n = |i: usize| cols[i].parse::<f64>().unwrap();
        match cols.as_slice() {
            ["span", "punch", ..] => punch = Some((n(2), n(3))),
            ["span", "recover", ..] => recover = Some((n(2), n(3))),
            ["contact", "punch", "arm.near.hand", id, ..] => contact = Some((*id, n(6), n(7))),
            _ => (),
        }
    }
    let (a, b) = punch.unwrap();
    let (r, s) = recover.unwrap();
    let (wrist, hit, release) = contact.unwrap();
    // T5 turns from load to extension at .45 and reaches guard at .42 of recovery.
    let load = a + 0.45 * (b-a);
    let guard = r + 0.42 * (s-r);
    assert!(a < load && load < hit && hit < release && release == b && b == r && r < guard && guard < s);
    let at = |t| {
        let frame = graph.sample(t).unwrap();
        frame.iter().find(|n| n.node.id() == wrist).unwrap()
            .world_transform.map_point(Point(0., 0.))
    };
    for (label, start, end, direction) in [
        ("out", load, hit, 1.), ("back", release, guard, -1.),
    ] {
        let (Point(x, y), Point(xx, yy)) = (at(start), at(end));
        let (dx, dy) = (xx-x, yy-y);
        println!("punch {label}: {start:.6}→{end:.6} s; ({x:.3}, {y:.3})→({xx:.3}, {yy:.3}); Δx {dx:+.3} px, distance {:.3} px",
                 dx.hypot(dy));
        assert!(direction*dx > 1., "no native wrist travel {label}");
    }
}
