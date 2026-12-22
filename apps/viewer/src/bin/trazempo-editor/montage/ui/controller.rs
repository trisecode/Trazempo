//! Non-AppKit editing state. The model alone validates and persists changes.
use super::{navigation, preview};
use std::path::{Path, PathBuf};
use trazempo_pose::{
    audio_project::load_mixer,
    sequence::{Composition, Exposure, Sequence, SequenceEditor, SequenceError, Transition},
};
use trazempo_viewer::RenderResult;

#[derive(PartialEq, Eq)]
struct ShotState {
    id: String,
    project: PathBuf,
    trim: (u32, u32),
    transition: Option<Transition>,
}

fn snapshot(sequence: &Sequence) -> Vec<ShotState> {
    sequence
        .shots()
        .iter()
        .map(|shot| ShotState {
            id: shot.id().to_owned(),
            project: shot.project_dir().to_owned(),
            trim: (shot.in_frame(), shot.out_frame()),
            transition: shot.transition(),
        })
        .collect()
}

pub(super) enum Edit {
    Move(i32),
    Trim(u32, u32),
    Transition(Option<Transition>),
    ReplaceSource(String),
    Undo,
    Redo,
}

pub(super) struct Controller {
    editor: SequenceEditor,
    saved: Vec<ShotState>,
    pub(super) selected: usize,
    pub(super) global: u64,
}

impl Controller {
    pub(super) fn open(root: &Path) -> RenderResult<Self> {
        let editor = SequenceEditor::open(root)?;
        Ok(Self {
            saved: snapshot(editor.sequence()),
            editor,
            selected: 0,
            global: 0,
        })
    }

    pub(super) fn root(&self) -> &Path {
        self.editor.root()
    }

    pub(super) fn sequence(&self) -> &Sequence {
        self.editor.sequence()
    }

    pub(super) fn dirty(&self) -> bool {
        snapshot(self.sequence()) != self.saved
    }

    pub(super) fn seek(&mut self, frame: u64) {
        self.global = navigation::clamp_global(frame, self.sequence().clock().frame_count());
    }

    pub(super) fn step(&mut self, by: i64) {
        self.global = navigation::step(self.global, by, self.sequence().clock().frame_count());
    }

    pub(super) fn select(&mut self, index: usize) {
        if let Some(start) = self.sequence().clock().shot_start(index) {
            self.selected = index;
            self.global = start;
        }
    }

    pub(super) fn save(&mut self) -> RenderResult<PathBuf> {
        let path = self.editor.save_copy()?;
        self.saved = snapshot(self.sequence());
        Ok(path)
    }

    pub(super) fn edit(&mut self, edit: Edit) -> Result<bool, String> {
        if let Edit::ReplaceSource(project) = &edit {
            return self.replace_source(project);
        }
        let sequence = self.sequence();
        let selected = self.selected;
        let selected_id = sequence.shots()[selected].id().to_owned();
        let anchor = sequence
            .clock()
            .composition(self.global)
            .map(|composition| {
                let Exposure {
                    shot_index,
                    local_frame,
                } = match composition {
                    Composition::Single(exposure) => exposure,
                    Composition::Blend(blend) if blend.incoming.shot_index == selected => {
                        blend.incoming
                    }
                    Composition::Blend(blend) => blend.outgoing,
                };
                (sequence.shots()[shot_index].id().to_owned(), local_frame)
            });
        let mutation = match edit {
            Edit::Move(by) => {
                let dest = selected
                    .checked_add_signed(by as isize)
                    .filter(|&index| index < sequence.shots().len());
                let Some(dest) = dest else { return Ok(false) };
                self.editor.move_shot(selected, dest)
            }
            Edit::Trim(start, end) => self.editor.trim(selected, start, end),
            Edit::Transition(value) => self.editor.set_transition(selected, value),
            Edit::ReplaceSource(_) => unreachable!("handled before anchoring"),
            Edit::Undo if !self.editor.undo() => return Ok(false),
            Edit::Redo if !self.editor.redo() => return Ok(false),
            Edit::Undo | Edit::Redo => Ok(()),
        };
        mutation.map_err(|error| error.to_string())?;
        let sequence = self.editor.sequence();
        let locate = |id: &str| sequence.shots().iter().position(|shot| shot.id() == id);
        self.selected = locate(&selected_id).unwrap_or(0);
        let clock = sequence.clock();
        self.global = anchor
            .and_then(|(id, local)| {
                let index = locate(&id)?;
                let shot = &sequence.shots()[index];
                Some(navigation::anchor_global(
                    clock.shot_start(index)?,
                    shot.in_frame(),
                    shot.out_frame(),
                    local,
                ))
            })
            .unwrap_or_else(|| navigation::clamp_global(self.global, clock.frame_count()));
        Ok(true)
    }

    fn replace_source(&mut self, project: &str) -> Result<bool, String> {
        let project = relative_source(self.root(), project)?;
        self.editor
            .replace_source(self.selected, project, |path| {
                // Reuse the preview's path checks and workspace validation.
                let invalid = |error: Box<dyn std::error::Error>| {
                    SequenceError::Invalid(error.to_string())
                };
                let opened = preview::open_source(path).map_err(invalid)?;
                load_mixer(path).map_err(|source| SequenceError::Audio {
                    project: path.to_owned(),
                    source,
                })?;
                opened.workspace().map_err(invalid)?;
                Ok(())
            })
            .map_err(|error| error.to_string())
    }
}

fn relative_source<'a>(root: &Path, project: &'a str) -> Result<&'a str, String> {
    if !project.starts_with('/') {
        return Ok(project);
    }
    // Keep the raw suffix for the manifest validator; Path components would
    // normalize away invalid separators or dot components.
    root.to_str()
        .and_then(|root| project.strip_prefix(root.trim_end_matches('/')))
        .and_then(|suffix| suffix.strip_prefix('/'))
        .ok_or_else(|| "Choose a source directory inside the montage folder.".into())
}
