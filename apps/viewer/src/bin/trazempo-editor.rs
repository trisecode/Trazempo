use std::{env, path::Path, process::ExitCode};
use workspace::project::OpenedProject;

#[path = "trazempo-editor/desktop.rs"]
mod desktop;
#[path = "trazempo-editor/workspace.rs"]
mod workspace;

const USAGE: &str = "Usage: trazempo-editor PROJECT";

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [help] if help == "--help" || help == "-h" => println!(
            "{USAGE}\n\nOpen a v3 graph project on macOS. Use −, +, or Fit to frame the canvas.\n\
             Click the canvas or layer tree to select. Use H and L to hide or lock layers in the editor.\n\
             Drag the timeline ruler to seek, or use Back 1, Play / Pause, and Next 1.\n\
             While paused, drag the canvas handles or enter local values in the Inspector.\n\
             Open Character in the Inspector to select an instance, key local scales or pocket visibility, and capture or apply a body pose.\n\
             Open Manual Keys in the timeline to add, move, delete, or set the outgoing curve of a manual property key.\n\
             Press Esc to cancel a drag. Use Undo / Redo to step through adjustment history.\n\
             Use Compare to view the generated-only pose, and Save Copy to save edits and recent history in a new sibling."
        ),
        [project] if !project.as_encoded_bytes().starts_with(b"-") => {
            let path = Path::new(project);
            let result = OpenedProject::open(path).and_then(|project| {
                for warning in project.graph().warnings() {
                    eprintln!("warning: {warning}");
                }
                desktop::run(&project, path)
            });
            if let Err(error) = result {
                eprintln!("error: {error}");
                return ExitCode::FAILURE;
            }
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
