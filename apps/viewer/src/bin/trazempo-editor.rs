use std::{env, path::Path, process::ExitCode};
use trazempo_viewer::graph_playback::load_graph;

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
             Press Esc to cancel a drag. Use Undo / Redo to step through in-memory adjustments."
        ),
        [project] if !project.as_encoded_bytes().starts_with(b"-") => {
            let path = Path::new(project);
            if let Err(error) = load_graph(path).and_then(|graph| desktop::run(&graph, path)) {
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
