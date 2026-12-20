---
title: Studio roadmap after v0.13
owner: TBD
sources:
  - docs/studio/engine.md
  - docs/studio/research.md
  - docs/studio/tests.md
  - odd/tasks/trazempo-styles-v013.md
verified: aa8192d
status: draft
---
# Proposed roadmap after v0.13

[Session entry](README.md) · [Engine map](engine.md) · [Test cards](tests.md)

**All rows are pending.** A0–A7 are planning IDs, not releases or an approved v0.13.1. Keep the original v0.14–1.0 goals, but validate drawing quality before expanding the editor. Each exit needs a dated review and retained evidence. Stop at a failed gate and revisit its input rather than polishing the next layer.

## Before expanding the editor

| ID / dependency | Work in order | Exit evidence |
|---|---|---|
| A0 · existing baseline | Inventory local inputs; confirm the corrected take; separate engineering and art baselines. Track T7 independently. | B0 manifest. Missing T7 proof blocks declaring v0.13 fully verified, not paper studies. |
| A1 · A0 + art authorization | Define Vela's identity anchors; draw the same gesture three ways; review line and silhouette before shading. | V1 blind comparison and human direction choice. If styles need labels, revise the drawings, not the renderer. |
| A2 · A1 | Build approved model sheets and substitution library. Include front, both profiles, three-quarter and back, asymmetric braid, boots, wrist anchors, open/grip/release, expressions and speech. | V2 and V3 sheets with occlusions, pivots, visible landmarks and explicit missing views. No invented back view by reflection. |
| A3 · A2 + engineering authorization | Prove one complete Vela action through Python authoring, Rust evaluation, preview, undo, reopen and export. Separate paint from structural variants. | E1, E2 and V3 on the corrected door; preserve old projects. Review format and edit compatibility before extending the schema. |
| A4 · A3 | Transfer designs to Pip and Oro; retarget the same action score; adapt props and sets. Keep actor overrides independent of set styling. | V1–V4 across nine actor/style combinations, both profiles and a mixed-style scene. |
| A5 · A4 | Author character-specific anticipation, breakdowns, recoil and follow-through. Compare weight, lip shapes, gaze and secondary motion against the shared score. | M1, M2, M3 and E2; silent action and emotional intent survive, fixed dialogue and contact events do not drift. |
| A6 · A5 | Revisit the six cuts, screen direction, contrast, subtitle visibility, lighting and comic pause. Approve stills, then short excerpts before the entire film. | C1 and E3 for each treatment. Do not use export fidelity as a vote for a design. |
| A7 · A6 | Consolidate art review, independent T7 evidence, backward compatibility, authoring cost and performance comparison. | B0, E1–E4 and signed art review. List unresolved limitations before scheduling v0.14. |

## First proposed work packet: A1, no engine changes

1. Fix the crop, camera, facing, gesture apex and scale reference from the corrected entrance. Select the frame by inspecting the sequence, record its local index; do not guess from the handle interval.
2. Prepare original Vela studies: neutral profile, three-quarter greeting and hand close-up for each direction. Preserve height impression, braid and controlled reach. Keep the same wrist target, not identical outer contours.
3. Deliver unlabeled silhouette, line, gray and color sheets plus a private answer key. Include v0.13 as the unchanged control. Record which features were added, removed or reshaped and why.
4. Run V1. If identity fails, restore anchors; if action fails, adjust negative space or palm; if style fails, change masses and features. Repeat only the affected comparison with fresh observers. Do not commission the whole cast yet.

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
