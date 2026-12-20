use super::{Direction, Facing, Graph, Node, Transform};

#[derive(Clone, Copy, PartialEq)]
enum View {
    Profile,
    Quarter,
    Front,
}

fn turn_view(facing: &Facing, seconds: f64) -> Option<(View, f64, bool)> {
    let count = facing.turns.partition_point(|turn| turn.start <= seconds);
    let turn = facing.turns.get(count.checked_sub(1)?)?;
    let cut = |fraction| turn.start + turn.duration * fraction;
    if seconds < cut(0.125) || seconds >= cut(0.875) {
        return None;
    }
    let front = seconds >= cut(0.375) && seconds < cut(0.625);
    let left = (facing.initial == Direction::Left) ^ ((count - 1) % 2 == 1) ^ (seconds >= cut(0.5));
    let phase = (seconds - turn.start) / turn.duration;
    Some((
        if front { View::Front } else { View::Quarter },
        phase,
        left,
    ))
}

impl Graph {
    pub(super) fn turn_art(
        &self,
        node: &Node,
        seconds: f64,
        mut local: Transform,
        opacity: f64,
    ) -> (Transform, f64) {
        let is_head = node.id().ends_with("--head");
        let head = if is_head { Some(node.id()) } else { node.parent() };
        let Some(head) = head else { return (local, opacity); };
        let Some(actor) = head.strip_suffix("--head") else {
            return (local, opacity);
        };
        let view = match node.id().strip_prefix(head) {
            Some("-q") => View::Quarter,
            Some("-f") => View::Front,
            _ => View::Profile,
        };
        let Some(facing) = self.node(actor).and_then(Node::facing) else {
            return (local, opacity);
        };
        let active = turn_view(facing, seconds);
        if active.is_none() && view == View::Profile {
            return (local, opacity);
        }
        // Check only the two reserved direct children, never scan descendants.
        // Their descendants inherit the selected branch's opacity and basis.
        if !["q", "f"].into_iter().all(|suffix| {
            self.node(&format!("{head}-{suffix}")).is_some_and(|cel| {
                cel.parent() == Some(head)
                    && cel.shape().is_none()
                    && cel.arm().is_none()
                    && cel.socket().is_none()
                    && cel.visual_link().is_none()
            })
        }) {
            return (local, opacity);
        }
        let Some((selected, phase, left)) = active else {
            return (local, 0.);
        };
        if is_head {
            // Bring authored profile head tilt to a common plane at front.
            // The original transform is preserved outside the swap interval.
            let remaining = ((phase - 0.5).abs() * 8. / 3.).clamp(0., 1.);
            let weight = remaining * remaining * (3. - 2. * remaining);
            let angle = local.yx.atan2(local.xx);
            let (sin, cos) = (angle * (weight - 1.)).sin_cos();
            local = local.compose(Transform {
                xx: cos,
                xy: -sin,
                yx: sin,
                yy: cos,
                ..Transform::IDENTITY
            });
            local.tx *= weight;
        } else if view != selected {
            return (local, 0.);
        } else if view == View::Front && left {
            // Counter the actor's dominant-profile mirror so asymmetric hair
            // and jewelry don't jump from side to side at the midpoint.
            local = local.compose(Transform::REFLECT_X);
        }
        // Installed alternate groups default to hidden so removing the facing
        // track also restores the unmodified profile on a plain graph.
        if !is_head && view == selected && opacity == 0. {
            return (local, 1.);
        }
        (local, opacity)
    }
}

#[cfg(test)]
mod tests {
    use super::super::Graph;
    use crate::Point;
    use serde_json::json;

    fn portrait(initial: &str, schedule: bool, cels: bool) -> Graph {
        let mut actor = json!({"id":"cast","parent":null,"order":0});
        if schedule {
            actor["facing"] = json!({"initial":initial,"turns":[
                {"start":1,"duration":2,"support":"near"},
                {"start":4,"duration":2,"support":"far"},
                {"start":6,"duration":2,"support":"near"}
            ]});
        }
        let mut nodes = vec![actor, json!({"id":"cast--head","parent":"cast","order":0,
            "motion":{"rotation":[[0,15,"hold"]],"x":[[0,4,"hold"]]}})];
        for (branch, opacity) in [("profile", 0.5), ("cast--head-q", 0.75), ("cast--head-f", 0.9)] {
            let opacity = if !schedule && branch != "profile" { 0. } else { opacity };
            if !cels && branch != "profile" {
                continue;
            }
            nodes.extend([
                json!({"id":branch,"parent":"cast--head","order":0,
                    "motion":{"opacity":[[0,opacity,"hold"]]}}),
                json!({"id":format!("{branch}-ink"),"parent":branch,"order":0,
                    "shape":{"geometry":{"kind":"rect","origin":[0,0],"size":[2,1]},"fill":[0,0,0,255]}}),
            ]);
        }
        Graph::parse(json!({"version":3,"duration":9,"fps":24,
            "canvas":{"width":200,"height":200},"nodes":nodes}).to_string().as_bytes()).unwrap()
    }

    #[test]
    fn cels_are_exclusive_through_seeks_pauses_and_adjacent_turns() {
        for initial in ["left", "right"] {
            let graph = portrait(initial, true, true);
            for (seconds, visible, opacity) in [
                (7.75, "profile-ink", 0.5),
                (1.25, "cast--head-q-ink", 0.75),
                (2.249, "cast--head-f-ink", 0.9),
                (3.5, "profile-ink", 0.5),
                (0.5, "profile-ink", 0.5),
                (2.25, "cast--head-q-ink", 0.75),
                (1.75, "cast--head-f-ink", 0.9),
                (1.249, "profile-ink", 0.5),
                (6., "profile-ink", 0.5),
                (6.25, "cast--head-q-ink", 0.75),
                (5., "cast--head-f-ink", 0.9),
                (2.75, "profile-ink", 0.5),
            ] {
                let frame = graph.sample(seconds).unwrap();
                let paint: Vec<_> = frame.iter().filter(|n| n.node.shape().is_some() && n.world_opacity > 0.)
                    .map(|n| (n.node.id(), n.world_opacity)).collect();
                assert_eq!(paint, [(visible, opacity)], "{initial} at {seconds}");
                assert_eq!(graph.sample(seconds).unwrap(), frame);
            }
            let art_point = |time, id| graph.sample(time).unwrap().iter().find(|n| n.node.id() == id)
                .unwrap().world_transform.map_point(Point(3., -5.));
            let front = "cast--head-f-ink";
            let a = art_point(2. - 1e-10, front);
            let b = art_point(2. + 1e-10, front);
            assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6, "{a:?} != {b:?}");
            let quarter_basis = |seconds| {
                let frame = graph.sample(seconds).unwrap();
                frame.iter().find(|n| n.node.id() == "cast--head-q-ink").unwrap().world_transform
            };
            assert_ne!(quarter_basis(1.5).reverses_handedness(), quarter_basis(2.5).reverses_handedness());
        }
    }

    #[test]
    fn old_group_names_do_not_reserve_or_hide_paint() {
        let graph = portrait("right", true, true).with_facing("cast", None).unwrap();
        let s = graph.sample(2.).unwrap();
        let ink: Vec<_> = s.iter().filter(|n| n.node.shape().is_some()).map(|n| n.world_opacity).collect();
        assert_eq!(ink, [0.9, 0.75, 0.5]);
    }

    #[test]
    fn graph_without_facing_or_without_cels_keeps_its_profile() {
        for (schedule, cels) in [(false, true), (true, false)] {
            let graph = portrait("right", schedule, cels);
            let frame = graph.sample(2.).unwrap();
            let paint: Vec<_> = frame.iter().filter(|n| n.node.shape().is_some() && n.world_opacity > 0.)
                .map(|n| (n.node.id(), n.world_opacity)).collect();
            assert_eq!(paint, [("profile-ink", 0.5)]);
        }
    }
}
