use std::{env, path::Path, process::ExitCode};
use trazempo_viewer::{RenderResult, Wave};

#[path = "trazempo-viewer/desktop.rs"]
mod desktop;
#[path = "trazempo-viewer/playback.rs"]
mod playback;

const USAGE: &str = "Usage: trazempo-viewer PROJECT";

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [help] if help == "--help" || help == "-h" => {
            println!(
                concat!(
                    "{}\n\nInspect a Python-authored Trazempo project on macOS (read-only).\n",
                    "  Space       Play / pause\n",
                    "  Left/Right  Step one frame at 24 fps\n",
                    "  R           Restart at frame 0 and pause",
                ),
                USAGE
            );
            ExitCode::SUCCESS
        }
        [directory] if !directory.as_encoded_bytes().starts_with(b"-") => {
            match open(Path::new(directory)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("error: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn open(directory: &Path) -> RenderResult<()> {
    let wave = Wave::load(directory)
        .map_err(|error| format!("cannot load {}: {error}", directory.display()))?;
    let name = directory.file_name().unwrap_or(directory.as_os_str());
    desktop::run(wave, &name.to_string_lossy())
}
