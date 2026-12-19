#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
    thread,
    time::{Duration, Instant},
};
use trazempo_pose::{
    audio_mix::{Frame, SAMPLE_RATE},
    audio_project::{AudioEdit, ClipStart, PlacementId, load_audio_document},
};
use trazempo_viewer::audio_transport::{AudioError, AudioTransport, Clock, Output as AudioOutput};
use workspace::{Workspace, export::ExportJob, project::OpenedProject};

const FRAMES: usize = 206;
const SAMPLES: usize = FRAMES * 2_000;
const MID: usize = SAMPLES / 2;
const TAIL: usize = SAMPLES - 6_000;
const SCENE: &str = r#"{"version":3,"canvas":{"width":8,"height":6},"duration":8.58,"fps":24,
    "nodes":[{"id":"wing","parent":null,"order":0,"shape":{"geometry":{"kind":"rect",
    "origin":[0,0],"size":[2,2]},"fill":[255,0,0,255]}}]}"#;

struct Scratch {
    root: PathBuf,
    source: PathBuf,
    wav: PathBuf,
    manifest: String,
}

impl Scratch {
    fn new() -> Self {
        let root = PathBuf::from(
            String::from_utf8(ok(Command::new("mktemp").arg("-d").output().unwrap()))
                .unwrap()
                .trim(),
        )
        .canonicalize()
        .unwrap();
        let source = root.join("take %:雪");
        let media = source.join("audio-assets");
        let mut scratch = Self {
            root,
            source,
            wav: media.join("test.wav"),
            manifest: String::new(),
        };
        fs::create_dir_all(&media).unwrap();
        fs::write(scratch.source.join("graph.json"), SCENE).unwrap();
        let frames = 8_000u32;
        let data_bytes = frames * 4;
        let mut bytes = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\0\0\0\0\0\0\0\0\x04\0\x10\0data\0\0\0\0".to_vec();
        bytes[4..8].copy_from_slice(&(36 + data_bytes).to_le_bytes());
        bytes[24..28].copy_from_slice(&SAMPLE_RATE.to_le_bytes());
        bytes[28..32].copy_from_slice(&(4 * SAMPLE_RATE).to_le_bytes());
        bytes[40..44].copy_from_slice(&data_bytes.to_le_bytes());
        for i in 0..frames {
            for phase in [48., 60.] {
                let angle = std::f64::consts::TAU * f64::from(i) / phase;
                let gain = f64::from(i.min(frames - 1 - i).min(100)) / 100.;
                bytes.extend_from_slice(&((angle.sin() * gain * 16_000.) as i16).to_le_bytes());
            }
        }
        fs::write(&scratch.wav, bytes).unwrap();
        let digest = ok(Command::new("/usr/bin/shasum")
            .args(["-a", "256"])
            .arg(&scratch.wav)
            .output()
            .unwrap());
        let digest = std::str::from_utf8(&digest)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap();
        let wav = media.join(format!("{digest}.wav"));
        fs::rename(&scratch.wav, &wav).unwrap();
        scratch.wav = wav;
        scratch.manifest = format!(r#"{{"version":1,"sample_rate":48000,
          "assets":[{{"id":"tone","prepared_sha256":"{digest}","sample_frames":{frames}}}],
          "tracks":[{{"id":"fx","kind":"effects","gain":0.8}}],
          "clips":[{{"id":"head","track_id":"fx","asset_id":"tone","start":0,"source_start":0,"source_end":{frames}}},
                   {{"id":"middle","track_id":"fx","asset_id":"tone","start":180000,"source_start":0,"source_end":{frames}}},
                   {{"id":"tail","track_id":"fx","asset_id":"tone","start":{TAIL},"source_start":0,"source_end":{frames}}}]}}"#);
        fs::write(scratch.source.join("audio.json"), &scratch.manifest).unwrap();
        scratch
    }

    fn open(&self) -> OpenedProject {
        OpenedProject::open(&self.source).unwrap()
    }

    fn no_publication(&self) {
        assert_eq!(entries(&self.root), ["take %:雪"]);
        assert_eq!(fs::read(self.source.join("graph.json")).unwrap(), SCENE.as_bytes());
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

fn entries(path: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(path)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn ok(out: Output) -> Vec<u8> {
    assert!(
        out.status.success() && out.stderr.is_empty(),
        "{}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

fn finish(mut job: ExportJob) -> Result<PathBuf, String> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(result) = job.poll() {
            return result;
        }
        assert!(Instant::now() < deadline, "export timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

fn probe(root: &Path, stream: &str, fields: &str) -> Vec<u8> {
    ok(Command::new("ffprobe")
        .current_dir(root)
        .args(["-v", "error", "-count_frames", "-select_streams", stream, "-show_entries", fields,
               "-of", "csv=p=0", "graph.mp4"])
        .output()
        .unwrap())
}

fn decode(root: &Path, file: &str) -> Vec<Frame> {
    let bytes = ok(Command::new("ffmpeg")
        .current_dir(root)
        .args(["-nostdin", "-v", "error", "-xerror", "-i", file, "-map", "0:a:0", "-f", "s16le", "-c:a", "pcm_s16le", "pipe:1"])
        .output()
        .unwrap());
    assert_eq!(bytes.len() % 4, 0);
    bytes.chunks_exact(4).map(|p| {
        [i16::from_le_bytes([p[0], p[1]]), i16::from_le_bytes([p[2], p[3]])]
    }).collect()
}

fn assert_video(root: &Path) {
    assert_eq!(entries(&root.join("frames")),
               (0..FRAMES).map(|n| format!("{n:03}.png")).collect::<Vec<_>>());
    assert_eq!(probe(root, "v:0", "stream=codec_name,avg_frame_rate,nb_read_frames"), b"h264,24/1,206\n");
}

#[test]
fn export_decodes_aac_at_both_endpoints_and_wav_matches_committed_mix() {
    let scratch = Scratch::new();
    let opened = scratch.open();
    let mut ws = opened.workspace().unwrap();
    let source_wav = fs::read(&scratch.wav).unwrap();
    let move_middle = |ws: &mut Workspace, frame| {
        assert!(ws.edit_audio(AudioEdit::Move {
            target: PlacementId::Clip("middle"),
            start: ClipStart::Frame { frame, fps: 24 },
        }).unwrap());
    };
    move_middle(&mut ws, 103);
    let mixer = ws.audio_document().unwrap().mixer();
    let mut expected = vec![[0; 2]; SAMPLES];
    mixer.render_block(0, &mut expected).unwrap();
    let job = opened.start_export(&ws).unwrap();
    assert_eq!(job.progress().1, FRAMES as u32);
    move_middle(&mut ws, 120);
    let out = finish(job).unwrap();
    assert_eq!(entries(&out), ["frames", "graph.mp4", "mix.wav"]);
    assert_video(&out);
    assert_eq!(fs::metadata(out.join("mix.wav")).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(decode(&out, "mix.wav"), expected);
    assert_eq!(probe(&out, "a:0", "stream=codec_name,sample_rate,channels,time_base,start_pts,duration_ts"),
               b"aac,48000,2,1/48000,0,412000\n");
    let decoded = decode(&out, "graph.mp4");
    // AAC decoders may return the final partial packet padded to a codec block.
    assert!((SAMPLES..SAMPLES + 1024).contains(&decoded.len()));
    for start in [0, MID, SAMPLES - 2_000] {
        for channel in 0..2 {
            let (mut signal, mut error) = (0., 0.);
            for i in start..start + 2_000 {
                let sample = f64::from(expected[i][channel]);
                signal += sample.powi(2);
                error += (sample - f64::from(decoded[i][channel])).powi(2);
            }
            assert!(signal > 1e10 && error < signal * 0.04, "AAC shift/distortion at {start}, channel {channel}: {error}/{signal}");
        }
    }
    assert!(decoded[180_000..182_000].iter().all(|frame| *frame == [0; 2]));
    assert_eq!(fs::read(&scratch.wav).unwrap(), source_wav);
    assert_eq!(fs::read(scratch.source.join("audio.json")).unwrap(), scratch.manifest.as_bytes());
    assert_eq!(entries(&scratch.root), ["take %:雪", "take %:雪-export"]);
}

struct InactiveOutput;

impl AudioOutput for InactiveOutput {
    fn start(&mut self, _: u64) -> Result<(), AudioError> {
        panic!("export must not start preview playback")
    }
    fn clock(&self) -> Clock {
        Clock::Waiting
    }
    fn halt(&mut self) -> Clock {
        Clock::Waiting
    }
}

fn move_middle_to_103() -> AudioEdit<'static> {
    AudioEdit::Move {
        target: PlacementId::Clip("middle"),
        start: ClipStart::Frame { frame: 103, fps: 24 },
    }
}

#[test]
fn audio_export_uses_the_initialized_baseline_and_committed_mix() {
    for repair_wav in [false, true] {
        let scratch = Scratch::new();
        let sidecar = scratch.source.join("audio.json");
        let wav = fs::read(&scratch.wav).unwrap();
        if repair_wav {
            fs::remove_file(&scratch.wav).unwrap();
        }
        let opened = scratch.open();
        let replacement = if repair_wav {
            fs::write(&scratch.wav, &wav).unwrap();
            scratch.manifest.clone()
        } else {
            let replacement = scratch.manifest.replace("\"gain\":0.8", "\"gain\":0.4");
            fs::write(&sidecar, &replacement).unwrap();
            replacement
        };
        let mut ws = opened
            .workspace_with_audio(|mixer, length| {
                AudioTransport::with_output(mixer, length, |_| Ok(Box::new(InactiveOutput)))
            })
            .unwrap();
        assert!(ws.edit_audio(move_middle_to_103()).unwrap());
        let out = finish(opened.start_export(&ws).unwrap()).unwrap();
        assert_eq!(entries(&out), ["frames", "graph.mp4", "mix.wav"]);
        let expected = load_audio_document(&scratch.source)
            .unwrap()
            .unwrap()
            .edited(move_middle_to_103())
            .unwrap();
        let mut pcm = vec![[0; 2]; SAMPLES];
        expected.mixer().render_block(0, &mut pcm).unwrap();
        assert_eq!(decode(&out, "mix.wav"), pcm);
        assert_eq!(
            probe(&out, "a:0", "stream=codec_name,sample_rate,channels"),
            b"aac,48000,2\n"
        );
        assert_eq!(fs::read(&sidecar).unwrap(), replacement.as_bytes());
        assert_eq!(fs::read(&scratch.wav).unwrap(), wav);
        assert_eq!(
            fs::read(scratch.source.join("graph.json")).unwrap(),
            SCENE.as_bytes()
        );

        if !repair_wav {
            fs::write(&sidecar, &scratch.manifest).unwrap();
            assert_eq!(
                finish(opened.start_export(&ws).unwrap()).unwrap_err(),
                format!(
                    "cannot export audio for {}: audio.json changed since open; reopen the project",
                    scratch.source.display()
                )
            );
            assert_eq!(entries(&scratch.root), ["take %:雪", "take %:雪-export"]);
            assert_eq!(
                ws.audio_document().unwrap().manifest_bytes(),
                expected.manifest_bytes()
            );
            assert_eq!(fs::read(&sidecar).unwrap(), scratch.manifest.as_bytes());
            assert_eq!(fs::read(&scratch.wav).unwrap(), wav);
        }
    }
}

#[test]
fn audio_export_fails_closed_on_broken_or_changed_source() {
    for case in ["invalid-at-open", "invalid-now", "added", "removed", "changed", "missing", "corrupt"] {
        let scratch = Scratch::new();
        let path = scratch.source.join("audio.json");
        if case == "added" {
            fs::remove_file(&path).unwrap();
        } else if case == "invalid-at-open" {
            fs::write(&path, "broken").unwrap();
        }
        let opened = scratch.open();
        let ws = opened.workspace().unwrap();
        let diagnostic = match case {
            "invalid-at-open" => {
                fs::write(&path, &scratch.manifest).unwrap();
                "invalid JSON in audio.json"
            }
            "invalid-now" => {
                fs::write(&path, "broken").unwrap();
                "invalid JSON in audio.json"
            }
            "added" => {
                fs::write(&path, &scratch.manifest).unwrap();
                "audio.json changed since open; reopen the project"
            }
            "removed" => {
                fs::remove_file(&path).unwrap();
                "audio.json changed since open; reopen the project"
            }
            "changed" => {
                fs::write(&path, scratch.manifest.replace("0.8", "0.5")).unwrap();
                "audio.json changed since open; reopen the project"
            }
            "missing" => {
                fs::remove_file(&scratch.wav).unwrap();
                "cannot open prepared audio 'tone'"
            }
            "corrupt" => {
                let mut bytes = fs::read(&scratch.wav).unwrap();
                bytes[44] ^= 1;
                fs::write(&scratch.wav, bytes).unwrap();
                "SHA-256 mismatch"
            }
            _ => unreachable!(),
        };
        let manifest = fs::read(&path).ok();
        let wav = fs::read(&scratch.wav).ok();
        let result = opened.start_export(&ws).map_err(|error| error.to_string()).and_then(finish);
        let error = result.expect_err(case);
        assert!(error.starts_with("cannot export audio for ") && error.contains(diagnostic), "{case}: {error}");
        scratch.no_publication();
        assert_eq!(fs::read(&path).ok(), manifest);
        assert_eq!(fs::read(&scratch.wav).ok(), wav);
    }
}

#[test]
fn silent_selection_never_embeds_audio_or_delivers_wav() {
    let scratch = Scratch::new();
    let opened = scratch.open();
    let ws = opened.workspace().unwrap();
    let source_wav = fs::read(&scratch.wav).unwrap();
    let path = scratch.source.join("audio.json");
    for manifest in [scratch.manifest.as_str(), "broken"] {
        fs::write(&path, manifest).unwrap();
        let out = finish(opened.start_silent_export(&ws).unwrap()).unwrap();
        assert_eq!(entries(&out), ["frames", "graph.mp4"]);
        assert_video(&out);
        assert!(probe(&out, "a", "stream=codec_type").is_empty());
        assert_eq!(fs::read(&path).unwrap(), manifest.as_bytes());
        assert_eq!(fs::read(&scratch.wav).unwrap(), source_wav);
    }
    assert_eq!(entries(&scratch.root), ["take %:雪", "take %:雪-export", "take %:雪-export-2"]);
}

#[test]
fn aac_failure_discards_staged_wav_pngs_and_partial_mp4() {
    let scratch = Scratch::new();
    let opened = scratch.open();
    let ws = opened.workspace().unwrap();
    let mut fail = Command::new("/bin/sh");
    fail.args([
        "-c",
        "test -s mix.wav || exit 9; /bin/cat >/dev/null; printf partial > graph.mp4; printf 'fixture rejected AAC\\n' >&2; exit 23",
    ]);
    let job = opened.start_export_with(&ws, [Command::new("ffmpeg"), fail]).unwrap();
    let error = finish(job).unwrap_err();
    assert!(error.contains("FFmpeg MP4 failed (exit status: 23). fixture rejected AAC"), "{error}");
    scratch.no_publication();
    assert_eq!(fs::read(scratch.source.join("audio.json")).unwrap(), scratch.manifest.as_bytes());
}
