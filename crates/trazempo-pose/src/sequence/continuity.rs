use super::{Exposure, Sequence, source_frame_count};
use crate::{
    Point,
    graph::{Graph, GraphError, SampledNode, Transform},
};
use std::{collections::HashMap, error::Error, fmt};

/// A point in a node's local SVG coordinates, not an IK target or screen point.
#[derive(Clone, Copy, Debug)]
pub struct PointBinding<'a> {
    pub node: &'a str,
    pub local: Point,
}

/// Declares which original world roots may provide points for this shot.
#[derive(Clone, Copy, Debug)]
pub struct WorldFrame<'a> {
    /// Each root must be a direct child of `camera_focus`, or top-level if unwrapped.
    pub roots: &'a [&'a str],
    /// ID of the innermost camera group (e.g. `camera--focus`), if present.
    /// Its full sampled transform is removed, but the world roots' motion is retained.
    pub camera_focus: Option<&'a str>,
}

/// Correspondence between two named anchors, independently of shot-local node IDs.
#[derive(Clone, Copy, Debug)]
pub struct AnchorBinding<'a> {
    pub name: &'a str,
    pub outgoing: PointBinding<'a>,
    pub incoming: PointBinding<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactKind {
    HandGrip,
    FootSupport,
}

/// A hand and grip or foot and support in a single shot.
#[derive(Clone, Copy, Debug)]
pub struct ContactPair<'a> {
    pub limb: PointBinding<'a>,
    pub surface: PointBinding<'a>,
}

/// One contact to measure independently on both sides of the cut.
#[derive(Clone, Copy, Debug)]
pub struct ContactBinding<'a> {
    pub name: &'a str,
    pub kind: ContactKind,
    pub outgoing: ContactPair<'a>,
    pub incoming: ContactPair<'a>,
}

/// Explicit, transient bindings for one cut; never stored in a manifest.
#[derive(Clone, Copy, Debug)]
pub struct CutBindings<'a> {
    pub outgoing: WorldFrame<'a>,
    pub incoming: WorldFrame<'a>,
    pub anchors: &'a [AnchorBinding<'a>],
    pub contacts: &'a [ContactBinding<'a>],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutSide {
    Outgoing,
    Incoming,
}

impl fmt::Display for CutSide {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Outgoing => "outgoing",
            Self::Incoming => "incoming",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckScope {
    Anchor,
    Contact(ContactKind, CutSide),
}

/// One Euclidean distance in unwrapped world pixels.
#[derive(Debug)]
pub struct ContinuityCheck {
    pub name: String,
    pub scope: CheckScope,
    /// Outgoing anchor or limb point, depending on scope.
    pub first: Point,
    /// Incoming anchor or surface point, depending on scope.
    pub second: Point,
    pub distance_px: f64,
    pub within_tolerance: bool,
}

#[derive(Debug)]
pub struct CutContinuity {
    pub outgoing: Exposure,
    pub incoming: Exposure,
    /// Anchors in binding order, then outgoing and incoming for each contact.
    pub checks: Vec<ContinuityCheck>,
}

impl CutContinuity {
    pub fn within_tolerance(&self) -> bool {
        self.checks.iter().all(|check| check.within_tolerance)
    }
}

#[derive(Debug)]
pub enum ContinuityError {
    NotCut(u64),
    InvalidTolerance,
    Invalid(String),
    Sample {
        side: CutSide,
        exposure: Exposure,
        source: GraphError,
    },
}

impl fmt::Display for ContinuityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotCut(frame) => write!(f, "global frame {frame} is not a cut"),
            Self::InvalidTolerance => {
                f.write_str("continuity tolerance must be finite and nonnegative")
            }
            Self::Invalid(message) => f.write_str(message),
            Self::Sample { side, exposure, source } => write!(
                f,
                "{side}: cannot sample local frame {}: {source}",
                exposure.local_frame
            ),
        }
    }
}

impl Error for ContinuityError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Sample { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl Sequence {
    /// Verify the exposures immediately before and at `incoming_global`, the
    /// first global frame of the incoming shot. Graphs must correspond to the
    /// outgoing and incoming shots in that order; this checks their metadata,
    /// not their provenance. For persisted corrections, use snapshots from
    /// `Graph::load`; for live edits, pass the adjusted snapshots directly.
    ///
    /// Evaluation performs no I/O. Tolerance is inclusive, in world pixels.
    /// A gap beyond tolerance is reported in `Ok`, not as an input error.
    /// Supply at least one anchor or contact; no correspondences are inferred.
    ///
    /// ```no_run
    /// use trazempo_pose::{Point, graph::Graph, sequence::{
    ///     AnchorBinding, CutBindings, PointBinding, Sequence, WorldFrame,
    /// }};
    /// # fn example(sequence: &Sequence, cut: u64, wide: &Graph, detail: &Graph)
    /// #     -> Result<(), Box<dyn std::error::Error>> {
    /// let report = sequence.verify_cut(cut, [wide, detail], &CutBindings {
    ///     outgoing: WorldFrame { roots: &["set-wide"], camera_focus: Some("wide--focus") },
    ///     incoming: WorldFrame { roots: &["set-detail"], camera_focus: Some("detail--focus") },
    ///     anchors: &[AnchorBinding {
    ///         name: "parcel corner",
    ///         outgoing: PointBinding { node: "parcel-wide", local: Point(10., 4.) },
    ///         incoming: PointBinding { node: "parcel-detail", local: Point(10., 4.) },
    ///     }],
    ///     contacts: &[],
    /// }, 1.0)?;
    /// assert!(report.within_tolerance());
    /// # Ok(())
    /// # }
    /// ```
    pub fn verify_cut(
        &self,
        incoming_global: u64,
        graphs: [&Graph; 2],
        bindings: &CutBindings<'_>,
        tolerance_px: f64,
    ) -> Result<CutContinuity, ContinuityError> {
        if !tolerance_px.is_finite() || tolerance_px < 0. {
            return Err(ContinuityError::InvalidTolerance);
        }
        let clock = self.clock();
        let cut = ContinuityError::NotCut(incoming_global);
        let (Some(outgoing), Some(incoming)) = (
            incoming_global
                .checked_sub(1)
                .and_then(|frame| clock.resolve(frame)),
            clock.resolve(incoming_global),
        ) else {
            return Err(cut);
        };
        if outgoing.shot_index == incoming.shot_index {
            return Err(cut);
        }
        if bindings.anchors.is_empty() && bindings.contacts.is_empty() {
            return Err(ContinuityError::Invalid(
                "cut has no anchor or contact bindings".into(),
            ));
        }
        let [outgoing_graph, incoming_graph] = graphs;
        let left = WorldSample::new(self, outgoing_graph, outgoing, CutSide::Outgoing, bindings.outgoing)?;
        let right = WorldSample::new(self, incoming_graph, incoming, CutSide::Incoming, bindings.incoming)?;
        let mut checks = Vec::new();
        let mut measure = |name: &str, scope, first: Point, second: Point| {
            let distance_px = (first.0 - second.0).hypot(first.1 - second.1);
            if !distance_px.is_finite() {
                return Err(ContinuityError::Invalid(format!(
                    "{scope:?} {name:?}: distance must be finite"
                )));
            }
            checks.push(ContinuityCheck {
                name: name.into(),
                scope,
                first,
                second,
                distance_px,
                within_tolerance: distance_px <= tolerance_px,
            });
            Ok(())
        };
        for anchor in bindings.anchors {
            measure(
                anchor.name,
                CheckScope::Anchor,
                left.point(anchor.outgoing)?,
                right.point(anchor.incoming)?,
            )?;
        }
        for contact in bindings.contacts {
            for (sample, pair) in [(&left, contact.outgoing), (&right, contact.incoming)] {
                measure(
                    contact.name,
                    CheckScope::Contact(contact.kind, sample.side),
                    sample.point(pair.limb)?,
                    sample.point(pair.surface)?,
                )?;
            }
        }
        Ok(CutContinuity {
            outgoing,
            incoming,
            checks,
        })
    }
}

struct WorldSample<'g, 'b> {
    nodes: HashMap<&'g str, SampledNode<'g>>,
    frame: WorldFrame<'b>,
    camera: Option<InverseFrame>,
    side: CutSide,
}

impl<'g, 'b> WorldSample<'g, 'b> {
    fn new(
        sequence: &Sequence,
        graph: &'g Graph,
        exposure: Exposure,
        side: CutSide,
        frame: WorldFrame<'b>,
    ) -> Result<Self, ContinuityError> {
        let shot = &sequence.shots()[exposure.shot_index];
        if graph.canvas() != sequence.canvas()
            || graph.fps() != sequence.fps()
            || source_frame_count(graph) < shot.out_frame()
        {
            return Err(side_error(side, "graph does not match the shot canvas, fps and frame range"));
        }
        if frame.roots.is_empty() {
            return Err(side_error(side, "world roots must not be empty"));
        }
        let seconds = f64::from(exposure.local_frame) / f64::from(sequence.fps());
        let nodes = graph
            .sample(seconds)
            .map_err(|source| ContinuityError::Sample { side, exposure, source })?
            .into_iter()
            .map(|node| (node.node.id(), node))
            .collect();
        let mut sample = Self { nodes, frame, camera: None, side };
        if let Some(id) = frame.camera_focus {
            sample.camera = Some(sample.inverse(&sample.node(id)?)?);
        }
        for &id in frame.roots {
            let root = sample.node(id)?;
            if root.node.parent() != frame.camera_focus {
                return Err(side_error(side, format_args!(
                    "world root {id:?} must have parent {:?}", frame.camera_focus
                )));
            }
            sample.inverse(&root)?;
        }
        Ok(sample)
    }

    fn node(&self, id: &str) -> Result<SampledNode<'g>, ContinuityError> {
        self.nodes
            .get(id)
            .copied()
            .ok_or_else(|| side_error(self.side, format_args!("missing node {id:?}")))
    }

    fn inverse(&self, node: &SampledNode<'_>) -> Result<InverseFrame, ContinuityError> {
        InverseFrame::new(node.world_transform).ok_or_else(|| {
            side_error(self.side, format_args!("node {:?} has a singular transform", node.node.id()))
        })
    }

    fn point(&self, binding: PointBinding<'_>) -> Result<Point, ContinuityError> {
        let id = binding.node;
        if !finite(binding.local) {
            return Err(side_error(self.side, format_args!("point on node {id:?} must be finite")));
        }
        let node = self.node(id)?;
        let mut ancestor = node.node;
        while !self.frame.roots.contains(&ancestor.id()) {
            let Some(parent) = ancestor.parent() else {
                return Err(side_error(self.side, format_args!(
                    "node {id:?} is outside the declared world roots"
                )));
            };
            ancestor = self.nodes[parent].node;
        }
        self.inverse(&node)?;
        let transform = node.world_transform;
        let world = self.camera.as_ref().map_or(transform, |camera| camera.remove_from(transform));
        let point = world.map_point(binding.local);
        if !finite(point) {
            return Err(side_error(self.side, format_args!("world point on node {id:?} must be finite")));
        }
        Ok(point)
    }
}

fn side_error(side: CutSide, message: impl fmt::Display) -> ContinuityError {
    ContinuityError::Invalid(format!("{side}: {message}"))
}

fn finite(Point(x, y): Point) -> bool {
    x.is_finite() && y.is_finite()
}

struct InverseFrame {
    origin: Point,
    scale: f64,
    basis_inverse: Transform,
}

impl InverseFrame {
    fn new(t: Transform) -> Option<Self> {
        // Graph::sample guarantees finite coefficients. Normalize before computing
        // the determinant so a small but invertible camera scale doesn't underflow.
        let scale = t.xx.abs().max(t.xy.abs()).max(t.yx.abs()).max(t.yy.abs());
        if scale == 0. {
            return None;
        }
        let (a, b, c, d) = (t.xx / scale, t.xy / scale, t.yx / scale, t.yy / scale);
        let determinant = a * d - b * c;
        (determinant != 0.).then(|| Self {
            origin: Point(t.tx, t.ty),
            scale,
            basis_inverse: Transform {
                xx: d / determinant,
                xy: -b / determinant,
                tx: 0.,
                yx: -c / determinant,
                yy: a / determinant,
                ty: 0.,
            },
        })
    }

    fn remove_from(&self, t: Transform) -> Transform {
        // Compose the sampled matrix with the camera inverse before mapping the
        // local point. Subtract the camera origin only from the translation.
        let inverse_vector = |x, y| self.basis_inverse.map_point(Point(x / self.scale, y / self.scale));
        let Point(xx, yx) = inverse_vector(t.xx, t.yx);
        let Point(xy, yy) = inverse_vector(t.xy, t.yy);
        let Point(tx, ty) = inverse_vector(t.tx - self.origin.0, t.ty - self.origin.1);
        Transform { xx, xy, tx, yx, yy, ty }
    }
}
