//! Scene graph loading, in-memory adjustments and sampling, independent of legacy `Project` files.

mod adjustments;
mod animation;
mod arm;
mod contacts;
mod deform;
mod dialogue;
mod edits;
mod facing;
mod font;
mod keys;
mod shapes;
mod style;
mod turn;
mod turn_art;
mod visual_link;

pub use adjustments::AdjustmentProperty;
pub use animation::{NodeMotion, SampledNode, Transform};
pub use arm::{Arm, ArmSample, Socket};
pub use contacts::WristContact;
pub use dialogue::DialogueClip;
pub use facing::{Direction, Facing, Support, Turn};
pub use shapes::{Geometry, PathCommand, Shape, Stroke, TextAlign};
pub use style::{ArtStyle, PaintRole, StylePreset};

use crate::Point;
use serde::{
    de::{value::MapAccessDeserializer, MapAccess, Visitor},
    Deserialize, Deserializer,
};
use std::{
    collections::BTreeMap,
    error::Error,
    fmt,
    fs::File,
    io::{self, Read},
    marker::PhantomData,
    path::Path,
    sync::Arc,
};

const FILE_NAME: &str = "graph.json";
const MAX_FILE_BYTES: usize = 1024 * 1024;
const MAX_NODES: usize = 4096;
/// The only on-disk graph version supported by this loader.
pub const VERSION: u32 = 3;

#[derive(Debug)]
pub enum GraphError {
    Read(io::Error),
    Json(serde_json::Error),
    EditsRead(io::Error),
    EditsJson(serde_json::Error),
    Invalid(String),
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Read(_) => "cannot read graph.json",
            Self::Json(_) => "invalid JSON in graph.json",
            Self::EditsRead(_) => "cannot read graph-edits.json",
            Self::EditsJson(_) => "invalid JSON in graph-edits.json",
            Self::Invalid(message) => message,
        })
    }
}

impl Error for GraphError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read(error) | Self::EditsRead(error) => Some(error),
            Self::Json(error) | Self::EditsJson(error) => Some(error),
            Self::Invalid(_) => None,
        }
    }
}

/// Canvas size in pixels.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Node {
    id: String,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    parent: Option<String>,
    order: i32,
    #[serde(default, deserialize_with = "animation::deserialize_pivot")]
    pivot: Option<Point>,
    #[serde(default, deserialize_with = "shared_object")]
    motion: Option<Object<Arc<NodeMotion>>>,
    #[serde(default, deserialize_with = "animation::present")]
    shape: Option<Shape>,
    #[serde(default, deserialize_with = "shared_object")]
    arm: Option<Object<Arc<arm::ArmRecord>>>,
    #[serde(default, deserialize_with = "animation::present")]
    max_stretch: Option<f64>,
    #[serde(default, deserialize_with = "animation::present")]
    parent_space_target: Option<bool>,
    #[serde(default, deserialize_with = "animation::present")]
    socket: Option<Socket>,
    #[serde(default, deserialize_with = "shared_object")]
    deform: Option<Object<Arc<deform::Deform>>>,
    #[serde(default, deserialize_with = "animation::present")]
    visual_link: Option<String>,
    #[serde(default, deserialize_with = "shared_object")]
    facing: Option<Object<Arc<Facing>>>,
    #[serde(default, deserialize_with = "style::deserialize_paint_role")]
    paint_role: Option<PaintRole>,
    #[serde(default, deserialize_with = "animation::present")]
    style: Option<Object<ArtStyle>>,
}

// Validation rejects non-finite numbers; Node exposes no mutation.
impl Eq for Node {}

impl Node {
    pub fn id(&self) -> &str {
        &self.id
    }
    /// The parent's stable ID, or `None` for a root.
    pub fn parent(&self) -> Option<&str> {
        self.parent.as_deref()
    }
    pub fn order(&self) -> i32 {
        self.order
    }
    /// The stable ID supplying this visual node's local motion and rig frames.
    pub fn visual_link(&self) -> Option<&str> {
        self.visual_link.as_deref()
    }
    /// The group's authored profile and turns, if explicitly present.
    pub fn facing(&self) -> Option<&Facing> {
        self.facing.as_ref().map(|Object(facing)| facing.as_ref())
    }
    /// The point in node-local pixels about which rotation, scale, and facing act.
    pub fn pivot(&self) -> Point {
        self.pivot.unwrap_or(Point(0., 0.))
    }
    pub fn motion(&self) -> Option<&NodeMotion> {
        self.motion.as_ref().map(|Object(motion)| motion.as_ref())
    }
    /// An optional vector shape drawn before the node's children.
    pub fn shape(&self) -> Option<&Shape> {
        self.shape.as_ref()
    }
    /// An optional arm driven by this node's X/Y target.
    pub fn arm(&self) -> Option<&Arm> {
        self.arm.as_ref().map(|Object(record)| &record.geometry)
    }
    /// Authored minimum and maximum interior degrees (0 folded, 180 straight).
    pub fn joint_limits(&self) -> Option<[f64; 2]> {
        self.arm
            .as_ref()
            .and_then(|Object(record)| record.joint_limits)
    }
    /// The authored arm extension cap (1–8), or `None` for fixed lengths.
    pub fn max_stretch(&self) -> Option<f64> {
        self.max_stretch
    }
    /// Whether this arm's X/Y target is in its parent's parent frame.
    pub fn parent_space_target(&self) -> bool {
        self.parent_space_target.unwrap_or(false)
    }
    /// The arm frame this node inherits from its direct parent, if any.
    pub fn socket(&self) -> Option<Socket> {
        self.socket
    }
}

// Keep immutable rig and motion data shareable when copying nodes for a bake.
fn shared_object<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<Object<Arc<T>>>, D::Error> {
    let Object(value) = Object::<T>::deserialize(d)?;
    Ok(Some(Object(Arc::new(value))))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GraphFile {
    version: u32,
    canvas: Object<Canvas>,
    duration: f64,
    fps: u32,
    nodes: Vec<Object<Node>>,
}

/// A validated, owned scene forest with ID lookup and precomputed draw order.
#[derive(Clone, Debug)]
pub struct Graph {
    canvas: Canvas,
    duration: f64,
    fps: u32,
    nodes: Arc<[Node]>, // Sorted by stable ID, independently of drawing order.
    draw_order: Arc<[DrawEntry]>,
    effective_styles: Arc<[Option<ArtStyle>]>, // ID order; empty on unstyled graphs.
    edits: Arc<BTreeMap<String, edits::Edit>>,
    // Only the original facing on overridden nodes, not their other fields.
    facing_base: Arc<BTreeMap<usize, Option<Arc<Facing>>>>,
    // The explicit style before the sidecar was applied, including absence.
    style_base: Arc<BTreeMap<usize, Option<ArtStyle>>>,
    adjustment_bytes: Option<Arc<[u8]>>,
    wrist_contacts: Arc<[WristContact]>,
}

#[derive(Clone, Debug)]
struct DrawEntry {
    index: usize,          // Index into the ID-sorted nodes.
    parent: Option<usize>, // Index into draw order, before this entry.
    depth: usize,
}

impl Graph {
    /// Read `dir/graph.json` and optional `graph-edits.json` without modifying the
    /// directory or opening legacy files.
    pub fn load(dir: &Path) -> Result<Self, GraphError> {
        let file = File::open(dir.join(FILE_NAME)).map_err(GraphError::Read)?;
        let mut bytes = Vec::new();
        file.take(MAX_FILE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(GraphError::Read)?;
        let graph = Self::parse(&bytes)?;
        match edits::read(dir)? {
            Some(bytes) => graph.with_adjustments(Some(&bytes)),
            None => Ok(graph),
        }
    }

    /// Parse a complete version-3 JSON document and validate its metadata and forest.
    pub fn parse(bytes: &[u8]) -> Result<Self, GraphError> {
        if bytes.len() > MAX_FILE_BYTES {
            return Err(GraphError::Invalid("graph.json exceeds 1 MiB".into()));
        }
        let Object(GraphFile {
            version,
            canvas: Object(canvas),
            duration,
            fps,
            nodes,
        }) = serde_json::from_slice(bytes).map_err(graph_json_error)?;
        if version != VERSION {
            return Err(GraphError::Invalid(format!(
                "unsupported graph version {version} (expected {VERSION})"
            )));
        }
        if ![canvas.width, canvas.height]
            .into_iter()
            .all(|n| (1..=8192).contains(&n))
        {
            return Err(GraphError::Invalid(
                "canvas dimensions must be in [1, 8192] pixels".into(),
            ));
        }
        if !(0.001..=3600.0).contains(&duration) {
            return Err(GraphError::Invalid(
                "duration must be in [0.001, 3600] seconds".into(),
            ));
        }
        if !(1..=240).contains(&fps) {
            return Err(GraphError::Invalid("fps must be in [1, 240]".into()));
        }
        if nodes.len() > MAX_NODES {
            return Err(GraphError::Invalid(format!(
                "graph supports at most {MAX_NODES} nodes"
            )));
        }
        let mut nodes: Vec<_> = nodes.into_iter().map(|Object(node)| node).collect();
        if nodes
            .iter()
            .any(|node| !valid_id(node.id()) || node.parent().is_some_and(|id| !valid_id(id)))
        {
            return Err(GraphError::Invalid("node ids and parent references must be 1–64 ASCII letters, digits, hyphens or underscores".into()));
        }
        nodes.sort_unstable_by(|a, b| a.id.cmp(&b.id));
        if let Some(pair) = nodes.windows(2).find(|pair| pair[0].id == pair[1].id) {
            return Err(GraphError::Invalid(format!(
                "duplicate node id '{}'",
                pair[0].id
            )));
        }
        let draw_order = draw_entries(&nodes)?;
        for node in &nodes {
            visual_link::validate(node, &nodes)?;
        }
        for node in &nodes {
            animation::validate(node)?;
            arm::validate(node, &nodes)?;
            deform::validate(node, &nodes)?;
            facing::validate(node, node.facing(), duration)?;
            style::validate(node)?;
        }
        let effective_styles = style::resolve(&nodes, &draw_order);
        Ok(Self {
            canvas,
            duration,
            fps,
            nodes: nodes.into(),
            draw_order: draw_order.into(),
            effective_styles,
            edits: Arc::default(),
            facing_base: Arc::default(),
            style_base: Arc::default(),
            adjustment_bytes: None,
            wrist_contacts: Arc::default(),
        })
    }

    pub fn canvas(&self) -> Canvas {
        self.canvas
    }
    /// True only for snapshots sharing all immutable sampling inputs. A false
    /// result is a cache miss, not an assertion that pixels differ.
    pub fn shares_sampling_state(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.nodes, &other.nodes)
            && Arc::ptr_eq(&self.draw_order, &other.draw_order)
            && Arc::ptr_eq(&self.edits, &other.edits)
            && Arc::ptr_eq(&self.wrist_contacts, &other.wrist_contacts)
            && self.duration == other.duration
            && self.fps == other.fps
    }

    /// Scene duration in seconds.
    pub fn duration(&self) -> f64 {
        self.duration
    }
    pub fn fps(&self) -> u32 {
        self.fps
    }

    /// Find an exact, case-sensitive stable ID.
    pub fn node(&self, id: &str) -> Option<&Node> {
        node_index(&self.nodes, id).map(|i| &self.nodes[i])
    }

    /// Visit each node before its descendants; roots and siblings are ordered
    /// by ascending `(order, id)`. Each subtree is contiguous.
    pub fn draw_order(&self) -> impl ExactSizeIterator<Item = &Node> + '_ {
        self.draw_order.iter().map(|entry| &self.nodes[entry.index])
    }
}

fn graph_json_error(error: serde_json::Error) -> GraphError {
    // Keep the v3 node unknown-field diagnostic stable for existing callers.
    // Match the entire generated expectation, not text in the caller's field name.
    const LEGACY_EXPECTATION: &str = concat!(
        "`, expected one of `id`, `parent`, `order`, `pivot`, `motion`, `shape`, ",
        "`arm`, `max_stretch`, `parent_space_target`, `socket`, `deform`",
    );
    if error.is_data() {
        let message = error.to_string();
        if let Some((message, position)) = message.rsplit_once(" at line ") {
            if let Some(field) = message
                .strip_prefix("unknown field `")
                .and_then(|message| {
                    message.strip_suffix(", `visual_link`, `facing`, `paint_role`, `style`")
                })
                .and_then(|message| message.strip_suffix(LEGACY_EXPECTATION))
            {
                return GraphError::Json(serde::de::Error::custom(format_args!(
                    "unknown field `{field}{LEGACY_EXPECTATION} at line {position}"
                )));
            }
        }
    }
    GraphError::Json(error)
}

fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn node_index(nodes: &[Node], id: &str) -> Option<usize> {
    nodes.binary_search_by(|node| node.id().cmp(id)).ok()
}

fn draw_entries(nodes: &[Node]) -> Result<Vec<DrawEntry>, GraphError> {
    // A virtual parent holds all roots, so roots and children sort the same way.
    let root = nodes.len();
    let mut children = vec![Vec::new(); root + 1];
    for (index, node) in nodes.iter().enumerate() {
        let parent = match node.parent() {
            None => root,
            Some(id) => node_index(nodes, id).ok_or_else(|| {
                GraphError::Invalid(format!(
                    "node '{}' refers to missing parent '{id}'",
                    node.id()
                ))
            })?,
        };
        children[parent].push(index);
    }
    for siblings in &mut children {
        // Node indices are already in ID order.
        siblings.sort_unstable_by_key(|&i| (nodes[i].order, i));
    }
    let mut order = Vec::with_capacity(nodes.len());
    let mut pending: Vec<_> = children[root]
        .iter()
        .rev()
        .map(|&index| DrawEntry {
            index,
            parent: None,
            depth: 0,
        })
        .collect();
    while let Some(entry) = pending.pop() {
        let parent = Some(order.len());
        let depth = entry.depth + 1;
        pending.extend(children[entry.index].iter().rev().map(|&index| DrawEntry {
            index,
            parent,
            depth,
        }));
        order.push(entry);
    }
    // Every node has at most one parent, so a root cannot reach a cycle.
    // After ruling out dangling links, unvisited nodes imply a parent cycle.
    if order.len() != nodes.len() {
        return Err(GraphError::Invalid("graph contains a parent cycle".into()));
    }
    Ok(order)
}

// Serde's struct derive also accepts positional arrays. Require an object
// at each record boundary while keeping duplicate-field detection on the stream.
#[derive(Clone, Debug, PartialEq)]
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}
