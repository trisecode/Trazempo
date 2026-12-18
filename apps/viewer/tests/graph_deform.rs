use trazempo_pose::graph::{AdjustmentProperty, Graph};
use trazempo_viewer::{
    graph_playback::{write_frames, GraphPreview},
    graph_stage::GraphStage,
};

const SCENE: &[u8] = br#"{
    "version":3,"canvas":{"width":64,"height":64},"duration":2,"fps":1,
    "nodes":[
        {"id":"arm","parent":null,"order":0,
         "arm":{"shoulder":[10,20],"lengths":[15,20],"bend":"clockwise"},
         "motion":{"x":[[0,45,"hold"],[0.5,30,"hold"]],"y":[[0,20,"hold"],[0.5,35,"hold"]]}},
        {"id":"sleeve","parent":"arm","order":0,
         "shape":{"geometry":{"kind":"path","commands":[
             {"op":"move_to","to":[0,-3]},
             {"op":"cubic_to","control1":[-5,-3],"control2":[5,-3],"to":[0,-3]}
         ]},"stroke":{"width":4,"color":[212,63,18,255]}},
         "deform":{"anchors":["upper","forearm","forearm","wrist"],"bend":{
             "angles":[0,180],"commands":[
                 {"op":"move_to","to":[0,-3]},
                 {"op":"cubic_to","control1":[-5,-9],"control2":[5,-9],"to":[0,-3]}
             ]
         }}}
    ]
}"#;

#[test]
fn preview_and_export_rasterize_the_straight_and_bent_sleeve() {
    let graph = Graph::parse(SCENE).unwrap();
    let mut preview = GraphPreview::new(&graph).unwrap();
    let mut exported = Vec::new();
    write_frames(&graph, &mut exported).unwrap();
    let bytes_per_frame = 64 * 64 * 4;
    assert_eq!(exported.len(), 2 * bytes_per_frame);

    // World-space reference paths for a straight arm and a 90-degree bend.
    // The latter blends the elbow's control-point offsets from -3 to -9 at 50%.
    let references = [
        ("[10,17]", "[20,17]", "[30,17]", "[45,17]", (31, 17)),
        ("[13,20]", "[5,29]", "[15,29]", "[30,32]", (29, 31)),
    ];
    for (i, (start, c1, c2, end, (x, y))) in references.into_iter().enumerate() {
        let authored = format!(
            r#"{{"version":3,"canvas":{{"width":64,"height":64}},"duration":1,"fps":1,
                "nodes":[{{"id":"reference","parent":null,"order":0,
                "shape":{{"geometry":{{"kind":"path","commands":[
                    {{"op":"move_to","to":{start}}},
                    {{"op":"cubic_to","control1":{c1},"control2":{c2},"to":{end}}}
                ]}},"stroke":{{"width":4,"color":[212,63,18,255]}}}}}}]}}"#
        );
        let reference = Graph::parse(authored.as_bytes()).unwrap();
        let mut reference_stage = GraphStage::new(&reference).unwrap();
        let expected = reference_stage.render(0.).unwrap();
        let pixel = 4 * (y * 64 + x);
        assert_eq!(&expected[pixel..pixel + 4], &[212, 63, 18, 255]);

        let displayed = preview.render().unwrap();
        let frame = &exported[i * bytes_per_frame..(i + 1) * bytes_per_frame];
        assert!(displayed == frame, "preview and export differ at frame {i}");
        assert!(frame == expected, "wrong sleeve silhouette at frame {i}");
        preview.step(true);
    }
}

#[test]
fn raster_keeps_the_wrist_endpoint_at_the_solved_position_for_an_unreachable_target() {
    let graph = Graph::parse(SCENE)
        .unwrap()
        .with_adjustment_key("arm", AdjustmentProperty::X, 0., 12.)
        .unwrap();
    let mut stage = GraphStage::new(&graph).unwrap();
    let rgba = stage.render(0.).unwrap();
    let pixel = |x: usize| {
        let offset = (17 * 64 + x) * 4;
        &rgba[offset..offset + 4]
    };

    // Shoulder x=10 plus 35 of reach gives wrist x=45, not target x=57.
    // Probe the sleeve's wrist-anchored tip, 3 pixels above the wrist.
    assert_eq!(pixel(45), &[212, 63, 18, 255]);
    assert_eq!(pixel(48), &[0; 4]); // Past the round stroke cap.
    assert_eq!(pixel(57), &[0; 4]);
}
