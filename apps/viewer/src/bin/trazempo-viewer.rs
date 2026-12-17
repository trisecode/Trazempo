use std::{env, path::Path, process::ExitCode};
use trazempo_viewer::{RenderResult, Wave};

#[path = "trazempo-viewer/desktop.rs"]
mod desktop;
#[path = "trazempo-viewer/playback.rs"]
mod playback;

#[path = "trazempo-viewer/editor.rs"]
mod editor;
#[cfg(test)]
#[path = "trazempo-viewer/editor_tests.rs"]
mod editor_tests;
#[path = "trazempo-viewer/handles.rs"]
mod handles;
#[path = "trazempo-viewer/save.rs"]
mod save;
#[path = "trazempo-viewer/viewport.rs"]
mod viewport;

const USAGE: &str = "Usage: trazempo-viewer PROJECT";

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [help] if help == "--help" || help == "-h" => {
            println!(
                concat!(
                    "{}\n\nInspect and correct a Python-authored Trazempo project on macOS.\n",
                    "  Space          Play / pause\n",
                    "  Left/Right     Step one frame at 24 fps\n",
                    "  R              Restart at frame 0 and pause\n",
                    "  Mouse drag     Rotate a joint horizontally while paused\n",
                    "  Esc            Cancel the current drag\n",
                    "  Cmd+Z          Undo a correction\n",
                    "  Cmd+Shift+Z    Redo a correction\n",
                    "  C              Compare with all corrections hidden\n",
                    "  Cmd+S          Save corrections to a new sibling project",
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
    desktop::run(wave, directory)
}
