//! Supported `/api/v1` consumer transport.
//!
//! Handlers decode bounded HTTP values and call exactly one authority operation. Writes and
//! `/api/v1/token` acquire the one durable owning service under its mutex; evidence intake
//! writes authorize against the published authority and write through the tenant's evidence
//! ledger handle instead; ordinary reads clone the last durably installed published authority
//! without it. They never reach the
//! engine, store, custody material, maintenance token, or authority records directly.

use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Json, Router,
    body::{Body, Bytes, HttpBody},
    extract::{DefaultBodyLimit, MatchedPath, RawQuery, Request, State},
    http::{StatusCode, header, request::Parts},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{MethodRouter, get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ratahq_service::{
    ConsumerHistoryCursorMac, PersistedService, ReadAuthority, ReadAuthorityHandle,
    RegistrationDecision, ServiceError,
    client_auth::{CLIENT_ASSERTION_TYPE, ClientAssertionRequest, ClientAuthError, TokenEntropy},
    consumer::{
        BusinessHistoryPageView, BusinessHistoryRequest as ServiceHistoryRequest, MANAGEMENT_SCOPE,
    },
};
use ratahq_store::Store;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio::sync::{Mutex, OwnedSemaphorePermit, Semaphore};

#[cfg(test)]
mod documented_examples_tests;
#[cfg(test)]
mod history_http_tests;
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
    /// Wakes reads waiting on local publication once supervision becomes terminal.
    terminal: tokio::sync::Notify,
}

impl Mutations {
    fn observe(&self, result: Result<(), tokio::task::JoinError>) {
        if result.is_err() {
            self.failed
                .store(true, std::sync::atomic::Ordering::Release);
            self.closed
                .store(true, std::sync::atomic::Ordering::Release);
            self.terminal.notify_waiters();
            telemetry::log(telemetry::Level::Error, "mutation-task-failed", &[]);
        }
    }

    fn is_terminal(&self) -> bool {
        self.failed.load(std::sync::atomic::Ordering::Acquire)
            || self.closed.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Resolve once supervision has failed or closed. The waiter is registered before the
    /// flags are checked, so a terminal transition between the two cannot be missed.
    async fn terminated(&self) {
        let notified = self.terminal.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        if self.is_terminal() {
            return;
        }
        notified.await;
    }
}

// The callback only borrows the service. Ownership remains outside its timeout, so an
// unsettled mutation publishes failed/closed before releasing the mutex to a queued writer.
// Reads can serve the last publication until that shared supervisor fence is raised.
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
                supervisor.terminal.notify_waiters();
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
    /// The request's place: one of all, one of its class. Absent while it waits for a turn.
    place: Arc<std::sync::Mutex<Option<[OwnedSemaphorePermit; 2]>>>,
    _limited: Option<Arc<OwnedSemaphorePermit>>,
    body_bytes: usize,
}

impl Admission {
    fn give_back(&self) {
        drop(self.lock().take());
    }

    async fn take_again(
        &self,
        in_flight: &Arc<Semaphore>,
        class: &Arc<Semaphore>,
    ) -> Result<(), ApiError> {
        // The class first: waiting for it takes nothing from the other class, and whoever holds
        // it finds a place among all, which has room for both classes.
        let class = Arc::clone(class).acquire_owned().await;
        let class = class.map_err(|_| ApiError::DependencyUnavailable)?;
        let admitted = Arc::clone(in_flight).acquire_owned().await;
        let admitted = admitted.map_err(|_| ApiError::DependencyUnavailable)?;
        *self.lock() = Some([admitted, class]);
        Ok(())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<[OwnedSemaphorePermit; 2]>> {
        self.place
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[derive(Clone, Debug, Default)]
struct RouteAdmissionTable {
    post_read_paths: Vec<String>,
}

impl RouteAdmissionTable {
    fn register_post_read(&mut self, path: &str) {
        self.post_read_paths.push(format!("/api/v1{path}"));
    }

    fn is_post_read(&self, matched_path: Option<&MatchedPath>) -> bool {
        matched_path.is_some_and(|matched| {
            self.post_read_paths
                .iter()
                .any(|path| path == matched.as_str())
        })
    }
}

fn register_post_read<S: Clone + Send + Sync + 'static>(
    router: Router<S>,
    admissions: &mut RouteAdmissionTable,
    path: &'static str,
    route: MethodRouter<S>,
) -> Router<S> {
    admissions.register_post_read(path);
    router.route(path, route)
}

use crate::{
    auth::BearerToken,
    dto::{
        BusinessHistoryDetailRequest, BusinessHistoryDetailResponse, BusinessHistoryRequest,
        BusinessHistoryResponse, CanonicalOperationResponse, ClientInventoryResponse,
        EvidenceRecordResponse, EvidenceTransitionResponse, IdentityAdjudicationRequest,
        ManagementOnboardingRequest, NarrowOwnerPresentationGrantRequest,
        OpenResolutionCaseRequest, OwnerPresentationGrantInspectQuery, PassportProjectionQuery,
        PlatformHandleResponse, ProposalDecisionRequest, ProposeMergeRequest, ProposeSplitRequest,
        RegisterOwnerPresentationGrantRequest, RegisterProviderRouteRequest,
        RegistrationDecisionRequest, RegistrationFilingRequest, RegistrationListQuery,
        RegistrationStatusChallengeRequest, RegistrationStatusChallengeResponse,
        RegistrationStatusRequest, RegistrationStatusResponse, RotateProviderRouteKeysRequest,
        SubmitLifecycleEventRequest, SubmitTypedClaimRequest,
        SupersedeOwnerPresentationGrantRequest, TokenRequest, TokenResponse,
        WithdrawOwnerPresentationGrantRequest, WithdrawProviderRouteRequest,
    },
    error::ApiError,
    extract::{
        ApiPath, ApiQuery, ExpectedParticipationEpoch, IdempotencyKey, OwnerPresentationGrantId,
        StrictJson,
    },
    security, telemetry,
};

pub const MAX_TOKEN_BODY_BYTES: usize = 16 * 1024;
/// Status proofs are individually bounded to 16 KiB by the service. Leave room for the JSON
/// envelope so a proof at that documented ceiling is not rejected before proof validation.
pub const MAX_STATUS_BODY_BYTES: usize = 32 * 1024;
pub const MAX_COMMAND_BODY_BYTES: usize = 1024 * 1024;
/// Bound on waiting for the one owning-service mutex (writes and token exchanges) or a
/// bounded read slot. Mutation authorization time is sampled only after the lock wait
/// succeeds, so a queued writer cannot use a pre-wait clock.
pub const SERVICE_LOCK_WAIT: Duration = Duration::from_secs(30);
/// Unauthenticated token exchanges admitted at once; each queues on the one owning-service mutex.
/// Excess exchanges are refused immediately with the registered 429 issuance-capacity problem
/// instead of queueing unbounded work ahead of authenticated requests.
pub const MAX_CONCURRENT_TOKEN_EXCHANGES: usize = 16;
/// Public status work (challenge issuance and proof checks) shares one small in-process cap so
/// unauthenticated status traffic cannot consume all write admission slots.
pub const MAX_CONCURRENT_STATUS_CHALLENGES: usize = 8;
/// Authorized Passport reads that may fetch, decode and serialize a page at once. The general
/// read class admits 32 requests, and a Passport page is the one read whose size scales with
/// tenant-written payloads, so it gets its own bound. Worst case per read, with
/// `MAX_CONTRIBUTION_PROJECTION_PAGE_BYTES` (1 MiB) and `MAX_CONTRIBUTION_RECORD_BYTES` (1 MiB):
/// the store fetches at most 1 MiB + one 1 MiB lookahead = 2 MiB of payload; the Postgres
/// adapter releases each wire row as it converts it, so wire rows plus stored copies peak near
/// 2 x 2 MiB = 4 MiB; decoding the at most 1 MiB emitted prefix adds about 1 MiB while the
/// stored page is alive, the decoded lookahead (at most 1 MiB) is validated and dropped, and
/// serializing the page adds about 1 MiB more. Budgeting 8 MiB per read for
/// allocator and wire overhead, 16 x 8 MiB = 128 MiB is the process worst case for Passport
/// pages, against 32 x (2 MiB fetched x 4) = 256 MiB without this bound. Excess reads wait up to
/// the service-lock wait for a slot, then fail as retryable 503 `dependency-unavailable`.
pub const MAX_CONCURRENT_PASSPORT_READS: usize = 16;
/// Upper bound on one consumer request after its body arrived. The slowest healthy
/// write stacks one service-lock wait (`SERVICE_LOCK_WAIT`, 30 s) and an owned commit
/// (`MUTATION_TIMEOUT`, 60 s) — 90 s before decode and telemetry overhead. Reads do not
/// queue behind the writer mutex: a healthy read clones the last published authority and
/// performs one bounded store fetch; a Passport read may also wait up to one
/// `SERVICE_LOCK_WAIT` for a page slot. This bound exceeds both with margin, so it can only
/// fire on a genuinely stalled request, never on a healthy slow one. Caller cancellation
/// only abandons the response: an already owned mutation settles under `MUTATION_TIMEOUT`.
/// Actual mutation cancellation remains fail-closed.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);
/// Deadline for receiving the whole request body (at most 1 MiB). A body still arriving at the
/// deadline fails as 503 `dependency-unavailable`, like the request timeout: the request was too
/// slow, not malformed, so the answer stays retryable.
pub const BODY_READ_TIMEOUT: Duration = Duration::from_secs(15);
/// Trust opinions, reliability derivations and room projections admitted to computation at once.
/// They share the two trust compute slots. One beyond this bound waits without a request place,
/// until the request timeout.
pub const MAX_CONCURRENT_TRUST_READS: usize = 8;
/// End-person requests admitted at once, for reads and for writes. Their session is checked only
/// in the database, so requests without a valid one must not be able to take every read or write
/// slot. With the status bound this leaves at least eight of either class to other requests.
pub const MAX_CONCURRENT_SUBJECT_REQUESTS: usize = 16;
/// Consumer requests admitted at once. Each may buffer up to `MAX_COMMAND_BODY_BYTES`, so this
/// also bounds the bodies of admitted requests (64 MiB before decoding; decoded they can be
/// larger). The runbook adds up the memory of waiting reads, running reads and trust graphs for
/// the 1 GiB of the development deployment. Excess requests are shed immediately with 503
/// `dependency-unavailable` rather than queued. Probes are routed outside this bound.
pub const MAX_IN_FLIGHT_REQUESTS: usize = 64;
pub const DEFAULT_HISTORY_LIMIT: u16 = ratahq_store::DEFAULT_BUSINESS_HISTORY_PAGE;

#[path = "account_returns.rs"]
mod account_returns;
#[path = "provider_keys.rs"]
mod provider_keys;
#[path = "receiving.rs"]
mod receiving;
#[path = "subject.rs"]
mod subject;
#[path = "turns.rs"]
mod turns;
pub use receiving::{
    MAX_CLIENT_BODIES, MAX_CLIENT_BYTES, MAX_PUBLIC_BODIES, MAX_SUBJECT_BODY_BYTES,
    MAX_WAITING_BYTES, MAX_WAITING_READS,
};
pub use subject::passkeys::Passkeys;
pub use subject::{
    CSRF_HEADER as SUBJECT_CSRF_HEADER, LOGIN_COOKIE as SUBJECT_LOGIN_COOKIE,
    SESSION_COOKIE as SUBJECT_SESSION_COOKIE,
};
pub use subject::{
    MAX_PENDING_PER_PEER as SUBJECT_MAX_PENDING_PER_PEER,
    MAX_PENDING_PER_ROUTE as SUBJECT_MAX_PENDING_PER_ROUTE,
    RECOVERY_ATTEMPTS_BURST_PER_PEER as SUBJECT_RECOVERY_ATTEMPTS_BURST_PER_PEER,
    STARTS_BURST_PER_ROUTE as SUBJECT_STARTS_BURST_PER_ROUTE,
};

pub(crate) fn consumer_problem_status(code: &str) -> Option<StatusCode> {
    ratahq_contract::problem::canonical_status(code)
        .and_then(|status| StatusCode::from_u16(status).ok())
}

#[derive(Debug)]
pub struct ConsumerAppState<S: Store> {
    service: Arc<Mutex<PersistedService<S>>>,
    problem_base: security::ProblemTypeBase,
    lock_wait: Duration,
    token_exchanges: Arc<Semaphore>,
    status_challenges: Arc<Semaphore>,
    passport_reads: Arc<turns::Turns>,
    trust_reads: Arc<turns::Turns>,
    /// Writes, then reads.
    subject_requests: [Arc<Semaphore>; 2],
    receiving: Arc<receiving::Rooms>,
    max_request_bytes: usize,
    in_flight: Arc<Semaphore>,
    request_timeout: Duration,
    body_read_timeout: Duration,
    mutations: Arc<Mutations>,
    mutation_timeout: Duration,
    read_capacity: Arc<Semaphore>,
    write_capacity: Arc<Semaphore>,
    route_admissions: Arc<RouteAdmissionTable>,
    history_cursor_mac: Arc<ConsumerHistoryCursorMac>,
    registration_status:
        ratahq_service::persistence::registration_status::RegistrationStatusAuthority<S>,
    reads: ReadAuthorityHandle<S>,
    subject: Arc<subject::SubjectLogins>,
    /// How often the notice of each return was made.
    return_notices: Arc<crate::peer::KeyedRateLimiter<String>>,
    passkeys: Option<Arc<Passkeys>>,
    #[cfg(test)]
    test_unix_now: Option<Arc<std::sync::atomic::AtomicU64>>,
}

impl<S: Store> ConsumerAppState<S> {
    /// When the operator's and the adjudicators' access ends, as last committed.
    pub fn access_ends(&self) -> ratahq_service::AccessEnds {
        self.reads.read_authority().access_ends()
    }

    /// How many returns of an account are in which state, as last committed.
    pub fn return_counts(&self) -> ratahq_identity::ReturnCounts {
        self.trusted_unix_now()
            .map(|now| self.reads.read_authority().return_counts(now))
            .unwrap_or_default()
    }

    pub fn new(service: PersistedService<S>, public_issuer: &str) -> Result<Self, &'static str> {
        Self::from_shared_with_defaults(
            Arc::new(Mutex::new(service)),
            public_issuer,
            SERVICE_LOCK_WAIT,
            #[cfg(test)]
            None,
        )
    }

    /// The process driver may retain the same durable owner while assembling one combined
    /// operator/consumer router. No maintenance capability is part of this value.
    pub fn from_shared(
        service: Arc<Mutex<PersistedService<S>>>,
        public_issuer: &str,
    ) -> Result<Self, &'static str> {
        Self::from_shared_with_defaults(
            service,
            public_issuer,
            SERVICE_LOCK_WAIT,
            #[cfg(test)]
            None,
        )
    }

    fn from_shared_with_defaults(
        service: Arc<Mutex<PersistedService<S>>>,
        public_issuer: &str,
        lock_wait: Duration,
        #[cfg(test)] test_unix_now: Option<Arc<std::sync::atomic::AtomicU64>>,
    ) -> Result<Self, &'static str> {
        // `from_shared` is synchronous because it is used while the router is assembled. The
        // service is not held by a request at this point; fail closed if a caller tries to
        // rebuild a router while a command still owns it rather than silently minting a second
        // cursor domain.
        let (history_cursor_mac, registration_status, reads) = {
            let service_guard = service
                .try_lock()
                .map_err(|_| "service lock unavailable while building consumer router")?;
            (
                Arc::new(service_guard.consumer_history_cursor_mac()),
                service_guard.registration_status_authority(),
                service_guard.read_authority_handle(),
            )
        };
        Ok(Self {
            service,
            problem_base: security::ProblemTypeBase::from_public_issuer(public_issuer)?,
            lock_wait,
            token_exchanges: Arc::new(Semaphore::new(MAX_CONCURRENT_TOKEN_EXCHANGES)),
            status_challenges: Arc::new(Semaphore::new(MAX_CONCURRENT_STATUS_CHALLENGES)),
            passport_reads: turns::Turns::new(MAX_CONCURRENT_PASSPORT_READS),
            trust_reads: turns::Turns::new(MAX_CONCURRENT_TRUST_READS),
            subject_requests: std::array::from_fn(|_| {
                Arc::new(Semaphore::new(MAX_CONCURRENT_SUBJECT_REQUESTS))
            }),
            receiving: Arc::default(),
            max_request_bytes: MAX_COMMAND_BODY_BYTES,
            in_flight: Arc::new(Semaphore::new(MAX_IN_FLIGHT_REQUESTS)),
            request_timeout: REQUEST_TIMEOUT,
            body_read_timeout: BODY_READ_TIMEOUT,
            mutations: Arc::new(Mutations::default()),
            mutation_timeout: MUTATION_TIMEOUT,
            read_capacity: Arc::new(Semaphore::new(MAX_IN_FLIGHT_REQUESTS / 2)),
            write_capacity: Arc::new(Semaphore::new(MAX_IN_FLIGHT_REQUESTS / 2)),
            route_admissions: Arc::new(RouteAdmissionTable::default()),
            history_cursor_mac,
            registration_status,
            reads,
            subject: Arc::new(subject::SubjectLogins::new()?),
            return_notices: Arc::new(crate::peer::KeyedRateLimiter::new(
                account_returns::NOTICES_PER_SECOND_PER_RETURN,
                account_returns::NOTICES_BURST_PER_RETURN,
                4096,
            )),
            passkeys: None,
            #[cfg(test)]
            test_unix_now,
        })
    }

    /// Believe `X-Forwarded-For` for subject-login rate keys from exactly this proxy.
    pub fn with_subject_trusted_proxy(
        mut self,
        trusted: Arc<crate::peer::TrustedProxies>,
    ) -> Result<Self, &'static str> {
        self.subject = Arc::new(subject::SubjectLogins::with_trusted_proxy(trusted)?);
        Ok(self)
    }

    /// The site passkeys belong to; `None` leaves them switched off.
    pub fn with_passkeys(mut self, passkeys: Option<Passkeys>) -> Self {
        self.passkeys = passkeys.map(Arc::new);
        self
    }

    /// Test-only: a different per-route start bucket for subject logins.
    #[cfg(test)]
    pub(crate) fn with_subject_route_bucket(
        mut self,
        burst: u32,
        per_second: f64,
    ) -> Result<Self, &'static str> {
        self.subject =
            Arc::new(subject::SubjectLogins::new()?.with_route_bucket(burst, per_second));
        Ok(self)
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
        Self::from_shared_with_defaults(
            Arc::new(Mutex::new(service)),
            public_issuer,
            lock_wait,
            Some(unix_now),
        )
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
    pub(crate) fn passport_read_permits(&self) -> Arc<Semaphore> {
        Arc::clone(&self.passport_reads.all)
    }

    #[cfg(test)]
    pub(crate) fn read_capacity_permits(&self) -> Arc<Semaphore> {
        Arc::clone(&self.read_capacity)
    }

    #[cfg(test)]
    pub(crate) fn with_lock_wait(mut self, lock_wait: Duration) -> Self {
        self.lock_wait = lock_wait;
        self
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

    #[cfg(test)]
    pub(crate) fn waiting_reads(&self) -> usize {
        self.receiving.waiting.bodies()
    }

    /// Take every place for a body in every room.
    #[cfg(test)]
    pub(crate) fn fill_every_room(&self) -> Vec<impl Sized + use<S>> {
        self.receiving.fill()
    }

    /// Take the whole room share of a client that is not sending anything itself.
    #[cfg(test)]
    pub(crate) fn fill_client_share(&self, client: &str) -> Vec<impl Sized + use<S>> {
        let bodies = MAX_CLIENT_BODIES / 4;
        (0..bodies)
            .filter_map(|_| {
                self.receiving
                    .clients
                    .enter(client, MAX_CLIENT_BYTES / 4 / bodies)
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn trust_read_permits(&self) -> Arc<Semaphore> {
        Arc::clone(&self.trust_reads.all)
    }

    /// Test-only admission sizing for small-scale overload tests. Production
    /// constructors keep the repository constants; this only lets a test pin
    /// shed/absorb behavior without production-scale concurrency. Tests choose coherent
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

    /// Load the last durably installed published read authority, then sample the trusted
    /// clock immediately before the read. Failed or closed mutation supervision fences the
    /// read here; persistence health stays checked by each read method itself. Receipt
    /// metadata that the domain already treats as client-supplied is not overwritten here.
    pub(crate) fn read_for_authorized_now(&self) -> Result<(Arc<ReadAuthority<S>>, u64), ApiError> {
        if self.mutations.is_terminal() {
            return Err(ApiError::DependencyUnavailable);
        }
        let read = self.reads.read_authority();
        let now = self.trusted_unix_now()?;
        Ok((read, now))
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
        self.mutations.terminal.notify_waiters();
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
        let mut profile = ratahq_telemetry::Timing::api("mutation-handler");
        if self
            .mutations
            .closed
            .load(std::sync::atomic::Ordering::Acquire)
        {
            return Err(ApiError::DependencyUnavailable);
        }
        // No task before request ownership: cancellation while queued cannot start a write.
        let wait = WorkTimer::start(telemetry::WorkPhase::ServiceLockWait);
        let service = tokio::time::timeout(self.lock_wait, Arc::clone(&self.service).lock_owned());

        let service = profile.observer().observe("mutation-lock", service);
        let service = service.await.map_err(|_| ApiError::DependencyUnavailable)?;

        profile.mark("writer-lock");

        let observer = profile.observer();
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
                    let mutation = mutation(&mut owner.service, now);

                    let mutation = observer.observe("mutation-execute", mutation);
                    mutation.await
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

    /// Run one evidence ledger write. It takes no service lock — the tenant's ledger handle
    /// serializes its own writes — but, like an owned mutation, it runs as a supervised task that
    /// keeps the request's admission permits until the store write settles, so a client that
    /// disconnects after sending its body cannot cancel a half-done write. A deadline that
    /// expires mid-write drops the task, and the ledger handle poisons itself and is reopened from
    /// durable truth by the next submission.
    async fn run_evidence_write<T, F>(&self, admission: Admission, write: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: std::future::Future<Output = Result<T, ApiError>> + Send + 'static,
    {
        let deadline = tokio::time::Instant::now() + self.mutation_timeout;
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
            if self
                .mutations
                .closed
                .load(std::sync::atomic::Ordering::Acquire)
                || tasks.len() >= MAX_IN_FLIGHT_REQUESTS / 2
            {
                return Err(ApiError::DependencyUnavailable);
            }
            tasks.spawn(async move {
                let _admission = admission;
                let _duration = WorkTimer::start(telemetry::WorkPhase::Mutation);
                let result = tokio::time::timeout_at(deadline, write)
                    .await
                    .unwrap_or_else(|_| {
                        telemetry::log(
                            telemetry::Level::Error,
                            "evidence-write-deadline-expired",
                            &[],
                        );
                        Err(ApiError::DependencyUnavailable)
                    });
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
            status_challenges: Arc::clone(&self.status_challenges),
            passport_reads: Arc::clone(&self.passport_reads),
            trust_reads: Arc::clone(&self.trust_reads),
            subject_requests: self.subject_requests.clone(),
            receiving: Arc::clone(&self.receiving),
            max_request_bytes: self.max_request_bytes,
            in_flight: Arc::clone(&self.in_flight),
            request_timeout: self.request_timeout,
            body_read_timeout: self.body_read_timeout,
            mutations: Arc::clone(&self.mutations),
            mutation_timeout: self.mutation_timeout,
            read_capacity: Arc::clone(&self.read_capacity),
            write_capacity: Arc::clone(&self.write_capacity),
            route_admissions: Arc::clone(&self.route_admissions),
            history_cursor_mac: Arc::clone(&self.history_cursor_mac),
            registration_status: self.registration_status.clone(),
            reads: self.reads.clone(),
            subject: Arc::clone(&self.subject),
            return_notices: Arc::clone(&self.return_notices),
            passkeys: self.passkeys.clone(),
            #[cfg(test)]
            test_unix_now: self.test_unix_now.clone(),
        }
    }
}

/// The supported consumer router. It contains no operator-shell routes and has no maintenance
/// header or request field.
pub fn consumer_router<S: Store + Clone + 'static>(state: ConsumerAppState<S>) -> Router {
    build_consumer_router(state, MAX_COMMAND_BODY_BYTES)
}

/// Build the supported router under a deployment-configured total body ceiling. A runtime may
/// lower the repository maximum but cannot raise it or disable it with zero.
pub fn consumer_router_with_limit<S: Store + Clone + 'static>(
    state: ConsumerAppState<S>,
    max_request_bytes: usize,
) -> Result<Router, &'static str> {
    if max_request_bytes == 0 || max_request_bytes > MAX_COMMAND_BODY_BYTES {
        return Err("consumer request limit must be between 1 byte and 1 MiB");
    }
    Ok(build_consumer_router(state, max_request_bytes))
}

fn build_consumer_router<S: Store + Clone + 'static>(
    mut state: ConsumerAppState<S>,
    max_request_bytes: usize,
) -> Router {
    let mut route_admissions = RouteAdmissionTable::default();
    let token = Router::new()
        .route("/token", post(exchange_token::<S>))
        .layer(DefaultBodyLimit::max(
            max_request_bytes.min(MAX_TOKEN_BODY_BYTES),
        ));
    let mut protected = Router::new()
        .route("/management/applications", post(onboard_application::<S>))
        .route(
            "/management/applications/{application_id}/lifecycle",
            post(manage_application_lifecycle::<S>),
        )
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
        );
    // These are POST for their request envelopes, but are read-only operations and must draw
    // from the read admission pool.  Register them next to their handlers so a route cannot be
    // added without also choosing its capacity class.
    protected = register_post_read(
        protected,
        &mut route_admissions,
        "/history",
        post(consumer_business_history::<S>),
    );
    protected = register_post_read(
        protected,
        &mut route_admissions,
        "/history/detail",
        post(consumer_business_history_detail::<S>),
    );
    protected = protected
        .route("/management/history", get(management_business_history::<S>))
        .route(
            "/management/history/{event_id}",
            get(management_business_history_detail::<S>),
        )
        .route("/management/clients", get(management_clients::<S>))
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
        // Identity adjudication: the separately accountable adjudicator principal only
        // (`identity-adjudication` scope). Management-tier paths, so the edge never forwards
        // them. `{subject}` is the canonical person id, never a membership handle.
        .route(
            "/management/identity/persons/{subject}",
            get(get_identity_person_state::<S>),
        )
        .route(
            "/management/identity/persons/{subject}/resolution-cases",
            post(open_identity_resolution_case::<S>),
        )
        .route(
            "/management/identity/persons/{subject}/resolution-cases/{case}/close",
            post(close_identity_resolution_case::<S>),
        )
        .route(
            "/management/identity/persons/{subject}/canonicalize",
            post(canonicalize_identity_person::<S>),
        )
        .route(
            "/management/identity/persons/{subject}/compromise",
            post(compromise_identity_person::<S>),
        )
        // P4: completes a begun recovery after its quarantine; never by the adjudicator who
        // recorded the compromise it answers.
        .route(
            "/management/identity/persons/{subject}/recovery/complete",
            post(complete_identity_recovery::<S>),
        )
        // Provider routes: the tenant administrator (`management-onboard`) registers OIDC
        // trust material for its own applications only. Management-tier, never forwarded.
        .route(
            "/management/identity/applications/{application}/provider-routes",
            post(register_provider_route::<S>),
        )
        .route(
            "/management/identity/applications/{application}/provider-routes/{route}",
            get(get_provider_route::<S>),
        )
        .route(
            "/management/identity/applications/{application}/provider-routes/{route}/keys",
            post(rotate_provider_route_keys::<S>),
        )
        .route(
            "/management/identity/applications/{application}/provider-routes/{route}/withdraw",
            post(withdraw_provider_route::<S>),
        )
        .route(
            "/management/identity/merge-proposals",
            post(propose_identity_merge::<S>),
        )
        .route(
            "/management/identity/merge-proposals/{proposal_id}",
            get(get_identity_merge_proposal::<S>),
        )
        .route(
            "/management/identity/merge-proposals/{proposal_id}/approve",
            post(approve_identity_merge_proposal::<S>),
        )
        .route(
            "/management/identity/merge-proposals/{proposal_id}/withdraw",
            post(withdraw_identity_merge_proposal::<S>),
        )
        .route(
            "/management/identity/merge-proposals/{proposal_id}/refuse",
            post(refuse_identity_merge_proposal::<S>),
        )
        .route(
            "/management/identity/split-proposals",
            post(propose_identity_split::<S>),
        )
        .route(
            "/management/identity/split-proposals/{proposal_id}",
            get(get_identity_split_proposal::<S>),
        )
        .route(
            "/management/identity/split-proposals/{proposal_id}/approve",
            post(approve_identity_split_proposal::<S>),
        )
        .route(
            "/management/identity/split-proposals/{proposal_id}/withdraw",
            post(withdraw_identity_split_proposal::<S>),
        )
        .route(
            "/management/identity/split-proposals/{proposal_id}/refuse",
            post(refuse_identity_split_proposal::<S>),
        )
        // The return of an account to its person, after two adjudicators.
        .route(
            "/management/identity/persons/{subject}/return",
            get(account_returns::candidate::<S>),
        )
        .route(
            "/management/identity/return-proposals",
            post(account_returns::propose::<S>),
        )
        .route(
            "/management/identity/return-proposals/{proposal_id}",
            get(get_identity_return_proposal::<S>),
        )
        .route(
            "/management/identity/return-proposals/{proposal_id}/approve",
            post(account_returns::approve::<S>),
        )
        .route(
            "/management/identity/return-proposals/{proposal_id}/withdraw",
            post(withdraw_identity_return_proposal::<S>),
        )
        .route(
            "/management/identity/return-proposals/{proposal_id}/refuse",
            post(refuse_identity_return_proposal::<S>),
        )
        .route(
            "/management/identity/returns/{return_id}",
            get(account_returns::view::<S>),
        )
        .route(
            "/management/identity/returns/{return_id}/notice",
            post(account_returns::make_notice::<S>),
        )
        .route(
            "/management/identity/returns/{return_id}/notice/recorded",
            post(account_returns::record_notice::<S>),
        )
        .route(
            "/management/identity/returns/{return_id}/stop",
            post(account_returns::stop::<S>),
        )
        // End-person login (P2). Public on the consumer site; the session is a `__Host-`
        // cookie, never a bearer token, and no management credential is involved.
        // First-binding invitations (owner decision 1): the application's own workload
        // credential only; the secret is shown once to that workload and never stored.
        .route("/memberships", post(enrol_member::<S>))
        .route("/memberships/{handle}", get(get_membership::<S>))
        .route(
            "/memberships/{handle}/invitations",
            post(issue_membership_invitation::<S>),
        )
        .route(
            "/memberships/{handle}/claim-links",
            post(subject::issue_claim_link::<S>),
        )
        .route("/subject/login", post(subject::begin_login::<S>))
        .route(
            "/subject/invitations/redeem",
            post(subject::begin_redemption::<S>),
        )
        .route("/subject/login/callback", get(subject::login_callback::<S>))
        .route("/subject/session", get(subject::session_info::<S>))
        .route("/subject/logout", post(subject::logout::<S>))
        // End-person actions (P3/P5): session cookie plus CSRF; leave, close-departure,
        // unlink, claim accept, grant mutations, and direct claim contestation also take an
        // `Idempotency-Key`. Step-up and link start session-bound sign-ins.
        .route("/subject/step-up", post(subject::begin_step_up::<S>))
        .route("/subject/record", get(subject::record::<S>))
        .route("/subject/bindings", get(subject::bindings::<S>))
        .route("/subject/bindings/link", post(subject::begin_link::<S>))
        .route("/subject/bindings/unlink", post(subject::unlink::<S>))
        .route(
            "/subject/claims/preview",
            post(subject::preview_claim_link::<S>),
        )
        .route(
            "/subject/claims/accept",
            post(subject::accept_claim_link::<S>),
        )
        .route(
            "/subject/claims/{claim_id}/contest",
            post(subject::contest_claim::<S>),
        )
        .route(
            "/subject/grants",
            get(subject::list_grants::<S>).post(subject::create_grant::<S>),
        )
        .route(
            "/subject/grants/{grant_id}/narrow",
            post(subject::narrow_grant::<S>),
        )
        .route(
            "/subject/grants/{grant_id}/withdraw",
            post(subject::withdraw_grant::<S>),
        )
        .route("/subject/accounts", get(subject::accounts::list::<S>))
        .route(
            "/subject/accounts/{account}/unlink",
            get(subject::accounts::unlink_preview::<S>).post(subject::accounts::unlink::<S>),
        )
        .route(
            "/subject/accounts/{account}/leave",
            post(subject::accounts::leave::<S>),
        )
        .route(
            "/subject/accounts/{account}/close-departure",
            post(subject::accounts::close_departure::<S>),
        )
        .route(
            "/subject/memberships/current/leave",
            post(subject::leave::<S>),
        )
        .route(
            "/subject/memberships/current/close-departure",
            post(subject::close_departure::<S>),
        )
        // Recovery (P4): code enrolment (stepped-up session), the public code attempt that
        // begins recovery, and the contest from a provider sign-in.
        .route(
            "/subject/recovery-codes",
            post(subject::enroll_recovery_codes::<S>),
        )
        .route(
            "/subject/recovery/attempts",
            post(subject::begin_recovery::<S>),
        )
        .route(
            "/subject/recovery/contest",
            post(subject::contest_recovery::<S>),
        )
        // The return of an account: a sign-in for the code that names the new account, the
        // sign-in that completes an approved return, the objection by code, and what the
        // returned person decides about a leave found begun.
        .route(
            "/subject/returns/request",
            post(subject::returns::begin_request::<S>),
        )
        .route(
            "/subject/returns/request-code",
            get(subject::returns::request_code::<S>),
        )
        .route(
            "/subject/returns/complete",
            post(subject::returns::begin_completion::<S>),
        )
        .route(
            "/subject/returns/object",
            post(subject::returns::object::<S>),
        )
        .route(
            "/subject/open-leaves",
            get(subject::returns::open_leaves::<S>),
        )
        .route(
            "/subject/open-leaves/{membership_handle}/decision",
            post(subject::returns::decide_open_leave::<S>),
        )
        .route(
            "/subject/passkeys",
            get(subject::passkeys::list::<S>).post(subject::passkeys::add::<S>),
        )
        .route(
            "/subject/passkeys/start",
            post(subject::passkeys::start_addition::<S>),
        )
        .route(
            "/subject/passkeys/confirmation/start",
            post(subject::passkeys::start_confirmation::<S>),
        )
        .route(
            "/subject/passkeys/confirmation",
            post(subject::passkeys::confirm::<S>),
        )
        .route(
            "/subject/passkeys/{passkey}/removal",
            post(subject::passkeys::request_removal::<S>),
        )
        .route(
            "/subject/passkeys/{passkey}/removal/cancel",
            post(subject::passkeys::cancel_removal::<S>),
        )
        .route("/contribution/typed-claims", post(submit_typed_claim::<S>))
        .route(
            "/contribution/lifecycle-events",
            post(submit_lifecycle_event::<S>),
        )
        // Platform evidence intake: workload-authenticated writes into the tenant's evidence
        // ledger. Ordinary write admission; no service writer lock.
        .route("/evidence/records", post(submit_evidence_record::<S>))
        // The calling application's platform handle: a pure derivation, a read.
        .route("/access", get(get_access::<S>))
        .route("/evidence/platform-handle", get(get_platform_handle::<S>))
        .route(
            "/evidence/transitions",
            post(submit_evidence_transition::<S>),
        )
        .route(
            "/passport/subjects/{subject}/projection",
            get(get_passport_projection::<S>),
        )
        .route(
            "/contribution/claims/{claim_id}/dispute-state",
            get(get_dispute_state::<S>),
        )
        .route(
            "/management/applications/{application_id}/claims/{claim_id}/dispute-state",
            get(get_management_dispute_state::<S>),
        )
        .route(
            "/passport/grants",
            post(register_owner_presentation_grant::<S>),
        )
        .route(
            "/passport/grants/{grant_id}",
            get(inspect_owner_presentation_grant::<S>),
        )
        .route(
            "/passport/grants/{grant_id}/withdraw",
            post(withdraw_owner_presentation_grant::<S>),
        )
        .route(
            "/passport/grants/{grant_id}/supersede",
            post(supersede_owner_presentation_grant::<S>),
        )
        .route(
            "/passport/grants/{grant_id}/narrow",
            post(narrow_owner_presentation_grant::<S>),
        );
    protected = register_post_read(
        protected,
        &mut route_admissions,
        "/passport/reliability-derivation",
        post(derive_passport_reliability::<S>),
    );
    protected = register_post_read(
        protected,
        &mut route_admissions,
        "/passport/room-moderation-projection",
        post(project_passport_room_moderation::<S>),
    );
    protected = register_post_read(
        protected,
        &mut route_admissions,
        "/passport/trust-opinion",
        post(get_trust_opinion::<S>),
    )
    .layer(DefaultBodyLimit::max(max_request_bytes));
    // Applicant status is authenticated by the dedicated proof domain, never by a workload
    // bearer.  Keep these routes outside `protected` so a browser can obtain a challenge and
    // submit one proof without accidentally entering token exchange or management scope.
    let status = Router::new()
        .route(
            "/registration-status/challenge",
            post(issue_registration_status_challenge::<S>),
        )
        .route("/registration-status", post(check_registration_status::<S>))
        .layer(DefaultBodyLimit::max(
            max_request_bytes.min(MAX_STATUS_BODY_BYTES),
        ));

    state.route_admissions = Arc::new(route_admissions);
    state.max_request_bytes = max_request_bytes;

    let router = Router::new()
        .nest("/api/v1", token.merge(protected).merge(status))
        // The end-person document lives outside the versioned API, on the subject host only.
        .merge(crate::subject_page::router())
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
        .with_state(state);
    // Test builds only, outside everything else: exactly what the caller receives is held to
    // `api/production-consumer-v1`, and a mismatch panics.
    #[cfg(feature = "contract-conformance")]
    let router = router.layer(middleware::from_fn(enforce_published_contract));
    router
}

#[cfg(feature = "contract-conformance")]
#[allow(clippy::panic)]
async fn enforce_published_contract(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let route = request.extensions().get::<MatchedPath>().cloned();
    let (parts, body) = next.run(request).await.into_parts();
    let body = axum::body::to_bytes(body, usize::MAX)
        .await
        .unwrap_or_else(|error| panic!("a response body could not be read: {error}"));
    ratahq_contract_conformance::enforce(&ratahq_contract_conformance::ObservedResponse {
        method: method.as_str(),
        route: route.as_ref().map(MatchedPath::as_str),
        status: parts.status.as_u16(),
        content_type: parts
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok()),
        body: &body,
    });
    Response::from_parts(parts, body.into())
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct ManagementHistoryQuery {
    pub cursor: Option<String>,
    pub limit: Option<u16>,
    #[serde(rename = "from")]
    pub from_unix_seconds: Option<u64>,
    #[serde(rename = "to")]
    pub to_unix_seconds: Option<u64>,
    pub kind: Option<ratahq_store::BusinessEventKind>,
    pub state: Option<String>,
    #[serde(rename = "query")]
    pub identifier: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct HistoryCursor {
    position: u64,
    upper_revision: u64,
    retention_before_unix_seconds: u64,
    filter_digest: String,
    scope_digest: String,
    tag: String,
}

#[derive(Clone, Debug, Serialize)]
struct HistoryCursorMaterial<'a> {
    position: u64,
    upper_revision: u64,
    retention_before_unix_seconds: u64,
    filter_digest: &'a str,
    scope_digest: &'a str,
}

#[derive(Clone, Debug, Serialize)]
struct HistoryFilterBinding<'a> {
    limit: Option<u16>,
    kind: Option<ratahq_store::BusinessEventKind>,
    state: Option<&'a str>,
    from_unix_seconds: Option<u64>,
    to_unix_seconds: Option<u64>,
    identifier: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, Default)]
struct HistoryFilters<'a> {
    limit: Option<u16>,
    kind: Option<ratahq_store::BusinessEventKind>,
    state: Option<&'a str>,
    from_unix_seconds: Option<u64>,
    to_unix_seconds: Option<u64>,
    identifier: Option<&'a str>,
}

type DecodedHistoryCursor = (Option<u64>, Option<u64>, Option<String>, Option<u64>);

fn history_filter_digest(filters: &HistoryFilters<'_>) -> Result<String, ApiError> {
    let binding = HistoryFilterBinding {
        // The store treats an omitted limit as the default.  Bind the effective value so a
        // cursor from `{}` remains usable when a bridge replays the same page as
        // `{"limit":50}` (and vice versa).
        limit: Some(filters.limit.unwrap_or(DEFAULT_HISTORY_LIMIT)),
        kind: filters.kind,
        state: filters.state,
        from_unix_seconds: filters.from_unix_seconds,
        to_unix_seconds: filters.to_unix_seconds,
        identifier: filters.identifier,
    };
    let bytes = serde_json::to_vec(&binding).map_err(|_| ApiError::DependencyUnavailable)?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

fn history_scope_digest(scope: &ratahq_store::HistoryScope) -> Result<String, ApiError> {
    let bytes = serde_json::to_vec(scope).map_err(|_| ApiError::DependencyUnavailable)?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

/// Validate the authority and retention binding carried by a cursor against the page that the
/// service returned.  The service derives the cutoff from the request's current clock, so a later
/// page naturally has a cutoff at or after the one that minted the cursor.  Advancing is safe:
/// the service applies the current cutoff before returning rows.  A cutoff moving backwards can
/// only mean a clock/policy inconsistency (or a cursor minted under a different policy), and is
/// rejected so pagination never broadens its retention window.
fn validate_history_cursor_binding(
    cursor_scope_digest: &str,
    cursor_retention_before: u64,
    page: &BusinessHistoryPageView,
) -> Result<(), ApiError> {
    if cursor_scope_digest != history_scope_digest(&page.scope)? {
        return Err(ApiError::MalformedRequest {
            reason: "history cursor is bound to another authority scope".to_owned(),
        });
    }
    if cursor_retention_before > page.retention_before_unix_seconds {
        return Err(ApiError::MalformedRequest {
            reason: "history cursor retention boundary is ahead of the current policy".to_owned(),
        });
    }
    Ok(())
}

fn cursor_tag(
    mac: &ConsumerHistoryCursorMac,
    material: &HistoryCursorMaterial<'_>,
) -> Result<String, ApiError> {
    let bytes = serde_json::to_vec(material).map_err(|_| ApiError::DependencyUnavailable)?;
    Ok(URL_SAFE_NO_PAD.encode(mac.tag(&bytes)))
}

fn decode_history_cursor(
    cursor: Option<&str>,
    mac: &ConsumerHistoryCursorMac,
    filters: &HistoryFilters<'_>,
) -> Result<DecodedHistoryCursor, ApiError> {
    let Some(cursor) = cursor else {
        return Ok((None, None, None, None));
    };
    if !ratahq_contract::valid_history_cursor(cursor) {
        return Err(ApiError::MalformedRequest {
            reason: "history cursor is invalid".to_owned(),
        });
    }
    let encoded = URL_SAFE_NO_PAD
        .decode(cursor)
        .map_err(|_| ApiError::MalformedRequest {
            reason: "history cursor is invalid".to_owned(),
        })?;
    let parsed: HistoryCursor =
        serde_json::from_slice(&encoded).map_err(|_| ApiError::MalformedRequest {
            reason: "history cursor is invalid".to_owned(),
        })?;
    let filter_digest = history_filter_digest(filters)?;
    let expected_tag = cursor_tag(
        mac,
        &HistoryCursorMaterial {
            position: parsed.position,
            upper_revision: parsed.upper_revision,
            retention_before_unix_seconds: parsed.retention_before_unix_seconds,
            filter_digest: &parsed.filter_digest,
            scope_digest: &parsed.scope_digest,
        },
    )?;
    let tag_bytes =
        URL_SAFE_NO_PAD
            .decode(&parsed.tag)
            .map_err(|_| ApiError::MalformedRequest {
                reason: "history cursor is invalid".to_owned(),
            })?;
    let expected_tag_bytes = URL_SAFE_NO_PAD
        .decode(expected_tag)
        .map_err(|_| ApiError::DependencyUnavailable)?;
    if tag_bytes.len() != expected_tag_bytes.len()
        || !bool::from(tag_bytes.ct_eq(&expected_tag_bytes))
    {
        return Err(ApiError::MalformedRequest {
            reason: "history cursor authentication failed".to_owned(),
        });
    }
    if parsed.position == 0
        || parsed.upper_revision == 0
        || parsed.retention_before_unix_seconds == 0
        || parsed.filter_digest != filter_digest
        || parsed.scope_digest.is_empty()
    {
        return Err(ApiError::MalformedRequest {
            reason: "history cursor does not match its filters".to_owned(),
        });
    }
    Ok((
        Some(parsed.position),
        Some(parsed.upper_revision),
        Some(parsed.scope_digest),
        Some(parsed.retention_before_unix_seconds),
    ))
}

fn history_request(
    request: BusinessHistoryRequest,
    mac: &ConsumerHistoryCursorMac,
) -> Result<(ServiceHistoryRequest, Option<(String, u64)>), ApiError> {
    let filters = HistoryFilters {
        limit: request.limit,
        kind: request.kind,
        state: request.state.as_deref(),
        from_unix_seconds: request.from_unix_seconds,
        to_unix_seconds: request.to_unix_seconds,
        identifier: request.identifier.as_deref(),
    };
    let (cursor_position, upper_revision, scope_digest, retention_before_unix_seconds) =
        decode_history_cursor(request.cursor.as_deref(), mac, &filters)?;
    Ok((
        ServiceHistoryRequest {
            cursor_position,
            upper_revision,
            limit: request.limit,
            kind: request.kind,
            state: request.state,
            from_unix_seconds: request.from_unix_seconds,
            to_unix_seconds: request.to_unix_seconds,
            identifier: request.identifier,
        },
        scope_digest.zip(retention_before_unix_seconds),
    ))
}

fn management_history_request(
    query: ManagementHistoryQuery,
    mac: &ConsumerHistoryCursorMac,
) -> Result<(ServiceHistoryRequest, Option<(String, u64)>), ApiError> {
    history_request(
        BusinessHistoryRequest {
            cursor: query.cursor,
            limit: query.limit,
            from_unix_seconds: query.from_unix_seconds,
            to_unix_seconds: query.to_unix_seconds,
            kind: query.kind,
            state: query.state,
            identifier: query.identifier,
        },
        mac,
    )
}

fn encode_history_cursor(
    position: Option<u64>,
    upper_revision: u64,
    retention_before_unix_seconds: u64,
    scope: &ratahq_store::HistoryScope,
    mac: &ConsumerHistoryCursorMac,
    filters: &HistoryFilters<'_>,
) -> Result<Option<String>, ApiError> {
    let Some(position) = position else {
        return Ok(None);
    };
    if position == 0 || upper_revision == 0 || retention_before_unix_seconds == 0 {
        return Err(ApiError::DependencyUnavailable);
    }
    let filter_digest = history_filter_digest(filters)?;
    let scope_digest = history_scope_digest(scope)?;
    let tag = cursor_tag(
        mac,
        &HistoryCursorMaterial {
            position,
            upper_revision,
            retention_before_unix_seconds,
            filter_digest: &filter_digest,
            scope_digest: &scope_digest,
        },
    )?;
    let cursor = HistoryCursor {
        position,
        upper_revision,
        retention_before_unix_seconds,
        filter_digest,
        scope_digest,
        tag,
    };
    let bytes = serde_json::to_vec(&cursor).map_err(|_| ApiError::DependencyUnavailable)?;
    Ok(Some(URL_SAFE_NO_PAD.encode(bytes)))
}

fn history_response(
    page: BusinessHistoryPageView,
    mac: &ConsumerHistoryCursorMac,
    filters: &HistoryFilters<'_>,
) -> Result<Json<BusinessHistoryResponse>, ApiError> {
    let next_cursor = encode_history_cursor(
        page.next_cursor_position,
        page.upper_revision,
        page.retention_before_unix_seconds,
        &page.scope,
        mac,
        filters,
    )?;
    Ok(Json(BusinessHistoryResponse {
        events: page.events,
        has_more: next_cursor.is_some(),
        next_cursor,
        upper_revision: page.upper_revision,
    }))
}

/// Process-wide admission: shed beyond `MAX_IN_FLIGHT_REQUESTS` and bound each request by
/// `REQUEST_TIMEOUT`, both as 503 `dependency-unavailable`. A request is admitted only once its
/// whole body has arrived.
async fn admit_request<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    request: Request,
    next: Next,
) -> Response {
    if !state.mutations_healthy() {
        return ApiError::DependencyUnavailable.into_response();
    }
    let (mut parts, body) = request.into_parts();
    let (body, receiving) = match receive_body(&state, &parts, body).await {
        Ok(received) => received,
        Err(refusal) => return refusal.into_response(),
    };
    let path = parts
        .extensions
        .get::<MatchedPath>()
        .map(MatchedPath::as_str);
    // At most 32 reads and 32 writes, 64 total, including abandoned owned writes.
    // The route registration records the exceptional POST read routes alongside their handlers;
    // unregistered paths retain the method-based GET/HEAD read and write-by-default behavior.
    // MatchedPath is used instead of the raw URI so a future parameterized route cannot be
    // misclassified by comparing a user-controlled path value.
    let is_read = matches!(
        parts.method,
        axum::http::Method::GET | axum::http::Method::HEAD
    ) || (parts.method == axum::http::Method::POST
        && state
            .route_admissions
            .is_post_read(parts.extensions.get::<MatchedPath>()));
    let mut limited = None;
    if path.is_some_and(receiving::is_subject_route) {
        let requests = &state.subject_requests[usize::from(is_read)];
        let Ok(permit) = Arc::clone(requests).try_acquire_owned() else {
            return ApiError::DependencyRetryable.into_response();
        };
        limited = Some(Arc::new(permit));
    }
    let capacity = if is_read {
        &state.read_capacity
    } else {
        &state.write_capacity
    };
    // The class first, as in `Admission::take_again`.
    let Ok(class) = Arc::clone(capacity).try_acquire_owned() else {
        return ApiError::DependencyUnavailable.into_response();
    };
    let Ok(admitted) = Arc::clone(&state.in_flight).try_acquire_owned() else {
        return ApiError::DependencyUnavailable.into_response();
    };
    let admission = Admission {
        place: Arc::new(std::sync::Mutex::new(Some([admitted, class]))),
        _limited: limited,
        body_bytes: receiving.as_ref().map_or(0, |_| {
            usize::try_from(body.size_hint().lower()).unwrap_or(usize::MAX)
        }),
    };
    drop(receiving);
    // Kept here until the response as well: a handler that does not take it drops it early.
    parts.extensions.insert(admission.clone());
    tokio::time::timeout(
        state.request_timeout,
        next.run(Request::from_parts(parts, body)),
    )
    .await
    .unwrap_or_else(|_| ApiError::DependencyUnavailable.into_response())
}

/// Receive a whole request body within `BODY_READ_TIMEOUT`, in the room its sender belongs to
/// (see [`receiving`]). A route that needs an access token has it checked first, against the
/// published authority in memory; the handler repeats the check.
async fn receive_body<S: Store>(
    state: &ConsumerAppState<S>,
    parts: &Parts,
    body: Body,
) -> Result<(Body, Option<receiving::Place>), ApiError> {
    let path = parts
        .extensions
        .get::<MatchedPath>()
        .map(MatchedPath::as_str);
    let read = matches!(
        parts.method,
        axum::http::Method::GET | axum::http::Method::HEAD
    );
    let Some(path) =
        path.filter(|path| path.starts_with("/api/v1/") && !read && !body.is_end_stream())
    else {
        // Nothing to receive, or no handler that reads it.
        return Ok((body, None));
    };
    let (room, client, limit) = match state.receiving.public(path) {
        Some((room, limit)) => (room, String::new(), limit),
        None => match bearer_client(state, parts) {
            Ok(client) => (&state.receiving.clients, client, MAX_COMMAND_BODY_BYTES),
            Err(refusal) => return Err(refuse_unread(state, body, refusal).await),
        },
    };
    let limit = limit.min(state.max_request_bytes);
    // Exact with a `Content-Length`; without one the body may use the whole limit.
    let declared = body
        .size_hint()
        .upper()
        .map(|bytes| usize::try_from(bytes).unwrap_or(usize::MAX));
    let reserved = declared.unwrap_or(limit);
    if reserved > limit {
        return Err(refuse_unread(state, body, ApiError::PayloadTooLarge).await);
    }
    let place = room
        .enter(&client, reserved)
        .ok_or(ApiError::DependencyRetryable)?;
    let mut received = Vec::with_capacity(reserved);
    read_frames(state, body, |data| {
        if data.len() > reserved - received.len() {
            return Err(ApiError::PayloadTooLarge);
        }
        received.extend_from_slice(data);
        Ok(())
    })
    .await?;
    // The admitted request keeps only what arrived.
    received.shrink_to_fit();
    Ok((Body::from(received), Some(place)))
}

/// The client a request's access token belongs to.
fn bearer_client<S: Store>(state: &ConsumerAppState<S>, parts: &Parts) -> Result<String, ApiError> {
    let token = BearerToken::from_headers(&parts.headers)?;
    let (read, now) = state.read_for_authorized_now()?;
    read.token_client(token.expose_to_service(), now)
        .map_err(map_protected_error)
}

/// Read a refused body to its end, keeping nothing. Closing a connection on unread data can
/// destroy the answer before the sender, or a proxy, has read it. Beyond the largest accepted
/// body, past the deadline, or when that room is full, the sender is not waited for.
async fn refuse_unread<S: Store>(
    state: &ConsumerAppState<S>,
    body: Body,
    refusal: ApiError,
) -> ApiError {
    if let Some(_place) = state.receiving.refused.enter("", 0) {
        let mut left = MAX_COMMAND_BODY_BYTES;
        let _ = read_frames(state, body, |data| {
            left = left
                .checked_sub(data.len())
                .ok_or(ApiError::PayloadTooLarge)?;
            Ok(())
        })
        .await;
    }
    refusal
}

async fn read_frames<S: Store>(
    state: &ConsumerAppState<S>,
    mut body: Body,
    mut keep: impl FnMut(&[u8]) -> Result<(), ApiError>,
) -> Result<(), ApiError> {
    let read = async {
        while let Some(frame) =
            std::future::poll_fn(|context| std::pin::Pin::new(&mut body).poll_frame(context)).await
        {
            let frame = frame.map_err(|_| ApiError::MalformedRequest {
                reason: "the request body could not be read".to_owned(),
            })?;
            if let Some(data) = frame.data_ref() {
                keep(data)?;
            }
        }
        Ok(())
    };
    tokio::time::timeout(state.body_read_timeout, read)
        .await
        .map_err(|_| ApiError::DependencyUnavailable)?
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
    // Refuse a bad assertion on the published authority, before it takes a permit or queues for
    // the service lock. The exchange itself repeats every check.
    let (read, now) = state.read_for_authorized_now()?;
    read.preverify_client_assertion(
        ClientAssertionRequest {
            client_id: &request.client_id,
            client_assertion_type: &request.client_assertion_type,
            client_assertion: &request.client_assertion,
        },
        now,
    )
    .map_err(map_token_error)?;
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
                let outcome = service
                    .exchange_client_assertion(
                        ClientAssertionRequest {
                            client_id: &client_id,
                            client_assertion_type: &assertion_type,
                            client_assertion: &assertion,
                        },
                        entropy,
                        now,
                    )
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

async fn get_access<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
) -> Result<Json<crate::dto::AccessResponse>, ApiError> {
    let (read, now) = state.read_for_authorized_now()?;
    read.access(token.expose_to_service(), now)
        .map(|result| Json(crate::dto::AccessResponse { result }))
        .map_err(map_protected_error)
}

async fn get_platform_handle<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
) -> Result<Json<PlatformHandleResponse>, ApiError> {
    let (read, now) = state.read_for_authorized_now()?;
    read.platform_handle(token.expose_to_service(), now)
        .map(|result| Json(PlatformHandleResponse { result }))
        .map_err(map_protected_error)
}

async fn submit_evidence_record<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<ratahq_service::EvidenceRecordRequest>,
) -> Result<Json<EvidenceRecordResponse>, ApiError> {
    let latest = state.reads.clone();
    let prepared = {
        let (read, now) = state.read_for_authorized_now()?;
        read.prepare_evidence_record(
            token.expose_to_service(),
            &idempotency_key.into_inner(),
            request,
            now,
        )
        .map_err(map_protected_error)?
    };
    state
        .run_evidence_write(admission, async move {
            prepared
                .submit(latest)
                .await
                .map(|result| {
                    telemetry::metrics().record_evidence_intake(
                        telemetry::EvidenceIntakeKind::Record,
                        result.outcome.into(),
                    );
                    Json(EvidenceRecordResponse { result })
                })
                .map_err(map_protected_error)
        })
        .await
}

async fn submit_evidence_transition<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<ratahq_service::EvidenceTransitionRequest>,
) -> Result<Json<EvidenceTransitionResponse>, ApiError> {
    let latest = state.reads.clone();
    let prepared = {
        let (read, now) = state.read_for_authorized_now()?;
        read.prepare_evidence_transition(
            token.expose_to_service(),
            &idempotency_key.into_inner(),
            request,
            now,
        )
        .map_err(map_protected_error)?
    };
    state
        .run_evidence_write(admission, async move {
            prepared
                .submit(latest)
                .await
                .map(|result| {
                    telemetry::metrics().record_evidence_intake(
                        telemetry::EvidenceIntakeKind::Transition,
                        result.outcome.into(),
                    );
                    Json(EvidenceTransitionResponse { result })
                })
                .map_err(map_protected_error)
        })
        .await
}

async fn get_passport_projection<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(subject): ApiPath<String>,
    ApiQuery(query): ApiQuery<PassportProjectionQuery>,
) -> Result<Response, ApiError> {
    let mut profile = ratahq_telemetry::Timing::api("passport-handler");
    // Only authorized reads take a page slot, and they hold it through serialization so the
    // `MAX_CONCURRENT_PASSPORT_READS` arithmetic covers every in-process copy of the page.
    // A clone follows blocking computation through cancellation of this handler.
    // When every slot stays busy for the whole wait, the refusal says when to retry.
    let (prepared, page_slot) = state
        .in_turn(
            &state.passport_reads,
            Some(state.lock_wait),
            &admission,
            &token,
            query.into_request(subject),
            ReadAuthority::prepare_passport_read,
        )
        .await?;

    profile.mark("page-slot");
    let fetched = prepared.fetch_with_guard(page_slot.clone());

    let fetched = profile.observer().observe("passport-fetch", fetched);
    let fetched = fetched.await;

    profile.mark("fetch");
    // A snapshot from this instance's in-flight commit waits for that commit's publication
    // (never for the writer's service mutex). Terminal supervision abandons the wait: the
    // fetched result and its registration are dropped, and the read is fenced.
    let catch_up_now = state.trusted_unix_now()?;
    let fetched = tokio::select! {
        biased;
        () = state.mutations.terminated() => return Err(ApiError::DependencyUnavailable),
        fetched = state.reads.catch_up_passport_read(fetched, catch_up_now) => fetched,
    };

    profile.mark("catch-up");
    let projection = {
        let (read, now) = state.read_for_authorized_now()?;
        read.finalize_shared_passport_read(fetched, now)
            .map_err(map_protected_error)?
    };

    profile.mark("finalize");
    let bytes = projection
        .json_bytes()
        .map_err(|_| ApiError::DependencyUnavailable)?;
    let response = (
        [(header::CONTENT_TYPE, "application/json")],
        Bytes::from_owner(bytes),
    )
        .into_response();

    profile.mark("serialize");
    Ok(response)
}

async fn register_owner_presentation_grant<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    owner_grant: OwnerPresentationGrantId,
    StrictJson(request): StrictJson<RegisterOwnerPresentationGrantRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                let command = request.into_command(
                    idempotency_key.into_inner(),
                    owner_grant.into_inner(),
                    now,
                );
                service
                    .register_owner_presentation_grant(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

/// The path segment is the binding coordinate for the lifecycle routes. Validate it under
/// the same opaque-grant grammar the register header enforces so a malformed id is refused
/// at the edge with the same 400 profile.
fn validate_path_grant_id(grant_id: &str) -> Result<(), ApiError> {
    ratahq_service::validate_idempotency_key(grant_id).map_err(|_| ApiError::MalformedRequest {
        reason: "grant id must be 22..128 URL-safe opaque characters".to_owned(),
    })
}

/// The presented Owner-Presentation-Grant-Id header, when present on a lifecycle route,
/// must name the same grant as the path: a divergence is a malformed request, not a
/// silently preferred coordinate.
fn bind_header_grant_id(header: OwnerPresentationGrantId, path: &str) -> Result<(), ApiError> {
    if header.into_inner() != path {
        return Err(ApiError::MalformedRequest {
            reason: "Owner-Presentation-Grant-Id header must match the path grant id".to_owned(),
        });
    }
    Ok(())
}

async fn inspect_owner_presentation_grant<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath(grant_id): ApiPath<String>,
    ApiQuery(query): ApiQuery<OwnerPresentationGrantInspectQuery>,
) -> Result<Json<ratahq_service::OwnerPresentationGrantStatus>, ApiError> {
    validate_path_grant_id(&grant_id)?;
    let (read, now) = state.read_for_authorized_now()?;
    read.inspect_owner_presentation_grant(token.expose_to_service(), &grant_id, &query.subject, now)
        .map(Json)
        .map_err(map_protected_error)
}

async fn withdraw_owner_presentation_grant<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    owner_grant: Option<OwnerPresentationGrantId>,
    ApiPath(grant_id): ApiPath<String>,
    StrictJson(request): StrictJson<WithdrawOwnerPresentationGrantRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    validate_path_grant_id(&grant_id)?;
    if let Some(header) = owner_grant {
        bind_header_grant_id(header, &grant_id)?;
    }
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                let command = request.into_command(idempotency_key.into_inner(), grant_id, now);
                service
                    .withdraw_owner_presentation_grant(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn supersede_owner_presentation_grant<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    owner_grant: Option<OwnerPresentationGrantId>,
    ApiPath(grant_id): ApiPath<String>,
    StrictJson(request): StrictJson<SupersedeOwnerPresentationGrantRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    validate_path_grant_id(&grant_id)?;
    if let Some(header) = owner_grant {
        bind_header_grant_id(header, &grant_id)?;
    }
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                let command = request.into_command(idempotency_key.into_inner(), grant_id, now);
                service
                    .supersede_owner_presentation_grant(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn narrow_owner_presentation_grant<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    owner_grant: Option<OwnerPresentationGrantId>,
    ApiPath(grant_id): ApiPath<String>,
    StrictJson(request): StrictJson<NarrowOwnerPresentationGrantRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    validate_path_grant_id(&grant_id)?;
    if let Some(header) = owner_grant {
        bind_header_grant_id(header, &grant_id)?;
    }
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                let command = request.into_command(idempotency_key.into_inner(), grant_id, now);
                service
                    .narrow_owner_presentation_grant(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

/// A served reliability-derivation request. The body names only the evidence key, the trial
/// declarations, and the requested mapping hops: the parameter set, context digests, cutoff,
/// ledger keys, and governor all come from governed configuration — the request can never
/// select an authority.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReliabilityDerivationApiRequest {
    pub key: ratahq_service::ReliabilityKey,
    pub declarations: Vec<ratahq_service::TrialEligibilityDeclaration>,
    #[serde(default)]
    pub mapping_hops: usize,
}

async fn derive_passport_reliability<S: Store + Clone>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    StrictJson(request): StrictJson<ReliabilityDerivationApiRequest>,
) -> Result<Json<ratahq_service::ReliabilitySnapshot>, ApiError> {
    let serving = ratahq_service::ReliabilityDerivationServingRequest {
        key: request.key,
        declarations: request.declarations,
        mapping_hops: request.mapping_hops,
    };
    let (prepared, _turn) = state
        .in_turn(
            &state.trust_reads,
            None,
            &admission,
            &token,
            serving,
            ReadAuthority::prepare_passport_reliability_derivation,
        )
        .await?;
    let fetched = prepared.fetch().await;
    let (read, now) = state.read_for_authorized_now()?;
    read.finalize_passport_reliability_authorization(fetched, now)
        .map(Json)
        .map_err(map_protected_error)
}

/// A served room-moderation request. The caller supplies the governor-signed grouping and
/// the projection input only; the room declaration and moderation policy are catalog-owned,
/// and the grouping must name the authorized workload's own tenant, application, and room.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomModerationProjectionApiRequest {
    pub room_id: ratahq_service::RoomId,
    pub grouping: ratahq_service::RoomInfluenceGrouping,
    pub input: ratahq_service::RoomModerationProjectionInput,
}

async fn project_passport_room_moderation<S: Store + Clone>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    StrictJson(request): StrictJson<RoomModerationProjectionApiRequest>,
) -> Result<Json<ratahq_service::RoomModerationProjection>, ApiError> {
    let serving = ratahq_service::RoomModerationServingRequest {
        room_id: request.room_id,
        grouping: request.grouping,
        input: request.input,
    };
    let (prepared, _turn) = state
        .in_turn(
            &state.trust_reads,
            None,
            &admission,
            &token,
            serving,
            ReadAuthority::prepare_room_moderation_projection,
        )
        .await?;
    let fetched = prepared.fetch().await;
    let (read, now) = state.read_for_authorized_now()?;
    read.finalize_room_moderation_authorization(fetched, now)
        .map(Json)
        .map_err(map_protected_error)
}

/// `{ "result": answer }`: one live trust opinion for the target in one context, from the
/// community or a viewer's point of view, under the configured trust release or the built-in
/// defaults.
#[derive(Debug, Serialize)]
pub struct TrustOpinionResponse {
    pub result: ratahq_service::TrustOpinionAnswer,
}

async fn get_trust_opinion<S: Store + Clone>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    StrictJson(request): StrictJson<ratahq_service::TrustOpinionRequest>,
) -> Result<Json<TrustOpinionResponse>, ApiError> {
    let view = request.view.into();
    let result = evaluate_trust_opinion(&state, &admission, &token, request).await;
    let outcome = match &result {
        Ok(answer) if answer.abstentions.is_empty() => {
            Some(telemetry::TrustOpinionOutcome::Computed)
        }
        Ok(_) => Some(telemetry::TrustOpinionOutcome::Abstained),
        Err(error) if error.status_and_code().0.is_client_error() => {
            Some(telemetry::TrustOpinionOutcome::Refused)
        }
        Err(_) => None,
    };
    if let Some(outcome) = outcome {
        telemetry::metrics().record_trust_opinion(view, outcome);
    }
    result.map(|result| Json(TrustOpinionResponse { result }))
}

async fn evaluate_trust_opinion<S: Store + Clone>(
    state: &ConsumerAppState<S>,
    admission: &Admission,
    token: &BearerToken,
    request: ratahq_service::TrustOpinionRequest,
) -> Result<ratahq_service::TrustOpinionAnswer, ApiError> {
    let (prepared, _turn) = state
        .in_turn(
            &state.trust_reads,
            None,
            admission,
            token,
            request,
            ReadAuthority::prepare_trust_opinion,
        )
        .await?;
    let fetched = prepared.fetch().await;
    let (read, now) = state.read_for_authorized_now()?;
    read.finalize_trust_opinion(fetched, now)
        .map_err(map_protected_error)
}

async fn get_dispute_state<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath(claim_id): ApiPath<String>,
) -> Result<Json<ratahq_service::DisputeState>, ApiError> {
    let prepared = {
        let (read, now) = state.read_for_authorized_now()?;
        read.prepare_dispute_state_read(token.expose_to_service(), &claim_id, now)
            .map_err(map_protected_error)?
    };
    let fetched = prepared.fetch().await;
    let (read, now) = state.read_for_authorized_now()?;
    read.finalize_dispute_state_read(fetched, now)
        .map(Json)
        .map_err(map_protected_error)
}

async fn get_management_dispute_state<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath((application_id, claim_id)): ApiPath<(String, String)>,
) -> Result<Json<ratahq_service::DisputeState>, ApiError> {
    let prepared = {
        let (read, now) = state.read_for_authorized_now()?;
        read.prepare_management_dispute_state_read(
            token.expose_to_service(),
            &application_id,
            &claim_id,
            now,
        )
        .map_err(map_protected_error)?
    };
    let fetched = prepared.fetch().await;
    let (read, now) = state.read_for_authorized_now()?;
    read.finalize_dispute_state_read(fetched, now)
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

async fn manage_application_lifecycle<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(application_id): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<crate::dto::ApplicationLifecycleRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_command(idempotency_key.into_inner(), application_id);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .manage_application_lifecycle(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn open_identity_resolution_case<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(subject): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<OpenResolutionCaseRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_command(idempotency_key.into_inner(), subject);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .open_identity_resolution_case(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn close_identity_resolution_case<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath((subject, case)): ApiPath<(String, String)>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<IdentityAdjudicationRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_close_command(idempotency_key.into_inner(), subject, case);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .close_identity_resolution_case(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn canonicalize_identity_person<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(subject): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<IdentityAdjudicationRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_canonicalize_command(idempotency_key.into_inner(), subject);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .canonicalize_identity_person(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn complete_identity_recovery<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(subject): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<IdentityAdjudicationRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_complete_recovery_command(idempotency_key.into_inner(), subject);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .complete_identity_recovery(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn compromise_identity_person<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(subject): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<IdentityAdjudicationRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_compromise_command(idempotency_key.into_inner(), subject);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .compromise_identity_person(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn propose_identity_merge<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<ProposeMergeRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_command(idempotency_key.into_inner());
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .propose_identity_merge(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn propose_identity_split<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<ProposeSplitRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_command(idempotency_key.into_inner());
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .propose_identity_split(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn decide_identity_proposal<S: Store + 'static>(
    state: &ConsumerAppState<S>,
    admission: Admission,
    token: BearerToken,
    command: ratahq_service::DecideProposalCommand,
) -> Result<CanonicalOperationResponse, ApiError> {
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                match command.decision {
                    ratahq_service::ProposalDecision::Approve => service
                        .approve_identity_proposal(token, command, now)
                        .await
                        .map(CanonicalOperationResponse::from),
                    ratahq_service::ProposalDecision::Withdraw => service
                        .withdraw_identity_proposal(token, command, now)
                        .await
                        .map(CanonicalOperationResponse::from),
                    ratahq_service::ProposalDecision::Refuse => service
                        .refuse_identity_proposal(token, command, now)
                        .await
                        .map(CanonicalOperationResponse::from),
                }
                .map_err(map_protected_error)
            })
        })
        .await
}

macro_rules! identity_proposal_routes {
    ($kind:literal, $get:ident, $approve:ident, $withdraw:ident, $refuse:ident) => {
        identity_proposal_routes!($kind, $get, $withdraw, $refuse);

        async fn $approve<S: Store + 'static>(
            State(state): State<ConsumerAppState<S>>,
            axum::Extension(admission): axum::Extension<Admission>,
            token: BearerToken,
            ApiPath(proposal_id): ApiPath<String>,
            idempotency_key: IdempotencyKey,
            StrictJson(request): StrictJson<ProposalDecisionRequest>,
        ) -> Result<CanonicalOperationResponse, ApiError> {
            let command = request.into_decision_command(
                idempotency_key.into_inner(),
                $kind,
                proposal_id,
                ratahq_service::ProposalDecision::Approve,
            );
            decide_identity_proposal(&state, admission, token, command).await
        }
    };
    ($kind:literal, $get:ident, $withdraw:ident, $refuse:ident) => {
        async fn $get<S: Store>(
            State(state): State<ConsumerAppState<S>>,
            token: BearerToken,
            ApiPath(proposal_id): ApiPath<String>,
        ) -> Result<Json<ratahq_service::IdentityProposalView>, ApiError> {
            let (read, now) = state.read_for_authorized_now()?;
            read.identity_proposal(token.expose_to_service(), $kind, &proposal_id, now)
                .map(Json)
                .map_err(map_protected_error)
        }

        async fn $withdraw<S: Store + 'static>(
            State(state): State<ConsumerAppState<S>>,
            axum::Extension(admission): axum::Extension<Admission>,
            token: BearerToken,
            ApiPath(proposal_id): ApiPath<String>,
            idempotency_key: IdempotencyKey,
            StrictJson(request): StrictJson<ProposalDecisionRequest>,
        ) -> Result<CanonicalOperationResponse, ApiError> {
            let command = request.into_decision_command(
                idempotency_key.into_inner(),
                $kind,
                proposal_id,
                ratahq_service::ProposalDecision::Withdraw,
            );
            decide_identity_proposal(&state, admission, token, command).await
        }

        async fn $refuse<S: Store + 'static>(
            State(state): State<ConsumerAppState<S>>,
            axum::Extension(admission): axum::Extension<Admission>,
            token: BearerToken,
            ApiPath(proposal_id): ApiPath<String>,
            idempotency_key: IdempotencyKey,
            StrictJson(request): StrictJson<ProposalDecisionRequest>,
        ) -> Result<CanonicalOperationResponse, ApiError> {
            let command = request.into_decision_command(
                idempotency_key.into_inner(),
                $kind,
                proposal_id,
                ratahq_service::ProposalDecision::Refuse,
            );
            decide_identity_proposal(&state, admission, token, command).await
        }
    };
}

identity_proposal_routes!(
    "merge",
    get_identity_merge_proposal,
    approve_identity_merge_proposal,
    withdraw_identity_merge_proposal,
    refuse_identity_merge_proposal
);
identity_proposal_routes!(
    "split",
    get_identity_split_proposal,
    approve_identity_split_proposal,
    withdraw_identity_split_proposal,
    refuse_identity_split_proposal
);
// Approving a return needs what the person gave the approver: `account_returns::approve`.
identity_proposal_routes!(
    "return",
    get_identity_return_proposal,
    withdraw_identity_return_proposal,
    refuse_identity_return_proposal
);

async fn register_provider_route<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(application): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<RegisterProviderRouteRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_command(idempotency_key.into_inner(), application);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .register_provider_route(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn rotate_provider_route_keys<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath((application, route)): ApiPath<(String, String)>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<RotateProviderRouteKeysRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_command(idempotency_key.into_inner(), application, route);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .rotate_provider_route_keys(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn withdraw_provider_route<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath((application, route)): ApiPath<(String, String)>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<WithdrawProviderRouteRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    let command = request.into_command(idempotency_key.into_inner(), application, route);
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .withdraw_provider_route(token, command, now)
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn get_provider_route<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath((application, route)): ApiPath<(String, String)>,
) -> Result<Json<ratahq_service::ProviderRouteView>, ApiError> {
    let (read, now) = state.read_for_authorized_now()?;
    read.provider_route_view(token.expose_to_service(), &application, &route, now)
        .map(Json)
        .map_err(map_protected_error)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnrolMemberRequest {
    account_ref: ratahq_identity::domain::ApplicationUserId,
}

async fn enrol_member<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<EnrolMemberRequest>,
) -> Result<CanonicalOperationResponse, ApiError> {
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                service
                    .enrol_member(
                        token.expose_to_service(),
                        ratahq_service::EnrolMemberCommand {
                            idempotency_key: idempotency_key.into_inner(),
                            account_ref: request.account_ref.to_string(),
                            created_at_unix_seconds: now,
                        },
                        now,
                    )
                    .await
                    .map(CanonicalOperationResponse::from)
                    .map_err(map_protected_error)
            })
        })
        .await
}

async fn get_membership<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath(handle): ApiPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (read, now) = state.read_for_authorized_now()?;
    read.membership(token.expose_to_service(), &handle, now)
        .map(|result| Json(serde_json::json!({ "result": result })))
        .map_err(map_protected_error)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct IssueInvitationRequest {
    created_at_unix_seconds: u64,
}

async fn issue_membership_invitation<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    axum::Extension(admission): axum::Extension<Admission>,
    token: BearerToken,
    ApiPath(handle): ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<IssueInvitationRequest>,
) -> Result<Response, ApiError> {
    let command = ratahq_service::IssueInvitationCommand {
        idempotency_key: idempotency_key.into_inner(),
        created_at_unix_seconds: request.created_at_unix_seconds,
        membership_handle: handle,
    };
    let (view, invitation) = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                let _admission = admission;
                let token = token.expose_to_service();
                service
                    .issue_membership_invitation(token, command, now)
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    let mut result: serde_json::Value =
        serde_json::from_slice(&view.result_bytes).map_err(|_| ApiError::DependencyUnavailable)?;
    // Shown once: only the response to the issuing request carries the secret. An exact
    // replay returns the durable result, which never held it.
    if let (Some(invitation), Some(object)) = (invitation, result.as_object_mut()) {
        object.insert(
            "invitation".to_owned(),
            serde_json::Value::String(invitation),
        );
    }
    Ok(Json(serde_json::json!({ "result": result })).into_response())
}

async fn get_identity_person_state<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath(subject): ApiPath<String>,
) -> Result<Json<ratahq_service::IdentityPersonState>, ApiError> {
    let (read, now) = state.read_for_authorized_now()?;
    read.identity_person_state(token.expose_to_service(), &subject, now)
        .map(Json)
        .map_err(map_protected_error)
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

async fn consumer_business_history<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    StrictJson(request): StrictJson<BusinessHistoryRequest>,
) -> Result<Json<BusinessHistoryResponse>, ApiError> {
    let filters = request.clone();
    let (request, cursor_binding) = history_request(request, &state.history_cursor_mac)?;
    let prepared = {
        let (read, now) = state.read_for_authorized_now()?;
        read.prepare_consumer_business_history(token.expose_to_service(), request, now)
            .map_err(map_protected_error)?
    };
    let fetched = prepared.fetch().await;
    let page = {
        let (read, now) = state.read_for_authorized_now()?;
        read.finalize_business_history_read(fetched, now)
            .map_err(map_protected_error)?
    };
    if let Some((cursor_scope_digest, cursor_retention_before)) = cursor_binding {
        validate_history_cursor_binding(&cursor_scope_digest, cursor_retention_before, &page)?;
    }
    let response_filters = HistoryFilters {
        limit: filters.limit,
        kind: filters.kind,
        state: filters.state.as_deref(),
        from_unix_seconds: filters.from_unix_seconds,
        to_unix_seconds: filters.to_unix_seconds,
        identifier: filters.identifier.as_deref(),
    };
    history_response(page, &state.history_cursor_mac, &response_filters)
}

async fn issue_registration_status_challenge<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    StrictJson(request): StrictJson<RegistrationStatusChallengeRequest>,
) -> Result<Json<RegistrationStatusChallengeResponse>, ApiError> {
    if !state.mutations_healthy()
        || state
            .mutations
            .closed
            .load(std::sync::atomic::Ordering::Acquire)
    {
        return Err(ApiError::DependencyUnavailable);
    }
    let _capacity = Arc::clone(&state.status_challenges)
        .try_acquire_owned()
        .map_err(|_| ApiError::TypedRefusal {
            status: StatusCode::TOO_MANY_REQUESTS,
            code: "registration-status-capacity-exhausted",
            detail: "status challenge capacity is exhausted".to_owned(),
        })?;
    let now = state.trusted_unix_now()?;
    state
        .registration_status
        .issue_challenge(
            &request.application_id,
            &request.key_id,
            request.verifying_key,
            now,
        )
        .await
        .map(Json)
        .map_err(map_protected_error)
}

async fn check_registration_status<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    StrictJson(request): StrictJson<RegistrationStatusRequest>,
) -> Result<Json<RegistrationStatusResponse>, ApiError> {
    if !state.mutations_healthy()
        || state
            .mutations
            .closed
            .load(std::sync::atomic::Ordering::Acquire)
    {
        return Err(ApiError::DependencyUnavailable);
    }
    // Unauthenticated status checks share the same bounded slot pool as challenge
    // issuance so public traffic cannot queue unbounded store work.
    let _capacity = Arc::clone(&state.status_challenges)
        .try_acquire_owned()
        .map_err(|_| ApiError::TypedRefusal {
            status: StatusCode::TOO_MANY_REQUESTS,
            code: "registration-status-capacity-exhausted",
            detail: "status challenge capacity is exhausted".to_owned(),
        })?;
    let now = state.trusted_unix_now()?;
    state
        .registration_status
        .check_status(&request.challenge_id, &request.proof, now)
        .await
        .map_err(map_protected_error)?
        .ok_or_else(registration_status_not_found)
        .map(Json)
}

fn registration_status_not_found() -> ApiError {
    ApiError::TypedRefusal {
        status: StatusCode::NOT_FOUND,
        code: "registration-status-not-found",
        detail: "registration status is unavailable in this authority context".to_owned(),
    }
}

async fn consumer_business_history_detail<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    StrictJson(request): StrictJson<BusinessHistoryDetailRequest>,
) -> Result<Json<BusinessHistoryDetailResponse>, ApiError> {
    validate_history_event_id(&request.event_id)?;
    let prepared = {
        let (read, now) = state.read_for_authorized_now()?;
        read.prepare_consumer_business_history_detail(
            token.expose_to_service(),
            &request.event_id,
            now,
        )
        .map_err(map_protected_error)?
    };
    let fetched = prepared.fetch().await;
    let event = {
        let (read, now) = state.read_for_authorized_now()?;
        read.finalize_business_history_detail_read(fetched, now)
            .map_err(map_protected_error)?
            .ok_or_else(history_not_found)?
    };
    Ok(Json(BusinessHistoryDetailResponse {
        detail: event.summary.clone(),
        event,
    }))
}

async fn management_business_history<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    RawQuery(raw_query): RawQuery,
    ApiQuery(query): ApiQuery<ManagementHistoryQuery>,
) -> Result<Json<BusinessHistoryResponse>, ApiError> {
    ratahq_contract::validate_management_history_query(raw_query.as_deref().unwrap_or_default())
        .map_err(|_| ApiError::MalformedRequest {
            reason: "management history query is invalid".to_owned(),
        })?;
    let filters = query.clone();
    let (request, cursor_binding) = management_history_request(query, &state.history_cursor_mac)?;
    let prepared = {
        let (read, now) = state.read_for_authorized_now()?;
        read.prepare_management_business_history(token.expose_to_service(), request, now)
            .map_err(map_protected_error)?
    };
    let fetched = prepared.fetch().await;
    let page = {
        let (read, now) = state.read_for_authorized_now()?;
        read.finalize_business_history_read(fetched, now)
            .map_err(map_protected_error)?
    };
    if let Some((cursor_scope_digest, cursor_retention_before)) = cursor_binding {
        validate_history_cursor_binding(&cursor_scope_digest, cursor_retention_before, &page)?;
    }
    let response_filters = HistoryFilters {
        limit: filters.limit,
        kind: filters.kind,
        state: filters.state.as_deref(),
        from_unix_seconds: filters.from_unix_seconds,
        to_unix_seconds: filters.to_unix_seconds,
        identifier: filters.identifier.as_deref(),
    };
    history_response(page, &state.history_cursor_mac, &response_filters)
}

async fn management_business_history_detail<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath(event_id): ApiPath<String>,
) -> Result<Json<BusinessHistoryDetailResponse>, ApiError> {
    validate_history_event_id(&event_id)?;
    let prepared = {
        let (read, now) = state.read_for_authorized_now()?;
        read.prepare_management_business_history_detail(token.expose_to_service(), &event_id, now)
            .map_err(map_protected_error)?
    };
    let fetched = prepared.fetch().await;
    let event = {
        let (read, now) = state.read_for_authorized_now()?;
        read.finalize_business_history_detail_read(fetched, now)
            .map_err(map_protected_error)?
            .ok_or_else(history_not_found)?
    };
    Ok(Json(BusinessHistoryDetailResponse {
        detail: event.summary.clone(),
        event,
    }))
}

async fn management_clients<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
) -> Result<Json<ClientInventoryResponse>, ApiError> {
    let (read, now) = state.read_for_authorized_now()?;
    let inventory = read
        .management_client_inventory(token.expose_to_service(), now)
        .map_err(map_protected_error)?;
    Ok(Json(ClientInventoryResponse {
        clients: inventory.clients,
        observed_at_unix_seconds: now,
    }))
}

fn validate_history_event_id(event_id: &str) -> Result<(), ApiError> {
    if !ratahq_contract::valid_history_event_id(event_id) {
        return Err(ApiError::MalformedRequest {
            reason: "event_id is invalid".to_owned(),
        });
    }
    Ok(())
}

fn history_not_found() -> ApiError {
    ApiError::TypedRefusal {
        status: StatusCode::NOT_FOUND,
        code: "history-event-not-found",
        detail: "history event is unavailable in this authority context".to_owned(),
    }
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
    let (read, now) = state.read_for_authorized_now()?;
    read.registration_requests(token.expose_to_service(), status, now)
        .await
        .map(Json)
        .map_err(map_protected_error)
}

async fn get_registration_request<S: Store>(
    State(state): State<ConsumerAppState<S>>,
    token: BearerToken,
    ApiPath(request_id): ApiPath<String>,
) -> Result<Json<ratahq_service::RegistrationRequestView>, ApiError> {
    let (read, now) = state.read_for_authorized_now()?;
    read.registration_request(token.expose_to_service(), &request_id, now)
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
        let (read, now) = state.read_for_authorized_now()?;
        read.prepare_consumer_operation_read::<T>(
            token.expose_to_service(),
            operation_id,
            required_scope,
            now,
        )
        .map_err(map_protected_error)?
    };
    let fetched = prepared.fetch().await;
    let (read, now) = state.read_for_authorized_now()?;
    read.finalize_consumer_operation_read(fetched, now)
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
        error @ ServiceError::ConsumerRefused {
            code: "registration-capacity-exhausted",
            ..
        } => map_protected_error(error),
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
        ServiceError::ClientAuth(reason @ ClientAuthError::OwnerGrantCapacity) => {
            map_protected_client_error(reason)
        }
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
            | ClientAuthError::TokenExpired
            | ClientAuthError::ContextMismatch
            | ClientAuthError::InsufficientScope
            | ClientAuthError::OnboardingClosed
            | ClientAuthError::OperationStale
            | ClientAuthError::OwnerGrantStale
            | ClientAuthError::LifecycleStale
            | ClientAuthError::LifecycleEpochExhausted,
        ) => ApiError::TypedRefusal {
            status: StatusCode::UNAUTHORIZED,
            code: "invalid-client",
            detail: "client authentication refused".to_owned(),
        },
        ServiceError::ConsumerRefused { .. }
        | ServiceError::GenesisRequired
        | ServiceError::GenesisApprovalMissing
        | ServiceError::GenesisApprovalMismatch
        | ServiceError::GenesisCapabilityMismatch
        | ServiceError::GenesisPublicationRevisionMismatch { .. }
        | ServiceError::GenesisDispositionChanged
        | ServiceError::Identity(_)
        | ServiceError::Tenancy(_) => ApiError::TypedRefusal {
            status: StatusCode::UNAUTHORIZED,
            code: "invalid-client",
            detail: "client authentication refused".to_owned(),
        },
        ServiceError::CustodyRefused { .. }
        | ServiceError::StartRefused { .. }
        | ServiceError::RemovalsRefused { .. }
        | ServiceError::AuthorityRowsRefused { .. }
        | ServiceError::StateBindingInvalid { .. } => ApiError::DependencyUnavailable,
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
        | ServiceError::StartRefused { .. }
        | ServiceError::RemovalsRefused { .. }
        | ServiceError::AuthorityRowsRefused { .. } => ApiError::DependencyUnavailable,
        ServiceError::PersistenceRetryable { .. } => ApiError::DependencyRetryable,
        // The listed identity refusals carry their registered code; every other identity
        // error stays the opaque `request-refused`. The detail is fixed text: identity error
        // messages can name canonical identifiers, which never reach a problem body.
        ServiceError::Identity(error) => {
            match ratahq_service::identity_problem_code(&error)
                .and_then(|code| consumer_problem_status(code).map(|status| (code, status)))
            {
                Some((code, status)) => ApiError::TypedRefusal {
                    status,
                    code,
                    detail: "identity request refused".to_owned(),
                },
                None => ApiError::TypedRefusal {
                    status: StatusCode::UNPROCESSABLE_ENTITY,
                    code: "request-refused",
                    detail: "request refused".to_owned(),
                },
            }
        }
        ServiceError::CustodyRefused { .. } | ServiceError::StateBindingInvalid { .. } => {
            ApiError::DependencyUnavailable
        }
        ServiceError::GenesisRequired
        | ServiceError::GenesisApprovalMissing
        | ServiceError::GenesisApprovalMismatch
        | ServiceError::GenesisCapabilityMismatch
        | ServiceError::GenesisPublicationRevisionMismatch { .. }
        | ServiceError::GenesisDispositionChanged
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
        | ClientAuthError::TokenExpired
        | ClientAuthError::UnknownClient
        | ClientAuthError::ClientDisabled => ApiError::InvalidAccessToken,
        ClientAuthError::ContextMismatch => operation_not_found(),
        ClientAuthError::OwnerGrantCapacity => ApiError::TypedRefusal {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            code: "owner-presentation-capacity",
            detail: "the owner-presentation grant partition is full".to_owned(),
        },
        ClientAuthError::OwnerGrantStale => ApiError::TypedRefusal {
            status: StatusCode::CONFLICT,
            code: "owner-presentation-revision",
            detail: "the consent revision the request expects is no longer current".to_owned(),
        },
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
    #![allow(clippy::expect_used)]

    use super::*;

    #[tokio::test]
    async fn history_cursor_mac_is_stable_across_service_restarts_and_router_adapters() {
        let first = crate::test_support::initialized_service_at(1_700_000_000).await;
        let second = crate::test_support::initialized_service_at(1_700_000_001).await;
        let first_mac = first.consumer_history_cursor_mac();
        let second_mac = second.consumer_history_cursor_mac();
        assert_eq!(
            first_mac.tag(b"history-test"),
            second_mac.tag(b"history-test")
        );

        let first_state = ConsumerAppState::for_test(
            first,
            crate::test_support::PUBLIC_ISSUER,
            std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1_700_000_000)),
            SERVICE_LOCK_WAIT,
        )
        .expect("first adapter");
        let second_state = ConsumerAppState::for_test(
            second,
            crate::test_support::PUBLIC_ISSUER,
            std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1_700_000_001)),
            SERVICE_LOCK_WAIT,
        )
        .expect("second adapter");
        assert_eq!(
            first_state.history_cursor_mac.tag(b"adapter-test"),
            second_state.history_cursor_mac.tag(b"adapter-test")
        );

        let scope = ratahq_store::HistoryScope::Tenant {
            tenant_id: "tenant-http-management".to_owned(),
        };
        let cursor = encode_history_cursor(
            Some(2),
            3,
            1_600_000_000,
            &scope,
            &first_state.history_cursor_mac,
            &HistoryFilters {
                limit: Some(DEFAULT_HISTORY_LIMIT),
                ..HistoryFilters::default()
            },
        )
        .expect("cursor encoding")
        .expect("cursor boundary");
        assert_eq!(
            decode_history_cursor(
                Some(&cursor),
                &second_state.history_cursor_mac,
                &HistoryFilters {
                    limit: Some(DEFAULT_HISTORY_LIMIT),
                    ..HistoryFilters::default()
                },
            )
            .expect("cursor remains valid after restart")
            .0,
            Some(2)
        );
    }

    #[test]
    fn history_cursor_accepts_natural_retention_advance_but_not_rollback() {
        let scope = ratahq_store::HistoryScope::Tenant {
            tenant_id: "tenant-http-management".to_owned(),
        };
        let page_at_mint = BusinessHistoryPageView {
            events: Vec::new(),
            next_cursor_position: Some(2),
            upper_revision: 3,
            retention_before_unix_seconds: 1_700_000_000,
            scope: scope.clone(),
        };
        let page_one_second_later = BusinessHistoryPageView {
            retention_before_unix_seconds: 1_700_000_001,
            ..page_at_mint.clone()
        };
        let scope_digest = history_scope_digest(&scope).expect("scope digest");

        validate_history_cursor_binding(
            &scope_digest,
            page_at_mint.retention_before_unix_seconds,
            &page_one_second_later,
        )
        .expect("the current retention cutoff may advance between pages");

        let page_with_older_cutoff = BusinessHistoryPageView {
            retention_before_unix_seconds: 1_699_999_999,
            ..page_at_mint
        };
        assert!(matches!(
            validate_history_cursor_binding(&scope_digest, 1_700_000_000, &page_with_older_cutoff,),
            Err(ApiError::MalformedRequest { .. })
        ));
    }

    fn assert_client_mapping(
        reason: ClientAuthError,
        token: (StatusCode, &'static str),
        protected: (StatusCode, &'static str),
    ) {
        assert_eq!(
            map_token_error(ServiceError::ClientAuth(reason.clone())).status_and_code(),
            token,
            "token mapping for {}",
            reason.code()
        );
        assert_eq!(
            map_protected_error(ServiceError::ClientAuth(reason.clone())).status_and_code(),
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
                map_token_error(ServiceError::ClientAuth(reason)).status_and_code(),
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
        for reason in [ClientAuthError::InvalidToken, ClientAuthError::TokenExpired] {
            assert_eq!(
                map_protected_error(ServiceError::ClientAuth(reason)).status_and_code(),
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
            code: "membership-not-admitted",
            detail: "specific safe detail".to_owned(),
        });
        assert_eq!(
            exact.status_and_code(),
            (StatusCode::UNPROCESSABLE_ENTITY, "membership-not-admitted")
        );
        let unknown = map_protected_error(ServiceError::ConsumerRefused {
            code: "future-unreviewed-code",
            detail: "must not become public".to_owned(),
        });
        assert_eq!(
            unknown.status_and_code(),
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
            ServiceError::StateBindingInvalid {
                detail: "x".to_owned(),
            },
        ] {
            assert_eq!(
                map_protected_error(error).status_and_code(),
                (StatusCode::SERVICE_UNAVAILABLE, "dependency-unavailable")
            );
        }
        for error in [
            ServiceError::GenesisRequired,
            ServiceError::GenesisApprovalMissing,
            ServiceError::GenesisApprovalMismatch,
            ServiceError::GenesisCapabilityMismatch,
            ServiceError::GenesisDispositionChanged,
        ] {
            assert_eq!(
                map_protected_error(error).status_and_code(),
                (StatusCode::UNPROCESSABLE_ENTITY, "request-refused")
            );
        }
    }

    #[test]
    fn sealed_capacity_refusal_is_typed_and_retryable_on_both_surfaces() {
        for map in [map_token_error, map_protected_error] {
            let error = map(ServiceError::ConsumerRefused {
                code: "registration-capacity-exhausted",
                detail: "capacity exhausted before commit".to_owned(),
            });
            assert_eq!(
                error.status_and_code(),
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "registration-capacity-exhausted"
                )
            );
            let response = error.into_response();
            assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(
                response
                    .headers()
                    .get(axum::http::header::RETRY_AFTER)
                    .and_then(|value| value.to_str().ok()),
                Some(crate::error::RETRY_AFTER_SECONDS)
            );
        }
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
                mapped.status_and_code(),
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

    #[tokio::test]
    async fn history_cursor_is_opaque_and_filter_bound() {
        let mac = crate::test_support::initialized_service_at(1_700_000_000)
            .await
            .consumer_history_cursor_mac();
        let scope = ratahq_store::HistoryScope::Workload {
            client_id: "client-test".to_owned(),
            application_id: "application-test".to_owned(),
            tenant_id: "tenant-test".to_owned(),
        };
        let filters = HistoryFilters {
            limit: Some(50),
            kind: Some(ratahq_store::BusinessEventKind::ClaimSubmitted),
            state: Some("active"),
            from_unix_seconds: Some(10),
            to_unix_seconds: Some(20),
            identifier: Some("claim-7"),
        };
        let cursor = encode_history_cursor(Some(7), 11, 1_700_000_000, &scope, &mac, &filters)
            .expect("cursor encoding")
            .expect("next page cursor");
        assert!(!cursor.contains("claim-7"));
        assert_eq!(
            decode_history_cursor(Some(&cursor), &mac, &filters,).expect("matching filters"),
            (
                Some(7),
                Some(11),
                Some(history_scope_digest(&scope).expect("scope digest")),
                Some(1_700_000_000),
            )
        );
        assert!(matches!(
            decode_history_cursor(
                Some(&cursor),
                &mac,
                &HistoryFilters {
                    state: Some("disputed"),
                    ..filters
                },
            ),
            Err(ApiError::MalformedRequest { .. })
        ));
        let mut forged = serde_json::from_slice::<serde_json::Value>(
            &URL_SAFE_NO_PAD.decode(&cursor).expect("cursor bytes"),
        )
        .expect("cursor object");
        forged["position"] = serde_json::json!(8);
        let forged = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&forged).expect("cursor json"));
        assert!(matches!(
            decode_history_cursor(Some(&forged), &mac, &filters,),
            Err(ApiError::MalformedRequest { .. })
        ));
        let mut stale = serde_json::from_slice::<serde_json::Value>(
            &URL_SAFE_NO_PAD.decode(&cursor).expect("cursor bytes"),
        )
        .expect("cursor object");
        stale["retention_before_unix_seconds"] = serde_json::json!(1_700_000_001);
        let stale = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&stale).expect("cursor json"));
        assert!(matches!(
            decode_history_cursor(Some(&stale), &mac, &filters,),
            Err(ApiError::MalformedRequest { .. })
        ));
        let decoded = decode_history_cursor(Some(&cursor), &mac, &filters).expect("decode cursor");
        let other_scope = ratahq_store::HistoryScope::Workload {
            client_id: "client-other".to_owned(),
            application_id: "application-other".to_owned(),
            tenant_id: "tenant-other".to_owned(),
        };
        assert_ne!(
            decoded.2,
            Some(history_scope_digest(&other_scope).expect("other scope digest"))
        );
    }

    #[tokio::test]
    async fn history_response_never_emits_a_cursor_without_a_page_boundary() {
        let page = BusinessHistoryPageView {
            events: Vec::new(),
            next_cursor_position: None,
            upper_revision: 0,
            retention_before_unix_seconds: 1_700_000_000,
            scope: ratahq_store::HistoryScope::Tenant {
                tenant_id: "tenant-test".to_owned(),
            },
        };
        let Json(response) = history_response(
            page,
            &crate::test_support::initialized_service_at(1_700_000_000)
                .await
                .consumer_history_cursor_mac(),
            &HistoryFilters::default(),
        )
        .expect("empty history response");
        assert_eq!(response.next_cursor, None);
        assert!(!response.has_more);
    }
}
