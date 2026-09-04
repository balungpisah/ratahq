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
//!   writer) and the store is observed between attempts. Only a confirmed-absent change, or an
//!   unobservable store, poisons.
//!
//! - **Refusal and cancellation expose only the prior complete state.** Staging checkpoints and
//!   restores identity, sessions, policy, directory and registry together. The candidate is
//!   installed only after durable acknowledgement or exact-byte readback; cancellation while a
//!   store future is pending leaves the wrapper poisoned and the live service at its checkpoint.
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
//! Complete service snapshots are the authoritative format. Registry-only snapshots remain a
//! read-only migration input: startup restores one when no complete snapshot exists, and the next
//! successful command publishes the complete format.
//!
//! # What this module does NOT establish
//!
//! - **The single writer is an assumption, not an invariant.** `&mut self` serializes commits
//!   within one [`PersistedService`] value, and that is the whole of the guarantee. It is a
//!   property of Rust exclusivity on one in-process value, not something the database upholds.
//!   The registry write is fenced by a revision compare-and-set, so a second writer
//!   against the same operator row — a second process, a replica, an overlapping restart, or an
//!   operations tool that also writes — is refused with a conflict rather than discarding the
//!   other's state. The fence detects the collision; it does not decide which writer should
//!   have existed, and a direct SQL writer that does not advance the revision defeats it. The stack
//!   around this is emphatically concurrent (pooled connections, async I/O, SERIALIZABLE retries
//!   on the journal); what is missing is a fence on this row specifically.
//! - **Sealing is whole-registry on every change.** Cost grows with the registry. Nothing here
//!   batches, debounces, or writes incrementally.
//! - **No external commit oracle.** Exact-byte readback resolves outcomes the configured store
//!   can observe, including a retry conflict after a lost acknowledgement. If both write and
//!   observation are unavailable, the instance still poisons and only restart settles truth;
//!   "poisoned" therefore does not by itself prove either committed or absent.

use ratahq_store::{
    AtomicServiceOperationOutcome, OperationRecord,
    SealedRegistrySnapshot as StoredRegistrySnapshot, SealedServiceSnapshot, SnapshotRevision,
    Store, StoreError,
};
use ratahq_tenancy::{
    GenesisOwnerReceipt, GenesisPlanDigest, GenesisPublicationRevision, GenesisRegistryPlan,
    GenesisRegistryRequest,
    domain::{AttemptId, UnixSeconds},
    snapshot::SealedRegistrySnapshot,
};

/// How many times a durable write is attempted before the service gives up.
///
/// Retrying is safe because the write is replace-whole over the same sealed bytes and there is
/// one writer: a repeat is byte-identical, not a second version.
pub const MAX_WRITE_ATTEMPTS: usize = 3;

use crate::{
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
    store: S,
    operator: ratahq_engine::OperatorPrincipal,
    /// The revision this service last saw. `None` until it has read or written one, which is
    /// also what fences its first write against a row appearing underneath it.
    revision: Option<SnapshotRevision>,
    /// Exact local operator intent fixed before this persisted service was started.
    genesis_approval: Option<LocalGenesisApproval>,
    poisoned: bool,
}

impl<S: Store> std::fmt::Debug for PersistedService<S> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PersistedService")
            .field("operator", &self.operator)
            .field("revision", &self.revision)
            .field("poisoned", &self.poisoned)
            .finish_non_exhaustive()
    }
}

impl<S: Store> PersistedService<S> {
    /// Start a service, restoring its registry from the store if one was written before.
    ///
    /// An absent snapshot starts an empty registry — a first run. A snapshot that fails to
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
            return Ok(Self {
                service,
                store,
                operator,
                revision: Some(stored.revision),
                genesis_approval,
                poisoned: false,
            });
        }

        let (mut service, _maintenance) = RataHqService::start(config)?;

        let stored = store
            .get_registry_snapshot(&operator)
            .await
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            })?;

        let mut revision = None;
        if let Some(stored) = stored {
            service.install_restored_registry(&SealedRegistrySnapshot {
                snapshot: stored.snapshot.snapshot_bytes,
                signature_hex: stored.snapshot.signature_hex,
            })?;
            revision = Some(stored.revision);
        }

        Ok(Self {
            service,
            store,
            operator,
            revision,
            genesis_approval,
            poisoned: false,
        })
    }

    /// Read-only access to the service. Available even when poisoned: reading state that is
    /// about to be discarded is how an operator works out what was lost.
    pub fn service(&self) -> &RataHqService {
        &self.service
    }

    /// Whether an earlier durable write failed.
    pub fn is_poisoned(&self) -> bool {
        self.poisoned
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
    /// and hands that revision to [`crate::service::RataHqService::restore_sealed`]. An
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
        let current_revision = if let Some(stored) = stored {
            stored.revision
        } else {
            // Migration compatibility: before the complete-state cutover the registry row was
            // the one revision authority. A caller may still verify an explicitly supplied
            // complete seal against that current legacy revision; startup itself never invents
            // a complete state from the registry row.
            match store
                .get_registry_snapshot(&operator)
                .await
                .map_err(|error| ServiceError::DurableStateUnreadable {
                    detail: format!(
                        "the store could not be reached to establish the legacy current \
                         revision for a sealed-state restore: {error}"
                    ),
                })? {
                Some(stored) => stored.revision,
                None => {
                    return Err(ServiceError::StaleSealedState {
                        detail: format!(
                            "sealed at revision {} but the store holds no complete or legacy \
                             snapshot for this operator, so no revision is current",
                            sealed.revision
                        ),
                    });
                }
            }
        };
        RataHqService::restore_sealed(config, sealed, current_revision)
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
    /// The transition is staged and sealed on a detached registry clone. Its disposition records
    /// the exact revision predicted from the store fence (`None -> 1`, `Some(r) -> r + 1`), and
    /// the write or exact readback must return that same revision. This permits a correctly
    /// restored legacy-empty row to publish at revision 2 or later while keeping the original
    /// publication revision stable across later writes and restart.
    ///
    /// The live service is
    /// updated only after the store acknowledges the write or exact-byte readback proves it.
    /// The instance is poisoned before the first store await, so cancellation cannot leave an
    /// apparently healthy service whose durable outcome is unknown.
    pub async fn genesis(
        &mut self,
        plan: GenesisRegistryPlan,
        attempt: AttemptId,
        now: UnixSeconds,
    ) -> Result<DurableGenesisReceipt, ServiceError> {
        if self.poisoned {
            return Err(ServiceError::Poisoned);
        }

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

        let sealed = match self.service.seal_registry_candidate(&candidate) {
            Ok(sealed) => sealed,
            Err(error) => {
                // Checked genesis plans are bounded/serializable and the current in-process
                // Ed25519 signer is infallible, so this is a defensive boundary rather than a
                // runtime-reachable fault today. Keep the safe disposition if either changes.
                self.poisoned = true;
                return Err(ServiceError::PersistenceFailed {
                    detail: format!("the staged genesis registry could not be sealed: {error}"),
                });
            }
        };
        let stored = StoredRegistrySnapshot {
            snapshot_bytes: sealed.snapshot,
            signature_hex: sealed.signature_hex,
        };

        // Deliberately before the first await. Dropping this future at any persistence await
        // leaves the detached candidate uninstalled and this instance stopped.
        self.poisoned = true;
        let revision = self.persist_exact_snapshot(&stored).await?;
        if revision != publication_revision {
            return Err(ServiceError::GenesisPublicationRevisionMismatch {
                expected: publication_revision,
                found: revision,
            });
        }

        self.service.install_registry_candidate(candidate);
        self.revision = Some(revision);
        self.poisoned = false;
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

    /// The exact revision the next fenced write must create, or the revision retained by a
    /// completed disposition for an idempotent retry after later writes or restart.
    fn genesis_publication_revision(&self) -> Result<SnapshotRevision, ServiceError> {
        if let Some(disposition) = self.service.registry().genesis_disposition() {
            return Ok(SnapshotRevision(disposition.publication_revision().get()));
        }
        match self.revision {
            None => Ok(SnapshotRevision(1)),
            Some(current) => current
                .0
                .checked_add(1)
                .map(SnapshotRevision)
                .ok_or(ServiceError::GenesisPublicationRevisionExhausted { current }),
        }
    }

    /// Run one command, then make its effect durable.
    ///
    /// A command that refuses changes nothing, so nothing is written and the service is not
    /// poisoned: only a command that took effect can leave memory ahead of the store.
    /// A truly never-attempted registry must cross typed genesis first. A restored non-empty
    /// legacy registry is permanently ineligible for genesis but remains an ordinary durable
    /// lineage, so this path must stay available for its maintenance and migration.
    pub async fn commit<Outcome>(
        &mut self,
        command: impl FnOnce(&mut RataHqService) -> Result<Outcome, ServiceError>,
    ) -> Result<Outcome, ServiceError> {
        if self.poisoned {
            return Err(ServiceError::Poisoned);
        }
        if self.service.registry().requires_genesis() {
            return Err(ServiceError::GenesisRequired);
        }
        self.run(command).await
    }

    async fn run<Outcome>(
        &mut self,
        command: impl FnOnce(&mut RataHqService) -> Result<Outcome, ServiceError>,
    ) -> Result<Outcome, ServiceError> {
        if self.poisoned {
            return Err(ServiceError::Poisoned);
        }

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

        let (outcome, candidate, pending_operation) =
            self.service
                .stage_command(current_revision, candidate_revision, command)?;
        let stored = SealedServiceSnapshot {
            snapshot_bytes: candidate.to_bytes()?,
        };

        // Deliberately before the first await. Cancellation leaves the live checkpoint in place
        // and this wrapper poisoned until restart settles the durable outcome.
        self.poisoned = true;
        let revision = if let Some(pending) = pending_operation {
            self.persist_atomic_service_operation(
                &stored,
                &pending.record,
                pending.prune_before_unix_seconds,
                current_revision,
                candidate_revision,
            )
            .await?
        } else {
            self.persist_exact_service_snapshot(&stored).await?
        };
        if revision == current_revision {
            self.poisoned = false;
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
        self.service
            .install_sealed_candidate(&candidate, candidate_revision)?;
        self.revision = Some(revision);
        self.poisoned = false;
        Ok(outcome)
    }

    async fn persist_atomic_service_operation(
        &mut self,
        stored: &SealedServiceSnapshot,
        operation: &OperationRecord,
        prune_before_unix_seconds: u64,
        current_revision: SnapshotRevision,
        candidate_revision: SnapshotRevision,
    ) -> Result<SnapshotRevision, ServiceError> {
        let mut last_error = String::new();
        for _ in 0..MAX_WRITE_ATTEMPTS {
            match self
                .store
                .put_service_snapshot_and_operation(
                    &self.operator,
                    stored,
                    current_revision,
                    operation,
                    prune_before_unix_seconds,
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
                Err(error) => last_error = error.to_string(),
            }

            let observed_operation = self
                .store
                .get_operation(&self.operator, &operation.key)
                .await;
            let observed_snapshot = self.store.get_service_snapshot(&self.operator).await;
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
        Err(ServiceError::PersistenceFailed {
            detail: format!(
                "after {MAX_WRITE_ATTEMPTS} attempts atomic publication is absent: {last_error}"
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

    /// Authorize an opaque operation id through service-held metadata, then fetch its immutable
    /// canonical result from the operator-owned store partition.
    pub async fn get_consumer_operation<T: serde::de::DeserializeOwned>(
        &self,
        presented_token: &str,
        operation_id: &str,
        required_scope: &str,
        now: u64,
    ) -> Result<Option<crate::consumer::OperationView<T>>, ServiceError> {
        let Some(key) = self.service.resolve_consumer_operation(
            presented_token,
            operation_id,
            required_scope,
            now,
        )?
        else {
            return Ok(None);
        };
        self.store
            .get_operation(&self.operator, &key)
            .await
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: error.to_string(),
            })?
            .map(|record| crate::consumer::decode_operation_view(record.result_bytes))
            .transpose()
    }

    /// Authenticated read-only projection over the last durably installed service state.
    pub fn owner_presented_passport_projection(
        &self,
        presented_token: &str,
        request: crate::consumer::OwnerPresentedProjectionRequest,
        now: u64,
    ) -> Result<crate::consumer::PassportProjection, ServiceError> {
        if self.poisoned {
            return Err(ServiceError::Poisoned);
        }
        self.service
            .owner_presented_passport_projection(presented_token, request, now)
    }

    /// Authenticated read-only dispute state over the last durably installed service state.
    pub fn contribution_dispute_state(
        &self,
        presented_token: &str,
        claim_id: &str,
        now: u64,
    ) -> Result<crate::consumer::DisputeState, ServiceError> {
        if self.poisoned {
            return Err(ServiceError::Poisoned);
        }
        self.service
            .contribution_dispute_state(presented_token, claim_id, now)
    }

    /// Persist exact sealed bytes while resolving acknowledgement ambiguity conservatively.
    ///
    /// The caller has already poisoned the instance. Success does not clear it; only the
    /// caller that also installs the matching candidate may do that.
    async fn persist_exact_service_snapshot(
        &mut self,
        stored: &SealedServiceSnapshot,
    ) -> Result<SnapshotRevision, ServiceError> {
        let mut last_error = String::new();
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
                Err(error) => last_error = error.to_string(),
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
                    // A legacy registry-only lineage legitimately has no complete snapshot yet.
                    // It remains safe to retry the first complete-state publication with the
                    // registry revision as its expected predecessor.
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

        Err(ServiceError::PersistenceFailed {
            detail: format!(
                "after {MAX_WRITE_ATTEMPTS} attempts the store still does not hold the complete \
                 service change: {last_error}"
            ),
        })
    }

    async fn persist_exact_snapshot(
        &mut self,
        stored: &StoredRegistrySnapshot,
    ) -> Result<SnapshotRevision, ServiceError> {
        let mut last_error = String::new();
        for _ in 0..MAX_WRITE_ATTEMPTS {
            match self
                .store
                .put_registry_snapshot(&self.operator, stored, self.revision)
                .await
            {
                Ok(revision) => return Ok(revision),
                Err(error @ StoreError::RevisionConflict { .. }) => {
                    // A lost acknowledgement may be followed by a stale/absent first readback;
                    // the retry then conflicts with our own committed row. One final exact-byte
                    // observation distinguishes that case from a foreign writer.
                    return match self.store.get_registry_snapshot(&self.operator).await {
                        Ok(Some(found)) if snapshots_match(&found.snapshot, stored) => {
                            Ok(found.revision)
                        }
                        Ok(_) => Err(ServiceError::PersistenceConflict {
                            detail: error.to_string(),
                        }),
                        Err(read_error) => Err(ServiceError::PersistenceUnobservable {
                            detail: format!(
                                "write conflicted after an earlier ambiguous outcome ({error}) \
                                 and final readback failed: {read_error}"
                            ),
                        }),
                    };
                }
                Err(error) => last_error = error.to_string(),
            }

            match self.store.get_registry_snapshot(&self.operator).await {
                Ok(Some(found)) if snapshots_match(&found.snapshot, stored) => {
                    return Ok(found.revision);
                }
                Ok(Some(found)) if Some(found.revision) != self.revision => {
                    return Err(ServiceError::PersistenceConflict {
                        detail: format!(
                            "the durable revision moved to {} while this service held {:?}",
                            found.revision, self.revision
                        ),
                    });
                }
                Ok(None) if self.revision.is_some() => {
                    return Err(ServiceError::PersistenceConflict {
                        detail: "the durable snapshot this service was continuing has been removed"
                            .to_owned(),
                    });
                }
                Ok(_) => {}
                Err(error) => {
                    return Err(ServiceError::PersistenceUnobservable {
                        detail: format!(
                            "write failed ({last_error}) and the store could not be read back \
                             to determine whether it landed: {error}"
                        ),
                    });
                }
            }
        }

        Err(ServiceError::PersistenceFailed {
            detail: format!(
                "after {MAX_WRITE_ATTEMPTS} attempts the store still does not hold the change: \
                 {last_error}"
            ),
        })
    }
}

fn snapshots_match(found: &StoredRegistrySnapshot, expected: &StoredRegistrySnapshot) -> bool {
    found.snapshot_bytes == expected.snapshot_bytes && found.signature_hex == expected.signature_hex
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
