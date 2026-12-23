//! Export the in-memory montage to a new sibling, using the same renderer as preview.
#[path = "movie/activity.rs"]
mod activity;
#[path = "movie/encoder.rs"]
mod encoder;

use super::preview::Renderer;
use crate::workspace::project::{Stage, publish_sibling};
use encoder::Encoder;
use std::{
    fs::{self, DirBuilder, File, Permissions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    thread::{self, JoinHandle},
};
use trazempo_pose::sequence::{Sequence, SequenceMix};
use trazempo_viewer::RenderResult;

const MOVIE: &str = "sequence.mp4";
type Outcome = Result<PathBuf, String>;

#[derive(Default)]
struct State {
    frames: AtomicU64,
    canceled: AtomicBool,
    publication: Mutex<()>,
}

impl State {
    fn check(&self) -> io::Result<()> {
        if self.canceled.load(Relaxed) {
            return Err(io::Error::other("Export canceled"));
        }
        Ok(())
    }
}

pub(crate) struct Movie {
    state: Arc<State>,
    worker: Option<JoinHandle<Outcome>>,
}

impl Movie {
    pub(crate) fn start(root: &Path, sequence: &Sequence) -> RenderResult<Self> {
        Self::start_with(root, sequence, Command::new("ffmpeg"))
    }

    pub(super) fn start_with(
        root: &Path,
        sequence: &Sequence,
        command: Command,
    ) -> RenderResult<Self> {
        let root = root.to_owned();
        let sequence = sequence.clone();
        let state = Arc::new(State::default());
        let shared = Arc::clone(&state);
        let worker = thread::Builder::new()
            .name("trazempo-sequence-export".into())
            .spawn(move || {
                let _activity = activity::ExportActivity::begin();
                export(&root, &sequence, command, &shared).map_err(|error| error.to_string())
            })?;
        Ok(Self {
            state,
            worker: Some(worker),
        })
    }

    pub(crate) fn progress(&self) -> u64 {
        self.state.frames.load(Relaxed)
    }

    pub(crate) fn poll(&mut self) -> Option<Outcome> {
        if !self.worker.as_ref()?.is_finished() {
            return None;
        }
        Some(
            self.worker
                .take()?
                .join()
                .unwrap_or_else(|_| Err("Export worker stopped unexpectedly".into())),
        )
    }

    pub(crate) fn cancel(&mut self) {
        // If the exclusive rename already won, leave the finished movie alone.
        let _gate = self.state.publication.lock().unwrap();
        self.state.canceled.store(true, Relaxed);
    }
}

impl Drop for Movie {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            self.cancel();
            let _ = worker.join();
        }
    }
}

fn export(
    root: &Path,
    sequence: &Sequence,
    command: Command,
    state: &State,
) -> RenderResult<PathBuf> {
    state.check()?;
    let root = root.canonicalize()?;
    super::preview::preflight(sequence, true, || state.check())?;
    state.check()?;
    let mix = sequence.audio_mix(&root)?;
    state.check()?;

    let stage = Stage::new(&root, "sequence-export")?;
    let media = stage.0.join("media");
    DirBuilder::new().mode(0o700).create(&media)?;
    write_mix(&stage.0.join("mix.s16le"), &mix, state)?;
    drop(mix);

    let mut encoder = Encoder::start(command, &media, sequence, state)?;
    let mut renderer = Renderer::new();
    for global in 0..sequence.clock().frame_count() {
        state.check()?;
        // RGB is already premultiplied. Dropping alpha composites it over black
        // without unpremultiplying translucent shapes or transitions.
        let pixels = renderer.render(sequence, global)?;
        encoder.write_frame(&pixels, state)?;
        state.frames.store(global + 1, Relaxed);
    }
    encoder.finish(state)?;

    let movie = media.join(MOVIE);
    let file = fs::symlink_metadata(&movie)?;
    if !file.is_file() || file.len() == 0 {
        return Err("FFmpeg did not produce a complete MP4".into());
    }
    fs::set_permissions(&movie, Permissions::from_mode(0o600))?;
    let _gate = state.publication.lock().unwrap();
    state.check()?;
    Ok(publish_sibling(&media, &root, "-export")?.join(MOVIE))
}

// FFmpeg reads this exact 48 kHz stereo PCM grid as a second input. Only one
// block is materialized here; the raw file stays private in the sibling stage.
fn write_mix(path: &Path, mix: &SequenceMix, state: &State) -> RenderResult<()> {
    const BLOCK: usize = 4096;
    let mut file = File::create_new(path)?;
    let mut samples = [[0i16; 2]; BLOCK];
    let mut bytes = [0; 4 * BLOCK];
    let mut start = 0;
    while start < mix.duration_frames() {
        state.check()?;
        let count = (mix.duration_frames() - start).min(BLOCK as u64) as usize;
        mix.render_block(start, &mut samples[..count])?;
        for (&[left, right], frame) in samples[..count].iter().zip(bytes.chunks_exact_mut(4)) {
            frame[..2].copy_from_slice(&left.to_le_bytes());
            frame[2..].copy_from_slice(&right.to_le_bytes());
        }
        file.write_all(&bytes[..4 * count])?;
        start += count as u64;
    }
    Ok(())
}
