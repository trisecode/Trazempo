//! Offscreen S5 audit: sample the authored cast graphs, not the Python targets.
#![cfg_attr(not(feature = "persistence"), allow(dead_code))]

#[cfg(not(feature = "persistence"))]
fn main() {
    eprintln!("facing_actions requires the persistence feature");
    std::process::exit(2);
}

#[cfg(feature = "persistence")]
mod probe {
    use serde::Deserialize;
    use std::{collections::BTreeMap, env, fs, path::Path};
    use trazempo_pose::{Point, graph::{Direction, Graph, SampledNode}};

    const HZ: f64 = 96.;
    const EPS: f64 = 1e-6; // Floating-point comparison, not the contact budget.
    const PIXEL: f64 = 1.;
    const ACTIONS: [&str; 7] = ["walk", "run", "brake", "squat", "rise", "punch", "recover"];
    const SOLES: [&str; 4] = ["leg.near.heel", "leg.near.toe", "leg.far.heel", "leg.far.toe"];
    const STRIKE: &str = "arm.near.hand";

    #[derive(Deserialize)]
    struct Contact {
        action: String,
        role: String,
        point: [f64; 2],
        start: f64,
        end: f64,
    }

    #[derive(Deserialize)]
    struct Score {
        root: String,
        floor: f64,
        mirror_offset: f64,
        stage: Vec<String>,
        landmarks: BTreeMap<String, String>,
        limbs: BTreeMap<String, String>,
        spans: BTreeMap<String, [f64; 2]>,
        contacts: Vec<Contact>,
        flights: Vec<[f64; 2]>,
    }

    impl Score {
        fn times(&self, duration: f64) -> (Vec<f64>, u32) {
            let ticks = (duration * HZ).round() as u32;
            assert!((f64::from(ticks) / HZ - duration).abs() <= EPS);
            let mut times: Vec<_> = (0..=ticks).map(|i| f64::from(i) / HZ).collect();
            times.push(duration);
            assert_eq!((self.spans.len(), self.limbs.len()), (ACTIONS.len(), 4));
            for action in ACTIONS {
                let [a, b] = self.spans[action];
                assert!(0. <= a && a < b && b <= duration);
                assert!(self.contacts.iter().any(|c| c.action == action && SOLES.contains(&c.role.as_str())));
                times.extend([a, b]);
            }
            for role in SOLES {
                assert!(self.contacts.iter().any(|c| c.role == role));
            }
            let strikes: Vec<_> = self.contacts.iter().filter(|c| c.role == STRIKE).collect();
            assert_eq!(strikes.len(), 1);
            assert_eq!(strikes[0].action, "punch");
            for c in &self.contacts {
                let [a, b] = self.spans[&c.action];
                assert!(a <= c.start && c.start < c.end && c.end <= b);
                assert!(c.role == STRIKE || (SOLES.contains(&c.role.as_str()) && c.point[1] == self.floor));
                times.extend([c.start, c.end]);
            }
            assert!(!self.flights.is_empty());
            for &[a, b] in &self.flights {
                let [start, end] = self.spans["run"];
                assert!(start <= a && a < b && b <= end);
                assert!(!self.contacts.iter().any(|c| c.start < b && c.end > a));
                times.extend([a, (a + b) / 2., b]);
            }
            times.sort_by(f64::total_cmp);
            times.dedup();
            (times, ticks + 1)
        }

        fn mirrored(&self, Point(x, y): Point) -> Point {
            Point(self.mirror_offset - x, y)
        }

        fn world(&self, frame: &[SampledNode<'_>], role: &str) -> Point {
            frame.iter().find(|n| n.node.id() == self.landmarks[role]).unwrap()
                .world_transform.map_point(Point(0., 0.))
        }
    }

    fn delta(Point(x, y): Point, Point(a, b): Point) -> Point {
        Point(x - a, y - b)
    }

    fn gap(a: Point, b: Point) -> f64 {
        let Point(x, y) = delta(a, b);
        x.hypot(y)
    }

    #[derive(Default)]
    struct Worst<'a> {
        px: f64,
        time: f64,
        label: &'a str,
    }

    impl<'a> Worst<'a> {
        fn record(&mut self, px: f64, time: f64, label: &'a str) {
            if px > self.px || self.label.is_empty() {
                *self = Self { px, time, label };
            }
        }
    }

    #[derive(Default)]
    struct Metrics<'a> {
        foot: Worst<'a>,
        wrist: Worst<'a>,
        clamp: Worst<'a>,
        penetration: f64,
        support_gap: f64,
        clamps: usize,
        reversals: usize,
        joint_errors: usize,
        foot_samples: usize,
        wrist_samples: usize,
        air: Option<f64>,
        air_mid: Option<f64>,
    }

    impl<'a> Metrics<'a> {
        fn measure(&mut self, score: &'a Score, graph: &Graph, frame: &[SampledNode<'_>], t: f64, sign: f64) {
            for (role, id) in &score.limbs {
                let ctrl = graph.node(id).unwrap();
                let arm = graph.sample_arm(id, t).unwrap().unwrap();
                if !arm.is_reachable() {
                    self.clamps += 1;
                    let [x, y] = arm.joints.wrist;
                    let [a, b] = arm.target;
                    self.clamp.record(gap(Point(x, y), Point(a, b)), t, role);
                }
                let (root, joint, end, bend) = if role.starts_with("arm.") {
                    ("shoulder", "elbow", "hand", 1.)
                } else {
                    ("root", "knee", "boot", -1.)
                };
                let p = |part| score.world(frame, &format!("{role}.{part}"));
                let (a, b, c) = (p(root), p(joint), p(end));
                let (Point(ux, uy), Point(vx, vy)) = (delta(b, a), delta(c, a));
                let cross = vx * uy - vy * ux;
                self.reversals += usize::from(!(cross * bend * sign > 0.));
                let Point(wx, wy) = delta(c, b);
                let angle = (ux * wy - uy * wx).abs().atan2(-ux * wx - uy * wy).to_degrees();
                let [min, max] = ctrl.joint_limits().unwrap();
                let [upper, lower] = ctrl.arm().unwrap().lengths;
                self.joint_errors += usize::from(!(min - EPS..=max + EPS).contains(&angle)
                    || (gap(a, b) - upper).abs() > EPS || (gap(b, c) - lower).abs() > EPS);
            }
            let clearance = SOLES.iter().map(|role| score.floor - score.world(frame, role).1)
                .fold(f64::INFINITY, f64::min);
            self.penetration = self.penetration.max(-clearance);
            if let Some(&[a, b]) = score.flights.iter().find(|&&[a, b]| a < t && t < b) {
                self.air = Some(self.air.map_or(clearance, |old| old.min(clearance)));
                if t == (a + b) / 2. {
                    self.air_mid = Some(self.air_mid.map_or(clearance, |old| old.min(clearance)));
                }
            } else {
                self.support_gap = self.support_gap.max(clearance);
            }
            for c in score.contacts.iter().filter(|c| c.start <= t && t <= c.end) {
                let [x, y] = c.point;
                let expected = if sign > 0. { Point(x, y) } else { score.mirrored(Point(x, y)) };
                let error = gap(score.world(frame, &c.role), expected);
                if c.role == STRIKE {
                    self.wrist.record(error, t, &c.role);
                    self.wrist_samples += 1;
                } else {
                    self.foot.record(error, t, &c.role);
                    self.foot_samples += 1;
                }
            }
        }

        fn report(&self, score: &Score, graph: &Graph, sign: f64) -> bool {
            let at = |role, t| score.world(&graph.sample(t).unwrap(), role);
            let hip = |t| at("hip", t);
            let travel = |action| {
                let [a, b] = score.spans[action];
                hip(b).0 - hip(a).0
            };
            let [a, b] = score.spans["brake"];
            let lunge = hip((a + b) / 2.).0 - hip(a).0;
            let [a, b] = score.spans["squat"];
            let depth = hip(b).1 - hip(a).1;
            let rise = gap(hip(a), hip(score.spans["rise"][1]));
            let rest = gap(hip(a), hip(score.spans["recover"][1]));
            let hit = score.contacts.iter().find(|c| c.role == STRIKE).unwrap();
            let [a, b] = score.spans["punch"];
            let strike = at(STRIKE, hit.start).0 - at(STRIKE, a + 0.45 * (b - a)).0;
            println!("  travel walk/run {:+.3}/{:+.3} px; brake lunge {lunge:+.3} px, return {:+.3} px; squat {depth:.3} px, rise/rest error {rise:.6}/{rest:.6} px; strike {strike:+.3} px",
                travel("walk"), travel("run"), travel("brake"));
            for (name, max, count) in [("sole", &self.foot, self.foot_samples), ("strike wrist", &self.wrist, self.wrist_samples)] {
                println!("  {name}: {} checks, max {:.6} px ({} at {:.9} s)", count, max.px, max.label, max.time);
            }
            let (air, air_mid) = (self.air.unwrap(), self.air_mid.unwrap());
            println!("  floor penetration/support gap {:.6}/{:.6} px; flight clearance {air:.6} px, midpoint ≥{air_mid:.6} px",
                self.penetration, self.support_gap);
            println!("  clamps/reversals/joint geometry violations: {}/{}/{}", self.clamps, self.reversals, self.joint_errors);
            if self.clamps != 0 {
                println!("  worst clamp {:.6} px ({} at {:.9} s)", self.clamp.px, self.clamp.label, self.clamp.time);
            }
            self.foot_samples > 0 && self.wrist_samples > 0 && self.foot.px <= PIXEL && self.wrist.px <= PIXEL
                && self.penetration <= PIXEL && self.support_gap <= PIXEL && air > 0. && air_mid > 5.
                && self.clamps == 0 && self.reversals == 0 && self.joint_errors == 0
                && travel("walk") * sign > PIXEL && travel("run") * sign > PIXEL
                && lunge * sign > PIXEL && travel("brake").abs() <= PIXEL
                && depth > 20. && rise <= PIXEL && rest <= PIXEL && strike * sign > PIXEL
        }
    }

    fn audit(dir: &Path, body: &str) -> bool {
        let take = dir.join(body);
        let read = |name| fs::read(take.join(name)).unwrap();
        let score: Score = serde_json::from_slice(&read("score.json")).unwrap();
        let right = Graph::parse(&read("right.json")).unwrap();
        let left = Graph::parse(&read("left.json")).unwrap();
        assert!(right.node(&score.root).unwrap().facing().is_none());
        let facing = left.node(&score.root).unwrap().facing().unwrap();
        assert_eq!(facing.initial, Direction::Left);
        assert!(facing.turns.is_empty());
        assert_eq!(left.duration(), right.duration());
        let (times, ticks) = score.times(right.duration());
        let (mut r, mut l) = (Metrics::default(), Metrics::default());
        let (mut mirror, mut stage, mut opacity) = (Worst::default(), Worst::default(), 0_f64);
        let prefix = format!("{}--", score.root);
        assert!(!score.stage.is_empty() && score.stage.iter().all(|id| right.node(id).is_some()));
        for &t in &times {
            let (rf, lf) = (right.sample(t).unwrap(), left.sample(t).unwrap());
            assert_eq!(rf.len(), lf.len());
            for (a, b) in rf.iter().zip(&lf) {
                let id = a.node.id();
                assert_eq!(id, b.node.id());
                opacity = opacity.max((a.world_opacity - b.world_opacity).abs());
                for p in [Point(0., 0.), Point(1., 0.), Point(0., 1.)] {
                    let actual = b.world_transform.map_point(p);
                    if score.stage.binary_search_by(|x| x.as_str().cmp(id)).is_ok() {
                        stage.record(gap(actual, a.world_transform.map_point(p)), t, id);
                    } else {
                        let source = if id == score.root || id.starts_with(&prefix) { p } else {
                            // The two symmetric ground washes translate but do not turn.
                            assert!(matches!(id, "actor-wash-0" | "actor-wash-1"));
                            Point(-p.0, p.1)
                        };
                        mirror.record(gap(actual, score.mirrored(a.world_transform.map_point(source))), t, id);
                    }
                }
            }
            r.measure(&score, &right, &rf, t, 1.);
            l.measure(&score, &left, &lf, t, -1.);
        }
        println!("{body}: {ticks} ticks + {} authored boundary/midpoint times per direction; mirror max {:.9} px ({} at {:.9} s), court max {:.9} px, opacity delta {:.9}",
            times.len() - ticks as usize, mirror.px, mirror.label, mirror.time, stage.px, opacity);
        println!(" right:");
        let pass_right = r.report(&score, &right, 1.);
        println!(" left:");
        let pass_left = l.report(&score, &left, -1.);
        mirror.px <= EPS && stage.px == 0. && opacity == 0. && pass_right && pass_left
    }

    pub fn run() -> bool {
        let args: Vec<_> = env::args_os().skip(1).collect();
        let [path] = args.as_slice() else {
            eprintln!("usage: facing_actions FIXTURE_DIRECTORY");
            return false;
        };
        let mut passed = true;
        for body in ["short", "tall", "broad"] {
            passed &= audit(Path::new(path), body);
        }
        passed
    }
}

#[cfg(feature = "persistence")]
fn main() {
    if !probe::run() {
        std::process::exit(1);
    }
}
