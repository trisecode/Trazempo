use crate::workspace::Workspace;
use trazempo_pose::graph::Graph;

pub const WIDTH: usize = 96;
pub const HEIGHT: usize = 56;

pub fn scene() -> String {
    let mut nodes = Vec::new();
    let mut node = |id: &str, parent: Option<&str>, fields: &str| {
        let parent = parent.map_or_else(|| "null".to_owned(), |p| format!("\"{p}\""));
        nodes.push(format!(
            r#"{{"id":"{id}","parent":{parent},"order":0{fields}}}"#
        ));
    };

    node("stage", None, "");
    node("courier_extra", Some("stage"), "");
    node("courier_extra--drawing", Some("courier_extra"), "");
    node("courier--stray", Some("stage"), "");
    for (ns, offset, animated) in [
        ("courier", 16, true),
        ("courier_copy", 48, false),
        ("lookalike", 80, false),
    ] {
        node(
            ns,
            Some("stage"),
            &format!(r#","motion":{{"x":[[0,{offset},"hold"]],"y":[[0,32,"hold"]]}}"#),
        );
        let mut child = |id: &str, parent: &str, fields: &str| {
            let parent = if parent.is_empty() {
                ns.to_owned()
            } else {
                format!("{ns}--{parent}")
            };
            node(&format!("{ns}--{id}"), Some(&parent), fields);
        };

        let hip = if animated {
            r#","motion":{"x":[[0,0,"linear"],[0.5,4,"linear"]],"y":[[0,0,"linear"],[0.5,2,"linear"]]}"#
        } else {
            ""
        };
        child("hip", "", hip);
        child("torso", "hip", "");
        child("head", "torso", r#","motion":{"y":[[0,-12,"hold"]]}"#);
        child("face", "head", "");
        child(
            "portrait", "face",
            r#","shape":{"geometry":{"kind":"rect","origin":[-3,-8],"size":[6,8]},"fill":[255,0,0,255]}"#,
        );
        child(
            "coat", "torso",
            r#","shape":{"geometry":{"kind":"rect","origin":[-5,-12],"size":[10,12]},"fill":[0,120,0,255]}"#,
        );
        child(
            "map-pocket", "torso",
            r#","shape":{"geometry":{"kind":"rect","origin":[-2,-8],"size":[4,4]},"fill":[0,0,255,255]}"#,
        );
        child(
            "pocket-stitch", "torso",
            r#","shape":{"geometry":{"kind":"rect","origin":[-1,-8],"size":[2,1]},"fill":[240,240,0,255]}"#,
        );
        for side in ["near", "far"] {
            let mut limb = |id: &str, parent: &str, fields: &str| {
                child(&format!("{side}_{id}"), parent, fields);
            };
            limb("shoulder", "torso", r#","motion":{"y":[[0,-10,"hold"]]}"#);
            let arm = if animated {
                r#","arm":{"shoulder":[0,0],"lengths":[6,6],"bend":"clockwise","joint_limits":[30,175]},"motion":{"x":[[0,1,"linear"],[0.5,9,"linear"]],"y":[[0,9,"hold"]]}"#
            } else {
                r#","arm":{"shoulder":[0,0],"lengths":[6,6],"bend":"clockwise","joint_limits":[30,175]},"motion":{"x":[[0,1,"hold"]],"y":[[0,9,"hold"]]}"#
            };
            limb("arm", &format!("{side}_shoulder"), arm);
            let elbow = if ns == "lookalike" && side == "far" {
                r#","socket":"upper""#
            } else {
                r#","socket":"forearm""#
            };
            limb("elbow", &format!("{side}_arm"), elbow);
            limb("hand", &format!("{side}_arm"), r#","socket":"wrist""#);
            limb("palm", &format!("{side}_hand"), "");
            limb(
                "leg", "hip",
                r#","parent_space_target":true,"arm":{"shoulder":[0,0],"lengths":[8,8],"bend":"counterclockwise","joint_limits":[25,178]},"motion":{"x":[[0,3,"hold"]],"y":[[0,12,"hold"]]}"#,
            );
            limb("root", &format!("{side}_leg"), r#","socket":"upper""#);
            limb("knee", &format!("{side}_leg"), r#","socket":"forearm""#);
            limb("boot", &format!("{side}_leg"), r#","socket":"wrist""#);
            limb("heel", &format!("{side}_boot"), "");
            limb("toe", &format!("{side}_boot"), "");
        }
    }

    // An exact-looking ID is not evidence of membership; ancestry must match.
    format!(
        r#"{{"version":3,"canvas":{{"width":{WIDTH},"height":{HEIGHT}}},"duration":2,"fps":4,"nodes":[{}]}}"#,
        nodes.join(",")
    )
}

pub fn graph() -> Graph {
    Graph::parse(scene().as_bytes()).unwrap()
}

pub fn row(ws: &Workspace<'_>, id: &str) -> usize {
    ws.layers().iter().position(|(name, _)| *name == id).unwrap()
}

pub fn select(ws: &mut Workspace<'_>, id: &str) {
    ws.select_row(row(ws, id));
}

pub fn pixels(ws: &mut Workspace<'_>) -> Vec<u8> {
    let mut pixels = vec![0; WIDTH * HEIGHT * 4];
    ws.copy_frame(&mut pixels).unwrap();
    pixels
}

pub fn pixel(pixels: &[u8], x: usize, y: usize) -> &[u8] {
    &pixels[(y * WIDTH + x) * 4..][..4]
}
