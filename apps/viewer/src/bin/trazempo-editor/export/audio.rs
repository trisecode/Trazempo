//! Write the shared mixer to a WAV in the caller's export staging directory.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};
use trazempo_pose::audio_mix::{Mixer, SAMPLE_RATE};
use trazempo_viewer::RenderResult;

const FRAME_BYTES: u32 = 4;
const RIFF_OVERHEAD: u32 = 36;
const BLOCK: usize = 4096;

/// Write 48 kHz stereo PCM16 for the duration of `frames` picture exposures.
/// The destination must be absent in a staging directory owned by the caller.
pub fn write_mix(path: &Path, mixer: &Mixer, frames: u64, fps: u32) -> RenderResult<()> {
    let count = sample_count(frames, fps)?;
    let mut file = File::create_new(path)?;
    if let Err(error) = write_pcm(&mut file, mixer, count) {
        if let Err(cleanup) = remove_partial(path, &file) {
            return Err(format!("{error}; cannot remove partial WAV: {cleanup}").into());
        }
        return Err(error);
    }
    Ok(())
}

fn sample_count(frames: u64, fps: u32) -> io::Result<u32> {
    if fps == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "WAV export requires a nonzero picture frame rate",
        ));
    }
    let ticks = u128::from(frames) * u128::from(SAMPLE_RATE);
    let fps = u128::from(fps);
    let (whole, twice_remainder) = (ticks / fps, 2 * (ticks % fps));
    let round_up = twice_remainder > fps || (twice_remainder == fps && whole % 2 == 1);
    let count = whole + u128::from(round_up);
    if count > u128::from((u32::MAX - RIFF_OVERHEAD) / FRAME_BYTES) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "export exceeds the RIFF/WAV size limit",
        ));
    }
    Ok(count as u32)
}

fn write_pcm(file: &mut File, mixer: &Mixer, count: u32) -> RenderResult<()> {
    let data_bytes = count * FRAME_BYTES;
    let mut header = [0; 44];
    header[..4].copy_from_slice(b"RIFF");
    header[4..8].copy_from_slice(&(RIFF_OVERHEAD + data_bytes).to_le_bytes());
    header[8..16].copy_from_slice(b"WAVEfmt ");
    header[16..20].copy_from_slice(&16u32.to_le_bytes());
    header[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
    header[22..24].copy_from_slice(&2u16.to_le_bytes()); // stereo
    header[24..28].copy_from_slice(&SAMPLE_RATE.to_le_bytes());
    header[28..32].copy_from_slice(&(SAMPLE_RATE * FRAME_BYTES).to_le_bytes());
    header[32..34].copy_from_slice(&(FRAME_BYTES as u16).to_le_bytes());
    header[34..36].copy_from_slice(&16u16.to_le_bytes());
    header[36..40].copy_from_slice(b"data");
    header[40..44].copy_from_slice(&data_bytes.to_le_bytes());
    file.write_all(&header)?;

    let mut pcm = [[0; 2]; BLOCK];
    let mut encoded = [0; BLOCK * FRAME_BYTES as usize];
    let mut start = 0;
    while start < count {
        let len = (count - start).min(BLOCK as u32);
        let block = &mut pcm[..len as usize];
        mixer.render_block(u64::from(start), block)?;
        let bytes = &mut encoded[..block.len() * FRAME_BYTES as usize];
        for (&[left, right], frame) in block.iter().zip(bytes.chunks_exact_mut(FRAME_BYTES as usize))
        {
            frame[..2].copy_from_slice(&left.to_le_bytes());
            frame[2..].copy_from_slice(&right.to_le_bytes());
        }
        file.write_all(bytes)?;
        start += len;
    }
    file.sync_all()?;
    Ok(())
}

fn remove_partial(path: &Path, _created: &File) -> io::Result<()> {
    let remove = || -> io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;

            // Keep the original file open and don't unlink an entry that was
            // already replaced. The caller controls the staging directory.
            let entry = fs::symlink_metadata(path)?;
            let created = _created.metadata()?;
            if (entry.dev(), entry.ino()) != (created.dev(), created.ino()) {
                return Ok(());
            }
        }
        fs::remove_file(path)
    };
    match remove() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
