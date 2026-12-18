# The Solstice Works · cast studies

Three workers on the same sun-kiln roof, dressed to read in silhouette:

| Take | Character | Design | Face performance |
| --- | --- | --- | --- |
| `short` | **Pip, spark runner** | Swept copper quiff, vermilion utility romper, teal trousers and low spring shoes | Quick glance and a wide brake reaction |
| `tall` | **Vela, sun dialer** | Silver braided crown, indigo cutaway tunic, lavender sleeves and high riding boots | Measured glance, later effort and a smaller reaction |
| `broad` | **Oro, kiln keeper** | Squared brush cut and beard, bronze apron, broad wrapped forearms and steel toes | Low brow under effort, then a delayed, larger reaction |

The studies use T6's two walk cycles and 36-frame run; all seven actions, two flights, and 37 contact intervals remain on the same clock. The court translates the T6 origin by `(+145, +218)` pixels without scaling the actors or retiming the score. Body controllers retain their T3 names, hierarchy and socket types; instance roots are `pip`, `vela` and `oro`. For an angle or continuity review, inspect the full take as well as the selected stills. This is an art handoff, not a final media export or anatomy approval.

## Arm depth and editing

The cast build opts into a v3 visual branch behind both leg-and-boot subtrees, the seat and the torso. The entire far sleeve and glove use that branch. The near sleeve and glove keep their original mount in front of the legs and torso costume.

The four `rear_*` nodes use the optional v3 `visual_link` field to follow `torso`, `far_shoulder`, `far_arm` and `far_hand`. Edit those original controls, not the visual nodes. The rear art uses their local motion and adjustments, including the original arm's solved elbow and wrist, while keeping its own draw order. There is no Python resync step: the native sampler resolves the links every time it previews or renders, including when loading saved adjustments.

Older depth projects still contain independent copies of the motion. Generate a new study and open it with a viewer built with visual link support; existing exports are left unchanged.

## Build and inspect

```sh
PYTHONPATH=sdk/python:examples python3 -B examples/cast_v07.py target/v07/cast/studies \
  --validator target/debug/examples/validate_graph
PYTHONPATH=sdk/python:examples python3 -B examples/cast_v07/prove.py \
  target/v07/cast/studies target/v07/cast/proof.png target/v07/cast/render-metrics.json \
  --renderer apps/viewer/target/debug/graph-frames --validator target/debug/examples/validate_graph
```

Use new output paths when regenerating, and use the fresh `studies/<body>/project` directories for the next media export. Existing projects and exports are not updated in place. Each `studies/<body>/project/graph.json` is editable. `studies/<body>/contacts.tsv` is the unchanged T5 TSV format, with the court floor and this take's world-space points. For a compiled `examples/character_motion/probe.rs`, pass the same take as both `PROJECT` and `DEFAULT_PROJECT` (there are no retime-comparison rows):

```sh
for body in short tall broad; do
  take="target/v07/cast/studies/$body"
  "$PROBE" "$take/project" "$take/contacts.tsv" "$take/project" || break
done
```

The proof shows one full native run exposure per cast member, seven synchronized and equally scaled body crops per member, and four independently cued feature close-ups per member. The proof harness compares every native exposure against a clean court plate; the reported camera margin includes the moving ground wash. Capture/scan time is not viewer playback FPS.

## Python integration

With `PYTHONPATH=sdk/python:examples`, import `cast_v07`. Call `build(body, animated=True)` with `short`, `tall` or `broad` to get `(scene, retarget_result, actor)`. Set `animated=False` for the same scene and body with neutral features. Use `stage_only()` for the clean plate, `write_probe_manifest(path, retarget_result.motion, actor)` for native contact QA, or `write_studies(output, validator=...)` for the complete editable handoff. `PANELS` maps common actions to proof exposures. The prior exports and score are unchanged.
