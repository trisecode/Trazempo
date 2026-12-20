# Vela: compare contact against the corrected take

Use **0.031196 px** as the measured door control, not the `0.007012` in the v0.13 movie metadata. Neither value is a new tolerance. An accurate wrist can still hide a bad drawing.

## A3 decision, 2026-12-20

Approved the door-to-wave action in cartoon, anime and minimal, including the revised anime contrast. In the local packet, play `contrast/Styles.mp4` for the final comparison. Open `editor/cartoon-edited/`, `contrast/anime-edited/` or `editor/minimal-edited/` to inspect the separate wrist correction. The clips show the authored performance, not the optional correction. Check `Review.sha256` and `Contrast.sha256` from the packet root. The decision covers this action only, not full-body replacement, other actors, audience testing or A4.

## Reproduction, 2026-12-20

Keep the project, target table and audit binary together. The archived audit opens the editor display graph. For each active contact it projects the hand origin and the rectangle center through their respective world transforms. Sample every 1/96 second, including the start and excluding the end. Record the maximum Euclidean distance per pair **before** taking the maximum across the shot.

| Shot | Pair with largest error | Earlier project | Corrected / v0.13 | Pair samples | All samples |
| --- | --- | ---: | ---: | ---: | ---: |
| 02 | Vela near hand → door handle | 0.007012 px | 0.031196 px | 164 | 2,084 |
| 04 | Oro near hand → right box handle | 0.166045 px | 0.166026 px | 320 | 872 |

Each packaged `metrics.json` contains the same shot records as `target/v012/take.ukvMM6/shots.json`. Replaying the two earlier projects reproduces those numbers. Replaying the six packaged style/shot pairs reproduces the archived check logs. The corrected entrance independently matches all three shot 02 contact rows. All nine runs used one binary and matching target tables. The difference is the input take, not the distinction between a pair and an aggregate.

For `shot02`, compare `vela--near_hand` at `(0, 0)` against `front-door-door-handle` at `(218, -448)` in their respective local coordinates. The interval is `[39, 80)` in local frames at 24 fps. Check the release and neighboring poses separately. Do not pin the free wave to its historical wrist position.

## Cartoon pilot

`examples.vela_cartoon.cartoon_take(graph, contacts, catalog_dir)` returns a detached v3 document. Pass a v0.13 cartoon, anime or minimal shot 02 graph, the `contacts` list from its `contacts.json`, and the approved A2 directory containing `Catalog.json`. Only the exported A2 hand tile subset is supported; this is not an SVG importer. Save into a fresh copy, retain sidecars and validate with `validate_graph` before opening. Run `python3 -B -m unittest examples.test_vela_cartoon` from the repository root.

The five drawings replace the near glove and cuff, not the entire character. A short sleeve variant makes room for the grip. During contact the rear palm follows the door behind the real handle; fingers follow the wrist in front. At frame 80 the rear palm disappears and the released hand follows the free wrist. No contact proxy from the initial feasibility study is used. The original hand trajectory remains the control. `pilot/Compare.mp4` shows frames 20–151 at 24 fps without audio. The comparison is not approval to extend the pilot to the cast.

## Variants and turn control

The example selects hand geometry using Vela’s authored preset. All fifteen sets of hand paths differ before painting. The three takes retain the rest of the v0.13 characters, including their original heads, braids and boots. This is not full-body integration of the A2 model sheets.

Shot 03 is an unchanged turning control. With camera projection removed, the supporting sole stays at y=980 during frames 1–15. Track the handoff near frame 8, not the difference between two depth labels. The supporting heel moves up to 2.46 px horizontally, the ankle 11.22 px and the projected toe 31.07 px as the boot turns. Neither this measurement nor the 42 px difference between A2 stills proves zero slip or measures sliding of a new A2 boot. See `turn/checks.json` and `turn/Controls.png`.

## Anime shadow revision

`contrast/Compare.mp4` compares the first anime take (left) with the revised take (right). `contrast/Detail.png` shows frames 79, 80, 83, 86 and 89, before above and after below. Use `contrast/anime` and `contrast/anime-edited` for the revision; keep `styles/anime` and `editor/anime-edited` as controls. The warm rim and lighter glove fill affect only the front grip and opening silhouette. The latter is also used when lowering the hand from frame 142. All path commands, the cuff, handle, crease lines, other poses and event times are unchanged.

For frames 80–89 the mean absolute luma difference from the blue door shadow rose from 16.01 to 25.93 on an 8-bit scale. Compare the same pixels from the original glove footprint against a third render with the glove hidden. Average each frame first, then the ten frame means. See `contrast/metrics.json` for the mask and individual measurements. This measures local separation, not audience recognition. Frame 90 matches the previous render byte for byte.

## Editor checks

`editor/{cartoon,anime,minimal}-edited` contain the guarded adjustment. Reopen the directory, not just `graph.json`: the adjustment lives in `graph-edits.json`. Compare contact records by ID. Save Copy sorts the records, but retains all three IDs and their complete values. Graph bytes, audio metadata and assets match the originals. A separate missing-cuff test preserved the orphaned adjustment and reported its missing target. Changing paint in the editor does **not** reselect an A2 drawing; select the authored preset when building the take.

E1 compared the two unstyled shots with the pre-style renderer and checked the three paint-only controls against 721 sampled times each. See `e1/` for the RGBA digests, parser boundary pairs and native tests. The real shot 02 has no dialogue sidecar or authored turn. To exercise those together with a manual wrist key, linked sleeve, style history and silent export while viewing Original, run `cargo test --manifest-path apps/viewer/Cargo.toml --test editor_style linked_sleeve_survives` on macOS with FFmpeg. The eight-frame fixture is a persistence test, not a second performance. The separate real cartoon export contains 240 silent frames. The decoded PNG stream matched the reopened edit and differed from the unedited source (`e2/rgba.log`, in that order).

## Local evidence

The untracked packet is `exports/trazempo-a3.6Zd4e94w/`. From the repository root:

```sh
packet=exports/trazempo-a3.6Zd4e94w
(cd "$packet/baseline" && shasum -a 256 -c FROZEN.sha256)
apps/viewer/target/release/audit "$packet/baseline/corrected/shot02" "$packet/measure/corrected-2.tsv"
```

The archive and binary are not supplied by a fresh checkout. Check `measure/reconciliation.json` for binary and graph digests, and `baseline/frames.json` for local and global frame indices. Do not use the prototype's contact paint as evidence of an accurate grip. Compare against the real handle and inspect the fingers and both sleeves.

## v3 fit and edit window

The isolated cartoon probe fits v3: 468,903 bytes, 402 nodes, at most 20 path commands and 241 keys per channel. No format migration is needed for this action. A native Save Copy and reopen retained all 3,216 node samples across eight times. This is not evidence that all views fit one graph.

A solitary X delta of −3 at local frame 116 extends into the grip: 4.327150 px, outside tolerance. In a separate copy, use zero deltas at 100 and 136 around the same correction. The reopened audit then matches the baseline exactly. Keep this as a regression case for the local editing workflow; the editor does not automatically insert those keys. See `probe/guarded.log` and `probe/guarded-audit.log` in the local packet.
