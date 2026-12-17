use super::{Graph, GraphError, Node};
use crate::{
    Point,
    timeline::{Channel, Curve},
};
use serde::{Deserialize, Deserializer, de};

const MAX_KEYS: usize = 256;
const PIXELS: f64 = 10_000.;
const DEGREES: f64 = 3_600.;
const BEZIER_Y: f64 = 10.;

/// Optional per-node channels with keys in normalized scene time.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct NodeMotion {
    #[serde(default, deserialize_with = "present")]
    pub x: Option<Channel<f64>>,
    #[serde(default, deserialize_with = "present")]
    pub y: Option<Channel<f64>>,
    #[serde(default, deserialize_with = "present")]
    pub rotation: Option<Channel<f64>>,
    #[serde(default, deserialize_with = "present")]
    pub scale: Option<Channel<f64>>,
    #[serde(default, deserialize_with = "present")]
    pub opacity: Option<Channel<f64>>,
}

// An optional field can be omitted, but an explicit value must have the right type.
pub(super) fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

pub(super) fn deserialize_pivot<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<Point>, D::Error> {
    let pivot = Point::deserialize(d)?;
    if !pivot.0.is_finite() || !pivot.1.is_finite() {
        return Err(de::Error::custom("pivot coordinates must be finite"));
    }
    Ok(Some(pivot))
}

pub(super) fn validate(node: &Node) -> Result<(), GraphError> {
    let Point(px, py) = node.pivot();
    if ![px, py]
        .into_iter()
        .all(|v| (-PIXELS..=PIXELS).contains(&v))
    {
        return Err(GraphError::Invalid(format!(
            "node '{}' pivot coordinates must be within ±{PIXELS}",
            node.id()
        )));
    }
    if let Some(motion) = node.motion() {
        for (field, channel, range) in [
            ("x", &motion.x, -PIXELS..=PIXELS),
            ("y", &motion.y, -PIXELS..=PIXELS),
            ("rotation", &motion.rotation, -DEGREES..=DEGREES),
            ("scale", &motion.scale, 0.0..=PIXELS),
            ("opacity", &motion.opacity, 0.0..=1.0),
        ] {
            if let Some(channel) = channel {
                let keys = channel.keys();
                if keys.len() > MAX_KEYS
                    || keys.iter().any(|key| {
                        !range.contains(&key.1)
                            || matches!(key.2, Curve::Bezier([_, y1, _, y2])
                        if y1.abs() > BEZIER_Y || y2.abs() > BEZIER_Y)
                    })
                {
                    return Err(GraphError::Invalid(format!(
                        "node '{}' motion '{field}' exceeds supported limits",
                        node.id()
                    )));
                }
            }
        }
    }
    Ok(())
}

/// An affine transform in row order with an implicit final row `[0, 0, 1]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub xx: f64,
    pub xy: f64,
    pub tx: f64,
    pub yx: f64,
    pub yy: f64,
    pub ty: f64,
}

impl Transform {
    pub const IDENTITY: Self = Self {
        xx: 1.,
        xy: 0.,
        tx: 0.,
        yx: 0.,
        yy: 1.,
        ty: 0.,
    };

    pub fn map_point(self, Point(x, y): Point) -> Point {
        Point(
            self.xx * x + self.xy * y + self.tx,
            self.yx * x + self.yy * y + self.ty,
        )
    }

    /// Apply the child matrix first, then the parent (`self`).
    fn compose(self, child: Self) -> Self {
        let Point(tx, ty) = self.map_point(Point(child.tx, child.ty));
        Self {
            xx: self.xx * child.xx + self.xy * child.yx,
            xy: self.xx * child.xy + self.xy * child.yy,
            tx,
            yx: self.yx * child.xx + self.yy * child.yx,
            yy: self.yx * child.xy + self.yy * child.yy,
            ty,
        }
    }

    fn fits_f32(self) -> bool {
        [self.xx, self.xy, self.tx, self.yx, self.yy, self.ty]
            .into_iter()
            .all(|v| v.abs() <= f64::from(f32::MAX))
    }
}

impl NodeMotion {
    fn sample(&self, Point(px, py): Point, progress: f64) -> (Transform, f64) {
        let sample = |track: &Option<Channel<f64>>, default| {
            track
                .as_ref()
                .map_or(default, |channel| channel.sample(progress))
        };
        let (sin, cos) = sample(&self.rotation, 0.).to_radians().sin_cos();
        let scale = sample(&self.scale, 1.).max(0.);
        let (s, c) = (sin * scale, cos * scale);
        // T(translation) * T(pivot) * R(rotation) * S(scale) * T(-pivot).
        let local = Transform {
            xx: c,
            xy: -s,
            tx: sample(&self.x, 0.) + (1. - c) * px + s * py,
            yx: s,
            yy: c,
            ty: sample(&self.y, 0.) + (1. - c) * py - s * px,
        };
        (local, sample(&self.opacity, 1.).clamp(0., 1.))
    }
}

/// A node's sampled properties, with local values for nested drawing and
/// composed values for drawing directly in scene coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampledNode<'a> {
    pub node: &'a Node,
    /// Root depth is zero; each child adds one level.
    pub depth: usize,
    pub local_transform: Transform,
    pub world_transform: Transform,
    pub local_opacity: f64,
    pub world_opacity: f64,
}

impl Graph {
    /// Sample in draw order, independently of earlier samples. Finite seconds
    /// outside the scene hold its endpoints; unrepresentable world matrices
    /// fail the entire sample before any data is returned to the renderer.
    pub fn sample(&self, seconds: f64) -> Result<Vec<SampledNode<'_>>, GraphError> {
        if !seconds.is_finite() {
            return Err(GraphError::Invalid("sample time must be finite".into()));
        }
        let progress = seconds.clamp(0., self.duration) / self.duration;
        let mut sampled: Vec<SampledNode<'_>> = Vec::with_capacity(self.draw_order.len());
        for entry in &self.draw_order {
            let node = &self.nodes[entry.index];
            let (local_transform, local_opacity) =
                node.motion().map_or((Transform::IDENTITY, 1.), |motion| {
                    motion.sample(node.pivot(), progress)
                });
            let (world_transform, world_opacity) = match entry.parent {
                Some(index) => {
                    let parent = &sampled[index];
                    (
                        parent.world_transform.compose(local_transform),
                        parent.world_opacity * local_opacity,
                    )
                }
                None => (local_transform, local_opacity),
            };
            if !world_transform.fits_f32() {
                return Err(GraphError::Invalid(format!(
                    "node '{}' world transform exceeds finite f32 range",
                    node.id()
                )));
            }
            sampled.push(SampledNode {
                node,
                depth: entry.depth,
                local_transform,
                world_transform,
                local_opacity,
                world_opacity,
            });
        }
        Ok(sampled)
    }
}
