"""Run the mounted inspector proof without showing an AppKit window.

From the repository root on macOS, with the locked offline editor build cached:
    python3 -B apps/viewer/src/bin/trazempo-editor/character_ui/proof.py

The T6 retarget and T7 expression examples generate fresh short-profile projects
in a private temporary directory. The validator and mounted probe link against
that editor build's dependencies. No prebuilt target/v07 projects or caller
PYTHONPATH are needed. The probe checks both mounts and verifies the two inputs
are unchanged before the temporary directory is cleaned up.
"""
import hashlib
import json
from os import environ
from pathlib import Path
from shutil import copyfile, copytree
import subprocess
import sys
from tempfile import TemporaryDirectory

REPO = Path(__file__).resolve().parents[6]
EDITOR = Path("apps/viewer/src/bin/trazempo-editor")
MOUSE = Path("apps/viewer/examples/editor-selection/mouse.rs")
BUILD = ["cargo", "build", "--locked", "--offline", "--manifest-path", "apps/viewer/Cargo.toml",
         "--bin", "trazempo-editor", "--message-format=json"]
EXTERNS = ("trazempo_pose", "trazempo_viewer", "objc2", "objc2_app_kit", "objc2_foundation")


def build(scratch):
    copytree(REPO / EDITOR, scratch / EDITOR)
    (scratch / MOUSE.parent).mkdir(parents=True)
    copyfile(REPO / MOUSE, scratch / MOUSE)
    desktop = scratch / EDITOR / "desktop.rs"
    with desktop.open("ab") as destination:
        destination.write(b'\n#[path = "character_ui/mounted.rs"] mod mounted;\n'
                          b'pub use mounted::verify as verify_character_inspector;\n')
    main = scratch / "main.rs"
    main.write_text(
        '#![allow(dead_code)]\n'
        f'#[path="{EDITOR}/workspace.rs"] mod workspace;\n'
        f'#[path="{EDITOR}/desktop.rs"] mod desktop;\n'
        'fn main() -> trazempo_viewer::RenderResult<()> { desktop::verify_character_inspector() }\n'
    )
    # Use the exact dependency graph of the editor, not arbitrary cache matches.
    result = subprocess.run(BUILD, cwd=REPO, text=True, stdout=subprocess.PIPE, check=True)
    libs, paths, native = {}, set(), set()
    for line in result.stdout.splitlines():
        event = json.loads(line)
        if event["reason"] == "compiler-artifact":
            for filename in event["filenames"]:
                file = Path(filename)
                if file.suffix in (".rlib", ".dylib"):
                    paths.add(file.parent)
                if file.suffix == ".rlib":
                    libs[event["target"]["name"]] = file
        elif event["reason"] == "build-script-executed":
            native.update(event["linked_paths"])
    command = ["rustc", "--edition=2024"]
    for path in sorted(paths):
        command += ["-L", f"dependency={path}"]
    for path in sorted(native):
        command += ["-L", path if "=" in path else f"native={path}"]
    validator = scratch / "validate_graph"
    subprocess.run([*command, "--cfg", 'feature="persistence"',
                    "--extern", f"trazempo_pose={libs['trazempo_pose']}",
                    "-o", validator, REPO / "examples/validate_graph.rs"], cwd=scratch, check=True)
    for name in EXTERNS:
        command += ["--extern", f"{name}={libs[name]}"]
    subprocess.run([*command, "-o", scratch / "probe", main], cwd=scratch, check=True)
    print("rustc --edition=2024 (validator and mount, editor Cargo cache): exit 0", flush=True)
    return validator


def generate_projects(scratch, validator):
    env = {**environ, "PYTHONPATH": str(REPO / "sdk/python")}
    projects = []
    for example, name in (("character_face.py", "t7-profile-pair"),
                          ("character_retarget.py", "t6-profile")):
        project = scratch / name
        subprocess.run([sys.executable, "-B", REPO / "examples" / example, project,
                        "--body", "short", "--validator", validator], cwd=scratch, env=env, check=True)
        projects.append(project)
    return projects


def snapshot(project):
    return {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in project.iterdir()}


if __name__ == "__main__":
    with TemporaryDirectory(prefix="trazempo-character-proof-") as tmp:
        scratch = Path(tmp)
        projects = generate_projects(scratch, build(scratch))
        before = [snapshot(project) for project in projects]
        for project in projects:
            subprocess.run([scratch / "probe", project], cwd=scratch, check=True)
        assert [snapshot(project) for project in projects] == before
        for project, hashes in zip(projects, before):
            print(f"{project.name}: source unchanged {hashes}")
