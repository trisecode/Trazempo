use super::{GraphError, Node, node_index, valid_id};

pub(super) fn source<'a>(node: &'a Node, nodes: &'a [Node]) -> &'a Node {
    node.visual_link().map_or(node, |id| {
        &nodes[node_index(nodes, id).expect("validated visual link")]
    })
}

pub(super) fn validate(node: &Node, nodes: &[Node]) -> Result<(), GraphError> {
    let Some(id) = node.visual_link() else {
        return Ok(());
    };
    let invalid = |reason| GraphError::Invalid(format!("node '{}' {reason}", node.id()));
    if !valid_id(id) {
        return Err(invalid(
            "visual_link ID must be 1–64 ASCII letters, digits, hyphens or underscores",
        ));
    }
    if id == node.id() {
        return Err(invalid("cannot link to itself"));
    }
    let source = node_index(nodes, id)
        .map(|index| &nodes[index])
        .ok_or_else(|| {
            GraphError::Invalid(format!(
                "node '{}' refers to missing visual_link source '{id}'",
                node.id()
            ))
        })?;
    if source.visual_link().is_some() {
        return Err(invalid("cannot link to a visual link"));
    }
    if source.parent_space_target() {
        return Err(invalid("visual_link cannot use a parent_space_target source"));
    }
    if node.pivot.is_some()
        || node.motion.is_some()
        || node.arm.is_some()
        || node.max_stretch.is_some()
        || node.parent_space_target.is_some()
        || node.socket.is_some()
    {
        return Err(invalid("visual_link cannot override source motion or rig fields"));
    }
    if source.socket().is_some() {
        // Compare arm IDs without resolving parent links that may not have
        // been validated yet. Either parent can itself be a visual arm.
        let arm_id = |child: &Node| {
            let parent = &nodes[node_index(nodes, child.parent()?)?];
            Some(parent.visual_link().unwrap_or(parent.id()))
        };
        if arm_id(node) != arm_id(source) {
            return Err(invalid("visual_link requires the source socket's arm as its parent"));
        }
    }
    Ok(())
}

pub(super) fn validate_adjustment(node: &Node) -> Result<(), GraphError> {
    if let Some(source) = node.visual_link() {
        return Err(GraphError::Invalid(format!(
            "graph edit targets visual link '{}'; edit its source '{source}' instead",
            node.id()
        )));
    }
    Ok(())
}
