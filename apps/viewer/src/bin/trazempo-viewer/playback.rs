use std::time::Duration;

pub const FPS: u32 = 24;
const NANOS_PER_SECOND: u64 = 1_000_000_000;

pub struct Playback {
    duration: f64,
    last_frame: u32,
    frame: u32,
    // Clock origin and frame at that origin. No cumulative timer drift.
    anchor: Option<(Duration, u32)>,
}

impl Playback {
    pub fn new(duration: f64) -> Self {
        Self {
            duration,
            last_frame: (duration * f64::from(FPS)).ceil() as u32,
            frame: 0,
            anchor: None,
        }
    }

    pub fn frame(&self) -> u32 {
        self.frame
    }

    pub fn last_frame(&self) -> u32 {
        self.last_frame
    }

    pub fn seconds(&self) -> f64 {
        (f64::from(self.frame) / f64::from(FPS)).min(self.duration)
    }

    pub fn playing(&self) -> bool {
        self.anchor.is_some()
    }

    pub fn toggle(&mut self, now: Duration) {
        if self.playing() {
            self.tick(now);
            self.anchor = None;
        } else {
            if self.frame == self.last_frame {
                self.frame = 0;
            }
            self.anchor = Some((now, self.frame));
        }
    }

    pub fn tick(&mut self, now: Duration) {
        if let Some((start, base)) = self.anchor {
            let elapsed = now.saturating_sub(start).as_nanos();
            let steps = elapsed * u128::from(FPS) / u128::from(NANOS_PER_SECOND);
            self.frame = (u128::from(base) + steps).min(u128::from(self.last_frame)) as u32;
            if self.frame == self.last_frame {
                self.anchor = None;
            }
        }
    }

    pub fn step(&mut self, forward: bool) {
        self.anchor = None;
        self.frame = if forward {
            (self.frame + 1).min(self.last_frame)
        } else {
            self.frame.saturating_sub(1)
        };
    }

    pub fn restart(&mut self) {
        self.anchor = None;
        self.frame = 0;
    }

    pub fn deadline(&self) -> Option<Duration> {
        self.anchor.map(|(start, base)| {
            let steps = u64::from(self.frame - base + 1);
            let nanos = (steps * NANOS_PER_SECOND).div_ceil(u64::from(FPS));
            start + Duration::from_nanos(nanos)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn plays_at_24_fps_from_elapsed_time_and_pauses_in_place() {
        let mut playback = Playback::new(2.0);
        playback.tick(ms(100));
        assert_eq!(playback.frame(), 0);
        assert_eq!(playback.deadline(), None);

        playback.toggle(ms(100));
        assert_eq!(playback.deadline(), Some(Duration::from_nanos(141_666_667)));
        playback.tick(ms(141));
        assert_eq!(playback.frame(), 0);
        playback.tick(ms(142));
        assert_eq!(playback.frame(), 1);
        playback.tick(ms(600));
        assert_eq!(playback.frame(), 12);
        assert_eq!(playback.seconds(), 0.5);

        playback.toggle(ms(620));
        assert_eq!(playback.deadline(), None);
        playback.tick(ms(1200));
        assert_eq!(playback.frame(), 12);
        playback.toggle(ms(1200));
        playback.tick(ms(1250));
        assert_eq!(playback.frame(), 13);
    }

    #[test]
    fn steps_one_frame_and_holds_the_exact_end_pose() {
        let mut playback = Playback::new(0.06);
        playback.step(false);
        assert_eq!(playback.frame(), 0);
        playback.toggle(ms(0));
        playback.step(true);
        assert_eq!(playback.frame(), 1);
        assert_eq!(playback.seconds(), 1.0 / 24.0);
        assert_eq!(playback.deadline(), None);
        playback.step(true);
        playback.step(true);
        assert_eq!(playback.frame(), 2);
        assert_eq!(playback.seconds(), 0.06);
        playback.step(false);
        assert_eq!(playback.frame(), 1);
    }

    #[test]
    fn stops_at_end_play_rewinds_and_restart_pauses_at_zero() {
        let mut playback = Playback::new(0.06);
        playback.toggle(ms(0));
        playback.tick(ms(1000));
        assert_eq!(playback.frame(), 2);
        assert_eq!(playback.seconds(), 0.06);
        assert_eq!(playback.deadline(), None);

        playback.toggle(ms(1000));
        assert_eq!(playback.frame(), 0);
        playback.tick(ms(1050));
        assert_eq!(playback.frame(), 1);
        playback.restart();
        playback.tick(ms(1100));
        assert_eq!(playback.frame(), 0);
        assert_eq!(playback.deadline(), None);
    }
}
