use std::{env, path::Path, process::ExitCode};
use workspace::project::OpenedProject;

#[path = "trazempo-editor/desktop.rs"]
mod desktop;
#[path = "trazempo-editor/montage.rs"]
mod montage;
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
             Open Manual Keys in the timeline to add, move, delete, or set the outgoing curve of a manual property key.\n\
             Select a wrist path and open Character → Swap Hand Drawing to replace it over shot-local frames.\n\
             Press Esc to cancel a drag. Use Undo / Redo to step through adjustment history.\n\
             Use Compare to view the generated-only pose, and Save Copy to save edits and recent history in a new sibling."
        ),
        [project] if !project.as_encoded_bytes().starts_with(b"-") => {
            let path = Path::new(project);
            let result = if path.join("sequence.json").symlink_metadata().is_ok()
                && path
                    .join("graph.json")
                    .symlink_metadata()
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
            {
                montage::run(path)
            } else {
                open_graph(path)
            };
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

fn open_graph(path: &Path) -> trazempo_viewer::RenderResult<()> {
    OpenedProject::open(path).and_then(|project| {
        for warning in project.graph().warnings() {
            eprintln!("warning: {warning}");
        }
        desktop::run(&project, path)
    })
}
