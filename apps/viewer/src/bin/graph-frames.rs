use std::{env, io, path::Path, process::ExitCode};
use trazempo_viewer::graph_playback::{load_graph, write_frames};

const USAGE: &str = "Usage: graph-frames PROJECT";

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [help] if help == "--help" || help == "-h" => print!(
            concat!(
                "{}\n\nExport graph.json from a v3 project directory without opening a window.\n",
                "Stdout: top-down premultiplied RGBA8 at the graph canvas size and FPS.\n",
                "Samples: frame index / FPS, strictly before the graph duration.\n",
            ),
            USAGE
        ),
        [project] if !project.as_encoded_bytes().starts_with(b"-") => {
            let result = load_graph(Path::new(project))
                .and_then(|graph| write_frames(&graph, io::stdout().lock()));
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
