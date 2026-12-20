---
title: Trazempo Studio — session handoff
owner: TBD
sources:
  - odd/tasks/trazempo-styles-v013.md
  - docs/styles.md
verified: a6076c5
status: current
---
# Resume Trazempo Studio

**Development paused for art review.** The 28 research tasks produced a diagnosis, not new drawings, engine features or audience results. The recommended first decision is whether to commission a controlled Vela drawing study. Do not start v0.14, install tools or regenerate the film from this document.

| Question | Read |
|---|---|
| What should happen next? | [Roadmap, dependencies and exit criteria](roadmap.md) |
| Which parts of the motor need to change? | [Current contracts and proposed changes](engine.md) |
| Why change them? | [Evidence, 21 PDFs and external references](research.md) |
| What would prove an improvement? | [Test cards, blind protocol and report template](tests.md) |
| How do I open or export a project after approval? | [Viewer instructions](../../apps/viewer/README.md) |

## Where we stopped

Baseline: `feat/trazempo-pose` at `a6076c5` before this documentation. Rust evaluates motion; Python authors scenes; the desktop viewer edits and renders. Target environment used for previous validation: macOS Apple Silicon, local Cargo/Skia caches. Do not assume the same caches or local media exist elsewhere.

- [v0.7 cast](../characters-v07.md), [camera](../camera-v08.md), [footwear](../footwear-v081.md), [audio](../audio-v09.md), [dialogue](../dialogue.md), [objects](../objects-v011.md), [sequence](../sequence.md) and [facing](../facing.md) are existing foundations, not backlog items.
- v0.12.1 `521a21c`: whole-body turn, bilateral motion and contacts. Subsequent accepted Vela fixes are **local**: `examples/vela_door.py` and `examples/test_vela_door.py` were untracked. A checkout alone is insufficient to reproduce them. Preserve them; reconcile provenance before any future commit.
- [v0.13 record, especially L9–L11](../../odd/tasks/trazempo-styles-v013.md): 8/9 verified. T7 selection fix `4419c71` passed eight local checks. Independent recheck logs were lost (ENOENT). This is missing evidence, not a proven remaining fault. Keep T7 open until a separate independent verdict is archived.

## First five minutes in another session

Run from the repository root, read-only:

```sh
git status --short --branch
git log -1 --oneline
git diff --stat a6076c5 HEAD -- docs examples sdk/python crates apps/viewer
for p in examples/vela_door.py examples/test_vela_door.py learn_draw exports/trazempo-vela-hands/v012/project/shot02/graph.json exports/trazempo-v013/comparison/wave.png; do
  test -e "$p" || printf 'Missing local input: %s\n' "$p"
done
```

If the base is absent, recover the matching history before relying on the diff. Inspect uncommitted changes separately. Missing references mean **blocked for that comparison**: request local copies; never silently substitute the old door take. `target/` is disposable, not the archive.

| Local input (not distributed) | Use |
|---|---|
| `exports/trazempo-vela-hands/{v011,v012}/` | Corrected left-facing entrance; retain the right-facing corridor as a control |
| `exports/trazempo-v0121/turn/project/` | 96-frame turn, not evidence of a back view |
| `exports/trazempo-v013/comparison/{cast,turn,wave,world}.png` | Existing sheets; last world row mixes treatments |
| `exports/trazempo-v013/{cartoon,anime,minimal}/project/` | Six-shot editable film; keep sequence, audio, contacts, dialogue and shots together |
| `exports/trazempo-v013/SHA256SUMS` | Check locally from that directory with `shasum -a 256 -c SHA256SUMS`; missing or changed files invalidate that baseline |

Never overwrite exports, upload PDFs/audio or publish results by default. Future experiments: `umask 077`, fresh private scratch directory, explicit paths, no blanket cleanup. Recheck authority before live playback with audio. Preserve failed runs with successful ones.

## Copy into the next session

> Retomá Trazempo Studio desde docs/studio/README.md. Leé la hoja de ruta, el diseño propuesto, las fuentes y las pruebas. Contrastá la rama y los archivos locales con la base a6076c5. Informá qué está verificado, qué falta y qué requiere mi decisión. Empezá por la revisión A0 y proponé el estudio A1 de Vela. No programes, generes arte ni reproduzcas audio hasta que autorice el alcance. No cierres T7 sin evidencia independiente.

After any approved milestone record: base and result commits, artifact paths and hashes, test IDs, failures, reviewer decision and next permitted action. Update the roadmap status only with that evidence; retain the original research and engineering logs.
