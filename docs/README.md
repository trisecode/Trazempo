# Trazempo documentation

Find the guide for what you want to build, edit, or export. For setup and the repository layout, see the [project README](../README.md).

## Start here

- **Operate the editor or exporter:** [Viewer and editor guide](../apps/viewer/README.md).
- **Author a scene:** [Scene graph format](graph.md) and [character paint presets](styles.md).
- **Continue studio development:** [Studio handoff](studio/README.md) for the baseline, roadmap, and verification notes. [ODD task records](../odd/tasks/) track implementation work.

Browse by topic: [Audio](#audio) · [Camera](#camera) · [Characters](#characters) · [Dialogue](#dialogue) · [Objects](#objects) · [Sequences](#sequences) · [Showcase](#showcase).

## Audio

**Prepare and author**

- [Portable audio assets](audio/audio-assets.md) — prepare offline sources.
- [Cast soundtracks](audio/audio-cast.md) — author the v0.9 cast audio.
- [Audio events](audio/audio-events.md) — bind sound effects to motion events.
- [Mix settings](audio/audio-mix.md) — author a mix in Python.
- [Project mixes](audio/audio-project.md) — read a mix from Rust.
- [Detached tracks](audio/audio-tracks.md) — reuse tracks in a new project.

**Preview, edit, and export**

- [Editor audio preview](audio/editor-audio.md) and [macOS transport](audio/audio-transport.md).
- [Editor timeline lanes](audio/editor-audio-lanes.md) and [undo history](audio/editor-audio-history.md).
- [Save a copy with audio](audio/editor-audio-copy.md) and [edit a snapshot in Rust](audio/audio-edit.md).
- [Export video with audio](audio/export-audio.md) or [export a WAV mix](audio/export-wav.md).
- [Offline v0.9 reference](audio-v09.md) — reproduce the audio baseline.

## Camera

- [`Camera2D` controls](camera/camera-controls.md) — frame a graph scene.
- [Camera in the editor](camera/camera-editor.md) — frame a shot interactively.
- [Follow and cut](camera/camera-follow.md) — follow an actor and cut at a precise frame.
- [Parallax layers](camera/camera-layers.md) — separate camera motion from ground and HUD.
- [Camera effects](camera/camera-effects.md) — add accents.
- [v0.8 camera study](camera-v08.md) — see the controls in a reference scene.

## Characters

**Build, reuse, and animate**

- [Rigs and proportions](characters/character-rigs.md) and [independent instances](characters/character-instances.md).
- [Character motion](characters/character-motion.md), [static poses](characters/character-poses.md), and [retargeting](characters/character-retarget.md).
- [Face animation](characters/character-face.md) — animate a profile face independently of body motion.
- [Edit persistence](characters/character-persistence.md) — keep corrections when regenerating a project.
- [v0.7 reuse benchmark](characters-v07.md).

**Control joints, orientation, and contacts**

- [Arm controls](characters/arm-controls.md), [leg controls](characters/leg-controls.md), and [hip-led body controls](characters/body-controls.md).
- [Joint limits](characters/joint-limits.md), [pose blending](characters/pose-blend.md), and the [Contacts Editor](characters/contacts-editor.md).
- [Facing and half turns](facing.md) and [orientation retakes](facing-retakes.md).
- [Duel anatomy diagnosis](characters/anatomy-diagnosis-v061.md) and [v0.8.1 footwear baseline](footwear-v081.md).

## Dialogue

**Author a performance**

- [Bind dialogue to a voice clip](dialogue.md).
- [Voice references](dialogue-voices.md), [offline alignment](dialogue/dialogue-alignment.md), and [Spanish visemes](dialogue/dialogue-visemes.md).
- [Smooth acting](dialogue/dialogue-acting.md) and [layer expressions over speech](dialogue/dialogue-expressions.md).
- [Pip and Vela's dialogue exchange](dialogue/dialogue-exchange.md) — a worked scene.

**Edit, preview, and apply corrections**

- [Native score editor](dialogue/dialogue-editor.md), [viseme lanes](dialogue/dialogue-lanes.md), and [workspace corrections](dialogue/dialogue-workspace.md).
- [24 fps playback](dialogue/dialogue-playback.md) and [reapply dialogue in Rust](dialogue/dialogue-graph.md).

## Objects

- [Open and close a door](objects/objects-door.md) and [sit on a bench](objects/objects-seat.md).
- [Share a grip in a handoff](objects/objects-handoff.md) and [carry weight with two hands](objects/objects-weight.md).
- [v0.11 reference stage](objects-v011.md) and [La última entrega](objects/objects-showcase.md) — examples of staged object interactions.

## Sequences

- [Author a sequence from existing shots](sequence.md).
- [Carry a pose across a cut](sequences/sequence-continuity.md).
- [Add a sequence-wide soundtrack](sequence-audio.md).

## Showcase

- [Three editable studies (v0.4.2)](showcase-v042.md).
- [Organic motion trials (v0.5)](showcase-v05.md).
- [Duel comparison (v0.6)](showcase-v06.md) and [duel retake (v0.6.1)](showcase/showcase-v061.md).
- [El paquete equivocado](parcel-film.md) — short-film reference.
