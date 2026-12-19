//! In-memory audio history; a dialogue workspace rebakes with each snapshot.
use super::{Workspace, timeline::AudioRetry};
use trazempo_pose::{audio_mix::Mixer, audio_project::{AudioDocument, AudioEdit}};
use trazempo_viewer::{RenderResult, audio_transport::{AudioError, AudioTransport}};

type Factory<'a> = dyn Fn(&Mixer, u64) -> Result<AudioTransport, AudioError> + 'a;

pub(super) struct Playback<'a> {
    create: Box<Factory<'a>>,
    retry: AudioRetry,
    warning: Option<AudioError>,
}

impl<'a> Workspace<'a> {
    pub(super) fn set_dialogue_factory(&mut self, create: impl Fn(&Mixer, u64) -> Result<AudioTransport, AudioError> + 'a) {
        if let Some(output) = &mut self.playback { output.create = Box::new(create); }
    }

    pub(super) fn prepare_dialogue_output(
        &mut self, next: &AudioDocument, create: impl FnOnce(&Mixer, u64) -> Result<AudioTransport, AudioError>,
    ) -> RenderResult<Option<AudioError>> {
        self.playback.get_or_insert_with(|| Playback {
            create: Box::new(AudioTransport::new), retry: AudioRetry::default(), warning: None,
        });
        if self.preview.sample_audio_position().is_none() && !self.dialogue_retry().unwrap().should_retry_play(self) {
            return Ok(self.preview.enable_audio(&next.mixer(), create).err());
        }
        self.refresh_dialogue(Some(next), |_, mix, frames| create(mix, frames))
    }

    fn refresh_dialogue(&mut self, next: Option<&AudioDocument>, create: impl FnOnce(&Playback<'a>, &Mixer, u64) -> Result<AudioTransport, AudioError>) -> RenderResult<Option<AudioError>> {
        let Some(output) = self.playback.take() else { return Ok(None) };
        // Present the candidate mix only to the refresh. A fatal refresh error
        // must leave the current document paired with the previous transport.
        let prior = next.map(|next| std::mem::replace(&mut self.audio.as_mut().unwrap().current, next.clone()));
        let result = self.refresh_audio(&output.retry, |mix, frames| create(&output, mix, frames));
        if let Some(prior) = prior { self.audio.as_mut().unwrap().current = prior; }
        self.playback = Some(output);
        result
    }

    fn refresh_audio_edit(&mut self, next: &AudioDocument) -> RenderResult<()> {
        let warning = self.refresh_dialogue(Some(next), |output, mix, frames| (output.create)(mix, frames))?;
        if let Some(output) = &mut self.playback { output.warning = warning; }
        Ok(())
    }

    pub(crate) fn dialogue_retry(&self) -> Option<&AudioRetry> {
        self.playback.as_ref().map(|output| &output.retry)
    }

    pub(crate) fn desktop_audio(&mut self, retry: &AudioRetry, edited: bool) -> RenderResult<Option<AudioError>> {
        match (&mut self.playback, edited) {
            (Some(output), true) => Ok(output.warning.take()),
            (Some(_), false) => self.refresh_dialogue(None, |output, mix, frames| (output.create)(mix, frames)),
            (None, _) => self.refresh_audio(retry, AudioTransport::new),
        }
    }
}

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

    /// Commit a move or trim, refreshing dialogue playback at the same cursor.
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
        self.refresh_audio_edit(&next)?;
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
        if self.refresh_audio_edit(&next).is_err() { return false; }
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
