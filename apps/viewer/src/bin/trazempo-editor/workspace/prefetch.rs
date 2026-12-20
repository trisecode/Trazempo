//! Read ahead from an immutable snapshot. This worker never owns the clock,
//! an AppKit object, or mutable editor state. Dropping the receiver cancels it.
use super::{Graph, Workspace, raster};
use std::sync::mpsc::{self, Receiver, SyncSender};

const BUFFERS: usize = 3;
const MAX_BYTES: usize = 32 * 1024 * 1024;

pub(crate) struct Frames {
    graph: Graph,
    visible: Vec<bool>,
    ready: Receiver<(u32, Vec<u8>)>,
    recycle: SyncSender<Vec<u8>>,
    pending: Option<(u32, Vec<u8>)>,
}

impl Frames {
    pub fn start(ws: &Workspace) -> Option<Self> {
        let canvas = ws.canvas();
        let bytes = (canvas.width as usize)
            .checked_mul(canvas.height as usize)?
            .checked_mul(4)?;
        if bytes > MAX_BYTES / BUFFERS {
            return None;
        }
        let graph = ws.display_graph().into_owned();
        let visible: Vec<_> = ws.layers.iter().map(|l| !l.effective.hidden).collect();
        let end = ws.preview.frame_count();
        let first = if ws.preview.frame() + 1 >= end {
            0
        } else {
            ws.preview.frame() + 1
        };
        let (send, ready) = mpsc::sync_channel(BUFFERS);
        let (recycle, free) = mpsc::sync_channel(BUFFERS);
        for _ in 0..BUFFERS {
            let mut pixels = Vec::new();
            pixels.try_reserve_exact(bytes).ok()?;
            recycle.try_send(pixels).ok()?;
        }
        let snapshot = graph.clone();
        let mask = visible.clone();
        std::thread::Builder::new()
            .name("contact-preview".into())
            .spawn(move || {
                for frame in first..end {
                    let Ok(mut pixels) = free.recv() else { break };
                    pixels.resize(bytes, 0);
                    let t = f64::from(frame) / f64::from(snapshot.fps());
                    let Ok(sample) = snapshot.sample(t) else {
                        break;
                    };
                    let entries = sample
                        .into_iter()
                        .zip(mask.iter().copied())
                        .filter(|(_, show)| *show);
                    if raster::render_at(&snapshot, t, &mut pixels, entries).is_err() {
                        break;
                    }
                    if send.send((frame, pixels)).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            graph,
            visible,
            ready,
            recycle,
            pending: None,
        })
    }

    pub fn matches(&self, ws: &Workspace) -> bool {
        self.graph.shares_sampling_state(&ws.display_graph())
            && self
                .visible
                .iter()
                .copied()
                .eq(ws.layers.iter().map(|l| !l.effective.hidden))
    }

    /// Never wait or present an estimated picture. On any miss the caller
    /// falls through to the original synchronous validated renderer.
    pub fn copy_ready(&mut self, ws: &Workspace, dest: &mut [u8]) -> bool {
        if !self.matches(ws) {
            return false;
        }
        for _ in 0..BUFFERS {
            let Some((frame, pixels)) = self.pending.take().or_else(|| self.ready.try_recv().ok())
            else {
                return false;
            };
            if frame > ws.preview.frame() {
                self.pending = Some((frame, pixels));
                return false;
            }
            let hit = frame == ws.preview.frame() && dest.len() == pixels.len();
            if hit {
                dest.copy_from_slice(&pixels);
            }
            let _ = self.recycle.try_send(pixels);
            if hit {
                return true;
            }
        }
        false
    }
}
