//! Bounded per-IP token bucket for the unauthenticated demo role.
//!
//! Fixed capacity with idle eviction so the table cannot grow without bound.
//! Keys are chosen by `client_ip::client_key`: the connection peer, or the rightmost
//! `X-Forwarded-For` entry only when the peer is the one configured trusted proxy.

use std::{collections::HashMap, net::IpAddr, time::Instant};

use std::sync::Mutex;

const MAX_TRACKED_IPS: usize = 10_000;
const IDLE_EVICT_SECONDS: u64 = 60;

/// Simple token bucket limiter: `burst` tokens max, refilled at
/// `per_second` tokens per second per IP.
pub struct RateLimiter {
    inner: Mutex<HashMap<IpAddr, Bucket>>,
    per_second: f64,
    burst: f64,
}

struct Bucket {
    tokens: f64,
    last: Instant,
}

impl RateLimiter {
    pub fn new(per_second: f64, burst: u32) -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
            per_second,
            burst: f64::from(burst),
        }
    }

    /// Returns true when the request may proceed.
    pub fn allow(&self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let mut table = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !table.contains_key(&ip) && table.len() >= MAX_TRACKED_IPS {
            // Bounded: drop idle entries first; if still full, refuse (fail closed).
            table
                .retain(|_, bucket| now.duration_since(bucket.last).as_secs() < IDLE_EVICT_SECONDS);
            if table.len() >= MAX_TRACKED_IPS {
                return false;
            }
        }
        let bucket = table.entry(ip).or_insert(Bucket {
            tokens: self.burst,
            last: now,
        });
        let elapsed = now.duration_since(bucket.last).as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed * self.per_second).min(self.burst);
        bucket.last = now;
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn burst_then_refuses() {
        let limiter = RateLimiter::new(1.0, 3);
        let ip = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
        assert!(limiter.allow(ip));
        assert!(limiter.allow(ip));
        assert!(limiter.allow(ip));
        assert!(!limiter.allow(ip));
    }

    #[test]
    fn distinct_ips_have_distinct_buckets() {
        let limiter = RateLimiter::new(1.0, 1);
        let a = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));
        let b = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2));
        assert!(limiter.allow(a));
        assert!(limiter.allow(b));
        assert!(!limiter.allow(a));
        assert!(!limiter.allow(b));
    }
}
