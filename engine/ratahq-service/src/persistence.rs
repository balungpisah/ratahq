//! The async boundary: a synchronous service, a durable store, and the seam between them.
//!
//! [`crate::service::RataHqService`] is synchronous on purpose. Every decision it makes is
//! deterministic and reproducible from its inputs, which is what lets the tests falsify a guard
//! by breaking it. [`ratahq_store::Store`] is async, because a network-backed adapter has to be.
//!
//! [`PersistedService`] is the only place those two meet. It owns the service, owns the store,
//! and turns "a command took effect in memory" into "a command is durable" — or refuses.
//!
//! # The write ordering, and what it costs
//!
//! A command is staged synchronously: it runs against tracked copy-on-write working copies of
//! the components it touches, live memory returns to the pre-command state, the command's
//! change set is taken from the working copies against the live components, and the integrity
//! state stages the rows and the signed head (R8 phase 5, module `authority_rows`). Only then
//! is the commit written. The ordering has one honest consequence and one hazard, and both are
//! stated rather than designed around:
//!
//! - **A crash between the two loses the command.** On restart the service reloads the last
//!   durable head and rows, which do not contain it. The change is gone, not half-applied.
//!   `Ok` is returned only after the write succeeds, so no caller is ever told a lost command
//!   succeeded: a crash in this window means the caller was told nothing at all, because the
//!   process is dead. That is the safe direction to fail.
//!
//! - **A reported write failure is not proof the write failed.** A timeout, or a failure after
//!   the backend committed, is indistinguishable from a real failure *in the error alone*. So
//!   the error is not trusted on its own: on failure the store is read back and its head is
//!   compared to the staged head bytes. If the store holds them, the write committed and the
//!   command returns `Ok` — refusing there would tell a caller that a durable change had
//!   failed. This is possible because the head is deterministic for a given state and revision:
//!   the exact bytes that were meant to land can be compared to the bytes that are there.
//!
//! - **What remains genuinely unresolvable is narrower than "dual writes are ambiguous".** If
//!   the read-back *itself* fails, nothing here can tell whether the change landed, and
//!   [`ServiceError::PersistenceUnobservable`] says exactly that: the refusal proves nothing.
//!   Only a restart, which reloads whatever is actually durable, settles it. A single
//!   acknowledgement over an unreliable link can always be wrong about commit; that is not
//!   fixable by ordering two operations, and it is not claimed to be.
//!
//! - **Poisoning is the last resort, not the first response.** The write is retried
//!   ([`MAX_WRITE_ATTEMPTS`], safe because the commit is fenced by the revision and carries the
//!   identical head and rows, with one writer) and the store is observed between attempts. A
//!   write that is PROVEN absent — the store reported [`StoreError::NotCommitted`] (it failed
//!   before its commit was sent), or exact readback still shows the pre-command revision after
//!   every attempt — does not poison: the staged commit was never installed, live memory is the
//!   pre-command state, and the caller receives the retryable
//!   [`ServiceError::PersistenceRetryable`]. Only an outcome this instance cannot decide
//!   (readback unavailable after an ambiguous failure), a divergent durable state, or
//!   cancellation while a store future is pending, poisons.
//!
//! - **Refusal and cancellation expose only the prior complete state.** Staging backs up the
//!   pre-command component of each touched component and swaps it back before any await. The
//!   working components and the integrity advance are installed only after durable
//!   acknowledgement or exact head readback; cancellation while a store future is pending
//!   leaves the wrapper poisoned and the live service at the pre-command state.
//!
//! Ordinary reads clone the last acknowledged, installed [`ReadAuthority`] without taking the
//! owning service mutex. Publication follows installation and revision/checkpoint updates;
//! prepare and finalize independently load authority, and finalize reauthorizes before release.
//! `Committing` serves the prior durable publication, while shared poison refuses. The one wait
//! is narrow: a Passport snapshot whose revision is exactly the in-flight commit's sealed target
//! waits for that generation to publish or settle ([`ReadAuthorityHandle::catch_up_passport_read`])
//! and is then finalized against freshly loaded authority; other revisions ahead of publication
//! refuse. A short publication `RwLock`, a per-generation settlement `Mutex` and
//! derivation-cache synchronization remain; this is not a claim that reads are
//! synchronization-free. Writes and token exchanges retain their serialized owner.
//!
//! # What is durable, and what is not
//!
//! The signed authority head (the service snapshot row) is the sole durable revision authority;
//! the authority rows it seals are the persisted authority. Contribution claims and lifecycle
//! events are append-only rows, atomically published with the head and witnessed by its
//! length/head chain scalars. Startup compares the current stored chain head and sequence with
//! that witness in O(1); it does not replay historical bytes. Queries verify returned row digests, and
//! a full audit read verifies the historical chain. No contribution index is retained in memory.
//! Typed genesis publishes revision 1. Without a snapshot or contribution rows, startup requires
//! genesis.
//! Operation receipts in the store are the sole idempotency authority. A prepared command reads
//! its canonical operation key before staging any mutation; an exact retry returns the original
//! bytes without a write or a new revision. No per-operation ledger is serialized into the seal.
//!
//! # What this module does NOT establish
//!
//! - **The single writer is an assumption, not an invariant.** `&mut self` serializes commits
//!   within one [`PersistedService`] value, and that is the whole of the guarantee. It is a
//!   property of Rust exclusivity on one in-process value, not something the database upholds.
//!   The complete-state write is fenced by a revision compare-and-set, so a second writer
//!   against the same operator row — a second process, a replica, an overlapping restart, or an
//!   operations tool that also writes — is refused with a conflict rather than discarding the
//!   other's state. The fence detects the collision; it does not decide which writer should
//!   have existed, and a direct SQL writer that does not advance the revision defeats it. The stack
//!   around this is concurrent (pooled connections, async I/O, SERIALIZABLE retries on the
//!   journal); the fence does not govern direct SQL writers.
//! - **The head covers authority, not the contribution ledger, on every change.** Each command
//!   writes only its changed authority rows, its new contribution rows and a constant-size chain
//!   witness in the head. Token rows sit outside the set digest (each is MACed and checked
//!   against the digest-covered registrations); assertion-replay rows are inside it. Subject
//!   participation epochs are derived from the first admitted claim row in each subject scope.
//! - **No external commit oracle.** Exact head readback resolves outcomes the configured store
//!   can observe, including a retry conflict after a lost acknowledgement. If both write and
//!   observation are unavailable, the instance still poisons and only restart settles truth;
//!   "poisoned" therefore does not by itself prove either committed or absent.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};

use ratahq_store::{
    AtomicServiceOperationOutcome, AuthorityCommit, AuthoritySnapshotLimits, AuthoritySnapshotRead,
    ContributionChainHead, ContributionRecordKind, EntityWrite, OperationCommit, OperationRecord,
    SealedServiceSnapshot, SnapshotRevision, Store, StoreError, TokenRow,
};
use ratahq_tenancy::{
    GenesisOwnerReceipt, GenesisPlanDigest, GenesisPublicationRevision, GenesisRegistryPlan,
    GenesisRegistryRequest,
    domain::{AttemptId, UnixSeconds},
};

pub mod evidence;
pub mod registration_status;
mod removals;
pub mod returns;
pub mod subject;
pub mod trust;

/// How many times a durable write is attempted before the service gives up.
///
/// Retrying is safe because the commit is fenced by the revision and carries the same head and
/// rows, and there is one writer: a repeat is byte-identical, not a second version.
pub const MAX_WRITE_ATTEMPTS: usize = 3;

/// The Passport publication-interval refusal: a fetched snapshot outside prepare..published.
fn passport_interval_refusal() -> ServiceError {
    ServiceError::DurableStateUnreadable {
        detail: "Passport snapshot is outside the authorized publication interval".to_owned(),
    }
}

fn business_history_query(
    request: BusinessHistoryRequest,
    scope: ratahq_store::HistoryScope,
    retention_before_unix_seconds: u64,
) -> Result<ratahq_store::BusinessHistoryQuery, ServiceError> {
    let query = ratahq_store::BusinessHistoryQuery {
        scope,
        cursor_position: request.cursor_position,
        upper_revision: request.upper_revision,
        limit: request
            .limit
            .unwrap_or(ratahq_store::DEFAULT_BUSINESS_HISTORY_PAGE),
        kind: request.kind,
        state: request.state,
        from_unix_seconds: request.from_unix_seconds,
        to_unix_seconds: request.to_unix_seconds,
        identifier: request.identifier,
        retention_before_unix_seconds,
    };
    ratahq_store::check_business_history_query(&query).map_err(|error| {
        ServiceError::ConsumerRefused {
            code: "history-query-invalid",
            detail: error.to_string(),
        }
    })?;
    Ok(query)
}

use crate::{
    consumer::{
        ApplicationLifecycleCommand, ApplicationLifecycleResult, BusinessHistoryPageView,
        BusinessHistoryRequest, ClientInventoryRow, ClientInventoryView, ClientLifecycleCommand,
        ClientLifecycleResult, LifecycleEventResult, LifecycleEventRows,
        ManagementOnboardingCommand, OnboardingResult, OperationView, PreparedConsumerOperation,
        RegistrationDecisionCommand, RegistrationDecisionResult, RegistrationFilingCommand,
        RegistrationFilingResult, RegistrationRequestListView, RegistrationRequestView,
        SubmitLifecycleEventCommand, SubmitTypedClaimCommand, TypedClaimResult, TypedClaimRows,
        contribution_key,
    },
    error::ServiceError,
    service::{LocalGenesisApproval, RataHqService, ReadCore, ServiceConfig},
};

/// Stable, secret-free evidence that the exact genesis plan reached durable registry state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DurableGenesisReceipt {
    owner: GenesisOwnerReceipt,
    publication_revision: SnapshotRevision,
}

impl DurableGenesisReceipt {
    pub fn owner(&self) -> &GenesisOwnerReceipt {
        &self.owner
    }

    /// The revision that first published genesis, not the registry's current later revision.
    pub fn publication_revision(&self) -> SnapshotRevision {
        self.publication_revision
    }
}

/// An invocation-local authorization to stage exactly one attempt and complete plan.
///
/// This type is deliberately private and has no `Clone`, `Debug`, or serde implementation. It
/// is minted and consumed synchronously before persistence begins, so it cannot cross an await
/// or appear in a snapshot, receipt, or caller-visible value.
struct GenesisCapability {
    attempt: AttemptId,
    plan_digest: GenesisPlanDigest,
}

impl GenesisCapability {
    fn issue(attempt: AttemptId, plan_digest: GenesisPlanDigest) -> Self {
        Self {
            attempt,
            plan_digest,
        }
    }

    fn consume(
        self,
        attempted: &AttemptId,
        plan_digest: &GenesisPlanDigest,
    ) -> Result<(), ServiceError> {
        if &self.attempt != attempted || &self.plan_digest != plan_digest {
            return Err(ServiceError::GenesisCapabilityMismatch);
        }
        Ok(())
    }
}

/// A service whose registry is written through to a durable store.
pub struct PersistedService<S: Store> {
    service: RataHqService,
    store: Arc<S>,
    operator: ratahq_engine::OperatorPrincipal,
    /// The revision this service last saw. `None` until it has read or written one, which is
    /// also what fences its first write against a row appearing underneath it.
    revision: Option<SnapshotRevision>,
    /// The authority rows' integrity state at `revision` (R8 phase 5): the running set sum and
    /// count, the witness index and the signed head. It advances with every installed commit
    /// and with nothing else; start-up builds it from a verified load.
    authority: crate::authority_rows::AuthorityState,
    /// The configured handle-derivation key, which the oracle's identity loader needs.
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    handle_key: ratahq_identity::domain::HandleDerivationKey,
    /// Exact local operator intent fixed before this persisted service was started.
    genesis_approval: Option<LocalGenesisApproval>,
    health: PersistenceHealth,
    reads: ReadAuthorityHandle<S>,
    evidence: Arc<crate::evidence_intake::EvidenceIntake<S>>,
    /// Where departures and erasures are listed apart from the backups, once
    /// [`Self::settle_removals`] ran.
    removals: Option<Arc<crate::removals::RemovalsList>>,
    /// Listed closings of access that wait for a listed split to be repeated.
    waiting_closures: Arc<removals::WaitingClosures>,
}

/// Immutable authority from the last acknowledged, installed durable snapshot.
///
/// An in-flight `Committing` operation serves this publication without waiting for the
/// writer. The one exception is a fetched Passport snapshot whose revision is exactly this
/// instance's in-flight commit target: [`ReadAuthorityHandle::catch_up_passport_read`] waits
/// for that commit generation's publication or terminal settlement before finalization.
/// Poisoned persistence still refuses; health is shared with the owning service.
/// Preparing and finalizing a read must independently load the latest publication.
pub struct ReadAuthority<S: Store> {
    core: ReadCore,
    store: Arc<S>,
    operator: ratahq_engine::OperatorPrincipal,
    revision: Option<SnapshotRevision>,
    health: PersistenceHealth,
    projection_fetches: Arc<ProjectionFetchCoalescer>,
    evidence: Arc<crate::evidence_intake::EvidenceIntake<S>>,
}

/// The publication, exact selection, rendered subject and decode eligibility one flight covers.
/// Reads prepared under different authorities never share a fetch, so a follower can only
/// receive a page at least as fresh as the authority it prepared against.
#[derive(Clone, Eq, Hash, PartialEq)]
struct ProjectionFetchKey {
    revision: SnapshotRevision,
    query: ratahq_store::ContributionProjectionQuery,
    subject: String,
    decode_authorized: bool,
}

/// A finalized immutable projection and its lazily encoded JSON representation.
/// The encoding lives only as long as this shared result; new fetches never reuse it.
/// Each caller receives this handle only after its own final authorization checks.
#[derive(Debug)]
pub struct SharedPassportProjection {
    projection: crate::consumer::PassportProjection,
    json: std::sync::OnceLock<Result<Arc<[u8]>, serde_json::Error>>,
}

impl SharedPassportProjection {
    fn new(projection: crate::consumer::PassportProjection) -> Arc<Self> {
        Arc::new(Self {
            projection,
            json: std::sync::OnceLock::new(),
        })
    }

    /// Encode once for readers of this exact result, with no cross-flight response cache.
    pub fn json_bytes(&self) -> Result<Arc<[u8]>, &serde_json::Error> {
        self.json
            .get_or_init(|| serde_json::to_vec(&self.projection).map(Arc::from))
            .as_ref()
            .map(Arc::clone)
    }
}

impl std::ops::Deref for SharedPassportProjection {
    type Target = crate::consumer::PassportProjection;

    fn deref(&self) -> &Self::Target {
        &self.projection
    }
}

struct SharedProjectionPage {
    page: ratahq_store::ContributionProjectionPage,
    projection: Option<Result<Arc<SharedPassportProjection>, ServiceError>>,
}

// Keep pure page work off the I/O workers, with bounded process-wide concurrency.
static PASSPORT_COMPUTE_SLOTS: std::sync::LazyLock<Arc<tokio::sync::Semaphore>> =
    std::sync::LazyLock::new(|| {
        let workers =
            std::thread::available_parallelism().map_or(1, |cpus| (cpus.get() / 2).clamp(1, 4));
        Arc::new(tokio::sync::Semaphore::new(workers))
    });

/// Trust graph builds and views, kept off the passport projection's slots so a burst of trust
/// reads cannot starve projections (and the reverse). Two, because one graph build at the
/// design's measured scale takes seconds and about 1.5 GB (`docs/plans/2026-11-10-platform-
/// trust-api.md` §6): two bound the peak at about 3 GB while a view still runs beside a build.
/// Reliability derivations and room projections take the same slots.
/// A trust read also opens its tenant's cut while holding one of these slots.
pub(crate) const TRUST_COMPUTE_PERMITS: usize = 2;

static TRUST_COMPUTE_SLOTS: std::sync::LazyLock<Arc<tokio::sync::Semaphore>> =
    std::sync::LazyLock::new(|| Arc::new(tokio::sync::Semaphore::new(TRUST_COMPUTE_PERMITS)));

async fn compute_passport<T: Send + 'static>(
    guard: Option<Arc<dyn Send + Sync>>,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, StoreError> {
    let permit = admit(&PASSPORT_COMPUTE_SLOTS, "passport").await?;
    compute_with(permit, guard, work).await
}

/// One slot of the trust compute pool.
async fn trust_admission() -> Result<tokio::sync::OwnedSemaphorePermit, StoreError> {
    admit(&TRUST_COMPUTE_SLOTS, "trust").await
}

fn compute_refused(error: StoreError) -> ServiceError {
    ServiceError::DurableStateUnreadable {
        detail: error.to_string(),
    }
}

/// Trust work — opinions, reliability derivations and room projections — on the blocking pool
/// under one trust compute slot.
async fn compute_trust<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, StoreError> {
    let permit = trust_admission().await?;
    compute_with(permit, None, work).await
}

async fn admit(
    slots: &Arc<tokio::sync::Semaphore>,
    pool: &str,
) -> Result<tokio::sync::OwnedSemaphorePermit, StoreError> {
    Arc::clone(slots)
        .acquire_owned()
        .await
        .map_err(|_| StoreError::Backend {
            reason: format!("{pool} compute admission closed"),
        })
}

async fn compute_with<T: Send + 'static>(
    permit: tokio::sync::OwnedSemaphorePermit,
    guard: Option<Arc<dyn Send + Sync>>,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, StoreError> {
    tokio::task::spawn_blocking(move || {
        // Blocking work may finish after its awaiting caller is cancelled. Keep both
        // its compute slot and the caller's page-admission guard until its data is gone.
        let _permit = permit;
        let output = work();
        // A cancelled awaiter can leave the completed output briefly in its join
        // handle. Keep admission in that output, and drop data before the guard.
        (output, guard)
    })
    .await
    .map(|(output, _guard)| output)
    .map_err(|_| StoreError::Backend {
        reason: "passport compute task failed".to_owned(),
    })
}

type ProjectionFetchOutcome = Result<Arc<SharedProjectionPage>, StoreError>;
type SharedProjectionFetch = Arc<tokio::sync::watch::Receiver<Option<ProjectionFetchOutcome>>>;

/// Single-flight table scoped to one published authority. Current waiters share a
/// terminal success or failure; completed attempts are never cached for new callers.
#[derive(Default)]
struct ProjectionFetchCoalescer {
    inflight:
        std::sync::Mutex<std::collections::HashMap<ProjectionFetchKey, SharedProjectionFetch>>,
}

impl ProjectionFetchCoalescer {
    fn lock(
        &self,
    ) -> std::sync::MutexGuard<
        '_,
        std::collections::HashMap<ProjectionFetchKey, SharedProjectionFetch>,
    > {
        self.inflight
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Owns the one store attempt. Dropping it removes the entry and closes the channel,
/// so cancellation/panic fails existing waiters rather than restarting their fetches.
struct ProjectionFetchLeader<'a> {
    coalescer: &'a ProjectionFetchCoalescer,
    key: ProjectionFetchKey,
    receiver: SharedProjectionFetch,
    sender: tokio::sync::watch::Sender<Option<ProjectionFetchOutcome>>,
}

impl Drop for ProjectionFetchLeader<'_> {
    fn drop(&mut self) {
        let mut inflight = self.coalescer.lock();
        if inflight
            .get(&self.key)
            .is_some_and(|current| Arc::ptr_eq(current, &self.receiver))
        {
            inflight.remove(&self.key);
        }
    }
}

/// Cloneable loader for this instance's latest durable read authority.
///
/// The publication lock is held only while cloning or replacing one Arc, registering a commit
/// generation, or capturing that generation's settlement. It never crosses an await.
pub struct ReadAuthorityHandle<S: Store> {
    current: Arc<std::sync::RwLock<ReadPublication<S>>>,
}

/// The latest published authority, coherent with the single writer's unresolved commit.
struct ReadPublication<S: Store> {
    authority: Arc<ReadAuthority<S>>,
    /// Monotonic count of local commit windows ever opened; zero before the first.
    generation: u64,
    committing: Option<CommitPublication>,
}

/// The sealed revision one unresolved local commit generation will publish if acknowledged.
struct CommitPublication {
    generation: u64,
    target: SnapshotRevision,
    /// Allocated only when a fetched read is ahead of publication and must wait.
    settlement: Option<Arc<CommitSettlement>>,
}

/// How one commit generation left its unresolved window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CommitOutcome {
    /// The generation's exact target revision was installed and published.
    Published,
    /// The generation ended (error, no-op, cancellation or panic) without publishing its target.
    Unpublished,
}

/// Immutable terminal outcome of one commit generation plus its live waiters.
struct CommitSettlement {
    state: std::sync::Mutex<SettlementState>,
}

struct SettlementState {
    outcome: Option<CommitOutcome>,
    waiters: Vec<Option<std::task::Waker>>,
}

impl CommitSettlement {
    fn new() -> Self {
        Self {
            state: std::sync::Mutex::new(SettlementState {
                outcome: None,
                waiters: Vec::new(),
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, SettlementState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Record the first terminal outcome, then wake every registered waiter outside the lock.
    fn settle(&self, outcome: CommitOutcome) {
        let waiters = {
            let mut state = self.lock();
            if state.outcome.is_some() {
                return;
            }
            state.outcome = Some(outcome);
            std::mem::take(&mut state.waiters)
        };
        for waker in waiters.into_iter().flatten() {
            waker.wake();
        }
    }

    #[cfg(test)]
    fn live_waiters(&self) -> usize {
        self.lock().waiters.iter().flatten().count()
    }

    #[cfg(test)]
    fn waiter_slots(&self) -> usize {
        self.lock().waiters.len()
    }
}

/// Waits for one captured commit generation. Dropping it unregisters its waker.
struct SettlementWait {
    settlement: Arc<CommitSettlement>,
    slot: Option<usize>,
}

impl SettlementWait {
    fn new(settlement: Arc<CommitSettlement>) -> Self {
        Self {
            settlement,
            slot: None,
        }
    }
}

impl Future for SettlementWait {
    type Output = CommitOutcome;

    fn poll(
        self: std::pin::Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<CommitOutcome> {
        let this = self.get_mut();
        {
            let state = this.settlement.lock();
            if let Some(outcome) = state.outcome {
                // Settlement took every slot; this index no longer names one.
                this.slot = None;
                return std::task::Poll::Ready(outcome);
            }
            if let Some(Some(registered)) = this.slot.and_then(|slot| state.waiters.get(slot))
                && registered.will_wake(context.waker())
            {
                return std::task::Poll::Pending;
            }
        }
        // Clone outside the lock, then recheck terminal state before inserting.
        let waker = context.waker().clone();
        let (displaced, unused, result) = {
            let mut state = this.settlement.lock();
            if let Some(outcome) = state.outcome {
                this.slot = None;
                (None, Some(waker), std::task::Poll::Ready(outcome))
            } else {
                let displaced = match this.slot {
                    Some(slot) => state
                        .waiters
                        .get_mut(slot)
                        .and_then(|entry| entry.replace(waker)),
                    None => {
                        if let Some(slot) = state.waiters.iter().position(Option::is_none) {
                            state.waiters[slot] = Some(waker);
                            this.slot = Some(slot);
                        } else {
                            this.slot = Some(state.waiters.len());
                            state.waiters.push(Some(waker));
                        }
                        None
                    }
                };
                (displaced, None, std::task::Poll::Pending)
            }
        };
        drop(displaced);
        drop(unused);
        result
    }
}

impl Drop for SettlementWait {
    fn drop(&mut self) {
        let Some(slot) = self.slot.take() else {
            return;
        };
        let removed = {
            let mut state = self.settlement.lock();
            if state.outcome.is_some() {
                None
            } else {
                let removed = state.waiters.get_mut(slot).and_then(Option::take);
                while matches!(state.waiters.last(), Some(None)) {
                    state.waiters.pop();
                }
                removed
            }
        };
        drop(removed);
    }
}

impl<S: Store> Clone for ReadAuthorityHandle<S> {
    fn clone(&self) -> Self {
        Self {
            current: Arc::clone(&self.current),
        }
    }
}

impl<S: Store> std::fmt::Debug for ReadAuthority<S> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ReadAuthority")
            .field("operator", &self.operator)
            .field("revision", &self.revision)
            .field("health", &self.health.status())
            .finish_non_exhaustive()
    }
}

impl<S: Store> std::fmt::Debug for ReadAuthorityHandle<S> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ReadAuthorityHandle")
            .finish_non_exhaustive()
    }
}

impl<S: Store> ReadAuthorityHandle<S> {
    fn new(authority: Arc<ReadAuthority<S>>) -> Self {
        Self {
            current: Arc::new(std::sync::RwLock::new(ReadPublication {
                authority,
                generation: 0,
                committing: None,
            })),
        }
    }

    fn publication(&self) -> std::sync::RwLockReadGuard<'_, ReadPublication<S>> {
        self.current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn publication_mut(&self) -> std::sync::RwLockWriteGuard<'_, ReadPublication<S>> {
        self.current
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Clone the latest publication without acquiring the owning service mutex.
    pub fn read_authority(&self) -> Arc<ReadAuthority<S>> {
        Arc::clone(&self.publication().authority)
    }

    /// Hold a fetched Passport result until the local commit that produced its snapshot has
    /// published or settled, without repeating the fetch.
    ///
    /// A fetched revision already covered by committed authority returns immediately. One that
    /// is exactly this instance's in-flight commit target is preauthorized against the
    /// committed authority at `now`, then waits for that captured generation only. Any other
    /// revision ahead of publication — external, unexplained, or a target whose generation
    /// ended unpublished — is latched as the publication-interval refusal, so a later
    /// publication cannot legalize it. Fetch errors, missing or pre-prepare revisions and
    /// foreign results never wait. The result stays opaque: callers must still finalize it
    /// against independently reloaded authority with a freshly sampled trusted time.
    pub async fn catch_up_passport_read(
        &self,
        mut fetched: FetchedPassportRead<S>,
        now: u64,
    ) -> FetchedPassportRead<S> {
        if fetched.catch_up_refusal.is_some() {
            return fetched;
        }
        let observed = match &fetched.outcome {
            Ok(PassportFetchPage {
                revision: Some(observed),
                ..
            }) if fetched.prepared.revision <= *observed => *observed,
            _ => return fetched,
        };
        let covered = |publication: &ReadPublication<S>| {
            publication
                .authority
                .revision
                .is_some_and(|current| observed <= current)
        };
        {
            let publication = self.publication();
            if !publication
                .authority
                .owns_prepared_passport(&fetched.prepared)
                || covered(&publication)
            {
                return fetched;
            }
        }
        let captured = {
            let mut publication = self.publication_mut();
            if !publication
                .authority
                .owns_prepared_passport(&fetched.prepared)
                || covered(&publication)
            {
                return fetched;
            }
            let publication = &mut *publication;
            match &mut publication.committing {
                Some(commit) if commit.target == observed => Some((
                    Arc::clone(&publication.authority),
                    Arc::clone(
                        commit
                            .settlement
                            .get_or_insert_with(|| Arc::new(CommitSettlement::new())),
                    ),
                )),
                _ => None,
            }
        };
        let Some((authority, settlement)) = captured else {
            fetched.catch_up_refusal = Some(passport_interval_refusal());
            return fetched;
        };
        if let Err(refusal) = authority.authorize_fetched_passport_read(&fetched, now) {
            fetched.catch_up_refusal = Some(refusal);
            return fetched;
        }
        drop(authority);
        if SettlementWait::new(settlement).await == CommitOutcome::Unpublished {
            fetched.catch_up_refusal = Some(passport_interval_refusal());
        }
        fetched
    }

    /// Open one local commit generation targeting `target`; see [`InFlightCommit`].
    fn register_commit(
        &self,
        target: SnapshotRevision,
    ) -> Result<(u64, Option<Arc<CommitSettlement>>), ServiceError> {
        let mut publication = self.publication_mut();
        let generation = publication.generation.checked_add(1).ok_or_else(|| {
            ServiceError::PersistenceFailed {
                detail: "local publication generation exhausted".to_owned(),
            }
        })?;
        publication.generation = generation;
        // The single writer settles each generation before opening the next; an overlapping
        // registration would be a defect, so its waiters are released unpublished.
        let displaced = publication
            .committing
            .replace(CommitPublication {
                generation,
                target,
                settlement: None,
            })
            .and_then(|commit| commit.settlement);
        Ok((generation, displaced))
    }

    /// Close `generation` if it is still the active one, recording whether its target published.
    fn settle_commit(&self, generation: u64, target: SnapshotRevision) {
        let settlement = {
            let mut publication = self.publication_mut();
            if publication
                .committing
                .as_ref()
                .is_none_or(|commit| commit.generation != generation)
            {
                return;
            }
            let outcome = if publication.authority.revision == Some(target) {
                CommitOutcome::Published
            } else {
                CommitOutcome::Unpublished
            };
            publication
                .committing
                .take()
                .and_then(|commit| commit.settlement)
                .map(|settlement| (settlement, outcome))
        };
        if let Some((settlement, outcome)) = settlement {
            settlement.settle(outcome);
        }
    }

    pub async fn consumer_business_history(
        &self,
        presented_token: &str,
        request: BusinessHistoryRequest,
        now: u64,
    ) -> Result<BusinessHistoryPageView, ServiceError> {
        let prepared = self.read_authority().prepare_consumer_business_history(
            presented_token,
            request,
            now,
        )?;
        let fetched = prepared.fetch().await;
        self.read_authority()
            .finalize_business_history_read(fetched, now)
    }

    pub async fn consumer_business_history_detail(
        &self,
        presented_token: &str,
        event_id: &str,
        now: u64,
    ) -> Result<Option<ratahq_store::BusinessHistoryEvent>, ServiceError> {
        let prepared = self
            .read_authority()
            .prepare_consumer_business_history_detail(presented_token, event_id, now)?;
        let fetched = prepared.fetch().await;
        self.read_authority()
            .finalize_business_history_detail_read(fetched, now)
    }

    pub async fn management_business_history(
        &self,
        presented_token: &str,
        request: BusinessHistoryRequest,
        now: u64,
    ) -> Result<BusinessHistoryPageView, ServiceError> {
        let prepared = self.read_authority().prepare_management_business_history(
            presented_token,
            request,
            now,
        )?;
        let fetched = prepared.fetch().await;
        self.read_authority()
            .finalize_business_history_read(fetched, now)
    }

    pub async fn management_business_history_detail(
        &self,
        presented_token: &str,
        event_id: &str,
        now: u64,
    ) -> Result<Option<ratahq_store::BusinessHistoryEvent>, ServiceError> {
        let prepared = self
            .read_authority()
            .prepare_management_business_history_detail(presented_token, event_id, now)?;
        let fetched = prepared.fetch().await;
        self.read_authority()
            .finalize_business_history_detail_read(fetched, now)
    }

    /// Authorize the workload, then fetch its immutable receipt by opaque id. Missing receipts,
    /// receipts owned by another workload, and receipts of another operation kind are
    /// indistinguishable to the caller. Prepare and finalize independently load the latest durable publication.
    pub async fn get_consumer_operation<T: crate::consumer::ConsumerOperationResult>(
        &self,
        presented_token: &str,
        operation_id: &str,
        required_scope: &str,
        now: u64,
    ) -> Result<Option<crate::consumer::OperationView<T>>, ServiceError> {
        let prepared = self.read_authority().prepare_consumer_operation_read::<T>(
            presented_token,
            operation_id,
            required_scope,
            now,
        )?;
        let fetched = prepared.fetch().await;
        self.read_authority()
            .finalize_consumer_operation_read(fetched, now)
    }

    /// Authenticated projection using fresh publications before and after the fetch. A
    /// snapshot produced by this instance's in-flight commit waits for that commit's
    /// publication ([`Self::catch_up_passport_read`]). The trusted clock is sampled before the
    /// fetch, for catch-up, and again after any wait for finalization.
    pub async fn owner_presented_passport_projection(
        &self,
        presented_token: &str,
        request: crate::consumer::OwnerPresentedProjectionRequest,
        trusted_now: impl Fn() -> u64,
    ) -> Result<crate::consumer::PassportProjection, ServiceError> {
        let prepared =
            self.read_authority()
                .prepare_passport_read(presented_token, request, trusted_now())?;
        let fetched = prepared.fetch().await;
        let fetched = self.catch_up_passport_read(fetched, trusted_now()).await;
        self.read_authority()
            .finalize_passport_read(fetched, trusted_now())
    }

    /// Authenticated dispute state from the latest digest-verified claim row, with fresh authorization before and after the fetch.
    pub async fn contribution_dispute_state(
        &self,
        presented_token: &str,
        claim_id: &str,
        now: u64,
    ) -> Result<crate::consumer::DisputeState, ServiceError> {
        let prepared =
            self.read_authority()
                .prepare_dispute_state_read(presented_token, claim_id, now)?;
        let fetched = prepared.fetch().await;
        self.read_authority()
            .finalize_dispute_state_read(fetched, now)
    }
}

impl<S: Store> ReadAuthority<S> {
    /// Durable revision installed before this authority was published; absent before genesis.
    pub fn revision(&self) -> Option<SnapshotRevision> {
        self.revision
    }

    fn ensure_not_poisoned(&self) -> Result<(), ServiceError> {
        if self.health.status() == PersistenceStatus::Poisoned {
            return Err(ServiceError::Poisoned);
        }
        Ok(())
    }

    /// Refuse a token request early, against the last published authority. Success authorizes
    /// nothing: [`PersistedService::exchange_client_assertion`] repeats every check.
    pub fn preverify_client_assertion(
        &self,
        request: crate::client_auth::ClientAssertionRequest<'_>,
        now: u64,
    ) -> Result<(), ServiceError> {
        self.ensure_not_poisoned()?;
        self.core.preverify_client_assertion(request, now)
    }

    /// The client a live access token belongs to, whatever its scopes, against the last published
    /// authority. It grants no operation: every operation authorizes the token for its own scope.
    pub fn token_client(&self, presented_token: &str, now: u64) -> Result<String, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core.token_client(presented_token, now)
    }

    pub async fn registration_request(
        &self,
        presented_token: &str,
        request_id: &str,
        now: u64,
    ) -> Result<RegistrationRequestView, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core
            .registration_request_view(presented_token, request_id, now)
    }

    pub async fn registration_requests(
        &self,
        presented_token: &str,
        status: &str,
        now: u64,
    ) -> Result<RegistrationRequestListView, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core
            .registration_request_views(presented_token, status, now)
    }

    /// Read one membership in the authenticated workload's own application.  Unknown,
    /// foreign and platform handles intentionally collapse to `membership-not-admitted`.
    pub fn membership(
        &self,
        presented_token: &str,
        handle: &str,
        now: u64,
    ) -> Result<crate::consumer::MembershipView, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core.membership_view(presented_token, handle, now)
    }

    /// One dual-control proposal, for identity adjudicators only.
    pub fn identity_proposal(
        &self,
        presented_token: &str,
        kind: &str,
        proposal_id: &str,
        now: u64,
    ) -> Result<crate::consumer::IdentityProposalView, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core
            .identity_proposal_view(presented_token, kind, proposal_id, now)
    }

    /// One provider route of an application the caller's tenant owns.
    pub fn provider_route_view(
        &self,
        presented_token: &str,
        application: &str,
        route: &str,
        now: u64,
    ) -> Result<crate::consumer::ProviderRouteView, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core
            .provider_route_view(presented_token, application, route, now)
    }

    /// One canonical person's identity state, for the identity adjudicator only.
    pub fn identity_person_state(
        &self,
        presented_token: &str,
        subject: &str,
        now: u64,
    ) -> Result<crate::consumer::IdentityPersonState, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core
            .identity_person_state(presented_token, subject, now)
    }

    pub fn prepare_consumer_business_history(
        &self,
        presented_token: &str,
        request: BusinessHistoryRequest,
        now: u64,
    ) -> Result<PreparedHistoryRead<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let workload =
            self.core
                .authorize(presented_token, crate::consumer::SUBMISSION_SCOPE, now)?;
        let scope = ratahq_store::HistoryScope::Workload {
            client_id: workload.client_id.clone(),
            application_id: workload.application_id.clone(),
            tenant_id: workload.tenant_id.clone(),
        };
        let query = business_history_query(
            request,
            scope.clone(),
            now.saturating_sub(self.core.history_retention_seconds()),
        )?;
        Ok(PreparedHistoryRead {
            store: Arc::clone(&self.store),
            operator: self.operator.clone(),
            presented_token: presented_token.to_owned(),
            required_scope: crate::consumer::SUBMISSION_SCOPE,
            workload,
            scope,
            query,
        })
    }

    pub fn prepare_consumer_business_history_detail(
        &self,
        presented_token: &str,
        event_id: &str,
        now: u64,
    ) -> Result<PreparedHistoryDetailRead<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let workload =
            self.core
                .authorize(presented_token, crate::consumer::SUBMISSION_SCOPE, now)?;
        let scope = ratahq_store::HistoryScope::Workload {
            client_id: workload.client_id.clone(),
            application_id: workload.application_id.clone(),
            tenant_id: workload.tenant_id.clone(),
        };
        Ok(PreparedHistoryDetailRead {
            store: Arc::clone(&self.store),
            operator: self.operator.clone(),
            presented_token: presented_token.to_owned(),
            required_scope: crate::consumer::SUBMISSION_SCOPE,
            workload,
            scope,
            event_id: event_id.to_owned(),
            retention_before_unix_seconds: now
                .saturating_sub(self.core.history_retention_seconds()),
        })
    }

    pub fn prepare_management_business_history(
        &self,
        presented_token: &str,
        request: BusinessHistoryRequest,
        now: u64,
    ) -> Result<PreparedHistoryRead<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let manager =
            self.core
                .authorize(presented_token, crate::consumer::MANAGEMENT_SCOPE, now)?;
        let scope = ratahq_store::HistoryScope::Tenant {
            tenant_id: manager.tenant_id.clone(),
        };
        let query = business_history_query(
            request,
            scope.clone(),
            now.saturating_sub(self.core.history_retention_seconds()),
        )?;
        Ok(PreparedHistoryRead {
            store: Arc::clone(&self.store),
            operator: self.operator.clone(),
            presented_token: presented_token.to_owned(),
            required_scope: crate::consumer::MANAGEMENT_SCOPE,
            workload: manager,
            scope,
            query,
        })
    }

    pub fn prepare_management_business_history_detail(
        &self,
        presented_token: &str,
        event_id: &str,
        now: u64,
    ) -> Result<PreparedHistoryDetailRead<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let manager =
            self.core
                .authorize(presented_token, crate::consumer::MANAGEMENT_SCOPE, now)?;
        let scope = ratahq_store::HistoryScope::Tenant {
            tenant_id: manager.tenant_id.clone(),
        };
        Ok(PreparedHistoryDetailRead {
            store: Arc::clone(&self.store),
            operator: self.operator.clone(),
            presented_token: presented_token.to_owned(),
            required_scope: crate::consumer::MANAGEMENT_SCOPE,
            workload: manager,
            scope,
            event_id: event_id.to_owned(),
            retention_before_unix_seconds: now
                .saturating_sub(self.core.history_retention_seconds()),
        })
    }

    /// Reauthorize with a freshly sampled trusted time before releasing a fetched history page.
    pub fn finalize_business_history_read(
        &self,
        fetched: FetchedHistoryRead<S>,
        now: u64,
    ) -> Result<BusinessHistoryPageView, ServiceError> {
        self.ensure_not_poisoned()?;
        let prepared = fetched.prepared;
        if !Arc::ptr_eq(&self.store, &prepared.store) || self.operator != prepared.operator {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "history read belongs to a different service instance".to_owned(),
            });
        }
        let workload =
            self.core
                .authorize(&prepared.presented_token, prepared.required_scope, now)?;
        if (
            &workload.client_id,
            &workload.application_id,
            &workload.tenant_id,
        ) != (
            &prepared.workload.client_id,
            &prepared.workload.application_id,
            &prepared.workload.tenant_id,
        ) {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "history authorization changed its workload during fetch".to_owned(),
            });
        }
        let keys = crate::authority_rows::integrity_keys(self.core.custody())?;
        let page = fetched.outcome?;
        for event in &page.events {
            keys.verify_history_mac(self.operator.as_str(), event)?;
        }
        Ok(BusinessHistoryPageView {
            events: page.events,
            next_cursor_position: page.next_cursor_position,
            upper_revision: page.upper_revision,
            retention_before_unix_seconds: page.retention_before_unix_seconds,
            scope: prepared.scope,
        })
    }

    /// Reauthorize with a freshly sampled trusted time before releasing a fetched history detail row.
    pub fn finalize_business_history_detail_read(
        &self,
        fetched: FetchedHistoryDetailRead<S>,
        now: u64,
    ) -> Result<Option<ratahq_store::BusinessHistoryEvent>, ServiceError> {
        self.ensure_not_poisoned()?;
        let prepared = fetched.prepared;
        if !Arc::ptr_eq(&self.store, &prepared.store) || self.operator != prepared.operator {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "history detail read belongs to a different service instance".to_owned(),
            });
        }
        let workload =
            self.core
                .authorize(&prepared.presented_token, prepared.required_scope, now)?;
        if (
            &workload.client_id,
            &workload.application_id,
            &workload.tenant_id,
        ) != (
            &prepared.workload.client_id,
            &prepared.workload.application_id,
            &prepared.workload.tenant_id,
        ) {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "history detail authorization changed its workload during fetch".to_owned(),
            });
        }
        let keys = crate::authority_rows::integrity_keys(self.core.custody())?;
        let event = fetched.outcome?;
        if let Some(event) = event.as_ref() {
            keys.verify_history_mac(self.operator.as_str(), event)?;
        }
        Ok(event)
    }

    /// The calling application's own access: when it ends and whether to ask for a renewal.
    pub fn access(
        &self,
        presented_token: &str,
        now: u64,
    ) -> Result<crate::consumer::AccessAnswer, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core.access_answer(presented_token, now)
    }

    /// How many returns of an account are in which state, as last committed.
    pub fn return_counts(&self, now: u64) -> ratahq_identity::ReturnCounts {
        self.core.identity().return_counts(now)
    }

    /// When the operator's and the adjudicators' access ends, for the metrics.
    pub fn access_ends(&self) -> crate::consumer::AccessEnds {
        self.core.access_ends()
    }

    pub fn management_client_inventory(
        &self,
        presented_token: &str,
        now: u64,
    ) -> Result<ClientInventoryView, ServiceError> {
        self.ensure_not_poisoned()?;
        let manager =
            self.core
                .authorize(presented_token, crate::consumer::MANAGEMENT_SCOPE, now)?;
        let mut clients = self
            .core
            .client_authority()
            .registered_clients()
            .filter(|registration| registration.tenant_id == manager.tenant_id)
            .filter_map(|registration| {
                let grant = self
                    .core
                    .client_authority()
                    .grant(&registration.client_id)?;
                let access = self.core.access_term(registration, now)?;
                let application =
                    ratahq_tenancy::domain::ApplicationId::new(registration.application_id.clone())
                        .ok()?;
                let registry = self.core.registry();
                Some(ClientInventoryRow {
                    access_ends_at_unix_seconds: access.ends_at,
                    renewal_due: access.renewal_due,
                    client_id: registration.client_id.clone(),
                    application_id: registration.application_id.clone(),
                    tenant_id: registration.tenant_id.clone(),
                    workload_id: registration.workload_id.clone(),
                    key_id: registration.key_id.clone(),
                    client_epoch: registration.client_epoch,
                    key_epoch: registration.key_epoch,
                    grant_epoch: grant.grant_epoch,
                    enabled: registration.enabled,
                    registration_status: if self
                        .core
                        .client_authority()
                        .is_registration_approved_client(&registration.client_id)
                    {
                        "approved".to_owned()
                    } else {
                        "configured".to_owned()
                    },
                    application_state: registry.lifecycle_state(&application)?,
                    application_lifecycle_version: registry
                        .last_transition_at(&application)
                        .map_or_else(|| "initial".to_owned(), |at| at.0.to_string()),
                })
            })
            .collect::<Vec<_>>();
        clients.sort_by(|left, right| left.client_id.cmp(&right.client_id));
        Ok(ClientInventoryView { clients })
    }

    /// Read-only grant inspection for the lifecycle endpoints: returns the stored terms
    /// when the grant exists and always the membership's current consent revision.
    pub fn inspect_owner_presentation_grant(
        &self,
        presented_token: &str,
        owner_presentation_grant_id: &str,
        subject: &str,
        now: u64,
    ) -> Result<crate::consumer::OwnerPresentationGrantStatus, ServiceError> {
        self.ensure_not_poisoned()?;
        self.core.inspect_owner_presentation_grant(
            presented_token,
            owner_presentation_grant_id,
            subject,
            now,
        )
    }

    /// Authorize an operation-receipt read against this publication.
    pub fn prepare_consumer_operation_read<T: crate::consumer::ConsumerOperationResult>(
        &self,
        presented_token: &str,
        operation_id: &str,
        required_scope: &str,
        now: u64,
    ) -> Result<PreparedOperationRead<S, T>, ServiceError> {
        self.ensure_not_poisoned()?;
        let workload = self.core.authorize(presented_token, required_scope, now)?;
        Ok(PreparedOperationRead {
            store: Arc::clone(&self.store),
            operator: self.operator.clone(),
            presented_token: presented_token.to_owned(),
            operation_id: operation_id.to_owned(),
            required_scope: required_scope.to_owned(),
            workload,
            result: std::marker::PhantomData,
        })
    }

    /// Reauthorize with a freshly sampled trusted time, then release only a receipt owned by the
    /// same workload coordinates and of the requested operation kind.
    pub fn finalize_consumer_operation_read<T: crate::consumer::ConsumerOperationResult>(
        &self,
        fetched: FetchedOperationRead<S, T>,
        now: u64,
    ) -> Result<Option<crate::consumer::OperationView<T>>, ServiceError> {
        self.ensure_not_poisoned()?;
        let prepared = fetched.prepared;
        if !Arc::ptr_eq(&self.store, &prepared.store) || self.operator != prepared.operator {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "operation read belongs to a different service instance".to_owned(),
            });
        }
        let workload =
            self.core
                .authorize(&prepared.presented_token, &prepared.required_scope, now)?;
        if (
            &workload.client_id,
            &workload.application_id,
            &workload.tenant_id,
        ) != (
            &prepared.workload.client_id,
            &prepared.workload.application_id,
            &prepared.workload.tenant_id,
        ) {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "operation authorization changed its workload during fetch".to_owned(),
            });
        }
        let replay_cutoff = self.core.client_authority().operation_replay_cutoff(now)?;
        let keys = crate::authority_rows::integrity_keys(self.core.custody())?;
        let Some(record) = fetched
            .outcome?
            .filter(|record| record.created_at_unix_seconds >= replay_cutoff)
        else {
            return Ok(None);
        };
        keys.verify_receipt_mac(self.operator.as_str(), &record)?;
        if record.key.client_id != workload.client_id
            || record.key.application_id != workload.application_id
            || record.key.tenant_id != workload.tenant_id
            || record.key.operation_kind != T::OPERATION_KIND
        {
            return Ok(None);
        }
        crate::consumer::decode_operation_view(record.result_bytes).map(Some)
    }

    /// Prepare against this publication, fetch without it, then finalize against a freshly
    /// loaded publication with a freshly sampled trusted time. An unpublished instance cannot
    /// authorize a read.
    pub fn prepare_passport_read(
        &self,
        presented_token: &str,
        request: crate::consumer::OwnerPresentedProjectionRequest,
        now: u64,
    ) -> Result<PreparedPassportRead<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let (query, source_scopes, caller_consent) =
            self.core
                .prepare_passport_read(presented_token, &request, now)?;
        let revision = self
            .revision
            .ok_or_else(|| ServiceError::DurableStateUnreadable {
                detail: "Passport authorization has no durable publication revision".to_owned(),
            })?;
        Ok(PreparedPassportRead {
            store: Arc::clone(&self.store),
            operator: self.operator.clone(),
            presented_token: presented_token.to_owned(),
            request,
            query,
            caller_consent,
            source_scopes,
            revision,
            projection_fetches: Arc::clone(&self.projection_fetches),
        })
    }

    /// Whether `prepared` was authorized by this service instance.
    fn owns_prepared_passport(&self, prepared: &PreparedPassportRead<S>) -> bool {
        Arc::ptr_eq(&self.store, &prepared.store) && self.operator == prepared.operator
    }

    /// Every authorization a fetched Passport result needs before its outcome may be released:
    /// health, instance, a fresh freeze matching the prepared selection and witnesses, and —
    /// for a fetched page — a caller row match or standalone grant. A fetched error cannot
    /// prove a row grant, so only the checks preceding outcome release apply to it.
    fn authorize_fetched_passport_read(
        &self,
        fetched: &FetchedPassportRead<S>,
        now: u64,
    ) -> Result<(), ServiceError> {
        self.ensure_not_poisoned()?;
        let prepared = &fetched.prepared;
        if !self.owns_prepared_passport(prepared) {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "Passport read belongs to a different service instance".to_owned(),
            });
        }
        let (query, source_scopes, caller_consent) =
            self.core
                .prepare_passport_read(&prepared.presented_token, &prepared.request, now)?;
        if query != prepared.query
            || source_scopes.len() != prepared.source_scopes.len()
            || source_scopes
                .iter()
                .zip(prepared.source_scopes.iter())
                .any(|(fresh, frozen)| {
                    fresh.application_id != frozen.application_id || fresh.subject != frozen.subject
                })
        {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "Passport authorization changed its selection during fetch".to_owned(),
            });
        }
        // Identity and consent generations frozen at prepare must hold at release: a
        // membership transition or a grant mutation between the two freezes refuses the
        // read rather than releasing a page authorized by authority that moved.
        if caller_consent != prepared.caller_consent
            || source_scopes
                .iter()
                .zip(prepared.source_scopes.iter())
                .any(|(fresh, frozen)| {
                    fresh.membership_epoch != frozen.membership_epoch
                        || fresh.binding_epoch != frozen.binding_epoch
                        || fresh.consent_revision != frozen.consent_revision
                })
        {
            return Err(ServiceError::ConsumerRefused {
                code: "owner-presentation-refused",
                detail: "consent or membership state changed during the read".to_owned(),
            });
        }
        // The fetch borrowed no service lock, so caller authorization is proven *now*: the
        // re-frozen standalone match (itself epoch- and revision-checked above) or a claim
        // row that matched the query tuple inside the caller's own scope at fetch. Source
        // scopes were re-proven by the prepare freeze itself.
        // A failed read cannot establish either the presence or absence of a row grant.
        if let Ok(page) = &fetched.outcome
            && !(page.caller_row_matched || caller_consent.standalone_matched)
        {
            return Err(ServiceError::ConsumerRefused {
                code: "owner-presentation-refused",
                detail: "no admitted claim binds this subject, purpose, recipient, period, and owner-presented grant".to_owned(),
            });
        }
        Ok(())
    }

    /// Release a fetched success or failure only after reauthorization by the same instance.
    /// The SQL snapshot may precede intervening local writes, but may neither predate prepare
    /// nor exceed this instance's published authority. External writers therefore fail closed.
    /// Current authorization wins over a refusal latched by catch-up; this never waits.
    pub fn finalize_passport_read(
        &self,
        fetched: FetchedPassportRead<S>,
        now: u64,
    ) -> Result<crate::consumer::PassportProjection, ServiceError> {
        self.finalize_shared_passport_read(fetched, now)
            .map(|shared| match Arc::try_unwrap(shared) {
                Ok(shared) => shared.projection,
                Err(shared) => shared.projection.clone(),
            })
    }

    /// Reauthorize and release immutable data without a per-caller deep copy.
    /// The owned-result method above retains its existing interface for service callers.
    pub fn finalize_shared_passport_read(
        &self,
        fetched: FetchedPassportRead<S>,
        now: u64,
    ) -> Result<Arc<SharedPassportProjection>, ServiceError> {
        self.authorize_fetched_passport_read(&fetched, now)?;
        let FetchedPassportRead {
            prepared,
            outcome,
            catch_up_refusal,
        } = fetched;
        if let Some(refusal) = catch_up_refusal {
            return Err(refusal);
        }
        let PassportFetchPage {
            revision,
            projection,
            caller_row_matched: _,
            page,
        } = outcome?;
        if !matches!((revision, self.revision), (Some(observed), Some(current))
            if prepared.revision <= observed && observed <= current)
        {
            return Err(passport_interval_refusal());
        }
        // `page` is retained only when authorization was absent at fetch; standalone
        // revalidation passed above, so decode that same fetched snapshot rather
        // than re-querying beyond the sealed revision window.
        match page {
            Some(raw) => ReadCore::project_contribution_page(
                &prepared.request,
                &prepared.query,
                &raw.page,
                true,
            )
            .map(SharedPassportProjection::new),
            None => projection,
        }
    }

    /// Authorize a dispute-state read against this publication.
    pub fn prepare_dispute_state_read(
        &self,
        presented_token: &str,
        claim_id: &str,
        now: u64,
    ) -> Result<PreparedDisputeRead<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let claim_key = self
            .core
            .prepare_dispute_read(presented_token, claim_id, now)?;
        Ok(PreparedDisputeRead {
            store: Arc::clone(&self.store),
            operator: self.operator.clone(),
            presented_token: presented_token.to_owned(),
            claim_id: claim_id.to_owned(),
            claim_key,
            management_application: None,
        })
    }

    /// Authorize one application's claim against this publication.
    pub fn prepare_management_dispute_state_read(
        &self,
        presented_token: &str,
        application_id: &str,
        claim_id: &str,
        now: u64,
    ) -> Result<PreparedDisputeRead<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let claim_key = self.core.prepare_management_dispute_read(
            presented_token,
            application_id,
            claim_id,
            now,
        )?;
        Ok(PreparedDisputeRead {
            store: Arc::clone(&self.store),
            operator: self.operator.clone(),
            presented_token: presented_token.to_owned(),
            claim_id: claim_id.to_owned(),
            claim_key,
            management_application: Some(application_id.to_owned()),
        })
    }

    /// Reauthorize with a freshly sampled trusted time before decoding and releasing the row.
    pub fn finalize_dispute_state_read(
        &self,
        fetched: FetchedDisputeRead<S>,
        now: u64,
    ) -> Result<crate::consumer::DisputeState, ServiceError> {
        self.ensure_not_poisoned()?;
        let prepared = fetched.prepared;
        if !Arc::ptr_eq(&self.store, &prepared.store) || self.operator != prepared.operator {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "dispute read belongs to a different service instance".to_owned(),
            });
        }
        let claim_key = if let Some(application_id) = &prepared.management_application {
            self.core.prepare_management_dispute_read(
                &prepared.presented_token,
                application_id,
                &prepared.claim_id,
                now,
            )?
        } else {
            self.core
                .prepare_dispute_read(&prepared.presented_token, &prepared.claim_id, now)?
        };
        if claim_key != prepared.claim_key {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "dispute authorization changed its selection during fetch".to_owned(),
            });
        }
        ReadCore::dispute_state_from_row(fetched.outcome?)
    }

    /// Prepare a served reliability derivation against this publication. The caller's
    /// request contributes only key, declarations, and hops; everything else is governed.
    pub fn prepare_passport_reliability_derivation(
        &self,
        presented_token: &str,
        request: crate::consumer::ReliabilityDerivationServingRequest,
        now: u64,
    ) -> Result<PreparedReliabilityDerivation<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let plan = self
            .core
            .prepare_reliability_derivation(presented_token, request, now)?;
        Ok(PreparedReliabilityDerivation {
            store: Arc::clone(&self.store),
            operator: self.operator.clone(),
            presented_token: presented_token.to_owned(),
            plan,
        })
    }

    /// Reauthorize with a freshly sampled trusted time, then release the fetched snapshot.
    pub fn finalize_passport_reliability_authorization(
        &self,
        fetched: FetchedReliabilityDerivation<S>,
        now: u64,
    ) -> Result<crate::reliability_derivation::ReliabilitySnapshot, ServiceError> {
        self.ensure_not_poisoned()?;
        let prepared = fetched.prepared;
        if !Arc::ptr_eq(&self.store, &prepared.store) || self.operator != prepared.operator {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "derivation belongs to a different service instance".to_owned(),
            });
        }
        self.core.finalize_reliability_derivation_authorization(
            &prepared.presented_token,
            &prepared.plan,
            now,
        )?;
        fetched.outcome
    }

    /// Prepare a served room-moderation projection against this publication.
    pub fn prepare_room_moderation_projection(
        &self,
        presented_token: &str,
        request: crate::consumer::RoomModerationServingRequest,
        now: u64,
    ) -> Result<PreparedRoomModeration<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let plan = self
            .core
            .prepare_room_moderation(presented_token, request, now)?;
        Ok(PreparedRoomModeration {
            store: Arc::clone(&self.store),
            operator: self.operator.clone(),
            presented_token: presented_token.to_owned(),
            plan,
        })
    }

    /// Reauthorize with a freshly sampled trusted time, then release the projection.
    pub fn finalize_room_moderation_authorization(
        &self,
        fetched: FetchedRoomModeration<S>,
        now: u64,
    ) -> Result<crate::room_moderation_projection::RoomModerationProjection, ServiceError> {
        self.ensure_not_poisoned()?;
        let prepared = fetched.prepared;
        if !Arc::ptr_eq(&self.store, &prepared.store) || self.operator != prepared.operator {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "projection belongs to a different service instance".to_owned(),
            });
        }
        self.core.finalize_room_moderation_authorization(
            &prepared.presented_token,
            &prepared.plan,
            now,
        )?;
        fetched.outcome
    }
}

/// An authorized, instance-bound Passport read. Fetching owns no service borrow or lock.
/// The token, selection and revision cannot be substituted by callers or exposed via Debug.
pub struct PreparedPassportRead<S: Store> {
    store: Arc<S>,
    operator: ratahq_engine::OperatorPrincipal,
    presented_token: String,
    request: crate::consumer::OwnerPresentedProjectionRequest,
    query: ratahq_store::ContributionProjectionQuery,
    /// The caller membership's frozen identity epochs, standalone-grant match, and consent
    /// revision at preparation; finalize refuses release when a fresh freeze differs.
    caller_consent: crate::consumer::ConsentWitness,
    /// The cross-application scopes frozen at preparation, paired with their derived
    /// handles and consent state. Each must hold a standalone owner-presentation grant at
    /// release time, and none may have drifted.
    source_scopes: Vec<crate::consumer::AuthorizedSourceScope>,
    revision: SnapshotRevision,
    projection_fetches: Arc<ProjectionFetchCoalescer>,
}

/// An opaque fetched result that must be finalized by its originating service before release.
pub struct FetchedPassportRead<S: Store> {
    prepared: PreparedPassportRead<S>,
    outcome: Result<PassportFetchPage, ServiceError>,
    /// A refusal latched while catching up with local publication. Finalization still
    /// reauthorizes first, so current revocation, expiry or poison takes precedence.
    catch_up_refusal: Option<ServiceError>,
}

struct PassportFetchPage {
    revision: Option<SnapshotRevision>,
    projection: Result<Arc<SharedPassportProjection>, ServiceError>,
    /// Whether a claim row inside the *caller's own* scope matched the query tuple at
    /// fetch. The union `matched_grant` cannot prove this once source scopes widen the
    /// selection, so a multi-scope fetch probes the caller scope alone.
    caller_row_matched: bool,
    /// The raw page when no authorization held at fetch: a grant registered during the
    /// await is legalized by finalize re-checking standalone state, so the already-fetched
    /// snapshot is decoded there instead of being re-queried.
    page: Option<Arc<SharedProjectionPage>>,
}

impl<S: Store> PreparedPassportRead<S> {
    /// Share the terminal store outcome and pure projection decode with current waiters.
    /// Authorization witnesses and any fresh caller-scope probe remain per caller.
    /// A cancelled leader closes its channel; followers fail without retrying the query.
    async fn fetch_projection_shared(
        &self,
        query: &ratahq_store::ContributionProjectionQuery,
        guard: Option<Arc<dyn Send + Sync>>,
    ) -> Result<Arc<SharedProjectionPage>, StoreError> {
        let decode_authorized =
            self.caller_consent.standalone_matched || !self.source_scopes.is_empty();
        let key = ProjectionFetchKey {
            revision: self.revision,
            query: query.clone(),
            subject: self.request.subject.clone(),
            decode_authorized,
        };
        let (mut receiver, leader) = {
            let mut inflight = self.projection_fetches.lock();
            match inflight.get(&key) {
                Some(receiver) => ((**receiver).clone(), None),
                None => {
                    let (sender, receiver) = tokio::sync::watch::channel(None);
                    let shared = Arc::new(receiver.clone());
                    inflight.insert(key.clone(), Arc::clone(&shared));
                    let leader = ProjectionFetchLeader {
                        coalescer: &self.projection_fetches,
                        key,
                        receiver: shared,
                        sender,
                    };
                    (receiver, Some(leader))
                }
            }
        };
        if let Some(leader) = leader {
            let outcome = self
                .store
                .contribution_projection(&self.operator, query)
                .await;
            let outcome = match outcome {
                Err(error) => Err(error),
                Ok(page) => {
                    let request = self.request.clone();
                    let query = query.clone();
                    compute_passport(guard, move || {
                        let mut timing = ratahq_telemetry::Timing::start("passport-compute");
                        let projection = if page.matched_grant || decode_authorized {
                            Some(
                                ReadCore::project_contribution_page(
                                    &request,
                                    &query,
                                    &page,
                                    decode_authorized,
                                )
                                .map(SharedPassportProjection::new),
                            )
                        } else {
                            None
                        };

                        timing.mark("decode");
                        if let Some(Ok(projection)) = &projection {
                            // Cache any encoding failure too; each caller's current authorization
                            // still wins before either data or an encoding error can be released.
                            let _ = projection.json_bytes();
                        }

                        timing.mark("serialize");
                        Arc::new(SharedProjectionPage { page, projection })
                    })
                    .await
                }
            };
            leader.sender.send_replace(Some(outcome));
            drop(leader);
        }
        let outcome = receiver
            .wait_for(|outcome| outcome.is_some())
            .await
            .map_err(|_| StoreError::Backend {
                reason: "shared projection fetch cancelled".to_owned(),
            })?;
        match outcome.as_ref() {
            Some(Ok(page)) => Ok(Arc::clone(page)),
            Some(Err(error)) => Err(error.clone()),
            None => unreachable!("wait_for requires a terminal projection outcome"),
        }
    }

    /// Run the store query and decode at most limit + 1 payloads outside the service mutex.
    /// Even failures remain opaque until final authorization has been checked.
    pub async fn fetch(self) -> FetchedPassportRead<S> {
        self.fetch_with_work_guard(None).await
    }

    /// Keep the caller's resource admission alive through any detached CPU work.
    /// The caller must also retain its guard until final authorization and response assembly.
    pub async fn fetch_with_guard(self, guard: Arc<dyn Send + Sync>) -> FetchedPassportRead<S> {
        self.fetch_with_work_guard(Some(guard)).await
    }

    async fn fetch_with_work_guard(
        self,
        guard: Option<Arc<dyn Send + Sync>>,
    ) -> FetchedPassportRead<S> {
        let outcome = match self.fetch_projection_shared(&self.query, guard).await {
            Ok(shared) => {
                let page = &shared.page;
                let store_matched = page.matched_grant;
                // Multi-scope selection makes `matched_grant` a union over scopes: when the
                // union matched but the caller's standalone grant did not, only a caller-scope
                // probe can witness the row-match the caller scope is allowed to rely on.
                // A union miss can never contain a caller match, so no probe is needed.
                let caller_row_matched = if self.query.scope_keys.len() > 1
                    && store_matched
                    && !self.caller_consent.standalone_matched
                {
                    let mut probe = self.query.clone();
                    probe.scope_keys = vec![self.query.scope_keys[0].clone()];
                    // This probe must observe a snapshot taken after the main page; joining
                    // an older single-scope flight can incorrectly refuse a new caller row.
                    match self
                        .store
                        .contribution_projection(&self.operator, &probe)
                        .await
                    {
                        Ok(probe_page) => probe_page.matched_grant,
                        Err(error) => {
                            return FetchedPassportRead {
                                prepared: self,
                                outcome: Err(ServiceError::DurableStateUnreadable {
                                    detail: error.to_string(),
                                }),
                                catch_up_refusal: None,
                            };
                        }
                    }
                } else {
                    store_matched
                };
                // Rows a source scope matched are decode-worthy whenever some scope could be
                // authorized: the caller's standalone grant, or an explicit source selection
                // (each source scope was standalone-checked under the prepare lock). Finalize
                // still re-proves standalone authorization before anything is released.
                let forced =
                    self.caller_consent.standalone_matched || !self.source_scopes.is_empty();
                if store_matched || forced {
                    let projection = match &shared.projection {
                        Some(projection) => projection.clone(),
                        None => unreachable!("authorized flight has a decoded projection"),
                    };
                    Ok(PassportFetchPage {
                        revision: page.snapshot_revision,
                        projection,
                        caller_row_matched,
                        page: None,
                    })
                } else {
                    Ok(PassportFetchPage {
                        revision: page.snapshot_revision,
                        projection: Err(ServiceError::ConsumerRefused {
                            code: "owner-presentation-refused",
                            detail: "no admitted claim binds this subject, purpose, recipient, period, and owner-presented grant".to_owned(),
                        }),
                        caller_row_matched: false,
                        page: Some(shared),
                    })
                }
            }
            Err(error) => Err(ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            }),
        };
        FetchedPassportRead {
            prepared: self,
            outcome,
            catch_up_refusal: None,
        }
    }
}

/// An authorized, instance-bound dispute-state read. Like a Passport read it owns no service
/// borrow or lock while the store is awaited, and must be finalized by its originating service.
pub struct PreparedDisputeRead<S: Store> {
    store: Arc<S>,
    operator: ratahq_engine::OperatorPrincipal,
    presented_token: String,
    claim_id: String,
    claim_key: String,
    management_application: Option<String>,
}

/// A fetched claim row that is released only after reauthorization by the same instance.
pub struct FetchedDisputeRead<S: Store> {
    prepared: PreparedDisputeRead<S>,
    outcome: Result<Option<ratahq_store::StoredContributionRecord>, ServiceError>,
}

impl<S: Store> PreparedDisputeRead<S> {
    /// Run the store lookup outside the service mutex. Failures stay opaque until finalize.
    pub async fn fetch(self) -> FetchedDisputeRead<S> {
        let outcome = self
            .store
            .latest_contribution_record(
                &self.operator,
                ContributionRecordKind::Claim,
                &self.claim_key,
            )
            .await
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            });
        FetchedDisputeRead {
            prepared: self,
            outcome,
        }
    }
}

/// An authorized, instance-bound operation-receipt read for one operation kind.
pub struct PreparedOperationRead<S: Store, T> {
    store: Arc<S>,
    operator: ratahq_engine::OperatorPrincipal,
    presented_token: String,
    operation_id: String,
    required_scope: String,
    workload: crate::client_auth::AuthorizedWorkload,
    result: std::marker::PhantomData<fn() -> T>,
}

/// A fetched operation receipt that is released only after reauthorization by the same instance.
pub struct FetchedOperationRead<S: Store, T> {
    prepared: PreparedOperationRead<S, T>,
    outcome: Result<Option<OperationRecord>, ServiceError>,
}

impl<S: Store, T> PreparedOperationRead<S, T> {
    /// Run the one store lookup outside the service mutex. Failures stay opaque until finalize.
    pub async fn fetch(self) -> FetchedOperationRead<S, T> {
        let outcome = self
            .store
            .get_operation_by_id(&self.operator, &self.operation_id)
            .await
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            });
        FetchedOperationRead {
            prepared: self,
            outcome,
        }
    }
}

/// An authorized, instance-bound business-history page read (consumer or management scope).
/// Fetching owns no service borrow or lock.
pub struct PreparedHistoryRead<S: Store> {
    store: Arc<S>,
    operator: ratahq_engine::OperatorPrincipal,
    presented_token: String,
    required_scope: &'static str,
    workload: crate::client_auth::AuthorizedWorkload,
    scope: ratahq_store::HistoryScope,
    query: ratahq_store::BusinessHistoryQuery,
}

/// A fetched business-history page that is released only after reauthorization by the same instance.
pub struct FetchedHistoryRead<S: Store> {
    prepared: PreparedHistoryRead<S>,
    outcome: Result<ratahq_store::BusinessHistoryPage, ServiceError>,
}

impl<S: Store> PreparedHistoryRead<S> {
    /// Run the store lookup outside the service mutex. Failures stay opaque until finalize.
    pub async fn fetch(self) -> FetchedHistoryRead<S> {
        let outcome = self
            .store
            .business_history(&self.operator, &self.query)
            .await
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            });
        FetchedHistoryRead {
            prepared: self,
            outcome,
        }
    }
}

/// An authorized, instance-bound business-history detail read (consumer or management scope).
pub struct PreparedHistoryDetailRead<S: Store> {
    store: Arc<S>,
    operator: ratahq_engine::OperatorPrincipal,
    presented_token: String,
    required_scope: &'static str,
    workload: crate::client_auth::AuthorizedWorkload,
    scope: ratahq_store::HistoryScope,
    event_id: String,
    retention_before_unix_seconds: u64,
}

/// A fetched business-history detail row that is released only after reauthorization by the same instance.
pub struct FetchedHistoryDetailRead<S: Store> {
    prepared: PreparedHistoryDetailRead<S>,
    outcome: Result<Option<ratahq_store::BusinessHistoryEvent>, ServiceError>,
}

impl<S: Store> PreparedHistoryDetailRead<S> {
    /// Run the store lookup outside the service mutex. Failures stay opaque until finalize.
    pub async fn fetch(self) -> FetchedHistoryDetailRead<S> {
        let outcome = self
            .store
            .business_history_detail(
                &self.operator,
                &self.scope,
                &self.event_id,
                self.retention_before_unix_seconds,
            )
            .await
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            });
        FetchedHistoryDetailRead {
            prepared: self,
            outcome,
        }
    }
}

/// An authorized, instance-bound reliability derivation: the workload and governed inputs
/// were frozen against an immutable publication; the ledger read owns no service borrow.
pub struct PreparedReliabilityDerivation<S: Store> {
    store: Arc<S>,
    operator: ratahq_engine::OperatorPrincipal,
    presented_token: String,
    plan: crate::consumer::ReliabilityDerivationPlan,
}

/// A derivation outcome that is released only after reauthorization by the same instance.
pub struct FetchedReliabilityDerivation<S: Store> {
    prepared: PreparedReliabilityDerivation<S>,
    outcome: Result<crate::reliability_derivation::ReliabilitySnapshot, ServiceError>,
}

/// The room-moderation counterpart.
pub struct PreparedRoomModeration<S: Store> {
    store: Arc<S>,
    operator: ratahq_engine::OperatorPrincipal,
    presented_token: String,
    plan: crate::consumer::RoomModerationPlan,
}

/// A projection outcome that is released only after reauthorization by the same instance.
pub struct FetchedRoomModeration<S: Store> {
    prepared: PreparedRoomModeration<S>,
    outcome: Result<crate::room_moderation_projection::RoomModerationProjection, ServiceError>,
}

impl<S: Store + Clone> PreparedReliabilityDerivation<S> {
    /// Open the tenant's evidence partition, prove the derivation subject holds active
    /// continuity, seal the state manifest under the tenant governor, and derive — all
    /// without holding the service mutex. Failures stay opaque until finalize.
    pub async fn fetch(self) -> FetchedReliabilityDerivation<S> {
        let plan = &self.plan;
        let outcome = async {
            let tenant = ratahq_tenancy::domain::TenantId::new(plan.workload.tenant_id.clone())
                .map_err(|_| ServiceError::DurableStateUnreadable {
                    detail: "authorized workload tenant is not canonical".to_owned(),
                })?;
            let application =
                ratahq_tenancy::domain::ApplicationId::new(plan.workload.application_id.clone())
                    .map_err(|_| ServiceError::DurableStateUnreadable {
                        detail: "authorized workload application is not canonical".to_owned(),
                    })?;
            let governor = plan.parts.governor.clone();
            let cut = crate::evidence_persistence::open_authenticated_derivation_cut_cached(
                &*self.store,
                &plan.parts.cut_cache,
                &plan.parts.keys,
                &tenant,
                move |bytes| {
                    use ed25519_dalek::Signer;
                    hex::encode(governor.sign(bytes).to_bytes())
                },
            )
            .await
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            })?;
            let parameters = plan.parts.parameters.clone();
            let input = plan.parts.input.clone();
            compute_trust(move || {
                let roster = cut.roster.as_ref().ok_or(ServiceError::ConsumerRefused {
                    code: "derivation-refused",
                    detail: "the tenant's continuity roster is not published".to_owned(),
                })?;
                crate::evidence_persistence::derivation_control_group_id(
                    roster,
                    &input.key.source_continuity,
                )
                .map_err(|_| ServiceError::ConsumerRefused {
                    code: "derivation-refused",
                    detail: "the requested subject holds no active membership on the roster"
                        .to_owned(),
                })?;
                crate::reliability_derivation::derive_reliability_snapshot_from_cut(
                    &cut,
                    &application,
                    parameters,
                    input,
                )
                .map_err(|error| ServiceError::ConsumerRefused {
                    code: "derivation-refused",
                    detail: format!("{error}"),
                })
            })
            .await
            .map_err(compute_refused)?
        }
        .await;
        FetchedReliabilityDerivation {
            prepared: self,
            outcome,
        }
    }
}

impl<S: Store + Clone> PreparedRoomModeration<S> {
    /// The room counterpart: seal, governor-verify the grouping inside the engine, project.
    /// Active-membership refusal is the engine's `ContinuityUnavailable` path, so this fetch
    /// performs no duplicate roster check.
    pub async fn fetch(self) -> FetchedRoomModeration<S> {
        let plan = &self.plan;
        let outcome = async {
            let tenant = ratahq_tenancy::domain::TenantId::new(plan.workload.tenant_id.clone())
                .map_err(|_| ServiceError::DurableStateUnreadable {
                    detail: "authorized workload tenant is not canonical".to_owned(),
                })?;
            let governor = plan.parts.governor.clone();
            let cut = crate::evidence_persistence::open_authenticated_derivation_cut_cached(
                &*self.store,
                &plan.parts.cut_cache,
                &plan.parts.keys,
                &tenant,
                move |bytes| {
                    use ed25519_dalek::Signer;
                    hex::encode(governor.sign(bytes).to_bytes())
                },
            )
            .await
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            })?;
            let keys = plan.parts.keys.clone();
            let room = plan.parts.room.wire().clone();
            let parameters = plan.parts.parameters.clone();
            let policy = plan.parts.policy.clone();
            let grouping = plan.parts.grouping.clone();
            let input = plan.parts.input.clone();
            compute_trust(move || {
                crate::room_moderation_projection::project_room_moderation_from_cut(
                    &cut,
                    &keys,
                    &room,
                    &parameters,
                    policy,
                    grouping,
                    input,
                )
                .map_err(|error| ServiceError::ConsumerRefused {
                    code: "projection-refused",
                    detail: format!("{error}"),
                })
            })
            .await
            .map_err(compute_refused)?
        }
        .await;
        FetchedRoomModeration {
            prepared: self,
            outcome,
        }
    }
}

/// A coherent snapshot of the single writer's persistence lifecycle.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
#[repr(u8)]
pub enum PersistenceStatus {
    Ready,
    Committing,
    Poisoned,
}

/// Cloneable, read-only persistence health for lock-free readiness probes.
#[derive(Clone, Debug)]
pub struct PersistenceHealth(
    Arc<AtomicU8>,
    /// The removals list. A removal it could not take in poisons the service for good, so the
    /// process stops and its next start lists that removal or refuses to open.
    Arc<OnceLock<Arc<crate::removals::RemovalsList>>>,
);

impl PersistenceHealth {
    fn new() -> Self {
        Self(
            Arc::new(AtomicU8::new(PersistenceStatus::Ready as u8)),
            Arc::default(),
        )
    }

    fn watch_removals(&self, list: Arc<crate::removals::RemovalsList>) {
        let _ = self.1.set(list);
    }

    /// Observe the entire lifecycle.
    pub fn status(&self) -> PersistenceStatus {
        if self.1.get().is_some_and(|list| list.failed()) {
            return PersistenceStatus::Poisoned;
        }
        match self.0.load(Ordering::SeqCst) {
            0 => PersistenceStatus::Ready,
            1 => PersistenceStatus::Committing,
            _ => PersistenceStatus::Poisoned,
        }
    }
}

/// One unresolved local commit generation.
///
/// Fail closed on cancellation or error, without overwriting a successful install: dropping
/// an unresolved guard poisons. Every drop also settles this generation for Passport readers
/// waiting on its target — `Published` exactly when that target is the current publication,
/// otherwise `Unpublished` (error, no-op, proven-safe failure, cancellation or panic). The
/// guard owns its shared handles rather than borrowing the service.
struct InFlightCommit<S: Store> {
    health: PersistenceHealth,
    reads: ReadAuthorityHandle<S>,
    generation: u64,
    target: SnapshotRevision,
}

impl<S: Store> Drop for InFlightCommit<S> {
    fn drop(&mut self) {
        let _ = self.health.0.compare_exchange(
            PersistenceStatus::Committing as u8,
            PersistenceStatus::Poisoned as u8,
            Ordering::SeqCst,
            Ordering::SeqCst,
        );
        self.reads.settle_commit(self.generation, self.target);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod lifecycle_tests {
    use super::*;
    use crate::test_fixtures::config;
    use ratahq_store::InMemoryStore;
    use std::sync::atomic::AtomicUsize;
    use std::task::{Context, Poll, Wake, Waker};

    struct CountingWaker(AtomicUsize);

    impl Wake for CountingWaker {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn counting_waker() -> (Arc<CountingWaker>, Waker) {
        let counter = Arc::new(CountingWaker(AtomicUsize::new(0)));
        (Arc::clone(&counter), Waker::from(counter))
    }

    fn wakes(counter: &CountingWaker) -> usize {
        counter.0.load(Ordering::SeqCst)
    }

    fn poll(wait: &mut SettlementWait, waker: &Waker) -> Poll<CommitOutcome> {
        std::pin::Pin::new(wait).poll(&mut Context::from_waker(waker))
    }

    async fn started() -> PersistedService<InMemoryStore> {
        PersistedService::start(config(), InMemoryStore::new())
            .await
            .unwrap()
    }

    /// What a reader whose fetch observed the active `target` captures under the write lock.
    fn capture(service: &PersistedService<InMemoryStore>, target: u64) -> Arc<CommitSettlement> {
        let mut publication = service.reads.publication_mut();
        let commit = publication
            .committing
            .as_mut()
            .filter(|commit| commit.target == SnapshotRevision(target))
            .unwrap();
        Arc::clone(
            commit
                .settlement
                .get_or_insert_with(|| Arc::new(CommitSettlement::new())),
        )
    }

    /// The acknowledged-install tail: revision, publication, then readiness.
    fn publish(service: &mut PersistedService<InMemoryStore>, revision: u64) {
        service.revision = Some(SnapshotRevision(revision));
        service.publish_read_authority();
        service.clear_poisoned();
    }

    #[tokio::test]
    async fn commit_guard_drop_only_poisons_an_unresolved_commit() {
        let mut service = started().await;
        let observer = service.health();
        assert_eq!(observer.status(), PersistenceStatus::Ready);

        let guard = service.begin_commit(SnapshotRevision(1)).unwrap();
        assert_eq!(observer.status(), PersistenceStatus::Committing);
        // Successful installation publishes Ready before the guard leaves scope.
        publish(&mut service, 1);
        drop(guard);
        assert_eq!(observer.status(), PersistenceStatus::Ready);
        assert!(service.reads.publication().committing.is_none());

        let guard = service.begin_commit(SnapshotRevision(2)).unwrap();
        assert_eq!(observer.status(), PersistenceStatus::Committing);
        drop(guard);
        assert_eq!(observer.status(), PersistenceStatus::Poisoned);
        assert!(service.reads.publication().committing.is_none());
        drop(service.begin_commit(SnapshotRevision(2)).unwrap());
        assert_eq!(observer.status(), PersistenceStatus::Poisoned);
        assert_eq!(service.reads.publication().generation, 3);
    }

    #[tokio::test]
    async fn publication_settled_before_the_first_poll_is_terminal_without_registration() {
        let mut service = started().await;
        let guard = service.begin_commit(SnapshotRevision(1)).unwrap();
        let settlement = capture(&service, 1);
        publish(&mut service, 1);
        drop(guard);
        let (counter, waker) = counting_waker();
        let mut wait = SettlementWait::new(Arc::clone(&settlement));
        assert_eq!(
            poll(&mut wait, &waker),
            Poll::Ready(CommitOutcome::Published)
        );
        assert_eq!(wakes(&counter), 0);
        assert_eq!(settlement.waiter_slots(), 0);
    }

    #[tokio::test]
    async fn publication_immediately_after_registration_wakes_the_waiter() {
        let mut service = started().await;
        let guard = service.begin_commit(SnapshotRevision(1)).unwrap();
        let settlement = capture(&service, 1);
        let (counter, waker) = counting_waker();
        let mut wait = SettlementWait::new(Arc::clone(&settlement));
        assert_eq!(poll(&mut wait, &waker), Poll::Pending);
        // Re-polling with an equivalent waker neither duplicates nor wakes it.
        assert_eq!(poll(&mut wait, &waker), Poll::Pending);
        assert_eq!(settlement.live_waiters(), 1);
        publish(&mut service, 1);
        // Publication alone does not settle; the generation settles when its guard drops.
        assert_eq!(wakes(&counter), 0);
        drop(guard);
        assert_eq!(wakes(&counter), 1);
        assert_eq!(
            poll(&mut wait, &waker),
            Poll::Ready(CommitOutcome::Published)
        );
        assert_eq!(settlement.waiter_slots(), 0);
        assert_eq!(service.health().status(), PersistenceStatus::Ready);
    }

    #[tokio::test]
    async fn waiters_share_one_generation_and_cancellation_releases_slots() {
        let service = started().await;
        let guard = service.begin_commit(SnapshotRevision(1)).unwrap();
        let settlement = capture(&service, 1);
        assert!(Arc::ptr_eq(&settlement, &capture(&service, 1)));
        let wakers: Vec<_> = (0..4).map(|_| counting_waker()).collect();
        let mut waits: Vec<_> = (0..3)
            .map(|_| SettlementWait::new(Arc::clone(&settlement)))
            .collect();
        for (wait, (_, waker)) in waits.iter_mut().zip(&wakers) {
            assert_eq!(poll(wait, waker), Poll::Pending);
        }
        assert_eq!(settlement.live_waiters(), 3);

        // Cancel the middle waiter: its slot is vacated, not leaked, and then reused.
        drop(waits.remove(1));
        assert_eq!(settlement.live_waiters(), 2);
        assert_eq!(settlement.waiter_slots(), 3);
        let mut reused = SettlementWait::new(Arc::clone(&settlement));
        assert_eq!(poll(&mut reused, &wakers[3].1), Poll::Pending);
        assert_eq!(settlement.waiter_slots(), 3);
        // Cancelling the last slot trims trailing vacancies.
        drop(waits.pop());
        assert_eq!(settlement.live_waiters(), 2);
        assert_eq!(settlement.waiter_slots(), 2);
        // A moved task replaces its waker; only the latest one is woken.
        assert_eq!(poll(&mut waits[0], &wakers[2].1), Poll::Pending);
        assert_eq!(settlement.live_waiters(), 2);

        // An unresolved generation that drops poisons and wakes its live waiters once.
        drop(guard);
        assert_eq!(service.health().status(), PersistenceStatus::Poisoned);
        let counts: Vec<_> = wakers.iter().map(|(counter, _)| wakes(counter)).collect();
        assert_eq!(counts, [0, 0, 1, 1]);
        assert_eq!(
            poll(&mut waits[0], &wakers[2].1),
            Poll::Ready(CommitOutcome::Unpublished)
        );
        assert_eq!(
            poll(&mut reused, &wakers[3].1),
            Poll::Ready(CommitOutcome::Unpublished)
        );
        assert_eq!(settlement.waiter_slots(), 0);
    }

    #[tokio::test]
    async fn no_op_and_proven_safe_failures_settle_unpublished_without_poison() {
        let mut service = started().await;
        let guard = service.begin_commit(SnapshotRevision(1)).unwrap();
        publish(&mut service, 1);
        drop(guard);

        // An unchanged-revision write clears health without publishing its target.
        let guard = service.begin_commit(SnapshotRevision(2)).unwrap();
        let no_op = capture(&service, 2);
        let (counter, waker) = counting_waker();
        let mut wait = SettlementWait::new(Arc::clone(&no_op));
        assert_eq!(poll(&mut wait, &waker), Poll::Pending);
        service.clear_poisoned();
        drop(guard);
        assert_eq!(wakes(&counter), 1);
        assert_eq!(
            poll(&mut wait, &waker),
            Poll::Ready(CommitOutcome::Unpublished)
        );
        assert_eq!(service.health().status(), PersistenceStatus::Ready);

        // A proven-absent write restores readiness, and its readers still refuse.
        let guard = service.begin_commit(SnapshotRevision(2)).unwrap();
        let failed = capture(&service, 2);
        let mut failed_wait = SettlementWait::new(Arc::clone(&failed));
        assert_eq!(poll(&mut failed_wait, &waker), Poll::Pending);
        let _ = service.settle_failed_write(ServiceError::PersistenceRetryable {
            detail: "proven absent".to_owned(),
        });
        drop(guard);
        assert_eq!(service.health().status(), PersistenceStatus::Ready);
        assert_eq!(
            poll(&mut failed_wait, &waker),
            Poll::Ready(CommitOutcome::Unpublished)
        );

        // A same-target retry is a new generation: it cannot rescue the failed one.
        let guard = service.begin_commit(SnapshotRevision(2)).unwrap();
        let retry = capture(&service, 2);
        assert!(!Arc::ptr_eq(&failed, &retry));
        publish(&mut service, 2);
        drop(guard);
        assert_eq!(
            poll(&mut failed_wait, &waker),
            Poll::Ready(CommitOutcome::Unpublished)
        );
        assert_eq!(
            poll(&mut SettlementWait::new(retry), &waker),
            Poll::Ready(CommitOutcome::Published)
        );
        assert_eq!(service.reads.publication().generation, 4);
    }

    #[tokio::test]
    async fn exhausted_generations_refuse_before_entering_the_commit_window() {
        let service = started().await;
        service.reads.publication_mut().generation = u64::MAX;
        assert!(matches!(
            service.begin_commit(SnapshotRevision(1)),
            Err(ServiceError::PersistenceFailed { .. })
        ));
        assert_eq!(service.health().status(), PersistenceStatus::Ready);
        assert!(service.reads.publication().committing.is_none());
    }
}

impl<S: Store> std::fmt::Debug for PersistedService<S> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PersistedService")
            .field("operator", &self.operator)
            .field("revision", &self.revision)
            .field("health", &self.health.status())
            .finish_non_exhaustive()
    }
}

/// The evidence intake for one started service: the governed catalog's keys and the system
/// ingestion clock.
fn evidence_intake<S: Store>(
    service: &RataHqService,
    store: &Arc<S>,
) -> crate::evidence_intake::EvidenceIntake<S> {
    crate::evidence_intake::EvidenceIntake::new(
        Arc::clone(store),
        service
            .core
            .contextual_evidence()
            .map(|catalog| catalog.keys().clone()),
        crate::evidence_persistence::system_evidence_clock(),
    )
}

impl<S: Store> PersistedService<S> {
    /// Start a service, loading its authority rows if a head was written before.
    ///
    /// The `authority_integrity` custody secret is mandatory (`integrity-secret`). An absent
    /// head with no entity row, token row, contribution record, operation receipt or
    /// business-history row starts a fresh service that requires genesis; an absent head with
    /// any of them refuses. A stored head is verified
    /// before the bounded row read, then every row, the set, the tokens and the contribution
    /// chain head (`load_authority`). Any refusal installs and publishes nothing: starting
    /// empty because durable state looked wrong would silently discard every registered
    /// application and free every identifier for reuse, which is the one outcome the
    /// registry contract calls release-blocking.
    pub async fn start(config: ServiceConfig, store: S) -> Result<Self, ServiceError> {
        let operator = config.operator.clone();
        let genesis_approval = config.local_genesis_approval.clone();
        let handle_key = config.handle_key.clone();
        let mut service = RataHqService::start(config)?;
        crate::authority_rows::integrity_keys(service.core.custody())?;

        // F4 (design section 12). An early probe, read before the head, refuses cheaply: every
        // writer stamps a history row and a receipt with the revision of the commit that writes
        // it, in that commit, and the head revision never decreases, so a row the early probe
        // sees above a head read after it was there before start. It cannot see a row written
        // between it and the reads that follow, so the deciding probe is the last store read
        // of an accepted attempt (`load_authority`, `refuse_headless_durable_state`): every
        // receipt or history row present when that final probe runs, which is after the last
        // page read, is at or below the verified head, or the start refuses. A change after the
        // final probe is outside the start-up check.
        let probe = store
            .authority_start_probe(&operator)
            .await
            .map_err(unreadable)?;
        let stored = store
            .get_service_snapshot(&operator)
            .await
            .map_err(unreadable)?;
        let stored = match stored {
            Some(stored) => Some((stored, 1)),
            None => refuse_headless_durable_state(&store, &operator, probe)
                .await?
                .map(|appeared| (appeared, 2)),
        };
        let (revision, authority) = match stored {
            Some((stored, attempt)) => {
                let loaded = load_authority(
                    &store,
                    &service,
                    &operator,
                    &handle_key,
                    stored,
                    probe,
                    attempt,
                )
                .await?;
                service.install_loaded_components(loaded.components);
                (Some(loaded.revision), loaded.state)
            }
            None => (None, crate::authority_rows::AuthorityState::empty()),
        };
        #[cfg(not(any(test, feature = "authority-shadow-oracle")))]
        let _ = handle_key;
        let store = Arc::new(store);
        let health = PersistenceHealth::new();
        let evidence = Arc::new(evidence_intake(&service, &store));
        let reads = ReadAuthorityHandle::new(Arc::new(ReadAuthority {
            core: service.core.clone(),
            store: Arc::clone(&store),
            operator: operator.clone(),
            revision,
            health: health.clone(),
            projection_fetches: Arc::new(ProjectionFetchCoalescer::default()),
            evidence: Arc::clone(&evidence),
        }));
        let started = Self {
            service,
            store,
            operator,
            revision,
            authority,
            #[cfg(any(test, feature = "authority-shadow-oracle"))]
            handle_key,
            genesis_approval,
            health,
            reads,
            evidence,
            removals: None,
            waiting_closures: Arc::default(),
        };
        #[cfg(any(test, feature = "authority-shadow-oracle"))]
        started.assert_authority_shadow().await;
        Ok(started)
    }

    /// Load the last durably installed authority without the owning service mutex.
    pub fn read_authority(&self) -> Arc<ReadAuthority<S>> {
        self.reads.read_authority()
    }

    /// Retain a loader that independently refreshes authority for each read phase.
    pub fn read_authority_handle(&self) -> ReadAuthorityHandle<S> {
        self.reads.clone()
    }

    /// The one path by which this service stores evidence, for the offline commands.
    pub fn evidence_intake(&self) -> Arc<crate::evidence_intake::EvidenceIntake<S>> {
        Arc::clone(&self.evidence)
    }

    /// Replace the ingestion clock every evidence ledger handle stamps from. Handles opened
    /// under the previous clock are dropped; the next submission reopens from durable truth.
    pub fn set_evidence_clock(&mut self, clock: crate::evidence_persistence::EvidenceClock) {
        let keys = self
            .service
            .core
            .contextual_evidence()
            .map(|catalog| catalog.keys().clone());
        self.evidence = Arc::new(crate::evidence_intake::EvidenceIntake::new(
            Arc::clone(&self.store),
            keys,
            clock,
        ));
        if let Some(removals) = &self.removals {
            self.evidence.list_removals(Arc::clone(removals));
        }
        self.publish_read_authority();
    }

    fn publish_read_authority(&self) {
        let next = Arc::new(ReadAuthority {
            core: self.service.core.clone(),
            store: Arc::clone(&self.store),
            operator: self.operator.clone(),
            revision: self.revision,
            health: self.health.clone(),
            projection_fetches: Arc::new(ProjectionFetchCoalescer::default()),
            evidence: Arc::clone(&self.evidence),
        });
        let previous = {
            let mut publication = self.reads.publication_mut();
            std::mem::replace(&mut publication.authority, next)
        };
        drop(previous);
    }

    /// Profiler accessor of the owned service, to time the staging steps in isolation.
    #[cfg(all(test, ratahq_write_path_profile))]
    pub(crate) fn service_mut_for_profile(&mut self) -> &mut RataHqService {
        &mut self.service
    }

    /// Test accessor of the durable store, for tests that tamper with it between runs.
    #[cfg(test)]
    pub(crate) fn store_for_test(&self) -> &S {
        &self.store
    }

    /// Test accessor of the authority's integrity state and the rows it wrote.
    #[cfg(test)]
    pub(crate) fn authority_shadow(&self) -> &crate::authority_rows::AuthorityState {
        &self.authority
    }

    /// TEST ONLY: serve reads that include another application's records, so the unpublished
    /// path keeps its tests. No release build contains this method
    /// (`scripts/security/check_release_features.py`).
    #[cfg(any(test, feature = "unpublished-sharing"))]
    #[doc(hidden)]
    pub fn publish_sharing_for_test(&mut self) {
        self.service.core.publish_sharing_for_test();
        self.publish_read_authority();
    }

    /// Test hook: a digest of the complete live authority (every row and token a full export of
    /// the four live components writes, and the head scalars) bound to the durable revision.
    /// Equal fingerprints mean equal live state at the same revision; it is how tests prove a
    /// refused, cancelled or replayed command left live memory exactly as it was.
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    #[doc(hidden)]
    pub fn state_fingerprint_for_test(&self) -> Result<Vec<u8>, ServiceError> {
        use sha2::{Digest, Sha256};
        let core = &self.service.core;
        let changes =
            crate::authority_rows::full_changes(&crate::authority_rows::ComponentBases::of(core))?;
        let mut rows: Vec<_> = changes
            .rows
            .into_iter()
            .map(|captured| captured.change)
            .collect();
        rows.sort_by(|left, right| {
            (left.collection, &left.key).cmp(&(right.collection, &right.key))
        });
        let mut tokens = changes.tokens;
        tokens.sort_by(|left, right| left.verifier.cmp(&right.verifier));
        let mut digest = Sha256::new();
        for row in rows {
            digest.update(ratahq_canonical::length_prefixed([
                row.collection.as_bytes(),
                row.key.as_bytes(),
                row.tenant.as_deref().unwrap_or("\0").as_bytes(),
                row.value.as_deref().unwrap_or_default(),
            ]));
        }
        for token in tokens {
            digest.update(ratahq_canonical::length_prefixed([
                token.verifier.as_bytes(),
                token.client_id.as_bytes(),
                &token.expires_at_unix_seconds.to_be_bytes(),
                token.value.as_deref().unwrap_or_default(),
            ]));
        }
        let scalars = core.client_authority().head_scalars();
        digest.update(ratahq_canonical::length_prefixed([
            &scalars.clock_high_water_unix_seconds.to_be_bytes(),
            &scalars.contribution_chain_length.to_be_bytes(),
            scalars.contribution_chain_head_sha256.as_bytes(),
        ]));
        let mut fingerprint = self
            .revision
            .map_or(0, |revision| revision.0)
            .to_be_bytes()
            .to_vec();
        fingerprint.extend_from_slice(&digest.finalize());
        Ok(fingerprint)
    }

    /// Test hook: commit `record` as an operation receipt through the ordinary staged path,
    /// with no state change. The head advances by one valid revision, so a test can plant a
    /// receipt (for example one retained from a former defect) without a legacy writer.
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    #[doc(hidden)]
    pub async fn commit_operation_receipt_for_test(
        &mut self,
        record: OperationRecord,
    ) -> Result<(), ServiceError> {
        self.ensure_command_ready()?;
        self.run(move |owner| {
            owner.stage_pending_operation(crate::service::PendingOperation {
                record,
                prune_before_unix_seconds: 0,
                records: Vec::new(),
                expected_record_count: 0,
                history: ratahq_store::BusinessHistoryWrite {
                    events: Vec::new(),
                    retention_before_unix_seconds: 0,
                    registration_archive: None,
                },
            })
        })
        .await
    }

    /// The oracle against the installed live components and the store's own rows; see
    /// [`crate::authority_rows::AuthorityState::assert_matches_live`]. A store already moved
    /// past this writer's revision (another writer in a test) is not this writer's divergence,
    /// and is not compared.
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    async fn assert_authority_shadow(&self) {
        let Some(revision) = self.revision else {
            return;
        };
        let stored = if self.authority.oracle_reads_store_at(revision) {
            match self
                .store
                .authority_snapshot(
                    &self.operator,
                    AuthoritySnapshotLimits {
                        max_entity_rows: u64::MAX,
                        max_token_rows: u64::MAX,
                    },
                )
                .await
            {
                Ok(AuthoritySnapshotRead::Complete(snapshot)) => {
                    match snapshot.head.as_ref().map(|head| head.revision) {
                        Some(stored_revision) if stored_revision == revision => Some(snapshot),
                        Some(stored_revision) if stored_revision > revision => None,
                        _ => panic!("authority oracle: the store lost the installed revision"),
                    }
                }
                other => panic!("authority oracle: the store's rows could not be read: {other:?}"),
            }
        } else {
            None
        };
        self.authority.assert_matches_live(
            self.service.core.custody(),
            self.operator.as_str(),
            &self.handle_key,
            &crate::authority_rows::ComponentBases::of(&self.service.core),
            revision,
            stored,
        );
    }

    /// Read-only access to the service. Available even when poisoned: reading state that is
    /// about to be discarded is how an operator works out what was lost.
    pub fn service(&self) -> &RataHqService {
        &self.service
    }

    /// Return the service-held MAC key used by the API adapter to authenticate opaque history
    /// cursors. It remains derived from deployment custody and is never persisted or exposed on
    /// the wire; replicas with the same custody can therefore share pagination cursors.
    pub fn consumer_history_cursor_mac(&self) -> crate::custody::ConsumerHistoryCursorMac {
        self.service.consumer_history_cursor_mac()
    }

    /// Whether business operations must refuse, including while a commit is unresolved.
    pub fn is_poisoned(&self) -> bool {
        self.health.status() != PersistenceStatus::Ready
    }

    /// Shared, read-only lifecycle observation without taking the service lock.
    pub fn health(&self) -> PersistenceHealth {
        self.health.clone()
    }

    /// Enter the unresolved write window for the sealed `target` revision; only successful
    /// installation restores readiness. The generation is registered before health changes,
    /// so an exhausted counter refuses without starting a write.
    fn begin_commit(&self, target: SnapshotRevision) -> Result<InFlightCommit<S>, ServiceError> {
        let (generation, displaced) = self.reads.register_commit(target)?;
        if let Some(displaced) = displaced {
            displaced.settle(CommitOutcome::Unpublished);
        }
        self.health
            .0
            .store(PersistenceStatus::Committing as u8, Ordering::SeqCst);
        Ok(InFlightCommit {
            health: self.health(),
            reads: self.reads.clone(),
            generation,
            target,
        })
    }

    fn ensure_not_poisoned(&self) -> Result<(), ServiceError> {
        if self.is_poisoned() {
            Err(ServiceError::Poisoned)
        } else {
            Ok(())
        }
    }

    fn clear_poisoned(&self) {
        self.health
            .0
            .store(PersistenceStatus::Ready as u8, Ordering::SeqCst);
    }

    /// Leave the unresolved write window after a failed durable write.
    ///
    /// [`ServiceError::PersistenceRetryable`] and the store's explicit idempotency conflict —
    /// both proven pre-commit refusals — restore readiness. The candidate was staged on a
    /// checkpointed service and never installed, and `self.revision` was not advanced, so live
    /// memory is exactly the pre-command durable state. Every other failure is left to the
    /// in-flight guard, which poisons.
    fn settle_failed_write(&self, error: ServiceError) -> ServiceError {
        let safe_idempotency_conflict = matches!(
            error,
            ServiceError::ConsumerRefused {
                code: "idempotency-conflict",
                ..
            }
        );
        if matches!(error, ServiceError::PersistenceRetryable { .. }) || safe_idempotency_conflict {
            self.clear_poisoned();
        }
        error
    }

    /// The durable revision this service last saw.
    pub fn revision(&self) -> Option<SnapshotRevision> {
        self.revision
    }

    /// Publish the exact locally approved epoch-one registry plan and return its durable receipt.
    ///
    /// Startup must have fixed a [`LocalGenesisApproval`] whose attempt and canonical complete-
    /// plan digest exactly match this call. Only after that comparison succeeds is the private,
    /// invocation-local capability minted and synchronously consumed. The approval is local
    /// operator configuration; it is not external custody or an independent governance proof.
    ///
    /// `now` is supplied by the caller and is used only as an evaluation value for plan and
    /// credential boundaries. This local service samples no wall clock and does not claim that
    /// the supplied value is trusted; deployment must provide that trust.
    ///
    /// The registry transition is staged on a detached clone and written with every other
    /// service component's rows at revision 1 under a signed head. The write or exact head
    /// readback must return that same revision.
    /// The original receipt remains stable across later writes and restart.
    ///
    /// The live service is
    /// updated only after the store acknowledges the write or exact-byte readback proves it.
    /// The instance enters Committing before the first store await, so cancellation cannot leave an
    /// apparently healthy service whose durable outcome is unknown.
    pub async fn genesis(
        &mut self,
        plan: GenesisRegistryPlan,
        attempt: AttemptId,
        now: UnixSeconds,
    ) -> Result<DurableGenesisReceipt, ServiceError> {
        self.ensure_not_poisoned()?;

        let plan_digest = plan.canonical_digest()?;
        let capability = self.approve_genesis(&attempt, &plan_digest)?;
        let publication_revision = self.genesis_publication_revision()?;
        let (candidate, owner, already_completed) =
            self.stage_genesis_candidate(plan, attempt, now, publication_revision, capability)?;

        if already_completed {
            return Ok(DurableGenesisReceipt {
                owner,
                publication_revision,
            });
        }

        // Genesis is the first staged commit, with no expected revision: every row of the
        // staged state is an insert at revision 1.
        let staged_authority = {
            let core = &self.service.core;
            let components = crate::authority_rows::ComponentBases {
                registry: &candidate,
                ..crate::authority_rows::ComponentBases::of(core)
            };
            let input = crate::authority_rows::CommitInput {
                changes: crate::authority_rows::full_changes(&components),
                scalars: core.client_authority().head_scalars(),
            };
            self.authority
                .stage(core.custody(), &self.operator, publication_revision, input)?
        };
        let stored = SealedServiceSnapshot {
            snapshot_bytes: staged_authority.head_bytes().to_vec(),
        };
        let rows = CommitRows::of(staged_authority.durable());
        rows.preflight(&stored, self.revision)?;

        // Deliberately before the first await. Dropping this future at any persistence await
        // leaves the detached candidate uninstalled and this instance stopped.
        let _in_flight = self.begin_commit(publication_revision)?;
        let revision = self
            .persist_exact_service_snapshot(&stored, rows.view())
            .await
            .map_err(|error| self.settle_failed_write(error))?;
        drop(rows);
        if revision != publication_revision {
            return Err(ServiceError::GenesisPublicationRevisionMismatch {
                expected: publication_revision,
                found: revision,
            });
        }

        self.service.install_genesis_registry(candidate);
        self.authority.install(staged_authority);
        self.revision = Some(revision);
        #[cfg(any(test, feature = "authority-shadow-oracle"))]
        self.assert_authority_shadow().await;
        self.publish_read_authority();
        self.clear_poisoned();
        Ok(DurableGenesisReceipt {
            owner,
            publication_revision: revision,
        })
    }

    fn stage_genesis_candidate(
        &self,
        plan: GenesisRegistryPlan,
        attempt: AttemptId,
        now: UnixSeconds,
        publication_revision: SnapshotRevision,
        capability: GenesisCapability,
    ) -> Result<
        (
            ratahq_tenancy::ApplicationRegistry,
            GenesisOwnerReceipt,
            bool,
        ),
        ServiceError,
    > {
        let plan_digest = plan.canonical_digest()?;
        capability.consume(&attempt, &plan_digest)?;

        let already_completed = self.service.registry().genesis_disposition().is_some();
        let mut candidate = self.service.core.registry_checkpoint();
        let owner = candidate.stage_genesis_registry(GenesisRegistryRequest {
            plan,
            attempt,
            expected_plan_digest: plan_digest,
            publication_revision: GenesisPublicationRevision::new(publication_revision.0)?,
            now,
        })?;
        Ok((candidate, owner, already_completed))
    }

    /// Validate local startup intent before minting the private invocation capability.
    fn approve_genesis(
        &self,
        attempt: &AttemptId,
        plan_digest: &GenesisPlanDigest,
    ) -> Result<GenesisCapability, ServiceError> {
        let approval = self
            .genesis_approval
            .as_ref()
            .ok_or(ServiceError::GenesisApprovalMissing)?;
        if approval.attempt() != attempt || approval.plan_digest() != plan_digest {
            return Err(ServiceError::GenesisApprovalMismatch);
        }
        Ok(GenesisCapability::issue(
            attempt.clone(),
            plan_digest.clone(),
        ))
    }

    /// Genesis creates revision 1 only; completed dispositions retain their original revision
    /// for idempotent replay after later writes or restart.
    fn genesis_publication_revision(&self) -> Result<SnapshotRevision, ServiceError> {
        if let Some(disposition) = self.service.registry().genesis_disposition() {
            return Ok(SnapshotRevision(disposition.publication_revision().get()));
        }
        match self.revision {
            None => Ok(SnapshotRevision(1)),
            Some(_) => Err(ServiceError::GenesisRequired),
        }
    }

    /// Cheap read-only filter for a token exchange, run under the caller's lock before
    /// [`Self::commit`] stages the exchange. It refuses exactly where the staged exchange would
    /// (readiness, registration, serving state, assertion) without sealing state; success
    /// authorizes nothing and the committed exchange repeats every check.
    pub fn preverify_client_assertion(
        &self,
        request: crate::client_auth::ClientAssertionRequest<'_>,
        now: u64,
    ) -> Result<(), ServiceError> {
        self.ensure_command_ready()?;
        self.service.preverify_client_assertion(request, now)
    }

    /// Token issuance repeats authentication inside the durable command.
    pub async fn exchange_client_assertion(
        &mut self,
        request: crate::client_auth::ClientAssertionRequest<'_>,
        entropy: crate::client_auth::TokenEntropy,
        now: u64,
    ) -> Result<crate::client_auth::TokenOutcome, ServiceError> {
        self.preverify_client_assertion(request.clone(), now)?;
        self.run(|owner| owner.exchange_client_assertion(request, entropy, now))
            .await
    }

    /// Run one command, then make its effect durable.
    ///
    /// A command that refuses changes nothing, so nothing is written and the service is not
    /// poisoned: only a command that took effect can leave memory ahead of the store.
    /// A fresh service must cross typed genesis before ordinary durable commands.
    pub async fn commit<Outcome>(
        &mut self,
        command: impl FnOnce(&mut RataHqService) -> Result<Outcome, ServiceError>,
    ) -> Result<Outcome, ServiceError> {
        self.ensure_command_ready()?;
        self.run(command).await
    }

    fn ensure_command_ready(&self) -> Result<(), ServiceError> {
        self.ensure_not_poisoned()?;
        if self.service.registry().requires_genesis() {
            return Err(ServiceError::GenesisRequired);
        }
        Ok(())
    }

    pub async fn onboard_workload(
        &mut self,
        presented_token: &str,
        command: ManagementOnboardingCommand,
        now: u64,
    ) -> Result<OperationView<OnboardingResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self
            .service
            .core
            .prepare_onboarding(presented_token, command, now)?;
        self.run_consumer_operation(prepared, now, RataHqService::onboard_workload)
            .await
    }

    /// Enrol one application-local account through the workload bearer.  The identity
    /// command is staged and committed with the ordinary authority snapshot, and exact
    /// idempotency replays are returned from the operation receipt without another write.
    pub async fn enrol_member(
        &mut self,
        presented_token: &str,
        command: crate::consumer::EnrolMemberCommand,
        now: u64,
    ) -> Result<crate::consumer::OperationView<crate::consumer::EnrolledMemberResult>, ServiceError>
    {
        self.ensure_command_ready()?;
        let prepared = self
            .service
            .core
            .prepare_enrol_member(presented_token, command, now)?;
        self.run_consumer_operation(prepared, now, RataHqService::enrol_member)
            .await
    }

    pub async fn file_registration_request(
        &mut self,
        presented_token: &str,
        command: RegistrationFilingCommand,
        now: u64,
    ) -> Result<OperationView<RegistrationFilingResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared =
            self.service
                .core
                .prepare_registration_filing(presented_token, command, now)?;
        self.run_consumer_operation(prepared, now, RataHqService::file_registration_request)
            .await
    }

    pub async fn decide_registration_request(
        &mut self,
        presented_token: &str,
        command: RegistrationDecisionCommand,
        now: u64,
    ) -> Result<OperationView<RegistrationDecisionResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared =
            self.service
                .core
                .prepare_registration_decision(presented_token, command, now)?;
        if self
            .service
            .core
            .registration_request_for_tenant(
                &prepared.command().request_id,
                &prepared.workload().tenant_id,
                now,
            )?
            .is_none()
        {
            // Decided requests leave the bounded live queue before their receipts expire.
            // The archive supplies ownership for replay only; applying a new decision still
            // requires a live request in the synchronous service.
            let archive = self
                .store
                .get_registration_archive(&self.operator, &prepared.command().request_id)
                .await
                .map_err(|error| ServiceError::DurableStateUnreadable {
                    detail: error.to_string(),
                })?
                .ok_or_else(ReadCore::registration_request_not_found)?;
            ratahq_store::check_registration_archive(&archive).map_err(|error| {
                ServiceError::DurableStateUnreadable {
                    detail: error.to_string(),
                }
            })?;
            if archive.operator_principal != self.operator.as_str()
                || archive.request_id != prepared.command().request_id
            {
                return Err(ServiceError::DurableStateUnreadable {
                    detail: "registration archive identity disagrees with its lookup key"
                        .to_owned(),
                });
            }
            if archive.scope_tenant_id.as_deref() != Some(&prepared.workload().tenant_id) {
                return Err(ReadCore::registration_request_not_found());
            }
        }
        self.run_consumer_operation(prepared, now, RataHqService::decide_registration_request)
            .await
    }

    /// Open an identity resolution case as the separately accountable adjudicator.
    pub async fn open_identity_resolution_case(
        &mut self,
        presented_token: &str,
        command: crate::consumer::OpenResolutionCaseCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::ResolutionCaseOpenedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_open_resolution_case(
            presented_token,
            command.with_operator_principal(self.operator.to_string()),
            now,
        )?;
        self.run_consumer_operation(prepared, now, RataHqService::open_identity_resolution_case)
            .await
    }

    /// Close the person's open identity resolution case as the adjudicator.
    pub async fn close_identity_resolution_case(
        &mut self,
        presented_token: &str,
        command: crate::consumer::CloseResolutionCaseCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::ResolutionCaseClosedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_close_resolution_case(
            presented_token,
            command.with_operator_principal(self.operator.to_string()),
            now,
        )?;
        self.run_consumer_operation(prepared, now, RataHqService::close_identity_resolution_case)
            .await
    }

    /// Canonicalize a provisional person as the adjudicator.
    pub async fn canonicalize_identity_person(
        &mut self,
        presented_token: &str,
        command: crate::consumer::CanonicalizePersonCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::PersonCanonicalizedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_canonicalize_person(
            presented_token,
            command.with_operator_principal(self.operator.to_string()),
            now,
        )?;
        self.run_consumer_operation(prepared, now, RataHqService::canonicalize_identity_person)
            .await
    }

    /// Register one provider route as the caller tenant's administrator.
    pub async fn register_provider_route(
        &mut self,
        presented_token: &str,
        command: crate::consumer::RegisterProviderRouteCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::ProviderRouteRegisteredResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared =
            self.service
                .core
                .prepare_register_provider_route(presented_token, command, now)?;
        self.run_consumer_operation(prepared, now, RataHqService::register_provider_route)
            .await
    }

    /// Replace one provider route's pinned key set with a new version.
    pub async fn rotate_provider_route_keys(
        &mut self,
        presented_token: &str,
        command: crate::consumer::RotateProviderRouteKeysCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::ProviderRouteKeysRotatedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared =
            self.service
                .core
                .prepare_rotate_provider_route_keys(presented_token, command, now)?;
        self.run_consumer_operation(prepared, now, RataHqService::rotate_provider_route_keys)
            .await
    }

    /// Record the keys a provider published at a route's registered address. A refresh
    /// that leaves the route as it is writes nothing.
    pub async fn refresh_provider_route_keys(
        &mut self,
        application: &str,
        route: &str,
        keys: Vec<ratahq_identity::PinnedKey>,
        now: u64,
    ) -> Result<ratahq_identity::ProviderKeyRefresh, ServiceError> {
        self.ensure_command_ready()?;
        if let Some(refresh) =
            self.service
                .core
                .provider_key_refresh_without_change(application, route, &keys, now)?
        {
            return Ok(refresh);
        }
        self.run(|service| service.refresh_provider_route_keys(application, route, keys, now))
            .await
    }

    /// Withdraw one provider route. Terminal.
    pub async fn withdraw_provider_route(
        &mut self,
        presented_token: &str,
        command: crate::consumer::WithdrawProviderRouteCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::ProviderRouteWithdrawnResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared =
            self.service
                .core
                .prepare_withdraw_provider_route(presented_token, command, now)?;
        self.run_consumer_operation(prepared, now, RataHqService::withdraw_provider_route)
            .await
    }

    /// Complete a person's begun recovery as the adjudicator (P4): after the quarantine,
    /// uncontested, and never by the adjudicator who recorded the compromise it answers.
    pub async fn complete_identity_recovery(
        &mut self,
        presented_token: &str,
        command: crate::consumer::CompleteRecoveryCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::RecoveryCompletedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_complete_recovery(
            presented_token,
            command.with_operator_principal(self.operator.to_string()),
            now,
        )?;
        self.run_consumer_operation(prepared, now, RataHqService::complete_identity_recovery)
            .await
    }

    /// Record a compromise of one person's control as the adjudicator (narrowing only).
    pub async fn compromise_identity_person(
        &mut self,
        presented_token: &str,
        command: crate::consumer::CompromisePersonCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::PersonCompromisedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_compromise_person(
            presented_token,
            command.with_operator_principal(self.operator.to_string()),
            now,
        )?;
        let subject = ratahq_engine::SubjectId::new(prepared.command().subject.clone());
        let view = self
            .run_consumer_operation(prepared, now, RataHqService::compromise_identity_person)
            .await?;
        if let Ok(subject) = subject {
            self.list_closed_access(&subject).await?;
        }
        Ok(view)
    }

    /// File a dual-control merge proposal as one adjudicator. Nothing in the register changes.
    pub async fn propose_identity_merge(
        &mut self,
        presented_token: &str,
        command: crate::consumer::ProposeMergeCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::IdentityProposalFiledResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_propose_merge(
            presented_token,
            command.with_operator_principal(self.operator.to_string()),
            now,
        )?;
        self.run_consumer_operation(prepared, now, RataHqService::propose_identity_merge)
            .await
    }

    /// File a dual-control split proposal as one adjudicator. Nothing in the register changes.
    pub async fn propose_identity_split(
        &mut self,
        presented_token: &str,
        command: crate::consumer::ProposeSplitCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::IdentityProposalFiledResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_propose_split(
            presented_token,
            command.with_operator_principal(self.operator.to_string()),
            now,
        )?;
        self.run_consumer_operation(prepared, now, RataHqService::propose_identity_split)
            .await
    }

    /// Approve a proposal as a second, distinct adjudicator, applying its frozen payload.
    pub async fn approve_identity_proposal(
        &mut self,
        presented_token: &str,
        command: crate::consumer::DecideProposalCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::IdentityProposalApprovedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_decide_proposal(
            presented_token,
            command.with_operator_principal(self.operator.to_string()),
            now,
        )?;
        // What waited for a split closes in the commit that makes it.
        let waiting = Arc::clone(&self.waiting_closures);
        let view = self
            .run_consumer_operation(prepared, now, |service, prepared, now| {
                let view = service.approve_identity_proposal(prepared, now)?;
                if matches!(
                    view.result.0.proposal.payload,
                    crate::client_auth::IdentityProposalPayload::Split(_)
                ) {
                    waiting.apply(service, now)?;
                }
                Ok(view)
            })
            .await?;
        if let Some(list) = &self.removals
            && let crate::client_auth::IdentityProposalPayload::Split(split) =
                &view.result.0.proposal.payload
        {
            let merge = self
                .service
                .identity()
                .merge_record(&split.merge_case)
                .ok_or_else(|| ServiceError::RemovalsRefused {
                    detail: "the approved split has no merge record".to_owned(),
                })?;
            list.append(list.split(merge)).await?;
            for holder in waiting.holders(self.service.identity()) {
                self.list_closed_access(&holder).await?;
            }
        }
        Ok(view)
    }

    /// Withdraw one's own proposal.
    pub async fn withdraw_identity_proposal(
        &mut self,
        presented_token: &str,
        command: crate::consumer::DecideProposalCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::IdentityProposalWithdrawnResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_decide_proposal(
            presented_token,
            command.with_operator_principal(self.operator.to_string()),
            now,
        )?;
        self.run_consumer_operation(prepared, now, RataHqService::withdraw_identity_proposal)
            .await
    }

    /// Refuse another adjudicator's proposal.
    pub async fn refuse_identity_proposal(
        &mut self,
        presented_token: &str,
        command: crate::consumer::DecideProposalCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::IdentityProposalRefusedResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_decide_proposal(
            presented_token,
            command.with_operator_principal(self.operator.to_string()),
            now,
        )?;
        self.run_consumer_operation(prepared, now, RataHqService::refuse_identity_proposal)
            .await
    }

    pub async fn manage_client_lifecycle(
        &mut self,
        presented_token: &str,
        command: ClientLifecycleCommand,
        now: u64,
    ) -> Result<OperationView<ClientLifecycleResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self
            .service
            .core
            .prepare_client_lifecycle(presented_token, command, now)?;
        self.run_consumer_operation(prepared, now, RataHqService::manage_client_lifecycle)
            .await
    }

    pub async fn manage_application_lifecycle(
        &mut self,
        presented_token: &str,
        command: ApplicationLifecycleCommand,
        now: u64,
    ) -> Result<OperationView<ApplicationLifecycleResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared =
            self.service
                .core
                .prepare_application_lifecycle(presented_token, command, now)?;
        self.run_consumer_operation(prepared, now, RataHqService::manage_application_lifecycle)
            .await
    }

    /// Give the operator's own client one more year from now. Trusted seam for the
    /// `ratahq-api operator-access renew` command: no route calls it. The rules are those of a
    /// product's renewal: only in the last 60 days, never for ended or disabled access.
    pub async fn renew_operator_access(
        &mut self,
        now: u64,
    ) -> Result<OperationView<ClientLifecycleResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_operator_renewal(now)?;
        self.run_consumer_operation(prepared, now, RataHqService::manage_client_lifecycle)
            .await
    }

    pub async fn submit_typed_claim(
        &mut self,
        presented_token: &str,
        command: SubmitTypedClaimCommand,
        now: u64,
    ) -> Result<OperationView<TypedClaimResult>, ServiceError> {
        let mut timing = ratahq_telemetry::Timing::start("typed-claim");
        self.ensure_command_ready()?;
        let prepared = self
            .service
            .core
            .prepare_typed_claim(presented_token, command, now)?;
        let claim_key = contribution_key(prepared.workload(), &prepared.command().claim.claim_id);
        let subject_key = contribution_key(
            prepared.workload(),
            &prepared.command().claim.envelope.subject,
        );
        // The receipt lookup and the two claim lookups are independent read-only SELECTs.
        // They run concurrently so a claim submission holds the single-writer service lock
        // for one store round-trip instead of two. Precedence is unchanged: a receipt-lookup
        // failure or an existing receipt decides the request before any claim-lookup
        // outcome is consulted, and a claim-lookup failure wins over a subject-lookup
        // failure, exactly as the previous sequential awaits produced. A claim lookup that
        // was not needed only costs a read.

        timing.mark("prepare");
        let writer_reads = self.store.writer_routed();
        let (existing, (claim_outcome, subject_outcome)) = timing
            .observe(
                "pre-read",
                join_reads(
                    self.existing_consumer_operation(&prepared, now),
                    join_reads(
                        writer_reads.latest_contribution_record(
                            &self.operator,
                            ContributionRecordKind::Claim,
                            &claim_key,
                        ),
                        writer_reads.first_contribution_record_in_scope(
                            &self.operator,
                            ContributionRecordKind::Claim,
                            &subject_key,
                        ),
                    ),
                ),
            )
            .await;

        if let Some(original) = existing? {
            return Ok(original);
        }
        let claim = claim_outcome.map_err(|error| ServiceError::DurableStateUnreadable {
            detail: error.to_string(),
        })?;
        let first_subject_claim =
            subject_outcome.map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            })?;
        let rows = TypedClaimRows {
            claim_key,
            subject_key,
            claim,
            first_subject_claim,
        };
        self.run(move |service| service.submit_typed_claim(prepared, rows, now))
            .await
    }

    pub async fn submit_contribution_lifecycle_event(
        &mut self,
        presented_token: &str,
        command: SubmitLifecycleEventCommand,
        now: u64,
    ) -> Result<OperationView<LifecycleEventResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_contribution_lifecycle_event(
            presented_token,
            command,
            now,
        )?;
        let claim_key = contribution_key(
            prepared.workload(),
            &prepared.command().event.target_claim_id,
        );
        let event_key = contribution_key(prepared.workload(), &prepared.command().event.event_id);
        let replacement_key = (prepared.command().event.kind
            == crate::consumer::ContributionLifecycleKind::Supersession)
            .then(|| {
                prepared
                    .command()
                    .event
                    .replacement_claim_id
                    .as_deref()
                    .map(|replacement_id| contribution_key(prepared.workload(), replacement_id))
            })
            .flatten();
        // Overlap independent probes while holding the single-writer service lock. A
        // supersession issues four probes against the three-connection writer pool, so
        // bounded queueing can require a second round trip. Error precedence remains:
        // receipt, target claim, event (when claim exists), then replacement (when the
        // claim exists and event is absent).
        let writer_reads = self.store.writer_routed();
        let (existing, (claim_outcome, (event_outcome, replacement_outcome))) = join_reads(
            self.existing_consumer_operation(&prepared, now),
            join_reads(
                writer_reads.latest_contribution_record(
                    &self.operator,
                    ContributionRecordKind::Claim,
                    &claim_key,
                ),
                join_reads(
                    writer_reads.latest_contribution_record(
                        &self.operator,
                        ContributionRecordKind::Event,
                        &event_key,
                    ),
                    async {
                        match &replacement_key {
                            Some(key) => Some(
                                writer_reads
                                    .latest_contribution_record(
                                        &self.operator,
                                        ContributionRecordKind::Claim,
                                        key,
                                    )
                                    .await,
                            ),
                            None => None,
                        }
                    },
                ),
            ),
        )
        .await;
        if let Some(original) = existing? {
            return Ok(original);
        }
        let claim = claim_outcome.map_err(|error| ServiceError::DurableStateUnreadable {
            detail: error.to_string(),
        })?;
        let event = if claim.is_some() {
            event_outcome.map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            })?
        } else {
            None
        };
        let replacement_claim = if claim.is_some() && event.is_none() {
            match replacement_outcome {
                Some(outcome) => outcome.map_err(|error| ServiceError::DurableStateUnreadable {
                    detail: error.to_string(),
                })?,
                None => None,
            }
        } else {
            None
        };
        let rows = LifecycleEventRows {
            claim_key,
            event_key,
            claim,
            event,
            replacement_claim,
            by_person: false,
        };
        self.run(move |service| service.submit_contribution_lifecycle_event(prepared, rows, now))
            .await
    }

    pub async fn register_owner_presentation_grant(
        &mut self,
        presented_token: &str,
        command: crate::consumer::RegisterOwnerPresentationGrantCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::OwnerPresentationGrantResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared =
            self.service
                .core
                .prepare_owner_presentation_grant(presented_token, command, now)?;
        self.run_consumer_operation(prepared, now, |service, prepared, now| {
            service.register_owner_presentation_grant(
                prepared,
                crate::consumer::Permits::Application,
                now,
            )
        })
        .await
    }

    pub async fn withdraw_owner_presentation_grant(
        &mut self,
        presented_token: &str,
        command: crate::consumer::WithdrawOwnerPresentationGrantCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::OwnerPresentationGrantWithdrawResult>, ServiceError>
    {
        self.ensure_command_ready()?;
        let prepared = self
            .service
            .core
            .prepare_owner_presentation_grant_withdraw(presented_token, command, now)?;
        self.run_consumer_operation(
            prepared,
            now,
            RataHqService::withdraw_owner_presentation_grant,
        )
        .await
    }

    pub async fn supersede_owner_presentation_grant(
        &mut self,
        presented_token: &str,
        command: crate::consumer::SupersedeOwnerPresentationGrantCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::OwnerPresentationGrantSupersededResult>, ServiceError>
    {
        self.ensure_command_ready()?;
        let prepared = self
            .service
            .core
            .prepare_owner_presentation_grant_supersede(presented_token, command, now)?;
        self.run_consumer_operation(
            prepared,
            now,
            RataHqService::supersede_owner_presentation_grant,
        )
        .await
    }

    pub async fn narrow_owner_presentation_grant(
        &mut self,
        presented_token: &str,
        command: crate::consumer::NarrowOwnerPresentationGrantCommand,
        now: u64,
    ) -> Result<OperationView<crate::consumer::OwnerPresentationGrantNarrowedResult>, ServiceError>
    {
        self.ensure_command_ready()?;
        let prepared = self.service.core.prepare_owner_presentation_grant_narrow(
            presented_token,
            command,
            now,
        )?;
        self.run_consumer_operation(
            prepared,
            now,
            RataHqService::narrow_owner_presentation_grant,
        )
        .await
    }

    /// Lookup is read-only: cancellation here cannot leave an unpublished mutation. Only an
    /// absent receipt enters run(), whose write guard starts before its first store-write await.
    async fn run_consumer_operation<C: serde::Serialize, T: serde::de::DeserializeOwned>(
        &mut self,
        prepared: PreparedConsumerOperation<C>,
        now: u64,
        apply: impl FnOnce(
            &mut RataHqService,
            PreparedConsumerOperation<C>,
            u64,
        ) -> Result<OperationView<T>, ServiceError>,
    ) -> Result<OperationView<T>, ServiceError> {
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok(original);
        }
        self.run(move |service| apply(service, prepared, now)).await
    }

    async fn existing_consumer_operation<C: serde::Serialize, T: serde::de::DeserializeOwned>(
        &self,
        prepared: &PreparedConsumerOperation<C>,
        now: u64,
    ) -> Result<Option<OperationView<T>>, ServiceError> {
        let replay_cutoff = self
            .service
            .core
            .client_authority()
            .operation_replay_cutoff(now)?;
        if let Some(original) = self
            .store
            .get_operation(&self.operator, prepared.key())
            .await
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            })?
            // An expired row the amortized purge has not reached yet neither replays nor
            // conflicts: the store releases its lookup key on the commit, so a changed semantic
            // generation proceeds as new. An exact semantic retry still collides with its
            // retained history identity and is refused before publication.
            .filter(|original| original.created_at_unix_seconds >= replay_cutoff)
        {
            let keys = crate::authority_rows::integrity_keys(self.service.core.custody())?;
            keys.verify_receipt_mac(self.operator.as_str(), &original)?;
            let same_registration_retry =
                prepared.key().operation_kind.starts_with("registration-")
                    && prepared.fingerprint_with_created_at(original.created_at_unix_seconds)?
                        == original.semantic_fingerprint_sha256;
            if original.semantic_fingerprint_sha256 != prepared.fingerprint()
                && !same_registration_retry
            {
                return Err(ServiceError::ConsumerRefused {
                    code: "idempotency-conflict",
                    detail: "the operation key already names different meaning".to_owned(),
                });
            }
            return crate::consumer::decode_operation_view(original.result_bytes).map(Some);
        }
        Ok(None)
    }

    async fn run<Outcome>(
        &mut self,
        command: impl FnOnce(&mut RataHqService) -> Result<Outcome, ServiceError>,
    ) -> Result<Outcome, ServiceError> {
        #[cfg(any(test, feature = "authority-shadow-oracle"))]
        let before = (self.revision, self.authority.fingerprint());
        let result = self.stage_and_commit(command).await;
        // A command that installed nothing (refused, rolled back, failed or an exact replay)
        // must leave the integrity state and the written rows exactly as they were.
        #[cfg(any(test, feature = "authority-shadow-oracle"))]
        if self.revision == before.0 {
            assert!(
                self.authority.fingerprint() == before.1,
                "authority state moved on a command that installed nothing: {:?}",
                result.as_ref().err()
            );
        }
        result
    }

    async fn stage_and_commit<Outcome>(
        &mut self,
        command: impl FnOnce(&mut RataHqService) -> Result<Outcome, ServiceError>,
    ) -> Result<Outcome, ServiceError> {
        let mut timing = ratahq_telemetry::Timing::start("persist-command");
        self.ensure_not_poisoned()?;

        let current_revision = self.revision.ok_or_else(|| ServiceError::StartRefused {
            detail: "a complete service command cannot be staged without a durable revision"
                .to_owned(),
        })?;
        // The store assigns at most `MAX_AUTHORITY_REVISION`; the service refuses the same step
        // early.
        let candidate_revision = current_revision
            .0
            .checked_add(1)
            .filter(|next| *next <= ratahq_store::MAX_AUTHORITY_REVISION)
            .map(SnapshotRevision)
            .ok_or_else(|| ServiceError::PersistenceFailed {
                detail: format!("durable revision {current_revision} cannot be advanced"),
            })?;

        timing.mark("capacity");
        let (outcome, mut components, pending_operation) = self.service.stage_command(command)?;
        // Live memory is back at the pre-command state, so a refusal from here on is an
        // ordinary error: the working components and the staged advance drop together
        // (design section 12, F2).
        let (staged_authority, memberships) = {
            let core = &self.service.core;
            let scalars = components
                .client_auth
                .as_deref()
                .unwrap_or(core.client_authority())
                .head_scalars();
            let changes = crate::authority_rows::take_changes(
                &crate::authority_rows::ComponentBases::of(core),
                crate::authority_rows::WorkingComponents {
                    identity: components.identity.as_mut(),
                    registry: components.registry.as_mut(),
                    client_auth: components.client_auth.as_mut(),
                    owner_grants: components.owner_grants.as_mut(),
                },
            );
            // A change set that could not be captured refuses the command below.
            let memberships = changes
                .as_ref()
                .map(crate::authority_integrity::AuthorityChanges::written_memberships)
                .unwrap_or_default();
            let staged = self.authority.stage(
                core.custody(),
                &self.operator,
                candidate_revision,
                crate::authority_rows::CommitInput { changes, scalars },
            )?;
            (staged, memberships)
        };

        timing.mark("stage");
        let stored = SealedServiceSnapshot {
            snapshot_bytes: staged_authority.head_bytes().to_vec(),
        };
        // The store's input gate before any poison: a commit it would refuse is an ordinary
        // error, live memory stays at the pre-command state, and the next command proceeds.
        // Only an attempted durable write may poison.
        let rows = CommitRows::of(staged_authority.durable());
        rows.preflight(&stored, Some(current_revision))?;

        timing.mark("serialize-preflight");
        if let Some(pending) = &pending_operation {
            ratahq_store::check_operation(&pending.record).map_err(|error| {
                ServiceError::PersistenceFailed {
                    detail: format!("operation record is not publishable: {error}"),
                }
            })?;
            for record in &pending.records {
                ratahq_store::check_contribution_record(record).map_err(|error| {
                    ServiceError::PersistenceFailed {
                        detail: format!("contribution record is not publishable: {error}"),
                    }
                })?;
            }
            self.reject_existing_history_identity(pending).await?;
        }

        // Deliberately before the first await. Cancellation leaves live memory at the
        // pre-command state and this wrapper poisoned until restart settles the durable outcome.

        timing.mark("history-probe");
        let _in_flight = self.begin_commit(candidate_revision)?;
        let persisted = timing
            .observe("store-commit", async {
                if let Some(pending) = &pending_operation {
                    self.persist_atomic_service_operation(
                        &stored,
                        rows.view(),
                        pending,
                        current_revision,
                        candidate_revision,
                    )
                    .await
                } else {
                    self.persist_exact_service_snapshot(&stored, rows.view())
                        .await
                }
            })
            .await;
        drop(rows);
        let revision = persisted.map_err(|error| self.settle_failed_write(error))?;
        if revision == current_revision {
            self.clear_poisoned();
            return Ok(outcome);
        }
        if revision != candidate_revision {
            return Err(ServiceError::PersistenceConflict {
                detail: format!(
                    "the authority head was staged for revision {candidate_revision} but the \
                     store returned revision {revision}"
                ),
            });
        }
        self.service.install_staged_components(*components);
        self.authority.install(staged_authority);
        self.revision = Some(revision);
        #[cfg(any(test, feature = "authority-shadow-oracle"))]
        self.assert_authority_shadow().await;
        self.publish_read_authority();
        self.clear_poisoned();
        self.list_sign_ins(&memberships).await?;
        Ok(outcome)
    }

    /// A receipt may have passed its short replay horizon while its business-history event is
    /// still retained. Refuse that reused semantic identity before entering the commit window;
    /// otherwise the store's append-only event-id guard would correctly reject it only after the
    /// service had marked itself as committing. The store-side check remains authoritative for a
    /// concurrent writer; this read is the normal single-writer path and keeps the refusal a
    /// regular 409 without poisoning the service.
    async fn reject_existing_history_identity(
        &self,
        pending: &crate::service::PendingOperation,
    ) -> Result<(), ServiceError> {
        for event in &pending.history.events {
            let existing = self
                .store
                .writer_routed()
                .business_history_detail(&self.operator, &event.scope, &event.event_id, 0)
                .await
                .map_err(|error| ServiceError::DurableStateUnreadable {
                    detail: error.to_string(),
                })?;
            if let Some(existing) = existing {
                let keys = crate::authority_rows::integrity_keys(self.service.core.custody())?;
                keys.verify_history_mac(self.operator.as_str(), &existing)?;
                return Err(ServiceError::ConsumerRefused {
                    code: "idempotency-conflict",
                    detail: format!(
                        "operation history identity {} was already committed",
                        event.event_id
                    ),
                });
            }
        }
        Ok(())
    }

    async fn persist_atomic_service_operation(
        &mut self,
        stored: &SealedServiceSnapshot,
        rows: CommitRowsView<'_>,
        pending: &crate::service::PendingOperation,
        current_revision: SnapshotRevision,
        candidate_revision: SnapshotRevision,
    ) -> Result<SnapshotRevision, ServiceError> {
        let keys = crate::authority_rows::integrity_keys(self.service.core.custody())?;
        let mut operation = pending.record.clone();
        operation.receipt_mac = Some(keys.receipt_mac(self.operator.as_str(), &operation));
        // The synchronous domain service does not own the persistence partition or the
        // candidate revision. Bind both at the final write seam so a staged archive cannot be
        // copied into another operator's partition or claim an uncommitted coverage revision.
        let mut history = pending.history.clone();
        if let Some(archive) = history.registration_archive.as_mut() {
            archive.operator_principal = self.operator.to_string();
            archive.coverage_revision = candidate_revision.0;
        }
        for event in &mut history.events {
            event.service_revision = candidate_revision.0;
            if event.coverage_revision == 0 {
                event.coverage_revision = candidate_revision.0;
            }
            event.history_mac = Some(keys.history_mac(self.operator.as_str(), event)?);
        }
        let mut last_error = String::new();
        // Set once any attempt failed after it may have sent COMMIT.
        let mut ambiguous = false;
        for _ in 0..MAX_WRITE_ATTEMPTS {
            match self
                .store
                .commit_authority(
                    &self.operator,
                    rows.commit(
                        stored,
                        Some(current_revision),
                        Some(OperationCommit {
                            operation: &operation,
                            prune_before_unix_seconds: pending.prune_before_unix_seconds,
                            records: &pending.records,
                            expected_record_count: pending.expected_record_count,
                            history: &history,
                        }),
                    ),
                )
                .await
            {
                Ok(AtomicServiceOperationOutcome::Committed { revision }) => return Ok(revision),
                Ok(AtomicServiceOperationOutcome::Existing {
                    revision,
                    operation: original,
                }) => {
                    return self
                        .reconcile_existing_operation(
                            (stored, rows),
                            &operation,
                            original.as_ref(),
                            current_revision,
                            candidate_revision,
                            revision,
                        )
                        .await;
                }
                Err(StoreError::IdempotencyConflict { key }) => {
                    return Err(ServiceError::ConsumerRefused {
                        code: "idempotency-conflict",
                        detail: format!(
                            "operation key {key} was already bound to different meaning"
                        ),
                    });
                }
                Err(
                    error
                    @ (StoreError::RevisionConflict { .. } | StoreError::RecordRefused { .. }),
                ) => {
                    return Err(ServiceError::PersistenceConflict {
                        detail: error.to_string(),
                    });
                }
                // The adapter proves this attempt's commit was never sent. That settles the
                // write only if no earlier attempt sent a COMMIT whose outcome is unknown: such
                // a commit can still land after a readback saw it absent (a stalled fsync or
                // replication wait), so after one the write stays ambiguous and poisons.
                Err(error @ StoreError::NotCommitted { .. }) => {
                    return Err(if ambiguous {
                        ServiceError::PersistenceUnobservable {
                            detail: format!(
                                "atomic publication was not committed on retry ({error}) after an \
                                 attempt with an unknown commit outcome: {last_error}"
                            ),
                        }
                    } else {
                        ServiceError::PersistenceRetryable {
                            detail: format!("atomic publication was not committed: {error}"),
                        }
                    });
                }
                Err(error) => {
                    ambiguous = true;
                    last_error = error.to_string();
                }
            }

            // Independent readback probes polled concurrently. The match below keeps
            // sequential error precedence: an operation-read failure wins when both
            // probes fail.
            let (observed_operation, observed_snapshot) = join_reads(
                self.store.get_operation(&self.operator, &operation.key),
                self.store.get_service_snapshot(&self.operator),
            )
            .await;
            // An expired row this write would have released is not this write's outcome.
            let observed_operation = observed_operation.map(|found| {
                found.filter(|original| {
                    original.created_at_unix_seconds >= pending.prune_before_unix_seconds
                })
            });
            match (observed_operation, observed_snapshot) {
                (Ok(Some(original)), Ok(Some(found)))
                    if original == operation
                        && found.revision == candidate_revision
                        && found.snapshot.snapshot_bytes == stored.snapshot_bytes =>
                {
                    return match self.token_rows_confirmed(rows, candidate_revision).await {
                        Ok(true) => Ok(candidate_revision),
                        Ok(false) => Err(ServiceError::PersistenceUnobservable {
                            detail: format!(
                                "atomic write failed ({last_error}); the store shows this head \
                                 but not this commit's token rows"
                            ),
                        }),
                        Err(error) => Err(ServiceError::PersistenceUnobservable {
                            detail: format!(
                                "atomic write failed ({last_error}) and the token readback \
                                 failed: {error}"
                            ),
                        }),
                    };
                }
                (Ok(None), Ok(Some(found))) if found.revision == current_revision => continue,
                (Ok(None), Ok(None)) if current_revision.0 == 0 => continue,
                (Err(operation_error), _) | (_, Err(operation_error)) => {
                    return Err(ServiceError::PersistenceUnobservable {
                        detail: format!(
                            "atomic write failed ({last_error}) and exact readback failed: {operation_error}"
                        ),
                    });
                }
                _ => {
                    return Err(ServiceError::PersistenceConflict {
                        detail: format!(
                            "atomic write failed ({last_error}) and readback did not match either the prior or candidate state"
                        ),
                    });
                }
            }
        }
        // Every attempt failed with an unknown commit outcome and each readback saw the prior
        // revision. A readback proves absence only at that instant, not that a sent COMMIT
        // will never land, so this stays ambiguous.
        Err(ServiceError::PersistenceFailed {
            detail: format!(
                "after {MAX_WRITE_ATTEMPTS} attempts with unknown commit outcomes the atomic \
                 publication was not observed: {last_error}"
            ),
        })
    }

    /// `staged` is the head this commit staged and the token rows it carries.
    async fn reconcile_existing_operation(
        &self,
        (stored, rows): (&SealedServiceSnapshot, CommitRowsView<'_>),
        operation: &OperationRecord,
        original: &OperationRecord,
        current_revision: SnapshotRevision,
        candidate_revision: SnapshotRevision,
        revision: SnapshotRevision,
    ) -> Result<SnapshotRevision, ServiceError> {
        let keys = crate::authority_rows::integrity_keys(self.service.core.custody())?;
        keys.verify_receipt_mac(self.operator.as_str(), original)?;
        if original != operation {
            return Err(ServiceError::PersistenceConflict {
                detail: "the immutable operation row differs from the staged exact replay"
                    .to_owned(),
            });
        }
        if revision == current_revision {
            return Ok(current_revision);
        }
        if revision == candidate_revision {
            let found = self
                .store
                .get_service_snapshot(&self.operator)
                .await
                .map_err(|error| ServiceError::PersistenceUnobservable {
                    detail: format!(
                        "exact concurrent replay could not read service state: {error}"
                    ),
                })?;
            if found.as_ref().is_some_and(|found| {
                found.revision == candidate_revision
                    && found.snapshot.snapshot_bytes == stored.snapshot_bytes
            }) && self
                .token_rows_confirmed(rows, candidate_revision)
                .await
                .unwrap_or(false)
            {
                return Ok(candidate_revision);
            }
        }
        Err(ServiceError::PersistenceConflict {
            detail: format!(
                "exact operation exists at service revision {revision}, outside the staged lineage {current_revision}->{candidate_revision}"
            ),
        })
    }

    /// Whether the store holds exactly this commit's token rows at `revision`: every inserted
    /// row present with the same MAC, every deleted verifier absent, each read in the same
    /// snapshot as a head at `revision`. Token rows sit outside the set digest (design section
    /// 6), so equal head bytes alone do not prove which tokens a commit wrote: two writers that
    /// exchange the same assertion in the same second stage byte-identical heads and entity rows
    /// with different random tokens. One bounded page read per token.
    async fn token_rows_confirmed(
        &self,
        rows: CommitRowsView<'_>,
        revision: SnapshotRevision,
    ) -> Result<bool, StoreError> {
        for token in rows.token_inserts {
            match self.first_token_from(&token.verifier, revision).await? {
                Some(found)
                    if found.verifier == token.verifier
                        && crate::authority_integrity::tags_equal(
                            &found.row_mac,
                            &token.row_mac,
                        ) => {}
                _ => return Ok(false),
            }
        }
        for verifier in rows.token_deletes {
            match self.first_token_from(verifier, revision).await? {
                Some(found) if found.verifier == *verifier => return Ok(false),
                _ => {}
            }
        }
        Ok(true)
    }

    /// The first stored token row at or after `verifier`, `Ok(None)` past the last one; a head
    /// other than `revision` in the page's snapshot is an error, never a confirmation.
    async fn first_token_from(
        &self,
        verifier: &str,
        revision: SnapshotRevision,
    ) -> Result<Option<TokenRow>, StoreError> {
        let after = verifier_predecessor(verifier);
        let page = self
            .store
            .authority_tokens_page(&self.operator, after.as_deref(), 1)
            .await?;
        if page.revision != Some(revision) {
            return Err(StoreError::Backend {
                reason: format!(
                    "the token readback saw head revision {:?}, not {revision}",
                    page.revision
                ),
            });
        }
        Ok(page.rows.into_iter().next())
    }

    /// Persist exact sealed bytes while resolving acknowledgement ambiguity conservatively.
    ///
    /// The caller has already entered the committing state. Success does not clear it; only
    /// the caller that also installs the matching candidate may do that, or the caller that
    /// receives a proven-absent [`ServiceError::PersistenceRetryable`].
    async fn persist_exact_service_snapshot(
        &mut self,
        stored: &SealedServiceSnapshot,
        rows: CommitRowsView<'_>,
    ) -> Result<SnapshotRevision, ServiceError> {
        let mut last_error = String::new();
        // Set once any attempt failed after it may have sent COMMIT.
        let mut ambiguous = false;
        for _ in 0..MAX_WRITE_ATTEMPTS {
            match self
                .store
                .commit_authority(&self.operator, rows.commit(stored, self.revision, None))
                .await
            {
                Ok(AtomicServiceOperationOutcome::Committed { revision }) => return Ok(revision),
                Ok(AtomicServiceOperationOutcome::Existing { revision, .. }) => {
                    return Err(ServiceError::PersistenceConflict {
                        detail: format!(
                            "a commit without an operation was answered as a replay at revision \
                             {revision}"
                        ),
                    });
                }
                Err(error @ StoreError::RecordRefused { .. }) => {
                    return Err(ServiceError::PersistenceConflict {
                        detail: error.to_string(),
                    });
                }
                Err(error @ StoreError::RevisionConflict { .. }) => {
                    // The fence proves this call did not write, but another writer may have
                    // published the byte-identical candidate. Exact readback distinguishes that
                    // idempotent overlap from a divergent writer without weakening the fence.
                    // Token rows sit outside the set digest: equal heads with different random
                    // tokens are possible, so the overlap is this commit only if its token
                    // rows are the stored ones.
                    return match self.store.get_service_snapshot(&self.operator).await {
                        Ok(Some(found))
                            if found.snapshot.snapshot_bytes == stored.snapshot_bytes =>
                        {
                            match self.token_rows_confirmed(rows, found.revision).await {
                                Ok(true) => Ok(found.revision),
                                Ok(false) => Err(ServiceError::PersistenceConflict {
                                    detail: format!(
                                        "complete-state write was fenced ({error}); another \
                                         writer published the same head with other token rows"
                                    ),
                                }),
                                Err(read_error) => Err(ServiceError::PersistenceConflict {
                                    detail: format!(
                                        "complete-state write was fenced ({error}); token \
                                         readback was unavailable: {read_error}"
                                    ),
                                }),
                            }
                        }
                        Ok(_) => Err(ServiceError::PersistenceConflict {
                            detail: error.to_string(),
                        }),
                        Err(read_error) => Err(ServiceError::PersistenceConflict {
                            detail: format!(
                                "complete-state write was fenced ({error}); exact-overlap \
                                 readback was unavailable: {read_error}"
                            ),
                        }),
                    };
                }
                // Proven never committed, unless an earlier attempt's outcome is unknown: see
                // the atomic path.
                Err(error @ StoreError::NotCommitted { .. }) => {
                    return Err(if ambiguous {
                        ServiceError::PersistenceUnobservable {
                            detail: format!(
                                "complete-state write was not committed on retry ({error}) after \
                                 an attempt with an unknown commit outcome: {last_error}"
                            ),
                        }
                    } else {
                        ServiceError::PersistenceRetryable {
                            detail: format!("complete-state write was not committed: {error}"),
                        }
                    });
                }
                Err(error) => {
                    ambiguous = true;
                    last_error = error.to_string();
                }
            }

            match self.store.get_service_snapshot(&self.operator).await {
                Ok(Some(found)) if found.snapshot.snapshot_bytes == stored.snapshot_bytes => {
                    return match self.token_rows_confirmed(rows, found.revision).await {
                        Ok(true) => Ok(found.revision),
                        Ok(false) => Err(ServiceError::PersistenceUnobservable {
                            detail: format!(
                                "complete-state write failed ({last_error}); the store shows \
                                 this head but not this commit's token rows"
                            ),
                        }),
                        Err(error) => Err(ServiceError::PersistenceUnobservable {
                            detail: format!(
                                "complete-state write failed ({last_error}) and the token \
                                 readback failed: {error}"
                            ),
                        }),
                    };
                }
                Ok(Some(found)) if Some(found.revision) != self.revision => {
                    return Err(ServiceError::PersistenceConflict {
                        detail: format!(
                            "the complete-state revision moved to {} while this service held \
                             {:?}",
                            found.revision, self.revision
                        ),
                    });
                }
                Ok(None) if self.revision.is_some() => {
                    return Err(ServiceError::PersistenceConflict {
                        detail:
                            "the complete snapshot this service was continuing has been removed"
                                .to_owned(),
                    });
                }
                Ok(_) => {}
                Err(error) => {
                    return Err(ServiceError::PersistenceUnobservable {
                        detail: format!(
                            "complete-state write failed ({last_error}) and the store could not \
                             be read back to determine whether it landed: {error}"
                        ),
                    });
                }
            }
        }

        // Every attempt failed with an unknown commit outcome and each readback still saw the
        // continued revision. That proves absence only at the instant of each read, not that a
        // sent COMMIT will never land, so this stays ambiguous.
        Err(ServiceError::PersistenceFailed {
            detail: format!(
                "after {MAX_WRITE_ATTEMPTS} attempts with unknown commit outcomes the store did \
                 not show the complete service change: {last_error}"
            ),
        })
    }
}

/// The authority rows one commit carries beside its head, owned for the commit's lifetime.
struct CommitRows<'a> {
    entities: Vec<EntityWrite<'a>>,
    token_inserts: &'a [TokenRow],
    token_deletes: &'a [String],
}

#[derive(Clone, Copy)]
struct CommitRowsView<'a> {
    entities: &'a [EntityWrite<'a>],
    token_inserts: &'a [TokenRow],
    token_deletes: &'a [String],
}

impl<'a> CommitRows<'a> {
    fn of(durable: &'a crate::authority_integrity::DurableWrites) -> Self {
        Self {
            entities: durable.entity_writes(),
            token_inserts: durable.token_rows(),
            token_deletes: durable.token_deletes(),
        }
    }

    fn view(&self) -> CommitRowsView<'_> {
        CommitRowsView {
            entities: &self.entities,
            token_inserts: self.token_inserts,
            token_deletes: self.token_deletes,
        }
    }

    /// The store's input gate, before the commit window opens: an over-bound or malformed
    /// commit is an ordinary refusal that leaves the service healthy.
    fn preflight(
        &self,
        head: &SealedServiceSnapshot,
        expected: Option<SnapshotRevision>,
    ) -> Result<(), ServiceError> {
        ratahq_store::check_authority_commit(&self.view().commit(head, expected, None)).map_err(
            |error| ServiceError::PersistenceFailed {
                detail: format!("the authority rows of this commit are not publishable: {error}"),
            },
        )
    }
}

impl<'a> CommitRowsView<'a> {
    fn commit(
        self,
        head: &'a SealedServiceSnapshot,
        expected: Option<SnapshotRevision>,
        operation: Option<OperationCommit<'a>>,
    ) -> AuthorityCommit<'a> {
        AuthorityCommit {
            head,
            expected,
            entities: self.entities,
            token_inserts: self.token_inserts,
            token_deletes: self.token_deletes,
            operation,
        }
    }
}

/// Poll two independent store reads concurrently and return both outcomes.
///
/// This join uses `std::pin` and `std::future::poll_fn`: each inner future is polled
/// every round until it completes, and the outer future stays pending until both have
/// completed. Projection single-flight separately uses Tokio watch channels.
/// Every pending round polls at least one incomplete inner future, which registers the
/// waker, so no wake-up is lost and there is no busy loop. Completion order is
/// irrelevant; callers map errors in sequential order to preserve precedence.
async fn join_reads<A, B>(
    first: impl std::future::Future<Output = A>,
    second: impl std::future::Future<Output = B>,
) -> (A, B) {
    use std::task::Poll;
    let mut first = std::pin::pin!(first);
    let mut second = std::pin::pin!(second);
    let mut first_outcome = None;
    let mut second_outcome = None;
    std::future::poll_fn(|context| {
        if first_outcome.is_none()
            && let Poll::Ready(outcome) = first.as_mut().poll(context)
        {
            first_outcome = Some(outcome);
        }
        if second_outcome.is_none()
            && let Poll::Ready(outcome) = second.as_mut().poll(context)
        {
            second_outcome = Some(outcome);
        }
        match (first_outcome.take(), second_outcome.take()) {
            (Some(first), Some(second)) => Poll::Ready((first, second)),
            (first, second) => {
                first_outcome = first;
                second_outcome = second;
                Poll::Pending
            }
        }
    })
    .await
}

fn unreadable(error: StoreError) -> ServiceError {
    ServiceError::DurableStateUnreadable {
        detail: error.to_string(),
    }
}

/// The 64-hex verifier immediately before `verifier` in byte order, as the exclusive cursor of
/// a page that starts at `verifier`; `None` for the all-zero verifier (start from the first).
fn verifier_predecessor(verifier: &str) -> Option<String> {
    let mut digits: Vec<u8> = verifier.bytes().collect();
    for digit in digits.iter_mut().rev() {
        match *digit {
            b'0' => *digit = b'f',
            b'a' => {
                *digit = b'9';
                return String::from_utf8(digits).ok();
            }
            _ => {
                *digit -= 1;
                return String::from_utf8(digits).ok();
            }
        }
    }
    None
}

fn rows_refused(check: &'static str, detail: impl Into<String>) -> ServiceError {
    ServiceError::AuthorityRowsRefused {
        check,
        detail: detail.into(),
    }
}

/// Whether the store holds any authority entity or token row for `operator`.
async fn authority_rows_exist(
    store: &impl Store,
    operator: &ratahq_engine::OperatorPrincipal,
) -> Result<bool, ServiceError> {
    let read = store
        .authority_snapshot(
            operator,
            AuthoritySnapshotLimits {
                max_entity_rows: 0,
                max_token_rows: 0,
            },
        )
        .await
        .map_err(unreadable)?;
    Ok(!matches!(read, AuthoritySnapshotRead::Complete(_)))
}

/// The fresh-store rule of design section 5, step 1 (absent head): no entity row, token row,
/// contribution record, operation receipt or business-history row may exist without a head
/// (section 12, F4).
///
/// The deciding probe is read after the contribution and authority-row reads, as the last
/// read of a fresh start; `early` (read before the head) refuses as well. A refusal re-reads
/// the head first: a head that appeared since is a moved store, returned so the caller loads
/// it (as a second load attempt); with the head still absent the refusal stands. `Ok(None)`
/// starts a fresh service.
async fn refuse_headless_durable_state(
    store: &impl Store,
    operator: &ratahq_engine::OperatorPrincipal,
    early: ratahq_store::AuthorityStartProbe,
) -> Result<Option<ratahq_store::StoredServiceSnapshot>, ServiceError> {
    let Some(refusal) = headless_refusal(store, operator, early).await? else {
        return Ok(None);
    };
    match store
        .get_service_snapshot(operator)
        .await
        .map_err(unreadable)?
    {
        Some(appeared) => Ok(Some(appeared)),
        None => Err(refusal),
    }
}

/// What durable state exists without a head, judged in a fixed order; the final probe is the
/// last read.
async fn headless_refusal(
    store: &impl Store,
    operator: &ratahq_engine::OperatorPrincipal,
    early: ratahq_store::AuthorityStartProbe,
) -> Result<Option<ServiceError>, ServiceError> {
    if load_contribution_chain_head(store, operator)
        .await?
        .is_some()
    {
        return Ok(Some(ServiceError::StartRefused {
            detail: "contribution records exist without a complete service snapshot".to_owned(),
        }));
    }
    if authority_rows_exist(store, operator).await? {
        return Ok(Some(rows_refused(
            "rows-without-snapshot",
            "authority entity or token rows exist without a service snapshot",
        )));
    }
    let last = store
        .authority_start_probe(operator)
        .await
        .map_err(unreadable)?;
    if early.has_operations || last.has_operations {
        return Ok(Some(rows_refused(
            "receipts-without-snapshot",
            "operation receipts exist without a service snapshot",
        )));
    }
    if early.has_business_history || last.has_business_history {
        return Ok(Some(rows_refused(
            "history-without-snapshot",
            "business-history rows exist without a service snapshot",
        )));
    }
    Ok(None)
}

/// Design section 12, F4: no business-history row may carry a revision above the verified
/// head's. Such a row means the head and the authority rows were rolled back while the history
/// stayed current. Judged on the early probe and on the deciding probe read after the last page
/// (see [`PersistedService::start`]).
fn refuse_history_above_head(
    probe: ratahq_store::AuthorityStartProbe,
    head: SnapshotRevision,
) -> Result<(), ServiceError> {
    match probe.business_history_max_revision {
        Some(highest) if highest > head => Err(rows_refused(
            "history-revision",
            format!(
                "business history was written at revision {highest}, above the verified head's \
                 revision {head}"
            ),
        )),
        _ => Ok(()),
    }
}

/// Design section 12, F4: no operation receipt may carry a revision above the verified head's.
/// Such a receipt means the head and the authority rows were rolled back while the receipt
/// stayed, and replaying it would answer for a commit the loaded state does not contain. Checked
/// beside `history-revision`, so a rollback that left newer receipts untouched still refuses
/// when its history rows were deleted too.
///
/// This narrows the rollback class; it is not proof against an attacker who can write the
/// `operations` table. Each receipt carries a MAC, checked when it is read, but `service_revision` is outside it, so such an attacker can still lower a stamp.
///
/// Judged on the
/// early probe and on the deciding probe read after the last page (see
/// [`PersistedService::start`]).
fn refuse_operations_above_head(
    probe: ratahq_store::AuthorityStartProbe,
    head: SnapshotRevision,
) -> Result<(), ServiceError> {
    match probe.operation_max_revision {
        Some(highest) if highest > head => Err(rows_refused(
            "operation-revision",
            format!(
                "an operation receipt was written at revision {highest}, above the verified \
                 head's revision {head}"
            ),
        )),
        _ => Ok(()),
    }
}

/// How many load attempts start-up makes in all (the first and at most two restarts) when a
/// page reports a head revision other than the one it verified (a commit landed between two
/// reads); then it refuses `store-moved`. The set digest makes this an
/// availability rule, not a security one (design section 5, step 3).
const MAX_AUTHORITY_LOAD_ATTEMPTS: usize = 3;

/// Rows one start-up page asks for at most. A constant of the code, never a stored number: the
/// authenticated bounds below decide how many pages are read.
const START_PAGE_ROWS: usize = 1_024;

/// A verified start-up load: the revision, the integrity state and the components to install.
struct LoadedAuthority {
    revision: SnapshotRevision,
    state: crate::authority_rows::AuthorityState,
    components: crate::authority_rows::LoadedComponents,
}

/// One start-up read of the rows of a verified head: loaded, or a page reported another head
/// revision (a commit landed), and the load restarts from the head.
enum LoadAttempt {
    Loaded(Box<crate::authority_rows::VerifiedLoad>),
    Moved,
}

/// Design section 5, steps 3 and 4, in two steps over the verified head `stored` with
/// `entity_count` rows. Every page carries the head revision read in its own snapshot; a page
/// at another revision is [`LoadAttempt::Moved`]. Heads only move up and every commit bumps the
/// revision in the transaction that writes its rows, so pages that all report the verified
/// revision describe the state at that revision.
///
/// 1. The entity rows, paged, stopping at `entity_count + 1` (`set-count`); then no
///    business-history row is above the verified head (`history-revision`) and no operation
///    receipt is (`operation-revision`); then they verify
///    with the set's count and head tag, so the retention policy and the registered clients
///    are authenticated.
/// 2. The token rows, paged in verifier order and checked one at a time: each names a registered
///    client and keeps that client within its verified per-client bound (`token-count`), so the
///    read stops at the first row past a bound. Only those authenticated values size a page.
async fn read_authority_rows<S: Store>(
    store: &S,
    custody: &crate::custody::ServiceCustody,
    operator: &ratahq_engine::OperatorPrincipal,
    handle_key: &ratahq_identity::domain::HandleDerivationKey,
    stored: &ratahq_store::StoredServiceSnapshot,
    entity_count: u64,
    probe: ratahq_store::AuthorityStartProbe,
) -> Result<LoadAttempt, ServiceError> {
    let revision = Some(stored.revision);
    let mut entities = Vec::new();
    let mut after: Option<ratahq_store::EntityKey> = None;
    loop {
        // One past the rows the verified count still allows, so an extra row is always seen.
        let remaining = entity_count.saturating_sub(entities.len() as u64);
        let limit = usize::try_from(remaining.saturating_add(1))
            .unwrap_or(usize::MAX)
            .min(START_PAGE_ROWS);
        let page = store
            .authority_entities_page(operator, after.as_ref(), limit)
            .await
            .map_err(unreadable)?;
        if page.revision != revision {
            return Ok(LoadAttempt::Moved);
        }
        let full = page.rows.len() == limit;
        after = page.rows.last().map(ratahq_store::EntityRow::key);
        entities.extend(page.rows);
        if entities.len() as u64 > entity_count {
            return Err(rows_refused(
                "set-count",
                format!(
                    "more authority entity rows are stored than the verified head's {entity_count}"
                ),
            ));
        }
        if !full {
            break;
        }
    }
    // F4: `stored` is verified and is at or above the head the probe preceded, so history or
    // a receipt above it was there before start. Token rows are checked in the load
    // (`token-revision`).
    refuse_history_above_head(probe, stored.revision)?;
    refuse_operations_above_head(probe, stored.revision)?;
    let mut load = crate::authority_rows::verify_entities(
        custody,
        operator.as_str(),
        handle_key.clone(),
        stored,
        entities,
    )?;
    let mut after: Option<String> = None;
    loop {
        let limit = load.token_page_limit(START_PAGE_ROWS);
        let page = store
            .authority_tokens_page(operator, after.as_deref(), limit)
            .await
            .map_err(unreadable)?;
        if page.revision != Some(load.revision()) {
            return Ok(LoadAttempt::Moved);
        }
        let full = page.rows.len() == limit;
        after = page.rows.last().map(|token| token.verifier.clone());
        load.accept_tokens(custody, operator.as_str(), page.rows)?;
        if !full {
            break;
        }
    }
    Ok(LoadAttempt::Loaded(Box::new(load.finish()?)))
}

/// Design section 5, steps 2–6, from the stored head `first`:
///
/// 2. the head parses (format 11 only), names
///    this operator, carries a valid signature and is at the store's revision — all before a
///    single row is read, so only an authenticated count bounds the read;
/// 3. the rows of that head are read in two paged steps ([`read_authority_rows`]); a page at
///    another revision restarts the load from the head the store then holds; once the entity
///    rows are read, the early probe refuses business history (`history-revision`, F4) or an
///    operation receipt (`operation-revision`, F4) above the verified head;
/// 4. the set's count and head tag verify before any token is admitted; tokens verify and stay
///    within their verified per-client bounds; only then do the loaders finish;
/// 5. the token bounds of the loaded policy hold;
/// 6. after the last page, the contribution chain head is read, then the deciding probe, the
///    last read of the attempt. They are judged in this order: no history row above the
///    verified head (`history-revision`), no receipt above it (`operation-revision`), then the
///    chain head matches the head's scalars; so a store with both a newer receipt and a chain
///    mismatch reports the receipt. Any failure of step 6, the chain mismatch included,
///    re-reads the head: a head that moved is a commit that landed after the pages, and the
///    load restarts from it; an unmoved head makes the failure a refusal.
///
/// Restarts share one budget of [`MAX_AUTHORITY_LOAD_ATTEMPTS`] attempts in all, counted from
/// `attempt`; past it start-up refuses `store-moved`. Nothing is installed or published on any
/// refusal: the caller installs the result.
async fn load_authority<S: Store>(
    store: &S,
    service: &RataHqService,
    operator: &ratahq_engine::OperatorPrincipal,
    handle_key: &ratahq_identity::domain::HandleDerivationKey,
    first: ratahq_store::StoredServiceSnapshot,
    probe: ratahq_store::AuthorityStartProbe,
    attempt: usize,
) -> Result<LoadedAuthority, ServiceError> {
    let custody = service.core.custody();
    let mut stored = first;
    let mut attempt = attempt;
    loop {
        let head = crate::authority_rows::verify_stored_head(custody, operator.as_str(), &stored)?;
        let refusal = match read_authority_rows(
            store,
            custody,
            operator,
            handle_key,
            &stored,
            head.entity_count,
            probe,
        )
        .await?
        {
            LoadAttempt::Loaded(verified) => {
                match final_refusal(store, operator, &verified, stored.revision).await? {
                    None => {
                        return Ok(LoadedAuthority {
                            revision: stored.revision,
                            state: verified.state,
                            components: verified.components,
                        });
                    }
                    Some(refusal) => Some(refusal),
                }
            }
            LoadAttempt::Moved => None,
        };
        let now = store
            .get_service_snapshot(operator)
            .await
            .map_err(unreadable)?;
        match (now, refusal) {
            (Some(moved), _) if moved != stored && attempt < MAX_AUTHORITY_LOAD_ATTEMPTS => {
                attempt += 1;
                stored = moved;
            }
            (Some(unmoved), Some(refusal)) if unmoved == stored => return Err(refusal),
            _ => {
                return Err(rows_refused(
                    "store-moved",
                    format!(
                        "the service snapshot changed while start-up read the authority rows, \
                         {attempt} times: another writer is active"
                    ),
                ));
            }
        }
    }
}

/// Step 6 of [`load_authority`] over a verified load at `head`: the contribution chain head,
/// then the deciding F4 probe, read in that order as the attempt's last two reads, and judged
/// history first, receipts second, the chain third.
async fn final_refusal<S: Store>(
    store: &S,
    operator: &ratahq_engine::OperatorPrincipal,
    verified: &crate::authority_rows::VerifiedLoad,
    head: SnapshotRevision,
) -> Result<Option<ServiceError>, ServiceError> {
    let chain = load_contribution_chain_head(store, operator).await?;
    let last = store
        .authority_start_probe(operator)
        .await
        .map_err(unreadable)?;
    let refusal = refuse_history_above_head(last, head)
        .and_then(|()| refuse_operations_above_head(last, head))
        .and_then(|()| {
            verified
                .components
                .client_auth
                .verify_contribution_chain_head(chain.as_ref())
                .map_err(|error| ServiceError::StartRefused {
                    detail: format!(
                        "the contribution ledger does not match its sealed authority: {error}"
                    ),
                })
        });
    Ok(refusal.err())
}

async fn load_contribution_chain_head(
    store: &impl Store,
    operator: &ratahq_engine::OperatorPrincipal,
) -> Result<Option<ContributionChainHead>, ServiceError> {
    store
        .contribution_chain_head(operator)
        .await
        .map_err(|error| ServiceError::DurableStateUnreadable {
            detail: format!("the contribution chain head could not be read: {error}"),
        })
}

#[cfg(test)]
#[path = "staging_oracle_tests.rs"]
mod staging_oracle_tests;

#[cfg(test)]
mod receipt_revision_tests {
    use super::*;

    /// The service refuses to stage past `MAX_AUTHORITY_REVISION` before it stages anything:
    /// at the ceiling the next command is `PersistenceFailed` and the store is untouched. The
    /// installed revision is set directly (no sequence of commits climbs that far in a test).
    #[tokio::test]
    #[allow(clippy::unwrap_used)]
    async fn the_service_refuses_to_stage_past_the_revision_ceiling() {
        use crate::test_fixtures::{ATTEMPT, NOW, config, initial_management_authority, plan};
        use ratahq_store::ServiceStateStore;
        let store = ratahq_store::InMemoryStore::new_with_clock(NOW);
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        service
            .genesis(
                plan(),
                ratahq_tenancy::domain::AttemptId::new(ATTEMPT).unwrap(),
                ratahq_tenancy::domain::UnixSeconds(NOW),
            )
            .await
            .unwrap();
        let operator = ratahq_engine::OperatorPrincipal::new(config().operator.as_str()).unwrap();
        let durable = store.get_service_snapshot(&operator).await.unwrap();
        service.revision = Some(SnapshotRevision(ratahq_store::MAX_AUTHORITY_REVISION));
        let refused = service
            .commit(|owner| {
                owner.install_initial_management_authority(initial_management_authority())
            })
            .await;
        assert!(
            matches!(&refused, Err(ServiceError::PersistenceFailed { detail }) if detail.contains("cannot be advanced")),
            "{refused:?}"
        );
        assert_eq!(
            store.get_service_snapshot(&operator).await.unwrap(),
            durable
        );
    }

    fn receipts_at(revision: u64) -> ratahq_store::AuthorityStartProbe {
        ratahq_store::AuthorityStartProbe {
            business_history_max_revision: None,
            operation_max_revision: Some(SnapshotRevision(revision)),
            has_operations: true,
            has_business_history: false,
        }
    }

    fn refused_check(result: Result<(), ServiceError>) -> Option<(&'static str, String)> {
        match result {
            Err(ServiceError::AuthorityRowsRefused { check, detail }) => Some((check, detail)),
            _ => None,
        }
    }

    #[test]
    fn a_receipt_above_the_verified_head_refuses() {
        let highest = ratahq_store::MAX_AUTHORITY_REVISION;
        assert!(
            refuse_operations_above_head(receipts_at(highest), SnapshotRevision(highest)).is_ok()
        );
        let above = refused_check(refuse_operations_above_head(
            receipts_at(8),
            SnapshotRevision(7),
        ));
        assert!(
            matches!(&above, Some(("operation-revision", _))),
            "{above:?}"
        );
    }
}

#[cfg(test)]
mod verifier_predecessor_tests {
    use super::verifier_predecessor;

    #[test]
    fn the_predecessor_is_the_previous_64_hex_verifier() {
        let of = |tail: &str| format!("{}{tail}", "7".repeat(64 - tail.len()));
        assert_eq!(verifier_predecessor(&of("b1")), Some(of("b0")));
        assert_eq!(verifier_predecessor(&of("b0")), Some(of("af")));
        assert_eq!(verifier_predecessor(&of("a0")), Some(of("9f")));
        assert_eq!(verifier_predecessor(&of("100")), Some(of("0ff")));
        assert_eq!(verifier_predecessor(&"0".repeat(64)), None);
        assert_eq!(
            verifier_predecessor(&format!("{}1", "0".repeat(63))),
            Some("0".repeat(64))
        );
    }
}

#[cfg(test)]
mod multi_page_token_movement_tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::test_fixtures::{
        ATTEMPT, MANAGEMENT_CLIENT, MANAGEMENT_KEY, MANAGEMENT_SEED, NOW, OPERATOR, assertion,
        config, initial_management_authority, plan,
    };
    use ratahq_store::{
        AuthorityEntityPage, AuthoritySnapshot, AuthoritySnapshotLimits, AuthoritySnapshotRead,
        AuthorityStartProbe, AuthorityTokenPage, ContributionLedgerStore, EvidenceV2Store,
        InMemoryStore, ServiceStateStore,
    };
    use std::sync::Mutex;

    struct MovingState {
        views: Vec<AuthoritySnapshot>,
        current: usize,
        moves_remaining: usize,
        tokens: Vec<TokenRow>,
        page2_calls: usize,
    }

    #[derive(Clone)]
    struct MultiPageTokenMovingStore {
        inner: InMemoryStore,
        state: Arc<Mutex<MovingState>>,
    }

    impl ServiceStateStore for MultiPageTokenMovingStore {
        async fn get_service_snapshot(
            &self,
            _operator: &ratahq_engine::OperatorPrincipal,
        ) -> Result<Option<ratahq_store::StoredServiceSnapshot>, StoreError> {
            let guard = self.state.lock().unwrap();
            Ok(guard.views[guard.current].head.clone())
        }

        async fn commit_authority(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            commit: AuthorityCommit<'_>,
        ) -> Result<AtomicServiceOperationOutcome, StoreError> {
            self.inner.commit_authority(operator, commit).await
        }

        async fn authority_entities_page(
            &self,
            _operator: &ratahq_engine::OperatorPrincipal,
            after: Option<&ratahq_store::EntityKey>,
            limit: usize,
        ) -> Result<AuthorityEntityPage, StoreError> {
            let guard = self.state.lock().unwrap();
            let view = &guard.views[guard.current];
            let rows = view
                .entities
                .iter()
                .filter(|row| after.is_none_or(|key| row.key() > *key))
                .take(limit)
                .cloned()
                .collect();
            Ok(AuthorityEntityPage {
                rows,
                revision: view.head.as_ref().map(|head| head.revision),
            })
        }

        async fn authority_tokens_page(
            &self,
            _operator: &ratahq_engine::OperatorPrincipal,
            after: Option<&str>,
            limit: usize,
        ) -> Result<AuthorityTokenPage, StoreError> {
            let mut guard = self.state.lock().unwrap();
            if after.is_some() {
                guard.page2_calls += 1;
                if guard.moves_remaining > 0 && guard.current + 1 < guard.views.len() {
                    guard.moves_remaining -= 1;
                    guard.current += 1;
                }
            }
            let revision = guard.views[guard.current]
                .head
                .as_ref()
                .map(|head| head.revision);
            let rows = guard
                .tokens
                .iter()
                .filter(|row| after.is_none_or(|cursor| row.verifier.as_str() > cursor))
                .take(limit)
                .cloned()
                .collect();
            Ok(AuthorityTokenPage { rows, revision })
        }

        async fn authority_snapshot(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            limits: AuthoritySnapshotLimits,
        ) -> Result<AuthoritySnapshotRead, StoreError> {
            self.inner.authority_snapshot(operator, limits).await
        }

        async fn authority_start_probe(
            &self,
            _operator: &ratahq_engine::OperatorPrincipal,
        ) -> Result<AuthorityStartProbe, StoreError> {
            Ok(AuthorityStartProbe::default())
        }

        async fn get_operation(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            key: &ratahq_store::OperationKey,
        ) -> Result<Option<OperationRecord>, StoreError> {
            self.inner.get_operation(operator, key).await
        }

        async fn get_operation_by_id(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            operation_id: &str,
        ) -> Result<Option<OperationRecord>, StoreError> {
            self.inner.get_operation_by_id(operator, operation_id).await
        }

        async fn business_history(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            query: &ratahq_store::BusinessHistoryQuery,
        ) -> Result<ratahq_store::BusinessHistoryPage, StoreError> {
            self.inner.business_history(operator, query).await
        }

        async fn business_history_detail(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            scope: &ratahq_store::HistoryScope,
            event_id: &str,
            retention_before_unix_seconds: u64,
        ) -> Result<Option<ratahq_store::BusinessHistoryEvent>, StoreError> {
            self.inner
                .business_history_detail(operator, scope, event_id, retention_before_unix_seconds)
                .await
        }

        async fn get_registration_archive(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            request_id: &str,
        ) -> Result<Option<ratahq_store::RegistrationArchiveRecord>, StoreError> {
            self.inner
                .get_registration_archive(operator, request_id)
                .await
        }

        async fn registration_archives(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            application_id: &str,
            key_id: &str,
            verifying_key: &[u8; 32],
        ) -> Result<Vec<ratahq_store::RegistrationArchiveRecord>, StoreError> {
            self.inner
                .registration_archives(operator, application_id, key_id, verifying_key)
                .await
        }

        async fn put_status_challenge(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            challenge: &ratahq_store::StatusChallengeRecord,
        ) -> Result<(), StoreError> {
            self.inner.put_status_challenge(operator, challenge).await
        }

        async fn consume_status_challenge(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            challenge_id: &str,
            now_unix_seconds: u64,
        ) -> Result<Option<ratahq_store::StatusChallengeRecord>, StoreError> {
            self.inner
                .consume_status_challenge(operator, challenge_id, now_unix_seconds)
                .await
        }

        async fn get_status_challenge(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            challenge_id: &str,
        ) -> Result<Option<ratahq_store::StatusChallengeRecord>, StoreError> {
            self.inner
                .get_status_challenge(operator, challenge_id)
                .await
        }

        async fn put_subject_session(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            session: &ratahq_store::SubjectSessionRecord,
        ) -> Result<(), StoreError> {
            self.inner.put_subject_session(operator, session).await
        }

        async fn get_subject_session(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            verifier: &str,
        ) -> Result<Option<ratahq_store::SubjectSessionRecord>, StoreError> {
            self.inner.get_subject_session(operator, verifier).await
        }

        async fn touch_subject_session(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            verifier: &str,
            last_used_at_unix_seconds: u64,
        ) -> Result<bool, StoreError> {
            self.inner
                .touch_subject_session(operator, verifier, last_used_at_unix_seconds)
                .await
        }

        async fn revoke_subject_session(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            verifier: &str,
            reason: &str,
            now_unix_seconds: u64,
        ) -> Result<bool, StoreError> {
            self.inner
                .revoke_subject_session(operator, verifier, reason, now_unix_seconds)
                .await
        }

        async fn revoke_subject_session_family(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            family: &str,
            reason: &str,
            now_unix_seconds: u64,
        ) -> Result<u64, StoreError> {
            self.inner
                .revoke_subject_session_family(operator, family, reason, now_unix_seconds)
                .await
        }

        async fn purge_subject_sessions(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            before_unix_seconds: u64,
        ) -> Result<u64, StoreError> {
            self.inner
                .purge_subject_sessions(operator, before_unix_seconds)
                .await
        }
    }

    impl ContributionLedgerStore for MultiPageTokenMovingStore {
        async fn contribution_projection(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            query: &ratahq_store::ContributionProjectionQuery,
        ) -> Result<ratahq_store::ContributionProjectionPage, StoreError> {
            self.inner.contribution_projection(operator, query).await
        }

        async fn list_contribution_records(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
        ) -> Result<Vec<ratahq_store::StoredContributionRecord>, StoreError> {
            self.inner.list_contribution_records(operator).await
        }

        async fn contribution_chain_head(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
        ) -> Result<Option<ContributionChainHead>, StoreError> {
            self.inner.contribution_chain_head(operator).await
        }

        async fn latest_contribution_record(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            kind: ContributionRecordKind,
            record_key: &str,
        ) -> Result<Option<ratahq_store::StoredContributionRecord>, StoreError> {
            self.inner
                .latest_contribution_record(operator, kind, record_key)
                .await
        }

        async fn first_contribution_record_in_scope(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            kind: ContributionRecordKind,
            scope_key: &str,
        ) -> Result<Option<ratahq_store::StoredContributionRecord>, StoreError> {
            self.inner
                .first_contribution_record_in_scope(operator, kind, scope_key)
                .await
        }

        async fn contribution_scope_claims(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            scope_key: &str,
            after: Option<ratahq_store::ContributionScopePosition>,
            limit: u16,
        ) -> Result<Vec<ratahq_store::StoredContributionRecord>, StoreError> {
            self.inner
                .contribution_scope_claims(operator, scope_key, after, limit)
                .await
        }
    }

    impl EvidenceV2Store for MultiPageTokenMovingStore {
        async fn put_evidence_record(
            &self,
            envelope: &ratahq_store::EvidenceRecordEnvelope,
        ) -> Result<ratahq_store::EvidencePutOutcome, StoreError> {
            self.inner.put_evidence_record(envelope).await
        }

        async fn get_evidence_record(
            &self,
            tenant_id: &str,
            record_kind: &str,
            record_id: &str,
        ) -> Result<Option<ratahq_store::StoredEvidenceRecord>, StoreError> {
            self.inner
                .get_evidence_record(tenant_id, record_kind, record_id)
                .await
        }

        async fn list_evidence_records(
            &self,
            tenant_id: &str,
        ) -> Result<Vec<ratahq_store::StoredEvidenceRecord>, StoreError> {
            self.inner.list_evidence_records(tenant_id).await
        }

        async fn put_evidence_transition(
            &self,
            envelope: &ratahq_store::EvidenceTransitionEnvelope,
        ) -> Result<ratahq_store::EvidencePutOutcome, StoreError> {
            self.inner.put_evidence_transition(envelope).await
        }

        async fn get_evidence_transition(
            &self,
            tenant_id: &str,
            transition_id: &str,
        ) -> Result<Option<ratahq_store::StoredEvidenceTransition>, StoreError> {
            self.inner
                .get_evidence_transition(tenant_id, transition_id)
                .await
        }

        async fn list_evidence_transitions(
            &self,
            tenant_id: &str,
        ) -> Result<Vec<ratahq_store::StoredEvidenceTransition>, StoreError> {
            self.inner.list_evidence_transitions(tenant_id).await
        }

        async fn erase_evidence_record(
            &self,
            request: &ratahq_store::EvidenceErasureRequest,
        ) -> Result<(), StoreError> {
            self.inner.erase_evidence_record(request).await
        }

        async fn get_evidence_delivery(
            &self,
            delivery: &ratahq_store::EvidenceDeliveryKey,
        ) -> Result<Option<String>, StoreError> {
            self.inner.get_evidence_delivery(delivery).await
        }

        async fn list_evidence_deliveries(
            &self,
            tenant_id: &str,
        ) -> Result<std::collections::BTreeMap<ratahq_store::EvidenceDeliveryKey, String>, StoreError>
        {
            self.inner.list_evidence_deliveries(tenant_id).await
        }

        async fn put_continuity_roster(
            &self,
            tenant_id: &str,
            roster: &ratahq_store::SealedContinuityRoster,
            expected: Option<SnapshotRevision>,
        ) -> Result<SnapshotRevision, StoreError> {
            self.inner
                .put_continuity_roster(tenant_id, roster, expected)
                .await
        }

        async fn get_continuity_roster(
            &self,
            tenant_id: &str,
        ) -> Result<Option<ratahq_store::StoredContinuityRoster>, StoreError> {
            self.inner.get_continuity_roster(tenant_id).await
        }

        async fn tenant_journal(
            &self,
            tenant_id: &str,
            after_tenant_sequence: u64,
            limit: usize,
        ) -> Result<Vec<ratahq_store::TenantJournalRecord>, StoreError> {
            self.inner
                .tenant_journal(tenant_id, after_tenant_sequence, limit)
                .await
        }

        async fn tenant_journal_high_water(&self, tenant_id: &str) -> Result<u64, StoreError> {
            self.inner.tenant_journal_high_water(tenant_id).await
        }

        async fn tenant_journal_head(&self, tenant_id: &str) -> Result<u64, StoreError> {
            self.inner.tenant_journal_head(tenant_id).await
        }
    }

    async fn snapshot_of(
        store: &InMemoryStore,
        operator: &ratahq_engine::OperatorPrincipal,
    ) -> AuthoritySnapshot {
        match store
            .authority_snapshot(
                operator,
                AuthoritySnapshotLimits {
                    max_entity_rows: u64::MAX,
                    max_token_rows: u64::MAX,
                },
            )
            .await
            .unwrap()
        {
            AuthoritySnapshotRead::Complete(snapshot) => snapshot,
            other => panic!("unexpected snapshot read: {other:?}"),
        }
    }

    /// Regression test: store revision movement between token page 1 (`after == None`, full
    /// `START_PAGE_ROWS` page) and token page 2 (`after == Some(..)`) during
    /// [`PersistedService::start`] restarts from the newer head and succeeds once settled, and
    /// refuses `store-moved` after [`MAX_AUTHORITY_LOAD_ATTEMPTS`] consecutive moves.
    #[tokio::test]
    async fn start_restarts_and_refuses_when_revision_moves_between_token_page_1_and_page_2() {
        let store = InMemoryStore::new_with_clock(NOW);
        let operator = ratahq_engine::OperatorPrincipal::new(OPERATOR).unwrap();
        let mut service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        service
            .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(NOW))
            .await
            .unwrap();
        let mut authority = initial_management_authority();
        authority.retention_policy.max_live_tokens_per_client = 2_048;
        service
            .commit(|owner| owner.install_initial_management_authority(authority))
            .await
            .unwrap();

        let mut views = Vec::new();
        for index in 0..4 {
            let jwt = assertion(
                MANAGEMENT_CLIENT,
                MANAGEMENT_KEY,
                MANAGEMENT_SEED,
                &format!("multi-page-token-jti-{index}"),
            );
            service
                .exchange_client_assertion(
                    crate::client_auth::ClientAssertionRequest {
                        client_id: MANAGEMENT_CLIENT,
                        client_assertion_type: crate::client_auth::CLIENT_ASSERTION_TYPE,
                        client_assertion: &jwt,
                    },
                    crate::client_auth::TokenEntropy::from_csprng([10 + index as u8; 32]).unwrap(),
                    NOW,
                )
                .await
                .unwrap();
            views.push(snapshot_of(&store, &operator).await);
        }
        drop(service);

        let template = views[0].tokens[0].clone();
        let keys = crate::authority_integrity::AuthorityIntegrityKeys::from_secret(&[0xa1; 32]);
        let tokens: Vec<TokenRow> = (0..=START_PAGE_ROWS)
            .map(|index| {
                let mut row = template.clone();
                row.verifier = format!("{index:064x}");
                row.issued_revision = views[0].head.as_ref().unwrap().revision;
                row.row_mac = keys.token_mac(OPERATOR, &row);
                row
            })
            .collect();

        // Case 1: revision moves once between token page 1 and token page 2; start restarts and
        // loads cleanly at the newer revision.
        let single_move = MultiPageTokenMovingStore {
            inner: store.clone(),
            state: Arc::new(Mutex::new(MovingState {
                views: views.clone(),
                current: 0,
                moves_remaining: 1,
                tokens: tokens.clone(),
                page2_calls: 0,
            })),
        };
        let started = PersistedService::start(config(), single_move.clone())
            .await
            .unwrap();
        assert_eq!(
            started.revision(),
            views[1].head.as_ref().map(|head| head.revision)
        );
        assert_eq!(single_move.state.lock().unwrap().page2_calls, 2);
        drop(started);

        // Case 2: revision moves between token page 1 and token page 2 on every attempt;
        // start refuses with `store-moved` after MAX_AUTHORITY_LOAD_ATTEMPTS.
        let persistent_move = MultiPageTokenMovingStore {
            inner: store,
            state: Arc::new(Mutex::new(MovingState {
                views,
                current: 0,
                moves_remaining: MAX_AUTHORITY_LOAD_ATTEMPTS,
                tokens,
                page2_calls: 0,
            })),
        };
        let error = PersistedService::start(config(), persistent_move.clone())
            .await
            .unwrap_err();
        assert!(
            matches!(
                error,
                ServiceError::AuthorityRowsRefused {
                    check: "store-moved",
                    ..
                }
            ),
            "{error:?}"
        );
        assert_eq!(
            persistent_move.state.lock().unwrap().page2_calls,
            MAX_AUTHORITY_LOAD_ATTEMPTS
        );
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod genesis_capability_tests {
    use super::*;

    fn digest(hex: char) -> GenesisPlanDigest {
        GenesisPlanDigest::from_canonical_sha256(format!("sha256:{}", hex.to_string().repeat(64)))
            .unwrap()
    }

    #[test]
    fn genesis_capability_and_one_shot_guards_refuse_substitution_and_replay() {
        let bound_attempt = AttemptId::new("attempt-bound").unwrap();
        let substituted_attempt = AttemptId::new("attempt-substituted").unwrap();
        let bound_digest = digest('a');
        let substituted_digest = digest('b');

        let attempt_substitution =
            GenesisCapability::issue(bound_attempt.clone(), bound_digest.clone())
                .consume(&substituted_attempt, &bound_digest)
                .unwrap_err();
        assert!(matches!(
            attempt_substitution,
            ServiceError::GenesisCapabilityMismatch
        ));

        let plan_substitution =
            GenesisCapability::issue(bound_attempt.clone(), bound_digest.clone())
                .consume(&bound_attempt, &substituted_digest)
                .unwrap_err();
        assert!(matches!(
            plan_substitution,
            ServiceError::GenesisCapabilityMismatch
        ));

        GenesisCapability::issue(bound_attempt.clone(), bound_digest.clone())
            .consume(&bound_attempt, &bound_digest)
            .unwrap();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod join_reads_tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::task::Poll;

    #[tokio::test]
    async fn ready_futures_return_both_outcomes_in_order() {
        let (first, second) = join_reads(
            std::future::ready(Ok::<u8, u8>(1)),
            std::future::ready(Err::<u8, u8>(2)),
        )
        .await;
        assert_eq!(first, Ok(1));
        assert_eq!(second, Err(2));
    }

    /// The first future stays pending until the second has been polled, so a
    /// sequential `await` of the first would hang forever. Completing proves overlap.
    #[tokio::test]
    async fn both_futures_are_polled_before_either_completes() {
        let first_polled = Arc::new(AtomicBool::new(false));
        let second_polled = Arc::new(AtomicBool::new(false));
        let second_seen = Arc::clone(&second_polled);
        let first_flag = Arc::clone(&first_polled);
        let first = std::future::poll_fn(move |context| {
            first_polled.store(true, Ordering::SeqCst);
            if second_seen.load(Ordering::SeqCst) {
                Poll::Ready("first")
            } else {
                context.waker().wake_by_ref();
                Poll::Pending
            }
        });
        let first_seen = Arc::new(AtomicBool::new(false));
        let first_was_polled = Arc::clone(&first_seen);
        let second = std::future::poll_fn(move |_| {
            // join_reads polls first-then-second, so the first future must already
            // have been polled when the second sees its first poll.
            first_was_polled.store(first_flag.load(Ordering::SeqCst), Ordering::SeqCst);
            second_polled.store(true, Ordering::SeqCst);
            Poll::Ready("second")
        });
        let outcome =
            tokio::time::timeout(std::time::Duration::from_secs(5), join_reads(first, second))
                .await
                .unwrap();
        assert_eq!(outcome, ("first", "second"));
        assert!(
            first_seen.load(Ordering::SeqCst),
            "the second future was polled before the first"
        );
    }
}

#[cfg(test)]
mod browser_history_compatibility_tests {
    #[test]
    fn filing_history_scope_targets_the_future_approved_workload() {
        assert_eq!(
            crate::consumer::registration_history_scope("application-history", "tenant-history"),
            ratahq_store::HistoryScope::Workload {
                client_id: "client-application-history".to_owned(),
                application_id: "application-history".to_owned(),
                tenant_id: "tenant-history".to_owned(),
            }
        );
    }
}

#[cfg(test)]
mod projection_flight_tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Context, Poll, Waker};

    #[tokio::test]
    async fn cancelled_compute_retains_admission_until_its_output_is_dropped() {
        #[derive(Debug)]
        struct PageData(Arc<std::sync::atomic::AtomicBool>);
        impl Drop for PageData {
            fn drop(&mut self) {
                self.0.store(true, Ordering::SeqCst);
            }
        }
        struct Admission {
            data_dropped: Arc<std::sync::atomic::AtomicBool>,
            released: Option<tokio::sync::oneshot::Sender<()>>,
        }
        impl Drop for Admission {
            fn drop(&mut self) {
                assert!(self.data_dropped.load(Ordering::SeqCst));
                let _ = self.released.take().unwrap().send(());
            }
        }
        let data_dropped = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (released, observed_release) = tokio::sync::oneshot::channel();
        let guard = Arc::new(Admission {
            data_dropped: data_dropped.clone(),
            released: Some(released),
        });
        let weak = Arc::downgrade(&guard);
        let (started, observed_start) = tokio::sync::oneshot::channel();
        let (finish, wait_for_finish) = std::sync::mpsc::channel();
        let task = tokio::spawn(compute_passport(Some(guard), move || {
            started.send(()).unwrap();
            wait_for_finish.recv().unwrap();
            PageData(data_dropped)
        }));
        tokio::time::timeout(std::time::Duration::from_secs(5), observed_start)
            .await
            .unwrap()
            .unwrap();
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        assert!(
            weak.upgrade().is_some(),
            "admission must outlive the cancelled caller"
        );
        finish.send(()).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(5), observed_release)
            .await
            .unwrap()
            .unwrap();
        assert!(weak.upgrade().is_none());
    }

    struct ProbeStore {
        calls: AtomicUsize,
        inner: ratahq_store::InMemoryStore,
        first_ready: Option<Arc<tokio::sync::Notify>>,
    }

    impl ratahq_store::ServiceStateStore for ProbeStore {
        fn business_history_detail(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            scope: &ratahq_store::HistoryScope,
            event_id: &str,
            retention_before_unix_seconds: u64,
        ) -> impl Future<Output = Result<Option<ratahq_store::BusinessHistoryEvent>, StoreError>> + Send
        {
            self.inner.business_history_detail(
                operator,
                scope,
                event_id,
                retention_before_unix_seconds,
            )
        }

        fn get_service_snapshot(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
        ) -> impl Future<Output = Result<Option<ratahq_store::StoredServiceSnapshot>, StoreError>> + Send
        {
            self.inner.get_service_snapshot(operator)
        }

        fn commit_authority(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            commit: ratahq_store::AuthorityCommit<'_>,
        ) -> impl Future<Output = Result<AtomicServiceOperationOutcome, StoreError>> + Send
        {
            self.inner.commit_authority(operator, commit)
        }

        fn authority_entities_page(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            after: Option<&ratahq_store::EntityKey>,
            limit: usize,
        ) -> impl Future<Output = Result<ratahq_store::AuthorityEntityPage, StoreError>> + Send
        {
            self.inner.authority_entities_page(operator, after, limit)
        }

        fn authority_tokens_page(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            after: Option<&str>,
            limit: usize,
        ) -> impl Future<Output = Result<ratahq_store::AuthorityTokenPage, StoreError>> + Send
        {
            self.inner.authority_tokens_page(operator, after, limit)
        }

        fn authority_snapshot(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            limits: ratahq_store::AuthoritySnapshotLimits,
        ) -> impl Future<Output = Result<ratahq_store::AuthoritySnapshotRead, StoreError>> + Send
        {
            self.inner.authority_snapshot(operator, limits)
        }

        fn get_operation(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            key: &ratahq_store::OperationKey,
        ) -> impl Future<Output = Result<Option<OperationRecord>, StoreError>> + Send {
            self.inner.get_operation(operator, key)
        }

        fn get_operation_by_id(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            operation_id: &str,
        ) -> impl Future<Output = Result<Option<OperationRecord>, StoreError>> + Send {
            self.inner.get_operation_by_id(operator, operation_id)
        }

        fn authority_start_probe(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
        ) -> impl Future<Output = Result<ratahq_store::AuthorityStartProbe, StoreError>> + Send
        {
            self.inner.authority_start_probe(operator)
        }

        async fn business_history(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            query: &ratahq_store::BusinessHistoryQuery,
        ) -> Result<ratahq_store::BusinessHistoryPage, ratahq_store::StoreError> {
            self.inner.business_history(operator, query).await
        }

        async fn get_registration_archive(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            request_id: &str,
        ) -> Result<Option<ratahq_store::RegistrationArchiveRecord>, ratahq_store::StoreError>
        {
            self.inner
                .get_registration_archive(operator, request_id)
                .await
        }

        async fn registration_archives(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            application_id: &str,
            key_id: &str,
            verifying_key: &[u8; 32],
        ) -> Result<Vec<ratahq_store::RegistrationArchiveRecord>, ratahq_store::StoreError>
        {
            self.inner
                .registration_archives(operator, application_id, key_id, verifying_key)
                .await
        }

        async fn put_status_challenge(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            challenge: &ratahq_store::StatusChallengeRecord,
        ) -> Result<(), ratahq_store::StoreError> {
            self.inner.put_status_challenge(operator, challenge).await
        }

        async fn consume_status_challenge(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            challenge_id: &str,
            now_unix_seconds: u64,
        ) -> Result<Option<ratahq_store::StatusChallengeRecord>, ratahq_store::StoreError> {
            self.inner
                .consume_status_challenge(operator, challenge_id, now_unix_seconds)
                .await
        }

        async fn get_status_challenge(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            challenge_id: &str,
        ) -> Result<Option<ratahq_store::StatusChallengeRecord>, ratahq_store::StoreError> {
            self.inner
                .get_status_challenge(operator, challenge_id)
                .await
        }

        async fn put_subject_session(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            session: &ratahq_store::SubjectSessionRecord,
        ) -> Result<(), ratahq_store::StoreError> {
            self.inner.put_subject_session(operator, session).await
        }

        async fn get_subject_session(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            verifier: &str,
        ) -> Result<Option<ratahq_store::SubjectSessionRecord>, ratahq_store::StoreError> {
            self.inner.get_subject_session(operator, verifier).await
        }

        async fn touch_subject_session(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            verifier: &str,
            last_used_at_unix_seconds: u64,
        ) -> Result<bool, ratahq_store::StoreError> {
            self.inner
                .touch_subject_session(operator, verifier, last_used_at_unix_seconds)
                .await
        }

        async fn revoke_subject_session(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            verifier: &str,
            reason: &str,
            now_unix_seconds: u64,
        ) -> Result<bool, ratahq_store::StoreError> {
            self.inner
                .revoke_subject_session(operator, verifier, reason, now_unix_seconds)
                .await
        }

        async fn revoke_subject_session_family(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            family: &str,
            reason: &str,
            now_unix_seconds: u64,
        ) -> Result<u64, ratahq_store::StoreError> {
            self.inner
                .revoke_subject_session_family(operator, family, reason, now_unix_seconds)
                .await
        }

        async fn purge_subject_sessions(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            before_unix_seconds: u64,
        ) -> Result<u64, ratahq_store::StoreError> {
            self.inner
                .purge_subject_sessions(operator, before_unix_seconds)
                .await
        }
    }
    impl ratahq_store::EvidenceV2Store for ProbeStore {
        async fn put_evidence_record(
            &self,
            envelope: &ratahq_store::EvidenceRecordEnvelope,
        ) -> Result<ratahq_store::EvidencePutOutcome, ratahq_store::StoreError> {
            self.inner.put_evidence_record(envelope).await
        }

        async fn get_evidence_record(
            &self,
            tenant_id: &str,
            record_kind: &str,
            record_id: &str,
        ) -> Result<Option<ratahq_store::StoredEvidenceRecord>, ratahq_store::StoreError> {
            self.inner
                .get_evidence_record(tenant_id, record_kind, record_id)
                .await
        }

        async fn list_evidence_records(
            &self,
            tenant_id: &str,
        ) -> Result<Vec<ratahq_store::StoredEvidenceRecord>, ratahq_store::StoreError> {
            self.inner.list_evidence_records(tenant_id).await
        }

        async fn put_evidence_transition(
            &self,
            envelope: &ratahq_store::EvidenceTransitionEnvelope,
        ) -> Result<ratahq_store::EvidencePutOutcome, ratahq_store::StoreError> {
            self.inner.put_evidence_transition(envelope).await
        }

        async fn get_evidence_transition(
            &self,
            tenant_id: &str,
            transition_id: &str,
        ) -> Result<Option<ratahq_store::StoredEvidenceTransition>, ratahq_store::StoreError>
        {
            self.inner
                .get_evidence_transition(tenant_id, transition_id)
                .await
        }

        async fn list_evidence_transitions(
            &self,
            tenant_id: &str,
        ) -> Result<Vec<ratahq_store::StoredEvidenceTransition>, ratahq_store::StoreError> {
            self.inner.list_evidence_transitions(tenant_id).await
        }

        async fn erase_evidence_record(
            &self,
            request: &ratahq_store::EvidenceErasureRequest,
        ) -> Result<(), ratahq_store::StoreError> {
            self.inner.erase_evidence_record(request).await
        }

        async fn get_evidence_delivery(
            &self,
            delivery: &ratahq_store::EvidenceDeliveryKey,
        ) -> Result<Option<String>, ratahq_store::StoreError> {
            self.inner.get_evidence_delivery(delivery).await
        }

        async fn list_evidence_deliveries(
            &self,
            tenant_id: &str,
        ) -> Result<
            std::collections::BTreeMap<ratahq_store::EvidenceDeliveryKey, String>,
            ratahq_store::StoreError,
        > {
            self.inner.list_evidence_deliveries(tenant_id).await
        }

        async fn put_continuity_roster(
            &self,
            tenant_id: &str,
            roster: &ratahq_store::SealedContinuityRoster,
            expected: Option<ratahq_store::SnapshotRevision>,
        ) -> Result<ratahq_store::SnapshotRevision, ratahq_store::StoreError> {
            self.inner
                .put_continuity_roster(tenant_id, roster, expected)
                .await
        }

        async fn get_continuity_roster(
            &self,
            tenant_id: &str,
        ) -> Result<Option<ratahq_store::StoredContinuityRoster>, ratahq_store::StoreError>
        {
            self.inner.get_continuity_roster(tenant_id).await
        }

        async fn tenant_journal(
            &self,
            tenant_id: &str,
            after_tenant_sequence: u64,
            limit: usize,
        ) -> Result<Vec<ratahq_store::TenantJournalRecord>, ratahq_store::StoreError> {
            self.inner
                .tenant_journal(tenant_id, after_tenant_sequence, limit)
                .await
        }

        async fn tenant_journal_high_water(
            &self,
            tenant_id: &str,
        ) -> Result<u64, ratahq_store::StoreError> {
            self.inner.tenant_journal_high_water(tenant_id).await
        }

        async fn tenant_journal_head(
            &self,
            tenant_id: &str,
        ) -> Result<u64, ratahq_store::StoreError> {
            self.inner.tenant_journal_head(tenant_id).await
        }
    }
    impl ratahq_store::ContributionLedgerStore for ProbeStore {
        async fn contribution_projection(
            &self,
            _: &ratahq_engine::OperatorPrincipal,
            _: &ratahq_store::ContributionProjectionQuery,
        ) -> Result<ratahq_store::ContributionProjectionPage, StoreError> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst);
            if call == 0 {
                // A single-scope query started before a caller claim became visible.
                if let Some(ready) = &self.first_ready {
                    ready.notified().await;
                } else {
                    std::future::pending::<()>().await;
                }
            }
            Ok(ratahq_store::ContributionProjectionPage {
                snapshot_revision: Some(SnapshotRevision(1)),
                matched_grant: true,
                ..Default::default()
            })
        }

        async fn list_contribution_records(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
        ) -> Result<Vec<ratahq_store::StoredContributionRecord>, ratahq_store::StoreError> {
            self.inner.list_contribution_records(operator).await
        }

        async fn contribution_chain_head(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
        ) -> Result<Option<ratahq_store::ContributionChainHead>, ratahq_store::StoreError> {
            self.inner.contribution_chain_head(operator).await
        }

        async fn latest_contribution_record(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            kind: ratahq_store::ContributionRecordKind,
            record_key: &str,
        ) -> Result<Option<ratahq_store::StoredContributionRecord>, ratahq_store::StoreError>
        {
            self.inner
                .latest_contribution_record(operator, kind, record_key)
                .await
        }

        async fn first_contribution_record_in_scope(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            kind: ratahq_store::ContributionRecordKind,
            scope_key: &str,
        ) -> Result<Option<ratahq_store::StoredContributionRecord>, ratahq_store::StoreError>
        {
            self.inner
                .first_contribution_record_in_scope(operator, kind, scope_key)
                .await
        }

        async fn contribution_scope_claims(
            &self,
            operator: &ratahq_engine::OperatorPrincipal,
            scope_key: &str,
            after: Option<ratahq_store::ContributionScopePosition>,
            limit: u16,
        ) -> Result<Vec<ratahq_store::StoredContributionRecord>, ratahq_store::StoreError> {
            self.inner
                .contribution_scope_claims(operator, scope_key, after, limit)
                .await
        }
    }

    fn prepared(
        store: Arc<ProbeStore>,
        flights: Arc<ProjectionFetchCoalescer>,
        scopes: Vec<String>,
    ) -> PreparedPassportRead<ProbeStore> {
        PreparedPassportRead {
            store,
            operator: ratahq_engine::OperatorPrincipal::new("projection-flight-test").unwrap(),
            presented_token: String::new(),
            // This fixture exercises fetch only, not membership preparation/finalization.
            request: crate::consumer::OwnerPresentedProjectionRequest {
                subject: "fetch-only-subject".to_owned(),
                sources: Vec::new(),
                owner_presentation_grant_id: "grant".to_owned(),
                purpose: crate::ContributionPurpose::LivingRecord,
                recipient: "recipient".to_owned(),
                period: crate::ContributionPeriod {
                    starts_at_unix_seconds: 1,
                    ends_at_unix_seconds: 2,
                },
                after_claim_id: None,
                limit: None,
            },
            query: ratahq_store::ContributionProjectionQuery {
                scope_keys: scopes,
                grant_id: "grant".to_owned(),
                purpose: "living_record".to_owned(),
                recipient: "recipient".to_owned(),
                period_start: 1,
                period_end: 2,
                after_record_key: None,
                limit: 50,
            },
            caller_consent: crate::consumer::ConsentWitness {
                membership_epoch: 1,
                binding_epoch: 1,
                consent_revision: 0,
                standalone_matched: false,
            },
            source_scopes: Vec::new(),
            revision: SnapshotRevision(1),
            projection_fetches: flights,
        }
    }

    #[tokio::test]
    async fn concurrent_fetches_share_the_validated_projection_allocation() {
        let ready = Arc::new(tokio::sync::Notify::new());
        let store = Arc::new(ProbeStore {
            calls: AtomicUsize::new(0),
            inner: ratahq_store::InMemoryStore::new(),
            first_ready: Some(Arc::clone(&ready)),
        });
        let flights = Arc::new(ProjectionFetchCoalescer::default());
        let mut first =
            Box::pin(prepared(store.clone(), flights.clone(), vec!["caller".to_owned()]).fetch());
        let mut second =
            Box::pin(prepared(store.clone(), flights.clone(), vec!["caller".to_owned()]).fetch());
        let mut context = Context::from_waker(Waker::noop());
        assert!(first.as_mut().poll(&mut context).is_pending());
        assert!(second.as_mut().poll(&mut context).is_pending());
        assert_eq!(store.calls.load(Ordering::SeqCst), 1);
        ready.notify_one();
        let first = first.await.outcome.unwrap().projection.unwrap();
        let second = second.await.outcome.unwrap().projection.unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        let encoded = first.json_bytes().unwrap();
        assert_eq!(encoded.as_ref(), serde_json::to_vec(&**first).unwrap());
        assert!(Arc::ptr_eq(&encoded, &second.json_bytes().unwrap()));
        assert_eq!(store.calls.load(Ordering::SeqCst), 1);
        assert!(flights.lock().is_empty());
        let next = prepared(store.clone(), flights, vec!["caller".to_owned()])
            .fetch()
            .await
            .outcome
            .unwrap()
            .projection
            .unwrap();
        assert!(!Arc::ptr_eq(&encoded, &next.json_bytes().unwrap()));
        assert_eq!(store.calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn different_rendered_subjects_do_not_share_a_decoded_header() {
        let ready = Arc::new(tokio::sync::Notify::new());
        let store = Arc::new(ProbeStore {
            calls: AtomicUsize::new(0),
            inner: ratahq_store::InMemoryStore::new(),
            first_ready: Some(Arc::clone(&ready)),
        });
        let flights = Arc::new(ProjectionFetchCoalescer::default());
        let mut first =
            Box::pin(prepared(store.clone(), flights.clone(), vec!["caller".to_owned()]).fetch());
        assert!(
            first
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        let mut other = prepared(store.clone(), flights.clone(), vec!["caller".to_owned()]);
        other.request.subject = "different-rendered-subject".to_owned();
        let other = other.fetch().await.outcome.unwrap().projection.unwrap();
        assert_eq!(other.subject, "different-rendered-subject");
        ready.notify_one();
        let first = first.await.outcome.unwrap().projection.unwrap();
        assert_eq!(first.subject, "fetch-only-subject");
        assert_eq!(store.calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn caller_probe_does_not_join_an_older_single_scope_fetch() {
        let store = Arc::new(ProbeStore {
            calls: AtomicUsize::new(0),
            inner: ratahq_store::InMemoryStore::new(),
            first_ready: None,
        });
        let flights = Arc::new(ProjectionFetchCoalescer::default());
        let single = prepared(store.clone(), flights.clone(), vec!["caller".to_owned()]);
        let mut old = Box::pin(single.fetch());
        assert!(matches!(
            old.as_mut().poll(&mut Context::from_waker(Waker::noop())),
            Poll::Pending
        ));
        assert_eq!(flights.lock().len(), 1);
        let union = prepared(
            store.clone(),
            flights.clone(),
            vec!["caller".to_owned(), "source".to_owned()],
        );
        let fetched = tokio::time::timeout(std::time::Duration::from_secs(1), union.fetch())
            .await
            .unwrap();
        assert!(fetched.outcome.unwrap().caller_row_matched);
        assert_eq!(store.calls.load(Ordering::SeqCst), 3);
        // Dropping the only remaining reader must not retain its abandoned selection.
        drop(old);
        assert!(flights.lock().is_empty());
    }

    #[tokio::test]
    async fn separate_publications_do_not_join_an_old_projection_attempt() {
        let store = Arc::new(ProbeStore {
            calls: AtomicUsize::new(0),
            inner: ratahq_store::InMemoryStore::new(),
            first_ready: None,
        });
        let old_flights = Arc::new(ProjectionFetchCoalescer::default());
        let old = prepared(
            store.clone(),
            old_flights.clone(),
            vec!["caller".to_owned()],
        );
        let mut old = Box::pin(old.fetch());
        assert!(matches!(
            old.as_mut().poll(&mut Context::from_waker(Waker::noop())),
            Poll::Pending
        ));
        let new_flights = Arc::new(ProjectionFetchCoalescer::default());
        let new = prepared(
            store.clone(),
            new_flights.clone(),
            vec!["caller".to_owned()],
        );
        let fetched = new.fetch().await;
        assert!(fetched.outcome.unwrap().caller_row_matched);
        assert_eq!(store.calls.load(Ordering::SeqCst), 2);
        assert!(new_flights.lock().is_empty());
        assert_eq!(old_flights.lock().len(), 1);
        drop(old);
        assert!(old_flights.lock().is_empty());
    }
}
