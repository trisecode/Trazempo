//! Credit-based prefetch, so queued, held and currently rendered pictures all
//! count against the same lookahead budget. Only the worker owns the renderer.
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    thread::{self, JoinHandle},
};
use trazempo_pose::sequence::Sequence;
use trazempo_viewer::RenderResult;

use super::super::preview::Renderer;
use super::Picture;

const MAX_PICTURES: usize = 6;
const MAX_BYTES: usize = 50 * 1024 * 1024;

fn picture_limit(width: u32, height: u32) -> usize {
    let bytes = width as usize * height as usize * 4;
    // Even when a single picture exceeds the budget, retain at most one.
    (MAX_BYTES / bytes).clamp(1, MAX_PICTURES)
}

// Opening the next corrected graph can exceed six frame periods at 24 fps.
// Keep the extra runway bounded even for large canvases.
fn cut_limit(width: u32, height: u32) -> usize {
    let bytes = width as usize * height as usize * 4;
    (96 * 1024 * 1024 / bytes).clamp(1, 12)
}

type Ready = (u64, Result<Vec<u8>, String>);

struct Queues {
    ready: Receiver<Ready>,
    credit: SyncSender<()>,
}

pub(super) struct Frames {
    queues: Option<Queues>,
    worker: Option<JoinHandle<()>>,
    wanted: Arc<AtomicU64>,
    pending: Option<Ready>,
}

impl Frames {
    pub(super) fn spawn(sequence: &Sequence, first: u64, end: u64) -> RenderResult<Self> {
        let canvas = sequence.canvas();
        let limit = if sequence.shots().len() > 1 {
            cut_limit(canvas.width, canvas.height)
        } else {
            picture_limit(canvas.width, canvas.height)
        };
        let sequence = sequence.clone();
        Self::with_renderer(first, end, limit, move || {
            let mut renderer = Renderer::new();
            move |frame| renderer.render(&sequence, frame)
        })
    }

    fn with_renderer<R>(
        first: u64,
        end: u64,
        limit: usize,
        make_renderer: impl FnOnce() -> R + Send + 'static,
    ) -> RenderResult<Self>
    where
        R: FnMut(u64) -> RenderResult<Vec<u8>>,
    {
        let (credit, free) = mpsc::sync_channel(limit);
        for _ in 0..limit {
            credit.send(())?;
        }
        let (send, ready) = mpsc::sync_channel(limit);
        let wanted = Arc::new(AtomicU64::new(first));
        let target = Arc::clone(&wanted);
        let worker = thread::Builder::new()
            .name("sequence-preview".into())
            .spawn(move || {
                let mut render = make_renderer();
                let mut frame = first;
                while free.recv().is_ok() {
                    frame = frame.max(target.load(Relaxed));
                    if frame >= end {
                        break;
                    }
                    let pixels = render(frame)
                        .map_err(|error| format!("cannot render sequence frame {frame}: {error}"));
                    let failed = pixels.is_err();
                    if send.send((frame, pixels)).is_err() || failed {
                        break;
                    }
                    frame += 1;
                }
            })?;
        Ok(Self {
            queues: Some(Queues { ready, credit }),
            worker: Some(worker),
            wanted,
            pending: None,
        })
    }

    /// Validate the first upcoming frame before starting audio. The rest can
    /// render during the native lead while the current picture stays visible.
    pub(super) fn prime(&mut self) -> RenderResult<()> {
        let (frame, pixels) = self
            .queues()
            .ready
            .recv()
            .map_err(|_| "sequence render worker stopped")?;
        self.pending = Some((frame, Ok(pixels?)));
        Ok(())
    }

    /// Never block or return a stale picture on a miss. A late UI turn may
    /// jump ahead; discard expired work and tell the worker where to catch up.
    pub(super) fn take(&mut self, target: u64) -> RenderResult<Option<Picture>> {
        self.wanted.store(target, Relaxed);
        loop {
            let (frame, pixels) = match self.pending.take() {
                Some(ready) => ready,
                None => match self.queues().ready.try_recv() {
                    Ok(ready) => ready,
                    Err(TryRecvError::Empty) => return Ok(None),
                    Err(TryRecvError::Disconnected) => {
                        return Err("sequence render worker stopped".into());
                    }
                },
            };
            if frame > target {
                self.pending = Some((frame, pixels));
                return Ok(None);
            }
            let pixels = pixels?;
            if frame == target {
                let _ = self.queues().credit.try_send(());
                return Ok(Some((frame, pixels)));
            }
            drop(pixels);
            let _ = self.queues().credit.try_send(());
        }
    }

    fn queues(&self) -> &Queues {
        self.queues.as_ref().expect("live render worker")
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        self.wanted.store(u64::MAX, Relaxed);
        // Wake a worker waiting for either a buffer credit or its receiver.
        drop(self.queues.take());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn cuts_have_half_a_second_of_runway_at_1080p24() {
        let limit = cut_limit(1920, 1080);
        assert_eq!(limit, 12);
        assert_eq!(cut_limit(3840, 2160), 3);
        assert_eq!(cut_limit(8192, 8192), 1);
        let (sent, received) = mpsc::channel();
        let mut queue = Frames::with_renderer(660, 680, limit, move || {
            move |frame| {
                sent.send(frame)?;
                Ok(vec![])
            }
        })
        .unwrap();
        queue.prime().unwrap();
        assert_eq!(queue.take(660).unwrap(), Some((660, vec![])));
        for frame in 660..=672 {
            assert_eq!(
                received.recv_timeout(Duration::from_secs(3)).unwrap(),
                frame
            );
        }
        drop(queue);
        assert_eq!(received.try_recv(), Err(TryRecvError::Disconnected));
    }

    #[test]
    fn six_1080p_frames_are_prepared_and_drop_unblocks_a_full_queue() {
        let limit = picture_limit(1920, 1080);
        assert_eq!(limit, 6);
        let (requested, observed) = mpsc::channel();
        let mut frames = Frames::with_renderer(1, 700, limit, move || {
            move |frame| {
                requested.send(frame)?;
                Ok(vec![frame as u8])
            }
        })
        .unwrap();
        frames.prime().unwrap();
        for index in 1..=6 {
            assert_eq!(
                observed.recv_timeout(Duration::from_secs(3)).unwrap(),
                index
            );
        }
        assert_eq!(frames.take(1).unwrap(), Some((1, vec![1])));
        assert_eq!(observed.recv_timeout(Duration::from_secs(3)).unwrap(), 7);
        drop(frames);
        assert_eq!(observed.try_recv(), Err(TryRecvError::Disconnected));
    }
}
