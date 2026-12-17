use std::{
    env,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

use trazempo_viewer::{RenderResult, Wave, stage::Stage};

const USAGE: &str = "Usage: scout-frames PROJECT";
const WIDTH: usize = 1920;
const HEIGHT: usize = 1080;
const FPS: usize = 24;
const SECONDS: usize = 10;

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [help] if help == "--help" => println!("{USAGE}"),
        [directory] => {
            if let Err(error) = render(Path::new(directory), io::stdout().lock()) {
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

fn render(directory: &Path, mut output: impl Write) -> RenderResult<()> {
    let wave = Wave::load(directory)?;
    let project = wave.project();
    let frames = if project.has_motion() {
        (project.duration() * FPS as f64).ceil() as usize
    } else {
        SECONDS * FPS
    };
    let mut stage = Stage::new((WIDTH as u32, HEIGHT as u32))?;
    for i in 0..frames {
        let t = i as f64 / FPS as f64;
        let rgba = if project.has_motion() {
            stage.render(&project.sample(t), t as f32, |_| {})?
        } else {
            stage.walk(&wave.sample(t), t)?
        };
        output.write_all(rgba)?;
    }
    output.flush()?;
    Ok(())
}
