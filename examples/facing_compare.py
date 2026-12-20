"""Compare two finished local cuts, original on the left, retake on the right."""
import argparse
import json
from pathlib import Path
import subprocess

# Global frame and left edge for a 960-pixel-wide detail. Keep full height:
# a face-only crop would hide the very mismatch these studies are for.
DETAILS = {'v011': ((240, 200), (355, 880)), 'v012': ((300, 590), (759, 720))}


def _video(path):
    probe = subprocess.check_output([
        'ffprobe', '-v', 'error', '-select_streams', 'v:0', '-show_entries',
        'stream=nb_frames,width,height,avg_frame_rate', '-of', 'json', path], timeout=20)
    v = json.loads(probe)['streams'][0]
    return int(v['nb_frames']), v['width'], v['height'], v['avg_frame_rate']


def compare(kind, original, retake, output):
    """Produce silent, synchronized comparisons without replacing any source."""
    count = {'v011': 600, 'v012': 1440}[kind]
    for path in (original, retake):
        if _video(path) != (count, 1920, 1080, '24/1'):
            raise ValueError(f'unexpected cut: {path}')
    output = Path(output)
    output.mkdir()
    args = ['ffmpeg', '-nostdin', '-v', 'error', '-n', '-i', original, '-i', retake]
    encode = ['-an', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '15', '-preset', 'veryfast']
    normal = output / 'normal.mp4'
    subprocess.run(args + ['-filter_complex',
                   '[0:v]scale=960:540[a];[1:v]scale=960:540[b];[a][b]hstack=2',
                   *encode, normal], check=True, timeout=180)
    if _video(normal) != (count, 1920, 540, '24/1'):
        raise ValueError('normal comparison changed timing')
    filters = []
    for index, (frame, x) in enumerate(DETAILS[kind]):
        for source in range(2):
            filters.append(f'[{source}:v]trim=start_frame={frame-36}:end_frame={frame+36},'
                           f'setpts=PTS-STARTPTS,crop=960:1080:{x}:0[c{index}{source}]')
        filters.append(f'[c{index}0][c{index}1]hstack=2[detail{index}]')
    filters.append('[detail0][detail1]concat=n=2:v=1:a=0,setpts=2*PTS')
    slow = output / 'slow.mp4'
    subprocess.run(args + ['-filter_complex', ';'.join(filters), '-r', '12', *encode, slow],
                   check=True, timeout=90)
    if _video(slow) != (144, 1920, 1080, '12/1'):
        raise ValueError('slow comparison changed frame count')
    subprocess.run(['ffmpeg', '-nostdin', '-v', 'error', '-n', '-i', slow, '-vf',
                    r'select=eq(n\,36)+eq(n\,108),scale=960:540,tile=1x2',
                    '-frames:v', '1', output / 'before-after.png'], check=True, timeout=20)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('kind', choices=DETAILS)
    for arg in ('original', 'retake', 'output'):
        parser.add_argument(arg, type=Path)
    opts = parser.parse_args()
    compare(opts.kind, opts.original, opts.retake, opts.output)
