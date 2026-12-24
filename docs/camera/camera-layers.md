# Add parallax without moving the ground or HUD

Apply depth to decorative layers, not to the actor or its contact plane. `apply_parallax` returns a detached `SceneGraph` with one editable [Camera2D rig](camera-controls.md) and ordinary v3 translation groups for the layers.

```python
from trazempo.camera_layers import ParallaxLayer, apply_parallax

# sky and pillars are decorative node IDs; actor and ground are left unlisted.
view = apply_parallax(
    scene, camera, camera_id="shot", reference_center=(960, 540),
    layers=[ParallaxLayer("distance-offset", ["sky"], 0.4),
            ParallaxLayer("foreground-offset", ["pillars"], 1.4)],
    hud=["title"],  # Existing screen-space root ID.
)
```

| Pan ratio | Effect |
| --- | --- |
| `0` | Holds the reference center for focus translation. Still inherits the shared zoom, roll, and screen anchor. |
| `0 < ratio < 1` | Moves less than the contact plane; use for distant art. |
| `1` | Uses the same pan as the contact plane. This is the default for unlisted world nodes. |
| `ratio > 1` | Moves more than the contact plane; use for near art. |

For world focus `F` and reference center `C`, each layer adds `(1 - ratio) × (F - C)` below `shot--focus`. The result pans around `C + ratio × (F - C)` with the same `shot--anchor` and `shot--lens` as the actor. All layers line up when `F = C`. The generated groups keep the authored focus key times and curves, including holds at cuts.

## Keep artwork and contacts in order

- Give each offset group an unused, stable node ID. Select distinct, non-nested runs of contiguous siblings; input order does not affect painter order. Place HUD roots before or after the contiguous world-root block. Their transforms are untouched.
- Select decorative siblings under spatially untransformed ancestors, or select their whole subtree. Do not split a rig or wrap a socket, deformed node, visual link, or parent-space target. Keep actors, shadows and all contact-plane art in the primary world.
- Ratios are in `[0, 10000]`; the reference center and generated translation keys must stay within the v3 ±10,000-pixel range. Offsets are derived from **authored focus**. Editing the shared lens or anchor affects all world layers immediately; if focus changes later (including via inspector deltas), regenerate or edit the offset tracks to restore the ratios. Check overscan at the canvas edges; parallax does not extend artwork.

## Reuse the v0.7 cast court

`cast_v07.build` puts the court art under `solstice-court`, with the actor and `actor-wash-*` as separate roots. In the unchanged court, children with `order <= -6` form a contiguous far-art run (sky, ridges and kilns); children with `order >= 7` form a near-art run (buttresses and sedge). Leave `court-floor`, `contact-inlay`, paving, washes, and the actor unlisted. These near accents still paint **behind** the actor because the court is one subtree. Author a separate root above the actor if intentional foreground occlusion is needed.

The private `target/v08/layers/prove.py` checks this split on Pip, using the locked plant schedule and all 206 native exposures. It does not modify the cast exports.
