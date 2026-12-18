use std::process::Command;

#[test]
fn editor_help_exposes_character_and_keeps_layer_and_transport_workflows() {
    let output = Command::new(env!("CARGO_BIN_EXE_trazempo-editor"))
        .arg("--help")
        .output()
        .expect("run editor help without starting AppKit");
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Usage: trazempo-editor PROJECT\n\n\
         Open a v3 graph project on macOS. Use −, +, or Fit to frame the canvas.\n\
         Click the canvas or layer tree to select. Use H and L to hide or lock layers in the editor.\n\
         Drag the timeline ruler to seek, or use Back 1, Play / Pause, and Next 1.\n\
         While paused, drag the canvas handles or enter local values in the Inspector.\n\
         Open Character in the Inspector to select an instance, key local scales or pocket visibility, and capture or apply a body pose.\n\
         Open Manual Keys in the timeline to add, move, delete, or set the outgoing curve of a manual property key.\n\
         Press Esc to cancel a drag. Use Undo / Redo to step through adjustment history.\n\
         Use Compare to view the generated-only pose, and Save Copy to save edits and recent history in a new sibling.\n"
    );
}
