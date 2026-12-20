#![cfg(feature = "persistence")]

use serde_json::{Value, json};
use trazempo_pose::graph::{AdjustmentProperty, ArtStyle, Graph, GraphError, PaintRole, StylePreset};

const ROLES: [(&str, PaintRole); 8] = [
    ("skin", PaintRole::Skin),
    ("hair", PaintRole::Hair),
    ("cloth", PaintRole::Cloth),
    ("metal", PaintRole::Metal),
    ("detail", PaintRole::Detail),
    ("ground", PaintRole::Ground),
    ("prop", PaintRole::Prop),
    ("background", PaintRole::Background),
];

const ANIME: ArtStyle = ArtStyle { preset: StylePreset::Anime, texture: false };
const CARTOON: ArtStyle = ArtStyle { preset: StylePreset::Cartoon, texture: false };
const MINIMAL: ArtStyle = ArtStyle { preset: StylePreset::Minimal, texture: true };

fn shape() -> Value {
    json!({"geometry":{"kind":"rect","origin":[0,0],"size":[3,5]},"fill":[70,80,90,255]})
}

fn legacy_document() -> Value {
    json!({"version":3,"canvas":{"width":320,"height":200},"duration":2,"fps":24,"nodes":[
        {"id":"root","parent":null,"order":0,"motion":{"x":[[0,2,"linear"],[1,12,"hold"]]}},
        {"id":"source","parent":"root","order":5,"shape":shape(),
            "motion":{"opacity":[[0,1,"linear"],[1,0.5,"hold"]]}},
        {"id":"branch","parent":null,"order":-1},
        {"id":"link","parent":"branch","order":0,"visual_link":"source","shape":shape()},
        {"id":"child","parent":"link","order":0,"shape":shape()},
        {"id":"plain","parent":null,"order":1,"shape":shape()}
    ]})
}

fn styled_document() -> Value {
    let mut doc = legacy_document();
    doc["nodes"][0]["style"] = json!({"preset":"anime"});
    doc["nodes"][1]["paint_role"] = json!("cloth");
    doc["nodes"][2]["style"] = json!({"preset":"minimal","texture":true});
    doc
}

fn parse(doc: &Value) -> Result<Graph, GraphError> {
    Graph::parse(doc.to_string().as_bytes())
}

#[test]
fn graph_v3_accepts_all_wire_values_and_optional_fields() {
    parse(&styled_document()).unwrap();
    for (keyword, role) in ROLES {
        let mut doc = legacy_document();
        doc["nodes"][1]["paint_role"] = json!(keyword);
        doc["nodes"][1]["style"] = json!({"preset":"cartoon","texture":false});
        let graph = parse(&doc).unwrap_or_else(|err| panic!("role {keyword}: {err:?}"));
        let node = graph.node("source").unwrap();
        assert_eq!(node.paint_role(), Some(role));
        assert_eq!(node.style(), Some(CARTOON));
    }
}

fn assert_data_error(result: Result<Graph, GraphError>) {
    let error = result.unwrap_err();
    assert_eq!(error.to_string(), "invalid JSON in graph.json");
    let GraphError::Json(source) = error else {
        panic!("expected JSON error, got {error:?}");
    };
    assert!(source.is_data(), "{source}");
}

#[test]
fn invalid_style_and_role_wire_values_are_rejected() {
    for value in [
        Value::Null,
        json!(["cartoon", true]),
        json!("anime"),
        json!({}),
        json!({"preset":null}),
        json!({"preset":2}),
        json!({"preset":{"anime":null}}),
        json!({"preset":"Anime"}),
        json!({"preset":"oil"}),
        json!({"preset":"minimal","texture":null}),
        json!({"preset":"anime","texture":1}),
        json!({"preset":"cartoon","texture":"false"}),
        json!({"preset":"anime","texturre":true}),
    ] {
        let mut doc = legacy_document();
        doc["nodes"][0]["style"] = value;
        assert_data_error(parse(&doc));
    }
    for value in [
        Value::Null,
        json!(true),
        json!(["skin"]),
        json!({"skin":null}),
        json!("Skin"),
        json!("stone"),
    ] {
        let mut doc = legacy_document();
        doc["nodes"][1]["paint_role"] = value;
        assert_data_error(parse(&doc));
    }
    let doc = legacy_document().to_string();
    for fields in [
        r#""style":{"preset":"anime","preset":"cartoon"},"#,
        r#""style":{"preset":"anime","texture":false,"texture":true},"#,
        r#""style":{"preset":"anime"},"style":{"preset":"anime"},"#,
        r#""paint_role":"hair","paint_role":"skin","#,
    ] {
        let duplicate = doc.replacen(
            r#""id":"source","#,
            &format!(r#""id":"source",{fields}"#),
            1,
        );
        assert_ne!(duplicate, doc);
        assert_data_error(Graph::parse(duplicate.as_bytes()));
    }
}

#[test]
fn paint_role_requires_a_shape_even_if_a_visual_source_is_painted() {
    let mut doc = legacy_document();
    doc["nodes"][3].as_object_mut().unwrap().remove("shape");
    for (index, id) in [(0, "root"), (3, "link")] {
        let mut doc = doc.clone();
        doc["nodes"][index]["paint_role"] = json!("cloth");
        let GraphError::Invalid(message) = parse(&doc).unwrap_err() else {
            panic!("expected a validation error for {id}");
        };
        assert_eq!(message, format!("node '{id}' paint_role requires a shape"));
    }
}

#[test]
fn style_follows_ancestry_and_link_source_but_roles_are_local() {
    let graph = parse(&styled_document()).unwrap();
    for id in ["root", "source", "link", "child"] {
        assert_eq!(graph.effective_style(id), Some(ANIME), "{id}");
    }
    assert_eq!(graph.effective_style("branch"), Some(MINIMAL));
    for id in ["plain", "Source", "absent"] {
        assert_eq!(graph.effective_style(id), None, "{id}");
    }
    assert_eq!(graph.node("root").unwrap().style(), Some(ANIME));
    assert_eq!(graph.node("source").unwrap().style(), None);
    assert_eq!(graph.node("source").unwrap().paint_role(), Some(PaintRole::Cloth));
    assert_eq!(graph.node("link").unwrap().paint_role(), None);

    let mut doc = styled_document();
    doc["nodes"][3]["style"] = json!({"preset":"cartoon","texture":false});
    doc["nodes"][3]["paint_role"] = json!("hair");
    let graph = parse(&doc).unwrap();
    assert_eq!(graph.node("link").unwrap().paint_role(), Some(PaintRole::Hair));
    assert_eq!(graph.effective_style("source"), Some(ANIME));
    assert_eq!(graph.effective_style("link"), Some(CARTOON));
    assert_eq!(graph.effective_style("child"), Some(CARTOON));
}

#[test]
fn edits_replace_or_clear_styles_without_mutating_the_receiver() {
    let base = parse(&styled_document()).unwrap();
    let source = base.with_style("source", Some(CARTOON)).unwrap();
    let linked = source.with_style("link", Some(MINIMAL)).unwrap();
    let cleared = linked.with_style("link", None).unwrap();
    assert_eq!(linked.node("link").unwrap().style(), Some(MINIMAL));
    assert_eq!(linked.effective_style("child"), Some(MINIMAL));
    assert_eq!(cleared.node("link").unwrap().style(), None);
    assert_eq!(cleared.effective_style("child"), Some(CARTOON));
    let inherited = cleared.with_style("source", None).unwrap();
    assert_eq!(inherited.effective_style("child"), Some(ANIME));
    let unstyled = inherited.with_style("root", None).unwrap();
    assert_eq!(unstyled.effective_style("source"), None);
    assert_eq!(unstyled.node("source").unwrap().paint_role(), Some(PaintRole::Cloth));
    assert_eq!(base.effective_style("child"), Some(ANIME));
    assert_eq!(base.node("source").unwrap().style(), None);

    let no_op = base.with_style("root", Some(ANIME)).unwrap();
    assert!(no_op.shares_sampling_state(&base));
    let error = base.with_style("missing", Some(CARTOON)).unwrap_err();
    assert!(matches!(error, GraphError::Invalid(_)));
    assert_eq!(error.to_string(), "graph edit targets missing node 'missing'");
    assert_eq!(base.node("root").unwrap().style(), Some(ANIME));
    assert_eq!(base.adjustment_bytes(), None);
}

#[test]
fn a_cycle_combining_ancestry_and_links_terminates_and_can_take_an_override() {
    let mut doc = styled_document();
    doc["nodes"][1]["parent"] = json!("link");
    let graph = parse(&doc).unwrap();
    for id in ["source", "link", "child"] {
        assert_eq!(graph.effective_style(id), None, "{id}");
    }
    let edited = graph.with_style("source", Some(CARTOON)).unwrap();
    for id in ["source", "link", "child"] {
        assert_eq!(edited.effective_style(id), Some(CARTOON), "{id}");
    }
}

#[test]
fn style_leaves_draw_order_visual_links_samples_and_adjustments_intact() {
    let base = parse(&legacy_document()).unwrap();
    for node in base.draw_order() {
        assert_eq!(node.style(), None);
        assert_eq!(node.paint_role(), None);
        assert_eq!(base.effective_style(node.id()), None);
    }
    let adjusted = base.with_adjustment_key("source", AdjustmentProperty::X, 0.5, 4.).unwrap();
    let wire = parse(&styled_document()).unwrap();
    let styled = wire.with_adjustments(adjusted.adjustment_bytes()).unwrap();
    let edited = styled.with_style("root", Some(CARTOON)).unwrap();
    for graph in [&adjusted, &styled, &edited] {
        assert_eq!(graph.adjustment_bytes(), adjusted.adjustment_bytes());
        assert_eq!(graph.node("link").unwrap().visual_link(), Some("source"));
        assert_eq!(graph.draw_order().map(|n| n.id()).collect::<Vec<_>>(),
            ["branch", "link", "child", "root", "source", "plain"]);
    }
    for seconds in [0., 0.5, 1., 2.] {
        let reference = adjusted.sample(seconds).unwrap();
        for graph in [&styled, &edited] {
            let frame = graph.sample(seconds).unwrap();
            assert_eq!(frame.len(), reference.len());
            for (before, after) in reference.iter().zip(&frame) {
                let id = before.node.id();
                assert_eq!(after.node.id(), id);
                assert_eq!(after.depth, before.depth);
                assert_eq!(after.local_transform, before.local_transform);
                assert_eq!(after.world_transform, before.world_transform);
                assert_eq!(after.local_opacity, before.local_opacity);
                assert_eq!(after.world_opacity, before.world_opacity);
                assert_eq!(graph.sample_shape(id, seconds).unwrap(), adjusted.sample_shape(id, seconds).unwrap());
            }
        }
    }
}
