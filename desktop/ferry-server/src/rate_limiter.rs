use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct Counter {
    start: Instant,
    count: i32,
}

#[derive(Default)]
pub struct RateLimiter {
    counters: Mutex<HashMap<String, Counter>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// 与 .NET `RateLimiter.TryAcquire` 相同的固定窗口语义。
    pub fn try_acquire(&self, key: &str, limit: i32, window: Duration) -> bool {
        if limit <= 0 {
            return true;
        }

        let mut counters = self.counters.lock().expect("rate limiter lock");
        if counters.len() > 10000 {
            counters.clear();
        }

        let counter = counters.entry(key.to_string()).or_insert_with(|| Counter {
            start: Instant::now(),
            count: 0,
        });

        let now = Instant::now();
        if now.duration_since(counter.start) >= window {
            counter.start = now;
            counter.count = 0;
        }

        if counter.count >= limit {
            return false;
        }

        counter.count += 1;
        true
    }
}
