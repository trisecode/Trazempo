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
    { "id": "hand", "parent": "actor", "order": 0 },
    { "id": "title", "parent": null, "order": 10 },
    { "id": "actor", "parent": null, "order": 0 }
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

Every field is required, including `parent` on roots. Unknown and duplicate fields, positional arrays in place of objects, trailing values, and malformed JSON are rejected. The UTF-8 document is limited to 1 MiB (1,048,576 bytes), including whitespace. The node limit also bounds hierarchy depth; the loader does not recurse through parent links.

## Rust API for later tasks

Use `Graph::load(dir: &Path)` for `dir/graph.json`, or `Graph::parse(bytes: &[u8])` for an in-memory document. Both return `Result<Graph, GraphError>`. `GraphError::Read` wraps I/O errors (including a missing file), `GraphError::Json` wraps decoding and schema errors, and `GraphError::Invalid` reports graph validation or resource-limit errors.

| API | Use |
|---|---|
| `graph::VERSION` | The supported on-disk version (`3`). |
| `Graph::canvas() -> Canvas` | Read `width` and `height` (`u32`). |
| `Graph::duration() -> f64`, `Graph::fps() -> u32` | Read timing metadata in seconds and frames per second. |
| `Graph::node(id: &str) -> Option<&Node>` | Resolve a stable ID, e.g. a parent reference or a correction target. |
| `Graph::draw_order() -> impl ExactSizeIterator<Item = &Node>` | Walk parents before children, in drawing order. |
| `Node::id() -> &str`, `Node::parent() -> Option<&str>`, `Node::order() -> i32` | Read identity, parent ID, and sibling order. |

This is the persistence foundation only. It does not yet define animation tracks, drawable shapes, text, manual corrections, viewer routing, or export. Legacy `Project` remains separate.
