//! Supported `/api/v1` consumer transport.
//!
//! Handlers decode bounded HTTP values, acquire the one durable owning service, and call exactly
//! one service operation. They never reach the engine, store, custody material, maintenance
//! token, or authority records directly.

use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use ratahq_service::{
    PersistedService, RegistrationDecision, ServiceError,
    client_auth::{CLIENT_ASSERTION_TYPE, ClientAssertionRequest, ClientAuthError, TokenEntropy},
    consumer::MANAGEMENT_SCOPE,
};
use ratahq_store::Store;
use tokio::sync::{Mutex, Semaphore};

#[cfg(test)]
mod mutation_tests;

fn system_unix_now() -> Result<u64, ApiError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| ApiError::DependencyUnavailable)
}

/// Independent deadline for an owned mutation, not caller response patience.
pub const MUTATION_TIMEOUT: Duration = Duration::from_secs(60);

struct WorkTimer {
    phase: telemetry::WorkPhase,
    started: std::time::Instant,
}

impl WorkTimer {
    fn start(phase: telemetry::WorkPhase) -> Self {
        Self {
            phase,
            started: std::time::Instant::now(),
        }
    }
}

impl Drop for WorkTimer {
    fn drop(&mut self) {
        telemetry::metrics().record_work_duration(self.phase, self.started.elapsed());
    }
}

#[derive(Debug, Default)]
struct Mutations {
    closed: std::sync::atomic::AtomicBool,
    failed: std::sync::atomic::AtomicBool,
    tasks: std::sync::Mutex<tokio::task::JoinSet<()>>,
}

impl Mutations {
    fn observe(&self, result: Result<(), tokio::task::JoinError>) {
        if result.is_err() {
            self.failed
                .store(true, std::sync::atomic::Ordering::Release);
            self.closed
                .store(true, std::sync::atomic::Ordering::Release);
            telemetry::log(telemetry::Level::Error, "mutation-task-failed", &[]);
        }
    }
}

// The callback only borrows the service. Ownership remains outside its timeout, so even a
// staging panic/deadline/abort publishes failure BEFORE any queued reader/writer can acquire it.
struct MutationOwner<S: Store> {
    supervisor: std::sync::Weak<Mutations>,
    service: tokio::sync::OwnedMutexGuard<PersistedService<S>>,
    settled: bool,
}

impl<S: Store> Drop for MutationOwner<S> {
    fn drop(&mut self) {
        if !self.settled {
            if let Some(supervisor) = self.supervisor.upgrade() {
                supervisor
                    .closed
                    .store(true, std::sync::atomic::Ordering::Release);
                supervisor
                    .failed
                    .store(true, std::sync::atomic::Ordering::Release);
            }
            telemetry::log(telemetry::Level::Error, "mutation-task-unsettled", &[]);
        }
        // The owned service guard is released only AFTER this Drop returns.
    }
}

type MutationFuture<'a, T> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, ApiError>> + Send + 'a>>;

/// Shared permits survive a lost response until the owning mutation settles.
#[derive(Clone)]
struct Admission {
    _permits: Arc<(
        tokio::sync::OwnedSemaphorePermit,
        tokio::sync::OwnedSemaphorePermit,
    )>,
}

use crate::{
    auth::BearerToken,
    dto::{
        CanonicalOperationResponse, ManagementOnboardingRequest, PassportProjectionQuery,
        RegistrationDecisionRequest, RegistrationFilingRequest, RegistrationListQuery,
        SubmitLifecycleEventRequest, SubmitTypedClaimRequest, TokenRequest, TokenResponse,
    },
    error::ApiError,
    extract::{
        ApiPath, ApiQuery, ExpectedParticipationEpoch, IdempotencyKey, OwnerPresentationGrantId,
        StrictJson,
    },
    security, telemetry,
};

pub const MAX_TOKEN_BODY_BYTES: usize = 16 * 1024;
pub const MAX_COMMAND_BODY_BYTES: usize = 1024 * 1024;
/// Bound on waiting for the one owning-service mutex. Authorization time is sampled only after
/// this wait succeeds, so a queued request cannot use a pre-wait clock.
pub const SERVICE_LOCK_WAIT: Duration = Duration::from_secs(30);
/// Unauthenticated token exchanges admitted at once; each queues on the one owning-service mutex.
/// Excess exchanges are refused immediately with the registered 429 issuance-capacity problem
/// instead of queueing unbounded work ahead of authenticated requests.
pub const MAX_CONCURRENT_TOKEN_EXCHANGES: usize = 16;
/// Authorized Passport reads that may fetch, decode and serialize a page at once. The general
/// read class admits 256 requests, and a Passport page is the one read whose size scales with
/// tenant-written payloads, so it gets its own bound. Worst case per read, with
/// `MAX_CONTRIBUTION_PROJECTION_PAGE_BYTES` (1 MiB) and `MAX_CONTRIBUTION_RECORD_BYTES` (1 MiB):
/// the store fetches at most 1 MiB + one 1 MiB lookahead = 2 MiB of payload; the Postgres
/// adapter releases each wire row as it converts it, so wire rows plus stored copies peak near
/// 2 x 2 MiB = 4 MiB; decoding the at most 1 MiB emitted prefix adds about 1 MiB while the
/// stored page is alive, the decoded lookahead (at most 1 MiB) is validated and dropped, and
/// serializing the page adds about 1 MiB more. Budgeting 8 MiB per read for
/// allocator and wire overhead, 16 x 8 MiB = 128 MiB is the process worst case for Passport
/// pages, against 256 x (2 MiB fetched x 4) = 2 GiB without this bound. Excess reads wait up to
/// the service-lock wait for a slot, then fail as retryable 503 `dependency-unavailable`.
pub const MAX_CONCURRENT_PASSPORT_READS: usize = 16;
/// Upper bound on one consumer request, including reading its body. The slowest healthy
/// write stacks all three constructed bounds: body arrival (`BODY_READ_TIMEOUT`, 15 s),
/// one service-lock wait (`SERVICE_LOCK_WAIT`, 30 s), then an owned commit
/// (`MUTATION_TIMEOUT`, 60 s) — 105 s before decode and telemetry overhead. The slowest
/// healthy read waits twice (2 x `SERVICE_LOCK_WAIT`) around one bounded store fetch; a
/// Passport read may also wait up to one `SERVICE_LOCK_WAIT` for a page slot (90 s total).
/// This bound exceeds both with margin, so it can only fire on a genuinely stalled
/// request, never on a healthy slow one. Caller cancellation only abandons the response:
/// an already owned mutation settles under `MUTATION_TIMEOUT`. Actual mutation
/// cancellation remains fail-closed.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);
/// Deadline, counted from admission, for receiving the whole request body (at most 1 MiB, 16 KiB
/// for `/token`). Without it a slow-body client would hold an admission slot for the full
/// `REQUEST_TIMEOUT`, so 512 such clients could starve every caller. A body still arriving at the
/// deadline fails as 503 `dependency-unavailable`, like the request timeout: the request was too
/// slow, not malformed, so the answer stays retryable.
pub const BODY_READ_TIMEOUT: Duration = Duration::from_secs(15);
/// Consumer requests admitted at once. Each may buffer up to `MAX_COMMAND_BODY_BYTES`, so this
/// also bounds buffered request bodies (about 512 MiB). Excess requests are shed immediately with
/// 503 `dependency-unavailable` rather than queued. Probes are routed outside this bound.
pub const MAX_IN_FLIGHT_REQUESTS: usize = 512;

/// Closed supported-consumer problem vocabulary. Operator-shell-only `ApiError` variants are
/// deliberately absent. The middleware, contract checker, and mapping tests all consume this
/// one table so an unregistered detail can only fail closed to `serialization`.
pub const CONSUMER_PROBLEM_CODES: &[(&str, u16)] = &[
    ("malformed-request", 400),
    ("invalid-client", 401),
    ("invalid-token", 401),
    ("access-denied", 403),
    ("access_token_scope_insufficient", 403),
    ("workload_authority_revoked", 403),
    ("not-found", 404),
    ("operation-not-found", 404),
    ("claim-not-found", 404),
    ("registration-request-not-found", 404),
    ("method-not-allowed", 405),
    ("idempotency-conflict", 409),
    ("idempotency-window-stale", 409),
    ("client_registration_conflict", 409),
    ("workload_authority_stale", 409),
    ("client-lifecycle-stale", 409),
    ("authority-stale", 409),
    ("participation-epoch-mismatch", 409),
    ("claim-conflict", 409),
    ("lifecycle-event-conflict", 409),
    ("registration-request-pending", 409),
    ("application-already-registered", 409),
    ("registration-decision-conflict", 409),
    ("permit-stale", 409),
    ("payload-too-large", 413),
    ("unsupported-media-type", 415),
    ("application-onboarding-closed", 422),
    ("client-lifecycle-epoch-exhausted", 422),
    ("request-refused", 422),
    ("application-onboarding-not-approved", 422),
    ("client-lifecycle-self-refused", 422),
    ("application-context-invalid", 422),
    ("application-context-mismatch", 422),
    ("application-not-active", 422),
    ("input-bound-exceeded", 422),
    ("idempotency-key-invalid", 422),
    ("typed-claim-invalid", 422),
    ("lifecycle-transition-invalid", 422),
    ("owner-presentation-refused", 422),
    ("projection-count-exhausted", 422),
    ("registration-request-invalid", 422),
    ("registration-decision-invalid", 422),
    ("first-party-roster-entry-absent", 422),
    ("engine-duplicate-subject", 422),
    ("engine-empty-subject-set", 422),
    ("admission-no-admissible-evidence", 422),
    ("admission-policy-absent", 422),
    ("admission-authority-threshold-unmet", 422),
    ("engine-empty-anchor-set", 422),
    ("engine-unknown-anchor-subject", 422),
    ("engine-duplicate-anchor-designation", 422),
    ("engine-non-positive-anchor-weight", 422),
    ("engine-unknown-observation-endpoint", 422),
    ("engine-self-observation", 422),
    ("engine-unobserved-count", 422),
    ("engine-conflicting-duplicate-observation", 422),
    ("assertion-replay-capacity-exhausted", 429),
    ("access-token-capacity-exhausted", 429),
    ("registration-queue-exhausted", 429),
    ("registration-capacity-exhausted", 503),
    ("dependency-unavailable", 503),
    ("serialization", 500),
];

pub(crate) fn consumer_problem_status(code: &str) -> Option<StatusCode> {
    CONSUMER_PROBLEM_CODES
        .iter()
        .find_map(|(candidate, status)| (*candidate == code).then_some(*status))
        .and_then(|status| StatusCode::from_u16(status).ok())
}

#[derive(Debug)]
pub struct ConsumerAppState<S: Store> {
    service: Arc<Mutex<PersistedService<S>>>,
    problem_base: security::ProblemTypeBase,
    lock_wait: Duration,
    token_exchanges: Arc<Semaphore>,
    passport_reads: Arc<Semaphore>,
    in_flight: Arc<Semaphore>,
    request_timeout: Duration,
    body_read_timeout: Duration,
    mutations: Arc<Mutations>,
    mutation_timeout: Duration,
    read_capacity: Arc<Semaphore>,
    write_capacity: Arc<Semaphore>,
    #[cfg(test)]
    test_unix_now: Option<Arc<std::sync::atomic::AtomicU64>>,
}

impl<S: Store> ConsumerAppState<S> {
    pub fn new(service: PersistedService<S>, public_issuer: &str) -> Result<Self, &'static str> {
        Ok(Self {
            service: Arc::new(Mutex::new(service)),
            problem_base: security::ProblemTypeBase::from_public_issuer(public_issuer)?,
            lock_wait: SERVICE_LOCK_WAIT,
            token_exchanges: Arc::new(Semaphore::new(MAX_CONCURRENT_TOKEN_EXCHANGES)),
            passport_reads: Arc::new(Semaphore::new(MAX_CONCURRENT_PASSPORT_READS)),
            in_flight: Arc::new(Semaphore::new(MAX_IN_FLIGHT_REQUESTS)),
            request_timeout: REQUEST_TIMEOUT,
            body_read_timeout: BODY_READ_TIMEOUT,
            mutations: Arc::new(Mutations::default()),
            mutation_timeout: MUTATION_TIMEOUT,
            read_capacity: Arc::new(Semaphore::new(MAX_IN_FLIGHT_REQUESTS / 2)),
            write_capacity: Arc::new(Semaphore::new(MAX_IN_FLIGHT_REQUESTS / 2)),
            #[cfg(test)]
            test_unix_now: None,
        })
    }

    /// The process driver may retain the same durable owner while assembling one combined
    /// operator/consumer router. No maintenance capability is part of this value.
    pub fn from_shared(
        service: Arc<Mutex<PersistedService<S>>>,
        public_issuer: &str,
    ) -> Result<Self, &'static str> {
        Ok(Self {
            service,
            problem_base: security::ProblemTypeBase::from_public_issuer(public_issuer)?,
            lock_wait: SERVICE_LOCK_WAIT,
            token_exchanges: Arc::new(Semaphore::new(MAX_CONCURRENT_TOKEN_EXCHANGES)),
            passport_reads: Arc::new(Semaphore::new(MAX_CONCURRENT_PASSPORT_READS)),
            in_flight: Arc::new(Semaphore::new(MAX_IN_FLIGHT_REQUESTS)),
            request_timeout: REQUEST_TIMEOUT,
            body_read_timeout: BODY_READ_TIMEOUT,
            mutations: Arc::new(Mutations::default()),
            mutation_timeout: MUTATION_TIMEOUT,
            read_capacity: Arc::new(Semaphore::new(MAX_IN_FLIGHT_REQUESTS / 2)),
            write_capacity: Arc::new(Semaphore::new(MAX_IN_FLIGHT_REQUESTS / 2)),
            #[cfg(test)]
            test_unix_now: None,
        })
    }

    pub fn shared_service(&self) -> &Arc<Mutex<PersistedService<S>>> {
        &self.service
    }

    #[cfg(test)]
    pub(crate) fn for_test(
        service: PersistedService<S>,
        public_issuer: &str,
        unix_now: Arc<std::sync::atomic::AtomicU64>,
        lock_wait: Duration,
    ) -> Result<Self, &'static str> {
        Ok(Self {
            service: Arc::new(Mutex::new(service)),
            problem_base: security::ProblemTypeBase::from_public_issuer(public_issuer)?,
            lock_wait,
            token_exchanges: Arc::new(Semaphore::new(MAX_CONCURRENT_TOKEN_EXCHANGES)),
            passport_reads: Arc::new(Semaphore::new(MAX_CONCURRENT_PASSPORT_READS)),
            in_flight: Arc::new(Semaphore::new(MAX_IN_FLIGHT_REQUESTS)),
            request_timeout: REQUEST_TIMEOUT,
            body_read_timeout: BODY_READ_TIMEOUT,
            mutations: Arc::new(Mutations::default()),
            mutation_timeout: MUTATION_TIMEOUT,
            read_capacity: Arc::new(Semaphore::new(MAX_IN_FLIGHT_REQUESTS / 2)),
            write_capacity: Arc::new(Semaphore::new(MAX_IN_FLIGHT_REQUESTS / 2)),
            test_unix_now: Some(unix_now),
        })
    }

    #[cfg(test)]
    pub(crate) fn token_exchange_permits(&self) -> Arc<Semaphore> {
        Arc::clone(&self.token_exchanges)
    }

    #[cfg(test)]
    pub(crate) fn in_flight_permits(&self) -> Arc<Semaphore> {
        Arc::clone(&self.in_flight)
    }

    #[cfg(test)]
    pub(crate) fn with_request_timeout(mut self, request_timeout: Duration) -> Self {
        self.request_timeout = request_timeout;
        self
    }

    #[cfg(test)]
    pub(crate) fn with_body_read_timeout(mut self, body_read_timeout: Duration) -> Self {
        self.body_read_timeout = body_read_timeout;
        self
    }

    /// Test-only admission sizing for small-scale overload tests. Production
    /// constructors keep the repository constants; this only lets a test pin
    /// shed/absorb behavior without 256-way concurrency. Tests choose coherent
    /// values (class capacities within the global bound), as production does.
    #[cfg(test)]
    pub(crate) fn with_capacities(
        mut self,
        in_flight: usize,
        read_capacity: usize,
        write_capacity: usize,
    ) -> Self {
        self.in_flight = Arc::new(Semaphore::new(in_flight));
        self.read_capacity = Arc::new(Semaphore::new(read_capacity));
        self.write_capacity = Arc::new(Semaphore::new(write_capacity));
        self
    }

    /// Acquire the owning-service mutex, then sample the trusted clock immediately before the
    /// protected operation. Receipt metadata that the domain already treats as client-supplied
    /// is not overwritten here.
    async fn lock_for_authorized_now(
        &self,
    ) -> Result<(tokio::sync::MutexGuard<'_, PersistedService<S>>, u64), ApiError> {
        let wait = WorkTimer::start(telemetry::WorkPhase::ServiceLockWait);
        let service = tokio::time::timeout(self.lock_wait, self.service.lock())
            .await
            .map_err(|_| ApiError::DependencyUnavailable)?;
        drop(wait);
        if !self.mutations_healthy() {
            return Err(ApiError::DependencyUnavailable);
        }
        let now = self.trusted_unix_now()?;
        Ok((service, now))
    }

    /// Supervisor health for the process readiness/controlled-shutdown monitor.
    pub fn mutations_healthy(&self) -> bool {
        !self
            .mutations
            .failed
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// Permanently fence new writes across all clones. Existing owned writes may settle.
    pub fn close_mutations(&self) {
        let _tasks = self
            .mutations
            .tasks
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        self.mutations
            .closed
            .store(true, std::sync::atomic::Ordering::Release);
    }

    /// Cancellation drops the local JoinSet and aborts tracked writes; the fence remains set.
    pub async fn drain_mutations(&self) {
        self.close_mutations();
        let mut tasks = {
            let mut registry = self
                .mutations
                .tasks
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *registry)
        };
        while let Some(result) = tasks.join_next().await {
            self.mutations.observe(result);
        }
    }

    #[cfg(test)]
    pub(crate) fn with_mutation_timeout(mut self, timeout: Duration) -> Self {
        self.mutation_timeout = timeout;
        self
    }

    async fn run_mutation<T, F>(&self, mutation: F) -> Result<T, ApiError>
    where
        S: 'static,
        T: Send + 'static,
        F: for<'a> FnOnce(&'a mut PersistedService<S>, u64) -> MutationFuture<'a, T>
            + Send
            + 'static,
    {
        if self
            .mutations
            .closed
            .load(std::sync::atomic::Ordering::Acquire)
        {
            return Err(ApiError::DependencyUnavailable);
        }
        // No task before request ownership: cancellation while queued cannot start a write.
        let wait = WorkTimer::start(telemetry::WorkPhase::ServiceLockWait);
        let service = tokio::time::timeout(self.lock_wait, Arc::clone(&self.service).lock_owned())
            .await
            .map_err(|_| ApiError::DependencyUnavailable)?;
        drop(wait);
        let duration = WorkTimer::start(telemetry::WorkPhase::Mutation);
        let deadline = tokio::time::Instant::now() + self.mutation_timeout;
        #[cfg(test)]
        let test_clock = self.test_unix_now.clone();
        let (send, receive) = tokio::sync::oneshot::channel();
        {
            let mut tasks = self
                .mutations
                .tasks
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            while let Some(result) = tasks.try_join_next() {
                self.mutations.observe(result);
            }
            // Bounded independently of requests; completed entries are reaped on every transfer
            // and at shutdown. The service mutex permits only one active owned write.
            if self
                .mutations
                .closed
                .load(std::sync::atomic::Ordering::Acquire)
                || tasks.len() >= MAX_IN_FLIGHT_REQUESTS / 2
            {
                return Err(ApiError::DependencyUnavailable);
            }
            let mut owner = MutationOwner {
                supervisor: Arc::downgrade(&self.mutations),
                service,
                settled: false,
            };
            tasks.spawn(async move {
                let _duration = duration;
                let result = tokio::time::timeout_at(deadline, async {
                    // Sample after scheduling too: ownership was already acquired, but a busy
                    // executor must not allow stale authorization time through a handoff.
                    #[cfg(test)]
                    let now = test_clock.as_ref().map_or_else(system_unix_now, |clock| {
                        Ok(clock.load(std::sync::atomic::Ordering::SeqCst))
                    })?;
                    #[cfg(not(test))]
                    let now = system_unix_now()?;
                    mutation(&mut owner.service, now).await
                })
                .await;
                let result = match result {
                    Ok(result) => {
                        owner.settled = true;
                        result
                    }
                    Err(_) => {
                        telemetry::log(telemetry::Level::Error, "mutation-deadline-expired", &[]);
                        Err(ApiError::DependencyUnavailable)
                    }
                };
                drop(owner);
                let _ = send.send(result);
            });
        }
        receive.await.map_err(|_| ApiError::DependencyUnavailable)?
    }

    fn trusted_unix_now(&self) -> Result<u64, ApiError> {
        #[cfg(test)]
        if let Some(forced) = &self.test_unix_now {
            return Ok(forced.load(std::sync::atomic::Ordering::SeqCst));
        }
        system_unix_now()
    }
}

impl<S: Store> Clone for ConsumerAppState<S> {
    fn clone(&self) -> Self {
        Self {
            service: Arc::clone(&self.service),
            problem_base: self.problem_base.clone(),
            lock_wait: self.lock_wait,
            token_exchanges: Arc::clone(&self.token_exchanges),
            passport_reads: Arc::clone(&self.passport_reads),
            in_flight: Arc::clone(&self.in_flight),
            request_timeout: self.request_timeout,
            body_read_timeout: self.body_read_timeout,
            mutations: Arc::clone(&self.mutations),
            mutation_timeout: self.mutation_timeout,
            read_capacity: Arc::clone(&self.read_capacity),
            write_capacity: Arc::clone(&self.write_capacity),
            #[cfg(test)]
            test_unix_now: self.test_unix_now.clone(),
        }
    }
}

/// The supported consumer router. It contains no operator-shell routes and has no maintenance
/// header or request field.
pub fn consumer_router<S: Store + 'static>(state: ConsumerAppState<S>) -> Router {
    build_consumer_router(state, MAX_COMMAND_BODY_BYTES)
}

/// Build the supported router under a deployment-configured total body ceiling. A runtime may
/// lower the repository maximum but cannot raise it or disable it with zero.
pub fn consumer_router_with_limit<S: Store + 'static>(
    state: ConsumerAppState<S>,
    max_request_bytes: usize,
) -> Result<Router, &'static str> {
    if max_request_bytes == 0 || max_request_bytes > MAX_COMMAND_BODY_BYTES {
        return Err("consumer request limit must be between 1 byte and 1 MiB");
    }
    Ok(build_consumer_router(state, max_request_bytes))
}

fn build_consumer_router<S: Store + 'static>(
    state: ConsumerAppState<S>,
    max_request_bytes: usize,
) -> Router {
    let token = Router::new()
        .route("/token", post(exchange_token::<S>))
        .layer(DefaultBodyLimit::max(
            max_request_bytes.min(MAX_TOKEN_BODY_BYTES),
        ));
    let protected = Router::new()
        .route("/management/applications", post(onboard_application::<S>))
        .route(
            "/management/clients/{client_id}/lifecycle",
            post(manage_client_lifecycle::<S>),
        )
        .route(
            "/management/operations/{operation_id}",
            get(get_onboarding_operation::<S>),
        )
        .route(
            "/management/client-lifecycle-operations/{operation_id}",
            get(get_client_lifecycle_operation::<S>),
        )
        .route(
            "/management/registration-requests",
            get(list_registration_requests::<S>),
        )
        // Filing is a workload-authenticated public write (submission scope via the
        // applicant-facing credential), not a manager read: it lives outside the
        // management prefix so the edge can forward it while management stays
        // tunnel-only. Listing, reads, and decisions stay management-gated.
        .route(
            "/registration-requests",
            post(file_registration_request::<S>),
        )
        .route(
            "/management/registration-requests/{request_id}",
            get(get_registration_request::<S>),
        )
        .route(
            "/management/registration-requests/{request_id}/approve",
            post(approve_registration_request::<S>),
        )
        .route(
            "/management/registration-requests/{request_id}/refuse",
            post(refuse_registration_request::<S>),
        )
        .route("/contribution/typed-claims", post(submit_typed_claim::<S>))
        .route(
            "/contribution/lifecycle-events",
            post(submit_lifecycle_event::<S>),
        )
        .route(
            "/passport/subjects/{subject}/projection",
            get(get_passport_projection::<S>),
        )
        .route(
            "/contribution/claims/{claim_id}/dispute-state",
            get(get_dispute_state::<S>),
        )
        .layer(DefaultBodyLimit::max(max_request_bytes));

    Router::new()
        .nest("/api/v1", token.merge(protected))
        .fallback(|| async {
            ApiError::NotFound {
                resource: "route".to_owned(),
            }
        })
        .method_not_allowed_fallback(|| async { ApiError::MethodNotAllowed })
        // Inside hardening and telemetry, so a shed or timed-out request is still a registered,
        // request-id-bearing, observed problem.
        .layer(middleware::from_fn_with_state(
            state.clone(),
            admit_request::<S>,
        ))
        .layer(middleware::from_fn_with_state(
            state.problem_base.clone(),
            security::harden_consumer_response,
        ))
        // Outermost: observes the hardened response, so the recorded status, request id and
        // problem code are exactly what the caller received.
        .layer(middleware::from_fn(telemetry::observe_request))
        .with_state(state)
}

/// Process-wide admission: shed beyond `MAX_IN_FLIGHT_REQUESTS` and bound each request by
/// `REQUEST_TIMEOUT`, both as 503 `dependency-unavailable`. The body must also arrive within
/// `BODY_READ_TIMEOUT` of admission, so a slow sender releases its slot early.
async fn admit_request<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    request: Request,
    next: Next,
) -> Response {
    if !state.mutations_healthy() {
        return ApiError::DependencyUnavailable.into_response();
    }
    let Ok(_admitted) = Arc::clone(&state.in_flight).try_acquire_owned() else {
        return ApiError::DependencyUnavailable.into_response();
    };
    // At most 256 reads and 256 writes, 512 total, including abandoned owned writes.
    // Classification uses only the method, never speculative tenant/body extraction.
    let capacity = if matches!(
        *request.method(),
        axum::http::Method::GET | axum::http::Method::HEAD
    ) {
        &state.read_capacity
    } else {
        &state.write_capacity
    };
    let Ok(class) = Arc::clone(capacity).try_acquire_owned() else {
        return ApiError::DependencyUnavailable.into_response();
    };
    let admission = Admission {
        _permits: Arc::new((_admitted, class)),
    };
    let (mut parts, body) = request.into_parts();
    parts.extensions.insert(admission.clone());
    let expired = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let body = axum::body::Body::new(DeadlineBody {
        inner: body,
        deadline: Box::pin(tokio::time::sleep(state.body_read_timeout)),
        expired: Arc::clone(&expired),
    });
    let response = tokio::time::timeout(
        state.request_timeout,
        next.run(Request::from_parts(parts, body)),
    )
    .await
    .unwrap_or_else(|_| ApiError::DependencyUnavailable.into_response());
    // The extractor saw the deadline as an unreadable body; report it as the retryable
    // slow-request refusal it is.
    if expired.load(std::sync::atomic::Ordering::Acquire) {
        return ApiError::DependencyUnavailable.into_response();
    }
    response
}

/// A request body that fails, instead of waiting, once its read deadline has passed, and records
/// that it did so `admit_request` can answer 503 rather than the extractor's 400.
struct DeadlineBody {
    inner: axum::body::Body,
    deadline: std::pin::Pin<Box<tokio::time::Sleep>>,
    expired: Arc<std::sync::atomic::AtomicBool>,
}

impl http_body::Body for DeadlineBody {
    type Data = axum::body::Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: std::pin::Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        if let std::task::Poll::Ready(frame) =
            std::pin::Pin::new(&mut self.inner).poll_frame(context)
        {
            return std::task::Poll::Ready(frame);
        }
        match self.deadline.as_mut().poll(context) {
            std::task::Poll::Ready(()) => {
                self.expired
                    .store(true, std::sync::atomic::Ordering::Release);
                std::task::Poll::Ready(Some(Err(axum::Error::new(
                    "request body was not received before its read deadline",
                ))))
            }
            std::task::Poll::Pending => std::task::Poll::Pending,
        }
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> http_body::SizeHint {
        self.inner.size_hint()
    }
}

async fn exchange_token<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    StrictJson(request): StrictJson<TokenRequest>,
) -> Result<Json<TokenResponse>, ApiError> {
    if request.client_assertion_type != CLIENT_ASSERTION_TYPE {
        return Err(ApiError::TypedRefusal {
            status: StatusCode::UNAUTHORIZED,
            code: "invalid-client",
            detail: "client authentication refused".to_owned(),
        });
    }
    let _admitted = Arc::clone(&state.token_exchanges)
        .try_acquire_owned()
        .map_err(|_| ApiError::TypedRefusal {
            status: StatusCode::TOO_MANY_REQUESTS,
            code: ClientAuthError::TokenCapacity.code(),
            detail: "credential issuance capacity is exhausted".to_owned(),
        })?;
    let assertion_type = request.client_assertion_type;
    let client_id = request.client_id;
    let assertion = request.client_assertion;
    let mut entropy = [0_u8; 32];
    getrandom::fill(&mut entropy).map_err(|_| ApiError::DependencyUnavailable)?;
    let entropy =
        TokenEntropy::from_csprng(entropy).map_err(|_| ApiError::DependencyUnavailable)?;
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let _issuance = _admitted;
                // Cheap read-only filter: a forged, replayed, or unknown-client assertion is refused here
                // without sealing and reinstalling the whole service state inside commit. The commit below
                // remains the authority and repeats every check.
                service
                    .preverify_client_assertion(
                        ClientAssertionRequest {
                            client_id: &client_id,
                            client_assertion_type: &assertion_type,
                            client_assertion: &assertion,
                        },
                        now,
                    )
                    .map_err(map_token_error)?;
                let outcome = service
                    .commit(move |owner| {
                        owner.exchange_client_assertion(
                            ClientAssertionRequest {
                                client_id: &client_id,
                                client_assertion_type: &assertion_type,
                                client_assertion: &assertion,
                            },
                            entropy,
                            now,
                        )
                    })
                    .await
                    .map_err(map_token_error)?;
                Ok(Json(TokenResponse {
                    access_token: outcome.access_token,
                    token_type: outcome.token_type.to_owned(),
                    expires_at: outcome.expires_at,
                    scope: outcome.scope,
                }))
            })
        })
        .await
}

async fn onboard_application<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<ManagementOnboardingRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_command(idempotency_key.into_inner());
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .onboard_workload(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn submit_typed_claim<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    expected_epoch: ExpectedParticipationEpoch,
    owner_grant: OwnerPresentationGrantId,
    StrictJson(request): StrictJson<SubmitTypedClaimRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                let command = request
                    .try_into_command(
                        idempotency_key.into_inner(),
                        expected_epoch.into_inner(),
                        owner_grant.into_inner(),
                        now,
                    )
                    .map_err(|detail| ApiError::TypedRefusal {
                        status: StatusCode::UNPROCESSABLE_ENTITY,
                        code: "typed-claim-invalid",
                        detail,
                    })?;
                service
                    .submit_typed_claim(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn submit_lifecycle_event<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    expected_epoch: ExpectedParticipationEpoch,
    StrictJson(request): StrictJson<SubmitLifecycleEventRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                let command = request.into_command(
                    idempotency_key.into_inner(),
                    expected_epoch.into_inner(),
                    now,
                );
                service
                    .submit_contribution_lifecycle_event(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn get_passport_projection<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath(subject): ApiPath<String>,
    ApiQuery(query): ApiQuery<PassportProjectionQuery>,
) -> Result<Response, ApiError> {
    let prepared = {
        let (service, now) = state.lock_for_authorized_now().await?;
        service
            .prepare_passport_read(token.expose_to_service(), query.into_request(subject), now)
            .map_err(map_protected_error)?
    };
    // Only authorized reads take a page slot, and they hold it through serialization so the
    // `MAX_CONCURRENT_PASSPORT_READS` arithmetic covers every in-process copy of the page.
    let _page_slot = tokio::time::timeout(
        state.lock_wait,
        Arc::clone(&state.passport_reads).acquire_owned(),
    )
    .await
    // Every slot stayed busy for the whole wait: a load signal, so tell the client when to retry.
    .map_err(|_| ApiError::DependencyRetryable)?
    .map_err(|_| ApiError::DependencyUnavailable)?;
    let fetched = prepared.fetch().await;
    let projection = {
        let (service, now) = state.lock_for_authorized_now().await?;
        service
            .finalize_passport_read(fetched, now)
            .map_err(map_protected_error)?
    };
    Ok(Json(projection).into_response())
}

async fn get_dispute_state<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath(claim_id): ApiPath<String>,
) -> Result<Json<ratahq_service::DisputeState>, ApiError> {
    let prepared = {
        let (service, now) = state.lock_for_authorized_now().await?;
        service
            .prepare_dispute_state_read(token.expose_to_service(), &claim_id, now)
            .map_err(map_protected_error)?
    };
    let fetched = prepared.fetch().await;
    let (service, now) = state.lock_for_authorized_now().await?;
    service
        .finalize_dispute_state_read(fetched, now)
        .map(Json)
        .map_err(map_protected_error)
}

async fn manage_client_lifecycle<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(client_id): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<crate::dto::ClientLifecycleRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_command(idempotency_key.into_inner(), client_id);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .manage_client_lifecycle(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn file_registration_request<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<RegistrationFilingRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_command(idempotency_key.into_inner());
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .file_registration_request(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn decide_registration_request<S: Store + 'static>(
    state: &ConsumerAppState<S>,
    admission: Admission,
    token: BearerToken,
    request_id: String,
    decision: RegistrationDecision,
    idempotency_key: IdempotencyKey,
    request: RegistrationDecisionRequest,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_command(idempotency_key.into_inner(), request_id, decision);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .decide_registration_request(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn approve_registration_request<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(request_id): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<RegistrationDecisionRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    decide_registration_request(
        &state,
        admission,
        token,
        request_id,
        RegistrationDecision::Approve,
        idempotency_key,
        request,
    )
    .await
}

async fn refuse_registration_request<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(request_id): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<RegistrationDecisionRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    decide_registration_request(
        &state,
        admission,
        token,
        request_id,
        RegistrationDecision::Refuse,
        idempotency_key,
        request,
    )
    .await
}

async fn list_registration_requests<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiQuery(query): ApiQuery<RegistrationListQuery>,
) -> Result<Json<ratahq_service::RegistrationRequestListView>, ApiError> {
    let status = query.status.as_deref().unwrap_or("pending");
    if !matches!(status, "pending" | "approved" | "refused" | "all") {
        return Err(ApiError::MalformedRequest {
            reason: "status must be pending, approved, refused or all".to_owned(),
        });
    }
    let (service, now) = state.lock_for_authorized_now().await?;
    service
        .registration_requests(token.expose_to_service(), status, now)
        .await
        .map(Json)
        .map_err(map_protected_error)
}

async fn get_registration_request<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath(request_id): ApiPath<String>,
) -> Result<Json<ratahq_service::RegistrationRequestView>, ApiError> {
    let (service, now) = state.lock_for_authorized_now().await?;
    service
        .registration_request(token.expose_to_service(), &request_id, now)
        .await
        .map(Json)
        .map_err(map_protected_error)
}

async fn get_onboarding_operation<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath(operation_id): ApiPath<String>,
) -> Result<CanonicalOperationResponse, ApiError> {
    get_operation::<S, ratahq_service::OnboardingResult>(
        &state,
        &token,
        &operation_id,
        MANAGEMENT_SCOPE,
    )
    .await
}

async fn get_client_lifecycle_operation<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath(operation_id): ApiPath<String>,
) -> Result<CanonicalOperationResponse, ApiError> {
    get_operation::<S, ratahq_service::ClientLifecycleResult>(
        &state,
        &token,
        &operation_id,
        MANAGEMENT_SCOPE,
    )
    .await
}

async fn get_operation<S: Store, T: ratahq_service::ConsumerOperationResult>(
    state: &ConsumerAppState<S>,
    token: &BearerToken,
    operation_id: &str,
    required_scope: &str,
) -> Result<CanonicalOperationResponse, ApiError> {
    if operation_id.len() != 64
        || !operation_id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(ApiError::MalformedRequest {
            reason: "operation_id must be 64 lowercase hexadecimal characters".to_owned(),
        });
    }
    let prepared = {
        let (service, now) = state.lock_for_authorized_now().await?;
        service
            .prepare_consumer_operation_read::<T>(
                token.expose_to_service(),
                operation_id,
                required_scope,
                now,
            )
            .map_err(map_protected_error)?
    };
    let fetched = prepared.fetch().await;
    let (service, now) = state.lock_for_authorized_now().await?;
    service
        .finalize_consumer_operation_read(fetched, now)
        .map_err(map_protected_error)?
        .map(CanonicalOperationResponse::from)
        .ok_or_else(operation_not_found)
}

fn operation_not_found() -> ApiError {
    ApiError::TypedRefusal {
        status: StatusCode::NOT_FOUND,
        code: "operation-not-found",
        detail: "operation is unavailable in this authority context".to_owned(),
    }
}

fn map_token_error(error: ServiceError) -> ApiError {
    match error {
        ServiceError::ClientAuth(
            ClientAuthError::InvalidEntropy
            | ClientAuthError::EntropyCollision
            | ClientAuthError::UnsupportedStateVersion
            | ClientAuthError::InvalidOperation
            | ClientAuthError::BootstrapMismatch
            | ClientAuthError::RetentionPolicyMissing
            | ClientAuthError::ClockRollback,
        )
        | ServiceError::PersistenceFailed { .. }
        | ServiceError::PersistenceConflict { .. }
        | ServiceError::PersistenceUnobservable { .. }
        | ServiceError::Poisoned
        | ServiceError::CheckpointReinstallFailed { .. }
        | ServiceError::DurableStateUnreadable { .. } => ApiError::DependencyUnavailable,
        ServiceError::PersistenceRetryable { .. } => ApiError::DependencyRetryable,
        ServiceError::ClientAuth(
            reason @ (ClientAuthError::ReplayCapacity | ClientAuthError::TokenCapacity),
        ) => ApiError::TypedRefusal {
            status: StatusCode::TOO_MANY_REQUESTS,
            code: reason.code(),
            detail: "credential issuance capacity is exhausted".to_owned(),
        },
        ServiceError::ClientAuth(
            ClientAuthError::InvalidRegistration
            | ClientAuthError::RegistrationConflict
            | ClientAuthError::UnsupportedAssertionType
            | ClientAuthError::UnknownClient
            | ClientAuthError::ClientDisabled
            | ClientAuthError::MalformedAssertion
            | ClientAuthError::InvalidBase64
            | ClientAuthError::InvalidHeader
            | ClientAuthError::InvalidClaims
            | ClientAuthError::AlgorithmMismatch
            | ClientAuthError::KeyMismatch
            | ClientAuthError::InvalidRegisteredKey
            | ClientAuthError::InvalidSignature
            | ClientAuthError::IssuerSubjectMismatch
            | ClientAuthError::AudienceMismatch
            | ClientAuthError::InvalidAssertionTime
            | ClientAuthError::AssertionReplay
            | ClientAuthError::StaleAuthentication
            | ClientAuthError::InvalidGrant
            | ClientAuthError::AuthorityRevoked
            | ClientAuthError::StaleAuthority
            | ClientAuthError::InvalidToken
            | ClientAuthError::TokenRevoked
            | ClientAuthError::TokenExpired
            | ClientAuthError::ContextMismatch
            | ClientAuthError::InsufficientScope
            | ClientAuthError::OnboardingClosed
            | ClientAuthError::OperationStale
            | ClientAuthError::LifecycleStale
            | ClientAuthError::LifecycleEpochExhausted,
        ) => ApiError::TypedRefusal {
            status: StatusCode::UNAUTHORIZED,
            code: "invalid-client",
            detail: "client authentication refused".to_owned(),
        },
        ServiceError::ConsumerRefused { .. }
        | ServiceError::SessionRefused { .. }
        | ServiceError::PrincipalNotEnrolled
        | ServiceError::MaintenanceTokenForeign
        | ServiceError::GenesisRequired
        | ServiceError::GenesisApprovalMissing
        | ServiceError::GenesisApprovalMismatch
        | ServiceError::GenesisCapabilityMismatch
        | ServiceError::GenesisPublicationRevisionMismatch { .. }
        | ServiceError::GenesisDispositionChanged
        | ServiceError::ActionMismatch { .. }
        | ServiceError::TargetMismatch { .. }
        | ServiceError::RoleNotCompetent { .. }
        | ServiceError::AuthorizationDenied { .. }
        | ServiceError::PermitStale { .. }
        | ServiceError::EnrolmentRefused { .. }
        | ServiceError::Identity(_)
        | ServiceError::Authn(_)
        | ServiceError::Authz(_)
        | ServiceError::Tenancy(_) => ApiError::TypedRefusal {
            status: StatusCode::UNAUTHORIZED,
            code: "invalid-client",
            detail: "client authentication refused".to_owned(),
        },
        ServiceError::CustodyRefused { .. }
        | ServiceError::StartRefused { .. }
        | ServiceError::DirectorySignatureInvalid { .. }
        | ServiceError::StaleSealedState { .. } => ApiError::DependencyUnavailable,
    }
}

fn map_protected_error(error: ServiceError) -> ApiError {
    match error {
        ServiceError::ClientAuth(reason) => map_protected_client_error(reason),
        ServiceError::ConsumerRefused { code, detail } => match consumer_problem_status(code) {
            Some(status) => ApiError::TypedRefusal {
                status,
                code,
                detail,
            },
            None => ApiError::TypedRefusal {
                status: StatusCode::UNPROCESSABLE_ENTITY,
                code: "request-refused",
                detail: "request refused".to_owned(),
            },
        },
        ServiceError::PersistenceFailed { .. }
        | ServiceError::PersistenceConflict { .. }
        | ServiceError::PersistenceUnobservable { .. }
        | ServiceError::Poisoned
        | ServiceError::CheckpointReinstallFailed { .. }
        | ServiceError::DurableStateUnreadable { .. }
        | ServiceError::StartRefused { .. } => ApiError::DependencyUnavailable,
        ServiceError::PersistenceRetryable { .. } => ApiError::DependencyRetryable,
        ServiceError::AuthorizationDenied { .. }
        | ServiceError::ActionMismatch { .. }
        | ServiceError::TargetMismatch { .. }
        | ServiceError::RoleNotCompetent { .. }
        | ServiceError::PrincipalNotEnrolled
        | ServiceError::SessionRefused { .. } => ApiError::TypedRefusal {
            status: StatusCode::FORBIDDEN,
            code: "access-denied",
            detail: "operation is not authorized".to_owned(),
        },
        ServiceError::PermitStale { .. } => ApiError::TypedRefusal {
            status: StatusCode::CONFLICT,
            code: "permit-stale",
            detail: "operation authority became stale before the effect".to_owned(),
        },
        ServiceError::CustodyRefused { .. }
        | ServiceError::DirectorySignatureInvalid { .. }
        | ServiceError::StaleSealedState { .. } => ApiError::DependencyUnavailable,
        ServiceError::MaintenanceTokenForeign
        | ServiceError::GenesisRequired
        | ServiceError::GenesisApprovalMissing
        | ServiceError::GenesisApprovalMismatch
        | ServiceError::GenesisCapabilityMismatch
        | ServiceError::GenesisPublicationRevisionMismatch { .. }
        | ServiceError::GenesisDispositionChanged
        | ServiceError::EnrolmentRefused { .. }
        | ServiceError::Identity(_)
        | ServiceError::Authn(_)
        | ServiceError::Authz(_)
        | ServiceError::Tenancy(_) => ApiError::TypedRefusal {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            code: "request-refused",
            detail: "request refused".to_owned(),
        },
    }
}

fn map_protected_client_error(reason: ClientAuthError) -> ApiError {
    match reason {
        ClientAuthError::InvalidToken
        | ClientAuthError::TokenRevoked
        | ClientAuthError::TokenExpired
        | ClientAuthError::UnknownClient
        | ClientAuthError::ClientDisabled => ApiError::InvalidAccessToken,
        ClientAuthError::ContextMismatch => operation_not_found(),
        reason @ (ClientAuthError::InsufficientScope | ClientAuthError::AuthorityRevoked) => {
            ApiError::TypedRefusal {
                status: StatusCode::FORBIDDEN,
                code: reason.code(),
                detail: "operation is not authorized".to_owned(),
            }
        }
        reason @ (ClientAuthError::StaleAuthority | ClientAuthError::LifecycleStale) => {
            ApiError::TypedRefusal {
                status: StatusCode::CONFLICT,
                code: reason.code(),
                detail: "workload authority is stale".to_owned(),
            }
        }
        reason @ (ClientAuthError::OperationStale | ClientAuthError::RegistrationConflict) => {
            ApiError::TypedRefusal {
                status: StatusCode::CONFLICT,
                code: reason.code(),
                detail: "the request conflicts with durable authority or replay state".to_owned(),
            }
        }
        reason @ (ClientAuthError::ReplayCapacity | ClientAuthError::TokenCapacity) => {
            ApiError::TypedRefusal {
                status: StatusCode::TOO_MANY_REQUESTS,
                code: reason.code(),
                detail: "the bounded authority capacity is exhausted".to_owned(),
            }
        }
        ClientAuthError::ClockRollback
        | ClientAuthError::UnsupportedStateVersion
        | ClientAuthError::BootstrapMismatch
        | ClientAuthError::RetentionPolicyMissing
        | ClientAuthError::InvalidEntropy
        | ClientAuthError::EntropyCollision => ApiError::DependencyUnavailable,
        reason @ (ClientAuthError::OnboardingClosed | ClientAuthError::LifecycleEpochExhausted) => {
            ApiError::TypedRefusal {
                status: StatusCode::UNPROCESSABLE_ENTITY,
                code: reason.code(),
                detail: "request refused by current client authority".to_owned(),
            }
        }
        ClientAuthError::InvalidRegistration
        | ClientAuthError::UnsupportedAssertionType
        | ClientAuthError::MalformedAssertion
        | ClientAuthError::InvalidBase64
        | ClientAuthError::InvalidHeader
        | ClientAuthError::InvalidClaims
        | ClientAuthError::AlgorithmMismatch
        | ClientAuthError::KeyMismatch
        | ClientAuthError::InvalidRegisteredKey
        | ClientAuthError::InvalidSignature
        | ClientAuthError::IssuerSubjectMismatch
        | ClientAuthError::AudienceMismatch
        | ClientAuthError::InvalidAssertionTime
        | ClientAuthError::AssertionReplay
        | ClientAuthError::InvalidGrant
        | ClientAuthError::StaleAuthentication
        | ClientAuthError::InvalidOperation => ApiError::TypedRefusal {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            code: "request-refused",
            detail: "request refused".to_owned(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_client_mapping(
        reason: ClientAuthError,
        token: (StatusCode, &'static str),
        protected: (StatusCode, &'static str),
    ) {
        assert_eq!(
            map_token_error(ServiceError::ClientAuth(reason.clone())).status_and_kind(),
            token,
            "token mapping for {}",
            reason.code()
        );
        assert_eq!(
            map_protected_error(ServiceError::ClientAuth(reason.clone())).status_and_kind(),
            protected,
            "protected mapping for {}",
            reason.code()
        );
        for (status, code) in [token, protected] {
            assert_eq!(consumer_problem_status(code), Some(status));
        }
    }

    #[test]
    fn credential_existence_failures_collapse_to_non_enumerating_codes() {
        for reason in [
            ClientAuthError::UnknownClient,
            ClientAuthError::ClientDisabled,
            ClientAuthError::InvalidSignature,
            ClientAuthError::AssertionReplay,
        ] {
            assert_eq!(
                map_token_error(ServiceError::ClientAuth(reason)).status_and_kind(),
                (StatusCode::UNAUTHORIZED, "invalid-client")
            );
        }
        assert_eq!(
            map_token_error(ServiceError::ClientAuth(ClientAuthError::UnknownClient)),
            map_token_error(ServiceError::ConsumerRefused {
                code: "application-not-active",
                detail: "must not reveal registered state".to_owned(),
            })
        );
        for reason in [
            ClientAuthError::InvalidToken,
            ClientAuthError::TokenRevoked,
            ClientAuthError::TokenExpired,
        ] {
            assert_eq!(
                map_protected_error(ServiceError::ClientAuth(reason)).status_and_kind(),
                (StatusCode::UNAUTHORIZED, "invalid-token")
            );
        }
    }

    #[test]
    fn every_client_auth_error_has_an_exact_safe_consumer_mapping() {
        use ClientAuthError as C;
        let invalid_client = (StatusCode::UNAUTHORIZED, "invalid-client");
        let dependency = (StatusCode::SERVICE_UNAVAILABLE, "dependency-unavailable");
        let invalid_token = (StatusCode::UNAUTHORIZED, "invalid-token");
        let request_refused = (StatusCode::UNPROCESSABLE_ENTITY, "request-refused");
        for reason in [
            C::InvalidRegistration,
            C::UnsupportedAssertionType,
            C::MalformedAssertion,
            C::InvalidBase64,
            C::InvalidHeader,
            C::InvalidClaims,
            C::AlgorithmMismatch,
            C::KeyMismatch,
            C::InvalidRegisteredKey,
            C::InvalidSignature,
            C::IssuerSubjectMismatch,
            C::AudienceMismatch,
            C::InvalidAssertionTime,
            C::AssertionReplay,
            C::InvalidGrant,
        ] {
            assert_client_mapping(reason, invalid_client, request_refused);
        }
        for reason in [C::OnboardingClosed, C::LifecycleEpochExhausted] {
            let protected = (StatusCode::UNPROCESSABLE_ENTITY, reason.code());
            assert_client_mapping(reason, invalid_client, protected);
        }
        assert_client_mapping(C::InvalidOperation, dependency, request_refused);
        assert_client_mapping(
            C::RegistrationConflict,
            invalid_client,
            (StatusCode::CONFLICT, C::RegistrationConflict.code()),
        );
        for reason in [
            C::UnknownClient,
            C::ClientDisabled,
            C::InvalidToken,
            C::TokenRevoked,
            C::TokenExpired,
        ] {
            assert_client_mapping(reason, invalid_client, invalid_token);
        }
        assert_client_mapping(
            C::ContextMismatch,
            invalid_client,
            (StatusCode::NOT_FOUND, "operation-not-found"),
        );
        for reason in [C::InsufficientScope, C::AuthorityRevoked] {
            let protected = (StatusCode::FORBIDDEN, reason.code());
            assert_client_mapping(reason, invalid_client, protected);
        }
        assert_client_mapping(C::StaleAuthentication, invalid_client, request_refused);
        for reason in [C::StaleAuthority, C::LifecycleStale] {
            let protected = (StatusCode::CONFLICT, reason.code());
            assert_client_mapping(reason, invalid_client, protected);
        }
        assert_client_mapping(
            C::OperationStale,
            invalid_client,
            (StatusCode::CONFLICT, C::OperationStale.code()),
        );
        for reason in [C::ReplayCapacity, C::TokenCapacity] {
            let capacity = (StatusCode::TOO_MANY_REQUESTS, reason.code());
            assert_client_mapping(reason, capacity, capacity);
        }
        for reason in [
            C::InvalidEntropy,
            C::EntropyCollision,
            C::UnsupportedStateVersion,
            C::BootstrapMismatch,
            C::RetentionPolicyMissing,
            C::ClockRollback,
        ] {
            assert_client_mapping(reason, dependency, dependency);
        }
    }

    #[test]
    fn consumer_refusal_codes_are_registered_or_collapse_fail_closed() {
        let exact = map_protected_error(ServiceError::ConsumerRefused {
            code: "engine-empty-anchor-set",
            detail: "specific safe detail".to_owned(),
        });
        assert_eq!(
            exact.status_and_kind(),
            (StatusCode::UNPROCESSABLE_ENTITY, "engine-empty-anchor-set")
        );
        let unknown = map_protected_error(ServiceError::ConsumerRefused {
            code: "future-unreviewed-code",
            detail: "must not become public".to_owned(),
        });
        assert_eq!(
            unknown.status_and_kind(),
            (StatusCode::UNPROCESSABLE_ENTITY, "request-refused")
        );
        assert!(!unknown.to_string().contains("must not become public"));
    }

    #[test]
    fn reachable_service_error_groups_have_exact_registered_mappings() {
        for error in [
            ServiceError::PersistenceFailed {
                detail: "x".to_owned(),
            },
            ServiceError::PersistenceConflict {
                detail: "x".to_owned(),
            },
            ServiceError::PersistenceUnobservable {
                detail: "x".to_owned(),
            },
            ServiceError::Poisoned,
            ServiceError::DurableStateUnreadable {
                detail: "x".to_owned(),
            },
            ServiceError::StartRefused {
                detail: "x".to_owned(),
            },
            ServiceError::CustodyRefused {
                detail: "x".to_owned(),
            },
            ServiceError::DirectorySignatureInvalid {
                detail: "x".to_owned(),
            },
            ServiceError::StaleSealedState {
                detail: "x".to_owned(),
            },
        ] {
            assert_eq!(
                map_protected_error(error).status_and_kind(),
                (StatusCode::SERVICE_UNAVAILABLE, "dependency-unavailable")
            );
        }
        for error in [
            ServiceError::ActionMismatch {
                action: "submit",
                presented: "view".to_owned(),
            },
            ServiceError::TargetMismatch {
                action: "submit",
                authorized: "application-a".to_owned(),
                attempted: "application-b".to_owned(),
            },
            ServiceError::RoleNotCompetent {
                action: "submit",
                presented: "viewer",
            },
            ServiceError::AuthorizationDenied {
                action: "submit",
                reason: "denied".to_owned(),
            },
            ServiceError::PrincipalNotEnrolled,
        ] {
            assert_eq!(
                map_protected_error(error).status_and_kind(),
                (StatusCode::FORBIDDEN, "access-denied")
            );
        }
        for error in [
            ServiceError::MaintenanceTokenForeign,
            ServiceError::GenesisRequired,
            ServiceError::GenesisApprovalMissing,
            ServiceError::GenesisApprovalMismatch,
            ServiceError::GenesisCapabilityMismatch,
            ServiceError::GenesisDispositionChanged,
            ServiceError::EnrolmentRefused {
                detail: "x".to_owned(),
            },
        ] {
            assert_eq!(
                map_protected_error(error).status_and_kind(),
                (StatusCode::UNPROCESSABLE_ENTITY, "request-refused")
            );
        }
        assert_eq!(
            map_protected_error(ServiceError::PermitStale {
                action: "submit",
                staleness: ratahq_authz::decision::PermitStaleness::ContextEpochMoved,
            })
            .status_and_kind(),
            (StatusCode::CONFLICT, "permit-stale")
        );
    }

    /// A write proven not to have taken effect keeps the registered public problem
    /// (`503 dependency-unavailable`, same generic detail) and adds `Retry-After`; every other
    /// dependency failure stays header-free, because it does not prove the effect is absent.
    #[test]
    fn proven_absent_writes_are_retryable_503_with_retry_after() {
        for mapped in [
            map_protected_error(ServiceError::PersistenceRetryable {
                detail: "driver detail must not escape".to_owned(),
            }),
            map_token_error(ServiceError::PersistenceRetryable {
                detail: "driver detail must not escape".to_owned(),
            }),
        ] {
            assert!(matches!(mapped, ApiError::DependencyRetryable));
            assert_eq!(
                mapped.status_and_kind(),
                (StatusCode::SERVICE_UNAVAILABLE, "dependency-unavailable")
            );
            assert_eq!(
                consumer_problem_status("dependency-unavailable"),
                Some(StatusCode::SERVICE_UNAVAILABLE)
            );
            assert_eq!(
                mapped.to_string(),
                ApiError::DependencyUnavailable.to_string()
            );
            let response = mapped.into_response();
            assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(
                response
                    .headers()
                    .get(axum::http::header::RETRY_AFTER)
                    .and_then(|value| value.to_str().ok()),
                Some(crate::error::RETRY_AFTER_SECONDS)
            );
        }
        for ambiguous in [
            ServiceError::PersistenceUnobservable {
                detail: "x".to_owned(),
            },
            ServiceError::PersistenceConflict {
                detail: "x".to_owned(),
            },
            ServiceError::Poisoned,
        ] {
            let response = map_protected_error(ambiguous).into_response();
            assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
            assert!(
                response
                    .headers()
                    .get(axum::http::header::RETRY_AFTER)
                    .is_none()
            );
        }
    }
}
