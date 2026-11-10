//! Operator browser sessions: token-for-cookie login, CSRF, and expiry.
//!
//! The operator Bearer token never lives in the browser beyond the one login exchange:
//! `POST /operator/session` takes it once and returns an `HttpOnly`, `Secure`,
//! `SameSite=Strict` cookie holding a 256-bit session id. Reads accept the cookie;
//! mutations additionally require the per-session CSRF token (returned by login and
//! `GET /operator/session`, kept in page memory, sent as `x-csrf-token`).
//!
//! Sessions are bounded and in memory only, like the console state: at most
//! [`MAX_SESSIONS`] entries, idle-expired after [`IDLE_TIMEOUT`] and
//! absolute-expired after [`ABSOLUTE_TIMEOUT`]. A restart logs everyone out;
//! that is the documented single-instance trade.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::http::{HeaderMap, HeaderValue};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

use crate::config::constant_time_eq;

pub const SESSION_COOKIE: &str = "ratahq-operator-session";
pub const CSRF_HEADER: &str = "x-csrf-token";
const SESSION_ID_BYTES: usize = 32;
const CSRF_BYTES: usize = 32;
pub const MAX_SESSIONS: usize = 64;
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(30 * 60);
pub const ABSOLUTE_TIMEOUT: Duration = Duration::from_secs(12 * 60 * 60);
pub const LOGIN_BURST: u32 = 5;
pub const LOGIN_REFILL_PER_SECOND: f64 = 1.0 / 60.0;

struct Session {
    csrf: [u8; CSRF_BYTES],
    created: Instant,
    last_seen: Instant,
}

fn expired(now: Instant, session: &Session) -> bool {
    now.saturating_duration_since(session.created) > ABSOLUTE_TIMEOUT
        || now.saturating_duration_since(session.last_seen) > IDLE_TIMEOUT
}

fn lock(
    table: &Mutex<HashMap<[u8; 32], Session>>,
) -> std::sync::MutexGuard<'_, HashMap<[u8; 32], Session>> {
    table
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn random_32() -> Option<[u8; 32]> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes)
}

fn hash_id(id: &[u8; SESSION_ID_BYTES]) -> [u8; 32] {
    Sha256::digest(id).into()
}

fn encode(raw: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(raw)
}

fn decode_32(text: &str) -> Option<[u8; 32]> {
    URL_SAFE_NO_PAD
        .decode(text)
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
}

/// Bounded in-memory operator session table. Only id hashes are stored, so a
/// memory dump alone does not yield usable session cookies.
pub struct SessionTable {
    inner: Mutex<HashMap<[u8; 32], Session>>,
}

impl Default for SessionTable {
    fn default() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }
}

impl SessionTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mint a session. Returns `(session_id, csrf_token)` base64url-encoded, or
    /// `None` when entropy fails or the table is full after sweeping expired
    /// entries (fail closed: no eviction of live sessions).
    pub fn create(&self) -> Option<(String, String)> {
        let id = random_32()?;
        let csrf = random_32()?;
        let now = Instant::now();
        let mut table = lock(&self.inner);
        table.retain(|_, session| !expired(now, session));
        if table.len() >= MAX_SESSIONS {
            return None;
        }
        table.insert(
            hash_id(&id),
            Session {
                csrf,
                created: now,
                last_seen: now,
            },
        );
        Some((encode(&id), encode(&csrf)))
    }

    /// Validate a presented session id for reads. Touches idle time on success.
    pub fn validate(&self, presented: &str) -> bool {
        self.validate_at(presented, Instant::now())
    }

    fn validate_at(&self, presented: &str, now: Instant) -> bool {
        let Some(key) = decode_32(presented).map(|id| hash_id(&id)) else {
            return false;
        };
        let mut table = lock(&self.inner);
        let Some(session) = table.get_mut(&key) else {
            return false;
        };
        if expired(now, session) {
            table.remove(&key);
            return false;
        }
        session.last_seen = now;
        true
    }

    /// Outcome of a cookie-authenticated mutation attempt, decided under one
    /// lock so expiry, CSRF comparison, and idle touch agree.
    pub fn authorize_mutation(&self, presented_id: &str, presented_csrf: &str) -> MutationAuth {
        self.authorize_mutation_at(presented_id, presented_csrf, Instant::now())
    }

    fn authorize_mutation_at(
        &self,
        presented_id: &str,
        presented_csrf: &str,
        now: Instant,
    ) -> MutationAuth {
        let (Some(key), Some(csrf)) = (
            decode_32(presented_id).map(|id| hash_id(&id)),
            decode_32(presented_csrf),
        ) else {
            return MutationAuth::BadCsrf;
        };
        // A malformed session id and a wrong CSRF token are indistinguishable
        // here on purpose: both mean the caller does not hold this session's
        // secrets. Callers validate the session first when they need 401s.
        let mut table = lock(&self.inner);
        let Some(session) = table.get_mut(&key) else {
            return MutationAuth::NoSession;
        };
        if expired(now, session) {
            table.remove(&key);
            return MutationAuth::NoSession;
        }
        if !constant_time_eq(&session.csrf, &csrf) {
            return MutationAuth::BadCsrf;
        }
        session.last_seen = now;
        MutationAuth::Allowed
    }

    /// Return the CSRF token for a live session (backs `GET /operator/session`,
    /// so a reloaded page recovers its token without re-login).
    pub fn csrf_token(&self, presented: &str) -> Option<String> {
        let key = decode_32(presented).map(|id| hash_id(&id))?;
        let now = Instant::now();
        let mut table = lock(&self.inner);
        let session = table.get_mut(&key)?;
        if expired(now, session) {
            table.remove(&key);
            return None;
        }
        session.last_seen = now;
        Some(encode(&session.csrf))
    }

    /// Idempotent logout: unknown ids are simply absent afterwards.
    pub fn destroy(&self, presented: &str) {
        if let Some(key) = decode_32(presented).map(|id| hash_id(&id)) {
            lock(&self.inner).remove(&key);
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        lock(&self.inner).len()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MutationAuth {
    Allowed,
    NoSession,
    BadCsrf,
}

/// Strict cookie parse: exactly one non-empty `name` value across all `Cookie` headers. A
/// duplicate, a pair without `=`, or a non-text header fails closed.
pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let mut found: Option<String> = None;
    for value in headers.get_all(axum::http::header::COOKIE) {
        let text = value.to_str().ok()?;
        for pair in text.split(';') {
            let pair = pair.trim();
            if pair.is_empty() {
                continue;
            }
            let (candidate, val) = pair.split_once('=')?;
            if candidate.trim() == name {
                if found.is_some() {
                    return None;
                }
                found = Some(val.trim().to_owned());
            }
        }
    }
    found.filter(|value| !value.is_empty())
}

pub fn parse_session_cookie(headers: &HeaderMap) -> Option<String> {
    cookie_value(headers, SESSION_COOKIE)
}

pub fn set_session_cookie(session_id: &str) -> Option<HeaderValue> {
    HeaderValue::from_str(&format!(
        "{SESSION_COOKIE}={session_id}; Path=/operator; Secure; HttpOnly; SameSite=Strict; Max-Age={}",
        ABSOLUTE_TIMEOUT.as_secs()
    ))
    .ok()
}

pub fn clear_session_cookie() -> HeaderValue {
    HeaderValue::from_static(
        "ratahq-operator-session=; Path=/operator; Secure; HttpOnly; SameSite=Strict; Max-Age=0",
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn roundtrip_validates_and_destroys() {
        let table = SessionTable::new();
        let (id, csrf) = table.create().unwrap();
        assert!(table.validate(&id));
        assert_eq!(table.authorize_mutation(&id, &csrf), MutationAuth::Allowed);
        assert_eq!(table.csrf_token(&id), Some(csrf));
        table.destroy(&id);
        assert!(!table.validate(&id));
        assert_eq!(table.csrf_token(&id), None);
    }

    #[test]
    fn bogus_ids_never_validate() {
        let table = SessionTable::new();
        assert!(!table.validate(""));
        assert!(!table.validate("not-base64!!!"));
        assert!(!table.validate(&encode(&[7_u8; 16])));
        let (id, _) = table.create().unwrap();
        // Tamper the first character: all six of its bits are significant, unlike the
        // low bits of the final character of an unpadded encoding.
        let mut tampered = id.clone();
        let first = tampered.remove(0);
        tampered.insert(0, if first == 'A' { 'B' } else { 'A' });
        assert!(!table.validate(&tampered));
    }

    #[test]
    fn idle_expiry_removes_without_touch() {
        let table = SessionTable::new();
        let (id, _) = table.create().unwrap();
        let late = Instant::now() + IDLE_TIMEOUT + Duration::from_secs(1);
        assert!(!table.validate_at(&id, late));
        assert_eq!(table.len(), 0);
    }

    #[test]
    fn reads_refresh_idle_but_not_absolute() {
        let table = SessionTable::new();
        let (id, _) = table.create().unwrap();
        let soon = Instant::now() + IDLE_TIMEOUT - Duration::from_secs(60);
        assert!(table.validate_at(&id, soon));
        let past_absolute = Instant::now() + ABSOLUTE_TIMEOUT + Duration::from_secs(1);
        assert!(!table.validate_at(&id, past_absolute));
        assert_eq!(table.len(), 0);
    }

    #[test]
    fn wrong_csrf_is_bad_csrf_and_keeps_session() {
        let table = SessionTable::new();
        let (id, _) = table.create().unwrap();
        let other = encode(&random_32().unwrap());
        assert_eq!(table.authorize_mutation(&id, &other), MutationAuth::BadCsrf);
        assert_eq!(table.authorize_mutation(&id, "!!!"), MutationAuth::BadCsrf);
        assert!(table.validate(&id));
    }

    #[test]
    fn unknown_session_is_no_session() {
        let table = SessionTable::new();
        let id = encode(&random_32().unwrap());
        let csrf = encode(&random_32().unwrap());
        assert_eq!(
            table.authorize_mutation(&id, &csrf),
            MutationAuth::NoSession
        );
    }

    #[test]
    fn table_caps_and_one_logout_frees_one_slot() {
        let table = SessionTable::new();
        let mut ids = Vec::with_capacity(MAX_SESSIONS);
        for _ in 0..MAX_SESSIONS {
            let (id, _) = table.create().unwrap();
            ids.push(id);
        }
        assert_eq!(table.len(), MAX_SESSIONS);
        assert!(table.create().is_none());
        table.destroy(&ids[0]);
        assert!(table.create().is_some());
        assert_eq!(table.len(), MAX_SESSIONS);
    }

    #[test]
    fn create_sweeps_expired_entries_first() {
        let table = SessionTable::new();
        let (stale, _) = table.create().unwrap();
        // Expire it without sweeping, then fill the table: the stale entry's
        // slot is reclaimed by the create-time sweep.
        let late = Instant::now() + IDLE_TIMEOUT + Duration::from_secs(1);
        assert!(!table.validate_at(&stale, late));
        for _ in 0..MAX_SESSIONS {
            assert!(table.create().is_some());
        }
        assert_eq!(table.len(), MAX_SESSIONS);
    }

    #[test]
    fn cookie_parse_is_strict() {
        let headers = HeaderMap::new();
        assert_eq!(parse_session_cookie(&headers), None);

        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::COOKIE,
            HeaderValue::from_static("other=1; ratahq-operator-session=abc123; theme=dark"),
        );
        assert_eq!(parse_session_cookie(&headers).as_deref(), Some("abc123"));

        // Duplicate session cookie: ambiguous, fail closed.
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::COOKIE,
            HeaderValue::from_static("ratahq-operator-session=a; ratahq-operator-session=b"),
        );
        assert_eq!(parse_session_cookie(&headers), None);

        // Empty value is not a session.
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::COOKIE,
            HeaderValue::from_static("ratahq-operator-session="),
        );
        assert_eq!(parse_session_cookie(&headers), None);

        // Malformed pair fails the whole parse, closed.
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::COOKIE,
            HeaderValue::from_static("ratahq-operator-session=abc; bareword"),
        );
        assert_eq!(parse_session_cookie(&headers), None);
    }

    #[test]
    fn set_cookie_carries_the_full_flag_set() {
        let value = set_session_cookie("abc").unwrap();
        assert_eq!(
            value.to_str().unwrap(),
            "ratahq-operator-session=abc; Path=/operator; Secure; HttpOnly; SameSite=Strict; Max-Age=43200"
        );
        assert_eq!(
            clear_session_cookie().to_str().unwrap(),
            "ratahq-operator-session=; Path=/operator; Secure; HttpOnly; SameSite=Strict; Max-Age=0"
        );
    }
}
