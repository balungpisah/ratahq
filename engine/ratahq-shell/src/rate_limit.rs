//! Bounded per-client token bucket for the unauthenticated routes.
//!
//! Addresses come from `client_ip::client_key`: the connection peer, or the rightmost
//! `X-Forwarded-For` entry only when the peer is the one configured trusted proxy. The limiter
//! then groups them into a key: an IPv4 address is its own key (an IPv4-mapped IPv6 address
//! counts as IPv4), an IPv6 address is keyed by its /64 prefix, the smallest block a single
//! subscriber is routinely handed, so one host cannot mint fresh buckets by rotating addresses
//! inside its own prefix.
//!
//! The table holds at most `capacity` keys. When a new key arrives at a full table the
//! least-recently-seen key is evicted (O(log n) under the lock, no scan). Eviction only ever
//! forgets spent tokens, so a flood of distinct sources can at worst reset buckets; it can never
//! make the limiter refuse a source that has not spent its own burst.

use std::{
    collections::{BTreeMap, HashMap},
    net::{IpAddr, Ipv6Addr},
    sync::Mutex,
    time::{Duration, Instant},
};

const MAX_TRACKED_KEYS: usize = 10_000;
const IPV6_PREFIX_MASK: u128 = !((1_u128 << 64) - 1);

/// Simple token bucket limiter: `burst` tokens max, refilled at
/// `per_second` tokens per second per key.
pub struct RateLimiter {
    inner: Mutex<Table>,
    per_second: f64,
    burst: f64,
    capacity: usize,
}

struct Bucket {
    tokens: f64,
    last: Instant,
    /// Position in `Table::recency`; larger is more recent.
    touched: u64,
}

#[derive(Default)]
struct Table {
    buckets: HashMap<IpAddr, Bucket>,
    /// `touched` -> key, oldest first. Every bucket has exactly one entry here.
    recency: BTreeMap<u64, IpAddr>,
    clock: u64,
}

/// The bucket key for one client address: IPv4 whole, IPv6 by /64.
pub fn limit_key(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V4(v4) => IpAddr::V4(v4),
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from(u128::from(v6) & IPV6_PREFIX_MASK)),
    }
}

impl RateLimiter {
    pub fn new(per_second: f64, burst: u32) -> Self {
        Self::with_capacity(per_second, burst, MAX_TRACKED_KEYS)
    }

    /// As [`RateLimiter::new`] with an explicit key capacity (at least one).
    pub fn with_capacity(per_second: f64, burst: u32, capacity: usize) -> Self {
        Self {
            inner: Mutex::new(Table::default()),
            per_second,
            burst: f64::from(burst),
            capacity: capacity.max(1),
        }
    }

    /// `Ok` when the request may proceed; otherwise the time until this key's next token.
    pub fn check(&self, ip: IpAddr) -> Result<(), Duration> {
        self.check_at(ip, Instant::now())
    }

    fn check_at(&self, ip: IpAddr, now: Instant) -> Result<(), Duration> {
        let key = limit_key(ip);
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let table = &mut *guard;
        table.clock += 1;
        let touched = table.clock;
        if let Some(bucket) = table.buckets.get_mut(&key) {
            table.recency.remove(&bucket.touched);
            bucket.touched = touched;
        } else {
            if table.buckets.len() >= self.capacity
                && let Some((_, oldest)) = table.recency.pop_first()
            {
                table.buckets.remove(&oldest);
            }
            table.buckets.insert(
                key,
                Bucket {
                    tokens: self.burst,
                    last: now,
                    touched,
                },
            );
        }
        table.recency.insert(touched, key);
        let Some(bucket) = table.buckets.get_mut(&key) else {
            return Err(Duration::MAX);
        };
        let elapsed = now.saturating_duration_since(bucket.last).as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed * self.per_second).min(self.burst);
        bucket.last = now;
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            return Ok(());
        }
        Err(if self.per_second > 0.0 {
            Duration::try_from_secs_f64((1.0 - bucket.tokens) / self.per_second)
                .unwrap_or(Duration::MAX)
        } else {
            Duration::MAX
        })
    }

    #[cfg(test)]
    fn tracked(&self) -> (usize, usize) {
        let table = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        (table.buckets.len(), table.recency.len())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    fn v6(text: &str) -> IpAddr {
        IpAddr::V6(text.parse::<Ipv6Addr>().unwrap())
    }

    #[test]
    fn burst_then_refuses() {
        let limiter = RateLimiter::new(1.0, 3);
        let ip = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
        assert!(limiter.check(ip).is_ok());
        assert!(limiter.check(ip).is_ok());
        assert!(limiter.check(ip).is_ok());
        assert!(limiter.check(ip).is_err());
    }

    #[test]
    fn distinct_ips_have_distinct_buckets() {
        let limiter = RateLimiter::new(1.0, 1);
        let a = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));
        let b = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2));
        assert!(limiter.check(a).is_ok());
        assert!(limiter.check(b).is_ok());
        assert!(limiter.check(a).is_err());
        assert!(limiter.check(b).is_err());
    }

    #[test]
    fn ipv6_addresses_in_one_slash_64_share_a_bucket() {
        let limiter = RateLimiter::new(0.0, 2);
        assert!(limiter.check(v6("2001:db8:1:2::1")).is_ok());
        assert!(
            limiter
                .check(v6("2001:db8:1:2:ffff:ffff:ffff:ffff"))
                .is_ok()
        );
        assert!(
            limiter.check(v6("2001:db8:1:2:dead:beef::7")).is_err(),
            "a fresh address inside the same /64 got a fresh bucket"
        );
        assert!(
            limiter.check(v6("2001:db8:1:3::1")).is_ok(),
            "the neighbouring /64 is a different client"
        );
        assert_eq!(limiter.tracked(), (2, 2));
    }

    #[test]
    fn ipv4_mapped_ipv6_is_keyed_as_ipv4() {
        let limiter = RateLimiter::new(0.0, 1);
        assert!(limiter.check(v6("::ffff:198.51.100.7")).is_ok());
        assert!(
            limiter
                .check(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 7)))
                .is_err()
        );
        assert!(
            limiter
                .check(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 8)))
                .is_ok(),
            "IPv4 is keyed by the full address, not a prefix"
        );
    }

    #[test]
    fn full_table_evicts_instead_of_refusing_a_new_source() {
        let limiter = RateLimiter::with_capacity(0.0, 1, 4);
        let now = Instant::now();
        for n in 0..4_u8 {
            assert!(
                limiter
                    .check_at(IpAddr::V4(Ipv4Addr::new(10, 0, 0, n)), now)
                    .is_ok()
            );
        }
        // Every tracked key is live (idle for zero seconds), yet a new source is served.
        let newcomer = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
        assert!(limiter.check_at(newcomer, now).is_ok());
        assert!(
            limiter.check_at(newcomer, now).is_err(),
            "newcomer keeps its bucket"
        );
        assert_eq!(limiter.tracked(), (4, 4));
    }

    #[test]
    fn eviction_takes_the_least_recently_seen_key() {
        let limiter = RateLimiter::with_capacity(0.0, 1, 3);
        let now = Instant::now();
        let [a, b, c, d] = [1_u8, 2, 3, 4].map(|n| IpAddr::V4(Ipv4Addr::new(10, 0, 0, n)));
        assert!(limiter.check_at(a, now).is_ok());
        assert!(limiter.check_at(b, now).is_ok());
        assert!(limiter.check_at(c, now).is_ok());
        // Touch a (refused, but seen): b is now the least recently seen.
        assert!(limiter.check_at(a, now).is_err());
        assert!(limiter.check_at(d, now).is_ok());
        assert!(
            limiter.check_at(a, now).is_err(),
            "a was evicted instead of b"
        );
        assert!(
            limiter.check_at(c, now).is_err(),
            "c was evicted instead of b"
        );
        assert!(limiter.check_at(b, now).is_ok(), "b was the one forgotten");
    }

    #[test]
    fn memory_stays_bounded_under_a_flood_of_sources() {
        let limiter = RateLimiter::with_capacity(1.0, 5, 64);
        for n in 0..10_000_u32 {
            let ip = if n % 2 == 0 {
                IpAddr::V4(Ipv4Addr::from(n))
            } else {
                IpAddr::V6(Ipv6Addr::from(u128::from(n) << 64))
            };
            assert!(limiter.check(ip).is_ok(), "source {n} refused");
        }
        assert_eq!(limiter.tracked(), (64, 64));
    }

    #[test]
    fn default_capacity_is_bounded() {
        let limiter = RateLimiter::new(1.0, 5);
        for n in 0..(MAX_TRACKED_KEYS as u32 + 500) {
            let _ = limiter.check(IpAddr::V4(Ipv4Addr::from(n)));
        }
        assert_eq!(limiter.tracked(), (MAX_TRACKED_KEYS, MAX_TRACKED_KEYS));
    }

    #[test]
    fn a_refusal_reports_the_time_until_the_next_token() {
        let limiter = RateLimiter::new(1.0 / 60.0, 2);
        let ip = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 9));
        let start = Instant::now();
        assert!(limiter.check_at(ip, start).is_ok());
        assert!(limiter.check_at(ip, start).is_ok());
        assert_eq!(limiter.check_at(ip, start), Err(Duration::from_secs(60)));
        let later = start + Duration::from_secs(15);
        let wait = limiter.check_at(ip, later).unwrap_err();
        assert!(
            wait > Duration::from_millis(44_999) && wait < Duration::from_millis(45_001),
            "{wait:?}"
        );
        assert!(
            limiter
                .check_at(ip, start + Duration::from_secs(60))
                .is_ok()
        );
    }

    #[test]
    fn a_limiter_that_never_refills_reports_an_unbounded_wait() {
        let limiter = RateLimiter::new(0.0, 1);
        let ip = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 10));
        assert!(limiter.check(ip).is_ok());
        assert_eq!(limiter.check(ip), Err(Duration::MAX));
    }
}
