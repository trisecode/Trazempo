//! Usage: mix_pcm PROJECT_DIR SAMPLE_FRAMES
//! Raw 48 kHz stereo s16le to stdout; one statistics line to stderr.

#[cfg(feature = "persistence")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::{
        env,
        io::{self, Write},
        path::Path,
    };
    use trazempo_pose::audio_project::load_mixer;

    let usage = "usage: mix_pcm PROJECT_DIR SAMPLE_FRAMES";
    let mut args = env::args_os().skip(1);
    let dir = args.next().ok_or(usage)?;
    let count: u64 = args
        .next()
        .and_then(|arg| arg.to_str()?.parse().ok())
        .ok_or(usage)?;
    if args.next().is_some() {
        return Err(usage.into());
    }
    let mixer = load_mixer(Path::new(&dir))?.ok_or("project has no audio.json")?;
    let mut out = io::stdout().lock();
    let mut pcm = [[0; 2]; 1024];
    let mut bytes = [0; 4096];
    let mut start = 0;
    while start < count {
        let len = (count - start).min(pcm.len() as u64) as usize;
        mixer.render_block(start, &mut pcm[..len])?;
        for (dest, &[left, right]) in bytes.chunks_exact_mut(4).zip(&pcm[..len]) {
            dest[..2].copy_from_slice(&left.to_le_bytes());
            dest[2..].copy_from_slice(&right.to_le_bytes());
        }
        out.write_all(&bytes[..len * 4])?;
        start += len as u64;
    }
    out.flush()?;
    let stats = mixer.stats();
    eprintln!(
        "rendered_frames={count} duration_frames={} peak={} gain={}",
        mixer.duration_frames(),
        stats.peak,
        stats.gain
    );
    Ok(())
}

#[cfg(not(feature = "persistence"))]
fn main() -> std::process::ExitCode {
    eprintln!("mix_pcm requires the persistence feature");
    std::process::ExitCode::FAILURE
}
