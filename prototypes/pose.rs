//! Trazempo's first pose prototype. Build and run without Cargo or dependencies:
//!
//! ```sh
//! tmp=$(mktemp -d)
//! rustc --edition 2024 --test prototypes/pose.rs -o "$tmp/tests" && "$tmp/tests"
//! rustc --edition 2024 -D warnings prototypes/pose.rs -o "$tmp/pose"
//! "$tmp/pose" > "$tmp/trazempo.svg"
//! ```
//!
//! Open the SVG in a browser to see the original, corrected, and slower wave.

pub mod pose {
    /// Pivots are in SVG coordinates (positive y points down).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Point(pub f64, pub f64);

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Joint {
        Shoulder,
        Elbow,
        Wrist,
    }
    pub const JOINTS: [Joint; 3] = [Joint::Shoulder, Joint::Elbow, Joint::Wrist];

    pub struct Rig {
        pub character: &'static str,
        /// Ordered by JOINTS, each relative to its parent (shoulder to scene).
        pub pivots: [Point; 3],
    }

    /// (Normalized time, degrees) pairs, with finite angles and strictly
    /// increasing times in [0, 1]. An empty track is neutral.
    pub type Track<'a> = &'a [(f64, f64)];

    pub struct Action<'a> {
        pub id: &'static str,
        pub rotation: [Track<'a>; 3],
    }

    pub struct Adjustment<'a> {
        pub character: &'static str,
        pub action: &'static str,
        pub joint: Joint,
        pub rotation: Track<'a>,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct JointPose {
        pub pivot: Point,
        pub degrees: f64,
    }

    #[derive(Debug, PartialEq)]
    pub struct Pose([JointPose; 3]);

    impl Pose {
        pub fn local(&self, joint: Joint) -> JointPose {
            self.0[joint as usize]
        }

        /// Compose parent rotation before translating to the child's pivot.
        pub fn world(&self, joint: Joint) -> JointPose {
            let mut world = self.local(Joint::Shoulder);
            for local in self.0.iter().take(joint as usize + 1).skip(1) {
                let (sin, cos) = world.degrees.to_radians().sin_cos();
                let Point(x, y) = local.pivot;
                world.pivot.0 += cos * x - sin * y;
                world.pivot.1 += sin * x + cos * y;
                world.degrees += local.degrees;
            }
            world
        }
    }

    impl Adjustment<'_> {
        fn applies_to(&self, rig: &Rig, action: &Action<'_>) -> bool {
            self.character == rig.character && self.action == action.id
        }
    }

    fn interpolate(track: Track<'_>, progress: f64) -> f64 {
        let next = track.partition_point(|&(time, _)| time <= progress);
        if next == 0 {
            return track.first().map_or(0.0, |&(_, angle)| angle);
        }
        let (start, from) = track[next - 1];
        let Some(&(end, to)) = track.get(next) else {
            return from;
        };
        let fraction = (progress - start) / (end - start);
        from * (1.0 - fraction) + to * fraction
    }

    impl Action<'_> {
        /// Evaluate independently of previous samples. Times are in seconds;
        /// elapsed must be finite and duration finite and positive. Outside the
        /// action interval the end poses are held. Angles are linear in authored
        /// degrees, not wrapped to the shortest arc.
        pub fn evaluate(
            &self,
            rig: &Rig,
            elapsed: f64,
            duration: f64,
            adjustments: &[Adjustment<'_>],
        ) -> Pose {
            assert!(elapsed.is_finite() && duration.is_finite() && duration > 0.0);
            let progress = (elapsed / duration).clamp(0.0, 1.0);
            Pose(JOINTS.map(|joint| {
                let index = joint as usize;
                let adjustment: f64 = adjustments
                    .iter()
                    .filter(|edit| edit.joint == joint && edit.applies_to(rig, self))
                    .map(|edit| interpolate(edit.rotation, progress))
                    .sum();
                JointPose {
                    pivot: rig.pivots[index],
                    degrees: interpolate(self.rotation[index], progress) + adjustment,
                }
            }))
        }

        /// Every breakpoint in the composed pose, including both endpoints.
        /// Between consecutive breakpoints all local rotations are linear.
        pub fn key_times(&self, rig: &Rig, adjustments: &[Adjustment<'_>]) -> Vec<f64> {
            let tracks = self.rotation.into_iter().chain(
                adjustments
                    .iter()
                    .filter(|edit| edit.applies_to(rig, self))
                    .map(|edit| edit.rotation),
            );
            let mut times = vec![0.0, 1.0];
            times.extend(tracks.flatten().map(|&(time, _)| time));
            times.sort_by(f64::total_cmp);
            times.dedup();
            times
        }
    }
}

mod demo {
    use super::pose::*;
    use std::fmt::Write;

    const ROBOT: Rig = Rig {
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

    const HEADER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1080 430" role="img" aria-labelledby="title description" xml:lang="en">
  <title id="title">Trazempo — Greeting wave</title>
  <desc id="description">Three views of a robot waving: original motion, a wrist correction, and the same correction in a slower wave.</desc>
  <defs>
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

    fn panel(
        svg: &mut String,
        index: usize,
        label: &str,
        caption: &str,
        accent: &str,
        duration: u32,
        edits: &[Adjustment<'_>],
    ) {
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
        let times = WAVE.key_times(&ROBOT, edits);
        let duration_secs = f64::from(duration);
        let frames: Vec<_> = times
            .iter()
            .map(|&t| WAVE.evaluate(&ROBOT, t * duration_secs, duration_secs, edits))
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

    pub fn svg() -> String {
        let mut svg = String::from(HEADER);
        panel(
            &mut svg,
            0,
            "Original",
            "Programmed motion",
            "#8ff5e2",
            2,
            &[],
        );
        panel(
            &mut svg,
            1,
            "Corrected",
            "+30° wrist accent at midpoint",
            "#ffcb87",
            2,
            &[WRIST_EDIT],
        );
        panel(
            &mut svg,
            2,
            "Retimed",
            "Same wrist accent, half speed",
            "#b9caff",
            4,
            &[WRIST_EDIT],
        );
        svg.push_str("  </g>\n</svg>\n");
        svg
    }
}

fn main() {
    print!("{}", demo::svg());
}

#[cfg(test)]
mod tests {
    use super::{demo, pose::*};
    use Joint::{Elbow, Shoulder, Wrist};

    const RIG: Rig = Rig {
        character: "test-robot",
        pivots: [Point(8.0, 12.0), Point(0.0, -4.0), Point(0.0, -3.0)],
    };
    const WAVE: Action<'_> = Action {
        id: "test-wave",
        rotation: [
            &[(0.0, 0.0), (1.0, 180.0)],
            &[(0.0, -90.0), (1.0, 90.0)],
            &[(0.0, -30.0), (1.0, 30.0)],
        ],
    };
    const EDIT: Adjustment<'_> = Adjustment {
        character: "test-robot",
        action: "test-wave",
        joint: Wrist,
        rotation: &[(0.0, 0.0), (0.5, 30.0), (1.0, 0.0)],
    };

    #[test]
    fn interpolates_at_arbitrary_times_without_playback_state() {
        let first = WAVE.evaluate(&RIG, 0.5, 2.0, &[]);
        assert_eq!(
            JOINTS.map(|joint| first.local(joint).degrees),
            [45.0, -45.0, -15.0]
        );
        assert_eq!(
            WAVE.evaluate(&RIG, 2.0, 2.0, &[]).local(Shoulder).degrees,
            180.0
        );
        assert_eq!(WAVE.evaluate(&RIG, 0.5, 2.0, &[]), first);
    }

    #[test]
    fn world_pivots_follow_parent_translation_and_rotation() {
        let frame = WAVE.evaluate(&RIG, 0.5, 2.0, &[]);
        assert_eq!(JOINTS.map(|joint| frame.local(joint).pivot), RIG.pivots);
        let diagonal = 8.0_f64.sqrt();
        for (joint, x, y, angle) in [
            (Elbow, 8.0 + diagonal, 12.0 - diagonal, 0.0),
            (Wrist, 8.0 + diagonal, 9.0 - diagonal, -15.0),
            (Shoulder, 8.0, 12.0, 45.0),
        ] {
            let world = frame.world(joint);
            assert!((world.pivot.0 - x).abs() < 1e-12, "{joint:?} x: {world:?}");
            assert!((world.pivot.1 - y).abs() < 1e-12, "{joint:?} y: {world:?}");
            assert_eq!(world.degrees, angle, "{joint:?}");
        }
    }

    #[test]
    fn adjustment_is_retimed_in_normalized_time_and_removable() {
        let base = WAVE.evaluate(&RIG, 1.0, 2.0, &[]);
        let corrected = WAVE.evaluate(&RIG, 1.0, 2.0, &[EDIT]);
        assert_eq!(
            corrected.local(Wrist).degrees - base.local(Wrist).degrees,
            30.0
        );
        assert_eq!(corrected, WAVE.evaluate(&RIG, 2.0, 4.0, &[EDIT]));
        assert_eq!(WAVE.evaluate(&RIG, 2.0, 4.0, &[]), base);
        assert_eq!(corrected.world(Wrist).pivot, base.world(Wrist).pivot);
        for joint in [Shoulder, Elbow] {
            assert_eq!(corrected.local(joint), base.local(joint));
        }
        let quarter = WAVE.evaluate(&RIG, 0.5, 2.0, &[EDIT]);
        assert_eq!(
            quarter.local(Wrist).degrees - WAVE.evaluate(&RIG, 0.5, 2.0, &[]).local(Wrist).degrees,
            15.0
        );
    }

    #[test]
    fn adjustment_requires_matching_character_and_action_and_targets_its_joint() {
        let other_rig = Rig {
            character: "another-robot",
            ..RIG
        };
        let other_action = Action {
            id: "another-action",
            ..WAVE
        };
        let base = WAVE.evaluate(&RIG, 1.0, 2.0, &[]);
        assert_eq!(WAVE.evaluate(&other_rig, 1.0, 2.0, &[EDIT]), base);
        assert_eq!(other_action.evaluate(&RIG, 1.0, 2.0, &[EDIT]), base);
        let moved = WAVE.evaluate(
            &RIG,
            1.0,
            2.0,
            &[Adjustment {
                joint: Elbow,
                ..EDIT
            }],
        );
        assert_eq!(moved.local(Elbow).degrees - base.local(Elbow).degrees, 30.0);
        assert_eq!(moved.local(Wrist), base.local(Wrist));
    }

    #[test]
    fn svg_names_all_three_panels() {
        let svg = demo::svg();
        for label in ["Trazempo", "Original", "Corrected", "Retimed"] {
            assert!(svg.contains(label), "missing {label} label");
        }
        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn svg_has_three_animated_joints_per_panel_with_the_expected_timing() {
        let svg = demo::svg();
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
