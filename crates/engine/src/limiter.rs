use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct Limiter {
    rate: u64,
    state: Mutex<(f64, Instant)>,
}

impl Limiter {
    pub fn new(bytes_per_sec: u64) -> Self {
        Self {
            rate: bytes_per_sec.max(1),
            state: Mutex::new((bytes_per_sec as f64, Instant::now())),
        }
    }

    pub async fn take(&self, n: usize) {
        let wait = {
            let mut s = self.state.lock().unwrap();
            let now = Instant::now();
            let burst = self.rate as f64;
            s.0 = (s.0 + now.duration_since(s.1).as_secs_f64() * burst).min(burst);
            s.1 = now;
            s.0 -= n as f64;
            if s.0 >= 0.0 {
                None
            } else {
                Some(Duration::from_secs_f64(-s.0 / burst))
            }
        };
        if let Some(d) = wait {
            tokio::time::sleep(d).await;
        }
    }
}
