"""Headless 8 s cut checks, using the same native tools as the study."""

import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from test_duel_study import ROOT, VALIDATOR, VIEWER, checked, dodge_gap


PROBE = r'''
use std::{fs, path::Path};
use trazempo_pose::{Point, graph::{Graph, Geometry, PathCommand}};
fn distance(Point(x,y): Point, Point(u,v): Point) -> f64 { (x-u).hypot(y-v) }
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let g = Graph::load(Path::new(&args[1])).unwrap();
    assert_eq!((g.canvas().width,g.canvas().height,g.fps(),g.duration()), (1920,1080,24,8.));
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
