//! Character paint edits share the validated graph snapshots used by manual keys.
use super::Workspace;
use trazempo_pose::graph::{ArtStyle, Node};

impl<'a> Workspace<'a> {
    fn style_instance(&self, id: &str) -> Option<&Node> {
        // An SDK character instance has a namespaced hip group parented to
        // its root. Neither a shape nor a matching prefix alone is a rig.
        if id.is_empty() || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
            return None;
        }
        let graph = self.current_graph();
        let root = graph.node(id)?;
        let hip = graph.node(&format!("{id}--hip"))?;
        let group = |node: &Node| {
            node.shape().is_none()
                && node.arm().is_none()
                && node.socket().is_none()
                && node.visual_link().is_none()
        };
        (hip.parent() == Some(id) && group(root) && group(hip)).then_some(root)
    }

    fn require_style_edit(&self) -> Result<(), String> {
        self.require_paused().map_err(|error| error.to_string())?;
        if self.dragging() {
            return Err("Finish or cancel the drag before editing a character.".into());
        }
        Ok(())
    }

    fn require_editable_style_root(&self, id: &str) -> Result<(), String> {
        if !self.layers.iter().any(|layer| layer.id == id && layer.effective.selectable()) {
            return Err(format!("Character instance '{id}' is hidden or locked."));
        }
        Ok(())
    }

    /// The nearest editable instance along the selected layer's paint lineage.
    pub(crate) fn style_target(&self) -> Result<&'a str, String> {
        self.require_style_edit()?;
        let graph = self.graph; // Style and motion edits do not change this topology.
        let selected = self.selected_id().and_then(|id| graph.node(id));
        let lineage = std::iter::successors(selected, |node| {
            node.visual_link().or_else(|| node.parent()).and_then(|id| graph.node(id))
        });
        // A parent edge can return to a visual link even though each relation
        // is validated separately. No acyclic traversal needs more visits than nodes.
        let id = lineage.take(self.layers.len()).map(Node::id)
            .find(|id| self.style_instance(id).is_some())
            .ok_or("Select a character or one of its layers.")?;
        self.require_editable_style_root(id)?;
        Ok(id)
    }

    /// The displayed character's explicit style (as opposed to inherited paint).
    pub fn character_style(&self, id: &str) -> Option<ArtStyle> {
        self.style_instance(id)?.style()
    }

    /// Apply a style to one instance as a single undoable edit. `None` clears
    /// the explicit style, leaving the node to inherit its surroundings.
    pub fn set_character_style(&mut self, id: &str, style: Option<ArtStyle>) -> Result<bool, String> {
        self.require_style_edit()?;
        let root = self.style_instance(id).ok_or("Choose a character instance ID.")?;
        self.require_editable_style_root(id)?;
        if root.style() == style {
            return Ok(false);
        }
        let candidate = self.committed_graph()
            .with_style_adjustment(id, style)
            .map_err(|error| error.to_string())?;
        self.validate_edit(&candidate).map_err(|error| error.to_string())?;
        self.edits.commit(candidate);
        Ok(true)
    }
}
