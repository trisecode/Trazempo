"""Render a native cast proof sheet and check the camera over every exposure."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory, TemporaryFile
from time import monotonic

from cast_v07 import BODIES, CAST, FPS, HEIGHT, PANELS, WIDTH, stage_only

STRIDE = 4*WIDTH
FRAME_BYTES = STRIDE*HEIGHT
BODY_IN = (520, 704)
BODY_OUT = (256, 346)
FACE_IN = (154, 151)
FACE_OUT = (147, 144)
ACCENT = 'f2ce97'
PAPER = 'efe0c7'
# Monospaced plate lettering: seven rows of five on/off cells per glyph.
FONT = dict(zip('ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-/ .', (
    '0e11111f111111 1e11111e11111e 0f10101010100f 1e11111111111e 1f10101e10101f '
    '1f10101e101010 0f10101711110f 1111111f111111 1f04040404041f 0702020212120c '
    '11121418141211 1010101010101f 111b1515111111 11191915131311 0e11111111110e '
    '1e11111e101010 0e11111115120d 1e11111e141211 0f10100e01011e 1f040404040404 '
    '1111111111110e 11111111110a04 11111115151b11 11110a040a1111 11110a04040404 '
    '1f01020408101f 0e11131519110e 040c040404040e 0e11010204081f 1e01010601011e '
    '02060a121f0202 1f101e0101110e 0610101e11110e 1f010204080808 0e11110e11110e '
    '0e11110f01010c 0000001f000000 01010204081010 00000000000000 00000000000c0c').split()))


def box_rows(image, plate):
    for y, start in enumerate(range(0, len(plate), STRIDE)):
        a, b = image[start:start+STRIDE], plate[start:start+STRIDE]
        if a != b:
            bits = int.from_bytes(a, 'little') ^ int.from_bytes(b, 'little')
            yield y, ((bits & -bits).bit_length()-1)//32, (bits.bit_length()+31)//32


def crop(image, x, y, size):
    w, h = size
    if not (0 <= x <= WIDTH-w and 0 <= y <= HEIGHT-h):
        raise RuntimeError(f'crop out of frame: {(x, y, w, h)}')
    return b''.join(image[i:i+4*w] for i in (row*STRIDE+4*x for row in range(y, y+h)))


def scale_batch(frames, source, dest):
    w, h = dest
    result = subprocess.run(('ffmpeg', '-nostdin', '-v', 'error', '-f', 'rawvideo', '-pixel_format', 'rgba',
                             '-video_size', f'{source[0]}x{source[1]}', '-i', 'pipe:0', '-vf',
                             f'scale={w}:{h}:flags=lanczos', '-pix_fmt', 'rgba', '-f', 'rawvideo', 'pipe:1'),
                            input=b''.join(frames), capture_output=True, check=True, timeout=60)
    size = w*h*4
    if result.stderr or len(result.stdout) != len(frames)*size:
        raise RuntimeError('invalid FFmpeg resize output')
    return [result.stdout[i:i+size] for i in range(0, len(result.stdout), size)]


def exposure_stream(renderer, project, count):
    with TemporaryFile() as err, subprocess.Popen((renderer, project), stdout=subprocess.PIPE, stderr=err) as proc:
        try:
            for frame in range(count):
                pixels = proc.stdout.read(FRAME_BYTES)
                if len(pixels) != FRAME_BYTES:
                    raise RuntimeError(f'{project}: only {len(pixels)} bytes on exposure {frame}')
                yield pixels
            if proc.stdout.read(1) or proc.wait(timeout=15):
                raise RuntimeError(f'{project}: unexpected native stream length or exit')
            err.seek(0)
            if message := err.read():
                raise RuntimeError(f'{project}: {message.decode(errors="replace")}')
        finally:
            if proc.poll() is None:
                proc.kill()


def render_take(renderer, project, plate, body, count):
    cues = CAST[body].cues
    closeups = (cues.blink, cues.look, cues.effort, cues.surprise)
    moves, faces, hero = {}, {}, None
    minimum, digest = 1920, sha256()
    start = monotonic()
    for frame, pixels in enumerate(exposure_stream(renderer, project, count)):
        digest.update(pixels)
        rows = list(box_rows(pixels, plate))
        if not rows:
            raise RuntimeError(f'{body} frame {frame}: actor disappeared')
        x0, x1 = min(r[1] for r in rows), max(r[2] for r in rows)
        y0, y1 = rows[0][0], rows[-1][0]+1
        margin = min(x0, y0, WIDTH-x1, HEIGHT-y1)
        if margin < 16:
            raise RuntimeError(f'{body} frame {frame}: camera margin {margin}px')
        minimum = min(minimum, margin)
        if frame in PANELS.values():
            w, h = BODY_IN
            x = min(WIDTH-w, max(0, (x0+x1-w)//2))
            y = 183
            if not (x <= x0 < x1 <= x+w and y <= y0 < y1 <= y+h):
                raise RuntimeError(f'{body} frame {frame}: body proof panel clips')
            moves[frame] = crop(pixels, x, y, BODY_IN)
        if frame in closeups:
            crown = [r for r in rows if r[0] < y0+92]
            left, right = min(r[1] for r in crown), max(r[2] for r in crown)
            faces[frame] = crop(pixels, (left+right-FACE_IN[0])//2+3, y0-9, FACE_IN)
        if frame == PANELS['run']:
            hero = pixels
    elapsed = monotonic()-start
    graph = (project/'graph.json').read_bytes()
    return (hero, [moves[f] for f in PANELS.values()], [faces[f] for f in closeups],
            dict(body=body, frames=count, rgba_bytes=count*FRAME_BYTES, graph_bytes=len(graph),
                 nodes=len(json.loads(graph)['nodes']), camera_margin_px=minimum, capture_and_scan_seconds=round(elapsed, 3),
                 rgba_sha256=digest.hexdigest(), graph_sha256=sha256(graph).hexdigest()))


class Board:
    def __init__(self, w, h):
        self.w, self.h = w, h
        self.pixels = bytearray(bytes.fromhex('242434ff') * (w*h))

    def paste(self, x, y, w, h, pixels):
        if not (0 <= x <= self.w-w and 0 <= y <= self.h-h and len(pixels) == w*h*4):
            raise ValueError(f'panel out of sheet: {(x, y, w, h)}')
        for i in range(h):
            start = 4*((y+i)*self.w+x)
            self.pixels[start:start+4*w] = pixels[4*i*w:4*(i+1)*w]

    def rect(self, x, y, w, h, color):
        self.paste(x, y, w, h, bytes.fromhex(color+'ff')*(w*h))

    def label(self, x, y, message, size=2, color=PAPER):
        for c in message.upper():
            for row, bits in enumerate(bytes.fromhex(FONT[c])):
                for col in range(5):
                    if bits & (16 >> col):
                        self.rect(x+size*col, y+size*row, size, size, color)
            x += 6*size

    def save(self, output):
        subprocess.run(('ffmpeg', '-nostdin', '-v', 'error', '-n', '-f', 'rawvideo', '-pixel_format', 'rgba',
                        '-video_size', f'{self.w}x{self.h}', '-i', 'pipe:0', '-frames:v', '1', '-update', '1', output),
                       input=self.pixels, check=True, timeout=60)


def sheet(heroes, moves, faces, output):
    board = Board(1920, 1838)
    board.rect(29, 26, 7, 69, ACCENT)
    board.label(56, 31, 'THE SOLSTICE WORKS', 6)
    board.label(57, 82, 'COURT OF THE SUN KILNS / CAST AND MOTION STUDY', 2, ACCENT)
    board.label(1476, 38, 'TAKE / V07', 3, ACCENT)
    board.label(1476, 75, '1920X1080 / 24 FPS / 206 FRAMES')
    for i, (body, hero) in enumerate(zip(BODIES, heroes)):
        actor = CAST[body]
        x = 30+i*624
        board.paste(x, 116, 612, 344, hero)
        board.rect(x, 461, 612, 3, actor.ink)
        board.label(x, 475, f'0{i+1} / {actor.name} / {actor.title}', 2, actor.ink)
    board.label(30, 514, '01 / SHARED SCORE', 3, ACCENT)
    for i, (name, frame) in enumerate(PANELS.items()):
        board.label(30+i*267, 549, f'{name} / {frame:03}', 2)
    for row, body in enumerate(BODIES):
        y = 570+row*351
        for col in range(7):
            x = 30+col*267
            board.paste(x, y, *BODY_OUT, moves[row*7+col])
            board.rect(x, y+346, 256, 2, CAST[body].ink)
    board.label(30, 1643, '02 / FACE PERFORMANCE', 3, ACCENT)
    for row, body in enumerate(BODIES):
        actor = CAST[body]
        for col, frame in enumerate((actor.cues.blink, actor.cues.look, actor.cues.effort, actor.cues.surprise)):
            x = 30+row*624+col*155
            board.paste(x, 1670, *FACE_OUT, faces[row*4+col])
            name = ('BLINK', 'LOOK', 'EFFORT', 'SURPRISE')[col]
            board.label(x+2, 1819, f'{name} {frame:03}', 1, actor.ink)
    board.save(output)


def prove(studies, output, metrics, renderer, validator):
    if output.resolve() == metrics.resolve():
        raise ValueError('proof and metrics paths must be distinct')
    if output.exists() or metrics.exists():
        raise FileExistsError('use new proof and metrics paths')
    with TemporaryDirectory(prefix='solstice-proof-') as scratch:
        stage = stage_only()
        count = round(stage.duration*FPS)
        stage.duration = 1/FPS
        stage_project = stage.save(Path(scratch)/'plate', validator=validator)
        plate, = exposure_stream(renderer, stage_project, 1)
        reports, heroes, moves, faces = [], [], [], []
        for body in BODIES:
            hero, take, closeups, report = render_take(renderer, studies/body/'project', plate, body, count)
            heroes.append(hero)
            moves.extend(take)
            faces.extend(closeups)
            reports.append(report)
            print(json.dumps(report), flush=True)
        sheet(scale_batch(heroes, (WIDTH, HEIGHT), (612, 344)), scale_batch(moves, BODY_IN, BODY_OUT),
              scale_batch(faces, FACE_IN, FACE_OUT), output)
        metrics.write_text(json.dumps(reports, indent=2)+'\n', encoding='utf-8')


def test_duplicate_destinations():
    with TemporaryDirectory() as root:
        path = Path(root)/'sheet.png'
        try:
            prove(Path(root), path, path, None, None)
        except ValueError as error:
            assert str(error) == 'proof and metrics paths must be distinct' and not path.exists()
            return
        raise AssertionError('duplicate destination accepted')

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('studies', type=Path)
    parser.add_argument('output', type=Path, help='new PNG path')
    parser.add_argument('metrics', type=Path, help='new JSON path')
    parser.add_argument('--renderer', type=Path, required=True)
    parser.add_argument('--validator', type=Path, required=True)
    args = parser.parse_args()
    prove(args.studies, args.output, args.metrics, args.renderer, args.validator)


if __name__ == '__main__':
    main()
