//! Rebuild only dialogue base motion; keep score and graph changes atomic.
use super::Workspace;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};
use trazempo_pose::{
    audio_project::AudioDocument,
    graph::{DialogueClip, Graph},
};
use trazempo_viewer::{
    RenderResult,
    dialogue::{Dialogue, Edit, MarkState},
};

pub(super) struct Score {
    model: Dialogue,
    pub(super) base: Graph,
}

pub(super) struct Rebake {
    base: Graph,
    committed: Option<Graph>,
}

#[allow(dead_code, reason = "The timeline controls are wired separately.")]
impl Workspace<'_> {
    pub fn dialogue(&self) -> Option<&Dialogue> {
        self.dialogue.as_ref().map(|score| &score.model)
    }

    pub fn edit_dialogue(&mut self, clip: &str, mut edit: Edit<'_>) -> RenderResult<bool> {
        let Some(score) = &self.dialogue else {
            return Ok(false);
        };
        self.require_dialogue_edit()?;
        let audio = self.audio_document().ok_or("dialogue requires validated audio")?;
        // Stage through the existing score validator. In particular, a failed
        // bake must not clear the real score's redo stack or evict its oldest undo.
        let mut candidate = Dialogue::new(score.model.bindings().cloned().collect(), |id| {
            audio.voice_clip(id).map(|voice| voice.asset_frames)
        })?;
        let trial = match &mut edit {
            Edit::Move { id, source_sample } => Edit::Move { id, source_sample: *source_sample },
            Edit::Change { id, viseme } => Edit::Change { id, viseme: *viseme },
            Edit::Lock { id, locked } => Edit::Lock { id, locked: *locked },
            Edit::Regenerate(marks) => Edit::Regenerate(std::mem::take(marks)),
        };
        if !candidate.apply(clip, trial)? {
            return Ok(false);
        }
        let base = bake(self.graph, &candidate, audio)?;
        let next = self.stage_rebake(base)?;
        // Copy a replacement proposal only after the model enforces its bounds.
        if let Edit::Regenerate(marks) = &mut edit {
            marks.clone_from(&candidate.bindings().find(|binding| binding.clip_id == clip)
                .expect("validated dialogue clip").generated);
        }
        self.dialogue.as_mut().unwrap().model.apply(clip, edit)?;
        self.install_rebake(next);
        Ok(true)
    }

    pub fn undo_dialogue(&mut self) -> RenderResult<bool> {
        self.restore_dialogue(false)
    }

    pub fn redo_dialogue(&mut self) -> RenderResult<bool> {
        self.restore_dialogue(true)
    }

    fn restore_dialogue(&mut self, redo: bool) -> RenderResult<bool> {
        if self.dialogue.is_none() {
            return Ok(false);
        }
        self.require_dialogue_edit()?;
        let mut score = self.dialogue.take().unwrap();
        let restore = |model: &mut Dialogue, redo| {
            if redo { model.redo() } else { model.undo() }
        };
        if !restore(&mut score.model, redo) {
            self.dialogue = Some(score);
            return Ok(false);
        }
        let next = (|| {
            let audio = self.audio_document().ok_or("dialogue requires validated audio")?;
            let base = bake(self.graph, &score.model, audio)?;
            self.stage_rebake(base)
        })();
        if next.is_err() {
            // Moving the same history entry back restores both stacks exactly.
            restore(&mut score.model, !redo);
        }
        self.dialogue = Some(score);
        self.install_rebake(next?);
        Ok(true)
    }

    fn require_dialogue_edit(&self) -> RenderResult<()> {
        self.require_paused()?;
        if self.dragging() {
            return Err("Finish or cancel the drag before editing dialogue.".into());
        }
        Ok(())
    }

    pub(super) fn initialize_dialogue(
        &mut self,
        model: Dialogue,
        audio: &AudioDocument,
    ) -> RenderResult<()> {
        let base = bake(self.graph, &model, audio)?;
        self.validate_edit(&base)?;
        self.dialogue = Some(Score { model, base });
        Ok(())
    }

    pub(super) fn stage_audio_rebake(
        &mut self,
        audio: &AudioDocument,
    ) -> RenderResult<Option<Rebake>> {
        let Some(score) = &self.dialogue else {
            return Ok(None);
        };
        if self.dragging() {
            return Err("Finish or cancel the drag before editing audio with dialogue.".into());
        }
        let base = bake(self.graph, &score.model, audio)?;
        self.stage_rebake(base).map(Some)
    }

    fn stage_rebake(&mut self, base: Graph) -> RenderResult<Rebake> {
        let committed = self.edits.committed()
            .map(|graph| base.with_adjustments(graph.adjustment_bytes()))
            .transpose()?;
        self.validate_edit(committed.as_ref().unwrap_or(&base))?;
        Ok(Rebake { base, committed })
    }

    pub(super) fn install_rebake(&mut self, next: Rebake) {
        self.dialogue.as_mut().unwrap().base = next.base;
        self.edits.replace_rebaked(next.committed);
    }
}

struct PlacedClip {
    timeline: Range<u64>,
    keys: Vec<(u64, &'static str)>,
}

#[derive(Default)]
struct Actor {
    clips: Vec<PlacedClip>,
    protected: BTreeSet<u64>,
}

pub(super) fn bake(base: &Graph, score: &Dialogue, audio: &AudioDocument) -> RenderResult<Graph> {
    let mut actors = BTreeMap::<_, Actor>::new();
    for binding in score.bindings() {
        let clip = audio.voice_clip(&binding.clip_id)
            .ok_or("dialogue binding requires an independent voice clip")?;
        let end = clip.start.checked_add(clip.source.end - clip.source.start)
            .ok_or("dialogue timeline overflows")?;
        let rows = score.effective(clip.id).expect("validated dialogue binding");
        let visible = rows.partition_point(|row| row.mark.source_sample < clip.source.start);
        let actor = actors.entry(binding.character_id.as_str()).or_default();
        let mut keys = Vec::new();
        let mut push = |sample, row: &MarkState| {
            keys.push((sample, row.mark.viseme.key()));
            if row.manual || row.locked {
                actor.protected.insert(sample);
            }
        };
        // A trim starts on the preceding source pose unless a mark lands
        // exactly on the new in-point. This synthetic key is never persisted.
        if visible > 0
            && rows.get(visible).is_none_or(|row| row.mark.source_sample > clip.source.start)
        {
            push(clip.start, &rows[visible - 1]);
        }
        for row in rows[visible..].iter().take_while(|row| row.mark.source_sample < clip.source.end) {
            push(clip.start + (row.mark.source_sample - clip.source.start), row);
        }
        actor.clips.push(PlacedClip { timeline: clip.start..end, keys });
    }
    let mut graph = base.with_adjustments(base.adjustment_bytes())?;
    for (root, actor) in actors {
        let clips: Vec<_> = actor.clips.iter().map(|clip| DialogueClip {
            timeline: clip.timeline.clone(),
            keys: &clip.keys,
        }).collect();
        graph = graph.with_dialogue_protected(root, &clips, &actor.protected)?;
    }
    Ok(graph)
}
