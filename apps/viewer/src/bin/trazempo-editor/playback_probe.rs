//! Opt-in observation points; the production editor specializes the loop with `Disabled`.
use std::time::{Duration, Instant};
use trazempo_viewer::RenderResult;

pub enum Drive {
    Wait,
    Play { export: bool },
    Finish,
}

pub struct Sample {
    pub shown: u32,
    pub playing: bool,
    pub export_requested: bool,
    pub export_active: bool,
    pub stamps: Stamps,
}

pub struct EventSample {
    pub wait_begin: Duration,
    pub wait_end: Duration,
    pub dispatch_end: Duration,
    pub received: bool,
}

#[derive(Default)]
pub struct Stamps {
    pub begin: Duration,
    pub tick: Duration,
    pub refresh: Duration,
    pub export: Duration,
    pub timeline: Duration,
    pub windows: Duration,
    pub raster_cost: Duration,
}

pub trait Probe {
    const ENABLED: bool = true;
    fn visible(&self) -> bool;
    fn startup(&mut self, stage: &'static str) -> RenderResult<()>;
    fn play(&mut self, at: Duration, after_action: Duration) -> RenderResult<()>;
    fn observe(&mut self, sample: Sample) -> RenderResult<Drive>;
    fn early_event(&mut self, sample: EventSample);
}

pub struct Disabled;

impl Probe for Disabled {
    const ENABLED: bool = false;
    fn visible(&self) -> bool {
        unreachable!()
    }
    fn startup(&mut self, _: &'static str) -> RenderResult<()> {
        unreachable!()
    }
    fn play(&mut self, _: Duration, _: Duration) -> RenderResult<()> {
        unreachable!()
    }
    fn observe(&mut self, _: Sample) -> RenderResult<Drive> {
        unreachable!()
    }
    fn early_event(&mut self, _: EventSample) {
        unreachable!()
    }
}

#[inline(always)]
pub fn raster_start<P: Probe>() -> Option<Instant> {
    if P::ENABLED {
        Some(Instant::now())
    } else {
        None
    }
}
