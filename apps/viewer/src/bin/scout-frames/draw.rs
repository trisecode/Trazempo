use skia_safe::{
    Canvas, Color, Color4f, Paint, PaintStyle, Path, PathBuilder, Point, Rect, TileMode,
    gradient::{self, Colors, Gradient, Interpolation},
    paint::{Cap, Join},
};
use vello::kurbo::{BezPath, PathEl};

pub(super) fn rgb(hex: u32) -> Color {
    Color::from(hex | 0xff000000)
}

pub(super) fn wash(hex: u32, alpha: u8) -> Color {
    Color::from(hex | (u32::from(alpha) << 24))
}

pub(super) fn ease(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

pub(super) fn paint(color: Color) -> Paint {
    let mut p = Paint::default();
    p.set_color(color).set_anti_alias(true);
    p
}

pub(super) fn linear(from: (f32, f32), to: (f32, f32), stops: &[Color]) -> Paint {
    let stops: Vec<Color4f> = stops.iter().copied().map(Into::into).collect();
    let gradient = Gradient::new(
        Colors::new_evenly_spaced(&stops, TileMode::Clamp, None),
        Interpolation::default(),
    );
    let mut p = paint(Color::WHITE);
    p.set_shader(
        gradient::shaders::linear_gradient((from, to), &gradient, None).expect("linear gradient"),
    );
    p
}

pub(super) fn glow(c: &Canvas, at: (f32, f32), radius: f32, center: Color, edge: Color) {
    let stops = [center.into(), edge.into()];
    let gradient = Gradient::new(
        Colors::new_evenly_spaced(&stops, TileMode::Clamp, None),
        Interpolation::default(),
    );
    let mut p = paint(Color::WHITE);
    p.set_shader(
        gradient::shaders::radial_gradient((at, radius), &gradient, None).expect("radial gradient"),
    );
    c.draw_circle(at, radius, &p);
}

pub(super) fn rect([x, y, w, h]: [f32; 4]) -> Rect {
    Rect::from_xywh(x, y, w, h)
}

pub(super) fn rr(c: &Canvas, bounds: [f32; 4], r: f32, p: &Paint) {
    c.draw_round_rect(rect(bounds), r, r, p);
}

pub(super) fn dot(c: &Canvas, x: f32, y: f32, r: f32, color: Color) {
    c.draw_circle((x, y), r, &paint(color));
}

pub(super) fn oval(c: &Canvas, bounds: [f32; 4], color: Color) {
    c.draw_oval(rect(bounds), &paint(color));
}

pub(super) fn path(svg: &str) -> Path {
    let mut builder = PathBuilder::new();
    let pt = |p: vello::kurbo::Point| (p.x as f32, p.y as f32);
    for cmd in BezPath::from_svg(svg).expect("built-in scenery path") {
        match cmd {
            PathEl::MoveTo(a) => builder.move_to(pt(a)),
            PathEl::LineTo(a) => builder.line_to(pt(a)),
            PathEl::QuadTo(a, b) => builder.quad_to(pt(a), pt(b)),
            PathEl::CurveTo(a, b, d) => builder.cubic_to(pt(a), pt(b), pt(d)),
            PathEl::ClosePath => builder.close(),
        };
    }
    builder.detach()
}

pub(super) fn stroke(color: Color, width: f32) -> Paint {
    let mut p = paint(color);
    p.set_style(PaintStyle::Stroke)
        .set_stroke_width(width)
        .set_stroke_cap(Cap::Round)
        .set_stroke_join(Join::Round);
    p
}

pub(super) fn line(c: &Canvas, a: impl Into<Point>, b: impl Into<Point>, color: Color, width: f32) {
    c.draw_line(a, b, &stroke(color, width));
}

pub(super) fn ink(c: &Canvas, svg: &str, color: Color, width: f32) {
    c.draw_path(&path(svg), &stroke(color, width));
}

/// A reproducible scatter independent of render order and wall-clock time.
pub(super) fn noise(id: u32) -> f32 {
    let mut v = id.wrapping_add(0x9e3779b9);
    v = (v ^ (v >> 16)).wrapping_mul(0x21f0aaad);
    v = (v ^ (v >> 15)).wrapping_mul(0x735a2d97);
    ((v ^ (v >> 15)) >> 8) as f32 / 16_777_216.
}
