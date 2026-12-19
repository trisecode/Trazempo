#![cfg(target_os = "macos")]

#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/desktop.rs"]
mod desktop;
#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{
    cell::RefCell,
    fs,
    path::PathBuf,
    rc::Rc,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};
use trazempo_viewer::audio_transport::{AudioError, AudioTransport, Clock, Output, Position, State};
use workspace::{Workspace, project::OpenedProject, properties::Property, timeline::Transport};

const AUDIO: &str = r#"{"version":1,"sample_rate":48000,"assets":[],"tracks":[],"clips":[]}"#;
const ZERO: Duration = Duration::ZERO;

struct Project(PathBuf);

impl Project {
    fn new(duration: f64, fps: u32, audio: Option<&str>) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let project = loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("editor-audio-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("test project: {error}"),
            }
        };
        fs::write(project.0.join("graph.json"), format!(r#"{{"version":3,
            "canvas":{{"width":4,"height":4}},"duration":{duration},"fps":{fps},"nodes":[{{
            "id":"flash","parent":null,"order":0,
            "shape":{{"geometry":{{"kind":"rect","origin":[0,0],"size":[1,1]}},"fill":[255,0,0,255]}},
            "motion":{{"x":[[0,0,"hold"],[0.0002,2,"hold"]]}}
        }}]}}"#)).unwrap();
        if let Some(audio) = audio {
            fs::write(project.0.join("audio.json"), audio).unwrap();
        }
        project
    }

    fn open(&self) -> OpenedProject {
        OpenedProject::open(&self.0).unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[derive(Debug, PartialEq)]
enum Call {
    Start(u64),
    Halt,
}

#[derive(Default)]
struct Device {
    clock: Clock,
    calls: Vec<Call>,
    active: bool,
    fail_start: bool,
}

struct Fake(Rc<RefCell<Device>>);

impl Output for Fake {
    fn start(&mut self, frame: u64) -> Result<(), AudioError> {
        let mut device = self.0.borrow_mut();
        assert!(!device.active, "overlapping device sessions");
        device.calls.push(Call::Start(frame));
        if device.fail_start {
            return Err(AudioError::Play);
        }
        device.clock = Clock::Waiting;
        device.active = true;
        Ok(())
    }

    fn clock(&self) -> Clock {
        let device = self.0.borrow();
        assert!(device.active);
        device.clock
    }

    fn halt(&mut self) -> Clock {
        let mut device = self.0.borrow_mut();
        assert!(device.active);
        device.calls.push(Call::Halt);
        device.active = false;
        device.clock
    }
}

fn workspace(project: &OpenedProject, samples: u64) -> (Workspace<'_>, Rc<RefCell<Device>>) {
    let device = Rc::new(RefCell::new(Device::default()));
    let (ws, warning) = desktop::open_workspace(project, |mixer, length| {
        assert_eq!(length, samples);
        AudioTransport::with_output(mixer, length, |wav| {
            assert_eq!(wav.len(), 44 + samples as usize * 4);
            Ok(Box::new(Fake(Rc::clone(&device))))
        })
    }).unwrap();
    assert_eq!(warning, None);
    (ws, device)
}

fn cursor(ws: &mut Workspace, frame: u32, state: State, sample: u64) {
    assert_eq!((ws.preview.frame(), ws.preview.playing()), (frame, state == State::Playing));
    assert_eq!(ws.preview.sample_audio_position(), Some(Position { state, frame: sample }));
}

#[test]
fn raster_uses_only_the_media_cursor_across_three_minutes() {
    let directory = Project::new(180.0, 24, Some(AUDIO));
    let project = directory.open();
    let (mut ws, device) = workspace(&project, 8_640_000);
    cursor(&mut ws, 0, State::Paused, 0);
    assert!(device.borrow().calls.is_empty());
    let mut pixels = [0; 64];
    ws.copy_frame(&mut pixels).unwrap();
    assert_eq!(&pixels[..4], &[255, 0, 0, 255]);

    ws.transport(Transport::Toggle, ZERO);
    let late = Duration::from_secs(700);
    ws.preview.tick_editor(late);
    cursor(&mut ws, 0, State::Playing, 0);
    assert!(ws.preview.editor_deadline(late).unwrap() <= late + Duration::from_millis(5));
    for (sample, picture) in [
        (1_999, 0),
        (2_000, 1),
        (8_000, 4),
        (4_320_000, 2_160),
        (8_639_999, 4_319),
    ] {
        device.borrow_mut().clock = Clock::Time(sample as f64 / 48_000.0);
        ws.preview.tick_editor(late);
        cursor(&mut ws, picture, State::Playing, sample);
        ws.copy_frame(&mut pixels).unwrap();
        assert_eq!(pixels[3], if picture == 0 { 255 } else { 0 }, "sample {sample}");
        assert_eq!(pixels[11], if picture == 0 { 0 } else { 255 }, "sample {sample}");
    }
    device.borrow_mut().clock = Clock::Finished;
    ws.preview.tick_editor(late);
    cursor(&mut ws, 4_319, State::Completed, 8_640_000);
    assert_eq!(ws.preview.editor_deadline(late), None);
    assert_eq!(device.borrow().calls, [Call::Start(0), Call::Halt]);
}

#[test]
fn polls_near_device_frame_boundaries_without_predicting_the_picture() {
    let directory = Project::new(0.046875, 24, Some(AUDIO));
    let project = directory.open();
    let (mut ws, device) = workspace(&project, 2_250);
    let now = Duration::from_secs(700);
    assert_eq!(ws.preview.editor_deadline(ZERO), None);
    ws.transport(Transport::Toggle, ZERO);
    ws.preview.tick_editor(now);
    assert_eq!(ws.preview.editor_deadline(now), Some(now + Duration::from_millis(4)));
    cursor(&mut ws, 0, State::Playing, 0);

    for (sample, picture, nanos) in [
        (1_700, 0, 4_000_000),
        (1_887, 0, 2_354_167),
        (1_999, 0, 1_000_000),
        (2_000, 1, 4_000_000),
        (2_137, 1, 2_354_167),
        (2_249, 1, 1_000_000),
    ] {
        device.borrow_mut().clock = Clock::Time(sample as f64 / 48_000.0);
        ws.preview.tick_editor(now);
        let deadline = now + Duration::from_nanos(nanos);
        assert_eq!(ws.preview.editor_deadline(now), Some(deadline), "sample {sample}");
        ws.preview.tick_editor(deadline);
        cursor(&mut ws, picture, State::Playing, sample);
    }

    ws.transport(Transport::Toggle, now);
    cursor(&mut ws, 1, State::Paused, 2_249);
    // Explicit pause retains the existing wake for a possible terminal callback.
    assert_eq!(ws.preview.editor_deadline(now), Some(now + Duration::from_millis(16)));
    ws.transport(Transport::Toggle, now);
    device.borrow_mut().clock = Clock::Finished;
    ws.preview.tick_editor(now);
    cursor(&mut ws, 1, State::Completed, 2_250);
    assert_eq!(ws.preview.editor_deadline(now), None);
}

#[test]
fn pause_resume_scrub_and_step_discard_old_output_before_starting_again() {
    let directory = Project::new(1.0, 59, Some(AUDIO));
    let project = directory.open();
    let (mut ws, device) = workspace(&project, 48_000);
    ws.transport(Transport::Back, ZERO);
    cursor(&mut ws, 0, State::Paused, 0);
    ws.transport(Transport::Toggle, ZERO);
    device.borrow_mut().clock = Clock::Time(0.25);
    ws.transport(Transport::Toggle, ZERO);
    cursor(&mut ws, 14, State::Paused, 12_000);
    ws.transport(Transport::Toggle, ZERO);
    device.borrow_mut().clock = Clock::Time(0.5);
    ws.transport(Transport::Next, ZERO);
    cursor(&mut ws, 30, State::Paused, 24_407);
    ws.transport(Transport::Back, ZERO);
    cursor(&mut ws, 29, State::Paused, 23_594);
    ws.transport(Transport::Toggle, ZERO);
    // A scrub must discard even a session still waiting for a completion callback.
    ws.scrub(840.0, ws.ruler(840.0).frame_x(1), ZERO);
    cursor(&mut ws, 1, State::Paused, 814);
    ws.transport(Transport::Toggle, ZERO);
    assert_eq!(device.borrow().calls, [Call::Start(0), Call::Halt, Call::Start(12_000), Call::Halt,
        Call::Start(23_594), Call::Halt, Call::Start(814)]);
    drop(ws);
    assert_eq!(device.borrow().calls.last(), Some(&Call::Halt));
    assert!(!device.borrow().active);
}

#[test]
fn pending_pause_and_late_completion_never_restart_without_a_new_play_action() {
    let directory = Project::new(1.0, 24, Some(AUDIO));
    let project = directory.open();
    let (mut ws, device) = workspace(&project, 48_000);
    for _ in 0..2 {
        ws.transport(Transport::Toggle, ZERO);
        cursor(&mut ws, 0, State::Playing, 0);
        device.borrow_mut().clock = Clock::Time(0.99);
        ws.preview.tick_editor(ZERO);
        cursor(&mut ws, 23, State::Playing, 47_520);
        device.borrow_mut().clock = Clock::Waiting;
        ws.transport(Transport::Toggle, ZERO);
        cursor(&mut ws, 23, State::Paused, 47_520);
        assert!(ws.preview.editor_deadline(ZERO).unwrap() <= Duration::from_millis(20));
        ws.transport(Transport::Toggle, ZERO);
        cursor(&mut ws, 23, State::Paused, 47_520);
        device.borrow_mut().clock = Clock::Finished;
        ws.preview.tick_editor(ZERO);
        cursor(&mut ws, 23, State::Completed, 48_000);
    }
    assert_eq!(device.borrow().calls, [Call::Start(0), Call::Halt, Call::Start(0), Call::Halt]);
}

#[test]
fn failures_stop_at_a_real_cursor_and_only_an_explicit_play_retries() {
    let directory = Project::new(1.0, 24, Some(AUDIO));
    let project = directory.open();
    let (mut ws, device) = workspace(&project, 48_000);
    device.borrow_mut().fail_start = true;
    ws.transport(Transport::Toggle, ZERO);
    cursor(&mut ws, 0, State::Paused, 0);
    assert_eq!(ws.preview.take_audio_error().as_deref(), Some("Audio playback failed: cannot start the macOS audio player"));
    device.borrow_mut().fail_start = false;
    ws.transport(Transport::Toggle, ZERO);
    device.borrow_mut().clock = Clock::Time(0.52);
    ws.preview.tick_editor(ZERO);
    device.borrow_mut().clock = Clock::Failed;
    ws.preview.tick_editor(ZERO);
    cursor(&mut ws, 12, State::Failed, 24_960);
    assert_eq!(ws.preview.take_audio_error().as_deref(), Some("Audio playback failed."));
    ws.preview.tick_editor(Duration::from_secs(1));
    assert_eq!(ws.preview.take_audio_error(), None);
    assert_eq!(device.borrow().calls, [Call::Start(0), Call::Start(0), Call::Halt]);
    ws.transport(Transport::Toggle, ZERO);
    cursor(&mut ws, 12, State::Playing, 24_960);
    assert_eq!(device.borrow().calls.last(), Some(&Call::Start(24_960)));
}

#[test]
fn a_fractional_final_picture_still_has_a_seek_sample() {
    let directory = Project::new(0.01695, 59, Some(AUDIO));
    let project = directory.open();
    let (mut ws, device) = workspace(&project, 815);
    ws.seek_frame(u32::MAX);
    cursor(&mut ws, 1, State::Paused, 814);
    ws.transport(Transport::Toggle, ZERO);
    assert_eq!(device.borrow().calls, [Call::Start(814)]);
}

#[test]
fn absent_audio_keeps_the_historical_clock_and_bad_sidecars_are_read_only_errors() {
    let silent = Project::new(1.0, 24, None);
    let project = silent.open();
    let mut ws = project.workspace_with_audio(|_, _| panic!("no audio output for a graph-only project")).unwrap();
    assert_eq!(ws.preview.sample_audio_position(), None);
    ws.transport(Transport::Toggle, ZERO);
    assert_eq!(ws.preview.editor_deadline(ZERO), Some(Duration::from_nanos(41_666_667)));
    ws.preview.tick_editor(Duration::from_millis(42));
    assert_eq!(ws.preview.frame(), 1);
    ws.scrub(840.0, ws.ruler(840.0).frame_x(23), Duration::from_millis(42));
    assert_eq!((ws.preview.frame(), ws.preview.playing()), (23, false));
    ws.transport(Transport::Toggle, Duration::from_millis(42));
    assert_eq!((ws.preview.frame(), ws.preview.playing()), (0, true));
    assert_eq!(fs::read_dir(&silent.0).unwrap().count(), 1);

    let invalid = Project::new(1.0, 24, Some("{}"));
    let graph = fs::read(invalid.0.join("graph.json")).unwrap();
    let bad = invalid.open();
    let error = bad.workspace_with_audio(|_, _| panic!("invalid sidecar must not open output"))
        .err().expect("invalid manifest").to_string();
    assert_eq!(error, format!("cannot prepare audio for {}: invalid JSON in audio.json: missing field `version` at line 1 column 2", invalid.0.canonicalize().unwrap().display()));
    assert_eq!(fs::read(invalid.0.join("audio.json")).unwrap(), b"{}");
    assert_eq!(fs::read(invalid.0.join("graph.json")).unwrap(), graph);
    assert_eq!(fs::read_dir(&invalid.0).unwrap().count(), 2);
}

fn assert_desktop_audio_fallback(audio: &str, create_output: bool, cause: &str) {
    let source = Project::new(1.0, 24, Some(audio));
    let graph = fs::read(source.0.join("graph.json")).unwrap();
    let project = source.open();
    let (mut ws, warning) = desktop::open_workspace(&project, |_, length| {
        assert!(create_output, "invalid sidecar must not prepare output");
        assert_eq!(length, 48_000);
        Err(AudioError::Initialize)
    }).expect("desktop must open the graph in silent mode");
    let path = source.0.canonicalize().unwrap();
    assert_eq!(warning, Some(format!("cannot prepare audio for {}: {cause}", path.display())));

    assert_eq!(ws.preview.sample_audio_position(), None);
    ws.transport(Transport::Toggle, ZERO);
    let now = Duration::from_millis(42);
    ws.preview.tick_editor(now);
    assert_eq!((ws.preview.frame(), ws.preview.playing()), (1, true));
    ws.transport(Transport::Toggle, now);
    ws.select_row(0);
    assert!(ws.edit_value(Property::Y, "2").unwrap());

    let copy = Project(project.save_copy(&ws).unwrap());
    assert_eq!(copy.0.parent(), path.parent());
    assert_ne!(copy.0, path);
    let reopened = copy.open();
    let device = Rc::new(RefCell::new(Device::default()));
    let (mut saved, warning) = desktop::open_workspace(&reopened, |mixer, length| {
        assert!(create_output, "broken sidecar must reopen as a graph-only copy");
        assert_eq!(length, 48_000);
        AudioTransport::with_output(mixer, length, |_| Ok(Box::new(Fake(Rc::clone(&device)))))
    }).unwrap();
    assert_eq!(warning, None);
    if create_output {
        assert_eq!(fs::read(copy.0.join("audio.json")).unwrap(), audio.as_bytes());
        assert_eq!(saved.preview.sample_audio_position(), Some(Position { state: State::Paused, frame: 0 }));
    } else {
        assert!(!copy.0.join("audio.json").exists());
        assert_eq!(saved.preview.sample_audio_position(), None);
    }
    saved.seek_frame(1);
    let mut pixels = [0; 64];
    saved.copy_frame(&mut pixels).unwrap();
    assert_eq!(&pixels[40..44], &[255, 0, 0, 255]);
    assert_eq!(fs::read(copy.0.join("graph.json")).unwrap(), graph);
    assert_eq!(fs::read(source.0.join("graph.json")).unwrap(), graph);
    assert_eq!(fs::read(source.0.join("audio.json")).unwrap(), audio.as_bytes());
    assert_eq!(fs::read_dir(&source.0).unwrap().count(), 2);
}

#[test]
fn desktop_opens_silently_when_audio_manifest_is_invalid() {
    assert_desktop_audio_fallback("{}", false,
        "invalid JSON in audio.json: missing field `version` at line 1 column 2");
}

#[test]
fn desktop_opens_silently_when_audio_preparation_fails() {
    assert_desktop_audio_fallback(AUDIO, true, "cannot initialize the macOS audio player");
}

#[test]
fn desktop_still_rejects_invalid_graph_edits() {
    let source = Project::new(1.0, 24, Some("{}"));
    fs::write(source.0.join("graph-edits.json"), "{").unwrap();
    let result = OpenedProject::open(&source.0).and_then(|project| {
        desktop::open_workspace(&project, |_, _| panic!("invalid graph must not prepare audio")).map(|_| ())
    });
    assert_eq!(result.unwrap_err().to_string(), format!("cannot load {}: invalid JSON in graph-edits.json", source.0.display()));
}
