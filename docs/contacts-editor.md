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

## Lane

The contacts lane mounts only when the opened project carries the sidecar
(legacy projects are unchanged). From left to right the header holds the
Undo Contacts / Redo Contacts / Regenerate controls, two numeric offset
fields, and a status banner. Below it, every contact draws as a bar: gold
for manual contacts, mint for generated ones, salmon when the current
offset is unreachable. The bar carries the grip label.

During the Original comparison the lane hides and ignores the pointer.

## Editing

- **Click** a bar to select the contact and seek the playhead into its
  interval. Overlapping intervals resolve to the narrowest bar.
- **Drag the bar body** to move `t0` and `t1` together; both ends snap to
  whole frames and the frame span is preserved, clamped to the scene.
- **Drag an edge** to trim that end to the frame under the pointer; the
  interval never inverts or leaves the scene.
- **Type a new offset** into the dx/dy fields and press Enter.
- Press **Esc** at any time to cancel a drag.

## Warnings

An offset whose magnitude `√(dx² + dy²)` exceeds `reach_margin` marks the
contact as **unreachable**: the bar tints salmon and the banner reads
`… · unreachable: exceeds reach margin N`. The edit is still accepted —
the warning is non-blocking, because an unreachable hold may be the best
available correction.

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
- Exports do not stage contacts; the sidecar stays a project file.
