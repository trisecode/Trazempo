"""Build the Solstice Works cast studies, not final movie exports.

Each take contains an inspector-ready project and a native T5 probe manifest.
"""

import argparse
from dataclasses import dataclass
from functools import lru_cache, partial
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path
from shutil import copytree
from tempfile import TemporaryDirectory
from types import MappingProxyType

from trazempo.face import apply_face
from trazempo.graph import GraphError, SceneGraph
from trazempo.retarget import retarget_motion
from trazempo.rig import profile_character

if __package__:
    from .cast_v07_art import court, paint, shadow
    from .character_retarget import FPS, study_score
    from .character_rigs import CAST as T6_PROFILES
else:
    from cast_v07_art import court, paint, shadow
    from character_retarget import FPS, study_score
    from character_rigs import CAST as T6_PROFILES

WIDTH, HEIGHT = 1920, 1080
ORIGIN, FLOOR = 325, 843
# Review stills sampled on the same exposures for all three proportions.
PANELS = MappingProxyType(dict(walk=13, run=103, brake=116, squat=150, rise=170, punch=186, recover=205))


@dataclass(frozen=True)
class Cues:
    blink: int
    look: int
    effort: int
    surprise: int
    reset: int


@dataclass(frozen=True)
class Performer:
    name: str
    title: str
    ink: str
    cues: Cues
    effort: float
    surprise: float
    gaze: float


CAST = MappingProxyType({
    'short': Performer('Pip', 'SPARK RUNNER', 'f28a6d', Cues(18, 45, 92, 111, 193), .58, 1., 1.),
    'tall': Performer('Vela', 'SUN DIALER', 'd2b8e9', Cues(23, 51, 100, 115, 195), .41, .82, .75),
    'broad': Performer('Oro', 'KILN KEEPER', 'efb16d', Cues(15, 57, 97, 118, 198), .68, .93, .64),
})
BODIES = tuple(CAST)


def _perform(actor, performer):
    c = performer.cues
    pull = 179  # punch anticipation, not the contact exposure

    def keys(*pairs):
        return [(frame/FPS, v) for frame, v in pairs]

    apply_face(actor,
               eye=keys((0, 1), (c.blink-3, 1), (c.blink-1, 0), (c.blink, 0), (c.blink+4, 1),
                        (c.reset-2, 1), (c.reset, 0), (c.reset+3, 1)),
               gaze=keys((0, (0, 0)), (c.look-5, (0, 0)), (c.look, (performer.gaze, -.8)),
                         (c.look+6, (0, 0)), (c.effort, (.45, .2)), (c.surprise, (performer.gaze, -1)),
                         (c.surprise+10, (0, .55)), (142, (.15, 1)), (156, (0, 0)), (178, (.75, 0)),
                         (188, (.55, -.3)), (205, (0, 0))),
               brow=keys((0, 0), (c.look, .25), (c.look+8, 0), (c.effort-10, 0), (c.effort, -1),
                         (c.surprise-4, -.58), (c.surprise, 1), (c.surprise+12, 0), (148, -.4),
                         (168, 0), (pull-4, 0), (pull, -.9), (188, -.56), (c.reset, .16), (205, 0)),
               mouth=keys((0, 0), (c.effort-8, 0), (c.effort, performer.effort),
                          (c.surprise-4, performer.effort*.65), (c.surprise, performer.surprise),
                          (c.surprise+12, 0), (148, .23), (165, 0), (pull-4, 0),
                          (pull, performer.effort+.11), (188, .18), (c.reset, 0)))


def stage_only():
    """Return a clean court plate, with the same canvas and clock as a take."""
    scene = SceneGraph(WIDTH, HEIGHT, duration=study_score().duration, fps=FPS)
    court(scene, FLOOR)
    return scene


def build(body, *, animated=True):
    """Return (SceneGraph, T6 RetargetedMotion, CharacterInstance) for one body.

    ``animated=False`` disables only T7 face acting; the body retains all
    motion and contacts. The court differs from the T6 study by translation,
    not scaling. The same contact landmarks are measured in court pixels.
    """
    if body not in CAST:
        raise ValueError(f'unknown cast body: {body}')
    performer = CAST[body]
    who = performer.name.lower()
    proportions = next(p for name, _, p in T6_PROFILES if name == body)
    result = retarget_motion(study_score(), proportions, origin_x=ORIGIN, floor_y=FLOOR)
    scene = stage_only()
    shadow(scene, result.motion, FLOOR, proportions.torso_width)
    actor = profile_character(proportions, paint=partial(paint, who=who, rear_arm=True)).instantiate(scene, who)
    result.apply(actor)
    if animated:
        _perform(actor, performer)
    return scene, result, actor


@lru_cache(maxsize=1)
def _court_manifest_writer():
    # As in the T6 proof, load by path: character_motion.py owns the import name.
    # This private module copy lets the shared T5 writer declare the court floor
    # without mutating the T5 study or changing its native, positional TSV schema.
    source = Path(__file__).with_name('character_motion') / 'prove.py'
    spec = spec_from_file_location('solstice_t5_manifest', source)
    module = module_from_spec(spec)
    spec.loader.exec_module(module)
    module.FLOOR = FLOOR
    return module.write_manifest


def write_probe_manifest(path, motion, actor):
    """Write this court take's native T5 TSV manifest to ``path``.

    Like the T6 studies, there are no `compare` rows: T5's retime check
    assumes the reference shares both proportions and the ground plane.
    """
    _court_manifest_writer()(Path(path), motion, actor, motion, 'default')


def write_studies(output, *, validator):
    """Validate three new project directories before publishing the study set."""
    output = Path(output)
    if output.exists() or output.is_symlink():
        raise FileExistsError(f'output already exists: {output}')
    with TemporaryDirectory(prefix='solstice-cast-') as scratch:
        staged = Path(scratch) / 'studies'
        for body in BODIES:
            take = staged / body
            take.mkdir(parents=True)
            scene, result, actor = build(body)
            scene.save(take / 'project', validator=validator)
            write_probe_manifest(take / 'contacts.tsv', result.motion, actor)
        copytree(staged, output)
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('output', type=Path, help='new directory for short, tall and broad takes')
    parser.add_argument('--validator', type=Path, required=True, help='prebuilt validate_graph executable')
    args = parser.parse_args()
    try:
        write_studies(args.output, validator=args.validator)
    except (GraphError, OSError, ValueError) as error:
        parser.exit(1, f'error: {error}\n')
    print(f'Saved {len(BODIES)} cast studies ({round(study_score().duration*FPS)} frames each at 1080p24).')


if __name__ == '__main__':
    main()
