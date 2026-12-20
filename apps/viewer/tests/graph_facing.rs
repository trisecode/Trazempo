use std::{fs, path::PathBuf, process::Command};

const WIDTH: usize = 144;
const HEIGHT: usize = 104;
const FRAME_BYTES: usize = WIDTH * HEIGHT * 4;
const FRAMES: &str = env!("CARGO_BIN_EXE_graph-frames");

// Two exposures with independent translations for the camera and actor. The
// differently colored legs/boots label anatomical sides. The rear sleeve draws
// through a visual link to the arm, while the hand follows the solved wrist.
const SCENE: &str = r#"{
    "version":3,"canvas":{"width":144,"height":104},"duration":2,"fps":1,
    "nodes":[
        {"id":"camera","parent":null,"order":0,"motion":{"x":[[0,10,"hold"],[0.5,19,"hold"]],"y":[[0,4,"hold"],[0.5,7,"hold"]]}},
        {"id":"actor","parent":"camera","order":0,"motion":{"x":[[0,50,"hold"],[0.5,55,"hold"]],"y":[[0,62,"hold"]]}$FACING},
        {"id":"rear-arm","parent":"actor","order":-10,"visual_link":"arm"},
        {"id":"sleeve","parent":"rear-arm","order":0,"shape":{"geometry":{"kind":"path","commands":[
            {"op":"move_to","to":[0,-3]},
            {"op":"cubic_to","control1":[-6,-3],"control2":[7,-3],"to":[0,-4]}
        ]},"stroke":{"width":4,"color":[65,149,225,255]}},"deform":{"anchors":["upper","forearm","forearm","wrist"],"bend":{"angles":[0,180],"commands":[
            {"op":"move_to","to":[0,-3]},
            {"op":"cubic_to","control1":[-6,-8],"control2":[7,-6],"to":[0,-4]}
        ]}}},
        {"id":"far-leg","parent":"actor","order":-4,"shape":{"geometry":{"kind":"path","commands":[{"op":"move_to","to":[-10,5]},{"op":"line_to","to":[-2,6]},{"op":"line_to","to":[0,13]},{"op":"line_to","to":[-5,21]},{"op":"line_to","to":[-12,20]},{"op":"line_to","to":[-7,13]},{"op":"close"}]},"fill":[56,49,101,255]}},
        {"id":"far-boot","parent":"actor","order":-3,"shape":{"geometry":{"kind":"path","commands":[{"op":"move_to","to":[-12,17]},{"op":"line_to","to":[-4,17]},{"op":"line_to","to":[-3,20]},{"op":"line_to","to":[3,21]},{"op":"line_to","to":[3,24]},{"op":"line_to","to":[-12,24]},{"op":"close"}]},"fill":[123,74,42,255]}},
        {"id":"hip","parent":"actor","order":0,"shape":{"geometry":{"kind":"rect","origin":[-11,-1],"size":[24,11]},"fill":[78,65,135,255]}},
        {"id":"near-leg","parent":"actor","order":1,"shape":{"geometry":{"kind":"path","commands":[{"op":"move_to","to":[0,5]},{"op":"line_to","to":[8,5]},{"op":"line_to","to":[15,12]},{"op":"line_to","to":[14,22]},{"op":"line_to","to":[7,22]},{"op":"line_to","to":[7,15]},{"op":"close"}]},"fill":[101,85,171,255]}},
        {"id":"near-boot","parent":"actor","order":2,"shape":{"geometry":{"kind":"path","commands":[{"op":"move_to","to":[9,18]},{"op":"line_to","to":[15,18]},{"op":"line_to","to":[15,21]},{"op":"line_to","to":[21,22]},{"op":"line_to","to":[21,26]},{"op":"line_to","to":[8,26]},{"op":"close"}]},"fill":[188,111,63,255]}},
        {"id":"torso","parent":"actor","order":3,"shape":{"geometry":{"kind":"path","commands":[{"op":"move_to","to":[-12,-31]},{"op":"line_to","to":[7,-29]},{"op":"line_to","to":[13,-21]},{"op":"line_to","to":[10,2]},{"op":"line_to","to":[-10,2]},{"op":"close"}]},"fill":[191,55,70,255]}},
        {"id":"patch","parent":"torso","order":0,"shape":{"geometry":{"kind":"rect","origin":[4,-21],"size":[4,4]},"fill":[255,213,68,255]}},
        {"id":"head","parent":"actor","order":4,"motion":{"x":[[0,3,"hold"]],"y":[[0,-38,"hold"]]},"shape":{"geometry":{"kind":"path","commands":[{"op":"move_to","to":[-8,0]},{"op":"line_to","to":[8,0]},{"op":"line_to","to":[9,5]},{"op":"line_to","to":[15,8]},{"op":"line_to","to":[9,10]},{"op":"line_to","to":[8,15]},{"op":"line_to","to":[-8,14]},{"op":"close"}]},"fill":[248,187,146,255]}},
        {"id":"hair","parent":"head","order":0,"shape":{"geometry":{"kind":"path","commands":[{"op":"move_to","to":[-10,-3]},{"op":"line_to","to":[7,-3]},{"op":"line_to","to":[8,1]},{"op":"line_to","to":[2,4]},{"op":"line_to","to":[-6,5]},{"op":"line_to","to":[-11,10]},{"op":"close"}]},"fill":[47,30,44,255]}},
        {"id":"arm","parent":"actor","order":5,"arm":{"shoulder":[5,-19],"lengths":[12,12],"bend":"clockwise"},"motion":{"x":[[0,17,"hold"],[0.5,22,"hold"]],"y":[[0,-7,"hold"],[0.5,-11,"hold"]]}},
        {"id":"hand","parent":"arm","order":0,"socket":"wrist","shape":{"geometry":{"kind":"rect","origin":[0,-2],"size":[7,5]},"fill":[241,155,136,255]}}
        $SET
    ]
}"#;

const SET: &str = r#",
    {"id":"floor","parent":"camera","order":-2,"shape":{"geometry":{"kind":"rect","origin":[-25,93],"size":[160,6]},"fill":[26,31,54,255]}},
    {"id":"sign","parent":"camera","order":-1,"shape":{"geometry":{"kind":"rect","origin":[4,20],"size":[7,15]},"fill":[73,203,189,255]}},
    {"id":"prop","parent":"camera","order":1,"shape":{"geometry":{"kind":"rect","origin":[54,56],"size":[3,19]},"fill":[111,198,95,255]}}
"#;

struct Project(PathBuf);

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn render(case: &str, facing: Option<&str>, with_set: bool) -> Vec<u8> {
    let path = std::env::temp_dir().join(format!("graph-facing-{case}-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let project = Project(path);
    let facing = facing.map_or_else(String::new, |side| {
        format!(r#","facing":{{"initial":"{side}","turns":[]}}"#)
    });
    let scene = SCENE
        .replace("$FACING", &facing)
        .replace("$SET", if with_set { SET } else { "" });
    let graph_path = project.0.join("graph.json");
    fs::write(&graph_path, &scene).unwrap();
    let output = Command::new(FRAMES).arg(&project.0).output().unwrap();
    assert_eq!(fs::read(&graph_path).unwrap(), scene.as_bytes());
    assert_eq!(fs::read_dir(&project.0).unwrap().count(), 1);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{case}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stderr, b"", "{case}");
    assert_eq!(output.stdout.len(), 2 * FRAME_BYTES, "{case}");
    output.stdout
}

fn pixel(frame: &[u8], x: usize, y: usize) -> [u8; 4] {
    let offset = (y * WIDTH + x) * 4;
    frame[offset..offset + 4].try_into().unwrap()
}

#[test]
fn omitted_facing_keeps_authored_right_profile_and_explicit_right_is_identical() {
    let old = render("legacy", None, true);
    for (part, x, y, color) in [
        ("hair", 55, 28, [47, 30, 44, 255]),
        ("nose", 74, 36, [248, 187, 146, 255]),
        ("jacket patch", 65, 47, [255, 213, 68, 255]),
        ("linked sleeve", 77, 55, [65, 149, 225, 255]),
        ("wrist", 80, 59, [241, 155, 136, 255]),
        ("far boot toe", 60, 88, [123, 74, 42, 255]),
        ("near boot toe", 78, 89, [188, 111, 63, 255]),
        ("foreground prop", 65, 71, [111, 198, 95, 255]),
    ] {
        assert_eq!(pixel(&old, x, y), color, "{part} at ({x}, {y})");
    }
    let right = render("explicit-right", Some("right"), true);
    assert!(right == old, "explicit right changed the legacy RGBA stream");
}

#[test]
fn left_profile_mirrors_only_the_actor_under_a_moving_camera() {
    let actor = render("unoccluded-right", None, false);
    let left = render("left", Some("left"), true);
    for (i, (axis, camera_x, camera_y)) in [(60_usize, 10, 4), (74, 19, 7)].into_iter().enumerate() {
        let start = i * FRAME_BYTES;
        let authored = &actor[start..start + FRAME_BYTES];
        let reflected = &left[start..start + FRAME_BYTES];
        // The prop covers the character in both profiles, not empty space.
        let (x, y) = (camera_x + 55, camera_y + 67);
        assert_eq!(pixel(authored, x, y)[3], 255);
        assert_eq!(pixel(authored, 2 * axis - 1 - x, y)[3], 255);
        let mut edge_differences = 0;
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                // Reflect pixel centers about the animated character origin.
                let mirrored = (2 * axis - 1).checked_sub(x).filter(|&x| x < WIDTH);
                let character = mirrored.map_or([0; 4], |x| pixel(authored, x, y));
                let set_color = if (camera_x + 54..camera_x + 57).contains(&x)
                    && (camera_y + 56..camera_y + 75).contains(&y)
                {
                    Some([111, 198, 95, 255])
                } else if (camera_x + 4..camera_x + 11).contains(&x)
                    && (camera_y + 20..camera_y + 35).contains(&y)
                {
                    Some([73, 203, 189, 255])
                } else if x < camera_x + 135 && (camera_y + 93..camera_y + 99).contains(&y) {
                    Some([26, 31, 54, 255])
                } else {
                    None
                };
                let expected = set_color.unwrap_or(character);
                let actual = pixel(reflected, x, y);
                // Comparing premultiplied channels allows small directional
                // differences from Skia's fractional edge coverage, not shifts.
                let error = expected
                    .into_iter()
                    .zip(actual)
                    .map(|(a, b)| a.abs_diff(b))
                    .max()
                    .unwrap();
                if set_color.is_some()
                    || ([0, 255].contains(&expected[3]) && [0, 255].contains(&actual[3]))
                {
                    assert_eq!(actual, expected, "frame {i} solid pixel ({x},{y})");
                } else {
                    assert!(
                        error <= 40,
                        "frame {i} edge pixel ({x},{y}): {actual:?} != {expected:?}"
                    );
                    edge_differences += usize::from(error > 8);
                }
            }
        }
        assert!(
            edge_differences < 30,
            "frame {i}: {edge_differences} changed edge pixels"
        );
    }
}
