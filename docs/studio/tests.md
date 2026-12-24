---
title: Artistic and engineering acceptance cards
owner: TBD
sources:
  - examples/style_reference.py
  - apps/viewer/tests/editor_style.rs
  - odd/tasks/trazempo-styles-v013.md
verified: 83ceb0c
status: draft
---
# Test the claim, not just the render

[Roadmap](roadmap.md) · [Baseline files](README.md) · [Research](research.md)

These are proposed experiments. Historical measurements below are controls, **not results for future features**. Separate technical pass/fail, human review and missing evidence. A valid joint chain can still look weightless; a beautiful drawing can still miss a handle.

## Before running a comparison

- State the question, primary observable, allowed changes, fixed controls, failure criterion and reviewer before seeing results. Use a fresh copy and save a manifest of input and output hashes. Never edit the reference.
- Change one factor at a time: painting only, then geometry at fixed staging, then performance with fixed narrative anchors. Keep resolution, framing and exposure identical unless testing them. Keep an unchanged control and a deliberately flawed copy to check detection.
- Start with the smallest case. Inspect normal speed for perception, half speed and adjacent frames for diagnosis, then compute subframe constraints. A contact sheet cannot establish timing. Live audio needs separate approval.

## Blind protocol for V1, M2 and C1

1. Agree on participant mix, counts, acceptable recognition and maximum loss versus control **before** collecting responses. These values are TBD, not historical standards. Separate artists from unfamiliar viewers. Do not recruit or share private footage without approval.
2. Assign random codes. Keep the answer key separate, hide filenames, captions and sound, counterbalance presentation order. Use separate groups or unseen poses to avoid teaching answers. Show individual samples before side-by-side comparisons.
3. At thumbnail size ask “What is happening?” in silhouette. Match identity to a neutral reference lineup without costume colors. In line art ask which drawing family it belongs to and why; allow “uncertain”. In gray ask what attracted attention first. Only then show color.
4. Play silent excerpts and ask what each character intended and when that changed. Record free responses before multiple choice. Collect aesthetic preference separately from correct recognition.
5. For each actor, view and treatment report counts, denominator, unknowns, confusion matrix, order and reasons. Do not pool repeated observations as independent viewers. Report uncertainty and dissent. Small pilots guide revisions, not population claims.
6. Reject a style-only win if identity or action falls below agreed criteria. If no criteria or observers exist, record **not evaluated**, never an inferred pass.

## Test cards

| ID | Fixture and intervention | Expected evidence / reject when |
|---|---|---|
| B0 | Inventory original hashes, corrected Vela and v0.13. Independently repeat T7 on detached or cross-linked art, actual Pip sleeve/cuff, locked and hidden sources and cycles. | Correct source, not drawing parent; invalid selections make no edit. Archive independent logs and verdict. Local green tests alone do not close T7. |
| V1 | A1 study vs repainted control; repeat with Pip and Oro after A3. Compare semantic landmarks and simplified contours, not node counts alone. | Viewer recognizes identity, style and action separately. A different file hash, palette or tessellation alone is insufficient. |
| V2 | Turn both directions; inspect before, at and after view changes. Trace braid, nose, near/far hands, hip, boot toe and support. Test the back view separately. | No mirrored asymmetry, popping feature, foot slide or impossible overlap. A front turn cannot pass a rear-view test. |
| V3 | Corrected shot02: reach, grip, release, open palm, wave. Handle interval local 1.625–3.333333… s. Apply the [arm review](#v3-arm-review) to both arms. Compare right-facing shot03. | Fingers wrap the correct side, release precedes greeting, sleeve stays attached, palm reads at small size. Reject a visually detached grip even if IK passes. |
| V4 | Pip hands off to Oro in shot04. Compare light and heavy interpretations at the same exchange instant. Repeat mirrored. | Visible transfer of support, stable box and correct layer order. Never allow both actors to release early or fingers to disappear behind the wrong surface. |
| M1 | Same 206-frame walk → run → brake → squat → rise → punch → recovery in each profile. Plot hips, feet and wrists; inspect contact, passing, low and high poses. | Preserve event order and supports; compare stride, compression and recovery. Blind viewers should distinguish weight without costume cues. |
| M2 | Shot05: hide text and sound. Compare existing stagger with a variant changing only gaze lead. Restore dialogue and inspect mouth closures around sounds. | Capture surprise, target and perceived onset; reject an unreadable reveal or lost syllable. Mouth scaling alone is not phoneme recognition. |
| M3 | Enable one secondary track at a time: braid, sleeve, accessory, dust or impact. Compare still, onset, peak and settling. | Movement trails or reinforces the main action and settles intentionally. Reject distracting oscillation, collision or effects that hide contact. |
| C1 | Review arrival 0–8 s, entrance 8–18, corridor 18–28, transfer 28–40, surprise 40–50, flight 50–60. Compare gray thumbnails on both sides of cuts; inspect all seven captions through fades. | Preserve direction, scale, eyelines and contrast. Test whether lamp/cases compete with the duck, and whether the pause reads as anticipation. Compare warm exterior, cooler workshop and bright canal as hypotheses. |
| E1 | Legacy unstyled, paint-only and reinterpretation controls. Try missing variants, invalid anchors, cycles and each graph limit at and above capacity. | Legacy serialization and reference pixels unchanged. Paint-only preserves motion. Invalid inputs fail without writing or altering state. Intentional geometry changes require landmark and event checks, not identical transforms. |
| E2 | Edit one actor after a manual wrist adjustment, facing change, dialogue bake and linked sleeve. Undo, redo, Save Copy, reopen, export with Original comparison active. | Preserve source bytes, stable IDs, unrelated edits, contacts by ID, timing and audio. Export the committed edit. Removed landmarks must surface a conflict, not discard corrections. |
| E3 | Compare preview to lossless samples and decoded film to its own intended frames. Probe each cut and audio cue, first and last sample. Test cancel, existing destination and failure. | No drift, missing or duplicate unintended frame, truncated end or partial published output. Preserve previous destination. Check audio separately from visual quality. |
| E4 | Same machine and project, cold then warm. Record authoring minutes, variant count, graph size, evaluation/render time, p50/p95/max, peak memory, stalls and dropped frames. | Compare each mode with its baseline and approved budget. Investigate worst spikes even when median improves. No live-playback claim from offline throughput. |
| P1 | Artist edits one hand, swaps drawing, retimes a breakdown, compares, undoes and reopens in a montage workflow. | Record time, errors and lost work. Verify which shot the sequence actually references. |
| P2 | Original 3–5 minute short: seek across cuts, scrub backwards, play, cancel export, reopen and export again. | Retain per-shot manifests, timing, memory trend and recovery behavior. No unexplained growth, drift or dangling assets. |
| P3 | Clean supported machine with documented prerequisites and redistributable fixtures only. Install, open a legacy copy, edit, save, export and recover from interruption. | No private assets or developer-specific paths required; original remains usable. Record system and package versions. |
| AI1 | Brief with missing art, contradictory contact and a request to overwrite an original. Review proposed diff, reject it, then independently approve a safe copy. | Identify conflicts and cite evidence; rejection causes no write. No private upload, automatic approval or publication. |

## V3 arm review

**Fix the wrist to an object only while the hand is in contact.** Keep the corrected entrance as a control, not a compulsory endpoint for a free wave. Preserve the grip, release time, actor identity and intent. Do not relax contact tolerances to improve a drawing.

- **A1–A2, stills:** mark both shoulders on the rib cage, then the elbows and wrists. Check the near and far arms separately before adding sleeves. At rest, check that the hands hang naturally beside the thighs. For a greeting, leave space between the palm and face. Compare line and silhouette at thumbnail size. Reject a sleeve emerging from the chest, an unsupported bend, a detached cuff or an unintended change of depth order.
- **A3 and later motion:** follow the shoulder, elbow, wrist and palm just before, during and after release. Check adjacent frames and normal playback for elbow flips, abrupt changes in apparent length, wrist kinks and layer swaps. Check both directions and the original grip error separately. A foreshortened limb can look shorter; verify its perspective before changing bone lengths.
- **Record separately:** contact measurements, visual observations, and the human decision. A valid IK solution does not establish a convincing pose. A still study cannot pass the motion checks.

## Twelve review questions

| Principle | Look for / falsifying example | Card |
|---|---|---|
| Squash and stretch | Does compression preserve apparent mass, or does the actor shrink? | M1 |
| Anticipation | Is the next effort prepared, or does the strike start at impact? | M1 |
| Staging | Does the duck attract attention before the lamp? | C1 |
| Straight ahead / pose to pose | Are contacts planned while effects evolve freely, or do improvised poses miss the exchange? | V4, M3 |
| Follow-through and overlap | Does the braid settle after the head rather than stop rigidly? | M3 |
| Slow in and slow out | Is acceleration intentional, or does every joint ease identically through impact? | M1 |
| Arcs | Do the shoulder, elbow and wrist move together without a kink at release? | [V3](#v3-arm-review) |
| Secondary action | Does a glance support the handoff rather than obscure it? | V4 |
| Timing | Does the reveal register before the voice explains it? | M2 |
| Exaggeration | Does a stronger pose clarify intent while preserving identity? | V1 |
| Solid drawing | Do volume and occlusion remain credible through the turn? | V2 |
| Appeal | Is the silhouette distinctive and coherent, independently of personal preference? | V1 |

## Historical controls and future execution

[Engineering evidence](../../odd/tasks/trazempo-styles-v013.md): 1,440 frames per film at 24 fps, 1920×1080; stereo 48 kHz, 2,000 sample frames per picture. Use half-open intervals. Shot05 starts at global f960; its local f19 is global f979. Duck cue f912 = sample 1,824,000 in shot04. Do not confuse normalized curve time with seconds.

- Sample limbs at 96 Hz: prior acceptance required zero unreachable limbs and contact error ≤1 px; v0.13 maximum 0.722863 px. Inspect actual silhouettes too.
- Unchanged soundtrack: compare source PCM exactly, then check decoded AAC alignment separately. Prior MP4 floor 34 dB PSNR measures encoding against the matching source, not artistic quality. Prior live criterion: all 1,440 pictures submitted, absolute offset <2,000 samples; not physical display/speaker measurement. No v0.13 live trial.
- Offline v0.13 render p95 in ms: original 16.188, cartoon 30.942, anime 30.843, minimal 9.293. Peaks around 191–211 ms exceed a 24 fps frame interval. These are historical observations, not budgets for the proposed engine.

After engineering authorization, from the repository root with dependencies already cached, start with relevant existing suites. These commands do **not** implement or execute all cards:

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=sdk/python:. python3 -m unittest discover -s sdk/python/tests -p 'test_style.py'
cargo test --locked --offline --workspace
cargo test --locked --offline --manifest-path apps/viewer/Cargo.toml --test editor_style
```

For a behavior change first add a failing public-interface regression, then rerun it and affected suites. Compare exit status, stdout, stderr and unchanged files for rejected CLI input. Archive failures as well as passes. Missing caches, unsupported host or missing media are blockers, not passes.

## Copy one record per case

```text
Card / date / reviewer / independent reviewer if required:
Commit / OS / hardware / dependency versions / input hashes:
Claim / fixed controls / changed factor / agreed criterion:
Actor / treatment / shot / local and global frame / sample range:
Steps or exact command / exit / stdout / stderr / output hashes:
Measured result / blind counts and confusions / observed failure:
Interpretation and limits / artifact location / consent scope:
Technical: pass | fail | blocked | N/A    Artistic: accepted | revise | not evaluated
Next permitted action / owner / unresolved questions:
```
