//! Own the encoder and publish only after both outputs finish successfully.
use super::project::{Stage, publish_sibling};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, ExitStatus, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use trazempo_pose::graph::Graph;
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
        for child in self.children.lock().unwrap().iter_mut().flatten() {
            let _ = child.kill();
        }
    }
}

pub struct ExportJob {
    state: Arc<State>,
    total: u32,
    worker: Option<JoinHandle<Outcome>>,
}

impl ExportJob {
    pub(super) fn start(
        source: PathBuf,
        scene: Arc<[u8]>,
        edits: Option<Vec<u8>>,
        total: u32,
        encoders: [Command; 2],
    ) -> RenderResult<Self> {
        let state = Arc::new(State::default());
        let shared = Arc::clone(&state);
        let worker = thread::Builder::new()
            .name("trazempo-export".into())
            .spawn(move || {
                export(source, &scene, edits.as_deref(), total, encoders, &shared)
                    .map_err(|error| error.to_string())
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
            self.state.canceled.store(true, Relaxed);
            // Kill before joining: the worker might be blocked writing to the encoder's pipe.
            self.state.kill_encoders();
            let _ = worker.join();
        }
    }
}

struct Encoders<'a>(&'a State);

impl Encoders<'_> {
    fn spawn(&self, index: usize, cmd: &mut Command) -> RenderResult<ChildStdin> {
        let mut children = self.0.children.lock().unwrap();
        self.0.check_canceled()?;
        let child = cmd
            .spawn()
            .map_err(|error| format!("Cannot start FFmpeg (check PATH): {error}"))?;
        Ok(children[index].insert(child).stdin.take().unwrap())
    }

    fn wait(&self, index: usize) -> io::Result<ExitStatus> {
        loop {
            {
                let mut children = self.0.children.lock().unwrap();
                if let Some(status) = children[index].as_mut().unwrap().try_wait()? {
                    children[index] = None;
                    return Ok(status);
                }
            }
            thread::sleep(Duration::from_millis(10));
        }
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
    scene: &[u8],
    edits: Option<&[u8]>,
    total: u32,
    mut commands: [Command; 2],
    state: &State,
) -> RenderResult<PathBuf> {
    state.check_canceled()?;
    let graph = Graph::parse(scene)?.with_adjustments(edits)?;
    let stage = Stage::new(&source, "export")?;
    let media = stage.0.join("media");
    fs::create_dir(&media)?;
    fs::create_dir(media.join("frames"))?;
    let logs = [stage.0.join("png.log"), stage.0.join("mp4.log")];
    let canvas = graph.canvas();
    let size = format!("{}x{}", canvas.width, canvas.height);
    let fps = graph.fps().to_string();
    for (cmd, log) in commands.iter_mut().zip(&logs) {
        // Relative output names avoid treating user paths as FFmpeg URLs or patterns.
        cmd.current_dir(&media)
            .env_remove("FFREPORT")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(File::create(log)?)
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
                "-threads",
                "2",
                "-fps_mode",
                "passthrough",
            ]);
    }
    commands[0].args(["-c:v", "png", "-start_number", "0", "frames/%03d.png"]);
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
    let encoders = Encoders(state);
    let png = encoders.spawn(0, &mut commands[0])?;
    let mp4 = encoders.spawn(1, &mut commands[1])?;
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
    let mut failures = Vec::new();
    for (index, (format, log)) in ["PNG", "MP4"].into_iter().zip(logs).enumerate() {
        let status = encoders.wait(index)?;
        if !status.success() {
            let mut detail = Vec::new();
            File::open(log)?.take(4096).read_to_end(&mut detail)?;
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
    let png_count =
        fs::read_dir(media.join("frames"))?.try_fold(0, |count, entry| entry.map(|_| count + 1))?;
    let movie = fs::metadata(media.join("graph.mp4"))?;
    if png_count != total || !movie.is_file() || movie.len() == 0 {
        return Err("FFmpeg did not produce all PNG frames and the MP4".into());
    }
    state.check_canceled()?;
    publish_sibling(&media, &source, "-export")
}
