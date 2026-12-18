#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use trazempo_pose::graph::Graph;
use workspace::{Workspace, properties::Property};

const SCENE: &str = r#"{
    "version":3,"canvas":{"width":64,"height":64},"duration":2,"fps":1,
    "nodes":[
        {"id":"rig","parent":null,"order":0,"motion":{"rotation":[[0,90,"hold"]]}},
        {"id":"hip","parent":"rig","order":0,"motion":{
            "x":[[0,6,"hold"],[0.5,8,"hold"]],"y":[[0,15,"hold"]]}},
        {"id":"arm","parent":"hip","order":0,
            "arm":{"shoulder":[0,0],"lengths":[10,10],"bend":"counterclockwise","joint_limits":[60,120]},
            "motion":{"x":[[0,10,"hold"],[0.5,20,"hold"]]}},
        {"id":"hand","parent":"arm","order":0,"socket":"wrist"},
        {"id":"leg","parent":"hip","order":1,"parent_space_target":true,
            "arm":{"shoulder":[2,0],"lengths":[10,10],"bend":"clockwise","joint_limits":[60,120]},
            "motion":{"x":[[0,18,"hold"]],"y":[[0,15,"hold"]]}},
        {"id":"shoe","parent":"leg","order":0,"socket":"wrist"},
        {"id":"elastic","parent":"hip","order":2,"max_stretch":2,
            "arm":{"shoulder":[0,0],"lengths":[10,10],"bend":"clockwise"},
            "motion":{"x":[[0,28,"hold"]]}}
    ]
}"#;

fn select(ws: &mut Workspace, id: &str) {
    let row = ws.layers().iter().position(|(name, _)| *name == id).unwrap();
    ws.select_row(row);
}

fn near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-8, "{actual} != {expected}");
}

#[test]
fn selected_targets_report_solved_angles_and_both_points_in_their_solve_space() {
    let graph = Graph::parse(SCENE.as_bytes()).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    assert!(ws.selected_target_pose().unwrap().is_none());
    select(&mut ws, "hand");
    assert!(ws.selected_target_pose().unwrap().is_none());
    assert!(ws.select_arm_target());
    let at_limit = ws.selected_target_pose().unwrap().unwrap();
    assert_eq!(at_limit.limits, Some([60., 120.]));
    near(at_limit.angle, 60.);
    assert!(at_limit.reachable);
    assert_eq!(at_limit.requested, [10., 0.]);
    assert_eq!(at_limit.solved, at_limit.requested);

    ws.seek_frame(1);
    let extended = ws.selected_target_pose().unwrap().unwrap();
    assert_eq!(extended.limits, at_limit.limits);
    near(extended.angle, 120.);
    assert!(!extended.reachable);
    assert_eq!(extended.requested, [20., 0.]);
    near(extended.solved[0], 300_f64.sqrt());
    near(extended.solved[1], 0.);

    select(&mut ws, "shoe");
    assert!(ws.select_arm_target());
    assert_eq!(ws.selected_target_kind().unwrap().title(), "Foot Target");
    let folded = ws.selected_target_pose().unwrap().unwrap();
    assert_eq!(folded.limits, Some([60., 120.]));
    near(folded.angle, 60.);
    assert!(!folded.reachable);
    assert_eq!(folded.requested, [18., 15.]);
    assert_eq!(folded.solved, [20., 15.]);
}

#[test]
fn target_feedback_follows_playhead_edits_history_and_comparison_without_moving_the_request() {
    let graph = Graph::parse(SCENE.as_bytes()).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    select(&mut ws, "arm");
    ws.seek_frame(1);
    let authored = ws.selected_target_pose().unwrap().unwrap();
    assert!(ws.edit_value(Property::X, "10").unwrap());
    let edited = ws.selected_target_pose().unwrap().unwrap();
    assert!(edited.reachable);
    near(edited.angle, 60.);
    assert_eq!(edited.requested, [10., 0.]);
    assert_eq!(edited.solved, edited.requested);
    assert_eq!(ws.local_values().unwrap()[0], edited.requested[0]);

    assert!(ws.undo().unwrap());
    assert_eq!(ws.selected_target_pose().unwrap().unwrap(), authored);
    assert!(ws.redo().unwrap());
    assert_eq!(ws.selected_target_pose().unwrap().unwrap(), edited);
    ws.toggle_comparison().unwrap();
    assert_eq!(ws.preview.frame(), 1);
    assert_eq!(ws.selected_target_pose().unwrap().unwrap(), authored);
    assert!(ws.handle_pivot().unwrap().is_none());
    assert_eq!(ws.edit_value(Property::X, "15").unwrap_err().to_string(), "Switch to Edited to make adjustments.");
    assert_eq!(ws.history_availability(), (true, false));
    assert_eq!(ws.selected_target_pose().unwrap().unwrap(), authored);
    ws.toggle_comparison().unwrap();
    assert_eq!(ws.selected_target_pose().unwrap().unwrap(), edited);
}

#[test]
fn legacy_elastic_target_has_no_authored_limits_and_still_reaches_by_stretching() {
    let graph = Graph::parse(SCENE.as_bytes()).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    select(&mut ws, "elastic");
    let pose = ws.selected_target_pose().unwrap().unwrap();
    assert_eq!(pose.limits, None);
    near(pose.angle, 180.);
    assert!(pose.reachable);
    assert_eq!(pose.requested, [28., 0.]);
    assert_eq!(pose.solved, pose.requested);
}
