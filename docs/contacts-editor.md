# Contacts Editor

The macOS editor lane for actor–prop contact intervals (Trazempo v0.11, task
T8 / spec S8). It reads an optional `contacts.json` sidecar next to
`graph.json`, draws every contact as a bar on its own lane below the audio
rows, and lets you correct time and offset without regenerating the SDK
proposal.

## Sidecar format

`contacts.json` (v1, optional, ≤ 512 KiB):

```json
{
  "version": 1,
  "contacts": [
    {
      "id": "close",
      "prop_id": "box",
      "grip": "handle",
      "actor_id": "pip",
      "hand": "near",
      "t0": 0.25,
      "t1": 0.5,
      "offset": [3, 4],
      "reach_margin": 90
    }
  ]
}
```

- `id`, `prop_id`, `grip`, `actor_id` are nonempty IDs of 1–64 ASCII
  letters, digits, `-` or `_`; IDs are unique across the document.
- `hand` is `"near"` or `"far"`.
- `t0` and `t1` are seconds on the scene clock: finite, within
  `[0, duration]`, with `t0 < t1`.
- `offset` is a finite prop-space pixel correction `[dx, dy]`.
- `reach_margin` is a finite, nonnegative pixel reach budget.
- A document holds at most **256 contacts**.

Records edited in the editor are **manual overrides** and persist with a
`"manual":true` flag; untouched records are generated. Both survive Save
Copy and reopen.

## Wrist bindings

For a positional correction, use the actor namespace (`vela` binds `near`
and `far` to `vela--near_arm` and `vela--far_arm`) and the prop root node ID
(such as `front-door-door` or `parcel-box`). `handle`, `left`, and `right`
use the centers of the prop's `-handle`, `-handle-left`, and `-handle-right`
rectangular child markers, respectively. The wrist target follows the
moving grip; dx/dy rotate and scale with the prop. This supports ordinary
transforms, including the camera, above the prop and the arm. Unsupported
bindings remain editable metadata and do not move the rig.

Manual rows and generated nonzero offsets drive the wrist IK. A generated
zero-offset row leaves the authored wrist motion unchanged. A time-only
manual edit still moves the contact to the new interval. Every frame in `[t0, t1)` receives the full correction, including when a
boundary falls between frames. The approach and release blends use only
the gap from the preceding exposure to each exact boundary. If corrections overlap on one wrist, manual
rows take priority, then the later start (then the lexically larger ID on
an exact tie). Contact edits do not move the prop or rewrite animation keys.

## Lane

The contacts lane mounts only when the opened project carries the sidecar
(legacy projects are unchanged). From left to right the header holds the
Undo Contacts / Redo Contacts / Regenerate controls, two numeric offset
fields, and a status banner. Below it, every contact draws as a bar: gold
for manual contacts, mint for generated ones, salmon when the current
offset is unreachable. The bar carries the grip label.

During playback the bars remain visible but read-only. The contact lane no
longer requests a full timeline repaint when playback starts.
During the Original comparison the lane hides and ignores the pointer.

When a contact project has audio, the editor can render ahead into three
recycled full-resolution buffers (32 MiB combined limit). Only the frame
requested by the native clock can be displayed. An unavailable frame,
changed graph or changed layer visibility falls back to synchronous drawing.
This is a preview optimization; export does not read this buffer queue.

On macOS, the contact project's initial preview transport prepares the
output and schedules playback from zero 1.5 seconds ahead on the device clock.
This leaves time to present the first frame. No silence is added to the mix.
Pausing during this lead cancels the scheduled player. Starts at nonzero
positions and projects without contacts retain immediate playback.

## Editing

- **Click** a bar to select the contact and seek the playhead into its
  interval. Overlapping intervals resolve to the narrowest bar. Click again to cycle
  coincident grips; dragging keeps the selected grip.
- **Drag the bar body** to move `t0` and `t1` together; both ends snap to
  whole frames and the frame span is preserved, clamped to the scene.
- **Drag an edge** to trim that end to the frame under the pointer; the
  interval never inverts or leaves the scene.
- **Type a new offset** into the dx/dy fields and press Enter.
- Press **Esc** at any time to cancel a drag.

## Warnings

For a bound grip, the editor can check whether the arm can reach its full
requested target at the playhead time (clamped to the interval). The solver
respects the authored arm lengths, stretch, and joint limits. For an
unsupported legacy row, the warning uses `√(dx² + dy²) > reach_margin`.
Warnings are non-blocking. The solver clamps a reachable portion of a valid
request; a singular or unrepresentable target leaves the authored pose in
place.

## Regenerate

Copy a `contacts.json` proposal from the SDK pipeline and press
**Regenerate**: the generated contacts are replaced wholesale by the
proposal's contacts while every manual override survives by ID (its
corrected times and offset stay in force). Applying the identical proposal
again is a no-op and writes no history; an out-of-bounds proposal is
rejected without touching the document.

## Undo, redo, and saving

- Contact edits have their own session-only undo/redo stack (32 entries),
  independent of the graph adjustment, audio, and dialogue stacks. Nothing
  is persisted for undo history.
- **Save Copy** rewrites the sidecar as canonical v1 JSON (with
  `"manual":true` where an override exists) and reopens byte-identical.
- Like dialogue scores, a recognized sidecar is compared by content: a
  metadata-only touch or an identical replacement keeps pending edits
  savable. Different bytes (or a missing/unsafe file) reject Save Copy with
  `contacts.json changed since open; reopen the project` and publish nothing.
- Preview and export solve the same wrist constraints. Original comparison
  displays the authored take without applying contacts; export always uses
  the committed Edited state. Exports do not stage `contacts.json`; the
  sidecar stays a project file.

On macOS, projects with contacts and audio present the full canvas through
an IOSurface-backed layer. Each submission copies premultiplied RGBA into a
fresh BGRA surface, respecting row padding. Core Animation retains that
surface independently of the next bitmap update. The timeline, controls,
and selection overlays remain AppKit views. This does not change exports.

The transition from paused frame zero to playing frame zero presents the
opening pose and redraws the counter and playhead during the device lead.
Further polls of that frame do not repeat the transition. The opening-01
check of `exports/trazempo-v011-corrected/project` recorded 600/600 visible
AppKit submissions, maximum absolute offset 899 samples (18.729 ms) and
native EOF at 1,200,000 samples. This measures submissions against the
48 kHz player, not physical display scan-out or acoustic onset.
