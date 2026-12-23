//! Evidence intake: the one path from an authenticated submission into a tenant's durable
//! evidence ledger. The public evidence routes (`/api/v1/evidence/records`,
//! `/api/v1/evidence/transitions`) and the operator's offline `evidence admit` /
//! `evidence transition` commands both submit through [`EvidenceIntake`].
//!
//! Evidence admission is not a sealed-state commit and takes no service writer lock: the ledger
//! has its own delivery-key idempotency and its own atomic store write. This module holds one
//! [`DurableEvidenceLedger`] per tenant behind an async mutex, opened lazily from the configured
//! keys; a handle that poisoned itself on an uncertain store commit is dropped and reopened from
//! durable truth, never reused.
//!
//! A cold open rebuilds the tenant's whole ledger, which can outlast one request's deadline. It
//! therefore runs as a spawned task owned by the tenant's slot: a request that stops waiting
//! does not cancel it, and the next request joins the open in progress or finds it finished.

use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

use ratahq_store::{
    EvidenceDeliveryKey, EvidenceDeliveryPage, EvidenceErasureRequest, EvidencePutOutcome,
    EvidenceRecordEnvelope, EvidenceRecordKey, EvidenceRecordPage, EvidenceTransitionEnvelope,
    EvidenceTransitionPage, EvidenceV2Store, SealedContinuityRoster, SnapshotRevision, StoreError,
    StoredContinuityRoster, StoredEvidenceRecord, StoredEvidenceRecordCoordinate,
    StoredEvidenceTransition, StoredEvidenceTransitionCoordinate, TenantJournalRecord,
};
use ratahq_tenancy::domain::TenantId;
use serde::Serialize;

use crate::{
    error::ServiceError,
    evidence_contracts::{
        DeliveryOutcome, EvidenceContractError, EvidenceRecordRef, LifecycleStatus, TransitionId,
        TransitionKind,
    },
    evidence_persistence::{
        DurableEvidenceLedger, EvidenceClock, EvidenceKeyRegistry, EvidencePersistenceError,
        EvidenceProvenance, EvidenceSigner, EvidenceSubmission, PersistedRecord,
        ProtectedContentReference, RecordAuthorityDeclaration, RetentionPolicy, StoredErasure,
        TransitionSubmission, erasure_is_missing, unlisted_erasures,
    },
    removals::{Removal, RemovalsList},
};

/// Default maximum number of tenant ledger handles retained in memory by [`EvidenceIntake`].
/// Least-recently-used idle handles are evicted above this cap so tenant RAM stays bounded.
pub const DEFAULT_MAX_CACHED_LEDGER_TENANTS: usize = 256;

/// One record submission in the operator bundle's shape: the signed wire plus the Section 6
/// field classes the ledger persists with it.
#[derive(Clone, Debug)]
pub struct EvidenceRecordSubmission {
    pub record: PersistedRecord,
    pub signature_hex: String,
    pub provenance: EvidenceProvenance,
    pub authority: RecordAuthorityDeclaration,
    pub protected_references: Vec<ProtectedContentReference>,
    pub retention: RetentionPolicy,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct EvidenceRecordReceipt {
    pub record: EvidenceRecordRef,
    pub content_digest: String,
    pub outcome: DeliveryOutcome,
    pub ingested_at_unix_seconds: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct EvidenceTransitionReceipt {
    pub transition_id: TransitionId,
    pub record: EvidenceRecordRef,
    pub content_digest: String,
    pub outcome: DeliveryOutcome,
    pub lifecycle_status: LifecycleStatus,
    pub ingested_at_unix_seconds: u64,
}

type TenantLedger<S> = DurableEvidenceLedger<SharedEvidenceStore<S>>;
type LedgerOpen<S> = tokio::task::JoinHandle<Result<TenantLedger<S>, EvidencePersistenceError>>;
type LedgerSlot<S> = Arc<tokio::sync::Mutex<HeldLedger<S>>>;

/// One tenant's ledger handle: absent, being opened by a supervised task, or open.
#[derive(Default)]
enum HeldLedger<S: EvidenceV2Store> {
    #[default]
    Closed,
    Opening(LedgerOpen<S>),
    Open(Box<TenantLedger<S>>),
}

struct CachedLedgerSlot<S: EvidenceV2Store> {
    slot: LedgerSlot<S>,
    last_used: u64,
}

struct LedgerSlotCache<S: EvidenceV2Store> {
    entries: BTreeMap<TenantId, CachedLedgerSlot<S>>,
    tick: u64,
    max_tenants: usize,
}

impl<S: EvidenceV2Store> LedgerSlotCache<S> {
    fn new(max_tenants: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            tick: 0,
            max_tenants: max_tenants.max(1),
        }
    }

    fn get_or_insert(&mut self, tenant: &TenantId) -> LedgerSlot<S> {
        self.tick = self.tick.saturating_add(1);
        let tick = self.tick;
        if let Some(entry) = self.entries.get_mut(tenant) {
            entry.last_used = tick;
            return Arc::clone(&entry.slot);
        }
        let slot = Arc::new(tokio::sync::Mutex::new(HeldLedger::Closed));
        self.entries.insert(
            tenant.clone(),
            CachedLedgerSlot {
                slot: Arc::clone(&slot),
                last_used: tick,
            },
        );
        while self.entries.len() > self.max_tenants {
            // Prefer evicting the least-recently-used idle handle (not currently held by any
            // in-flight request); fall back to the overall LRU entry (other than `tenant`) so
            // map size stays strictly bounded while in-flight callers keep their Arc alive.
            let victim = self
                .entries
                .iter()
                .filter(|(id, entry)| *id != tenant && Arc::strong_count(&entry.slot) == 1)
                .min_by_key(|(_, entry)| entry.last_used)
                .or_else(|| {
                    self.entries
                        .iter()
                        .filter(|(id, _)| *id != tenant)
                        .min_by_key(|(_, entry)| entry.last_used)
                })
                .map(|(id, _)| id.clone());
            let Some(victim) = victim else {
                break;
            };
            self.entries.remove(&victim);
        }
        slot
    }
}

pub struct EvidenceIntake<S: EvidenceV2Store> {
    store: Arc<S>,
    keys: Option<EvidenceKeyRegistry>,
    clock: EvidenceClock,
    ledgers: Mutex<LedgerSlotCache<S>>,
    /// Where stored erasures are listed; empty when no removals list is configured.
    removals: OnceLock<Arc<RemovalsList>>,
}

impl<S: EvidenceV2Store> std::fmt::Debug for EvidenceIntake<S> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EvidenceIntake")
            .field("configured", &self.is_configured())
            .finish_non_exhaustive()
    }
}

impl<S: EvidenceV2Store> EvidenceIntake<S> {
    /// `keys` is `None` when no evidence custody or catalog is configured; the intake then
    /// refuses every submission.
    pub fn new(store: Arc<S>, keys: Option<EvidenceKeyRegistry>, clock: EvidenceClock) -> Self {
        Self::with_max_tenants(store, keys, clock, DEFAULT_MAX_CACHED_LEDGER_TENANTS)
    }

    /// Construct an intake with an explicit bound on cached tenant ledger handles.
    pub fn with_max_tenants(
        store: Arc<S>,
        keys: Option<EvidenceKeyRegistry>,
        clock: EvidenceClock,
        max_tenants: usize,
    ) -> Self {
        Self {
            store,
            keys,
            clock,
            ledgers: Mutex::new(LedgerSlotCache::new(max_tenants)),
            removals: OnceLock::new(),
        }
    }

    /// List every erasure stored from now on. The first list stays.
    pub(crate) fn list_removals(&self, removals: Arc<RemovalsList>) {
        let _ = self.removals.set(removals);
    }

    /// Open the removals list at `path` and list every erasure this intake stores in it. The
    /// served process does this through [`crate::PersistedService::settle_removals`].
    pub fn open_removals(
        &self,
        path: &std::path::Path,
        operator: &ratahq_engine::OperatorPrincipal,
        custody: &crate::custody::ServiceCustody,
    ) -> Result<(), ServiceError> {
        let (list, _) = RemovalsList::open(path, operator, custody)?;
        self.list_removals(Arc::new(list));
        Ok(())
    }

    /// Number of tenant ledger handles currently retained in memory.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn cached_tenant_count(&self) -> usize {
        self.ledgers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .entries
            .len()
    }

    /// Every ledger mutation is attested under the service-held secret, so intake without one
    /// is unconfigured rather than a weaker mode.
    pub fn is_configured(&self) -> bool {
        self.keys
            .as_ref()
            .is_some_and(EvidenceKeyRegistry::has_attestation_secret)
    }
}

impl<S: EvidenceV2Store + 'static> EvidenceIntake<S> {
    /// Open the tenant's ledger handle, or confirm the held one is usable, without submitting.
    pub async fn prepare_tenant(&self, tenant: &TenantId) -> Result<(), EvidencePersistenceError> {
        let slot = self.slot(tenant);
        let mut held = slot.lock().await;
        self.usable(&mut held, tenant).await.map(|_| ())
    }

    pub async fn admit_record(
        &self,
        tenant: &TenantId,
        submission: EvidenceRecordSubmission,
        signer: &EvidenceSigner,
    ) -> Result<EvidenceRecordReceipt, EvidencePersistenceError> {
        self.admit_record_confirmed(tenant, submission, signer, || true)
            .await
    }

    /// [`Self::admit_record`], refusing with [`EvidencePersistenceError::SignerRetired`] unless
    /// `signer_current` still holds once the tenant's ledger is locked and open.
    pub(crate) async fn admit_record_confirmed(
        &self,
        tenant: &TenantId,
        submission: EvidenceRecordSubmission,
        signer: &EvidenceSigner,
        signer_current: impl FnOnce() -> bool,
    ) -> Result<EvidenceRecordReceipt, EvidencePersistenceError> {
        let record = submission.record.record_ref();
        let content_digest = submission.record.content_digest().to_owned();
        let slot = self.slot(tenant);
        let mut held = slot.lock().await;
        let ledger = self.usable(&mut held, tenant).await?;
        if !signer_current() {
            return Err(EvidencePersistenceError::SignerRetired);
        }
        let admitted = admit_persisted(ledger, submission, signer).await;
        if ledger.is_poisoned() {
            *held = HeldLedger::Closed;
        }
        let admitted = admitted?;
        Ok(EvidenceRecordReceipt {
            record,
            content_digest,
            outcome: admitted.outcome,
            ingested_at_unix_seconds: admitted.ingested_at_unix_seconds,
        })
    }

    pub async fn submit_transition(
        &self,
        tenant: &TenantId,
        submission: TransitionSubmission,
        signer: &EvidenceSigner,
    ) -> Result<EvidenceTransitionReceipt, EvidencePersistenceError> {
        self.submit_transition_confirmed(tenant, submission, signer, || true)
            .await
    }

    /// [`Self::submit_transition`] under the same post-lock signer confirmation as
    /// [`Self::admit_record_confirmed`].
    pub(crate) async fn submit_transition_confirmed(
        &self,
        tenant: &TenantId,
        submission: TransitionSubmission,
        signer: &EvidenceSigner,
        signer_current: impl FnOnce() -> bool,
    ) -> Result<EvidenceTransitionReceipt, EvidencePersistenceError> {
        let transition_id = submission.wire.content.transition_id.clone();
        let record = submission.wire.content.target.clone();
        let content_digest = submission.wire.content_digest.clone();
        let slot = self.slot(tenant);
        let mut held = slot.lock().await;
        let ledger = self.usable(&mut held, tenant).await?;
        if !signer_current() {
            return Err(EvidencePersistenceError::SignerRetired);
        }
        let erasure = submission.wire.content.kind == TransitionKind::Erasure;
        let mut unlisted = self.removals.get().filter(|_| erasure).map(|removals| {
            let sent = Arc::clone(&ledger.store().transition_sent);
            sent.store(false, Ordering::SeqCst);
            UnlistedErasure {
                removals: Arc::clone(removals),
                sent,
            }
        });
        let admitted = ledger.submit_transition_signed(submission, signer).await;
        // Also after a refusal: the erasure can be stored with only its cleanup pending. A
        // poisoned ledger cannot tell, so the guard fails the list.
        if let Some(guard) = &mut unlisted
            && (admitted.is_ok() || !ledger.is_poisoned())
        {
            if let Some(transition) = ledger.stored_erasure(&transition_id).await? {
                guard
                    .removals
                    .append(Removal::Erasure {
                        tenant_id: tenant.clone(),
                        transition: Box::new(transition),
                    })
                    .await
                    .map_err(|_| EvidencePersistenceError::RemovalNotListed)?;
            }
            guard.sent.store(false, Ordering::SeqCst);
        }
        drop(unlisted);
        if ledger.is_poisoned() {
            *held = HeldLedger::Closed;
        }
        let admitted = admitted?;
        Ok(EvidenceTransitionReceipt {
            transition_id,
            record,
            content_digest,
            outcome: admitted.outcome,
            lifecycle_status: admitted.status,
            ingested_at_unix_seconds: admitted.ingested_at_unix_seconds,
        })
    }

    /// Apply a listed erasure again if this store still holds the record's content. `None` when
    /// the store does not hold that record.
    pub(crate) async fn reapply_erasure(
        &self,
        tenant: &TenantId,
        erasure: &StoredErasure,
    ) -> Result<Option<bool>, EvidencePersistenceError> {
        match erasure_is_missing(self.store.as_ref(), tenant, erasure).await? {
            None => return Ok(None),
            Some(false) => return Ok(Some(false)),
            Some(true) => {}
        }
        let slot = self.slot(tenant);
        let mut held = slot.lock().await;
        let ledger = self.usable(&mut held, tenant).await?;
        let applied = ledger.reapply_erasure(erasure).await;
        if ledger.is_poisoned() {
            *held = HeldLedger::Closed;
        }
        Ok(applied?.then_some(true))
    }

    /// The tenant's stored erasures that `listed` does not know.
    pub(crate) async fn unlisted_erasures(
        &self,
        tenant: &TenantId,
        listed: impl Fn(&str) -> bool,
    ) -> Result<Vec<StoredErasure>, EvidencePersistenceError> {
        match &self.keys {
            Some(keys) if keys.has_attestation_secret() => {
                unlisted_erasures(self.store.as_ref(), keys, tenant, listed).await
            }
            // Without evidence custody this service stored no evidence.
            _ => Ok(Vec::new()),
        }
    }

    fn slot(&self, tenant: &TenantId) -> LedgerSlot<S> {
        let mut ledgers = self
            .ledgers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        ledgers.get_or_insert(tenant)
    }

    /// The open handle in `held`, opening it first when needed. The open itself is a spawned
    /// task kept in the slot; this call only waits for it, so cancelling the wait leaves the
    /// open running for the next caller to join.
    async fn usable<'a>(
        &self,
        held: &'a mut HeldLedger<S>,
        tenant: &TenantId,
    ) -> Result<&'a mut TenantLedger<S>, EvidencePersistenceError> {
        if matches!(held, HeldLedger::Open(ledger) if ledger.is_poisoned()) {
            *held = HeldLedger::Closed;
        }
        if matches!(held, HeldLedger::Closed) {
            let keys = match &self.keys {
                Some(keys) if keys.has_attestation_secret() => keys.clone(),
                Some(_) | None => return Err(EvidencePersistenceError::AttestationSecretAbsent),
            };
            let store = SharedEvidenceStore {
                store: Arc::clone(&self.store),
                transition_sent: Arc::default(),
            };
            let tenant = tenant.clone();
            let clock = Arc::clone(&self.clock);
            *held = HeldLedger::Opening(tokio::spawn(async move {
                DurableEvidenceLedger::open(store, keys, tenant, clock).await
            }));
        }
        if let HeldLedger::Opening(open) = held {
            let opened = open.await;
            *held = HeldLedger::Closed;
            match opened {
                Ok(Ok(ledger)) => *held = HeldLedger::Open(Box::new(ledger)),
                Ok(Err(error)) => return Err(error),
                Err(_) => return Err(EvidencePersistenceError::LedgerPoisoned),
            }
        }
        match held {
            HeldLedger::Open(ledger) => Ok(ledger),
            HeldLedger::Closed | HeldLedger::Opening(_) => {
                Err(EvidencePersistenceError::LedgerPoisoned)
            }
        }
    }
}

async fn admit_persisted<S: EvidenceV2Store>(
    ledger: &mut TenantLedger<S>,
    submission: EvidenceRecordSubmission,
    signer: &EvidenceSigner,
) -> Result<crate::evidence_persistence::EvidenceAdmission, EvidencePersistenceError> {
    let EvidenceRecordSubmission {
        record,
        signature_hex,
        provenance,
        authority,
        protected_references,
        retention,
    } = submission;
    macro_rules! admit {
        ($wire:expr) => {
            ledger
                .admit_signed(
                    EvidenceSubmission {
                        wire: $wire,
                        signature_hex,
                        provenance,
                        authority,
                        protected_references,
                        retention,
                    },
                    signer,
                )
                .await
        };
    }
    match record {
        PersistedRecord::Event { wire } => admit!(wire),
        PersistedRecord::Assessment { wire } => admit!(wire),
        PersistedRecord::Outcome { wire } => admit!(wire),
        PersistedRecord::Resolution { wire } => admit!(wire),
        PersistedRecord::BoundaryAction { wire } => admit!(wire),
        PersistedRecord::SafetyReport { wire } => admit!(wire),
        PersistedRecord::PortableClaim { wire } => admit!(wire),
    }
}

/// Map one ledger refusal onto the closed public problem registry. Every variant is named so a
/// new one cannot reach a caller unclassified. Refusals that could tell one application about
/// another application's records collapse to `evidence-record-not-found` with one fixed detail;
/// internal failures never carry their detail, which can name stored identifiers.
pub(crate) fn evidence_refusal(error: EvidencePersistenceError) -> ServiceError {
    use EvidencePersistenceError as E;
    match error {
        E::Contract(error) => contract_refusal(error),
        E::UnknownSigner
        | E::InvalidSignatureEncoding
        | E::SignatureDigestMismatch
        | E::SignatureVerificationFailed
        | E::InvalidVerifyingKey
        | E::SignerScopeRefused
        | E::KeyEpochMismatch
        | E::SignerRetired => refused("evidence-signature-refused", error.to_string()),
        E::WorkloadChannelRefused => refused("malformed-request", error.to_string()),
        E::PropagatedProvenanceRefused
        | E::UnknownAuthorityDependency
        | E::AuthorityPurposeConflict
        | E::CollectionBound { .. } => refused("evidence-record-invalid", error.to_string()),
        E::ForeignEvidenceRefused => refused("evidence-scope-refused", error.to_string()),
        E::LifecycleRevisionConflict { .. } => refused(
            "evidence-record-conflict",
            "the record changed concurrently; read its state and retry".to_owned(),
        ),
        E::Store(_)
        | E::Serialization(_)
        | E::CorruptLedger { .. }
        | E::LedgerViewDiverged
        | E::RollbackRefused
        | E::StaleSnapshotRefused
        | E::IngestionTimeRegressed
        | E::LedgerPoisoned
        | E::ErasureCleanupPending
        | E::MetadataAttestationMismatch
        | E::AttestationSecretAbsent
        | E::AttestationSecretAlreadyEstablished
        | E::AttestationSecretWeak
        | E::MalformedManifest
        | E::ForeignManifestRefused
        | E::ManifestUnauthenticated
        // Key establishment, continuity, and inspection refusals are not produced by admission.
        | E::SignerAlreadyEstablished
        | E::VerifyingKeyReuse
        | E::RosterVersionRefused
        | E::RosterHandleDuplicate
        | E::UnknownContinuityGovernor
        | E::ContinuityUnavailable
        | E::InspectionRefused
        | E::ProtectedContentMismatch
        | E::RemovalNotListed => evidence_unavailable(),
    }
}

fn contract_refusal(error: EvidenceContractError) -> ServiceError {
    use EvidenceContractError as C;
    match error {
        C::InvalidIdentifier { .. }
        | C::UnknownSchema { .. }
        | C::InvalidLifecycle { .. }
        | C::OutsideLifecycle { .. }
        | C::EmptyCollection { .. }
        | C::ExcessiveCollection { .. }
        | C::MalformedDigest
        | C::ContentDigestMismatch
        | C::InvalidJustification
        | C::BoundaryActionNotPersonal
        | C::SafetyReportNotRestricted
        | C::PortableClaimNotPortable
        | C::MeaningRegistrationMismatch
        | C::SelfIssuedClaim
        | C::DuplicateCorroboration
        | C::SelfCorroboration
        | C::SelfDirectedEvidence => refused("evidence-record-invalid", error.to_string()),
        C::RecordNotActive
        | C::TransitionForbidden
        | C::TransitionLineageMismatch
        | C::TransitionAuthorityMismatch
        | C::PredecessorDigestMismatch
        | C::ResolutionAuthorityNotPlural
        | C::ReEntryBudgetExhausted => refused("evidence-transition-forbidden", error.to_string()),
        // The same answer as a handle that is not an admitted member of the application.
        C::PlatformHandleMisplaced => crate::consumer::membership_not_admitted(),
        C::IdempotencyConflict => refused("idempotency-conflict", error.to_string()),
        C::ImmutableRecordIdentity => refused("evidence-record-conflict", error.to_string()),
        C::UnknownRecord => evidence_record_not_found(),
        C::Serialization(_) => evidence_unavailable(),
    }
}

fn refused(code: &'static str, detail: String) -> ServiceError {
    ServiceError::ConsumerRefused { code, detail }
}

/// The one answer for a record that does not exist and a record this application may not see.
pub(crate) fn evidence_record_not_found() -> ServiceError {
    refused(
        "evidence-record-not-found",
        "no evidence record with this identity is available to this application".to_owned(),
    )
}

fn evidence_unavailable() -> ServiceError {
    refused(
        "evidence-unavailable",
        "the evidence ledger is unavailable; retry the identical request".to_owned(),
    )
}

/// The persisted service owns its store behind an `Arc`; a ledger handle owns its store by
/// value. This shares one store between them without requiring the store to be `Clone`.
pub struct SharedEvidenceStore<S> {
    store: Arc<S>,
    /// Whether a transition was sent to the store and may be stored: set before the write, and
    /// cleared by an answer that proves nothing was stored.
    transition_sent: Arc<AtomicBool>,
}

/// Held from before an erasure is submitted until it is refused or listed. If it ends in any
/// other way after the transition was sent (unknown commit, failed read, cancelled request), the
/// removals list has failed: the process stops, and its next start lists the erasure.
struct UnlistedErasure {
    removals: Arc<RemovalsList>,
    sent: Arc<AtomicBool>,
}

impl Drop for UnlistedErasure {
    fn drop(&mut self) {
        if self.sent.load(Ordering::SeqCst) {
            self.removals.mark_failed();
        }
    }
}

impl<S: EvidenceV2Store> EvidenceV2Store for SharedEvidenceStore<S> {
    async fn put_evidence_record(
        &self,
        envelope: &EvidenceRecordEnvelope,
    ) -> Result<EvidencePutOutcome, StoreError> {
        self.store.put_evidence_record(envelope).await
    }

    async fn get_evidence_record(
        &self,
        tenant_id: &str,
        record_kind: &str,
        record_id: &str,
    ) -> Result<Option<StoredEvidenceRecord>, StoreError> {
        self.store
            .get_evidence_record(tenant_id, record_kind, record_id)
            .await
    }

    async fn list_evidence_records(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceRecord>, StoreError> {
        self.store.list_evidence_records(tenant_id).await
    }

    async fn list_evidence_record_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceRecordCoordinate>, StoreError> {
        self.store.list_evidence_record_coordinates(tenant_id).await
    }

    async fn put_evidence_transition(
        &self,
        envelope: &EvidenceTransitionEnvelope,
    ) -> Result<EvidencePutOutcome, StoreError> {
        self.transition_sent.store(true, Ordering::SeqCst);
        let outcome = self.store.put_evidence_transition(envelope).await;
        // Only a backend error leaves the commit unknown.
        if matches!(&outcome, Err(error) if !matches!(error, StoreError::Backend { .. })) {
            self.transition_sent.store(false, Ordering::SeqCst);
        }
        outcome
    }

    async fn get_evidence_transition(
        &self,
        tenant_id: &str,
        transition_id: &str,
    ) -> Result<Option<StoredEvidenceTransition>, StoreError> {
        self.store
            .get_evidence_transition(tenant_id, transition_id)
            .await
    }

    async fn list_evidence_transitions(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceTransition>, StoreError> {
        self.store.list_evidence_transitions(tenant_id).await
    }

    async fn list_evidence_transition_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceTransitionCoordinate>, StoreError> {
        self.store
            .list_evidence_transition_coordinates(tenant_id)
            .await
    }

    async fn erase_evidence_record(
        &self,
        request: &EvidenceErasureRequest,
    ) -> Result<(), StoreError> {
        self.store.erase_evidence_record(request).await
    }

    async fn get_evidence_delivery(
        &self,
        delivery: &EvidenceDeliveryKey,
    ) -> Result<Option<String>, StoreError> {
        self.store.get_evidence_delivery(delivery).await
    }

    async fn list_evidence_deliveries(
        &self,
        tenant_id: &str,
    ) -> Result<BTreeMap<EvidenceDeliveryKey, String>, StoreError> {
        self.store.list_evidence_deliveries(tenant_id).await
    }

    async fn put_continuity_roster(
        &self,
        tenant_id: &str,
        roster: &SealedContinuityRoster,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        self.store
            .put_continuity_roster(tenant_id, roster, expected)
            .await
    }

    async fn get_continuity_roster(
        &self,
        tenant_id: &str,
    ) -> Result<Option<StoredContinuityRoster>, StoreError> {
        self.store.get_continuity_roster(tenant_id).await
    }

    async fn tenant_journal(
        &self,
        tenant_id: &str,
        after_tenant_sequence: u64,
        limit: usize,
    ) -> Result<Vec<TenantJournalRecord>, StoreError> {
        self.store
            .tenant_journal(tenant_id, after_tenant_sequence, limit)
            .await
    }

    async fn tenant_journal_high_water(&self, tenant_id: &str) -> Result<u64, StoreError> {
        self.store.tenant_journal_high_water(tenant_id).await
    }

    async fn tenant_journal_high_water_since(
        &self,
        tenant_id: &str,
        verified_floor: u64,
    ) -> Result<u64, StoreError> {
        self.store
            .tenant_journal_high_water_since(tenant_id, verified_floor)
            .await
    }

    async fn tenant_journal_head(&self, tenant_id: &str) -> Result<u64, StoreError> {
        self.store.tenant_journal_head(tenant_id).await
    }

    async fn evidence_records_page(
        &self,
        tenant_id: &str,
        after: Option<&EvidenceRecordKey>,
        limit: usize,
    ) -> Result<EvidenceRecordPage, StoreError> {
        self.store
            .evidence_records_page(tenant_id, after, limit)
            .await
    }

    async fn evidence_transitions_page(
        &self,
        tenant_id: &str,
        after: Option<&str>,
        limit: usize,
    ) -> Result<EvidenceTransitionPage, StoreError> {
        self.store
            .evidence_transitions_page(tenant_id, after, limit)
            .await
    }

    async fn evidence_deliveries_page(
        &self,
        tenant_id: &str,
        after: Option<&EvidenceDeliveryKey>,
        limit: usize,
    ) -> Result<EvidenceDeliveryPage, StoreError> {
        self.store
            .evidence_deliveries_page(tenant_id, after, limit)
            .await
    }
}

#[cfg(test)]
mod lru_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use ratahq_store::InMemoryStore;

    #[tokio::test]
    async fn intake_evicts_lru_tenant_slots_beyond_configured_cap() {
        let store = Arc::new(InMemoryStore::new());
        let mut keys = EvidenceKeyRegistry::new();
        let secret: [u8; 32] = core::array::from_fn(|i| (i as u8).wrapping_mul(11).wrapping_add(5));
        keys.establish_attestation_secret(secret).unwrap();
        let intake = EvidenceIntake::with_max_tenants(
            store,
            Some(keys),
            Arc::new(|| 1_000_u64) as EvidenceClock,
            2,
        );
        let t1 = TenantId::new("tenant-lru-1").unwrap();
        let t2 = TenantId::new("tenant-lru-2").unwrap();
        let t3 = TenantId::new("tenant-lru-3").unwrap();
        intake.prepare_tenant(&t1).await.unwrap();
        intake.prepare_tenant(&t2).await.unwrap();
        assert_eq!(intake.cached_tenant_count(), 2);
        // Touch t1 so t2 becomes the LRU victim when t3 is prepared.
        intake.prepare_tenant(&t1).await.unwrap();
        intake.prepare_tenant(&t3).await.unwrap();
        assert_eq!(intake.cached_tenant_count(), 2);
    }
}
