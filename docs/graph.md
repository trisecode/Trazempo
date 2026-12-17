# Load a v3 scene graph

Place `graph.json` in the scene directory and load it with `trazempo_pose::graph::Graph::load`. The module is available with the `persistence` feature. Loading is read-only: it does not open, create, or update legacy `scene.json` or `edits.json`, and it does not fall back to them if `graph.json` is missing.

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

`Graph::sample(seconds)` returns entries in draw order, with roots at depth 0. A renderer using nested Skia groups can pop to the entry's depth before pushing its local matrix and local opacity; for each next sibling the prior subtree is already complete. A renderer drawing directly in scene coordinates can instead use the world matrix and opacity. Multiplying opacity per draw is not equivalent to isolated group opacity for overlapping draws. For Skia, the matrix rows are `[xx, xy, tx]`, `[yx, yy, ty]`, `[0, 0, 1]`.

Finite times outside the scene hold the first or last scene sample. Non-finite sample times, or a world matrix outside the finite `f32` range (for example, from multiplying large scales down a chain), reject the whole sample with `GraphError::Invalid`. Composition itself is in `f64`.

## Rust API

Use `Graph::load(dir: &Path)` for `dir/graph.json`, or `Graph::parse(bytes: &[u8])` for an in-memory document. Both return `Result<Graph, GraphError>`. `GraphError::Read` wraps I/O errors (including a missing file), `GraphError::Json` wraps decoding and schema errors, and `GraphError::Invalid` reports graph validation or resource-limit errors.

| API | Use |
|---|---|
| `graph::VERSION` | The supported on-disk version (`3`). |
| `Graph::canvas() -> Canvas` | Read `width` and `height` (`u32`). |
| `Graph::duration() -> f64`, `Graph::fps() -> u32` | Read timing metadata in seconds and frames per second. |
| `Graph::node(id: &str) -> Option<&Node>` | Resolve a stable ID, e.g. a parent reference or a correction target. |
| `Graph::draw_order() -> impl ExactSizeIterator<Item = &Node>` | Walk parents before children, in drawing order. |
| `Graph::sample(seconds: f64) -> Result<Vec<SampledNode<'_>>, GraphError>` | Read each node, its depth, and its local and world `Transform` and opacity. |
| `Node::id() -> &str`, `Node::parent() -> Option<&str>`, `Node::order() -> i32` | Read identity, parent ID, and sibling order. |
| `Node::pivot() -> Point`, `Node::motion() -> Option<&NodeMotion>` | Read the effective pivot and any authored `timeline::Channel<f64>` values. |
| `Transform::map_point(Point) -> Point` | Apply the affine matrix to one point. |

This API does not draw shapes or text, store manual corrections, or route viewer and export requests. Legacy `Project` remains separate.
