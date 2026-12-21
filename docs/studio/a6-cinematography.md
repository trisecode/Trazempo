# A6 · Cinematography review

**Closed with documented limits.** Owner approved the cartoon minute and chose closure. Residual Oro caption overlap and accent outside the backing remain; MP4 is yuv420p (lossless PNGs preserve RGB); anime/minimal full renders and whole-film audience evaluation were not performed. A7 has not started. Index: `review/README.md`, 343 entries, manifest `c30605c653d01de2a336bc04a0ac448e235590d1aefd87cf89e75668665f617d`.

Local evidence: `exports/trazempo-a6.pP67tDe3/controls/` (50 verified entries), `map/Mapa.png` and `map/mapa.json`. The three v0.13 sequences are the reference. The approved A5 cartoon reaction is separate: its comparison starts with advanced gaze, not the film take.

## Review criteria before changing the staging

Compare one variable per pair. Hold the 1920×1080 raster, 24 fps clock, action, framing, lighting, painted contrast and captions fixed except for the nominated variable. Log any coupled change as a separate treatment. Keep contact pairs, supporting feet, dialogue timings and all five cut times fixed. Reject newly obscured faces, props, hands or captions, unexplained direction reversals and jumps in object ownership. Diagnose baseline ambiguity separately from regressions.

| Shot | Intended reading | Flag for revision |
|---|---|---|
| Arrival | Pip carries the parcel toward the house | Destination unclear or screen travel reversed |
| Entrance | Vela opens the door and invites Pip in | Door hides the invitation or the cut loses the doorway; a visible threshold crossing is not established |
| Corridor | Vela leads Pip toward the workshop | Pointing direction conflicts with travel or parcel disappears |
| Transfer | Ownership passes from Pip on the left to Oro on the right | Sides swap, support breaks or the lid hides the reveal |
| Surprise | The duck already visible before 40 s motivates Pip's reaction | Lamp or cases dominate; pause reads as a freeze or gaze points elsewhere |
| Flight | Pip leaves along the canal | Exit direction is unclear; check takeoff in motion rather than inferring it from a still |

## Decision rules

Use the cartoon transfer at local f112 as a negative control. In `criteria/`, compare decoded upper 80% RGB pixels (exclude subtitles) against the reference and its horizontal reflection. Require exact original only for the intact control and exact reflection only for the deliberately reversed copy. This catches a whole-frame side swap, not arbitrary eye-line errors.

Owner reviews gray then color stills and subsequently silent 1× excerpts; half speed is diagnostic only. Check global f959/960 and f994 for the handoff to Pip's reaction. Test the same acting with framing, contrast and lighting separately. Do not infer audience attention from image brightness. C1 needs agreed thresholds, anonymous independent first responses and balanced presentation before collection; absent evidence stays unevaluated. E3 checks export fidelity separately.

## Cartoon still decision

The owner selected **05 · Luz** from `pilot/revision/{Gris,Color}.png`: approved Pip acting with lamps at 42% in shot 05. Shot 04 stays unchanged in the study. Check the lighting step at the cut in motion. Two sampled captions were initially judged clear; the S8 crop below supersedes that assessment; this is not clearance of all seven captions or evidence of audience attention.

## Continuity, lighting and subtitle audit

The 15 original cut pairs preserve screen sides. The parcel drops 66 screen pixels at f671→672. In cartoon the approved shot 05 light introduces a local right lamp jump of −30.037 Y′ at f959→960. The separate matched shot 04 candidate reduces it to −0.001; Pip’s adjacent halo goes from −14.992 to +0.011. This is a regional measurement, not a motion approval. See `continuity/` and `lighting/` (18 pairs, 14 plates).

`captions/check.py` verified the seven caption groups in each style against the frozen graphs, including timing, text and plate bounds. The groups switch via hold keys rather than gradual fades. Plates have 20 px bottom clearance. The 63 first/middle/last samples show light text on dark backing without obvious face or duck overlap. These samples do not certify continuous clearance. `captions/Mano-1020.png` shows the backing covering the bottom edge of Pip’s hand in the approved cartoon shot. Preserve the cue; compare a clearance adjustment in a separate copy before accepting motion.

## Cartoon motion selection

The owner selected `motion/resultados/clips/05-margen/05-margen.mp4`: matched workshop lamps, fixed camera and 8 px less backing above Oro’s line. All five variants were checked at 118 frames each. The selected take keeps the 20 px bottom margin. In the 57 decoded crops (`motion/hand.png`, f1008–1064) the hand still intersects the backing later in the line. The accent on PEDÍ extends above it (`motion/text.png`). Not a full clearance pass.

## Audience pilot C1 and export E3

C1 (12 distinct individual sessions, owner-attested): duck first 6/6 in both arms; surprise control 4/6, candidate 6/6. Candidate meets the agreed ≥4/6 per criterion and ≥control−1. Scores frozen before key (`pilot-12/{resultados.csv,evaluar.py,Informe.md}`). Single cartoon fragment; not a whole-film claim.

E3: 590/590 frames identical across native preview, lossless PNG and decoded MP4 in five clips; exact 24 fps PTS, intact first/last frames and cut f959→960; Oro caption [1008,1065) preserved; zero audio tracks. Isolated failure checks: SIGKILL leaves no destination, occupied destination refuses without touching the previous file, corrupt graph rejected before FFmpeg. GUI cancel button and real-time playback not tested (`export/README.md`).

## Full cartoon minute (S13)

Owner authorized cartoon only. `film/resultado/Trazempo-A6-cartoon.mp4`: 1440 frames, 24 fps, silent, SHA-256 `44bdf1edfa67c2d1d19cf0133c6795458073a62411ad3ca3994990bf70b6fb87`. Shots 01/02/03/06 untouched; 04 matched lamps; 05 equals 05-margen (118/118 RGB match). All PNGs equal native RGB; MP4 equals its yuv420p conversion frame by frame (codec limit documented). Cuts, seven captions and four contact files preserved. Anime/minimal full renders not authorized.
