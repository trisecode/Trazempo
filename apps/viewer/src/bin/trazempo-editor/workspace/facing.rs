//! Character-facing overrides use the same snapshots as manual motion keys.
use super::Workspace;
use trazempo_pose::graph::{Facing, Node};

impl Workspace<'_> {
    fn facing_instance(&self, id: &str) -> Option<&Node> {
        // SDK instance roots are ASCII namespaces. Verify the hip belongs to
        // this root, not just that a similarly named node exists in the scene.
        if id.is_empty() || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
            return None;
        }
        let graph = self.current_graph();
        let root = graph.node(id)?;
        let hip = graph.node(&format!("{id}--hip"))?;
        let regular_group = |node: &Node| {
            node.shape().is_none()
                && node.arm().is_none()
                && node.socket().is_none()
                && node.visual_link().is_none()
        };
        (hip.parent() == Some(id) && regular_group(root) && regular_group(hip)).then_some(root)
    }

    /// The displayed instance's effective facing; no track means implicit right.
    pub fn character_facing(&self, id: &str) -> Option<Facing> {
        self.facing_instance(id)?.facing().cloned()
    }

    /// Replace an instance's complete facing track as a single undoable edit.
    /// The authored scene is unchanged; `None` makes the instance face right with no turns.
    pub fn set_character_facing(&mut self, id: &str, facing: Option<Facing>) -> Result<bool, String> {
        self.require_paused().map_err(|error| error.to_string())?;
        if self.dragging() {
            return Err("Finish or cancel the drag before editing a character.".into());
        }
        let root = self
            .facing_instance(id)
            .ok_or("Choose a character instance ID.")?;
        if !self
            .layers
            .iter()
            .any(|layer| layer.id == id && layer.effective.selectable())
        {
            return Err(format!("Character instance '{id}' is hidden or locked."));
        }
        if root.facing() == facing.as_ref() {
            return Ok(false);
        }
        let candidate = self
            .committed_graph()
            .with_facing_adjustment(id, facing)
            .map_err(|error| error.to_string())?;
        self.validate_edit(&candidate)
            .map_err(|error| error.to_string())?;
        self.edits.commit(candidate);
        Ok(true)
    }
}
