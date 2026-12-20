//! Local, single-pass paint treatments for the native preset pilot.

use super::paint;
use skia_safe::{
    gradient::{self, Colors, Gradient, Interpolation},
    paint::{Cap, Join},
    Color, Color4f, Paint, Rect, TileMode,
};
use trazempo_pose::graph::{Geometry, Graph, Node, PaintRole, Shape, StylePreset};

#[derive(Clone, Copy)]
pub(super) struct StylePaint {
    preset: StylePreset,
    role: PaintRole,
    texture: bool,
}

impl StylePaint {
    pub(super) fn for_node(graph: &Graph, node: &Node) -> Option<Self> {
        let shape = node.shape()?;
        // Keep authored line-only marks (including open facial features) and
        // lettering. A preset never adds ink to a fill-only shape.
        if shape.fill().is_none_or(|fill| fill[3] == 0)
            || matches!(shape.geometry(), Geometry::Text { .. })
        {
            return None;
        }
        let style = graph.effective_style(node.id())?;
        let role = node
            .paint_role()
            .or_else(|| graph.node(node.visual_link()?)?.paint_role())
            .unwrap_or(PaintRole::Prop);
        if matches!(
            role,
            PaintRole::Ground | PaintRole::Detail | PaintRole::Background
        ) {
            return None;
        }
        Some(Self {
            preset: style.preset,
            role,
            // A weave needs a rigid fabric frame. On skinned paths it would
            // stay in the arm parent while the painted sleeve bends past it.
            texture: style.texture && !node.has_deformation(),
        })
    }

    pub(super) fn fill(self, [r, g, b, a]: [u8; 4], bounds: Rect) -> Paint {
        let mut base = self.material([r, g, b, a], bounds);
        if self.texture && a == 255 && self.role == PaintRole::Cloth {
            weave(&mut base);
        }
        base
    }

    fn material(self, [r, g, b, a]: [u8; 4], bounds: Rect) -> Paint {
        let rgb = [r, g, b];
        match self.preset {
            StylePreset::Cartoon => {
                let center = mix(saturate(rgb, 125), [245, 130, 87], 9);
                let (light, shade) = match self.role {
                    PaintRole::Skin => (29, 23),
                    PaintRole::Hair => (38, 26),
                    PaintRole::Metal => (57, 37),
                    _ => (39, 31),
                };
                let colors = [
                    mix(center, [255, 226, 180], light),
                    center,
                    mix(center, [48, 21, 65], shade),
                ];
                directional(bounds, a, center, colors, None, 0.38)
            }
            StylePreset::Anime => {
                let light = mix(rgb, [237, 222, 235], 16);
                let shade = match self.role {
                    PaintRole::Skin => 37,
                    PaintRole::Hair => 47,
                    PaintRole::Metal => 63,
                    _ => 54,
                };
                let dark = mix(light, [27, 24, 68], shade);
                directional(
                    bounds,
                    a,
                    light,
                    [light, light, dark, dark],
                    Some(&[0., 0.58, 0.58, 1.]),
                    0.22,
                )
            }
            StylePreset::Minimal => {
                let y = luma(rgb);
                let value = ((y + 16) / 32 * 32).clamp(24, 232);
                let flat = rgb.map(|channel| byte(value + (i32::from(channel) - y) * 3 / 5));
                paint(rgba(flat, a))
            }
        }
    }

    pub(super) fn ink(self, shape: &Shape, [r, g, b, a]: [u8; 4]) -> (Paint, f32, Cap, Join) {
        let rgb = [r, g, b];
        let (color, weight, cap, join) = match self.preset {
            StylePreset::Cartoon => (mix(rgb, [30, 18, 37], 67), 1., Cap::Round, Join::Round),
            StylePreset::Anime => (mix(rgb, [23, 24, 44], 50), 0.33, Cap::Butt, Join::Bevel),
            StylePreset::Minimal => {
                let [r, g, b, _] = shape.fill().expect("preset only styles filled shapes");
                (mix(rgb, [r, g, b], 55), 0.17, Cap::Round, Join::Round)
            }
        };
        // The authored stroke is the maximum footprint, especially near a sole.
        (paint(rgba(color, a)), weight, cap, join)
    }
}

fn byte(value: i32) -> u8 {
    value.clamp(0, 255) as u8
}

fn luma([r, g, b]: [u8; 3]) -> i32 {
    (54 * i32::from(r) + 183 * i32::from(g) + 19 * i32::from(b)) / 256
}

fn saturate(rgb: [u8; 3], amount: i32) -> [u8; 3] {
    let y = luma(rgb);
    rgb.map(|channel| byte(y + (i32::from(channel) - y) * amount / 100))
}

fn mix(from: [u8; 3], to: [u8; 3], percent: u16) -> [u8; 3] {
    std::array::from_fn(|i| {
        ((u16::from(from[i]) * (100 - percent) + u16::from(to[i]) * percent + 50) / 100) as u8
    })
}

fn rgba([r, g, b]: [u8; 3], a: u8) -> [u8; 4] {
    [r, g, b, a]
}

fn directional<const N: usize>(
    bounds: Rect,
    alpha: u8,
    fallback: [u8; 3],
    stops: [[u8; 3]; N],
    positions: Option<&[f32]>,
    slant: f32,
) -> Paint {
    let mut fill = paint(rgba(fallback, alpha));
    // Keep translucent accents on the solid-paint path. Skia's shader blitter
    // rounds fractional edge alpha differently from its solid blitter.
    if alpha != 255 || bounds.is_empty() {
        return fill;
    }
    // Shade the sampled geometry itself using a local-space shader. This needs
    // neither another draw nor a clip/layer. Equal-position anime stops form a
    // hard cel boundary.
    let colors: [Color4f; N] = stops.map(|[r, g, b]| Color::from_rgb(r, g, b).into());
    let gradient = Gradient::new(
        Colors::new(&colors, positions, TileMode::Clamp, None),
        Interpolation::default(),
    );
    let center = bounds.center_x();
    let dx = bounds.width().min(bounds.height()) * slant;
    let points = ((center - dx, bounds.top), (center + dx, bounds.bottom));
    if let Some(shader) = gradient::shaders::linear_gradient(points, &gradient, None) {
        fill.set_shader(shader);
    }
    fill
}

// A soft diagonal thread in shape coordinates. No screen-space seed,
// accumulating frame state, extra silhouette pass or offscreen buffer.
fn weave(base: &mut Paint) {
    use skia_safe::{shaders, BlendMode};
    let colors: [Color4f; 3] = [
        Color::from_argb(17, 255, 244, 235),
        Color::from_argb(9, 25, 21, 41),
        Color::from_argb(17, 255, 244, 235),
    ]
    .map(Into::into);
    let gradient = Gradient::new(
        Colors::new(&colors, None, TileMode::Repeat, None),
        Interpolation::default(),
    );
    if let Some(thread) = gradient::shaders::linear_gradient(((0., 0.), (4., 3.)), &gradient, None)
    {
        let under = base
            .shader()
            .unwrap_or_else(|| shaders::color(base.color()));
        base.set_shader(shaders::blend(BlendMode::SrcOver, under, thread));
    }
}
