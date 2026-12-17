use super::{
    Graph, GraphError, MAX_FILE_BYTES, MAX_NODES, NodeMotion, Object, VERSION, keys::Change,
    valid_id,
};
use crate::timeline::Channel;
use serde::{Deserialize, Serialize};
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

pub(super) fn parse(bytes: &[u8]) -> Result<BTreeMap<String, NodeMotion>, GraphError> {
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
        edits.insert(id, deltas);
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
        })
    };
    let Some(bytes) = bytes else {
        return encode(&EditFile {
            version: VERSION,
            nodes: vec![new_node()?],
        });
    };
    let root = Entries::read(bytes, 0, b'{')?;
    let nodes_field = root.field("nodes").ok_or_else(invalid_span)?;
    let nodes = Entries::read(bytes, root.items[nodes_field].value.start, b'[')?;
    for (index, row) in nodes.items.iter().enumerate() {
        let fields = Entries::read(bytes, row.value.start, b'{')?;
        let id_field = fields.field("id").ok_or_else(invalid_span)?;
        let row_id: String = serde_json::from_slice(&bytes[fields.items[id_field].value.clone()])
            .map_err(GraphError::EditsJson)?;
        if row_id != id {
            continue;
        }
        let deltas_field = fields.field("deltas").ok_or_else(invalid_span)?;
        let deltas = Entries::read(bytes, fields.items[deltas_field].value.start, b'{')?;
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
            (None, Some(channel)) => {
                let mut entry = encode(&property)?;
                entry.push(b':');
                entry.extend(encode(channel)?);
                deltas.append(entry)
            }
            (Some(_), None) if deltas.items.len() == 1 => (nodes.remove(index), Vec::new()),
            (Some(track), None) => (deltas.remove(track), Vec::new()),
            (None, None) => return Err(invalid_span()),
        };
        return splice(bytes, span, &replacement);
    }
    let (span, replacement) = nodes.append(encode(&new_node()?)?);
    splice(bytes, span, &replacement)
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
        self.edits.get(id)
    }

    /// One diagnostic per sidecar ID absent from the scene, in ascending ID order.
    pub fn warnings(&self) -> impl Iterator<Item = String> + '_ {
        self.edits
            .keys()
            .filter(|id| self.node(id).is_none())
            .map(|id| format!("graph edit targets missing node '{id}'"))
    }
}
