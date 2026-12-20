//! The export worker owns FFmpeg; writes have a short timeout and stderr is nonblocking.
use super::{MOVIE, State};
use std::{
    io::{self, Read, Write},
    net::Shutdown,
    os::{fd::OwnedFd, unix::net::UnixStream},
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};
use trazempo_pose::{audio_mix::SAMPLE_RATE, sequence::Sequence};
use trazempo_viewer::RenderResult;

const STDERR_LIMIT: usize = 4096;
const TICK: Duration = Duration::from_millis(5);
const TIMEOUT: Duration = Duration::from_secs(120);

pub(super) struct Encoder {
    child: Child,
    input: UnixStream,
    stderr: UnixStream,
    tail: Vec<u8>,
}

impl Encoder {
    pub(super) fn start(
        mut command: Command,
        media: &Path,
        sequence: &Sequence,
        state: &State,
    ) -> RenderResult<Self> {
        let (input, reader) = UnixStream::pair()?;
        let (stderr, writer) = UnixStream::pair()?;
        // The timeout wakes the worker for cancellation even when FFmpeg stops
        // reading, without throttling an encoder that is already consuming frames.
        input.set_write_timeout(Some(TICK))?;
        stderr.set_nonblocking(true)?;
        let canvas = sequence.canvas();
        let size = format!("{}x{}", canvas.width, canvas.height);
        let fps = sequence.fps().to_string();
        let rate = SAMPLE_RATE.to_string();
        state.check()?;
        let child = command
            .current_dir(media)
            .env_remove("FFREPORT")
            .stdin(OwnedFd::from(reader))
            .stdout(Stdio::null())
            .stderr(OwnedFd::from(writer))
            .args(["-nostdin", "-v", "error", "-xerror", "-n", "-filter_threads", "1"])
            .args(["-f", "rawvideo", "-pixel_format", "rgba", "-video_size", &size])
            .args(["-framerate", &fps, "-i", "pipe:0"])
            .args(["-f", "s16le", "-ar", &rate, "-ac", "2", "-i", "../mix.s16le"])
            .args(["-map", "0:v:0", "-map", "1:a:0", "-threads:v", "2", "-threads:a", "1"])
            .args([
                "-fps_mode",
                "passthrough",
                "-vf",
                "format=rgb24,pad=ceil(iw/2)*2:ceil(ih/2)*2:0:0:black",
            ])
            .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "17", "-pix_fmt", "yuv420p"])
            // Keep the audio edit list on its sample grid and don't shorten
            // the video to an AAC packet boundary.
            .args(["-c:a", "aac", "-b:a", "192k", "-movie_timescale", &rate])
            .args(["-movflags", "+faststart", MOVIE])
            .spawn()
            .map_err(|error| format!("Cannot start FFmpeg (check PATH): {error}"))?;
        Ok(Self {
            child,
            input,
            stderr,
            tail: Vec::with_capacity(STDERR_LIMIT),
        })
    }

    fn drain(&mut self) -> io::Result<bool> {
        let mut buffer = [0; STDERR_LIMIT];
        let len = match self.stderr.read(&mut buffer) {
            Ok(0) => return Ok(false),
            Ok(len) => len,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(false),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => return Ok(true),
            Err(error) => return Err(error),
        };
        self.tail.drain(..(self.tail.len() + len).saturating_sub(STDERR_LIMIT));
        self.tail.extend_from_slice(&buffer[..len]);
        Ok(true)
    }

    fn observe(&mut self) -> io::Result<Option<ExitStatus>> {
        self.drain()?;
        self.child.try_wait()
    }

    fn exit(&mut self, status: ExitStatus, early: bool) -> RenderResult<()> {
        // FFmpeg has exited, but the socket can still hold its final error line.
        // Keep the drain finite even if an inherited writer is still open.
        for _ in 0..64 {
            if !self.drain()? {
                break;
            }
        }
        if !status.success() {
            let detail = String::from_utf8_lossy(&self.tail);
            return Err(format!("FFmpeg MP4 failed ({status}). {}", detail.trim())
                .trim_end()
                .to_owned()
                .into());
        }
        if early {
            return Err("FFmpeg closed the frame stream before the sequence ended".into());
        }
        Ok(())
    }

    pub(super) fn write_frame(&mut self, mut bytes: &[u8], state: &State) -> RenderResult<()> {
        let mut last_write = Instant::now();
        while !bytes.is_empty() {
            state.check()?;
            if let Some(status) = self.observe()? {
                return self.exit(status, true);
            }
            match self.input.write(bytes) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero).into()),
                Ok(count) => {
                    bytes = &bytes[count..];
                    last_write = Instant::now();
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::Interrupted
                    ) =>
                {
                    if last_write.elapsed() >= TIMEOUT {
                        return Err("FFmpeg timed out writing a video frame".into());
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::BrokenPipe => {
                    return self.wait(state, true);
                }
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    pub(super) fn finish(mut self, state: &State) -> RenderResult<()> {
        let _ = self.input.shutdown(Shutdown::Write);
        self.wait(state, false)
    }

    fn wait(&mut self, state: &State, early: bool) -> RenderResult<()> {
        let start = Instant::now();
        loop {
            state.check()?;
            if let Some(status) = self.observe()? {
                return self.exit(status, early);
            }
            if start.elapsed() >= TIMEOUT {
                return Err("FFmpeg timed out finishing the MP4".into());
            }
            thread::sleep(TICK);
        }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
