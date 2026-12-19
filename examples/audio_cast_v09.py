"""Author editable full and effects-only soundtracks for the locked v0.8.1 cast."""

from dataclasses import dataclass
from itertools import cycle
from pathlib import Path
from tempfile import TemporaryDirectory

from trazempo.audio import AudioTimeline, PreparedAudio, write_audio_project
from trazempo.audio_assets import prepare_audio_asset
from trazempo.audio_events import motion_audio_events

if __package__:
    from .cast_v07 import build as build_take
else:
    from cast_v07 import build as build_take

_REPO = Path(__file__).resolve().parents[1]
_EXPORTS = _REPO / 'exports/trazempo-v081'
_AUDIOS = _REPO / 'audios'
_FPS = 24
_TAKE_SAMPLES = 206 * 48000 // _FPS
_GAINS = {'ambience': .30, 'music': .13, 'effects': .48, 'voice': .67}


@dataclass(frozen=True)
class _Palette:
    shoe: str
    skid: str
    impact: str
    breath: str
    effort: str
    voice: str
    voice_samples: int  # 48 kHz; ends in measured silence, not at the next phrase


_CAST = {
    'short': _Palette('zapatilla', '01', '01', '03', '01', 'narrador', 290400),
    'tall': _Palette('bota_cuero', '02', '02', '02', '02', 'mujer', 283200),
    'broad': _Palette('bota_pesada', '02', '03', '01', '04', 'varon_grave', 327840),
}


def _author(body, palette, bundles, prepared):
    timeline = AudioTimeline()
    sources = {}
    for track, gain in _GAINS.items():
        timeline.add_track(track, track)
        timeline.set_track_mix(track, gain=gain)

    def asset(category, stem):
        bundle = bundles / stem
        if stem not in prepared:
            imported = prepare_audio_asset(_AUDIOS / category / f'{stem}.wav', bundle, asset_id=stem)
            prepared[stem] = PreparedAudio(imported.id, imported.prepared_sha256, imported.sample_frames)
        if stem not in sources:
            timeline.add_asset(prepared[stem])
            sources[stem] = bundle
        return stem

    # Generate the selectors from the same motion as the reference, not the
    # rendered graph's edits, camera cut, or a table of rounded exposures.
    _, take, _ = build_take(body)
    variants = cycle(('01', '02', '03', '04'))
    for event in motion_audio_events(take.motion):
        if event.kind == 'touchdown':
            sound = asset('pasos', f'paso_{palette.shoe}_{next(variants)}')
        elif event.kind == 'brake':
            sound = asset('movimiento', f'frenada_{palette.skid}')
        elif event.kind == 'punch':
            sound = asset('golpes', f'impacto_{palette.impact}')
        else:
            raise ValueError(f'unsupported cast audio event: {event.kind}')
        cue = f'sfx-{event.id}'
        timeline.add_binding(cue, 'effects', sound, motion_id=body, event=event)
        timeline.set_binding_fades(cue, fade_in=48, fade_out=576)

    def clip(cue, track, category, stem, *, frame, fades, samples=None):
        timeline.add_clip(cue, track, asset(category, stem), frame=frame, fps=_FPS, source_end=samples)
        timeline.set_clip_fades(cue, fade_in=fades[0], fade_out=fades[1])

    clip('ambience', 'ambience', 'ambiente', 'ambiente_exterior_02', frame=0,
         fades=(7680, 24000), samples=_TAKE_SAMPLES)
    clip('music', 'music', 'musica', 'musica_cinematografica', frame=0,
         fades=(12000, 31200), samples=_TAKE_SAMPLES)
    clip('narration', 'voice', 'narracion', f'narracion_prueba_{palette.voice}', frame=6,
         fades=(288, 720), samples=palette.voice_samples)
    clip('breathing', 'effects', 'personajes', f'respiracion_{palette.breath}', frame=122,
         fades=(1200, 3840), samples=40800)
    clip('effort', 'effects', 'personajes', f'esfuerzo_{palette.effort}', frame=145,
         fades=(300, 1584))
    return timeline, sources


def build_cast(root: Path) -> Path:
    """Write six projects into an existing empty scratch directory; return its absolute path."""
    root = Path(root)
    if root.is_symlink():
        raise ValueError('cast output must be a real directory')
    root = root.resolve(strict=True)
    if any(root.is_relative_to(source.resolve()) for source in (_EXPORTS, _AUDIOS)):
        raise ValueError('cast output must be outside the source exports and audio library')
    if any(root.iterdir()):
        raise ValueError('cast output directory must be empty')

    with TemporaryDirectory(prefix='trazempo-cast-audio-') as scratch:
        prepared = {}
        for body, palette in _CAST.items():
            timeline, sources = _author(body, palette, Path(scratch), prepared)
            source = _EXPORTS / body / 'effects/project'
            full = root / body / 'full/project'
            effects = root / body / 'effects/project'
            full.parent.mkdir(parents=True)
            write_audio_project(source, full, timeline=timeline, prepared_from=sources)

            for track in ('music', 'voice'):
                timeline.set_track_mix(track, mute=True)
            effects.parent.mkdir()
            write_audio_project(full, effects, timeline=timeline)
    return root
