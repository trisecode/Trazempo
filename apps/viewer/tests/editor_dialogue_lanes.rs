#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use trazempo_pose::{audio_project::{PlacementId, PlacementView}, graph::Graph};
use trazempo_viewer::dialogue::{Binding, Dialogue, Mark, MarkState, Viseme};
use workspace::{Workspace, timeline::dialogue::{Marks, replacement}};

#[test]
fn overlapping_speakers_project_trimmed_marks_by_clip_and_keep_dense_ids() {
    let graph = Graph::parse(br#"{"version":3,"canvas":{"width":4,"height":4},"duration":1,"fps":24,"nodes":[]}"#).unwrap();
    let ws = Workspace::new(&graph).unwrap();
    let ruler = ws.ruler(1084.);
    let mark = |id: &str, sample| Mark { id: id.into(), source_sample: sample, viseme: Viseme::Mbp };
    let binding = |clip: &str, actor: &str, generated| Binding {
        character_id: actor.into(), clip_id: clip.into(), transcript: "Mama".into(),
        generated, overrides: vec![],
    };
    let score = Dialogue::new(vec![
        binding("line", "pip", vec![mark("trimmed", 99), mark("shared", 100), mark("dense", 101), mark("end", 2000)]),
        binding("reply", "vela", vec![mark("shared", 200)]),
    ], |_| Some(3000)).unwrap();
    let placement = |id, start, source| PlacementView { id, track_id: "voice", asset_id: "take", start, source };
    let first = Marks::new(&score, placement(PlacementId::Clip("line"), 4000, 100..2000)).unwrap();
    let second = Marks::new(&score, placement(PlacementId::Clip("reply"), 3990, 190..2600)).unwrap();
    assert!(Marks::new(&score, placement(PlacementId::Binding("line"), 4000, 100..2000)).is_none());
    assert!(Marks::new(&score, placement(PlacementId::Clip("fx"), 4000, 100..2000)).is_none());
    assert_eq!((&*first.clip, &*first.actor), ("line", "pip"));
    assert_eq!((&*second.clip, &*second.actor), ("reply", "vela"));
    assert_eq!(first.visible(ruler, 0., 1084.).iter().map(|m| &*m.mark.id).collect::<Vec<_>>(), ["shared", "dense"]);
    assert_eq!(first.hit(ruler, ruler.audio_x(4001), 5., None).unwrap().mark.id, "dense");
    assert_eq!(second.hit(ruler, ruler.audio_x(4001), 5., None).unwrap().mark.source_sample, 200);
    assert!(first.hit(ruler, ruler.audio_x(4001) + 12., 5., None).is_none());
    assert_eq!(first.move_target(ruler, 101, -30.), Some(100));
    assert_eq!(first.move_target(ruler, 101, 500.), Some(1999));
    assert_eq!(first.move_target(ruler, 101, 0.9), None);
    assert_eq!(first.move_target(ruler, 101, 4.), Some(301));
    assert_eq!(ruler.frame_at_or_after_sample(4001), 3);
}

fn gesture_fixture() -> (workspace::timeline::Ruler, Marks) {
    let graph = Graph::parse(br#"{"version":3,"canvas":{"width":4,"height":4},"duration":1,"fps":24,"nodes":[]}"#).unwrap();
    let ruler = Workspace::new(&graph).unwrap().ruler(1084.);
    let mark = |id: &str, source_sample| Mark { id: id.into(), source_sample, viseme: Viseme::Mbp };
    let score = Dialogue::new(vec![Binding {
        clip_id: "line".into(), character_id: "pip".into(), transcript: "Mama".into(),
        generated: vec![mark("first", 100), mark("dense", 101), mark("manual", 1000)],
        overrides: vec![MarkState { mark: mark("manual", 1000), manual: true, locked: false }],
    }], |_| Some(3000)).unwrap();
    let marks = Marks::new(&score, PlacementView {
        id: PlacementId::Clip("line"), track_id: "voice", asset_id: "take", start: 4000, source: 100..2000,
    }).unwrap();
    (ruler, marks)
}

#[test]
fn drawn_marker_stems_take_the_gesture_without_stealing_the_waveform_below() {
    let (ruler, marks) = gesture_fixture();
    let x = ruler.audio_x(4900) + 0.5;
    let id = |y, selected| marks.hit(ruler, x, y, selected).map(|row| row.mark.id.as_str());
    assert_eq!(id(9., None), Some("manual"));
    assert_eq!(id(10., None), None);
    assert_eq!(id(10.5, Some("manual")), Some("manual"));
    assert_eq!(id(11., Some("manual")), None);
}

#[test]
fn pointer_prefers_the_selected_tick_even_if_a_dense_neighbor_is_closer() {
    let (ruler, marks) = gesture_fixture();
    let x = ruler.audio_x(4001) + 0.25;
    let id = |x, y, selected| marks.hit(ruler, x, y, selected).map(|row| row.mark.id.as_str());
    assert_eq!(id(x, 5., None), Some("dense"));
    assert_eq!(id(x, 5., Some("first")), Some("first"));
    assert_eq!(id(x, 5., Some("dense")), Some("dense"));
    assert_eq!(id(x + 2., 5., Some("first")), Some("dense"));
    assert_eq!(id(x, 9., None), None);
}

#[test]
fn a_pasted_proposal_replaces_generated_marks_but_not_editor_corrections() {
    use trazempo_viewer::dialogue::Edit;
    let resolve = |id: &str| (id == "line").then_some(3000);
    let original = br#"{"version":1,"sample_rate":48000,"bindings":[{"character_id":"pip","clip_id":"line","transcript":"Mama","marks":[{"id":"close","source_sample":100,"viseme":"MBP"}]}]}"#;
    let mut score = Dialogue::from_json(original, resolve).unwrap();
    assert!(score.apply("line", Edit::Lock { id: "close", locked: true }).unwrap());
    let before = score.to_json();
    let proposal = String::from_utf8(original.to_vec()).unwrap().replace("100", "200").replace("MBP", "A");
    let mismatch = proposal.replace("pip", "vela");
    assert_eq!(replacement(&score, "line", mismatch.as_bytes(), resolve).unwrap_err().to_string(),
        "Proposal must match the selected clip, character and transcript.");
    assert_eq!(score.to_json(), before);
    let marks = replacement(&score, "line", proposal.as_bytes(), resolve).unwrap();
    assert_eq!((marks[0].source_sample, marks[0].viseme), (200, Viseme::A));
    assert!(score.apply("line", Edit::Regenerate(marks)).unwrap());
    let lock = score.select("line", "close").unwrap();
    assert!(lock.locked);
    assert_eq!((lock.mark.source_sample, lock.mark.viseme), (100, Viseme::Mbp));
    assert!(score.undo());
    assert_eq!(score.to_json(), before);
    assert!(score.redo());
    assert_eq!(score.select("line", "close").unwrap().mark.source_sample, 100);
}
