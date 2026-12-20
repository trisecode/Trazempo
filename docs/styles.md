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
