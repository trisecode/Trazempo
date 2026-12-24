# Editing visemes in the macOS timeline

Pause in **Edited**. Voice rows with dialogue show ticks along the top of the waveform; the other audio rows and the Events strip work as before. Click a tick to select it and seek to the first preview frame at or after it. **‹ Mark** and **Mark ›** step through marks on that clip, even when ticks overlap. Drag the highlighted tick to move that specific mark without picking its neighbor. Use **Prev Rows** and **Next Rows** for other clips. Drag a tick to change its source sample; the gold preview line shows the destination, and Esc cancels. Use the waveform below the ticks to move or trim audio instead.

The Visemes row shows the speaker, shape, source sample and Generated, Manual or Locked state. Choose one of eight shapes from the menu. **Lock** prevents moving or changing a mark until you **Unlock** it. **Undo** and **Redo** on this row control dialogue history, not audio or layer keys. During playback visemes are read-only; Original hides the overlay and shows the original graph. **Save Copy** retains the score and corrections when reopened; undo history is session-only.

**Paste Proposal** regenerates the selected clip from copied `dialogue.json` text (v1 SDK or v2). Generate the proposal offline with `align_spanish` as in `examples/dialogue_exchange.py`. The clip ID, character ID and transcript must match. The editor replaces generated marks only, keeps local manual and locked overrides, and ignores incoming overrides. Invalid proposals are rejected without changing the score; identical generated marks report no change.

## Parent visual verification: v0.10 exchange

Open `exports/trazempo-v010/exchange/project` in the built `trazempo-editor`. Use **Save Copy** for the re-open check; do not rewrite the supplied project.

1. At normal and minimum window sizes, page through Pip and Vela's voice rows. In the overlapping turn, select ticks on each row, including a dense cluster via the navigation buttons. Verify only the selected speaker's binding is edited and the other mouth follows its own score.
2. On an unlocked tick, drag and cancel once, then move it by at least one frame. Repeat from the bottom of a manual or highlighted tick in a dense cluster; the selected mark should move, not the clip or a neighbor. Change its shape, lock it, verify move and shape are blocked, then unlock. Undo and redo in the Visemes row; step frames and verify the mouth changes in the preview.
3. With a correction locked, paste a matching proposal with at least one changed *unlocked, unedited* generated mark. Confirm that mark changes and the lock survives; undo and redo the replacement. Repeat with an identical or mismatched proposal to check the feedback. Save Copy and reopen the copy to verify both speakers' scores and the lock.
4. Switch to Original and back, then play and pause. Verify the controls are disabled when read-only and that playback remains responsive. In Edited, verify that the waveform body still moves the clip, that its edges still trim, and that Events snapping is unaffected; undo those audio edits separately.
