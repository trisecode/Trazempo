use std::{env, path::Path, process::ExitCode};
use trazempo_viewer::graph_playback::load_graph;

#[path = "graph-viewer/desktop.rs"]
mod desktop;

const USAGE: &str = "Usage: graph-viewer PROJECT";

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [help] if help == "--help" || help == "-h" => print!(
            concat!(
                "{}\n\nPreview graph.json from a v3 project directory on macOS.\n",
                "  Space       Play / pause\n",
                "  Left/Right  Pause and step one frame at the graph FPS\n",
                "  R           Restart at frame 0 and pause\n",
            ),
            USAGE
        ),
        [project] if !project.as_encoded_bytes().starts_with(b"-") => {
            let project = Path::new(project);
            let result = load_graph(project).and_then(|graph| desktop::run(&graph, project));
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
