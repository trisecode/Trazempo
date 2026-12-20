# Author a sequence from existing shot projects

A sequence is an ordered list of frame ranges from existing [v3 graph projects](graph.md). Saving adds one `sequence.json` to the sequence root. It does not copy, edit, or migrate the shot projects.

## Save and reopen

Put your shot directories inside an existing sequence root, for example `montage/shots/arrival/graph.json` and `montage/shots/door/graph.json`. This example uses two three-second sources at 1920×1080 and 24 fps. With `sdk/python` on `PYTHONPATH`, pass the local `validate_graph` executable explicitly to both operations:

```python
from trazempo.sequence import Sequence

validator = "target/debug/examples/validate_graph"
sequence = Sequence(1920, 1080, 24)
sequence.add_shot("arrival", "shots/arrival", 0, 72)
sequence.add_shot("door", "shots/door", 0, 72)
sequence.save("montage", validator=validator)

reopened = Sequence.open("montage", validator=validator)
assert reopened.snapshot() == sequence.snapshot()
```

`add_shot` appends in playback order. Different shot IDs may reuse the same source. `snapshot()` returns a detached manifest object without accessing the filesystem. `save` returns the root as a `Path` and fails if `sequence.json` already exists; `open` is read-only. These operations use symlink-safe directory-relative I/O on macOS/Linux.

## `sequence.json` v1

```json
{
  "version": 1,
  "canvas": { "width": 1920, "height": 1080 },
  "fps": 24,
  "shots": [
    { "id": "arrival", "project": "shots/arrival", "in_frame": 0, "out_frame": 72 },
    { "id": "door", "project": "shots/door", "in_frame": 0, "out_frame": 72 }
  ]
}
```

| Field | Required value |
| --- | --- |
| `version` | Integer `1`. |
| `canvas.width`, `canvas.height` | Integers in `1..8192`. Every source must match both dimensions. |
| `fps` | Integer in `1..240`. Every source must match it. |
| `shots` | Ordered array of 1–4096 shot objects. |
| `id` | Unique, case-sensitive ASCII string matching `[A-Za-z0-9_-]{1,64}`. |
| `project` | Nonempty UTF-8 path relative to the sequence root, using `/` between directory names. No empty, `.` or `..` components, backslashes, colons, control characters, or symlinks. The directory must contain a regular `graph.json` file. |
| `in_frame`, `out_frame` | Source-local integer frame indices satisfying `0 <= in_frame < out_frame <= source frame count`. The first is included; the last is excluded. |

Every field shown is required. Unknown or duplicate fields are rejected at every level. The UTF-8 manifest is capped at 1 MiB (1,048,576 bytes), including whitespace.

A source frame at index `i` samples at `i / fps` and must be strictly before the source duration. The native viewer starts with `ceil(duration * fps)` and corrects floating-point boundary errors on the sample grid. For example, 1.1 seconds at 100 fps has 110 frames, not 111.

Both operations validate bounded reads of each referenced v3 `graph.json` and any `graph-edits.json` with the native validator, using temporary copies of the exact bytes read. The sequence root, manifest, source directories and those graph files must not be symlinks. Existing v3 projects are used as-is; legacy `scene.json` files are neither opened nor converted. Manifest and range errors raise `ValueError`, native graph rejections raise `trazempo.graph.GraphError`, and filesystem or validator launch failures raise `OSError`.

## Native exposure lookup

Open the sequence with `Sequence::open(root)` and keep `let clock = sequence.clock();`
while the montage is unchanged. `clock.resolve(global)` returns the shot index and
absolute local frame, even when two shots reuse a source. For two 72-frame shots
starting at source frame zero, 71 resolves to `(0, 71)`, 72 to `(1, 0)`, and
144 to `None`. No seek depends on the previous frame. The index takes O(shots)
space and lookup takes O(log shots) time.
