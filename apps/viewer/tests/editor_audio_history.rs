#![cfg(target_os = "macos")]

#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/desktop.rs"]
mod desktop;
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{fs, ops::Range, path::PathBuf, process::Command};
use trazempo_pose::audio_project::{AudioEdit, ClipStart, PlacementId, WaveformPeak, load_mixer};
use trazempo_viewer::audio_transport::AudioError;
use workspace::{Workspace, project::OpenedProject};

const SCENE: &str = r#"{"version":3,"canvas":{"width":4,"height":4},"duration":1,"fps":24,
    "nodes":[{"id":"flash","parent":null,"order":0,
    "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[1,1]},"fill":[255,0,0,255]}}]}"#;
const DIGEST: &str = "53f5e1b9081d25e1cddc5af352da86a3d1d144840e89a91b7e3eef30e7f2f41d";
const WAV: &[u8] = b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\x08\0\0\0\x10\0\xf0\xff\x20\0\xe0\xff";
const SILENT: &str = r#"{"version":1,"sample_rate":48000,"assets":[],"tracks":[],"clips":[]}"#;
const BROKEN: &str = r#"{"version":2,"sample_rate":48000,"assets":[],"tracks":[],"clips":[]}"#;
const CLIP: PlacementId<'_> = PlacementId::Clip("step");

fn manifest() -> String {
    format!(r#"{{"version":1,"sample_rate":48000,
        "assets":[{{"id":"step","prepared_sha256":"{DIGEST}","sample_frames":2}}],
        "tracks":[{{"id":"fx","kind":"effects"}}],
        "clips":[{{"id":"step","track_id":"fx","asset_id":"step","start":1,"source_start":0,"source_end":2}}],
        "bindings":[{{"id":"hit","track_id":"fx","asset_id":"step","motion_id":"run","event_id":"impact","start":4001,"source_start":1,"source_end":2}}]}}
"#)
}

struct Project {
    root: PathBuf,
    source: PathBuf,
    asset: PathBuf,
}

impl Project {
    fn new(audio: Option<&str>) -> Self {
        let output = Command::new("/usr/bin/mktemp").arg("-d").output().unwrap();
        assert!(output.status.success());
        let root = PathBuf::from(String::from_utf8(output.stdout).unwrap().trim())
            .canonicalize()
            .unwrap();
        let source = root.join("scene");
        let asset = PathBuf::from(format!("audio-assets/{DIGEST}.wav"));
        fs::create_dir(&source).unwrap();
        fs::write(source.join("graph.json"), SCENE).unwrap();
        if let Some(bytes) = audio {
            fs::write(source.join("audio.json"), bytes).unwrap();
        }
        if audio.is_some_and(|bytes| bytes.contains(DIGEST)) {
            fs::create_dir(source.join("audio-assets")).unwrap();
            fs::write(source.join(&asset), WAV).unwrap();
            fs::write(root.join("original.wav"), WAV).unwrap();
        }
        Self {
            root,
            source,
            asset,
        }
    }

    fn open(&self) -> OpenedProject {
        OpenedProject::open(&self.source).unwrap()
    }

    fn assert_audio_source_unchanged(&self) {
        assert_eq!(
            fs::read(self.source.join("audio.json")).unwrap(),
            manifest().as_bytes()
        );
        assert_eq!(
            fs::read(self.source.join("graph.json")).unwrap(),
            SCENE.as_bytes()
        );
        assert_eq!(fs::read(self.source.join(&self.asset)).unwrap(), WAV);
        assert_eq!(fs::read(self.root.join("original.wav")).unwrap(), WAV);
        assert_eq!(fs::read_dir(&self.source).unwrap().count(), 3);
        assert_eq!(
            fs::read_dir(self.source.join("audio-assets")).unwrap().count(),
            1
        );
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

fn move_clip(start: ClipStart<'_>) -> AudioEdit<'_> {
    AudioEdit::Move {
        target: CLIP,
        start,
    }
}

fn trim_clip(source: Range<u64>) -> AudioEdit<'static> {
    AudioEdit::Trim {
        target: CLIP,
        source,
    }
}

fn clip(ws: &Workspace<'_>) -> (u64, Range<u64>) {
    let document = ws.audio_document().expect("healthy audio document");
    let placement = document.placements().find(|row| row.id == CLIP).unwrap();
    (placement.start, placement.source)
}

#[test]
fn timeline_edits_survive_muted_preview_and_follow_undo_redo() {
    let fixture = Project::new(Some(&manifest()));
    let project = fixture.open();
    let (mut ws, warning) =
        desktop::open_workspace(&project, |_, _| Err(AudioError::Initialize)).unwrap();
    assert_eq!(
        warning,
        Some(format!(
            "cannot prepare audio for {}: cannot initialize the macOS audio player",
            fixture.source.display()
        ))
    );
    assert_eq!(ws.preview.sample_audio_position(), None);
    assert_eq!(clip(&ws), (1, 0..2));
    assert!(!ws.undo_audio());
    assert!(!ws.redo_audio());
    let opened = ws.audio_document().unwrap().clone();
    let marker = opened.event_markers().next().unwrap();
    assert_eq!(
        (marker.binding_id, marker.motion_id, marker.event_id, marker.start),
        ("hit", "run", "impact", 4001)
    );
    assert_eq!(
        opened.waveform(CLIP, 1).unwrap(),
        [WaveformPeak {
            min: [16, -32],
            max: [32, -16],
        }]
    );

    assert!(ws.edit_audio(move_clip(ClipStart::Frame { frame: 2, fps: 24 })).unwrap());
    assert_eq!(clip(&ws), (4000, 0..2));
    assert!(ws.edit_audio(move_clip(ClipStart::Event { binding_id: "hit" })).unwrap());
    assert_eq!(clip(&ws), (4001, 0..2));
    assert!(ws.edit_audio(trim_clip(1..2)).unwrap());
    assert_eq!(clip(&ws), (4001, 1..2));
    let current = ws.audio_document().unwrap();
    assert_eq!(current.event_markers().next().unwrap(), marker);
    assert_eq!(
        current.waveform(CLIP, 1).unwrap(),
        [WaveformPeak {
            min: [32, -32],
            max: [32, -32],
        }]
    );

    assert!(ws.undo_audio());
    assert_eq!(clip(&ws), (4001, 0..2));
    assert!(ws.undo_audio());
    assert_eq!(clip(&ws), (4000, 0..2));
    assert!(ws.undo_audio());
    assert_eq!(
        ws.audio_document().unwrap().manifest_bytes(),
        opened.manifest_bytes()
    );
    assert!(!ws.undo_audio());
    assert!(ws.redo_audio());
    assert_eq!(clip(&ws), (4000, 0..2));
    assert!(ws.redo_audio());
    assert_eq!(clip(&ws), (4001, 0..2));
    assert!(ws.redo_audio());
    assert_eq!(clip(&ws), (4001, 1..2));
    assert!(!ws.redo_audio());
    assert_eq!(ws.history_availability(), (false, false));
    assert_eq!(clip(&project.workspace().unwrap()), (1, 0..2));
    assert_eq!(opened.placements().next().unwrap().source, 0..2);
    assert_eq!(ws.preview.sample_audio_position(), None);
    fixture.assert_audio_source_unchanged();
    assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 2);
}

#[test]
fn rejected_and_unchanged_edits_leave_current_bytes_and_history_alone() {
    let fixture = Project::new(Some(&manifest()));
    let project = fixture.open();
    let mut ws = project.workspace().unwrap();
    assert!(ws.edit_audio(move_clip(ClipStart::Sample(9))).unwrap());
    assert!(ws.undo_audio());
    let base = ws.audio_document().unwrap().manifest_bytes().to_vec();
    assert_eq!(
        ws.edit_audio(trim_clip(1..1)).unwrap_err().to_string(),
        "clip \"step\": source range must be nonempty and within the asset"
    );
    assert!(!ws.edit_audio(move_clip(ClipStart::Sample(1))).unwrap());
    assert_eq!(ws.audio_document().unwrap().manifest_bytes(), base);
    assert!(!ws.undo_audio());
    assert!(ws.redo_audio());
    assert_eq!(clip(&ws), (9, 0..2));
    assert!(ws.undo_audio());
    assert!(ws.edit_audio(trim_clip(1..2)).unwrap());
    assert!(!ws.redo_audio());
    assert_eq!(clip(&ws), (1, 1..2));
    fixture.assert_audio_source_unchanged();
    assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 2);
}

#[test]
fn save_copy_reopens_the_committed_audio_not_the_redo_state() {
    let fixture = Project::new(Some(&manifest()));
    let project = fixture.open();
    let mut ws = project.workspace().unwrap();
    assert!(ws.edit_audio(move_clip(ClipStart::Sample(7))).unwrap());
    assert!(ws.edit_audio(trim_clip(1..2)).unwrap());
    assert!(ws.undo_audio());
    let copy = project.save_copy(&ws).unwrap();
    let committed = ws.audio_document().unwrap().manifest_bytes();
    assert_eq!(fs::read(copy.join("audio.json")).unwrap(), committed);
    assert_eq!(fs::read(copy.join("graph.json")).unwrap(), SCENE.as_bytes());
    assert_eq!(fs::read(copy.join(&fixture.asset)).unwrap(), WAV);
    assert!(!copy.join("original.wav").exists());

    let reopened = OpenedProject::open(&copy).unwrap();
    let mut saved = reopened.workspace().unwrap();
    assert_eq!(clip(&saved), (7, 0..2));
    assert!(!saved.undo_audio());
    assert!(!saved.redo_audio());
    let mut mixed = [[0; 2]; 4];
    load_mixer(&copy)
        .unwrap()
        .unwrap()
        .render_block(6, &mut mixed)
        .unwrap();
    assert_eq!(mixed, [[0, 0], [16, -16], [32, -32], [0, 0]]);

    assert!(ws.redo_audio());
    let redone = project.save_copy(&ws).unwrap();
    let reopened_redo = OpenedProject::open(&redone).unwrap();
    assert_eq!(clip(&reopened_redo.workspace().unwrap()), (7, 1..2));
    assert_eq!(
        fs::read(redone.join("audio.json")).unwrap(),
        ws.audio_document().unwrap().manifest_bytes()
    );
    fixture.assert_audio_source_unchanged();
    assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 4);
}

#[test]
fn absent_and_broken_audio_keep_the_graph_only_recovery_path() {
    for audio in [None, Some(BROKEN)] {
        let fixture = Project::new(audio);
        let project = fixture.open();
        let (mut ws, warning) =
            desktop::open_workspace(&project, |_, _| panic!("no audio device")).unwrap();
        assert_eq!(
            warning,
            audio.map(|_| format!(
                "cannot prepare audio for {}: unsupported audio manifest version or sample rate",
                fixture.source.display()
            ))
        );
        assert!(ws.audio_document().is_none());
        assert!(!ws.edit_audio(move_clip(ClipStart::Sample(7))).unwrap());
        assert!(!ws.undo_audio());
        assert!(!ws.redo_audio());
        assert_eq!(ws.preview.sample_audio_position(), None);
        let copy = project.save_copy(&ws).unwrap();
        assert_eq!(fs::read(copy.join("graph.json")).unwrap(), SCENE.as_bytes());
        assert_eq!(fs::read_dir(&copy).unwrap().count(), 1);
        assert_eq!(
            fs::read(fixture.source.join("graph.json")).unwrap(),
            SCENE.as_bytes()
        );
        assert_eq!(
            fs::read_dir(&fixture.source).unwrap().count(),
            1 + usize::from(audio.is_some())
        );
        if let Some(bytes) = audio {
            assert_eq!(
                fs::read(fixture.source.join("audio.json")).unwrap(),
                bytes.as_bytes()
            );
        }
    }
}

#[test]
fn a_valid_silent_sidecar_is_a_document_and_is_copied_exactly() {
    let fixture = Project::new(Some(SILENT));
    let project = fixture.open();
    let mut ws = project.workspace().unwrap();
    let document = ws.audio_document().expect("silent document");
    assert_eq!(document.placements().count(), 0);
    assert_eq!(document.mixer().duration_frames(), 0);
    assert!(!ws.undo_audio());
    assert!(!ws.redo_audio());
    let copy = project.save_copy(&ws).unwrap();
    assert_eq!(fs::read(copy.join("audio.json")).unwrap(), SILENT.as_bytes());
    assert_eq!(
        fs::read(fixture.source.join("audio.json")).unwrap(),
        SILENT.as_bytes()
    );
    assert!(!copy.join("audio-assets").exists());
}
