#![cfg(target_os = "macos")]

#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{fs, path::PathBuf, process::Command, thread, time::{Duration, Instant}};
use trazempo_pose::{audio_project::{AudioEdit, ClipStart, PlacementId}, graph::Graph};
use trazempo_viewer::{audio_transport::{AudioError, AudioTransport, Clock, Output}, dialogue::{Edit, Mark, Viseme}};
use workspace::{Workspace, project::OpenedProject, properties::Property};

const SCORE: &str = r#"{"version":1,"sample_rate":48000,"bindings":[
    {"character_id":"pip","clip_id":"line","transcript":"A brief F","marks":[
        {"id":"intro","source_sample":1000,"viseme":"rest"},
        {"id":"a","source_sample":4000,"viseme":"A"},
        {"id":"f","source_sample":6000,"viseme":"F"},
        {"id":"after","source_sample":7500,"viseme":"A"}]},
    {"character_id":"vela","clip_id":"other","transcript":"O","marks":[
        {"id":"o","source_sample":0,"viseme":"O"}]}]}"#;
const CLIP: PlacementId<'_> = PlacementId::Clip("line");

struct Fixture {
    root: PathBuf,
    source: PathBuf,
    scene: String,
    audio: String,
}

impl Fixture {
    fn new(score: Option<&str>) -> Self {
        let root = PathBuf::from(String::from_utf8(run(Command::new("/usr/bin/mktemp").arg("-d"))).unwrap().trim())
            .canonicalize().unwrap();
        let source = root.join("scene");
        let scene = scene();
        let mut fixture = Self { root, source, scene, audio: String::new() };
        let assets = fixture.source.join("audio-assets");
        fs::create_dir_all(&assets).unwrap();
        fs::write(fixture.source.join("graph.json"), &fixture.scene).unwrap();
        let frames = 10_000u32;
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + frames * 4).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data");
        wav.extend((frames * 4).to_le_bytes());
        for _ in 0..frames {
            wav.extend([16, 0, 32, 0]);
        }
        let input = fixture.root.join("prepared.wav");
        fs::write(&input, wav).unwrap();
        let hash = run(Command::new("/usr/bin/shasum").args(["-a", "256"]).arg(&input));
        let digest = std::str::from_utf8(&hash).unwrap().split_whitespace().next().unwrap();
        fs::rename(input, assets.join(format!("{digest}.wav"))).unwrap();
        fixture.audio = format!(r#"{{"version":1,"sample_rate":48000,
            "assets":[{{"id":"take","prepared_sha256":"{digest}","sample_frames":{frames}}}],
            "tracks":[{{"id":"voice","kind":"voice"}},{{"id":"fx","kind":"effects"}}],
            "clips":[{{"id":"line","track_id":"voice","asset_id":"take","start":0,"source_start":0,"source_end":{frames}}},
            {{"id":"other","track_id":"voice","asset_id":"take","start":12000,"source_start":0,"source_end":{frames}}},
            {{"id":"ambience","track_id":"fx","asset_id":"take","start":24000,"source_start":0,"source_end":{frames}}}]}}"#);
        fs::write(fixture.source.join("audio.json"), &fixture.audio).unwrap();
        if let Some(score) = score {
            fs::write(fixture.source.join("dialogue.json"), score).unwrap();
        }
        fixture
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

fn run(cmd: &mut Command) -> Vec<u8> {
    let output = cmd.output().unwrap();
    assert!(output.status.success() && output.stderr.is_empty(), "{cmd:?}: {}: {}", output.status, String::from_utf8_lossy(&output.stderr));
    output.stdout
}

fn scene() -> String {
    let mut nodes = vec![r#"{"id":"flash","parent":null,"order":0,
        "shape":{"geometry":{"kind":"rect","origin":[0,2],"size":[1,1]},"fill":[0,255,0,255]}}"#.to_owned()];
    for (actor, x) in [("pip", 0), ("vela", 2)] {
        let ns = format!("{actor}_viseme");
        let bank = format!("{ns}--profile-pip");
        nodes.extend([
            format!(r#"{{"id":"{actor}","parent":null,"order":1}}"#),
            format!(r#"{{"id":"{ns}","parent":"{actor}","order":0}}"#),
            format!(r#"{{"id":"{bank}","parent":"{ns}","order":0}}"#),
        ]);
        for pose in ["rest", "legacy", "MBP", "F", "A", "EI", "O", "U", "L"] {
            let parent = if matches!(pose, "rest" | "legacy") { &ns } else { &bank };
            let opacity = if pose == "F" { 0.25 } else { 0. };
            nodes.push(format!(r#"{{"id":"{ns}--{pose}","parent":"{parent}","order":0,
                "motion":{{"opacity":[[0,{opacity},"hold"]]}}}}"#));
            if matches!(pose, "F" | "A" | "O") {
                let color = if pose == "F" { "255,0,0,255" } else { "0,0,255,255" };
                nodes.push(format!(r#"{{"id":"{ns}--{pose}-art","parent":"{ns}--{pose}","order":0,
                    "shape":{{"geometry":{{"kind":"rect","origin":[{x},0],"size":[1,1]}},"fill":[{color}]}}}}"#));
            }
        }
    }
    format!(r#"{{"version":3,"canvas":{{"width":4,"height":4}},"duration":1,"fps":24,"nodes":[{}]}}"#, nodes.join(","))
}

fn opacity(graph: &Graph, id: &str, sample: u64) -> f64 {
    graph.sample(sample as f64 / 48_000.).unwrap().into_iter()
        .find(|entry| entry.node.id() == id).unwrap().world_opacity
}

fn move_audio(sample: u64) -> AudioEdit<'static> {
    AudioEdit::Move { target: CLIP, start: ClipStart::Sample(sample) }
}

fn mark(id: &str, source_sample: u64, viseme: Viseme) -> Mark {
    Mark { id: id.to_owned(), source_sample, viseme }
}

fn dense_proposal() -> Vec<Mark> {
    (0..300).map(|i| {
        let pose = if i % 2 == 0 { Viseme::Rest } else { Viseme::Mbp };
        mark(&format!("dense-{i}"), 8000 + i, pose)
    }).collect()
}

fn frame(ws: &mut Workspace<'_>) -> [u8; 64] {
    let mut pixels = [0; 64];
    ws.copy_frame(&mut pixels).unwrap();
    pixels
}

#[test]
fn corrections_rebake_through_history_copy_and_export() {
    let fixture = Fixture::new(Some(SCORE));
    let opened = OpenedProject::open(&fixture.source).unwrap();
    let mut ws = opened.workspace().unwrap();
    let f = |ws: &Workspace, at| opacity(ws.committed_graph(), "pip_viseme--F", at);
    assert_eq!(f(&ws, 6000), 0.);
    assert!(ws.edit_dialogue("line", Edit::Change { id: "intro", viseme: Viseme::U }).unwrap());
    assert!(ws.edit_dialogue("line", Edit::Move { id: "intro", source_sample: 2000 }).unwrap());
    assert_eq!(opacity(ws.committed_graph(), "pip_viseme--U", 2000), 1.);
    let flash = ws.layers().iter().position(|&(id, _)| id == "flash").unwrap();
    ws.select_row(flash);
    assert!(ws.edit_value(Property::X, "1").unwrap());
    assert!(ws.edit_dialogue("line", Edit::Lock { id: "f", locked: true }).unwrap());
    let locked = ws.dialogue().unwrap().select("line", "f").unwrap();
    assert_eq!(locked.mark, mark("f", 6000, Viseme::F));
    assert!(locked.locked && !locked.manual);
    assert_eq!(f(&ws, 5999), 0.);
    assert_eq!(f(&ws, 6000), 1.);
    assert_eq!(f(&ws, 7499), 1.);
    assert_eq!(f(&ws, 7500), 0.);
    assert!(ws.undo_dialogue().unwrap());
    assert_eq!(f(&ws, 6000), 0.);
    assert!(ws.redo_dialogue().unwrap());
    assert_eq!(f(&ws, 6000), 1.);
    assert!(ws.undo().unwrap());
    assert_eq!(ws.local_values().unwrap()[0], 0.);
    assert_eq!(f(&ws, 6000), 1.);
    assert!(ws.redo().unwrap());
    assert_eq!(ws.local_values().unwrap()[0], 1.);
    assert_eq!(f(&ws, 6000), 1.);

    let proposal = || vec![mark("intro", 500, Viseme::O), mark("a", 4000, Viseme::A), mark("after", 7500, Viseme::A)];
    assert!(ws.edit_dialogue("line", Edit::Regenerate(proposal())).unwrap());
    assert_eq!(ws.dialogue().unwrap().select("line", "intro").unwrap().mark, mark("intro", 2000, Viseme::U));
    assert_eq!(f(&ws, 6000), 1.);
    assert!(ws.undo_dialogue().unwrap());
    let before = ws.dialogue().unwrap().to_json();
    for (edit, error) in [
        (Edit::Move { id: "f", source_sample: 6500 }, "dialogue mark is locked"),
        (Edit::Regenerate(dense_proposal()), "node 'pip_viseme--rest' motion 'opacity' exceeds supported limits"),
    ] {
        assert_eq!(ws.edit_dialogue("line", edit).unwrap_err().to_string(), error);
        assert_eq!(ws.dialogue().unwrap().to_json(), before);
        assert_eq!(f(&ws, 6000), 1.);
    }
    assert!(!ws.edit_dialogue("line", Edit::Move { id: "intro", source_sample: 2000 }).unwrap());
    assert!(ws.redo_dialogue().unwrap());
    assert!(!ws.edit_dialogue("line", Edit::Regenerate(proposal())).unwrap());
    assert!(!ws.redo_dialogue().unwrap());
    let corrected = ws.dialogue().unwrap().to_json();

    assert!(ws.edit_audio(move_audio(8000)).unwrap());
    let trim = || AudioEdit::Trim { target: CLIP, source: 6500..10_000 };
    assert!(ws.edit_audio(trim()).unwrap());
    assert_eq!(f(&ws, 7999), 0.);
    assert_eq!(f(&ws, 8000), 1.);
    assert_eq!(f(&ws, 9000), 0.);
    assert_eq!(opacity(ws.committed_graph(), "vela_viseme--O", 12000), 1.);
    assert_eq!(ws.audio_document().unwrap().placements().find(|p| p.id == PlacementId::Clip("ambience")).unwrap().start, 24000);
    assert!(ws.undo_audio());
    assert_eq!(f(&ws, 14000), 1.);
    assert_eq!(opacity(ws.committed_graph(), "vela_viseme--O", 14000), 1.);
    assert_eq!(f(&ws, 8000), 0.);
    let untrimmed = ws.audio_document().unwrap().manifest_bytes().to_vec();
    assert_eq!(ws.edit_audio(move_audio(45000)).unwrap_err().to_string(), "dialogue clips must be nonempty and fit the scene");
    assert_eq!(ws.audio_document().unwrap().manifest_bytes(), untrimmed);
    assert_eq!(f(&ws, 14000), 1.);
    assert!(ws.redo_audio());
    assert_eq!(f(&ws, 8000), 1.);
    assert_eq!(ws.dialogue().unwrap().to_json(), corrected);

    for _ in 0..4 { ws.preview.step(true); }
    let edited = frame(&mut ws);
    assert_eq!(&edited[..4], &[255, 0, 0, 255]);
    assert_eq!(&edited[36..40], &[0, 255, 0, 255]);
    ws.toggle_comparison().unwrap();
    assert_eq!(opacity(ws.current_graph(), "pip_viseme--F", 8000), 0.25);
    assert_ne!(frame(&mut ws), edited);
    let mut job = opened.start_export(&ws).unwrap();
    ws.toggle_comparison().unwrap();
    assert_eq!(frame(&mut ws), edited);
    assert!(ws.undo_audio());
    assert_ne!(frame(&mut ws), edited);
    let deadline = Instant::now() + Duration::from_secs(20);
    let exported = loop {
        if let Some(result) = job.poll() { break result.unwrap(); }
        assert!(Instant::now() < deadline, "dialogue export timed out");
        thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(run(Command::new("ffmpeg").current_dir(exported)
        .args(["-nostdin", "-v", "error", "-i", "frames/004.png", "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])), edited);
    assert!(ws.redo_audio());
    let copy = opened.save_copy(&ws).unwrap();
    assert_eq!(fs::read(copy.join("graph.json")).unwrap(), fixture.scene.as_bytes());
    assert_eq!(fs::read(copy.join("dialogue.json")).unwrap(), corrected.as_bytes());
    assert_eq!(fs::read(copy.join("audio.json")).unwrap(), ws.audio_document().unwrap().manifest_bytes());
    let reopened = OpenedProject::open(&copy).unwrap();
    let mut saved = reopened.workspace().unwrap();
    assert_eq!(saved.dialogue().unwrap().to_json(), corrected);
    assert!(!saved.undo_dialogue().unwrap());
    assert!(!saved.redo_dialogue().unwrap());
    assert_eq!(saved.committed_graph().adjustment_bytes(), ws.committed_graph().adjustment_bytes());
    for _ in 0..4 { saved.preview.step(true); }
    assert_eq!(frame(&mut saved), edited);
    assert!(saved.undo().unwrap());
    assert_eq!(f(&saved, 8000), 1.);
    assert_eq!(&frame(&mut saved)[32..36], &[0, 255, 0, 255]);
    saved.toggle_comparison().unwrap();
    assert_eq!(opacity(saved.current_graph(), "pip_viseme--F", 8000), 0.25);
    assert_eq!(fs::read(fixture.source.join("graph.json")).unwrap(), fixture.scene.as_bytes());
    assert_eq!(fs::read(fixture.source.join("audio.json")).unwrap(), fixture.audio.as_bytes());
    assert_eq!(fs::read(fixture.source.join("dialogue.json")).unwrap(), SCORE.as_bytes());
    assert!(!fixture.source.join("graph-edits.json").exists());
}

#[test]
fn a_restore_that_cannot_bake_keeps_both_histories_intact() {
    let fixture = Fixture::new(Some(SCORE));
    let opened = OpenedProject::open(&fixture.source).unwrap();
    let mut ws = opened.workspace().unwrap();
    let original = ws.dialogue().unwrap().to_json();
    assert!(ws.edit_audio(AudioEdit::Trim { target: CLIP, source: 0..8000 }).unwrap());
    assert!(ws.edit_dialogue("line", Edit::Regenerate(dense_proposal())).unwrap());
    let trimmed = ws.audio_document().unwrap().manifest_bytes().to_vec();
    let dense = ws.dialogue().unwrap().to_json();
    let picture = frame(&mut ws);
    assert!(!ws.undo_audio());
    assert!(!ws.redo_audio());
    assert_eq!(ws.audio_document().unwrap().manifest_bytes(), trimmed);
    assert_eq!(ws.dialogue().unwrap().to_json(), dense);
    assert_eq!(frame(&mut ws), picture);

    assert!(ws.undo_dialogue().unwrap());
    assert!(ws.undo_audio());
    let picture = frame(&mut ws);
    assert_eq!(ws.redo_dialogue().unwrap_err().to_string(),
        "node 'pip_viseme--rest' motion 'opacity' exceeds supported limits");
    assert_eq!(ws.audio_document().unwrap().manifest_bytes(), fixture.audio.as_bytes());
    assert_eq!(ws.dialogue().unwrap().to_json(), original);
    assert_eq!(frame(&mut ws), picture);
    assert!(!ws.undo_dialogue().unwrap());
    assert!(ws.redo_audio());
    assert!(ws.redo_dialogue().unwrap());
    assert_eq!(ws.dialogue().unwrap().to_json(), dense);
}

struct Inactive;
impl Output for Inactive {
    fn start(&mut self, _: u64) -> Result<(), AudioError> { panic!("must not play") }
    fn clock(&self) -> Clock { Clock::Waiting }
    fn halt(&mut self) -> Clock { Clock::Waiting }
}

struct FixedCursor;
impl Output for FixedCursor {
    fn start(&mut self, _: u64) -> Result<(), AudioError> { Ok(()) }
    fn clock(&self) -> Clock { Clock::Time(4001. / 48000.) }
    fn halt(&mut self) -> Clock { self.clock() }
}

#[test]
fn dialogue_audio_history_replaces_active_output_at_exact_cursor() {
    use std::cell::Cell;
    let fixture = Fixture::new(Some(SCORE));
    let opened = OpenedProject::open(&fixture.source).unwrap();
    let (heard, fail) = (Cell::new([0; 3]), Cell::new(false));
    let mut ws = opened.workspace_with_audio(|mix, frames| {
        AudioTransport::with_output(mix, frames, |wav| {
            if fail.get() { return Err(AudioError::Initialize); }
            heard.set([0, 8000, 11999].map(|n| i16::from_le_bytes([wav[44 + n * 4], wav[45 + n * 4]])));
            Ok(Box::new(FixedCursor))
        })
    }).unwrap();
    ws.preview.toggle(Duration::ZERO);
    assert_eq!(heard.get(), [16, 16, 0]);
    assert!(ws.edit_audio(move_audio(8000)).unwrap());
    assert_eq!(heard.get(), [0, 16, 16]);
    assert!(!ws.preview.playing());
    assert_eq!(ws.preview.sample_audio_position().unwrap().frame, 4001);
    assert!(ws.edit_audio(AudioEdit::Trim { target: CLIP, source: 6500..10000 }).unwrap());
    assert_eq!(heard.get(), [0, 16, 0]);
    assert!(ws.undo_audio());
    assert_eq!(heard.get(), [0, 16, 16]);
    ws.preview.toggle(Duration::ZERO);
    fail.set(true);
    assert!(ws.redo_audio());
    assert!(ws.preview.sample_audio_position().is_none());
    assert_eq!(ws.preview.frame(), 2);
    assert!(ws.dialogue_retry().unwrap().should_retry_play(&ws));
    fail.set(false);
    assert!(ws.desktop_audio(&Default::default(), false).unwrap().is_none());
    assert_eq!(heard.get(), [0, 16, 0]);
    assert_eq!(ws.preview.sample_audio_position().unwrap().frame, 4001);
    assert!(!ws.dialogue_retry().unwrap().should_retry_play(&ws));
}

#[test]
fn preparing_audio_keeps_live_corrections_even_on_device_failure() {
    let fixture = Fixture::new(Some(SCORE));
    let opened = OpenedProject::open(&fixture.source).unwrap();
    let mut ws = opened.workspace_with_audio(|mix, n| AudioTransport::with_output(mix, n, |_| Ok(Box::new(FixedCursor)))).unwrap();
    assert!(ws.edit_dialogue("line", Edit::Lock { id: "f", locked: true }).unwrap());
    assert!(ws.edit_dialogue("line", Edit::Change { id: "intro", viseme: Viseme::U }).unwrap());
    assert!(ws.undo_dialogue().unwrap());
    let corrected = ws.dialogue().unwrap().to_json();
    let newer = fixture.audio.replacen("\"start\":0", "\"start\":8000", 1);
    fs::write(fixture.source.join("audio.json"), &newer).unwrap();
    ws.preview.toggle(Duration::ZERO);
    assert!(opened.prepare_audio(&mut ws, |_, _| Err(AudioError::Initialize)).unwrap_err().ends_with("cannot initialize the macOS audio player"));
    assert_eq!(ws.dialogue().unwrap().to_json(), corrected);
    assert!(ws.preview.sample_audio_position().is_none());
    assert_eq!(ws.preview.frame(), 2);
    assert_eq!(opacity(ws.committed_graph(), "pip_viseme--F", 14000), 1.);
    fs::write(fixture.source.join("audio.json"), newer.replace("\"kind\":\"voice\"", "\"kind\":\"effects\"")).unwrap();
    assert!(opened.prepare_audio(&mut ws, |_, _| panic!("incompatible audio must not initialize the device")).is_err());
    assert_eq!(ws.audio_document().unwrap().manifest_bytes(), newer.as_bytes());
    assert_eq!(ws.dialogue().unwrap().to_json(), corrected);
    assert_eq!(opacity(ws.committed_graph(), "pip_viseme--F", 14000), 1.);
    assert!(ws.redo_dialogue().unwrap());
    assert!(ws.undo_dialogue().unwrap());
    assert!(ws.undo_dialogue().unwrap());
    assert_eq!(opacity(ws.committed_graph(), "pip_viseme--F", 14000), 0.);
}

#[test]
fn initialized_audio_supplies_the_dialogue_placement() {
    let fixture = Fixture::new(Some(SCORE));
    let opened = OpenedProject::open(&fixture.source).unwrap();
    fs::write(fixture.source.join("audio.json"), fixture.audio.replacen("\"start\":0", "\"start\":8000", 1)).unwrap();
    let mut ws = opened.workspace_with_audio(|mixer, frames| {
        AudioTransport::with_output(mixer, frames, |_| Ok(Box::new(Inactive)))
    }).unwrap();
    assert!(ws.preview.sample_audio_position().is_some());
    assert_eq!(opacity(ws.committed_graph(), "pip_viseme--A", 12000), 1.);
    assert_eq!(opacity(ws.committed_graph(), "pip_viseme--A", 4000), 0.);
    let copy = opened.save_copy(&ws).unwrap();
    let reopened = OpenedProject::open(&copy).unwrap();
    assert_eq!(opacity(reopened.workspace().unwrap().committed_graph(), "pip_viseme--A", 12000), 1.);
}

const OPAQUE: &str = "Unrecognized dialogue.json. Lip sync is inactive; Save Copy preserves the file unchanged.";
const CHANGED: &str = "dialogue.json changed since open; reopen the project";
const UNSAFE: &str = "expected regular dialogue.json";

#[test]
fn absence_is_legacy_and_a_new_companion_blocks_save() {
    let fixture = Fixture::new(None);
    let opened = OpenedProject::open(&fixture.source).unwrap();
    assert_eq!(opened.opaque_dialogue_warning(), None);
    let ws = opened.workspace().unwrap();
    assert!(ws.dialogue().is_none());
    assert_eq!(opacity(ws.committed_graph(), "pip_viseme--F", 6000), 0.25);
    let copy = opened.save_copy(&ws).unwrap();
    assert!(!copy.join("dialogue.json").exists());
    let path = fixture.source.join("dialogue.json");
    fs::write(&path, SCORE).unwrap();
    assert_eq!(opened.save_copy(&ws).unwrap_err().to_string(), CHANGED);
    assert_eq!(fs::read(&path).unwrap(), SCORE.as_bytes());
    assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 2);
}

#[test]
fn recognizable_invalid_scores_still_fail_strictly() {
    let fixture = Fixture::new(None);
    let path = fixture.source.join("dialogue.json");
    let oversized = format!("{}{SCORE}", " ".repeat(2 * 1024 * 1024 + 1));
    for (contents, error) in [
        (SCORE.replace("\"clip_id\":\"line\"", "\"clip_id\":\"ambience\""), "invalid dialogue.json: dialogue binding requires an independent voice clip"),
        (SCORE.replace("\"sample_rate\":48000", "\"sample_rate\":44100"), "invalid dialogue.json: unsupported dialogue version or sample rate"),
        (SCORE.replace("\"version\":1,", ""), "invalid dialogue.json: invalid dialogue JSON"),
        (format!("{},}}", &SCORE[..SCORE.len()-1]), "invalid dialogue.json: invalid dialogue JSON"),
        (r#"{"b\u0069ndings":[],}"#.to_owned(), "invalid dialogue.json: invalid dialogue JSON"),
        (oversized, "dialogue.json exceeds 2 MiB"),
    ] {
        fs::write(&path, &contents).unwrap();
        let rejected = OpenedProject::open(&fixture.source).and_then(|project| project.workspace().map(|_| ()));
        let message = rejected.unwrap_err().to_string();
        assert!(message == error || message == format!("cannot load {}: {error}", fixture.source.display()), "{message}");
        assert_eq!(fs::read(&path).unwrap(), contents.as_bytes());
        assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 1);
    }
}

#[test]
fn opaque_companions_keep_graph_and_audio_editable_and_copy_exact_bytes() {
    let large = vec![b' '; 2 * 1024 * 1024 + 1];
    for original in [
        &br#"{"notes":"rough","nested":{"bindings":[]}}"#[..],
        br#"{"version":1,"sample_rate":48000,"notes":"rough"}"#,
        br#"{"notes":"rough",}"#,
        b"[1,]",
        b"\xff\0binary\r\n",
        &large,
    ] {
        let fixture = Fixture::new(None);
        let sidecar = fixture.source.join("dialogue.json");
        fs::write(&sidecar, original).unwrap();
        let opened = OpenedProject::open(&fixture.source).unwrap();
        assert_eq!(opened.opaque_dialogue_warning(), Some(OPAQUE));
        let mut ws = opened.workspace_with_audio(|mixer, frames| {
            AudioTransport::with_output(mixer, frames, |_| Ok(Box::new(Inactive)))
        }).unwrap();
        assert!(ws.preview.sample_audio_position().is_some());
        assert!(ws.dialogue().is_none());
        assert_eq!(opacity(ws.committed_graph(), "pip_viseme--F", 6000), 0.25);
        ws.select_row(ws.layers().iter().position(|&(id, _)| id == "flash").unwrap());
        assert!(ws.edit_value(Property::X, "1").unwrap());
        assert!(ws.edit_audio(move_audio(8000)).unwrap());
        let copy = opened.save_copy(&ws).unwrap();
        let relinked = opened.save_copy_with_relinked_audio(&ws).unwrap();
        for (destination, audio) in [
            (&copy, ws.audio_document().unwrap().manifest_bytes()),
            (&relinked, fixture.audio.as_bytes()),
        ] {
            assert_eq!(fs::read(destination.join("dialogue.json")).unwrap(), original);
            assert_eq!(fs::read(destination.join("graph.json")).unwrap(), fixture.scene.as_bytes());
            assert_eq!(fs::read(destination.join("audio.json")).unwrap(), audio);
            let reopened = OpenedProject::open(destination).unwrap();
            assert_eq!(reopened.opaque_dialogue_warning(), Some(OPAQUE));
            let mut saved = reopened.workspace().unwrap();
            assert!(saved.dialogue().is_none());
            saved.select_row(saved.layers().iter().position(|&(id, _)| id == "flash").unwrap());
            assert_eq!(saved.local_values().unwrap()[0], 1.);
        }
        assert_eq!(fs::read(&sidecar).unwrap(), original);
        assert_eq!(fs::read(fixture.source.join("graph.json")).unwrap(), fixture.scene.as_bytes());
        assert_eq!(fs::read(fixture.source.join("audio.json")).unwrap(), fixture.audio.as_bytes());
        assert!(!fixture.source.join("graph-edits.json").exists());
        assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 3);
    }
}

#[test]
fn opaque_export_requires_explicit_omission_in_both_audio_modes() {
    let fixture = Fixture::new(Some("[1,]"));
    let opened = OpenedProject::open(&fixture.source).unwrap();
    let ws = opened.workspace().unwrap();
    for start in [opened.start_export(&ws), opened.start_silent_export(&ws),
        opened.start_export_with(&ws, [Command::new("not-an-encoder"), Command::new("not-an-encoder")])] {
        assert_eq!(start.err().expect("export must be blocked").to_string(),
            format!("{OPAQUE} Export requires explicit confirmation to omit lip sync."));
    }
    assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 1);
    for audio in [true, false] {
        let mut job = opened.start_export_omitting_opaque_dialogue(&ws, audio).unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        let exported = loop {
            if let Some(result) = job.poll() { break result.unwrap(); }
            assert!(Instant::now() < deadline, "opaque export timed out");
            thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(fs::read_dir(exported.join("frames")).unwrap().count(), 24);
        assert!(exported.join("graph.mp4").is_file());
        assert_eq!(exported.join("mix.wav").is_file(), audio);
        assert!(!exported.join("dialogue.json").exists());
    }
    assert_eq!(fs::read(fixture.source.join("dialogue.json")).unwrap(), b"[1,]");
    assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 3);
}

#[test]
fn opaque_copy_rejects_changes_and_unsafe_paths_without_publishing() {
    use std::os::unix::fs::symlink;
    for change in ["overwrite", "replace", "remove", "symlink", "directory", "fifo"] {
        let fixture = Fixture::new(Some("draft"));
        let sidecar = fixture.source.join("dialogue.json");
        let opened = OpenedProject::open(&fixture.source).unwrap();
        let ws = opened.workspace().unwrap();
        let replacement = fixture.source.join("replacement");
        match change {
            "overwrite" => fs::write(&sidecar, "DRAFT").unwrap(),
            "replace" => {
                fs::write(&replacement, "draft").unwrap();
                fs::rename(&replacement, &sidecar).unwrap();
            }
            _ => {
                fs::rename(&sidecar, &replacement).unwrap();
                match change {
                    "remove" => (),
                    "symlink" => symlink(&replacement, &sidecar).unwrap(),
                    "directory" => fs::create_dir(&sidecar).unwrap(),
                    "fifo" => { run(Command::new("/usr/bin/mkfifo").arg(&sidecar)); }
                    _ => unreachable!(),
                }
            }
        }
        let error = if matches!(change, "symlink" | "directory" | "fifo") { UNSAFE } else { CHANGED };
        assert_eq!(opened.save_copy(&ws).unwrap_err().to_string(), error, "{change}");
        assert_eq!(opened.save_copy_with_relinked_audio(&ws).unwrap_err().to_string(), error, "{change}");
        assert_eq!(opened.start_export_omitting_opaque_dialogue(&ws, false).err().unwrap().to_string(), error, "{change}");
        assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 1, "{change}");
        assert_eq!(fs::read(fixture.source.join("graph.json")).unwrap(), fixture.scene.as_bytes());
        assert_eq!(fs::read(fixture.source.join("audio.json")).unwrap(), fixture.audio.as_bytes());
        match change {
            "overwrite" => assert_eq!(fs::read(&sidecar).unwrap(), b"DRAFT"),
            "replace" => assert_eq!(fs::read(&sidecar).unwrap(), b"draft"),
            "remove" => assert!(!sidecar.exists()),
            _ => {
                assert_eq!(fs::read(&replacement).unwrap(), b"draft");
                let message = OpenedProject::open(&fixture.source).err().unwrap().to_string();
                assert_eq!(message, format!("cannot load {}: {UNSAFE}", fixture.source.display()));
            }
        }
    }
}

#[test]
fn identical_score_keeps_pending_locks_savable_and_exportable() {
    for replace in [false, true] {
        let fixture = Fixture::new(Some(SCORE));
        let opened = OpenedProject::open(&fixture.source).unwrap();
        let mut ws = opened.workspace().unwrap();
        assert!(ws.edit_dialogue("line", Edit::Lock { id: "a", locked: true }).unwrap());
        let expected = ws.dialogue().unwrap().to_json();
        let path = fixture.source.join("dialogue.json");
        if replace {
            let other = fixture.source.join("replacement");
            fs::write(&other, SCORE).unwrap();
            fs::rename(other, &path).unwrap();
        } else {
            let file = fs::File::open(&path).unwrap();
            let modified = file.metadata().unwrap().modified().unwrap();
            file.set_modified(modified + Duration::from_secs(2)).unwrap();
        }
        for copy in [opened.save_copy(&ws), opened.save_copy_with_relinked_audio(&ws)] {
            let reopened = OpenedProject::open(&copy.unwrap()).unwrap();
            assert_eq!(reopened.workspace().unwrap().dialogue().unwrap().to_json(), expected);
        }
        for audio in [true, false] {
            let mut job = if audio {
                opened.start_export(&ws)
            } else {
                opened.start_silent_export(&ws)
            }.unwrap();
            let deadline = Instant::now() + Duration::from_secs(20);
            let exported = loop {
                if let Some(result) = job.poll() {
                    break result.unwrap();
                }
                assert!(Instant::now() < deadline);
                thread::sleep(Duration::from_millis(5));
            };
            assert!(exported.join("graph.mp4").is_file());
            assert_eq!(exported.join("mix.wav").is_file(), audio);
        }
        assert_eq!(fs::read(&path).unwrap(), SCORE.as_bytes());
        assert_eq!(ws.dialogue().unwrap().to_json(), expected);
    }
}
