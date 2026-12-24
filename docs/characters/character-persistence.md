# Keep character edits when regenerating a project

Use **Save Copy** in the native editor, then pass the saved directory to the SDK as `edits_from`. Reopening the copy restores its committed character edits and matching Undo/Redo history. Regenerating into a new directory carries the edits, not the old history or template.

## Save, reopen, regenerate

1. Open a graph v3 project. Select a character (or a layer inside it) and edit its proportions, pocket visibility, or pose. These are local edits, not changes to the Python character definition.
2. Choose **Save Copy** and reopen the new `-edited` sibling to verify the result. The source project stays unchanged. Save Copy writes committed edits even when the editor is showing **Compare: Original**.
3. In Python, build the new scene with the desired duration or proportions. Keep the instance namespaces and control IDs you want to carry forward; save to a new path:

   ```python
   scene.save("courier-retimed", validator=validator, edits_from="courier-edited")
   ```

4. Open `courier-retimed`. Look for **Warning: Missing IDs**. The SDK also emits a `GraphEditWarning`, and the validator and headless renderer name each missing target on stderr. Other valid edits still apply. If the ID comes back in a later regeneration, the retained edit can apply again.

| File | What persists |
| --- | --- |
| `graph.json` | Generated graph. Save Copy keeps it byte-for-byte; the SDK writes a new one when regenerating. |
| `graph-edits.json` | Per-ID deltas keyed by normalized time. For example, a key at 25% moves from 0.50 s to 0.75 s in a 2 s → 3 s retime. The deltas apply over the new generated values; they are not absolute poses or contact-aware retargeting. |
| `editor-history.bin` | Editor-only Undo/Redo, bound to the exact graph and edits. The SDK does not carry it. The editor ignores a stale copy without discarding valid edits. |

## Reproduce the windowless regression

From the repository root on macOS, with Python 3, the cached `target/debug/examples/validate_graph` and `apps/viewer/target/debug/graph-frames`, and the matching Rust/Xcode toolchain:

```sh
cargo test --locked --offline --manifest-path apps/viewer/Cargo.toml --test character_persistence
PYTHONPATH=sdk/python:examples python3 -B apps/viewer/tests/character_persistence/prove.py
```

The second command compiles and runs the same Rust integration test from the viewer's cached libraries and prints the proof. It does not invoke Cargo. For a nonstandard cache, use `TRAZEMPO_VALIDATOR` and `TRAZEMPO_RENDERER` for the executables and `TRAZEMPO_VIEWER_RLIB` and `TRAZEMPO_POSE_RLIB` for a matching Rust library pair. Graphs and renders are created in private system temporary storage; no project windows open and no exports are rewritten. If the local v0.6.1 archive is present, its largest raw render needs about 1.6 GB of temporary space.

### What to expect

- A real painted SDK pair starts with two short profiles. Save/reopen restores the edited lead's pixels and both history directions. The generated graph and the source project remain byte-identical.
- The regenerated lead uses broad proportions (76/71 → 100/99 px arm segments) in a 3 s clip. At 4 fps the two scale keys move from frames 2/6 to 3/9. The hand retains its −40° edit over a new 70° generated value, giving 30°. After a saved history file is placed next to the regenerated graph, both history directions stay unavailable and the edited pixels remain unchanged.
- The missing `courier--pocket-stitch` is named by the SDK, validator, renderer, and native workspace graph. A new pocket edit fails without changing the remaining detail, pixels, sidecar, or history. The original edit survives and is recognized again when the ID returns.
- At 880×620, **197,872** lead-half pixels change across the saved clip and **399,479** across the regenerated clip, with **zero** witness-half pixel changes. The regression checks that the lead changes and the witness does not; the counts are observations, not renderer tolerances.
- The tracked `stickman` project validates and renders 48 frames. If `exports/trazempo-v061` is available, all seven reference projects validate and their 896 rendered frames match the published [graph and RGBA hashes](../characters-v07.md#reference-hashes). The test reports when the untracked archive is unavailable.

See the [viewer project workflow](../../apps/viewer/README.md) and [instance isolation](character-instances.md) for more on stable IDs and local overrides.
