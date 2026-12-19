//! Editor timeline: ruler geometry mapped to the preview's exported frame grid.
use super::{
    Layout, Workspace,
    properties::{PROPERTIES, track},
};
use std::{cell::Cell, time::Duration};
use trazempo_pose::{
    audio_mix::{Mixer, SAMPLE_RATE},
    audio_project::{
        AudioDocument, AudioEdit, ClipStart, EventMarker, PlacementId, PlacementView, WaveformPeak,
    },
    graph::NodeMotion,
    timeline::Key,
};
use trazempo_viewer::{
    RenderResult,
    audio_transport::{AudioError, AudioTransport},
    graph_playback::GraphPreview,
};

#[path = "timeline/dialogue.rs"]
pub mod dialogue;

pub struct Lane<'a> {
    pub generated: &'a [Key<f64>],
    pub adjusted: &'a [Key<f64>],
}

#[derive(Clone, Copy)]
pub enum Transport {
    Back,
    Toggle,
    Next,
}

#[derive(Clone, Copy)]
pub struct Ruler {
    width: f64,
    samples: f64,
    last: u32,
    fps: u32,
}

impl Ruler {
    pub fn resize(&mut self, width: f64) {
        self.width = width;
    }

    pub fn x(&self, progress: f64) -> f64 {
        84. + (self.width - 124.).max(1.) * progress
    }

    pub fn frame_x(&self, frame: u32) -> f64 {
        self.x(f64::from(frame) / self.samples)
    }

    pub fn audio_x(&self, sample: u64) -> f64 {
        self.x(sample as f64 / self.audio_samples())
    }

    /// Scene seconds mapped onto the same progress scale as frames.
    pub fn time_x(&self, seconds: f64) -> f64 {
        self.x(seconds / self.duration())
    }

    pub fn duration(&self) -> f64 {
        self.samples / f64::from(self.fps)
    }

    pub fn fps(&self) -> u32 {
        self.fps
    }

    pub fn total_frames(&self) -> u32 {
        self.last + 1
    }

    fn audio_samples(&self) -> f64 {
        self.samples * f64::from(SAMPLE_RATE) / f64::from(self.fps)
    }

    fn sample_delta(&self, points: f64, max_samples_per_point: f64) -> i64 {
        let ruler_scale = self.audio_samples() / (self.x(1.) - self.x(0.));
        (points * ruler_scale.min(max_samples_per_point)).round() as i64
    }

    pub fn frame_at_or_after_sample(&self, sample: u64) -> u32 {
        (u128::from(sample) * u128::from(self.fps)).div_ceil(u128::from(SAMPLE_RATE))
            .min(u128::from(self.last)) as u32
    }

    pub fn frame_at(&self, x: f64) -> u32 {
        let progress = (x - self.x(0.)) / (self.x(1.) - self.x(0.));
        (progress * self.samples)
            .round()
            .clamp(0., f64::from(self.last)) as u32
    }
}

pub const AUDIO_HANDLE_WIDTH: f64 = 5.;
const AUDIO_MIN_WIDTH: f64 = 16.;
const MARKER_HIT: f64 = 7.;

pub struct AudioLanes<'a>(&'a AudioDocument);

impl<'a> AudioLanes<'a> {
    pub fn new(document: Option<&'a AudioDocument>) -> Option<Self> {
        document
            .filter(|d| d.placements().next().is_some())
            .map(Self)
    }

    pub fn placements(&self) -> impl Iterator<Item = PlacementView<'a>> {
        self.0.placements()
    }

    pub fn markers(&self) -> impl Iterator<Item = EventMarker<'a>> {
        self.0.event_markers()
    }

    pub fn waveform(&self, index: usize) -> Vec<WaveformPeak> {
        self.placements()
            .nth(index)
            .and_then(|p| self.0.waveform(p.id, 256).ok())
            .unwrap_or_default()
    }

    pub fn clip_bounds(&self, ruler: Ruler, index: usize) -> Option<(f64, f64)> {
        let p = self.placements().nth(index)?;
        let start = ruler.audio_x(p.start);
        let end = ruler.audio_x(p.start + (p.source.end - p.source.start));
        let right = ruler.x(1.);
        if start >= right {
            return None;
        }
        let left = start.min(right - AUDIO_MIN_WIDTH).max(ruler.x(0.));
        Some((left, end.max(left + AUDIO_MIN_WIDTH).min(right)))
    }

    pub fn drag(&self, ruler: Ruler, index: usize, from: f64, to: f64) -> Option<AudioEdit<'a>> {
        let delta = to - from;
        let (left, right) = self.clip_bounds(ruler, index)?;
        if !(left..=right).contains(&from) || delta.abs() < 2. {
            return None;
        }
        let p = self.placements().nth(index)?;
        let mut source = p.source.clone();
        // A minimum-width waveform is stretched for interaction; use its visible
        // span when that gives finer trim control than the ruler's time scale.
        let samples = ruler.sample_delta(delta, (source.end - source.start) as f64 / (right - left));
        if from < left + AUDIO_HANDLE_WIDTH {
            source.start = source.start.saturating_add_signed(samples.max(0)).min(source.end - 1);
        } else if from > right - AUDIO_HANDLE_WIDTH {
            source.end = source.end.saturating_add_signed(samples.min(0)).max(source.start + 1);
        } else if matches!(p.id, PlacementId::Clip(_)) {
            let start = ClipStart::Frame {
                frame: u64::from(ruler.frame_at(ruler.audio_x(p.start) + delta)),
                fps: ruler.fps,
            };
            return Some(AudioEdit::Move { target: p.id, start });
        }
        (source != p.source).then_some(AudioEdit::Trim { target: p.id, source })
    }

    pub fn marker_at(&self, ruler: Ruler, x: f64) -> Option<EventMarker<'a>> {
        self.markers()
            .filter(|m| ruler.audio_x(m.start) <= ruler.x(1.))
            .map(|m| ((ruler.audio_x(m.start) - x).abs(), m))
            .filter(|(distance, _)| *distance <= MARKER_HIT)
            .min_by(|(a, _), (b, _)| a.total_cmp(b))
            .map(|(_, marker)| marker)
    }

    pub fn snap_event(&self, ruler: Ruler, index: usize, x: f64) -> Option<AudioEdit<'a>> {
        let target = self.placements().nth(index)?.id;
        if !matches!(target, PlacementId::Clip(_)) {
            return None;
        }
        let marker = self.marker_at(ruler, x)?;
        Some(AudioEdit::Move {
            target,
            start: ClipStart::Event { binding_id: marker.binding_id },
        })
    }
}

impl Layout {
    pub fn with_audio_lanes(width: f64, height: f64, extra: f64) -> Self {
        let mut layout = Self::new(width, height - extra);
        layout.timeline[3] += extra;
        layout
    }
}

#[derive(Clone, Copy)]
struct RetryCursor {
    sample: u64,
    frame: u32,
}

#[derive(Default)]
pub struct AudioRetry(Cell<Option<RetryCursor>>);

impl AudioRetry {
    pub fn should_retry_play(&self, ws: &Workspace) -> bool {
        self.0.get().is_some() && !ws.preview.playing()
    }
}

impl<'a> Workspace<'a> {
    /// A successful timeline operation pauses at the exact sample cursor. A
    /// preparation failure detaches the old mix instead of letting Play reuse it.
    pub fn refresh_audio(
        &mut self,
        retry: &AudioRetry,
        create: impl FnOnce(&Mixer, u64) -> Result<AudioTransport, AudioError>,
    ) -> RenderResult<Option<AudioError>> {
        let position = self.preview.sample_audio_position();
        let sample = match (position, retry.0.get()) {
            (Some(position), _) => position.frame,
            (None, Some(cursor)) if self.preview.frame() == cursor.frame => cursor.sample,
            // A scrub or silent playback can move the picture while audio is detached.
            (None, Some(_)) => (u64::from(self.preview.frame()) * u64::from(SAMPLE_RATE))
                .div_ceil(u64::from(self.graph.fps())),
            (None, None) => return Ok(None),
        };
        let Some(mixer) = self.audio_document().map(AudioDocument::mixer) else {
            return Ok(None);
        };
        let frame = (u128::from(sample) * u128::from(self.graph.fps()) / u128::from(SAMPLE_RATE))
            .min(u128::from(self.preview.frame_count() - 1)) as u32;
        // A seek stops even a deferred terminal session before rendering WAV.
        if position.is_some() {
            self.preview.seek_audio_frame(frame);
        }
        if let Err(error) = self.preview.enable_audio(&mixer, |mix, duration| {
            let mut transport = create(mix, duration)?;
            transport.seek(sample)?;
            Ok(transport)
        }) {
            if position.is_some() {
                self.preview = GraphPreview::new(self.graph)?;
            }
            self.seek_frame(frame);
            retry.0.set(Some(RetryCursor { sample, frame }));
            return Ok(Some(error));
        }
        retry.0.set(None);
        Ok(None)
    }

    pub fn ruler(&self, width: f64) -> Ruler {
        Ruler {
            width,
            samples: self.graph.duration() * f64::from(self.graph.fps()),
            last: self.preview.frame_count() - 1,
            fps: self.graph.fps(),
        }
    }

    pub fn transport(&mut self, action: Transport, now: Duration) {
        self.cancel_drag();
        match action {
            Transport::Toggle => self.preview.toggle(now),
            Transport::Back | Transport::Next => {
                self.preview.tick(now);
                self.preview.step(matches!(action, Transport::Next));
            }
        }
    }

    pub fn scrub(&mut self, width: f64, x: f64, now: Duration) {
        let target = self.ruler(width).frame_at(x);
        if self.preview.playing() {
            self.preview.toggle(now);
        }
        self.seek_frame(target);
    }

    pub fn seek_frame(&mut self, target: u32) {
        self.cancel_drag();
        if self.preview.seek_audio_frame(target) {
            return;
        }
        // Move the existing preview cursor without sampling intermediate poses.
        // A long backward seek can start at zero when it is closer.
        if self.preview.playing() || target < self.preview.frame() / 2 {
            self.preview.restart();
        }
        let current = self.preview.frame();
        for _ in 0..current.abs_diff(target) {
            self.preview.step(target > current);
        }
    }

    pub fn lanes(&self) -> Option<[Lane<'_>; 5]> {
        let graph = self.current_graph();
        let node = graph.node(self.selected_id()?)?;
        let generated = keys(node.motion());
        let adjusted = keys(graph.edit_motion(node.id()));
        Some(std::array::from_fn(|i| Lane {
            generated: generated[i],
            adjusted: adjusted[i],
        }))
    }
}

fn keys(motion: Option<&NodeMotion>) -> [&[Key<f64>]; 5] {
    PROPERTIES.map(|property| {
        motion
            .and_then(|m| track(m, property))
            .map_or(&[][..], |c| c.keys())
    })
}
