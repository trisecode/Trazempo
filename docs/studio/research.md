---
title: Artistic research — evidence and reading map
owner: TBD
sources:
  - examples/style_reference.py
  - examples/parcel_film.py
  - odd/tasks/trazempo-styles-v013.md
verified: 83ceb0c
status: current
---
# What the research established

[Handoff](README.md) · [Tests to challenge these interpretations](tests.md)

The 28 tasks covered baseline and references (01–04), construction (05–09), styles (10–14), animation (15–19), direction (20–21), technology (22–25) and consolidation (26–28). This is a selective review, not a claim that 21 books were read in full. Local media and PDFs are not dependencies of the shipped product.

## Observations vs hypotheses

| Evidence from the local study | What it does and does not establish |
|---|---|
| Compare `exports/trazempo-v013/{cartoon,anime,minimal}/project/shot01` through `shot06`, `graph.json`, matching `shape` by node ID per shot. Counts: 205 + 286 + 412 + 463 + 465 + 252 = **2,083** per treatment. All authored shape definitions matched. | These are occurrences, not unique designs or identical pixels. Paint changes are real; structural redesign was absent. [Style contract](../styles.md). |
| In shot02 Vela has 76 shapes including ten hair pieces per treatment. The near hand uses cuff, fist and knuckle elements, without a separate open palm in that shot. | A rotated fist may obscure a greeting. Keep the corrected take and its wrist path as the historical control. Compare an open palm with a free wrist after release, without changing the earlier handle contact. See [V3 arm review](tests.md#v3-arm-review). |
| `comparison/turn.png` and [turn artwork](../../examples/turn_art.py) show a turn through the front. | A 180° direction change does not prove a back view, stable braid placement or every possible turn path. |
| The three `target/v013/base.lLziUt/actions/{short,tall,broad}/score.json` studies have 206 frames and the same two 0.21 s flights. | A good controlled reference, not proof of perceived weight. Test distinct compression, launch and recovery. |
| Across shots 02, 03 and 06, 49 hair pieces inherit motion without local multi-key animation or deformation. | They move with the head; they are not motionless. Test selective follow-through against distracting oscillation. |
| Shot05: Oro reaches his head tilt by local f19; Pip starts reacting around f28. Duck cue at global f912 (38 s), voice at 42 s. | Existing staging already staggers beats. Test whether viewers understand the reveal before changing the pause. [Film](../parcel-film.md). |

## Drawing and movement hypotheses

- **Pip:** compact silhouette, energetic hair, flexible sports shoes and forward drive. Test a short compression and quick recovery without shrinking the feet out of contact.
- **Vela:** long vertical curves, braid, riding boots and precise reach. Preserve the visible gap between hand and body. Let the shoulder lead the reach and check whether the braid settles naturally.
- **Oro:** broad torso, heavy hands and reinforced toes. Try a wider support and delayed recovery under load; compare against a light empty-box control.

| Direction | Change the drawing first | Counterexample |
|---|---|---|
| Cartoon | Contrast rounded masses, flexible curves, grouped fingers and expressive extremes | More saturation over the same face |
| Anime | Redesign jaw, lids, iris, hair groups, folds and foreshortening; place shadows by volume | Hard shadow alone or one eye recipe for every character |
| Minimal | Remove redundant contours, combine masses and preserve meaningful negative space | The same 76 pieces with lighter ink |

These are candidate directions, not definitions of an entire tradition. Stick figures isolate gesture; pixel art tests deliberate clusters at a fixed resolution. Cinematography concerns framing, time, values and light across styles. None requires adding another preset now.

## Local reading map

Paths relative to `learn_draw/`. Numbers are **PDF file pages**, not printed folios. Coverage = pages with more than 75 normalized text characters / all pages; it is not reading progress. **Index** means a lead for further study, not evidence for a detailed claim. Scans require visual confirmation even after OCR.

| File | Coverage | Use / inspected pages or limit |
|---|---:|---|
| `1. Introducción al pixel art con Aseprite.pdf` | 31/69 | Index: pixel workflow and resolution |
| `2018_DMA-03-Block-1_Kar_Intro-to-2D-Animation.pdf` | 85/87 | Index: introductory 2D terminology |
| `76.518_Flash.pdf` | 75/75 | 17–24, 50–52: isolate facial layers, guide torso rotation with volume |
| `9780134665238.pdf` | 75/76 | Index: Animate CC 2017, partial |
| `9780137623587_Sample.pdf` | 64/67 | Index: Animate 2022 sample; not a production manual |
| `9788425234484_inside.pdf` | 12/12 | Hamm 5–8: caricature and facial emphasis, excerpt |
| `Animacion2Dy3D.pdf` | 12/14 | Index: 2D/3D overview |
| `Animación_Módulo 2_Animación 2D.pdf` | 66/70 | Casas, Górriz, Ribas 7–8, 23–25, 41–43, 48: variants, anticipation and overlap; CC BY-NC-ND, check rights before reuse |
| `Character_Animation_2D_Skills_for_Better_3D.pdf` | 294/298 | 69, 73–76: shoulder mobility, silhouettes, balance and counterweight |
| `For-Dummies-Drawing-Cartoons-and-Comics.pdf` | 351/363 | Fairrington 102–110, 130–135: feature placement and mass distribution |
| `Learning+Pixel+Art+(Preview+of+Lessons+1+and+2).pdf` | 21/22 | Preview: compare pixel grouping; no complete-course claim |
| `Salla_Oona.pdf` | 79/79 | Salla 26–29, 59, 65: effect silhouettes and coherence |
| `Zimmerman_How_To_Draw_Cartoons.pdf` | 0/168 | Scan: unreliable OCR, no detailed claims |
| `cartoon-animation-preston-blair-en-espac3b1ol.pdf` | 127/143 | Overlaps English Blair; do not count as independent evidence |
| `curso_completo_de_dibujo.pdf` | 0/118 | Scan: pending visual review |
| `how-to-draw-cartoon-animation-by-preston-blair.pdf` | 135/202 | Blair 3–14, 16–17, 22–23, 158–161: masses, perspective, grouped fingers, expression and acting |
| `master_guide_tips___tricks_issuu.pdf` | 0/44 | Hart sample, local OCR 11–13, 15–17, 23–25, 27–28, 32–33: eyes, matching views, attitude, emphasis, lighting |
| `pabbc2.pdf` | 8/13 | Index: short excerpt, verify attribution before quoting |
| `preview-9781003854043_A48695416.pdf` | 3/22 | Grease Pencil preview; use current manual for features |
| `preview-9781482252316_A38906279.pdf` | 22/26 | Silber preview: pixel art for games, limited scope |
| `the_animators_survival_kit_castellano.pdf` | 335/347 | Williams 42–44, 76, 96, 113–118, 126, 285–294: spacing, exposure, arcs, gait and reactions |

## Complementary references and limits

- [Proko torso exercise](https://www.proko.com/course-lesson/how-to-simplify-the-motion-of-the-torso-the-bean/): overlap ribcage and pelvis to communicate depth. [Model sheets](https://artteamgo.blogspot.com/2010/01/adventure-time-ch-model-sheets.html): study consistency across views, not designs to reproduce.
- [Clip Studio hair](https://www.clipstudio.net/how-to-draw/archives/161517) and [cel shading](https://www.clipstudio.net/how-to-draw/archives/162911): group locks before highlights. [Favre interview](https://www.picamemag.com/malika-favre-interview/): reduce until readability suffers, then restore the essential mark.
- [Pixar color script](https://www.pixar.com/toy-story-2) and [RenderMan lighting](https://renderman.pixar.com/only-a-dream): compare attention across cuts, not just isolated frames.
- [Harmony substitutions](https://docs.toonboom.com/help/harmony-21/advanced/cut-out-animation/about-swap-drawing.html) and [Moho Smart Bones](https://moho.lostmarble.com/pages/features): compare an alternate drawing with an angle-driven correction. [Animate](https://helpx.adobe.com/es/animate/desktop/animation/shape-tweening.html): use correspondence when contours match.
- [OpenToonz Plastic](https://opentoonz.readthedocs.io/en/latest/create_animations_using_plastic_tool.html), [Harmony multiplane](https://docs.toonboom.com/help/harmony-27/essentials/staging/set-up-multiplane.html), [Grease Pencil](https://docs.blender.org/manual/en/latest/grease_pencil/introduction.html): distinguish surface deformation, depth layering and spatial drawing. Documentation comparison only, no performance benchmark.

## Future knowledge library

[book-to-skill](https://github.com/virgiliojr94/book-to-skill) is a candidate for text indexing, not a replacement for looking at illustrations. No installation or generated skills. Local extraction does not establish that every generation or remote integration stays offline. Keep PDFs, media and extracted text private; verify licenses and data paths before processing.

For each reviewed concept store edition, file page, reading method, diagram context in original words, principle, exception, original example, test ID and reviewer. Start with construction, style, body mechanics, acting, effects and critique. The agent suggests; the motor checks measurable constraints; a human decides the artistic result.
