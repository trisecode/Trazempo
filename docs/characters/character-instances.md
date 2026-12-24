# Reuse one character without sharing scene edits

Keep authored art in a `Template`. Wrap it once in a `CharacterDefinition`, make a variant for different defaults, or override one placed `CharacterInstance`. Both paths produce ordinary graph v3 nodes; neither changes the source art or another instance.

## Try it

From the repository root with a [built graph validator](../graph.md#author-from-python), choose an output directory that does not yet exist:

```sh
PYTHONPATH=sdk/python:examples python3 -B examples/character_pair.py scout-pair --validator target/debug/examples/validate_graph
```

Run again with `--edited` and a new output directory: only the left scout changes garment, badge color, and arm angle. The right scout already uses a variant. The [example](../../examples/character_pair.py) shows the reusable art and placements.

The focused test also needs the [built `graph-frames` executable](../../apps/viewer/README.md). It renders both projects headlessly and compares the left and right pixels independently:

```sh
PYTHONPATH=sdk/python:examples python3 -B -m unittest discover -s sdk/python/tests -p test_character.py -v
```

## Python interface

```python
from trazempo.character import CharacterDefinition

# `art` is a Template; `scene` is a SceneGraph.
scout = CharacterDefinition(art, controls={"arm.right": "arm-right", "accent": "badge"},
                            garments={"vest": "vest", "cloak": "cloak"}, default_garment="vest")
left = scout.instantiate(scene, "left")
right = scout.variant(garment="cloak").instantiate(scene, "right")
left.override(colors={"accent": (62, 224, 173, 255)}, pose={"arm.right": -115})
```

| Use | Behavior |
| --- | --- |
| `CharacterDefinition(template, *, controls, garments=None, default_garment=None)` | Snapshots the template and name-to-local-node mappings. If garments are provided, choose a default and point each option at a distinct, non-overlapping subtree or shape. |
| `variant(*, garment=None, colors=None, pose=None)` | Returns a new definition; unspecified values retain their previous defaults. |
| `instantiate(scene, namespace, *, parent=None, order=0)` | Uses `SceneGraph.instantiate` for parent/order, namespace rules and duplicate checks. Returns a `CharacterInstance` with `root_id` for placement and `node_id(control)` for a scoped lookup (e.g. `left--arm-right`). |
| `override(*, garment=None, colors=None, pose=None)` | Validates all requested overrides before applying any. Garment selection replaces option opacity tracks with holds at 0 or 1. Colors set fill RGBA bytes. Pose sets constant local rotations in degrees; unused channels and nodes are untouched. Unknown names or invalid override values raise `ValueError`. |

### Extend the rig in T3

Bind names by function (e.g. `torso`, `arm.right`, `leg.left`) and keep local node IDs stable across variants and runs. For IK controllers, socket attachments, deformation, or animated tracks, author on the template with the existing graph SDK. Resolve the placed control with `node_id` and use its native graph channels: `pose` does not rotate IK controllers. The SDK does not enforce anatomical limits, capture poses, or serialize definitions separately. Use the existing graph validator for parent/ID bounds and project validity.
