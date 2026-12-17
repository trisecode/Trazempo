"""Author Scout's greeting and export a ten-second PNG sequence and H.264 movie."""

import argparse
from contextlib import contextmanager
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory, TemporaryFile


WIDTH, HEIGHT, FPS, FRAMES = 1920, 1080, 24, 240


class ExportError(RuntimeError):
    """The renderer or encoder could not produce the short."""


def save_wave(directory, pose):
    from trazempo import Scene

    scene = Scene("scout", "wave", [(192, 171), (0, -45), (0, -35)], duration=10)
    # Angles are relative to each joint's upward rest axis. Swing gently while
    # walking, settle before the lift, then hold the upper arm during the wave.
    scene.set_rotation("shoulder", [
        (0, 165), (0.08, 155), (0.16, 173), (0.24, 155), (0.32, 173),
        (0.40, 165), (0.48, 165), (0.52, 145), (0.60, 48),
        (0.68, 45), (0.76, 49), (0.84, 45), (0.90, 48), (0.98, 165), (1, 165),
    ])
    scene.set_rotation("elbow", [
        (0, 8), (0.40, 8), (0.48, 8), (0.60, -44), (0.66, -55),
        (0.72, -37), (0.78, -55), (0.84, -35), (0.90, -45), (0.98, 8), (1, 8),
    ])
    scene.set_rotation("wrist", [
        (0, 0), (0.52, 0), (0.60, 4), (0.66, -12), (0.72, 16),
        (0.78, -12), (0.84, 16), (0.90, 0), (1, 0),
    ])
    return scene.save(directory, pose=pose, edits=[{
        "character": scene.character, "action": scene.action, "joint": "wrist",
        "rotation": [(0.70, 0), (0.75, 30), (0.80, 0)],
    }])


@contextmanager
def running(command, **kwargs):
    # Stderr must not fill a pipe while Python is moving raw frames.
    with TemporaryFile() as diagnostic:
        with subprocess.Popen(command, stderr=diagnostic, **kwargs) as process:
            try:
                yield process, diagnostic
            finally:
                if process.poll() is None:
                    process.kill()


def require_success(name, child):
    process, diagnostic = child
    status = process.wait()
    if status:
        diagnostic.seek(0)
        detail = diagnostic.read(4096).decode("utf-8", errors="replace").strip()
        suffix = f": {detail}" if detail else ""
        raise ExportError(f"{name} exited with status {status}{suffix}")


def export(directory, project, renderer, ffmpeg):
    (directory / "frames").mkdir()
    # FFmpeg's sequence pattern is relative to staging so characters such as
    # '%' in the user-supplied output path are never read as format specifiers.
    command = [
        ffmpeg, "-nostdin", "-hide_banner", "-loglevel", "error", "-xerror", "-n",
        "-f", "rawvideo", "-pixel_format", "rgba", "-video_size", f"{WIDTH}x{HEIGHT}",
        "-framerate", str(FPS), "-i", "pipe:0",
        "-map", "0:v:0", "-c:v", "png", "-pix_fmt", "rgba", "-start_number", "0",
        "frames/frame-%03d.png",
        "-map", "0:v:0", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18",
        "-movflags", "+faststart", "hello-scout.mp4",
    ]
    frame_bytes = WIDTH * HEIGHT * 4
    expected = f"expected {FRAMES} RGBA frames"
    with running([renderer, project], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE) as render:
        with running(command, cwd=directory, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL) as encode:
            source = render[0].stdout
            try:
                with encode[0].stdin as sink:
                    for index in range(FRAMES):
                        frame = source.read(frame_bytes)
                        if len(frame) != frame_bytes:
                            require_success("scout-frames", render)
                            raise ExportError(
                                f"scout-frames returned {index} complete frames "
                                f"(trailing bytes: {len(frame)}); {expected}"
                            )
                        sink.write(frame)
                    if source.read(1):
                        raise ExportError(f"scout-frames returned more than {FRAMES} frames' worth of bytes; {expected}")
                    require_success("scout-frames", render)
            except BrokenPipeError:
                require_success("ffmpeg", encode)
                raise
            require_success("ffmpeg", encode)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pose", required=True, type=Path, help="prebuilt pose executable for SDK validation")
    parser.add_argument("--renderer", required=True, type=Path, help="prebuilt scout-frames executable")
    parser.add_argument("output", type=Path, help="new directory for the project, PNGs and MP4")
    args = parser.parse_args()

    from trazempo import PoseError, _publish_project

    output = args.output.absolute()
    try:
        if os.path.lexists(output):
            raise ExportError(f"output already exists: {output}")
        ffmpeg = shutil.which("ffmpeg")
        if ffmpeg is None:
            raise ExportError("ffmpeg was not found on PATH")
        with TemporaryDirectory(prefix=".scout-short-", dir=output.parent) as scratch:
            staged = Path(scratch) / "export"
            staged.mkdir()
            project = save_wave(staged / "project", args.pose)
            export(staged, project, args.renderer.absolute(), Path(ffmpeg).absolute())
            # Reuse the SDK's atomic, no-replace publication on the same filesystem.
            _publish_project(staged, output)
    except PoseError as error:
        parser.exit(1, f"{error}\n")
    except (ExportError, OSError, ValueError) as error:
        parser.exit(1, f"error: {error}\n")
    print(f"Saved project, {FRAMES} PNG frames, and hello-scout.mp4.")


if __name__ == "__main__":
    main()
