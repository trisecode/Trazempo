use std::{fs, path::PathBuf, process::Command, time::Duration};
use trazempo_pose::graph::{Canvas, Graph};
use trazempo_viewer::graph_playback::{GraphPreview, fit_canvas};

const FRAMES: &str = env!("CARGO_BIN_EXE_graph-frames");
const VIEWER: &str = env!("CARGO_BIN_EXE_graph-viewer");
const SCENE: &str = r#"{
    "version":3,"canvas":{"width":8,"height":4},"duration":0.26,"fps":10,
    "nodes":[{"id":"mark","parent":null,"order":0,
        "motion":{"x":[[0,0,"linear"],[1,5.2,"hold"]]},
        "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[2,2]},"fill":[255,0,0,128]}}]
}"#;
const EDITS: &str = r#"{"version":3,"nodes":[
    {"id":"mark","deltas":{"y":[[0,1,"hold"]]}},
    {"id":"gone","deltas":{"x":[[0,1,"hold"]]}}
]}"#;
const FRAME_BYTES: usize = 8 * 4 * 4;

#[test]
fn editor_recovers_late_wakes_without_restarting_the_clock() {
    let graph = Graph::parse(
        SCENE
            .replace("0.26", "8")
            .replace("\"fps\":10", "\"fps\":24")
            .as_bytes(),
    )
    .unwrap();
    let mut preview = GraphPreview::new(&graph).unwrap();
    let start = Duration::from_millis(700);
    preview.toggle(start);
    // Observed AppKit wakes around the first two missed frames of Duel.
    for (ms, frame) in [
        (51, 1),
        (131, 2),
        (142, 3),
        (173, 4),
        (264, 5),
        (275, 6),
        (293, 7),
        (460, 8),
        (472, 9),
        (483, 10),
        (494, 11),
        (506, 12),
    ] {
        preview.tick_editor(start + Duration::from_millis(ms));
        assert_eq!(preview.frame(), frame, "wake at {ms}ms");
        assert_eq!(
            preview.deadline(),
            Some(start + Duration::from_nanos((u64::from(frame + 1) * 1_000_000_000).div_ceil(24)))
        );
    }
    preview.tick_editor(start + Duration::from_millis(710));
    assert_eq!(preview.frame(), 17, "long stalls resync");
    preview.tick_editor(start + Duration::from_millis(7880));
    preview.tick_editor(start + Duration::from_secs(8));
    assert_eq!(preview.frame(), 191);
    assert_eq!(preview.deadline(), None);
    preview.toggle(start);
    preview.tick(start + Duration::from_millis(131));
    assert_eq!(
        preview.frame(),
        3,
        "ordinary preview still follows elapsed time"
    );
}

#[test]
fn editor_recovery_limits_both_pending_frames_and_time() {
    for (fps, due, expected) in [
        (7, 2, 2),
        (8, 2, 1),
        (15, 3, 3),
        (16, 3, 1),
        (23, 4, 4),
        (24, 4, 1),
        (24, 5, 5),
        (60, 5, 5),
    ] {
        let scene = SCENE
            .replace("0.26", "8")
            .replace("\"fps\":10", &format!("\"fps\":{fps}"));
        let graph = Graph::parse(scene.as_bytes()).unwrap();
        let mut preview = GraphPreview::new(&graph).unwrap();
        preview.toggle(Duration::ZERO);
        let now = Duration::from_nanos((due * 1_000_000_000u64).div_ceil(fps));
        for frame in expected..=due as u32 {
            assert!(preview.deadline().unwrap() <= now);
            preview.tick_editor(now);
            assert_eq!(preview.frame(), frame, "fps={fps}, due={due}");
        }
        assert!(preview.deadline().unwrap() > now);
    }
}

#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

#[test]
fn back_during_recovery_steps_from_the_visible_frame() {
    use workspace::{Workspace, timeline::Transport};
    let scene = SCENE
        .replace("0.26", "8")
        .replace("\"fps\":10", "\"fps\":24");
    let graph = Graph::parse(scene.as_bytes()).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    ws.transport(Transport::Toggle, Duration::ZERO);
    for ms in [51, 131, 142, 173, 264, 275, 293, 460] {
        ws.preview.tick_editor(Duration::from_millis(ms));
    }
    assert_eq!(ws.preview.frame(), 8);
    ws.preview.render().unwrap();
    ws.transport(Transport::Back, Duration::from_millis(470));
    assert_eq!(ws.preview.frame(), 7);
    assert_eq!(ws.preview.deadline(), None);
    ws.transport(Transport::Back, Duration::from_millis(480));
    assert_eq!(ws.preview.frame(), 6);
}

struct Project(PathBuf);

impl Project {
    fn new(case: &str, scene: &str, edits: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("graph-playback-{case}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let project = Self(path);
        fs::write(project.0.join("graph.json"), scene).unwrap();
        fs::write(project.0.join("graph-edits.json"), edits).unwrap();
        project
    }

    fn assert_unchanged(&self, scene: &str, edits: &str) {
        assert_eq!(fs::read_dir(&self.0).unwrap().count(), 2);
        assert_eq!(
            fs::read(self.0.join("graph.json")).unwrap(),
            scene.as_bytes()
        );
        assert_eq!(
            fs::read(self.0.join("graph-edits.json")).unwrap(),
            edits.as_bytes()
        );
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn export_streams_native_rgba_at_graph_fps_and_warns_once() {
    let project = Project::new("stream", SCENE, EDITS);
    let output = Command::new(FRAMES).arg(&project.0).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        output.stderr,
        b"warning: graph edit targets missing node 'gone'\n"
    );
    assert_eq!(output.stdout.len(), 3 * FRAME_BYTES);
    let graph = Graph::load(&project.0).unwrap();
    let mut preview = GraphPreview::new(&graph).unwrap();
    assert_eq!(preview.frame_count(), 3);
    for (frame, rgba) in output.stdout.chunks_exact(FRAME_BYTES).enumerate() {
        assert_eq!(preview.frame(), frame as u32);
        assert_eq!(preview.render().unwrap(), rgba, "preview frame {frame}");
        preview.step(true);
        for (i, pixel) in rgba.chunks_exact(4).enumerate() {
            let (x, y) = (i % 8, i / 8);
            let expected = if (2 * frame..2 * frame + 2).contains(&x) && (1..3).contains(&y) {
                [128, 0, 0, 128]
            } else {
                [0; 4]
            };
            assert_eq!(pixel, expected, "frame {frame}, pixel ({x},{y})");
        }
    }
    project.assert_unchanged(SCENE, EDITS);
}

#[test]
fn export_excludes_the_end_even_if_duration_times_fps_rounds_up() {
    let scene = SCENE
        .replace("0.26", "1.1")
        .replace("\"fps\":10", "\"fps\":100");
    let edits = r#"{"version":3,"nodes":[]}"#;
    let project = Project::new("end", &scene, edits);
    let output = Command::new(FRAMES).arg(&project.0).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    assert_eq!(output.stdout.len(), 110 * FRAME_BYTES);
    project.assert_unchanged(&scene, edits);
}

#[test]
fn help_and_rejected_arguments_do_not_open_a_window_or_write_frames() {
    for (bin, usage, description) in [
        (
            FRAMES,
            "Usage: graph-frames PROJECT\n",
            concat!(
                "\nExport graph.json from a v3 project directory without opening a window.\n",
                "Stdout: top-down premultiplied RGBA8 at the graph canvas size and FPS.\n",
                "Samples: frame index / FPS, strictly before the graph duration.\n",
            ),
        ),
        (
            VIEWER,
            "Usage: graph-viewer PROJECT\n",
            concat!(
                "\nPreview graph.json from a v3 project directory on macOS.\n",
                "  Space       Play / pause\n",
                "  Left/Right  Pause and step one frame at the graph FPS\n",
                "  R           Restart at frame 0 and pause\n",
            ),
        ),
    ] {
        for flag in ["--help", "-h"] {
            let output = Command::new(bin).arg(flag).output().unwrap();
            assert_eq!(output.status.code(), Some(0));
            assert_eq!(output.stdout, format!("{usage}{description}").as_bytes());
            assert!(output.stderr.is_empty());
        }
        for args in [&[][..], &["--bogus"], &["project", "extra"]] {
            let output = Command::new(bin).args(args).output().unwrap();
            assert_eq!(output.status.code(), Some(1));
            assert!(output.stdout.is_empty());
            assert_eq!(output.stderr, usage.as_bytes());
        }
    }
}

#[test]
fn controls_pause_step_and_restart_on_the_export_grid() {
    let graph = Graph::parse(SCENE.as_bytes()).unwrap();
    let mut preview = GraphPreview::new(&graph).unwrap();
    let ms = Duration::from_millis;
    assert_eq!(
        (preview.frame(), preview.playing(), preview.deadline()),
        (0, false, None)
    );
    preview.step(false);
    assert_eq!(preview.frame(), 0);

    preview.toggle(ms(20));
    assert_eq!(preview.deadline(), Some(ms(120)));
    preview.tick(ms(119));
    assert_eq!(preview.frame(), 0);
    preview.toggle(ms(125));
    preview.tick(ms(400));
    assert_eq!(
        (preview.frame(), preview.playing(), preview.deadline()),
        (1, false, None)
    );

    preview.toggle(ms(500));
    preview.step(true);
    preview.step(true);
    assert_eq!(
        (preview.frame(), preview.playing(), preview.deadline()),
        (2, false, None)
    );
    preview.step(false);
    assert_eq!(preview.frame(), 1);
    preview.toggle(ms(600));
    preview.tick(ms(700));
    assert_eq!(
        (preview.frame(), preview.playing(), preview.deadline()),
        (2, true, Some(ms(760)))
    );
    preview.tick(ms(760));
    assert_eq!(
        (preview.frame(), preview.playing(), preview.deadline()),
        (2, false, None)
    );
    preview.toggle(ms(800));
    assert_eq!((preview.frame(), preview.playing()), (0, true));
    preview.tick(ms(900));
    assert_eq!(preview.frame(), 1);
    preview.restart();
    preview.tick(ms(1800));
    assert_eq!(
        (preview.frame(), preview.playing(), preview.deadline()),
        (0, false, None)
    );
}

#[test]
fn fractional_frame_deadlines_do_not_accumulate_timer_rounding() {
    let scene = SCENE.replace("\"fps\":10", "\"fps\":24");
    let graph = Graph::parse(scene.as_bytes()).unwrap();
    let mut preview = GraphPreview::new(&graph).unwrap();
    let ns = Duration::from_nanos;
    preview.toggle(Duration::ZERO);
    assert_eq!(preview.deadline(), Some(ns(41_666_667)));
    preview.tick(ns(41_666_666));
    assert_eq!(preview.frame(), 0);
    preview.tick(ns(41_666_667));
    assert_eq!(preview.frame(), 1);
    assert_eq!(preview.deadline(), Some(ns(83_333_334)));
    preview.tick(ns(125_000_000));
    assert_eq!(preview.frame(), 3);
    assert_eq!(preview.deadline(), Some(ns(166_666_667)));
}

#[test]
fn viewport_centers_the_full_canvas_without_stretch_or_crop() {
    let canvas = Canvas {
        width: 8,
        height: 4,
    };
    assert_eq!(fit_canvas(canvas, (200., 200.)), [0., 50., 200., 100.]);
    assert_eq!(fit_canvas(canvas, (300., 100.)), [50., 0., 200., 100.]);
    assert_eq!(fit_canvas(canvas, (4., 2.)), [0., 0., 4., 2.]);
    let portrait = Canvas {
        width: 4,
        height: 8,
    };
    assert_eq!(fit_canvas(portrait, (200., 200.)), [50., 0., 100., 200.]);
}

#[test]
fn invalid_projects_are_rejected_before_presentation_or_export() {
    let scene = SCENE.replace("\"version\":3", "\"version\":2");
    let project = Project::new("invalid", &scene, EDITS);
    for bin in [FRAMES, VIEWER] {
        let output = Command::new(bin).arg(&project.0).output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert_eq!(
            output.stderr,
            format!(
                "error: cannot load {}: unsupported graph version 2 (expected 3)\n",
                project.0.display()
            )
            .as_bytes()
        );
        project.assert_unchanged(&scene, EDITS);
    }
}
