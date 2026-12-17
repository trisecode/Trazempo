use super::{save, viewport::Viewport};
use std::path::PathBuf;
use trazempo_pose::{Adjustment, Joint, Point, Project, ProjectError};
use trazempo_viewer::{Frame, RenderResult, Wave};

struct Correction {
    joint: Joint,
    keys: Vec<(f64, f64)>,
}

impl Correction {
    fn new(joint: Joint, progress: f64, degrees: f64) -> Self {
        let mut keys = Vec::with_capacity(3);
        // Zero at ±10% of the action, clipped to its boundaries. At an
        // endpoint the center itself supplies that end's value.
        if progress > 0.0 {
            keys.push(((progress - 0.1).max(0.0), 0.0));
        }
        keys.push((progress, degrees));
        if progress < 1.0 {
            keys.push(((progress + 0.1).min(1.0), 0.0));
        }
        Self { joint, keys }
    }
}

struct Drag {
    joint: Joint,
    start: f64,
    progress: f64,
    preview: Result<Option<Correction>, ProjectError>,
}

pub struct Editor {
    wave: Wave,
    source: PathBuf,
    history: Vec<Correction>,
    applied: usize,
    drag: Option<Drag>,
    selected: Option<Joint>,
    compare: bool,
}

impl Editor {
    pub fn new(wave: Wave, source: PathBuf) -> Self {
        Self {
            wave,
            source,
            history: Vec::new(),
            applied: 0,
            drag: None,
            selected: None,
            compare: false,
        }
    }

    pub fn has_motion(&self) -> bool {
        self.wave.project().has_motion()
    }

    pub fn character(&self, time: f64) -> trazempo_pose::motion::CharacterFrame {
        let preview = self
            .drag
            .as_ref()
            .and_then(|drag| drag.preview.as_ref().ok()?.as_ref());
        let adjustments = if self.compare {
            Vec::new()
        } else {
            self.adjustments(preview)
        };
        self.wave
            .project()
            .sample_with(time, &adjustments, !self.compare)
    }

    pub fn sample(&self, time: f64) -> Frame {
        let character = self.character(time);
        Frame {
            links: trazempo_pose::JOINTS.map(|j| character.pose.world(j)),
        }
    }

    fn adjustments<'a>(&'a self, preview: Option<&'a Correction>) -> Vec<Adjustment<'a>> {
        let source = self.wave.project();
        let mut edits = source.adjustments();
        edits.extend(
            self.history[..self.applied]
                .iter()
                .chain(preview)
                .map(|edit| Adjustment {
                    character: source.rig().character,
                    action: source.action().id,
                    joint: edit.joint,
                    rotation: &edit.keys,
                }),
        );
        edits
    }

    fn rebuild(&self, preview: Option<&Correction>) -> Result<Project, ProjectError> {
        let source = self.wave.project();
        source.with_adjustments(&self.adjustments(preview))
    }

    pub fn press(&mut self, view: Viewport, point: Point, time: f64) {
        if self.compare || !time.is_finite() {
            return;
        }
        self.cancel();
        let frame = if self.has_motion() {
            let character = self.character(time);
            if character.opacity == 0. || character.scale == 0. {
                self.selected = None;
                return;
            }
            trazempo_viewer::stage::handles(&character, view.pixels)
        } else {
            self.sample(time)
        };
        self.selected = view.hit(&frame, point);
        self.drag = self.selected.map(|joint| Drag {
            joint,
            start: point.0,
            progress: (time / self.wave.duration()).clamp(0.0, 1.0),
            preview: Ok(None),
        });
    }

    pub fn selected(&self) -> Option<Joint> {
        self.selected
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub fn comparing(&self) -> bool {
        self.compare
    }

    pub fn drag_to(&mut self, x: f64) {
        let Some(drag) = &self.drag else {
            return;
        };
        if !x.is_finite() {
            self.cancel();
            return;
        }
        let degrees = (x - drag.start) * 0.5;
        let preview = (degrees != 0.0)
            .then(|| {
                let correction = Correction::new(drag.joint, drag.progress, degrees);
                self.rebuild(Some(&correction)).map(|_| correction)
            })
            .transpose();
        self.drag.as_mut().unwrap().preview = preview;
    }

    pub fn finish(&mut self) -> RenderResult<()> {
        if let Some(drag) = self.drag.take()
            && let Some(edit) = drag.preview?
        {
            self.history.truncate(self.applied);
            self.history.push(edit);
            self.applied += 1;
        }
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.drag = None;
    }

    pub fn undo(&mut self) {
        self.cancel();
        self.applied = self.applied.saturating_sub(1);
    }

    pub fn redo(&mut self) {
        self.cancel();
        self.applied = (self.applied + 1).min(self.history.len());
    }

    pub fn toggle_compare(&mut self) {
        self.cancel();
        self.compare = !self.compare;
    }

    pub fn save(&self) -> RenderResult<PathBuf> {
        if self.applied == 0 {
            return Err("No new corrections to save".into());
        }
        save::sibling(&self.source, &self.rebuild(None)?)
    }
}
