//! Opt-in AppKit mouse routing trace. The shipping editor has no diagnostic CLI.
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/desktop.rs"]
mod desktop;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    use std::{path::Path, process::ExitCode};

    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let visible = args.first().is_some_and(|v| v == "--visible");
    match &args[usize::from(visible)..] {
        [path] if path == "-h" || path == "--help" => {
            println!(
                "Usage: editor-selection [--visible] PRIVATE_CARTOON_COPY\nTrace mouse routing offscreen by default. --visible opens and focuses the test windows."
            );
        }
        [path] if !path.as_encoded_bytes().starts_with(b"-") => {
            if let Err(error) = desktop::selection_probe::run(Path::new(path), visible) {
                eprintln!("editor-selection: {error}");
                return ExitCode::FAILURE;
            }
        }
        _ => {
            eprintln!("Usage: editor-selection [--visible] PRIVATE_CARTOON_COPY");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

#[cfg(not(target_os = "macos"))]
fn main() -> std::process::ExitCode {
    eprintln!("editor-selection requires macOS AppKit");
    std::process::ExitCode::FAILURE
}
