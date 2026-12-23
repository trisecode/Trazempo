//! S2 content smoke: run as an example in a scratch copy of apps/viewer.
#[path = "../src/bin/trazempo-editor/workspace.rs"]
#[allow(dead_code)]
mod workspace;
#[path = "../src/bin/trazempo-editor/montage/preview.rs"]
#[allow(dead_code)]
mod preview;

use std::{env, fs, io::{BufWriter, Write}, path::Path};
use trazempo_pose::sequence::{Composition, Sequence};
use trazempo_viewer::RenderResult;

#[cfg(target_os = "macos")]
fn play_sample(mix: &trazempo_pose::sequence::SequenceMix) -> RenderResult<()> {
    use std::{thread::sleep, time::{Duration, Instant}};
    use trazempo_viewer::audio_transport::{AudioTransport, State};
    let mut transport = AudioTransport::for_sequence(mix)?;
    // Start just before the first cut and stop just after the ratchet cue (15 s).
    transport.seek(566_400)?;
    transport.resume()?;
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let p = transport.position();
        if p.state != State::Playing || Instant::now() >= deadline {
            return Err(format!("sequence device clock did not advance: {p:?}").into());
        }
        if p.frame >= 724_800 {
            transport.pause();
            println!("device cursor crossed first cut (576000) and cue (720000): {}", p.frame);
            return Ok(());
        }
        sleep(Duration::from_millis(30));
    }
}

fn main() -> RenderResult<()> {
    let args: Vec<_> = env::args_os().collect();
    let (root, out) = (Path::new(&args[1]), Path::new(&args[2]));
    let seq = Sequence::open(root)?;
    preview::preflight(&seq, false, || Ok(()))?;
    let clock = seq.clock();
    let canvas = seq.canvas();
    assert_eq!((canvas.width, canvas.height, seq.fps(), clock.frame_count()), (1920, 1080, 24, 5760));
    assert_eq!(seq.shots().len(), 16);
    let mix = seq.audio_mix(root)?;
    assert_eq!(mix.duration_frames(), 11_520_000);
    assert!((327.0..32767.0).contains(&mix.stats().peak));
    assert_eq!(mix.stats().gain, 1.0);
    #[cfg(target_os = "macos")]
    if args.get(3).is_some_and(|arg| arg == "--device") { return play_sample(&mix); }
    let mut bytes = BufWriter::new(fs::File::create_new(out.join("mix.s16le"))?);
    for start in (0..mix.duration_frames()).step_by(4096) {
        let mut frames = [[0i16; 2]; 4096];
        let block = &mut frames[..4096.min((mix.duration_frames()-start) as usize)];
        mix.render_block(start, block)?;
        for &[l,r] in block.iter() { bytes.write_all(&l.to_le_bytes())?; bytes.write_all(&r.to_le_bytes())?; }
    }
    bytes.flush()?;
    let mut renderer = preview::Renderer::new();
    let mut prior = None;
    for (i, shot) in seq.shots().iter().enumerate() {
        let start = clock.shot_start(i).unwrap();
        let len = u64::from(shot.out_frame() - shot.in_frame());
        for offset in [0, len/2, len-1] {
            let global = start + offset;
            let Some(Composition::Single(e)) = clock.composition(global) else { panic!("not a hard cut") };
            assert_eq!((e.shot_index,e.local_frame), (i,offset as u32));
            let pixels = renderer.render(&seq, global)?;
            assert_ne!(prior.as_ref(),Some(&pixels), "static: {}", shot.id());
            if offset == len/2 || global == 0 || global == 5759 {
                let mut frame = BufWriter::new(fs::File::create_new(out.join(format!("frame-{global:04}.ppm")))?);
                write!(frame,"P6\n1920 1080\n255\n")?;
                for px in pixels.chunks_exact(4) { frame.write_all(&px[..3])?; }
                frame.flush()?;
            }
            prior = Some(pixels);
        }
    }
    println!("16 shots; 48 native samples; 18 PPM; 11520000 PCM frames; peak {:.6}", mix.stats().peak);
    Ok(())
}
