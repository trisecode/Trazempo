use std::{
    fs,
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    sync::atomic::{AtomicU32, Ordering},
};

const WIDTH: usize = 1920;
const HEIGHT: usize = 1080;
const USAGE: &[u8] = b"Usage: scout-frames PROJECT\n";
const SCENE: &str = r#"{"character":"scout","action":"wave","pivots":[[192,171],[0,-45],[0,-35]],
"duration":10,"rotation":[[[0,165]],[[0,-35]],[]]}"#;
// A deliberately narrow correction: only frame 144 should show the raised arm.
const EDITS: &str = r#"[{"character":"scout","action":"wave","joint":"shoulder",
"rotation":[[0,0],[0.598,0],[0.6,-105],[0.602,0],[1,0]]}]"#;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "scout-frames-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn scout() -> Command {
    Command::new(option_env!("CARGO_BIN_EXE_scout-frames").expect("missing scout-frames binary"))
}

#[test]
fn help_and_rejected_inputs_write_no_pixel_data() {
    let help = scout().arg("--help").output().unwrap();
    assert_eq!(help.status.code(), Some(0));
    assert_eq!(help.stdout, USAGE);
    assert_eq!(help.stderr, b"");

    for args in [&[][..], &["a", "b"][..]] {
        let bad = scout().args(args).output().unwrap();
        assert_eq!(bad.status.code(), Some(1));
        assert_eq!(bad.stdout, b"");
        assert_eq!(bad.stderr, USAGE);
    }

    let scratch = Scratch::new();
    let edits = scratch.0.join("edits.json");
    fs::write(&edits, EDITS).unwrap();
    let bad = scout().arg(&scratch.0).output().unwrap();
    assert_eq!(bad.status.code(), Some(1));
    assert_eq!(bad.stdout, b"");
    assert_eq!(bad.stderr, b"error: missing scene.json\n");
    assert_eq!(fs::read(&edits).unwrap(), EDITS.as_bytes());
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 1);
}

// Scout's turquoise display is distinct from the warm horizon and the terrain.
fn face_bounds(frame: &[u8]) -> (usize, usize, usize) {
    let (mut left, mut right, mut top) = (WIDTH, 0, HEIGHT);
    for (i, p) in frame.as_chunks::<4>().0.iter().enumerate() {
        if (120..=170).contains(&p[0]) && p[1] >= 230 && p[2] >= 205 {
            left = left.min(i % WIDTH);
            right = right.max(i % WIDTH);
            top = top.min(i / WIDTH);
        }
    }
    assert!(left < right);
    (left, right, top)
}

fn gold_beside_face(frame: &[u8]) -> usize {
    let (left, right, top) = face_bounds(frame);
    let center = (left + right) / 2;
    let pixels = frame.as_chunks::<4>().0;
    (top - 50..top + 73)
        .flat_map(|y| &pixels[y * WIDTH + center + 175..y * WIDTH + center + 325])
        .filter(|p| p[0] >= 242 && (176..=223).contains(&p[1]) && (105..=160).contains(&p[2]))
        .count()
}

#[test]
fn streams_opaque_top_down_frames_and_samples_saved_edit_at_24_fps() {
    let scratch = Scratch::new();
    fs::write(scratch.0.join("scene.json"), SCENE).unwrap();
    fs::write(scratch.0.join("edits.json"), EDITS).unwrap();
    let mut child = scout()
        .arg(&scratch.0)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stream = child.stdout.take().unwrap();
    let mut frame = vec![0; WIDTH * HEIGHT * 4];
    let (mut opening, mut ending) = ((0, 0, 0), (0, 0, 0));
    let mut gold = [0; 3];
    for i in 0..240 {
        stream.read_exact(&mut frame).unwrap();
        for y in [0, HEIGHT / 2, HEIGHT - 1] {
            assert!(
                frame[y * WIDTH * 4..][..WIDTH * 4]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| p[3] == 255)
            );
        }
        if matches!(i, 0 | 144 | 239) {
            assert!(frame.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
            // Sky is brighter than the ground in the leftmost column (no letterbox).
            assert!(frame[0] > frame[(HEIGHT - 1) * WIDTH * 4]);
        }
        match i {
            0 => opening = face_bounds(&frame),
            143..=145 => gold[i - 143] = gold_beside_face(&frame),
            239 => ending = face_bounds(&frame),
            _ => {}
        }
    }
    assert_eq!(stream.read(&mut [0]).unwrap(), 0, "trailing bytes");
    let result = child.wait_with_output().unwrap();
    assert_eq!(result.status.code(), Some(0));
    assert_eq!(result.stderr, b"");
    assert_eq!(
        fs::read(scratch.0.join("scene.json")).unwrap(),
        SCENE.as_bytes()
    );
    assert_eq!(
        fs::read(scratch.0.join("edits.json")).unwrap(),
        EDITS.as_bytes()
    );
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 2);
    assert!(ending.0 > opening.0 + 250, "Scout walks into the shot");
    assert!(
        ending.1 - ending.0 > opening.1 - opening.0 + 4,
        "camera pushes in"
    );
    assert!(
        gold[1] > gold[0].max(gold[2]) + 25,
        "saved shoulder correction at frame 144: {gold:?}"
    );
}

#[test]
fn keyed_export_matches_unannotated_stage_at_each_frame() {
    use trazempo_viewer::{Wave, stage::Stage};
    let d = Scratch::new();
    let input=SCENE.replace("\"duration\":10",r#""duration":0.08,"motion":{"opacity":[[0,0,"linear"],[1,1,"hold"]],"rotation":[[0,0,"ease_in"],[1,360,"hold"]]}"#);
    fs::write(d.0.join("scene.json"), input).unwrap();
    let wave = Wave::load(&d.0).unwrap();
    let mut stage = Stage::new((1920, 1080)).unwrap();
    let output = scout().arg(&d.0).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stderr, b"");
    assert_eq!(output.stdout.len(), 2 * WIDTH * HEIGHT * 4);
    for (i, bytes) in output.stdout.chunks_exact(WIDTH * HEIGHT * 4).enumerate() {
        let t = i as f64 / 24.;
        assert!(
            bytes
                == stage
                    .render(&wave.project().sample(t), t as f32, |_| {})
                    .unwrap()
        );
    }
}
