//! Which address a demo request is rate-limited as.
//!
//! Behind Caddy every connection peer is Caddy, so keying on the peer makes the per-client limit
//! global. The shell therefore believes `X-Forwarded-For` from exactly one configured proxy
//! ([`TrustedProxy`]) and from nobody else: a request from any other peer is keyed on that peer
//! whatever headers it carries. From the trusted proxy the key is the rightmost entry, which is
//! the address the proxy itself observed and appended; entries to its left are client-supplied.
//! A missing or unparsable entry falls back to the peer, i.e. the proxy's shared bucket, which
//! is stricter, never looser.

use std::{
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{HeaderMap, request::Parts},
};

use crate::config::TrustedProxy;

/// A named proxy's resolved addresses are trusted for at most this long. After that the entry has
/// expired: no peer is trusted on its strength, whether or not the peer is still in it, and the
/// next request schedules one re-resolution. So an address Caddy held before it was recreated
/// stops being trusted within this TTL even when only that old address keeps sending traffic.
const REFRESH_INTERVAL: Duration = Duration::from_secs(10);
/// From this age a request schedules a background re-resolution while the entry is still trusted,
/// so steady traffic renews it before it expires instead of falling into the shared bucket for
/// the moment between expiry and the refresh landing.
const RENEW_AFTER: Duration = Duration::from_secs(5);

pub struct TrustedProxies {
    spec: TrustedProxy,
    resolved: RwLock<(Vec<IpAddr>, Instant)>,
    refreshing: AtomicBool,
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
                if age >= RENEW_AFTER && age < REFRESH_INTERVAL {
                    // Still valid: renew ahead of expiry, off the request path.
                    self.refresh_in_background(host.clone());
                }
                if age >= REFRESH_INTERVAL {
                    // Expired: refresh, and until the refresh lands key this request on its
                    // peer (the shared bucket), which is stricter, never looser.
                    self.refresh_in_background(host.clone());
                    return false;
                }
                hit
            }
        }
    }

    /// The cached addresses expired (the proxy may have been recreated with a new address):
    /// refresh off the request path. Until the refresh lands every peer is keyed as itself (one
    /// shared bucket for the proxy), which fails closed.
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
            {
                let mut guard = this
                    .resolved
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                *guard = (addresses, Instant::now());
            }
            this.refreshing.store(false, Ordering::Release);
        });
    }

    /// Block until any in-flight refresh has finished. Tests only.
    #[cfg(test)]
    pub(crate) async fn settle(&self) {
        while self.refreshing.load(Ordering::Acquire) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
}

fn resolve(host: &str) -> Vec<IpAddr> {
    (host, 0)
        .to_socket_addrs()
        .map(|addresses| addresses.map(|a| a.ip().to_canonical()).collect())
        .unwrap_or_default()
}

/// Best-effort peer address, extracted without ever rejecting: `None` when the
/// service stack did not install connect info. Callers choose the posture for
/// that case; login mirrors the demo middleware and allows it.
pub struct ClientPeer(pub Option<SocketAddr>);

impl<S> FromRequestParts<S> for ClientPeer
where
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(
            parts
                .extensions
                .get::<ConnectInfo<SocketAddr>>()
                .map(|info| info.0),
        ))
    }
}

/// The rate-limit key for one request.
pub fn client_key(peer: IpAddr, headers: &HeaderMap, trusted: &Arc<TrustedProxies>) -> IpAddr {
    let peer = peer.to_canonical();
    if !trusted.is_trusted(peer) {
        return peer;
    }
    rightmost_forwarded_for(headers).unwrap_or(peer)
}

fn rightmost_forwarded_for(headers: &HeaderMap) -> Option<IpAddr> {
    let last_line = headers.get_all("x-forwarded-for").iter().next_back()?;
    let entry = last_line.to_str().ok()?.rsplit(',').next()?.trim();
    entry.parse::<IpAddr>().ok().map(|ip| ip.to_canonical())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use axum::http::HeaderValue;
    use std::net::Ipv4Addr;

    const PROXY: IpAddr = IpAddr::V4(Ipv4Addr::new(172, 19, 0, 5));
    const OTHER_PEER: IpAddr = IpAddr::V4(Ipv4Addr::new(172, 19, 0, 9));
    const CLIENT: IpAddr = IpAddr::V4(Ipv4Addr::new(198, 51, 100, 7));

    fn xff(values: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append("x-forwarded-for", HeaderValue::from_str(value).unwrap());
        }
        headers
    }

    #[test]
    fn untrusted_peer_is_keyed_on_itself_even_with_forwarded_headers() {
        let none = TrustedProxies::new(TrustedProxy::None);
        assert_eq!(client_key(PROXY, &xff(&["198.51.100.7"]), &none), PROXY);
        let only_proxy = TrustedProxies::new(TrustedProxy::Address(PROXY));
        assert_eq!(
            client_key(OTHER_PEER, &xff(&["198.51.100.7"]), &only_proxy),
            OTHER_PEER,
            "a spoofed X-Forwarded-For from a peer that is not the proxy is ignored"
        );
    }

    #[test]
    fn trusted_proxy_uses_the_rightmost_forwarded_entry() {
        let trusted = TrustedProxies::new(TrustedProxy::Address(PROXY));
        assert_eq!(client_key(PROXY, &xff(&["198.51.100.7"]), &trusted), CLIENT);
        assert_eq!(
            client_key(PROXY, &xff(&["203.0.113.1, 198.51.100.7"]), &trusted),
            CLIENT,
            "a client-supplied left entry cannot choose its bucket"
        );
        assert_eq!(
            client_key(PROXY, &xff(&["203.0.113.1", "198.51.100.7"]), &trusted),
            CLIENT,
            "the last header line carries the proxy's own entry"
        );
    }

    #[test]
    fn trusted_proxy_without_a_usable_entry_falls_back_to_the_shared_bucket() {
        let trusted = TrustedProxies::new(TrustedProxy::Address(PROXY));
        assert_eq!(client_key(PROXY, &HeaderMap::new(), &trusted), PROXY);
        assert_eq!(client_key(PROXY, &xff(&["not-an-ip"]), &trusted), PROXY);
        assert_eq!(
            client_key(PROXY, &xff(&["198.51.100.7, "]), &trusted),
            PROXY
        );
    }

    #[test]
    fn named_proxy_resolves_and_v4_mapped_peers_match() {
        let trusted = TrustedProxies::new(TrustedProxy::Host("localhost".to_owned()));
        let loopback = IpAddr::V4(Ipv4Addr::LOCALHOST);
        assert_eq!(
            client_key(loopback, &xff(&["198.51.100.7"]), &trusted),
            CLIENT
        );
        let mapped: IpAddr = "::ffff:127.0.0.1".parse().unwrap();
        assert_eq!(
            client_key(mapped, &xff(&["198.51.100.7"]), &trusted),
            CLIENT
        );
        assert_eq!(
            client_key(OTHER_PEER, &xff(&["198.51.100.7"]), &trusted),
            OTHER_PEER
        );
    }

    #[tokio::test]
    async fn named_proxy_refresh_is_off_the_request_path_and_rate_bounded() {
        let trusted = TrustedProxies::new(TrustedProxy::Host("localhost".to_owned()));
        // Force staleness, then miss: the miss answers immediately and schedules one refresh.
        {
            let mut guard = trusted.resolved.write().unwrap();
            guard.0.clear();
            guard.1 = Instant::now().checked_sub(REFRESH_INTERVAL).unwrap();
        }
        let loopback = IpAddr::V4(Ipv4Addr::LOCALHOST);
        assert!(!trusted.is_trusted(loopback), "a miss is not trusted");
        trusted.settle().await;
        assert!(
            trusted.is_trusted(loopback),
            "the refresh restored the address"
        );
        // A fresh cache does not refresh on a miss.
        assert!(!trusted.is_trusted(OTHER_PEER));
        assert!(!trusted.refreshing.load(Ordering::Acquire));
    }

    #[tokio::test]
    async fn a_stale_proxy_address_expires_even_when_it_is_the_only_peer() {
        // Caddy used to be OTHER_PEER and was recreated; the name now resolves to loopback. Only
        // the old address keeps sending traffic, so no unknown peer ever misses the cache.
        let trusted = TrustedProxies::new(TrustedProxy::Host("localhost".to_owned()));
        {
            let mut guard = trusted.resolved.write().unwrap();
            guard.0 = vec![OTHER_PEER];
            guard.1 = Instant::now();
        }
        assert!(
            trusted.is_trusted(OTHER_PEER),
            "within the TTL the cached address is trusted"
        );
        trusted.resolved.write().unwrap().1 = Instant::now().checked_sub(REFRESH_INTERVAL).unwrap();
        assert_eq!(
            client_key(OTHER_PEER, &xff(&["198.51.100.7"]), &trusted),
            OTHER_PEER,
            "an expired entry is not trusted, even for a peer it still lists"
        );
        trusted.settle().await;
        assert!(
            !trusted.is_trusted(OTHER_PEER),
            "after the refresh the old address is gone"
        );
        assert!(trusted.is_trusted(IpAddr::V4(Ipv4Addr::LOCALHOST)));
    }

    #[tokio::test]
    async fn steady_traffic_renews_the_proxy_address_before_it_expires() {
        let trusted = TrustedProxies::new(TrustedProxy::Host("localhost".to_owned()));
        let loopback = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let aged = Instant::now().checked_sub(RENEW_AFTER).unwrap();
        trusted.resolved.write().unwrap().1 = aged;
        assert!(
            trusted.is_trusted(loopback),
            "an entry past RENEW_AFTER but inside the TTL is still trusted"
        );
        trusted.settle().await;
        assert!(
            trusted.resolved.read().unwrap().1 > aged,
            "the request scheduled a renewal ahead of expiry"
        );
        assert!(trusted.is_trusted(loopback));
    }
}
