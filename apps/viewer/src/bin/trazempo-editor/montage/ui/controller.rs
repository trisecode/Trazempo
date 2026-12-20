//! Non-AppKit editing state. The model alone validates and persists changes.
use super::navigation;
use std::path::{Path, PathBuf};
use trazempo_pose::sequence::{Composition, Exposure, Sequence, SequenceEditor, Transition};
use trazempo_viewer::RenderResult;

#[derive(PartialEq, Eq)]
struct ShotState {
    id: String,
    trim: (u32, u32),
    transition: Option<Transition>,
}

fn snapshot(sequence: &Sequence) -> Vec<ShotState> {
    sequence
        .shots()
        .iter()
        .map(|shot| ShotState {
            id: shot.id().to_owned(),
            trim: (shot.in_frame(), shot.out_frame()),
            transition: shot.transition(),
        })
        .collect()
}

pub(super) enum Edit {
    Move(i32),
    Trim(u32, u32),
    Transition(Option<Transition>),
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
}
