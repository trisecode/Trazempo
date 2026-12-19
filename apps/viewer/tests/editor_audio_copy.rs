#![cfg(target_os = "macos")]

#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/desktop.rs"]
mod desktop;
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{
    ffi::OsString,
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};
use trazempo_pose::audio_project::{AudioEdit, ClipStart, PlacementId, load_mixer};
use trazempo_viewer::audio_transport::{AudioError, AudioTransport};
use workspace::{project::OpenedProject, properties::Property};

const SCENE: &str = r#"{"version":3,"canvas":{"width":4,"height":4},"duration":1,"fps":24,
    "nodes":[{"id":"flash","parent":null,"order":0,
    "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[1,1]},"fill":[255,0,0,255]}}]}"#;
const STEP: &str = "53f5e1b9081d25e1cddc5af352da86a3d1d144840e89a91b7e3eef30e7f2f41d";
const UNUSED: &str = "4a25d1d6dec43e6a0baa508aeda4c081c52afb87cc739d8ae36d70a2145cb066";
const WAV_HEADER: &[u8] = b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\x08\0\0\0";

fn wav(frames: [i16; 4]) -> Vec<u8> {
    let mut bytes = WAV_HEADER.to_vec();
    bytes.extend(frames.into_iter().flat_map(i16::to_le_bytes));
    bytes
}

fn manifest() -> String {
    format!(
        r#"{{"version":1,"sample_rate":48000,"assets":[
        {{"id":"step","prepared_sha256":"\u0035{}","sample_frames":2}},
        {{"id":"alias","prepared_sha256":"{STEP}","sample_frames":2}},
        {{"id":"unused","prepared_sha256":"{UNUSED}","sample_frames":2}}],
        "tracks":[{{"id":"fx","kind":"effects"}}],
        "clips":[{{"id":"step","track_id":"fx","asset_id":"step","start":1,"source_start":0,"source_end":2}}],
        "bindings":[{{"id":"hit","track_id":"fx","asset_id":"alias","motion_id":"run","event_id":"impact","start":4,"source_start":1,"source_end":2}}]}}
"#,
        &STEP[1..]
    )
}

struct Fixture {
    root: PathBuf,
    source: PathBuf,
}

impl Fixture {
    fn new(audio: bool) -> Self {
        let output = Command::new("/usr/bin/mktemp")
            .arg("-d")
            .arg(std::env::temp_dir().join("audio-copy.XXXXXXXX"))
            .output()
            .unwrap();
        assert!(output.status.success());
        let root = Path::new(String::from_utf8(output.stdout).unwrap().trim())
            .canonicalize()
            .unwrap();
        assert_eq!(
            root.parent().unwrap(),
            std::env::temp_dir().canonicalize().unwrap()
        );
        let fixture = Self {
            source: root.join("scene"),
            root,
        };
        fs::create_dir(&fixture.source).unwrap();
        fs::write(fixture.source.join("graph.json"), SCENE).unwrap();
        if audio {
            let media = fixture.source.join("audio-assets");
            fs::create_dir(&media).unwrap();
            fs::write(fixture.asset(STEP), wav([16, -16, 32, -32])).unwrap();
            fs::write(fixture.asset(UNUSED), wav([4, 5, 4, 5])).unwrap();
            fs::write(media.join("unreferenced.wav"), b"not a prepared asset").unwrap();
            fs::write(fixture.source.join("audio.json"), manifest()).unwrap();
        }
        fixture
    }

    fn asset(&self, digest: &str) -> PathBuf {
        self.source
            .join("audio-assets")
            .join(format!("{digest}.wav"))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

fn names(path: &Path) -> Vec<OsString> {
    let mut names: Vec<_> = fs::read_dir(path)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort_unstable();
    names
}

#[test]
fn healthy_audio_survives_output_failure_and_reopens_with_committed_graph_edits() {
    let f = Fixture::new(true);
    let opened = OpenedProject::open(&f.source).unwrap();
    let (mut ws, warning) = desktop::open_workspace(&opened, |mixer, length| {
        assert_eq!(length, 48_000);
        assert_eq!(mixer.duration_frames(), 5);
        Err(AudioError::Initialize)
    })
    .unwrap();
    assert_eq!(
        warning,
        Some(format!(
            "cannot prepare audio for {}: cannot initialize the macOS audio player",
            f.source.display()
        ))
    );
    assert_eq!(ws.preview.sample_audio_position(), None);
    ws.select_row(0);
    assert!(ws.edit_value(Property::X, "1").unwrap());
    assert!(ws.edit_value(Property::X, "2").unwrap());
    assert!(ws.undo().unwrap());
    ws.toggle_comparison().unwrap();

    let occupied = f.root.join("scene-edited");
    fs::create_dir(&occupied).unwrap();
    fs::write(occupied.join("keep"), b"untouched").unwrap();
    let copy = opened.save_copy(&ws).unwrap();
    assert_eq!(copy, f.root.join("scene-edited-2"));
    assert_eq!(fs::read(occupied.join("keep")).unwrap(), b"untouched");
    assert_eq!(names(&f.root), ["scene", "scene-edited", "scene-edited-2"]);
    assert_eq!(fs::read(copy.join("graph.json")).unwrap(), SCENE.as_bytes());
    assert_eq!(
        fs::read(f.source.join("graph.json")).unwrap(),
        SCENE.as_bytes()
    );
    let expected = manifest();
    assert_eq!(
        fs::read(copy.join("audio.json")).unwrap(),
        expected.as_bytes()
    );
    assert_eq!(
        fs::read(f.source.join("audio.json")).unwrap(),
        expected.as_bytes()
    );
    let copied_media = copy.join("audio-assets");
    assert_eq!(
        names(&copied_media),
        [UNUSED, STEP].map(|digest| OsString::from(format!("{digest}.wav")))
    );
    for (digest, bytes) in [(STEP, wav([16, -16, 32, -32])), (UNUSED, wav([4, 5, 4, 5]))] {
        assert_eq!(fs::read(f.asset(digest)).unwrap(), bytes);
        assert_eq!(
            fs::read(copied_media.join(format!("{digest}.wav"))).unwrap(),
            bytes
        );
    }
    assert_eq!(
        names(&f.source),
        ["audio-assets", "audio.json", "graph.json"]
    );
    assert_eq!(
        fs::read(f.source.join("audio-assets/unreferenced.wav")).unwrap(),
        b"not a prepared asset"
    );

    let reopened = OpenedProject::open(&copy).unwrap();
    let mut saved = reopened.workspace().unwrap();
    saved.select_row(0);
    assert_eq!(saved.local_values().unwrap()[0], 1.);
    assert_eq!(saved.history_availability(), (true, true));
    assert!(saved.redo().unwrap());
    assert_eq!(saved.local_values().unwrap()[0], 2.);
    let mut rendered = [[0; 2]; 6];
    load_mixer(&copy)
        .unwrap()
        .unwrap()
        .render_block(0, &mut rendered)
        .unwrap();
    assert_eq!(
        rendered,
        [[0, 0], [16, -16], [32, -32], [0, 0], [32, -32], [0, 0]]
    );
}

#[test]
fn missing_corrupt_or_linked_prepared_media_never_publishes_a_copy() {
    let f = Fixture::new(true);
    let opened = OpenedProject::open(&f.source).unwrap();
    let ws = opened.workspace().unwrap();
    // Even an unused asset must be carried and verified.
    let asset = f.asset(UNUSED);
    let original = fs::read(&asset).unwrap();
    let outside = f.root.join("outside.wav");
    fs::rename(&asset, &outside).unwrap();
    let rejected = || {
        let error = opened
            .save_copy(&ws)
            .expect_err("damaged media must not publish")
            .to_string();
        assert!(
            error.starts_with(&format!("cannot save audio for {}: ", f.source.display())),
            "{error}"
        );
        assert_eq!(names(&f.root), ["outside.wav", "scene"]);
        assert_eq!(fs::read(&outside).unwrap(), original);
        assert_eq!(
            fs::read(f.source.join("audio.json")).unwrap(),
            manifest().as_bytes()
        );
        assert_eq!(
            fs::read(f.source.join("graph.json")).unwrap(),
            SCENE.as_bytes()
        );
        error
    };
    assert!(rejected().contains(&format!("{UNUSED}.wav")));
    let wrong_digest = wav([5, 4, 5, 4]);
    fs::write(&asset, &wrong_digest).unwrap();
    assert!(rejected().contains("prepared audio 'unused': SHA-256 mismatch"));
    assert_eq!(fs::read(&asset).unwrap(), wrong_digest);
    fs::remove_file(&asset).unwrap();
    symlink(&outside, &asset).unwrap();
    assert!(rejected().contains("expected regular prepared audio file"));
    assert_eq!(fs::read_link(&asset).unwrap(), outside);
    fs::rename(&outside, &asset).unwrap();
    let copy = opened.save_copy(&ws).unwrap();
    assert_eq!(copy, f.root.join("scene-edited"));
    assert!(load_mixer(&copy).unwrap().is_some());
}

#[test]
fn losing_a_healthy_sidecar_after_open_does_not_switch_to_graph_only() {
    let f = Fixture::new(true);
    let opened = OpenedProject::open(&f.source).unwrap();
    let ws = opened.workspace().unwrap();
    let sidecar = f.source.join("audio.json");
    fs::remove_file(&sidecar).unwrap();
    let rejected = |workspace| {
        let error = opened
            .save_copy(workspace)
            .expect_err("changed sidecar must not publish")
            .to_string();
        assert_eq!(
            error,
            format!(
                "cannot save audio for {}: audio.json changed since open; reopen the project",
                f.source.display()
            )
        );
        assert_eq!(names(&f.root), ["scene"]);
    };
    rejected(&ws);
    let (without_output, _) =
        desktop::open_workspace(&opened, |_, _| panic!("missing audio must not open output"))
            .unwrap();
    assert_eq!(
        without_output.audio_document().unwrap().manifest_bytes(),
        manifest().as_bytes()
    );
    rejected(&without_output);
    assert!(!sidecar.exists());
    fs::write(&sidecar, b"{}").unwrap();
    rejected(&ws);
    rejected(&without_output);
    assert_eq!(fs::read(&sidecar).unwrap(), b"{}");
}

#[test]
fn a_project_without_audio_keeps_the_graph_only_copy() {
    let f = Fixture::new(false);
    let opened = OpenedProject::open(&f.source).unwrap();
    let ws = opened
        .workspace_with_audio(|_, _| panic!("no audio output"))
        .unwrap();
    let copy = opened.save_copy(&ws).unwrap();
    assert_eq!(copy, f.root.join("scene-edited"));
    assert_eq!(names(&copy), ["graph.json"]);
    assert_eq!(names(&f.source), ["graph.json"]);
    assert_eq!(fs::read(copy.join("graph.json")).unwrap(), SCENE.as_bytes());
    assert_eq!(
        fs::read(f.source.join("graph.json")).unwrap(),
        SCENE.as_bytes()
    );
}

#[test]
fn repaired_wav_is_loaded_on_the_same_handle() {
    let f = Fixture::new(true);
    let wav = f.asset(STEP);
    let bytes = fs::read(&wav).unwrap();
    fs::remove_file(&wav).unwrap();
    let project = OpenedProject::open(&f.source).unwrap();
    fs::write(&wav, bytes).unwrap();
    let mut called = false;
    let (ws, _) = desktop::open_workspace(&project, |_, _| {
        called = true;
        Err(AudioError::Initialize)
    })
    .unwrap();
    assert!(called);
    assert!(ws.audio_document().is_some());
    assert!(
        load_mixer(&project.save_copy(&ws).unwrap())
            .unwrap()
            .is_some()
    );
}

#[test]
fn validated_replacement_before_initialization_is_used_for_preview_and_default_copy() {
    let f = Fixture::new(true);
    let project = OpenedProject::open(&f.source).unwrap();
    let sidecar = f.source.join("audio.json");
    let original = manifest();
    let replacement = original.replace("\"start\":1,", "\"start\":7,");
    fs::write(&sidecar, &replacement).unwrap();
    let (mut ws, warning) = desktop::open_workspace(&project, |mixer, length| {
        assert_eq!(length, 48_000);
        AudioTransport::with_output(mixer, length, |wav| {
            assert_eq!(&wav[44 + 4..44 + 8], &[0; 4]);
            assert_eq!(&wav[44 + 7 * 4..44 + 8 * 4], &[16, 0, 240, 255]);
            Err(AudioError::Initialize)
        })
    })
    .unwrap();
    assert_eq!(
        warning,
        Some(format!(
            "cannot prepare audio for {}: cannot initialize the macOS audio player",
            f.source.display()
        ))
    );
    assert_eq!(ws.preview.sample_audio_position(), None);
    let document = ws.audio_document().unwrap();
    assert_eq!(
        document.placements().next().unwrap().start,
        7,
        "session must start with the placement used for preview"
    );
    assert_eq!(document.manifest_bytes(), replacement.as_bytes());
    ws.select_row(0);
    assert!(ws.edit_value(Property::X, "2").unwrap());
    assert!(
        ws.edit_audio(AudioEdit::Move {
            target: PlacementId::Clip("step"),
            start: ClipStart::Sample(9),
        })
        .unwrap()
    );
    assert!(ws.undo_audio());
    assert_eq!(
        ws.audio_document().unwrap().manifest_bytes(),
        replacement.as_bytes()
    );
    assert!(ws.redo_audio());
    let committed = ws.audio_document().unwrap().manifest_bytes();
    let copy = project.save_copy(&ws).unwrap();
    assert_eq!(copy, f.root.join("scene-edited"));
    assert_eq!(fs::read(copy.join("audio.json")).unwrap(), committed);
    let reopened = OpenedProject::open(&copy).unwrap();
    let mut saved = reopened.workspace().unwrap();
    let document = saved.audio_document().unwrap();
    assert_eq!(document.placements().next().unwrap().start, 9);
    saved.select_row(0);
    assert_eq!(saved.local_values().unwrap()[0], 2.);
    assert_eq!(fs::read(&sidecar).unwrap(), replacement.as_bytes());

    // The opened manifest A is no longer the conflict baseline after initialization.
    fs::write(&sidecar, &original).unwrap();
    assert_eq!(
        project.save_copy(&ws).unwrap_err().to_string(),
        format!(
            "cannot save audio for {}: audio.json changed since open; reopen the project",
            f.source.display()
        )
    );
    assert_eq!(names(&f.root), ["scene", "scene-edited"]);
    assert_eq!(ws.audio_document().unwrap().manifest_bytes(), committed);
    assert_eq!(fs::read(&sidecar).unwrap(), original.as_bytes());
    assert_eq!(
        fs::read(f.source.join("graph.json")).unwrap(),
        SCENE.as_bytes()
    );
    assert_eq!(fs::read(f.asset(STEP)).unwrap(), wav([16, -16, 32, -32]));
}

#[test]
fn explicit_relink_preserves_graph_and_history() {
    let f = Fixture::new(true);
    let project = OpenedProject::open(&f.source).unwrap();
    let mut ws = project.workspace().unwrap();
    ws.select_row(0);
    assert!(ws.edit_value(Property::X, "7").unwrap());
    let replacement = format!("{} ", manifest());
    fs::write(f.source.join("audio.json"), &replacement).unwrap();
    assert!(project.save_copy(&ws).is_err());
    let copy = project.save_copy_with_relinked_audio(&ws).unwrap();
    assert_eq!(
        fs::read_to_string(copy.join("audio.json")).unwrap(),
        replacement
    );
    let reopened = OpenedProject::open(&copy).unwrap();
    let mut saved = reopened.workspace().unwrap();
    saved.select_row(0);
    assert_eq!(saved.local_values().unwrap()[0], 7.);
    assert!(saved.undo().unwrap());
    fs::remove_file(f.asset(STEP)).unwrap();
    assert!(project.save_copy_with_relinked_audio(&ws).is_err());
    assert_eq!(names(&f.root), ["scene", "scene-edited"]);
}
