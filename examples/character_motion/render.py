"""Headless video, contact sheets and decoded media checks for prove.py."""

from hashlib import sha256
import json
import math
from pathlib import Path
import re
from shutil import copyfile
import subprocess
from tempfile import TemporaryDirectory

from character_motion import FPS, HEIGHT, STUDIES, WIDTH
from character_rigs import INK

CROP_W, CROP_H, TOP = 600, 580, 76
FRAME_BYTES = WIDTH * HEIGHT * 4
ACTION_SHEET = ('walk', 'run', 'brake', 'squat', 'rise', 'punch', 'recover')
GAIT_SHEET = ('walk', 'walk-last', 'run-stance', 'flight-1', 'flight-2')
INK_PIXEL = re.compile(re.escape(bytes.fromhex(INK) + b'\xff'))


def ffmpeg(*args, data=None):
    result = subprocess.run(('ffmpeg', '-nostdin', '-v', 'error', '-n', *args),
                            input=data, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=90)
    if result.returncode or result.stderr:
        raise RuntimeError(f'ffmpeg exit {result.returncode}: {result.stderr.decode(errors="replace")}')
    return result.stdout


def raw_input(w, h, path):
    return ('-f', 'rawvideo', '-pixel_format', 'rgba', '-video_size', f'{w}x{h}',
            '-framerate', str(FPS), '-i', path)


def probe_video(path, count):
    result = subprocess.run(('ffprobe', '-v', 'error', '-select_streams', 'v:0', '-count_frames',
                             '-show_entries', 'stream=codec_name,width,height,pix_fmt,avg_frame_rate,nb_read_frames,duration',
                             '-of', 'json', path), capture_output=True, timeout=60)
    if result.returncode or result.stderr:
        raise RuntimeError(f'ffprobe exit {result.returncode}: {result.stderr.decode(errors="replace")}')
    stream, = json.loads(result.stdout)['streams']
    found = (stream['codec_name'], stream['width'], stream['height'], stream['pix_fmt'],
             stream['avg_frame_rate'], int(stream['nb_read_frames']))
    expected = ('h264', WIDTH, HEIGHT, 'yuv420p', f'{FPS}/1', count)
    if found != expected or not math.isclose(float(stream['duration']), count/FPS, abs_tol=1e-6):
        raise RuntimeError(f'{path.name}: unexpected decoded stream: {stream}')


def crop(raw, sample):
    frame, hip_x = sample
    raw.seek(frame*FRAME_BYTES)
    rgba = raw.read(FRAME_BYTES)
    x0 = min(max(round(hip_x) - CROP_W//2, 0), WIDTH-CROP_W)
    coords = [((i//4) % WIDTH, (i//4) // WIDTH)
              for match in INK_PIXEL.finditer(rgba) if (i := match.start()) % 4 == 0]
    if len(coords) < 100:
        raise RuntimeError(f'frame {frame}: missing courier outline')
    xs, ys = zip(*coords)
    margin = min(min(xs)-x0, x0+CROP_W-1-max(xs), min(ys)-TOP, TOP+CROP_H-1-max(ys))
    if margin < 2:
        raise RuntimeError(f'frame {frame}: courier outlined ink clips the sheet crop ({margin} px margin)')
    rows = (((y*WIDTH+x0)*4) for y in range(TOP, TOP+CROP_H))
    return b''.join(rgba[i:i+CROP_W*4] for i in rows), margin


def tile(path, panels, columns):
    count = len(STUDIES)*len(columns)
    tiles = b''.join(panels[study][name] for study in STUDIES for name in columns)
    ffmpeg(*raw_input(CROP_W, CROP_H, 'pipe:0'), '-vf',
           f'scale={CROP_W//2}:{CROP_H//2}:flags=lanczos,'
           f'tile={len(columns)}x{len(STUDIES)}:nb_frames={count}:padding=2:margin=2:color=0x293943',
           '-frames:v', '1', '-update', '1', path, data=tiles)


def render(output, work, materials, report, frames_exe):
    archive = work/'archive'
    archive.mkdir()
    selected = {}
    native_lines = len(report)
    for study in STUDIES:
        project, manifest, count, panels = materials[study]
        mp4 = archive/(study+'.mp4')
        print(f'{study}: rendering {count} frames headlessly', flush=True)
        with TemporaryDirectory(prefix='motion-frames-') as scratch:
            with (Path(scratch)/'frames.rgba').open('w+b') as raw:
                result = subprocess.run((frames_exe, project), stdout=raw, stderr=subprocess.PIPE, timeout=90)
                size = raw.tell()
                if result.returncode or result.stderr or size != count*FRAME_BYTES:
                    raise RuntimeError(f'{study}: graph-frames exit {result.returncode}, '
                                       f'{size}/{count*FRAME_BYTES} expected bytes\n'
                                       f'{result.stderr.decode(errors="replace")}')
                ffmpeg(*raw_input(WIDTH, HEIGHT, raw.name), '-an', '-c:v', 'libx264', '-crf', '18',
                       '-threads', '4', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', mp4)
                probe_video(mp4, count)
                selected[study], min_margin = {}, CROP_W
                for name in dict.fromkeys((*ACTION_SHEET, *GAIT_SHEET)):
                    panel, margin = crop(raw, panels[name])
                    selected[study][name] = panel
                    min_margin = min(min_margin, margin)
        if len({sha256(selected[study][name]).digest() for name in ACTION_SHEET}) != len(ACTION_SHEET):
            raise RuntimeError(f'{study}: repeated action snapshots')
        graph = archive/(study+'.graph.json')
        copyfile(project/'graph.json', graph)
        copyfile(manifest, archive/(study+'.tsv'))
        report.extend((
            f'\n{study}: graph-frames exit 0 ({size:,} RGBA bytes); FFmpeg and ffprobe exit 0',
            f'  {WIDTH}x{HEIGHT} H.264, {FPS} fps, {count} decoded frames, {mp4.stat().st_size:,} MP4 bytes',
            f'  {len(selected[study])} sheet panels; seven distinct action snapshots; outline margin ≥{min_margin} px',
            f'  graph SHA-256 {sha256(graph.read_bytes()).hexdigest()}',
            '  sheet frame indices: ' + ', '.join(f'{name}={i}' for name, (i, _) in panels.items()),
        ))
    tile(archive/'actions.png', selected, ACTION_SHEET)
    tile(archive/'gaits.png', selected, GAIT_SHEET)
    report.extend(('\nComparison sheet rows: ' + ', '.join(STUDIES),
                   'actions.png columns: ' + ', '.join(ACTION_SHEET),
                   'gaits.png columns: ' + ', '.join(GAIT_SHEET)))
    report_text = '\n'.join(report) + '\n'
    (archive/'metrics.txt').write_text(report_text, encoding='utf-8')
    output.mkdir(parents=True)
    for path in sorted(archive.iterdir()):
        copyfile(path, output/path.name)
    print('\n'.join(report[native_lines:]), flush=True)
    print(f'Evidence: {output}', flush=True)
