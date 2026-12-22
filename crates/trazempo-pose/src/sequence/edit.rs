use super::{
    Sequence, SequenceError, Shot, Transition, copy, resolve_root, validate_transition,
    validate_trim,
};
use std::{
    collections::VecDeque,
    mem,
    path::{Path, PathBuf},
};

const HISTORY_LIMIT: usize = 32;

/// In-memory montage edits. Source projects and the opened manifest are never
/// written; callers can clone the current [`Sequence`] to use it independently.
#[derive(Debug)]
pub struct SequenceEditor {
    root: PathBuf,
    sequence: Sequence,
    undo: VecDeque<Sequence>,
    redo: VecDeque<Sequence>,
}

impl SequenceEditor {
    pub fn open(root: &Path) -> Result<Self, SequenceError> {
        let root = resolve_root(root)?;
        let sequence = Sequence::open_resolved(&root)?;
        Ok(Self {
            root,
            sequence,
            undo: VecDeque::new(),
            redo: VecDeque::new(),
        })
    }

    pub fn sequence(&self) -> &Sequence {
        &self.sequence
    }

    /// Absolute path of the opened sequence directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Move a shot to its final zero-based position. Incoming transitions stay
    /// attached to their shots; an invalid new overlap or first shot rejects
    /// the entire move instead of dropping or modifying a transition.
    pub fn move_shot(&mut self, from: usize, to: usize) -> Result<(), SequenceError> {
        self.shot(from)?;
        self.shot(to)?;
        if from == to {
            return Ok(());
        }
        let mut next = self.sequence.clone();
        let shot = next.shots.remove(from);
        next.shots.insert(to, shot);
        let first = &next.shots[0];
        validate_transition(first.id(), true, first.transition())?;
        self.commit(next)
    }

    /// Set the half-open local range, using the source length validated on open.
    pub fn trim(&mut self, index: usize, start: u32, end: u32) -> Result<(), SequenceError> {
        let shot = self.shot(index)?;
        if (shot.in_frame, shot.out_frame) == (start, end) {
            return Ok(());
        }
        validate_trim(shot.id(), start, end, shot.source_frames)?;
        let mut next = self.sequence.clone();
        next.shots[index].in_frame = start;
        next.shots[index].out_frame = end;
        self.commit(next)
    }

    /// Adopt a project path relative to the sequence root, as in the manifest.
    /// Keep the shot's ID, order, trim and transition. Run the client's extra
    /// source checks (if any) only after validating the reference and before
    /// touching history. Return false for an unchanged reference.
    pub fn replace_source(
        &mut self,
        index: usize,
        project: &str,
        check: impl FnOnce(&Path) -> Result<(), SequenceError>,
    ) -> Result<bool, SequenceError> {
        let shot = self.shot(index)?;
        let (project_dir, source_frames) = self.sequence.validate_source(
            &self.root,
            shot.id(),
            project,
            (shot.in_frame, shot.out_frame),
        )?;
        if shot.project_dir == project_dir {
            return Ok(false);
        }
        check(&project_dir)?;
        let mut next = self.sequence.clone();
        next.shots[index].project_dir = project_dir;
        next.shots[index].source_frames = source_frames;
        self.commit(next)?;
        Ok(true)
    }

    /// Set the incoming overlap, or use `None` for a hard cut.
    pub fn set_transition(
        &mut self,
        index: usize,
        value: Option<Transition>,
    ) -> Result<(), SequenceError> {
        let shot = self.shot(index)?;
        if shot.transition == value {
            return Ok(());
        }
        validate_transition(shot.id(), index == 0, value)?;
        let mut next = self.sequence.clone();
        next.shots[index].transition = value;
        self.commit(next)
    }

    pub fn undo(&mut self) -> bool {
        restore(&mut self.sequence, &mut self.undo, &mut self.redo)
    }

    pub fn redo(&mut self) -> bool {
        restore(&mut self.sequence, &mut self.redo, &mut self.undo)
    }

    /// Validate a staged copy of the current montage and its source files,
    /// then publish it to an unused sibling (`-edited`, `-edited-2`, etc.).
    /// Keep the source tree and its parent stable while saving. Project files
    /// are read at save time; only in-memory sequence edits are snapshotted.
    /// Publication requires a filesystem and platform with an exclusive rename.
    pub fn save_copy(&self) -> Result<PathBuf, SequenceError> {
        copy::save(&self.root, &self.sequence)
    }

    fn shot(&self, index: usize) -> Result<&Shot, SequenceError> {
        self.sequence.shots.get(index).ok_or_else(|| {
            SequenceError::Invalid(format!("shot index {index} out of bounds"))
        })
    }

    fn commit(&mut self, next: Sequence) -> Result<(), SequenceError> {
        next.validate_overlaps()?;
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.undo.push_back(mem::replace(&mut self.sequence, next));
        self.redo.clear();
        Ok(())
    }
}

fn restore(
    sequence: &mut Sequence,
    from: &mut VecDeque<Sequence>,
    to: &mut VecDeque<Sequence>,
) -> bool {
    let Some(snapshot) = from.pop_back() else {
        return false;
    };
    to.push_back(mem::replace(sequence, snapshot));
    true
}
