//! Opt-in entry point for real AppKit playback; the shipping binary has no benchmark CLI.
#[cfg(target_os = "macos")]
#[path = "editor-playback/campaign.rs"]
mod campaign;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/desktop.rs"]
mod desktop;
#[cfg(target_os = "macos")]
#[path = "editor-playback/measure.rs"]
mod measure;
#[cfg(target_os = "macos")]
#[path = "editor-playback/metrics.rs"]
mod metrics;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    match campaign::run(std::time::Instant::now()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("editor-playback: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn main() -> std::process::ExitCode {
    eprintln!("editor-playback requires macOS AppKit");
    std::process::ExitCode::FAILURE
}
