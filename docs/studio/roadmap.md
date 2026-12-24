---
title: Studio roadmap after v0.13
owner: TBD
sources:
  - docs/studio/engine.md
  - docs/studio/research.md
  - docs/studio/tests.md
  - odd/tasks/trazempo-styles-v013.md
verified: 537f425
status: draft
---
# Proposed roadmap after v0.13

[Session entry](README.md) · [Engine map](engine.md) · [Test cards](tests.md)

**A0–A2 are closed. A3 has not started and needs separate engineering authorization.** A0–A7 are planning IDs, not releases or an approved v0.13.1. Keep the original v0.14–1.0 goals, but validate drawing quality before expanding the editor. Each exit needs a dated review and retained evidence. Stop at a failed gate and revisit its input rather than polishing the next layer.

## Before expanding the editor

| ID / dependency | Work in order | Exit evidence |
|---|---|---|
| A0 · closed | Confirm the corrected take and separate engineering and art baselines. | 2026-12-20: local `exports/trazempo-a0.l5aEgvkK/B0.md` and independent selector verdict `independent-t7.log`. |
| A1 · closed | Compare Vela's profile, greeting and palm in three drawing styles. | [Art approval](#a1-art-decision): the owner waived the six-person pilot for A1 only. V1 was not evaluated. |
| [A2 · closed](#a2-art-decision) | Build approved model sheets and substitution library. Include front, both profiles, three-quarter and back, asymmetric braid, boots, wrist anchors, open/grip/release, expressions and speech. | V2 and V3 sheets with occlusions, pivots, visible landmarks and explicit missing views. No invented back view by reflection. |
| A3 · A2 + engineering authorization | Prove one complete Vela action through Python authoring, Rust evaluation, preview, undo, reopen and export. Separate paint from structural variants. | E1, E2 and V3 on the corrected door; preserve old projects. Review format and edit compatibility before extending the schema. |
| A4 · A3 | Transfer designs to Pip and Oro; retarget the same action score; adapt props and sets. Keep actor overrides independent of set styling. | V1–V4 across nine actor/style combinations, both profiles and a mixed-style scene. |
| A5 · A4 | Author character-specific anticipation, breakdowns, recoil and follow-through. Compare weight, lip shapes, gaze and secondary motion against the shared score. | M1, M2, M3 and E2; silent action and emotional intent survive, fixed dialogue and contact events do not drift. |
| A6 · A5 | Revisit the six cuts, screen direction, contrast, subtitle visibility, lighting and comic pause. Approve stills, then short excerpts before the entire film. | C1 and E3 for each treatment. Do not use export fidelity as a vote for a design. |
| A7 · A6 | Consolidate art review, independent T7 evidence, backward compatibility, authoring cost and performance comparison. | B0, E1–E4 and signed art review. List unresolved limitations before scheduling v0.14. |

## A2 art decision

On 2026-12-20 the owner accepted the nine poses unchanged, then chose **«Aprobar el arte estático y cerrar A2»**. All 12 checklist steps are complete for Vela only. This approves the artwork, not playback, contact accuracy in motion or engineering work.

The local edition is `exports/trazempo-a2.cwK79svB/`. Verify the 150 files with `shasum -a 256 -c A2.sha256` from that directory. `Vela-A2.zip` (SHA-256 `0b1b769608164114d2a78473176911422cb56312174bf86f4d4b3dc651a76a7d`) includes the manifest. The approval here supersedes the pre-review status labels in the frozen `Catalog.json` and `Catalog.csv`.

- `Views.png` and `Layers.png`: 18 neutral drawings, including independently drawn backs, and 329 projected landmarks. These are drawing guides, not physical constraints.
- `Hands.png`, `Emotions.png` and `Speech.png`: 30 hands and 144 frontal expression/speech combinations. Only the mouth changes for speech. Other face angles, rear three-quarter views and turn in-betweens remain unspecified.
- `Turns.png` and `checks/V2.json`: the projected distance between sole guides changes by up to 42 px between adjacent anime views. Test weight transfer and planted feet in motion rather than treating that difference as measured slide.
- `Door.png` and `checks/V3.json`: the handle sits between palm and fingers in six static grips. Shot02 supplies the contact and release reference; shot03 is a turn control, not another grip. Moving contact, release timing and sleeve continuity remain untested for the new assets.

## A1 art decision

On 2026-12-20 the owner approved all three static Vela designs (cartoon, anime and minimal) after the hand and arm revisions. Eight tasks completed; the owner skipped the six-person pilot. **V1: not evaluated** (0 participants). No recognition scores, motion validation or engine changes are implied. This exception does not waive later reviews.

Use the local `exports/trazempo-a1-arms.Vtuojo2u/` edition for A2, not the earlier hand-only study. `Overview.png` shows the nine studies, `studies/` contains editable SVGs, and `private/anchors.json` records the projected joints. All 109 entries matched `SHA256SUMS` (manifest SHA-256 `669e7c06116b2fdd4f0ff61c72e95fdd7d2c70ad748037b61b0f6a753e88c60a`). The historical shot02 frame 116 is the comparison control, not a fixed free-wrist target.

### A1 study protocol

1. Fix the crop, camera, facing, gesture apex and scale reference from the corrected entrance. Select the frame by inspecting the sequence, record its local index; do not guess from the handle interval.
2. Prepare original Vela studies: neutral profile, three-quarter greeting and hand close-up for each direction. Preserve height impression, braid and controlled reach. Build both arms from the shoulders before drawing sleeves. For the free greeting, choose a wrist position that supports the gesture and use it across the three studies; keep the original as a control. For contact poses, keep the grip target. Apply the [V3 arm review](tests.md#v3-arm-review) again when building A2 sheets and testing A3 motion.
3. Deliver unlabeled silhouette, line, gray and color sheets plus a private answer key. Include v0.13 as the unchanged control. Record which features were added, removed or reshaped and why.
4. V1 was skipped for A1. For future comparisons, if identity fails, restore anchors; if action fails, adjust negative space or palm; if style fails, change masses and features. Repeat only the affected comparison with fresh observers. Do not commission the whole cast yet.

## Remaining product milestones

| Milestone / input | Proposed work | Exit / failure case |
|---|---|---|
| v0.14 · A7 | Professional editing: expose drawing swaps, pose timing, neighboring frames, curve controls and actor-specific corrections alongside existing dialogue, contacts and montage. | E2 + P1. An artist can fix a hand in one shot without rewriting the score, audio or another actor. |
| v0.15 · v0.14 | Profile evaluation, rendering, caches, audio preparation and export; then validate a new original 3–5 minute short. | E3–E4 + P2. Record cold/warm runs and memory growth; a one-minute success is insufficient. |
| v1.0 · v0.15 | Stabilize compatibility and recovery; document installation, supported environments, examples and distribution. | P3 on a clean supported machine; no dependency on private audio, local PDFs or cached build outputs. Publishing is a separate decision. |
| v1.1 · optional after 1.0 | Assistant proposes editable actions from a brief, with references and a preview diff. | AI1: rejection leaves project unchanged; unknown capabilities are reported. |
| v1.2 · optional after 1.1 | Art-direction assistant critiques consistency, staging and style against approved sheets. | AI1 + V1: distinguish measurement from taste; artist retains veto. |
| v1.3 · optional after 1.2 | Coordinate storyboards, animation, dialogue, sound and export with checkpoints. | AI1 + P2: interrupt and resume at a shot boundary; no external delivery without approval. |

## Open decisions

- Art director (TBD): acceptable exaggeration per actor, preferred studies, recognition criteria and permitted variation in local timing.
- Engine owner (TBD): whether existing primitives suffice, how to represent missing variants and whether a versioned format is needed. Require a demonstrated failure before adopting a mesh or 3D dependency.
- Product owner (TBD): supported hardware, performance budgets, participant recruitment, rights to share samples and release scope. Research did not settle these.
