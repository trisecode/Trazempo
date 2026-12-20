# Character paint presets

Keep one motion score. A v0.13 preset changes paint, not authored shape geometry, pose, timing or IK. [Structural reinterpretation](studio/engine.md) is proposed, not a preset available today.

```python
# The template exposes a fillable shape through the coat control.
styled = definition.styled('anime', roles={'coat': 'cloth'})
vela = styled.instantiate(scene, 'vela')
pip = definition.instantiate(scene, 'pip')
pip.set_style('cartoon', texture=True)
vela.set_style('minimal')
vela.set_style(None)  # remove the local preset, without deleting artwork
```

`styled()` returns a detached definition. The optional `roles` mapping binds shape controls to `skin`, `hair`, `cloth`, `metal`, `detail`, `ground`, `prop` or `background`. Invalid controls, roles, presets and non-boolean texture flags fail before modifying a placed character. `None` is for clearing a placed preset, not a definition preset.

In graph v3 a styled root has `"style":{"preset":"anime"}`. `texture` defaults to false. A shape node can carry `"paint_role":"cloth"`. An unstyled legacy definition adds neither field. Use a style-aware renderer for documents with these fields; older validators reject unknown fields.

## What each preset changes

Cartoon uses rounded ink and continuous warm highlights. Anime uses thinner ink and two hard-edged light levels. Minimal reduces color levels and blends the narrow outline toward the fill. Ink does not extend beyond the authored stroke width. `texture=True` adds a repeating diagonal weave to opaque, rigid cloth in local coordinates, not to skin, lettering or sole contact marks.

Deforming sleeves retain their modeled fill without weave: they have no single rigid texture frame.

A node takes its nearest explicit preset. At a visual link the source takes precedence over the drawing parent, so a foreground glove follows its character. The graph-aware editor preview, selection probes and exported frames use the same sampled paint. The low-level editor helpers without a graph draw the original artwork.

## Editing an existing shot

The editor stores an instance override in `graph-edits.json`, not in the artwork.
An omitted `style` keeps the authored value. A `null` style removes the local
preset and allows inheritance; this is not necessarily an unstyled result.
An explicit object such as `{"preset":"anime"}` replaces the complete local
treatment, including the texture choice. Reapplying the authored style removes
the redundant override without dropping motion keys or facing edits.

Native callers should use `Graph::with_style_adjustment` for these edits.
`Graph::with_style` instead changes the authored in-memory snapshot.

## Styling the six-shot short

Start from a copy of the corrected Vela performance, not the earlier door take.
Keep the sequence, shot folders, contact files, prepared audio and dialogue together.
Use the repository root on `PYTHONPATH` alongside `sdk/python`:

```python
from examples.style_world import paint_shot

# The second shot contains Pip and Vela. The input graph is not modified.
painted = paint_shot(graph, 'anime', actors={'pip': 'cartoon', 'vela': 'minimal'})
```

`paint_shot` applies set paint separately from the cast. Automatic Cartoon costumes
use rigid cloth texture; explicit actor choices use the plain preset. Linked sleeves
stay with their source actor. Open the individual shot in the editor for **Style**;
open the parent project for the montage. Saving a standalone shot copy does not
redirect the montage to it.

For local review, `exports/trazempo-v013/comparison/normal.mp4` shows Cartoon,
Anime and Minimal from left to right. `turn.mp4` and `wave.mp4` stack the same
order vertically at half speed without sound. Each style directory includes its
own editable `project/` and the corresponding film. The media are local artifacts,
not tracked source files.
