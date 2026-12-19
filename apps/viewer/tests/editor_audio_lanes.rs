#![cfg(target_os = "macos")]

#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/desktop.rs"]
mod desktop;
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{cell::RefCell, fs, path::PathBuf, process::Command, rc::Rc, time::Duration};
use trazempo_pose::audio_project::{PlacementId, WaveformPeak};
use trazempo_viewer::audio_transport::{AudioError, AudioTransport, Clock, Output, Position, State};
use workspace::{
    Layout, Workspace, project::OpenedProject,
    timeline::{AudioLanes, AudioRetry, Transport},
};

const SCENE: &str = r#"{"version":3,"canvas":{"width":4,"height":4},"duration":1,"fps":24,
    "nodes":[{"id":"flash","parent":null,"order":0,
    "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[1,1]},"fill":[255,0,0,255]}}]}"#;
const DIGEST: &str = "53f5e1b9081d25e1cddc5af352da86a3d1d144840e89a91b7e3eef30e7f2f41d";
const WAV: &[u8] = b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\x08\0\0\0\x10\0\xf0\xff\x20\0\xe0\xff";
const SILENT: &str = r#"{"version":1,"sample_rate":48000,"assets":[],"tracks":[],"clips":[]}"#;

fn manifest() -> String {
    format!(r#"{{"version":1,"sample_rate":48000,
        "assets":[{{"id":"step","prepared_sha256":"{DIGEST}","sample_frames":2}}],
        "tracks":[{{"id":"fx","kind":"effects"}}],
        "clips":[{{"id":"step","track_id":"fx","asset_id":"step","start":2000,"source_start":0,"source_end":2}}],
        "bindings":[{{"id":"step","track_id":"fx","asset_id":"step","motion_id":"run","event_id":"impact","start":4001,"source_start":0,"source_end":2}}]}}"#)
}

struct Fixture(PathBuf);

impl Fixture {
    fn new(audio: Option<&str>) -> Self {
        let output = Command::new("/usr/bin/mktemp").arg("-d").output().unwrap();
        assert!(output.status.success());
        let root = Self(PathBuf::from(String::from_utf8(output.stdout).unwrap().trim()));
        fs::create_dir(root.0.join("scene")).unwrap();
        fs::write(root.0.join("scene/graph.json"), SCENE).unwrap();
        if let Some(audio) = audio {
            fs::write(root.0.join("scene/audio.json"), audio).unwrap();
            if audio.contains(DIGEST) {
                fs::create_dir(root.0.join("scene/audio-assets")).unwrap();
                fs::write(root.0.join(format!("scene/audio-assets/{DIGEST}.wav")), WAV).unwrap();
                fs::write(root.0.join("original.wav"), WAV).unwrap();
            }
        }
        root
    }

    fn project(&self) -> OpenedProject {
        OpenedProject::open(&self.0.join("scene")).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn placement(ws: &Workspace, index: usize) -> (u64, std::ops::Range<u64>) {
    let p = ws.audio_document().unwrap().placements().nth(index).unwrap();
    (p.start, p.source)
}

fn snap(ws: &mut Workspace) {
    let document = ws.audio_document().unwrap().clone();
    let ruler = ws.ruler(1084.);
    let lanes = AudioLanes::new(Some(&document)).expect("audio lanes");
    let marker_x = ruler.x(4001. / 48000.);
    assert!(lanes.snap_event(ruler, 1, marker_x).is_none(), "bindings cannot move");
    assert!(lanes.snap_event(ruler, 0, marker_x + 15.).is_none());
    assert!(ws.edit_audio(lanes.snap_event(ruler, 0, marker_x).unwrap()).unwrap());
}

#[test]
fn select_waveforms_move_snap_trim_undo_redo_and_reopen_copy() {
    let file = Fixture::new(Some(&manifest()));
    let project = file.project();
    let mut ws = project.workspace().unwrap();
    let document = ws.audio_document().unwrap().clone();
    let lanes = AudioLanes::new(Some(&document)).expect("audio lanes");
    assert_eq!(lanes.placements().map(|p| p.id).collect::<Vec<_>>(),
        [PlacementId::Clip("step"), PlacementId::Binding("step")]);
    assert_eq!(lanes.waveform(0), [
        WaveformPeak { min: [16, -16], max: [16, -16] },
        WaveformPeak { min: [32, -32], max: [32, -32] },
    ]);
    let ruler = ws.ruler(1084.);
    let (left, right) = lanes.clip_bounds(ruler, 0).unwrap();
    let middle = (left + right) / 2.;
    assert!(right - left >= 12., "short clips need a selectable body and both handles");
    assert!(lanes.drag(ruler, 0, middle, middle).is_none());
    assert!(lanes.drag(ruler, 0, middle, middle + 20.).is_some_and(|edit| ws.edit_audio(edit).unwrap()));
    assert_eq!(placement(&ws, 0), (4000, 0..2));

    snap(&mut ws);
    assert_eq!(placement(&ws, 0), (4001, 0..2));
    let document = ws.audio_document().unwrap().clone();
    let lanes = AudioLanes::new(Some(&document)).unwrap();
    let detailed = ws.ruler(960_124.);
    let (_, right) = lanes.clip_bounds(detailed, 0).unwrap();
    assert!(ws.edit_audio(lanes.drag(detailed, 0, right - 1., right - 21.).unwrap()).unwrap());
    assert_eq!(placement(&ws, 0), (4001, 0..1));
    assert_eq!(placement(&ws, 1), (4001, 0..2));
    let copy = project.save_copy(&ws).unwrap();
    assert!(ws.undo_audio());
    assert_eq!(placement(&ws, 0), (4001, 0..2));
    assert!(ws.redo_audio());
    assert_eq!(placement(&ws, 0), (4001, 0..1));
    let reopened = OpenedProject::open(&copy).unwrap();
    assert_eq!(placement(&reopened.workspace().unwrap(), 0), (4001, 0..1));

    let document = ws.audio_document().unwrap().clone();
    let lanes = AudioLanes::new(Some(&document)).unwrap();
    let (left, right) = lanes.clip_bounds(detailed, 1).unwrap();
    assert!(lanes.drag(detailed, 1, (left + right) / 2., right + 10.).is_none());
    assert!(ws.edit_audio(lanes.drag(detailed, 1, left + 1., left + 21.).unwrap()).unwrap());
    assert_eq!(placement(&ws, 1), (4001, 1..2));
    assert_eq!(placement(&ws, 0), (4001, 0..1));
    assert!(ws.undo_audio());
    assert_eq!(placement(&ws, 1), (4001, 0..2));
    assert_eq!(fs::read(file.0.join("scene/audio.json")).unwrap(), manifest().as_bytes());
    assert_eq!(fs::read(file.0.join(format!("scene/audio-assets/{DIGEST}.wav"))).unwrap(), WAV);
    assert_eq!(fs::read(file.0.join("original.wav")).unwrap(), WAV);
}

#[test]
fn short_clip_trims_using_visible_handles_on_a_three_minute_ruler() {
    let file = Fixture::new(None);
    let scene = file.0.join("scene");
    fs::write(scene.join("graph.json"), SCENE.replace("\"duration\":1", "\"duration\":180")).unwrap();
    let mut wave = WAV[..44].to_vec();
    wave[4..8].copy_from_slice(&(36u32 + 19_200).to_le_bytes());
    wave[40..44].copy_from_slice(&19_200u32.to_le_bytes());
    wave.resize(44 + 19_200, 0);
    let pcm = file.0.join("footstep.wav");
    fs::write(&pcm, &wave).unwrap();
    let hash = Command::new("/usr/bin/shasum").args(["-a", "256"]).arg(&pcm).output().unwrap();
    assert!(hash.status.success());
    let digest = std::str::from_utf8(&hash.stdout).unwrap().split_whitespace().next().unwrap();
    fs::create_dir(scene.join("audio-assets")).unwrap();
    fs::rename(pcm, scene.join(format!("audio-assets/{digest}.wav"))).unwrap();
    let sidecar = manifest().replace(DIGEST, digest).replace("\"sample_frames\":2", "\"sample_frames\":4800")
        .replace("\"source_end\":2", "\"source_end\":4800");
    fs::write(scene.join("audio.json"), &sidecar).unwrap();
    let project = file.project();
    let mut ws = project.workspace().unwrap();
    let document = ws.audio_document().unwrap().clone();
    let lanes = AudioLanes::new(Some(&document)).unwrap();
    let ruler = ws.ruler(1000.);
    let (left, right) = lanes.clip_bounds(ruler, 0).unwrap();
    for (from, to, expected) in [(left + 1., left + 5., 1200..4800), (right - 1., right - 5., 0..3600)] {
        assert!(ws.edit_audio(lanes.drag(ruler, 0, from, to).unwrap()).unwrap());
        assert_eq!(placement(&ws, 0), (2000, expected));
        assert!(ws.undo_audio());
    }
    assert_eq!(fs::read(scene.join("audio.json")).unwrap(), sidecar.as_bytes());
}

#[derive(Debug, PartialEq)]
enum Call {
    Created(i16), Start(u64), Halt,
}

struct Fake(Rc<RefCell<Vec<Call>>>);

impl Output for Fake {
    fn start(&mut self, sample: u64) -> Result<(), AudioError> {
        self.0.borrow_mut().push(Call::Start(sample));
        Ok(())
    }
    fn clock(&self) -> Clock { Clock::Time(4001. / 48000.) }
    fn halt(&mut self) -> Clock {
        self.0.borrow_mut().push(Call::Halt);
        self.clock()
    }
}

#[test]
fn refresh_uses_current_mix_and_stops_old_output_at_the_cursor() {
    let file = Fixture::new(Some(&manifest()));
    let project = file.project();
    let calls = Rc::new(RefCell::new(Vec::new()));
    let factory = |mixer: &_, duration| AudioTransport::with_output(mixer, duration, |wav| {
        let i = 44 + 4001 * 4;
        calls.borrow_mut().push(Call::Created(i16::from_le_bytes([wav[i], wav[i + 1]])));
        Ok(Box::new(Fake(calls.clone())))
    });
    let mut ws = project.workspace_with_audio(factory).unwrap();
    let retry = AudioRetry::default();
    ws.preview.toggle(Duration::ZERO);
    assert_eq!(ws.preview.sample_audio_position().unwrap().frame, 4001);
    snap(&mut ws);
    assert!(ws.refresh_audio(&retry, factory).unwrap().is_none());
    assert_eq!(&*calls.borrow(), &[Call::Created(16), Call::Start(0), Call::Halt, Call::Created(32)]);
    assert_eq!(ws.preview.sample_audio_position(), Some(Position { state: State::Paused, frame: 4001 }));
    ws.preview.toggle(Duration::ZERO);
    assert!(ws.undo_audio());
    assert!(ws.refresh_audio(&retry, factory).unwrap().is_none());
    assert_eq!(&calls.borrow()[4..], &[Call::Start(4001), Call::Halt, Call::Created(16)]);
    assert!(ws.redo_audio());
    assert!(ws.refresh_audio(&retry, factory).unwrap().is_none());
    assert_eq!(calls.borrow().last(), Some(&Call::Created(32)));
    ws.preview.toggle(Duration::ZERO);
    assert!(ws.undo_audio());
    let fail = |_: &_, _| Err(AudioError::Initialize);
    assert!(matches!(ws.refresh_audio(&retry, fail).unwrap(), Some(AudioError::Initialize)));
    assert_eq!(calls.borrow().last(), Some(&Call::Halt));
    assert_eq!(ws.preview.frame(), 2);
    assert_eq!(ws.preview.sample_audio_position(), None);

    assert!(ws.redo_audio());
    ws.refresh_audio(&retry, factory).unwrap();
    assert_eq!(calls.borrow().last(), Some(&Call::Created(32)));
    assert_eq!(ws.preview.sample_audio_position(), Some(Position { state: State::Paused, frame: 4001 }));
    assert!(!retry.should_retry_play(&ws));

    ws.transport(Transport::Toggle, Duration::ZERO);
    assert!(ws.undo_audio());
    assert!(matches!(ws.refresh_audio(&retry, fail).unwrap(), Some(AudioError::Initialize)));
    assert!(retry.should_retry_play(&ws));
    assert!(matches!(ws.refresh_audio(&retry, fail).unwrap(), Some(AudioError::Initialize)));
    assert_eq!(calls.borrow().last(), Some(&Call::Halt));
    assert!(retry.should_retry_play(&ws));
    ws.refresh_audio(&retry, factory).unwrap();
    ws.transport(Transport::Toggle, Duration::ZERO);
    let calls = calls.borrow();
    assert_eq!(&calls[calls.len() - 3..], &[Call::Halt, Call::Created(16), Call::Start(4001)]);
}

#[test]
fn changed_manifest_copy_requires_explicit_disk_audio_consent() {
    use trazempo_pose::audio_project::{AudioEdit, ClipStart};

    let fixture = Fixture::new(Some(&manifest()));
    let project = fixture.project();
    let mut ws = project.workspace().unwrap();
    assert!(ws.edit_audio(AudioEdit::Move {
        target: PlacementId::Clip("step"), start: ClipStart::Sample(111),
    }).unwrap());
    let native = desktop::save_native_copy(&project, &ws, |_| panic!("default copy needs no consent"))
        .unwrap().unwrap();
    assert_eq!(placement(&OpenedProject::open(&native).unwrap().workspace().unwrap(), 0), (111, 0..2));

    let external = manifest().replace("\"start\":2000", "\"start\":333");
    let path = fixture.0.join("scene/audio.json");
    fs::write(&path, &external).unwrap();
    let count = fs::read_dir(&fixture.0).unwrap().count();
    let confirm = |error: &str| assert_eq!(error, "audio.json changed since open; reopen the project");
    assert!(desktop::save_native_copy(&project, &ws, |error| { confirm(error); false }).unwrap().is_none());
    assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), count);
    assert_eq!(placement(&ws, 0), (111, 0..2));
    let relinked = desktop::save_native_copy(&project, &ws, |error| { confirm(error); true }).unwrap().unwrap();
    assert_eq!(placement(&OpenedProject::open(&relinked).unwrap().workspace().unwrap(), 0), (333, 0..2));
    assert_eq!(fs::read(&path).unwrap(), external.as_bytes());
    assert_eq!(placement(&ws, 0), (111, 0..2));
    let separate_project = fixture.project();
    assert_eq!(desktop::save_native_copy(&separate_project, &ws, |_| panic!("not a manifest error"))
        .unwrap_err().to_string(), "Cannot save a workspace from another project.");
    let count = fs::read_dir(&fixture.0).unwrap().count();
    fs::write(&path, "{").unwrap();
    assert!(desktop::save_native_copy(&project, &ws, |error| { confirm(error); true })
        .unwrap_err().to_string().contains("invalid JSON in audio.json"));
    assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), count);
    assert_eq!(fs::read(&path).unwrap(), b"{");
    assert!(ws.undo_audio());
    assert_eq!(placement(&ws, 0), (2000, 0..2));
}

#[test]
fn silent_graph_keeps_its_existing_frame_scrub() {
    for audio in [None, Some(SILENT)] {
        let fixture = Fixture::new(audio);
        let project = fixture.project();
        let mut ws = project.workspace().unwrap();
        assert!(AudioLanes::new(ws.audio_document()).is_none());
        assert!(ws.refresh_audio(&AudioRetry::default(), |_, _| panic!("no device needed")).unwrap().is_none());
        assert!(!ws.undo_audio());
        assert!(!ws.redo_audio());
        let (width, height) = Layout::MIN_SIZE;
        let base = Layout::new(width, height);
        let silent = Layout::with_audio_lanes(width, height, 0.);
        assert_eq!(silent.viewport, base.viewport);
        assert_eq!(silent.timeline, base.timeline);
        assert_eq!(silent.layers, base.layers);
        assert_eq!(silent.inspector, base.inspector);
        let x = ws.ruler(width).frame_x(12);
        ws.scrub(width, x, Duration::ZERO);
        assert_eq!(ws.preview.frame(), 12);
        assert_eq!(ws.preview.sample_audio_position(), None);
    }
}
