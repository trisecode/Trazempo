"""Build the timed, silent storyboard for The Last Lantern (open in a browser)."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).parent


def board():
    panels, start = [], 0
    for line in (HERE/'board.txt').read_text(encoding='utf-8').splitlines():
        id, seconds, lens, action, drawing, cues = line.split('|')
        end = start + int(seconds)
        marks = [(int(t), name) for t, name in (mark.split(':') for mark in cues.split())]
        panels.append(dict(id=id, start=start, end=end, lens=lens, action=action, drawing=drawing, marks=marks))
        start = end
    return panels


PAGE = '''<!doctype html><html lang="en"><meta charset="utf-8"><title>The Last Lantern · Animatic</title>
<style>body{margin:3vh auto;width:min(90vw,960px);background:#132835;color:#f4dbb2;font:20px system-ui}
svg{width:100%;background:#293e47} input{width:75%} button{font:inherit} p{margin:.5em 0} small{color:#a9c6c7}</style>
<h1>The Last Lantern <small>· silent animatic</small></h1>
<svg viewBox="0 0 128 88" aria-label="Storyboard drawing"><path id="ink" stroke="#f4dbb2" stroke-width="1.3" fill="none"/></svg>
<p><button id="play">Play</button> <input id="scrub" aria-label="Time" type="range" min="0" max="240" step="0.01" value="0"></p>
<p id="slate"></p><p id="action"></p><small id="marks"></small>
<script id="board" type="application/json">BOARD_DATA</script>
<script>
const $ = id => document.getElementById(id), panels = JSON.parse($('board').textContent);
const time = s => `${Math.floor(s/60)}:${String(Math.floor(s%60)).padStart(2,'0')}`;
let pos = 0, anchor = null;
function draw() {
  let i = panels.findIndex(p => pos < p.end); if(i < 0) i = panels.length-1;
  const p = panels[i]; $('ink').setAttribute('d',p.drawing); $('scrub').value=pos;
  $('slate').textContent=`${time(pos)} / 4:00 · ${i+1}/16 · ${p.lens}`; $('action').textContent=p.action;
  $('marks').textContent=p.marks.map(([s,m]) => `${time(p.start+s)} ${m}`).join(' · ');
}
function tick(now) {
  if(anchor === null) return; pos=Math.min(240,(now-anchor)/1000); draw();
  if(pos===240){anchor=null; $('play').textContent='Play';} else requestAnimationFrame(tick);
}
$('scrub').oninput=()=>{pos=+$('scrub').value; if(anchor!==null) anchor=performance.now()-1000*pos; draw();};
$('play').onclick=()=>{
  if(anchor!==null){anchor=null; $('play').textContent='Play'; return;}
  if(pos===240) pos=0; anchor=performance.now()-1000*pos; $('play').textContent='Pause'; requestAnimationFrame(tick);
};
draw();
</script></html>
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, help='fresh HTML file')
    args = parser.parse_args()
    panels = board()
    document = PAGE.replace('BOARD_DATA', json.dumps(panels).replace('<', '\\u003c'))
    try:
        with args.output.open('x', encoding='utf-8') as output:
            output.write(document)
    except FileExistsError:
        print('error: output already exists', file=sys.stderr)
        return 1
    print(f"{panels[-1]['end']} s; {len(panels)} panels")
    return 0


if __name__ == '__main__':
    sys.exit(main())
