use std::{fs, path::PathBuf};
use trazempo_viewer::{Canvas, Skia, Vello, Wave, pixel_difference};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn wave(case: &str) -> (Scratch, Wave) {
    let dir = std::env::temp_dir().join(format!("trazempo-viewer-{case}-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let scratch = Scratch(dir);
    fs::write(
        scratch.0.join("scene.json"),
        r#"{"character":"scout","action":"wave","pivots":[[192,171],[0,-45],[0,-35]],
            "duration":4,"rotation":[[[0,0],[0.5,90]],[[0,0],[0.5,-90]],[]]}"#,
    )
    .unwrap();
    fs::write(
        scratch.0.join("edits.json"),
        r#"[{"character":"scout","action":"wave","joint":"wrist","rotation":[[0,0],[0.5,30]]},
            {"character":"other","action":"wave","joint":"wrist","rotation":[[0,120]]}]"#,
    )
    .unwrap();
    let wave = Wave::load(&scratch.0).unwrap();
    (scratch, wave)
}

#[test]
fn samples_loaded_world_pivots_and_matching_wrist_edit() {
    let (_scratch, wave) = wave("transforms");
    let frame = wave.sample(wave.duration() / 2.0);
    for (actual, expected) in frame.links.into_iter().zip([
        (192.0, 171.0, 90.0),
        (237.0, 171.0, 0.0),
        (237.0, 136.0, 30.0),
    ]) {
        assert!((actual.pivot.0 - expected.0).abs() < 1e-9);
        assert!((actual.pivot.1 - expected.1).abs() < 1e-9);
        assert!((actual.degrees - expected.2).abs() < 1e-9);
    }
}

#[test]
fn measures_readback_and_detects_changed_pose() {
    let (_scratch, wave) = wave("pixels");
    let canvas = Canvas::new(320, 320).unwrap();
    let mut vello = Vello::new(canvas).unwrap();
    let mut skia = Skia::new(canvas).unwrap();
    let frame = wave.sample(2.0);
    let a = vello.render(&frame).unwrap().to_vec();
    let b = skia.render(&frame).unwrap().to_vec();
    assert_eq!(a.len(), 320 * 320 * 4);
    assert_eq!(b.len(), a.len());
    for pixels in [&a, &b] {
        assert_eq!(&pixels[..4], &[14, 24, 41, 255]);
        assert_eq!(&pixels[(112 * 320 + 130) * 4..][..4], &[16, 39, 57, 255]);
        assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    }
    let same_pose = pixel_difference(&a, &b).unwrap();
    assert!(
        same_pose.mean_absolute_channel_error() < 2.0,
        "{same_pose:?}"
    );
    assert!(same_pose.pixels_over_16_ratio() < 0.04, "{same_pose:?}");
    assert_eq!(
        pixel_difference(&a, &a)
            .unwrap()
            .mean_absolute_channel_error(),
        0.0
    );
    let changed = skia.render(&wave.sample(0.0)).unwrap();
    assert!(
        pixel_difference(&b, changed)
            .unwrap()
            .pixels_over_16_ratio()
            > 0.01
    );
}
