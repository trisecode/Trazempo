"""Publish a fresh, portable editor sequence of The Last Lantern."""
import argparse
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
from struct import pack_into
import sys
from tempfile import TemporaryDirectory
import wave

from trazempo import _publish_project  # SDK exclusive directory publication
from trazempo.audio import AudioTimeline, PreparedAudio
from trazempo.sequence import Sequence
from trazempo.sequence_audio import save_global_audio

from .animatic import HERE, board
from .picture import FPS, H, W, build

RATE = 48000
SAMPLES_PER_FRAME = RATE // FPS
# Hz by event order: repeated pitches answer across different distances. Zero is Foley.
SCORE = (
    (65,0), (0,0,294), (196,247), (0,0), (82,0,0), (294,0), (0,330), (0,0,0),
    (294,0,0), (0,392), (0,494), (392,0,165), (110,523), (0,196), (294,392,494,247), (294,165),
)


def sound(hz, event, seed):
    """Integer phase, tapered brass calls or noisy mechanics; no media inputs."""
    n = RATE * (72 if hz else 19) // 48
    if event in ('gale','sail-fills','eddy'):
        n = RATE * 2
    pcm = bytearray(4*n)
    phase = 0
    for i in range(n):
        seed = (1664525*seed + 1013904223) & 0xffffffff
        phase = (phase+(hz or (104-60*i//n))*65536//RATE) & 65535
        body = 16384-abs(32768-phase)
        partial = 8192-abs(16384-(phase & 32767))
        noise = (seed >> 17)-16384
        value = (body+partial//3) if hz else (noise+body)//2
        envelope = min(1024, (i+1)*1024//(720 if hz else 144), (n-i)*1024//(n//2))
        level = value*envelope//(3072 if hz else 2360)
        pan = 280 if 'far' in event else (160 if hz else -160)
        pack_into('<hh',pcm,i*4,level*(1024-pan)//1024,level*(1024+pan)//1024)
    out = BytesIO()
    with wave.open(out,'wb') as wav:
        wav.setparams((2,2,RATE,n,'NONE','not compressed'))
        wav.writeframes(pcm)
    return out.getvalue(), n


def digest(file):
    return sha256(file.read_bytes()).hexdigest()


def populate(project, bundle, validator):
    sequence, audio = Sequence(W,H,FPS), AudioTimeline()
    audio.add_track('signals','music')
    audio.add_track('mechanics','effects')
    (bundle/'audio-assets').mkdir(parents=True)
    shots, cues = [], []
    for panel, pitches in zip(board(), SCORE):
        id = panel['id']
        first, last = panel['start']*FPS, panel['end']*FPS
        graph_path = f'{id}/graph.json'
        build(panel).save(project/id, validator=validator)
        sequence.add_shot(id,id,0,last-first)
        shots.append(dict(id=id, start=first, frames=last-first, seconds=panel['end']-panel['start'],
                          graph=graph_path, sha256=digest(project/graph_path)))
        if len(pitches) != len(panel['marks']):
            raise ValueError(f'{id}: every cue needs a sound')
        for (offset, event), hz in zip(panel['marks'],pitches):
            frame, name = offset*FPS, f'{id}-{event}'
            sample = (first+frame)*SAMPLES_PER_FRAME
            data,n = sound(hz,event,sample+1)
            if offset < 0 or sample+n > last*SAMPLES_PER_FRAME:
                raise ValueError(f'{id}: cue extends outside its shot')
            asset = PreparedAudio(name,sha256(data).hexdigest(),n)
            (bundle/asset.prepared_path).write_bytes(data)
            audio.add_asset(asset)
            audio.add_clip(name,'signals' if hz else 'mechanics',name,frame=first+frame,fps=FPS)
            cues.append(dict(id=name, shot=id, frame=frame, sample=sample, samples=n, wav=asset.prepared_path))
    if (sequence.frame_count, len(shots), len(cues)) != (5760,16,39):
        raise ValueError('film clock or board count changed')
    sequence.save(project,validator=validator)
    save_global_audio(project,audio,prepared_from={cue['id']:bundle for cue in cues})
    if Sequence.open(project,validator=validator).snapshot() != sequence.snapshot():
        raise ValueError('sequence changed after reopening')
    files = {p.relative_to(project).as_posix():digest(p) for p in sorted(project.rglob('*')) if p.is_file()}
    inputs = {name:digest(HERE/name) for name in ('animatic.py','board.txt','script.md','generate.py','picture.py')}
    header = dict(version=1, title='The Last Lantern', canvas=[W,H], fps=FPS, frames=5760,
                  sample_rate=RATE, sample_frames=5760*SAMPLES_PER_FRAME, inputs=inputs, files=files,
                  cuts=[s['start'] for s in shots[1:]])
    # One row per shot and cue for a human-diffable lock, and one digest per file.
    lines = json.dumps(header,indent=2,sort_keys=True).rstrip().removesuffix('\n}')
    for key, rows in [('shots',shots),('cues',cues)]:
        lines += f',\n  "{key}": [\n' + ',\n'.join('    '+json.dumps(row) for row in rows) + '\n  ]'
    (project/'freeze.json').write_text(lines+'\n}\n',encoding='utf-8')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--validator',type=Path,required=True,help='path to the native validate_graph executable')
    parser.add_argument('output',type=Path,help='fresh project directory in an existing parent')
    args = parser.parse_args()
    dest = args.output.absolute()
    try:
        if os.path.lexists(dest):
            raise FileExistsError(dest)
        if not args.validator.is_file() or not os.access(args.validator,os.X_OK):
            print('error: validator is not executable',file=sys.stderr)
            return 1
        with TemporaryDirectory(prefix='.lantern-',dir=dest.parent) as scratch:
            project, bundle = Path(scratch)/'film', Path(scratch)/'synthesis'
            project.mkdir()
            populate(project,bundle,args.validator)
            _publish_project(project,dest)
    except FileExistsError:
        print('error: output already exists',file=sys.stderr)
        return 1
    print('5760 frames; 16 shots; 15 cuts; 39 cues')
    return 0


if __name__=='__main__':
    sys.exit(main())
