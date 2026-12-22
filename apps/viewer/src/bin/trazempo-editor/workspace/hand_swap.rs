use super::Workspace;
use trazempo_pose::graph::PathCommand;
use trazempo_viewer::RenderResult;

impl<'a> Workspace<'a> {
    pub(crate) fn hand_drawing_target(&self) -> Option<&'a str> {
        self.selected_id().filter(|id| self.graph.is_wrist_path(id))
    }

    pub fn swap_hand_drawing(&mut self, start: &str, end: &str, json: &str) -> RenderResult<bool> {
        self.require_paused()?;
        if self.dragging() {
            return Err("Finish or cancel the drag before swapping a drawing.".into());
        }
        let id = self.hand_drawing_target().ok_or("Select a wrist path first.")?;
        let frame = |text: &str| {
            text.trim().parse::<u32>().map_err(|_| "Enter whole, non-negative local frames.")
        };
        let frames = frame(start)?..frame(end)?;
        let commands = PathCommand::parse_drawing(json)?;
        let current = self.committed_graph();
        let graph = current.with_wrist_path(id, frames, commands)?;
        if current.adjustment_bytes() == graph.adjustment_bytes() {
            return Ok(false);
        }
        self.validate_edit(&graph)?;
        self.edits.commit(graph);
        Ok(true)
    }
}
