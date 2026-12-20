//! Stateless editor seeks. Evaluate the same saved pose as the single-shot editor.
use crate::workspace::project::OpenedProject;
use trazempo_pose::sequence::{Composition, Exposure, Sequence};
use trazempo_viewer::RenderResult;

fn source(sequence: &Sequence, exposure: Exposure) -> RenderResult<Vec<u8>> {
    let shot = &sequence.shots()[exposure.shot_index];
    let project = OpenedProject::open(shot.project_dir())?;
    let canvas = sequence.canvas();
    if project.graph().canvas() != canvas || project.graph().fps() != sequence.fps() {
        return Err("shot format changed; reopen the sequence".into());
    }
    let mut workspace = project.workspace()?;
    workspace.seek_frame(exposure.local_frame);
    if workspace.preview.frame() != exposure.local_frame {
        return Err("shot duration changed; reopen the sequence".into());
    }
    let len = canvas.width as usize * canvas.height as usize * 4;
    let mut pixels = Vec::new();
    pixels.try_reserve_exact(len)?;
    pixels.resize(len, 0);
    workspace.render_layers(&mut pixels)?;
    Ok(pixels)
}

pub(super) fn render(sequence: &Sequence, global: u64) -> RenderResult<Vec<u8>> {
    match sequence.clock().composition(global) {
        Some(Composition::Single(exposure)) => source(sequence, exposure),
        Some(Composition::Blend(blend)) => {
            let mut pixels = source(sequence, blend.outgoing)?;
            blend.mix_rgba(&mut pixels, &source(sequence, blend.incoming)?)?;
            Ok(pixels)
        }
        None => Err("frame outside sequence".into()),
    }
}
