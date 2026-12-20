# Character paint presets

Keep one motion score. A preset changes drawing, not pose, timing or IK.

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
