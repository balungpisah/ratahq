//! Which client address an unauthenticated API request is limited as
//! (`docs/plans/end-person-authentication.md` P2 review, M2).
//!
//! The same machinery as `ratahq-shell`'s `client_ip` and `rate_limit` modules, reproduced
//! here because the API must not depend on the shell crate (whose graph carries
//! `openidconnect`, outside the API's reviewed crypto-bigint exposure). Behind Caddy every
//! connection peer is Caddy, so the API believes `X-Forwarded-For` from exactly one configured
//! proxy (`RATAHQ_API_TRUSTED_PROXY`: one IP address, or one DNS name re-resolved while the
//! process runs) and from nobody else; the key is then the rightmost entry, the address the
//! proxy itself appended. Any other peer is keyed on itself whatever headers it carries; a
//! missing or unparsable entry falls back to the peer (the proxy's shared bucket), which is
//! stricter, never looser. IPv6 keys are grouped by /64.

use std::{
    collections::{BTreeMap, HashMap},
    net::{IpAddr, Ipv6Addr, SocketAddr, ToSocketAddrs},
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use axum::http::HeaderMap;

/// The connection peer, installed as a request extension by the accept loop.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PeerAddress(pub SocketAddr);

/// The one proxy whose `X-Forwarded-For` is believed. Never inferred.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum TrustedProxy {
    #[default]
    None,
    Address(IpAddr),
    Host(String),
}

impl TrustedProxy {
    pub const ENV: &'static str = "RATAHQ_API_TRUSTED_PROXY";

    pub fn from_env() -> Result<Self, &'static str> {
        match std::env::var(Self::ENV) {
            Err(std::env::VarError::NotPresent) => Ok(Self::None),
            Err(std::env::VarError::NotUnicode(_)) => Err("RATAHQ_API_TRUSTED_PROXY is invalid"),
            Ok(value) => Self::parse(&value).ok_or("RATAHQ_API_TRUSTED_PROXY is invalid"),
        }
    }

    /// One IP address or one DNS name. Wildcards, CIDR ranges and lists are refused.
    pub fn parse(raw: &str) -> Option<Self> {
        if let Ok(address) = raw.parse::<IpAddr>() {
            if address.is_unspecified() || address.is_multicast() {
                return None;
            }
            return Some(Self::Address(address.to_canonical()));
        }
        let valid_label = |label: &str| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        };
        if raw.is_empty() || raw.len() > 253 || !raw.split('.').all(valid_label) {
            return None;
        }
        Some(Self::Host(raw.to_ascii_lowercase()))
    }
}

const REFRESH_INTERVAL: Duration = Duration::from_secs(10);
const RENEW_AFTER: Duration = Duration::from_secs(5);

pub struct TrustedProxies {
    spec: TrustedProxy,
    resolved: RwLock<(Vec<IpAddr>, Instant)>,
    refreshing: AtomicBool,
}

impl std::fmt::Debug for TrustedProxies {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TrustedProxies")
            .field("spec", &self.spec)
            .finish_non_exhaustive()
    }
}

impl TrustedProxies {
    /// Resolves a named proxy once, synchronously; call from a blocking context at startup.
    pub fn new(spec: TrustedProxy) -> Arc<Self> {
        let addresses = match &spec {
            TrustedProxy::Host(host) => resolve(host),
            TrustedProxy::None | TrustedProxy::Address(_) => Vec::new(),
        };
        Arc::new(Self {
            spec,
            resolved: RwLock::new((addresses, Instant::now())),
            refreshing: AtomicBool::new(false),
        })
    }

    pub fn is_trusted(self: &Arc<Self>, peer: IpAddr) -> bool {
        let peer = peer.to_canonical();
        match &self.spec {
            TrustedProxy::None => false,
            TrustedProxy::Address(address) => *address == peer,
            TrustedProxy::Host(host) => {
                let (hit, age) = {
                    let guard = self
                        .resolved
                        .read()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    (guard.0.contains(&peer), guard.1.elapsed())
                };
                if age >= RENEW_AFTER {
                    self.refresh_in_background(host.clone());
                }
                hit && age < REFRESH_INTERVAL
            }
        }
    }

    fn refresh_in_background(self: &Arc<Self>, host: String) {
        if self.refreshing.swap(true, Ordering::AcqRel) {
            return;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            self.refreshing.store(false, Ordering::Release);
            return;
        };
        let this = Arc::clone(self);
        runtime.spawn_blocking(move || {
            let addresses = resolve(&host);
            *this
                .resolved
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = (addresses, Instant::now());
            this.refreshing.store(false, Ordering::Release);
        });
    }
}

fn resolve(host: &str) -> Vec<IpAddr> {
    (host, 0)
        .to_socket_addrs()
        .map(|addresses| addresses.map(|a| a.ip().to_canonical()).collect())
        .unwrap_or_default()
}

/// The limit key for one request: IPv4 whole, IPv6 by /64. A request with no recorded peer
/// (in-process tests) is keyed on the unspecified address, one shared bucket.
pub fn client_key(
    peer: Option<PeerAddress>,
    headers: &HeaderMap,
    trusted: &Arc<TrustedProxies>,
) -> IpAddr {
    let Some(PeerAddress(peer)) = peer else {
        return IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED);
    };
    let peer = peer.ip().to_canonical();
    let address = if trusted.is_trusted(peer) {
        rightmost_forwarded_for(headers).unwrap_or(peer)
    } else {
        peer
    };
    limit_key(address)
}

fn rightmost_forwarded_for(headers: &HeaderMap) -> Option<IpAddr> {
    let last_line = headers.get_all("x-forwarded-for").iter().next_back()?;
    let entry = last_line.to_str().ok()?.rsplit(',').next()?.trim();
    entry.parse::<IpAddr>().ok().map(|ip| ip.to_canonical())
}

const IPV6_PREFIX_MASK: u128 = !((1_u128 << 64) - 1);

pub fn limit_key(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V4(v4) => IpAddr::V4(v4),
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from(u128::from(v6) & IPV6_PREFIX_MASK)),
    }
}

/// Token bucket per key, at most `capacity` keys, least-recently-seen evicted first.
/// Eviction only forgets spent tokens: it can never refuse a source that kept its burst.
pub struct KeyedRateLimiter<K> {
    inner: Mutex<Table<K>>,
    per_second: f64,
    burst: f64,
    capacity: usize,
}

/// Per-client-address limiter.
pub type RateLimiter = KeyedRateLimiter<IpAddr>;

impl<K> std::fmt::Debug for KeyedRateLimiter<K> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RateLimiter")
            .finish_non_exhaustive()
    }
}

struct Bucket {
    tokens: f64,
    last: Instant,
    touched: u64,
}

struct Table<K> {
    buckets: HashMap<K, Bucket>,
    recency: BTreeMap<u64, K>,
    clock: u64,
}

impl<K> Default for Table<K> {
    fn default() -> Self {
        Self {
            buckets: HashMap::new(),
            recency: BTreeMap::new(),
            clock: 0,
        }
    }
}

impl<K: Clone + Eq + std::hash::Hash> KeyedRateLimiter<K> {
    pub fn new(per_second: f64, burst: u32, capacity: usize) -> Self {
        Self {
            inner: Mutex::new(Table::default()),
            per_second,
            burst: f64::from(burst),
            capacity: capacity.max(1),
        }
    }

    pub fn allow(&self, key: K) -> bool {
        let now = Instant::now();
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
                key.clone(),
                Bucket {
                    tokens: self.burst,
                    last: now,
                    touched,
                },
            );
        }
        table.recency.insert(touched, key.clone());
        let Some(bucket) = table.buckets.get_mut(&key) else {
            return false;
        };
        let elapsed = now.saturating_duration_since(bucket.last).as_secs_f64();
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
    use axum::http::HeaderValue;
    use std::net::Ipv4Addr;

    const PROXY: IpAddr = IpAddr::V4(Ipv4Addr::new(172, 19, 0, 5));

    fn peer(ip: IpAddr) -> Option<PeerAddress> {
        Some(PeerAddress(SocketAddr::new(ip, 4242)))
    }

    fn xff(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", HeaderValue::from_str(value).unwrap());
        headers
    }

    #[test]
    fn only_the_configured_proxy_is_believed_and_the_rightmost_entry_wins() {
        let none = TrustedProxies::new(TrustedProxy::None);
        assert_eq!(client_key(peer(PROXY), &xff("198.51.100.7"), &none), PROXY);
        let trusted = TrustedProxies::new(TrustedProxy::Address(PROXY));
        assert_eq!(
            client_key(peer(PROXY), &xff("203.0.113.1, 198.51.100.7"), &trusted),
            "198.51.100.7".parse::<IpAddr>().unwrap()
        );
        let other = IpAddr::V4(Ipv4Addr::new(172, 19, 0, 9));
        assert_eq!(
            client_key(peer(other), &xff("198.51.100.7"), &trusted),
            other
        );
        assert_eq!(client_key(peer(PROXY), &xff("garbage"), &trusted), PROXY);
    }

    #[test]
    fn ipv6_is_grouped_by_slash_64_and_lists_or_ranges_are_refused() {
        assert_eq!(
            limit_key("2001:db8:1:2::1".parse().unwrap()),
            limit_key("2001:db8:1:2:ffff::9".parse().unwrap())
        );
        assert_eq!(TrustedProxy::parse("10.0.0.0/8"), None);
        assert_eq!(TrustedProxy::parse("a,b"), None);
        assert_eq!(TrustedProxy::parse("0.0.0.0"), None);
        assert_eq!(
            TrustedProxy::parse("caddy"),
            Some(TrustedProxy::Host("caddy".into()))
        );
    }

    #[test]
    fn one_key_at_its_burst_does_not_spend_another_keys_tokens() {
        let limiter = RateLimiter::new(0.0, 3, 16);
        let a = IpAddr::V4(Ipv4Addr::new(198, 51, 100, 1));
        let b = IpAddr::V4(Ipv4Addr::new(198, 51, 100, 2));
        assert!((0..3).all(|_| limiter.allow(a)));
        assert!(!limiter.allow(a));
        assert!(limiter.allow(b));
    }
}
