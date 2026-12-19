use super::{Graph, GraphError, Node, NodeMotion, Object, animation, node_index};
use crate::{
    audio_mix::SAMPLE_RATE,
    timeline::{Channel, Curve, Key},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    sync::Arc,
};

const VISEMES: [&str; 8] = ["rest", "MBP", "F", "A", "EI", "O", "U", "L"];
const MAX_CLIPS: usize = 128;
const MAX_MARKS: usize = 4096;

/// One clip's half-open timeline range and visible (sample, viseme) marks at 48 kHz.
#[derive(Clone, Debug)]
pub struct DialogueClip<'a> {
    pub timeline: Range<u64>,
    pub keys: &'a [(u64, &'a str)],
}

impl Graph {
    /// Re-key the SDK viseme groups already installed under `root`. Only base
    /// opacity changes; authored transforms, additive edits and the receiver
    /// remain intact. A rest-only score needs no artwork and writes no files.
    pub fn with_dialogue(&self, root: &str, clips: &[DialogueClip<'_>]) -> Result<Self, GraphError> {
        self.with_dialogue_protected(root, clips, &BTreeSet::new())
    }

    /// Re-key dialogue, treating marks at the supplied timeline samples as
    /// exact holds. Supply the visible samples of manual or locked marks.
    pub fn with_dialogue_protected(
        &self,
        root: &str,
        clips: &[DialogueClip<'_>],
        protected_samples: &BTreeSet<u64>,
    ) -> Result<Self, GraphError> {
        if self.node(root).is_none() {
            return Err(GraphError::Invalid(format!("unknown dialogue root {root:?}")));
        }
        let score = compile(clips, self.duration(), protected_samples)?;
        let speaking = score.iter().any(|&(_, (shape, _))| shape != "rest");
        let ns = format!("{root}_viseme");
        if !speaking && self.node(&ns).is_none() {
            return self.with_adjustments(self.adjustment_bytes());
        }
        let bad_art = || GraphError::Invalid(format!("invalid or missing viseme artwork for root {root:?}"));
        let group = |id: &str| self.node(id).filter(|node| node.shape().is_none() && node.visual_link().is_none());
        let mut ancestors = std::iter::successors(group(&ns), |node| node.parent().and_then(|id| self.node(id)));
        ancestors.next();
        if !ancestors.any(|node| node.id() == root) {
            return Err(bad_art());
        }
        let profile = ["pip", "vela", "oro"].into_iter().find_map(|profile| {
            let id = format!("{ns}--profile-{profile}");
            group(&id).filter(|node| node.parent() == Some(ns.as_str()))
        }).ok_or_else(bad_art)?;
        let targets = VISEMES.into_iter().chain(["legacy"]).map(|name| {
            let id = format!("{ns}--{name}");
            let parent = if matches!(name, "rest" | "legacy") { &ns } else { profile.id() };
            if group(&id).is_none_or(|node| node.parent() != Some(parent))
                || self.nodes.iter().any(|node| node.visual_link() == Some(id.as_str()))
            {
                return Err(bad_art());
            }
            Ok((name, node_index(&self.nodes, &id).expect("checked viseme group")))
        }).collect::<Result<Vec<_>, _>>()?;

        let mut graph = self.with_adjustments(self.adjustment_bytes())?;
        for (name, index) in targets {
            let keys = if name == "legacy" {
                vec![Key(0., f64::from(!speaking), Curve::Hold)]
            } else {
                score.iter().map(|&(sample, (shape, curve))| {
                    Key(seconds(sample) / self.duration(), f64::from(name == shape), curve)
                }).collect()
            };
            let opacity = Channel::new(keys).map_err(|message| GraphError::Invalid(message.into()))?;
            set_opacity(&mut Arc::make_mut(&mut graph.nodes)[index], opacity)?;
        }
        Ok(graph)
    }
}

fn set_opacity(node: &mut Node, opacity: Channel<f64>) -> Result<(), GraphError> {
    let prior = node.motion();
    node.motion = Some(Object(Arc::new(NodeMotion {
        x: prior.and_then(|motion| motion.x.clone()),
        y: prior.and_then(|motion| motion.y.clone()),
        rotation: prior.and_then(|motion| motion.rotation.clone()),
        scale: prior.and_then(|motion| motion.scale.clone()),
        opacity: Some(opacity),
    })));
    animation::validate(node)
}

fn seconds(sample: u64) -> f64 {
    sample as f64 / f64::from(SAMPLE_RATE)
}

// Timeline sample, viseme, and whether the beat must be an exact hold.
type Beat<'a> = (u64, &'a str, bool);
type ScoreKey<'a> = (u64, (&'a str, Curve));

fn compile<'a>(
    clips: &[DialogueClip<'a>],
    duration: f64,
    protected_samples: &BTreeSet<u64>,
) -> Result<Vec<ScoreKey<'a>>, GraphError> {
    if clips.len() > MAX_CLIPS || clips.iter().try_fold(MAX_MARKS, |left, clip| left.checked_sub(clip.keys.len())).is_none() {
        return Err(GraphError::Invalid(format!("dialogue supports at most {MAX_CLIPS} clips and {MAX_MARKS} marks")));
    }
    let mut clips: Vec<_> = clips.iter().collect();
    clips.sort_unstable_by_key(|clip| clip.timeline.start);
    let mut keys = BTreeMap::from([(0, ("rest", Curve::Hold))]);
    let mut end = 0;
    for clip in clips {
        if clip.timeline.is_empty() || seconds(clip.timeline.end) > duration {
            return Err(GraphError::Invalid("dialogue clips must be nonempty and fit the scene".into()));
        }
        if clip.timeline.start < end {
            return Err(GraphError::Invalid("dialogue clips must not overlap".into()));
        }
        end = clip.timeline.end;
        let beats = beats(clip, protected_samples)?;
        for (index, &(time, shape, hold)) in beats.iter().enumerate() {
            if index > 0 {
                let (before, previous, previous_hold) = beats[index - 1];
                if !previous_hold && !hold {
                    let cap = if matches!(shape, "A" | "EI" | "O" | "U") { 3000 } else { 1500 };
                    let lead = cap.min((time - before) / 2);
                    if lead != 0 {
                        keys.insert(time - lead, (previous, Curve::EaseInOut));
                    }
                }
            }
            keys.insert(time, (shape, Curve::Hold));
        }
        keys.insert(end, ("rest", Curve::Hold));
    }
    let mut score = Vec::<ScoreKey<'_>>::new();
    for key @ (_, (shape, curve)) in keys {
        if curve != Curve::Hold || !score.last().is_some_and(|last| last.1 == (shape, Curve::Hold)) {
            score.push(key);
        }
    }
    Ok(score)
}

fn beats<'a>(
    clip: &DialogueClip<'a>,
    protected_samples: &BTreeSet<u64>,
) -> Result<Vec<Beat<'a>>, GraphError> {
    let mut beats = Vec::<Beat<'a>>::new();
    let mut last = None;
    for &(time, shape) in clip.keys {
        if !clip.timeline.contains(&time) || last.is_some_and(|last| last >= time) {
            return Err(GraphError::Invalid("dialogue marks must increase within their clip".into()));
        }
        if !VISEMES.contains(&shape) {
            return Err(GraphError::Invalid(format!("unknown dialogue viseme {shape:?}")));
        }
        last = Some(time);
        let protected = protected_samples.contains(&time);
        let hold = protected || matches!(shape, "rest" | "MBP");
        match beats.as_slice() {
            [.., (_, previous, _)] if *previous == shape && !protected => (),
            [.., (_, prior, _), (before, _, false)] if *prior == shape && !hold
                && time - before < u64::from(SAMPLE_RATE / 24) => {
                beats.pop();
            }
            _ => beats.push((time, shape, hold)),
        }
    }
    Ok(beats)
}
