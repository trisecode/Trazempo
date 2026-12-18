# Author and load a v3 scene graph

Place `graph.json` (and optionally `graph-edits.json`) in the scene directory and load it with `trazempo_pose::graph::Graph::load`. The module is available with the `persistence` feature. Loading is read-only: it does not open, create, or update legacy `scene.json` or `edits.json`, and it does not fall back to them if `graph.json` is missing.

## Author from Python

Use the standard-library-only `trazempo.graph` module with Python 3.9 or newer. The legacy `trazempo.Scene` and `render_svg` API are unchanged. From the repository root, build the validator once, then write the Pip and Mox example to a new project directory:

```sh
cargo build --locked --offline --example validate_graph
export PYTHONPATH=sdk/python
scratch=$(mktemp -d)
python3 -B examples/duo.py --help
python3 -B examples/duo.py --validator target/debug/examples/validate_graph "$scratch/duo"
target/debug/examples/validate_graph "$scratch/duo"
```

The validator takes one project directory and calls `Graph::load`. On success it exits `0` with empty stdout; any orphan edit warnings go to stderr as `warning: graph edit targets missing node 'ID'`. On rejection it prints an error on stderr and exits `1`; incorrect argument count exits `2`. It validates the input files, not rendered frames.

```python
from trazempo.graph import SceneGraph, Template, rect

actor = Template()
root = actor.group("root", pivot=(0, 12))
actor.shape("body", rect((-8, -12), (16, 24), fill=(44, 143, 232, 255)), parent=root)
actor.set_keyframes(root, "rotation", [(0, -10, "ease_in_out"), (2, 10, "hold")])

scene = SceneGraph(320, 180, duration=4, fps=24)
left = scene.instantiate(actor, "left")
right = scene.instantiate(actor, "right", order=1)
scene.set_fill(right["body"], (231, 94, 68, 255))
scene.set_keyframes("left", "x", [(0, 80, "linear"), (4, 130, "hold")])
scene.set_keyframes("right", "x", [(0, 250, "hold")])
scene.set_keyframes(right["root"], "rotation", [(0, 30, "ease_out"), (1, 0, "hold")])
scene.set_keyframes("left", "y", [(0, 100, "hold")])
scene.set_keyframes("right", "y", [(0, 100, "hold")])
scene.save("new-project", validator="target/debug/examples/validate_graph")
```

- `group(id, *, parent=None, order=0, pivot=None)` and `shape(id, drawable, *, parent=None, order=0, pivot=None)` work on both a `Template` and a `SceneGraph`, and return the node ID. Use `line(start, end, stroke=stroke(color, width))`, `ellipse(origin, size, fill=..., stroke=...)`, `rect(origin, size, ...)`, or `path(commands, ...)` to make a drawable. Path command objects are the same as in the format below.
- `instantiate(template, namespace, *, parent=None, order=0)` adds a wrapper group named `namespace`. Each template node ID becomes `namespace--localID`, and each template parent must be another local ID (or `None` for a template root). The returned mapping gives the instance's node IDs, e.g. `left["body"] == "left--body"`. Use only ASCII letters, digits, or underscores in the namespace; the full IDs must fit the 64-character limit. Changing insertion or draw order does not change IDs. A duplicate ID rejects the addition rather than renumbering anything.
- Use `set_fill(id, rgba)` to override a fillable shape. `set_keyframes(id, channel, keys)` replaces just one track. Keys are `(seconds, value, outgoing_curve)` in increasing time between `0` and the scene duration. The SDK stores seconds and divides by the destination duration at serialization, so a template authored at `1` second keeps that time in scenes of different lengths.
- Instances copy their template at creation. Later template edits and overrides on one instance do not affect other instances. `snapshot()` returns a deep copy of the v3 document; `to_json()` returns stable JSON text with nodes sorted by ID and object keys sorted. Neither call invokes Rust.
- `save(directory, validator=..., edits=None, edits_from=None)` stages `graph.json` and any sidecar in a temporary sibling, asks Rust to validate them, then publishes both with one exclusive rename. The parent must exist, and an existing directory or symlink is never replaced. A validator rejection raises `trazempo.graph.GraphError`; an executable or filesystem failure raises `OSError`. If exclusive directory rename is unavailable, save fails rather than falling back to a replacement.

## `graph.json`

```json
{
  "version": 3,
  "canvas": { "width": 1920, "height": 1080 },
  "duration": 4,
  "fps": 24,
  "nodes": [
    {
      "id": "hand", "parent": "actor", "order": 0,
      "pivot": [0, -15],
      "motion": { "rotation": [[0, 0, "ease_in_out"], [0.5, 45, "ease_in_out"], [1, 0, "hold"]] }
    },
    { "id": "title", "parent": null, "order": 10 },
    {
      "id": "actor", "parent": null, "order": 0,
      "motion": { "x": [[0, 0, { "bezier": [0.25, 0.1, 0.25, 1] }], [1, 120, "hold"]] }
    }
  ]
}
```

This graph traverses `actor`, `hand`, then `title`, regardless of the order in the JSON array. Roots are siblings. Roots and children each sort by ascending `order`, breaking ties by ascending ASCII ID. A parent precedes its descendants, and its entire subtree precedes the next sibling. A child's `order` never competes with an uncle's or a root's order.

| Field | Required value |
|---|---|
| `version` | Integer `3`. |
| `canvas.width`, `canvas.height` | Integers, each 1–8,192 pixels inclusive. |
| `duration` | Finite JSON number, 0.001–3,600 seconds inclusive. |
| `fps` | Integer, 1–240 frames per second inclusive. |
| `nodes` | Array of 0–4,096 node objects. |
| `nodes[].id` | A unique, case-sensitive string matching `[A-Za-z0-9_-]{1,64}`. Use the same ID when reordering or reparenting the same object. |
| `nodes[].parent` | `null` for a root, or the exact string ID of an existing node. Forward references are allowed; self-parenting and longer cycles are not. |
| `nodes[].order` | Signed 32-bit integer. Siblings may share an order. |
| `nodes[].pivot` | Optional `[x, y]` in node-local pixels, each −10,000 to 10,000 inclusive. Defaults to `[0, 0]`. |
| `nodes[].motion` | Optional object with channels `x`, `y`, `rotation`, `scale`, and `opacity`. Each channel is optional. |
| `nodes[].shape` | Optional vector shape, drawn before its children. A node without a shape can still transform and fade its subtree. |
| `nodes[].arm` | Optional [two-link arm controller](#two-link-arm-controls) on a node without a shape. |
| `nodes[].socket` | Optional `"upper"`, `"forearm"`, or `"wrist"` frame inherited from a direct `arm` parent. |
| `nodes[].deform` | Optional [arm-driven path](#arm-driven-paths) on a direct child of an `arm` node or its visual link, instead of `socket`. |
| `nodes[].visual_link` | Optional [visual link](#visual-links) to the exact ID of an existing source node. |

All other fields are required, including `parent` on roots. Omit optional fields rather than setting them to `null`. Unknown and duplicate fields, positional arrays in place of objects, trailing values, and malformed JSON are rejected. The UTF-8 document is limited to 1 MiB (1,048,576 bytes), including whitespace. The node limit also bounds hierarchy depth; neither loading nor sampling recurses through parent links.

## Node motion

A channel is an array of 1–256 `[time, value, curve]` keys. Finite key times in `[0, 1]` must be strictly increasing. They are relative to scene duration, not frame index. The left key controls interpolation to the next key; before the first or after the last, the nearest key's value is held. Supported curves are `"linear"`, `"hold"`, `"ease_in"`, `"ease_out"`, `"ease_in_out"`, and `{ "bezier": [x1, y1, x2, y2] }` with finite time handles in `[0, 1]` and value handles in `[-10, 10]`.

| Channel | Key value (inclusive bounds) | Default if omitted |
|---|---|---|
| `x`, `y` | −10,000 to 10,000 pixels in parent coordinates, positive right/down | `0` |
| `rotation` | −3,600 to 3,600 degrees, positive clockwise in canvas coordinates, with no shortest-arc wrapping | `0` |
| `scale` | 0 to 10,000, uniform on both axes | `1` |
| `opacity` | 0 (transparent) to 1 (opaque) | `1` |

Curves can overshoot their key values. At sampling, negative scale is clamped to zero and opacity to `[0, 1]`. Translation, rotation, and positive scale preserve curve overshoot. With column vectors, the local matrix is `T(x,y) × T(pivot) × R(rotation) × S(scale) × T(-pivot)`: the pivot is fixed by scale/rotation, then moves with translation. A pivot alone does not place a node; use constant `x` and `y` channels to position a joint relative to its parent. The world matrix is `parent.world × local`, and world opacity is `parent.world_opacity × local_opacity` (roots use their local values).

`Graph::sample(seconds)` returns entries in draw order, with roots at depth 0. The CPU stage uses the sampled world matrix for placement and local opacity to composite each subtree as a group. A node's shape and descendants are drawn together before its opacity is applied. Multiplying opacity per draw would change how overlapping shapes look. For Skia, the matrix rows are `[xx, xy, tx]`, `[yx, yy, ty]`, `[0, 0, 1]`.

Finite times outside the scene hold the first or last scene sample. Non-finite sample times, or a world matrix outside the finite `f32` range (for example, from multiplying large scales down a chain), reject the whole sample with `GraphError::Invalid`. Composition itself is in `f64`.

## Visual links

A visual link places artwork in a different draw subtree without adding another editable controller. For example, `scene.group("rear_torso", parent="hip", order=0, visual_link="torso")` emits `"visual_link": "torso"` on `rear_torso`. A `Template` link names a local ID; instantiation rewrites it to the same scene instance's ID. Parent and sibling order are still those of the visual node, not those of the source.

The link uses the source's pivot, local animated channels and additive adjustments, not its world transform or inherited opacity. It keeps its own artwork. Do not author `pivot`, `motion`, `arm`, `max_stretch`, `parent_space_target`, `socket` or sidecar deltas on the visual node; edit the source instead. Source IDs follow the normal ID syntax and must exist. A node cannot link to itself, another visual link, or a `parent_space_target` controller.

Links to arms use the source arm's solved frame, including its reach limits or stretch. The visual node is not a new arm controller, but its direct children can use sockets or deformed paths. If the source itself inherits a socket, the visual node must be a direct child of the same arm or of a visual link to that arm. This lets a rear hand inherit the same solved wrist even when its artwork is rendered before the semantic arm.

## Two-link arm controls

Add `arm` to a group, animate its `x` and `y` as the wrist **target**, then attach shapes or groups as direct socket children. This is optional in graph version 3; no migration or extra ID references are needed.

```json
[
  {
    "id": "actor--arm", "parent": null, "order": 0,
    "arm": { "shoulder": [20, 30], "lengths": [40, 35], "bend": "clockwise" },
    "motion": { "x": [[0, 75, "hold"]], "y": [[0, 50, "hold"]] }
  },
  { "id": "actor--hand", "parent": "actor--arm", "order": 0, "socket": "wrist" }
]
```

- `shoulder` is `[x,y]` in the controller's parent frame, with each coordinate in `[−10000, 10000]`. `lengths` is `[upper, forearm]` in `[0.001, 10000]` pixels per link. `bend` is `"clockwise"` (down from a rightward target ray) or `"counterclockwise"` (up). All three fields are required.
- The controller has no `shape`, uses the origin pivot (`[0,0]` or omitted), and supports only `x`, `y`, and `opacity` in motion and edits. X/Y are absolute in its parent frame, not offsets from the shoulder; missing tracks default to zero. If the controller itself inherits a socket, its target and shoulder use that frame instead.
- To opt in, add `"max_stretch": 2` to the controller node **beside** `"arm"`, not inside it. The field requires an arm and accepts only a JSON number in `[1, 8]` (no strings, booleans, or `null`). Omission or `1` keeps fixed lengths. Outside normal reach the arm straightens and lengthens both links by the same ratio, stopping at the target or the cap. The inner reach limit is unchanged.
- The controller's origin stays at the requested target, so children without a socket or deformation follow the target even when the wrist cannot reach it. A pose the solver cannot represent rejects the sample.
- `upper` starts at the shoulder and points local +X toward the elbow; `forearm` starts at the elbow and points +X toward the wrist. `wrist` starts at the solved wrist and stays level in the controller's parent frame. Stretch moves these frames but does not scale them. Each frame is applied before the child's own placement, rotation and scale; the child and its descendants retain their own motion and opacity.

### Arm-driven paths

Use `deform` when one continuous path needs to span several joints. Put the path directly under the arm controller and omit `socket`. In this example, the cubic spans shoulder to wrist, with both controls in the elbow-centered `forearm` frame:

```json
{
  "id": "actor--sleeve", "parent": "actor--arm", "order": 0,
  "shape": {
    "geometry": { "kind": "path", "commands": [
      { "op": "move_to", "to": [0, -5] },
      { "op": "cubic_to", "control1": [-12, -5], "control2": [12, -5], "to": [0, -4] }
    ] },
    "stroke": { "color": [54, 92, 130, 255], "width": 3 }
  },
  "deform": {
    "anchors": ["upper", "forearm", "forearm", "wrist"],
    "bend": { "angles": [20, 120], "commands": [
      { "op": "move_to", "to": [0, -5] },
      { "op": "cubic_to", "control1": [-8, -9], "control2": [8, -3], "to": [0, -4] }
    ] }
  }
}
```

- Give every point exactly one anchor. Read commands in order, with curve controls before the endpoint (`control1`, `control2`, `to` for a cubic); `close` has no anchor. Each coordinate is local to its anchor, using the same frames as sockets.
- Omit `bend` for a single shape that follows the solved joints. For a bend shape, use the same command op at every index, including `move_to` and `close`. All authored points obey the usual path bounds. Use `0 <= start < end <= 180` for `angles`, in degrees. The unsigned solved bend is 0° when straight and 180° when folded. Points interpolate linearly between the two shapes in anchor coordinates, holding the first below `start` and the second above `end`.
- On an elastic arm, after bend interpolation, the solver multiplies upper- and forearm-anchored X offsets by the solved extension ratio. Y offsets, both wrist offsets, and paint are unchanged. Put endpoints that must track joints at local X = 0 in the appropriate anchors; place controls along each link using rest-length X coordinates.
- The sampled points subtract the requested controller target, so the normal transform places them at the solved joints even if a manual target edit is out of reach. The sleeve's own pivot, motion, and edits still apply through its sampled transform; its fill and stroke are unchanged.

## `graph-edits.json`: manual corrections

Place this optional file beside `graph.json`:

```json
{
  "version": 3,
  "nodes": [
    { "id": "hand", "deltas": { "rotation": [[0, 0, "linear"], [0.5, -12, "hold"]] } }
  ]
}
```

IDs match exactly and are independent of node and layer order. Each optional property is an additive delta track in normalized time, with the same key and curve rules as node motion. The inclusive key bounds are ±10,000 for `x`, `y`, and `scale`; ±3,600 for `rotation`; and ±1 for `opacity`. Omitted properties add nothing. Deltas are added to sampled authored values (or defaults) before the usual scale/opacity clamps, pivot transforms, and parent composition. An edit at `0.5` applies at 2 seconds in a 4-second scene and at 4 seconds in an 8-second scene.

The sidecar is limited to 1 MiB and 4,096 unique node IDs. Unknown or duplicate fields, duplicate IDs, and invalid tracks reject the project, even for missing nodes. Valid edits for missing nodes are retained but not applied. Warnings list each missing ID once, in ascending order; if the ID returns, its edits apply again if compatible. A rotation or scale track targeting an existing arm controller is rejected; either track is still valid for an orphan. Arm X/Y deltas adjust the requested target, not the clamped wrist. A sidecar entry targeting an existing visual link is rejected; key the source instead.

Use `scene.save(new_dir, validator=..., edits_from=old_dir)` to carry the optional sidecar byte for byte without changing the source. Alternatively, pass the example's `nodes` list as `edits=[{"id": "hand", "deltas": {"rotation": [[0, -12, "hold"]]}}]` to author the sidecar from Python. Pass only one of the two options. Deltas passed to `edits` are already normalized, unlike `set_keyframes`. The SDK exposes orphan diagnostics as `trazempo.graph.GraphEditWarning` before publishing (so a warning promoted to an error also prevents publication).

## Vector shapes

```json
"shape": {
  "geometry": { "kind": "ellipse", "origin": [-8, -37], "size": [16, 16] },
  "fill": [252, 211, 139, 255],
  "stroke": { "color": [21, 43, 55, 255], "width": 3 }
}
```

| `geometry.kind` | Required geometry fields |
|---|---|
| `line` | `from`, `to`: two points. Requires `stroke` and forbids `fill`. |
| `ellipse`, `rect` | `origin`: top-left point of the bounding rectangle; `size`: `[width, height]`. |
| `path` | `commands`: 1–256 ordered command objects (see below). |
| `text` | `text`, `origin`, `size`, `align`: a single line of display text (see below). |

Points are `[x, y]` in node-local pixels: each coordinate is −10,000 to 10,000 inclusive. Sizes and stroke widths are 0.001 to 10,000 inclusive. Except for lines, supply `fill`, `stroke`, or both. Colors are `[red, green, blue, alpha]` with integer channels from 0 to 255. The antialiased raster stage draws the fill first, then a centered stroke with round caps and joins.

Each path subpath starts with `{ "op": "move_to", "to": [x, y] }`, followed by at least one segment. Segment objects have `op` and `to`: `line_to` needs no other fields, `quad_to` also takes `control`, and `cubic_to` takes `control1` and `control2` (all points). `{ "op": "close" }` closes a subpath; start another with `move_to`. Fills use the nonzero winding rule and implicitly close open subpaths; strokes close only on `close`.

### Text

```json
"shape": {
  "geometry": { "kind": "text", "text": "ENERGÍA DEL AÑO", "origin": [960, 200], "size": 96, "align": "center" },
  "fill": [246, 241, 227, 255]
}
```

- `origin` is the baseline anchor in local pixels. `size` is the unaccented capital height in local pixels, from 0.001 to 10,000 inclusive. Accents extend above that height, and a few glyphs extend below the baseline.
- `align` is `left`, `center`, or `right`: the anchor is the start, midpoint, or end of the measured width, respectively. Trazempo Faceta uses integer-width glyphs on a 12-unit capital-height grid. Width is the sum of glyph widths plus 2 units per inter-glyph gap, scaled by `size / 12`. A space is 4 units wide; leading and trailing spaces count. The measurement ignores stroke width. Base letters and their accented equivalents have the same width.
- Supported glyphs: `A–Z`, `a–z`, `0–9`, ASCII space, `ÁÉÍÓÚÜÑáéíóúüñ`, and `. , : - / + % ! ? ¡ ¿`. Lowercase uses the same capital outlines. Use precomposed Spanish characters (e.g. `Ñ`, not `N` followed by a combining tilde). Use 1–128 Unicode scalar values and at least one non-space glyph. Unsupported characters, including tabs, newlines, and other whitespace, reject the graph; there is no fallback, shaping, or line wrapping. Use separate nodes for multiple lines.
- Faceta's geometric outlines are original to this project and distributed under the same terms as the project source. They are embedded in `crates/trazempo-pose/src/graph/font.rs`; neither the loader nor the stage consults system fonts. Text uses even-odd fill for letter counters and otherwise follows the same fill, stroke, transform, and subtree opacity rules as other shapes.

In Python, pass the same shape object as a dictionary to `SceneGraph.shape(...)` (or `Template.shape(...)`); see `examples/chart.py`.

## Rust API

Use `Graph::load(dir: &Path)` for `graph.json` and its optional sidecar, or `Graph::parse(bytes: &[u8])` for an in-memory graph without edits. Both return `Result<Graph, GraphError>`. `GraphError::Read` and `GraphError::Json` wrap graph I/O and decoding errors; `GraphError::EditsRead` and `GraphError::EditsJson` do the same for the sidecar. `GraphError::Invalid` reports validation or resource-limit errors.

| API | Use |
|---|---|
| `graph::VERSION` | The supported on-disk version (`3`). |
| `Graph::canvas() -> Canvas` | Read `width` and `height` (`u32`). |
| `Graph::duration() -> f64`, `Graph::fps() -> u32` | Read timing metadata in seconds and frames per second. |
| `Graph::node(id: &str) -> Option<&Node>` | Resolve a stable ID, e.g. a parent reference or a correction target. |
| `Graph::edit_motion(id: &str) -> Option<&NodeMotion>` | Read manual delta tracks, including those for missing IDs. |
| `Graph::with_adjustment_key(id: &str, property: AdjustmentProperty, time: f64, delta: f64) -> Result<Graph, GraphError>` | Make an in-memory graph with one added or replaced manual key. |
| `Graph::adjustment_bytes() -> Option<&[u8]>` | Borrow the exact validated v3 sidecar bytes; `None` means no sidecar. |
| `Graph::with_adjustments(bytes: Option<&[u8]>) -> Result<Graph, GraphError>` | Preview or restore a validated sidecar snapshot; `None` uses only generated motion. |
| `Graph::warnings() -> impl Iterator<Item = String> + '_` | Read orphan-edit diagnostics without the `warning: ` prefix. Loading and sampling do not print. |
| `Graph::draw_order() -> impl ExactSizeIterator<Item = &Node>` | Walk parents before children, in drawing order. |
| `Graph::sample(seconds: f64) -> Result<Vec<SampledNode<'_>>, GraphError>` | Read each node, its depth, and its local and world `Transform` and opacity. |
| `Graph::sample_shape(id: &str, seconds: f64) -> Result<Option<Cow<'_, Shape>>, GraphError>` | Borrow a static shape or compute an owned deformed path by sampling only its parent arm. Returns `None` for a missing or shapeless node. Render, pick, or outline the result with the same node transform and time from `Graph::sample`. `Node::shape()` still returns the authored shape. |
| `Graph::sample_arm(id: &str, seconds: f64) -> Result<Option<ArmSample>, GraphError>` | Read the adjusted, unclamped `target` and solved `joints` in the controller's parent frame. Subtract `target` from each joint to place it in controller-local coordinates. Returns `None` if the node is missing or has no arm. |
| `Node::arm() -> Option<&Arm>`, `Node::socket() -> Option<Socket>` | Read authored rest geometry and the inherited socket selection. |
| `Node::max_stretch() -> Option<f64>` | Read the authored controller cap, or `None` when omitted. |
| `Node::id() -> &str`, `Node::parent() -> Option<&str>`, `Node::order() -> i32` | Read identity, parent ID, and sibling order. |
| `Node::pivot() -> Point`, `Node::motion() -> Option<&NodeMotion>` | Read the effective pivot and any authored `timeline::Channel<f64>` values. |
| `Node::shape() -> Option<&Shape>` | Read the drawable's `geometry()`, `fill()`, and `stroke()`. For text, `Geometry::text_outlines()` yields the positioned contours. |
| `Transform::map_point(Point) -> Point` | Apply the affine matrix to one point. |
| `trazempo_viewer::graph_stage::GraphStage::new(graph: &Graph)` | Create the offscreen Skia CPU stage at the graph's native size. |
| `GraphStage::render(seconds: f64) -> RenderResult<&[u8]>` | Sample and rasterize over transparent black into tightly packed, top-down, premultiplied RGBA8. Author an opaque root shape for a solid backdrop. |

The stage limits simultaneously active opacity layers to 256 MiB of worst-case RGBA storage, separate from the base canvas. Viewer/export routing, including where to display the loader's warnings, is separate. Legacy `Project` and Scout drawing remain unchanged.

### Preview a manual adjustment in memory

Choose `graph::AdjustmentProperty::{X, Y, Rotation, Scale, Opacity}`. Use the same seconds as playback, then divide by `graph.duration()`: at 24 fps in a four-second scene, frame 48 is `0.5`. Pass the desired local property minus its sampled **authored** value (or the channel default), not the difference from the already adjusted pose. The sampler still applies the existing pivot and scale/opacity clamps.

```rust
let seconds = f64::from(frame) / f64::from(graph.fps());
let candidate = graph.with_adjustment_key(
    "hand", trazempo_pose::graph::AdjustmentProperty::Rotation,
    seconds / graph.duration(), -12.0,
)?;
let pose = candidate.sample(seconds)?;
```

An exact time match replaces only the delta token and keeps the outgoing curve, including Bézier controls. New keys use a linear outgoing curve. The target must exist. Key edits leave other tracks byte for byte, including orphan tracks. The candidate is validated with the existing sidecar rules; a candidate over 1 MiB is rejected without altering the original graph. These APIs do not read or write files.

For explicit timeline edits, use these methods on `Graph`; each returns `Result<Graph, GraphError>` and leaves the receiver and files unchanged:

| Method | Effect on a manual track |
|---|---|
| `with_inserted_adjustment_key(id, property, time, delta)` | Insert a linear key; reject an exact time collision instead of replacing. |
| `with_moved_adjustment_key(id, property, from, to)` | Move an existing key with its delta and outgoing curve. Reject an occupied destination; a move to itself preserves the exact snapshot. |
| `with_deleted_adjustment_key(id, property, time)` | Delete an existing key. If it was the last key, omit that track and omit the target entry if it has no other tracks. |
| `with_adjustment_curve(id, property, time, curve)` | Set an existing key's outgoing `timeline::Curve`, including `Bezier([x1, y1, x2, y2])` controls. |

Use finite normalized times in `[0, 1]`; no snapping to frame boundaries occurs. Lookup is by exact time on a manual track, not authored motion. Only the chosen node and property are edited; other tracks, including those for missing nodes, keep their values and curves. The same sidecar bounds apply to new deltas and curves.

Use the candidate as the graph for sampling, rendering, and manual timeline lanes. Keep the pre-gesture graph or copy its optional `adjustment_bytes()` for cancellation and undo; store the committed candidate's bytes for redo or a later save. A loaded or restored snapshot retains its exact input bytes; a key edit creates newly encoded bytes. The caller owns gesture grouping and disk publication.

### Preview the stickman fixture

From the repository root on macOS, opt in to the integration test's four-frame contact sheet. The output path must be in the system temp directory and must not exist yet. The original fixture authors an opaque background, so the premultiplied output can be converted directly:

```sh
preview=$(mktemp -d)
TRAZEMPO_STICKMAN_CONTACT_RGBA="$preview/stickman-contact.rgba" cargo test --locked --offline --manifest-path apps/viewer/Cargo.toml --test graph_stage stickman_walks_and_waves_from_authored_data -- --exact
ffmpeg -f rawvideo -pixel_format rgba -video_size 768x128 -i "$preview/stickman-contact.rgba" -frames:v 1 -update 1 "$preview/stickman-contact.png"
```

### Preview the animated chart

From the repository root on macOS, author *Energía del año* at 1920×1080, 4 seconds, 24 fps. This opt-in test renders the actual Python-authored graph through `GraphStage`, checks the title and bar reveal, and writes four native-size RGBA frames (0, 21, 40, 95). Paths must be in the system temp directory and the raw output file must not exist yet. The contact sheet arranges those four frames from left to right, then top to bottom.

```sh
cargo build --offline --locked --example validate_graph
scratch=$(mktemp -d)
PYTHONPATH=sdk/python python3 -B examples/chart.py --validator target/debug/examples/validate_graph "$scratch/chart"
TRAZEMPO_CHART_PROJECT="$scratch/chart" TRAZEMPO_CHART_PREVIEW_RGBA="$scratch/chart.rgba" \
  cargo test --locked --offline --manifest-path apps/viewer/Cargo.toml --test graph_text previews_authored_chart -- --ignored --exact
ffmpeg -n -f rawvideo -pixel_format rgba -video_size 1920x1080 -i "$scratch/chart.rgba" \
  -vf 'scale=960:540,tile=2x2' -frames:v 1 -update 1 "$scratch/chart-contact.png"
```
