use crate::{
    desktop::playback_probe::{Drive, EventSample, Probe, Sample, Stamps},
    metrics::summarize,
};
use std::{
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use trazempo_viewer::RenderResult;

pub const SUMMARY: &str = "mode\tscene\texport\ttrial\tpass\tpid\tstartup_ns\tplay_action_ns\tfirst_update_ns\tfirst_advance_ns\twall_ns\tframes\tcovered\tskipped\tp95_cost_ns\tpeak_rss_play_end_bytes\tpeak_rss_pass_end_bytes\texport_play_offset_ns\texport_ns\texport_overlap_ns\tstatus";
const UPDATES: &str = "pass\tframe\tbegin_ns\tcompleted_ns\tcost_ns\ttick_ns\traster_ns\trefresh_other_ns\texport_ui_ns\ttimeline_ns\tupdate_windows_ns";

pub struct Measure {
    start: Instant,
    project: PathBuf,
    mode: String,
    scene: String,
    trial: u32,
    with_export: bool,
    startup: BufWriter<File>,
    summary: File,
    updates: BufWriter<File>,
    early: BufWriter<File>,
    ready: Duration,
    index: u32,
    pass: Option<Pass>,
}

struct Pass {
    began: Duration,
    action_cost: Duration,
    shown: u32,
    updates: Vec<(u32, Stamps)>,
    early: Vec<EventSample>,
    play_done: Option<(Duration, u64)>,
    export_start: Option<Duration>,
    export_done: Option<Duration>,
}

impl Measure {
    pub fn new(
        start: Instant,
        project: &Path,
        mode: &str,
        scene: &str,
        trial: u32,
        with_export: bool,
    ) -> RenderResult<Self> {
        let directory = project.parent().ok_or("missing trial directory")?;
        let mut startup = BufWriter::new(File::create_new(directory.join("startup.tsv"))?);
        writeln!(startup, "stage\tfrom_main_ns")?;
        let mut updates = BufWriter::new(File::create_new(directory.join("updates.tsv"))?);
        writeln!(updates, "{UPDATES}")?;
        let mut early = BufWriter::new(File::create_new(directory.join("early-events.tsv"))?);
        writeln!(
            early,
            "pass\twait_begin_ns\twait_end_ns\tdispatch_end_ns\treceived_event"
        )?;
        Ok(Self {
            start,
            project: project.into(),
            mode: mode.into(),
            scene: scene.into(),
            trial,
            with_export,
            startup,
            summary: File::create_new(directory.join("passes.tsv"))?,
            updates,
            early,
            ready: Duration::ZERO,
            index: 0,
            pass: None,
        })
    }

    fn write_updates(&mut self, pass: &Pass) -> io::Result<()> {
        let name = pass_name(self.index);
        for (frame, s) in &pass.updates {
            let refresh = s.refresh - s.tick;
            writeln!(
                self.updates,
                "{name}\t{frame}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                ns(s.begin - pass.began),
                ns(s.windows - pass.began),
                ns(s.windows - s.begin),
                ns(s.tick - s.begin),
                ns(s.raster_cost),
                ns(refresh.saturating_sub(s.raster_cost)),
                ns(s.export - s.refresh),
                ns(s.timeline - s.export),
                ns(s.windows - s.timeline)
            )?;
        }
        self.updates.flush()?;
        for event in &pass.early {
            writeln!(
                self.early,
                "{name}\t{}\t{}\t{}\t{}",
                ns(event.wait_begin - pass.began),
                ns(event.wait_end - pass.began),
                ns(event.dispatch_end - pass.began),
                u8::from(event.received)
            )?;
        }
        self.early.flush()
    }

    fn finish(&mut self, pass: Pass) -> RenderResult<()> {
        let (end, peak_play) = pass.play_done.ok_or("playback did not finish")?;
        let peak_pass = peak_rss()?;
        self.write_updates(&pass)?;
        let updates: Vec<_> = pass
            .updates
            .iter()
            .map(|(frame, s)| (*frame, ns(s.windows - pass.began), ns(s.windows - s.begin)))
            .collect();
        let stats = summarize(96, self.index == 0, &updates)?;
        let missing = stats
            .missing
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let export = if self.with_export {
            verify_export(&self.project, self.index)
        } else {
            Ok(())
        };
        let export_ns = pass
            .export_done
            .zip(pass.export_start)
            .map(|(done, start)| ns(done - start));
        let overlap = pass
            .export_done
            .zip(pass.export_start)
            .map(|(done, start)| ns(done.min(end).saturating_sub(start)));
        let status = if export.is_ok() && (!self.with_export || overlap.is_some_and(|n| n > 0)) {
            "ok"
        } else {
            "export_failed"
        };
        writeln!(
            self.summary,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t96\t{}\t{}\t{}\t{peak_play}\t{peak_pass}\t{}\t{}\t{}\t{status}",
            self.mode,
            self.scene,
            u8::from(self.with_export),
            self.trial,
            pass_name(self.index),
            std::process::id(),
            optional((self.index == 0).then(|| ns(self.ready))),
            ns(pass.action_cost),
            optional(stats.first_update_ns),
            optional(stats.first_advance_ns),
            ns(end - pass.began),
            stats.covered,
            missing,
            optional(stats.p95_cost_ns),
            optional(pass.export_start.map(|s| ns(s - pass.began))),
            optional(export_ns),
            optional(overlap)
        )?;
        export?;
        if status != "ok" {
            return Err("Export did not overlap playback".into());
        }
        Ok(())
    }
}

impl Probe for Measure {
    fn visible(&self) -> bool {
        self.mode == "visible"
    }

    fn startup(&mut self, stage: &'static str) -> RenderResult<()> {
        let elapsed = self.start.elapsed();
        writeln!(self.startup, "{stage}\t{}", ns(elapsed))?;
        if stage == "first_appkit_update" {
            self.ready = elapsed;
            self.startup.flush()?;
        }
        Ok(())
    }

    fn play(&mut self, at: Duration, after_action: Duration) -> RenderResult<()> {
        self.pass = Some(Pass {
            began: at,
            action_cost: after_action - at,
            shown: if self.index == 0 { 0 } else { 95 },
            updates: Vec::with_capacity(96),
            early: Vec::with_capacity(32),
            play_done: None,
            export_start: None,
            export_done: None,
        });
        Ok(())
    }

    fn early_event(&mut self, sample: EventSample) {
        if let Some(pass) = &mut self.pass {
            if sample.wait_begin - pass.began < Duration::from_millis(500) && pass.early.len() < 256
            {
                pass.early.push(sample);
            }
        }
    }

    fn observe(&mut self, sample: Sample) -> RenderResult<Drive> {
        let Some(pass) = &mut self.pass else {
            self.startup("first_appkit_update")?;
            return Ok(Drive::Play {
                export: self.with_export,
            });
        };
        let s = sample.stamps;
        if s.windows - pass.began > Duration::from_secs(180) {
            return Err("benchmark pass timed out".into());
        }
        if sample.export_requested {
            if !self.with_export || pass.export_start.replace(s.refresh).is_some() {
                return Err("unexpected Export action during measured playback".into());
            }
        }
        if pass.export_start.is_some() && !sample.export_active && pass.export_done.is_none() {
            pass.export_done = Some(s.export);
        }
        let completed = s.windows;
        if pass.play_done.is_none() {
            if pass.shown != sample.shown {
                pass.shown = sample.shown;
                pass.updates.push((sample.shown, s));
            }
            if !sample.playing {
                if sample.shown != 95 || completed - pass.began < Duration::from_secs(4) {
                    return Err("editor stopped before the four-second clip completed".into());
                }
                pass.play_done = Some((completed, peak_rss()?));
            }
        } else if sample.playing || sample.shown != 95 {
            return Err("playback changed while waiting for Export".into());
        }
        if pass.play_done.is_none() || sample.export_active {
            return Ok(Drive::Wait);
        }
        let pass = self.pass.take().unwrap();
        self.finish(pass)?;
        self.index += 1;
        Ok(if self.index == 2 {
            Drive::Finish
        } else {
            Drive::Play {
                export: self.with_export,
            }
        })
    }
}

impl Drop for Measure {
    fn drop(&mut self) {
        // On a graceful error retain any accumulated frame observations, without a success row.
        if let Some(pass) = self.pass.take() {
            let _ = self.write_updates(&pass);
        }
    }
}

fn verify_export(project: &Path, index: u32) -> RenderResult<()> {
    let name = project
        .file_name()
        .ok_or("missing scratch project name")?
        .to_string_lossy();
    let name = format!("{name}-export{}", if index == 0 { "" } else { "-2" });
    let output = project.with_file_name(name);
    if fs::metadata(output.join("graph.mp4"))?.len() == 0 {
        return Err("Export produced an empty movie".into());
    }
    for frame in 0..96 {
        if fs::metadata(output.join("frames").join(format!("{frame:03}.png")))?.len() == 0 {
            return Err(format!("Export produced an empty PNG at frame {frame}").into());
        }
    }
    Ok(())
}

fn pass_name(index: u32) -> &'static str {
    if index == 0 { "cold" } else { "warm" }
}
fn ns(duration: Duration) -> u128 {
    duration.as_nanos()
}
fn optional(value: Option<u128>) -> String {
    value.map_or_else(String::new, |v| v.to_string())
}

// Darwin LP64 <sys/resource.h>: two timevals, followed by 14 longs.
#[repr(C)]
#[derive(Default)]
struct Rusage {
    times: [Timeval; 2],
    maxrss: std::ffi::c_long,
    other: [std::ffi::c_long; 13],
}

#[repr(C)]
#[derive(Default)]
struct Timeval {
    seconds: std::ffi::c_long,
    microseconds: std::ffi::c_int,
}

unsafe extern "C" {
    fn getrusage(who: std::ffi::c_int, usage: *mut Rusage) -> std::ffi::c_int;
}

pub fn peak_rss() -> io::Result<u64> {
    let mut usage = Rusage::default();
    // RUSAGE_SELF: Darwin returns maximum resident size in bytes, excluding encoders.
    if unsafe { getrusage(0, &mut usage) } != 0 {
        return Err(io::Error::last_os_error());
    }
    u64::try_from(usage.maxrss).map_err(io::Error::other)
}
