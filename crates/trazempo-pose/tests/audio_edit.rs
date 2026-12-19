#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};
use trazempo_pose::{
    audio_mix::{Frame, Mixer},
    audio_project::{
        AudioDocument, AudioEdit, ClipStart, EventMarker, PlacementId, WaveformPeak,
        load_audio_document, load_mixer,
    },
};

static NEXT: AtomicUsize = AtomicUsize::new(0);
const PCM: [Frame; 6] = [
    [700, -700],
    [10, -20],
    [-30, 40],
    [i16::MIN, 1],
    [25, i16::MAX],
    [0, -8],
];
const CLIP: PlacementId<'static> = PlacementId::Clip("cue");
const BINDING: PlacementId<'static> = PlacementId::Binding("cue");

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("trazempo-audio-edit-{}-{id}", std::process::id()));
            let mut dir = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                dir.mode(0o700);
            }
            match dir.create(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("test directory: {error}"),
            }
        }
    }

    fn with_audio() -> (Self, Value, PathBuf) {
        let project = Self::new();
        let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\0\0\0\0".to_vec();
        let data_len = 4 * PCM.len() as u32;
        wav[4..8].copy_from_slice(&(36 + data_len).to_le_bytes());
        wav[40..44].copy_from_slice(&data_len.to_le_bytes());
        wav.extend(PCM.iter().flatten().flat_map(|s| s.to_le_bytes()));
        let mut hash = Command::new("/usr/bin/shasum")
            .args(["-a", "256"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        hash.stdin.take().unwrap().write_all(&wav).unwrap();
        let result = hash.wait_with_output().unwrap();
        assert!(result.status.success());
        let digest = std::str::from_utf8(&result.stdout[..64]).unwrap();
        let prepared = PathBuf::from(format!("audio-assets/{digest}.wav"));
        fs::create_dir(project.0.join("audio-assets")).unwrap();
        fs::write(project.0.join(&prepared), wav).unwrap();
        let manifest = json!({
            "version": 1, "sample_rate": 48000,
            "assets": [{"id": "sound", "prepared_sha256": digest, "sample_frames": PCM.len()}],
            "tracks": [{"id": "effects", "kind": "effects", "mute": false, "gain": 1}],
            "clips": [{"id": "cue", "asset_id": "sound", "track_id": "effects", "start": 11,
                       "source_start": 1, "source_end": 6, "fade_out": 1}],
            "bindings": [{"id": "cue", "asset_id": "sound", "track_id": "effects", "start": 235000,
                          "source_start": 1, "source_end": 4, "motion_id": "courier",
                          "event_id": "touchdown-run-far-5"}]
        });
        fs::write(
            project.file(),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        (project, manifest, prepared)
    }

    fn file(&self) -> PathBuf {
        self.0.join("audio.json")
    }

    fn load(&self) -> AudioDocument {
        load_audio_document(&self.0).unwrap().unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn samples(mixer: &Mixer, start: u64) -> [Frame; 5] {
    let mut out = [[9; 2]; 5];
    mixer.render_block(start, &mut out).unwrap();
    out
}

fn moved(document: &AudioDocument, target: PlacementId<'_>, start: ClipStart<'_>) -> AudioDocument {
    document.edited(AudioEdit::Move { target, start }).unwrap()
}

#[test]
fn move_and_trim_return_an_immutable_snapshot_that_reopens_identically() {
    let (project, mut expected, prepared) = Project::with_audio();
    let manifest_before = fs::read(project.file()).unwrap();
    let wav_before = fs::read(project.0.join(&prepared)).unwrap();
    let original = project.load();
    let undo = original.clone();
    let moved = moved(&original, CLIP, ClipStart::Sample(50));
    let edited = moved
        .edited(AudioEdit::Trim {
            target: CLIP,
            source: 2..5,
        })
        .unwrap();
    expected["clips"][0]["start"] = json!(50);
    expected["clips"][0]["source_start"] = json!(2);
    expected["clips"][0]["source_end"] = json!(5);
    assert_eq!(
        serde_json::from_slice::<Value>(edited.manifest_bytes()).unwrap(),
        expected
    );
    assert_eq!(original.manifest_bytes(), manifest_before);
    assert_eq!(undo.manifest_bytes(), manifest_before);
    assert_eq!(fs::read(project.file()).unwrap(), manifest_before);
    assert_eq!(fs::read(project.0.join(&prepared)).unwrap(), wav_before);
    assert_eq!(
        samples(&undo.mixer(), 11),
        [PCM[1], PCM[2], PCM[3], PCM[4], [0; 2]]
    );
    assert_eq!(
        samples(&moved.mixer(), 50),
        [PCM[1], PCM[2], PCM[3], PCM[4], [0; 2]]
    );
    assert_eq!(
        samples(&edited.mixer(), 50),
        [PCM[2], PCM[3], [0; 2], [0; 2], [0; 2]]
    );
    assert_eq!(samples(&edited.mixer(), 11), [[0; 2]; 5]);
    let placements: Vec<_> = edited.placements().collect();
    assert_eq!(placements.len(), 2);
    assert_eq!(
        (
            placements[0].id,
            placements[0].track_id,
            placements[0].asset_id,
            placements[0].start,
            placements[0].source.clone()
        ),
        (CLIP, "effects", "sound", 50, 2..5)
    );
    assert_eq!(placements[1].id, BINDING);

    // The future Save Copy consumer supplies a destination and portable prepared media.
    let copy = Project::new();
    fs::create_dir(copy.0.join("audio-assets")).unwrap();
    fs::write(copy.0.join(prepared), &wav_before).unwrap();
    fs::write(copy.file(), edited.manifest_bytes()).unwrap();
    let reopened = copy.load();
    let legacy = load_mixer(&copy.0).unwrap().unwrap();
    for start in [11, 50, 235000] {
        assert_eq!(
            samples(&reopened.mixer(), start),
            samples(&edited.mixer(), start)
        );
        assert_eq!(samples(&legacy, start), samples(&edited.mixer(), start));
    }
    assert_eq!(legacy.stats(), edited.mixer().stats());
    assert_eq!(legacy.duration_frames(), edited.mixer().duration_frames());
}

#[test]
fn snaps_to_exact_frames_or_existing_event_without_authoring_a_binding() {
    let (project, manifest, _) = Project::with_audio();
    let original = project.load();
    for (frame, fps, start) in [
        (0, 24, 0),
        (108, 24, 216_000),
        (2, 29, 3310),
        (1, 256, 188),
        (3, 256, 562),
    ] {
        let snapped = moved(&original, CLIP, ClipStart::Frame { frame, fps });
        assert_eq!(snapped.placements().next().unwrap().start, start);
    }
    let markers: Vec<_> = original.event_markers().collect();
    assert_eq!(
        markers,
        [EventMarker {
            binding_id: "cue",
            motion_id: "courier",
            event_id: "touchdown-run-far-5",
            start: 235_000
        }]
    );
    let snapped = moved(&original, CLIP, ClipStart::Event { binding_id: "cue" });
    let mut expected = manifest;
    expected["clips"][0]["start"] = json!(235_000);
    assert_eq!(
        serde_json::from_slice::<Value>(snapped.manifest_bytes()).unwrap(),
        expected
    );
    assert_eq!(snapped.event_markers().collect::<Vec<_>>(), markers);
}

#[test]
fn bound_trims_keep_event_and_start_and_invalid_edits_change_nothing() {
    let (project, mut expected, prepared) = Project::with_audio();
    let document = project.load();
    let bytes = fs::read(project.file()).unwrap();
    let wav = fs::read(project.0.join(&prepared)).unwrap();
    let original_mixer = document.mixer();
    for (edit, error) in [
        (
            AudioEdit::Move {
                target: BINDING,
                start: ClipStart::Sample(30),
            },
            "binding \"cue\": cannot move an event-bound placement",
        ),
        (
            AudioEdit::Move {
                target: BINDING,
                start: ClipStart::Frame { frame: 1, fps: 24 },
            },
            "binding \"cue\": cannot move an event-bound placement",
        ),
        (
            AudioEdit::Move {
                target: BINDING,
                start: ClipStart::Event { binding_id: "cue" },
            },
            "binding \"cue\": cannot move an event-bound placement",
        ),
        (
            AudioEdit::Move {
                target: PlacementId::Clip("missing"),
                start: ClipStart::Sample(30),
            },
            "unknown audio clip \"missing\"",
        ),
        (
            AudioEdit::Move {
                target: CLIP,
                start: ClipStart::Event {
                    binding_id: "missing",
                },
            },
            "unknown audio event marker \"missing\"",
        ),
        (
            AudioEdit::Move {
                target: CLIP,
                start: ClipStart::Frame { frame: 1, fps: 0 },
            },
            "frame rate must be positive",
        ),
        (
            AudioEdit::Move {
                target: CLIP,
                start: ClipStart::Frame {
                    frame: u64::MAX,
                    fps: 24,
                },
            },
            "frame position is out of range",
        ),
        (
            AudioEdit::Move {
                target: CLIP,
                start: ClipStart::Sample(u64::MAX),
            },
            "clip \"cue\": position is out of range",
        ),
        (
            AudioEdit::Trim {
                target: CLIP,
                source: 6..6,
            },
            "clip \"cue\": source range must be nonempty and within the asset",
        ),
        (
            AudioEdit::Trim {
                target: BINDING,
                source: 3..7,
            },
            "binding \"cue\": source range must be nonempty and within the asset",
        ),
    ] {
        assert_eq!(document.edited(edit).err().unwrap().to_string(), error);
        assert_eq!(document.manifest_bytes(), bytes);
        assert!(std::sync::Arc::ptr_eq(&document.mixer(), &original_mixer));
        assert_eq!(fs::read(project.file()).unwrap(), bytes);
        assert_eq!(fs::read(project.0.join(&prepared)).unwrap(), wav);
    }
    let edited = document
        .edited(AudioEdit::Trim {
            target: BINDING,
            source: 2..4,
        })
        .unwrap();
    expected["bindings"][0]["source_start"] = json!(2);
    assert_eq!(
        serde_json::from_slice::<Value>(edited.manifest_bytes()).unwrap(),
        expected
    );
    assert_eq!(
        edited.event_markers().collect::<Vec<_>>(),
        document.event_markers().collect::<Vec<_>>()
    );
    assert_eq!(
        samples(&edited.mixer(), 235000),
        [PCM[2], PCM[3], [0; 2], [0; 2], [0; 2]]
    );
}

#[test]
fn waveform_uses_verified_source_pcm_and_respects_trim_and_bucket_limit() {
    let (project, _, prepared) = Project::with_audio();
    let document = project.load();
    let full = document.waveform(CLIP, 2).unwrap();
    assert_eq!(
        full,
        [
            WaveformPeak {
                min: [i16::MIN, -20],
                max: [10, 40]
            },
            WaveformPeak {
                min: [0, -8],
                max: [25, i16::MAX]
            },
        ]
    );
    assert_eq!(document.waveform(BINDING, 6).unwrap().len(), 3);
    for buckets in [0, 4097] {
        assert_eq!(
            document.waveform(CLIP, buckets).unwrap_err().to_string(),
            "waveform bucket count must be in [1, 4096]"
        );
    }
    assert_eq!(
        document
            .waveform(PlacementId::Binding("missing"), 1)
            .unwrap_err()
            .to_string(),
        "unknown audio binding \"missing\""
    );

    let path = project.0.join(prepared);
    let mut wav = fs::read(&path).unwrap();
    wav[44] ^= 1;
    fs::write(&path, &wav).unwrap();
    let error = "prepared audio 'sound': SHA-256 mismatch";
    assert_eq!(
        load_audio_document(&project.0).err().unwrap().to_string(),
        error
    );
    assert_eq!(load_mixer(&project.0).err().unwrap().to_string(), error);
    // An existing snapshot and its edits use the same verified buffer, not a new read.
    let trimmed = document
        .edited(AudioEdit::Trim {
            target: CLIP,
            source: 3..5,
        })
        .unwrap();
    assert_eq!(
        trimmed.waveform(CLIP, 1).unwrap(),
        [WaveformPeak {
            min: [i16::MIN, 1],
            max: [25, i16::MAX]
        }]
    );
    assert_eq!(document.waveform(CLIP, 2).unwrap(), full);
    assert_eq!(fs::read(path).unwrap(), wav);
}

#[test]
fn optional_sidecar_still_distinguishes_absence_from_invalid_and_empty() {
    let project = Project::new();
    assert!(load_audio_document(&project.0).unwrap().is_none());
    fs::write(project.file(), b"not JSON").unwrap();
    let error = load_mixer(&project.0).err().unwrap().to_string();
    assert!(error.starts_with("invalid JSON in audio.json:"));
    assert_eq!(
        load_audio_document(&project.0).err().unwrap().to_string(),
        error
    );
    let bytes = br#"{"version":1,"sample_rate":48000,"assets":[],"tracks":[],"clips":[]}"#;
    fs::write(project.file(), bytes).unwrap();
    let document = project.load();
    assert_eq!(document.manifest_bytes(), bytes);
    assert_eq!(document.mixer().duration_frames(), 0);
    assert_eq!(document.placements().count(), 0);
    assert_eq!(document.event_markers().count(), 0);
}
