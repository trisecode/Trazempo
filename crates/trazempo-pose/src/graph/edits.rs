use super::{Graph, GraphError, MAX_FILE_BYTES, MAX_NODES, NodeMotion, Object, VERSION, valid_id};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    path::Path,
};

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

pub(super) fn encode<D: Serialize>(nodes: BTreeMap<&str, D>) -> Result<Vec<u8>, GraphError> {
    let nodes = nodes
        .into_iter()
        .map(|(id, deltas)| EditNode { id, deltas })
        .collect();
    let file = EditFile {
        version: VERSION,
        nodes,
    };
    serde_json::to_vec(&file).map_err(GraphError::EditsJson)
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
