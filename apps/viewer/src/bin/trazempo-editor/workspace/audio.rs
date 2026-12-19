//! In-memory history of committed audio snapshots, independent of graph edits.
use super::Workspace;
use trazempo_pose::audio_project::{AudioDocument, AudioEdit};
use trazempo_viewer::RenderResult;

pub(super) struct History {
    current: AudioDocument,
    undo: Vec<AudioDocument>,
    redo: Vec<AudioDocument>,
}

impl History {
    pub(super) fn new(current: AudioDocument) -> Self {
        Self {
            current,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
}

#[allow(dead_code, reason = "The timeline controls are wired separately.")]
impl Workspace<'_> {
    pub fn audio_document(&self) -> Option<&AudioDocument> {
        self.audio.as_ref().map(|audio| &audio.current)
    }

    /// Commit a validated move or trim. Does not change the playback device.
    pub fn edit_audio(&mut self, edit: AudioEdit<'_>) -> RenderResult<bool> {
        let Some(audio) = &mut self.audio else {
            return Ok(false);
        };
        let next = audio.current.edited(edit)?;
        // An edit can change position or source range, but not placement order
        // or membership. Ignore serialization-only changes on a no-op.
        if audio
            .current
            .placements()
            .zip(next.placements())
            .all(|(before, after)| before.start == after.start && before.source == after.source)
        {
            return Ok(false);
        }
        audio.undo.push(std::mem::replace(&mut audio.current, next));
        audio.redo.clear();
        Ok(true)
    }

    pub fn undo_audio(&mut self) -> bool {
        self.restore_audio(false)
    }

    pub fn redo_audio(&mut self) -> bool {
        self.restore_audio(true)
    }

    fn restore_audio(&mut self, redo: bool) -> bool {
        let Some(audio) = &mut self.audio else {
            return false;
        };
        let (from, to) = if redo {
            (&mut audio.redo, &mut audio.undo)
        } else {
            (&mut audio.undo, &mut audio.redo)
        };
        let Some(next) = from.pop() else {
            return false;
        };
        to.push(std::mem::replace(&mut audio.current, next));
        true
    }
}
