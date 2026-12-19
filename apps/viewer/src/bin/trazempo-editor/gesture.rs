//! Screen-space handles and the fixed parent space of an active drag.
use super::{Property, ViewTransform};
use trazempo_pose::graph::Transform;
use trazempo_viewer::RenderResult;

type Point = (f64, f64);
const ARM: f64 = 34.;
const HIT: f64 = 10.;

#[derive(Clone, Copy, PartialEq)]
pub enum Handle {
    Move,
    Rotate,
    Scale,
}

impl Handle {
    pub const ALL: [Self; 3] = [Self::Move, Self::Rotate, Self::Scale];
}

#[derive(Clone, Copy, PartialEq)]
pub struct Handles {
    centers: [Point; 3],
    translation_only: bool,
}

impl Handles {
    pub(super) fn new(pivot: Point, view: &ViewTransform) -> Option<Self> {
        let (x, y) = pivot;
        let [_, _, w, _] = view.viewport;
        view.in_viewport(pivot).then(|| {
            let rotation_y = if y >= ARM + HIT { y - ARM } else { y + ARM };
            let scale_x = if x + ARM + HIT < w { x + ARM } else { x - ARM };
            Self {
                centers: [pivot, (x, rotation_y), (scale_x, y)],
                translation_only: false,
            }
        })
    }

    pub(super) fn translation_only(mut self, enabled: bool) -> Self {
        self.translation_only = enabled;
        self
    }

    pub fn kinds(self) -> &'static [Handle] {
        if self.translation_only {
            &[Handle::Move]
        } else {
            &Handle::ALL
        }
    }

    pub fn center(self, kind: Handle) -> Point {
        self.centers[kind as usize]
    }

    pub(super) fn hit(self, view: &ViewTransform, point: Point) -> Option<Handle> {
        if !view.in_viewport(point) {
            return None;
        }
        self.kinds().iter().copied().find(|&kind| {
            let (x, y) = self.center(kind);
            (point.0 - x).abs() <= HIT && (point.1 - y).abs() <= HIT
        })
    }
}

struct Inverse {
    matrix: [f64; 4],
    magnitude: f64,
}

impl Inverse {
    fn new(parent: Transform) -> Option<Self> {
        let entries = [parent.xx, parent.xy, parent.yx, parent.yy];
        let magnitude = entries.into_iter().map(f64::abs).fold(0., f64::max);
        let [a, b, c, d] = entries.map(|v| v / magnitude);
        let det = a * d - b * c;
        (det.is_finite() && det != 0.).then(|| Self {
            matrix: [d, -b, -c, a].map(|v| v / det),
            magnitude,
        })
    }

    fn direction(&self, (x, y): Point) -> Point {
        let [a, b, c, d] = self.matrix;
        (a * x + b * y, c * x + d * y)
    }

    fn displacement(&self, vector: Point, zoom: f64) -> Point {
        let (x, y) = self.direction(vector);
        (x / zoom / self.magnitude, y / zoom / self.magnitude)
    }
}

pub(super) struct Gesture {
    pub view: ViewTransform,
    kind: Handle,
    inverse: Inverse,
    start: Point,
    pivot: Point,
    start_radius: f64,
    angle: f64,
    turn: f64,
    values: [f64; 5],
}

impl Gesture {
    pub(super) fn new(
        view: ViewTransform,
        kind: Handle,
        parent: Transform,
        start: Point,
        pivot: Point,
        values: [f64; 5],
    ) -> RenderResult<Self> {
        let inverse = Inverse::new(parent).ok_or("Cannot drag: parent scale is zero.")?;
        // The common inverse zoom and parent magnitude cancel in angles and radius ratios.
        let (x, y) = inverse.direction(offset(start, pivot));
        let start_radius = x.hypot(y);
        if kind != Handle::Move && (!start_radius.is_finite() || start_radius == 0.) {
            return Err("Cannot drag from the pivot.".into());
        }
        Ok(Self {
            view,
            kind,
            inverse,
            start,
            pivot,
            start_radius,
            angle: y.atan2(x),
            turn: 0.,
            values,
        })
    }

    /// Desired local values, not world-space displacements or accumulated keys.
    pub(super) fn values(&mut self, point: Point) -> impl Iterator<Item = (Property, f64, f64)> {
        let [x, y, rotation, scale, _] = self.values;
        let radial = || self.inverse.direction(offset(point, self.pivot));
        let updates = match self.kind {
            Handle::Move => {
                let (dx, dy) = self
                    .inverse
                    .displacement(offset(point, self.start), self.view.scale);
                [
                    Some((Property::X, x + dx, x)),
                    Some((Property::Y, y + dy, y)),
                ]
            }
            Handle::Rotate => {
                let (dx, dy) = radial();
                if dx != 0. || dy != 0. {
                    let angle = dy.atan2(dx);
                    let step = angle - self.angle;
                    // Accumulate short steps through ±π without wrapping the local property.
                    self.turn += step.sin().atan2(step.cos());
                    self.angle = angle;
                }
                [
                    Some((
                        Property::Rotation,
                        rotation + self.turn.to_degrees(),
                        rotation,
                    )),
                    None,
                ]
            }
            Handle::Scale => {
                let (dx, dy) = radial();
                let ratio = dx.hypot(dy) / self.start_radius;
                // A collapsed layer can be pulled open from its existing pivot.
                let desired = if scale == 0. {
                    (ratio - 1.).max(0.)
                } else {
                    scale * ratio
                };
                [Some((Property::Scale, desired, scale)), None]
            }
        };
        updates.into_iter().flatten()
    }
}

fn offset(a: Point, b: Point) -> Point {
    (a.0 - b.0, a.1 - b.1)
}
