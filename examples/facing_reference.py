"""Capture original profile evidence. Run: python3 -m examples.facing_reference NEW_DIR."""
import argparse
import base64
import hashlib
import json
import subprocess
from dataclasses import asdict, dataclass
from pathlib import Path

MOVIES = {
    'v011': ('trazempo-v011-corrected/take.mp4',
             '3d439d3f37162dc2da3b899f190d4ddd5036522fb45ef404c62e3f6deae52b4f'),
    'v012': ('trazempo-v012/el-paquete-equivocado.mp4',
             '369c552f83f39a546b23c37abca53fc34e79196c296d1eff78fc28676cb7e338'),
}
LANDMARKS = ('nose', 'chest', 'hip', 'knee', 'toe')


@dataclass(frozen=True)
class Case:
    version: str
    frame: int
    actor: str
    observed: str
    expected: str
    points: tuple


# Manual readings of the original pictures at 800x450, not an inferred pose
# detector. The expected profile follows the interaction, not camera motion.
CASES = (
    Case('v011', 240, 'Vela', '>>>>>', '<', ((340, 74), (315, 154), (321, 224), (372, 316), (381, 423))),
    Case('v011', 240, 'Pip', '>>>>>', '>', ((515, 138), (496, 218), (499, 273), (533, 339), (541, 422))),
    Case('v011', 355, 'Oro', '>>>>>', '<', ((608, 104), (615, 172), (596, 251), (629, 334), (648, 423))),
    Case('v011', 355, 'Pip', '>>>>>', '>', ((382, 138), (362, 214), (356, 267), (397, 339), (408, 423))),
    Case('v012', 300, 'Vela', '<>>>>', '<', ((418, 92), (463, 155), (463, 222), (506, 301), (507, 393))),
    Case('v012', 300, 'Pip', '>>>>>', '>', ((322, 122), (310, 185), (299, 238), (339, 308), (352, 393))),
    Case('v012', 759, 'Oro', '<>>>>', '<', ((463, 92), (535, 165), (541, 231), (575, 309), (595, 397))),
    Case('v012', 759, 'Pip', '>>>>>', '>', ((364, 121), (333, 184), (325, 242), (354, 315), (361, 397))),
)


def annotate(case):
    pieces = []
    for (x, y), direction in zip(case.points, case.observed):
        ink = '#28f4bb' if direction == case.expected else '#ff655e'
        sign = 1 if direction == '>' else -1
        pieces.append(f'<path transform="translate({x} {y}) scale({sign} 1)" '
                      f'd="M0 -3H19V-9L31 0 19 9V3H0Z" fill="{ink}" stroke="#10202a"/>')
    return ''.join(pieces)


def capture(output):
    def digest(path):
        return hashlib.sha256(path.read_bytes()).hexdigest()

    output.mkdir(parents=True, exist_ok=False)
    panels = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 1000">',
              '<rect width="1600" height="1000" fill="#10202a"/>']
    for i, case in enumerate(CASES[::2]):
        name, expected = MOVIES[case.version]
        source = Path('exports') / name
        if digest(source) != expected:
            raise ValueError(f'not the reference movie: {source}')
        frame = output / f'{case.version}-{case.frame}.png'
        subprocess.run(['ffmpeg', '-v', 'error', '-nostdin', '-n', '-i', str(source),
                        '-vf', f'select=eq(n\\,{case.frame}),scale=800:450', '-frames:v', '1', str(frame)],
                       check=True, timeout=30)
        if digest(source) != expected:
            raise ValueError(f'source changed during capture: {source}')
        png = base64.b64encode(frame.read_bytes()).decode('ascii')
        panels.append(f'<g transform="translate({i%2*800} {i//2*500+50})">'
                      f'<text x="20" y="-17" fill="white" font-size="20">{case.version} · f{case.frame} · '
                      f'{case.actor} ← / Pip → · red = wrong profile</text>'
                      f'<image width="800" height="450" href="data:image/png;base64,{png}"/>')
        panels.extend(annotate(c) for c in CASES[2*i:2*i+2])
        panels.append('</g>')
    (output / 'profiles.svg').write_text(''.join(panels) + '</svg>\n')
    (output / 'landmarks.json').write_text(json.dumps({
        'landmarks': LANDMARKS, 'sources': MOVIES, 'cases': [asdict(c) for c in CASES]}, indent=2)+'\n')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    capture(parser.parse_args().output)
