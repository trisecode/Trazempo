//! Validate a project with the same read-only loader used by the graph engine.

use std::process::ExitCode;

#[cfg(feature = "persistence")]
fn main() -> ExitCode {
    use std::{error::Error, path::Path};
    use trazempo_pose::graph::Graph;

    let mut args = std::env::args_os().skip(1);
    let Some(directory) = args.next().filter(|_| args.next().is_none()) else {
        eprintln!("usage: validate_graph <project-directory>");
        return ExitCode::from(2);
    };
    match Graph::load(Path::new(&directory)) {
        Ok(graph) => {
            for warning in graph.warnings() {
                eprintln!("warning: {warning}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            if let Some(source) = error.source() {
                eprintln!("error: {error}: {source}");
            } else {
                eprintln!("error: {error}");
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(feature = "persistence"))]
fn main() -> ExitCode {
    eprintln!("error: validate_graph requires the persistence feature");
    ExitCode::FAILURE
}
