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

    /// Never block. Request the exact target, but allow the newest completed
    /// picture in `earliest..=target` if the worker has not reached it yet.
    pub(super) fn take(&mut self, target: u64, earliest: u64) -> RenderResult<Option<Picture>> {
        self.wanted.store(target, Relaxed);
        let mut latest = None;
        loop {
            let (frame, pixels) = match self.pending.take() {
                Some(ready) => ready,
                None => match self.queues().ready.try_recv() {
                    Ok(ready) => ready,
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        return Err("sequence render worker stopped".into());
                    }
                },
            };
            if frame > target {
                self.pending = Some((frame, pixels));
                break;
            }
            let pixels = pixels?;
            if frame < earliest {
                self.discard(pixels);
            } else {
                // A fallback still owns its credit while we look for a newer
                // picture, just like a future picture held in `pending`.
                if let Some((_, older)) = latest.replace((frame, pixels)) {
                    self.discard(older);
                }
                if frame == target {
                    break;
                }
            }
        }
        if latest.is_some() {
            self.return_credit();
        }
        Ok(latest)
    }

    fn discard(&self, pixels: Vec<u8>) {
        drop(pixels);
        self.return_credit();
    }

    fn return_credit(&self) {
        let _ = self.queues().credit.try_send(());
    }

    #[cfg(test)]
    pub(super) fn controlled_queue(limit: usize) -> (Self, SyncSender<Ready>, Receiver<()>) {
        let (send, ready) = mpsc::sync_channel(limit);
        let (credit, returned) = mpsc::sync_channel(limit);
        let frames = Self {
            queues: Some(Queues { ready, credit }),
            worker: None,
            wanted: Arc::new(AtomicU64::new(0)),
            pending: None,
        };
        (frames, send, returned)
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
    fn newest_due_picture_advances_on_a_miss_without_consuming_future_work() {
        let (mut frames, ready, returned) = Frames::controlled_queue(3);
        for frame in [5, 7, 9] {
            ready.send((frame, Ok(vec![frame as u8]))).unwrap();
        }
        assert_eq!(frames.take(8, 4).unwrap(), Some((7, vec![7])));
        assert_eq!(returned.try_iter().count(), 2);
        assert_eq!(frames.take(8, 8).unwrap(), None);
        assert_eq!(returned.try_iter().count(), 0);
        assert_eq!(frames.take(9, 8).unwrap(), Some((9, vec![9])));
        assert_eq!(returned.try_iter().count(), 1);
        ready.send((10, Ok(vec![10]))).unwrap();
        assert_eq!(frames.take(12, 10).unwrap(), Some((10, vec![10])));
        assert_eq!(returned.try_iter().count(), 1);
        assert_eq!(frames.take(12, 11).unwrap(), None);
    }

    #[test]
    fn fallback_stops_at_a_source_boundary_and_exact_only_stays_exact() {
        let (mut frames, ready, returned) = Frames::controlled_queue(3);
        ready.send((7, Ok(vec![7]))).unwrap();
        assert_eq!(frames.take(9, 8).unwrap(), None);
        assert_eq!(returned.try_iter().count(), 1);
        ready.send((8, Ok(vec![8]))).unwrap();
        assert_eq!(frames.take(9, 9).unwrap(), None);
        ready.send((9, Ok(vec![9]))).unwrap();
        ready.send((10, Ok(vec![10]))).unwrap();
        assert_eq!(frames.take(10, 8).unwrap(), Some((10, vec![10])));
        assert_eq!(returned.try_iter().count(), 3);
    }

    #[test]
    fn due_failure_is_not_hidden_and_future_failure_stays_pending() {
        let (mut frames, ready, _returned) = Frames::controlled_queue(2);
        ready.send((4, Ok(vec![4]))).unwrap();
        ready.send((6, Err("cannot render sequence frame 6".into()))).unwrap();
        drop(ready);
        assert_eq!(frames.take(4, 4).unwrap(), Some((4, vec![4])));
        assert_eq!(frames.take(5, 5).unwrap(), None);
        assert_eq!(
            frames.take(7, 7).unwrap_err().to_string(),
            "cannot render sequence frame 6"
        );

        let (mut frames, ready, _returned) = Frames::controlled_queue(2);
        ready.send((4, Ok(vec![4]))).unwrap();
        ready.send((5, Err("cannot render sequence frame 5".into()))).unwrap();
        drop(ready);
        assert_eq!(
            frames.take(5, 4).unwrap_err().to_string(),
            "cannot render sequence frame 5"
        );

        let (mut frames, ready, _returned) = Frames::controlled_queue(1);
        ready.send((4, Ok(vec![4]))).unwrap();
        drop(ready);
        assert_eq!(
            frames.take(5, 4).unwrap_err().to_string(),
            "sequence render worker stopped"
        );
    }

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
        assert_eq!(queue.take(660, 660).unwrap(), Some((660, vec![])));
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
        assert_eq!(frames.take(1, 1).unwrap(), Some((1, vec![1])));
        assert_eq!(observed.recv_timeout(Duration::from_secs(3)).unwrap(), 7);
        drop(frames);
        assert_eq!(observed.try_recv(), Err(TryRecvError::Disconnected));
    }
}
