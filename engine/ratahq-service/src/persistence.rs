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
//! A command is staged synchronously as a complete sealed candidate, the live checkpoint is
//! restored, and only then is the candidate written. The ordering has one honest consequence
//! and one hazard, and both are stated rather than designed around:
//!
//! - **A crash between the two loses the command.** On restart the service reloads the last
//!   durable snapshot, which does not contain it. The change is gone, not half-applied.
//!   `Ok` is returned only after the write succeeds, so no caller is ever told a lost command
//!   succeeded: a crash in this window means the caller was told nothing at all, because the
//!   process is dead. That is the safe direction to fail.
//!
//! - **A reported write failure is not proof the write failed.** A timeout, or a failure after
//!   the backend committed, is indistinguishable from a real failure *in the error alone*. So
//!   the error is not trusted on its own: on failure the store is read back and compared to the
//!   sealed bytes. If the store holds them, the write committed and the command returns `Ok` —
//!   refusing there would tell a caller that a durable change had failed. This is possible
//!   because the sealed snapshot is a receipt: the exact bytes that were meant to land can be
//!   compared to the bytes that are there.
//!
//! - **What remains genuinely unresolvable is narrower than "dual writes are ambiguous".** If
//!   the read-back *itself* fails, nothing here can tell whether the change landed, and
//!   [`ServiceError::PersistenceUnobservable`] says exactly that: the refusal proves nothing.
//!   Only a restart, which reloads whatever is actually durable, settles it. A single
//!   acknowledgement over an unreliable link can always be wrong about commit; that is not
//!   fixable by ordering two operations, and it is not claimed to be.
//!
//! - **Poisoning is the last resort, not the first response.** The write is retried
//!   ([`MAX_WRITE_ATTEMPTS`], safe because it is replace-whole over identical bytes with one
//!   writer) and the store is observed between attempts. A write that is PROVEN absent — the
//!   store reported [`StoreError::NotCommitted`] (it failed before its commit was sent), or
//!   exact readback still shows the pre-command revision after every attempt — does not
//!   poison: the candidate was never installed, live memory is the pre-command checkpoint, and
//!   the caller receives the retryable [`ServiceError::PersistenceRetryable`]. Only an outcome
//!   this instance cannot decide (readback unavailable after an ambiguous failure), a divergent
//!   durable state, or cancellation while a store future is pending, poisons.
//!
//! - **Refusal and cancellation expose only the prior complete state.** Staging checkpoints and
//!   restores identity, sessions, policy, directory and registry together. The candidate is
//!   installed only after durable acknowledgement or exact-byte readback; cancellation while a
//!   store future is pending leaves the wrapper poisoned and the live service at its checkpoint.
//!
//! - **The checkpoint is the durable seal, not a fresh one.** The wrapper keeps the sealed
//!   state live memory was decoded from. A command runs on copies of the live components equal
//!   to that decode, the candidate is sealed once, and the originals are put back; after the
//!   durable write only the components whose sealed bytes changed are decoded from the
//!   candidate. This is the same state the full seal → reinstall → install sequence produces,
//!   without its second seal and two full decodes. A restored snapshot is reused only if it
//!   reseals byte-identically; otherwise, and before genesis, staging takes the original path.
//!
//! - **The singleton seal gate can poison a service whose memory is legally ahead.** A commit
//!   whose effect leaves a system-created singleton tenant awaiting its application succeeds in
//!   memory — that transient is legal there — but the seal that follows refuses, and a failed
//!   seal poisons the [`PersistedService`]: every later write refuses until an operator restart
//!   reloads the last durable state and discards the awaiting singleton. A singleton tenant and
//!   its application must therefore be created in ONE command. The mirror image at start-up: a
//!   snapshot written before the seal gate existed that holds an awaiting singleton still
//!   loads — restore has no such check — and then poisons on the next commit, for exactly the
//!   same reason.
//!
//! # What is durable, and what is not
//!
//! Complete service snapshots are the sole durable revision authority. Contribution claims and
//! lifecycle events are append-only rows, atomically published with the snapshot and witnessed by
//! its sealed length/head chain. Startup compares the current stored head and sequence with that
//! witness in O(1); it does not replay historical bytes. Queries verify returned row digests, and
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
//! - **Sealing covers authority, not the contribution ledger, on every change.** Each command
//!   writes only its new contribution rows and a constant-size chain witness. Other authoritative
//!   state (including tokens and assertion replay metadata) remains sealed. Subject participation
//!   epochs are derived from the first admitted claim row in each subject scope.
//! - **No external commit oracle.** Exact-byte readback resolves outcomes the configured store
//!   can observe, including a retry conflict after a lost acknowledgement. If both write and
//!   observation are unavailable, the instance still poisons and only restart settles truth;
//!   "poisoned" therefore does not by itself prove either committed or absent.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use ratahq_store::{
    AtomicServiceOperationOutcome, ContributionChainHead, ContributionRecordKind, OperationRecord,
    SealedServiceSnapshot, SnapshotRevision, Store, StoreError,
};
use ratahq_tenancy::{
    GenesisOwnerReceipt, GenesisPlanDigest, GenesisPublicationRevision, GenesisRegistryPlan,
    GenesisRegistryRequest,
    domain::{AttemptId, UnixSeconds},
};

/// How many times a durable write is attempted before the service gives up.
///
/// Retrying is safe because the write is replace-whole over the same sealed bytes and there is
/// one writer: a repeat is byte-identical, not a second version.
pub const MAX_WRITE_ATTEMPTS: usize = 3;

use crate::{
    consumer::{
        ClientLifecycleCommand, ClientLifecycleResult, ConsumerSubmissionCommand,
        LifecycleEventResult, LifecycleEventRows, ManagementOnboardingCommand, OnboardingResult,
        OperationView, PreparedConsumerOperation, RegistrationDecisionCommand,
        RegistrationDecisionResult, RegistrationFilingCommand, RegistrationFilingResult,
        RegistrationRequestListView, RegistrationRequestView, SubmitLifecycleEventCommand,
        SubmitTypedClaimCommand, TrustResult, TypedClaimResult, TypedClaimRows, contribution_key,
    },
    error::ServiceError,
    service::{LocalGenesisApproval, RataHqService, ServiceConfig},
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
    /// The sealed state at `revision` whose verified decode every live component equals.
    ///
    /// It is set only where that holds by construction: a snapshot restored at start that
    /// reseals byte-identically, the genesis state installed by full decode, and each staged
    /// candidate after installation. With it, a command is staged without re-sealing and
    /// re-decoding the checkpoint; without it, staging uses the original checkpoint path.
    checkpoint: Option<crate::service::SealedServiceState>,
    /// Exact local operator intent fixed before this persisted service was started.
    genesis_approval: Option<LocalGenesisApproval>,
    health: PersistenceHealth,
    /// Test-only: stage every command through the original checkpoint path, as the reference
    /// the staging oracle compares the checkpoint-reusing path against.
    #[cfg(test)]
    reference_staging: bool,
}

/// An authorized, instance-bound Passport read. Fetching owns no service borrow or lock.
/// The token, selection and revision cannot be substituted by callers or exposed via Debug.
pub struct PreparedPassportRead<S: Store> {
    store: Arc<S>,
    operator: ratahq_engine::OperatorPrincipal,
    presented_token: String,
    request: crate::consumer::OwnerPresentedProjectionRequest,
    query: ratahq_store::ContributionProjectionQuery,
    revision: SnapshotRevision,
}

/// An opaque fetched result that must be finalized by its originating service before release.
pub struct FetchedPassportRead<S: Store> {
    prepared: PreparedPassportRead<S>,
    outcome: PassportFetchOutcome,
}

enum PassportFetchOutcome {
    Page {
        revision: Option<SnapshotRevision>,
        projection: Result<crate::consumer::PassportProjection, ServiceError>,
    },
    StoreFailure(ServiceError),
}

impl<S: Store> PreparedPassportRead<S> {
    /// Run the store query and decode at most limit + 1 payloads outside the service mutex.
    /// Even failures remain opaque until final authorization has been checked.
    pub async fn fetch(self) -> FetchedPassportRead<S> {
        let outcome = match self
            .store
            .contribution_projection(&self.operator, &self.query)
            .await
        {
            Ok(page) => PassportFetchOutcome::Page {
                revision: page.snapshot_revision,
                projection: RataHqService::project_contribution_page(
                    &self.request,
                    &self.query,
                    page,
                ),
            },
            Err(error) => {
                PassportFetchOutcome::StoreFailure(ServiceError::DurableStateUnreadable {
                    detail: error.to_string(),
                })
            }
        };
        FetchedPassportRead {
            prepared: self,
            outcome,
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
}

/// A fetched claim row that is released only after reauthorization by the same instance.
pub struct FetchedDisputeRead<S: Store> {
    prepared: PreparedDisputeRead<S>,
    outcome: Result<Option<ratahq_store::StoredContributionRecord>, ServiceError>,
}

impl<S: Store> PreparedDisputeRead<S> {
    /// Run the one store lookup outside the service mutex. Failures stay opaque until finalize.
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
pub struct PersistenceHealth(Arc<AtomicU8>);

impl PersistenceHealth {
    fn new() -> Self {
        Self(Arc::new(AtomicU8::new(PersistenceStatus::Ready as u8)))
    }

    /// Observe the entire lifecycle with one atomic load.
    pub fn status(&self) -> PersistenceStatus {
        match self.0.load(Ordering::SeqCst) {
            0 => PersistenceStatus::Ready,
            1 => PersistenceStatus::Committing,
            _ => PersistenceStatus::Poisoned,
        }
    }
}

/// Fail closed on cancellation or error, without overwriting a successful install.
struct InFlightCommit(PersistenceHealth);

impl Drop for InFlightCommit {
    fn drop(&mut self) {
        let _ = self.0.0.compare_exchange(
            PersistenceStatus::Committing as u8,
            PersistenceStatus::Poisoned as u8,
            Ordering::SeqCst,
            Ordering::SeqCst,
        );
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;

    #[test]
    fn commit_guard_drop_only_poisons_an_unresolved_commit() {
        let health = PersistenceHealth::new();
        let observer = health.clone();
        assert_eq!(observer.status(), PersistenceStatus::Ready);

        health
            .0
            .store(PersistenceStatus::Committing as u8, Ordering::SeqCst);
        let guard = InFlightCommit(health.clone());
        assert_eq!(observer.status(), PersistenceStatus::Committing);
        // Successful installation publishes Ready before the guard leaves scope.
        health
            .0
            .store(PersistenceStatus::Ready as u8, Ordering::SeqCst);
        assert_eq!(observer.status(), PersistenceStatus::Ready);
        drop(guard);
        assert_eq!(observer.status(), PersistenceStatus::Ready);

        health
            .0
            .store(PersistenceStatus::Committing as u8, Ordering::SeqCst);
        let guard = InFlightCommit(health.clone());
        assert_eq!(observer.status(), PersistenceStatus::Committing);
        drop(guard);
        assert_eq!(observer.status(), PersistenceStatus::Poisoned);
        drop(InFlightCommit(health));
        assert_eq!(observer.status(), PersistenceStatus::Poisoned);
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

impl<S: Store> PersistedService<S> {
    /// Start a service, restoring its complete sealed state if one was written before.
    ///
    /// An absent snapshot starts a fresh service requiring genesis. A snapshot that fails to
    /// verify or revalidate refuses: starting empty because durable state looked wrong would
    /// silently discard every registered application and free every tombstoned identifier for
    /// reuse, which is the one outcome the registry contract calls release-blocking.
    pub async fn start(config: ServiceConfig, store: S) -> Result<Self, ServiceError> {
        let operator = config.operator.clone();
        let genesis_approval = config.local_genesis_approval.clone();

        let complete = store
            .get_service_snapshot(&operator)
            .await
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            })?;
        if let Some(stored) = complete {
            let sealed =
                crate::service::SealedServiceState::from_bytes(&stored.snapshot.snapshot_bytes)?;
            let service = RataHqService::restore_sealed(config, &sealed, stored.revision)?;
            service.verify_contribution_chain_head(
                load_contribution_chain_head(&store, &operator)
                    .await?
                    .as_ref(),
            )?;
            // Live memory is the decode of the stored state. Reuse it as the staging checkpoint
            // only if resealing that decode reproduces it exactly, which is what staging from
            // a fresh checkpoint seal would otherwise have produced.
            let checkpoint = service
                .seal(stored.revision)
                .is_ok_and(|resealed| resealed == sealed)
                .then_some(sealed);
            return Ok(Self {
                service,
                store: Arc::new(store),
                operator,
                revision: Some(stored.revision),
                checkpoint,
                genesis_approval,
                health: PersistenceHealth::new(),
                #[cfg(test)]
                reference_staging: false,
            });
        }

        if load_contribution_chain_head(&store, &operator)
            .await?
            .is_some()
        {
            return Err(ServiceError::StartRefused {
                detail: "contribution records exist without a complete service snapshot".to_owned(),
            });
        }

        let (service, _maintenance) = RataHqService::start(config)?;

        Ok(Self {
            service,
            store: Arc::new(store),
            operator,
            revision: None,
            checkpoint: None,
            genesis_approval,
            health: PersistenceHealth::new(),
            #[cfg(test)]
            reference_staging: false,
        })
    }

    /// Read-only access to the service. Available even when poisoned: reading state that is
    /// about to be discarded is how an operator works out what was lost.
    pub fn service(&self) -> &RataHqService {
        &self.service
    }

    /// Whether business operations must refuse, including while a commit is unresolved.
    pub fn is_poisoned(&self) -> bool {
        self.health.status() != PersistenceStatus::Ready
    }

    /// Shared, read-only lifecycle observation without taking the service lock.
    pub fn health(&self) -> PersistenceHealth {
        self.health.clone()
    }

    /// Enter the unresolved write window; only successful installation restores readiness.
    fn begin_commit(&self) -> InFlightCommit {
        self.health
            .0
            .store(PersistenceStatus::Committing as u8, Ordering::SeqCst);
        InFlightCommit(self.health())
    }

    fn ensure_not_poisoned(&self) -> Result<(), ServiceError> {
        if self.is_poisoned() {
            Err(ServiceError::Poisoned)
        } else {
            Ok(())
        }
    }

    fn mark_poisoned(&self) {
        self.health
            .0
            .store(PersistenceStatus::Poisoned as u8, Ordering::SeqCst);
    }

    fn clear_poisoned(&self) {
        self.health
            .0
            .store(PersistenceStatus::Ready as u8, Ordering::SeqCst);
    }

    /// Leave the unresolved write window after a failed durable write.
    ///
    /// Only [`ServiceError::PersistenceRetryable`] — a write proven absent — restores
    /// readiness. The candidate was staged on a checkpointed service and never installed, and
    /// `self.revision` was not advanced, so live memory is exactly the pre-command durable
    /// state. Every other failure is left to the in-flight guard, which poisons.
    fn settle_failed_write(&self, error: ServiceError) -> ServiceError {
        if matches!(error, ServiceError::PersistenceRetryable { .. }) {
            self.clear_poisoned();
        }
        error
    }

    /// Profile-only: force every command through the original checkpoint staging path.
    #[cfg(all(test, ratahq_write_path_profile))]
    pub(crate) fn set_reference_staging(&mut self, reference: bool) {
        self.reference_staging = reference;
    }

    /// The durable revision this service last saw.
    pub fn revision(&self) -> Option<SnapshotRevision> {
        self.revision
    }

    /// Seal the whole service state, anchored to the durable revision this service last saw.
    ///
    /// Refuses before any durable write has happened: a seal with no revision would be a
    /// freshness anchor that does not exist, and restoring it could never be checked against a
    /// current store revision. There is no revision-less seal.
    pub fn seal_state(&self) -> Result<crate::service::SealedServiceState, ServiceError> {
        let revision = self.revision.ok_or_else(|| ServiceError::StartRefused {
            detail: "no durable revision has been read or written yet, so the seal has no \
                     freshness anchor to bind"
                .to_owned(),
        })?;
        self.service.seal(revision)
    }

    /// Restore a whole sealed service state, checking it against the store's OWN current
    /// revision.
    ///
    /// Restores are fresh when the store is reachable and the revision is current. This is the
    /// caller that reads the revision: it asks the store for the operator's current snapshot
    /// and hands that revision to [`crate::service::RataHqService::restore_sealed_with_chain_head`]. An
    /// unreachable store fails that read and refuses with
    /// [`ServiceError::DurableStateUnreadable`] — it never falls back to skipping the
    /// comparison. A store that holds no snapshot has no current revision for the sealed state
    /// to match, and refuses as [`ServiceError::StaleSealedState`].
    ///
    /// The returned service is the restored one; nothing is written to the store here.
    pub async fn restore_sealed_state(
        config: ServiceConfig,
        store: &S,
        sealed: &crate::service::SealedServiceState,
    ) -> Result<RataHqService, ServiceError> {
        let operator = config.operator.clone();
        let stored = store
            .get_service_snapshot(&operator)
            .await
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: format!(
                    "the store could not be reached to establish the current revision for a \
                     sealed-state restore: {error}"
                ),
            })?;
        if stored.is_none()
            && load_contribution_chain_head(store, &operator)
                .await?
                .is_some()
        {
            return Err(ServiceError::StartRefused {
                detail: "contribution records exist without a complete service snapshot".to_owned(),
            });
        }
        let current_revision = stored
            .ok_or_else(|| ServiceError::StaleSealedState {
                detail: format!(
                    "sealed at revision {} but the store holds no complete snapshot for this \
                     operator, so no revision is current",
                    sealed.revision
                ),
            })?
            .revision;
        let service = RataHqService::restore_sealed(config, sealed, current_revision)?;
        service.verify_contribution_chain_head(
            load_contribution_chain_head(store, &operator)
                .await?
                .as_ref(),
        )?;
        Ok(service)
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
    /// The registry transition is staged on a detached clone and sealed with every other service
    /// component at revision 1. The write or exact readback must return that same revision.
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

        let sealed = match self
            .service
            .seal_with_registry(&candidate, publication_revision)
        {
            Ok(sealed) => sealed,
            Err(error) => {
                // Checked genesis plans are bounded/serializable and the current in-process
                // Ed25519 signer is infallible, so this is a defensive boundary rather than a
                // runtime-reachable fault today. Keep the safe disposition if either changes.
                self.mark_poisoned();
                return Err(ServiceError::PersistenceFailed {
                    detail: format!(
                        "the staged complete genesis state could not be sealed: {error}"
                    ),
                });
            }
        };
        let stored = SealedServiceSnapshot {
            snapshot_bytes: sealed.to_bytes()?,
        };
        ratahq_store::check_sealed_service_snapshot(&stored).map_err(|error| {
            ServiceError::PersistenceFailed {
                detail: format!("complete genesis state exceeds the publication budget: {error}"),
            }
        })?;

        // Deliberately before the first await. Dropping this future at any persistence await
        // leaves the detached candidate uninstalled and this instance stopped.
        let _in_flight = self.begin_commit();
        let revision = self
            .persist_exact_service_snapshot(&stored)
            .await
            .map_err(|error| self.settle_failed_write(error))?;
        if revision != publication_revision {
            return Err(ServiceError::GenesisPublicationRevisionMismatch {
                expected: publication_revision,
                found: revision,
            });
        }

        self.service
            .install_sealed_candidate(&sealed, publication_revision)?;
        self.revision = Some(revision);
        self.checkpoint = Some(sealed);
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
        let mut candidate = self.service.registry_checkpoint();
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

    /// Run one command, then make its effect durable.
    ///
    /// A command that refuses changes nothing, so nothing is written and the service is not
    /// poisoned: only a command that took effect can leave memory ahead of the store.
    /// A fresh service must cross typed genesis before ordinary durable commands.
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

    /// Token issuance repeats authentication inside the durable command. Only a
    /// configured management grant may use the recovery reserve, so a full ordinary
    /// budget cannot prevent an operator from obtaining a token to revoke authority.
    pub async fn exchange_client_assertion(
        &mut self,
        request: crate::client_auth::ClientAssertionRequest<'_>,
        entropy: crate::client_auth::TokenEntropy,
        now: u64,
    ) -> Result<crate::client_auth::TokenOutcome, ServiceError> {
        self.preverify_client_assertion(request.clone(), now)?;
        let management = self
            .service
            .client_authority()
            .grant(request.client_id)
            .is_some_and(|grant| {
                grant
                    .scopes
                    .iter()
                    .any(|scope| scope == crate::consumer::MANAGEMENT_SCOPE)
            });
        let limit = if management {
            crate::snapshot_capacity::MAX_AUTHORITY_BYTES
        } else {
            crate::snapshot_capacity::NORMAL_AUTHORITY_BYTES
        };
        self.run_with_capacity(limit, |owner| {
            owner.exchange_client_assertion(request, entropy, now)
        })
        .await
    }

    pub async fn commit<Outcome>(
        &mut self,
        command: impl FnOnce(&mut RataHqService) -> Result<Outcome, ServiceError>,
    ) -> Result<Outcome, ServiceError> {
        self.ensure_command_ready()?;
        self.run(command).await
    }

    /// Trusted in-process recovery/revocation only. This reserve is not available to
    /// normal HTTP admission; all authority checks inside the command still apply.
    pub async fn commit_recovery<Outcome>(
        &mut self,
        command: impl FnOnce(&mut RataHqService) -> Result<Outcome, ServiceError>,
    ) -> Result<Outcome, ServiceError> {
        self.ensure_command_ready()?;
        self.run_with_capacity(crate::snapshot_capacity::MAX_AUTHORITY_BYTES, command)
            .await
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
            .prepare_onboarding(presented_token, command, now)?;
        self.run_consumer_operation(prepared, now, RataHqService::onboard_workload)
            .await
    }

    pub async fn file_registration_request(
        &mut self,
        presented_token: &str,
        command: RegistrationFilingCommand,
        now: u64,
    ) -> Result<OperationView<RegistrationFilingResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self
            .service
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
        let prepared = self.service.prepare_registration_decision(
            presented_token,
            command.with_operator_principal(self.operator.to_string()),
            now,
        )?;
        self.run_consumer_operation(prepared, now, RataHqService::decide_registration_request)
            .await
    }

    pub async fn registration_request(
        &self,
        presented_token: &str,
        request_id: &str,
        now: u64,
    ) -> Result<RegistrationRequestView, ServiceError> {
        self.ensure_not_poisoned()?;
        self.service
            .registration_request_view(presented_token, request_id, now)
    }

    pub async fn registration_requests(
        &self,
        presented_token: &str,
        status: &str,
        now: u64,
    ) -> Result<RegistrationRequestListView, ServiceError> {
        self.ensure_not_poisoned()?;
        self.service
            .registration_request_views(presented_token, status, now)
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
            .prepare_client_lifecycle(presented_token, command, now)?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok(original);
        }
        self.commit_recovery(move |service| service.manage_client_lifecycle(prepared, now))
            .await
    }

    pub async fn submit_trust_input(
        &mut self,
        presented_token: &str,
        command: ConsumerSubmissionCommand,
        now: u64,
    ) -> Result<OperationView<TrustResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self
            .service
            .prepare_trust_input(presented_token, command, now)?;
        self.run_consumer_operation(prepared, now, RataHqService::submit_trust_input)
            .await
    }

    pub async fn submit_typed_claim(
        &mut self,
        presented_token: &str,
        command: SubmitTypedClaimCommand,
        now: u64,
    ) -> Result<OperationView<TypedClaimResult>, ServiceError> {
        self.ensure_command_ready()?;
        let prepared = self
            .service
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
        let (existing, (claim_outcome, subject_outcome)) = join_reads(
            self.existing_consumer_operation(&prepared, now),
            join_reads(
                self.store.latest_contribution_record(
                    &self.operator,
                    ContributionRecordKind::Claim,
                    &claim_key,
                ),
                self.store.first_contribution_record_in_scope(
                    &self.operator,
                    ContributionRecordKind::Claim,
                    &subject_key,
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
        let prepared =
            self.service
                .prepare_contribution_lifecycle_event(presented_token, command, now)?;
        if let Some(original) = self.existing_consumer_operation(&prepared, now).await? {
            return Ok(original);
        }
        let claim_key = contribution_key(
            prepared.workload(),
            &prepared.command().event.target_claim_id,
        );
        let event_key = contribution_key(prepared.workload(), &prepared.command().event.event_id);
        let claim = self
            .store
            .latest_contribution_record(&self.operator, ContributionRecordKind::Claim, &claim_key)
            .await
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            })?;
        let event = if claim.is_some() {
            self.store
                .latest_contribution_record(
                    &self.operator,
                    ContributionRecordKind::Event,
                    &event_key,
                )
                .await
                .map_err(|error| ServiceError::DurableStateUnreadable {
                    detail: error.to_string(),
                })?
        } else {
            None
        };
        let replacement_claim = if claim.is_some()
            && event.is_none()
            && prepared.command().event.kind
                == crate::consumer::ContributionLifecycleKind::Supersession
        {
            if let Some(replacement_id) = &prepared.command().event.replacement_claim_id {
                let replacement_key = contribution_key(prepared.workload(), replacement_id);
                self.store
                    .latest_contribution_record(
                        &self.operator,
                        ContributionRecordKind::Claim,
                        &replacement_key,
                    )
                    .await
                    .map_err(|error| ServiceError::DurableStateUnreadable {
                        detail: error.to_string(),
                    })?
            } else {
                None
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
        };
        self.run(move |service| service.submit_contribution_lifecycle_event(prepared, rows, now))
            .await
    }

    /// Lookup is read-only: cancellation here cannot leave an unpublished mutation. Only an
    /// absent receipt enters run(), whose write guard starts before its first store-write await.
    async fn run_consumer_operation<C, T: serde::de::DeserializeOwned>(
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

    async fn existing_consumer_operation<C, T: serde::de::DeserializeOwned>(
        &self,
        prepared: &PreparedConsumerOperation<C>,
        now: u64,
    ) -> Result<Option<OperationView<T>>, ServiceError> {
        let replay_cutoff = self
            .service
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
            // conflicts: the store releases its key on the commit, so the request proceeds as
            // new and an exact retry meets the staleness bound before staging.
            .filter(|original| original.created_at_unix_seconds >= replay_cutoff)
        {
            if original.semantic_fingerprint_sha256 != prepared.fingerprint() {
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
        self.run_with_capacity(crate::snapshot_capacity::NORMAL_AUTHORITY_BYTES, command)
            .await
    }

    async fn run_with_capacity<Outcome>(
        &mut self,
        limit: usize,
        command: impl FnOnce(&mut RataHqService) -> Result<Outcome, ServiceError>,
    ) -> Result<Outcome, ServiceError> {
        self.ensure_not_poisoned()?;

        // This pass borrows live authority and short-circuits before staging clones.
        self.service
            .check_snapshot_capacity(self.service.registry(), limit)?;

        let current_revision = self.revision.ok_or_else(|| ServiceError::StartRefused {
            detail: "a complete service command cannot be staged without a durable revision"
                .to_owned(),
        })?;
        let candidate_revision = current_revision
            .0
            .checked_add(1)
            .map(SnapshotRevision)
            .ok_or_else(|| ServiceError::PersistenceFailed {
                detail: format!("durable revision {current_revision} cannot be advanced"),
            })?;

        // The checkpoint-reusing path is taken only with a checkpoint live memory is proven to
        // be the decode of; otherwise the original path seals and reinstalls a fresh one.
        // Live memory is back at the checkpoint on every staging return, so it stays valid
        // until a candidate is installed.
        #[cfg(test)]
        if self.reference_staging {
            self.checkpoint = None;
        }
        let staged = match &self.checkpoint {
            Some(checkpoint) => {
                self.service
                    .stage_command_on_checkpoint(checkpoint, candidate_revision, command)
            }
            None => self
                .service
                .stage_command(current_revision, candidate_revision, command),
        };
        let (outcome, candidate, pending_operation) = match staged {
            Ok(staged) => staged,
            Err(error) => {
                // A checkpoint that could not be reinstalled leaves live memory uncertain
                // relative to durable state: poison so nothing serves it.
                if matches!(error, ServiceError::CheckpointReinstallFailed { .. }) {
                    self.mark_poisoned();
                }
                return Err(error);
            }
        };
        candidate.check_capacity(limit)?;
        let stored = SealedServiceSnapshot {
            snapshot_bytes: candidate.to_bytes()?,
        };
        // Capacity preflight before any poison: a command whose complete state cannot be
        // published is refused as an ordinary error, the live checkpoint stays installed, and
        // the next healthy command proceeds. Only an attempted durable write may poison.
        ratahq_store::check_sealed_service_snapshot(&stored).map_err(|error| {
            ServiceError::PersistenceFailed {
                detail: format!("complete service state exceeds the publication budget: {error}"),
            }
        })?;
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
        }

        // Deliberately before the first await. Cancellation leaves the live checkpoint in place
        // and this wrapper poisoned until restart settles the durable outcome.
        let _in_flight = self.begin_commit();
        let persisted = if let Some(pending) = &pending_operation {
            self.persist_atomic_service_operation(
                &stored,
                pending,
                current_revision,
                candidate_revision,
            )
            .await
        } else {
            self.persist_exact_service_snapshot(&stored).await
        };
        let revision = persisted.map_err(|error| self.settle_failed_write(error))?;
        if revision == current_revision {
            self.clear_poisoned();
            return Ok(outcome);
        }
        if revision != candidate_revision {
            return Err(ServiceError::PersistenceConflict {
                detail: format!(
                    "the complete state was sealed for revision {candidate_revision} but the \
                     store returned revision {revision}"
                ),
            });
        }
        match &self.checkpoint {
            Some(checkpoint) => {
                self.service
                    .install_staged_candidate(checkpoint, &candidate, candidate_revision)?
            }
            None => self
                .service
                .install_sealed_candidate(&candidate, candidate_revision)?,
        }
        self.revision = Some(revision);
        self.checkpoint = Some(candidate);
        self.clear_poisoned();
        Ok(outcome)
    }

    async fn persist_atomic_service_operation(
        &mut self,
        stored: &SealedServiceSnapshot,
        pending: &crate::service::PendingOperation,
        current_revision: SnapshotRevision,
        candidate_revision: SnapshotRevision,
    ) -> Result<SnapshotRevision, ServiceError> {
        let operation = &pending.record;
        let mut last_error = String::new();
        // Set once any attempt failed after it may have sent COMMIT.
        let mut ambiguous = false;
        for _ in 0..MAX_WRITE_ATTEMPTS {
            match self
                .store
                .put_service_snapshot_and_operation(
                    &self.operator,
                    stored,
                    current_revision,
                    operation,
                    pending.prune_before_unix_seconds,
                    &pending.records,
                    pending.expected_record_count,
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
                            stored,
                            operation,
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
                Err(error @ StoreError::RevisionConflict { .. }) => {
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
                    if original == *operation
                        && found.revision == candidate_revision
                        && found.snapshot.snapshot_bytes == stored.snapshot_bytes =>
                {
                    return Ok(candidate_revision);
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

    async fn reconcile_existing_operation(
        &self,
        stored: &SealedServiceSnapshot,
        operation: &OperationRecord,
        original: &OperationRecord,
        current_revision: SnapshotRevision,
        candidate_revision: SnapshotRevision,
        revision: SnapshotRevision,
    ) -> Result<SnapshotRevision, ServiceError> {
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
            }) {
                return Ok(candidate_revision);
            }
        }
        Err(ServiceError::PersistenceConflict {
            detail: format!(
                "exact operation exists at service revision {revision}, outside the staged lineage {current_revision}->{candidate_revision}"
            ),
        })
    }

    /// Authorize the workload, then fetch its immutable receipt by opaque id. Missing receipts,
    /// receipts owned by another workload, and receipts of another operation kind are
    /// indistinguishable to the caller. For callers with exclusive ownership of the service;
    /// shared owners use prepare/fetch/finalize so the store await does not hold their lock.
    pub async fn get_consumer_operation<T: crate::consumer::ConsumerOperationResult>(
        &self,
        presented_token: &str,
        operation_id: &str,
        required_scope: &str,
        now: u64,
    ) -> Result<Option<crate::consumer::OperationView<T>>, ServiceError> {
        let prepared = self.prepare_consumer_operation_read::<T>(
            presented_token,
            operation_id,
            required_scope,
            now,
        )?;
        let fetched = prepared.fetch().await;
        self.finalize_consumer_operation_read(fetched, now)
    }

    /// Authorize an operation-receipt read under the owning-service lock.
    pub fn prepare_consumer_operation_read<T: crate::consumer::ConsumerOperationResult>(
        &self,
        presented_token: &str,
        operation_id: &str,
        required_scope: &str,
        now: u64,
    ) -> Result<PreparedOperationRead<S, T>, ServiceError> {
        self.ensure_not_poisoned()?;
        let workload = self
            .service
            .authorize(presented_token, required_scope, now)?;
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
            self.service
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
        let replay_cutoff = self
            .service
            .client_authority()
            .operation_replay_cutoff(now)?;
        fetched
            .outcome?
            .filter(|record| {
                // An expired row the amortized purge has not reached yet reads as absent.
                record.created_at_unix_seconds >= replay_cutoff
                    && record.key.client_id == workload.client_id
                    && record.key.application_id == workload.application_id
                    && record.key.tenant_id == workload.tenant_id
                    && record.key.operation_kind == T::OPERATION_KIND
            })
            .map(|record| crate::consumer::decode_operation_view(record.result_bytes))
            .transpose()
    }

    /// Prepare under the owning-service lock, fetch without it, then finalize under that lock
    /// with a freshly sampled trusted time. An unpublished instance cannot authorize a read.
    pub fn prepare_passport_read(
        &self,
        presented_token: &str,
        request: crate::consumer::OwnerPresentedProjectionRequest,
        now: u64,
    ) -> Result<PreparedPassportRead<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let query = self
            .service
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
            revision,
        })
    }

    /// Release a fetched success or failure only after reauthorization by the same instance.
    /// The SQL snapshot may precede intervening local writes, but may neither predate prepare
    /// nor exceed this instance's published authority. External writers therefore fail closed.
    pub fn finalize_passport_read(
        &self,
        fetched: FetchedPassportRead<S>,
        now: u64,
    ) -> Result<crate::consumer::PassportProjection, ServiceError> {
        self.ensure_not_poisoned()?;
        let prepared = fetched.prepared;
        if !Arc::ptr_eq(&self.store, &prepared.store) || self.operator != prepared.operator {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "Passport read belongs to a different service instance".to_owned(),
            });
        }
        let query = self.service.prepare_passport_read(
            &prepared.presented_token,
            &prepared.request,
            now,
        )?;
        if query != prepared.query {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "Passport authorization changed its selection during fetch".to_owned(),
            });
        }
        match fetched.outcome {
            PassportFetchOutcome::StoreFailure(error) => Err(error),
            PassportFetchOutcome::Page {
                revision,
                projection,
            } => {
                if !matches!((revision, self.revision), (Some(observed), Some(current))
                    if prepared.revision <= observed && observed <= current)
                {
                    return Err(ServiceError::DurableStateUnreadable {
                        detail: "Passport snapshot is outside the authorized publication interval"
                            .to_owned(),
                    });
                }
                projection
            }
        }
    }

    /// Authenticated projection for callers with exclusive ownership of the service.
    /// Shared owners must use prepare/fetch/finalize so the store await and decode do not hold
    /// their service lock. The trusted clock is sampled both before and after the fetch.
    pub async fn owner_presented_passport_projection(
        &self,
        presented_token: &str,
        request: crate::consumer::OwnerPresentedProjectionRequest,
        trusted_now: impl Fn() -> u64,
    ) -> Result<crate::consumer::PassportProjection, ServiceError> {
        let prepared = self.prepare_passport_read(presented_token, request, trusted_now())?;
        let fetched = prepared.fetch().await;
        self.finalize_passport_read(fetched, trusted_now())
    }

    /// Authenticated dispute state from the latest digest-verified claim row, for callers with
    /// exclusive ownership of the service. Shared owners use prepare/fetch/finalize.
    pub async fn contribution_dispute_state(
        &self,
        presented_token: &str,
        claim_id: &str,
        now: u64,
    ) -> Result<crate::consumer::DisputeState, ServiceError> {
        let prepared = self.prepare_dispute_state_read(presented_token, claim_id, now)?;
        let fetched = prepared.fetch().await;
        self.finalize_dispute_state_read(fetched, now)
    }

    /// Authorize a dispute-state read under the owning-service lock.
    pub fn prepare_dispute_state_read(
        &self,
        presented_token: &str,
        claim_id: &str,
        now: u64,
    ) -> Result<PreparedDisputeRead<S>, ServiceError> {
        self.ensure_not_poisoned()?;
        let claim_key = self
            .service
            .prepare_dispute_read(presented_token, claim_id, now)?;
        Ok(PreparedDisputeRead {
            store: Arc::clone(&self.store),
            operator: self.operator.clone(),
            presented_token: presented_token.to_owned(),
            claim_id: claim_id.to_owned(),
            claim_key,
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
        let claim_key = self.service.prepare_dispute_read(
            &prepared.presented_token,
            &prepared.claim_id,
            now,
        )?;
        if claim_key != prepared.claim_key {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "dispute authorization changed its selection during fetch".to_owned(),
            });
        }
        RataHqService::dispute_state_from_row(fetched.outcome?)
    }

    /// Persist exact sealed bytes while resolving acknowledgement ambiguity conservatively.
    ///
    /// The caller has already entered the committing state. Success does not clear it; only
    /// the caller that also installs the matching candidate may do that, or the caller that
    /// receives a proven-absent [`ServiceError::PersistenceRetryable`].
    async fn persist_exact_service_snapshot(
        &mut self,
        stored: &SealedServiceSnapshot,
    ) -> Result<SnapshotRevision, ServiceError> {
        let mut last_error = String::new();
        // Set once any attempt failed after it may have sent COMMIT.
        let mut ambiguous = false;
        for _ in 0..MAX_WRITE_ATTEMPTS {
            match self
                .store
                .put_service_snapshot(&self.operator, stored, self.revision)
                .await
            {
                Ok(revision) => return Ok(revision),
                Err(error @ StoreError::RevisionConflict { .. }) => {
                    // The fence proves this call did not write, but another writer may have
                    // published the byte-identical candidate. Exact readback distinguishes that
                    // idempotent overlap from a divergent writer without weakening the fence.
                    return match self.store.get_service_snapshot(&self.operator).await {
                        Ok(Some(found))
                            if found.snapshot.snapshot_bytes == stored.snapshot_bytes =>
                        {
                            Ok(found.revision)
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
                    return Ok(found.revision);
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

/// Poll two independent store reads concurrently and return both outcomes.
///
/// This crate stays executor-agnostic (no tokio dependency outside tests), so the join
/// is `std::pin` plus `std::future::poll_fn`: each inner future is polled every round
/// until it completes, and the outer future stays pending until both have completed.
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
