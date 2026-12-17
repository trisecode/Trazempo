#![cfg(feature = "persistence")]

use std::{fs, path::Path, time::SystemTime};
use trazempo_pose::{JOINTS, Joint, JointPose, Point, Project, motion::CharacterFrame};

// The fixtures are the original exported scene/edits pairs. The sample grid
// uses scout-frames' zero-based indices at 24 fps; no renderer is needed here.
fn frame_time(index: u32) -> f64 {
    f64::from(index) / 24.0
}

fn snapshot(dir: &Path) -> [(Vec<u8>, SystemTime); 2] {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    let files = ["edits.json", "scene.json"];
    assert_eq!(names, files, "{}", dir.display());
    files.map(|name| {
        let path = dir.join(name);
        let modified = fs::metadata(&path).unwrap().modified().unwrap();
        (fs::read(path).unwrap(), modified)
    })
}

fn with_scout(name: &str, action: &str, frames: u32, check: impl FnOnce(&Project)) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/scout")
        .join(name);
    let before = snapshot(&dir);
    let project = Project::load(&dir).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(project.rig().character, "scout");
    assert_eq!(project.action().id, action);
    assert_eq!(project.duration(), frame_time(frames), "{name}");
    assert_eq!(project.has_motion(), action == "jump", "{name}");
    assert_eq!(
        project.rig().pivots,
        [Point(192., 171.), Point(0., -45.), Point(0., -35.)]
    );
    check(&project);
    assert_eq!(snapshot(&dir), before, "{name} changed while sampling");
}

fn angles(frame: &CharacterFrame) -> [f64; 3] {
    JOINTS.map(|joint| frame.pose.local(joint).degrees)
}

// Body channels in order: x, y, turn (degrees), scale, opacity.
fn body(frame: &CharacterFrame) -> [f64; 5] {
    let Point(x, y) = frame.translation;
    [x, y, frame.degrees, frame.scale, frame.opacity]
}

fn joint_pose(joint: JointPose) -> [f64; 3] {
    [joint.pivot.0, joint.pivot.1, joint.degrees]
}

fn assert_near<const N: usize>(actual: [f64; N], expected: [f64; N], context: &str) {
    assert!(
        actual
            .into_iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() < 1e-9),
        "{context}: expected {expected:?}, got {actual:?}"
    );
}

#[test]
fn hello_scout_keeps_the_legacy_pose_and_wrist_accent() {
    with_scout("hello-scout", "wave", 240, |wave| {
        for (index, time, base_angles, wrist_delta) in [
            (0, 0., [165., 8., 0.], 0.),
            (168, 7., [46., -43., 20. / 3.], 0.),
            (174, 7.25, [47.25, -38.5, 41. / 3.], 15.),
            (180, 7.5, [48.5, -46., 2.], 30.),
            (192, 8., [47., -145. / 3., -8. / 3.], 0.),
            (239, 239. / 24., [165., 8., 0.], 0.),
        ] {
            assert_eq!(frame_time(index), time);
            let base = wave.sample_with(time, &[], false);
            let corrected = wave.sample(time);
            let [shoulder, elbow, wrist] = base_angles;
            let context = format!("Hello Scout frame {index} ({time}s)");
            assert_near(angles(&base), base_angles, &context);
            assert_near(
                angles(&corrected),
                [shoulder, elbow, wrist + wrist_delta],
                &context,
            );
            assert_eq!(body(&base), [0., 0., 0., 1., 1.]);
            assert_eq!(body(&corrected), body(&base));
            assert_eq!(
                corrected.pose.world(Joint::Wrist).pivot,
                base.pose.world(Joint::Wrist).pivot
            );
        }
        assert_near(
            joint_pose(wave.sample(frame_time(180)).pose.world(Joint::Wrist)),
            [227.22968599329187, 106.21541007492678, 34.5],
            "Hello Scout wrist at the accent peak",
        );
    });
}

#[test]
fn scout_jump_retimes_both_corrections_without_baking_them_into_the_base() {
    with_scout("jump-4s", "jump", 96, |short| {
        with_scout("jump-8s", "jump", 192, |long| {
            // Every rendered 4s sample has an equivalent even-index 8s sample.
            for index in 0..96 {
                let t = frame_time(index);
                let retimed = frame_time(2 * index);
                for (a, b) in [
                    (short.sample(t), long.sample(retimed)),
                    (
                        short.sample_with(t, &[], false),
                        long.sample_with(retimed, &[], false),
                    ),
                ] {
                    assert_eq!(a.pose, b.pose, "jump frames {index} and {}", index * 2);
                    assert_eq!(body(&a), body(&b), "jump frames {index} and {}", index * 2);
                }
            }

            for (index, time, base_angles, mut base_body, wrist_delta, x_delta) in [
                (0, 0., [140., 5., 0.], [-130., 37., 0., 0.84, 0.], 0., 0.),
                (
                    36,
                    1.5,
                    [85., 5., 0.],
                    [-25.22021782816907, -22., 180., 0.92, 1.],
                    0.,
                    6.,
                ),
                (
                    48,
                    2.,
                    [102.30103806228374, 5., 0.],
                    [
                        35.60215390696729,
                        -1.5847750865051964,
                        320.50478322817014,
                        0.8784775086505191,
                        1.,
                    ],
                    0.,
                    8.,
                ),
                (
                    84,
                    3.5,
                    [43., -43., -20.],
                    [55., 37., 360., 0.84, 1.],
                    12.,
                    2.,
                ),
                (
                    95,
                    95. / 24.,
                    [43., -43., 5. / 9.],
                    [55., 37., 360., 0.84, 1.],
                    0.,
                    1. / 6.,
                ),
            ] {
                assert_eq!(frame_time(index), time);
                let base = short.sample_with(time, &[], false);
                let corrected = short.sample(time);
                let [shoulder, elbow, wrist] = base_angles;
                let context = format!("Scout jump 4s frame {index} ({time}s)");
                assert_near(angles(&base), base_angles, &context);
                assert_near(body(&base), base_body, &context);
                assert_near(
                    angles(&corrected),
                    [shoulder, elbow, wrist + wrist_delta],
                    &context,
                );
                base_body[0] += x_delta;
                assert_near(body(&corrected), base_body, &context);
            }
            let tail = long.sample(frame_time(191));
            assert_near(
                body(&tail),
                [55. + 1. / 12., 37., 360., 0.84, 1.],
                "Scout jump 8s final frame",
            );
            assert_near(
                angles(&tail),
                [43., -43., 5. / 36.],
                "Scout jump 8s final frame",
            );
            assert_near(
                joint_pose(
                    short
                        .sample(frame_time(84))
                        .world(Joint::Wrist, Point(149., 171.)),
                ),
                [267.89953801036244, 150.95483007879535, 352.],
                "Scout jump wrist at the accent peak, in stage coordinates",
            );
        });
    });
}
