# Sit down and stand up against a bench

`trazempo.seats.sit_and_stand()` keys one sit-down, seated hold and stand-up
for a profile character onto a bench seat. `examples/objects_seat.py` stages
the reference take:

    source target/v08/env.sh
    python3 -B examples/objects_seat.py target/v011/seat

It writes an editable 1080p24 project and a six-moment contact sheet of Oro
(broad profile) at the reference bench: standing, descent, seated, hold,
rise, standing again. The output directory must not exist.

## What the module keys

- **Root x/y** carry the hips onto the seat and back along the same linear
  path (`start` descent, hold until `rise`, mirrored return). The **scale**
  track is keyed as a single hold, so the body never resizes.
- **Leg targets** are instance-local (hip plant space, see
  [`leg-controls.md`](../characters/leg-controls.md)). Because the root moves while the
  feet must not, every ankle track is re-keyed against the moving root: the
  world ankle position is constant through the whole take, and the flat heel
  landmark (`reach.SOLE_HEEL`, 24 unscaled px below the ankle) rests exactly
  on the derived floor.
- **Arm targets** are shoulder-local. With `arms='knees'` (the default) both
  wrists rest halfway along each thigh from hip to knee — the closest rest
  that keeps every elbow inside its limits for the three reference bodies —
  and return to the neutral targets after the stand. `arms=None` leaves the
  arm tracks untouched.

`times` maps `start` (descent begins), `seated` (seat contact), `rise`
(descent of the reverse begins) and `end` (standing again) to strictly
increasing seconds inside the scene; all four keys are required.

## Where the poses come from

- The seated hips rest `HIP_OVER_SEAT = 0.5` of a **world** thigh above the
  seat surface: `hip_y == seat_y - 0.5 * scale * thigh`. The standing root is
  expected at the straight-leg height `floor - scale * sum(leg_lengths)` (as
  the v0.11 reference stage places its performers), so the module derives the
  floor from `root_at` and plants both heels on it.
- The standing stance reuses the neutral strides from
  `proportions.neutral_targets()`; the seated near knee reaches
  `KNEE_REACH = 0.45` of the thigh forward of the hip, which puts the seated
  knees near 81–97 degrees for the three reference bodies while the feet keep
  their standing world spots.
- `stand_x_for(seat, proportions, scale)` returns the standing root x that
  parks the seated hips on the seat centre; the examples use it so the
  character sits on the bench rather than beside it.
- Every standing, seated and (by convexity of the two-link reach) in-between
  knee angle is checked against the rig's knee limits (25–178 degrees) with
  two-link geometry before any key is written; the seated elbow rest is
  checked against the elbow limits (30–175). An impossible seat raises
  `ValueError` and the scene is left untouched.

The return value records the chosen placement for inspection and tests:
`seat`, `seat_offset`, `floor`, `standing_root`, `seated_root`, the constant
world `ankles` and the `knees` angle map.

## Gotchas

- Bench props from `trazempo.props` expose their seat through
  `support_world('seat')`; a raw stage (like `objects_reference._props`)
  passes the seat world point straight from its landmarks instead.
- `snapshot()` normalizes key times by the scene duration; restore seconds
  (`t * scene.duration`) before sampling the tracks in tests.
- The root group position lives in its `x/y` tracks; never repaint the art.
  The module assumes an unrotated root.
- `sdk/python/tests/test_seats.py` verifies seat contact, planted feet,
  knee limits recomputed from the keyed targets, continuity at every phase
  boundary, reverse seeks and the mirrored stand-up.
