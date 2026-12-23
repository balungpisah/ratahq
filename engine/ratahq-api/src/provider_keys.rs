//! The service refreshes provider signing keys itself.
//!
//! A route registered with a key-set address (`jwks_uri`) is refreshed from that address and
//! no other: on a schedule, and at a sign-in whose token names a key the route does not hold
//! yet. The request goes through the same bounded egress client as the code exchange. A
//! refresh that fails changes nothing: the current keys keep working until their time limit
//! ([`ratahq_identity::KEY_SET_MAX_AGE_SECONDS`]), the failure is counted and logged, and the
//! `ratahq_provider_key_routes` gauge that the alert rules watch rises.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::http::header;
use ratahq_identity::{PinnedKey, ProviderKeyRefresh};
use ratahq_service::ProviderKeyRefreshTarget;
use ratahq_store::Store;
use serde_json::Value;

use super::{ConsumerAppState, map_protected_error, subject};
use crate::telemetry::{self, Level, ProviderKeyRefreshOutcome};

/// How often a route whose last refresh succeeded is refreshed.
const REFRESH_INTERVAL_SECONDS: u64 = 60 * 60;
/// How soon a failed refresh is repeated.
const RETRY_INTERVAL_SECONDS: u64 = 5 * 60;
/// The least time between two refreshes that sign-ins cause on one route.
const SIGN_IN_INTERVAL_SECONDS: u64 = 60;
/// How often the running service looks for routes that are due.
const SCHEDULE_TICK: Duration = Duration::from_secs(60);
/// Routes refreshed at once, so one slow provider does not hold up the others.
const CONCURRENT_REFRESHES: usize = 8;
/// Key-set document bound.
const MAX_KEY_SET_BYTES: usize = 64 * 1024;
/// The person signing in waits for this request.
const KEY_SET_TIMEOUT: Duration = Duration::from_secs(5);

/// The last refreshes of one route in this process.
#[derive(Default)]
struct Attempts {
    last: Option<u64>,
    last_for_sign_in: Option<u64>,
    failed: bool,
}

impl Attempts {
    fn due(&self, now: u64) -> bool {
        let interval = if self.failed {
            RETRY_INTERVAL_SECONDS
        } else {
            REFRESH_INTERVAL_SECONDS
        };
        self.last
            .is_none_or(|last| now.saturating_sub(last) >= interval)
    }
}

type RouteAttempts = Arc<tokio::sync::Mutex<Attempts>>;

/// Per-route refresh state. Only registered routes enter it, so its size is bounded.
#[derive(Default)]
pub(super) struct ProviderKeyRefreshes(Mutex<HashMap<(String, String), RouteAttempts>>);

impl ProviderKeyRefreshes {
    fn of(&self, target: &ProviderKeyRefreshTarget) -> RouteAttempts {
        let key = (target.application.clone(), target.route.clone());
        Arc::clone(
            self.0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .entry(key)
                .or_default(),
        )
    }
}

/// How many refreshed routes are failing and how many have keys past their time limit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProviderKeyStatus {
    pub failing: u64,
    pub expired: u64,
}

impl<S: Store + Clone + 'static> ConsumerAppState<S> {
    /// Refresh due routes until the task is aborted.
    pub async fn keep_provider_keys_current(self) {
        loop {
            self.refresh_due_provider_keys().await;
            tokio::time::sleep(SCHEDULE_TICK).await;
        }
    }

    /// Refresh every route that is due and publish the resulting status. `None` when the
    /// routes could not be read: the published status then stays as it was.
    pub async fn refresh_due_provider_keys(&self) -> Option<ProviderKeyStatus> {
        for targets in self.provider_key_targets()?.chunks(CONCURRENT_REFRESHES) {
            let mut refreshes = tokio::task::JoinSet::new();
            for target in targets {
                let (state, target) = (self.clone(), target.clone());
                refreshes.spawn(async move {
                    let attempts = state.subject.key_refreshes().of(&target);
                    let mut attempts = attempts.lock().await;
                    if let Ok(now) = state.trusted_unix_now()
                        && attempts.due(now)
                    {
                        state.refresh(&target, &mut attempts, now).await;
                    }
                });
            }
            while refreshes.join_next().await.is_some() {}
        }
        let mut status = ProviderKeyStatus {
            failing: 0,
            expired: 0,
        };
        // Read again: a refresh above may have moved a limit.
        for target in self.provider_key_targets()? {
            let attempts = self.subject.key_refreshes().of(&target);
            status.failing += u64::from(attempts.lock().await.failed);
            status.expired += u64::from(target.expired);
        }
        telemetry::metrics().set_provider_key_status(status.failing, status.expired);
        Some(status)
    }

    fn provider_key_targets(&self) -> Option<Vec<ProviderKeyRefreshTarget>> {
        let (read, now) = self.read_for_authorized_now().ok()?;
        read.provider_key_refresh_targets(now).ok()
    }
}

impl<S: Store + 'static> ConsumerAppState<S> {
    /// Before a sign-in is decided: refresh the route's keys when its token names a key the
    /// route does not hold, or when the held keys reached their limit. Whatever happens here,
    /// only the register decides whether the token signs the person in.
    pub(super) async fn refresh_provider_keys_for_sign_in(
        &self,
        application: &str,
        route: &str,
        id_token: &str,
    ) {
        let needed = || {
            let (read, now) = self.read_for_authorized_now().ok()?;
            let target = read.login_key_refresh(application, route, id_token, now)?;
            Some((target, now))
        };
        let Some((target, _)) = needed() else {
            return;
        };
        let attempts = self.subject.key_refreshes().of(&target);
        let mut attempts = attempts.lock().await;
        // Another sign-in may have refreshed the route while this one waited.
        let Some((target, now)) = needed() else {
            return;
        };
        if attempts
            .last_for_sign_in
            .is_some_and(|last| now.saturating_sub(last) < SIGN_IN_INTERVAL_SECONDS)
        {
            return;
        }
        attempts.last_for_sign_in = Some(now);
        self.refresh(&target, &mut attempts, now).await;
    }

    async fn refresh(&self, target: &ProviderKeyRefreshTarget, attempts: &mut Attempts, now: u64) {
        attempts.last = Some(now);
        let result = match self.fetch_provider_keys(&target.jwks_uri).await {
            Ok(keys) => self.record_provider_keys(target, keys).await,
            Err(reason) => Err(reason),
        };
        attempts.failed = matches!(result, Err(_) | Ok(ProviderKeyRefresh::OnlyDropped));
        let (outcome, level, detail) = match result {
            Ok(ProviderKeyRefresh::Changed { key_set_version }) => (
                ProviderKeyRefreshOutcome::Changed,
                Level::Info,
                ("key_set_version", Value::from(key_set_version)),
            ),
            Ok(ProviderKeyRefresh::Confirmed | ProviderKeyRefresh::Unchanged) => {
                telemetry::metrics()
                    .record_provider_key_refresh(ProviderKeyRefreshOutcome::Unchanged);
                return;
            }
            Ok(ProviderKeyRefresh::OnlyDropped) => (
                ProviderKeyRefreshOutcome::Failed,
                Level::Warn,
                ("reason", Value::from("only-dropped-keys")),
            ),
            Err(reason) => (
                ProviderKeyRefreshOutcome::Failed,
                Level::Warn,
                ("reason", Value::from(reason)),
            ),
        };
        telemetry::metrics().record_provider_key_refresh(outcome);
        telemetry::log(
            level,
            "provider-key-refresh",
            &[
                ("outcome", Value::from(outcome.label())),
                ("application", Value::from(target.application.as_str())),
                ("route", Value::from(target.route.as_str())),
                detail,
            ],
        );
    }

    async fn fetch_provider_keys(&self, jwks_uri: &str) -> Result<Vec<PinnedKey>, &'static str> {
        let client = self
            .subject
            .egress_client(jwks_uri)
            .ok_or("address-refused")?;
        let response = client
            .get(jwks_uri)
            .header(header::ACCEPT, "application/json")
            .timeout(KEY_SET_TIMEOUT)
            .send()
            .await
            .map_err(|_| "provider-unreachable")?;
        let document = subject::bounded_ok_body(response, MAX_KEY_SET_BYTES)
            .await
            .ok_or("answer-refused")?;
        ratahq_identity::published_keys(&document).map_err(|_| "keys-unusable")
    }

    async fn record_provider_keys(
        &self,
        target: &ProviderKeyRefreshTarget,
        keys: Vec<PinnedKey>,
    ) -> Result<ProviderKeyRefresh, &'static str> {
        let (application, route) = (target.application.clone(), target.route.clone());
        self.run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .refresh_provider_route_keys(&application, &route, keys, now)
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await
        .map_err(|_| "not-recorded")
    }
}
