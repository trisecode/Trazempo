"""Render and measure v0.10 close-up acting; run as examples.dialogue_acting."""

import argparse
from dataclasses import asdict, replace
import json
import os
from pathlib import Path
from shutil import copytree
import subprocess
from tempfile import TemporaryDirectory, TemporaryFile
import wave  # Load stdlib before any examples-path imports can shadow it.

from trazempo.articulation import apply_articulation
from trazempo.audio import AudioTimeline, PreparedAudio, write_audio_project
from trazempo.audio_assets import prepare_audio_asset
from trazempo.dialogue import Dialogue, DialogueBinding
from trazempo.expressions import expression_edits
from trazempo.face import apply_face
from trazempo.visemes import apply_visemes

from .dialogue_alignment import ClosureComparison, evaluate
from .dialogue_reference import FPS, HEIGHT, WIDTH, build

_ROOT = Path(__file__).resolve().parents[1]
_INTENTIONS = {'eager': ('joy', (.65, -.2), 14), 'determined': ('effort', (.4, .25), 38)}
# Human-chosen source offsets for the three empieza holds, not an aligner rule.
# Each row is (mark ID, proposal sample guard, edited sample).
_CORRECTIONS = {
    'v010-short-race': (('v9-0', 33120, 31440), ('v11-0', 37920, 34320)),
    'v010-tall-race': (('v9-0', 33600, 30720), ('v11-0', 36000, 33120)),
    'v010-broad-race': (('v9-0', 39360, 36720), ('v11-0', 46560, 41040)),
}
_X, _Y, _W, _H = 732, 389, 552, 504
_MOUTH = (630 - _Y) * _W * 4


def build_take(fixture, asset, proposal, intention, *, corrected=False):
    """Return scene, expression edits, voice timeline and T4 score for a close-up."""
    rate = fixture.sample_rate
    frame_samples = rate // FPS
    count = (fixture.source_end - fixture.source_start + frame_samples - 1) // frame_samples
    scene, actor = build(fixture.character_id, count / FPS)
    pose, gaze, blink = _INTENTIONS[intention]
    apply_face(actor, gaze=[(0, gaze)], eye=[(i / FPS, x) for i, x in
                                           [(0, 1), (blink, 1), (blink + 2, 0), (blink + 4, 1)]])
    edits = expression_edits(actor, [(0, pose)])
    audio = AudioTimeline()
    audio.add_asset(asset)
    audio.add_track('voice', 'voice')
    audio.add_clip(fixture.clip_id, 'voice', asset.id, frame=0, fps=FPS,
                   source_start=fixture.source_start, source_end=fixture.source_end)
    marks = proposal.marks
    if corrected:
        by_id = {mark.id: mark for mark in marks}
        for id_, expected, edited in _CORRECTIONS[fixture.clip_id]:
            if id_ not in by_id or by_id[id_].source_sample != expected:
                raise ValueError(f'{fixture.clip_id}: stale human correction for {id_}')
            by_id[id_] = replace(by_id[id_], source_sample=edited)
        marks = tuple(by_id.values())
    dialogue = Dialogue([DialogueBinding(actor.root_id, fixture.clip_id, fixture.transcript, marks)])
    apply_articulation(actor, dialogue, audio, profile=actor.root_id)
    return scene, edits, audio, dialogue


def _render(project, count):
    size = WIDTH * HEIGHT * 4
    with TemporaryFile() as raw:
        subprocess.run([os.environ['TRAZEMPO_GRAPH_FRAMES'], project], stdout=raw, check=True, timeout=120)
        if raw.tell() != count * size:
            raise RuntimeError(f'{project}: expected {count} native 1080p24 exposures')
        raw.seek(0)
        for _ in range(count):
            rgba = raw.read(size)
            offsets = ((y * WIDTH + _X) * 4 for y in range(_Y, _Y + _H))
            yield b''.join(rgba[x:x + _W * 4] for x in offsets)


def _control(fixture, intention, path, validator):
    scene, actor = build(fixture.character_id, 2 / FPS)
    edits = expression_edits(actor, [(0, _INTENTIONS[intention][0])])
    apply_visemes(actor, [(0, 'rest'), (1 / FPS, 'MBP')], profile=actor.root_id)
    return tuple(crop[_MOUTH:] for crop in _render(scene.save(path, validator=validator, edits=edits), 2))


def _check(project, count, turn, dialogue, control, label, *, corrected):
    fixture, proposal = turn.fixture, turn.proposal
    step = fixture.sample_rate // FPS
    marks = dialogue.bindings[0].marks
    boundaries = [m.source_sample for m in marks] + [fixture.source_end]
    ends = {mark.id: right for mark, right in zip(marks, boundaries[1:])}
    rest, closed = control
    if rest == closed:
        raise RuntimeError(f'{label}: indistinguishable native MBP and expression rest')
    holds = {mark.id: [] for mark in marks if mark.viseme == 'MBP'}
    silence, tiles = [], {}
    for i, crop in enumerate(_render(project, count)):
        sample = fixture.source_start + i * step
        mark = next((m for m in reversed(marks) if m.source_sample <= sample < ends[m.id]), None)
        shape = mark.viseme if mark else 'rest'
        mouth = crop[_MOUTH:]
        if any(a <= sample < b for a, b in fixture.pauses) and mouth != rest:
            raise RuntimeError(f'{label}: exposure {i} shows speech in a declared pause')
        if (mouth == rest) != (shape == 'rest') or (mouth == closed) != (shape == 'MBP'):
            raise RuntimeError(f'{label}: exposure {i} does not match protected {shape} timing')
        if shape == 'MBP':
            holds[mark.id].append(i)
            tiles.setdefault(mark.id, crop)
        if shape == 'rest':
            silence.append(i)
            if fixture.inter_sentence_pause[0] <= sample < fixture.inter_sentence_pause[1]:
                tiles.setdefault('pause', crop)
    lines = [f'{label}: {count} native 1080p24 exposures; rest {len(silence)} frames {silence}']
    selected = []
    for comparison in turn.comparisons:
        word = comparison.word
        spans = [span for row in proposal.words if row.text == word for span in row.visemes
                 if span.mark.viseme == 'MBP']
        if len(spans) != 1 or comparison.predicted_sample is None:
            raise RuntimeError(f'{label}: {word} is missing or ambiguous in the automatic proposal')
        id_ = spans[0].mark.id
        if not holds[id_]:
            raise RuntimeError(f'{label}: {word} has no visible closure frame')
        frames = holds[id_]
        start = next(mark.source_sample for mark in marks if mark.id == id_)
        midpoint = (start + ends[id_]) // 2
        visible = fixture.source_start + (frames[0] + frames[-1]) * step // 2
        source = ClosureComparison(word, comparison.reference_sample, midpoint)
        native = ClosureComparison(word, comparison.reference_sample, visible)
        if (corrected and max(abs(source.error_frames), abs(native.error_frames)) > 1
                or not corrected and midpoint != comparison.predicted_sample):
            raise RuntimeError(f'{label}: {word} failed the source or rendered midpoint check')
        lines.append(f'  {word} ref={comparison.reference_sample}: source [{start},{ends[id_]}) '
                     f'mid={midpoint} ({source.error_frames:+.3f}f); '
                     f'native {frames} mid={visible} ({native.error_frames:+.3f}f)')
        selected.append(tiles[id_])
    return lines, [*selected, tiles['pause']]


def write_proof(output, validator):
    with TemporaryDirectory(prefix='trazempo-acting-') as scratch:
        scratch = Path(scratch)
        staged = scratch / 'acting'
        staged.mkdir()
        tiles, metrics = [], []
        for turn in evaluate():  # T5 computes all automatic comparisons before the human layer.
            fixture = turn.fixture
            voice = staged / fixture.clip_id
            voice.mkdir()
            bundle = scratch / fixture.asset_id
            record = prepare_audio_asset(_ROOT / fixture.source_wav, bundle, asset_id=fixture.asset_id)
            asset = PreparedAudio(record.id, record.prepared_sha256, record.sample_frames)
            for intention in _INTENTIONS:
                control = _control(fixture, intention, scratch / f'{fixture.clip_id}-{intention}', validator)
                for corrected in ((False, True) if intention == 'eager' else (True,)):
                    label = f"{intention}-{'corrected' if corrected else 'automatic'}"
                    scene, edits, audio, dialogue = build_take(fixture, asset, turn.proposal, intention,
                                                               corrected=corrected)
                    graph = scene.save(scratch / f'{fixture.clip_id}-{label}', validator=validator, edits=edits)
                    project = write_audio_project(graph, voice / label, timeline=audio,
                                                  prepared_from={asset.id: bundle})
                    (project / 'dialogue.json').write_text(json.dumps(dialogue.snapshot(), indent=2) + '\n')
                    report, panels = _check(project, round(scene.duration * FPS), turn, dialogue, control,
                                            f'{fixture.clip_id}/{label}', corrected=corrected)
                    metrics.extend(report)
                    if corrected:
                        tiles.extend(panels)
        subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-n', '-f', 'rawvideo', '-pixel_format', 'rgba',
                        '-video_size', f'{_W}x{_H}', '-framerate', str(FPS), '-i', 'pipe:0', '-vf',
                        'scale=300:274:flags=area,tile=5x6:padding=4:margin=4:color=0x293943',
                        '-frames:v', '1', '-update', '1', staged / 'contact-sheet.png'],
                       input=b''.join(tiles), check=True, timeout=60)
        (staged / 'metrics.txt').write_text('\n'.join(metrics) + '\n', encoding='utf-8')
        (staged / 'human-corrections.json').write_text(json.dumps(_CORRECTIONS, indent=2) + '\n')
        copytree(staged, output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, help='fresh child directory under target/v010/acting')
    output = parser.parse_args().output.resolve()
    if output.parent != _ROOT / 'target/v010/acting' or output.exists():
        parser.error('use a fresh child directory under target/v010/acting')
    if not all(os.environ.get(k) for k in ('TRAZEMPO_GRAPH', 'TRAZEMPO_GRAPH_FRAMES')):
        parser.error('source target/v08/env.sh to select the offline validator and renderer')
    output.parent.mkdir(exist_ok=True)
    write_proof(output, os.environ['TRAZEMPO_GRAPH'])
    print(f'Saved {output}/metrics.txt and {output}/contact-sheet.png')


if __name__ == '__main__':
    main()
