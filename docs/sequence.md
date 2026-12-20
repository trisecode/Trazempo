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
assert sequence.frame_count == 144
sequence.save("montage", validator=validator)

reopened = Sequence.open("montage", validator=validator)
assert reopened.snapshot() == sequence.snapshot()
```

`add_shot` appends in playback order. Different shot IDs may reuse the same source. `snapshot()` returns a detached manifest object without accessing the filesystem. `save` returns the root as a `Path` and fails if `sequence.json` already exists; `open` is read-only. These operations use symlink-safe directory-relative I/O on macOS/Linux.

## Transitions

Omit the keyword-only `transition` argument or pass `None` for a hard cut. To dissolve into the second shot, replace its `add_shot` call above with:

```python
sequence.add_shot("door", "shots/door", 0, 72, transition={"kind": "dissolve", "frames": 12})
assert sequence.frame_count == 132
```

The transition overlaps the last `N` trimmed frames of the previous shot with the first `N` trimmed frames of the incoming shot. Both endpoints count toward `N`: the first frame shows only the previous shot, and the last shows only the incoming shot. A `dissolve` blends the two shots; `fade_black` requires an odd `N` so the middle frame is exactly black.

The first shot cannot have a transition. For each shot, the sum of its incoming overlap and the next shot’s incoming overlap cannot exceed its trimmed length. Equality is allowed and leaves no frames outside the overlaps. Invalid `add_shot` calls leave the sequence unchanged. The read-only `frame_count` property is the sum of all trimmed lengths minus each overlap once (zero for an empty sequence).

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
| `transition` | Optional incoming transition object on a shot, with exactly `kind` (`"dissolve"` or `"fade_black"`) and `frames` (an integer ≥ 3; odd for `"fade_black"`). Omit the field for a hard cut; JSON `null` is invalid. |

All fields except `transition` are required. Hard-cut shots still save in the original v1 shape. Unknown or duplicate fields are rejected at every level. The UTF-8 manifest is capped at 1 MiB (1,048,576 bytes), including whitespace.

A source frame at index `i` samples at `i / fps` and must be strictly before the source duration. The native viewer starts with `ceil(duration * fps)` and corrects floating-point boundary errors on the sample grid. For example, 1.1 seconds at 100 fps has 110 frames, not 111.

Both operations validate bounded reads of each referenced v3 `graph.json` and any `graph-edits.json` with the native validator, using temporary copies of the exact bytes read. The sequence root, manifest, source directories and those graph files must not be symlinks. Existing v3 projects are used as-is; legacy `scene.json` files are neither opened nor converted. Manifest and range errors raise `ValueError`, native graph rejections raise `trazempo.graph.GraphError`, and filesystem or validator launch failures raise `OSError`.

## Native exposure lookup

Open the sequence with `Sequence::open(root)` and keep `let clock = sequence.clock();`
while the montage is unchanged. `clock.resolve(global)` returns the shot index and
absolute local frame, even when two shots reuse a source. For two 72-frame shots
with a hard cut and starting at source frame zero, 71 resolves to `(0, 71)`, 72 to `(1, 0)`, and
144 to `None`. No seek depends on the previous frame. The index takes O(shots)
space and lookup takes O(log shots) time.

## Edit a montage on macOS

Run `trazempo-editor PROJECT` with the folder containing `sequence.json`.
Use the ruler or enter a zero-based global frame and press Return. The
caption shows the source frame and shot ID for each visible exposure. During
an overlap both source positions are shown. Select a shot block to edit it.

- **Move Left / Move Right** moves the selected shot one position.
- **Apply Trim** sets inclusive In and exclusive Out in source frames.
- **Apply Transition** changes the selected shot’s incoming overlap. The
  first shot must start without a transition.
- **Undo / Redo** (`⌘Z` / `⇧⌘Z`) steps through montage edits.
- **Save Copy** (`⌘S`) creates an editable sibling without replacing the
  original. Apply pending field changes before saving. Open the saved path
  to continue working from that copy.

The preview uses source-project corrections. To change a character pose,
open the individual graph project rather than changing the montage trim.

## Play and export

**Play** starts at the displayed frame. **Pause** holds that frame; pressing
Play at the last frame restarts the sequence. A seek or edit stops playback.
The player uses the 48 kHz mix clock, not a timer that advances one picture
per event. Rendered frames are prepared ahead in a bounded queue. The
renderer keeps at most two source graphs, including both sides of a blend.
At 1080p a single shot queues up to six pictures (47.5 MiB of RGBA).
Multi-shot playback prepares up to twelve (95 MiB, half a second at 24 fps)
so the renderer can open the next shot before the cut. Larger canvases reduce
the count to fit 96 MiB, with a minimum of one picture.
This bound is for queued pictures, not total memory: the mixer also retains
referenced audio and the native player prepares the full stereo WAV (about
11 MiB per minute).

**Export MP4** renders the full montage, not just the selected shot or the
range after the playhead. The export uses the shot order, trims and transitions
at the time you start it. Leave source folders and audio files unchanged while
playing or exporting. **Cancel Export** stops a pending export. After a missing
resource error, restore the referenced file before starting a new export.
Find `sequence.mp4` inside the new `PROJECT-export` sibling shown in the
status bar. Existing destinations are skipped, never replaced.

Playback and export check all shot projects before starting, including shots
outside the read-ahead queue. An unrecognized `dialogue.json` blocks movie
export. Preserve that draft and resolve it in a separate project copy before
exporting. These checks assume files remain stable during each operation.
