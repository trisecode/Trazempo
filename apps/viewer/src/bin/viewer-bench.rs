use std::{env, hint::black_box, path::Path, process::ExitCode, time::Instant};
use trazempo_viewer::{Canvas, Frame, PixelDifference, RenderResult, Skia, Vello, Wave};

const USAGE: &str = "Usage: viewer-bench <vello|skia|compare> PROJECT_DIR";
const SIDE: u32 = 640;
const SAMPLES: usize = 240;
const WARMUP: usize = 30;

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let (mode, directory) = match args.as_slice() {
        [help] if help == "--help" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        [mode, dir] if matches!(mode.to_str(), Some("vello" | "skia" | "compare")) => {
            (mode.to_str().unwrap(), Path::new(dir))
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match run(mode, directory) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(mode: &str, directory: &Path) -> RenderResult<()> {
    let wave = Wave::load(directory)?;
    let canvas = Canvas::new(SIDE, SIDE)?;
    let frames: Vec<_> = (0..SAMPLES)
        .map(|i| wave.sample(wave.duration() * i as f64 / SAMPLES as f64))
        .collect();
    match mode {
        "vello" => {
            let mut renderer = Vello::new(canvas)?;
            measure("vello/wgpu Metal", &frames, |frame| {
                black_box(renderer.render(frame)?);
                Ok(())
            })
        }
        "skia" => {
            let mut renderer = Skia::new(canvas)?;
            measure("skia-safe/Ganesh Metal", &frames, |frame| {
                black_box(renderer.render(frame)?);
                Ok(())
            })
        }
        "compare" => {
            let mut vello = Vello::new(canvas)?;
            let mut skia = Skia::new(canvas)?;
            let mut diff = PixelDifference::default();
            for frame in &frames {
                diff.add(vello.render(frame)?, skia.render(frame)?)?;
            }
            println!(
                "{SAMPLES} frames {SIDE}x{SIDE}: mean absolute RGBA channel error {:.4}/255; \
                 {:.4}% pixels with any channel error >16; max channel error {}/255",
                diff.mean_absolute_channel_error(),
                diff.pixels_over_16_ratio() * 100.0,
                diff.max_channel_error,
            );
            Ok(())
        }
        _ => unreachable!("mode validated before loading"),
    }
}

fn measure(
    name: &str,
    frames: &[Frame],
    mut render: impl FnMut(&Frame) -> RenderResult<()>,
) -> RenderResult<()> {
    for index in 0..WARMUP {
        render(&frames[index * frames.len() / WARMUP])?;
    }
    let mut milliseconds = Vec::with_capacity(frames.len());
    for frame in frames {
        let start = Instant::now();
        render(frame)?;
        milliseconds.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    milliseconds.sort_unstable_by(f64::total_cmp);
    let n = milliseconds.len();
    let median = (milliseconds[(n - 1) / 2] + milliseconds[n / 2]) / 2.0;
    let p95 = milliseconds[(n * 95).div_ceil(100) - 1];
    let mean = milliseconds.iter().sum::<f64>() / n as f64;
    println!(
        "{name}: {n} frames {SIDE}x{SIDE}, {WARMUP} warmup; \
         mean {mean:.3} ms, median {median:.3} ms, p95 {p95:.3} ms"
    );
    Ok(())
}
