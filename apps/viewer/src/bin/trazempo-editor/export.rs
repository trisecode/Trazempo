//! Own the encoders and publish only after every requested output succeeds.
#[path = "export/audio.rs"]
mod audio;

use super::project::{Stage, publish_sibling};
use std::{
    fs::{self, DirBuilder, Permissions},
    io::{self, Read, Write},
    os::{
        fd::OwnedFd,
        unix::{
            fs::{DirBuilderExt, PermissionsExt},
            net::UnixStream,
        },
    },
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, ExitStatus, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use trazempo_pose::{
    audio_mix::{Mixer, SAMPLE_RATE},
    graph::Graph,
};
use trazempo_viewer::{RenderResult, graph_playback::write_frames};

type Outcome = Result<PathBuf, String>;

#[derive(Default)]
struct State {
    frames: AtomicU32,
    canceled: AtomicBool,
    children: Mutex<[Option<Child>; 2]>,
}

impl State {
    fn check_canceled(&self) -> io::Result<()> {
        if self.canceled.load(Relaxed) {
            Err(io::Error::other("Export canceled"))
        } else {
            Ok(())
        }
    }

    fn kill_encoders(&self) {
        kill(&mut self.children.lock().unwrap());
    }

    fn cancel(&self) {
        let mut gate = self.children.lock().unwrap();
        self.canceled.store(true, Relaxed);
        kill(&mut gate);
    }

    fn publish(&self, media: &Path, source: &Path) -> RenderResult<PathBuf> {
        // Cancellation and the exclusive rename share the same gate. If the
        // rename wins, close must leave the already-published media alone.
        let _gate = self.children.lock().unwrap();
        self.check_canceled()?;
        publish_sibling(media, source, "-export")
    }
}

pub struct ExportJob {
    state: Arc<State>,
    total: u32,
    worker: Option<JoinHandle<Outcome>>,
}

pub(super) enum ExportGraph {
    Scene {
        scene: Arc<[u8]>,
        edits: Option<Vec<u8>>,
    },
    Committed(Graph),
}

impl ExportGraph {
    fn resolve(self) -> RenderResult<Graph> {
        match self {
            Self::Scene { scene, edits } => {
                Ok(Graph::parse(&scene)?.with_adjustments(edits.as_deref())?)
            }
            Self::Committed(graph) => Ok(graph),
        }
    }
}

impl ExportJob {
    pub(super) fn start(
        source: PathBuf,
        graph: ExportGraph,
        total: u32,
        encoders: [Command; 2],
        select_mix: impl FnOnce(&Path) -> RenderResult<Option<Arc<Mixer>>> + Send + 'static,
    ) -> RenderResult<Self> {
        let state = Arc::new(State::default());
        let shared = Arc::clone(&state);
        let worker = thread::Builder::new()
            .name("trazempo-export".into())
            .spawn(move || {
                let run = || -> RenderResult<PathBuf> {
                    shared.check_canceled()?;
                    let mix = select_mix(&source)?;
                    export(source, graph, total, encoders, mix.as_deref(), &shared)
                };
                run().map_err(|error| error.to_string())
            })?;
        Ok(Self {
            state,
            total,
            worker: Some(worker),
        })
    }

    pub fn progress(&self) -> (u32, u32) {
        (self.state.frames.load(Relaxed), self.total)
    }

    pub fn poll(&mut self) -> Option<Outcome> {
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
}

impl Drop for ExportJob {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            // Kill before joining: the worker might be blocked writing to the encoder's pipe.
            self.state.cancel();
            let _ = worker.join();
        }
    }
}

struct Encoders<'a>(&'a State);

impl Encoders<'_> {
    fn spawn(&self, index: usize, cmd: &mut Command) -> RenderResult<(ChildStdin, UnixStream)> {
        let (reader, writer) = UnixStream::pair()?;
        reader.set_nonblocking(true)?;
        let mut children = self.0.children.lock().unwrap();
        self.0.check_canceled()?;
        let child = cmd.stderr(OwnedFd::from(writer)).spawn();
        // Command retains its copy of the writer after spawn.
        cmd.stderr(Stdio::null());
        let child = child.map_err(|error| format!("Cannot start FFmpeg (check PATH): {error}"))?;
        Ok((children[index].insert(child).stdin.take().unwrap(), reader))
    }
}

impl Drop for Encoders<'_> {
    fn drop(&mut self) {
        self.0.kill_encoders();
        let children = std::mem::take(&mut *self.0.children.lock().unwrap());
        for mut child in children.into_iter().flatten() {
            let _ = child.wait();
        }
    }
}

fn kill(children: &mut [Option<Child>; 2]) {
    for child in children.iter_mut().flatten() {
        let _ = child.kill();
    }
}

fn watch(state: &State, mut stderr: [UnixStream; 2]) -> io::Result<[(ExitStatus, Vec<u8>); 2]> {
    const LIMIT: usize = 4096;
    let mut statuses = [None; 2];
    let mut tails = [Vec::with_capacity(LIMIT), Vec::with_capacity(LIMIT)];
    let mut buf = [0; LIMIT];
    loop {
        {
            let mut children = state.children.lock().unwrap();
            let mut failed = false;
            for (child, status) in children.iter_mut().zip(&mut statuses) {
                if let Some(exit) = child.as_mut().map(Child::try_wait).transpose()?.flatten() {
                    *child = None;
                    *status = Some(exit);
                    failed |= !exit.success();
                }
            }
            // A failed encoder can leave the frame writer blocked on its peer.
            if failed {
                kill(&mut children);
            }
        }

        let mut drained = false;
        for (stream, tail) in stderr.iter_mut().zip(&mut tails) {
            match stream.read(&mut buf) {
                Ok(0) => {}
                Ok(n) => {
                    tail.drain(..(tail.len() + n).saturating_sub(LIMIT));
                    tail.extend_from_slice(&buf[..n]);
                    drained = true;
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                Err(error) if error.kind() == io::ErrorKind::Interrupted => drained = true,
                Err(error) => return Err(error),
            }
        }
        if !drained {
            if let [Some(png), Some(mp4)] = statuses {
                let [png_tail, mp4_tail] = tails;
                return Ok([(png, png_tail), (mp4, mp4_tail)]);
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
}

struct FramePipe<'a> {
    png: ChildStdin,
    mp4: ChildStdin,
    straight: Vec<u8>,
    state: &'a State,
}

impl Write for FramePipe<'_> {
    fn write(&mut self, frame: &[u8]) -> io::Result<usize> {
        self.state.check_canceled()?;
        let png = if frame.chunks_exact(4).all(|px| px[3] == 255) {
            frame
        } else {
            self.straight.clear();
            self.straight
                .try_reserve_exact(frame.len())
                .map_err(io::Error::other)?;
            self.straight.extend_from_slice(frame);
            for px in self.straight.chunks_exact_mut(4) {
                let alpha = u16::from(px[3]);
                if (1..255).contains(&alpha) {
                    for c in &mut px[..3] {
                        *c = ((u16::from(*c) * 255 + alpha / 2) / alpha).min(255) as u8;
                    }
                }
            }
            &self.straight
        };
        self.png.write_all(png)?;
        self.mp4.write_all(frame)?;
        // write_frames calls write_all once per frame; count only completed writes.
        self.state.frames.fetch_add(1, Relaxed);
        Ok(frame.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.png.flush()?;
        self.mp4.flush()
    }
}

fn export(
    source: PathBuf,
    graph: ExportGraph,
    total: u32,
    mut commands: [Command; 2],
    mixer: Option<&Mixer>,
    state: &State,
) -> RenderResult<PathBuf> {
    state.check_canceled()?;
    let graph = graph.resolve()?;
    let stage = Stage::new(&source, "export")?;
    let media = stage.0.join("media");
    let frames = media.join("frames");
    let mut dirs = DirBuilder::new();
    dirs.mode(0o700);
    dirs.create(&media)?;
    dirs.create(&frames)?;
    let canvas = graph.canvas();
    let size = format!("{}x{}", canvas.width, canvas.height);
    let fps = graph.fps().to_string();
    let wav = media.join("mix.wav");
    if let Some(mixer) = mixer {
        audio::write_mix(&wav, mixer, u64::from(total), graph.fps())
            .map_err(|error| format!("Cannot stage mix.wav: {error}"))?;
        fs::set_permissions(&wav, Permissions::from_mode(0o600))?;
    }
    for cmd in &mut commands {
        // Relative output names avoid treating user paths as FFmpeg URLs or patterns.
        cmd.current_dir(&media)
            .env_remove("FFREPORT")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .args([
                "-nostdin",
                "-v",
                "error",
                "-xerror",
                "-n",
                "-filter_threads",
                "1",
                "-f",
                "rawvideo",
                "-pixel_format",
                "rgba",
                "-video_size",
                &size,
                "-framerate",
                &fps,
                "-i",
                "pipe:0",
            ]);
    }
    if mixer.is_some() {
        commands[1].args(["-f", "wav", "-i", "mix.wav"]);
    }
    for cmd in &mut commands {
        cmd.args(["-threads", "2", "-fps_mode", "passthrough"]);
    }
    commands[0].args(["-c:v", "png", "-start_number", "0", "frames/%03d.png"]);
    if mixer.is_some() {
        // Both inputs cover the exposure grid. Do not shorten the video to an
        // AAC packet boundary, or quantize the MP4 edit list to milliseconds.
        commands[1].args([
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-movie_timescale",
            &SAMPLE_RATE.to_string(),
        ]);
    }
    commands[1].args([
        "-vf",
        "format=rgb24,pad=ceil(iw/2)*2:ceil(ih/2)*2:0:0:black",
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-crf",
        "17",
        "-pix_fmt",
        "yuv420p",
        "-movflags",
        "+faststart",
        "graph.mp4",
    ]);
    let (rendered, statuses) = thread::scope(|scope| -> RenderResult<_> {
        let encoders = Encoders(state);
        let (png, png_err) = encoders.spawn(0, &mut commands[0])?;
        let (mp4, mp4_err) = encoders.spawn(1, &mut commands[1])?;
        // Drain and reap independently of both the output volume and frame writes.
        let watcher = thread::Builder::new().spawn_scoped(scope, move || {
            let result = watch(state, [png_err, mp4_err]);
            if result.is_err() {
                state.kill_encoders();
            }
            result
        })?;
        let rendered = write_frames(
            &graph,
            FramePipe {
                png,
                mp4,
                straight: Vec::new(),
                state,
            },
        );
        if rendered.is_err() {
            state.kill_encoders();
        }
        Ok((
            rendered,
            watcher
                .join()
                .map_err(|_| "FFmpeg monitor stopped unexpectedly")??,
        ))
    })?;
    let mut failures = Vec::new();
    for (format, (status, detail)) in ["PNG", "MP4"].into_iter().zip(statuses) {
        if !status.success() {
            failures.push(
                format!(
                    "FFmpeg {format} failed ({status}). {}",
                    String::from_utf8_lossy(&detail).trim()
                )
                .trim_end()
                .to_owned(),
            );
        }
    }
    if let Err(error) = rendered {
        failures.push(format!("Frame stream: {error}"));
    }
    if !failures.is_empty() {
        return Err(failures.join("\n").into());
    }
    let incomplete = "FFmpeg did not produce all PNG frames and the MP4";
    let mut png_count = 0;
    for png in fs::read_dir(frames)? {
        let png = png?;
        if !png.file_type()?.is_file() {
            return Err(incomplete.into());
        }
        fs::set_permissions(png.path(), Permissions::from_mode(0o600))?;
        png_count += 1;
    }
    let movie = media.join("graph.mp4");
    let metadata = fs::symlink_metadata(&movie)?;
    if png_count != total || !metadata.is_file() || metadata.len() == 0 {
        return Err(incomplete.into());
    }
    fs::set_permissions(movie, Permissions::from_mode(0o600))?;
    if mixer.is_some() {
        let metadata = fs::symlink_metadata(&wav)?;
        if !metadata.is_file() || metadata.len() <= 44 {
            return Err("Export did not produce a complete mix.wav".into());
        }
    }
    state.publish(&media, &source)
}
