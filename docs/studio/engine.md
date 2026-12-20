---
title: Preserve paint and add structural reinterpretation
owner: TBD
sources:
  - sdk/python/trazempo/**
  - crates/trazempo-pose/src/graph/**
  - apps/viewer/src/graph_stage/**
  - examples/turn_art.py
verified: a6076c5
status: draft
---
# Engine change map — proposal, not an API

[Roadmap](roadmap.md) · [Evidence](research.md) · [Tests](tests.md)

Keep [paint presets](../styles.md) as a compatible operation. A separate reinterpretation should preserve **who acts, what happens, where contact occurs and when the sound lands**. It should not promise that every limb transform or shape stays identical after proportions change.

## Where to start

| Existing surface | Proposed change and boundary | Proof |
|---|---|---|
| [Character definitions](../../sdk/python/trazempo/character.py), [cast roles](../../examples/style_cast.py) | Separate semantic landmarks and identity from per-style construction. Allow one semantic hand to map to several visible pieces or one simplified shape. Never key a correction by array position. | V1, E1 |
| [Turn portraits](../../examples/turn_art.py), [native turn artwork](../../crates/trazempo-pose/src/graph/turn_art.rs), [visemes](../../sdk/python/trazempo/visemes.py) | Generalize the idea of alternate drawings to view, expression and hand state. Resolve left/right identity separately from near/far depth. Do not mirror asymmetric details blindly. | V2, M2 |
| [Hand controls](../../sdk/python/trazempo/props.py), [corrected interaction reference](../facing-retakes.md), [contacts](../../crates/trazempo-pose/src/graph/contacts.rs) | Bind palm and grip landmarks to the object, not a convenient contour point. Release before opening the palm. Check shoulder compensation and reach after resizing. | V3, V4 |
| [Anchored paths](../../sdk/python/trazempo/graph.py), [deformation](../../crates/trazempo-pose/src/graph/deform.rs) | Author bend-specific corrections for cuffs and sleeves. Interpolate compatible contours only. Swap drawings for changing digit count, topology or visibility. | V2, V3 |
| [Retargeting](../../sdk/python/trazempo/retarget.py), [curve evaluation](../../crates/trazempo-pose/src/graph/animation.rs) | Preserve event windows; vary intermediate poses and spacing by actor. Re-solve reach rather than scaling all world positions. Keep manual edits distinguishable from regenerated motion. | M1–M3 |
| [Paint](../../apps/viewer/src/graph_stage/style.rs), [world roles](../../examples/style_world.py) | Treat authored shadows, material and environmental values as finish. Do not put anatomical redesign inside the paint pass. Keep rigid-only weave until deformation correspondence is proven. | C1, E1 |
| [Adjustments](../../crates/trazempo-pose/src/graph/adjustments), [style workspace](../../apps/viewer/src/bin/trazempo-editor/workspace/style.rs) | Store variant choices separately from originals. Resolve linked ownership before draw ancestry. Detect incompatible corrections and expose a conflict instead of silently discarding them. | B0, E2 |
| [Sequence](../sequence.md), [audio](../sequence-audio.md), [film](../../examples/parcel_film.py) | Keep the sequence clock authoritative. Evaluate one committed scene for preview and export; no implicit montage redirects when saving a shot copy. | E3, P1 |

## Candidate evaluation flow

```mermaid
flowchart TD
  A[Identity and action events] --> B[Select view and style proportions]
  B --> C[Adapt pose and apply manual controls]
  C --> D[Resolve reach and supports]
  D --> E{Feasible contact?}
  E -->|No| F[Report conflict and retain original]
  E -->|Yes| G[Choose drawings and correct contours]
  G --> H[Check visible grip and occlusion]
  H --> I[Paint and compose with camera]
  I --> J[Preview or export the same sample]
```

The diagram is a proposed dependency order, not a new runtime. Run the smallest experiment with existing drawing substitutions first. If wrist position passes but fingers miss the handle, fix the drawing anchor or pose; do not loosen contact tolerance.

## Candidate authoring records

- **Identity sheet:** actor ID, landmarks, asymmetries, recognizable proportions and allowed exaggerations. The artist owns these constraints.
- **Drawing variant:** actor, style, anatomical side, view, action state, local anchors, occlusion order, optional shape correspondence. A drawing can be reused only when visibility and contact semantics agree.
- **Performance:** duration, fixed events and contact intervals, flexible pose intervals, gaze target, breakdowns and secondary tracks. Keep local frames distinct from sequence frames and audio samples.
- **Correction:** stable target, edited property, time range, coordinate space and source version. Re-resolve after a variant change. If the target disappeared, flag it for review and preserve the original edit.

Example: for Vela, retain the handle position and release instant; choose a grip with a thumb overlapping the handle, then a palm with visible negative space. The braid can settle after the head. A minimal drawing can merge fingers without removing the grip landmark. A missing palm should be reported, not presented as an approved fist.

## Compatibility and failure policy to evaluate

1. Prefer existing graph v3 primitives. Keep unstyled serialization and rendering unchanged. Do not reinterpret `style`, `paint_role`, explicit null or missing fields. See [graph](../graph.md) and [styles](../styles.md).
2. Measure the v3 limits before expanding a library: 1 MiB, 4,096 nodes, 256 path commands, 256 keys per channel and 256 facing turns. Test at the limit and one over. Avoid expanding every possible view into every shot.
3. If new data cannot round-trip safely, propose a versioned contract and separate migration review. Never rewrite a source project on load. Reject invalid inputs before mutation; save experiments to new copies.
4. Begin with authored 2D views. Layer depth helps parallax, not hidden anatomy. Consider auxiliary volumes only when perspective repeatedly fails; compare time per approved pose, occlusion errors and editability against the 2D control.
5. Preserve the existing export path as a rollback option. Do not promote experimental drawings to defaults without artistic and technical acceptance.
