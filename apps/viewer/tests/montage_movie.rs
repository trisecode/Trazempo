#![cfg(target_os = "macos")]

#[path = "../src/bin/trazempo-editor/montage/movie.rs"]
mod movie;
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/montage/preview.rs"]
mod preview;
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use movie::Movie;
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};
use trazempo_pose::sequence::Sequence;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let output = ok(Command::new("mktemp").arg("-d").output().unwrap());
        Self(PathBuf::from(String::from_utf8(output).unwrap().trim()).canonicalize().unwrap())
    }

    fn sequence(&self, width: u32, height: u32) -> (PathBuf, Sequence) {
        let root = self.0.join("scene %:雪");
        fs::create_dir(&root).unwrap();
        for (name, fill) in [("a", "255,0,0,128"), ("b", "0,255,0,192"), ("c", "0,0,255,255")] {
            let shot = root.join(name);
            fs::create_dir(&shot).unwrap();
            fs::write(shot.join("graph.json"), format!(r#"{{"version":3,"canvas":{{"width":{width},"height":{height}}},"duration":1,"fps":29,"nodes":[
                {{"id":"field","parent":null,"order":0,"shape":{{"geometry":{{"kind":"rect","origin":[0,0],"size":[{width},{height}]}},"fill":[{fill}]}}}},
                {{"id":"timing","parent":null,"order":1,"motion":{{"x":[[0,0,"linear"],[1,232,"linear"]]}},"shape":{{"geometry":{{"kind":"rect","origin":[0,0],"size":[8,8]}},"fill":[255,255,255,255]}}}}
            ]}}"#)).unwrap();
        }
        fs::write(root.join("sequence.json"), format!(r#"{{"version":1,"canvas":{{"width":{width},"height":{height}}},"fps":29,"shots":[
            {{"id":"first","project":"a","in_frame":2,"out_frame":7}},
            {{"id":"dissolve","project":"b","in_frame":1,"out_frame":7,"transition":{{"kind":"dissolve","frames":3}}}},
            {{"id":"cut","project":"c","in_frame":1,"out_frame":4}}
        ]}}"#)).unwrap();
        let sequence = Sequence::open(&root).unwrap();
        (root, sequence)
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0).unwrap().map(|entry| {
            entry.unwrap().file_name().into_string().unwrap()
        }).collect();
        names.sort();
        names
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn ok(out: Output) -> Vec<u8> {
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.stderr.is_empty(), "{}", String::from_utf8_lossy(&out.stderr));
    out.stdout
}

fn wait<T>(mut f: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = f() {
            return value;
        }
        assert!(start.elapsed() < Duration::from_secs(15), "export timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

fn tone(dir: &Path, kind: &str, period: usize, level: i16, channel: usize) -> PathBuf {
    let len: u32 = 16_000;
    let data_len = len * 4;
    let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\0\0\0\0".to_vec();
    wav[4..8].copy_from_slice(&(36 + data_len).to_le_bytes());
    wav[40..44].copy_from_slice(&data_len.to_le_bytes());
    for i in 0..len as usize {
        let mut sample = [0; 2];
        let phase = (i % period) as f64 * std::f64::consts::TAU / period as f64;
        sample[channel] = (phase.sin() * f64::from(level)).round() as i16;
        for value in sample {
            wav.extend_from_slice(&value.to_le_bytes());
        }
    }
    let mut hash = Command::new("/usr/bin/shasum").args(["-a", "256"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    hash.stdin.take().unwrap().write_all(&wav).unwrap();
    let hash = String::from_utf8(ok(hash.wait_with_output().unwrap())).unwrap();
    let digest = hash.split_ascii_whitespace().next().unwrap();
    fs::create_dir(dir.join("audio-assets")).unwrap();
    let path = dir.join(format!("audio-assets/{digest}.wav"));
    fs::write(&path, wav).unwrap();
    fs::write(dir.join("audio.json"), format!(r#"{{"version":1,"sample_rate":48000,
        "assets":[{{"id":"wave","prepared_sha256":"{digest}","sample_frames":{len}}}],
        "tracks":[{{"id":"sound","kind":"{kind}","gain":1.0,"mute":false,"solo":false}}],
        "clips":[{{"id":"tone","asset_id":"wave","track_id":"sound","start":0,"source_start":0,"source_end":{len}}}]
    }}"#)).unwrap();
    path
}

fn probe(movie: &Path, stream: &str, fields: &str) -> String {
    String::from_utf8(ok(Command::new("ffprobe")
        .args(["-v", "error", "-count_frames", "-select_streams", stream, "-show_entries", fields, "-of", "default=noprint_wrappers=1"])
        .arg(movie).output().unwrap())).unwrap()
}

fn decode(movie: &Path, format: &str, mapping: &[&str]) -> Vec<u8> {
    ok(Command::new("ffmpeg").args(["-nostdin", "-v", "error", "-i"])
        .arg(movie).args(mapping).args(["-f", format, "pipe:1"]).output().unwrap())
}

#[test]
fn mp4_matches_preview_and_audio_grid_and_keeps_occupied_siblings() {
    let scratch = Scratch::new();
    let (root, sequence) = scratch.sequence(65, 33);
    tone(&root, "music", 101, 3200, 1);
    tone(&root.join("a"), "voice", 64, 8000, 0);
    tone(&root.join("b"), "voice", 76, 8000, 0);
    let manifest = fs::read(root.join("sequence.json")).unwrap();
    let first = root.with_file_name("scene %:雪-export");
    let second = root.with_file_name("scene %:雪-export-2");
    let third = root.with_file_name("scene %:雪-export-3");
    fs::write(&first, b"keep").unwrap();
    fs::create_dir(&second).unwrap();
    symlink("absent", &third).unwrap();

    let mut job = Movie::start(&root, &sequence).unwrap();
    let path = wait(|| job.poll()).unwrap();
    assert_eq!(job.progress(), 11);
    assert_eq!(job.poll(), None);
    assert_eq!(path, root.with_file_name("scene %:雪-export-4").join("sequence.mp4"));
    assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    assert_eq!(fs::read(&first).unwrap(), b"keep");
    assert_eq!(fs::read_dir(&second).unwrap().count(), 0);
    assert_eq!(fs::read_link(&third).unwrap(), Path::new("absent"));
    assert_eq!(fs::read(root.join("sequence.json")).unwrap(), manifest);
    assert_eq!(scratch.names().len(), 5);

    let video = probe(&path, "v:0", "stream=codec_name,width,height,pix_fmt,avg_frame_rate,duration,nb_read_frames");
    assert_eq!(video, "codec_name=h264\nwidth=66\nheight=34\npix_fmt=yuv420p\navg_frame_rate=29/1\nduration=0.379310\nnb_read_frames=11\n");
    let audio = probe(&path, "a:0", "stream=codec_name,sample_rate,channels,time_base,duration_ts");
    assert_eq!(audio, "codec_name=aac\nsample_rate=48000\nchannels=2\ntime_base=1/48000\nduration_ts=18207\n");

    let rgb = decode(&path, "rawvideo", &["-map", "0:v:0", "-pix_fmt", "rgb24"]);
    let yuv = decode(&path, "rawvideo", &["-map", "0:v:0", "-pix_fmt", "yuv420p"]);
    assert_eq!(rgb.len(), 11 * 66 * 34 * 3);
    assert_eq!(yuv.len(), 11 * 66 * 34 * 3 / 2);
    let mut preview = preview::Renderer::new();
    for (global, (frame, planes)) in rgb.chunks_exact(66 * 34 * 3)
        .zip(yuv.chunks_exact(66 * 34 * 3 / 2)).enumerate() {
        let picture = preview.render(&sequence, global as u64).unwrap();
        let color = &picture[(20 * 65 + 48) * 4..][..3];
        assert_eq!(color, match global {
            0..=2 => &[128, 0, 0],
            3 => &[64, 96, 0],
            4..=7 => &[0, 192, 0],
            _ => &[0, 0, 255],
        });
        for (actual, expected) in frame[(20 * 66 + 48) * 3..][..3].iter().zip(color) {
            assert!(actual.abs_diff(*expected) <= 5, "frame {global}: {actual} != {expected}");
        }
        // At edges 4:2:0 shares chroma with adjacent pixels, and decoding to
        // RGB clips out-of-gamut results. Compare the native luma plane there.
        for x in 0..62 {
            let px = &picture[(3 * 65 + x) * 4..];
            let [r, g, b] = [px[0] as u32, px[1] as u32, px[2] as u32];
            let expected = 16 + ((66 * r + 129 * g + 25 * b + 128) >> 8);
            let actual = u32::from(planes[3 * 66 + x]);
            assert!(actual.abs_diff(expected) <= 8, "timing marker at frame {global}, x={x}: {actual} != {expected}");
        }
        assert!(planes[33 * 66 + 65].abs_diff(16) <= 3, "black padding at frame {global}");
    }
    let pcm = decode(&path, "s16le", &["-map", "0:a:0", "-c:a", "pcm_s16le"]);
    let mix = sequence.audio_mix(&root).unwrap();
    assert_eq!(mix.duration_frames(), 18_207);
    assert!((18_207..18_207 + 1024).contains(&(pcm.len() / 4)));
    let mut expected = vec![[0i16; 2]; 18_207];
    mix.render_block(0, &mut expected).unwrap();
    for (channel, window) in [(0, 300..4700), (0, 5100..12_900), (0, 13_500..17_000), (1, 300..15_700)] {
        let mut power = 0.0;
        let mut error = 0.0;
        let len = window.len();
        for i in window {
            let index = i * 4 + channel * 2;
            let actual = f64::from(i16::from_le_bytes([pcm[index], pcm[index + 1]]));
            let reference = f64::from(expected[i][channel]);
            power += reference.powi(2);
            error += (reference - actual).powi(2);
        }
        assert!(error.sqrt() < 0.16 * power.sqrt() + 40.0 * (len as f64).sqrt(), "AAC timing/level error: {error}, reference power: {power}");
    }
}

#[test]
fn preflight_rejects_missing_late_graph_and_audio_before_launch_then_recovers() {
    let scratch = Scratch::new();
    let (root, sequence) = scratch.sequence(65, 33);
    let marker = scratch.0.join("started");
    let graph = root.join("c/graph.json");
    let source = fs::read(&graph).unwrap();
    fs::remove_file(&graph).unwrap();
    let mut job = Movie::start_with(&root, &sequence, encoder(&marker, "observe")).unwrap();
    let error = wait(|| job.poll()).unwrap_err();
    assert!(error.contains("/c"), "{error}");
    assert_eq!(job.progress(), 0);
    assert_eq!(scratch.names(), ["scene %:雪"]);

    fs::write(&graph, &source).unwrap();
    let wav = tone(&root.join("c"), "voice", 52, 4000, 0);
    let bytes = fs::read(&wav).unwrap();
    fs::remove_file(&wav).unwrap();
    let mut job = Movie::start_with(&root, &sequence, encoder(&marker, "observe")).unwrap();
    let error = wait(|| job.poll()).unwrap_err();
    assert!(error.contains(".wav"), "{error}");
    assert_eq!(job.progress(), 0);
    assert_eq!(scratch.names(), ["scene %:雪"]);
    assert_eq!(fs::read(&graph).unwrap(), source);
    fs::write(&wav, bytes).unwrap();
    let mut job = Movie::start(&root, &sequence).unwrap();
    assert!(wait(|| job.poll()).unwrap().is_file());
    assert_eq!(job.progress(), 11);
}

#[test]
fn cancel_and_drop_reap_blocked_encoder_remove_stage_and_allow_retry() {
    let scratch = Scratch::new();
    let (root, sequence) = scratch.sequence(513, 257);
    let marker = scratch.0.join("started");
    for (mode, cancel) in [("block", true), ("block", false), ("finish", false)] {
        let mut job = Movie::start_with(&root, &sequence, encoder(&marker, mode)).unwrap();
        let pid = wait(|| {
            assert_eq!(job.poll(), None, "encoder stopped before its cancellation barrier");
            fs::read_to_string(&marker).ok().filter(|s| s.ends_with('\n'))
        });
        assert_eq!(job.progress(), if mode == "block" { 0 } else { 11 });
        assert!(!root.with_file_name("scene %:雪-export").exists());
        let start = Instant::now();
        if cancel {
            job.cancel();
            assert_eq!(wait(|| job.poll()), Err("Export canceled".to_owned()));
            assert_eq!(job.progress(), 0);
        }
        drop(job);
        assert!(start.elapsed() < Duration::from_secs(3));
        assert_reaped(&pid);
        assert_eq!(scratch.names(), ["scene %:雪", "started"]);
        fs::remove_file(&marker).unwrap();
    }
    let job = Movie::start(&root, &sequence).unwrap();
    let path = root.with_file_name("scene %:雪-export").join("sequence.mp4");
    wait(|| path.is_file().then_some(()));
    // Close after publication but before polling the result.
    drop(job);
    assert!(path.is_file());
    assert_eq!(scratch.names(), ["scene %:雪", "scene %:雪-export"]);
}

#[test]
fn encoder_failure_keeps_bounded_diagnostic_and_leaves_no_output() {
    let scratch = Scratch::new();
    let (root, sequence) = scratch.sequence(513, 257);
    let marker = scratch.0.join("started");
    let mut job = Movie::start_with(&root, &sequence, encoder(&marker, "fail")).unwrap();
    let error = wait(|| job.poll()).unwrap_err();
    assert!(error.contains("FFmpeg MP4 failed (exit status: 17)"), "{error}");
    assert!(error.ends_with("fixture: cannot encode MP4"), "{error}");
    assert!(error.len() < 4250, "unbounded diagnostic: {} bytes", error.len());
    assert_eq!(job.progress(), 0);
    assert_reaped(&fs::read_to_string(&marker).unwrap());
    assert_eq!(scratch.names(), ["scene %:雪", "started"]);
}

fn assert_reaped(pid: &str) {
    let probe = Command::new("/bin/kill")
        .args(["-0", pid.trim()])
        .output()
        .unwrap();
    assert_eq!(probe.status.code(), Some(1));
    assert!(probe.stdout.is_empty());
    assert!(String::from_utf8_lossy(&probe.stderr).contains("No such process"));
}

fn encoder(marker: &Path, mode: &str) -> Command {
    let mut program = Command::new(std::env::current_exe().unwrap());
    program.args(["--exact", "encoder_fixture", "--nocapture", "--"])
        .env("TRAZEMPO_MOVIE_TEST_READY", marker)
        .env("TRAZEMPO_MOVIE_TEST_MODE", mode);
    program
}

#[test]
fn native_activity_is_balanced_across_export_outcomes() {
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "native_activity_fixture", "--nocapture"])
        .env("TRAZEMPO_MOVIE_TEST_ACTIVITY", "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stdout}\n{stderr}");
    assert!(stdout.contains("test result: ok. 1 passed; 0 failed;"), "{stdout}");
    let activity = "montage activity begin\nmontage activity end\n";
    assert_eq!(stderr, format!("{activity}published\n{}preflight\n{activity}encoder error\n{}canceled and dropped\n",
        activity.repeat(3), activity.repeat(4)));
}

#[test]
fn native_activity_fixture() {
    if std::env::var_os("TRAZEMPO_MOVIE_TEST_ACTIVITY").is_none() {
        return;
    }
    mp4_matches_preview_and_audio_grid_and_keeps_occupied_siblings();
    eprintln!("published");
    preflight_rejects_missing_late_graph_and_audio_before_launch_then_recovers();
    eprintln!("preflight");
    encoder_failure_keeps_bounded_diagnostic_and_leaves_no_output();
    eprintln!("encoder error");
    cancel_and_drop_reap_blocked_encoder_remove_stage_and_allow_retry();
    eprintln!("canceled and dropped");
}

#[test]
fn encoder_fixture() {
    let Some(marker) = std::env::var_os("TRAZEMPO_MOVIE_TEST_READY") else { return; };
    let mode = std::env::var("TRAZEMPO_MOVIE_TEST_MODE").unwrap();
    if mode == "finish" {
        io::copy(&mut io::stdin().lock(), &mut io::sink()).unwrap();
        fs::write("sequence.mp4", b"unpublished").unwrap();
    } else if mode == "block" {
        // Confirm a write has begun without consuming the rest of the frame
        // (which is much larger than the socket buffer).
        io::stdin().lock().read_exact(&mut [0]).unwrap();
    }
    fs::write(marker, format!("{}\n", std::process::id())).unwrap();
    if mode == "fail" {
        eprintln!("{}", "x".repeat(128 * 1024));
        eprintln!("fixture: cannot encode MP4");
        std::process::exit(17);
    }
    thread::sleep(Duration::from_secs(20));
}

#[test]
fn replaced_graph_link_is_not_exported() {
    let scratch = Scratch::new();
    let (root, sequence) = scratch.sequence(65, 33);
    let graph = root.join("c/graph.json");
    fs::rename(&graph, root.join("original.json")).unwrap();
    symlink("../original.json", &graph).unwrap();
    let mut job = Movie::start(&root, &sequence).unwrap();
    let error = wait(|| job.poll()).unwrap_err();
    assert!(error.contains("graph.json"), "{error}");
    assert_eq!(job.progress(), 0);
    assert_eq!(scratch.names(), ["scene %:雪"]);
    assert_eq!(fs::read_link(graph).unwrap(), Path::new("../original.json"));
}

#[test]
fn opaque_dialogue_cannot_be_silently_exported() {
    let scratch = Scratch::new();
    let (root, sequence) = scratch.sequence(65, 33);
    let draft = root.join("c/dialogue.json");
    fs::write(&draft, b"draft").unwrap();
    let mut job = Movie::start(&root, &sequence).unwrap();
    let error = wait(|| job.poll()).unwrap_err();
    assert!(error.contains("dialogue.json"), "{error}");
    assert_eq!(job.progress(), 0);
    assert_eq!(scratch.names(), ["scene %:雪"]);
    assert_eq!(fs::read(draft).unwrap(), b"draft");
}

#[test]
fn stale_fifo_is_rejected_before_opening_a_blocking_reader() {
    let scratch = Scratch::new();
    let (root, sequence) = scratch.sequence(65, 33);
    let graph = root.join("c/graph.json");
    fs::remove_file(&graph).unwrap();
    assert!(Command::new("/usr/bin/mkfifo").arg(&graph).status().unwrap().success());
    let mut job = Movie::start(&root, &sequence).unwrap();
    // Never join a blocked worker if the regression returns. The watchdog
    // releases it with a nonblocking writer before asserting the outcome.
    let (tx,rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let result=wait(|| job.poll());
        let _=tx.send((result,job.progress()));
    });
    let result=rx.recv_timeout(std::time::Duration::from_secs(2));
    if result.is_err() {
        let _ = fs::OpenOptions::new().read(true).write(true).open(&graph);
    }
    let (outcome,progress)=result.expect("FIFO blocked movie preflight");
    worker.join().unwrap();
    assert!(outcome.unwrap_err().contains("graph.json"));
    assert_eq!(progress,0);
    assert_eq!(scratch.names(),["scene %:雪"]);
}
