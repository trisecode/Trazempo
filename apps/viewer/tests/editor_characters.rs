#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;
#[path = "editor_characters/fixture.rs"]
mod fixture;

use fixture::{graph, pixel, pixels, row, scene, select};
use std::{fs, path::PathBuf, process::Command, time::Duration};
use trazempo_pose::{Point, graph::Graph};
use workspace::{
    Workspace, characters::CharacterScope, project::OpenedProject, properties::Property,
    timeline::Transport,
};

fn error(result: trazempo_viewer::RenderResult<bool>, message: &str) {
    assert_eq!(result.unwrap_err().to_string(), message);
}

#[test]
fn recognizes_exact_sdk_names_ancestry_and_sockets_from_a_descendant() {
    let graph = graph();
    let mut ws = Workspace::new(&graph).unwrap();
    for id in [
        "stage",
        "courier_extra--drawing",
        "courier--stray",
        "lookalike--portrait",
    ] {
        select(&mut ws, id);
        assert!(ws.character_selection().is_none(), "{id}");
        assert!(!ws.select_character_instance());
        assert_eq!(ws.selected_id(), Some(id));
    }
    for id in ["courier--portrait", "courier--near_heel", "courier"] {
        select(&mut ws, id);
        let selected = ws.character_selection().unwrap();
        assert_eq!(selected.root_id, "courier");
        assert_eq!(selected.scope, CharacterScope::LocalOverrides);
        assert!(ws.select_character_instance());
        assert_eq!(ws.selected_id(), Some("courier"));
    }
    select(&mut ws, "courier_copy--portrait");
    assert_eq!(ws.character_selection().unwrap().root_id, "courier_copy");
    ws.toggle_lock(row(&ws, "stage"));
    assert_eq!(ws.selected_id(), None);
    assert!(!ws.select_character_instance());
    assert_eq!(ws.history_availability(), (false, false));
}

#[test]
fn scale_and_pocket_actions_change_visible_local_art_and_use_existing_history() {
    let graph = graph();
    let mut ws = Workspace::new(&graph).unwrap();
    select(&mut ws, "courier--portrait");
    let original = pixels(&mut ws);
    let foot = |ws: &Workspace| {
        ws.current_graph()
            .sample(0.)
            .unwrap()
            .into_iter()
            .find(|entry| entry.node.id() == "courier--near_heel")
            .unwrap()
            .world_transform
            .map_point(Point(0., 0.))
    };
    let original_foot = foot(&ws);
    assert_eq!(pixel(&original, 16, 10), &[0, 0, 0, 0]);
    assert_eq!(pixel(&original, 14, 25), &[0, 0, 255, 255]);
    assert_eq!(ws.character_selection().unwrap().pocket_visible, Some(true));

    assert!(ws.set_character_proportions(Some(1.25), Some(1.1)).unwrap());
    let scaled = ws.character_selection().unwrap();
    assert_eq!((scaled.head_scale, scaled.torso_scale), (1.25, 1.1));
    let proportions = pixels(&mut ws);
    assert_eq!(pixel(&proportions, 16, 10), &[255, 0, 0, 255]);
    assert_eq!(foot(&ws), original_foot);
    assert!(ws.undo().unwrap());
    assert_eq!(pixels(&mut ws), original);
    assert!(!ws.undo().unwrap());
    assert!(ws.redo().unwrap());
    assert_eq!(pixels(&mut ws), proportions);
    assert!(!ws.set_character_proportions(Some(1.25), Some(1.1)).unwrap());

    assert!(ws.set_character_pocket_visible(false).unwrap());
    assert!(!ws.set_character_pocket_visible(false).unwrap());
    assert_eq!(ws.character_selection().unwrap().pocket_visible, Some(false));
    let hidden = pixels(&mut ws);
    assert_eq!(pixel(&hidden, 14, 25), &[0, 120, 0, 255]);
    for y in 0..fixture::HEIGHT {
        for x in 32..fixture::WIDTH {
            assert_eq!(pixel(&hidden, x, y), pixel(&original, x, y));
        }
    }
    assert!(ws.undo().unwrap());
    assert_eq!(pixels(&mut ws), proportions);
    assert!(ws.redo().unwrap());
    assert_eq!(pixels(&mut ws), hidden);
    assert!(ws.set_character_pocket_visible(true).unwrap());
    assert_eq!(pixels(&mut ws), proportions);
    assert_eq!(graph.adjustment_bytes(), None);
}

#[test]
fn pose_uses_the_sampled_playhead_and_applies_to_another_frame_or_instance() {
    let graph = graph();
    let mut ws = Workspace::new(&graph).unwrap();
    select(&mut ws, "courier--near_arm");
    ws.seek_frame(4);
    let generated_destination = ws.local_values().unwrap()[0];
    assert_eq!(generated_destination, 9.);
    ws.seek_frame(2); // Interpolated generated X is 5, not the value of either authored key.
    assert_eq!(ws.local_values().unwrap()[0], 5.);
    assert!(ws.edit_value(Property::X, "6").unwrap());
    let sampled = ws.capture_character_pose().unwrap();
    let capture_history = ws.history_availability();
    assert_eq!(capture_history, (true, false));

    ws.seek_frame(4);
    // The single manual key holds its delta (6 - 5), not the absolute value 6.
    let before_pose = ws.local_values().unwrap();
    assert_eq!(before_pose[0], generated_destination + (6. - 5.));
    assert!(ws.apply_character_pose(&sampled).unwrap());
    assert_eq!(ws.preview.frame(), 4);
    assert_eq!(ws.local_values().unwrap()[0], 6.);
    assert!(ws.undo().unwrap());
    assert_eq!(ws.local_values().unwrap(), before_pose);
    assert!(ws.redo().unwrap());
    assert_eq!(ws.local_values().unwrap()[0], 6.);

    select(&mut ws, "courier_copy--portrait");
    assert!(ws.set_character_proportions(Some(1.4), None).unwrap());
    assert!(ws.set_character_pocket_visible(false).unwrap());
    assert!(ws.apply_character_pose(&sampled).unwrap());
    let adjusted = ws.character_selection().unwrap();
    assert_eq!(adjusted.head_scale, 1.4);
    assert_eq!(adjusted.pocket_visible, Some(false));
    select(&mut ws, "courier_copy--near_arm");
    assert_eq!(ws.local_values().unwrap()[0], 6.);
    assert!(ws.manual_keys(Property::X).iter().any(|key| key.0 == 0.5));
    select(&mut ws, "courier_copy--hip");
    assert_eq!(&ws.local_values().unwrap()[..2], &[2., 1.]);
    select(&mut ws, "courier_copy");
    assert_eq!(ws.local_values().unwrap()[0], 48.);
    assert!(!ws.apply_character_pose(&sampled).unwrap());
    assert!(ws.undo().unwrap());
    select(&mut ws, "courier_copy--hip");
    assert_eq!(&ws.local_values().unwrap()[..2], &[0., 0.]);
    select(&mut ws, "courier_copy--near_arm");
    assert_eq!(ws.local_values().unwrap()[0], 1.);
    assert!(ws.redo().unwrap());
    assert_eq!(ws.local_values().unwrap()[0], 6.);

    ws.transport(Transport::Toggle, Duration::ZERO);
    ws.preview.tick(Duration::from_millis(250));
    assert_eq!(ws.preview.frame(), 5);
    assert_eq!(ws.local_values().unwrap()[0], 6.);
    ws.render_layers(&mut vec![0; fixture::WIDTH * fixture::HEIGHT * 4])
        .unwrap();
    error(ws.apply_character_pose(&sampled), "Pause playback to edit.");
    assert_eq!(
        ws.capture_character_pose().unwrap_err().to_string(),
        "Pause playback to capture a pose."
    );
    ws.transport(Transport::Toggle, Duration::from_millis(250));
    ws.toggle_comparison().unwrap();
    let selection = ws.character_selection().unwrap();
    assert_eq!(selection.scope, CharacterScope::ReadOnlyTemplate);
    assert_eq!(selection.pocket_visible, Some(true));
    assert_eq!(ws.local_values().unwrap()[0], 1.);
    let generated = ws.capture_character_pose().unwrap();
    let message = "Switch to Edited to make adjustments.";
    error(ws.apply_character_pose(&sampled), message);
    error(ws.set_character_proportions(None, Some(1.2)), message);
    error(ws.set_character_pocket_visible(true), message);
    ws.toggle_comparison().unwrap();
    assert_eq!(ws.local_values().unwrap()[0], 6.);
    assert!(ws.apply_character_pose(&generated).unwrap());
    assert_eq!(ws.local_values().unwrap()[0], 1.);
}

#[test]
fn rejected_character_actions_preserve_pixels_sidecar_and_both_history_directions() {
    let graph = graph();
    let mut ws = Workspace::new(&graph).unwrap();
    select(&mut ws, "courier--portrait");
    let pose = ws.capture_character_pose().unwrap();
    assert!(ws.set_character_proportions(Some(1.2), None).unwrap());
    assert!(ws.set_character_pocket_visible(false).unwrap());
    assert!(ws.undo().unwrap());
    let before = pixels(&mut ws);
    let sidecar = ws.committed_graph().adjustment_bytes().unwrap().to_vec();

    error(
        ws.set_character_proportions(Some(1.4), Some(0.)),
        "Character scales must be greater than zero.",
    );
    ws.toggle_lock(row(&ws, "courier--pocket-stitch"));
    error(
        ws.set_character_pocket_visible(false),
        "Character control 'courier--pocket-stitch' is hidden or locked.",
    );
    ws.toggle_lock(row(&ws, "courier--pocket-stitch"));
    ws.toggle_lock(row(&ws, "courier--far_boot"));
    error(
        ws.apply_character_pose(&pose),
        "Character control 'courier--far_boot' is hidden or locked.",
    );
    ws.toggle_lock(row(&ws, "courier--far_boot"));
    select(&mut ws, "lookalike--portrait");
    error(
        ws.apply_character_pose(&pose),
        "Character 'lookalike' has incompatible control 'far_elbow'.",
    );
    select(&mut ws, "courier--stray");
    error(
        ws.apply_character_pose(&pose),
        "Select a T3 profile character instance.",
    );
    assert_eq!(
        ws.committed_graph().adjustment_bytes(),
        Some(sidecar.as_slice())
    );
    assert_eq!(ws.history_availability(), (true, true));
    assert_eq!(pixels(&mut ws), before);
    assert!(ws.redo().unwrap());
    assert!(ws.undo().unwrap());
    assert_eq!(pixels(&mut ws), before);
}

#[test]
fn optional_pocket_art_reports_unavailable_without_partial_edits() {
    let scene = scene().replace("courier--pocket-stitch", "courier--seam");
    let graph = Graph::parse(scene.as_bytes()).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    select(&mut ws, "courier--portrait");
    assert_eq!(ws.character_selection().unwrap().pocket_visible, None);
    let before = pixels(&mut ws);
    error(
        ws.set_character_pocket_visible(false),
        "Character 'courier' is missing control 'pocket-stitch'.",
    );
    assert_eq!(pixels(&mut ws), before);
    assert_eq!(ws.committed_graph().adjustment_bytes(), None);
    assert_eq!(ws.history_availability(), (false, false));
}

#[test]
fn save_copy_retains_local_character_keys_and_atomic_undo_without_writing_template() {
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    let temp = Command::new("mktemp").arg("-d").output().unwrap();
    assert!(temp.status.success());
    let scratch = Scratch(PathBuf::from(String::from_utf8(temp.stdout).unwrap().trim_end()));
    let source = scratch.0.join("source");
    fs::create_dir(&source).unwrap();
    let graph = scene();
    fs::write(source.join("graph.json"), &graph).unwrap();
    let opened = OpenedProject::open(&source).unwrap();
    let mut ws = opened.workspace().unwrap();
    select(&mut ws, "courier--coat");
    assert!(ws.set_character_proportions(Some(1.25), Some(1.1)).unwrap());
    let expected = pixels(&mut ws);
    let copy = opened.save_copy(&ws).unwrap();
    assert_eq!(fs::read(source.join("graph.json")).unwrap(), graph.as_bytes());
    assert_eq!(fs::read(copy.join("graph.json")).unwrap(), graph.as_bytes());
    assert!(!source.join("graph-edits.json").exists());
    assert!(copy.join("graph-edits.json").is_file());
    let saved = OpenedProject::open(&copy).unwrap();
    let mut ws = saved.workspace().unwrap();
    select(&mut ws, "courier--coat");
    assert_eq!(pixels(&mut ws), expected);
    assert!(ws.undo().unwrap());
    let original = ws.character_selection().unwrap();
    assert_eq!((original.head_scale, original.torso_scale), (1., 1.));
    assert!(!ws.undo().unwrap());
    assert!(ws.redo().unwrap());
    assert_eq!(pixels(&mut ws), expected);
}

#[test]
fn ordinary_layers_keep_existing_manual_edit_and_history_behavior() {
    let graph = Graph::parse(br#"{"version":3,"canvas":{"width":8,"height":4},"duration":1,"fps":4,
        "nodes":[{"id":"wing","parent":null,"order":0}]}"#).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    select(&mut ws, "wing");
    assert!(ws.character_selection().is_none());
    error(ws.set_character_proportions(Some(1.2), None), "Select a T3 profile character instance.");
    assert_eq!(ws.history_availability(), (false, false));
    assert!(ws.edit_value(Property::X, "2").unwrap());
    assert_eq!(ws.local_values().unwrap()[0], 2.);
    assert!(ws.undo().unwrap());
    assert_eq!(ws.local_values().unwrap()[0], 0.);
    assert!(ws.redo().unwrap());
    assert_eq!(ws.local_values().unwrap()[0], 2.);
}
