#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use std::{fs, time::Duration};
use trazempo_pose::graph::Graph;
use workspace::{Workspace, timeline::Transport};

#[test]
fn transport_and_ruler_follow_the_96_exported_samples() {
    let graph = Graph::parse(
        br#"{"version":3,"canvas":{"width":4,"height":4},"duration":4,"fps":24,"nodes":[]}"#,
    )
    .unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    let zero = Duration::ZERO;
    let frame = |ws: &Workspace| ws.preview.frame();
    let end = Duration::from_secs(4);
    assert_eq!(ws.preview.frame_count(), 96);
    ws.transport(Transport::Back, zero);
    assert_eq!(frame(&ws), 0);
    ws.transport(Transport::Next, zero);
    assert_eq!(frame(&ws), 1);
    for width in [840., 1200.] {
        let ruler = ws.ruler(width);
        for i in 0..96 {
            ws.scrub(width, ruler.x(f64::from(i) / 96.), zero);
            assert_eq!(frame(&ws), i);
        }
        ws.scrub(width, width + 50., zero);
        ws.transport(Transport::Next, zero);
        assert_eq!(frame(&ws), 95);
        ws.scrub(width, -50., zero);
        assert_eq!(frame(&ws), 0);
    }
    ws.transport(Transport::Toggle, zero);
    assert!(ws.preview.playing());
    ws.preview.tick(Duration::from_millis(41));
    assert_eq!(frame(&ws), 0);
    ws.preview.tick(Duration::from_millis(42));
    assert_eq!(frame(&ws), 1);
    ws.transport(Transport::Toggle, Duration::from_secs(2));
    ws.preview.tick(end);
    assert_eq!(frame(&ws), 48);
    assert!(!ws.preview.playing());
    ws.transport(Transport::Toggle, Duration::from_secs(2));
    ws.preview.tick(Duration::from_millis(3999));
    assert_eq!(frame(&ws), 95);
    assert!(ws.preview.playing());
    ws.preview.tick(end);
    assert_eq!(frame(&ws), 95);
    assert!(!ws.preview.playing());
    ws.transport(Transport::Toggle, end);
    assert_eq!(frame(&ws), 0);
    ws.transport(Transport::Next, end);
    assert_eq!(frame(&ws), 1);
    assert!(!ws.preview.playing());
    ws.transport(Transport::Toggle, end);
    ws.scrub(840., ws.ruler(840.).x(0.5), end);
    assert_eq!(frame(&ws), 48);
    assert!(!ws.preview.playing());
}

#[test]
fn initial_and_replayed_frame_zero_keep_the_same_pixels() {
    let graph = Graph::parse(
        br#"{
        "version":3,"canvas":{"width":4,"height":4},"duration":4,"fps":24,
        "nodes":[{"id":"square","parent":null,"order":0,
            "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[1,1]},"fill":[255,0,0,128]},
            "motion":{"x":[[0,0,"hold"],[0.01,2,"hold"]]}}]
    }"#,
    )
    .unwrap();
    let initial = Workspace::new(&graph)
        .unwrap()
        .preview
        .render()
        .unwrap()
        .to_vec();
    let mut ws = Workspace::new(&graph).unwrap();
    let mut pixels = [0xff; 4 * 4 * 4];
    ws.copy_frame(&mut pixels).unwrap();
    assert_eq!(pixels.as_slice(), &initial);

    ws.transport(Transport::Toggle, Duration::ZERO);
    ws.preview.tick(Duration::from_millis(42));
    assert_eq!(ws.preview.frame(), 1);
    ws.copy_frame(&mut pixels).unwrap();
    assert_ne!(pixels.as_slice(), &initial);
    ws.preview.tick(Duration::from_secs(4));
    assert_eq!(ws.preview.frame(), 95);
    assert!(!ws.preview.playing());
    ws.transport(Transport::Toggle, Duration::from_secs(4));
    assert_eq!(ws.preview.frame(), 0);
    ws.copy_frame(&mut pixels).unwrap();
    assert_eq!(pixels.as_slice(), &initial);
}

#[test]
fn selected_property_lanes_keep_coincident_keys_and_adjustment_only_tracks() {
    let path = std::env::temp_dir().join(format!("trazempo-editor-lanes-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    struct Project(std::path::PathBuf);
    impl Drop for Project {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    let project = Project(path);
    fs::write(project.0.join("graph.json"), r#"{"version":3,"canvas":{"width":4,"height":4},"duration":4,"fps":24,"nodes":[{"id":"wing","parent":null,"order":0,"motion":{"rotation":[[0.5,40,"hold"],[1,0,"hold"]]}},{"id":"sky","parent":null,"order":1}]}"#).unwrap();
    fs::write(project.0.join("graph-edits.json"), r#"{"version":3,"nodes":[{"id":"wing","deltas":{"rotation":[[0.5,5,"hold"]],"x":[[0,2,"hold"]]}}]}"#).unwrap();
    let graph = Graph::load(&project.0).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    assert!(ws.lanes().is_none());
    ws.select_row(0);
    let [x, y, rotation, scale, opacity] = ws.lanes().unwrap();
    assert_eq!(
        rotation
            .generated
            .iter()
            .map(|key| key.0)
            .collect::<Vec<_>>(),
        [0.5, 1.]
    );
    assert_eq!(
        rotation
            .adjusted
            .iter()
            .map(|key| key.0)
            .collect::<Vec<_>>(),
        [0.5]
    );
    assert_eq!(x.adjusted[0].0, 0.);
    assert!(x.generated.is_empty());
    assert!(
        [y, scale, opacity]
            .iter()
            .all(|lane| lane.generated.is_empty() && lane.adjusted.is_empty())
    );
    ws.select_row(1);
    assert!(
        ws.lanes()
            .unwrap()
            .iter()
            .all(|lane| lane.generated.is_empty() && lane.adjusted.is_empty())
    );
}
