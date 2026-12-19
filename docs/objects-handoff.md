# Handoff with a shared grip (v0.11 T7)

`trazempo.handoff.hand_over` passes one prop node from a giver to a receiver
through a shared-grip interval, implementing the v0.11 handoff rules (S7,
S11): an interval of shared grip, a single control transfer, and no tirones,
duplicates or sueltas.

## API

```python
hand_over(scene, giver, receiver, prop, proportions_g, proportions_r,
          times, giver_at, receiver_at, scale)
```

- `giver_at` / `receiver_at` are prop-root world stations: where the prop
  rests before the handoff and where it comes to rest after. The prop must
  have been instantiated at `giver_at` (`prop.at`), otherwise `ValueError`.
- Each body's root placement `(x, y, scale)` is read from the scene
  snapshot, so the two characters may differ in size and position.
- `scale` is a world-unit multiplier for the path geometry: the giver lifts
  the prop by `120 * scale` before carrying it to the exchange, and the
  exchange root sits `60 * scale` above `giver_at`.
- `times` maps exactly `reach, grip, share0, transfer, share1, rest, end`
  to strictly increasing seconds; anything else raises `ValueError`.
- Grip A is `prop.grips['left']` (giver), grip B `prop.grips['right']`
  (receiver); both characters use their near arm. Both exchange grips must
  lie within their body's arm reach (shoulder-local target norm at most the
  summed arm lengths) or `ValueError`.
- Returns the world paths of both wrists and the prop plus the exchange
  root, for inspection and testing.

## Timeline

| Phase | Giver wrist | Receiver wrist | Prop root |
|---|---|---|---|
| `0 → reach` | neutral (hold) | neutral (hold) | `giver_at` (hold) |
| `reach → grip` | reaches grip A over the prop | neutral | `giver_at` |
| `grip → share0` | lifts by `120*scale`, then carries to grip A at the exchange | approaches grip B | follows the giver minus grip A |
| `share0 → share1` | holds grip A | holds grip B | static at the exchange root |
| `transfer` | hand pose `release`, once | hand pose `grip`, once | — |
| `share1 → rest` | withdraws to neutral | carries to grip B over `receiver_at` | follows the receiver minus grip B |
| `rest → end` | neutral | returns to neutral | `receiver_at` (hold) |

## Continuity guarantees

- The wrist and prop tracks share their path keys, so contact is continuous
  at every phase boundary by construction; no jump can appear at grip,
  share, rest or end.
- The prop root is static for the whole shared interval `[share0, share1]`
  and holds `giver_at` before `grip` and `receiver_at` after `rest`.
- Control transfers exactly once at `transfer`: the giver releases its grip
  pose and the receiver grips; no hand is ever left without a pose.
- The prop stays a single node: `hand_over` only rekeys the caller's
  instance and never instantiates anything.
- `manipulation.sample_keys` evaluation is stateless, so reverse seeks and
  time jumps reproduce the same pose.

## Example

`examples/objects_handoff.py` stages Pip (standing left of the table)
handing the reference box to Oro (standing right of it):

    umask 077
    source target/v08/env.sh
    python3 -B examples/objects_handoff.py target/v011/handoff

The bundle refuses to overwrite an existing directory and holds one editable
1080p24 project plus a six-moment contact sheet (approach, grip, carry to
the exchange, shared grip after the transfer, receiver carry, released).
`sdk/python/tests/test_handoff.py` checks boundary contact for both wrists
and the prop, the static shared interval, no-jump and reverse seeks, reach,
the single prop node and the one-time pose swap.
