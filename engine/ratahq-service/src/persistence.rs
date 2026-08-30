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
//! A command runs in memory first, then the registry is sealed and written. That order has one
//! honest consequence and one hazard, and both are stated rather than designed around:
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
//! - **A refused command is rolled back, but only the registry.** The registry is checkpointed
//!   before the command and reinstalled if it refuses, so durable state and memory still agree
//!   and no later commit can persist an effect from a command that failed. The other
//!   subsystems — sessions, identity, the decision point — are NOT rolled back: none of them
//!   is durable, so a mutation a failed command made to one of them survives in memory until
//!   the process restarts, which discards it. A caller that needs those to be transactional
//!   does not have that here.
//!
//! - **Poisoning does not roll back.** [`PersistedService::commit`] takes an arbitrary closure
//!   over the whole service, so a command may also have touched the identity register, the
//!   session authority or the decision point — none of which are durable. Reinstalling the
//!   previous registry while leaving those in place would produce a state no restart could
//!   reproduce, which is worse than stopping. So the service stops, and the restart that clears
//!   it discards memory wholesale.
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
//! **Only the registry.** [`ratahq_store::Store`] has one control-plane pair,
//! `put_registry_snapshot`/`get_registry_snapshot`, so the tenant and application registry
//! survives a restart. The identity register, the session authority, the principal directory and
//! the policy decision point do **not**: they are rebuilt empty at start-up. A restarted service
//! therefore knows which applications exist and refuses to reassign a tombstoned identifier, but
//! has forgotten every session, every enrolment and every activated policy.
//!
//! That is a real limitation, not a staged rollout. Anything relying on an enrolment surviving a
//! restart is relying on something that does not happen yet.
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
//! - **No commit ambiguity handling.** A write that times out is treated as failed, and failure
//!   poisons. If it actually committed, the operator restart reloads it and the poison was
//!   pessimistic — safe, but it means "poisoned" does not prove "not written".

use ratahq_store::{SealedRegistrySnapshot as StoredSnapshot, SnapshotRevision, Store, StoreError};
use ratahq_tenancy::snapshot::SealedRegistrySnapshot;

/// How many times a durable write is attempted before the service gives up.
///
/// Retrying is safe because the write is replace-whole over the same sealed bytes and there is
/// one writer: a repeat is byte-identical, not a second version.
pub const MAX_WRITE_ATTEMPTS: usize = 3;

use crate::{
    error::ServiceError,
    service::{MaintenanceToken, RataHqService, ServiceConfig},
};

/// A service whose registry is written through to a durable store.
pub struct PersistedService<S: Store> {
    service: RataHqService,
    store: S,
    operator: ratahq_engine::OperatorPrincipal,
    /// The revision this service last saw. `None` until it has read or written one, which is
    /// also what fences its first write against a row appearing underneath it.
    revision: Option<SnapshotRevision>,
    /// Held so a caller that legitimately bootstraps through this wrapper can reach the
    /// administration accessors. It is never handed out.
    /// Taken by the first `bootstrap` call and never replaced. Bootstrap has to exist — the
    /// first tenant precedes any session that could authorize one — but a door that stays open
    /// for the life of the process is the bypass it was meant to replace.
    maintenance: Option<MaintenanceToken>,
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
        let (mut service, maintenance) = RataHqService::start(config)?;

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
            maintenance: Some(maintenance),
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
            .get_registry_snapshot(&operator)
            .await
            .map_err(|error| ServiceError::DurableStateUnreadable {
                detail: format!(
                    "the store could not be reached to establish the current revision for a \
                     sealed-state restore: {error}"
                ),
            })?;
        let current_revision = match stored {
            Some(stored) => stored.revision,
            None => {
                return Err(ServiceError::StaleSealedState {
                    detail: format!(
                        "sealed at revision {} but the store holds no snapshot for this \
                         operator, so no revision is current",
                        sealed.revision
                    ),
                });
            }
        };
        RataHqService::restore_sealed(config, sealed, current_revision)
    }

    /// Run one command that bypasses the authorization pipeline, then make it durable.
    ///
    /// Named separately from [`Self::commit`] on purpose. The closure receives the
    /// [`MaintenanceToken`], so it can reach `registry_administration` and the other
    /// administration accessors — which means no session is verified, no principal is looked
    /// up, no policy decision is taken and no permit is admitted.
    ///
    /// It exists because bootstrap has to start somewhere: the first tenant and the genesis
    /// principal precede any session that could authorize them. Every other caller should use
    /// [`Self::commit`] and the typed commands. A grep for this method is a complete list of
    /// the places the pipeline was skipped, which is the property that makes the bypass
    /// acceptable at all.
    ///
    /// **Genesis-only, and one-shot within the process.** It refuses once the durable registry
    /// holds any tenant or application, so a restart cannot reopen it — an earlier version was
    /// one-shot only per object, and `start` mints a fresh token, so restarting over
    /// already-bootstrapped state handed out a second bootstrap.
    ///
    /// The first call consumes the token; every later call refuses with
    /// [`ServiceError::BootstrapAlreadyUsed`], including after a refusal. An earlier version
    /// allowed this repeatedly at any lifecycle stage, which made it the same unmediated bypass
    /// it was meant to replace, merely easier to grep for.
    ///
    /// Rollback and durability behave exactly as in [`Self::commit`].
    pub async fn bootstrap<Outcome>(
        &mut self,
        command: impl FnOnce(&mut RataHqService, &MaintenanceToken) -> Result<Outcome, ServiceError>,
    ) -> Result<Outcome, ServiceError> {
        // One-shot per object is not enough: `start` mints a fresh token, so restarting the
        // process over already-bootstrapped durable state reopened the door. Genesis is a
        // property of the STATE, not of this object's history — so it is refused once the
        // durable registry holds anything, which a restart cannot undo.
        if self.service.registry().tenant_count() > 0
            || self.service.registry().application_count() > 0
        {
            return Err(ServiceError::BootstrapAlreadyUsed);
        }

        let maintenance = self
            .maintenance
            .take()
            .ok_or(ServiceError::BootstrapAlreadyUsed)?;
        // The door does not reopen on a refusal either: a caller that can retry indefinitely
        // has an open door again, not a one-shot one.
        self.run(move |service| command(service, &maintenance))
            .await
    }

    /// Run one command, then make its effect durable.
    ///
    /// A command that refuses changes nothing, so nothing is written and the service is not
    /// poisoned: only a command that took effect can leave memory ahead of the store.
    pub async fn commit<Outcome>(
        &mut self,
        command: impl FnOnce(&mut RataHqService) -> Result<Outcome, ServiceError>,
    ) -> Result<Outcome, ServiceError> {
        self.run(command).await
    }

    async fn run<Outcome>(
        &mut self,
        command: impl FnOnce(&mut RataHqService) -> Result<Outcome, ServiceError>,
    ) -> Result<Outcome, ServiceError> {
        if self.poisoned {
            return Err(ServiceError::Poisoned);
        }

        // A command may mutate several things and then fail. Without a checkpoint the earlier
        // mutations stay in memory, and the NEXT successful command seals and persists them —
        // effects from a command that reported refusal become durable. So the registry is
        // copied first and reinstalled if the command refuses.
        let checkpoint = self.service.registry_checkpoint();
        let outcome = match command(&mut self.service) {
            Ok(outcome) => outcome,
            Err(error) => {
                self.service.rollback_registry(checkpoint);
                return Err(error);
            }
        };

        let sealed = match self.service.seal_registry() {
            Ok(sealed) => sealed,
            Err(error) => {
                self.poisoned = true;
                return Err(ServiceError::PersistenceFailed {
                    detail: format!("the registry could not be sealed: {error}"),
                });
            }
        };

        let stored = StoredSnapshot {
            snapshot_bytes: sealed.snapshot,
            signature_hex: sealed.signature_hex,
        };

        let mut last_error = String::new();
        for _ in 0..MAX_WRITE_ATTEMPTS {
            match self
                .store
                .put_registry_snapshot(&self.operator, &stored, self.revision)
                .await
            {
                Ok(revision) => {
                    self.revision = Some(revision);
                    return Ok(outcome);
                }
                // A fenced-out write is not a failure to retry. The row moved under this
                // service, so its memory is no longer a continuation of durable state, and
                // writing again would discard whatever the other writer put there.
                Err(error @ StoreError::RevisionConflict { .. }) => {
                    self.poisoned = true;
                    return Err(ServiceError::PersistenceConflict {
                        detail: error.to_string(),
                    });
                }
                Err(error) => last_error = error.to_string(),
            }

            // The write reported failure. That is not the same as the write not landing: a
            // timeout, or a failure after the backend committed, both look like this. The store
            // holds exactly the bytes that were sealed, so reading it back answers the question
            // the error cannot.
            match self.store.get_registry_snapshot(&self.operator).await {
                Ok(Some(found))
                    if found.snapshot.snapshot_bytes == stored.snapshot_bytes
                        && found.snapshot.signature_hex == stored.signature_hex =>
                {
                    // It committed. The reported failure was about the acknowledgement, not the
                    // effect, and refusing here would tell the caller a durable change failed.
                    self.revision = Some(found.revision);
                    return Ok(outcome);
                }
                Ok(Some(found)) if Some(found.revision) != self.revision => {
                    // Different bytes AND a revision this service never saw: somebody else
                    // wrote. Same reasoning as a fenced write — do not retry over them.
                    self.poisoned = true;
                    return Err(ServiceError::PersistenceConflict {
                        detail: format!(
                            "the durable revision moved to {} while this service held {:?}",
                            found.revision, self.revision
                        ),
                    });
                }
                Ok(None) if self.revision.is_some() => {
                    self.poisoned = true;
                    return Err(ServiceError::PersistenceConflict {
                        detail: "the durable snapshot this service was continuing has been removed"
                            .to_owned(),
                    });
                }
                Ok(_) => {
                    // Confirmed absent or unchanged at the revision this service holds, so the
                    // write did not land. Retrying is safe: replace-whole over the same sealed
                    // bytes, still fenced by the same expected revision.
                }
                Err(error) => {
                    self.poisoned = true;
                    return Err(ServiceError::PersistenceUnobservable {
                        detail: format!(
                            "write failed ({last_error}) and the store could not be read back \
                             to determine whether it landed: {error}"
                        ),
                    });
                }
            }
        }

        self.poisoned = true;
        Err(ServiceError::PersistenceFailed {
            detail: format!(
                "after {MAX_WRITE_ATTEMPTS} attempts the store still does not hold the change: \
                 {last_error}"
            ),
        })
    }
}
