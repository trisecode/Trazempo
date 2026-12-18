"""Headless study checks using the prebuilt native viewer and pose library.

PYTHONPATH=sdk/python:examples python3 -B -m unittest discover -s examples -p test_duel_study.py -v
"""

import math
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

import duel_study as study

ROOT = Path(__file__).resolve().parents[1]
VALIDATOR = ROOT / "target/debug/examples/validate_graph"
VIEWER = ROOT / "apps/viewer/target/debug"

# The test goes through Rust's public graph and shape samples, not Python tracks.
PROBE = r'''
use std::path::Path;
use trazempo_pose::{Point, graph::{Graph, Geometry, PathCommand}};

fn distance(Point(x, y): Point, Point(a, b): Point) -> f64 { (x-a).hypot(y-b) }

fn main() {
    let project = std::env::args().nth(1).unwrap();
    let g = Graph::load(Path::new(&project)).unwrap();
    assert_eq!((g.canvas().width, g.canvas().height, g.fps(), g.duration()), (1920,1080,24,2.));
    // Inclusive zero-based support beats, including the near foot's initial toe-off.
    let plants = [("courier", "left", 0, 34), ("courier", "left", 40, 47),
                  ("courier", "right", 0, 18), ("courier", "right", 27, 47),
                  ("hammer_bearer", "right", 0, 0), ("hammer_bearer", "right", 13, 47),
                  ("hammer_bearer", "left", 0, 34), ("hammer_bearer", "left", 40, 47)];
    for (child, parent) in [("hammer", "right_wrist"), ("right_hand", "right_wrist"),
                            ("left_hand", "left_wrist"), ("primary_grip", "hammer"),
                            ("support_grip", "hammer")] {
        assert_eq!(g.node(&format!("hammer_bearer--{child}")).unwrap().parent(),
                   Some(format!("hammer_bearer--{parent}").as_str()));
    }
    let mut anchors = [Point(0., 0.); 8];
    let (mut drift, mut link_error, mut slip) = (0_f64, 0_f64, 0_f64);
    for tick in 0..=47*16 {
        let f = tick as f64 / 16.;
        let time = f / 24.;
        let sample = g.sample(time).unwrap();
        let node = |id: &str| sample.iter().find(|p| p.node.id() == id)
            .unwrap_or_else(|| panic!("missing sampled rig node {id}"));
        let at = |id: &str, p| node(id).world_transform.map_point(p);
        let origin = |id: &str| at(id, Point(0.,0.));
        for actor in ["courier", "hammer_bearer"] {
            for side in ["left", "right"] {
                for limb in ["arm", "leg"] {
                    let id = format!("{actor}--{side}_{limb}");
                    let n = node(&id).node;
                    assert_eq!(n.parent_space_target(), limb == "leg");
                    assert_eq!(n.max_stretch(), None);
                    let limb = g.sample_arm(&id, time).unwrap().unwrap();
                    assert!(limb.is_reachable(), "unreachable {id} at {f}: {limb:?}");
                    // Measure the actual world-space art sockets, not configured lengths alone.
                    let upper = origin(&format!("{id}_upper"));
                    let lower = origin(&format!("{id}_lower"));
                    let end = if n.parent_space_target() { "ankle" } else { "wrist" };
                    let wrist = origin(&format!("{actor}--{side}_{end}"));
                    let [a,b] = n.arm().unwrap().lengths;
                    link_error = link_error.max((distance(upper, lower)-a).abs())
                        .max((distance(lower, wrist)-b).abs());
                    assert!(link_error < 1e-7, "non-rigid link {id} at {f}");
                }
            }
        }
        for (i, (actor, side, start, stop)) in plants.into_iter().enumerate() {
            if f >= start as f64 && f <= stop as f64 {
                let ankle = origin(&format!("{actor}--{side}_ankle"));
                assert!((ankle.1 - 846.).abs() < 1e-7, "unplanted sole {actor}/{side} {f}");
                if f == start as f64 { anchors[i] = ankle; }
                drift = drift.max(distance(anchors[i], ankle));
                assert!(drift <= 1., "plant drift {actor}/{side} {f}: {drift}");
            }
        }
        let primary = distance(origin("hammer_bearer--right_hand"), origin("hammer_bearer--primary_grip"));
        let support = distance(origin("hammer_bearer--left_hand"), origin("hammer_bearer--support_grip"));
        slip = slip.max(support);
        assert!(primary < 1e-7 && support <= 1., "grip slip at {f}: {primary}/{support}");
        let height = |part: &str| {
            let shape = g.sample_shape(part, time).unwrap().unwrap();
            let Geometry::Path { commands } = shape.geometry() else { panic!("expected path") };
            commands.iter().flat_map(|cmd| match *cmd {
                PathCommand::MoveTo { to } | PathCommand::LineTo { to } => vec![to],
                PathCommand::QuadTo { control, to } => vec![control,to],
                PathCommand::CubicTo { control1,control2,to } => vec![control1,control2,to],
                PathCommand::Close {} => vec![],
            }).map(|p| at(part, p)).collect::<Vec<_>>()
        };
        let head = height("hammer_bearer--hammer_head");
        let bottom = head.iter().chain(&height("hammer_bearer--hammer_haft"))
            .map(|p| p.1).reduce(f64::max).unwrap();
        assert!(bottom <= 868. + 1e-7, "hammer through floor at {f}: {bottom}");
        if (32. ..=34.).contains(&f) {
            assert!((head[2].1-868.).abs() < 1e-7 && (head[3].1-868.).abs() < 1e-7,
                "striking face not flat on floor at {f}: {:?}", &head[2..4]);
            assert!(distance(head[2], head[3]) > 32.);
        } else {
            assert!(bottom < 868. - 1e-7, "early or late contact at {f}");
        }
        if tick % 16 == 0 {
            println!("{f:02.0} {primary:.12} {support:.12} {:.9}", 868.-bottom);
        }
    }
    println!("plant drift {drift:.12}; link error {link_error:.12}; subframe support slip {slip:.12}");
}
'''


def checked(args):
    result = subprocess.run(args, cwd=ROOT, capture_output=True, text=True, check=False)
    if result.returncode:
        raise AssertionError(f"{args}: exit {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def compile_probe(scratch):
    source, binary = scratch / "probe.rs", scratch / "probe"
    source.write_text(PROBE)
    build = VIEWER / "build"
    rlib = max(build.glob("trazempo-pose/*/out/libtrazempo_pose*.rlib"), key=lambda p: p.stat().st_mtime)
    paths = [arg for out in sorted(build.glob("*/*/out")) for arg in ("-L", f"dependency={out}")]
    checked(["rustc", "--edition=2024", "--extern", f"trazempo_pose={rlib}", *paths,
             source, "-o", binary])
    return binary


def rendered_rows(project):
    """Per-row non-white pixel extents (inclusive) from all actual 1080p frames."""
    stride = study.WIDTH * 4
    with subprocess.Popen([VIEWER / "graph-frames", project], stdout=subprocess.PIPE) as render:
        result = []
        while frame := render.stdout.read(stride * study.HEIGHT):
            if len(frame) != stride * study.HEIGHT:
                raise AssertionError(f"truncated raster frame: {len(frame)} bytes")
            rows = {}
            for y in range(study.HEIGHT):
                red = frame[y*stride:(y+1)*stride:4]
                if red.strip(b"\xff"):
                    rows[y] = (study.WIDTH-len(red.lstrip(b"\xff")), len(red.rstrip(b"\xff"))-1)
            result.append(rows)
        if render.wait() or len(result) != study.FRAMES:
            raise AssertionError(f"graph-frames: exit {render.returncode}, {len(result)} frames")
    return result


def dodge_gap(courier, bearer):
    # Shared scanlines must be ordered and separated. For different rows, the
    # edge-to-edge distance is a conservative bound even if x ranges overlap.
    gap = min(bearer[y][0] - courier[y][1] for y in courier.keys() & bearer.keys())
    if gap <= 0:
        return gap
    for y, (_, right) in courier.items():
        radius = math.ceil(gap)
        for row in range(y-radius+1, y+radius):
            if row in bearer:
                gap = min(gap, math.hypot(max(0, bearer[row][0]-right), row-y))
    return gap


class DuelStudyTest(unittest.TestCase):
    def test_cli_and_native_rig(self):
        with TemporaryDirectory(prefix="duel-native-") as temp:
            scratch = Path(temp)
            project = scratch / "project"
            runner = checked([sys.executable, "-B", "examples/duel_study.py", project,
                              "--validator", VALIDATOR])
            self.assertEqual((runner.stdout, runner.stderr), ("Saved graph.json.\n", ""))
            self.assertEqual((project / "graph.json").read_text(), study.build().to_json())
            probe = checked([compile_probe(scratch), project])
            self.assertEqual(probe.stderr, "")
            self.assertEqual(len(probe.stdout.splitlines()), 49)

    def test_rendered_dodge_and_ground_contact(self):
        with TemporaryDirectory(prefix="duel-raster-") as temp:
            scratch = Path(temp)
            scene = study.build()
            def isolated(visible, hidden):
                project = scratch / visible
                scene.save(project, validator=VALIDATOR, edits=[
                    {"id": hidden, "deltas": {"opacity": [[0, -1, "hold"]]}},
                ])
                return rendered_rows(project)

            # Separate the silhouettes via real editor adjustments, preserving the white stage.
            scene.save(scratch / "full", validator=VALIDATOR)
            full = rendered_rows(scratch / "full")
            for f, rows in enumerate(full):
                self.assertEqual(max(rows), 867, f"floor at {f}")
            courier = isolated("courier", "hammer_bearer")
            bearer = isolated("bearer", "courier")
            impact = [f for f, rows in enumerate(bearer) if rows[867][0] < 1000]
            self.assertEqual(impact, [32, 33, 34])
            for f in range(25, 35):
                gap = dodge_gap(courier[f], bearer[f])
                self.assertGreaterEqual(gap, 50, f"dodge gap at {f}: {gap:.3f} px")


if __name__ == "__main__":
    unittest.main()
