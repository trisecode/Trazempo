# Frame a shot in Trazempo Editor

Open a v3 project authored with [Camera2D](camera-controls.md). In **Layers**, select any of the camera’s three groups (`shot--anchor`, `shot--lens`, or `shot--focus`, for a camera named `shot`). The canvas outline marks the exported frame; the grid divides it into thirds. The guides stay aligned to the output, not the rotating scene. Editor **−**, **+**, and **Fit** only change your view of the canvas; zooming in can crop the guide lines. Selecting another layer clears the guides. They never appear in exports or change project data.

Pause and seek to the frame you want. With the matching group selected, enter the desired local value in the **Inspector**:

| Group | Properties | What to enter |
| --- | --- | --- |
| `shot--anchor` | X, Y | Screen pixels. Increasing X moves the anchor right; increasing Y moves it down. |
| `shot--lens` | Scale, Rotation | `1` is neutral zoom; `1.5` is 150%. Enter `-8` for a clockwise camera angle of 8°. |
| `shot--focus` | X, Y | Negated world coordinates. To center the camera on world point `(200, 90)` at the anchor, enter `-200`, `-90`. |

The Inspector keys an adjustment relative to the generated track. Use **Manual Keys** on the timeline to add, move, delete, or change the outgoing curve of a manual key. **Undo** and **Redo** work as for other edits. **Compare: Original** shows the generated camera without your adjustments. **Save Copy** writes a new sibling project with the edits and recent history; reopen that copy to continue. The opened project and its generated keys are unchanged.

To move a rigged hand, click its visible artwork, choose **Arm Target** in the selection inspector, then drag the move handle. The drag follows the pointer through camera zoom and rotation in the target’s parent space. The drawn wrist can stop short of the target if the arm reaches its joint or length limits.

The editor recognizes the root anchor → lens → focus group chain by its matching IDs. It does not create rigs, edit generated camera tracks, or recompute [parallax offsets](camera-layers.md) when you adjust focus. At zero parent scale, the editor cannot invert the transform for a drag.
