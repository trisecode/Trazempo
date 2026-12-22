//! Stateless editor seeks. Evaluate the same saved pose as the single-shot editor.
use crate::workspace::project::OpenedProject;
use trazempo_pose::sequence::{Composition, Exposure, Sequence};
use trazempo_viewer::RenderResult;

use std::{collections::VecDeque, path::PathBuf};
use trazempo_pose::graph::Graph;
use trazempo_viewer::graph_stage::editor as raster;

/// One per playback or export. Keep only the two sides of a cut or blend.
pub(crate) struct Renderer {
    recent: VecDeque<(PathBuf, Graph)>,
}

impl Renderer {
    pub(crate) fn new() -> Self {
        Self {
            recent: VecDeque::new(),
        }
    }

    fn source(&mut self, sequence: &Sequence, exposure: Exposure) -> RenderResult<Vec<u8>> {
        let path = sequence.shots()[exposure.shot_index].project_dir();
        if let Some(i) = self.recent.iter().position(|(p, _)| p == path) {
            self.recent.swap(0, i);
        } else {
            if self.recent.len() == 2 {
                self.recent.pop_back();
            }
            let project = open_source(path)?;
            let workspace = project.workspace()?;
            let graph = workspace.display_graph().into_owned();
            self.recent.push_front((path.to_owned(), graph));
        }
        let graph = &self.recent[0].1;
        let canvas = sequence.canvas();
        if graph.canvas() != canvas || graph.fps() != sequence.fps() {
            return Err("shot format changed; reopen the sequence".into());
        }
        let seconds = f64::from(exposure.local_frame) / f64::from(sequence.fps());
        if seconds >= graph.duration() {
            return Err("shot duration changed; reopen the sequence".into());
        }
        let len = canvas.width as usize * canvas.height as usize * 4;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(len)?;
        pixels.resize(len, 0);
        let entries = graph
            .sample(seconds)?
            .into_iter()
            .map(|entry| (entry, true));
        raster::render_at(graph, seconds, &mut pixels, entries)?;
        Ok(pixels)
    }

    pub(crate) fn render(&mut self, sequence: &Sequence, global: u64) -> RenderResult<Vec<u8>> {
        match sequence.clock().composition(global) {
            Some(Composition::Single(exposure)) => self.source(sequence, exposure),
            Some(Composition::Blend(blend)) => {
                let mut pixels = self.source(sequence, blend.outgoing)?;
                blend.mix_rgba(&mut pixels, &self.source(sequence, blend.incoming)?)?;
                Ok(pixels)
            }
            None => Err("frame outside sequence".into()),
        }
    }
}

fn source(sequence: &Sequence, exposure: Exposure) -> RenderResult<Vec<u8>> {
    let shot = &sequence.shots()[exposure.shot_index];
    let project = open_source(shot.project_dir())?;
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

// Recheck static paths when loading a shot. This does not lock the filesystem;
// the source tree must remain stable for the duration of playback or export.
pub(super) fn open_source(path: &std::path::Path) -> RenderResult<OpenedProject> {
    for dir in path.ancestors() {
        if dir.symlink_metadata()?.is_symlink() {
            return Err(format!("linked project directory: {}", dir.display()).into());
        }
    }
    for name in [
        "graph.json",
        "graph-edits.json",
        "audio.json",
        "contacts.json",
        "dialogue.json",
        "editor-history.bin",
    ] {
        let file = path.join(name);
        match file.symlink_metadata() {
            Ok(meta) if meta.is_file() => (),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound && name != "graph.json" => (),
            _ => return Err(format!("expected a regular file: {}", file.display()).into()),
        }
    }
    OpenedProject::open(path)
}

/// Validate even shots a device-clock jump could skip. Retain no decoded media.
pub(crate) fn preflight(
    sequence: &Sequence,
    exporting: bool,
    mut check: impl FnMut() -> std::io::Result<()>,
) -> RenderResult<()> {
    let mut durations = std::collections::HashMap::new();
    let clock = sequence.clock();
    for (i, shot) in sequence.shots().iter().enumerate() {
        check()?;
        let path = shot.project_dir();
        let duration = match durations.get(path) {
            Some(&duration) => duration,
            None => {
                let start = clock.shot_start(i).expect("indexed shot");
                let project = open_source(path)
                    .map_err(|e| format!("shot {:?} at frame {start}: {e}", shot.id()))?;
                if exporting && let Some(warning) = project.opaque_dialogue_warning() {
                    return Err(
                        format!("{}: {warning}", path.join("dialogue.json").display()).into(),
                    );
                }
                let graph = project.graph();
                if graph.canvas() != sequence.canvas() || graph.fps() != sequence.fps() {
                    return Err(format!(
                        "shot {:?} format changed; reopen the sequence",
                        shot.id()
                    )
                    .into());
                }
                project.workspace()?;
                let duration = graph.duration();
                durations.insert(path, duration);
                duration
            }
        };
        if f64::from(shot.out_frame() - 1) / f64::from(sequence.fps()) >= duration {
            return Err(
                format!("shot {:?} duration changed; reopen the sequence", shot.id()).into(),
            );
        }
    }
    Ok(())
}
