use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(2);
const HOLD_AFTER_NO_GAIN: Duration = Duration::from_secs(15);
const HOLD_AFTER_THROTTLE: Duration = Duration::from_secs(30);

pub struct Ramp {
    max: usize,
    best: f64,
    mark: (Instant, u64),
    hold_until: Option<Instant>,
}

impl Ramp {
    pub fn new(max: usize, now: Instant, bytes: u64) -> Self {
        Self {
            max: max.max(1),
            best: 0.0,
            mark: (now, bytes),
            hold_until: None,
        }
    }

    pub fn step(
        &mut self,
        now: Instant,
        bytes: u64,
        limit: usize,
        running: usize,
        throttled: bool,
    ) -> usize {
        if throttled {
            self.hold_until = Some(now + HOLD_AFTER_THROTTLE);
            self.best = 0.0;
            self.mark = (now, bytes);
            return limit;
        }
        let dt = now.duration_since(self.mark.0);
        if dt < WINDOW {
            return limit;
        }
        let speed = bytes.saturating_sub(self.mark.1) as f64 / dt.as_secs_f64();
        self.mark = (now, bytes);

        if self.hold_until.is_some_and(|t| now < t) || running < limit {
            self.best = self.best.max(speed);
            return limit;
        }
        if limit >= self.max {
            return limit;
        }

        // ilk olcum + yeni baglantı hızı arttırdı mı bak, artmadıysa sunucuyu yorma geri al
        if self.best == 0.0 || speed > self.best * 1.5 {
            self.best = self.best.max(speed);
            return (limit * 2).min(self.max);
        }
        if speed > self.best * 1.1 {
            self.best = speed;
            return limit + 1;
        }
        self.hold_until = Some(now + HOLD_AFTER_NO_GAIN);
        limit.saturating_sub(1).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1024 * 1024;

    #[test]
    fn grows_while_speed_grows() {
        let t0 = Instant::now();
        let mut r = Ramp::new(8, t0, 0);
        let l = r.step(t0 + WINDOW, 10 * MB, 2, 2, false);
        assert_eq!(l, 4);
        let l = r.step(t0 + WINDOW * 2, 30 * MB, l, l, false);
        assert_eq!(l, 8);
    }

    #[test]
    fn backs_off_on_plateau() {
        let t0 = Instant::now();
        let mut r = Ramp::new(8, t0, 0);
        let l = r.step(t0 + WINDOW, 10 * MB, 2, 2, false);
        let l = r.step(t0 + WINDOW * 2, 20 * MB, l, l, false);
        assert_eq!(l, 3);
        let l2 = r.step(t0 + WINDOW * 3, 30 * MB, l, l, false);
        assert_eq!(l2, l);
    }

    #[test]
    fn throttle_freezes_growth() {
        let t0 = Instant::now();
        let mut r = Ramp::new(8, t0, 0);
        assert_eq!(r.step(t0 + WINDOW, 10 * MB, 2, 2, true), 2);
        assert_eq!(r.step(t0 + WINDOW * 3, 50 * MB, 2, 2, false), 2);
    }

    #[test]
    fn waits_until_saturated() {
        let t0 = Instant::now();
        let mut r = Ramp::new(8, t0, 0);
        assert_eq!(r.step(t0 + WINDOW, 10 * MB, 4, 2, false), 4);
    }
}
