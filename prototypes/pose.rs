//! Built-in greeting artwork and the save/load example CLI.

#[cfg(feature = "persistence")]
use std::{path::Path, process::ExitCode};
#[cfg(feature = "persistence")]
use trazempo_pose as pose;

#[cfg(not(feature = "persistence"))]
#[path = "../crates/trazempo-pose/src/pose.rs"]
pub mod pose;

mod demo {
    use super::pose::*;
    use std::fmt::Write;

    const DURATION: f64 = 2.0;
    const ROBOT: Rig<'_> = Rig {
        character: "trazempo-scout",
        pivots: [Point(192.0, 171.0), Point(0.0, -45.0), Point(0.0, -35.0)],
    };
    const WAVE: Action<'_> = Action {
        id: "greeting-wave",
        rotation: [
            &[
                (0.0, 60.0),
                (0.25, 46.0),
                (0.5, 20.0),
                (0.75, 52.0),
                (1.0, 60.0),
            ],
            &[
                (0.0, -42.0),
                (0.25, -36.0),
                (0.5, 18.0),
                (0.75, -24.0),
                (1.0, -42.0),
            ],
            &[
                (0.0, -8.0),
                (0.25, 13.0),
                (0.5, -7.0),
                (0.75, 14.0),
                (1.0, -8.0),
            ],
        ],
    };
    const WRIST_EDIT: Adjustment<'_> = Adjustment {
        character: ROBOT.character,
        action: WAVE.id,
        joint: Joint::Wrist,
        rotation: &[(0.375, 0.0), (0.5, 30.0), (0.625, 0.0)],
    };

    const HEADER_START: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1080 430" role="img" aria-labelledby="title description" xml:lang="en">
  <title id="title">Trazempo — Greeting wave</title>
"##;
    const HEADER: &str = r##"  <defs>
    <linearGradient id="chassis" x2="0%" y2="100%">
      <stop offset="0" stop-color="#edf6f3"/><stop offset="1" stop-color="#91b6c1"/>
    </linearGradient>
    <g id="robot-body" stroke-linejoin="round">
      <ellipse cx="149" cy="246" rx="77" ry="9" fill="#0c1727"/>
      <path d="M128 202v24m43-24v24" stroke="#7496ac" stroke-width="13"/>
      <path d="M125 171q-29 5-28 29" fill="none" stroke="#7496ac" stroke-width="12" stroke-linecap="round"/>
      <path d="M146 88V73l10-8m-7 77v16" fill="none" stroke="#7496ac" stroke-width="6"/>
      <circle cx="156" cy="65" r="5" fill="currentColor"/>
      <g fill="url(#chassis)" stroke="#0c1727" stroke-width="3">
        <rect x="109" y="221" width="31" height="20" rx="8"/>
        <rect x="157" y="221" width="31" height="20" rx="8"/>
        <rect x="117" y="149" width="77" height="60" rx="15"/>
        <rect x="109" y="88" width="80" height="56" rx="17"/>
        <circle cx="96" cy="202" r="9"/>
      </g>
      <rect x="119" y="99" width="60" height="32" rx="11" fill="#102739"/>
      <path d="M136 111v5m26-5v5m-18 4q5 5 10 0" fill="none" stroke="#8ff5e2" stroke-width="3" stroke-linecap="round"/>
      <rect x="131" y="164" width="48" height="25" rx="7" fill="#244156"/>
      <path d="M140 177h7l4-6 5 12 4-6h10" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>
      <path d="M132 198h21m7 0h4" stroke="#587d92" stroke-width="2" stroke-linecap="round"/>
    </g>
  </defs>
  <rect width="1080" height="430" fill="#0e1829"/>
  <g font-family="system-ui, sans-serif" fill="#eff6f9">
    <text x="30" y="47" font-size="33" font-weight="760">Trazempo</text>
    <text x="1050" y="44" text-anchor="end" fill="#b4c8dc" font-size="14">POSE LAB / GREETING WAVE</text>
"##;

    // Art is authored around each joint's own origin, along its negative y axis.
    const LINKS: [&str; 3] = [
        r##"<rect x="-9" y="-45" width="18" height="48" rx="8" fill="url(#chassis)" stroke="#0c1727" stroke-width="3"/>
          <path d="M0-34v15" stroke="currentColor" stroke-width="4" stroke-linecap="round"/>
          <circle r="11" fill="#33566b" stroke="#0c1727" stroke-width="3"/><circle r="4" fill="currentColor"/>"##,
        r##"<rect x="-8" y="-35" width="16" height="38" rx="7" fill="url(#chassis)" stroke="#0c1727" stroke-width="3"/>
          <path d="M0-26v10" stroke="currentColor" stroke-width="3" stroke-linecap="round"/>
          <circle r="8" fill="#33566b" stroke="#0c1727" stroke-width="2"/><circle r="3" fill="currentColor"/>"##,
        r##"<path d="M-6-2l-7-9q-2-4 2-5l4 3v-8a3 3 0 0 1 6 0v-4a3 3 0 0 1 6 0v3a3 3 0 0 1 6 0v10q0 7-5 10z" fill="url(#chassis)" stroke="#0c1727" stroke-width="2"/>
          <circle r="5" fill="#33566b" stroke="#0c1727" stroke-width="2"/><circle r="2" fill="currentColor"/>"##,
    ];

    fn number_list(numbers: impl Iterator<Item = f64>) -> String {
        numbers
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join(";")
    }

    struct Panel<'a> {
        label: &'static str,
        caption: &'static str,
        accent: &'static str,
        duration: f64,
        edits: &'a [Adjustment<'a>],
    }

    fn panel(svg: &mut String, index: usize, panel: Panel<'_>, rig: &Rig<'_>, action: &Action<'_>) {
        let Panel {
            label,
            caption,
            accent,
            duration,
            edits,
        } = panel;
        let x = 30 + 345 * index;
        writeln!(svg, r##"    <g transform="translate({x} 72)" color="{accent}">
      <rect width="330" height="324" rx="20" fill="#192a40" stroke="#36516b"/>
      <rect x="18" y="18" width="33" height="25" rx="7" fill="#102033"/>
      <text x="34.5" y="35" text-anchor="middle" fill="currentColor" font-size="12" font-weight="750">0{}</text>
      <text x="62" y="37" font-size="21" font-weight="700">{label}</text>
      <text x="310" y="35" text-anchor="end" fill="currentColor" font-size="14">{duration}s loop</text>
      <use href="#robot-body"/>
      <path d="M18 270h294" stroke="#36516b"/>
      <text x="19" y="298" fill="#b4c8dc" font-size="14">{caption}</text>"##, index + 1).unwrap();

        // Sample the evaluator at the union of the base and adjustment knots.
        // SMIL then reproduces the same linear local rotations between samples.
        let times = action.key_times(rig, edits);
        let frames: Vec<_> = times
            .iter()
            // A unit duration samples the normalized knots exactly, regardless
            // of the seconds used for SVG playback.
            .map(|&t| action.evaluate(rig, t, 1.0, edits))
            .collect();
        let key_times = number_list(times.into_iter());
        for (joint, art) in JOINTS.into_iter().zip(LINKS) {
            let JointPose {
                pivot: Point(x, y),
                degrees,
            } = frames[0].local(joint);
            let values = number_list(frames.iter().map(|frame| frame.local(joint).degrees));
            writeln!(svg, r##"      <g transform="translate({x} {y})"><g transform="rotate({degrees})">
        <animateTransform attributeName="transform" type="rotate" dur="{duration}s" repeatCount="indefinite" calcMode="linear" keyTimes="{key_times}" values="{values}"/>
        {art}"##).unwrap();
        }
        for _ in JOINTS {
            svg.push_str("      </g></g>\n");
        }
        svg.push_str("    </g>\n");
    }

    #[cfg(feature = "persistence")]
    pub fn greeting() -> Project {
        Project::new(&ROBOT, &WAVE, DURATION, &[WRIST_EDIT]).expect("valid built-in greeting")
    }

    pub fn greeting_svg() -> String {
        svg(&ROBOT, &WAVE, DURATION, [WRIST_EDIT])
    }

    pub fn svg<'a>(
        rig: &Rig<'_>,
        action: &Action<'_>,
        duration: f64,
        edits: impl IntoIterator<Item = Adjustment<'a>>,
    ) -> String {
        let edits: Vec<_> = edits
            .into_iter()
            .filter(|edit| edit.applies_to(rig, action) && !edit.rotation.is_empty())
            .collect();
        let (description, corrected, retimed) = match edits.as_slice() {
            [edit] if *edit == WRIST_EDIT => (
                "Three views of a robot waving: original motion, a wrist correction, and the same correction in a slower wave.",
                "+30° wrist accent at midpoint",
                "Same wrist accent, half speed",
            ),
            [] => (
                "Three views of a robot waving: original motion, the same motion without edits, and a slower wave.",
                "No matching edits",
                "Same base motion, half speed",
            ),
            _ => (
                "Three views of a robot waving: original motion, adjusted motion, and a slower adjusted wave.",
                "Saved adjustments applied",
                "Same adjustments, half speed",
            ),
        };
        let mut svg = String::from(HEADER_START);
        writeln!(svg, r#"  <desc id="description">{description}</desc>"#).unwrap();
        svg.push_str(HEADER);
        let panels = [
            Panel {
                label: "Original",
                caption: "Programmed motion",
                accent: "#8ff5e2",
                duration,
                edits: &[],
            },
            Panel {
                label: "Corrected",
                caption: corrected,
                accent: "#ffcb87",
                duration,
                edits: &edits,
            },
            Panel {
                label: "Retimed",
                caption: retimed,
                accent: "#b9caff",
                duration: duration * 2.0,
                edits: &edits,
            },
        ];
        for (index, spec) in panels.into_iter().enumerate() {
            panel(&mut svg, index, spec, rig, action);
        }
        svg.push_str("  </g>\n</svg>\n");
        svg
    }
}

#[cfg(feature = "persistence")]
const HELP: &str = "\
Usage: pose [save DIR | load DIR | --help]\n\n\
No arguments  Print the built-in greeting SVG.\n\
save DIR      Save scene.json and edits.json in a new directory.\n\
load DIR      Print the saved greeting SVG; missing edits.json means no edits.\n";

#[cfg(feature = "persistence")]
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => print!("{}", demo::greeting_svg()),
        [flag] if flag == "--help" => print!("{HELP}"),
        [command, dir] if command == "save" => demo::greeting().save(Path::new(dir))?,
        [command, dir] if command == "load" => {
            let project = pose::Project::load(Path::new(dir))?;
            let svg = demo::svg(
                &project.rig(),
                &project.action(),
                project.duration(),
                project.adjustments(),
            );
            print!("{svg}");
        }
        _ => return Err("expected save DIR, load DIR, or --help".into()),
    }
    Ok(())
}

#[cfg(feature = "persistence")]
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(feature = "persistence"))]
fn main() {
    print!("{}", demo::greeting_svg());
}

#[cfg(test)]
mod tests {
    use super::demo;

    #[test]
    fn svg_names_all_three_panels() {
        let svg = demo::greeting_svg();
        for label in ["Trazempo", "Original", "Corrected", "Retimed"] {
            assert!(svg.contains(label), "missing {label} label");
        }
        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn svg_has_three_animated_joints_per_panel_with_the_expected_timing() {
        let svg = demo::greeting_svg();
        let animations: Vec<_> = svg
            .lines()
            .filter(|line| line.contains("<animateTransform "))
            .collect();
        assert_eq!(animations.len(), 9);
        for animation in &animations[..6] {
            assert!(animation.contains("dur=\"2s\""));
        }
        for (corrected, retimed) in animations[3..6].iter().zip(&animations[6..9]) {
            assert!(retimed.contains("dur=\"4s\""));
            assert_eq!(corrected.replace("dur=\"2s\"", "dur=\"4s\""), *retimed);
        }
        assert!(animations[2].contains("keyTimes=\"0;0.25;0.5;0.75;1\""));
        assert!(animations[2].contains("values=\"-8;13;-7;14;-8\""));
        assert!(animations[5].contains("keyTimes=\"0;0.25;0.375;0.5;0.625;0.75;1\""));
        assert!(animations[5].contains("values=\"-8;13;3;23;3.5;14;-8\""));
    }
}
