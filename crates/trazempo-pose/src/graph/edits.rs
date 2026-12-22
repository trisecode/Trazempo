use super::{
    ArtStyle, Facing, Graph, GraphError, MAX_FILE_BYTES, MAX_NODES, NodeMotion, Object, VERSION,
    PathCommand,
    animation::present,
    keys::Change,
    shapes::path_commands,
    valid_id,
};
use crate::timeline::Channel;
use serde::{Deserialize, Deserializer, Serialize};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    ops::Range,
    path::Path,
};

#[path = "adjustments/source.rs"]
mod source;
use source::{Entries, invalid_span};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct EditFile<N> {
    version: u32,
    nodes: Vec<N>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct EditNode<I, D> {
    id: I,
    deltas: D,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "override_field"
    )]
    facing: Option<Option<Facing>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "override_field"
    )]
    style: Option<Option<ArtStyle>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    wrist_path: Option<WristPath>,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WristPath {
    pub start: u32,
    pub end: u32,
    #[serde(deserialize_with = "path_commands")]
    pub commands: Vec<PathCommand>,
}

// Omitted keeps the field from graph.json; JSON null clears it on this node.
fn override_field<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<Object<T>>::deserialize(d).map(|field| Some(field.map(|Object(value)| value)))
}

#[derive(Debug)]
pub(super) struct Edit {
    pub(super) deltas: NodeMotion,
    pub(super) facing: Option<Option<Facing>>,
    pub(super) style: Option<Option<ArtStyle>>,
    pub(super) wrist_path: Option<WristPath>,
}

pub(super) fn read(dir: &Path) -> Result<Option<Vec<u8>>, GraphError> {
    let path = dir.join("graph-edits.json");
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // A dangling symlink is not an absent sidecar.
            return match path.symlink_metadata() {
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
                _ => Err(GraphError::EditsRead(error)),
            };
        }
        Err(error) => return Err(GraphError::EditsRead(error)),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(GraphError::EditsRead)?;
    Ok(Some(bytes))
}

pub(super) fn parse(bytes: &[u8]) -> Result<BTreeMap<String, Edit>, GraphError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(GraphError::Invalid("graph-edits.json exceeds 1 MiB".into()));
    }
    type Row = Object<EditNode<String, Object<NodeMotion>>>;
    let Object(EditFile::<Row> { version, nodes }) =
        serde_json::from_slice(bytes).map_err(GraphError::EditsJson)?;
    if version != VERSION {
        return Err(GraphError::Invalid(format!(
            "unsupported graph-edits version {version} (expected {VERSION})"
        )));
    }
    if nodes.len() > MAX_NODES {
        return Err(GraphError::Invalid(format!(
            "graph-edits.json supports at most {MAX_NODES} node entries"
        )));
    }
    let mut edits = BTreeMap::new();
    for Object(EditNode {
        id,
        deltas: Object(deltas),
        facing,
        style,
        wrist_path,
    }) in nodes
    {
        if !valid_id(&id) {
            return Err(GraphError::Invalid(format!(
                "invalid graph edit node id '{id}'"
            )));
        }
        if let Some(field) = deltas.invalid_channel(true) {
            return Err(GraphError::Invalid(format!(
                "node '{id}' edit delta '{field}' exceeds supported limits"
            )));
        }
        if edits.contains_key(&id) {
            return Err(GraphError::Invalid(format!(
                "duplicate graph edit node id '{id}'"
            )));
        }
        edits.insert(id, Edit { deltas, facing, style, wrist_path });
    }
    Ok(edits)
}

pub(super) fn update(
    bytes: Option<&[u8]>,
    id: &str,
    property: &str,
    channel: Option<&Channel<f64>>,
    change: Change,
) -> Result<Vec<u8>, GraphError> {
    let new_node = || {
        Ok(EditNode {
            id,
            deltas: BTreeMap::from([(property, channel.ok_or_else(invalid_span)?)]),
            facing: None,
            style: None,
            wrist_path: None,
        })
    };
    let Some(bytes) = bytes else {
        return encode_file(new_node()?);
    };
    let nodes = node_entries(bytes)?;
    if let Some((index, fields)) = find_row(bytes, &nodes, id)? {
        let deltas = deltas_entries(bytes, &fields)?;
        let (span, replacement) = match (deltas.field(property), channel) {
            (Some(track), Some(channel)) => {
                let span = deltas.items[track].value.clone();
                if let Change::Delete(index) = change {
                    // Recovery must free space even when every other key is compact.
                    let keys = Entries::read(bytes, span.start, b'[')?;
                    keys.items.get(index).ok_or_else(invalid_span)?;
                    (keys.remove(index), Vec::new())
                } else if let Change::Delta(index) = change {
                    let keys = Entries::read(bytes, span.start, b'[')?;
                    let key = keys.items.get(index).ok_or_else(invalid_span)?;
                    let fields = Entries::read(bytes, key.value.start, b'[')?;
                    let delta = &fields.items.get(1).ok_or_else(invalid_span)?.value;
                    let mut value = encode(&channel.keys()[index].1)?;
                    // A whole-number delta fits wherever its compact integer token fit.
                    // Keep negative zero as a float so its sign round-trips.
                    if value.ends_with(b".0") && value != b"-0.0" {
                        value.truncate(value.len() - 2);
                    }
                    (delta.clone(), value)
                } else {
                    (span, encode(channel)?)
                }
            }
            (None, Some(channel)) => deltas.append(encode_field(property, channel)?),
            // Drop a row only when it has no overrides besides these deltas.
            (Some(_), None) if deltas.items.len() == 1 && fields.items.len() == 2 => {
                (nodes.remove(index), Vec::new())
            }
            (Some(track), None) => (deltas.remove(track), Vec::new()),
            (None, None) => return Err(invalid_span()),
        };
        return splice(bytes, span, &replacement);
    }
    let (span, replacement) = nodes.append(encode(&new_node()?)?);
    splice(bytes, span, &replacement)
}

pub(super) fn update_facing(
    bytes: Option<&[u8]>,
    id: &str,
    facing: Option<Option<Facing>>,
) -> Result<Vec<u8>, GraphError> {
    let row = EditNode {
        id,
        deltas: BTreeMap::new(),
        facing,
        style: None,
        wrist_path: None,
    };
    update_override(bytes, &row, "facing", row.facing.as_ref())
}

pub(super) fn update_style(
    bytes: Option<&[u8]>,
    id: &str,
    style: Option<Option<ArtStyle>>,
) -> Result<Vec<u8>, GraphError> {
    let row = EditNode {
        id,
        deltas: BTreeMap::new(),
        facing: None,
        style,
        wrist_path: None,
    };
    update_override(bytes, &row, "style", row.style.as_ref())
}

pub(super) fn update_wrist_path(
    bytes: Option<&[u8]>,
    id: &str,
    path: WristPath,
) -> Result<Vec<u8>, GraphError> {
    let row = EditNode {
        id,
        deltas: BTreeMap::new(),
        facing: None,
        style: None,
        wrist_path: Some(path),
    };
    update_override(bytes, &row, "wrist_path", row.wrist_path.as_ref())
}

fn update_override(
    bytes: Option<&[u8]>,
    row: &EditNode<&str, BTreeMap<&str, ()>>,
    name: &str,
    value: Option<&impl Serialize>,
) -> Result<Vec<u8>, GraphError> {
    let Some(bytes) = bytes else {
        return encode_file(row);
    };
    let nodes = node_entries(bytes)?;
    let (span, replacement) = if let Some((index, fields)) = find_row(bytes, &nodes, row.id)? {
        match (fields.field(name), value) {
            (Some(field), Some(value)) => (fields.items[field].value.clone(), encode(value)?),
            (None, Some(value)) => fields.append(encode_field(name, value)?),
            // Drop the row only if this is its sole override and it has no deltas.
            (Some(_), None)
                if fields.items.len() == 3 && deltas_entries(bytes, &fields)?.items.is_empty() =>
            {
                (nodes.remove(index), Vec::new())
            }
            (Some(field), None) => (fields.remove(field), Vec::new()),
            (None, None) => return Err(invalid_span()),
        }
    } else {
        nodes.append(encode(row)?)
    };
    splice(bytes, span, &replacement)
}

fn node_entries(bytes: &[u8]) -> Result<Entries, GraphError> {
    let root = Entries::read(bytes, 0, b'{')?;
    let field = root.field("nodes").ok_or_else(invalid_span)?;
    Entries::read(bytes, root.items[field].value.start, b'[')
}

fn deltas_entries(bytes: &[u8], fields: &Entries) -> Result<Entries, GraphError> {
    let field = fields.field("deltas").ok_or_else(invalid_span)?;
    Entries::read(bytes, fields.items[field].value.start, b'{')
}

fn find_row(bytes: &[u8], nodes: &Entries, id: &str) -> Result<Option<(usize, Entries)>, GraphError> {
    for (index, row) in nodes.items.iter().enumerate() {
        let fields = Entries::read(bytes, row.value.start, b'{')?;
        let field = fields.field("id").ok_or_else(invalid_span)?;
        let row_id: String = serde_json::from_slice(&bytes[fields.items[field].value.clone()])
            .map_err(GraphError::EditsJson)?;
        if row_id == id {
            return Ok(Some((index, fields)));
        }
    }
    Ok(None)
}

fn encode_file(value: impl Serialize) -> Result<Vec<u8>, GraphError> {
    encode(&EditFile {
        version: VERSION,
        nodes: vec![value],
    })
}

fn encode_field(name: &str, value: &impl Serialize) -> Result<Vec<u8>, GraphError> {
    let mut entry = encode(&name)?;
    entry.push(b':');
    entry.extend(encode(value)?);
    Ok(entry)
}

fn encode(value: &impl Serialize) -> Result<Vec<u8>, GraphError> {
    serde_json::to_vec(value).map_err(GraphError::EditsJson)
}

fn splice(bytes: &[u8], span: Range<usize>, replacement: &[u8]) -> Result<Vec<u8>, GraphError> {
    let size = bytes.len() - span.len() + replacement.len();
    // Only reclaim outer whitespace when needed. No track bytes are padding.
    let (prefix, suffix) = (&bytes[..span.start], &bytes[span.end..]);
    let (prefix, suffix) = if size > MAX_FILE_BYTES {
        (prefix.trim_ascii_start(), suffix.trim_ascii_end())
    } else {
        (prefix, suffix)
    };
    let size = prefix.len() + replacement.len() + suffix.len();
    if size > MAX_FILE_BYTES {
        return Err(GraphError::Invalid(
            "1 MiB limit. Delete unused keys and retry.".into(),
        ));
    }
    let mut candidate = Vec::with_capacity(size);
    candidate.extend_from_slice(prefix);
    candidate.extend_from_slice(replacement);
    candidate.extend_from_slice(suffix);
    Ok(candidate)
}

impl Graph {
    /// Read-only, validated adjustment channels for this graph.
    pub fn edit_motion(&self, id: &str) -> Option<&NodeMotion> {
        self.edits.get(id).map(|edit| &edit.deltas)
    }

    /// One diagnostic per sidecar ID absent from the scene, in ascending ID order.
    pub fn warnings(&self) -> impl Iterator<Item = String> + '_ {
        self.edits
            .keys()
            .filter(|id| self.node(id).is_none())
            .map(|id| format!("graph edit targets missing node '{id}'"))
    }
}
