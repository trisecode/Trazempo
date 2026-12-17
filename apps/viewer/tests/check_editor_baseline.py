"""Check six editor reference renders offline with the existing debug binaries.

Run: python3 -B apps/viewer/tests/check_editor_baseline.py
Raster comparisons are for the baseline platform/toolchain (macOS Apple Silicon).
The recorded fixture is read-only; v3 exports and ffmpeg are not needed to check it.
"""

from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

TESTS = Path(__file__).resolve().parent
REPO = TESTS.parents[2]
BIN = REPO / "apps/viewer/target/debug"
VALIDATOR = REPO / "target/debug/examples/validate_graph"
FRAME_BYTES = 1920 * 1080 * 4


class BaselineMismatch(Exception):
    pass


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def check_owl_metadata(project, nodes, baseline):
    # The graph engine's Node::pivot() defaults to the node-local origin.
    pivots = {node["id"]: node.get("pivot", [0, 0]) for node in nodes}
    expected = baseline["owl_pivots"]
    if pivots.keys() != expected.keys():
        raise BaselineMismatch(
            f"cartoon: node IDs differ; missing {sorted(expected.keys() - pivots.keys())}, "
            f"unexpected {sorted(pivots.keys() - expected.keys())}"
        )
    for node_id, pivot in expected.items():
        if pivots[node_id] != pivot:
            raise BaselineMismatch(
                f"cartoon: pivot of {node_id} expected {pivot}, got {pivots[node_id]}"
            )

    sidecar = project / "graph-edits.json"
    try:
        adjustments = {"present": True, "content": read_json(sidecar)}
    except FileNotFoundError:
        adjustments = {"present": False, "content": None}
    if adjustments != baseline["owl_adjustments"]:
        raise BaselineMismatch("cartoon: graph-edits.json presence or content differs")


def frame_digests(renderer, project, frame_count):
    command = [renderer, project]
    digests = []
    # Stream one RGBA8 frame at a time; stderr cannot block the stdout reader.
    with tempfile.TemporaryFile() as errors, subprocess.Popen(
        command, cwd=project.parent, stdout=subprocess.PIPE, stderr=errors
    ) as render:
        for _ in range(frame_count):
            rgba = render.stdout.read(FRAME_BYTES)
            if len(rgba) != FRAME_BYTES:
                break
            digests.append(sha256(rgba).hexdigest())
        else:
            if render.stdout.read(1):
                raise BaselineMismatch(f"{project.name}: more than {frame_count} frames' worth of bytes")
        if render.wait():
            errors.seek(0)
            raise subprocess.CalledProcessError(
                render.returncode, command, stderr=errors.read().decode("utf-8", errors="replace")
            )
        if len(digests) != frame_count:
            raise BaselineMismatch(
                f"{project.name}: expected {frame_count} frames, "
                f"got {len(digests)} complete frames and {len(rgba)} trailing bytes"
            )
    return digests


def fingerprint(digests):
    return sha256("".join(digest + "\n" for digest in digests).encode("ascii")).hexdigest()


def check_fingerprint(name, expected, actual):
    if actual != expected:
        raise BaselineMismatch(f"{name}: expected SHA-256 {expected}, got {actual}")


def check_graphs(scratch, baseline):
    env = dict(os.environ, PYTHONPATH=str(REPO / "sdk/python"))
    count = baseline["graph_frame_count"]
    for style in ("cartoon", "chart", "stickman"):
        project = scratch / style
        subprocess.run(
            [sys.executable, "-B", REPO / "examples" / f"{style}.py", "--validator", VALIDATOR, project],
            cwd=scratch, env=env, capture_output=True, text=True, check=True,
        )
        graph = read_json(project / "graph.json")
        nodes = graph.pop("nodes")
        if graph != baseline["graph_metadata"]:
            raise BaselineMismatch(f"{style}: expected metadata {baseline['graph_metadata']}, got {graph}")
        if style == "cartoon":
            check_owl_metadata(project, nodes, baseline)

        digests = frame_digests(BIN / "graph-frames", project, count)
        actual = fingerprint(digests)
        if style == "cartoon":
            expected = baseline["owl_frames"]
            if len(expected) != count:
                raise BaselineMismatch(f"cartoon: expected {count} digests in the recorded fixture")
            for index, (want, got) in enumerate(zip(expected, digests)):
                check_fingerprint(f"cartoon frame {index}", want, got)
        else:
            check_fingerprint(style, baseline["graph_fingerprints"][style], actual)
        print(f"OK {style}: {count} frames, {actual}")


def check_scout(scratch, baseline):
    for name in ("hello-scout", "jump-4s", "jump-8s"):
        project = scratch / name
        shutil.copytree(REPO / "tests/fixtures/scout" / name, project)
        reference = baseline["scout"][name]
        count = reference["frames"]
        actual = fingerprint(frame_digests(BIN / "scout-frames", project, count))
        check_fingerprint(name, reference["sha256"], actual)
        print(f"OK {name}: {count} frames, {actual}")


def main():
    try:
        for executable in (BIN / "graph-frames", BIN / "scout-frames", VALIDATOR):
            if not executable.is_file() or not os.access(executable, os.X_OK):
                raise BaselineMismatch(f"missing prebuilt executable: {executable}")
        baseline = read_json(TESTS / "fixtures/editor-v04/baseline.json")
        with tempfile.TemporaryDirectory(prefix="trazempo-editor-baseline-") as scratch:
            check_graphs(Path(scratch), baseline)
            check_scout(Path(scratch), baseline)
    except subprocess.CalledProcessError as error:
        print(f"error: {error}\n{error.stderr.rstrip()}", file=sys.stderr)
        return 1
    except (BaselineMismatch, OSError, ValueError, KeyError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
