# Trazempo v0.14 · Referencia antes de editar (T1 / S1)

La autoridad es el [montaje cartoon A6](../../exports/trazempo-a6.pP67tDe3/film/resultado/proyecto/sequence.json). Después de `arrival` / `shot01` (192 cuadros), monta `welcome` desde `shot02`, trim local `[0,240)`, global `[192,432)` (8–18 s, 24 fps, 1920×1080). El siguiente plano es `corridor` / `shot03`. Numeración desde cero: en `welcome`, `global = 192 + local`. Para modificar el plano en otra tarea, duplicar **todo** `film/resultado/proyecto` en un directorio nuevo; no editar el export ni el control v0.13.

## Mano, dibujo y términos de comparación

- **Vela** (`vela`, orientada hacia la izquierda), mano **`near`**: `vela--near_hand`, socket `wrist` bajo `vela--near_arm`. `near` es el rol del rig, no una inferencia anatómica. `vela--near_palm` es un marcador sin dibujo. Pip conserva sus contactos `carry-near`/`carry-far` con `parcel-box` durante el plano y sirve como otro actor de referencia.
- El dibujo visible está embebido en [`shot02/graph.json`](../../exports/trazempo-a6.pP67tDe3/film/resultado/proyecto/shot02/graph.json): cuatro paths hijos de la muñeca (`vela--near_hand-` + `fist`, `knuckles`, `cuff`, `cuff-seam`, en ese orden). El contorno y la pintura corresponden a `_fist` en [`examples/cast_v07_art.py`](../../examples/cast_v07_art.py); `fit_hands` en [`examples/objects_hands.py`](../../examples/objects_hands.py) explica los canales de cierre. En este grafo el puño y los nudillos animan `scale` y `x`, el puño de la manga y su costura animan `x`, y la muñeca anima `rotation`. **No** son sustituciones SVG ni el juego de exposiciones `a3-hand-*` de `examples/vela_cartoon.py`. [`film.py`](../../exports/trazempo-a6.pP67tDe3/film/film.py) conserva el grafo y el sidecar de 02 del control A6 `controls/v013/cartoon/project` byte a byte.

| Hito | Cuadro local | Cuadro global | Evidencia |
|---|---:|---:|---|
| Agarre | 39 | 231 | `door-handle.t0 = 1.625 s` local |
| Antes de editar, durante el agarre | 59 | 251 | PNG original completo, con Vela, la puerta y Pip |
| Suelta | 80 | 272 | `door-handle.t1 = 80/24 s` local; la puerta llega a −14° |

El [sidecar de contactos](../../exports/trazempo-a6.pP67tDe3/film/resultado/proyecto/shot02/contacts.json) declara `vela / near → front-door-door / handle`, offset `[0,0]`. Conservar los dos hitos declarados, no deducirlos del primer cambio del dibujo: en el grafo el puño ya llega a escala `0.75` y `x = −20.25` alrededor de local f38, conserva esos valores hasta f80 y vuelve a `1 / 0` en f85. Para comparar los bordes, mirar locales f38–40 y f79–81 en `film/resultado/fotogramas/plano-02/` con sus nombres **globales** (`f0230`–`f0232`, `f0271`–`f0273`). Los hitos son datos del sidecar y del grafo, no mediciones nuevas de colisión o distancia de contacto.

![Antes de editar: welcome, f0251 global; Vela sostiene la puerta y Pip lleva la caja.](v014-baseline.png)

`v014-baseline.png` es una copia sin recorte de `film/resultado/fotogramas/plano-02/f0251.png` (608 298 bytes; SHA-256 `e6895ba8016f8d418dc2a4ba1fd741ddec5f83329c427bcaa85e61043a6e3d0a`). Usar el PNG para comparar RGB, no el MP4 convertido a YUV 4:2:0.

## Audio y reloj

El MP4 A6 tiene **una pista de video y ninguna de audio**. El proyecto A6 no tiene `audio.json`. `caption-vela` sí está en el grafo: «¡Pip! Pasá, te estábamos esperando.», visible en locales `[96,179)` / globales `[288,371)`; la clave de salida cae en local f178.44, entre exposiciones.

Referencia de sincronía **solo como metadatos**, no como pista de A6: [`v0.13/cartoon/project/shot02/audio.json`](../../exports/trazempo-v013/cartoon/project/shot02/audio.json), identificado por `controls/source-map.json`. A 48 kHz son 2 000 muestras por cuadro; no se abrieron los medios de audio. Conservar estas relaciones en una futura edición:

| Cue | Muestras locales `[inicio, fin)` | Cuadros locales `[inicio, fin)` |
|---|---:|---:|
| `latch` | `[78000,89040)` | `[39,44.52)` — empieza al agarre |
| `opening-hinge` | `[88000,160000)` | `[44,80)` — termina en la suelta |
| `door-stop` | `[160000,172960)` | `[80,86.48)` — empieza en la suelta |
| `line-02-vela` | `[192000,339600)` | `[96,169.8)` — global `[288,361.8)` |

La voz y el subtítulo empiezan juntos según los metadatos, pero no terminan juntos. El MP4 silencioso no permite certificar mezcla, sincronía audible ni fonemas.

## Repetición local

Desde la raíz, con Python, FFmpeg/ffprobe y los binarios nativos existentes. La comprobación no regenera el export: crea trims de una exposición en un temporal del sistema, copiados de los proyectos que resuelve la secuencia real, y los contrasta con los PNG y el MP4 ya guardados. Para reponer la lámina si falta, copiar `exports/trazempo-a6.pP67tDe3/film/resultado/fotogramas/plano-02/f0251.png` a `docs/studio/v014-baseline.png` sin transformar.

```sh
python3 -B - <<'PY'
from fractions import Fraction
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess as sp
import tempfile

base = Path('exports/trazempo-a6.pP67tDe3')
out = base / 'film/resultado'
project = out / 'proyecto'
native = Path('apps/viewer/target/release/sequence-check').resolve()
validator = Path('target/debug/examples/validate_graph')
load = lambda p: json.loads(p.read_bytes())
digest = lambda b: sha256(b).hexdigest()
seq, plan, evidence = [load(p) for p in (project/'sequence.json', out/'plan.json', out/'evidencia.json')]
fps = seq['fps']
assert (fps, seq['canvas']) == (24, dict(width=1920, height=1080))
starts = [0]
for shot in seq['shots']:
    starts.append(starts[-1] + shot['out_frame'] - shot['in_frame'])
assert starts == plan['inicio_y_fin'] == [0, 192, 432, 672, 960, 1200, 1440]
prev, welcome, following = seq['shots'][:3]
assert (prev['id'], prev['project'], following['id'], following['project']) == ('arrival', 'shot01', 'corridor', 'shot03')
assert welcome == dict(id='welcome', project='shot02', in_frame=0, out_frame=240)
shot02 = project/welcome['project']
control = base/'controls/v013/cartoon/project'
assert plan['origen_grafos']['shot02'] == 'controls/v013/cartoon/project/shot02/graph.json'
for rel in ('sequence.json', 'shot02/graph.json', 'shot02/contacts.json'):
    data = (project/rel).read_bytes()
    assert data == (control/rel).read_bytes() and digest(data) == plan['sha256_proyecto'][rel]
for binary in (native.relative_to(Path.cwd()), validator):
    assert digest(binary.read_bytes()) == plan['sha256_binarios'][binary.as_posix()]
sp.run([validator, shot02], check=True)
print('Montaje: welcome/shot02 global [192,432); fuentes idénticas; validate_graph OK')

graph = load(shot02/'graph.json')
assert (graph['fps'], graph['duration']) == (fps, 10)
n = {node['id']: node for node in graph['nodes']}
assert n['vela']['facing'] == dict(initial='left', turns=[])
hand = 'vela--near_hand'
assert (n[hand]['parent'], n[hand]['socket']) == ('vela--near_arm', 'wrist')
assert 'rotation' in n[hand]['motion'] and 'shape' not in n['vela--near_palm']
assert not any(key.startswith('a3-hand-') for key in n)
for i, part in enumerate(('fist', 'knuckles', 'cuff', 'cuff-seam')):
    node = n[f'{hand}-{part}']
    assert (node['parent'], node['order'], node['shape']['geometry']['kind']) == (hand, i, 'path')
    assert set(node['motion']) == ({'x', 'scale'} if i < 2 else {'x'})
fist = n[hand+'-fist']
assert fist['shape']['fill'] == [102,70,95,255]
assert fist['shape']['geometry']['commands'][2] == dict(op='quad_to', to=[24,-16], control=[13,-17])
for channel, values in [('scale', [0.75, 0.75, 1]), ('x', [-20.25, -20.25, 0])]:
    keys = {round(t*240, 6): v for t, v, curve in fist['motion'][channel] if curve == 'linear'}
    assert [keys[f] for f in (38,80,85)] == values
contacts = {c['id']: c for c in load(shot02/'contacts.json')['contacts']}
c = contacts['door-handle']
assert (c['actor_id'], c['hand'], c['prop_id'], c['grip'], c['offset']) == ('vela','near','front-door-door','handle',[0,0])
assert (c['t0']*fps, c['t1']*fps) == (39,80)
assert n['front-door-door-handle']['parent'] == c['prop_id']
assert n[c['prop_id']]['motion']['rotation'][80][1] == -14
for side in ('near','far'):
    c = contacts['carry-'+side]
    assert (c['actor_id'], c['hand'], c['prop_id'], c['t0'], c['t1']) == ('pip',side,'parcel-box',0,10)
print('Dibujo: 4 paths; agarre f39 / suelta f80; contactos de Pip intactos')

assert not list(project.glob('**/audio.json'))
source_map = load(base/'controls/source-map.json')
cartoon, = (p for p in source_map['projects'] if p['style'] == 'cartoon')
metadata, = (s for s in cartoon['shots'] if s['id'] == 'welcome')
cue_path = Path('exports/trazempo-v013/cartoon/project/shot02/audio.json')
assert metadata['cue_metadata'] == cue_path.as_posix()
cue_data = cue_path.read_bytes()
assert digest(cue_data) == metadata['cue_metadata_sha256']
audio = json.loads(cue_data)
assert audio['sample_rate'] == 48000
clips = {c['id']: (c['start'], c['start']+c['source_end']-c['source_start']) for c in audio['clips']}
assert [clips[c] for c in ('latch','opening-hinge','door-stop','line-02-vela')] == [(78000,89040),(88000,160000),(160000,172960),(192000,339600)]
assert n['caption-vela']['motion']['y'] == [[0,1200,'hold'],[0.4,982,'hold'],[0.7435,1200,'hold']]
assert plan['subtitulos'][0]['global_frames_exclusive'] == [288,371]
assert plan['subtitulos'][0]['text'] == n['caption-vela-type']['shape']['geometry']['text'] == '¡Pip! Pasá, te estábamos esperando.'
mp4 = out/'Trazempo-A6-cartoon.mp4'
probe = json.loads(sp.check_output(['ffprobe','-v','error','-show_streams','-show_packets',
    '-show_entries','stream=codec_type,codec_name,width,height,avg_frame_rate,time_base,nb_frames:packet=pts,duration',
    '-of','json',mp4]))
stream, = probe['streams']
assert (stream['codec_type'], stream['codec_name'], stream['width'], stream['height'], stream['avg_frame_rate']) == ('video','h264',1920,1080,'24/1')
unit = Fraction(stream['time_base'])
assert int(stream['nb_frames']) == len(probe['packets']) == starts[-1]
assert sorted(p['pts']*unit for p in probe['packets']) == [Fraction(f,fps) for f in range(starts[-1])]
assert all(p['duration']*unit == Fraction(1,fps) for p in probe['packets'])
print('MP4: 1 pista de video, 0 audio; 1440 PTS y duraciones a 24 fps; 4 cues de referencia, solo metadatos')

frames = [191,192,230,231,232,251,271,272,273,287,288,370,371,431,432]
rows = [evidence['cuadros'][f] for f in frames]
size = 1920*1080*4
with tempfile.TemporaryDirectory(prefix='trazempo-v014-') as tmp:
    scratch = Path(tmp)
    for f, row in zip(frames, rows):
        i = next(i for i, stop in enumerate(starts[1:]) if f < stop)
        shot = seq['shots'][i]
        local = shot['in_frame'] + f - starts[i]
        name = shot['project']
        assert (row['f'], row['local'], row['plano']) == (f, local, name[-2:])
        (scratch/name).mkdir(exist_ok=True)
        for filename in ('graph.json','contacts.json'):
            src = project/name/filename
            if src.is_file():
                shutil.copyfile(src, scratch/name/filename)
    trims = [dict(id=f'exposure{f}', project=f'shot'+r['plano'], in_frame=r['local'], out_frame=r['local']+1)
             for f, r in zip(frames, rows)]
    (scratch/'sequence.json').write_text(json.dumps(dict(seq, shots=trims)))
    result = sp.run([native, scratch, 'check'], capture_output=True, check=True)
    assert result.stderr.startswith(f'{len(frames)} frames, median '.encode()), result.stderr
    assert len(result.stdout) == len(frames)*size
    for i, row in enumerate(rows):
        rgba = result.stdout[i*size:(i+1)*size]
        rgb = bytearray(size//4*3)
        for c in range(3):
            rgb[c::3] = rgba[c::4]
        png_file = out/row['png']
        assert digest(png_file.read_bytes()) == row['sha256_png']
        png = sp.check_output(['ffmpeg','-v','error','-nostdin','-i',png_file,
            '-pix_fmt','rgb24','-c:v','rawvideo','-threads:v','1','-f','rawvideo','-'])
        assert png == rgb and digest(png) == row['sha256_rgb_nativo_y_png'], row['png']
select = 'select=' + '+'.join(f'eq(n\\,{f})' for f in frames)
checks = sp.check_output(['ffmpeg','-v','error','-nostdin','-i',mp4,'-vf',select,
    '-frames:v',str(len(frames)),'-fps_mode','passthrough','-pix_fmt','yuv420p','-c:v','rawvideo',
    '-threads:v','1','-f','framehash','-hash','sha256','-'], text=True)
assert [line.rsplit(',',1)[-1].strip() for line in checks.splitlines() if not line.startswith('#')] == [
    row['sha256_yuv420p_decodificado'] for row in rows]
still = Path('docs/studio/v014-baseline.png').read_bytes()
assert len(still) == 608298 and still == (out/'fotogramas/plano-02/f0251.png').read_bytes()
assert digest(still) == 'e6895ba8016f8d418dc2a4ba1fd741ddec5f83329c427bcaa85e61043a6e3d0a'
print('15/15 muestras: PNG RGB = nativo, MP4 YUV = evidencia; lámina f0251 byte a byte')
PY
```
