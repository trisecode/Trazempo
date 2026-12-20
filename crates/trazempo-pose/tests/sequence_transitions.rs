#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use std::{
    fs, io,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use trazempo_pose::{
    Point,
    graph::Graph,
    sequence::{
        AnchorBinding, Composition, CutBindings, Exposure, PointBinding, Sequence, Transition,
        TransitionKind, WorldFrame,
    },
};

const GRAPH: &str = r#"{"version":3,"canvas":{"width":2,"height":1},"duration":2,"fps":10,"nodes":[{"id":"root","parent":null,"order":0}]}"#;

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir()
                .join(format!("trazempo-transition-{}-{id}", std::process::id()));
            match fs::create_dir(&root) {
                Ok(()) => break Self(root),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create fixture directory: {e}"),
            }
        };
        fs::create_dir(root.0.join("source")).unwrap();
        fs::write(root.0.join("source/graph.json"), GRAPH).unwrap();
        root
    }

    fn manifest(&self, shots: &str) -> String {
        let bytes = format!(
            r#"{{"version":1,"canvas":{{"width":2,"height":1}},"fps":10,"shots":{shots}}}"#
        );
        fs::write(self.0.join("sequence.json"), &bytes).unwrap();
        bytes
    }

    fn open(&self, shots: &[Value]) -> Sequence {
        self.manifest(&serde_json::to_string(shots).unwrap());
        Sequence::open(&self.0).unwrap()
    }

    fn reject(&self, shots: &str) -> String {
        let bytes = self.manifest(shots);
        let message = Sequence::open(&self.0).unwrap_err().to_string();
        assert_eq!(fs::read_to_string(self.0.join("sequence.json")).unwrap(), bytes);
        assert_eq!(fs::read_to_string(self.0.join("source/graph.json")).unwrap(), GRAPH);
        assert_eq!(fs::read_dir(&self.0).unwrap().count(), 2);
        assert_eq!(fs::read_dir(self.0.join("source")).unwrap().count(), 1);
        message
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn shot(id: &str, start: u32, end: u32) -> Value {
    json!({"id": id, "project": "source", "in_frame": start, "out_frame": end})
}

fn incoming(id: &str, start: u32, end: u32, kind: &str, frames: u32) -> Value {
    let mut data = shot(id, start, end);
    data["transition"] = json!({"kind":kind,"frames":frames});
    data
}

fn exposure(shot_index: usize, local_frame: u32) -> Exposure {
    Exposure { shot_index, local_frame }
}

#[test]
fn transition_requires_a_named_object_with_exact_fields() {
    let project = Project::new();
    for (field, why) in [
        (r#""transition":null"#, "a JSON object"),
        (r#""transition":["dissolve",3]"#, "a JSON object"),
        (r#""transition":"dissolve""#, "a JSON object"),
        (r#""transition":{"frames":3}"#, "missing field `kind`"),
        (r#""transition":{"kind":"dissolve"}"#, "missing field `frames`"),
        (r#""transition":{"kind":"cut","frames":3}"#, "unknown variant `cut`"),
        (r#""transition":{"kind":"dissolve","frames":3,"extra":0}"#, "unknown field `extra`"),
        (r#""transition":{"kind":"dissolve","kind":"fade_black","frames":3}"#, "duplicate field `kind`"),
        (r#""transition":{"kind":"dissolve","frames":3,"frames":4}"#, "duplicate field `frames`"),
        (r#""transition":{"kind":"dissolve","frames":3},"transition":{"kind":"dissolve","frames":3}"#, "duplicate field `transition`"),
        (r#""transition":{"kind":"dissolve","frames":3.0}"#, "expected u32"),
        (r#""transition":{"kind":"dissolve","frames":-3}"#, "expected u32"),
        (r#""transition":{"kind":"dissolve","frames":"3"}"#, "expected u32"),
        (r#""transition":{"kind":"dissolve","frames":4294967296}"#, "expected u32"),
    ] {
        let shots = format!(
            r#"[{},{{"id":"b","project":"source","in_frame":0,"out_frame":8,{field}}}]"#,
            shot("a", 0, 8)
        );
        let message = project.reject(&shots);
        assert!(message.starts_with("invalid JSON in sequence.json: ") && message.contains(why), "{field}: {message}");
    }
}

#[test]
fn rejects_transition_durations_that_cannot_fit() {
    let project = Project::new();
    let reject = |shots, message| {
        assert_eq!(project.reject(&Value::Array(shots).to_string()), message);
    };
    reject(
        vec![incoming("a", 0, 8, "dissolve", 3), shot("b", 0, 8)],
        "shot \"a\": first shot cannot have an incoming transition",
    );
    for frames in [0, 1, 2] {
        reject(
            vec![shot("a", 0, 8), incoming("b", 0, 8, "dissolve", frames)],
            "shot \"b\": transition requires at least 3 frames",
        );
    }
    reject(
        vec![shot("a", 0, 8), incoming("b", 0, 8, "fade_black", 4)],
        "shot \"b\": fade_black transition requires an odd frame count",
    );
    for (shots, message) in [
        (vec![shot("a", 7, 9), incoming("b", 0, 8, "dissolve", 3)],
         "shot \"a\": transition overlaps (0 incoming + 3 outgoing) exceed 2 trimmed frames"),
        (vec![shot("a", 0, 8), incoming("b", 7, 9, "fade_black", 3)],
         "shot \"b\": transition overlaps (3 incoming + 0 outgoing) exceed 2 trimmed frames"),
        (vec![shot("a", 0, 8), incoming("b", 7, 12, "dissolve", 3), incoming("c", 0, 8, "fade_black", 3)],
         "shot \"b\": transition overlaps (3 incoming + 3 outgoing) exceed 5 trimmed frames"),
        (vec![shot("a", 0, 8), incoming("b", 0, 8, "dissolve", u32::MAX)],
         "shot \"a\": transition overlaps (0 incoming + 4294967295 outgoing) exceed 8 trimmed frames"),
    ] {
        reject(shots, message);
    }
}

fn cut_bindings() -> CutBindings<'static> {
    const ROOT: PointBinding<'static> = PointBinding { node: "root", local: Point(0., 0.) };
    let world = WorldFrame { roots: &["root"], camera_focus: None };
    CutBindings {
        outgoing: world,
        incoming: world,
        anchors: &[AnchorBinding { name: "root", outgoing: ROOT, incoming: ROOT }],
        contacts: &[],
    }
}

#[test]
fn omitted_transition_keeps_hard_cut_exposure_and_continuity() {
    let project = Project::new();
    let sequence = project.open(&[shot("a", 2, 4), shot("b", 7, 8)]);
    let clock = sequence.clock();
    assert_eq!(clock.frame_count(), 3);
    assert_eq!(clock.resolve(0), Some(exposure(0, 2)));
    assert_eq!(clock.resolve(1), Some(exposure(0, 3)));
    assert_eq!(clock.resolve(2), Some(exposure(1, 7)));
    assert_eq!(clock.resolve(3), None);
    assert_eq!(clock.composition(2), Some(Composition::Single(exposure(1, 7))));
    assert_eq!(clock.shot_start(1), Some(2));
    assert_eq!(sequence.shots()[1].transition(), None);
    let graph = Graph::parse(GRAPH.as_bytes()).unwrap();
    let report = sequence.verify_cut(2, [&graph; 2], &cut_bindings(), 0.).unwrap();
    assert_eq!((report.outgoing, report.incoming), (exposure(0, 3), exposure(1, 7)));
    assert!(report.within_tolerance());
}

#[test]
fn advances_both_shots_during_the_overlap_without_reporting_a_cut() {
    let project = Project::new();
    let graph = Graph::parse(GRAPH.as_bytes()).unwrap();
    for (name, kind) in [("dissolve", TransitionKind::Dissolve), ("fade_black", TransitionKind::FadeBlack)] {
        let sequence = project.open(&[shot("a", 2, 8), incoming("b", 6, 12, name, 5)]);
        let clock = sequence.clock();
        let transition = Transition { kind, frames: 5 };
        assert_eq!(sequence.shots()[1].transition(), Some(transition));
        assert_eq!(clock.frame_count(), 7);
        assert_eq!(clock.shot_start(0), Some(0));
        assert_eq!(clock.shot_start(1), Some(1));
        assert_eq!(clock.shot_start(2), None);
        for (global, expected) in [(0, exposure(0, 2)), (6, exposure(1, 11))] {
            assert_eq!(clock.resolve(global), Some(expected));
            assert_eq!(clock.composition(global), Some(Composition::Single(expected)));
        }
        for global in [7, u64::MAX] {
            assert_eq!(clock.resolve(global), None);
            assert_eq!(clock.composition(global), None);
        }
        for global in (1..=5).chain((1..=5).rev()) {
            assert_eq!(clock.resolve(global), None);
            let Some(Composition::Blend(blend)) = clock.composition(global) else {
                panic!("expected overlap at global frame {global}");
            };
            let offset = global as u32 - 1;
            assert_eq!(blend.offset(), offset);
            assert_eq!(blend.transition(), transition);
            assert_eq!(blend.outgoing, exposure(0, 3 + offset));
            assert_eq!(blend.incoming, exposure(1, 6 + offset));
        }
        for global in 1..=6 {
            assert_eq!(
                sequence.verify_cut(global, [&graph; 2], &cut_bindings(), 0.).unwrap_err().to_string(),
                format!("global frame {global} is not a cut")
            );
        }
    }
}

#[test]
fn full_length_blend_can_touch_real_cuts() {
    let project = Project::new();
    let sequence = project.open(&[
        shot("lead", 2, 3),
        shot("a", 4, 7),
        incoming("b", 7, 10, "dissolve", 3),
        shot("tail", 11, 12),
    ]);
    let clock = sequence.clock();
    assert_eq!(clock.frame_count(), 5);
    assert_eq!(clock.shot_start(1), Some(1));
    assert_eq!(clock.shot_start(2), Some(1));
    assert_eq!(clock.shot_start(3), Some(4));
    let graph = Graph::parse(GRAPH.as_bytes()).unwrap();
    for (global, outgoing, incoming) in [
        (1, exposure(0, 2), exposure(1, 4)),
        (4, exposure(2, 9), exposure(3, 11)),
    ] {
        let report = sequence.verify_cut(global, [&graph; 2], &cut_bindings(), 0.).unwrap();
        assert_eq!((report.outgoing, report.incoming), (outgoing, incoming));
        assert!(report.within_tolerance());
    }
}

#[test]
fn equality_allows_adjacent_overlaps_without_a_third_layer() {
    let project = Project::new();
    let sequence = project.open(&[
        shot("a", 2, 8),
        incoming("b", 9, 16, "dissolve", 4),
        incoming("c", 3, 8, "fade_black", 3),
    ]);
    let clock = sequence.clock();
    assert_eq!(clock.frame_count(), 11);
    assert_eq!(clock.shot_start(1), Some(2));
    assert_eq!(clock.shot_start(2), Some(6));
    for (global, outgoing, incoming, offset) in [
        (5, exposure(0, 7), exposure(1, 12), 3),
        (6, exposure(1, 13), exposure(2, 3), 0),
    ] {
        let Some(Composition::Blend(blend)) = clock.composition(global) else {
            panic!("expected overlap at global frame {global}");
        };
        assert_eq!((blend.outgoing, blend.incoming, blend.offset()), (outgoing, incoming, offset));
    }
}

#[test]
fn blends_borrowed_premultiplied_pictures_at_endpoints_and_midpoint() {
    let project = Project::new();
    let outgoing = [80, 40, 20, 128, 255, 255, 255, 255];
    let incoming_rgba = [20, 80, 140, 160, 0, 0, 0, 0];
    for (kind, expected) in [
        ("dissolve", [
            outgoing,
            [65, 50, 50, 136, 191, 191, 191, 191],
            [50, 60, 80, 144, 128, 128, 128, 128],
            [35, 70, 110, 152, 64, 64, 64, 64],
            incoming_rgba,
        ]),
        ("fade_black", [
            outgoing,
            [40, 20, 10, 192, 128, 128, 128, 255],
            [0, 0, 0, 255, 0, 0, 0, 255],
            [10, 40, 70, 208, 0, 0, 0, 128],
            incoming_rgba,
        ]),
    ] {
        let sequence = project.open(&[shot("a", 2, 8), incoming("b", 6, 12, kind, 5)]);
        let clock = sequence.clock();
        for (global, pixels) in (1..=5).zip(expected) {
            let Some(Composition::Blend(blend)) = clock.composition(global) else {
                panic!("expected overlap at global frame {global}");
            };
            let mut picture = outgoing;
            blend.mix_rgba(&mut picture, &incoming_rgba).unwrap();
            assert_eq!(picture, pixels, "{kind} at global frame {global}");
            let invalid_picture = "RGBA pictures must have equal byte lengths divisible by 4";
            assert_eq!(blend.mix_rgba(&mut picture, &incoming_rgba[..4]).unwrap_err().to_string(), invalid_picture);
            assert_eq!(picture, pixels);
            assert_eq!(blend.mix_rgba(&mut picture[..7], &incoming_rgba[..7]).unwrap_err().to_string(), invalid_picture);
            assert_eq!(picture, pixels);
        }
    }
}

#[test]
fn transition_kind_must_be_a_string() {
    let project = Project::new();
    for kind in [json!({"dissolve": null}), json!({"fade_black": null})] {
        let mut b = incoming("b", 1, 6, "dissolve", 3);
        b["transition"]["kind"] = kind;
        let shots = json!([shot("a", 2, 7), b]);
        project.reject(&shots.to_string());
    }
}
