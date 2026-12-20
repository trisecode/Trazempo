use trazempo_pose::graph::Graph;
use trazempo_viewer::graph_stage::GraphStage;

const WIDTH: usize = 112;
const SCENE: &str = r#"{
    "version":3,"canvas":{"width":112,"height":64},"duration":2,"fps":24,
    "nodes":[
        {"id":"actor","parent":null,"order":0,"pivot":[24,23],
         "motion":{"x":[[0,0,"hold"],[0.5,4,"hold"]],"rotation":[[0,0,"hold"],[0.75,90,"hold"]]}$STYLE},
        {"id":"coat","parent":"actor","order":0,"paint_role":"cloth",
         "shape":{"geometry":{"kind":"path","commands":[
                    {"op":"move_to","to":[8,8]},{"op":"line_to","to":[40,8]},
                    {"op":"line_to","to":[40,38]},{"op":"line_to","to":[8,38]},{"op":"close"}]},
                  "fill":[112,88,144,255],"stroke":{"color":[49,39,62,255],"width":6}}},
        {"id":"face","parent":"actor","order":1,"paint_role":"skin",
         "shape":{"geometry":{"kind":"ellipse","origin":[42.5,9.5],"size":[14,26]},
                  "fill":[188,124,91,147]}},
        {"id":"eye","parent":"actor","order":2,"paint_role":"detail",
         "shape":{"geometry":{"kind":"line","from":[48,18],"to":[52,18]},
                  "stroke":{"color":[28,21,34,255],"width":3}}},
        {"id":"sole","parent":"actor","order":3,"paint_role":"ground",
         "shape":{"geometry":{"kind":"rect","origin":[9,46],"size":[15,4]},
                  "fill":[29,22,33,255]}},
        {"id":"another-branch","parent":null,"order":1,
         "motion":{"x":[[0,56,"hold"]]}},
        {"id":"linked-coat","parent":"another-branch","order":0,"visual_link":"coat"$LINK,
         "shape":{"geometry":{"kind":"rect","origin":[8,8],"size":[32,30]},
                  "fill":[112,88,144,255],"stroke":{"color":[49,39,62,255],"width":6}}},
        {"id":"scenery","parent":null,"order":2,"paint_role":"background",
         "shape":{"geometry":{"kind":"rect","origin":[0,52],"size":[112,12]},
                  "fill":[115,95,86,255]}}
    ]
}"#;

fn render(preset: Option<&str>, link_fields: &str, seconds: f64) -> Vec<u8> {
    let style = preset.map_or_else(String::new, |name| {
        format!(r#", "style":{{"preset":"{name}"}}"#)
    });
    let scene = SCENE
        .replace("$STYLE", &style)
        .replace("$LINK", link_fields);
    let graph = Graph::parse(scene.as_bytes()).unwrap();
    GraphStage::new(&graph)
        .unwrap()
        .render(seconds)
        .unwrap()
        .to_vec()
}

fn pixel(frame: &[u8], x: usize, y: usize) -> [u8; 4] {
    let start = 4 * (y * WIDTH + x);
    frame[start..start + 4].try_into().unwrap()
}

fn gray([r, g, b, _]: [u8; 4]) -> i32 {
    (54 * i32::from(r) + 183 * i32::from(g) + 19 * i32::from(b)) / 256
}

#[test]
fn native_presets_have_distinct_value_structure_and_line_weight() {
    let cartoon = render(Some("cartoon"), "", 0.);
    let anime = render(Some("anime"), "", 0.);
    let minimal = render(Some("minimal"), "", 0.);
    let values = |frame: &[u8]| {
        (12..35)
            .map(|y| gray(pixel(frame, 24, y)))
            .collect::<Vec<_>>()
    };
    let (cartoon_values, anime_values, minimal_values) =
        (values(&cartoon), values(&anime), values(&minimal));
    let distinct = |samples: &[i32]| {
        let mut values = samples.to_vec();
        values.sort_unstable();
        values.dedup();
        values.len()
    };
    assert!(distinct(&cartoon_values) > 4, "cartoon needs modeled light");
    assert_eq!(distinct(&anime_values), 2, "anime needs two flat planes");
    assert!(anime_values.windows(2).any(|pair| pair[0] - pair[1] >= 35));
    assert_eq!(distinct(&minimal_values), 1, "minimal needs flat paint");
    assert_ne!(pixel(&minimal, 24, 20), [112, 88, 144, 255]);
    assert!(gray(pixel(&cartoon, 6, 23)) + 30 < gray(pixel(&cartoon, 24, 23)));
    assert_eq!(pixel(&cartoon, 6, 23)[3], 255);
    assert_eq!(pixel(&anime, 6, 23)[3], 0);
    assert_eq!(pixel(&minimal, 6, 23)[3], 0);
}

#[test]
fn paint_tracks_geometry_and_preserves_alpha_features_and_contact() {
    let legacy = render(None, "", 0.);
    for (x, y, rgb) in [
        (6, 23, [49, 39, 62, 255]),
        (24, 20, [112, 88, 144, 255]),
        (50, 18, [28, 21, 34, 255]),
        (12, 49, [29, 22, 33, 255]),
        (12, 50, [0; 4]),
        (0, 52, [115, 95, 86, 255]),
    ] {
        assert_eq!(pixel(&legacy, x, y), rgb);
    }
    for preset in ["cartoon", "anime", "minimal"] {
        let styled = render(Some(preset), "", 0.);
        let moved = render(Some(preset), "", 1.);
        let turned = render(Some(preset), "", 1.5);
        assert_ne!(
            pixel(&styled, 49, 24),
            pixel(&legacy, 49, 24),
            "{preset} skin"
        );
        for y in 8..36 {
            for x in 43..57 {
                assert_eq!(
                    pixel(&styled, x, y)[3],
                    pixel(&legacy, x, y)[3],
                    "{preset} at ({x},{y})"
                );
            }
        }
        assert_eq!(pixel(&styled, 50, 18), pixel(&legacy, 50, 18));
        assert_eq!(pixel(&moved, 54, 18), pixel(&styled, 50, 18));
        assert_eq!(pixel(&moved, 28, 20), pixel(&styled, 24, 20));
        assert_eq!(pixel(&moved, 28, 30), pixel(&styled, 24, 30));
        assert_eq!(pixel(&turned, 30, 23), pixel(&styled, 24, 20));
        assert_eq!(pixel(&turned, 20, 23), pixel(&styled, 24, 30));
        assert_eq!(&styled[46 * WIDTH * 4..], &legacy[46 * WIDTH * 4..]);
        assert!(styled
            .chunks_exact(4)
            .zip(legacy.chunks_exact(4))
            .all(|(new, old)| old[3] != 0 || new[3] == 0));
    }
}

#[test]
fn visual_link_inherits_source_paint_unless_overridden() {
    let legacy = render(None, "", 0.);
    let anime = render(Some("anime"), "", 0.);
    let minimal_link = render(Some("anime"), r#", "style":{"preset":"minimal"}"#, 0.);
    let detail_link = render(Some("anime"), r#", "paint_role":"detail""#, 0.);
    let minimal = render(Some("minimal"), "", 0.);
    for y in [14, 32] {
        assert_ne!(pixel(&anime, 80, y), pixel(&legacy, 80, y));
        assert_eq!(pixel(&anime, 80, y), pixel(&anime, 24, y));
        assert_eq!(pixel(&minimal_link, 80, y), pixel(&minimal, 24, y));
        assert_eq!(pixel(&detail_link, 80, y), pixel(&legacy, 80, y));
    }
}

#[test]
fn cloth_texture_moves_with_the_character_without_touching_ground() {
    for preset in ["cartoon", "anime", "minimal"] {
        let source = SCENE.replace("$LINK", "").replace(
            "$STYLE",
            &format!(r#", "style":{{"preset":"{preset}","texture":true}}"#),
        );
        let g = Graph::parse(source.as_bytes()).unwrap();
        let mut stage = GraphStage::new(&g).unwrap();
        let first = stage.render(0.).unwrap().to_vec();
        let flat = render(Some(preset), "", 0.);
        assert!((12..36).any(|x| pixel(&first, x, 24) != pixel(&flat, x, 24)));
        assert_eq!(first[45 * WIDTH * 4..], flat[45 * WIDTH * 4..]);
        let moved = stage.render(1.).unwrap();
        for x in 12..36 {
            assert_eq!(pixel(&first, x, 24), pixel(moved, x + 4, 24));
        }
        assert_eq!(first, stage.render(0.).unwrap());
    }
}

#[test]
fn sampled_editor_matches_exported_style() {
    let doc = SCENE
        .replace("$LINK", "")
        .replace("$STYLE", r#", "style":{"preset":"anime","texture":true}"#);
    let graph = Graph::parse(doc.as_bytes()).unwrap();
    let mut stage = GraphStage::new(&graph).unwrap();
    for t in [0., 1., 1.5] {
        let expected = stage.render(t).unwrap();
        let mut editor = vec![0; expected.len()];
        trazempo_viewer::graph_stage::editor::render_at(
            &graph,
            t,
            &mut editor,
            graph.sample(t).unwrap().into_iter().map(|n| (n, true)),
        )
        .unwrap();
        assert!(expected == editor, "editor differs at {t}");
    }
}

#[test]
fn a_deforming_sleeve_does_not_slide_through_a_parent_space_weave() {
    let doc = r#"{"version":3,"canvas":{"width":64,"height":64},"duration":2,"fps":1,
      "nodes":[{"id":"arm","parent":null,"order":0,"style":{"preset":"minimal","texture":true},
      "arm":{"shoulder":[16,16],"lengths":[15,20],"bend":"clockwise"},
      "motion":{"x":[[0,51,"hold"],[0.5,16,"hold"]],"y":[[0,16,"hold"],[0.5,51,"hold"]]}},
      {"id":"sleeve","parent":"arm","order":0,"paint_role":"cloth",
      "shape":{"geometry":{"kind":"path","commands":[{"op":"move_to","to":[0,-5]},
      {"op":"line_to","to":[0,-5]},{"op":"line_to","to":[0,5]},
      {"op":"line_to","to":[0,5]},{"op":"close"}]},"fill":[92,52,140,255]},
      "deform":{"anchors":["upper","wrist","wrist","upper"]}}]}"#;
    // Wrist offsets are in the hand frame, not the forearm frame. Check
    // the moving wrist shape against its own untextured silhouette first.
    let wrist = Graph::parse(doc.as_bytes()).unwrap();
    let plain = Graph::parse(doc.replace("true", "false").as_bytes()).unwrap();
    for t in [0., 1.] {
        assert!(
            GraphStage::new(&wrist).unwrap().render(t).unwrap()
                == GraphStage::new(&plain).unwrap().render(t).unwrap()
        );
    }
    // Attach both distal vertices to the rotating bone for a rigid 90° comparison.
    let rigid = doc
        .replace(r#""wrist""#, r#""forearm""#)
        .replace(
            r#""op":"line_to","to":[0,-5]"#,
            r#""op":"line_to","to":[20,-5]"#,
        )
        .replacen(
            r#""op":"line_to","to":[0,5]"#,
            r#""op":"line_to","to":[20,5]"#,
            1,
        );
    let g = Graph::parse(rigid.as_bytes()).unwrap();
    let mut stage = GraphStage::new(&g).unwrap();
    let horizontal = stage.render(0.).unwrap().to_vec();
    let vertical = stage.render(1.).unwrap();
    for x in 18..49 {
        for y in 13..19 {
            let i = 4 * (64 * y + x);
            let j = 4 * (64 * x + 31 - y);
            assert_eq!(horizontal[i + 3], 255);
            assert_eq!(&horizontal[i..i + 4], &vertical[j..j + 4]);
        }
    }
}
