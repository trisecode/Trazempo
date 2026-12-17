use std::{error::Error, fs::File, io::Write, path::Path};
use trazempo_pose::{
    Point,
    graph::{Graph, GraphError},
};
use trazempo_viewer::graph_stage::GraphStage;

const WIDTH: usize = 100;

fn scene(nodes: &str) -> String {
    format!(
        r#"{{"version":3,"canvas":{{"width":{WIDTH},"height":48}},"duration":2,"fps":24,"nodes":[{nodes}]}}"#
    )
}

fn drawable(geometry: &str, paints: &str) -> String {
    scene(&format!(
        r#"{{"id":"label","parent":null,"order":0,"shape":{{"geometry":{geometry}{paints}}}}}"#
    ))
}

const WHITE: &str = r#", "fill":[255,255,255,255]"#;

fn text_graph(text: &str, align: &str, origin: [i32; 2]) -> Graph {
    let graph = drawable(
        &format!(
            r#"{{"kind":"text","text":"{text}","origin":{origin:?},"size":24,"align":"{align}"}}"#
        ),
        WHITE,
    );
    Graph::parse(graph.as_bytes()).unwrap()
}

fn pixel(rgba: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let start = (y * width + x) * 4;
    rgba[start..start + 4].try_into().unwrap()
}

fn bounds(rgba: &[u8]) -> Option<[usize; 4]> {
    let mut result = None;
    for (index, rgba) in rgba.chunks_exact(4).enumerate() {
        if rgba[3] != 0 {
            let (x, y) = (index % WIDTH, index / WIDTH);
            let [left, top, right, bottom]: [usize; 4] = result.unwrap_or([x, y, x + 1, y + 1]);
            result = Some([left.min(x), top.min(y), right.max(x + 1), bottom.max(y + 1)]);
        }
    }
    result
}

#[test]
fn text_schema_is_bounded_and_rejects_unrenderable_input() {
    let parse = |text: &str, size: f64, origin: &str, alignment: &str, paints: &str| {
        Graph::parse(
            drawable(
                &format!(
                    r#"{{"kind":"text","text":"{text}","size":{size},"origin":{origin}{alignment}}}"#
                ),
                paints,
            )
            .as_bytes(),
        )
    };
    let left = r#", "align":"left""#;
    let origin = "[0,0]";
    let supported =
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 ÁÉÍÓÚÜÑáéíóúüñ.,:-/+%!?¡¿";
    assert!(parse(supported, 0.001, "[-10000,10000]", left, WHITE).is_ok());
    assert!(parse(&"A".repeat(128), 10000., origin, left, WHITE).is_ok());
    for (text, size, origin, align, paints, error) in [
        (
            "",
            24.,
            origin,
            left,
            WHITE,
            "text must contain 1–128 characters and at least one visible glyph",
        ),
        (
            "   ",
            24.,
            origin,
            left,
            WHITE,
            "text must contain 1–128 characters and at least one visible glyph",
        ),
        (
            &"A".repeat(129),
            24.,
            origin,
            left,
            WHITE,
            "text must contain 1–128 characters and at least one visible glyph",
        ),
        (
            "A😀",
            24.,
            origin,
            left,
            WHITE,
            "text contains an unsupported glyph",
        ),
        (
            r"A\u0301",
            24.,
            origin,
            left,
            WHITE,
            "text contains an unsupported glyph",
        ),
        (
            r"A\nB",
            24.,
            origin,
            left,
            WHITE,
            "text contains an unsupported glyph",
        ),
        (
            "A",
            0.0009,
            origin,
            left,
            WHITE,
            "text size must be in [0.001, 10000]",
        ),
        (
            "A",
            10001.,
            origin,
            left,
            WHITE,
            "text size must be in [0.001, 10000]",
        ),
        (
            "A",
            24.,
            "[0,-10001]",
            left,
            WHITE,
            "shape coordinates must be within ±10000",
        ),
        ("A", 24., origin, left, "", "shape requires fill or stroke"),
        ("A", 24., origin, "", WHITE, "missing field `align`"),
        (
            "A",
            24.,
            origin,
            r#", "align":"middle""#,
            WHITE,
            "unknown variant `middle`, expected one of `left`, `center`, `right`",
        ),
    ] {
        let rejection = parse(text, size, origin, align, paints).unwrap_err();
        assert!(matches!(rejection, GraphError::Json(_)));
        assert_eq!(rejection.to_string(), "invalid JSON in graph.json");
        let detail = rejection.source().unwrap().to_string();
        assert_eq!(detail.split(" at line ").next(), Some(error));
    }
}

#[test]
fn alignment_uses_measured_advance_and_baseline() {
    for (align, left, right) in [("left", 48, 92), ("center", 26, 70), ("right", 4, 48)] {
        let graph = text_graph("I A", align, [48, 34]);
        let mut stage = GraphStage::new(&graph).unwrap();
        let rgba = stage.render(0.).unwrap();
        assert_eq!(bounds(rgba), Some([left, 10, right, 34]), "{align}");
        assert_eq!(pixel(rgba, WIDTH, left + 4, 32), [255; 4]);
        for x in left + 8..left + 24 {
            assert_eq!(pixel(rgba, WIDTH, x, 32), [0; 4], "{align}, x={x}");
        }
    }
    // Spaces count toward alignment even at the ends; they emit no ink.
    let graph = text_graph(" A ", "left", [20, 34]);
    assert_eq!(
        bounds(GraphStage::new(&graph).unwrap().render(0.).unwrap()),
        Some([32, 10, 52, 34])
    );
    let graph = text_graph(" A ", "right", [56, 34]);
    assert_eq!(
        bounds(GraphStage::new(&graph).unwrap().render(0.).unwrap()),
        Some([24, 10, 44, 34])
    );
}

#[test]
fn spanish_diacritics_add_ink_without_changing_base_glyph_or_advance() {
    for (base, marked, lower) in [
        ("AA", "ÁA", "áa"),
        ("EA", "ÉA", "éa"),
        ("IA", "ÍA", "ía"),
        ("OA", "ÓA", "óa"),
        ("UA", "ÚA", "úa"),
        ("UA", "ÜA", "üa"),
        ("NA", "ÑA", "ña"),
    ] {
        let [plain, accented, lowercase] =
            [base, marked, lower].map(|text| text_graph(text, "center", [48, 40]));
        let bodies = |graph: &Graph| {
            graph
                .node("label")
                .unwrap()
                .shape()
                .unwrap()
                .geometry()
                .text_outlines()
                .unwrap()
                .map(|contour| contour.collect::<Vec<_>>())
                .filter(|contour| contour.iter().all(|Point(_, y)| *y >= 16.))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            bodies(&plain),
            bodies(&accented),
            "{marked} preserves base and advance"
        );
        let render = |graph: &Graph| GraphStage::new(graph).unwrap().render(0.).unwrap().to_vec();
        let (plain, accented) = (render(&plain), render(&accented));
        let cap_start = 16 * WIDTH * 4;
        // Skia can round an antialiased edge by one level when path bounds change.
        assert!(
            plain[cap_start..]
                .iter()
                .zip(&accented[cap_start..])
                .all(|(&a, &b)| a.abs_diff(b) <= 1),
            "{marked}"
        );
        assert!(
            plain[..cap_start].iter().all(|&channel| channel == 0),
            "{base}"
        );
        assert!(
            accented[..cap_start].iter().any(|&channel| channel != 0),
            "{marked}"
        );
        assert!(
            render(&lowercase) == accented,
            "{lower} uses the same outlines"
        );
        // Same advance for these bases: the diaeresis has a gap where the tilde crosses.
        if marked == "ÜA" || marked == "ÑA" {
            assert_eq!(pixel(&accented, WIDTH, 36, 9)[3] != 0, marked == "ÑA");
        }
    }
}

#[test]
fn text_composites_fill_and_stroke_with_animated_parent_motion() {
    let graph = Graph::parse(scene(r#"
        {"id":"parent","parent":null,"order":0,"motion":{"x":[[0,12,"linear"],[1,32,"hold"]],"y":[[0,32,"hold"]],"opacity":[[0,0,"linear"],[1,1,"hold"]]}},
        {"id":"title","parent":"parent","order":0,"shape":{"geometry":{"kind":"text","text":"O","origin":[0,0],"size":24,"align":"left"},"fill":[20,200,220,255],"stroke":{"color":[240,30,50,255],"width":2}}}
    "#).as_bytes()).unwrap();
    let mut stage = GraphStage::new(&graph).unwrap();
    assert_eq!(bounds(stage.render(0.).unwrap()), None);
    let mid = stage.render(1.).unwrap();
    let alpha = pixel(mid, WIDTH, 25, 20)[3];
    assert!((127..=128).contains(&alpha));
    assert_eq!(pixel(mid, WIDTH, 15, 20), [0; 4]);
    let end = stage.render(2.).unwrap();
    assert_eq!(pixel(end, WIDTH, 32, 20), [240, 30, 50, 255]);
    assert_eq!(pixel(end, WIDTH, 35, 20), [20, 200, 220, 255]);
    assert_eq!(pixel(end, WIDTH, 42, 20), [0; 4], "counter stays open");
    assert_eq!(pixel(end, WIDTH, 25, 20), [0; 4], "title moved");
}

#[test]
fn ordinary_paths_still_use_nonzero_winding_after_text() {
    let graph = Graph::parse(scene(r#"
        {"id":"text","parent":null,"order":0,"shape":{"geometry":{"kind":"text","text":"O","origin":[8,30],"size":24,"align":"left"},"fill":[255,255,255,255]}},
        {"id":"path","parent":null,"order":1,"shape":{"geometry":{"kind":"path","commands":[
            {"op":"move_to","to":[50,8]},{"op":"line_to","to":[80,8]},{"op":"line_to","to":[80,32]},{"op":"line_to","to":[50,32]},{"op":"close"},
            {"op":"move_to","to":[60,16]},{"op":"line_to","to":[70,16]},{"op":"line_to","to":[70,24]},{"op":"line_to","to":[60,24]},{"op":"close"}
        ]},"fill":[255,255,255,255]}}
    "#).as_bytes()).unwrap();
    let mut stage = GraphStage::new(&graph).unwrap();
    let rgba = stage.render(0.).unwrap();
    assert_eq!(pixel(rgba, WIDTH, 18, 20), [0; 4]);
    assert_eq!(pixel(rgba, WIDTH, 65, 20), [255; 4]);
    assert_eq!(pixel(rgba, WIDTH, 49, 20), [0; 4]);
}

#[test]
#[ignore = "requires the chart.py output and an unused raw RGBA output path in system temp"]
fn previews_authored_chart() {
    let scratch = std::env::temp_dir().canonicalize().unwrap();
    let project = std::env::var_os("TRAZEMPO_CHART_PROJECT").unwrap();
    let project = Path::new(&project).canonicalize().unwrap();
    assert!(project.starts_with(&scratch));
    let graph = Graph::load(&project).unwrap();
    assert_eq!((graph.canvas().width, graph.canvas().height), (1920, 1080));
    assert_eq!((graph.duration(), graph.fps()), (4., 24));

    let output = std::env::var_os("TRAZEMPO_CHART_PREVIEW_RGBA").unwrap();
    let output = Path::new(&output);
    let parent = output.parent().unwrap().canonicalize().unwrap();
    assert!(parent.starts_with(&scratch));
    let mut output = File::create_new(parent.join(output.file_name().unwrap())).unwrap();
    let mut stage = GraphStage::new(&graph).unwrap();
    for frame in [0, 21, 40, 95] {
        let rgba = stage.render(f64::from(frame) / 24.).unwrap();
        let px = |x, y| pixel(rgba, 1920, x, y);
        let title_is_visible =
            (220..440).any(|y| (104..775).any(|x| px(x, y) == [246, 241, 227, 255]));
        assert_eq!(
            title_is_visible,
            frame != 0,
            "title reveal at frame {frame}"
        );
        for ((x, top), color) in [(1032, 569), (1240, 491), (1448, 449), (1656, 362)]
            .into_iter()
            .zip([
                [87, 222, 201, 255],
                [171, 174, 255, 255],
                [245, 215, 108, 255],
                [255, 133, 124, 255],
            ])
        {
            assert_eq!(
                px(x, top + 2) == color,
                frame == 95,
                "bar {x} at frame {frame}"
            );
            assert_ne!(px(x, 783), color, "bars never draw below their baseline");
        }
        let first_bar = [87, 222, 201, 255];
        assert_eq!(
            px(1032, 760) == first_bar,
            frame != 0,
            "first bar starts growing before it reaches full height"
        );
        if frame != 0 {
            assert!(
                (350..360).all(|y| (104..775).all(|x| px(x, y) == [18, 22, 38, 255])),
                "leave breathing room between the first line and the Ñ tilde"
            );
            assert_eq!(px(1032 + 55, 760), first_bar, "width holds during growth");
            assert_ne!(px(1032 + 56, 760), first_bar);
        }
        assert_eq!(
            px(1656, 760) == [255, 133, 124, 255],
            frame >= 40,
            "last bar enters later"
        );
        output.write_all(rgba).unwrap();
    }
}
