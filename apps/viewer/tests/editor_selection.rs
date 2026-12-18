#[allow(dead_code)]
#[path = "../src/bin/trazempo-editor/workspace.rs"]
mod workspace;

use trazempo_pose::graph::Graph;
use trazempo_viewer::{graph_playback::write_frames, graph_stage::editor};
use workspace::{properties::Property, Workspace, Zoom, ZoomAction};

const SCENE: &[u8] = br#"{
    "version":3,"canvas":{"width":64,"height":64},"duration":2,"fps":2,
    "nodes":[
        {"id":"wing","parent":"owl","order":0,"pivot":[2,3],
         "motion":{"rotation":[[0,90,"hold"],[0.5,0,"hold"]],"opacity":[[0,0.5,"hold"]]}},
        {"id":"outer","parent":"wing","order":0,
         "shape":{"geometry":{"kind":"rect","origin":[5,2],"size":[12,8]},"fill":[255,0,0,255]}},
        {"id":"rim","parent":"wing","order":1,
         "shape":{"geometry":{"kind":"ellipse","origin":[5,2],"size":[12,8]},"stroke":{"width":2,"color":[0,0,255,255]}}},
        {"id":"invisible-group","parent":"wing","order":2,"motion":{"opacity":[[0,0,"hold"]]}},
        {"id":"invisible-leaf","parent":"invisible-group","order":0,
         "shape":{"geometry":{"kind":"rect","origin":[5,2],"size":[12,8]},"fill":[255,255,0,255]}},
        {"id":"clear","parent":"wing","order":3,
         "shape":{"geometry":{"kind":"rect","origin":[5,2],"size":[12,8]},"fill":[255,255,0,0]}},
        {"id":"owl","parent":null,"order":1,"motion":{"x":[[0,24,"hold"]],"y":[[0,13,"hold"]]}},
        {"id":"back","parent":null,"order":0,
         "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[32,48]},"fill":[0,255,0,255]}}
    ]
}"#;

fn click(ws: &mut Workspace, zoom: Zoom, point: (f64, f64)) {
    let view = zoom.transform(ws.canvas(), (180., 140.));
    let [left, top, _, _] = view.image;
    ws.pick(
        &view,
        (left + point.0 * view.scale, top + point.1 * view.scale),
    )
    .unwrap();
}

fn select(ws: &mut Workspace, id: &str) {
    let row = ws
        .layers()
        .iter()
        .position(|&(name, _)| name == id)
        .unwrap();
    ws.select_row(row);
}

#[test]
fn picks_paint_not_bounds_in_sampled_draw_order_at_fit_and_zoom() {
    let graph = Graph::parse(SCENE).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    for step in 0..3 {
        let mut zoom = Zoom::default();
        for _ in 0..step {
            zoom.apply(ZoomAction::In);
        }
        click(&mut ws, zoom, (22.5, 25.5)); // stroke-only hole, painted by outer
        assert_eq!(ws.selected_id(), Some("outer"));
        click(&mut ws, zoom, (26.5, 25.5)); // rim stroke above outer
        assert_eq!(ws.selected_id(), Some("rim"));
        ws.select_parent();
        assert_eq!(ws.selected_id(), Some("wing"));
        let [x, y, w, h] = ws.selection_bounds().unwrap().unwrap();
        assert!(x <= 19. && y <= 19. && x + w >= 27. && y + h >= 31.);
    }
    let rotated_bounds = ws.selection_bounds().unwrap().unwrap();
    ws.scrub(840., ws.ruler(840.).x(0.5), std::time::Duration::ZERO);
    assert_eq!(ws.selected_id(), Some("wing"));
    let moved_bounds = ws.selection_bounds().unwrap().unwrap();
    assert!(moved_bounds[0] > rotated_bounds[0]);
    click(&mut ws, Zoom::default(), (22.5, 25.5));
    assert_eq!(ws.selected_id(), Some("back"));
    click(&mut ws, Zoom::default(), (34.5, 19.5));
    assert_eq!(ws.selected_id(), Some("outer"));
    click(&mut ws, Zoom::default(), (50., 40.));
    assert_eq!(ws.selected_id(), None);
    assert_eq!(ws.selection_bounds().unwrap(), None);
    select(&mut ws, "wing");
    click(&mut ws, Zoom::default(), (-5., 20.)); // viewport matte
    assert_eq!(ws.selected_id(), None);
}

#[test]
fn hide_and_lock_inherit_independently_without_changing_export() {
    let graph = Graph::parse(SCENE).unwrap();
    let mut ws = Workspace::new(&graph).unwrap();
    let mut before = Vec::new();
    write_frames(&graph, &mut before).unwrap();
    let mut pixels = before[..64 * 64 * 4].to_vec();
    let pixel = (25 * 64 + 22) * 4;
    assert_eq!(&pixels[pixel..pixel + 4], &[128, 126, 0, 255]);
    let wing = ws
        .layers()
        .iter()
        .position(|&(id, _)| id == "wing")
        .unwrap();
    select(&mut ws, "outer");
    ws.toggle_lock(wing);
    assert_eq!(ws.selected_id(), None);
    select(&mut ws, "outer");
    assert_eq!(ws.selected_id(), None);
    click(&mut ws, Zoom::default(), (22.5, 25.5));
    assert_eq!(ws.selected_id(), Some("back"));
    ws.render_layers(&mut pixels).unwrap();
    assert_eq!(pixels, before[..64 * 64 * 4]);
    ws.toggle_hidden(wing);
    ws.toggle_lock(wing);
    ws.render_layers(&mut pixels).unwrap();
    assert_eq!(&pixels[pixel..pixel + 4], &[0, 255, 0, 255]);
    click(&mut ws, Zoom::default(), (22.5, 25.5));
    assert_eq!(ws.selected_id(), Some("back"));
    select(&mut ws, "outer");
    assert_eq!(ws.selected_id(), Some("back"));
    ws.toggle_hidden(wing);
    ws.render_layers(&mut pixels).unwrap();
    assert_eq!(pixels, before[..64 * 64 * 4]);
    click(&mut ws, Zoom::default(), (22.5, 25.5));
    assert_eq!(ws.selected_id(), Some("outer"));
    let mut after = Vec::new();
    write_frames(&graph, &mut after).unwrap();
    assert_eq!(before, after);
}

const ARM_SCENE: &[u8] = br#"{
    "version":3,"canvas":{"width":72,"height":72},"duration":2,"fps":2,
    "nodes":[
        {"id":"arm","parent":null,"order":0,
         "arm":{"shoulder":[8,24],"lengths":[20,20],"bend":"clockwise"},
         "motion":{"x":[[0,48,"hold"]],"y":[[0,24,"hold"]]}},
        {"id":"sleeve","parent":"arm","order":0,
         "shape":{"geometry":{"kind":"path","commands":[
             {"op":"move_to","to":[0,-4]},
             {"op":"line_to","to":[20,-4]},
             {"op":"line_to","to":[20,4]},
             {"op":"line_to","to":[0,4]},
             {"op":"close"}
         ]},"fill":[199,54,17,255]},
         "deform":{"anchors":["upper","forearm","forearm","upper"]}}
    ]
}"#;

fn moved_target(graph: &Graph) -> Workspace<'_> {
    let mut ws = Workspace::new(graph).unwrap();
    ws.seek_frame(2);
    select(&mut ws, "arm");
    // Move the target from right of the shoulder to directly below it.
    assert!(ws.edit_value(Property::Y, "64").unwrap());
    assert!(ws.edit_value(Property::X, "8").unwrap());
    ws
}

#[test]
fn picking_follows_the_sleeve_after_moving_the_target() {
    let graph = Graph::parse(ARM_SCENE).unwrap();
    let mut ws = moved_target(&graph);
    click(&mut ws, Zoom::default(), (8.5, 44.5));
    assert_eq!(ws.selected_id(), Some("sleeve"));
    click(&mut ws, Zoom::default(), (28.5, 24.5));
    assert_eq!(ws.selected_id(), None);
}

#[test]
fn leaf_and_subtree_bounds_follow_the_sleeve_after_moving_the_target() {
    let graph = Graph::parse(ARM_SCENE).unwrap();
    let mut ws = moved_target(&graph);
    let moved_bounds = Some([4., 24., 8., 40.]);
    assert_eq!(ws.selection_bounds().unwrap(), moved_bounds);
    select(&mut ws, "sleeve");
    assert_eq!(ws.selection_bounds().unwrap(), moved_bounds);
    ws.toggle_comparison().unwrap();
    assert_eq!(ws.selection_bounds().unwrap(), Some([8., 20., 40., 8.]));
}

#[test]
fn edited_sleeve_in_editor_bitmap_matches_export() {
    let graph = Graph::parse(ARM_SCENE).unwrap();
    let mut ws = moved_target(&graph);
    let mut pixels = vec![0; 72 * 72 * 4];
    ws.copy_frame(&mut pixels).unwrap();
    let pixel = |x: usize, y: usize| {
        let offset = 4 * (y * 72 + x);
        &pixels[offset..offset + 4]
    };
    assert_eq!(pixel(8, 44), &[199, 54, 17, 255]);
    assert_eq!(pixel(28, 24), &[0; 4]);
    let mut exported = Vec::new();
    write_frames(ws.committed_graph(), &mut exported).unwrap();
    let frame = ws.preview.frame() as usize;
    assert!(pixels == exported[frame * pixels.len()..(frame + 1) * pixels.len()]);
    assert!(graph.adjustment_bytes().is_none());
}

#[test]
fn authored_editor_raster_api_still_renders_picks_and_bounds_static_geometry() {
    let graph = Graph::parse(SCENE).unwrap();
    let scene = graph.sample(0.).unwrap();
    let mut exported = Vec::new();
    write_frames(&graph, &mut exported).unwrap();
    let mut pixels = vec![0; 64 * 64 * 4];
    editor::render(
        graph.canvas(),
        &mut pixels,
        scene.iter().map(|&e| (e, true)),
    )
    .unwrap();
    assert!(pixels == exported[..pixels.len()]);

    let parent = |row| match row {
        2 => Some(1),
        3..=5 | 7 => Some(2),
        6 => Some(5),
        _ => None,
    };
    let hit = editor::pick(&scene, (26.5, 25.5), |_| true, parent).unwrap();
    assert_eq!(hit.map(|row| scene[row].node.id()), Some("rim"));
    assert_eq!(
        editor::bounds(graph.canvas(), [(scene[0], true)]).unwrap(),
        Some([0., 0., 32., 48.])
    );
}
