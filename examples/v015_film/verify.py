"""Verify the frozen bundle, independently regenerated copy and native PCM evidence."""
import argparse
import json
from pathlib import Path
import wave

from .animatic import HERE, board
from .generate import digest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('project','regenerated','pcm'):
        parser.add_argument(name,type=Path)
    args = parser.parse_args()
    expected = (HERE/'freeze.json').read_bytes()
    lock = json.loads(expected)
    assert {name:digest(HERE/name) for name in lock['inputs']} == lock['inputs']
    for root in (args.project,args.regenerated):
        assert (root/'freeze.json').read_bytes() == expected
        paths = list(root.rglob('*'))
        assert not any(p.is_symlink() for p in paths)
        assert {p.relative_to(root).as_posix():digest(p) for p in paths if p.is_file() and
                p != root/'freeze.json'} == lock['files']
    seq = json.loads((args.project/'sequence.json').read_bytes())
    assert (seq['canvas'],seq['fps']) == ({'width':1920,'height':1080},24)
    assert len(seq['shots']) == len(lock['shots']) == len(board()) == 16
    cuts, frame = [], 0
    for shot, clip, panel in zip(lock['shots'],seq['shots'],board()):
        id, length = panel['id'], (panel['end']-panel['start'])*24
        assert clip == dict(id=id,project=id,in_frame=0,out_frame=length)
        assert (shot['id'],shot['start'],shot['frames'],shot['seconds']) == (id,frame,length,length//24)
        assert shot['graph'] == f'{id}/graph.json' and lock['files'][shot['graph']] == shot['sha256']
        graph = json.loads((args.project/shot['graph']).read_bytes())
        assert (graph['canvas'],graph['fps'],graph['duration']) == (seq['canvas'],24,length//24)
        if frame:
            cuts.append(frame)
        frame += length
    assert cuts == lock['cuts'] and frame == lock['frames'] == 5760
    assert len(lock['cues']) == 39 and lock['sample_frames'] == frame*2000 == 11520000
    silence = bytearray(lock['sample_frames']*4)
    until = 0
    for cue in lock['cues']:
        begin = cue['sample']*4
        with wave.open(str(args.project/cue['wav']),'rb') as wav:
            assert (wav.getframerate(),wav.getsampwidth(),wav.getnchannels(),wav.getnframes()) == (48000,2,2,cue['samples'])
            pcm = wav.readframes(wav.getnframes())
        assert begin >= until and any(pcm)
        until = begin + len(pcm)
        silence[begin:until] = pcm
    assert silence == args.pcm.read_bytes(), 'native mix differs from the frozen placements or silence'
    print(f"{len(lock['files'])+1} files byte-identical in each project; 16 shots; 15 cuts; 39 cue ranges; 11520000 exact mixed sample frames")


if __name__=='__main__':
    main()
