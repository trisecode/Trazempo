"""Headless 8 s cut checks, using the same native tools as the study."""

from contextlib import ExitStack
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Event, Timer
import unittest

from test_duel_study import ROOT, VALIDATOR, VIEWER, checked, dodge_gap


PROBE = r'''
use std::{fs, path::Path};
use trazempo_pose::{Point, graph::{Graph, Geometry, PathCommand}};
fn distance(Point(x,y): Point, Point(u,v): Point) -> f64 { (x-u).hypot(y-v) }
const FX: [&str; 6] = ["hammer-afterimage", "crossing-streak", "hammer-spray", "drifting-salt",
                      "salt-counter-wave", "contact-flash"];

fn check_skids(g: &Graph) {
    let landings = [(7,137,"courier--left_ankle"), (0,27,"courier--right_ankle"),
                    (1,40,"courier--left_ankle"), (2,61,"courier--right_ankle"), (3,74,"courier--left_ankle"),
                    (4,92,"courier--left_ankle"), (5,104,"hammer_bearer--left_ankle"),
                    (6,132,"hammer_bearer--right_ankle"), (8,155,"courier--right_ankle"),
                    (9,158,"hammer_bearer--right_ankle")];
    for (i,f,ankle) in landings {
        let name = format!("boot-skid-{i}");
        for (frame,visible) in [(f-1,false),(f,true),(f+13,true),(f+14,false)] {
            let samples = g.sample(frame as f64/24.).unwrap();
            let get = |id: &str| samples.iter().find(|n| n.node.id()==id).unwrap();
            let skid = get(&name);
            assert_eq!(skid.world_opacity > 1e-7,visible,"{name} opacity f{frame}");
            if frame == f {
                let Point(x,y) = get(ankle).world_transform.map_point(Point(0.,0.));
                let anchor = skid.world_transform.map_point(skid.node.pivot());
                assert!(distance(anchor,Point(x,y+22.)) < 1e-7,"{name} f{f}: {anchor:?} != ({x}, {})",y+22.);
                println!("{name} f{f}: {anchor:?}");
            }
        }
    }
}

fn check_effects(g: &Graph, white: bool) {
    for f in 0..192 {
        let samples = g.sample(f as f64/24.).unwrap();
        let hammer = (26..32).contains(&f)||(137..143).contains(&f);
        let crossing = (25..30).contains(&f)||(137..142).contains(&f);
        let spray = (32..44).contains(&f)||(143..155).contains(&f);
        let expected = [hammer,crossing,spray,true,(94..102).contains(&f),(96..98).contains(&f)];
        for (family,active) in FX.into_iter().zip(expected) {
            let mut matches = samples.iter().filter(|n| n.node.id().starts_with(family)).peekable();
            assert_eq!(matches.peek().is_none(),white,"{family} presence in white={white}");
            assert_eq!(matches.any(|n| n.node.shape().is_some() && n.world_opacity > 1e-7),
                       active && !white,"{family} opacity on f{f}");
        }
        if white { continue; }
        let at = |id: &str,p| samples.iter().find(|n| n.node.id()==id).unwrap().world_transform.map_point(p);
        let close = |fx: &str, target: &str, p| {
            let actual = at(fx,Point(0.,0.));
            let expected = at(target,p);
            assert!(distance(actual,expected)<1e-7,"{fx} detached f{f}: {actual:?} != {expected:?}");
        };
        if hammer { close(&format!("hammer-afterimage-{f}"),"hammer_bearer--hammer",Point(322.,0.)); }
        if crossing { close(&format!("crossing-streak-{f}"),"courier--hip",Point(0.,0.)); }
        if f==32 || f==143 { close(&format!("hammer-spray-{f}"),"hammer_bearer--hammer",Point(386.,-58.)); }
        if (94..=96).contains(&f) { close("salt-counter-wave","courier--right_wrist",Point(0.,0.)); }
        if f==96 || f==97 { close("contact-flash","hammer_bearer--counter_spot",Point(0.,0.)); }
    }
    if !white {
        let dust = |f| g.sample(f).unwrap().into_iter().find(|n| n.node.id()=="drifting-salt-0")
            .unwrap().world_transform.map_point(Point(0.,0.));
        assert!(distance(dust(0.),dust(191./24.))>100.,"static drifting salt");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let g = Graph::load(Path::new(&args[1])).unwrap();
    assert_eq!((g.canvas().width,g.canvas().height,g.fps(),g.duration()), (1920,1080,24,8.));
    match args[2].as_str() {
        "skids" => { check_skids(&g); return; },
        "effects" | "white-effects" => { check_effects(&g,args[2]=="white-effects"); return; },
        _ => {},
    }
    let plants = fs::read_to_string(&args[2]).unwrap();
    let plants: Vec<_> = plants.lines().map(|row| {
        let p: Vec<_> = row.split_whitespace().collect();
        (p[0], p[1].parse::<f64>().unwrap(), p[2].parse::<f64>().unwrap(), p[3].parse::<f64>().unwrap())
    }).collect();
    let (mut slip,mut drift,mut error) = (0_f64,0_f64,0_f64);
    let reflected = g.node("water-mirror").is_some();
    let mut mirror_error = 0_f64;
    for tick in 0..=191*16 {
        let f = tick as f64 / 16.;
        let t = f/24.;
        let s = g.sample(t).unwrap();
        let node = |id: &str| s.iter().find(|n| n.node.id() == id).unwrap();
        let at = |id: &str,p| node(id).world_transform.map_point(p);
        let pos = |id: &str| at(id,Point(0.,0.));
        for actor in ["courier","hammer_bearer"] {
            if reflected {
                for piece in ["left_ankle","right_ankle","left_wrist","right_wrist","head"] {
                    let id = format!("{actor}--{piece}");
                    let Point(x,y) = at(&id,Point(7.,3.));
                    let wet = at(&format!("wet-{id}"),Point(7.,-3.));
                    mirror_error = mirror_error.max(distance(Point(x,1736.-y),wet));
                    assert!(mirror_error < 1e-7,"unsynced reflection {id} f{f}: {mirror_error}");
                }
            }
            for side in ["right","left"] {
                for (limb,end) in [("arm","wrist"),("leg","ankle")] {
                    let id = format!("{actor}--{side}_{limb}");
                    let n = node(&id).node;
                    assert_eq!(n.max_stretch(),None);
                    assert_eq!(n.parent_space_target(),limb=="leg");
                    let ik = g.sample_arm(&id,t).unwrap().unwrap();
                    assert!(ik.is_reachable(), "{id} unreachable at f{f}: {ik:?}");
                    let upper = pos(&format!("{id}_upper"));
                    let lower = pos(&format!("{id}_lower"));
                    let wrist = pos(&format!("{actor}--{side}_{end}"));
                    let [a,b] = n.arm().unwrap().lengths;
                    error = error.max((distance(upper,lower)-a).abs()).max((distance(lower,wrist)-b).abs());
                    assert!(error < 1e-7,"stretch {id} f{f}: {error}");
                }
            }
        }
        for &(id,start,stop,x) in &plants {
            if start <= f && f <= stop {
                drift = drift.max(distance(pos(id),Point(x,846.)));
                assert!(drift <= 1.,"plant drift {id} f{f}: {drift}");
            }
        }
        let h = |id| pos(&format!("hammer_bearer--{id}"));
        let primary = distance(h("right_hand"),h("primary_grip"));
        let support = distance(h("left_hand"),h("support_grip"));
        slip = slip.max(support);
        assert!(primary < 1e-7 && support <= 1.,"grip f{f}: {primary}/{support}");
        let id = "hammer_bearer--hammer_head";
        let shape = g.sample_shape(id,t).unwrap().unwrap();
        let Geometry::Path{commands} = shape.geometry() else { panic!("head path"); };
        let pts: Vec<_> = commands.iter().filter_map(|cmd| match *cmd {
            PathCommand::MoveTo{to}|PathCommand::LineTo{to} => Some(at(id,to)), _ => None,
        }).collect();
        let haft = "hammer_bearer--hammer_haft";
        let shape = g.sample_shape(haft,t).unwrap().unwrap();
        let Geometry::Path{commands} = shape.geometry() else { panic!("haft path"); };
        // The control hull bounds the curved butt of the haft as well.
        let shaft = commands.iter().flat_map(|cmd| match *cmd {
            PathCommand::MoveTo{to}|PathCommand::LineTo{to} => vec![to],
            PathCommand::QuadTo{control,to} => vec![control,to], _ => vec![],
        }).map(|p| at(haft,p).1);
        let floor = 868. - pts.iter().map(|p| p.1).chain(shaft).reduce(f64::max).unwrap();
        let contact = (32. ..=34.).contains(&f)||(143. ..=145.).contains(&f);
        assert!(floor >= -1e-7,"hammer penetrates f{f}: {floor}");
        if contact {
            assert!((868.-pts[2].1).abs() < 1e-7 && (868.-pts[3].1).abs() < 1e-7,"floor edge f{f}: {pts:?}");
        } else { assert!(floor > 1e-7,"unexpected contact f{f}: {floor}"); }
        let counter = distance(pos("courier--right_hand"),h("counter_spot"));
        if f == 96. { assert!(counter <= 1.,"counter misses f{f}: {counter}"); }
        if tick % 16 == 0 { println!("{f:03.0} {primary:.9} {support:.9} {floor:.9} {counter:.9}"); }
    }
    println!("plant drift {drift:.12}; link error {error:.12}; support slip {slip:.12}; reflection error {mirror_error:.12}");
}
'''


def native_probe(scratch, project, plants):
    source, executable = scratch / "duel_probe.rs", scratch / "duel_probe"
    source.write_text(PROBE)
    build = VIEWER / "build"
    rlib = max(build.glob("trazempo-pose/*/out/libtrazempo_pose*.rlib"), key=lambda p: p.stat().st_mtime)
    paths = [arg for out in sorted(build.glob("*/*/out")) for arg in ("-L", f"dependency={out}")]
    checked(["rustc", "--edition=2024", "--extern", f"trazempo_pose={rlib}", *paths, source, "-o", executable])
    return checked([executable, project, plants]).stdout


def raster_rows(project, frames=range(192), *, moving=False):
    """Retain only selected native ink bounds; still consume and count the full cut."""
    stride = 1920*4
    with subprocess.Popen([VIEWER / "graph-frames", project], stdout=subprocess.PIPE) as viewer:
        count, result, previous = 0, {}, b""
        while frame := viewer.stdout.read(stride*1080):
            if len(frame) != stride*1080:
                raise AssertionError(f"partial frame {count}: {len(frame)} bytes")
            if moving:
                if frame == previous:
                    raise AssertionError(f"static exposure {count}")
                previous = frame
            if count in frames:
                rows = {}
                for y in range(1080):
                    red = frame[y*stride:(y+1)*stride:4]
                    if red.strip(b"\xff"):
                        rows[y] = (1920-len(red.lstrip(b"\xff")), len(red.rstrip(b"\xff"))-1)
                result[count] = rows
            count += 1
        if viewer.wait() or count != 192:
            raise AssertionError(f"graph-frames: {viewer.returncode}, {count} frames")
        return result


def changed_pixels(painted, hidden, *, timeout=30):
    """Count actual RGBA pixel differences with a deadline even on a stalled pipe."""
    size = 1920*1080*4
    with ExitStack() as stack:
        renders = [stack.enter_context(subprocess.Popen([VIEWER / "graph-frames", project],
                                                       stdout=subprocess.PIPE)) for project in (painted, hidden)]
        expired = Event()

        def stop():
            for render in renders:
                if render.poll() is None:
                    render.kill()

        def expire():
            expired.set()
            stop()

        deadline = Timer(timeout, expire)
        deadline.start()
        try:
            counts = []
            for f in range(192):
                a, b = (render.stdout.read(size) for render in renders)
                if expired.is_set():
                    raise AssertionError(f"streak raster comparison exceeded {timeout}s at f{f}")
                if len(a) != size or len(b) != size:
                    raise AssertionError(f"partial streak raster f{f}: {len(a)}/{len(b)} bytes")
                counts.append(0 if a == b else sum(x != y for x, y in zip(
                    memoryview(a).cast("I"), memoryview(b).cast("I"))))
            for render in renders:
                extra = render.stdout.read(1)
                code = render.wait()
                if expired.is_set():
                    raise AssertionError(f"streak raster comparison exceeded {timeout}s")
                if extra or code:
                    raise AssertionError(f"graph-frames: exit {code}, extra frames={bool(extra)}")
            return counts
        finally:
            deadline.cancel()
            stop()
            deadline.join()


def without_streaks(scene):
    return [{"id": n["id"], "deltas": {"opacity": [[0, -1, "hold"]]}}
            for n in scene.snapshot()["nodes"] if n["id"].startswith("crossing-streak-")]


class FullDuelTest(unittest.TestCase):
    def test_cli_native_contacts_and_file_budget(self):
        with TemporaryDirectory(prefix="duel-v06-") as tmp:
            root = Path(tmp)
            args = [sys.executable, "-B", "examples/duel_v06.py", "--validator", VALIDATOR]
            painted = {"salt-basin", "water-mirror", "courier--head-ink-eye-white",
                       "hammer_bearer--head-ink-swept-crest", "hammer-brine-32", "hammer-brine-143",
                       "salt-counter-burst"}
            for name, opts in (("color", []), ("white", ["--silhouette"])):
                created = checked([*args, root/name, *opts])
                self.assertEqual((created.stdout, created.stderr), ("Saved graph.json.\n", ""))
                graph = root/name/"graph.json"
                self.assertLess(graph.stat().st_size, 1024**2)
                ids = {n["id"] for n in json.loads(graph.read_text())["nodes"]}
                self.assertEqual(ids & painted, set() if opts else painted)
            from duel_action import plant_windows
            plants = root / "plants.txt"
            plants.write_text("".join(f"{node} {a} {b} {x}\n" for node, a, b, x in plant_windows()))
            report = native_probe(root, root/"color", plants).splitlines()
            self.assertEqual(len(report), 193)
            white_report = checked([root/"duel_probe", root/"white", plants]).stdout.splitlines()
            self.assertEqual(report[:-1], white_report[:-1])
            for name in ("white", "color"):
                raster_rows(root/name, (), moving=True)

    def test_skid_centers_match_every_landing_including_f137(self):
        from duel_v06 import build
        with TemporaryDirectory(prefix="duel-v06-skids-") as tmp:
            root = Path(tmp)
            project = root / "color"
            build().save(project, validator=VALIDATOR)
            report = native_probe(root, project, "skids")
            self.assertEqual(len(report.splitlines()), 10)
            self.assertIn("boot-skid-7 f137: Point(782.0, 868.0)", report)

    def test_original_effect_families_follow_new_action_only_in_color(self):
        from duel_v06 import build
        with TemporaryDirectory(prefix="duel-v06-effects-") as tmp:
            root = Path(tmp)
            build().save(root/"color", validator=VALIDATOR)
            self.assertEqual(native_probe(root, root/"color", "effects"), "")
            build(silhouette=True).save(root/"white", validator=VALIDATOR)
            self.assertEqual(checked([root/"duel_probe", root/"white", "white-effects"]).stdout, "")

    def test_crossing_streaks_paint_both_dodges(self):
        from duel_v06 import build
        with TemporaryDirectory(prefix="duel-v06-streaks-") as tmp:
            root = Path(tmp)
            color = build()
            color.save(root/"painted", validator=VALIDATOR)
            edits = without_streaks(color)
            self.assertEqual(len(edits), 10)
            color.save(root/"hidden", validator=VALIDATOR, edits=edits)
            counts = changed_pixels(root/"painted", root/"hidden")
            windows = (range(25,30), range(137,142))
            for window in windows:
                with self.subTest(frames=window):
                    observed = [counts[f] for f in window]
                    self.assertGreaterEqual(min(observed), 300, f"painted pixels per frame: {observed}")
            active = set().union(*windows)
            self.assertTrue(all(counts[f] == 0 for f in range(192) if f not in active))

    def test_white_dodges_clear_the_hammer(self):
        self.assertTrue((ROOT/"examples/duel_v06.py").is_file(), "missing full-cut build API")
        from duel_v06 import build
        with TemporaryDirectory(prefix="duel-v06-masks-") as tmp:
            root = Path(tmp)
            scene = build(silhouette=True)
            attacks = (*range(25, 35), *range(49, 66), *range(137, 152))
            masks = []
            for actor in ("courier", "hammer_bearer"):
                scene.save(root/actor, validator=VALIDATOR, edits=[{
                    "id": actor, "deltas": {"opacity": [[0, -1, "hold"]]},
                }])
                masks.append(raster_rows(root/actor, attacks))
            bearer, courier = masks
            for f in attacks:
                self.assertGreaterEqual(dodge_gap(courier[f], bearer[f]), 24, f"dodge at f{f}")


if __name__ == "__main__":
    unittest.main()
