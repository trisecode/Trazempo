use std::{
    env,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};
use trazempo_viewer::{RenderResult, Wave};

#[path = "scout-frames/draw.rs"]
mod draw;
#[path = "scout-frames/landscape.rs"]
mod landscape;
#[path = "scout-frames/scout.rs"]
mod scout;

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
    let info = ImageInfo::new(
        (WIDTH as i32, HEIGHT as i32),
        ColorType::RGBA8888,
        AlphaType::Opaque,
        None,
    );
    let landscape = landscape::Landscape::new(&info)?;
    let mut rgba = vec![0; WIDTH * HEIGHT * 4];
    for i in 0..SECONDS * FPS {
        let t = i as f64 / FPS as f64;
        let push = draw::ease(((t - 3.45) / 5.9) as f32);
        let zoom = 1.0 + 0.24 * push;
        {
            let mut surface = surfaces::wrap_pixels(&info, &mut rgba, Some(WIDTH * 4), None)
                .ok_or("cannot wrap Scout frame buffer")?;
            let canvas = surface.canvas();
            canvas.translate((980.0 * (1.0 - zoom), 520.0 * (1.0 - zoom)));
            canvas.scale((zoom, zoom));
            landscape.draw(canvas, t as f32);
            scout::draw(canvas, t as f32, &wave.sample(t));
            landscape.foreground(canvas, t as f32, push);
        }
        output.write_all(&rgba)?;
    }
    output.flush()?;
    Ok(())
}
