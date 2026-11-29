use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Bucket {
    rate: AtomicU64,
    state: Mutex<(f64, Instant)>,
}

#[derive(Clone)]
pub struct SpeedLimit {
    inner: Arc<Bucket>,
}

impl std::fmt::Debug for SpeedLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("SpeedLimit").field(&self.get()).finish()
    }
}

impl SpeedLimit {
    pub fn new(bytes_per_sec: u64) -> Self {
        Self {
            inner: Arc::new(Bucket {
                rate: AtomicU64::new(bytes_per_sec),
                state: Mutex::new((bytes_per_sec as f64, Instant::now())),
            }),
        }
    }

    pub fn unlimited() -> Self {
        Self::new(0)
    }

    pub fn set(&self, bytes_per_sec: u64) {
        self.inner.rate.store(bytes_per_sec, Ordering::Relaxed);
    }

    pub fn get(&self) -> u64 {
        self.inner.rate.load(Ordering::Relaxed)
    }

    pub async fn take(&self, n: usize) {
        let rate = self.get();
        // 0 = limitsiz, kovaya hic dokunma
        if rate == 0 {
            return;
        }
        let wait = {
            let mut s = self.inner.state.lock().unwrap();
            let now = Instant::now();
            let burst = rate as f64;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unlimited_never_waits() {
        let l = SpeedLimit::unlimited();
        let t = Instant::now();
        for _ in 0..1000 {
            l.take(1 << 20).await;
        }
        assert!(t.elapsed() < Duration::from_millis(50));
    }

    #[tokio::test]
    async fn limit_slows_down_and_can_change_live() {
        let l = SpeedLimit::new(1_000_000);
        let t = Instant::now();
        l.take(1_500_000).await;
        assert!(t.elapsed() >= Duration::from_millis(400));
        l.set(0);
        let t = Instant::now();
        l.take(10_000_000).await;
        assert!(t.elapsed() < Duration::from_millis(50));
    }
}
