#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::{Command, Output},
    thread,
    time::{Duration, Instant},
};
use workspace::{Workspace, project::OpenedProject, properties::Property};

const SCENE: &str = r#"{"version":3,"canvas":{"width":9,"height":5},"duration":4,"fps":24,
    "nodes":[{"id":"wing","parent":null,"order":0,
        "motion":{"x":[[0,0,"hold"],[0.5,3,"hold"],[0.98,6,"hold"]]},
        "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[2,2]},"fill":[255,0,0,128]}}]}"#;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let out = Command::new("mktemp").arg("-d").output().unwrap();
        Self(
            PathBuf::from(String::from_utf8(ok(out)).unwrap().trim())
                .canonicalize()
                .unwrap(),
        )
    }

    fn source(&self, name: &str, scene: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir(&path).unwrap();
        fs::write(path.join("graph.json"), scene).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn ok(out: Output) -> Vec<u8> {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

fn wait<T>(mut poll: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(result) = poll() {
            return result;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "export timed out"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn probe(media: &Path, expected: &str) {
    let fields = ok(Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-count_frames",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=codec_name,width,height,avg_frame_rate,duration,nb_read_frames",
            "-of",
            "csv=p=0",
        ])
        .arg(media.join("graph.mp4"))
        .output()
        .unwrap());
    assert_eq!(fields, expected.as_bytes());
}

#[test]
fn export_uses_committed_snapshot_and_publishes_both_formats_without_overwrite() {
    let scratch = Scratch::new();
    let source = scratch.source("owl %:雪", SCENE);
    let first = source.with_file_name("owl %:雪-export");
    let second = source.with_file_name("owl %:雪-export-2");
    let third = source.with_file_name("owl %:雪-export-3");
    fs::write(&first, "keep").unwrap();
    fs::create_dir(&second).unwrap();
    symlink("missing", &third).unwrap();

    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    ws.select_row(0);
    ws.seek_frame(48);
    assert!(ws.edit_value(Property::Y, "2").unwrap());
    let copy = opened.save_copy(&ws).unwrap();
    ws.toggle_hidden(0);
    ws.toggle_lock(0);
    ws.toggle_comparison().unwrap();
    let mut job = opened.start_export(&ws).unwrap();
    assert_eq!(job.progress().1, 96);
    ws.toggle_comparison().unwrap();
    ws.toggle_hidden(0);
    ws.toggle_lock(0);
    assert!(ws.undo().unwrap());
    let path = wait(|| job.poll()).unwrap();
    assert_eq!(job.progress(), (96, 96));
    assert_eq!(path, source.with_file_name("owl %:雪-export-4"));
    let mut names = fs::read_dir(path.join("frames"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(
        names,
        (0..96).map(|n| format!("{n:03}.png")).collect::<Vec<_>>()
    );
    assert_eq!(fs::read_dir(&path).unwrap().count(), 2);
    probe(&path, "h264,10,6,24/1,4.000000,96\n");

    let raw = ok(Command::new(env!("CARGO_BIN_EXE_graph-frames"))
        .arg(&copy)
        .output()
        .unwrap());
    let png = ok(Command::new("ffmpeg")
        .current_dir(&path)
        .args([
            "-nostdin",
            "-v",
            "error",
            "-start_number",
            "0",
            "-i",
            "frames/%03d.png",
        ])
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])
        .output()
        .unwrap());
    assert_eq!(png.len(), 96 * 9 * 5 * 4);
    assert!(png.chunks_exact(4).any(|p| p == [255, 0, 0, 128]));
    let premul = png
        .chunks_exact(4)
        .flat_map(|p| {
            let c = |i: usize| ((u16::from(p[i]) * u16::from(p[3]) + 127) / 255) as u8;
            [c(0), c(1), c(2), p[3]]
        })
        .collect::<Vec<_>>();
    assert_eq!(premul, raw);
    assert_eq!(fs::read(&first).unwrap(), b"keep");
    assert_eq!(fs::read_dir(&second).unwrap().count(), 0);
    assert_eq!(fs::read_link(&third).unwrap(), Path::new("missing"));
    assert_eq!(
        fs::read(source.join("graph.json")).unwrap(),
        SCENE.as_bytes()
    );
    assert_eq!(fs::read_dir(&source).unwrap().count(), 1);
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 6);
}

#[test]
fn fractional_duration_and_concurrent_jobs_keep_the_exact_frame_grid_and_distinct_siblings() {
    let scratch = Scratch::new();
    let scene = SCENE.replace("\"duration\":4,\"fps\":24", "\"duration\":1.1,\"fps\":100");
    let source = scratch.source("wing", &scene);
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    let mut a = opened.start_export(&ws).unwrap();
    ws.seek_frame(56);
    ws.select_row(0);
    let view = workspace::Zoom::default().transform(ws.canvas(), (300., 280.));
    let pivot = ws.handle_pivot().unwrap().unwrap();
    let point = workspace::editing::project_handles(&view, pivot)
        .unwrap()
        .center(workspace::editing::Handle::Move);
    assert!(ws.begin_drag(view, point).unwrap());
    assert!(ws.drag_to((point.0 + view.scale, point.1)).unwrap());
    let mut b = opened.start_export(&ws).unwrap();
    assert!(ws.cancel_drag());
    let mut paths = [wait(|| a.poll()).unwrap(), wait(|| b.poll()).unwrap()];
    paths.sort();
    assert_eq!(
        paths,
        [
            source.with_file_name("wing-export"),
            source.with_file_name("wing-export-2")
        ]
    );
    assert_eq!(
        fs::read(paths[0].join("frames/056.png")).unwrap(),
        fs::read(paths[1].join("frames/056.png")).unwrap()
    );
    for path in paths {
        assert_eq!(fs::read_dir(path.join("frames")).unwrap().count(), 110);
        assert!(path.join("frames/109.png").is_file());
        probe(&path, "h264,10,6,100/1,1.100000,110\n");
    }
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 3);
}

#[test]
fn errors_and_close_do_not_publish_or_leave_an_encoder_or_staging() {
    let scratch = Scratch::new();
    let source = scratch.source("wing", SCENE);
    let opened = OpenedProject::open(&source).unwrap();
    let ws = opened.workspace().unwrap();
    let foreign = trazempo_pose::graph::Graph::parse(SCENE.as_bytes()).unwrap();
    assert!(
        opened
            .start_export(&Workspace::new(&foreign).unwrap())
            .is_err()
    );
    let mut absent = opened
        .start_export_with(
            &ws,
            [
                Command::new("ffmpeg"),
                Command::new(scratch.0.join("no-ffmpeg")),
            ],
        )
        .unwrap();
    assert!(
        wait(|| absent.poll())
            .unwrap_err()
            .contains("Cannot start FFmpeg")
    );
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);

    let mut failing = fixture();
    failing.env("TRAZEMPO_TEST_ENCODER_FAIL", "1");
    let mut failed = opened
        .start_export_with(&ws, [failing, Command::new("ffmpeg")])
        .unwrap();
    let error = wait(|| failed.poll()).unwrap_err();
    assert!(error.contains("FFmpeg PNG failed"), "{error}");
    assert!(error.contains("fixture could not encode PNG"), "{error}");
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);

    let pid_files = [scratch.0.join("png.pid"), scratch.0.join("mp4.pid")];
    let children = pid_files.each_ref().map(|file| {
        let mut blocking = fixture();
        blocking.env("TRAZEMPO_TEST_ENCODER_PID", file);
        blocking
    });
    let job = opened.start_export_with(&ws, children).unwrap();
    let pids = pid_files.map(|file| {
        wait(|| {
            fs::read_to_string(&file)
                .ok()
                .filter(|line| line.ends_with('\n'))
        })
    });
    // No stdin readers: dropping the job interrupts either a full pipe or a final wait.
    drop(job);
    for pid in pids {
        let probe = Command::new("/bin/kill")
            .args(["-0", pid.trim()])
            .output()
            .unwrap();
        assert_eq!(probe.status.code(), Some(1));
        assert!(probe.stdout.is_empty());
        assert!(String::from_utf8_lossy(&probe.stderr).contains("No such process"));
    }
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 3);
    assert_eq!(fs::read_dir(&source).unwrap().count(), 1);
    assert_eq!(
        fs::read(source.join("graph.json")).unwrap(),
        SCENE.as_bytes()
    );
}

fn fixture() -> Command {
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", "encoder_fixture", "--nocapture", "--"]);
    cmd
}

#[test]
fn encoder_fixture() {
    if std::env::var_os("TRAZEMPO_TEST_ENCODER_FAIL").is_some() {
        fs::write("frames/000.png", b"partial").unwrap();
        // Consume the input so the other encoder is not terminated before this error.
        std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink()).unwrap();
        eprintln!("fixture could not encode PNG");
        std::process::exit(1);
    }
    if let Some(path) = std::env::var_os("TRAZEMPO_TEST_ENCODER_PID") {
        fs::write(path, format!("{}\n", std::process::id())).unwrap();
        thread::sleep(Duration::from_secs(30));
    }
}
