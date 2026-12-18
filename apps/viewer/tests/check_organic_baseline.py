"""Check the six Trazempo v0.5 reference shorts without building or opening a window."""

import argparse
from collections import Counter
from fractions import Fraction
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile


TESTS = Path(__file__).resolve().parent
ROOT = TESTS.parents[2]
RENDERER = ROOT / "apps/viewer/target/debug/graph-frames"
FIXTURE = TESTS / "fixtures/organic-v05/baseline.json"
TAKES = ("v042", "retakes")
SCENES = ("duel", "rain", "swing")
CHUNK = 1024 * 1024


class Mismatch(Exception):
    pass


def expect(label, metric, expected, actual):
    if actual != expected:
        raise Mismatch(f"{label}: {metric}: expected {expected}, got {actual}")


def file_sha256(path):
    digest = sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(CHUNK), b""):
            digest.update(chunk)
    return digest.hexdigest()


def graph_metrics(nodes):
    # Use only the geometry payload: style, transforms, and tracks aren't geometry.
    geometry = Counter(
        json.dumps(node["shape"]["geometry"], sort_keys=True, separators=(",", ":"),
                   ensure_ascii=False).encode("utf-8")
        for node in nodes if "shape" in node
    )
    return {
        "nodes": len(nodes),
        "shapes": sum(geometry.values()),
        "unique_geometries": len(geometry),
        "repeated_geometry_groups": sum(count > 1 for count in geometry.values()),
        "geometry_payload_bytes_est": sum(len(key) * count for key, count in geometry.items()),
        "duplicate_geometry_bytes_est": sum(len(key) * (count - 1) for key, count in geometry.items()),
    }


def check_movie(label, movie, video, count):
    result = subprocess.run(
        ["ffprobe", "-v", "error", "-protocol_whitelist", "file", "-select_streams", "v:0",
         "-show_streams", "-show_frames", "-show_entries",
         "stream=width,height,r_frame_rate,avg_frame_rate,time_base,start_pts,duration_ts,nb_frames"
         ":frame=pts,width,height", "-of", "json", movie],
        capture_output=True, text=True,
    )
    if result.returncode:
        raise Mismatch(f"{label}: ffprobe exited {result.returncode}: {result.stderr.strip()}")
    probe = json.loads(result.stdout)
    fps, time_base = video["fps"], video["time_base"]
    step = 1 / (fps * Fraction(time_base))
    dimensions = {key: video[key] for key in ("width", "height")}
    stream = probe["streams"][0]
    for key, value in dict(dimensions, r_frame_rate=f"{fps}/1", avg_frame_rate=f"{fps}/1",
                           time_base=time_base, start_pts=0, duration_ts=count * step,
                           nb_frames=str(count)).items():
        expect(label, f"movie stream {key}", value, stream.get(key))
    frames = probe["frames"]
    expect(label, "decoded movie frames", count, len(frames))
    for index, frame in enumerate(frames):
        for key, value in dict(dimensions, pts=index * step).items():
            expect(label, f"movie frame {index} {key}", value, frame.get(key))


def raster_sha256(label, project, expected_bytes):
    digest, size = sha256(), 0
    # Keep stderr separate so it cannot block a renderer producing raw stdout.
    with tempfile.TemporaryFile() as errors, subprocess.Popen(
        [RENDERER, project], stdout=subprocess.PIPE, stderr=errors
    ) as render:
        for chunk in iter(lambda: render.stdout.read(CHUNK), b""):
            size += len(chunk)
            digest.update(chunk)
        if render.wait():
            errors.seek(0)
            detail = errors.read().decode("utf-8", errors="replace").strip()
            raise Mismatch(f"{label}: graph-frames exited {render.returncode}: {detail}")
    expect(label, "raw raster bytes", expected_bytes, size)
    return digest.hexdigest()


def check_scene(take, scene, entry, video):
    label = f"{take}/{scene}"
    directory = ROOT / "exports" / f"trazempo-{take}" / scene
    project, movie = directory / "project", directory / f"{scene}.mp4"
    data = (project / "graph.json").read_bytes()
    expect(label, "graph_sha256", entry["graph_sha256"], sha256(data).hexdigest())
    expect(label, "movie_sha256", entry["movie_sha256"], file_sha256(movie))
    expect(label, "graph_bytes", entry["graph_bytes"], len(data))
    graph = json.loads(data)
    count, width, height, fps = entry["frames"], video["width"], video["height"], video["fps"]
    for key, value in dict(version=3, canvas=dict(width=width, height=height),
                           fps=fps, duration=count / fps).items():
        expect(label, f"graph {key}", value, graph[key])
    for key, value in graph_metrics(graph["nodes"]).items():
        expect(label, key, entry[key], value)
    check_movie(label, movie, video, count)
    raster = raster_sha256(label, project, count * width * height * 4)
    expect(label, "raster_sha256", entry["raster_sha256"], raster)
    print(f"OK {label}: {count} frames, raster SHA-256 {raster}")
    return count


def main():
    argparse.ArgumentParser(
        description=__doc__,
        epilog="Uses prebuilt graph-frames, ffprobe, and local exports. The fixture is read-only.",
    ).parse_args()
    try:
        fixture = json.loads(FIXTURE.read_bytes())
        totals = {
            take: sum(check_scene(take, scene, fixture["takes"][take][scene], fixture["video"])
                      for scene in SCENES)
            for take in TAKES
        }
    except (Mismatch, OSError, ValueError, KeyError, IndexError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    print("OK " + "; ".join(f"{take}: {count} frames" for take, count in totals.items()))
    return 0


if __name__ == "__main__":
    sys.exit(main())
