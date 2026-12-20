//! Entry point for an ordered montage, distinct from a single graph workspace.
#[path = "montage/movie.rs"]
mod movie;
#[path = "montage/play.rs"]
mod play;
#[path = "montage/preview.rs"]
mod preview;
#[path = "montage/ui.rs"]
mod ui;

use preview::render;

pub(super) fn run(root: &std::path::Path) -> trazempo_viewer::RenderResult<()> {
    ui::run(root)
}
