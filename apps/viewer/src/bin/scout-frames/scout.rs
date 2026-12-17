use std::f32::consts::PI;

use crate::Frame;
use skia_safe::{Canvas, Color};
use trazempo_pose::Point;

use super::draw::*;

const INK: u32 = 0x101c30;
const METAL: u32 = 0x748eaa;
const JOINT: u32 = 0x33566b;
const GOLD: u32 = 0xffcb87;
const MINT: u32 = 0x8ff5e2;
const UNIT: f32 = 2.75;
const STRIDE: f32 = 39.;
const FLOOR: f32 = 274.;

pub(super) fn draw(c: &Canvas, t: f32, frame: &Frame) {
    let u = steps(t);
    let gait = (u * PI).sin();
    let bob = 3.7 * gait * gait + 0.85 * (t * 2.8).sin();
    let smile = ease((t - 4.27) / 1.13);
    c.save();
    c.translate((336. + u * STRIDE * UNIT, 874.));
    c.scale((UNIT, UNIT));
    c.translate((-149., -FLOOR));
    // The planted targets are fixed in world space while the pelvis crosses them.
    let far = foot(u, false);
    let near = foot(u, true);
    shadows(c, far, near);
    leg(c, 167., bob, far, false);
    leg(c, 135., bob, near, true);
    c.translate((0., -bob));
    c.rotate(1.2 * gait * (1. - smile), Some((149., 203.).into()));
    free_arm(c, gait);
    torso(c, t);
    head(c, t, smile);
    project_arm(c, frame);
    c.restore();
}

pub(super) fn keyed(c: &Canvas, t: f32, frame: &Frame) {
    leg(c, 167., 0., foot(0., false), false);
    leg(c, 135., 0., foot(0., true), true);
    free_arm(c, 0.);
    torso(c, t);
    head(c, t, 1.);
    project_arm(c, frame);
}

fn steps(t: f32) -> f32 {
    // Six alternating steps with a continuous acceleration and braking ramp.
    const RAMP: f32 = 0.17;
    let q = (t / 4.12).clamp(0., 1.);
    let distance = if q < RAMP {
        q * q / (2. * RAMP)
    } else if q > 1. - RAMP {
        1. - RAMP - (1. - q).powi(2) / (2. * RAMP)
    } else {
        q - 0.5 * RAMP
    };
    6. * distance / (1. - RAMP)
}

#[derive(Clone, Copy)]
struct Foot {
    x: f32,
    lift: f32,
    roll: f32,
}

fn foot(u: f32, near: bool) -> Foot {
    let first_swing = if near { 0. } else { 1. };
    let landing_offset = if near { 14. } else { 17. };
    let swing = ((u - first_swing) / 2.).floor().clamp(0., 2.);
    let start = first_swing + swing * 2.;
    let from = if swing == 0. {
        if near { -13. } else { 13. }
    } else {
        (start - 1.) * STRIDE + landing_offset
    };
    let to = (start + 1.) * STRIDE + landing_offset;
    let progress = (u - start).clamp(0., 1.);
    let lift = (PI * progress).sin().powi(2);
    Foot {
        x: 149. + from + (to - from) * ease(progress) - STRIDE * u,
        lift: 16. * lift,
        roll: -15. * (2. * PI * progress).sin() * lift,
    }
}

fn shadows(c: &Canvas, far: Foot, near: Foot) {
    c.save();
    c.translate((132., FLOOR + 7.));
    c.scale((1., 0.22));
    glow(c, (0., 0.), 76., wash(0x0d1529, 171), wash(0x0d1529, 0));
    c.restore();
    for foot in [far, near] {
        c.save();
        c.translate((foot.x + 3., FLOOR + 1.));
        c.scale((1., 0.20));
        glow(
            c,
            (0., 0.),
            23. + 0.6 * foot.lift,
            wash(0x0a1224, (150. - 6. * foot.lift) as u8),
            wash(0x0a1224, 0),
        );
        c.restore();
    }
}

fn leg(c: &Canvas, hip_x: f32, bob: f32, foot: Foot, near: bool) {
    let hip = (hip_x, 201. - bob);
    let ankle = (foot.x, FLOOR - 12. - foot.lift);
    let dx = ankle.0 - hip.0;
    let dy = ankle.1 - hip.1;
    let length = dx.hypot(dy);
    // Equal-length links put the knee on the forward side of the hip–ankle chord.
    let bend = (38_f32.powi(2) - (0.5 * length).powi(2)).max(0.).sqrt();
    let knee = (
        (hip.0 + ankle.0) * 0.5 + dy * bend / length,
        (hip.1 + ankle.1) * 0.5 - dx * bend / length,
    );
    let edge = if near { 0xb2c6ce } else { 0x798da7 };
    link(c, hip, knee, 13., edge);
    link(c, knee, ankle, 11., edge);
    bolt(c, knee.0, knee.1, 7., if near { GOLD } else { 0x9da1af });
    c.save();
    c.translate(ankle);
    c.rotate(foot.roll, None);
    shell(c, [-13., -8., 33., 20.], 7., near);
    rr(c, [-10., 6., 28., 4.], 1.7, &paint(rgb(0x273951)));
    line(c, (8., 1.), (15., 1.), rgb(edge), 1.2);
    c.restore();
}

fn link(c: &Canvas, from: (f32, f32), to: (f32, f32), width: f32, edge: u32) {
    line(c, from, to, rgb(INK), width + 3.);
    line(c, from, to, rgb(METAL), width);
    line(
        c,
        (from.0 + 1.8, from.1),
        (to.0 + 1.8, to.1),
        rgb(edge),
        width * 0.32,
    );
}

fn shell(c: &Canvas, b: [f32; 4], radius: f32, lit: bool) {
    let [x, y, w, h] = b;
    let colors = if lit {
        [rgb(0xf4eee1), rgb(0xc7dbdc), rgb(0x7998ae)]
    } else {
        [rgb(0xc3c9cf), rgb(0x8fa9ba), rgb(0x596d8e)]
    };
    rr(
        c,
        b,
        radius,
        &linear((x + w * 0.8, y), (x + w * 0.15, y + h), &colors),
    );
    rr(c, b, radius, &stroke(rgb(INK), 2.0));
    rr(
        c,
        [x + 2.1, y + 2.1, w - 4.2, h - 4.2],
        (radius - 2.).max(1.),
        &stroke(wash(0xfff3d5, if lit { 115 } else { 55 }), 0.8),
    );
}

fn bolt(c: &Canvas, x: f32, y: f32, r: f32, accent: u32) {
    dot(c, x, y, r + 1., rgb(INK));
    dot(c, x, y, r, rgb(JOINT));
    c.draw_circle((x, y), r - 1.4, &stroke(wash(0xb1bfc4, 100), 0.65));
    dot(c, x, y, r * 0.37, rgb(accent));
}

fn free_arm(c: &Canvas, gait: f32) {
    c.save();
    c.translate((121., 168.));
    c.rotate(14. - 21. * gait, None);
    link(c, (0., 0.), (-11., 25.), 12., 0x9aa9be);
    c.translate((-11., 25.));
    c.rotate(-18. + 12. * gait, None);
    link(c, (0., 0.), (-8., 24.), 10., 0x93a8be);
    bolt(c, 0., 0., 6.5, 0xa1b3c3);
    shell(c, [-16., 17., 16., 17.], 6.5, false);
    ink(c, "M-12 23v6m5-5v5", wash(0x29435c, 160), 0.85);
    c.restore();
}

fn torso(c: &Canvas, t: f32) {
    link(c, (149., 135.), (149., 167.), 9., 0xb9ccc9);
    for y in [145., 148.] {
        line(c, (144., y), (154., y), rgb(JOINT), 1.5);
    }
    shell(c, [126., 194., 48., 25.], 10., false);
    shell(c, [117., 149., 77., 60.], 15., true);
    ink(
        c,
        "M184 155Q191 159 191 170V192Q190 201 183 204",
        wash(0xffd5a1, 198),
        1.35,
    );
    rr(c, [130., 162., 50., 29.], 8., &paint(rgb(0x1b3046)));
    rr(
        c,
        [132., 164., 46., 25.],
        6.,
        &linear((0., 164.), (0., 189.), &[rgb(0x183044), rgb(0x3e5c72)]),
    );
    let pulse = (0.5 + 0.5 * (4.2 * t).sin()) * 4.;
    let beacon = format!("M139 177h8l4 {} 5 {} 4-6h11", -5. - pulse, 11. + pulse);
    ink(c, &beacon, wash(GOLD, 70), 4.5);
    ink(c, &beacon, rgb(GOLD), 1.55);
    ink(c, "M132 198h20m8 0h4", rgb(0x5e8095), 1.6);
    dot(c, 125., 159., 1.5, rgb(0x738da1));
    dot(c, 185., 198., 1.5, rgb(0x738da1));
}

fn head(c: &Canvas, t: f32, smile: f32) {
    c.save();
    c.rotate(
        3.6 * (1. - smile) - 4.0 * smile + 1.1 * (t * 2.6).sin(),
        Some((149., 144.).into()),
    );
    c.save();
    c.rotate(
        3.5 * (t * 5.1).sin() * (1. - 0.72 * smile),
        Some((146., 88.).into()),
    );
    ink(c, "M146 91V73l10-8", rgb(INK), 7.0);
    ink(c, "M146 91V73l10-8", rgb(METAL), 4.1);
    glow(c, (156., 65.), 16., wash(0xffc58b, 126), wash(0xffc58b, 0));
    dot(c, 156., 65., 5., rgb(GOLD));
    dot(c, 157.4, 63.6, 1.85, rgb(0xfff4d5));
    c.restore();
    shell(c, [109., 88., 80., 56.], 17., true);
    ink(c, "M165 91h8q13 0 13 14v16", rgb(0xf6d6b3), 1.45);
    for y in [109., 114., 119.] {
        line(c, (112.5, y), (115., y), rgb(0x638294), 1.25);
    }
    rr(c, [118., 98., 62., 35.], 12., &paint(rgb(0x576e82)));
    rr(
        c,
        [119., 99., 60., 32.],
        11.,
        &linear(
            (0., 99.),
            (0., 131.),
            &[rgb(0x101d30), rgb(0x102739), rgb(0x234658)],
        ),
    );
    ink(c, "M126 105q3-3 10-3h32", wash(0x8dc3cf, 99), 1.25);
    ink(c, "M124 126q3 3 11 3h34", wash(0x85c0d0, 58), 0.85);
    let blink = [1.63, 3.26, 4.48, 7.12, 8.85]
        .into_iter()
        .map(|at| ease(1. - (t - at).abs() / 0.111))
        .fold(0., f32::max);
    let eyes = 4.0 * (1. - smile);
    for x in [136. + eyes, 162. + eyes] {
        let spread = 4.3 * smile * (1. - blink) + 3.0 * blink;
        let center = 114. + 2. * smile;
        let rise = 3.35 * (1. - smile) * (1. - blink);
        let arch = center - 9.1 * smile * (1. - blink);
        let mut eye = skia_safe::PathBuilder::new();
        eye.move_to((x - spread, center - rise))
            .quad_to((x, arch), (x + spread, center + rise));
        let eye = eye.detach();
        c.draw_path(&eye, &stroke(wash(MINT, 55), 5.2));
        c.draw_path(&eye, &stroke(rgb(MINT), 2.75 - 0.95 * blink));
    }
    let width = 5. + 5. * smile;
    let grin = format!(
        "M{} {}q{} {} {} 0",
        149. - width + eyes,
        121. - smile,
        width,
        3.8 + 6.5 * smile,
        2. * width
    );
    ink(c, &grin, wash(MINT, 56), 5.5);
    ink(c, &grin, rgb(MINT), 2.35);
    c.restore();
}

fn project_arm(c: &Canvas, frame: &Frame) {
    // One world transform per art.rs link, using the SDK's +Y-down, zero-up convention.
    for (index, joint) in frame.links.iter().enumerate() {
        let Point(x, y) = joint.pivot;
        c.save();
        c.translate((x as f32, y as f32));
        c.rotate(joint.degrees as f32, None);
        match index {
            0 => {
                shell(c, [-9., -45., 18., 48.], 8., true);
                ink(c, "M0-34v15", rgb(0x637e92), 6.0);
                ink(c, "M0-34v15", rgb(GOLD), 3.1);
                bolt(c, 0., 0., 10.4, GOLD);
            }
            1 => {
                shell(c, [-8., -35., 16., 38.], 7., true);
                ink(c, "M0-26v10", rgb(0x637e92), 4.9);
                ink(c, "M0-26v10", rgb(GOLD), 2.65);
                bolt(c, 0., 0., 7.5, GOLD);
            }
            _ => {
                let fingers = path(
                    "M-6-2l-7-9q-2-4 2-5l4 3v-8a3 3 0 0 1 6 0v-4a3 3 0 0 1 6 0v3a3 3 0 0 1 6 0v10q0 7-5 10z",
                );
                c.draw_path(
                    &fingers,
                    &linear((8., -24.), (-6., 0.), &[Color::WHITE, rgb(0xa3bec8)]),
                );
                c.draw_path(&fingers, &stroke(rgb(INK), 1.9));
                ink(c, "M-5-11h13m-11 3h8", wash(0x537989, 176), 1.05);
                bolt(c, 0., 0., 5., GOLD);
            }
        }
        c.restore();
    }
}
