# v0.11 reference stage

`examples/objects_reference.py` builds one editable 1080p24 stage with four
props and the three performers standing neutral:

- `table` at (1250, 980), top surface y=600.
- `box` child of `table`, 160x140 with `box-handle-left/right` at y=530.
- `door` hinged at (300, 980); `door-handle` 130 px from the hinge, 420 px up.
- `bench` at (700, 980), seat y=760.

Prop groups carry their world position in `x/y` hold keys; `pivot` is only a
rotation centre, so later tasks rotate `door` about its hinge and move `box`
by editing its own tracks, never by repainting.

`landmarks.json` records floor, table top, both handles, hinge, handle rest
position, arc radius, seat height and the key moments (reach 0.5 s, grip 1.0,
lift 1.5, carry 2.0, place 2.5, door 3.0, sit 3.5). Contact targets for later
tasks are measured against these points, not against pixels.

Run with `source target/v08/env.sh` then
`python3 -B examples/objects_reference.py <new-dir>`. The bundle refuses to
overwrite an existing directory. `examples/test_objects_reference.py` checks
geometry, determinism, exclusive staging and, when the native renderer is
available, that every prop paints at its landmark.