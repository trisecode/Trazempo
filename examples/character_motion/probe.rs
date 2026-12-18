//! Check the public native sample, not the Python bake or unsolved targets.
use std::{collections::BTreeMap, env, fs, path::Path};
use trazempo_pose::{Point, graph::{Graph, SampledNode}};

const EPS: f64 = 1e-6;
const PIXEL: f64 = 1.0;
const FPS: f64 = 24.0;

struct Contact<'a> {
    action: &'a str,
    role: &'a str,
    id: &'a str,
    point: Point,
    start: f64,
    end: f64,
}

fn gap(a: Point, b: Point) -> f64 {
    (a.0-b.0).hypot(a.1-b.1)
}

fn origin(nodes: &[SampledNode<'_>], id: &str) -> Point {
    nodes.iter().find(|n| n.node.id() == id).unwrap().world_transform.map_point(Point(0., 0.))
}

fn read_num(value: &str) -> f64 {
    let value = value.parse::<f64>().unwrap();
    assert!(value.is_finite());
    value
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let [project, manifest, reference] = args.as_slice() else {
        panic!("usage: probe PROJECT MANIFEST DEFAULT_PROJECT");
    };
    let graph = Graph::load(Path::new(project)).unwrap();
    let reference = Graph::load(Path::new(reference)).unwrap();
    let manifest = fs::read_to_string(manifest).unwrap();
    let (mut contacts, mut flights, mut joins, mut panels) = (vec![], vec![], vec![], vec![]);
    let mut comparisons = vec![];
    let (mut spans, mut limbs, mut nodes) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let (mut duration, mut floor) = (0., 0.);
    for row in manifest.lines() {
        let cols: Vec<_> = row.split('\t').collect();
        match cols.as_slice() {
            ["scene", end, y] => (duration, floor) = (read_num(end), read_num(y)),
            ["span", action, a, b] => { assert!(spans.insert(*action, (read_num(a), read_num(b))).is_none()); }
            ["join", name, time] => joins.push((*name, read_num(time))),
            ["compare", name, a, b, base_a, base_b] => comparisons.push((
                *name, read_num(a), read_num(b), read_num(base_a), read_num(base_b),
            )),
            ["flight", a, b] => flights.push((read_num(a), read_num(b))),
            ["limb", role, id] => { assert!(limbs.insert(*role, *id).is_none()); }
            ["node", role, id] => { assert!(nodes.insert(*role, *id).is_none()); }
            ["panel", name, frame] => panels.push((*name, frame.parse::<u32>().unwrap())),
            ["contact", action, role, id, x, y, start, end] => contacts.push(Contact {
                action, role, id, point: Point(read_num(x), read_num(y)),
                start: read_num(start), end: read_num(end),
            }),
            _ => panic!("unknown manifest row: {row}"),
        }
    }
    assert!(duration > 0. && floor > 0.);
    assert_eq!(limbs.len(), 4);
    assert_eq!(spans.len(), 7);
    let soles: Vec<_> = nodes.iter().filter(|(r, _)| r.ends_with(".heel") || r.ends_with(".toe"))
        .map(|(_, id)| *id).collect();
    assert_eq!(soles.len(), 4);
    assert_eq!(contacts.iter().filter(|c| c.role == "arm.near.hand").count(), 1);
    for action in spans.keys() {
        assert!(contacts.iter().any(|c| c.action == *action), "no contacts for {action}");
    }

    let mut times: Vec<_> = (0..=(duration*FPS*4.).floor() as u32)
        .map(|i| f64::from(i)/(FPS*4.)).chain([duration]).collect();
    for c in &contacts {
        let (a, b) = spans[c.action];
        assert!(a <= c.start && c.start < c.end && c.end <= b && c.id == nodes[c.role]);
        times.extend([c.start, c.end]);
        times.extend((1..64).map(|i| c.start+(c.end-c.start)*f64::from(i)/64.));
    }
    assert!(!flights.is_empty());
    let (run_a, run_b) = spans["run"];
    for &(a,b) in &flights {
        assert!(run_a <= a && a < b && b <= run_b);
        assert!(!contacts.iter().any(|c| c.start < b && c.end > a));
        times.extend([a, b, (a+b)/2.]);
        times.extend((1..64).map(|i| a+(b-a)*f64::from(i)/64.));
    }
    for &(_, t) in &joins { times.extend([t-EPS, t, t+EPS]); }
    times.sort_by(f64::total_cmp);
    times.dedup();

    let mut frames = Vec::with_capacity(times.len());
    let (mut clamp_count, mut clamp_error) = ([0; 4], [0_f64; 4]);
    let (mut clamp_time, mut floor_penetration) = ([0_f64; 4], (0_f64, 0_f64));
    let mut min_air = f64::INFINITY;
    let mut min_air_mid = f64::INFINITY;
    let mut support_loss = (0_f64, 0_f64);
    let (mut foot_error, mut hand_error) = ((0_f64, 0, 0_f64), (0_f64, 0, 0_f64));
    let (mut compared, mut air_samples) = (0, 0);
    for &t in &times {
        let frame = graph.sample(t).unwrap();
        for (i, id) in limbs.values().enumerate() {
            let arm = graph.sample_arm(id, t).unwrap().unwrap();
            if !arm.is_reachable() {
                clamp_count[i] += 1;
                let [x,y] = arm.joints.wrist;
                let error = gap(Point(x,y), Point(arm.target[0],arm.target[1]));
                if error > clamp_error[i] { (clamp_error[i], clamp_time[i]) = (error, t); }
            }
        }
        let clearance = soles.iter().map(|id| floor-origin(&frame, id).1).fold(f64::INFINITY, f64::min);
        if -clearance > floor_penetration.0 { floor_penetration = (-clearance, t); }
        if flights.iter().any(|&(a,b)| a < t && t < b) {
            min_air = min_air.min(clearance);
            air_samples += 1;
            if flights.iter().any(|&(a,b)| t == (a+b)/2.) { min_air_mid = min_air_mid.min(clearance); }
        } else if clearance > support_loss.0 { support_loss = (clearance, t); }
        for (i, c) in contacts.iter().enumerate().filter(|(_, c)| c.start <= t && t <= c.end) {
            let error = gap(origin(&frame, c.id), c.point);
            let worst = if c.role == "arm.near.hand" { &mut hand_error } else { &mut foot_error };
            if error > worst.0 { *worst = (error, i, t); }
            compared += 1;
        }
        frames.push(frame);
    }

    for (&t, expected) in times.iter().zip(&frames).rev() {
        assert_eq!(&graph.sample(t).unwrap(), expected, "reverse seek at {t}");
    }
    assert_eq!(&graph.sample(-1.).unwrap(), frames.first().unwrap());
    assert_eq!(&graph.sample(duration+1.).unwrap(), frames.last().unwrap());
    println!("native samples: {} forward + {} identical reverse, both endpoint holds", times.len(), times.len());

    let mut max_join = (0_f64, "", "");
    for &(name, t) in &joins {
        let frame = |time| &frames[times.binary_search_by(|x| x.total_cmp(&time)).unwrap()];
        for (&role, id) in &nodes {
            for side in [t-EPS, t+EPS] {
                let error = gap(origin(frame(t), id), origin(frame(side), id));
                if error > max_join.0 { max_join = (error, name, role); }
            }
        }
    }
    let mut max_frame = (0_f64, 0_f64, "");
    for i in 1..=(duration*FPS).round() as u32 {
        let a = graph.sample(f64::from(i-1)/FPS).unwrap();
        let t = f64::from(i)/FPS;
        let b = graph.sample(t).unwrap();
        for (&role, id) in &nodes {
            let error = gap(origin(&a, id), origin(&b, id));
            if error > max_frame.0 { max_frame = (error, t, role); }
        }
    }
    for (label, (error, i, t)) in [("sole", foot_error), ("wrist", hand_error)] {
        let c = &contacts[i];
        println!("{label} contact max {error:.6} px at {t:.9} s ({} {})", c.action, c.role);
    }
    println!("{} positive contact intervals, {compared} world landmark comparisons", contacts.len());
    for (i, role) in limbs.keys().enumerate() {
        println!("{role}: {} clamps, max {:.6} px at {:.9} s", clamp_count[i], clamp_error[i], clamp_time[i]);
    }
    println!("{} joins: max {:.6} px over 1 µs ({} {}); 24 Hz max {:.3} px at {:.6} s ({})",
             joins.len(), max_join.0, max_join.1, max_join.2, max_frame.0, max_frame.1, max_frame.2);
    println!("{} flights: {air_samples} interior samples; min clearance {min_air:.6} px; midpoints ≥{min_air_mid:.3} px", flights.len());
    println!("floor penetration {:.6} px at {:.9} s; off-flight support loss {:.6} px at {:.9} s",
             floor_penetration.0, floor_penetration.1, support_loss.0, support_loss.1);
    // Compare like phases even if duration or the number of walk cycles changed.
    // Determine the rigid translation from the two sampled hips, not a stride constant.
    let mut comparison_error = (0_f64, "", "");
    for &(name, a, b, ref_a, ref_b) in &comparisons {
        let current = graph.sample(a).unwrap();
        let base = reference.sample(ref_a).unwrap();
        let dx = origin(&current, nodes["hip"]).0 - origin(&base, nodes["hip"]).0;
        for i in 0..=128 {
            let u = f64::from(i)/128.;
            let current = graph.sample(a+(b-a)*u).unwrap();
            let base = reference.sample(ref_a+(ref_b-ref_a)*u).unwrap();
            for (&role, id) in &nodes {
                let Point(x,y) = origin(&base, id);
                let error = gap(origin(&current, id), Point(x+dx,y));
                if error > comparison_error.0 { comparison_error = (error, name, role); }
            }
        }
    }
    if !comparisons.is_empty() {
        println!("{} phase-matched segments vs default × 129 samples: max {:.6} px after horizontal alignment ({} {})",
                 comparisons.len(), comparison_error.0, comparison_error.1, comparison_error.2);
    }
    let hip_at = |t| origin(&graph.sample(t).unwrap(), nodes["hip"]);
    let squat_start = hip_at(spans["squat"].0);
    let squat_end = hip_at(spans["squat"].1);
    let rise_end = hip_at(spans["rise"].1);
    let recovered = hip_at(spans["recover"].1);
    let depth = squat_end.1 - squat_start.1;
    let rise_error = gap(rise_end, squat_start);
    let rest_error = gap(recovered, squat_start);
    println!("squat depth {depth:.3} px; rise/recovery hip return {rise_error:.6}/{rest_error:.6} px");
    for (name, i) in panels {
        let frame = graph.sample(f64::from(i)/FPS).unwrap();
        println!("panel\t{name}\t{i}\t{:.3}", origin(&frame, nodes["hip"]).0);
    }
    let pass = foot_error.0 <= PIXEL && hand_error.0 <= PIXEL && clamp_count == [0; 4]
        && max_join.0 < 0.01 && max_frame.0 < 100. && min_air > 0. && min_air_mid > 5.
        && floor_penetration.0 <= PIXEL && support_loss.0 <= PIXEL
        && comparison_error.0 <= PIXEL && depth > 20. && rise_error <= PIXEL && rest_error <= PIXEL;
    if !pass { std::process::exit(1); }
}
