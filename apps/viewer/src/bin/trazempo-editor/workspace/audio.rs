//! In-memory audio history; a dialogue workspace rebakes with each snapshot.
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
        let Some(audio) = &self.audio else {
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
        let rebake = self.stage_audio_rebake(&next)?;
        let audio = self.audio.as_mut().unwrap();
        audio.undo.push(std::mem::replace(&mut audio.current, next));
        audio.redo.clear();
        if let Some(rebake) = rebake {
            self.install_rebake(rebake);
        }
        Ok(true)
    }

    pub fn undo_audio(&mut self) -> bool {
        self.restore_audio(false)
    }

    pub fn redo_audio(&mut self) -> bool {
        self.restore_audio(true)
    }

    fn restore_audio(&mut self, redo: bool) -> bool {
        let Some(audio) = &self.audio else {
            return false;
        };
        let from = if redo { &audio.redo } else { &audio.undo };
        let Some(next) = from.last().cloned() else {
            return false;
        };
        let Ok(rebake) = self.stage_audio_rebake(&next) else {
            return false;
        };
        let audio = self.audio.as_mut().unwrap();
        let (from, to) = if redo {
            (&mut audio.redo, &mut audio.undo)
        } else {
            (&mut audio.undo, &mut audio.redo)
        };
        to.push(std::mem::replace(&mut audio.current, from.pop().unwrap()));
        if let Some(rebake) = rebake {
            self.install_rebake(rebake);
        }
        true
    }
}
