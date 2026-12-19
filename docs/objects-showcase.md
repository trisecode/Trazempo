# Objects Showcase ("La última entrega")

The v0.11 T9 delivery shot (spec S9, quality targets S11) built and verified
end to end by `examples/objects_showcase.py`. One command composes the 25 s
1080p24 scene from the v0.11 SDK helpers, mixes the corrected dialogue score,
renders, encodes, measures every target and publishes an exclusive bundle:

    source target/v08/env.sh
    python3 -B examples/objects_showcase.py exports/trazempo-v011

Re-running against a finished bundle verifies its digests instead of
rewriting anything (`delivery verified: …`); an occupied directory without
a manifest is refused with `FileExistsError`. Legacy bundles without a
contact sidecar still verify against their original media digests.

## The shot

| Window | Beat | Helper |
| --- | --- | --- |
| 0.4–8.0 s | Pip heaves the heavy box off the workbench | `apply_two_hand_carry` |
| 8.4–12.2 s | Vela opens the front door | `open_door` |
| 12.8–18.4 s | Pip hands the box to Oro through one shared grip | `hand_over` |
| 18.8–21.4 s | Oro squares it on the table | `pick_and_place` |
| 20.8–21.8 s | leg bridge onto the sit helper's standing pose | `_leg_bridge` |
| 21.8–25.0 s | Pip sinks onto the bench, spent | `sit_and_stand` |

Helpers own separate motion channels where their time windows overlap. `_Splice.window` merges each helper's
keys with the scene's existing tracks and asserts that the merged value at the
window start equals the pre-window pose (hand rotation is exempt: pose changes
are instant in the input). New tracks get a hold key at t=0 so nothing begins
mid-scene. Before camera composition, `objects_feet.fit_feet` replaces the
ankle tracks with fixed floor plants and mounts the cuffs on solved shins.
`objects_hands.fit_hands` aligns the gloves with the forearms, lowers Oro's
elbow on backward reaches, and lowers the apex of Pip's handoff lift along
with the parcel to avoid an unreachable fold. Linked foreground sleeves keep
the near gloves visible without duplicating the rig or the parcel. The camera is one `follow_camera` shot with a 1.5:1 parallax wall
(`apply_parallax`) and dust/shake impact Cues at the table set-down.

Two Spanish lines come from the prepared narration fixtures
(`dialogue_voices`); `align_spanish` proposes MBP marks and
`_corrected_marks` snaps them onto the fixtures' hand-measured closures, so
`apply_articulation` holds MBP exactly on the measured words. The exported
`metrics.json` reports each correction (`score` rows).

## Bundle contents

- `project/` — the editable graph, expression edits, baked lip animation and audio project.
  `project/contacts.json` is the viewer v1 sidecar for the six measured grip
  windows: both carry grips, the door handle, both sides of the shared
  handoff interval, and the table grip. Rows refer to the actor namespaces
  `pip`, `vela`, and `oro` and prop roots `parcel-box` and `front-door-door`.
  Each row starts generated, with zero manual offset.
- `take.mp4` — H.264 1080p24 + AAC 48 kHz stereo, exact PTS/durations.
- `weight-compare.mp4` — the 8 s carry rendered light|heavy side by side.
- `slow-details.mp4` — the four detail windows (120–150, 218–247, 338–380,
  494–556) at half speed.
- `poster.jpg` — full-resolution frame 350.
- `metrics.json` — every measured number plus `method` notes.
- `README.md` — the summary sheet for the bundle.

## What is measured (and how)

- **Contacts** — for each grip window the expected shoulder-local wrist target
  is re-derived from the merged prop path (including the door's rotation) and
  compared with the keyed target: worst **0.695 px** (target ≤ 1). This is a
  target comparison, not a measurement of the solved wrist or drawn hand.
  The sidecar's advisory `reach_margin` samples both target paths at 24 fps,
  the exact interval endpoints, and authored wrist keys. The arm's graph
  lengths and elbow limits give a minimum and maximum reachable radius;
  the smallest clearance to either radius is converted to world pixels and
  floored at zero. Zero means no positive correction budget at some sample.
  This is not a continuous or three-dimensional reach guarantee.
- **Support** — the box root must hold the bench/lift-apex/table heights at
  seven checkpoint frames.
- **Splice boundaries** — merged tracks agree exactly at every window start
  (tested in `examples/test_objects_showcase.py`).
- **Clock** — every decoded video frame has exact PTS/durations at 24 fps and
  every AAC payload interval is sample-exact, including the −1024 priming
  packet with its 1024-sample skip.
- **Waveform lag** — the AAC track is decoded and correlated against the
  native mix per channel and third: lag **0 samples** (target ≤ 48).
- **Closures** — per-actor mouth ROIs (per-frame camera state, so the moving
  camera never drags another actor's mouth into an actor's mask) compare each
  take against a forced-MBP control take; closed runs in the decoded images
  are matched to the authored MBP holds: **4/4 matched**, worst error 1.0
  frames (target ≤ 1.5).
- **Fidelity** — paired per-frame PSNR between the native render tap and the
  decoded take at 960×540: worst **38.47 dB** (target ≥ 34). Both taps are
  converted to rgb24 before the metric: the yuv420p H.264 delivery does not
  carry the native render's alpha plane, and averaging the absent channel
  into the score would report the missing channel, not picture loss.

## Tests

    python3 -B -m unittest examples.test_objects_showcase

covers build determinism (showcase and weight scenes), the t=0 hold rule,
splice boundary agreement and refusals, hand-rotation exemption, the contact
tolerance and support checkpoints against a real build, overwrite refusals,
a render-free editable delivery with the real graph, sidecar mappings and
reach budgets, redelivery digest verification, and the metrics schema gate
(`validate_metrics` rejects a manifest missing a published key, row field,
or required output digest).

## Pipeline notes

- Media subprocesses are file-to-file (`_ffmpeg`) with stderr captured to
  scratch logs; the native renderer streams once into scratch files, then
  each encode stage runs sequentially — no simultaneous pipe fan-out.
- Downscale chains end in `format=rgba` so rawvideo taps keep a stable frame
  size on every ffmpeg version.
- `publish()` refuses an existing output; version 2 of `metrics.json` digests
  the media outputs and `project/contacts.json`, and a re-run verifies them.
