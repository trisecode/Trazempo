use std::{fs::File, io::Write, path::Path};
use trazempo_pose::{
    Point,
    graph::{Graph, GraphError},
};
use trazempo_viewer::graph_stage::GraphStage;

fn scene(nodes: &str) -> String {
    format!(
        r#"{{"version":3,"canvas":{{"width":48,"height":40}},"duration":2,"fps":24,"nodes":[{nodes}]}}"#
    )
}

fn shape_scene(shape: &str) -> String {
    scene(&format!(
        r#"{{"id":"mark","parent":null,"order":0,"shape":{shape}}}"#
    ))
}

fn parse(document: &str) -> Graph {
    Graph::parse(document.as_bytes()).unwrap()
}

fn pixel(rgba: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let offset = (y * width + x) * 4;
    rgba[offset..offset + 4].try_into().unwrap()
}

#[test]
fn loads_shapes_at_bounds_and_preserves_shape_less_graphs() {
    let old = parse(&scene(r#"{"id":"mark","parent":null,"order":0}"#));
    assert!(old.node("mark").unwrap().shape().is_none());
    assert_eq!(
        GraphStage::new(&old).unwrap().render(0.).unwrap(),
        &[0; 48 * 40 * 4]
    );
    let line = parse(&shape_scene(
        r#"{"geometry":{"kind":"line","from":[-10000,10000],"to":[10000,-10000]},"stroke":{"color":[0,255,0,255],"width":10000}}"#,
    ));
    assert_eq!(
        line.node("mark")
            .unwrap()
            .shape()
            .unwrap()
            .stroke()
            .unwrap()
            .width,
        10_000.
    );
    parse(&shape_scene(
        r#"{"geometry":{"kind":"rect","origin":[0,0],"size":[0.001,0.001]},"stroke":{"color":[0,0,0,255],"width":0.001}}"#,
    ));
    let commands = [r#"{"op":"move_to","to":[0,0]}"#]
        .into_iter()
        .chain(std::iter::repeat_n(r#"{"op":"line_to","to":[1,1]}"#, 255))
        .collect::<Vec<_>>()
        .join(",");
    parse(&shape_scene(&format!(
        r#"{{"geometry":{{"kind":"path","commands":[{commands}]}},"fill":[255,0,0,255]}}"#
    )));
    let over = format!(
        r#"{{"geometry":{{"kind":"path","commands":[{commands},{{"op":"close"}}]}},"fill":[255,0,0,255]}}"#
    );
    let Err(GraphError::Json(error)) = Graph::parse(shape_scene(&over).as_bytes()) else {
        panic!("257 path commands must be rejected");
    };
    assert!(error.to_string().contains("at most 256 path commands"));
}

#[test]
fn rejects_invalid_geometry_paint_and_path_sequences() {
    for (shape, expected) in [
        ("null", "a JSON object"),
        ("[]", "a JSON object"),
        (
            r#"{"geometry":{"kind":"triangle"},"fill":[0,0,0,255]}"#,
            "unknown variant",
        ),
        (
            r#"{"geometry":{"kind":"line","from":[0,0],"to":[10001,0]},"stroke":{"color":[0,0,0,255],"width":1}}"#,
            "coordinates must be within",
        ),
        (
            r#"{"geometry":{"kind":"rect","origin":[0,0],"size":[0,1]},"fill":[0,0,0,255]}"#,
            "size must be in",
        ),
        (
            r#"{"geometry":{"kind":"ellipse","origin":[0,0],"size":[1,10001]},"fill":[0,0,0,255]}"#,
            "size must be in",
        ),
        (
            r#"{"geometry":{"kind":"ellipse","origin":[0,0],"size":[1,1]}}"#,
            "requires fill or stroke",
        ),
        (
            r#"{"geometry":{"kind":"line","from":[0,0],"to":[1,1]},"fill":[0,0,0,255]}"#,
            "line requires stroke and forbids fill",
        ),
        (
            r#"{"geometry":{"kind":"rect","origin":[0,0],"size":[1,1]},"fill":[256,0,0,0]}"#,
            "expected u8",
        ),
        (
            r#"{"geometry":{"kind":"rect","origin":[0,0],"size":[1,1]},"fill":null}"#,
            "expected an array",
        ),
        (
            r#"{"geometry":{"kind":"rect","origin":[0,0],"size":[1,1]},"stroke":{"color":[0,0,0,255],"width":0}}"#,
            "stroke width must be in",
        ),
        (
            r#"{"geometry":{"kind":"line","from":[0,0],"to":[1,1]},"stroke":{"color":[0,0,0,255],"width":1e-70}}"#,
            "stroke width must be in",
        ),
        (
            r#"{"geometry":{"kind":"rect","origin":[0,0],"size":[1,1]},"fill":[0,0,0,255],"fill":[0,0,0,0]}"#,
            "duplicate field",
        ),
        (
            r#"{"geometry":{"kind":"path","commands":[{"op":"line_to","to":[1,1]}]},"fill":[0,0,0,255]}"#,
            "each path subpath must start with move_to and contain a segment",
        ),
        (
            r#"{"geometry":{"kind":"path","commands":[{"op":"move_to","to":[1,1]},{"op":"close"}]},"fill":[0,0,0,255]}"#,
            "each path subpath must start with move_to and contain a segment",
        ),
        (
            r#"{"geometry":{"kind":"path","commands":[["move_to",[0,0]]]},"fill":[0,0,0,255]}"#,
            "a JSON object",
        ),
    ] {
        let Err(GraphError::Json(error)) = Graph::parse(shape_scene(shape).as_bytes()) else {
            panic!("expected shape decoding error: {shape}");
        };
        assert!(error.to_string().contains(expected), "{shape}: {error}");
    }
}

#[test]
fn rasterizes_each_shape_with_fill_stroke_and_transparent_background() {
    let graph = parse(&scene(
        r#"
        {"id":"line","parent":null,"order":0,"shape":{"geometry":{"kind":"line","from":[4,5],"to":[19,5]},"stroke":{"color":[255,0,0,255],"width":4}}},
        {"id":"oval","parent":null,"order":0,"shape":{"geometry":{"kind":"ellipse","origin":[5,12],"size":[12,8]},"fill":[0,255,0,255],"stroke":{"color":[255,0,0,255],"width":4}}},
        {"id":"rect","parent":null,"order":0,"shape":{"geometry":{"kind":"rect","origin":[4,25],"size":[12,10]},"fill":[0,0,255,255],"stroke":{"color":[255,0,0,255],"width":4}}},
        {"id":"path","parent":null,"order":1,"shape":{"geometry":{"kind":"path","commands":[{"op":"move_to","to":[23,12]},{"op":"quad_to","control":[33,2],"to":[43,12]},{"op":"cubic_to","control1":[47,16],"control2":[47,24],"to":[43,28]},{"op":"line_to","to":[23,28]},{"op":"close"}]},"fill":[255,200,0,255],"stroke":{"color":[255,0,0,255],"width":4}}}
    "#,
    ));
    let mut stage = GraphStage::new(&graph).unwrap();
    let rgba = stage.render(0.).unwrap();
    assert_eq!(rgba.len(), 48 * 40 * 4);
    for (x, y, color) in [
        (0, 0, [0; 4]),
        (12, 5, [255, 0, 0, 255]),
        (11, 16, [0, 255, 0, 255]),
        (11, 12, [255, 0, 0, 255]),
        (10, 30, [0, 0, 255, 255]),
        (4, 30, [255, 0, 0, 255]),
        (32, 7, [255, 0, 0, 255]),
        (45, 20, [255, 0, 0, 255]),
        (23, 21, [255, 0, 0, 255]),
        (33, 28, [255, 0, 0, 255]),
        (35, 19, [255, 200, 0, 255]),
        (21, 8, [0; 4]),
    ] {
        assert_eq!(pixel(rgba, 48, x, y), color, "pixel ({x}, {y})");
    }
}

#[test]
fn isolates_subtree_opacity_and_restores_drawing_state_between_siblings() {
    let graph = parse(&scene(
        r#"
        {"id":"parent","parent":null,"order":0,"motion":{"opacity":[[0,0.5,"hold"],[1,0,"hold"]]},"shape":{"geometry":{"kind":"rect","origin":[2,2],"size":[16,16]},"fill":[255,0,0,255]}},
        {"id":"overlay","parent":"parent","order":0,"shape":{"geometry":{"kind":"rect","origin":[10,2],"size":[16,16]},"fill":[0,255,0,255]}},
        {"id":"nested","parent":"parent","order":1,"motion":{"opacity":[[0,0.5,"hold"]]}},
        {"id":"nested_fill","parent":"nested","order":0,"shape":{"geometry":{"kind":"rect","origin":[3,22],"size":[16,12]},"fill":[0,0,255,255]}},
        {"id":"joint","parent":null,"order":1,"motion":{"x":[[0,15,"hold"]],"y":[[0,10,"hold"]],"rotation":[[0,90,"hold"]],"scale":[[0,2,"hold"]]}},
        {"id":"hand","parent":"joint","order":0,"motion":{"x":[[0,3,"hold"]]},"shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[4,2]},"fill":[255,255,255,255]}},
        {"id":"front","parent":null,"order":2,"shape":{"geometry":{"kind":"rect","origin":[23,8],"size":[8,8]},"fill":[255,255,0,255]}}
    "#,
    ));
    let mut stage = GraphStage::new(&graph).unwrap();
    let initial = stage.render(0.).unwrap().to_vec();
    let px = |x, y| pixel(&initial, 48, x, y);
    let half = px(4, 4)[3];
    assert!((127..=128).contains(&half));
    assert_eq!(px(4, 4), [half, 0, 0, half]);
    assert_eq!(px(13, 4), [0, half, 0, half]);
    assert_eq!(px(21, 4), [0, half, 0, half]);
    let quarter = px(5, 26)[3];
    assert!((63..=64).contains(&quarter));
    assert_eq!(px(5, 26), [0, 0, quarter, quarter]);
    assert_eq!(px(12, 21), [255; 4]);
    assert_eq!(px(24, 10), [255, 255, 0, 255]);

    let end = stage.render(2.).unwrap();
    assert_eq!(pixel(end, 48, 13, 4), [0; 4]);
    assert_eq!(pixel(end, 48, 5, 26), [0; 4]);
    assert_eq!(pixel(end, 48, 12, 21), [255; 4]);
    assert_eq!(pixel(end, 48, 24, 10), [255, 255, 0, 255]);
    assert!(stage.render(f64::NAN).is_err());
    assert_eq!(stage.render(-1.).unwrap(), initial);
}

#[test]
fn stickman_walks_and_waves_from_authored_data() {
    let graph = Graph::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/stickman"))
        .unwrap();
    let mut stage = GraphStage::new(&graph).unwrap();
    let (w, h) = (192, 128);
    assert_eq!(
        (graph.canvas().width, graph.canvas().height),
        (w as u32, h as u32)
    );
    let mut frames = Vec::new();
    let mut poses = Vec::new();
    for seconds in [0., 0.5, 1., 1.5] {
        let sampled = graph.sample(seconds).unwrap();
        let tip = |id, distance| {
            sampled
                .iter()
                .find(|entry| entry.node.id() == id)
                .unwrap()
                .world_transform
                .map_point(Point(0., distance))
        };
        let (body, hand, foot) = (
            tip("actor", 0.),
            tip("wave_forearm", 12.),
            tip("near_shin", 12.),
        );
        let rgba = stage.render(seconds).unwrap();
        for (Point(x, y), color) in [
            (body, [21, 43, 55, 255]),
            (hand, [14, 116, 128, 255]),
            (foot, [21, 43, 55, 255]),
        ] {
            assert_eq!(
                pixel(rgba, w, x.round() as usize, y.round() as usize),
                color,
                "time {seconds}: ({x}, {y})"
            );
        }
        assert_eq!(pixel(rgba, w, 0, 0), [234, 245, 243, 255]);
        poses.push((
            body,
            Point(hand.0 - body.0, hand.1 - body.1),
            Point(foot.0 - body.0, foot.1 - body.1),
        ));
        frames.push(rgba.to_vec());
    }
    assert!(poses.last().unwrap().0.0 - poses.first().unwrap().0.0 > 60.);
    let span_x = |point: fn(&(Point, Point, Point)) -> Point| {
        let min = poses
            .iter()
            .map(|pose| point(pose).0)
            .fold(f64::INFINITY, f64::min);
        let max = poses
            .iter()
            .map(|pose| point(pose).0)
            .fold(f64::NEG_INFINITY, f64::max);
        max - min
    };
    assert!(span_x(|pose| pose.1) > 8., "wave moves relative to torso");
    assert!(
        span_x(|pose| pose.2) > 16.,
        "walking foot moves relative to torso"
    );

    if let Some(path) = std::env::var_os("TRAZEMPO_STICKMAN_CONTACT_RGBA") {
        let path = Path::new(&path);
        let dir = path.parent().unwrap().canonicalize().unwrap();
        assert!(dir.starts_with(std::env::temp_dir().canonicalize().unwrap()));
        let mut file = File::create_new(dir.join(path.file_name().unwrap())).unwrap();
        for y in 0..h {
            for frame in &frames {
                file.write_all(&frame[y * w * 4..(y + 1) * w * 4]).unwrap();
            }
        }
    }
}
