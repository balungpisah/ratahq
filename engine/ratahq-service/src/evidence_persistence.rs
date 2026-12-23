//! Contextual Passport v2 Phase 3: durable evidence persistence and authorization.
//!
//! This module extends the Phase 2 admission boundary into authoritative persistence. It does
//! not create a rival person-balance store, a fixture, or a parameter: persistence runs through
//! the existing [`ratahq_store::Store`] contract, and admission rules stay exactly the Phase 2
//! ones. The public evidence routes write this ledger through the workload evidence intake
//! ([`crate::evidence_intake::EvidenceIntake`]); the trust-opinion route
//! (`POST /api/v1/passport/trust-opinion`) reads it, through the authenticated derivation cut,
//! to compute live trust opinions (`docs/plans/2026-11-10-platform-trust-api.md`).
//!
//! # What Phase 3 adds
//!
//! - **Durable evidence through the authoritative boundary.** [`DurableEvidenceLedger`] wraps
//!   the Phase 2 [`UnifiedEvidenceLedger`] admission view with write-ahead persistence: every
//!   submission is fully admitted on a probe view first, then stored as one immutable
//!   digest-witnessed row plus its delivery binding and journal event, and only then applied
//!   to the live view. A store refusal leaves the view untouched; a store/view divergence
//!   fails closed and demands a rebuild.
//! - **Signature authentication.** Phase 2 format-verified `signature_sha256` only. Phase 3
//!   binds it: [`EvidenceKeyRegistry`] holds governed, once-established ed25519 verifying keys
//!   per `(tenant, membership handle)` signer identity and per tenant continuity governor, and
//!   every submission must carry a hex signature that (1) hashes to the declared
//!   `signature_sha256` and (2) verifies strictly over the canonical content bytes. An unknown
//!   signer, a reused key across identities, or a failed verification is refused. A workload
//!   submission ([`EvidenceSigner::WorkloadClient`]) verifies instead under the submitting
//!   client's registered key, valid only inside its own tenant and application, and only at the
//!   client's current key epoch. Its entry names the authority it was admitted under — client
//!   id, key id, key epoch and the verifying key itself — inside the service MAC, in a separate
//!   attestation domain; rebuild checks that MAC and re-verifies the Ed25519 signature against
//!   the stored key, so a rotated key stays verifiable. Residual: a holder of the attestation
//!   secret alone can still forge a workload entry (it can MAC a key of its own choosing).
//!
//! # Trust model for workload evidence
//!
//! A platform is the authority for the evidence inside its own application: RataHQ records
//! what the platform declares, under the platform's key, and checks the ledger's actor rules
//! (plural resolution, appeal not by the disputer, erasure and revocation by another member)
//! against the membership handles the platform names. Those rules therefore bind the platform's
//! own bookkeeping, not the platform. Accordingly a workload submission carries provenance
//! channel `consumer-declaration` only, every handle it names must be an admitted member of its
//! application, and it may resolve or transition only records its own application submitted
//! as a workload — never an operator-signed record, which answers exactly like an unknown one.
//! - **The deferred Section 6 field classes, persisted:** provenance with an always-refused
//!   propagated-or-inferred channel; digest-only protected references with verification;
//!   observation opportunity as a governed identifier; authority scope with bounded purposes,
//!   conflicts, and ledger-grounded independence dependencies; ledger-stamped ingestion time
//!   kept distinct from occurrence time; and retention/erasure disposition records. Rebuild
//!   binds the entire persisted entry (minus the MAC field) with a keyed attestation so a
//!   storage-only rewrite of still-valid authority, provenance, retention, or ingestion time
//!   cannot pass.
//! - **Erasure with non-reconstructing tombstones.** An erasure transition persists first,
//!   then the record payload is replaced by a minimal tombstone preserving identity,
//!   lifecycle coordinates, the original content digest, and invalidation safety. Delivery
//!   bindings survive erasure, so a redelivery stays a duplicate and a fresh delivery identity
//!   can never resurrect an erased record. Rebuild completes a pending erasure whose
//!   transition survived a crash.
//! - **Rebuild, replay, rollback, and stale-snapshot refusal.** [`DurableEvidenceLedger::open`]
//!   reconstructs the admission view by revalidating stored records at their stamped ingestion
//!   time and replaying stored transitions, cross-checked against the gapless journal and the
//!   delivery bindings; anything inconsistent is refused, never validated away.
//!   [`EvidenceStateManifest`] seals journal high water and an exact state digest so a
//!   regressed journal is a rollback refusal and a non-reproducing snapshot is stale. The
//!   digest binds each row's payload discriminator and tombstone coordinates, so a pre-tombstone
//!   manifest goes stale after physical erasure completes.
//! - **Tenant-partitioned ledger.** Record and transition identities are
//!   `(tenant_id, record_kind, record_id)` / `(tenant_id, transition_id)` keys; the
//!   `tenant_id` passed to [`DurableEvidenceLedger::open`] is the **storage partition** the
//!   ledger owns and the governor identity used to seal and verify state manifests. A
//!   submission whose envelope tenant differs from the ledger's tenant refuses with
//!   [`EvidencePersistenceError::ForeignEvidenceRefused`]; reads, lists, erasures, manifest
//!   counts and digests, and journal witnessing are all scoped to the partition. The store
//!   keeps a gapless per-tenant evidence sequence, so a hole in the tenant's own history
//!   refuses while an unrelated commit elsewhere never disturbs this partition's cuts.
//!   Shared-tenant v2 promotion remains unauthorized. The durable [`ratahq_store::Store`] remains
//!   the live HTTP fence.
//! - **Canonical continuity with nondisclosure.** [`CanonicalContinuityRosterWire`] is a
//!   governor-signed, forward-only, tenant-scoped partition of application membership handles
//!   into internal control groups. [`shared_control_budget`] answers only *how many* distinct
//!   influence budgets a set of handles occupies — never which handle shares with which, never
//!   a group identity. Unknown, contested, or insufficient continuity evidence fails closed as
//!   unavailable and never becomes suspicion or adverse evidence.
//! - **Inspection authorization.** `authorize_inspection` enforces the Phase 1 visibility
//!   defaults as a fail-closed matrix, and [`verify_protected_content`] grants protected
//!   reference access only to bytes that re-derive the declared digest. Raw consumer content
//!   remains external by default: no schema in this module can carry it.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::{Arc, atomic::Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use ed25519_dalek::{Signature, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use ratahq_store::{
    EvidenceDeliveryKey, EvidenceErasureRequest, EvidencePayload, EvidencePutOutcome,
    EvidenceRecordEnvelope, EvidenceTransitionEnvelope, EvidenceV2Store, SealedContinuityRoster,
    StoreError, StoreEvent, StoredContinuityRoster, bytes_sha256,
};
use ratahq_telemetry::metrics::{EVIDENCE_CUT_CACHE_HITS, EVIDENCE_CUT_CACHE_MISSES};
use ratahq_tenancy::domain::{ApplicationId, TenantId};

use crate::context_contracts::{RegisteredPurposeId, VisibilityDefault};
use crate::evidence_contracts::{
    AssessmentWire, BoundaryActionWire, DeliveryIdentity, DeliveryOutcome, EvidenceContractError,
    EvidenceEnvelope, EvidenceLifecycleTransitionWire, EvidenceRecordRef, IdempotencyKey,
    LedgerRecordState, LifecycleStatus, MembershipHandle, OutcomeWire, PortableClaimWire,
    ResolutionWire, SafetyReportWire, SubmissionAuthority, TransitionId, TransitionKind,
    TypedInteractionEventWire, UnifiedEvidenceLedger, UpstreamFactId, require_digest,
    require_platform_handle_placement, validate_identifier,
};

/// Version 3 names the admission authority of every entry and scopes delivery identities by
/// application. Earlier versions are refused, never read: there is no data to migrate.
pub const EVIDENCE_PERSISTENCE_ENTRY_SCHEMA: &str = "ratahq-evidence-persistence-entry/3";
pub const EVIDENCE_TRANSITION_ENTRY_SCHEMA: &str = "ratahq-evidence-transition-entry/3";
pub const EVIDENCE_TOMBSTONE_SCHEMA: &str = "ratahq-evidence-tombstone/3";
pub const EVIDENCE_STATE_MANIFEST_SCHEMA: &str = "ratahq-evidence-state-manifest/3";
pub const CANONICAL_CONTINUITY_ROSTER_SCHEMA: &str = "ratahq-canonical-continuity-roster/1";

/// A governed parameter: one record authority declaration may name at most this many purposes.
pub const MAX_AUTHORITY_PURPOSES: usize = 8;
/// A governed parameter: declared authority conflicts are bounded like purposes.
pub const MAX_AUTHORITY_CONFLICTS: usize = 8;
/// A governed parameter: declared independence dependencies are bounded, and each must be
/// grounded in the ledger so a fabricated dependency cannot manufacture independence.
pub const MAX_INDEPENDENCE_DEPENDENCIES: usize = 16;
/// A governed parameter: protected references are bounded; raw content never crosses here.
pub const MAX_PROTECTED_REFERENCES: usize = 8;
/// A governed parameter: one continuity roster is bounded well past any plausible tenant and
/// stays inside the store's sealed-roster byte bound.
pub const MAX_CONTINUITY_ENTRIES: usize = 16_384;

/// Journal paging granularity for rebuild and manifest reads.
const JOURNAL_PAGE: usize = 512;

#[derive(Debug, Error)]
pub enum EvidencePersistenceError {
    #[error("evidence contract refusal: {0}")]
    Contract(EvidenceContractError),
    #[error("store refusal: {0}")]
    Store(StoreError),
    #[error("serialization failed: {0}")]
    Serialization(String),
    #[error("no signer key is established for this actor identity")]
    UnknownSigner,
    #[error("signature is not 64 bytes of lowercase hex")]
    InvalidSignatureEncoding,
    #[error("signature digest does not bind the presented signature bytes")]
    SignatureDigestMismatch,
    #[error("signature verification failed against the established key")]
    SignatureVerificationFailed,
    #[error("a signer identity is established exactly once")]
    SignerAlreadyEstablished,
    #[error("one verifying key cannot serve two distinct signer identities")]
    VerifyingKeyReuse,
    #[error("verifying key is the zero key or not a valid curve point")]
    InvalidVerifyingKey,
    #[error("propagated or inferred values never re-enter the ledger as direct truth")]
    PropagatedProvenanceRefused,
    #[error("submission names a different tenant than this ledger's partition")]
    ForeignEvidenceRefused,
    #[error("declared independence dependency is not grounded in the ledger")]
    UnknownAuthorityDependency,
    #[error("a purpose cannot be both authorized and conflicted")]
    AuthorityPurposeConflict,
    #[error("{artifact} collection {field} is outside its governed bounds")]
    CollectionBound {
        artifact: &'static str,
        field: &'static str,
    },
    #[error("stored ledger does not reconstruct: {reason}")]
    CorruptLedger { reason: String },
    #[error("store and admission view diverged; the ledger must be rebuilt")]
    LedgerViewDiverged,
    #[error("journal history regressed behind the manifest high water")]
    RollbackRefused,
    #[error("snapshot does not reproduce exactly from its declared inputs")]
    StaleSnapshotRefused,
    #[error("continuity roster versions only move forward")]
    RosterVersionRefused,
    #[error("one membership handle appears twice in a continuity roster")]
    RosterHandleDuplicate,
    #[error("no continuity governor key is established for this tenant")]
    UnknownContinuityGovernor,
    #[error("continuity evidence for this handle is unknown, contested, or insufficient")]
    ContinuityUnavailable,
    #[error("inspection is refused under the record visibility scope")]
    InspectionRefused,
    #[error("presented content does not match the protected reference digest")]
    ProtectedContentMismatch,
    #[error("stored manifest does not deserialize or binds the wrong schema")]
    MalformedManifest,
    #[error("manifest was sealed for a different tenant ledger")]
    ForeignManifestRefused,
    #[error("manifest does not carry a valid governor signature")]
    ManifestUnauthenticated,
    #[error("ledger-stamped ingestion time regressed behind the durable high water")]
    IngestionTimeRegressed,
    #[error("evidence ledger is poisoned until it is rebuilt from durable truth")]
    LedgerPoisoned,
    #[error("lifecycle revision conflict: expected {expected}, found {found}")]
    LifecycleRevisionConflict { expected: u64, found: u64 },
    #[error("physical erasure is pending; retry cleanup, do not treat as complete")]
    ErasureCleanupPending,
    #[error("admitted metadata attestation does not bind the stored entry")]
    MetadataAttestationMismatch,
    #[error("no service-held attestation secret is established; metadata cannot be attested")]
    AttestationSecretAbsent,
    #[error("the attestation secret is established exactly once")]
    AttestationSecretAlreadyEstablished,
    #[error("the attestation secret must not be all-zero or a repeated single byte")]
    AttestationSecretWeak,
    #[error("a workload key signs only inside its own tenant and application")]
    SignerScopeRefused,
    #[error("a workload submission's key_epoch must equal the signing client's current key epoch")]
    KeyEpochMismatch,
    #[error("the signing client's key was rotated or disabled before the write; sign again")]
    SignerRetired,
    #[error("a workload submission's provenance channel is consumer-declaration")]
    WorkloadChannelRefused,
}

impl From<EvidenceContractError> for EvidencePersistenceError {
    fn from(error: EvidenceContractError) -> Self {
        Self::Contract(error)
    }
}

impl From<StoreError> for EvidencePersistenceError {
    fn from(error: StoreError) -> Self {
        // A store-reported journal hole is tampered or corrupted durable truth, not a
        // backend outage: it refuses as corruption, exactly like the rebuild's own
        // gapless check.
        if matches!(error, StoreError::JournalNotGapless { .. }) {
            return Self::CorruptLedger {
                reason: error.to_string(),
            };
        }
        Self::Store(error)
    }
}

// --------------------------------------------------------------------------
// Deferred Section 6 field classes, now durable
// --------------------------------------------------------------------------

/// Where a record's claimed content came from. Anti-circularity invariant 4 is a refusal, not
/// a comment: a propagated or inferred value never re-enters the Evidence Ledger as direct
/// truth, so that channel is refused at admission without exception.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProvenanceChannel {
    DirectObservation,
    ConsumerDeclaration,
    PropagatedOrInferred,
}

/// A governed identifier naming one bounded opportunity to observe, distinct from the
/// occurrence time and the ledger-stamped ingestion time.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct ObservationOpportunityId(String);

impl ObservationOpportunityId {
    pub fn new(value: impl Into<String>) -> Result<Self, EvidenceContractError> {
        let value = value.into();
        validate_identifier("observation_opportunity_id", &value)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ObservationOpportunityId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ObservationOpportunityId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::new(value).map_err(serde::de::Error::custom)
    }
}

/// Provenance, evidence references, and observation opportunity — the first deferred Section 6
/// field class. Persisted with every record; the propagated channel is refused at admission.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceProvenance {
    pub channel: ProvenanceChannel,
    pub source_application_id: ApplicationId,
    pub observation_opportunity_id: ObservationOpportunityId,
}

/// A digest-only reference to raw consumer content that remains external by default. The
/// reference can prove content on inspection; it can never carry or reconstruct it here.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProtectedContentReference {
    pub content_sha256: String,
    pub custodian_application_id: ApplicationId,
}

/// Authority scope, purposes, conflicts, and independence dependencies — the second deferred
/// Section 6 field class. Independence dependencies must be grounded in the ledger: each is
/// either the record's own upstream fact or a dependency the ledger already knows.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecordAuthorityDeclaration {
    pub purposes: BTreeSet<RegisteredPurposeId>,
    pub conflicts: BTreeSet<RegisteredPurposeId>,
    pub independence_dependencies: BTreeSet<UpstreamFactId>,
}

/// The declared retention policy for one record — the third deferred Section 6 field class.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RetentionPolicy {
    RetainedUntilExpiry,
    ErasureObligated,
}

/// The retention/erasure disposition record: what was declared, or the stamped coordinates of
/// a completed erasure. Returned by [`DurableEvidenceLedger::retention_disposition`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum RetentionDisposition {
    Declared {
        policy: RetentionPolicy,
    },
    Erased {
        erased_at_unix_seconds: u64,
        erasure_transition_id: TransitionId,
    },
}

// --------------------------------------------------------------------------
// Signature authentication (deferred to Phase 3 by Section 21 — now implemented)
// --------------------------------------------------------------------------

/// One accountable signer identity: a tenant plus the application-scoped membership handle the
/// evidence envelope names. Canonical person identifiers are never involved.
type SignerIdentity = (TenantId, MembershipHandle);

/// The authority one submission's signature is verified under. Both authorities verify one
/// Ed25519 signature over the same message, the canonical content bytes
/// ([`EvidenceWire::content_bytes`]; for a transition, the serde bytes of its `content`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EvidenceSigner {
    /// An operator-configured signer established for `(tenant, actor handle)`.
    TrustedActor,
    /// The submitting workload client's registered key.
    WorkloadClient(WorkloadSigningKey),
}

impl EvidenceSigner {
    pub(crate) fn authority(&self) -> SubmissionAuthority {
        match self {
            Self::TrustedActor => SubmissionAuthority::Operator,
            Self::WorkloadClient(_) => SubmissionAuthority::Workload,
        }
    }
}

/// A workload client's registered Ed25519 verifying key, the only scope it may sign for, and
/// the registration coordinates its entries record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkloadSigningKey {
    pub tenant_id: TenantId,
    pub application_id: ApplicationId,
    pub client_id: String,
    pub key_id: String,
    pub key_epoch: u64,
    pub verifying_key: [u8; 32],
}

/// The authority a stored entry was admitted under, recorded inside the entry and therefore
/// inside its MAC.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "authority", rename_all = "kebab-case", deny_unknown_fields)]
enum AdmittedUnder {
    /// An operator-configured signer for `(tenant, actor handle)`.
    TrustedActor,
    WorkloadClient {
        application_id: ApplicationId,
        client_id: String,
        key_id: String,
        key_epoch: u64,
        verifying_key_hex: String,
    },
}

impl AdmittedUnder {
    fn of(signer: &EvidenceSigner) -> Self {
        match signer {
            EvidenceSigner::TrustedActor => Self::TrustedActor,
            EvidenceSigner::WorkloadClient(key) => Self::WorkloadClient {
                application_id: key.application_id.clone(),
                client_id: key.client_id.clone(),
                key_id: key.key_id.clone(),
                key_epoch: key.key_epoch,
                verifying_key_hex: hex::encode(key.verifying_key),
            },
        }
    }

    fn authority(&self) -> SubmissionAuthority {
        match self {
            Self::TrustedActor => SubmissionAuthority::Operator,
            Self::WorkloadClient { .. } => SubmissionAuthority::Workload,
        }
    }

    /// The application a workload entry belongs to; `None` for an operator-signed entry.
    fn workload_application(&self) -> Option<&ApplicationId> {
        match self {
            Self::TrustedActor => None,
            Self::WorkloadClient { application_id, .. } => Some(application_id),
        }
    }
}

/// The outcome of one durable record admission and the ledger-stamped ingestion time of the
/// stored record (the original stamp for a duplicate delivery).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EvidenceAdmission {
    pub outcome: DeliveryOutcome,
    pub ingested_at_unix_seconds: u64,
}

/// The outcome of one durable lifecycle transition: the target's resulting status, whether
/// this delivery was new, and the ledger-stamped ingestion time of the stored transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TransitionAdmission {
    pub status: LifecycleStatus,
    pub outcome: DeliveryOutcome,
    pub ingested_at_unix_seconds: u64,
}

/// The governed in-process key registry for evidence signers and continuity governors.
///
/// Establishment is a governance act, analogous to service custody: it happens in this
/// process, once per identity, and is deliberately not persisted by this module — a rebuilt
/// process must be re-established by governance before it can authenticate anything, which is
/// the fail-closed direction. Refusals: an identity is established exactly once; one verifying
/// key may not serve two distinct identities (shared keys make accountability ambiguous); and
/// the all-zero key is refused like every other invalid curve point.
///
/// A tenant with no explicit governor, and every tenant when no explicit attestation secret is
/// established, takes its key from the derivation master (`EvidenceCustodyMaterial`): the
/// tenant's attestation secret and governor verifying key are derived on use, so tenants
/// onboarded after start are covered without a restart.
#[derive(Clone, Default)]
pub struct EvidenceKeyRegistry {
    signers: BTreeMap<SignerIdentity, [u8; 32]>,
    signer_key_owners: BTreeMap<[u8; 32], SignerIdentity>,
    governors: BTreeMap<String, [u8; 32]>,
    governor_key_owners: BTreeMap<[u8; 32], String>,
    /// Historical per-tenant continuity-governor verifying keys retained for verifying legacy
    /// rosters, manifests, and trust releases after key rotation.
    historical_governors: BTreeMap<String, Vec<[u8; 32]>>,
    /// Service-held secret for metadata attestation. Never a public key: a verifying key is
    /// known to every party that can check a signature, so a MAC keyed by it authenticates
    /// nothing against a storage rewriter who knows it too. Absent means attestation refuses.
    attestation_secret: Option<[u8; 32]>,
    /// The evidence master secret that per-tenant keys are derived from where no explicit key
    /// is established.
    derivation_master: Option<[u8; 32]>,
    /// Historical explicit attestation secrets retained for verifying legacy evidence rows.
    historical_attestation_secrets: Vec<[u8; 32]>,
    /// Historical derivation masters retained for verifying legacy derived rows and rosters.
    historical_derivation_masters: Vec<[u8; 32]>,
}

impl Drop for EvidenceKeyRegistry {
    fn drop(&mut self) {
        crate::custody::zeroize_option_key(&mut self.attestation_secret);
        crate::custody::zeroize_option_key(&mut self.derivation_master);
        for secret in &mut self.historical_attestation_secrets {
            crate::custody::zeroize_bytes(secret);
        }
        for master in &mut self.historical_derivation_masters {
            crate::custody::zeroize_bytes(master);
        }
    }
}

impl std::fmt::Debug for EvidenceKeyRegistry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EvidenceKeyRegistry")
            .field("signers", &self.signers)
            .field("governors", &self.governors)
            .field(
                "attestation_secret",
                &self.attestation_secret.map(|_| "<redacted>"),
            )
            .field(
                "derivation_master",
                &self.derivation_master.map(|_| "<redacted>"),
            )
            .finish_non_exhaustive()
    }
}

impl EvidenceKeyRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Establish the service-held metadata attestation secret. Once only; the secret is custody
    /// material (32 bytes, not all-zero, not one repeated byte) and is never a verifying key.
    pub fn establish_attestation_secret(
        &mut self,
        secret: [u8; 32],
    ) -> Result<(), EvidencePersistenceError> {
        if self.attestation_secret.is_some() {
            return Err(EvidencePersistenceError::AttestationSecretAlreadyEstablished);
        }
        if crate::custody::is_weak_evidence_secret(&secret) {
            return Err(EvidencePersistenceError::AttestationSecretWeak);
        }
        self.attestation_secret = Some(secret);
        Ok(())
    }

    /// Establish the evidence master secret that tenants without an explicit attestation
    /// secret or governor take their keys from. Once only, with the attestation secret's
    /// strength rule; its errors are the attestation secret's, because it is the attestation
    /// root of every such tenant.
    pub fn establish_derivation_master(
        &mut self,
        master: [u8; 32],
    ) -> Result<(), EvidencePersistenceError> {
        if self.derivation_master.is_some() {
            return Err(EvidencePersistenceError::AttestationSecretAlreadyEstablished);
        }
        if crate::custody::is_weak_evidence_secret(&master) {
            return Err(EvidencePersistenceError::AttestationSecretWeak);
        }
        self.derivation_master = Some(master);
        Ok(())
    }

    /// Register a retired explicit attestation secret so historical evidence rows MACed under
    /// it continue to verify after secret rotation.
    pub fn register_historical_attestation_secret(
        &mut self,
        secret: [u8; 32],
    ) -> Result<(), EvidencePersistenceError> {
        if crate::custody::is_weak_evidence_secret(&secret) {
            return Err(EvidencePersistenceError::AttestationSecretWeak);
        }
        if !self.historical_attestation_secrets.contains(&secret) {
            self.historical_attestation_secrets.push(secret);
        }
        Ok(())
    }

    /// Register a retired derivation master so historical tenant rows and governor signatures
    /// derived from it continue to verify after master rotation.
    pub fn register_historical_derivation_master(
        &mut self,
        master: [u8; 32],
    ) -> Result<(), EvidencePersistenceError> {
        if crate::custody::is_weak_evidence_secret(&master) {
            return Err(EvidencePersistenceError::AttestationSecretWeak);
        }
        if !self.historical_derivation_masters.contains(&master) {
            self.historical_derivation_masters.push(master);
        }
        Ok(())
    }

    /// Register a retired per-tenant continuity-governor verifying key so historical rosters,
    /// manifests, and trust releases signed under it continue to verify after rotation.
    pub fn register_historical_continuity_governor(
        &mut self,
        tenant_id: TenantId,
        verifying_key: [u8; 32],
    ) -> Result<(), EvidencePersistenceError> {
        let key = checked_verifying_key(&verifying_key)?;
        let ring = self
            .historical_governors
            .entry(tenant_id.as_str().to_owned())
            .or_default();
        if !ring.contains(&key) {
            ring.push(key);
        }
        Ok(())
    }

    /// The active attestation secret of `tenant_id` (used for writing new rows): the explicit
    /// one, else the tenant's derived one.
    fn attestation_secret_for(
        &self,
        tenant_id: &TenantId,
    ) -> Result<[u8; 32], EvidencePersistenceError> {
        self.attestation_secret
            .or_else(|| {
                self.derivation_master.map(|master| {
                    crate::custody::derive_tenant_evidence_key(
                        &master,
                        crate::custody::EvidenceKeyPurpose::Attestation,
                        tenant_id,
                    )
                })
            })
            .ok_or(EvidencePersistenceError::AttestationSecretAbsent)
    }

    /// All attestation secrets valid for verifying stored rows of `tenant_id`: active explicit
    /// secret, active master-derived secret (so adding an explicit secret never bricks rows
    /// admitted under the master), and all registered historical secrets/masters.
    fn attestation_secrets_for(
        &self,
        tenant_id: &TenantId,
    ) -> Result<Vec<[u8; 32]>, EvidencePersistenceError> {
        let mut secrets = Vec::new();
        if let Some(secret) = self.attestation_secret {
            secrets.push(secret);
        }
        if let Some(master) = self.derivation_master {
            let derived = crate::custody::derive_tenant_evidence_key(
                &master,
                crate::custody::EvidenceKeyPurpose::Attestation,
                tenant_id,
            );
            if !secrets.contains(&derived) {
                secrets.push(derived);
            }
        }
        for secret in &self.historical_attestation_secrets {
            if !secrets.contains(secret) {
                secrets.push(*secret);
            }
        }
        for master in &self.historical_derivation_masters {
            let derived = crate::custody::derive_tenant_evidence_key(
                master,
                crate::custody::EvidenceKeyPurpose::Attestation,
                tenant_id,
            );
            if !secrets.contains(&derived) {
                secrets.push(derived);
            }
        }
        if secrets.is_empty() {
            return Err(EvidencePersistenceError::AttestationSecretAbsent);
        }
        Ok(secrets)
    }

    /// All governor verifying keys valid for `tenant_id`: active explicit key, active
    /// master-derived key (so adding an explicit per-tenant seed never bricks historical
    /// artifacts signed by the master-derived governor), and all registered historical keys.
    fn governor_verifying_keys(&self, tenant_id: &TenantId) -> Vec<[u8; 32]> {
        let mut keys = Vec::new();
        if let Some(explicit) = self.governors.get(tenant_id.as_str()).copied() {
            keys.push(explicit);
        }
        if let Some(master) = self.derivation_master {
            let derived = SigningKey::from_bytes(&crate::custody::derive_tenant_evidence_key(
                &master,
                crate::custody::EvidenceKeyPurpose::GovernorSeed,
                tenant_id,
            ))
            .verifying_key()
            .to_bytes();
            if !keys.contains(&derived) {
                keys.push(derived);
            }
        }
        if let Some(historical) = self.historical_governors.get(tenant_id.as_str()) {
            for key in historical {
                if !keys.contains(key) {
                    keys.push(*key);
                }
            }
        }
        for master in &self.historical_derivation_masters {
            let derived = SigningKey::from_bytes(&crate::custody::derive_tenant_evidence_key(
                master,
                crate::custody::EvidenceKeyPurpose::GovernorSeed,
                tenant_id,
            ))
            .verifying_key()
            .to_bytes();
            if !keys.contains(&derived) {
                keys.push(derived);
            }
        }
        keys
    }

    /// Establish the verifying key for one evidence signer identity. Once only.
    pub fn establish_signer(
        &mut self,
        tenant_id: TenantId,
        actor_handle: MembershipHandle,
        verifying_key: [u8; 32],
    ) -> Result<(), EvidencePersistenceError> {
        let key = checked_verifying_key(&verifying_key)?;
        let identity = (tenant_id, actor_handle);
        if self.signers.contains_key(&identity) {
            return Err(EvidencePersistenceError::SignerAlreadyEstablished);
        }
        if self.signer_key_owners.contains_key(&key) {
            return Err(EvidencePersistenceError::VerifyingKeyReuse);
        }
        self.signer_key_owners.insert(key, identity.clone());
        self.signers.insert(identity, key);
        Ok(())
    }

    /// Establish the verifying key for one tenant's continuity governor. Once only.
    pub fn establish_continuity_governor(
        &mut self,
        tenant_id: TenantId,
        verifying_key: [u8; 32],
    ) -> Result<(), EvidencePersistenceError> {
        let key = checked_verifying_key(&verifying_key)?;
        let tenant = tenant_id.as_str().to_owned();
        if self.governors.contains_key(&tenant) {
            return Err(EvidencePersistenceError::SignerAlreadyEstablished);
        }
        if self.governor_key_owners.contains_key(&key) {
            return Err(EvidencePersistenceError::VerifyingKeyReuse);
        }
        self.governor_key_owners.insert(key, tenant.clone());
        self.governors.insert(tenant, key);
        Ok(())
    }

    /// Authenticate one submission: the presented signature must hash to the wire's declared
    /// `signature_sha256` and verify strictly over the canonical content bytes under the key
    /// established for exactly this signer identity.
    fn verify_signer_signature(
        &self,
        tenant_id: &TenantId,
        actor_handle: &MembershipHandle,
        content_bytes: &[u8],
        signature_hex: &str,
        declared_signature_sha256: &str,
    ) -> Result<(), EvidencePersistenceError> {
        let signature_bytes = require_signature_binding(signature_hex, declared_signature_sha256)?;
        let key_bytes = self
            .signers
            .get(&(tenant_id.clone(), actor_handle.clone()))
            .ok_or(EvidencePersistenceError::UnknownSigner)?;
        verify_strict(key_bytes, content_bytes, &signature_bytes)
    }

    /// Authenticate one continuity roster or trust release under the tenant's governor key ring
    /// (active explicit, active master-derived, and registered historical verifying keys).
    pub(crate) fn verify_governor_signature(
        &self,
        tenant_id: &TenantId,
        content_bytes: &[u8],
        signature_hex: &str,
        declared_signature_sha256: &str,
    ) -> Result<(), EvidencePersistenceError> {
        let signature_bytes = require_signature_binding(signature_hex, declared_signature_sha256)?;
        let keys = self.governor_verifying_keys(tenant_id);
        if keys.is_empty() {
            return Err(EvidencePersistenceError::UnknownContinuityGovernor);
        }
        for key_bytes in &keys {
            if verify_strict(key_bytes, content_bytes, &signature_bytes).is_ok() {
                return Ok(());
            }
        }
        Err(EvidencePersistenceError::SignatureVerificationFailed)
    }

    /// Authenticate a governor seal that carries no separate declared digest — the state
    /// manifest signs its canonical content bytes directly. Refuses an unencodable signature,
    /// an unestablished governor, or a signature that does not verify, exactly like the roster
    /// path; a manifest with no governor behind it is unauthenticated, never trusted.
    fn verify_governor_seal(
        &self,
        tenant_id: &TenantId,
        content_bytes: &[u8],
        signature_hex: &str,
    ) -> Result<(), EvidencePersistenceError> {
        let signature_bytes = decode_signature_hex(signature_hex)
            .ok_or(EvidencePersistenceError::ManifestUnauthenticated)?;
        let keys = self.governor_verifying_keys(tenant_id);
        if keys.is_empty() {
            return Err(EvidencePersistenceError::ManifestUnauthenticated);
        }
        for key_bytes in &keys {
            if verify_strict(key_bytes, content_bytes, &signature_bytes).is_ok() {
                return Ok(());
            }
        }
        Err(EvidencePersistenceError::ManifestUnauthenticated)
    }
}

fn checked_verifying_key(key: &[u8; 32]) -> Result<[u8; 32], EvidencePersistenceError> {
    if key.iter().all(|byte| *byte == 0) || VerifyingKey::from_bytes(key).is_err() {
        return Err(EvidencePersistenceError::InvalidVerifyingKey);
    }
    Ok(*key)
}

fn verify_strict(
    key_bytes: &[u8; 32],
    content_bytes: &[u8],
    signature_bytes: &[u8; 64],
) -> Result<(), EvidencePersistenceError> {
    // The key was validated at establishment; re-validating keeps this path fail-closed even
    // if a future edit weakens establishment.
    let key = VerifyingKey::from_bytes(key_bytes)
        .map_err(|_| EvidencePersistenceError::InvalidVerifyingKey)?;
    key.verify_strict(content_bytes, &Signature::from_bytes(signature_bytes))
        .map_err(|_| EvidencePersistenceError::SignatureVerificationFailed)
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

use crate::custody::hmac_sha256;
use subtle::ConstantTimeEq;
impl EvidenceKeyRegistry {
    fn attestation_mac_with_secret(
        &self,
        secret: &[u8; 32],
        tenant_id: &TenantId,
        actor_handle: &MembershipHandle,
        message: &[u8],
    ) -> Result<String, EvidencePersistenceError> {
        let verifying_key = self
            .signers
            .get(&(tenant_id.clone(), actor_handle.clone()))
            .ok_or(EvidencePersistenceError::UnknownSigner)?;
        let mut bound = Vec::with_capacity(message.len() + 96);
        bound.extend_from_slice(b"ratahq-evidence-metadata-attestation/2\0");
        bound.extend_from_slice(tenant_id.as_str().as_bytes());
        bound.push(0);
        bound.extend_from_slice(actor_handle.as_str().as_bytes());
        bound.push(0);
        bound.extend_from_slice(verifying_key);
        bound.extend_from_slice(message);
        Ok(sha256_hex(&hmac_sha256(secret, &bound)))
    }

    fn attestation_mac(
        &self,
        tenant_id: &TenantId,
        actor_handle: &MembershipHandle,
        message: &[u8],
    ) -> Result<String, EvidencePersistenceError> {
        let secret = self.attestation_secret_for(tenant_id)?;
        self.attestation_mac_with_secret(&secret, tenant_id, actor_handle, message)
    }

    /// Whether a metadata attestation secret is held, explicit or derivable for every tenant;
    /// without one no mutation can be attested.
    pub fn has_attestation_secret(&self) -> bool {
        self.attestation_secret.is_some() || self.derivation_master.is_some()
    }

    /// The attestation for an entry admitted under a workload client's key. Its own domain
    /// keeps it apart from trusted-signer attestations, and it binds the recorded client, key
    /// and application, which the entry bytes carry too.
    fn workload_attestation_mac_with_secret(
        secret: &[u8; 32],
        tenant_id: &TenantId,
        admitted: &AdmittedUnder,
        actor_handle: &MembershipHandle,
        message: &[u8],
    ) -> Result<String, EvidencePersistenceError> {
        let AdmittedUnder::WorkloadClient {
            application_id,
            client_id,
            key_id,
            key_epoch,
            verifying_key_hex,
        } = admitted
        else {
            return Err(EvidencePersistenceError::MetadataAttestationMismatch);
        };
        let mut bound = Vec::with_capacity(message.len() + 256);
        bound.extend_from_slice(b"ratahq-evidence-metadata-attestation/workload-client/2\0");
        for part in [
            tenant_id.as_str(),
            application_id.as_str(),
            client_id,
            key_id,
            verifying_key_hex,
            actor_handle.as_str(),
        ] {
            bound.extend_from_slice(part.as_bytes());
            bound.push(0);
        }
        bound.extend_from_slice(&key_epoch.to_be_bytes());
        bound.extend_from_slice(message);
        Ok(sha256_hex(&hmac_sha256(secret, &bound)))
    }

    fn workload_attestation_mac(
        &self,
        tenant_id: &TenantId,
        admitted: &AdmittedUnder,
        actor_handle: &MembershipHandle,
        message: &[u8],
    ) -> Result<String, EvidencePersistenceError> {
        let secret = self.attestation_secret_for(tenant_id)?;
        Self::workload_attestation_mac_with_secret(
            &secret,
            tenant_id,
            admitted,
            actor_handle,
            message,
        )
    }

    /// The MAC of one stored entry in the domain its recorded authority names.
    fn entry_mac(
        &self,
        admitted: &AdmittedUnder,
        tenant_id: &TenantId,
        actor_handle: &MembershipHandle,
        message: &[u8],
    ) -> Result<String, EvidencePersistenceError> {
        match admitted {
            AdmittedUnder::TrustedActor => self.attestation_mac(tenant_id, actor_handle, message),
            AdmittedUnder::WorkloadClient { .. } => {
                self.workload_attestation_mac(tenant_id, admitted, actor_handle, message)
            }
        }
    }

    fn verify_entry_mac(
        &self,
        admitted: &AdmittedUnder,
        tenant_id: &TenantId,
        actor_handle: &MembershipHandle,
        message: &[u8],
        presented: &str,
    ) -> Result<(), EvidencePersistenceError> {
        let mut secrets = self.attestation_secrets_for(tenant_id)?;
        let mut verified = false;
        for secret in &secrets {
            let expected = match admitted {
                AdmittedUnder::TrustedActor => {
                    self.attestation_mac_with_secret(secret, tenant_id, actor_handle, message)?
                }
                AdmittedUnder::WorkloadClient { .. } => Self::workload_attestation_mac_with_secret(
                    secret,
                    tenant_id,
                    admitted,
                    actor_handle,
                    message,
                )?,
            };
            if expected.as_bytes().ct_eq(presented.as_bytes()).unwrap_u8() == 1 {
                verified = true;
                break;
            }
        }
        for secret in &mut secrets {
            crate::custody::zeroize_bytes(secret);
        }
        if !verified {
            return Err(EvidencePersistenceError::MetadataAttestationMismatch);
        }
        Ok(())
    }

    /// Re-verify a stored signature under the authority its entry records: the trusted signer
    /// established for the actor, or the workload verifying key stored in the entry.
    fn verify_entry_signature(
        &self,
        admitted: &AdmittedUnder,
        tenant_id: &TenantId,
        actor_handle: &MembershipHandle,
        content_bytes: &[u8],
        signature_hex: &str,
        declared_signature_sha256: &str,
    ) -> Result<(), EvidencePersistenceError> {
        match admitted {
            AdmittedUnder::TrustedActor => self.verify_signer_signature(
                tenant_id,
                actor_handle,
                content_bytes,
                signature_hex,
                declared_signature_sha256,
            ),
            AdmittedUnder::WorkloadClient {
                verifying_key_hex, ..
            } => {
                let signature_bytes =
                    require_signature_binding(signature_hex, declared_signature_sha256)?;
                let key = decode_verifying_key_hex(verifying_key_hex)
                    .ok_or(EvidencePersistenceError::InvalidVerifyingKey)?;
                verify_strict(&key, content_bytes, &signature_bytes)
            }
        }
    }

    /// Authenticate one submission under `signer`. A workload key verifies only inside its own
    /// tenant and, when the signed content names one, its own application, and only at the
    /// client's current key epoch.
    #[allow(clippy::too_many_arguments)]
    fn verify_submission_signature(
        &self,
        signer: &EvidenceSigner,
        tenant_id: &TenantId,
        application_id: Option<&ApplicationId>,
        actor_handle: &MembershipHandle,
        key_epoch: u64,
        content_bytes: &[u8],
        signature_hex: &str,
        declared_signature_sha256: &str,
    ) -> Result<(), EvidencePersistenceError> {
        let key = match signer {
            EvidenceSigner::TrustedActor => {
                return self.verify_signer_signature(
                    tenant_id,
                    actor_handle,
                    content_bytes,
                    signature_hex,
                    declared_signature_sha256,
                );
            }
            EvidenceSigner::WorkloadClient(key) => key,
        };
        let signature_bytes = require_signature_binding(signature_hex, declared_signature_sha256)?;
        if &key.tenant_id != tenant_id
            || application_id.is_some_and(|application| application != &key.application_id)
        {
            return Err(EvidencePersistenceError::SignerScopeRefused);
        }
        if key_epoch != key.key_epoch {
            return Err(EvidencePersistenceError::KeyEpochMismatch);
        }
        verify_strict(&key.verifying_key, content_bytes, &signature_bytes)
    }
}

/// Strict lowercase hex of one 32-byte verifying key.
fn decode_verifying_key_hex(value: &str) -> Option<[u8; 32]> {
    let bytes = hex::decode(value).ok()?;
    let key: [u8; 32] = bytes.try_into().ok()?;
    (hex::encode(key) == value).then_some(key)
}

/// Decode a presented signature and require that it hashes to the wire's declared digest.
fn require_signature_binding(
    signature_hex: &str,
    declared_signature_sha256: &str,
) -> Result<[u8; 64], EvidencePersistenceError> {
    let signature_bytes = decode_signature_hex(signature_hex)
        .ok_or(EvidencePersistenceError::InvalidSignatureEncoding)?;
    if sha256_hex(&signature_bytes) != declared_signature_sha256 {
        return Err(EvidencePersistenceError::SignatureDigestMismatch);
    }
    Ok(signature_bytes)
}

/// Strict lowercase hex decoding of one ed25519 signature: exactly 128 characters, no
/// uppercase, no separators, no odd length. Anything else is refused, never repaired.
fn decode_signature_hex(value: &str) -> Option<[u8; 64]> {
    if value.len() != 128
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return None;
    }
    let bytes = value.as_bytes();
    let mut out = [0u8; 64];
    for (index, slot) in out.iter_mut().enumerate() {
        let high = hex_nibble(bytes[index * 2])?;
        let low = hex_nibble(bytes[index * 2 + 1])?;
        *slot = (high << 4) | low;
    }
    Some(out)
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

// --------------------------------------------------------------------------
// Store coordinates and the durable wire trait
// --------------------------------------------------------------------------

/// The store-side record kind for one evidence record reference. These are the Phase 2 schema
/// families without the version suffix: the persisted entry carries the exact schema.
pub fn record_kind_of(record: &EvidenceRecordRef) -> &'static str {
    match record {
        EvidenceRecordRef::Event(_) => "typed-interaction-event",
        EvidenceRecordRef::Assessment(_) => "assessment",
        EvidenceRecordRef::Outcome(_) => "outcome",
        EvidenceRecordRef::Resolution(_) => "resolution",
        EvidenceRecordRef::BoundaryAction(_) => "boundary-action",
        EvidenceRecordRef::SafetyReport(_) => "safety-report",
        EvidenceRecordRef::PortableClaim(_) => "portable-claim",
    }
}

fn record_id_of(record: &EvidenceRecordRef) -> String {
    match record {
        EvidenceRecordRef::Event(id) => id.as_str().to_owned(),
        EvidenceRecordRef::Assessment(id) => id.as_str().to_owned(),
        EvidenceRecordRef::Outcome(id) => id.as_str().to_owned(),
        EvidenceRecordRef::Resolution(id) => id.as_str().to_owned(),
        EvidenceRecordRef::BoundaryAction(id) => id.as_str().to_owned(),
        EvidenceRecordRef::SafetyReport(id) => id.as_str().to_owned(),
        EvidenceRecordRef::PortableClaim(id) => id.as_str().to_owned(),
    }
}

/// The stored records one record's admission reads from the ledger: a resolution grounds itself
/// in its assessment and outcome. Every other kind reads none.
fn referenced_records(record: &PersistedRecord) -> Vec<EvidenceRecordRef> {
    match record {
        PersistedRecord::Resolution { wire } => vec![
            EvidenceRecordRef::Assessment(wire.content.assessment_id.clone()),
            EvidenceRecordRef::Outcome(wire.content.outcome_id.clone()),
        ],
        PersistedRecord::Event { .. }
        | PersistedRecord::Assessment { .. }
        | PersistedRecord::Outcome { .. }
        | PersistedRecord::BoundaryAction { .. }
        | PersistedRecord::SafetyReport { .. }
        | PersistedRecord::PortableClaim { .. } => Vec::new(),
    }
}

/// One Phase 2 wire shape the durable ledger can persist. The trait adds no admission rules of
/// its own: [`EvidenceWire::admit_into`] delegates to the exact Phase 2 ledger method for the
/// kind, so durability can never widen what admission accepts.
pub trait EvidenceWire: Clone + Sized {
    /// The store-side record kind.
    const RECORD_KIND: &'static str;

    fn envelope(&self) -> &EvidenceEnvelope;
    fn signature_sha256(&self) -> &str;
    fn content_digest(&self) -> &str;
    fn record_ref(&self) -> EvidenceRecordRef;
    fn upstream_fact(&self) -> Option<UpstreamFactId>;

    /// The canonical bytes the signature covers: the serde serialization of `content`, the
    /// same bytes the Phase 2 content digest binds.
    fn content_bytes(&self) -> Result<Vec<u8>, EvidencePersistenceError>;

    fn into_persisted(self) -> PersistedRecord;

    fn admit_into(
        view: &mut UnifiedEvidenceLedger,
        wire: Self,
        now: u64,
        authority: SubmissionAuthority,
    ) -> Result<DeliveryOutcome, EvidenceContractError>;
}

macro_rules! durable_evidence_wire {
    ($wire:ty, $kind:literal, $variant:ident, $id_field:ident, $has_upstream:ident, $admit:expr) => {
        impl EvidenceWire for $wire {
            const RECORD_KIND: &'static str = $kind;

            fn envelope(&self) -> &EvidenceEnvelope {
                &self.content.envelope
            }

            fn signature_sha256(&self) -> &str {
                &self.signature_sha256
            }

            fn content_digest(&self) -> &str {
                &self.content_digest
            }

            fn record_ref(&self) -> EvidenceRecordRef {
                EvidenceRecordRef::$variant(self.content.$id_field.clone())
            }

            fn upstream_fact(&self) -> Option<UpstreamFactId> {
                durable_evidence_wire!(@upstream self, $has_upstream)
            }

            fn content_bytes(&self) -> Result<Vec<u8>, EvidencePersistenceError> {
                serde_json::to_vec(&self.content)
                    .map_err(|error| EvidencePersistenceError::Serialization(error.to_string()))
            }

            fn into_persisted(self) -> PersistedRecord {
                PersistedRecord::$variant { wire: self }
            }

            fn admit_into(
                view: &mut UnifiedEvidenceLedger,
                wire: Self,
                now: u64,
                authority: SubmissionAuthority,
            ) -> Result<DeliveryOutcome, EvidenceContractError> {
                $admit(view, wire, now, authority)
            }
        }
    };
    // `self` is written here at the definition site so it resolves to the method receiver;
    // passing it from an invocation site would resolve to the module instead.
    (@upstream $self:ident, upstream) => {
        Some($self.content.upstream_fact.clone())
    };
    (@upstream $self:ident, none) => {
        None
    };
}

durable_evidence_wire!(
    TypedInteractionEventWire,
    "typed-interaction-event",
    Event,
    event_id,
    upstream,
    |view: &mut UnifiedEvidenceLedger, wire, now, _| view.deliver_event(wire, now)
);
durable_evidence_wire!(
    AssessmentWire,
    "assessment",
    Assessment,
    assessment_id,
    upstream,
    |view: &mut UnifiedEvidenceLedger, wire, now, _| view.deliver_assessment(wire, now)
);
durable_evidence_wire!(
    OutcomeWire,
    "outcome",
    Outcome,
    outcome_id,
    upstream,
    |view: &mut UnifiedEvidenceLedger, wire, now, _| view.admit_outcome(wire, now)
);
durable_evidence_wire!(
    ResolutionWire,
    "resolution",
    Resolution,
    resolution_id,
    none,
    |view: &mut UnifiedEvidenceLedger, wire, now, authority| view
        .resolve_under(wire, now, authority)
        .map(|_| DeliveryOutcome::Accepted)
);
durable_evidence_wire!(
    BoundaryActionWire,
    "boundary-action",
    BoundaryAction,
    boundary_action_id,
    none,
    |view: &mut UnifiedEvidenceLedger, wire, now, _| view.admit_boundary_action(wire, now)
);
durable_evidence_wire!(
    SafetyReportWire,
    "safety-report",
    SafetyReport,
    safety_report_id,
    none,
    |view: &mut UnifiedEvidenceLedger, wire, now, _| view.admit_safety_report(wire, now)
);
durable_evidence_wire!(
    PortableClaimWire,
    "portable-claim",
    PortableClaim,
    portable_claim_id,
    none,
    |view: &mut UnifiedEvidenceLedger, wire, now, _| view.admit_portable_claim(wire, now)
);

/// The stored form of one admitted record: the exact Phase 2 wire plus the Phase 3 field
/// classes. Tagged by kind so a rebuild dispatches to the right admission method.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum PersistedRecord {
    Event { wire: TypedInteractionEventWire },
    Assessment { wire: AssessmentWire },
    Outcome { wire: OutcomeWire },
    Resolution { wire: ResolutionWire },
    BoundaryAction { wire: BoundaryActionWire },
    SafetyReport { wire: SafetyReportWire },
    PortableClaim { wire: PortableClaimWire },
}

impl PersistedRecord {
    pub(crate) fn record_ref(&self) -> EvidenceRecordRef {
        match self {
            Self::Event { wire } => wire.record_ref(),
            Self::Assessment { wire } => wire.record_ref(),
            Self::Outcome { wire } => wire.record_ref(),
            Self::Resolution { wire } => wire.record_ref(),
            Self::BoundaryAction { wire } => wire.record_ref(),
            Self::SafetyReport { wire } => wire.record_ref(),
            Self::PortableClaim { wire } => wire.record_ref(),
        }
    }

    /// The record's authority envelope. Crate-private so the Phase 4 derivation engine can
    /// partition a served cut by application without exposing envelope internals further.
    pub(crate) fn envelope(&self) -> &EvidenceEnvelope {
        match self {
            Self::Event { wire } => wire.envelope(),
            Self::Assessment { wire } => wire.envelope(),
            Self::Outcome { wire } => wire.envelope(),
            Self::Resolution { wire } => wire.envelope(),
            Self::BoundaryAction { wire } => wire.envelope(),
            Self::SafetyReport { wire } => wire.envelope(),
            Self::PortableClaim { wire } => wire.envelope(),
        }
    }

    pub(crate) fn content_digest(&self) -> &str {
        match self {
            Self::Event { wire } => wire.content_digest(),
            Self::Assessment { wire } => wire.content_digest(),
            Self::Outcome { wire } => wire.content_digest(),
            Self::Resolution { wire } => wire.content_digest(),
            Self::BoundaryAction { wire } => wire.content_digest(),
            Self::SafetyReport { wire } => wire.content_digest(),
            Self::PortableClaim { wire } => wire.content_digest(),
        }
    }

    fn upstream_fact(&self) -> Option<UpstreamFactId> {
        match self {
            Self::Event { wire } => wire.upstream_fact(),
            Self::Assessment { wire } => wire.upstream_fact(),
            Self::Outcome { wire } => wire.upstream_fact(),
            Self::Resolution { wire } => wire.upstream_fact(),
            Self::BoundaryAction { wire } => wire.upstream_fact(),
            Self::SafetyReport { wire } => wire.upstream_fact(),
            Self::PortableClaim { wire } => wire.upstream_fact(),
        }
    }

    /// The static store-side record kind, for the governed-bound `artifact` label. Dispatches to
    /// the wire's [`EvidenceWire::RECORD_KIND`] so it can never drift from the admission path.
    fn record_kind_static(&self) -> &'static str {
        match self {
            Self::Event { .. } => <TypedInteractionEventWire as EvidenceWire>::RECORD_KIND,
            Self::Assessment { .. } => <AssessmentWire as EvidenceWire>::RECORD_KIND,
            Self::Outcome { .. } => <OutcomeWire as EvidenceWire>::RECORD_KIND,
            Self::Resolution { .. } => <ResolutionWire as EvidenceWire>::RECORD_KIND,
            Self::BoundaryAction { .. } => <BoundaryActionWire as EvidenceWire>::RECORD_KIND,
            Self::SafetyReport { .. } => <SafetyReportWire as EvidenceWire>::RECORD_KIND,
            Self::PortableClaim { .. } => <PortableClaimWire as EvidenceWire>::RECORD_KIND,
        }
    }

    /// The declared signature digest of the wrapped wire.
    fn signature_sha256(&self) -> &str {
        match self {
            Self::Event { wire } => wire.signature_sha256(),
            Self::Assessment { wire } => wire.signature_sha256(),
            Self::Outcome { wire } => wire.signature_sha256(),
            Self::Resolution { wire } => wire.signature_sha256(),
            Self::BoundaryAction { wire } => wire.signature_sha256(),
            Self::SafetyReport { wire } => wire.signature_sha256(),
            Self::PortableClaim { wire } => wire.signature_sha256(),
        }
    }

    /// The canonical content bytes the stored signature covers, for re-verification on rebuild.
    fn content_bytes(&self) -> Result<Vec<u8>, EvidencePersistenceError> {
        match self {
            Self::Event { wire } => wire.content_bytes(),
            Self::Assessment { wire } => wire.content_bytes(),
            Self::Outcome { wire } => wire.content_bytes(),
            Self::Resolution { wire } => wire.content_bytes(),
            Self::BoundaryAction { wire } => wire.content_bytes(),
            Self::SafetyReport { wire } => wire.content_bytes(),
            Self::PortableClaim { wire } => wire.content_bytes(),
        }
    }

    /// Every membership handle this record names: the actor, then the others (subject,
    /// boundary target, corroboration sources).
    pub(crate) fn named_handles(&self) -> (&MembershipHandle, Vec<&MembershipHandle>) {
        let others = match self {
            Self::Event { wire } => vec![&wire.content.subject_handle],
            Self::Assessment { wire } => vec![&wire.content.subject_handle],
            Self::Outcome { wire } => vec![&wire.content.subject_handle],
            Self::Resolution { .. } => Vec::new(),
            Self::BoundaryAction { wire } => vec![&wire.content.target_handle],
            Self::SafetyReport { wire } => std::iter::once(&wire.content.subject_handle)
                .chain(
                    wire.content
                        .corroborations
                        .iter()
                        .map(|corroboration| &corroboration.source_handle),
                )
                .collect(),
            Self::PortableClaim { wire } => vec![&wire.content.subject_handle],
        };
        (&self.envelope().actor_handle, others)
    }

    /// Apply one record into a view through the exact Phase 2 admission path for its kind at
    /// instant `now`, under the authority it is (or was) submitted under. Admission and
    /// rebuild both come here, so a rebuild accepts exactly what admission accepted.
    fn admit_into(
        &self,
        view: &mut UnifiedEvidenceLedger,
        now: u64,
        authority: SubmissionAuthority,
    ) -> Result<DeliveryOutcome, EvidenceContractError> {
        let envelope = self.envelope();
        let (actor, others) = self.named_handles();
        require_platform_handle_placement(
            &envelope.tenant_id,
            &envelope.application_id,
            actor,
            &others,
            authority,
        )?;
        let outcome = match self.clone() {
            Self::Event { wire } => {
                <TypedInteractionEventWire as EvidenceWire>::admit_into(view, wire, now, authority)
            }
            Self::Assessment { wire } => {
                <AssessmentWire as EvidenceWire>::admit_into(view, wire, now, authority)
            }
            Self::Outcome { wire } => {
                <OutcomeWire as EvidenceWire>::admit_into(view, wire, now, authority)
            }
            Self::Resolution { wire } => {
                <ResolutionWire as EvidenceWire>::admit_into(view, wire, now, authority)
            }
            Self::BoundaryAction { wire } => {
                <BoundaryActionWire as EvidenceWire>::admit_into(view, wire, now, authority)
            }
            Self::SafetyReport { wire } => {
                <SafetyReportWire as EvidenceWire>::admit_into(view, wire, now, authority)
            }
            Self::PortableClaim { wire } => {
                <PortableClaimWire as EvidenceWire>::admit_into(view, wire, now, authority)
            }
        }?;
        if outcome == DeliveryOutcome::Accepted && authority == SubmissionAuthority::Workload {
            view.set_submitter(&self.record_ref(), envelope.application_id.clone());
        }
        Ok(outcome)
    }

    /// Resolutions are the only records grounded in other records, so within one ingestion
    /// second they replay last. The ordering is total: ingestion time, then this rank, then
    /// kind and identifier.
    fn replay_rank(&self) -> u8 {
        match self {
            Self::Resolution { .. } => 1,
            _ => 0,
        }
    }
}

/// One durable evidence record as stored: the ledger-stamped ingestion time (never caller
/// supplied, always distinct from `occurred_at`), the authenticated signature, the Section 6
/// field classes, the exact Phase 2 wire, and a keyed attestation MAC over those service-stamped
/// fields so a storage tamper of still-valid metadata cannot pass rebuild.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PersistedEvidenceEntry {
    schema_version: String,
    admitted_under: AdmittedUnder,
    ingested_at_unix_seconds: u64,
    signature_hex: String,
    provenance: EvidenceProvenance,
    authority: RecordAuthorityDeclaration,
    protected_references: Vec<ProtectedContentReference>,
    retention: RetentionPolicy,
    record: PersistedRecord,
    attestation_mac: String,
}

/// Read-only durable input for the Phase 4 derivation module. It deliberately carries only
/// authenticated, available records and their admitted field classes; it is not a second ledger
/// and exposes no mutation or persistence path.
#[derive(Clone, Debug)]
pub(crate) struct DerivationLedgerRecord {
    pub(crate) ingested_at_unix_seconds: u64,
    pub(crate) provenance: EvidenceProvenance,
    pub(crate) authority: RecordAuthorityDeclaration,
    pub(crate) protected_references: Vec<ProtectedContentReference>,
    pub(crate) record: PersistedRecord,
    pub(crate) status: LifecycleStatus,
}

/// One authenticated, journal-stable read-only derivation cut across a tenant's evidence
/// stream: the non-erased derivation records, the continuity roster, and the governor-signed
/// state manifest sealed at the same cut.
#[derive(Clone, Debug)]
pub(crate) struct AuthenticatedDerivationCut {
    pub(crate) tenant_id: TenantId,
    pub(crate) tenant_evidence_revision: u64,
    pub(crate) records: Vec<DerivationLedgerRecord>,
    pub(crate) roster: Option<CanonicalContinuityRosterWire>,
    pub(crate) manifest_digest: String,
}

/// Default maximum number of tenant derivation cuts retained in [`DerivationCutCache`].
pub(crate) const DEFAULT_MAX_CACHED_DERIVATION_CUTS: usize = 256;

struct CachedDerivationCut {
    cut: Arc<AuthenticatedDerivationCut>,
    last_used: u64,
}

struct DerivationCutCacheState {
    entries: BTreeMap<TenantId, CachedDerivationCut>,
    tick: u64,
    max_tenants: usize,
}

impl DerivationCutCacheState {
    fn new(max_tenants: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            tick: 0,
            max_tenants: max_tenants.max(1),
        }
    }

    fn get_at_head(
        &mut self,
        tenant_id: &TenantId,
        head: u64,
    ) -> Option<Arc<AuthenticatedDerivationCut>> {
        self.tick = self.tick.saturating_add(1);
        let tick = self.tick;
        let entry = self.entries.get_mut(tenant_id)?;
        if entry.cut.tenant_evidence_revision == head {
            entry.last_used = tick;
            Some(Arc::clone(&entry.cut))
        } else {
            None
        }
    }

    fn insert(&mut self, tenant_id: TenantId, cut: Arc<AuthenticatedDerivationCut>) {
        self.tick = self.tick.saturating_add(1);
        let tick = self.tick;
        match self.entries.get_mut(&tenant_id) {
            Some(existing) => {
                if existing.cut.tenant_evidence_revision <= cut.tenant_evidence_revision {
                    existing.cut = cut;
                }
                existing.last_used = tick;
            }
            None => {
                self.entries.insert(
                    tenant_id.clone(),
                    CachedDerivationCut {
                        cut,
                        last_used: tick,
                    },
                );
                while self.entries.len() > self.max_tenants {
                    let victim = self
                        .entries
                        .iter()
                        .filter(|(id, _)| *id != &tenant_id)
                        .min_by_key(|(_, entry)| entry.last_used)
                        .map(|(id, _)| id.clone());
                    let Some(victim) = victim else {
                        break;
                    };
                    self.entries.remove(&victim);
                }
            }
        }
    }
}

type CutSingleFlightMap = BTreeMap<(TenantId, u64), Arc<tokio::sync::Mutex<()>>>;

#[derive(Clone)]
pub(crate) struct DerivationCutCache {
    state: Arc<std::sync::Mutex<DerivationCutCacheState>>,
    single_flight: Arc<std::sync::Mutex<CutSingleFlightMap>>,
}

impl Default for DerivationCutCache {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_MAX_CACHED_DERIVATION_CUTS)
    }
}

impl DerivationCutCache {
    pub(crate) fn with_capacity(max_tenants: usize) -> Self {
        Self {
            state: Arc::new(std::sync::Mutex::new(DerivationCutCacheState::new(
                max_tenants,
            ))),
            single_flight: Arc::new(std::sync::Mutex::new(BTreeMap::new())),
        }
    }

    fn single_flight_gate(
        &self,
        tenant_id: &TenantId,
        head: u64,
    ) -> Result<Arc<tokio::sync::Mutex<()>>, EvidencePersistenceError> {
        let mut gates = self
            .single_flight
            .lock()
            .map_err(|_| corrupt("derivation cut single-flight lock poisoned".to_owned()))?;
        let key = (tenant_id.clone(), head);
        let gate = Arc::clone(gates.entry(key.clone()).or_default());
        // Bound the gate map by pruning idle gates when it grows past twice the cache cap.
        let max_gates = self
            .state
            .lock()
            .map(|state| state.max_tenants.saturating_mul(2).max(16))
            .unwrap_or(DEFAULT_MAX_CACHED_DERIVATION_CUTS * 2);
        if gates.len() > max_gates {
            gates.retain(|k, entry| k == &key || Arc::strong_count(entry) > 1);
        }
        Ok(gate)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn cached_tenant_count(&self) -> usize {
        self.state
            .lock()
            .map(|state| state.entries.len())
            .unwrap_or(0)
    }
}

/// One durable lifecycle transition as stored. Retention/erasure disposition is a record-level
/// concept carried by [`PersistedEvidenceEntry`] and the tombstone; a transition does not carry
/// its own copy, so there is no unread duplicate to drift out of agreement. The expected
/// lifecycle revision is the compare-and-swap fence applied atomically with this row.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PersistedTransitionEntry {
    schema_version: String,
    admitted_under: AdmittedUnder,
    /// The target record's application: the scope of this transition's delivery identity.
    application_id: ApplicationId,
    ingested_at_unix_seconds: u64,
    signature_hex: String,
    provenance: EvidenceProvenance,
    expected_lifecycle_revision: u64,
    resulting_lifecycle_revision: u64,
    wire: EvidenceLifecycleTransitionWire,
    attestation_mac: String,
}

/// The minimal non-reconstructing tombstone erasure leaves behind. It preserves identity
/// (record reference, tenant, application, actor handle, admission authority), lifecycle
/// coordinates (ingestion and expiry), the
/// original content digest and upstream dependency for invalidation safety and rebuild — and
/// deliberately nothing from which the erased content could be reconstructed.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct EvidenceTombstone {
    schema_version: String,
    record: EvidenceRecordRef,
    content_digest: String,
    tenant_id: TenantId,
    application_id: ApplicationId,
    actor_handle: MembershipHandle,
    admitted_under: AdmittedUnder,
    expires_at: u64,
    ingested_at_unix_seconds: u64,
    upstream_fact: Option<UpstreamFactId>,
    retention: RetentionDisposition,
    attestation_mac: String,
}

/// One authenticated evidence submission. The signature covers the canonical `wire.content`
/// bytes and must hash to the wire's declared `signature_sha256`; ingestion time is not a
/// caller-supplied field anywhere in this shape.
#[derive(Clone, Debug)]
pub struct EvidenceSubmission<W> {
    pub wire: W,
    pub signature_hex: String,
    pub provenance: EvidenceProvenance,
    pub authority: RecordAuthorityDeclaration,
    pub protected_references: Vec<ProtectedContentReference>,
    pub retention: RetentionPolicy,
}

/// One authenticated lifecycle transition submission. Retention/erasure disposition is a
/// record-level concept carried by the record entry and the tombstone, so a transition carries
/// no retention copy of its own — there is no unread duplicate to drift out of agreement.
#[derive(Clone, Debug)]
pub struct TransitionSubmission {
    pub wire: EvidenceLifecycleTransitionWire,
    pub signature_hex: String,
    pub provenance: EvidenceProvenance,
}

/// Gate the Phase 3 field classes of a submission. Ordering is fixed: the anti-circularity
/// refusal comes first, then the governed bounds, then ledger grounding.
fn gate_field_classes(
    view: &UnifiedEvidenceLedger,
    provenance: &EvidenceProvenance,
    authority: &RecordAuthorityDeclaration,
    protected_references: &[ProtectedContentReference],
    own_upstream_fact: Option<&UpstreamFactId>,
    artifact: &'static str,
) -> Result<(), EvidencePersistenceError> {
    if provenance.channel == ProvenanceChannel::PropagatedOrInferred {
        return Err(EvidencePersistenceError::PropagatedProvenanceRefused);
    }
    if authority.purposes.is_empty() {
        return Err(EvidencePersistenceError::CollectionBound {
            artifact,
            field: "purposes",
        });
    }
    if authority.purposes.len() > MAX_AUTHORITY_PURPOSES {
        return Err(EvidencePersistenceError::CollectionBound {
            artifact,
            field: "purposes",
        });
    }
    if authority.conflicts.len() > MAX_AUTHORITY_CONFLICTS {
        return Err(EvidencePersistenceError::CollectionBound {
            artifact,
            field: "conflicts",
        });
    }
    if !authority.purposes.is_disjoint(&authority.conflicts) {
        return Err(EvidencePersistenceError::AuthorityPurposeConflict);
    }
    if authority.independence_dependencies.len() > MAX_INDEPENDENCE_DEPENDENCIES {
        return Err(EvidencePersistenceError::CollectionBound {
            artifact,
            field: "independence_dependencies",
        });
    }
    // Grounding: a declared independence dependency must be the record's own upstream fact or
    // a dependency the ledger already knows. A fabricated dependency is refused, not believed.
    for dependency in &authority.independence_dependencies {
        let grounded =
            own_upstream_fact == Some(dependency) || view.contains_dependency(dependency);
        if !grounded {
            return Err(EvidencePersistenceError::UnknownAuthorityDependency);
        }
    }
    if protected_references.len() > MAX_PROTECTED_REFERENCES {
        return Err(EvidencePersistenceError::CollectionBound {
            artifact,
            field: "protected_references",
        });
    }
    for reference in protected_references {
        require_digest(&reference.content_sha256)?;
    }
    Ok(())
}

/// A workload's evidence is what its platform declares, never a direct observation of RataHQ's.
fn require_workload_channel(
    signer: &EvidenceSigner,
    provenance: &EvidenceProvenance,
) -> Result<(), EvidencePersistenceError> {
    match signer {
        EvidenceSigner::WorkloadClient(_)
            if provenance.channel != ProvenanceChannel::ConsumerDeclaration =>
        {
            Err(EvidencePersistenceError::WorkloadChannelRefused)
        }
        _ => Ok(()),
    }
}

/// Gate the provenance of a transition submission: the same anti-circularity refusal, without
/// the record-only authority and reference classes.
fn gate_transition_provenance(
    provenance: &EvidenceProvenance,
) -> Result<(), EvidencePersistenceError> {
    if provenance.channel == ProvenanceChannel::PropagatedOrInferred {
        return Err(EvidencePersistenceError::PropagatedProvenanceRefused);
    }
    Ok(())
}

fn serialization_error(error: serde_json::Error) -> EvidencePersistenceError {
    EvidencePersistenceError::Serialization(error.to_string())
}

fn corrupt(reason: String) -> EvidencePersistenceError {
    EvidencePersistenceError::CorruptLedger { reason }
}

/// The bytes a lifecycle transition's signature covers: the serde bytes of its `content`, the
/// same bytes its content digest binds — the transition counterpart of
/// [`EvidenceWire::content_bytes`].
fn transition_content_bytes(
    wire: &EvidenceLifecycleTransitionWire,
) -> Result<Vec<u8>, EvidencePersistenceError> {
    serde_json::to_vec(&wire.content).map_err(serialization_error)
}

fn entry_attestation_bytes(
    entry: &PersistedEvidenceEntry,
) -> Result<Vec<u8>, EvidencePersistenceError> {
    let mut bound = entry.clone();
    bound.attestation_mac.clear();
    serde_json::to_vec(&bound).map_err(serialization_error)
}

fn transition_attestation_bytes(
    entry: &PersistedTransitionEntry,
) -> Result<Vec<u8>, EvidencePersistenceError> {
    let mut bound = entry.clone();
    bound.attestation_mac.clear();
    serde_json::to_vec(&bound).map_err(serialization_error)
}

fn tombstone_attestation_bytes(
    tombstone: &EvidenceTombstone,
) -> Result<Vec<u8>, EvidencePersistenceError> {
    let mut bound = tombstone.clone();
    bound.attestation_mac.clear();
    serde_json::to_vec(&bound).map_err(serialization_error)
}

fn authenticate_tombstone(
    keys: &EvidenceKeyRegistry,
    tombstone: &EvidenceTombstone,
) -> Result<(), EvidencePersistenceError> {
    let bytes = tombstone_attestation_bytes(tombstone)?;
    keys.verify_entry_mac(
        &tombstone.admitted_under,
        &tombstone.tenant_id,
        &tombstone.actor_handle,
        &bytes,
        &tombstone.attestation_mac,
    )
    .map_err(|error| {
        corrupt(format!(
            "stored tombstone fails metadata attestation: {error}"
        ))
    })?;
    if tombstone
        .admitted_under
        .workload_application()
        .is_some_and(|application| application != &tombstone.application_id)
    {
        return Err(corrupt(
            "stored tombstone names a workload of another application".to_owned(),
        ));
    }
    Ok(())
}

/// Authenticate one available entry: the service MAC in the domain the entry's recorded
/// authority names, then the Ed25519 signature under that authority's key. A workload entry
/// must also belong to its envelope's application and carry the declared channel.
fn authenticate_available_entry(
    keys: &EvidenceKeyRegistry,
    row: &ratahq_store::StoredEvidenceRecord,
    entry: &PersistedEvidenceEntry,
) -> Result<(), EvidencePersistenceError> {
    let envelope = entry.record.envelope();
    let refused = |what: &str, error: &dyn fmt::Display| {
        corrupt(format!(
            "stored evidence record {}/{} fails {what}: {error}",
            row.record_kind, row.record_id
        ))
    };
    let content_bytes = entry
        .record
        .content_bytes()
        .map_err(|error| refused("content re-derivation", &error))?;
    keys.verify_entry_signature(
        &entry.admitted_under,
        &envelope.tenant_id,
        &envelope.actor_handle,
        &content_bytes,
        &entry.signature_hex,
        entry.record.signature_sha256(),
    )
    .map_err(|error| refused("signature re-verification", &error))?;
    let attestation_bytes = entry_attestation_bytes(entry)?;
    keys.verify_entry_mac(
        &entry.admitted_under,
        &envelope.tenant_id,
        &envelope.actor_handle,
        &attestation_bytes,
        &entry.attestation_mac,
    )
    .map_err(|error| refused("metadata attestation", &error))?;
    if let Some(application) = entry.admitted_under.workload_application() {
        if application != &envelope.application_id {
            return Err(refused(
                "its authority",
                &"a workload entry names another application than its envelope",
            ));
        }
        if entry.provenance.channel != ProvenanceChannel::ConsumerDeclaration {
            return Err(refused(
                "its authority",
                &EvidencePersistenceError::WorkloadChannelRefused,
            ));
        }
    }
    Ok(())
}

async fn authenticate_record_coordinates<S: EvidenceV2Store>(
    store: &S,
    row: &ratahq_store::StoredEvidenceRecord,
    entry: &PersistedEvidenceEntry,
) -> Result<(), EvidencePersistenceError> {
    let reference = entry.record.record_ref();
    let envelope = entry.record.envelope();
    if record_kind_of(&reference) != row.record_kind
        || record_id_of(&reference) != row.record_id
        || store_delivery_key(&DeliveryIdentity::of_envelope(envelope)) != row.delivery
        || store.get_evidence_delivery(&row.delivery).await?.as_deref()
            != Some(row.record_sha256.as_str())
    {
        return Err(corrupt(format!(
            "stored evidence record {}/{} has unauthenticated identity or delivery coordinates",
            row.record_kind, row.record_id
        )));
    }
    Ok(())
}

fn authenticate_transition_entry(
    keys: &EvidenceKeyRegistry,
    row: &ratahq_store::StoredEvidenceTransition,
    entry: &PersistedTransitionEntry,
) -> Result<(), EvidencePersistenceError> {
    let refused = |what: &str, error: &dyn fmt::Display| {
        corrupt(format!(
            "stored transition {} fails {what}: {error}",
            row.transition_id
        ))
    };
    gate_transition_provenance(&entry.provenance)
        .map_err(|error| refused("provenance re-gating", &error))?;
    let tenant_id = TenantId::new(row.delivery.tenant_id.clone())
        .map_err(|error| refused("its tenant", &error))?;
    let content_bytes = transition_content_bytes(&entry.wire)?;
    keys.verify_entry_signature(
        &entry.admitted_under,
        &tenant_id,
        &entry.wire.content.actor_handle,
        &content_bytes,
        &entry.signature_hex,
        &entry.wire.signature_sha256,
    )
    .map_err(|error| refused("signature re-verification", &error))?;
    let attestation_bytes = transition_attestation_bytes(entry)?;
    keys.verify_entry_mac(
        &entry.admitted_under,
        &tenant_id,
        &entry.wire.content.actor_handle,
        &attestation_bytes,
        &entry.attestation_mac,
    )
    .map_err(|error| refused("metadata attestation", &error))?;
    if let Some(application) = entry.admitted_under.workload_application() {
        if application != &entry.application_id {
            return Err(refused(
                "its authority",
                &"a workload transition names another application than its target",
            ));
        }
        if entry.provenance.channel != ProvenanceChannel::ConsumerDeclaration {
            return Err(refused(
                "its authority",
                &EvidencePersistenceError::WorkloadChannelRefused,
            ));
        }
    }
    Ok(())
}

async fn authenticate_transition_coordinates<S: EvidenceV2Store>(
    store: &S,
    row: &ratahq_store::StoredEvidenceTransition,
    entry: &PersistedTransitionEntry,
) -> Result<(), EvidencePersistenceError> {
    if entry.wire.content.transition_id.as_str() != row.transition_id
        || record_kind_of(&entry.wire.content.target) != row.target_kind
        || record_id_of(&entry.wire.content.target) != row.target_id
        || transition_delivery_key(&row.delivery.tenant_id, entry) != row.delivery
        || store.get_evidence_delivery(&row.delivery).await?.as_deref()
            != Some(row.transition_sha256.as_str())
    {
        return Err(corrupt(format!(
            "stored transition {} has unauthenticated identity, target, or delivery coordinates",
            row.transition_id
        )));
    }
    Ok(())
}

fn authenticate_transition_coordinates_in_map(
    deliveries: &BTreeMap<EvidenceDeliveryKey, String>,
    row: &ratahq_store::StoredEvidenceTransition,
    entry: &PersistedTransitionEntry,
) -> Result<(), EvidencePersistenceError> {
    if entry.wire.content.transition_id.as_str() != row.transition_id
        || record_kind_of(&entry.wire.content.target) != row.target_kind
        || record_id_of(&entry.wire.content.target) != row.target_id
        || transition_delivery_key(&row.delivery.tenant_id, entry) != row.delivery
        || deliveries.get(&row.delivery).map(String::as_str) != Some(row.transition_sha256.as_str())
    {
        return Err(corrupt(format!(
            "stored transition {} has unauthenticated identity, target, or delivery coordinates",
            row.transition_id
        )));
    }
    Ok(())
}

// --------------------------------------------------------------------------
// The ledger clock
// --------------------------------------------------------------------------

/// The ingestion-time source for a [`DurableEvidenceLedger`]. Ingestion time is ledger-stamped
/// and never caller supplied, so the ledger reads it from exactly one injected clock rather than
/// accepting a `now` argument. Injecting the clock keeps the stamp authoritative while letting a
/// test drive a deterministic instant; production wires [`system_evidence_clock`].
pub type EvidenceClock = Arc<dyn Fn() -> u64 + Send + Sync>;

/// The production clock: whole seconds since the Unix epoch, read at the instant the ledger
/// stamps a submission. A clock before the Unix epoch yields the `0` sentinel, which
/// [`DurableEvidenceLedger`] refuses fail-closed (`IngestionTimeRegressed`) rather than stamping
/// epoch zero as a valid ingestion time (R5 C23).
pub fn system_evidence_clock() -> EvidenceClock {
    Arc::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0)
    })
}

// --------------------------------------------------------------------------
// The durable evidence ledger
// --------------------------------------------------------------------------

/// The Phase 3 authoritative evidence/lifecycle boundary: the Phase 2 admission view plus
/// write-ahead durable persistence through the existing [`ratahq_store::Store`] contract, signature
/// authentication through a governed [`EvidenceKeyRegistry`], and fail-closed rebuild.
///
/// The ledger's tenant is a **real partition**: every identity lookup, list, erasure, and
/// journal-witness read resolves inside `tenant_id`'s evidence namespace, and a submission
/// whose envelope names another tenant is refused before admission. Identical local IDs under
/// another tenant are invisible to this ledger. It persists only what Phase 2 admission already
/// accepts, refuses everything Phase 2 refuses, and adds refusals of its own; it never relaxes an
/// existing rule.
pub struct DurableEvidenceLedger<S: EvidenceV2Store> {
    store: S,
    keys: EvidenceKeyRegistry,
    view: UnifiedEvidenceLedger,
    /// The evidence partition this ledger owns: all reads, lists, transitions and erasures
    /// resolve inside it, and foreign-tenant submissions are refused. It is also the
    /// governor identity for sealing and verifying state manifests.
    tenant_id: TenantId,
    /// The single injected ingestion-time source. Ingestion time is ledger-stamped, never
    /// caller supplied.
    clock: EvidenceClock,
    /// The greatest ingestion time durable in the store. A freshly stamped time that regresses
    /// behind it is refused, so the ledger's own clock can never move history backwards.
    max_ingested_at: u64,
    /// Tenant evidence stream high water observed when this handle last synchronized with
    /// the store. A later tenant water means another writer advanced this partition's
    /// durable history and this handle must resync before admitting a transition against
    /// a stale cached view; commits outside the partition never move it.
    observed_tenant_evidence_revision: u64,
    /// Whether the store may hold an erasure the view already shows as Erased but whose
    /// tombstone has not landed. While set, post-admit reconciliation takes the full
    /// completing rebuild instead of the incremental path, so the pending tombstone is written.
    erasure_completion_owed: bool,
    /// Uncertain store commits poison this handle until a rebuild from durable truth succeeds.
    poisoned: bool,
}

/// Whether a stored record row holds exactly the bytes and delivery identity just written.
fn stored_record_is_exactly(
    persisted: &ratahq_store::StoredEvidenceRecord,
    envelope: &EvidenceRecordEnvelope,
) -> bool {
    persisted.record_kind == envelope.record_kind
        && persisted.record_id == envelope.record_id
        && persisted.record_sha256 == bytes_sha256(&envelope.record_bytes)
        && persisted.delivery == envelope.delivery
        && matches!(
            &persisted.payload,
            EvidencePayload::Available { record_bytes }
                if record_bytes == &envelope.record_bytes
        )
}

/// Whether a stored transition row holds exactly the bytes and delivery identity just written.
fn stored_transition_is_exactly(
    persisted: &ratahq_store::StoredEvidenceTransition,
    envelope: &EvidenceTransitionEnvelope,
) -> bool {
    persisted.transition_id == envelope.transition_id
        && persisted.target_kind == envelope.target_kind
        && persisted.target_id == envelope.target_id
        && persisted.transition_sha256 == bytes_sha256(&envelope.transition_bytes)
        && persisted.delivery == envelope.delivery
        && persisted.transition_bytes == envelope.transition_bytes
}

/// The store coordinate of one delivery identity. The store keys deliveries by
/// `(tenant, key_epoch, key)`; folding the application into the stored key as
/// `<application_id>:<idempotency_key>` makes that uniqueness per application without a store
/// schema change. Application ids contain no `:`, so the fold is unambiguous.
fn store_delivery_key(delivery: &DeliveryIdentity) -> EvidenceDeliveryKey {
    EvidenceDeliveryKey {
        tenant_id: delivery.tenant_id.as_str().to_owned(),
        key_epoch: delivery.key_epoch,
        idempotency_key: format!(
            "{}:{}",
            delivery.application_id.as_str(),
            delivery.idempotency_key.as_str()
        ),
    }
}

/// The idempotency key a stored delivery coordinate folds under `application`.
fn unfold_idempotency_key(stored: &str, application: &ApplicationId) -> Option<IdempotencyKey> {
    let key = stored
        .strip_prefix(application.as_str())?
        .strip_prefix(':')?;
    IdempotencyKey::new(key).ok()
}

fn transition_delivery_key(
    tenant_id: &str,
    entry: &PersistedTransitionEntry,
) -> EvidenceDeliveryKey {
    EvidenceDeliveryKey {
        tenant_id: tenant_id.to_owned(),
        key_epoch: entry.wire.content.key_epoch,
        idempotency_key: format!(
            "{}:{}",
            entry.application_id.as_str(),
            entry.wire.content.idempotency_key.as_str()
        ),
    }
}

impl<S: EvidenceV2Store> DurableEvidenceLedger<S> {
    /// Open the ledger against a store by rebuilding the admission view from durable truth.
    /// An empty store opens an empty ledger; any inconsistency refuses the open entirely —
    /// a partially rebuilt ledger is never served. Rebuild re-verifies every stored signature
    /// and re-runs every Section 6 gate under `keys`, so a restart is at least as strict as
    /// admission and an empty registry refuses to open a store that holds records.
    ///
    /// `tenant_id` is the ledger's **partition and governor identity**: only evidence stored
    /// under it is rebuilt, read, or mutated, and manifests and continuity rosters are sealed
    /// under it. `clock` is the single injected ingestion-time source; the ledger stamps every
    /// submission from it and refuses a stamp that regresses behind the durable high water.
    pub async fn open(
        store: S,
        keys: EvidenceKeyRegistry,
        tenant_id: TenantId,
        clock: EvidenceClock,
    ) -> Result<Self, EvidencePersistenceError> {
        let (view, max_ingested_at, observed_tenant_evidence_revision) =
            rebuild_fresh_stable(&store, &keys, &tenant_id).await?;
        Ok(Self {
            store,
            keys,
            view,
            tenant_id,
            clock,
            max_ingested_at,
            observed_tenant_evidence_revision,
            erasure_completion_owed: false,
            poisoned: false,
        })
    }

    /// The admission view. Read-only: every mutation goes through the durable path.
    pub fn view(&self) -> &UnifiedEvidenceLedger {
        &self.view
    }

    /// Whether this handle is unusable after an uncertain store commit. Reopen from durable
    /// truth to reconcile.
    pub fn is_poisoned(&self) -> bool {
        self.poisoned
    }

    fn require_usable(&self) -> Result<(), EvidencePersistenceError> {
        if self.poisoned {
            Err(EvidencePersistenceError::LedgerPoisoned)
        } else {
            Ok(())
        }
    }

    fn poison(&mut self) {
        self.poisoned = true;
    }

    /// Reload the admission view from a stable durable cut when another writer has advanced
    /// this tenant's evidence stream. A mutex in this process is not a fence; the store
    /// remains the live authority. Commits outside this partition never move the observed
    /// water, so unrelated writes can no longer churn a resync.
    async fn resync_if_stale(&mut self) -> Result<(), EvidencePersistenceError> {
        self.require_usable()?;
        let high_water = self
            .store
            .tenant_journal_head(self.tenant_id.as_str())
            .await?;
        if high_water <= self.observed_tenant_evidence_revision {
            return Ok(());
        }
        let (view, max_ingested_at, observed_tenant_evidence_revision) =
            rebuild_fresh_stable(&self.store, &self.keys, &self.tenant_id).await?;
        self.view = view;
        self.max_ingested_at = max_ingested_at;
        self.observed_tenant_evidence_revision = observed_tenant_evidence_revision;
        self.erasure_completion_owed = false;
        Ok(())
    }

    fn install_reconciled_view(
        &mut self,
        view: UnifiedEvidenceLedger,
        max_ingested_at: u64,
        observed_tenant_evidence_revision: u64,
        mode: PendingErasureMode,
    ) {
        self.erasure_completion_owed = mode == PendingErasureMode::ReadOnly;
        self.install_incremental_view(view, max_ingested_at, observed_tenant_evidence_revision);
    }

    /// Install a view advanced in memory past a write this handle just confirmed durable.
    /// Unlike a rebuilt view it says nothing new about pending erasures, so the
    /// erasure-completion debt is left as it was.
    fn install_incremental_view(
        &mut self,
        view: UnifiedEvidenceLedger,
        max_ingested_at: u64,
        observed_tenant_evidence_revision: u64,
    ) {
        self.view = view;
        self.max_ingested_at = max_ingested_at;
        self.observed_tenant_evidence_revision = observed_tenant_evidence_revision;
        self.poisoned = false;
    }

    /// The tenant stream is gapless and append-only and this handle's view was reconciled at
    /// `observed_tenant_evidence_revision`, so when the only event past that water is exactly
    /// `expected`, durable truth is the reconciled view plus this one write. The verified
    /// `tenant_journal_high_water` then confirms the stream beneath the new water is still
    /// gapless: a deleted earlier event lowers the row count under the same maximum, and a
    /// concurrent append pushes the water past this write. Returns the new water in that
    /// case and `None` whenever anything else happened to the partition.
    async fn sole_journal_delta(
        &self,
        expected: &StoreEvent,
    ) -> Result<Option<u64>, EvidencePersistenceError> {
        let Some(next) = self.observed_tenant_evidence_revision.checked_add(1) else {
            return Ok(None);
        };
        let delta = self
            .store
            .tenant_journal(
                self.tenant_id.as_str(),
                self.observed_tenant_evidence_revision,
                2,
            )
            .await?;
        Ok(match delta.as_slice() {
            [only] if only.tenant_sequence == next && &only.record.event == expected => {
                match self
                    .store
                    .tenant_journal_high_water_since(
                        self.tenant_id.as_str(),
                        self.observed_tenant_evidence_revision,
                    )
                    .await
                {
                    Ok(high_water) if high_water == next => Some(next),
                    _ => None,
                }
            }
            _ => None,
        })
    }

    /// Incremental reconciliation after a confirmed record store: the sole journal delta is
    /// this record's event, and point lookups show the exact committed row at revision 0 and
    /// its delivery binding. Returns the new tenant water, or `None` to require a full rebuild.
    async fn reconcile_stored_record(
        &self,
        envelope: &EvidenceRecordEnvelope,
        record_sha256: &str,
    ) -> Result<Option<u64>, EvidencePersistenceError> {
        let expected = StoreEvent::EvidenceRecordStored {
            tenant_id: self.tenant_id.as_str().to_owned(),
            record_kind: envelope.record_kind.clone(),
            record_id: envelope.record_id.clone(),
            record_sha256: record_sha256.to_owned(),
        };
        let Some(revision) = self.sole_journal_delta(&expected).await? else {
            return Ok(None);
        };
        let row = self
            .store
            .get_evidence_record(
                self.tenant_id.as_str(),
                &envelope.record_kind,
                &envelope.record_id,
            )
            .await?;
        let bound = self.store.get_evidence_delivery(&envelope.delivery).await?;
        let exact = row.is_some_and(|row| {
            row.lifecycle_revision == 0 && stored_record_is_exactly(&row, envelope)
        }) && bound.as_deref() == Some(record_sha256);
        Ok(exact.then_some(revision))
    }

    /// Incremental reconciliation after a confirmed transition store: the sole journal delta
    /// is this transition's event, and point lookups show the exact committed transition, its
    /// delivery binding, and the target row at the revision the probe view advanced it to.
    async fn reconcile_stored_transition(
        &self,
        envelope: &EvidenceTransitionEnvelope,
        transition_sha256: &str,
        resulting_lifecycle_revision: u64,
    ) -> Result<Option<u64>, EvidencePersistenceError> {
        let expected = StoreEvent::EvidenceTransitionStored {
            tenant_id: self.tenant_id.as_str().to_owned(),
            transition_id: envelope.transition_id.clone(),
            target_kind: envelope.target_kind.clone(),
            target_id: envelope.target_id.clone(),
            transition_sha256: transition_sha256.to_owned(),
        };
        let Some(revision) = self.sole_journal_delta(&expected).await? else {
            return Ok(None);
        };
        let transition = self
            .store
            .get_evidence_transition(self.tenant_id.as_str(), &envelope.transition_id)
            .await?;
        let target = self
            .store
            .get_evidence_record(
                self.tenant_id.as_str(),
                &envelope.target_kind,
                &envelope.target_id,
            )
            .await?;
        let bound = self.store.get_evidence_delivery(&envelope.delivery).await?;
        let exact = transition.is_some_and(|row| stored_transition_is_exactly(&row, envelope))
            && target.is_some_and(|row| row.lifecycle_revision == resulting_lifecycle_revision)
            && bound.as_deref() == Some(transition_sha256);
        Ok(exact.then_some(revision))
    }

    /// Test oracle: an incrementally reconciled view must equal a full authenticated rebuild
    /// of the same journal-stable cut. Skipped when another writer moved the water meanwhile.
    #[cfg(any(test, ratahq_test_projection_parity))]
    async fn assert_incremental_parity(&self) {
        let tenant = self.tenant_id.as_str();
        let observed = Some(self.observed_tenant_evidence_revision);
        if self.store.tenant_journal_head(tenant).await.ok() != observed {
            return;
        }
        let rebuilt = rebuild_fresh_read_only(&self.store, &self.keys, &self.tenant_id).await;
        if self.store.tenant_journal_head(tenant).await.ok() != observed {
            return;
        }
        let (view, max_ingested_at) = match rebuilt {
            Ok(rebuilt) => rebuilt,
            Err(error) => panic!("incrementally reconciled cut fails a full rebuild: {error:?}"),
        };
        assert_eq!(
            view, self.view,
            "incremental view diverges from a full rebuild"
        );
        assert_eq!(max_ingested_at, self.max_ingested_at);
    }

    /// Tombstone this handle's own erasure. The debt is recorded before the uncertain
    /// await, so a failure or cancellation leaves the next admit taking the completing rebuild.
    async fn complete_owned_erasure(
        &mut self,
        wire: &EvidenceLifecycleTransitionWire,
        erased_at: u64,
    ) -> Result<LifecycleStatus, EvidencePersistenceError> {
        let owed = self.erasure_completion_owed;
        self.erasure_completion_owed = true;
        let status = self.complete_physical_erasure(wire, erased_at).await?;
        self.erasure_completion_owed = owed;
        Ok(status)
    }

    async fn recover_committed_record(
        &mut self,
        envelope: &EvidenceRecordEnvelope,
    ) -> Result<Option<DeliveryOutcome>, EvidencePersistenceError> {
        let persisted = match self
            .store
            .get_evidence_record(
                self.tenant_id.as_str(),
                &envelope.record_kind,
                &envelope.record_id,
            )
            .await
        {
            Ok(persisted) => persisted,
            Err(_) => return Err(EvidencePersistenceError::LedgerPoisoned),
        };
        let Some(persisted) = persisted else {
            return Ok(None);
        };
        if !stored_record_is_exactly(&persisted, envelope) {
            return Err(EvidencePersistenceError::LedgerPoisoned);
        }
        let (view, max_ingested_at, observed_tenant_evidence_revision) =
            rebuild_fresh_stable(&self.store, &self.keys, &self.tenant_id)
                .await
                .map_err(|_| EvidencePersistenceError::LedgerPoisoned)?;
        self.install_reconciled_view(
            view,
            max_ingested_at,
            observed_tenant_evidence_revision,
            PendingErasureMode::Complete,
        );
        Ok(Some(DeliveryOutcome::Accepted))
    }

    async fn recover_committed_transition(
        &mut self,
        target: &EvidenceRecordRef,
        envelope: &EvidenceTransitionEnvelope,
    ) -> Result<Option<LifecycleStatus>, EvidencePersistenceError> {
        let persisted = match self
            .store
            .get_evidence_transition(self.tenant_id.as_str(), &envelope.transition_id)
            .await
        {
            Ok(persisted) => persisted,
            Err(_) => return Err(EvidencePersistenceError::LedgerPoisoned),
        };
        let Some(persisted) = persisted else {
            return Ok(None);
        };
        if !stored_transition_is_exactly(&persisted, envelope) {
            return Err(EvidencePersistenceError::LedgerPoisoned);
        }
        let (view, max_ingested_at, observed_tenant_evidence_revision) =
            rebuild_fresh_read_only_stable(&self.store, &self.keys, &self.tenant_id)
                .await
                .map_err(|_| EvidencePersistenceError::LedgerPoisoned)?;
        let status = view
            .status(target)
            .ok_or(EvidencePersistenceError::LedgerPoisoned)?;
        self.install_reconciled_view(
            view,
            max_ingested_at,
            observed_tenant_evidence_revision,
            PendingErasureMode::ReadOnly,
        );
        Ok(Some(status))
    }

    /// Read the ledger's own clock and refuse a stamp that regresses behind the durable high
    /// water. This is the only source of ingestion time; no caller supplies it. The check is
    /// side-effect-free — `max_ingested_at` advances only once a submission is durably stored,
    /// so a refused admission leaves the ledger's clock horizon exactly as it was.
    fn stamp_ingestion_time(&self) -> Result<u64, EvidencePersistenceError> {
        let now = (self.clock)();
        if now == 0 || now < self.max_ingested_at {
            return Err(EvidencePersistenceError::IngestionTimeRegressed);
        }
        Ok(now)
    }

    /// Admit and durably persist one authenticated evidence submission. Ingestion time is
    /// stamped from the ledger's own clock, never supplied by the caller.
    ///
    /// Judgement order is fixed and fail-closed: Section 6 field-class gates, signature
    /// authentication, content-digest binding, delivery-identity disposition, full Phase 2
    /// admission on a probe view, then the store write. Immediately before the uncertain write,
    /// the handle is poisoned and its cached view removed; only a definite refusal may restore
    /// the checkpoint, while exact committed bytes or a confirmed success installs durable truth.
    pub async fn admit<W: EvidenceWire>(
        &mut self,
        submission: EvidenceSubmission<W>,
    ) -> Result<DeliveryOutcome, EvidencePersistenceError> {
        self.admit_inner(submission, &EvidenceSigner::TrustedActor)
            .await
            .map(|(outcome, _)| outcome)
    }

    /// [`Self::admit`] under an explicit signer authority, answering with the stored record's
    /// ingestion time. A workload-client submission may resolve only records its own
    /// application stored; any other referenced record refuses exactly like an unknown one.
    pub async fn admit_signed<W: EvidenceWire>(
        &mut self,
        submission: EvidenceSubmission<W>,
        signer: &EvidenceSigner,
    ) -> Result<EvidenceAdmission, EvidencePersistenceError> {
        let record = submission.wire.record_ref();
        let (outcome, ingested_at) = self.admit_inner(submission, signer).await?;
        let ingested_at_unix_seconds = match ingested_at {
            Some(stamped) => stamped,
            None => self.stored_record_ingestion(&record).await?,
        };
        Ok(EvidenceAdmission {
            outcome,
            ingested_at_unix_seconds,
        })
    }

    async fn admit_inner<W: EvidenceWire>(
        &mut self,
        submission: EvidenceSubmission<W>,
        signer: &EvidenceSigner,
    ) -> Result<(DeliveryOutcome, Option<u64>), EvidencePersistenceError> {
        // Partition fence first: a submission naming another tenant's envelope never reaches
        // the store or the admission view.
        if submission.wire.envelope().tenant_id != self.tenant_id {
            return Err(EvidencePersistenceError::ForeignEvidenceRefused);
        }
        require_workload_channel(signer, &submission.provenance)?;
        self.resync_if_stale().await?;
        let wire = submission.wire;
        let envelope = wire.envelope().clone();
        gate_field_classes(
            &self.view,
            &submission.provenance,
            &submission.authority,
            &submission.protected_references,
            wire.upstream_fact().as_ref(),
            W::RECORD_KIND,
        )?;
        let content_bytes = wire.content_bytes()?;
        self.keys.verify_submission_signature(
            signer,
            &envelope.tenant_id,
            Some(&envelope.application_id),
            &envelope.actor_handle,
            envelope.key_epoch,
            &content_bytes,
            &submission.signature_hex,
            wire.signature_sha256(),
        )?;
        // The declared content digest must actually bind the canonical content bytes before it
        // is trusted by the duplicate-delivery short-circuit below; otherwise a caller could
        // name any digest and have a redelivery judged against a value the content never had.
        if sha256_hex(&content_bytes) != wire.content_digest() {
            return Err(EvidencePersistenceError::Contract(
                EvidenceContractError::ContentDigestMismatch,
            ));
        }
        let now = self.stamp_ingestion_time()?;
        let delivery = DeliveryIdentity::of_envelope(&envelope);
        match self.view.delivery_binding(&delivery) {
            Some(bound) if bound == wire.content_digest() => {
                return Ok((DeliveryOutcome::DuplicateDelivery, None));
            }
            Some(_) => {
                return Err(EvidencePersistenceError::Contract(
                    EvidenceContractError::IdempotencyConflict,
                ));
            }
            None => {}
        }
        if let EvidenceSigner::WorkloadClient(key) = signer {
            for referenced in referenced_records(&wire.clone().into_persisted()) {
                self.require_owned_record(&referenced, &key.application_id)
                    .await?;
            }
        }
        // Full Phase 2 admission on a probe: nothing is persisted that admission would
        // refuse, and nothing is applied that the store has not accepted.
        let mut probe = self.view.clone();
        let outcome =
            wire.clone()
                .into_persisted()
                .admit_into(&mut probe, now, signer.authority())?;
        if outcome != DeliveryOutcome::Accepted {
            // The delivery binding was checked above; a duplicate here means the view and
            // the binding table disagree, which is a divergence, not an admission.
            return Err(EvidencePersistenceError::LedgerViewDiverged);
        }
        let record_ref = wire.record_ref();
        let record_id = record_id_of(&record_ref);
        let mut entry = PersistedEvidenceEntry {
            schema_version: EVIDENCE_PERSISTENCE_ENTRY_SCHEMA.to_owned(),
            admitted_under: AdmittedUnder::of(signer),
            ingested_at_unix_seconds: now,
            signature_hex: submission.signature_hex,
            provenance: submission.provenance,
            authority: submission.authority,
            protected_references: submission.protected_references,
            retention: submission.retention,
            record: wire.into_persisted(),
            attestation_mac: String::new(),
        };
        let attestation_bytes = entry_attestation_bytes(&entry)?;
        entry.attestation_mac = self.keys.entry_mac(
            &entry.admitted_under,
            &envelope.tenant_id,
            &envelope.actor_handle,
            &attestation_bytes,
        )?;
        let record_bytes = serde_json::to_vec(&entry).map_err(serialization_error)?;
        let store_envelope = EvidenceRecordEnvelope {
            record_kind: W::RECORD_KIND.to_owned(),
            record_id,
            delivery: store_delivery_key(&delivery),
            record_bytes,
        };
        let expected_record_sha256 = bytes_sha256(&store_envelope.record_bytes);
        // A dropped future must not leave the pre-write view usable. Poison and remove it
        // synchronously before the first uncertain await; only a definite refusal restores this
        // checkpoint, and only exact committed bytes or a confirmed store success install truth.
        self.poison();
        let checkpoint = std::mem::take(&mut self.view);
        match self.store.put_evidence_record(&store_envelope).await {
            Ok(EvidencePutOutcome::Stored { record_sha256 })
                if record_sha256 == expected_record_sha256 =>
            {
                // Confirmed commit: when the journal shows nothing but this write past the
                // reconciled water, the probe is durable truth and costs O(1) point reads.
                // Any other delta, a read failure, or owed erasure cleanup rebuilds in full.
                let incremental = if self.erasure_completion_owed {
                    None
                } else {
                    self.reconcile_stored_record(&store_envelope, &record_sha256)
                        .await
                        .ok()
                        .flatten()
                };
                if let Some(revision) = incremental {
                    self.install_incremental_view(probe, self.max_ingested_at.max(now), revision);
                    #[cfg(any(test, ratahq_test_projection_parity))]
                    self.assert_incremental_parity().await;
                } else {
                    let (view, max_ingested_at, observed_tenant_evidence_revision) =
                        rebuild_fresh_stable(&self.store, &self.keys, &self.tenant_id)
                            .await
                            .map_err(|_| EvidencePersistenceError::LedgerPoisoned)?;
                    self.install_reconciled_view(
                        view,
                        max_ingested_at,
                        observed_tenant_evidence_revision,
                        PendingErasureMode::Complete,
                    );
                }
                Ok((DeliveryOutcome::Accepted, Some(now)))
            }
            Ok(EvidencePutOutcome::Stored { .. } | EvidencePutOutcome::DuplicateDelivery) => {
                match self.recover_committed_record(&store_envelope).await? {
                    Some(outcome) => Ok((outcome, Some(now))),
                    None => Err(EvidencePersistenceError::LedgerPoisoned),
                }
            }
            Err(error @ StoreError::Backend { .. }) => {
                match self.recover_committed_record(&store_envelope).await? {
                    Some(outcome) => Ok((outcome, Some(now))),
                    None => {
                        let (view, max_ingested_at, observed_tenant_evidence_revision) =
                            rebuild_fresh_stable(&self.store, &self.keys, &self.tenant_id)
                                .await
                                .map_err(|_| EvidencePersistenceError::LedgerPoisoned)?;
                        self.install_reconciled_view(
                            view,
                            max_ingested_at,
                            observed_tenant_evidence_revision,
                            PendingErasureMode::Complete,
                        );
                        Err(EvidencePersistenceError::Store(error))
                    }
                }
            }
            Err(error) => {
                self.view = checkpoint;
                self.poisoned = false;
                Err(EvidencePersistenceError::Store(error))
            }
        }
    }

    /// Authenticate, apply, and durably persist one lifecycle transition. Ingestion time is
    /// stamped from the ledger's own clock, never supplied by the caller. An erasure transition
    /// persists, swaps the live view, and then tombstones the record payload; a crash or a
    /// tombstone failure after the view swap leaves a pending erasure that the next rebuild
    /// completes, so the durable record and the view can never diverge with the view behind.
    pub async fn submit_transition(
        &mut self,
        submission: TransitionSubmission,
    ) -> Result<LifecycleStatus, EvidencePersistenceError> {
        self.submit_transition_inner(submission, &EvidenceSigner::TrustedActor)
            .await
            .map(|(status, _, _)| status)
    }

    /// [`Self::submit_transition`] under an explicit signer authority, answering with the
    /// delivery outcome and the stored transition's ingestion time. A workload-client
    /// transition may target only a record its own application stored; any other target
    /// refuses exactly like an unknown record.
    pub async fn submit_transition_signed(
        &mut self,
        submission: TransitionSubmission,
        signer: &EvidenceSigner,
    ) -> Result<TransitionAdmission, EvidencePersistenceError> {
        let transition_id = submission.wire.content.transition_id.clone();
        let (status, outcome, ingested_at) =
            self.submit_transition_inner(submission, signer).await?;
        let ingested_at_unix_seconds = match ingested_at {
            Some(stamped) => stamped,
            None => self.stored_transition_ingestion(&transition_id).await?,
        };
        Ok(TransitionAdmission {
            status,
            outcome,
            ingested_at_unix_seconds,
        })
    }

    async fn submit_transition_inner(
        &mut self,
        submission: TransitionSubmission,
        signer: &EvidenceSigner,
    ) -> Result<(LifecycleStatus, DeliveryOutcome, Option<u64>), EvidencePersistenceError> {
        require_workload_channel(signer, &submission.provenance)?;
        self.resync_if_stale().await?;
        gate_transition_provenance(&submission.provenance)?;
        let wire = submission.wire;
        // Ownership first, so a target this workload may not touch — absent, another
        // application's, or operator-signed — refuses at one point with one answer.
        if let EvidenceSigner::WorkloadClient(key) = signer {
            self.require_owned_record(&wire.content.target, &key.application_id)
                .await?;
        }
        let state = self.view.record_state(&wire.content.target).ok_or(
            EvidencePersistenceError::Contract(EvidenceContractError::UnknownRecord),
        )?;
        let tenant_id = state.tenant_id.clone();
        let application_id = state.application_id.clone();
        let delivery = DeliveryIdentity::of_transition(state, &wire.content);
        let expected_lifecycle_revision = state.lifecycle_revision;
        let current_status = state.status;
        let content_bytes = transition_content_bytes(&wire)?;
        self.keys.verify_submission_signature(
            signer,
            &tenant_id,
            Some(&application_id),
            &wire.content.actor_handle,
            wire.content.key_epoch,
            &content_bytes,
            &submission.signature_hex,
            &wire.signature_sha256,
        )?;
        // The declared content digest must bind the canonical content bytes before the
        // duplicate-delivery short-circuit below trusts it, exactly as on the admission path.
        if sha256_hex(&content_bytes) != wire.content_digest {
            return Err(EvidencePersistenceError::Contract(
                EvidenceContractError::ContentDigestMismatch,
            ));
        }
        match self.view.delivery_binding(&delivery) {
            Some(bound) if bound == wire.content_digest => {
                if wire.content.kind == TransitionKind::Erasure {
                    return self
                        .retry_physical_erasure(&wire)
                        .await
                        .map(|status| (status, DeliveryOutcome::DuplicateDelivery, None));
                }
                return Ok((current_status, DeliveryOutcome::DuplicateDelivery, None));
            }
            Some(_) => {
                return Err(EvidencePersistenceError::Contract(
                    EvidenceContractError::IdempotencyConflict,
                ));
            }
            None => {}
        }
        if self
            .view
            .lifts_an_open_dispute(&wire.content.target, wire.content.kind)
        {
            return Err(EvidencePersistenceError::Contract(
                EvidenceContractError::TransitionAuthorityMismatch,
            ));
        }
        if self.view.corrects_past_a_dispute(&wire.content) {
            return Err(EvidencePersistenceError::Contract(
                EvidenceContractError::UnknownRecord,
            ));
        }
        let now = self.stamp_ingestion_time()?;
        let mut probe = self.view.clone();
        let next = probe.apply_transition_under(wire.clone(), now, signer.authority())?;
        let resulting_lifecycle_revision = probe
            .lifecycle_revision(&wire.content.target)
            .ok_or(EvidencePersistenceError::LedgerViewDiverged)?;
        let mut entry = PersistedTransitionEntry {
            schema_version: EVIDENCE_TRANSITION_ENTRY_SCHEMA.to_owned(),
            admitted_under: AdmittedUnder::of(signer),
            application_id,
            ingested_at_unix_seconds: now,
            signature_hex: submission.signature_hex,
            provenance: submission.provenance,
            expected_lifecycle_revision,
            resulting_lifecycle_revision,
            wire: wire.clone(),
            attestation_mac: String::new(),
        };
        let attestation_bytes = transition_attestation_bytes(&entry)?;
        entry.attestation_mac = self.keys.entry_mac(
            &entry.admitted_under,
            &tenant_id,
            &wire.content.actor_handle,
            &attestation_bytes,
        )?;
        let transition_bytes = serde_json::to_vec(&entry).map_err(serialization_error)?;
        let target = wire.content.target.clone();
        let transition_id = wire.content.transition_id.as_str().to_owned();
        let store_envelope = EvidenceTransitionEnvelope {
            transition_id: transition_id.clone(),
            target_kind: record_kind_of(&target).to_owned(),
            target_id: record_id_of(&target),
            delivery: transition_delivery_key(tenant_id.as_str(), &entry),
            expected_lifecycle_revision,
            transition_bytes,
        };
        let expected_transition_sha256 = bytes_sha256(&store_envelope.transition_bytes);
        // Poison and remove the checkpoint before entering the adapter. If this future is
        // cancelled while the commit is uncertain, callers can observe only an empty view and
        // `LedgerPoisoned`; durable truth must be reopened or exactly reconciled.
        self.poison();
        let checkpoint = std::mem::take(&mut self.view);
        match self.store.put_evidence_transition(&store_envelope).await {
            Ok(EvidencePutOutcome::Stored { record_sha256 })
                if record_sha256 == expected_transition_sha256 =>
            {
                // Reconcile a confirmed committed cut before making any view usable. The handle
                // stays poisoned with an empty view if cancellation occurs during these awaits.
                // When this transition is the sole journal delta the probe is durable truth;
                // otherwise a full rebuild incorporates writers that committed concurrently.
                let incremental = self
                    .reconcile_stored_transition(
                        &store_envelope,
                        &record_sha256,
                        resulting_lifecycle_revision,
                    )
                    .await
                    .ok()
                    .flatten();
                if let Some(revision) = incremental {
                    self.install_incremental_view(probe, self.max_ingested_at.max(now), revision);
                    #[cfg(any(test, ratahq_test_projection_parity))]
                    self.assert_incremental_parity().await;
                } else {
                    let (view, max_ingested_at, observed_tenant_evidence_revision) =
                        rebuild_fresh_read_only_stable(&self.store, &self.keys, &self.tenant_id)
                            .await
                            .map_err(|_| EvidencePersistenceError::LedgerPoisoned)?;
                    self.install_reconciled_view(
                        view,
                        max_ingested_at,
                        observed_tenant_evidence_revision,
                        PendingErasureMode::ReadOnly,
                    );
                }
            }
            Ok(EvidencePutOutcome::Stored { .. } | EvidencePutOutcome::DuplicateDelivery) => {
                match self
                    .recover_committed_transition(&target, &store_envelope)
                    .await?
                {
                    Some(status) => {
                        if wire.content.kind == TransitionKind::Erasure {
                            self.complete_owned_erasure(&wire, now).await?;
                        }
                        return Ok((status, DeliveryOutcome::Accepted, Some(now)));
                    }
                    None => return Err(EvidencePersistenceError::LedgerPoisoned),
                }
            }
            Err(StoreError::RevisionConflict { expected, found }) => {
                let (Some(expected), Some(found)) = (expected, found) else {
                    return Err(EvidencePersistenceError::LedgerPoisoned);
                };
                let (view, max_ingested_at, observed_tenant_evidence_revision) =
                    rebuild_fresh_read_only_stable(&self.store, &self.keys, &self.tenant_id)
                        .await
                        .map_err(|_| EvidencePersistenceError::LedgerPoisoned)?;
                self.install_reconciled_view(
                    view,
                    max_ingested_at,
                    observed_tenant_evidence_revision,
                    PendingErasureMode::ReadOnly,
                );
                return Err(EvidencePersistenceError::LifecycleRevisionConflict {
                    expected,
                    found,
                });
            }
            Err(error @ StoreError::Backend { .. }) => {
                match self
                    .recover_committed_transition(&target, &store_envelope)
                    .await?
                {
                    Some(status) => {
                        if wire.content.kind == TransitionKind::Erasure {
                            self.complete_owned_erasure(&wire, now).await?;
                        }
                        return Ok((status, DeliveryOutcome::Accepted, Some(now)));
                    }
                    None => {
                        let (view, max_ingested_at, observed_tenant_evidence_revision) =
                            rebuild_fresh_read_only_stable(
                                &self.store,
                                &self.keys,
                                &self.tenant_id,
                            )
                            .await
                            .map_err(|_| EvidencePersistenceError::LedgerPoisoned)?;
                        self.install_reconciled_view(
                            view,
                            max_ingested_at,
                            observed_tenant_evidence_revision,
                            PendingErasureMode::ReadOnly,
                        );
                        return Err(EvidencePersistenceError::Store(error));
                    }
                }
            }
            Err(error) => {
                self.view = checkpoint;
                self.poisoned = false;
                return Err(EvidencePersistenceError::Store(error));
            }
        }
        if wire.content.kind == TransitionKind::Erasure {
            self.complete_owned_erasure(&wire, now).await?;
        }
        Ok((next, DeliveryOutcome::Accepted, Some(now)))
    }

    /// Refuse, as an unknown record, any referenced record that is not a workload record of
    /// `application_id`: absent, another application's, or operator-signed. An erased record
    /// keeps its application and authority in its tombstone, so a redelivered transition on it
    /// still reaches its duplicate answer.
    async fn require_owned_record(
        &self,
        record: &EvidenceRecordRef,
        application_id: &ApplicationId,
    ) -> Result<(), EvidencePersistenceError> {
        let unknown = EvidencePersistenceError::Contract(EvidenceContractError::UnknownRecord);
        let Some(row) = self
            .store
            .get_evidence_record(
                self.tenant_id.as_str(),
                record_kind_of(record),
                &record_id_of(record),
            )
            .await?
        else {
            return Err(unknown);
        };
        let (application, admitted_under) = match &row.payload {
            EvidencePayload::Available { record_bytes } => {
                let entry = decode_evidence_entry(record_bytes)?;
                authenticate_available_entry(&self.keys, &row, &entry)?;
                (
                    entry.record.envelope().application_id.clone(),
                    entry.admitted_under,
                )
            }
            EvidencePayload::Erased { tombstone_bytes } => {
                let tombstone = decode_tombstone(tombstone_bytes, &self.keys)?;
                (tombstone.application_id, tombstone.admitted_under)
            }
        };
        if &application != application_id
            || admitted_under.workload_application() != Some(application_id)
        {
            return Err(unknown);
        }
        Ok(())
    }

    /// The authenticated ingestion time of one stored record, available or tombstoned.
    async fn stored_record_ingestion(
        &self,
        record: &EvidenceRecordRef,
    ) -> Result<u64, EvidencePersistenceError> {
        let row = self
            .store
            .get_evidence_record(
                self.tenant_id.as_str(),
                record_kind_of(record),
                &record_id_of(record),
            )
            .await?
            .ok_or(EvidencePersistenceError::LedgerViewDiverged)?;
        match &row.payload {
            EvidencePayload::Available { record_bytes } => {
                let entry = decode_evidence_entry(record_bytes)?;
                authenticate_available_entry(&self.keys, &row, &entry)?;
                Ok(entry.ingested_at_unix_seconds)
            }
            EvidencePayload::Erased { tombstone_bytes } => {
                Ok(decode_tombstone(tombstone_bytes, &self.keys)?.ingested_at_unix_seconds)
            }
        }
    }

    /// The authenticated ingestion time of one stored transition.
    async fn stored_transition_ingestion(
        &self,
        transition_id: &TransitionId,
    ) -> Result<u64, EvidencePersistenceError> {
        let row = self
            .store
            .get_evidence_transition(self.tenant_id.as_str(), transition_id.as_str())
            .await?
            .ok_or(EvidencePersistenceError::LedgerViewDiverged)?;
        let entry = decode_transition_entry(&row.transition_bytes)?;
        authenticate_transition_entry(&self.keys, &row, &entry)?;
        Ok(entry.ingested_at_unix_seconds)
    }

    async fn retry_physical_erasure(
        &self,
        wire: &EvidenceLifecycleTransitionWire,
    ) -> Result<LifecycleStatus, EvidencePersistenceError> {
        self.require_usable()?;
        let transition_id = wire.content.transition_id.as_str();
        let row = self
            .store
            .get_evidence_transition(self.tenant_id.as_str(), transition_id)
            .await?
            .ok_or_else(|| corrupt(format!("duplicate erasure {transition_id} is not stored")))?;
        let persisted = decode_transition_entry(&row.transition_bytes)?;
        authenticate_transition_entry(&self.keys, &row, &persisted)?;
        authenticate_transition_coordinates(&self.store, &row, &persisted).await?;
        if persisted.wire.content.kind != TransitionKind::Erasure
            || persisted.wire.content.target != wire.content.target
        {
            return Err(corrupt(format!(
                "duplicate erasure {transition_id} does not match its authenticated transition"
            )));
        }
        self.complete_physical_erasure(&persisted.wire, persisted.ingested_at_unix_seconds)
            .await
    }

    async fn complete_physical_erasure(
        &self,
        wire: &EvidenceLifecycleTransitionWire,
        erased_at: u64,
    ) -> Result<LifecycleStatus, EvidencePersistenceError> {
        complete_erasure(&self.store, &self.keys, &self.tenant_id, wire, erased_at).await?;
        let record_kind = record_kind_of(&wire.content.target);
        let record_id = record_id_of(&wire.content.target);
        let Some(row) = self
            .store
            .get_evidence_record(self.tenant_id.as_str(), record_kind, &record_id)
            .await?
        else {
            return Err(EvidencePersistenceError::ErasureCleanupPending);
        };
        if matches!(row.payload, EvidencePayload::Erased { .. }) {
            Ok(LifecycleStatus::Erased)
        } else {
            Err(EvidencePersistenceError::ErasureCleanupPending)
        }
    }

    /// The retention/erasure disposition record for one stored record: the declared policy
    /// while available, the stamped erasure coordinates once tombstoned.
    pub async fn retention_disposition(
        &self,
        record: &EvidenceRecordRef,
    ) -> Result<RetentionDisposition, EvidencePersistenceError> {
        self.require_usable()?;
        let record_kind = record_kind_of(record);
        let record_id = record_id_of(record);
        for _ in 0..3 {
            // Stability guard on the unverified tenant head: the tenant stream is
            // append-only, so equal heads mean the identical tenant history. Seal and
            // rebuild verify gaps.
            let before = self
                .store
                .tenant_journal_head(self.tenant_id.as_str())
                .await?;
            let Some(row) = self
                .store
                .get_evidence_record(self.tenant_id.as_str(), record_kind, &record_id)
                .await?
            else {
                return if self.effective_erasure(record) {
                    Err(EvidencePersistenceError::ErasureCleanupPending)
                } else {
                    Err(EvidencePersistenceError::Contract(
                        EvidenceContractError::UnknownRecord,
                    ))
                };
            };
            let disposition = match &row.payload {
                EvidencePayload::Available { record_bytes } => {
                    if self.effective_erasure(record) {
                        return Err(EvidencePersistenceError::ErasureCleanupPending);
                    }
                    let entry = decode_evidence_entry(record_bytes)?;
                    authenticate_available_entry(&self.keys, &row, &entry)?;
                    authenticate_record_coordinates(&self.store, &row, &entry).await?;
                    RetentionDisposition::Declared {
                        policy: entry.retention,
                    }
                }
                EvidencePayload::Erased { tombstone_bytes } => {
                    // Verify the tombstone's keyed service attestation, then authenticate its
                    // erasure coordinates against the signed transition and journal witness by
                    // rebuilding a read-only cut (which must never turn this read into cleanup).
                    let _ =
                        rebuild_fresh_read_only(&self.store, &self.keys, &self.tenant_id).await?;
                    decode_tombstone(tombstone_bytes, &self.keys)?.retention
                }
            };
            if before
                == self
                    .store
                    .tenant_journal_head(self.tenant_id.as_str())
                    .await?
            {
                return Ok(disposition);
            }
        }
        Err(corrupt(
            "evidence state changed throughout an authoritative retention read".to_owned(),
        ))
    }

    /// Seal the current durable state into a manifest binding this ledger's tenant, its
    /// evidence stream's high water, exact row and binding counts, and a state digest
    /// registry holds only verifying keys, so the governor signature is produced by the injected
    /// `sign` closure over the manifest's canonical seal bytes — governance signs, the ledger
    /// never holds a signing key. The returned manifest carries that signature so any holder of
    /// the governor verifying key can authenticate it on [`Self::verify_state_manifest`].
    pub async fn seal_state_manifest<F>(&self, sign: F) -> Result<Vec<u8>, EvidencePersistenceError>
    where
        F: FnOnce(&[u8]) -> String,
    {
        self.require_usable()?;
        let coordinates = current_state_coordinates(&self.store, &self.tenant_id).await?;
        let mut manifest = EvidenceStateManifest {
            schema_version: EVIDENCE_STATE_MANIFEST_SCHEMA.to_owned(),
            tenant_id: self.tenant_id.clone(),
            tenant_evidence_revision: coordinates.tenant_evidence_revision,
            record_count: coordinates.record_count,
            transition_count: coordinates.transition_count,
            delivery_count: coordinates.delivery_count,
            state_digest: coordinates.state_digest,
            signature_hex: String::new(),
        };
        let seal_bytes = manifest.seal_bytes()?;
        manifest.signature_hex = sign(&seal_bytes);
        serde_json::to_vec(&manifest).map_err(serialization_error)
    }

    /// Verify a sealed manifest against current durable truth. A manifest sealed for a different
    /// tenant is foreign and is refused first; a manifest whose governor signature does not verify
    /// over its own seal bytes is unauthenticated and is refused next — an unsigned or replayed
    /// manifest can never defeat the rollback check below. Only then are the coordinates compared:
    /// a tenant evidence stream that regressed behind the manifest's high water is a rollback and is refused; a
    /// state that no longer reproduces the manifest's digest exactly is stale and is refused.
    /// Neither refusal is recoverable by serving the snapshot: an unavailable snapshot is the only
    /// outcome.
    pub async fn verify_state_manifest(
        &self,
        manifest_bytes: &[u8],
    ) -> Result<(), EvidencePersistenceError> {
        self.require_usable()?;
        let manifest: EvidenceStateManifest = serde_json::from_slice(manifest_bytes)
            .map_err(|_| EvidencePersistenceError::MalformedManifest)?;
        if manifest.schema_version != EVIDENCE_STATE_MANIFEST_SCHEMA {
            return Err(EvidencePersistenceError::MalformedManifest);
        }
        // Tenant identity is checked before anything else: a manifest sealed for another tenant's
        // ledger is foreign, whatever its coordinates or signature claim.
        if manifest.tenant_id != self.tenant_id {
            return Err(EvidencePersistenceError::ForeignManifestRefused);
        }
        // Authenticate the seal under this tenant's governor key before trusting any coordinate,
        // so a forged, unsigned, or replayed manifest is refused rather than compared.
        let seal_bytes = manifest.seal_bytes()?;
        self.keys
            .verify_governor_seal(&self.tenant_id, &seal_bytes, &manifest.signature_hex)?;
        let coordinates = current_state_coordinates(&self.store, &self.tenant_id).await?;
        if coordinates.tenant_evidence_revision < manifest.tenant_evidence_revision {
            return Err(EvidencePersistenceError::RollbackRefused);
        }
        if coordinates.record_count != manifest.record_count
            || coordinates.transition_count != manifest.transition_count
            || coordinates.delivery_count != manifest.delivery_count
            || coordinates.state_digest != manifest.state_digest
        {
            return Err(EvidencePersistenceError::StaleSnapshotRefused);
        }
        Ok(())
    }

    /// Authorize one requestor to inspect one stored record, enforcing the Phase 1 visibility
    /// matrix against the record's STORED authority declaration. The declaration is read from
    /// durable truth, never supplied by the caller, so a requestor cannot synthesize a purpose
    /// set that grants access the record was never admitted with. An erased record holds only a
    /// non-reconstructing tombstone with no authority declaration, so inspection of it is refused
    /// rather than authorized against caller-chosen scope.
    pub async fn authorize_inspection(
        &self,
        requestor: &InspectionRequestor,
        record: &EvidenceRecordRef,
    ) -> Result<(), EvidencePersistenceError> {
        self.require_usable()?;
        let record_kind = record_kind_of(record);
        let record_id = record_id_of(record);
        for _ in 0..3 {
            // Stability guard on the unverified tenant head: the tenant stream is
            // append-only, so equal heads mean the identical tenant history. Seal and
            // rebuild verify gaps.
            let before = self
                .store
                .tenant_journal_head(self.tenant_id.as_str())
                .await?;
            let durably_erased = self.durably_erased_set().await?;
            let row = self
                .store
                .get_evidence_record(self.tenant_id.as_str(), record_kind, &record_id)
                .await?;
            if self.effective_erasure(record)
                || durably_erased.contains(&(record_kind, record_id.clone()))
            {
                return Err(EvidencePersistenceError::InspectionRefused);
            }
            let Some(row) = row else {
                return Err(EvidencePersistenceError::Contract(
                    EvidenceContractError::UnknownRecord,
                ));
            };
            let EvidencePayload::Available { ref record_bytes } = row.payload else {
                return Err(EvidencePersistenceError::InspectionRefused);
            };
            let entry = decode_evidence_entry(record_bytes)?;
            authenticate_available_entry(&self.keys, &row, &entry)?;
            authenticate_record_coordinates(&self.store, &row, &entry).await?;
            if before
                != self
                    .store
                    .tenant_journal_head(self.tenant_id.as_str())
                    .await?
            {
                continue;
            }
            return authorize_inspection(requestor, entry.record.envelope(), &entry.authority);
        }
        Err(corrupt(
            "evidence state changed throughout an authoritative inspection read".to_owned(),
        ))
    }

    /// Return one authenticated read-only cut for the Phase 4 derivation module. Erased records
    /// are omitted because their non-reconstructing tombstones cannot establish trial semantics;
    /// a declaration that names one therefore fails its ledger cross-check rather than becoming
    /// adverse evidence. Rebuild already authenticated the same rows before this ledger opened.
    pub(crate) async fn derivation_records(
        &self,
    ) -> Result<Vec<DerivationLedgerRecord>, EvidencePersistenceError> {
        self.require_usable()?;
        for _ in 0..3 {
            // Stability guard on the unverified tenant head: the tenant stream is
            // append-only, so equal heads mean the identical tenant history. The loaded
            // journal witnesses below are checked gapless from 1 by the rebuild.
            let before = self
                .store
                .tenant_journal_head(self.tenant_id.as_str())
                .await?;
            let records = load_all_evidence_records(&self.store, &self.tenant_id).await?;
            let transitions = load_all_evidence_transitions(&self.store, &self.tenant_id).await?;
            let deliveries = load_all_evidence_deliveries(&self.store, &self.tenant_id).await?;
            let witnesses = read_journal_witnesses(&self.store, &self.tenant_id).await?;
            let keys = self.keys.clone();
            let tenant_id = self.tenant_id.clone();
            let (_, derived) = tokio::task::spawn_blocking(move || {
                rebuild_read_only_sync(
                    &keys,
                    &tenant_id,
                    &records,
                    &transitions,
                    &deliveries,
                    &witnesses,
                )
            })
            .await
            .map_err(|_| corrupt("derivation read verification task panicked".to_owned()))??;
            if before
                != self
                    .store
                    .tenant_journal_head(self.tenant_id.as_str())
                    .await?
            {
                continue;
            }
            return Ok(derived);
        }
        Err(corrupt(
            "evidence state changed throughout an authoritative derivation read".to_owned(),
        ))
    }

    fn effective_erasure(&self, record: &EvidenceRecordRef) -> bool {
        matches!(self.view.status(record), Some(LifecycleStatus::Erased))
    }

    async fn durably_erased_set(
        &self,
    ) -> Result<BTreeSet<(&'static str, String)>, EvidencePersistenceError> {
        let mut erased = BTreeSet::new();
        let transitions = self
            .store
            .list_evidence_transitions(self.tenant_id.as_str())
            .await?;
        let deliveries = self
            .store
            .list_evidence_deliveries(self.tenant_id.as_str())
            .await?;
        for row in transitions {
            let entry = decode_transition_entry(&row.transition_bytes)?;
            authenticate_transition_entry(&self.keys, &row, &entry)?;
            authenticate_transition_coordinates_in_map(&deliveries, &row, &entry)?;
            if entry.wire.content.kind == TransitionKind::Erasure {
                erased.insert((
                    record_kind_of(&entry.wire.content.target),
                    row.target_id.clone(),
                ));
            }
        }
        Ok(erased)
    }

    /// Open the authenticated continuity roster for an internal Phase 4 run. Keeping this
    /// crate-private preserves the Phase 3 nondisclosure boundary; no caller receives it.
    pub(crate) async fn derivation_continuity_roster(
        &self,
    ) -> Result<Option<CanonicalContinuityRosterWire>, EvidencePersistenceError> {
        open_continuity_roster(&self.store, &self.keys, &self.tenant_id).await
    }

    /// Authenticate one crate-owned derivation artifact under this ledger's continuity governor.
    /// The artifact is not persisted here and this seam is deliberately crate-private: it exists
    /// only so later derivation phases can consume frozen grouping inputs without accepting a
    /// caller-authored control or reciprocal partition as truth.
    pub(crate) fn verify_derivation_governor_artifact(
        &self,
        tenant_id: &TenantId,
        content_bytes: &[u8],
        signature_hex: &str,
        signature_sha256: &str,
    ) -> Result<(), EvidencePersistenceError> {
        if tenant_id != &self.tenant_id {
            return Err(EvidencePersistenceError::ForeignManifestRefused);
        }
        self.keys.verify_governor_signature(
            tenant_id,
            content_bytes,
            signature_hex,
            signature_sha256,
        )
    }
}

/// Complete one erasure against the store: read the available entry, build the minimal
/// non-reconstructing tombstone, and replace the payload. Idempotent — an already tombstoned
/// record is left exactly as it is, with no second journal event.
async fn complete_erasure<S: EvidenceV2Store>(
    store: &S,
    keys: &EvidenceKeyRegistry,
    tenant_id: &TenantId,
    wire: &EvidenceLifecycleTransitionWire,
    erased_at: u64,
) -> Result<(), EvidencePersistenceError> {
    let target = &wire.content.target;
    let record_kind = record_kind_of(target).to_owned();
    let record_id = record_id_of(target);
    let Some(row) = store
        .get_evidence_record(tenant_id.as_str(), &record_kind, &record_id)
        .await?
    else {
        return Err(corrupt(format!(
            "erasure target {record_kind}/{record_id} is not stored"
        )));
    };
    let EvidencePayload::Available { ref record_bytes } = row.payload else {
        if let EvidencePayload::Erased { tombstone_bytes } = &row.payload {
            let _ = decode_tombstone(tombstone_bytes, keys)?;
        }
        return Ok(());
    };
    let entry = decode_evidence_entry(record_bytes)?;
    authenticate_available_entry(keys, &row, &entry)?;
    authenticate_record_coordinates(store, &row, &entry).await?;
    let envelope = entry.record.envelope();
    let mut tombstone = EvidenceTombstone {
        schema_version: EVIDENCE_TOMBSTONE_SCHEMA.to_owned(),
        record: entry.record.record_ref(),
        content_digest: entry.record.content_digest().to_owned(),
        tenant_id: envelope.tenant_id.clone(),
        application_id: envelope.application_id.clone(),
        actor_handle: envelope.actor_handle.clone(),
        admitted_under: entry.admitted_under.clone(),
        expires_at: envelope.expires_at,
        ingested_at_unix_seconds: entry.ingested_at_unix_seconds,
        upstream_fact: entry.record.upstream_fact(),
        retention: RetentionDisposition::Erased {
            erased_at_unix_seconds: erased_at,
            erasure_transition_id: wire.content.transition_id.clone(),
        },
        attestation_mac: String::new(),
    };
    let attestation_bytes = tombstone_attestation_bytes(&tombstone)?;
    tombstone.attestation_mac = keys.entry_mac(
        &tombstone.admitted_under,
        &tombstone.tenant_id,
        &tombstone.actor_handle,
        &attestation_bytes,
    )?;
    let tombstone_bytes = serde_json::to_vec(&tombstone).map_err(serialization_error)?;
    store
        .erase_evidence_record(&EvidenceErasureRequest {
            tenant_id: tenant_id.as_str().to_owned(),
            record_kind,
            record_id,
            erasure_transition_id: wire.content.transition_id.as_str().to_owned(),
            tombstone_bytes,
        })
        .await?;
    Ok(())
}

/// Refuse an entry whose schema is not the one this release writes before decoding its
/// fields, so an older format is named as such instead of failing on a missing field.
fn require_entry_schema(
    bytes: &[u8],
    artifact: &str,
    expected: &str,
) -> Result<(), EvidencePersistenceError> {
    #[derive(Deserialize)]
    struct Versioned {
        schema_version: String,
    }
    let versioned: Versioned = serde_json::from_slice(bytes)
        .map_err(|error| corrupt(format!("stored {artifact} does not deserialize: {error}")))?;
    if versioned.schema_version != expected {
        return Err(corrupt(format!(
            "stored {artifact} binds schema {}; this release reads only {expected} and refuses \
             earlier formats",
            versioned.schema_version
        )));
    }
    Ok(())
}

fn decode_evidence_entry(bytes: &[u8]) -> Result<PersistedEvidenceEntry, EvidencePersistenceError> {
    require_entry_schema(bytes, "evidence entry", EVIDENCE_PERSISTENCE_ENTRY_SCHEMA)?;
    let entry: PersistedEvidenceEntry = serde_json::from_slice(bytes).map_err(|error| {
        corrupt(format!(
            "stored evidence entry does not deserialize: {error}"
        ))
    })?;
    Ok(entry)
}

fn decode_transition_entry(
    bytes: &[u8],
) -> Result<PersistedTransitionEntry, EvidencePersistenceError> {
    require_entry_schema(bytes, "transition entry", EVIDENCE_TRANSITION_ENTRY_SCHEMA)?;
    serde_json::from_slice(bytes).map_err(|error| {
        corrupt(format!(
            "stored transition entry does not deserialize: {error}"
        ))
    })
}

fn decode_tombstone(
    bytes: &[u8],
    keys: &EvidenceKeyRegistry,
) -> Result<EvidenceTombstone, EvidencePersistenceError> {
    require_entry_schema(bytes, "tombstone", EVIDENCE_TOMBSTONE_SCHEMA)?;
    let tombstone: EvidenceTombstone = serde_json::from_slice(bytes)
        .map_err(|error| corrupt(format!("stored tombstone does not deserialize: {error}")))?;
    authenticate_tombstone(keys, &tombstone)?;
    Ok(tombstone)
}

/// Read one tenant's complete gapless evidence stream. The tenant-scoped sequence must
/// start at 1 and increment by exactly 1 with no gap and no repeat: an excised or
/// reordered middle row means the partition's history was truncated or tampered with,
/// and is refused rather than read past, so a rebuild or manifest derivation can never
/// silently accept a hole. A foreign tenant's event can never legitimately
/// occupy this stream — a row that claims one is store corruption and is refused.
/// Everything rebuild derives from the journal, collected while paging so the full
/// event list is never retained. Only identities and witness digests accumulate; the
/// byte-heavy row payloads stay in the row lists rebuild already holds.
#[derive(Default)]
struct JournalWitnesses {
    sequence_of: BTreeMap<String, u64>,
    records: BTreeSet<(String, String)>,
    transitions: BTreeSet<String>,
    erasures: BTreeSet<(String, String)>,
    record_witness: BTreeMap<(String, String), String>,
    transition_witness: BTreeMap<String, (String, String, String)>,
    erasure_witness: BTreeMap<(String, String), (String, String)>,
    latest_roster_sha256: Option<String>,
}

async fn load_all_evidence_records<S: EvidenceV2Store>(
    store: &S,
    tenant_id: &TenantId,
) -> Result<Vec<ratahq_store::StoredEvidenceRecord>, EvidencePersistenceError> {
    let mut rows = Vec::new();
    let mut after: Option<ratahq_store::EvidenceRecordKey> = None;
    loop {
        let page = store
            .evidence_records_page(
                tenant_id.as_str(),
                after.as_ref(),
                ratahq_store::MAX_EVIDENCE_PAGE_ROWS,
            )
            .await?;
        let short = page.rows.len() < ratahq_store::MAX_EVIDENCE_PAGE_ROWS;
        if let Some(last) = page.rows.last() {
            after = Some(last.key());
        }
        rows.extend(page.rows);
        if short {
            break;
        }
    }
    Ok(rows)
}

async fn load_all_evidence_transitions<S: EvidenceV2Store>(
    store: &S,
    tenant_id: &TenantId,
) -> Result<Vec<ratahq_store::StoredEvidenceTransition>, EvidencePersistenceError> {
    let mut rows = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let page = store
            .evidence_transitions_page(
                tenant_id.as_str(),
                after.as_deref(),
                ratahq_store::MAX_EVIDENCE_PAGE_ROWS,
            )
            .await?;
        let short = page.rows.len() < ratahq_store::MAX_EVIDENCE_PAGE_ROWS;
        if let Some(last) = page.rows.last() {
            after = Some(last.transition_id.clone());
        }
        rows.extend(page.rows);
        if short {
            break;
        }
    }
    Ok(rows)
}

async fn load_all_evidence_deliveries<S: EvidenceV2Store>(
    store: &S,
    tenant_id: &TenantId,
) -> Result<BTreeMap<EvidenceDeliveryKey, String>, EvidencePersistenceError> {
    let mut deliveries = BTreeMap::new();
    let mut after: Option<EvidenceDeliveryKey> = None;
    loop {
        let page = store
            .evidence_deliveries_page(
                tenant_id.as_str(),
                after.as_ref(),
                ratahq_store::MAX_EVIDENCE_PAGE_ROWS,
            )
            .await?;
        let short = page.rows.len() < ratahq_store::MAX_EVIDENCE_PAGE_ROWS;
        if let Some((last_key, _)) = page.rows.last() {
            after = Some(last_key.clone());
        }
        for (key, digest) in page.rows {
            deliveries.insert(key, digest);
        }
        if short {
            break;
        }
    }
    Ok(deliveries)
}

async fn read_journal_witnesses<S: EvidenceV2Store>(
    store: &S,
    tenant_id: &TenantId,
) -> Result<JournalWitnesses, EvidencePersistenceError> {
    let mut witnesses = JournalWitnesses::default();
    let mut after = 0u64;
    // Gapless from 1, checked incrementally: the expected tenant sequence advances per
    // event across page boundaries, so a hole refuses with the same report as a
    // whole-stream read, on the page that contains it.
    let mut expected = 1u64;
    loop {
        let page = store
            .tenant_journal(tenant_id.as_str(), after, JOURNAL_PAGE)
            .await?;
        let short = page.len() < JOURNAL_PAGE;
        for wrapped in &page {
            if wrapped.tenant_sequence != expected {
                return Err(corrupt(format!(
                    "tenant journal is not gapless: expected sequence {expected}, found {}",
                    wrapped.tenant_sequence
                )));
            }
            expected += 1;
            // The tenant stream holds exactly this tenant's evidence events: a row that
            // carries another tenant's identity means the store partitioned a foreign commit
            // into this stream, and the read refuses.
            let event_tenant = wrapped.record.event.tenant_id();
            if event_tenant != tenant_id.as_str() {
                return Err(corrupt(format!(
                    "tenant journal stream holds an event for tenant {event_tenant}"
                )));
            }
            let record = &wrapped.record;
            match &record.event {
                StoreEvent::EvidenceRecordStored {
                    record_kind,
                    record_id,
                    record_sha256,
                    ..
                } => {
                    witnesses
                        .records
                        .insert((record_kind.clone(), record_id.clone()));
                    witnesses.record_witness.insert(
                        (record_kind.clone(), record_id.clone()),
                        record_sha256.clone(),
                    );
                }
                StoreEvent::EvidenceTransitionStored {
                    transition_id,
                    transition_sha256,
                    target_kind,
                    target_id,
                    ..
                } => {
                    witnesses.transitions.insert(transition_id.clone());
                    witnesses
                        .sequence_of
                        .insert(transition_id.clone(), wrapped.tenant_sequence);
                    witnesses.transition_witness.insert(
                        transition_id.clone(),
                        (
                            target_kind.clone(),
                            target_id.clone(),
                            transition_sha256.clone(),
                        ),
                    );
                }
                StoreEvent::EvidenceRecordErased {
                    record_kind,
                    record_id,
                    erasure_transition_id,
                    tombstone_sha256,
                    ..
                } => {
                    witnesses
                        .erasures
                        .insert((record_kind.clone(), record_id.clone()));
                    witnesses.erasure_witness.insert(
                        (record_kind.clone(), record_id.clone()),
                        (erasure_transition_id.clone(), tombstone_sha256.clone()),
                    );
                }
                // R5 C5: track the latest journaled continuity roster digest so
                // `open_continuity_roster` binds stored roster freshness to the journal.
                StoreEvent::ContinuityRosterReplaced { roster_sha256, .. } => {
                    witnesses.latest_roster_sha256 = Some(roster_sha256.clone());
                }
            }
        }
        if let Some(last) = page.last() {
            after = last.tenant_sequence;
        }
        if short {
            break;
        }
    }
    Ok(witnesses)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PendingErasureMode {
    Complete,
    ReadOnly,
}

/// Rebuild the admission view from durable truth: re-verify every stored signature and re-run
/// every Section 6 gate under `keys`, revalidate every available record at its stamped ingestion
/// instant, restore erased records from their tombstones, replay every stored transition in
/// journal order, optionally complete pending erasures, and cross-check rows against the gapless
/// tenant evidence stream in BOTH directions and against the delivery bindings. All reads —
/// rows and journal alike — are scoped to `tenant_id`'s partition, so rebuilding one tenant
/// never scans another's events. A restart is at least as strict as admission: a missing or
/// tampered signature, a failed gate, a resurrected erasure, a journal hole, a stored row without
/// its event, or a journaled event without its row all refuse the rebuild; nothing is validated
/// away. Returns the greatest ingestion time durable in the store — the high water a reopened
/// ledger's own clock must not regress behind.
async fn rebuild<S: EvidenceV2Store>(
    store: &S,
    keys: &EvidenceKeyRegistry,
    tenant_id: &TenantId,
    view: &mut UnifiedEvidenceLedger,
    pending_erasure_mode: PendingErasureMode,
) -> Result<u64, EvidencePersistenceError> {
    let records = load_all_evidence_records(store, tenant_id).await?;
    let transitions = load_all_evidence_transitions(store, tenant_id).await?;
    let deliveries = load_all_evidence_deliveries(store, tenant_id).await?;
    let witnesses = read_journal_witnesses(store, tenant_id).await?;
    let (max_ingested_at, _) = rebuild_from_loaded(
        store,
        keys,
        tenant_id,
        view,
        pending_erasure_mode,
        records,
        &transitions,
        &deliveries,
        witnesses,
    )
    .await?;
    Ok(max_ingested_at)
}

struct ReplayedRows {
    max_ingested_at: u64,
    admitted_entries: Vec<PersistedEvidenceEntry>,
    pending_erasures: Vec<(EvidenceLifecycleTransitionWire, u64)>,
}

/// Pure-CPU half 1 of rebuild: decode, MAC/Ed25519 verify, replay transitions, and collect any
/// pending erasures. Runs synchronously so read-only cut verification can execute on
/// `tokio::task::spawn_blocking` without touching Tokio I/O workers.
fn replay_loaded_rows_sync(
    keys: &EvidenceKeyRegistry,
    _tenant_id: &TenantId,
    view: &mut UnifiedEvidenceLedger,
    records: &[ratahq_store::StoredEvidenceRecord],
    transitions: &[ratahq_store::StoredEvidenceTransition],
    deliveries: &BTreeMap<EvidenceDeliveryKey, String>,
    witnesses: &JournalWitnesses,
) -> Result<ReplayedRows, EvidencePersistenceError> {
    let journal_sequence_of = &witnesses.sequence_of;
    let journaled_transitions = &witnesses.transitions;
    let journal_record_witness = &witnesses.record_witness;
    let journal_transition_witness = &witnesses.transition_witness;
    let journal_erasure_witness = &witnesses.erasure_witness;

    let mut max_ingested_at: u64 = 0;

    // Decode and coordinate-check every row before trusting any of them. Authenticate
    // available entries (signature + keyed metadata MAC) BEFORE comparing journal
    // witnesses: the test overwrite seam recomputes the unkeyed store digest, so a
    // metadata tamper must fail closed on attestation rather than only on the journal.
    let mut available: Vec<(&ratahq_store::StoredEvidenceRecord, PersistedEvidenceEntry)> =
        Vec::new();
    // The workload application each record was admitted under; `None` for operator records.
    let mut workload_owner: BTreeMap<EvidenceRecordRef, Option<ApplicationId>> = BTreeMap::new();
    for row in records {
        match &row.payload {
            EvidencePayload::Available { record_bytes } => {
                let entry = decode_evidence_entry(record_bytes)?;
                let record_ref = entry.record.record_ref();
                if record_kind_of(&record_ref) != row.record_kind
                    || record_id_of(&record_ref) != row.record_id
                {
                    return Err(corrupt(format!(
                        "stored evidence row {}/{} holds an entry naming a different record",
                        row.record_kind, row.record_id
                    )));
                }
                let envelope = entry.record.envelope();
                if store_delivery_key(&DeliveryIdentity::of_envelope(envelope)) != row.delivery {
                    return Err(corrupt(format!(
                        "stored evidence row {}/{} is filed under a delivery identity its \
                         own envelope does not declare",
                        row.record_kind, row.record_id
                    )));
                }
                max_ingested_at = max_ingested_at.max(entry.ingested_at_unix_seconds);
                authenticate_available_entry(keys, row, &entry)?;
                workload_owner.insert(
                    record_ref,
                    entry.admitted_under.workload_application().cloned(),
                );
                available.push((row, entry));
            }
            EvidencePayload::Erased { tombstone_bytes } => {
                let tombstone = decode_tombstone(tombstone_bytes, keys)?;
                let record_ref = tombstone.record.clone();
                if record_kind_of(&record_ref) != row.record_kind
                    || record_id_of(&record_ref) != row.record_id
                {
                    return Err(corrupt(format!(
                        "stored tombstone at {}/{} names a different record",
                        row.record_kind, row.record_id
                    )));
                }
                if tombstone.tenant_id.as_str() != row.delivery.tenant_id {
                    return Err(corrupt(format!(
                        "stored tombstone at {}/{} disagrees with its delivery tenant",
                        row.record_kind, row.record_id
                    )));
                }
                max_ingested_at = max_ingested_at.max(tombstone.ingested_at_unix_seconds);
                // Restore the admission coordinates. Lifecycle status, disputes, and the
                // re-entry budget are re-derived by replaying the stored transitions, which
                // erasure never destroys.
                workload_owner.insert(
                    record_ref.clone(),
                    tombstone.admitted_under.workload_application().cloned(),
                );
                view.restore_record(
                    record_ref,
                    LedgerRecordState {
                        status: LifecycleStatus::Active,
                        content_digest: tombstone.content_digest.clone(),
                        tenant_id: tombstone.tenant_id.clone(),
                        application_id: tombstone.application_id.clone(),
                        submitted_by: tombstone.admitted_under.workload_application().cloned(),
                        actor_handle: tombstone.actor_handle.clone(),
                        expires_at: tombstone.expires_at,
                        re_entries: 0,
                        disputing_handle: None,
                        corrected_by: None,
                        replaces_disputed_of: BTreeSet::new(),
                        lifecycle_revision: 0,
                    },
                );
                if let Some(fact) = tombstone.upstream_fact {
                    view.restore_dependency(fact);
                }
                // The delivery binding survives erasure in the store; the view must agree so
                // a redelivery stays a duplicate, never a resurrection.
                let idempotency_key = unfold_idempotency_key(
                    &row.delivery.idempotency_key,
                    &tombstone.application_id,
                )
                .ok_or_else(|| {
                    corrupt(format!(
                        "stored tombstone at {}/{} is filed under a delivery identity \
                                 outside its application",
                        row.record_kind, row.record_id
                    ))
                })?;
                view.restore_delivery(
                    DeliveryIdentity {
                        tenant_id: tombstone.tenant_id.clone(),
                        application_id: tombstone.application_id.clone(),
                        key_epoch: row.delivery.key_epoch,
                        idempotency_key,
                    },
                    tombstone.content_digest.clone(),
                );
            }
        }
    }

    for row in records {
        let identity = (row.record_kind.clone(), row.record_id.clone());
        match journal_record_witness.get(&identity) {
            Some(digest) if digest == &row.record_sha256 => {}
            Some(_) => {
                return Err(corrupt(format!(
                    "journal witness for evidence record {}/{} does not match the stored row",
                    row.record_kind, row.record_id
                )));
            }
            None => {}
        }
        if let EvidencePayload::Erased { tombstone_bytes } = &row.payload
            && let Some((transition_id, digest)) = journal_erasure_witness.get(&identity)
        {
            let tombstone = decode_tombstone(tombstone_bytes, keys)?;
            let RetentionDisposition::Erased {
                erased_at_unix_seconds,
                erasure_transition_id,
            } = &tombstone.retention
            else {
                return Err(corrupt(format!(
                    "journal erasure witness for {}/{} names a non-erased tombstone",
                    row.record_kind, row.record_id
                )));
            };
            let candidate = transitions
                .iter()
                .find(|candidate| candidate.transition_id == *transition_id);
            let Some(candidate) = candidate else {
                return Err(corrupt(format!(
                    "journal erasure witness for {}/{} names an unknown transition",
                    row.record_kind, row.record_id
                )));
            };
            let entry = decode_transition_entry(&candidate.transition_bytes)?;
            authenticate_transition_coordinates_in_map(deliveries, candidate, &entry)?;
            authenticate_transition_entry(keys, candidate, &entry)?;
            if row.tombstone_sha256.as_ref() != Some(digest)
                || erasure_transition_id.as_str() != transition_id
                || entry.wire.content.kind != TransitionKind::Erasure
                || entry.wire.content.target != tombstone.record
                || candidate.target_kind != row.record_kind
                || candidate.target_id != row.record_id
                || entry.ingested_at_unix_seconds != *erased_at_unix_seconds
            {
                return Err(corrupt(format!(
                    "journal erasure witness for {}/{} does not match the authenticated \
                         erasure transition and stored tombstone",
                    row.record_kind, row.record_id
                )));
            }
        }
    }

    // Replay available records at their stamped ingestion instants. The order is total;
    // resolutions replay last within one instant because they are the only records grounded
    // in other records. A pass that admits nothing while work remains means the history is
    // dependency-incomplete, which is refused rather than skipped.
    available.sort_by(|left, right| {
        (
            left.1.ingested_at_unix_seconds,
            left.1.record.replay_rank(),
            &left.0.record_kind,
            &left.0.record_id,
        )
            .cmp(&(
                right.1.ingested_at_unix_seconds,
                right.1.record.replay_rank(),
                &right.0.record_kind,
                &right.0.record_id,
            ))
    });
    let mut admitted_entries: Vec<PersistedEvidenceEntry> = Vec::with_capacity(available.len());
    let mut pending = available;
    loop {
        if pending.is_empty() {
            break;
        }
        let before = pending.len();
        let mut deferred = Vec::new();
        for (row, entry) in pending {
            if view
                .delivery_binding(&DeliveryIdentity::of_envelope(entry.record.envelope()))
                .is_some()
            {
                return Err(corrupt(
                    "two stored evidence records share one delivery identity".to_owned(),
                ));
            }
            // Signature and metadata attestation were checked at decode, before journal
            // witnesses, so a metadata tamper cannot hide behind an unkeyed digest rewrite.
            // C-D: re-run the Section 6 field-class gate against the prefix view. Grounding a
            // declared independence dependency may need a record that replays later within the
            // same instant, so that one refusal defers like an unknown target; every other gate
            // refusal (propagated provenance, a bound, a purpose conflict) is hard.
            match gate_field_classes(
                view,
                &entry.provenance,
                &entry.authority,
                &entry.protected_references,
                entry.record.upstream_fact().as_ref(),
                entry.record.record_kind_static(),
            ) {
                Ok(()) => {}
                Err(EvidencePersistenceError::UnknownAuthorityDependency) => {
                    deferred.push((row, entry));
                    continue;
                }
                Err(error) => {
                    return Err(corrupt(format!(
                        "stored evidence record {}/{} fails Section 6 re-gating: {error}",
                        row.record_kind, row.record_id
                    )));
                }
            }
            match entry.record.admit_into(
                view,
                entry.ingested_at_unix_seconds,
                entry.admitted_under.authority(),
            ) {
                Ok(DeliveryOutcome::Accepted) => {
                    admitted_entries.push(entry);
                }
                Ok(DeliveryOutcome::DuplicateDelivery) => {
                    return Err(corrupt(
                        "a stored evidence record replayed as a duplicate delivery".to_owned(),
                    ));
                }
                // The only ordering-sensitive refusal: a resolution whose targets replay
                // later within the same ingestion instant.
                Err(EvidenceContractError::UnknownRecord) => deferred.push((row, entry)),
                Err(error) => {
                    return Err(corrupt(format!(
                        "stored evidence record {}/{} fails revalidation: {error}",
                        row.record_kind, row.record_id
                    )));
                }
            }
        }
        if deferred.len() == before {
            return Err(corrupt(
                "stored evidence history is dependency-incomplete and cannot be rebuilt".to_owned(),
            ));
        }
        pending = deferred;
    }

    // Decode transitions and replay them at their stamped instants. The state machine may
    // need several passes when same-instant transitions replay out of their original order;
    // a pass without progress means the history is inconsistent and is refused.
    let mut transition_entries: Vec<(
        &ratahq_store::StoredEvidenceTransition,
        PersistedTransitionEntry,
    )> = Vec::new();
    for row in transitions {
        let entry = decode_transition_entry(&row.transition_bytes)?;
        authenticate_transition_coordinates_in_map(deliveries, row, &entry)?;
        // C-A: refuse any stored transition with no journal event BEFORE replay. A transition
        // row the journal never recorded was injected, not admitted, and must not reorder or
        // mutate the rebuilt view.
        if !journaled_transitions.contains(&row.transition_id) {
            return Err(corrupt(format!(
                "stored transition {} has no journal event",
                row.transition_id
            )));
        }
        authenticate_transition_entry(keys, row, &entry)?;
        max_ingested_at = max_ingested_at.max(entry.ingested_at_unix_seconds);
        transition_entries.push((row, entry));
    }
    for row in transitions {
        match journal_transition_witness.get(&row.transition_id) {
            Some((target_kind, target_id, digest))
                if target_kind == &row.target_kind
                    && target_id == &row.target_id
                    && digest == &row.transition_sha256 => {}
            Some(_) => {
                return Err(corrupt(format!(
                    "journal witness for transition {} does not match the stored row",
                    row.transition_id
                )));
            }
            None => {}
        }
    }
    // C-A: replay in journal order, not by a caller-chosen identifier. Two transitions stamped
    // in the same ingestion second replay in the exact order the journal recorded them, so a
    // legitimate same-second history rebuilds identically to live state whatever its
    // identifiers happen to sort to. Every transition was checked to have a journal event above,
    // so the sequence lookup always resolves.
    transition_entries.sort_by_key(|(row, _)| journal_sequence_of[&row.transition_id]);
    // Retain the erasure transitions before the replay loop consumes the decoded rows: a
    // pending erasure (an erasure transition that survived a crash before its tombstone was
    // written) still needs its wire and stamped instant to finish the tombstone.
    let erasure_entries: Vec<PersistedTransitionEntry> = transition_entries
        .iter()
        .filter(|(_, entry)| entry.wire.content.kind == TransitionKind::Erasure)
        .map(|(_, entry)| entry.clone())
        .collect();

    let mut pending = transition_entries;
    loop {
        if pending.is_empty() {
            break;
        }
        let before = pending.len();
        let mut deferred = Vec::new();
        for (row, entry) in pending {
            let state = view
                .record_state(&entry.wire.content.target)
                .ok_or_else(|| {
                    corrupt(format!(
                        "stored transition {} targets a record that did not rebuild",
                        row.transition_id
                    ))
                })?;
            if state.lifecycle_revision != entry.expected_lifecycle_revision {
                return Err(EvidencePersistenceError::LifecycleRevisionConflict {
                    expected: entry.expected_lifecycle_revision,
                    found: state.lifecycle_revision,
                });
            }
            let workload_target_owned =
                entry
                    .admitted_under
                    .workload_application()
                    .is_none_or(|application| {
                        workload_owner.get(&entry.wire.content.target)
                            == Some(&Some(application.clone()))
                    });
            if entry.application_id != state.application_id || !workload_target_owned {
                return Err(corrupt(format!(
                    "stored transition {} targets a record outside its authority",
                    row.transition_id
                )));
            }
            if view
                .delivery_binding(&DeliveryIdentity::of_transition(state, &entry.wire.content))
                .is_some()
            {
                return Err(corrupt(
                    "two stored transitions share one delivery identity".to_owned(),
                ));
            }
            match view.apply_transition_under(
                entry.wire.clone(),
                entry.ingested_at_unix_seconds,
                entry.admitted_under.authority(),
            ) {
                Ok(_) => {
                    let found = view
                        .lifecycle_revision(&entry.wire.content.target)
                        .unwrap_or(0);
                    if found != entry.resulting_lifecycle_revision {
                        return Err(EvidencePersistenceError::LifecycleRevisionConflict {
                            expected: entry.resulting_lifecycle_revision,
                            found,
                        });
                    }
                }
                Err(EvidenceContractError::TransitionForbidden) => {
                    deferred.push((row, entry));
                }
                Err(error) => {
                    return Err(corrupt(format!(
                        "stored transition {} fails replay: {error}",
                        row.transition_id
                    )));
                }
            }
        }
        if deferred.len() == before {
            return Err(corrupt(
                "stored transition history cannot be replayed in journal order".to_owned(),
            ));
        }
        pending = deferred;
    }

    // C-C: after replay, every row's rebuilt status must agree with its payload variant, and
    // BOTH variants are inspected — not only the available ones. An erased row whose erasure
    // transition replayed ends Erased; an erased row that ended anything else is a resurrection
    // (its authoritative transition was deleted out from under it) and is refused rather than
    // served as Active. An available row the replay marked Erased is a pending erasure — the
    // tombstone write never landed before a crash — and is completed here so a reopened ledger
    // is byte-equivalent to the path that never crashed.
    let mut pending_erasures = Vec::new();
    for row in records {
        let record_ref = match &row.payload {
            EvidencePayload::Available { record_bytes } => {
                decode_evidence_entry(record_bytes)?.record.record_ref()
            }
            EvidencePayload::Erased { tombstone_bytes } => {
                decode_tombstone(tombstone_bytes, keys)?.record.clone()
            }
        };
        let rebuilt_lifecycle_revision = view
            .lifecycle_revision(&record_ref)
            .ok_or(EvidencePersistenceError::LedgerViewDiverged)?;
        if row.lifecycle_revision != rebuilt_lifecycle_revision {
            return Err(EvidencePersistenceError::LifecycleRevisionConflict {
                expected: row.lifecycle_revision,
                found: rebuilt_lifecycle_revision,
            });
        }
        let status = view.status(&record_ref);
        match &row.payload {
            EvidencePayload::Erased { .. } => {
                if status != Some(LifecycleStatus::Erased) {
                    return Err(corrupt(format!(
                        "erased evidence record {}/{} did not rebuild to an erased status",
                        row.record_kind, row.record_id
                    )));
                }
                if !erasure_entries
                    .iter()
                    .any(|candidate| candidate.wire.content.target == record_ref)
                {
                    return Err(corrupt(format!(
                        "erased evidence record {}/{} has no stored erasure transition",
                        row.record_kind, row.record_id
                    )));
                }
            }
            EvidencePayload::Available { .. } => {
                if status != Some(LifecycleStatus::Erased) {
                    continue;
                }
                let erasure = erasure_entries
                    .iter()
                    .filter(|candidate| candidate.wire.content.target == record_ref)
                    .max_by_key(|candidate| candidate.ingested_at_unix_seconds)
                    .ok_or_else(|| {
                        corrupt(format!(
                            "stored record {}/{} is erased in the rebuilt view but has no stored \
                             erasure transition",
                            row.record_kind, row.record_id
                        ))
                    })?;
                pending_erasures.push((erasure.wire.clone(), erasure.ingested_at_unix_seconds));
            }
        }
    }
    Ok(ReplayedRows {
        max_ingested_at,
        admitted_entries,
        pending_erasures,
    })
}

/// Pure-CPU half 2 of rebuild: bidirectional journal cross-check, delivery binding witness check,
/// C6 delivery count equality, and derivation record assembly.
#[allow(clippy::too_many_arguments)]
fn crosscheck_and_derive_sync(
    view: &UnifiedEvidenceLedger,
    records: &[ratahq_store::StoredEvidenceRecord],
    transitions: &[ratahq_store::StoredEvidenceTransition],
    deliveries: &BTreeMap<EvidenceDeliveryKey, String>,
    journaled_records: &BTreeSet<(String, String)>,
    journaled_transitions: &BTreeSet<String>,
    journaled_erasures: &BTreeSet<(String, String)>,
    admitted_entries: Vec<PersistedEvidenceEntry>,
) -> Result<Vec<DerivationLedgerRecord>, EvidencePersistenceError> {
    // Cross-check the rebuilt rows against the gapless journal in BOTH directions. Forward:
    // every stored record and transition has the journal event its write produced, and every
    // erased row has its erasure event. Reverse (C-C): every journaled record, transition, and
    // erasure event has a corresponding stored row, so a row deleted out from under a surviving
    // event — the erased-record resurrection — is caught rather than silently dropping the
    // record from the rebuilt set. The journal was read once up front and the records re-read
    // after any pending erasure completed, so the two sides align.
    for row in records {
        let identity = (row.record_kind.clone(), row.record_id.clone());
        if !journaled_records.contains(&identity) {
            return Err(corrupt(format!(
                "stored evidence record {}/{} has no journal event",
                row.record_kind, row.record_id
            )));
        }
        if matches!(row.payload, EvidencePayload::Erased { .. })
            && !journaled_erasures.contains(&identity)
        {
            return Err(corrupt(format!(
                "erased evidence record {}/{} has no erasure journal event",
                row.record_kind, row.record_id
            )));
        }
    }
    for row in transitions {
        if !journaled_transitions.contains(&row.transition_id) {
            return Err(corrupt(format!(
                "stored transition {} has no journal event",
                row.transition_id
            )));
        }
    }
    let stored_records: BTreeSet<(String, String)> = records
        .iter()
        .map(|row| (row.record_kind.clone(), row.record_id.clone()))
        .collect();
    for identity in journaled_records {
        if !stored_records.contains(identity) {
            return Err(corrupt(format!(
                "journal records evidence record {}/{} with no stored row",
                identity.0, identity.1
            )));
        }
    }
    let stored_transitions: BTreeSet<&str> = transitions
        .iter()
        .map(|row| row.transition_id.as_str())
        .collect();
    for transition_id in journaled_transitions {
        if !stored_transitions.contains(transition_id.as_str()) {
            return Err(corrupt(format!(
                "journal records transition {transition_id} with no stored row"
            )));
        }
    }
    for identity in journaled_erasures {
        let erased = records.iter().any(|row| {
            row.record_kind == identity.0
                && row.record_id == identity.1
                && matches!(row.payload, EvidencePayload::Erased { .. })
        });
        if !erased {
            return Err(corrupt(format!(
                "journal records an erasure for {}/{} with no erased row",
                identity.0, identity.1
            )));
        }
    }

    // Cross-check the rebuilt view against the store's delivery bindings and row counts. The
    // store binds each delivery identity to the digest of the exact bytes it holds; every row
    // must still resolve to its own witness, and the store's delivery map and view must each
    // hold one delivery binding per record and transition (R5 C6), or the two have diverged
    // and the rebuild is refused rather than partially served.
    if deliveries.len() != records.len() + transitions.len() {
        return Err(corrupt(format!(
            "stored evidence delivery bindings count ({}) disagrees with records ({}) + transitions ({})",
            deliveries.len(),
            records.len(),
            transitions.len()
        )));
    }
    for row in records {
        let bound = deliveries.get(&row.delivery).map(String::as_str);
        if bound != Some(row.record_sha256.as_str()) {
            return Err(corrupt(format!(
                "stored evidence record {}/{} delivery binding disagrees with its witness",
                row.record_kind, row.record_id
            )));
        }
    }
    for row in transitions {
        let bound = deliveries.get(&row.delivery).map(String::as_str);
        if bound != Some(row.transition_sha256.as_str()) {
            return Err(corrupt(format!(
                "stored transition {} delivery binding disagrees with its witness",
                row.transition_id
            )));
        }
    }
    if view.record_count() != records.len() {
        return Err(corrupt(
            "rebuilt view holds a different number of records than the store".to_owned(),
        ));
    }
    if view.delivery_count() != records.len() + transitions.len() {
        return Err(corrupt(
            "rebuilt view holds a different number of delivery bindings than the store".to_owned(),
        ));
    }
    let mut derived = Vec::with_capacity(admitted_entries.len());
    for entry in admitted_entries {
        let reference = entry.record.record_ref();
        let status = view
            .opinion_status(&reference)
            .ok_or(EvidencePersistenceError::LedgerViewDiverged)?;
        if status == LifecycleStatus::Erased {
            continue;
        }
        derived.push(DerivationLedgerRecord {
            ingested_at_unix_seconds: entry.ingested_at_unix_seconds,
            provenance: entry.provenance,
            authority: entry.authority,
            protected_references: entry.protected_references,
            record: entry.record,
            status,
        });
    }
    derived.sort_by_key(|record| record.record.record_ref());
    Ok(derived)
}

#[allow(clippy::too_many_arguments)]
async fn rebuild_from_loaded<S: EvidenceV2Store>(
    store: &S,
    keys: &EvidenceKeyRegistry,
    tenant_id: &TenantId,
    view: &mut UnifiedEvidenceLedger,
    pending_erasure_mode: PendingErasureMode,
    records: Vec<ratahq_store::StoredEvidenceRecord>,
    transitions: &[ratahq_store::StoredEvidenceTransition],
    deliveries: &BTreeMap<EvidenceDeliveryKey, String>,
    witnesses: JournalWitnesses,
) -> Result<(u64, Vec<DerivationLedgerRecord>), EvidencePersistenceError> {
    let replayed = replay_loaded_rows_sync(
        keys,
        tenant_id,
        view,
        &records,
        transitions,
        deliveries,
        &witnesses,
    )?;
    let mut tombstoned = false;
    if pending_erasure_mode == PendingErasureMode::Complete {
        for (erasure_wire, ingested_at) in &replayed.pending_erasures {
            complete_erasure(store, keys, tenant_id, erasure_wire, *ingested_at).await?;
            tombstoned = true;
        }
    }
    // Ray1: re-read the records when the pending-erasure loop tombstoned any, so the journal
    // cross-check below sees the rows it just erased rather than the pre-completion snapshot.
    let (records, journaled_erasures) = if tombstoned {
        let records = load_all_evidence_records(store, tenant_id).await?;
        let witnesses = read_journal_witnesses(store, tenant_id).await?;
        (records, witnesses.erasures)
    } else {
        (records, witnesses.erasures)
    };
    let derived = crosscheck_and_derive_sync(
        view,
        &records,
        transitions,
        deliveries,
        &witnesses.records,
        &witnesses.transitions,
        &journaled_erasures,
        replayed.admitted_entries,
    )?;
    Ok((replayed.max_ingested_at, derived))
}

/// Pure-CPU read-only rebuild for execution on `tokio::task::spawn_blocking`.
fn rebuild_read_only_sync(
    keys: &EvidenceKeyRegistry,
    tenant_id: &TenantId,
    records: &[ratahq_store::StoredEvidenceRecord],
    transitions: &[ratahq_store::StoredEvidenceTransition],
    deliveries: &BTreeMap<EvidenceDeliveryKey, String>,
    witnesses: &JournalWitnesses,
) -> Result<(u64, Vec<DerivationLedgerRecord>), EvidencePersistenceError> {
    let mut view = UnifiedEvidenceLedger::new();
    let replayed = replay_loaded_rows_sync(
        keys,
        tenant_id,
        &mut view,
        records,
        transitions,
        deliveries,
        witnesses,
    )?;
    let derived = crosscheck_and_derive_sync(
        &view,
        records,
        transitions,
        deliveries,
        &witnesses.records,
        &witnesses.transitions,
        &witnesses.erasures,
        replayed.admitted_entries,
    )?;
    Ok((replayed.max_ingested_at, derived))
}

/// Rebuild only from a journal-stable cut. Store adapters make each transition row, delivery
/// binding, record revision, and journal event atomic, while this sandwich prevents an opener
/// from combining two separately observed committed cuts.
async fn rebuild_fresh_stable_with_mode<S: EvidenceV2Store>(
    store: &S,
    keys: &EvidenceKeyRegistry,
    tenant_id: &TenantId,
    pending_erasure_mode: PendingErasureMode,
) -> Result<(UnifiedEvidenceLedger, u64, u64), EvidencePersistenceError> {
    for _ in 0..3 {
        // Stability guard on the tenant stream's high water: the tenant-scoped
        // sequence is gapless and append-only, so equal waters mean the identical
        // tenant history. Unrelated commits — other tenants' evidence, service
        // snapshots — never move the water, so a routine commit elsewhere can no
        // longer churn a rebuild into an unbounded retry.
        let before = store.tenant_journal_high_water(tenant_id.as_str()).await?;
        let mut view = UnifiedEvidenceLedger::new();
        let rebuilt = rebuild(store, keys, tenant_id, &mut view, pending_erasure_mode).await;
        let after = store.tenant_journal_high_water(tenant_id.as_str()).await?;
        if before != after {
            continue;
        }
        let max_ingested_at = rebuilt?;
        return Ok((view, max_ingested_at, after));
    }
    Err(corrupt(
        "evidence state changed throughout an authoritative rebuild".to_owned(),
    ))
}

async fn rebuild_fresh_stable<S: EvidenceV2Store>(
    store: &S,
    keys: &EvidenceKeyRegistry,
    tenant_id: &TenantId,
) -> Result<(UnifiedEvidenceLedger, u64, u64), EvidencePersistenceError> {
    rebuild_fresh_stable_with_mode(store, keys, tenant_id, PendingErasureMode::Complete).await
}

async fn rebuild_fresh_read_only_stable<S: EvidenceV2Store>(
    store: &S,
    keys: &EvidenceKeyRegistry,
    tenant_id: &TenantId,
) -> Result<(UnifiedEvidenceLedger, u64, u64), EvidencePersistenceError> {
    rebuild_fresh_stable_with_mode(store, keys, tenant_id, PendingErasureMode::ReadOnly).await
}

/// Authenticate and replay durable truth without turning a read into erasure cleanup. Pending
/// erasures remain represented as Erased in the fresh lifecycle view, while all replay, journal,
/// witness, and delivery-binding cross-checks still run.
async fn rebuild_fresh_read_only<S: EvidenceV2Store>(
    store: &S,
    keys: &EvidenceKeyRegistry,
    tenant_id: &TenantId,
) -> Result<(UnifiedEvidenceLedger, u64), EvidencePersistenceError> {
    let mut view = UnifiedEvidenceLedger::new();
    let max_ingested_at = rebuild(
        store,
        keys,
        tenant_id,
        &mut view,
        PendingErasureMode::ReadOnly,
    )
    .await?;
    Ok((view, max_ingested_at))
}

/// Open one journal-stable, read-only authenticated derivation cut across `tenant_id`'s
/// evidence stream: load records, transitions, deliveries, journal witnesses, and continuity
/// roster via keyset-paged store reads in one stable cut, run full read-only rebuild validation
/// off the Tokio I/O workers via `tokio::task::spawn_blocking`, and seal the state manifest
/// from the same cut's coordinates.
pub(crate) async fn open_authenticated_derivation_cut<S, F>(
    store: &S,
    keys: &EvidenceKeyRegistry,
    tenant_id: &TenantId,
    sign: F,
) -> Result<AuthenticatedDerivationCut, EvidencePersistenceError>
where
    S: EvidenceV2Store,
    F: FnOnce(&[u8]) -> String,
{
    for _ in 0..3 {
        let before = store.tenant_journal_high_water(tenant_id.as_str()).await?;
        let records = load_all_evidence_records(store, tenant_id).await?;
        let transitions = load_all_evidence_transitions(store, tenant_id).await?;
        let deliveries = load_all_evidence_deliveries(store, tenant_id).await?;
        let witnesses = read_journal_witnesses(store, tenant_id).await?;
        let roster = open_continuity_roster_with_witness(
            store,
            keys,
            tenant_id,
            witnesses.latest_roster_sha256.as_deref(),
        )
        .await?;
        let keys_cloned = keys.clone();
        let tenant_cloned = tenant_id.clone();
        let verified = tokio::task::spawn_blocking(move || {
            let record_coordinates: Vec<ratahq_store::StoredEvidenceRecordCoordinate> =
                records.iter().map(Into::into).collect();
            let transition_coordinates: Vec<ratahq_store::StoredEvidenceTransitionCoordinate> =
                transitions.iter().map(Into::into).collect();
            let coordinates = compute_state_coordinates(
                before,
                &record_coordinates,
                &transition_coordinates,
                &deliveries,
            );
            let rebuilt = rebuild_read_only_sync(
                &keys_cloned,
                &tenant_cloned,
                &records,
                &transitions,
                &deliveries,
                &witnesses,
            );
            (coordinates, rebuilt)
        })
        .await
        .map_err(|_| corrupt("derivation cut verification task panicked".to_owned()))?;
        let after = store.tenant_journal_high_water(tenant_id.as_str()).await?;
        if before != after {
            continue;
        }
        let (coordinates, rebuilt) = verified;
        let (_, derived) = rebuilt?;
        let coordinates = coordinates?;
        let mut manifest = EvidenceStateManifest {
            schema_version: EVIDENCE_STATE_MANIFEST_SCHEMA.to_owned(),
            tenant_id: tenant_id.clone(),
            tenant_evidence_revision: coordinates.tenant_evidence_revision,
            record_count: coordinates.record_count,
            transition_count: coordinates.transition_count,
            delivery_count: coordinates.delivery_count,
            state_digest: coordinates.state_digest,
            signature_hex: String::new(),
        };
        let seal_bytes = manifest.seal_bytes()?;
        manifest.signature_hex = sign(&seal_bytes);
        let manifest_bytes = serde_json::to_vec(&manifest).map_err(serialization_error)?;
        let manifest_digest = sha256_hex(&manifest_bytes);
        return Ok(AuthenticatedDerivationCut {
            tenant_id: tenant_id.clone(),
            tenant_evidence_revision: coordinates.tenant_evidence_revision,
            records: derived,
            roster,
            manifest_digest,
        });
    }
    Err(corrupt(
        "evidence state changed throughout an authoritative derivation cut".to_owned(),
    ))
}

/// Reuse a tenant's authenticated cut only while its tenant journal head is unchanged. The
/// stream is append-only, so an equal head means the cut still describes the current tenant
/// history; misses serialize behind a per-tenant single-flight gate and verify on
/// `tokio::task::spawn_blocking`, with bounded LRU eviction across tenants.
pub(crate) async fn open_authenticated_derivation_cut_cached<S, F>(
    store: &S,
    cache: &DerivationCutCache,
    keys: &EvidenceKeyRegistry,
    tenant_id: &TenantId,
    sign: F,
) -> Result<Arc<AuthenticatedDerivationCut>, EvidencePersistenceError>
where
    S: EvidenceV2Store,
    F: FnOnce(&[u8]) -> String,
{
    let head = store.tenant_journal_head(tenant_id.as_str()).await?;
    {
        let mut state = cache
            .state
            .lock()
            .map_err(|_| corrupt("authenticated derivation cut cache lock poisoned".to_owned()))?;
        if let Some(cached) = state.get_at_head(tenant_id, head) {
            EVIDENCE_CUT_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
            return Ok(cached);
        }
    }

    let gate = cache.single_flight_gate(tenant_id, head)?;
    let _guard = gate.lock().await;

    // Re-check under single-flight: another caller for this tenant may have populated the cut
    // while we waited on the gate.
    let head = store.tenant_journal_head(tenant_id.as_str()).await?;
    {
        let mut state = cache
            .state
            .lock()
            .map_err(|_| corrupt("authenticated derivation cut cache lock poisoned".to_owned()))?;
        if let Some(cached) = state.get_at_head(tenant_id, head) {
            EVIDENCE_CUT_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
            return Ok(cached);
        }
    }

    EVIDENCE_CUT_CACHE_MISSES.fetch_add(1, Ordering::Relaxed);
    let cut = Arc::new(open_authenticated_derivation_cut(store, keys, tenant_id, sign).await?);
    let mut state = cache
        .state
        .lock()
        .map_err(|_| corrupt("authenticated derivation cut cache lock poisoned".to_owned()))?;
    state.insert(tenant_id.clone(), Arc::clone(&cut));
    Ok(cut)
}

#[path = "evidence_continuity.rs"]
mod continuity;
pub(crate) use continuity::derivation_control_group_id;
pub use continuity::{
    CanonicalContinuityRosterContent, CanonicalContinuityRosterWire, ContinuityDisposition,
    ContinuityEntry, ControlBudgetView, ControlGroupId, EvidenceStateManifest, InspectionRequestor,
    publish_continuity_roster, shared_control_budget, verify_protected_content,
};
use continuity::{authorize_inspection, compute_state_coordinates, current_state_coordinates};
use continuity::{open_continuity_roster, open_continuity_roster_with_witness};

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::context_contracts::{
        ContextId, PortabilityDefault, RegisteredEventType, RoomId, VocabularyPackId,
    };
    use crate::evidence_contracts::{
        EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA, EventId, EvidenceContextRef,
        EvidenceLifecycleTransitionContent, SuccessorRef, TYPED_INTERACTION_EVENT_SCHEMA,
        TypedInteractionEventContent,
    };
    use ed25519_dalek::{Signer, SigningKey};
    use ratahq_engine::OperatorPrincipal;
    use ratahq_store::{
        InMemoryStore, JournalRecord, SnapshotRevision, StoredEvidenceRecord,
        StoredEvidenceTransition, TenantJournalRecord,
    };
    use std::sync::atomic::{AtomicBool, AtomicUsize};

    const NOW: u64 = 1_000;

    fn must<T, E: fmt::Debug>(result: Result<T, E>) -> T {
        match result {
            Ok(value) => value,
            Err(error) => panic!("unexpected error: {error:?}"),
        }
    }

    /// One store commit outside every tenant's evidence stream: a service authority commit
    /// (every service command, token exchange included, is one). It journals nothing.
    async fn commit_service_head(store: &InMemoryStore) {
        use ratahq_store::ServiceStateStore;
        let operator = OperatorPrincipal::new("operator-principal").unwrap();
        let expected = store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .map(|head| head.revision);
        store
            .commit_authority(
                &operator,
                ratahq_store::AuthorityCommit {
                    head: &ratahq_store::SealedServiceSnapshot {
                        snapshot_bytes: b"service-head".to_vec(),
                    },
                    expected,
                    entities: &[],
                    token_inserts: &[],
                    token_deletes: &[],
                    operation: None,
                },
            )
            .await
            .unwrap();
    }

    fn id<T, E: fmt::Debug>(value: &str, constructor: impl FnOnce(String) -> Result<T, E>) -> T {
        must(constructor(value.to_owned()))
    }

    fn encode_hex(bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            out.push_str(&format!("{byte:02x}"));
        }
        out
    }

    /// A deterministic injected clock that always reads `now`. Ingestion time is ledger-stamped
    /// from exactly one injected clock (W-H), so a test drives a fixed instant through this
    /// rather than passing `now` to admit/submit_transition.
    fn clock_at(now: u64) -> EvidenceClock {
        Arc::new(move || now)
    }

    fn signing_key(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    fn verifying(key: &SigningKey) -> [u8; 32] {
        key.verifying_key().to_bytes()
    }

    fn tenant() -> TenantId {
        must(TenantId::new("tenant-1"))
    }

    fn app() -> ApplicationId {
        must(ApplicationId::new("application-1"))
    }

    fn ctx_ref() -> EvidenceContextRef {
        EvidenceContextRef {
            context_id: id("testing", ContextId::new),
            vocabulary_pack_id: id("esco", VocabularyPackId::new),
            vocabulary_pack_version: 1,
        }
    }

    fn envelope_with(
        actor: &str,
        key: &str,
        visibility: VisibilityDefault,
        portability: PortabilityDefault,
    ) -> EvidenceEnvelope {
        EvidenceEnvelope {
            tenant_id: tenant(),
            application_id: app(),
            actor_handle: id(actor, MembershipHandle::new),
            idempotency_key: id(key, IdempotencyKey::new),
            key_epoch: 1,
            contexts: BTreeSet::from([ctx_ref()]),
            visibility,
            portability,
            occurred_at: 900,
            expires_at: 2_000,
        }
    }

    fn envelope(actor: &str, key: &str) -> EvidenceEnvelope {
        envelope_with(
            actor,
            key,
            VisibilityDefault::ApplicationLocal,
            PortabilityDefault::ApplicationLocal,
        )
    }

    fn event_ref(value: &str) -> EvidenceRecordRef {
        EvidenceRecordRef::Event(id(value, EventId::new))
    }

    fn signed_event_wire(
        event_id: &str,
        actor: &str,
        key: &str,
        fact: &str,
        signing: &SigningKey,
    ) -> (TypedInteractionEventWire, String) {
        signed_event_wire_in(envelope(actor, key), event_id, fact, signing)
    }

    fn signed_event_wire_in(
        envelope: EvidenceEnvelope,
        event_id: &str,
        fact: &str,
        signing: &SigningKey,
    ) -> (TypedInteractionEventWire, String) {
        let content = TypedInteractionEventContent {
            event_id: id(event_id, EventId::new),
            envelope,
            subject_handle: id("subject-1", MembershipHandle::new),
            room_id: id("room-1", RoomId::new),
            event_type: id("accepted-contribution", RegisteredEventType::new),
            upstream_fact: id(fact, UpstreamFactId::new),
        };
        let content_bytes = serde_json::to_vec(&content).unwrap();
        let content_digest = sha256_hex(&content_bytes);
        let signature = signing.sign(&content_bytes);
        let signature_bytes = signature.to_bytes();
        let wire = TypedInteractionEventWire {
            schema_version: TYPED_INTERACTION_EVENT_SCHEMA.to_owned(),
            content,
            signature_sha256: sha256_hex(&signature_bytes),
            content_digest,
        };
        (wire, encode_hex(&signature_bytes))
    }

    fn signed_transition_wire(
        transition_id: &str,
        actor: &str,
        key: &str,
        target: EvidenceRecordRef,
        kind: TransitionKind,
        predecessor_digest: &str,
        signing: &SigningKey,
    ) -> (EvidenceLifecycleTransitionWire, String) {
        let content = EvidenceLifecycleTransitionContent {
            transition_id: id(transition_id, TransitionId::new),
            actor_handle: id(actor, MembershipHandle::new),
            idempotency_key: id(key, IdempotencyKey::new),
            key_epoch: 1,
            target,
            kind,
            predecessor_digest: predecessor_digest.to_owned(),
            justification: Some("Accountable lifecycle action".to_owned()),
            successor: None,
            occurred_at: 950,
            expires_at: 2_000,
        };
        let content_bytes = serde_json::to_vec(&content).unwrap();
        let content_digest = sha256_hex(&content_bytes);
        let signature = signing.sign(&content_bytes);
        let signature_bytes = signature.to_bytes();
        let wire = EvidenceLifecycleTransitionWire {
            schema_version: EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA.to_owned(),
            content,
            signature_sha256: sha256_hex(&signature_bytes),
            content_digest,
        };
        (wire, encode_hex(&signature_bytes))
    }

    fn provenance(channel: ProvenanceChannel) -> EvidenceProvenance {
        EvidenceProvenance {
            channel,
            source_application_id: app(),
            observation_opportunity_id: id("opp-1", ObservationOpportunityId::new),
        }
    }

    fn authority(purposes: &[&str]) -> RecordAuthorityDeclaration {
        RecordAuthorityDeclaration {
            purposes: purposes
                .iter()
                .map(|purpose| id(purpose, RegisteredPurposeId::new))
                .collect(),
            conflicts: BTreeSet::new(),
            independence_dependencies: BTreeSet::new(),
        }
    }

    fn default_submission(
        wire: TypedInteractionEventWire,
        signature_hex: String,
    ) -> EvidenceSubmission<TypedInteractionEventWire> {
        EvidenceSubmission {
            wire,
            signature_hex,
            provenance: provenance(ProvenanceChannel::DirectObservation),
            authority: authority(&["capability-evidence"]),
            protected_references: Vec::new(),
            retention: RetentionPolicy::RetainedUntilExpiry,
        }
    }

    const TEST_ATTESTATION_SECRET: [u8; 32] = [
        0x5a, 0x11, 0x7c, 0x03, 0x9e, 0x42, 0xd8, 0x67, 0x2b, 0xf0, 0x15, 0xa9, 0x3c, 0x88, 0x51,
        0xe6, 0x0d, 0x74, 0xbb, 0x29, 0x93, 0x4f, 0xc1, 0x6a, 0xd2, 0x38, 0x7e, 0x05, 0xac, 0x61,
        0x1f, 0xe9,
    ];

    fn attested_keys() -> EvidenceKeyRegistry {
        let mut keys = EvidenceKeyRegistry::new();
        keys.establish_attestation_secret(TEST_ATTESTATION_SECRET)
            .unwrap();
        keys
    }

    fn registry(signers: &[(&str, &SigningKey)]) -> EvidenceKeyRegistry {
        let mut keys = attested_keys();
        for (actor, signing) in signers {
            keys.establish_signer(
                tenant(),
                id(actor, MembershipHandle::new),
                verifying(signing),
            )
            .unwrap();
        }
        keys
    }

    fn roster_entry(
        handle: &str,
        group: &str,
        disposition: ContinuityDisposition,
    ) -> ContinuityEntry {
        ContinuityEntry {
            membership_handle: id(handle, MembershipHandle::new),
            control_group_id: id(group, ControlGroupId::new),
            disposition,
        }
    }

    fn signed_roster_wire(
        version: u64,
        entries: Vec<ContinuityEntry>,
        governor: &SigningKey,
    ) -> (CanonicalContinuityRosterWire, String) {
        let content = CanonicalContinuityRosterContent {
            tenant_id: tenant(),
            roster_version: version,
            entries,
        };
        let content_bytes = serde_json::to_vec(&content).unwrap();
        let content_digest = sha256_hex(&content_bytes);
        let signature = governor.sign(&content_bytes);
        let signature_bytes = signature.to_bytes();
        let wire = CanonicalContinuityRosterWire {
            schema_version: CANONICAL_CONTINUITY_ROSTER_SCHEMA.to_owned(),
            content,
            signature_sha256: sha256_hex(&signature_bytes),
            content_digest,
        };
        (wire, encode_hex(&signature_bytes))
    }

    /// A delegating test store that injects exactly one durable fault on top of the in-memory
    /// reference: a tombstone write that fails after the erasure transition persisted (W-A),
    /// or a continuity-roster read that returns "no roster" while one is stored — a publisher
    /// whose read raced another publisher's write (W-E). Every other call forwards unchanged,
    /// so the ledger under test sees real durable truth plus the one fault. `InMemoryStore`'s
    /// state is private; this is the only way a service-crate test can drive these faults.
    #[derive(Clone, Copy, Default)]
    enum JournalTamper {
        #[default]
        None,
        RecordKind,
        RecordId,
        RecordSha256,
        TransitionId,
        TransitionSha256,
        TransitionTargetKind,
        TransitionTargetId,
        ErasureRecordKind,
        ErasureRecordId,
        ErasureTransitionId,
        ErasureExistingTransitionId,
        TombstoneSha256,
    }

    #[derive(Clone, Copy, Debug)]
    enum TombstoneTamper {
        IngestedAt,
        ExpiresAt,
        RecordId,
        RecordKind,
        ContentDigest,
        Tenant,
        Actor,
        UpstreamFact,
        ErasedAt,
        ErasureTransitionId,
        RetentionDisposition,
        Schema,
        Mac,
        LegacyV1WithoutMac,
    }

    fn tamper_tombstone(bytes: &[u8], tamper: TombstoneTamper) -> Vec<u8> {
        let mut value: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        match tamper {
            TombstoneTamper::IngestedAt => {
                value["ingested_at_unix_seconds"] = serde_json::json!(NOW + 1)
            }
            TombstoneTamper::ExpiresAt => value["expires_at"] = serde_json::json!(2_001),
            TombstoneTamper::RecordId => {
                value["record"]["id"] = serde_json::json!("event-attacker")
            }
            TombstoneTamper::RecordKind => {
                value["record"]["kind"] = serde_json::json!("assessment")
            }
            TombstoneTamper::ContentDigest => {
                value["content_digest"] = serde_json::json!(format!("sha256:{}", "0".repeat(64)))
            }
            TombstoneTamper::Tenant => value["tenant_id"] = serde_json::json!("tenant-attacker"),
            TombstoneTamper::Actor => value["actor_handle"] = serde_json::json!("actor-2"),
            TombstoneTamper::UpstreamFact => {
                value["upstream_fact"] = serde_json::json!("fact-attacker")
            }
            TombstoneTamper::ErasedAt => {
                value["retention"]["erased_at_unix_seconds"] = serde_json::json!(NOW + 1)
            }
            TombstoneTamper::ErasureTransitionId => {
                value["retention"]["erasure_transition_id"] =
                    serde_json::json!("transition-withdraw")
            }
            TombstoneTamper::RetentionDisposition => {
                value["retention"] = serde_json::json!({
                    "state": "declared",
                    "policy": "retained-until-expiry"
                })
            }
            TombstoneTamper::Schema => {
                value["schema_version"] = serde_json::json!("ratahq-evidence-tombstone/3")
            }
            TombstoneTamper::Mac => {
                value["attestation_mac"] = serde_json::json!(format!("sha256:{}", "0".repeat(64)))
            }
            TombstoneTamper::LegacyV1WithoutMac => {
                value["schema_version"] = serde_json::json!("ratahq-evidence-tombstone/1");
                value.as_object_mut().unwrap().remove("attestation_mac");
            }
        }
        serde_json::to_vec(&value).unwrap()
    }

    struct ReadInterleave {
        active: AtomicBool,
        list_calls: AtomicUsize,
        stage: AtomicUsize,
    }

    impl ReadInterleave {
        fn new() -> Self {
            Self {
                active: AtomicBool::new(false),
                list_calls: AtomicUsize::new(0),
                stage: AtomicUsize::new(0),
            }
        }
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum TransitionPausePoint {
        BeforeCommit,
        AfterCommit,
    }

    struct TransitionPause {
        point: TransitionPausePoint,
        reached: AtomicBool,
        release: AtomicBool,
    }

    impl TransitionPause {
        fn new(point: TransitionPausePoint) -> Self {
            Self {
                point,
                reached: AtomicBool::new(false),
                release: AtomicBool::new(false),
            }
        }

        async fn wait(&self) {
            self.reached.store(true, Ordering::SeqCst);
            while !self.release.load(Ordering::SeqCst) {
                tokio::task::yield_now().await;
            }
        }
    }

    struct TransitionBarrier {
        arrived: AtomicUsize,
    }

    impl TransitionBarrier {
        fn new() -> Self {
            Self {
                arrived: AtomicUsize::new(0),
            }
        }

        async fn wait(&self) {
            self.arrived.fetch_add(1, Ordering::SeqCst);
            while self.arrived.load(Ordering::SeqCst) < 2 {
                tokio::task::yield_now().await;
            }
        }
    }

    #[derive(Clone)]
    struct FaultInjectedStore {
        inner: InMemoryStore,
        list_calls: Arc<AtomicUsize>,
        high_water_calls: Arc<AtomicUsize>,
        head_calls: Arc<AtomicUsize>,
        fail_list_records: bool,
        fail_erasure: bool,
        stale_roster_read: bool,
        fail_transition_before_commit: bool,
        commit_transition_then_fail: bool,
        fail_record_before_commit: bool,
        commit_record_then_fail: bool,
        journal_tamper: JournalTamper,
        tamper_listed_tombstone_sha256: bool,
        tamper_tombstone_transition_id: bool,
        tombstone_tamper: Option<(TombstoneTamper, Arc<AtomicBool>)>,
        tamper_listed_transition_after_open: Option<Arc<AtomicBool>>,
        read_interleave: Option<Arc<ReadInterleave>>,
        transition_pause: Option<Arc<TransitionPause>>,
        transition_barrier: Option<Arc<TransitionBarrier>>,
    }

    impl FaultInjectedStore {
        fn new(inner: InMemoryStore) -> Self {
            Self {
                inner,
                list_calls: Arc::new(AtomicUsize::new(0)),
                high_water_calls: Arc::new(AtomicUsize::new(0)),
                head_calls: Arc::new(AtomicUsize::new(0)),
                fail_list_records: false,
                fail_erasure: false,
                stale_roster_read: false,
                fail_transition_before_commit: false,
                commit_transition_then_fail: false,
                fail_record_before_commit: false,
                commit_record_then_fail: false,
                journal_tamper: JournalTamper::None,
                tamper_listed_tombstone_sha256: false,
                tamper_tombstone_transition_id: false,
                tombstone_tamper: None,
                tamper_listed_transition_after_open: None,
                read_interleave: None,
                transition_pause: None,
                transition_barrier: None,
            }
        }

        /// Apply every configured journal tamper to one tenant-journal record.
        async fn tamper_journal_record(
            &self,
            record: &mut JournalRecord,
        ) -> Result<(), StoreError> {
            match self.journal_tamper {
                JournalTamper::None => {}
                JournalTamper::RecordKind => {
                    if let StoreEvent::EvidenceRecordStored { record_kind, .. } = &mut record.event
                    {
                        *record_kind = "tampered-kind".to_owned();
                    }
                }
                JournalTamper::RecordId => {
                    if let StoreEvent::EvidenceRecordStored { record_id, .. } = &mut record.event {
                        *record_id = "tampered-record".to_owned();
                    }
                }
                JournalTamper::RecordSha256 => {
                    if let StoreEvent::EvidenceRecordStored { record_sha256, .. } =
                        &mut record.event
                    {
                        *record_sha256 = format!("sha256:{}", "0".repeat(64));
                    }
                }
                JournalTamper::TransitionId => {
                    if let StoreEvent::EvidenceTransitionStored { transition_id, .. } =
                        &mut record.event
                    {
                        *transition_id = "tampered-transition".to_owned();
                    }
                }
                JournalTamper::TransitionSha256 => {
                    if let StoreEvent::EvidenceTransitionStored {
                        transition_sha256, ..
                    } = &mut record.event
                    {
                        *transition_sha256 = format!("sha256:{}", "0".repeat(64));
                    }
                }
                JournalTamper::TransitionTargetKind => {
                    if let StoreEvent::EvidenceTransitionStored { target_kind, .. } =
                        &mut record.event
                    {
                        *target_kind = "tampered-kind".to_owned();
                    }
                }
                JournalTamper::TransitionTargetId => {
                    if let StoreEvent::EvidenceTransitionStored { target_id, .. } =
                        &mut record.event
                    {
                        *target_id = "tampered-record".to_owned();
                    }
                }
                JournalTamper::ErasureRecordKind => {
                    if let StoreEvent::EvidenceRecordErased { record_kind, .. } = &mut record.event
                    {
                        *record_kind = "tampered-kind".to_owned();
                    }
                }
                JournalTamper::ErasureRecordId => {
                    if let StoreEvent::EvidenceRecordErased { record_id, .. } = &mut record.event {
                        *record_id = "tampered-record".to_owned();
                    }
                }
                JournalTamper::ErasureTransitionId => {
                    if let StoreEvent::EvidenceRecordErased {
                        erasure_transition_id,
                        ..
                    } = &mut record.event
                    {
                        *erasure_transition_id = "tampered-erasure-transition".to_owned();
                    }
                }
                JournalTamper::ErasureExistingTransitionId => {
                    if let StoreEvent::EvidenceRecordErased {
                        erasure_transition_id,
                        ..
                    } = &mut record.event
                    {
                        *erasure_transition_id = "transition-withdraw".to_owned();
                    }
                }
                JournalTamper::TombstoneSha256 => {
                    if let StoreEvent::EvidenceRecordErased {
                        tombstone_sha256, ..
                    } = &mut record.event
                    {
                        *tombstone_sha256 = format!("sha256:{}", "0".repeat(64));
                    }
                }
            }
            if self.tamper_tombstone_transition_id
                && let StoreEvent::EvidenceRecordErased {
                    tenant_id,
                    record_kind,
                    record_id,
                    tombstone_sha256,
                    ..
                } = &mut record.event
            {
                let row = self
                    .inner
                    .get_evidence_record(tenant_id, record_kind, record_id)
                    .await?;
                if let Some(ratahq_store::StoredEvidenceRecord {
                    payload: EvidencePayload::Erased { tombstone_bytes },
                    ..
                }) = row
                {
                    let mut tombstone: EvidenceTombstone =
                        serde_json::from_slice(&tombstone_bytes).unwrap();
                    if let RetentionDisposition::Erased {
                        erasure_transition_id,
                        ..
                    } = &mut tombstone.retention
                    {
                        *erasure_transition_id = id("transition-withdraw", TransitionId::new);
                    }
                    *tombstone_sha256 = sha256_hex(&serde_json::to_vec(&tombstone).unwrap());
                }
            }
            if let Some((_tamper, enabled)) = &self.tombstone_tamper
                && enabled.load(Ordering::SeqCst)
                && let StoreEvent::EvidenceRecordErased {
                    tenant_id,
                    record_kind,
                    record_id,
                    tombstone_sha256,
                    ..
                } = &mut record.event
                && let Some(row) = self
                    .inner
                    .get_evidence_record(tenant_id, record_kind, record_id)
                    .await?
            {
                *tombstone_sha256 = row.tombstone_sha256.clone().unwrap();
            }
            Ok(())
        }
    }

    impl EvidenceV2Store for FaultInjectedStore {
        async fn put_evidence_record(
            &self,
            envelope: &EvidenceRecordEnvelope,
        ) -> Result<EvidencePutOutcome, StoreError> {
            if self.fail_record_before_commit {
                return Err(StoreError::Backend {
                    reason: "injected record write cancellation".to_owned(),
                });
            }
            let outcome = self.inner.put_evidence_record(envelope).await?;
            if self.commit_record_then_fail {
                return Err(StoreError::Backend {
                    reason: "injected record commit-then-error".to_owned(),
                });
            }
            Ok(outcome)
        }

        async fn get_evidence_record(
            &self,
            tenant_id: &str,
            record_kind: &str,
            record_id: &str,
        ) -> Result<Option<StoredEvidenceRecord>, StoreError> {
            let mut row = self
                .inner
                .get_evidence_record(tenant_id, record_kind, record_id)
                .await?;
            if let (Some(row), Some((tamper, enabled))) = (&mut row, &self.tombstone_tamper)
                && enabled.load(Ordering::SeqCst)
                && let EvidencePayload::Erased { tombstone_bytes } = &mut row.payload
            {
                *tombstone_bytes = tamper_tombstone(tombstone_bytes, *tamper);
                row.tombstone_sha256 = Some(sha256_hex(tombstone_bytes));
            }
            Ok(row)
        }

        async fn list_evidence_records(
            &self,
            tenant_id: &str,
        ) -> Result<Vec<StoredEvidenceRecord>, StoreError> {
            self.list_calls.fetch_add(1, Ordering::SeqCst);
            if self.fail_list_records {
                return Err(StoreError::Backend {
                    reason: "injected evidence list failure".to_owned(),
                });
            }
            if let Some(interleave) = &self.read_interleave
                && interleave.active.load(Ordering::SeqCst)
                && interleave.list_calls.fetch_add(1, Ordering::SeqCst) == 0
            {
                interleave.stage.store(1, Ordering::SeqCst);
                while interleave.stage.load(Ordering::SeqCst) == 1 {
                    tokio::task::yield_now().await;
                }
            }
            let mut rows = self.inner.list_evidence_records(tenant_id).await?;
            if self.tamper_listed_tombstone_sha256 {
                for row in &mut rows {
                    if row.tombstone_sha256.is_some() {
                        row.tombstone_sha256 = Some(format!("sha256:{}", "0".repeat(64)));
                    }
                }
            }
            if self.tamper_tombstone_transition_id {
                for row in &mut rows {
                    if let EvidencePayload::Erased { tombstone_bytes } = &mut row.payload {
                        let mut tombstone: EvidenceTombstone =
                            serde_json::from_slice(tombstone_bytes).unwrap();
                        if let RetentionDisposition::Erased {
                            erasure_transition_id,
                            ..
                        } = &mut tombstone.retention
                        {
                            *erasure_transition_id = id("transition-withdraw", TransitionId::new);
                        }
                        *tombstone_bytes = serde_json::to_vec(&tombstone).unwrap();
                        row.tombstone_sha256 = Some(sha256_hex(tombstone_bytes));
                    }
                }
            }
            if let Some((tamper, enabled)) = &self.tombstone_tamper
                && enabled.load(Ordering::SeqCst)
            {
                for row in &mut rows {
                    if let EvidencePayload::Erased { tombstone_bytes } = &mut row.payload {
                        *tombstone_bytes = tamper_tombstone(tombstone_bytes, *tamper);
                        row.tombstone_sha256 = Some(sha256_hex(tombstone_bytes));
                    }
                }
            }
            Ok(rows)
        }

        async fn list_evidence_record_coordinates(
            &self,
            tenant_id: &str,
        ) -> Result<Vec<ratahq_store::StoredEvidenceRecordCoordinate>, StoreError> {
            let rows = self.list_evidence_records(tenant_id).await?;
            Ok(rows.iter().map(Into::into).collect())
        }

        async fn list_evidence_transition_coordinates(
            &self,
            tenant_id: &str,
        ) -> Result<Vec<ratahq_store::StoredEvidenceTransitionCoordinate>, StoreError> {
            let rows = self.list_evidence_transitions(tenant_id).await?;
            Ok(rows.iter().map(Into::into).collect())
        }

        async fn put_evidence_transition(
            &self,
            envelope: &EvidenceTransitionEnvelope,
        ) -> Result<EvidencePutOutcome, StoreError> {
            if self.fail_transition_before_commit {
                return Err(StoreError::Backend {
                    reason: "injected transition write cancellation".to_owned(),
                });
            }
            if let Some(barrier) = &self.transition_barrier {
                barrier.wait().await;
            }
            if let Some(pause) = &self.transition_pause
                && pause.point == TransitionPausePoint::BeforeCommit
            {
                pause.wait().await;
            }
            let outcome = self.inner.put_evidence_transition(envelope).await?;
            if let Some(pause) = &self.transition_pause
                && pause.point == TransitionPausePoint::AfterCommit
            {
                pause.wait().await;
            }
            if self.commit_transition_then_fail {
                return Err(StoreError::Backend {
                    reason: "injected transition commit-then-error".to_owned(),
                });
            }
            Ok(outcome)
        }

        async fn get_evidence_transition(
            &self,
            tenant_id: &str,
            transition_id: &str,
        ) -> Result<Option<StoredEvidenceTransition>, StoreError> {
            self.inner
                .get_evidence_transition(tenant_id, transition_id)
                .await
        }

        async fn list_evidence_transitions(
            &self,
            tenant_id: &str,
        ) -> Result<Vec<StoredEvidenceTransition>, StoreError> {
            let mut rows = self.inner.list_evidence_transitions(tenant_id).await?;
            if self
                .tamper_listed_transition_after_open
                .as_ref()
                .is_some_and(|enabled| enabled.load(Ordering::SeqCst))
            {
                for row in &mut rows {
                    let mut entry: PersistedTransitionEntry =
                        serde_json::from_slice(&row.transition_bytes).unwrap();
                    entry.ingested_at_unix_seconds += 1;
                    row.transition_bytes = serde_json::to_vec(&entry).unwrap();
                    row.transition_sha256 = sha256_hex(&row.transition_bytes);
                }
            }
            Ok(rows)
        }

        async fn erase_evidence_record(
            &self,
            request: &EvidenceErasureRequest,
        ) -> Result<(), StoreError> {
            if self.fail_erasure {
                return Err(StoreError::Backend {
                    reason: "injected tombstone write failure".to_owned(),
                });
            }
            self.inner.erase_evidence_record(request).await
        }

        async fn get_evidence_delivery(
            &self,
            delivery: &EvidenceDeliveryKey,
        ) -> Result<Option<String>, StoreError> {
            self.inner.get_evidence_delivery(delivery).await
        }

        async fn list_evidence_deliveries(
            &self,
            tenant_id: &str,
        ) -> Result<BTreeMap<EvidenceDeliveryKey, String>, StoreError> {
            self.inner.list_evidence_deliveries(tenant_id).await
        }

        async fn put_continuity_roster(
            &self,
            tenant_id: &str,
            roster: &SealedContinuityRoster,
            expected: Option<SnapshotRevision>,
        ) -> Result<SnapshotRevision, StoreError> {
            self.inner
                .put_continuity_roster(tenant_id, roster, expected)
                .await
        }

        async fn get_continuity_roster(
            &self,
            tenant_id: &str,
        ) -> Result<Option<StoredContinuityRoster>, StoreError> {
            if self.stale_roster_read {
                // The stale reader: it has not seen the roster another publisher stored.
                return Ok(None);
            }
            self.inner.get_continuity_roster(tenant_id).await
        }

        async fn tenant_journal(
            &self,
            tenant_id: &str,
            after_tenant_sequence: u64,
            limit: usize,
        ) -> Result<Vec<TenantJournalRecord>, StoreError> {
            let mut records = self
                .inner
                .tenant_journal(tenant_id, after_tenant_sequence, limit)
                .await?;
            for wrapped in &mut records {
                self.tamper_journal_record(&mut wrapped.record).await?;
            }
            Ok(records)
        }

        async fn tenant_journal_high_water(&self, tenant_id: &str) -> Result<u64, StoreError> {
            self.high_water_calls.fetch_add(1, Ordering::SeqCst);
            // Tamper modes rewrite event content, never the sequence run, so the
            // inner high water is the tampered view's high water too.
            self.inner.tenant_journal_high_water(tenant_id).await
        }

        async fn tenant_journal_head(&self, tenant_id: &str) -> Result<u64, StoreError> {
            self.head_calls.fetch_add(1, Ordering::SeqCst);
            self.inner.tenant_journal_head(tenant_id).await
        }
    }

    // ------------------------------------------------------------------
    // Durable persistence, rebuild, and byte-equivalence
    // ------------------------------------------------------------------

    #[tokio::test]
    async fn admitted_evidence_persists_and_rebuilds_byte_equivalently() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let governor = signing_key(9);
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();

        let (wire, signature_hex) =
            signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let outcome = ledger
            .admit(default_submission(wire, signature_hex))
            .await
            .unwrap();
        assert_eq!(outcome, DeliveryOutcome::Accepted);
        assert_eq!(
            ledger.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Active)
        );

        // The registry holds only verifying keys, so governance signs the seal through the
        // injected closure (W-G); the manifest carries that signature and re-verifies under the
        // governor key on this ledger and on a reopened one.
        let manifest = ledger
            .seal_state_manifest(|bytes| encode_hex(&governor.sign(bytes).to_bytes()))
            .await
            .unwrap();
        ledger.verify_state_manifest(&manifest).await.unwrap();

        // A fresh ledger over the same store rebuilds the identical admission view and still
        // satisfies the sealed manifest: rebuild and the incremental path are byte-equivalent.
        let reopened = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        reopened.verify_state_manifest(&manifest).await.unwrap();
        assert_eq!(reopened.view(), ledger.view());
        assert_eq!(
            reopened.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Active)
        );
        assert_eq!(reopened.view().record_count(), 1);
    }

    #[tokio::test]
    async fn ingestion_time_is_ledger_stamped_and_distinct_from_occurred_at() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();

        let (wire, signature_hex) =
            signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        // The caller supplies no ingestion time anywhere; occurred_at is 900 inside the wire.
        ledger
            .admit(default_submission(wire, signature_hex))
            .await
            .unwrap();

        let row = store
            .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap();
        let EvidencePayload::Available { record_bytes } = row.payload else {
            panic!("record should be available");
        };
        let entry = decode_evidence_entry(&record_bytes).unwrap();
        assert_eq!(entry.ingested_at_unix_seconds, NOW);
        assert_eq!(entry.record.envelope().occurred_at, 900);
        assert_ne!(
            entry.ingested_at_unix_seconds,
            entry.record.envelope().occurred_at
        );

        // W-H: the ledger's own clock may never move history backwards. A reopened ledger
        // recovers the durable high water and refuses a stamp that regresses behind it, for
        // records and transitions alike, and the refusal stores nothing.
        let keys = registry(&[("actor-1", &signing)]);
        let mut regressed =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW - 1))
                .await
                .unwrap();
        let (wire, signature_hex) =
            signed_event_wire("event-2", "actor-1", "idem-2", "fact-2", &signing);
        assert!(matches!(
            regressed
                .admit(default_submission(wire, signature_hex))
                .await,
            Err(EvidencePersistenceError::IngestionTimeRegressed)
        ));
        let digest = regressed
            .view()
            .record_state(&event_ref("event-1"))
            .unwrap()
            .content_digest
            .clone();
        let (twire, tsig) = signed_transition_wire(
            "transition-late",
            "actor-1",
            "idem-late",
            event_ref("event-1"),
            TransitionKind::Withdrawal,
            &digest,
            &signing,
        );
        assert!(matches!(
            regressed
                .submit_transition(TransitionSubmission {
                    wire: twire,
                    signature_hex: tsig,
                    provenance: provenance(ProvenanceChannel::DirectObservation),
                })
                .await,
            Err(EvidencePersistenceError::IngestionTimeRegressed)
        ));
        assert_eq!(
            store.list_evidence_records("tenant-1").await.unwrap().len(),
            1
        );
        assert!(
            store
                .list_evidence_transitions("tenant-1")
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(regressed.view().record_count(), 1);

        // An equal instant is not a regression: the high water is inclusive.
        let mut level = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, signature_hex) =
            signed_event_wire("event-2", "actor-1", "idem-2", "fact-2", &signing);
        assert_eq!(
            level
                .admit(default_submission(wire, signature_hex))
                .await
                .unwrap(),
            DeliveryOutcome::Accepted
        );
    }

    // ------------------------------------------------------------------
    // Signature authentication and the governed key registry
    // ------------------------------------------------------------------

    #[tokio::test]
    async fn signature_authentication_fails_closed() {
        let signing = signing_key(1);

        // Unknown signer: no key established for this actor identity.
        let store = InMemoryStore::new();
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), attested_keys(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, signature_hex) =
            signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        assert!(matches!(
            ledger.admit(default_submission(wire, signature_hex)).await,
            Err(EvidencePersistenceError::UnknownSigner)
        ));
        assert!(
            store
                .list_evidence_records("tenant-1")
                .await
                .unwrap()
                .is_empty()
        );

        // Malformed signature encoding.
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, _) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let mut submission = default_submission(wire, "not-hex".to_owned());
        submission.signature_hex = "zz".repeat(64);
        assert!(matches!(
            ledger.admit(submission).await,
            Err(EvidencePersistenceError::InvalidSignatureEncoding)
        ));

        // Signature digest mismatch: valid hex whose hash is not the declared signature_sha256.
        let (wire, _) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let other = signing.sign(b"unrelated bytes").to_bytes();
        let mut submission = default_submission(wire, encode_hex(&other));
        submission.signature_hex = encode_hex(&other);
        assert!(matches!(
            ledger.admit(submission).await,
            Err(EvidencePersistenceError::SignatureDigestMismatch)
        ));

        // Verification failure: signature hashes to the declared digest but was made over
        // different content, so it does not verify over the wire's canonical bytes.
        let (mut wire, _) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let forged = signing.sign(b"different content").to_bytes();
        wire.signature_sha256 = sha256_hex(&forged);
        let submission = default_submission(wire, encode_hex(&forged));
        assert!(matches!(
            ledger.admit(submission).await,
            Err(EvidencePersistenceError::SignatureVerificationFailed)
        ));
        assert!(
            store
                .list_evidence_records("tenant-1")
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn key_registry_establishment_fails_closed() {
        let signing = signing_key(1);
        let other = signing_key(2);
        let mut keys = attested_keys();

        keys.establish_signer(
            tenant(),
            id("actor-1", MembershipHandle::new),
            verifying(&signing),
        )
        .unwrap();
        // An identity is established exactly once.
        assert!(matches!(
            keys.establish_signer(
                tenant(),
                id("actor-1", MembershipHandle::new),
                verifying(&other)
            ),
            Err(EvidencePersistenceError::SignerAlreadyEstablished)
        ));
        // One verifying key cannot serve two distinct identities.
        assert!(matches!(
            keys.establish_signer(
                tenant(),
                id("actor-2", MembershipHandle::new),
                verifying(&signing)
            ),
            Err(EvidencePersistenceError::VerifyingKeyReuse)
        ));
        // The all-zero key is refused like every other invalid curve point.
        assert!(matches!(
            keys.establish_signer(tenant(), id("actor-3", MembershipHandle::new), [0u8; 32]),
            Err(EvidencePersistenceError::InvalidVerifyingKey)
        ));
    }

    // ------------------------------------------------------------------
    // Deferred Section 6 field classes
    // ------------------------------------------------------------------

    #[tokio::test]
    async fn propagated_or_inferred_provenance_is_refused_and_nothing_is_stored() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();

        let (wire, signature_hex) =
            signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let mut submission = default_submission(wire, signature_hex);
        submission.provenance = provenance(ProvenanceChannel::PropagatedOrInferred);
        assert!(matches!(
            ledger.admit(submission).await,
            Err(EvidencePersistenceError::PropagatedProvenanceRefused)
        ));
        // Anti-circularity invariant 4: nothing reaches the store.
        assert!(
            store
                .list_evidence_records("tenant-1")
                .await
                .unwrap()
                .is_empty()
        );

        // A transition carries the same refusal.
        let (wire, signature_hex) =
            signed_event_wire("event-2", "actor-1", "idem-2", "fact-2", &signing);
        ledger
            .admit(default_submission(wire, signature_hex))
            .await
            .unwrap();
        let digest = ledger
            .view()
            .record_state(&event_ref("event-2"))
            .unwrap()
            .content_digest
            .clone();
        let (twire, tsig) = signed_transition_wire(
            "transition-1",
            "actor-1",
            "idem-t",
            event_ref("event-2"),
            TransitionKind::Withdrawal,
            &digest,
            &signing,
        );
        let mut submission = TransitionSubmission {
            wire: twire,
            signature_hex: tsig,
            provenance: provenance(ProvenanceChannel::PropagatedOrInferred),
        };
        submission.provenance = provenance(ProvenanceChannel::PropagatedOrInferred);
        assert!(matches!(
            ledger.submit_transition(submission).await,
            Err(EvidencePersistenceError::PropagatedProvenanceRefused)
        ));
    }

    #[tokio::test]
    async fn authority_bounds_and_independence_grounding_are_enforced() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();

        // Empty purposes.
        let (wire, sig) = signed_event_wire("e-empty", "actor-1", "k-empty", "fact-1", &signing);
        let mut submission = default_submission(wire, sig);
        submission.authority = authority(&[]);
        assert!(matches!(
            ledger.admit(submission).await,
            Err(EvidencePersistenceError::CollectionBound {
                field: "purposes",
                ..
            })
        ));

        // Too many purposes.
        let (wire, sig) = signed_event_wire("e-many", "actor-1", "k-many", "fact-1", &signing);
        let mut submission = default_submission(wire, sig);
        let purposes: Vec<String> = (0..=MAX_AUTHORITY_PURPOSES)
            .map(|index| format!("purpose-{index}"))
            .collect();
        submission.authority = RecordAuthorityDeclaration {
            purposes: purposes
                .iter()
                .map(|purpose| id(purpose, RegisteredPurposeId::new))
                .collect(),
            conflicts: BTreeSet::new(),
            independence_dependencies: BTreeSet::new(),
        };
        assert!(matches!(
            ledger.admit(submission).await,
            Err(EvidencePersistenceError::CollectionBound {
                field: "purposes",
                ..
            })
        ));

        // A purpose cannot be both authorized and conflicted.
        let (wire, sig) =
            signed_event_wire("e-conflict", "actor-1", "k-conflict", "fact-1", &signing);
        let mut submission = default_submission(wire, sig);
        submission.authority = RecordAuthorityDeclaration {
            purposes: BTreeSet::from([id("capability-evidence", RegisteredPurposeId::new)]),
            conflicts: BTreeSet::from([id("capability-evidence", RegisteredPurposeId::new)]),
            independence_dependencies: BTreeSet::new(),
        };
        assert!(matches!(
            ledger.admit(submission).await,
            Err(EvidencePersistenceError::AuthorityPurposeConflict)
        ));

        // An ungrounded independence dependency is refused, not believed.
        let (wire, sig) = signed_event_wire("e-dep", "actor-1", "k-dep", "fact-1", &signing);
        let mut submission = default_submission(wire, sig);
        submission.authority = RecordAuthorityDeclaration {
            purposes: BTreeSet::from([id("capability-evidence", RegisteredPurposeId::new)]),
            conflicts: BTreeSet::new(),
            independence_dependencies: BTreeSet::from([id("fabricated-fact", UpstreamFactId::new)]),
        };
        assert!(matches!(
            ledger.admit(submission).await,
            Err(EvidencePersistenceError::UnknownAuthorityDependency)
        ));

        // A dependency grounded in the record's own upstream fact is accepted.
        let (wire, sig) = signed_event_wire("e-ok", "actor-1", "k-ok", "fact-1", &signing);
        let mut submission = default_submission(wire, sig);
        submission.authority = RecordAuthorityDeclaration {
            purposes: BTreeSet::from([id("capability-evidence", RegisteredPurposeId::new)]),
            conflicts: BTreeSet::new(),
            independence_dependencies: BTreeSet::from([id("fact-1", UpstreamFactId::new)]),
        };
        assert_eq!(
            ledger.admit(submission).await.unwrap(),
            DeliveryOutcome::Accepted
        );
    }

    #[tokio::test]
    async fn protected_references_are_bounded_and_digest_verified() {
        // A malformed digest is refused at the field-class gate.
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let mut submission = default_submission(wire, sig);
        submission.protected_references = vec![ProtectedContentReference {
            content_sha256: "not-a-digest".to_owned(),
            custodian_application_id: app(),
        }];
        assert!(matches!(
            ledger.admit(submission).await,
            Err(EvidencePersistenceError::Contract(
                EvidenceContractError::MalformedDigest
            ))
        ));

        // Too many references.
        let (wire, sig) = signed_event_wire("event-2", "actor-1", "idem-2", "fact-2", &signing);
        let mut submission = default_submission(wire, sig);
        submission.protected_references = (0..=MAX_PROTECTED_REFERENCES)
            .map(|index| ProtectedContentReference {
                content_sha256: format!(
                    "sha256:{}",
                    format!("{index:x}").repeat(64)[..64].to_owned()
                ),
                custodian_application_id: app(),
            })
            .collect();
        assert!(matches!(
            ledger.admit(submission).await,
            Err(EvidencePersistenceError::CollectionBound {
                field: "protected_references",
                ..
            })
        ));

        // verify_protected_content grants access only to bytes that re-derive the digest.
        let content = b"raw consumer content that stays external";
        let reference = ProtectedContentReference {
            content_sha256: sha256_hex(content),
            custodian_application_id: app(),
        };
        assert!(verify_protected_content(&reference, content).is_ok());
        assert!(matches!(
            verify_protected_content(&reference, b"something else"),
            Err(EvidencePersistenceError::ProtectedContentMismatch)
        ));
    }

    // ------------------------------------------------------------------
    // Inspection authorization matrix
    // ------------------------------------------------------------------

    #[test]
    fn inspection_visibility_matrix_fails_closed() {
        let handle = id("actor-1", MembershipHandle::new);
        let other_handle = id("actor-2", MembershipHandle::new);
        let purpose = id("capability-evidence", RegisteredPurposeId::new);
        let other_purpose = id("other-purpose", RegisteredPurposeId::new);
        let authority = RecordAuthorityDeclaration {
            purposes: BTreeSet::from([purpose.clone()]),
            conflicts: BTreeSet::from([other_purpose.clone()]),
            independence_dependencies: BTreeSet::new(),
        };
        let actor = InspectionRequestor::RecordActor {
            application_id: app(),
            handle: handle.clone(),
        };
        let foreign_actor = InspectionRequestor::RecordActor {
            application_id: must(ApplicationId::new("application-2")),
            handle: handle.clone(),
        };
        let wrong_handle_actor = InspectionRequestor::RecordActor {
            application_id: app(),
            handle: other_handle.clone(),
        };
        let consumer = InspectionRequestor::ApplicationConsumer {
            application_id: app(),
            purpose: purpose.clone(),
        };
        let conflicted_consumer = InspectionRequestor::ApplicationConsumer {
            application_id: app(),
            purpose: other_purpose.clone(),
        };
        let unregistered_consumer = InspectionRequestor::ApplicationConsumer {
            application_id: app(),
            purpose: id("unregistered", RegisteredPurposeId::new),
        };
        let safety = InspectionRequestor::RestrictedSafetyProcess;

        // Personal: only the record actor, same application and same handle.
        let personal = envelope_with(
            "actor-1",
            "k",
            VisibilityDefault::Personal,
            PortabilityDefault::Personal,
        );
        assert!(authorize_inspection(&actor, &personal, &authority).is_ok());
        assert!(matches!(
            authorize_inspection(&wrong_handle_actor, &personal, &authority),
            Err(EvidencePersistenceError::InspectionRefused)
        ));
        assert!(matches!(
            authorize_inspection(&foreign_actor, &personal, &authority),
            Err(EvidencePersistenceError::InspectionRefused)
        ));
        assert!(matches!(
            authorize_inspection(&consumer, &personal, &authority),
            Err(EvidencePersistenceError::InspectionRefused)
        ));

        // ApplicationLocal: record actor or consumer of the same application.
        let local = envelope_with(
            "actor-1",
            "k",
            VisibilityDefault::ApplicationLocal,
            PortabilityDefault::ApplicationLocal,
        );
        assert!(authorize_inspection(&actor, &local, &authority).is_ok());
        assert!(authorize_inspection(&consumer, &local, &authority).is_ok());
        assert!(matches!(
            authorize_inspection(&foreign_actor, &local, &authority),
            Err(EvidencePersistenceError::InspectionRefused)
        ));
        assert!(matches!(
            authorize_inspection(&safety, &local, &authority),
            Err(EvidencePersistenceError::InspectionRefused)
        ));

        // PurposeBoundRecipient: record actor, or a consumer whose purpose is authorized and
        // not conflicted.
        let bound = envelope_with(
            "actor-1",
            "k",
            VisibilityDefault::PurposeBoundRecipient,
            PortabilityDefault::PortablePassportEvidence,
        );
        assert!(authorize_inspection(&actor, &bound, &authority).is_ok());
        assert!(authorize_inspection(&consumer, &bound, &authority).is_ok());
        assert!(matches!(
            authorize_inspection(&conflicted_consumer, &bound, &authority),
            Err(EvidencePersistenceError::InspectionRefused)
        ));
        assert!(matches!(
            authorize_inspection(&unregistered_consumer, &bound, &authority),
            Err(EvidencePersistenceError::InspectionRefused)
        ));

        // RestrictedSafety: only the restricted safety process.
        let restricted = envelope_with(
            "actor-1",
            "k",
            VisibilityDefault::RestrictedSafety,
            PortabilityDefault::RestrictedSafety,
        );
        assert!(authorize_inspection(&safety, &restricted, &authority).is_ok());
        assert!(matches!(
            authorize_inspection(&actor, &restricted, &authority),
            Err(EvidencePersistenceError::InspectionRefused)
        ));
        assert!(matches!(
            authorize_inspection(&consumer, &restricted, &authority),
            Err(EvidencePersistenceError::InspectionRefused)
        ));
    }

    // ------------------------------------------------------------------
    // Delivery idempotency and conflict
    // ------------------------------------------------------------------

    #[tokio::test]
    async fn durable_duplicate_delivery_is_idempotent_and_conflicts_refuse() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();

        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        assert_eq!(
            ledger
                .admit(default_submission(wire.clone(), sig.clone()))
                .await
                .unwrap(),
            DeliveryOutcome::Accepted
        );
        // Byte-identical redelivery is an idempotent no-op, and stores nothing new.
        assert_eq!(
            ledger.admit(default_submission(wire, sig)).await.unwrap(),
            DeliveryOutcome::DuplicateDelivery
        );
        assert_eq!(ledger.view().record_count(), 1);

        // Same delivery identity, different content: the key is already bound to meaning.
        let (other, other_sig) =
            signed_event_wire("event-2", "actor-1", "idem-1", "fact-2", &signing);
        assert!(matches!(
            ledger.admit(default_submission(other, other_sig)).await,
            Err(EvidencePersistenceError::Contract(
                EvidenceContractError::IdempotencyConflict
            ))
        ));
    }

    // ------------------------------------------------------------------
    // Erasure, tombstones, and resurrection refusal
    // ------------------------------------------------------------------

    #[tokio::test]
    async fn erasure_tombstones_preserve_identity_and_refuse_resurrection() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let eraser = signing_key(2);
        let keys = registry(&[("actor-1", &signing), ("actor-2", &eraser)]);
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();

        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();

        // Erasure is plural: a distinct handle from the record actor.
        let (twire, tsig) = signed_transition_wire(
            "transition-erase",
            "actor-2",
            "idem-erase",
            event_ref("event-1"),
            TransitionKind::Erasure,
            &digest,
            &eraser,
        );
        let status = ledger
            .submit_transition(TransitionSubmission {
                wire: twire,
                signature_hex: tsig,
                provenance: provenance(ProvenanceChannel::DirectObservation),
            })
            .await
            .unwrap();
        assert_eq!(status, LifecycleStatus::Erased);

        // The payload is now a non-reconstructing tombstone; identity and digest survive.
        let row = store
            .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap();
        let EvidencePayload::Erased { tombstone_bytes } = row.payload else {
            panic!("record should be erased");
        };
        let tombstone = decode_tombstone(&tombstone_bytes, &keys).unwrap();
        assert_eq!(tombstone.content_digest, digest);
        assert_eq!(tombstone.actor_handle, id("actor-1", MembershipHandle::new));
        // The tombstone carries coordinates only — never the erased wire content.
        assert!(!tombstone_bytes.windows(6).any(|w| w == b"room-1"));

        // Retention disposition is the stamped erasure coordinates.
        assert!(matches!(
            ledger.retention_disposition(&event_ref("event-1")).await.unwrap(),
            RetentionDisposition::Erased { erased_at_unix_seconds, .. } if erased_at_unix_seconds == NOW
        ));

        // A reopened ledger rebuilds the erased status, and the delivery binding survives so an
        // identical redelivery stays a duplicate rather than resurrecting the record.
        let mut reopened =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        assert_eq!(
            reopened.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Erased)
        );
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        assert_eq!(
            reopened.admit(default_submission(wire, sig)).await.unwrap(),
            DeliveryOutcome::DuplicateDelivery
        );

        // A fresh delivery identity can never resurrect an erased record: record identity is
        // immutable on the admission view. The store remains a second fence for writers that
        // have not rebuilt that identity.
        let (fresh, fresh_sig) =
            signed_event_wire("event-1", "actor-1", "idem-fresh", "fact-1", &signing);
        assert!(matches!(
            reopened.admit(default_submission(fresh, fresh_sig)).await,
            Err(EvidencePersistenceError::Contract(
                EvidenceContractError::ImmutableRecordIdentity
            ))
        ));
    }

    #[tokio::test]
    async fn rebuild_completes_a_pending_erasure() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let eraser = signing_key(2);
        let keys = registry(&[("actor-1", &signing), ("actor-2", &eraser)]);
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();

        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();

        // Simulate a crash between the erasure transition's storage and the tombstone write:
        // put the transition row directly, leaving the record payload still Available.
        let (twire, tsig) = signed_transition_wire(
            "transition-erase",
            "actor-2",
            "idem-erase",
            event_ref("event-1"),
            TransitionKind::Erasure,
            &digest,
            &eraser,
        );
        store_transition_row(
            &store,
            &keys,
            &ledger,
            twire,
            tsig,
            &EvidenceSigner::TrustedActor,
        )
        .await;
        // The record is still available before the rebuild finishes the erasure.
        assert!(matches!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Available { .. }
        ));

        // Reopening replays the erasure and completes the pending tombstone.
        let reopened = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        assert_eq!(
            reopened.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Erased)
        );
        let completed = store
            .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap();
        let EvidencePayload::Erased { tombstone_bytes } = completed.payload else {
            panic!("authenticated pending erasure must complete physically");
        };
        let tombstone = decode_tombstone(
            &tombstone_bytes,
            &registry(&[("actor-1", &signing), ("actor-2", &eraser)]),
        )
        .unwrap();
        assert_eq!(tombstone.schema_version, EVIDENCE_TOMBSTONE_SCHEMA);
        assert!(!tombstone.attestation_mac.is_empty());
    }

    // ------------------------------------------------------------------
    // Rollback, stale snapshots, and corrupt history
    // ------------------------------------------------------------------

    #[tokio::test]
    async fn rollback_and_stale_snapshots_are_refused() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let governor = signing_key(9);
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();

        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let sign = |bytes: &[u8]| encode_hex(&governor.sign(bytes).to_bytes());
        let manifest = ledger.seal_state_manifest(&sign).await.unwrap();
        ledger.verify_state_manifest(&manifest).await.unwrap();

        // A journal that regressed behind the manifest high water is a rollback. The bumped
        // manifest is re-sealed under the governor key so its signature still authenticates:
        // what is refused here is the regressed coordinate, not the seal (W-G signs the high
        // water into the seal, so an unsigned bump would be ManifestUnauthenticated instead).
        let mut regressed: EvidenceStateManifest = serde_json::from_slice(&manifest).unwrap();
        regressed.tenant_evidence_revision += 1_000;
        regressed.signature_hex = sign(&regressed.seal_bytes().unwrap());
        let regressed_bytes = serde_json::to_vec(&regressed).unwrap();
        assert!(matches!(
            ledger.verify_state_manifest(&regressed_bytes).await,
            Err(EvidencePersistenceError::RollbackRefused)
        ));

        // Advancing the state makes the old sealed manifest stale.
        let (wire, sig) = signed_event_wire("event-2", "actor-1", "idem-2", "fact-2", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        assert!(matches!(
            ledger.verify_state_manifest(&manifest).await,
            Err(EvidencePersistenceError::StaleSnapshotRefused)
        ));

        // A malformed manifest is refused outright.
        assert!(matches!(
            ledger.verify_state_manifest(b"not-json").await,
            Err(EvidencePersistenceError::MalformedManifest)
        ));

        // A manifest sealed under the retired /2 wire version — the version whose
        // coordinate field was the store-global `journal_high_water` — is refused as
        // malformed, never re-interpreted under the tenant-scoped schema.
        let mut retired: EvidenceStateManifest = serde_json::from_slice(&manifest).unwrap();
        retired.schema_version = "ratahq-evidence-state-manifest/2".to_owned();
        retired.signature_hex = sign(&retired.seal_bytes().unwrap());
        assert!(matches!(
            ledger
                .verify_state_manifest(&serde_json::to_vec(&retired).unwrap())
                .await,
            Err(EvidencePersistenceError::MalformedManifest)
        ));
    }

    /// F2/F3/F5: manifest coordinates fence on the tenant's evidence stream, so commits
    /// outside that stream — a service authority commit (every service command, including
    /// token exchange) or another tenant's evidence write — can
    /// neither invalidate a sealed manifest nor advance this tenant's sealed revision.
    /// A same-tenant commit still moves the revision and stales the manifest.
    #[tokio::test]
    async fn manifest_coordinates_ignore_store_global_and_foreign_commits() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let other_signing = signing_key(2);
        let governor = signing_key(9);
        let tenant_b = must(TenantId::new("tenant-2"));
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_signer(
            tenant_b.clone(),
            id("actor-1", MembershipHandle::new),
            verifying(&other_signing),
        )
        .unwrap();
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let sign = |bytes: &[u8]| encode_hex(&governor.sign(bytes).to_bytes());
        let manifest = ledger.seal_state_manifest(&sign).await.unwrap();

        // A service authority commit between seal and verify: the kind of commit that, as the
        // retired composite service write, used to advance the manifest's bound coordinate. It
        // now journals nothing at all.
        let journal_at_seal = store.journal_len_for_test().unwrap();
        assert_eq!(journal_at_seal, (1, 1));
        commit_service_head(&store).await;
        assert_eq!(store.journal_len_for_test().unwrap(), journal_at_seal);

        // A foreign tenant's evidence commit: same journal, different partition.
        let mut envelope_b = envelope("actor-1", "idem-foreign");
        envelope_b.tenant_id = tenant_b.clone();
        let (wire_b, sig_b) =
            signed_event_wire_in(envelope_b, "event-foreign", "fact-foreign", &other_signing);
        let mut ledger_b = DurableEvidenceLedger::open(
            store.clone(),
            keys.clone(),
            tenant_b.clone(),
            clock_at(NOW),
        )
        .await
        .unwrap();
        ledger_b
            .admit(default_submission(wire_b, sig_b))
            .await
            .unwrap();

        // Two commits landed after the seal and the shared journal really advanced (the foreign
        // record took the next store-wide sequence); tenant-1's evidence revision did not move.
        let sealed: EvidenceStateManifest = serde_json::from_slice(&manifest).unwrap();
        assert_eq!(sealed.tenant_evidence_revision, 1);
        assert_eq!(store.journal_len_for_test().unwrap(), (2, 2));
        assert_eq!(store.tenant_journal_head("tenant-1").await.unwrap(), 1);
        assert_eq!(store.tenant_journal_head("tenant-2").await.unwrap(), 1);

        ledger
            .verify_state_manifest(&manifest)
            .await
            .expect("foreign and authority commits must not stale the manifest");

        // Resealing now yields the identical manifest: the sealed identity is stable under
        // unrelated commits, which is what lets a derivation-time snapshot survive to the
        // projection request (computation-F2).
        let resealed = ledger.seal_state_manifest(&sign).await.unwrap();
        assert_eq!(manifest, resealed);

        // The tenant's own commit still advances its revision and stales the old manifest.
        let (wire, sig) = signed_event_wire("event-2", "actor-1", "idem-2", "fact-2", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        assert_eq!(store.tenant_journal_head("tenant-1").await.unwrap(), 2);
        assert!(matches!(
            ledger.verify_state_manifest(&manifest).await,
            Err(EvidencePersistenceError::StaleSnapshotRefused)
        ));
    }

    /// F5: a foreign tenant's commits during the rebuild window cannot exhaust the
    /// stability fence — the fence compares tenant-1's evidence stream only, so the
    /// reopened ledger resyncs to the same tenant history instead of spinning on global
    /// high-water movement. Before tenant scoping, each foreign commit during a window
    /// counted as journal movement and three windows meant CorruptLedger.
    #[tokio::test]
    async fn reopen_ignores_foreign_tenant_and_store_global_journal_growth() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let other_signing = signing_key(2);
        let tenant_b = must(TenantId::new("tenant-2"));
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_signer(
            tenant_b.clone(),
            id("actor-1", MembershipHandle::new),
            verifying(&other_signing),
        )
        .unwrap();
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();

        // Grow the shared journal past tenant-1's cached view without touching tenant-1's
        // stream: three foreign evidence commits plus a service authority commit exceed the
        // three rebuild windows the old global fence would have refused through.
        let mut ledger_b = DurableEvidenceLedger::open(
            store.clone(),
            keys.clone(),
            tenant_b.clone(),
            clock_at(NOW),
        )
        .await
        .unwrap();
        for index in 0..3 {
            let mut envelope_b = envelope("actor-1", &format!("idem-foreign-{index}"));
            envelope_b.tenant_id = tenant_b.clone();
            let (wire_b, sig_b) = signed_event_wire_in(
                envelope_b,
                &format!("event-foreign-{index}"),
                "fact-foreign",
                &other_signing,
            );
            ledger_b
                .admit(default_submission(wire_b, sig_b))
                .await
                .unwrap();
        }
        commit_service_head(&store).await;
        // The shared journal grew by the three foreign rows (the authority commit added none);
        // tenant-1's stream did not move.
        assert_eq!(store.journal_len_for_test().unwrap(), (4, 4));
        assert_eq!(store.tenant_journal_head("tenant-2").await.unwrap(), 3);
        assert_eq!(store.tenant_journal_head("tenant-1").await.unwrap(), 1);

        // Reopen over the grown journal: tenant-1 sees exactly its own history.
        let reopened = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .expect("foreign and authority commits must not fail tenant-1's rebuild");
        assert_eq!(reopened.view().record_count(), 1);
        assert!(reopened.view().status(&event_ref("event-1")).is_some());
        assert!(
            reopened
                .view()
                .status(&event_ref("event-foreign-0"))
                .is_none()
        );
    }

    #[tokio::test]
    async fn rebuild_refuses_corrupt_history() {
        let store = InMemoryStore::new();
        // Store a row whose bytes are not a persistence entry, straight through the store API.
        store
            .put_evidence_record(&EvidenceRecordEnvelope {
                record_kind: "typed-interaction-event".to_owned(),
                record_id: "event-bad".to_owned(),
                delivery: EvidenceDeliveryKey {
                    tenant_id: "tenant-1".to_owned(),
                    key_epoch: 1,
                    idempotency_key: "idem-bad".to_owned(),
                },
                record_bytes: b"this is not a serialized entry".to_vec(),
            })
            .await
            .unwrap();
        // A partially rebuilt ledger is never served: the open refuses.
        assert!(matches!(
            DurableEvidenceLedger::open(store, attested_keys(), tenant(), clock_at(NOW)).await,
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));
    }

    // ------------------------------------------------------------------
    // Canonical continuity: forward-only, signed, nondisclosing
    // ------------------------------------------------------------------

    #[tokio::test]
    async fn derivation_governor_artifacts_require_this_ledgers_governor_and_tenant() {
        let store = InMemoryStore::new();
        let governor = signing_key(9);
        let mut keys = attested_keys();
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        let ledger = DurableEvidenceLedger::open(store, keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let content = br#"{"projection_epoch":2,"room_id":"room-1"}"#;
        let signature = governor.sign(content).to_bytes();
        let signature_hex = encode_hex(&signature);
        let signature_sha256 = sha256_hex(&signature);
        ledger
            .verify_derivation_governor_artifact(
                &tenant(),
                content,
                &signature_hex,
                &signature_sha256,
            )
            .unwrap();
        assert!(matches!(
            ledger.verify_derivation_governor_artifact(
                &TenantId::new("tenant-2").unwrap(),
                content,
                &signature_hex,
                &signature_sha256,
            ),
            Err(EvidencePersistenceError::ForeignManifestRefused)
        ));
        assert!(
            ledger
                .verify_derivation_governor_artifact(
                    &tenant(),
                    b"forged",
                    &signature_hex,
                    &signature_sha256,
                )
                .is_err()
        );
    }

    #[tokio::test]
    async fn continuity_roster_is_forward_only_signed_and_nondisclosing() {
        let store = InMemoryStore::new();
        let governor = signing_key(9);
        let mut keys = attested_keys();
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();

        let entries = vec![
            roster_entry("handle-a", "group-1", ContinuityDisposition::Established),
            roster_entry("handle-b", "group-1", ContinuityDisposition::Established),
            roster_entry("handle-c", "group-2", ContinuityDisposition::Established),
            roster_entry("handle-d", "group-3", ContinuityDisposition::Established),
        ];
        let (wire, sig) = signed_roster_wire(1, entries, &governor);
        publish_continuity_roster(&store, &keys, wire, &sig)
            .await
            .unwrap();

        let roster = open_continuity_roster(&store, &keys, &tenant())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(roster.content.roster_version, 1);

        // Nondisclosure: the answer is only a count of distinct influence budgets, and only the
        // roster's ENTIRE handle set may be queried (W-I). The published roster holds four
        // established handles across three groups, so the full-set query discloses only "3".
        let handle = |name: &str| id(name, MembershipHandle::new);
        let safety = InspectionRequestor::RestrictedSafetyProcess;
        let full_set = [
            handle("handle-a"),
            handle("handle-b"),
            handle("handle-c"),
            handle("handle-d"),
        ];
        let whole = shared_control_budget(&safety, &roster, &full_set).unwrap();
        assert_eq!(
            whole,
            ControlBudgetView {
                distinct_influence_budgets: 3
            }
        );

        // W-I: a strict subset is refused rather than answered, so pairwise probing cannot
        // narrow the partition one query at a time.
        assert!(matches!(
            shared_control_budget(&safety, &roster, &[handle("handle-a"), handle("handle-b")]),
            Err(EvidencePersistenceError::ContinuityUnavailable)
        ));
        // W-I: a requestor other than the restricted safety process is refused outright, even
        // naming the full set.
        let record_actor = InspectionRequestor::RecordActor {
            application_id: app(),
            handle: handle("handle-a"),
        };
        assert!(matches!(
            shared_control_budget(&record_actor, &roster, &full_set),
            Err(EvidencePersistenceError::InspectionRefused)
        ));
        // An empty query is out of bounds.
        assert!(matches!(
            shared_control_budget(&safety, &roster, &[]),
            Err(EvidencePersistenceError::CollectionBound { .. })
        ));
        // Contested continuity fails closed as unavailable, never adverse: a roster whose full
        // handle set includes a contested handle is unavailable rather than counted.
        let (contested_roster, _) = signed_roster_wire(
            1,
            vec![
                roster_entry("handle-a", "group-1", ContinuityDisposition::Established),
                roster_entry("handle-b", "group-2", ContinuityDisposition::Contested),
            ],
            &governor,
        );
        assert!(matches!(
            shared_control_budget(
                &safety,
                &contested_roster,
                &[handle("handle-a"), handle("handle-b")]
            ),
            Err(EvidencePersistenceError::ContinuityUnavailable)
        ));

        // Forward-only: the same version is refused, a higher version advances.
        let (repeat, repeat_sig) = signed_roster_wire(
            1,
            vec![roster_entry(
                "handle-a",
                "group-1",
                ContinuityDisposition::Established,
            )],
            &governor,
        );
        assert!(matches!(
            publish_continuity_roster(&store, &keys, repeat, &repeat_sig).await,
            Err(EvidencePersistenceError::RosterVersionRefused)
        ));
        let (v2, v2_sig) = signed_roster_wire(
            2,
            vec![
                roster_entry("handle-a", "group-1", ContinuityDisposition::Established),
                roster_entry("handle-b", "group-1", ContinuityDisposition::Established),
            ],
            &governor,
        );
        publish_continuity_roster(&store, &keys, v2, &v2_sig)
            .await
            .unwrap();
        assert_eq!(
            open_continuity_roster(&store, &keys, &tenant())
                .await
                .unwrap()
                .unwrap()
                .content
                .roster_version,
            2
        );

        // A duplicate handle is refused.
        let (dup, dup_sig) = signed_roster_wire(
            3,
            vec![
                roster_entry("handle-a", "group-1", ContinuityDisposition::Established),
                roster_entry("handle-a", "group-2", ContinuityDisposition::Established),
            ],
            &governor,
        );
        assert!(matches!(
            publish_continuity_roster(&store, &keys, dup, &dup_sig).await,
            Err(EvidencePersistenceError::RosterHandleDuplicate)
        ));

        // A roster signed by the wrong key is refused.
        let impostor = signing_key(10);
        let (bad, bad_sig) = signed_roster_wire(
            3,
            vec![roster_entry(
                "handle-a",
                "group-1",
                ContinuityDisposition::Established,
            )],
            &impostor,
        );
        assert!(matches!(
            publish_continuity_roster(&store, &keys, bad, &bad_sig).await,
            Err(EvidencePersistenceError::SignatureVerificationFailed)
        ));

        // Without an established governor, publication fails closed.
        let empty_keys = attested_keys();
        let (nogov, nogov_sig) = signed_roster_wire(
            3,
            vec![roster_entry(
                "handle-a",
                "group-1",
                ContinuityDisposition::Established,
            )],
            &governor,
        );
        assert!(matches!(
            publish_continuity_roster(&store, &empty_keys, nogov, &nogov_sig).await,
            Err(EvidencePersistenceError::UnknownContinuityGovernor)
        ));

        // A content digest that does not bind the content is refused.
        let (mut mismatch, mismatch_sig) = signed_roster_wire(
            3,
            vec![roster_entry(
                "handle-a",
                "group-1",
                ContinuityDisposition::Established,
            )],
            &governor,
        );
        mismatch.content_digest = format!("sha256:{}", "0".repeat(64));
        assert!(matches!(
            publish_continuity_roster(&store, &keys, mismatch, &mismatch_sig).await,
            Err(EvidencePersistenceError::Contract(
                EvidenceContractError::ContentDigestMismatch
            ))
        ));
    }

    #[test]
    fn continuity_registry_establishment_fails_closed() {
        let governor = signing_key(9);
        let other = signing_key(11);
        let mut keys = attested_keys();
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        assert!(matches!(
            keys.establish_continuity_governor(tenant(), verifying(&other)),
            Err(EvidencePersistenceError::SignerAlreadyEstablished)
        ));
        assert!(matches!(
            keys.establish_continuity_governor(
                must(TenantId::new("tenant-2")),
                verifying(&governor)
            ),
            Err(EvidencePersistenceError::VerifyingKeyReuse)
        ));
    }

    // ------------------------------------------------------------------
    // Review-hardening regressions: rebuild ordering, journal cross-checks,
    // re-verification, roster and manifest authentication, clock and bounds
    // ------------------------------------------------------------------

    fn transition_submission(
        wire: EvidenceLifecycleTransitionWire,
        signature_hex: String,
    ) -> TransitionSubmission {
        TransitionSubmission {
            wire,
            signature_hex,
            provenance: provenance(ProvenanceChannel::DirectObservation),
        }
    }

    /// Stores one transition signed by `signer` as a row, past the checks a new submission meets.
    async fn store_transition_row(
        store: &InMemoryStore,
        keys: &EvidenceKeyRegistry,
        ledger: &DurableEvidenceLedger<InMemoryStore>,
        wire: EvidenceLifecycleTransitionWire,
        signature_hex: String,
        signer: &EvidenceSigner,
    ) {
        let transition_id = wire.content.transition_id.as_str().to_owned();
        let actor = wire.content.actor_handle.clone();
        let target = wire.content.target.clone();
        let expected_lifecycle_revision = ledger.view().lifecycle_revision(&target).unwrap();
        let channel = match signer {
            EvidenceSigner::TrustedActor => ProvenanceChannel::DirectObservation,
            EvidenceSigner::WorkloadClient(_) => ProvenanceChannel::ConsumerDeclaration,
        };
        let mut entry = PersistedTransitionEntry {
            schema_version: EVIDENCE_TRANSITION_ENTRY_SCHEMA.to_owned(),
            admitted_under: AdmittedUnder::of(signer),
            application_id: app(),
            ingested_at_unix_seconds: NOW,
            signature_hex,
            provenance: provenance(channel),
            expected_lifecycle_revision,
            resulting_lifecycle_revision: expected_lifecycle_revision + 1,
            wire,
            attestation_mac: String::new(),
        };
        let attestation_bytes = transition_attestation_bytes(&entry).unwrap();
        entry.attestation_mac = keys
            .entry_mac(&entry.admitted_under, &tenant(), &actor, &attestation_bytes)
            .unwrap();
        store
            .put_evidence_transition(&EvidenceTransitionEnvelope {
                transition_id,
                target_kind: record_kind_of(&target).to_owned(),
                target_id: record_id_of(&target),
                delivery: transition_delivery_key("tenant-1", &entry),
                expected_lifecycle_revision,
                transition_bytes: serde_json::to_vec(&entry).unwrap(),
            })
            .await
            .unwrap();
    }

    /// C-A: same-second transitions replay in journal order, never by identifier. The live
    /// history dispute → appeal → withdrawal is legitimate; its identifiers are chosen so a
    /// lexicographic replay would run withdrawal first and then find dispute forbidden from
    /// Withdrawn — a history that would never converge. Journal order rebuilds it identically.
    #[tokio::test]
    async fn same_second_transitions_replay_in_journal_order_not_identifier_order() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let disputer = signing_key(2);
        let appellant = signing_key(3);
        let keys = registry(&[
            ("actor-1", &signing),
            ("actor-2", &disputer),
            ("actor-3", &appellant),
        ]);
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();

        // Live order, all stamped in the same ingestion second, identifiers adversarial to it.
        let steps: [(
            &str,
            &str,
            &str,
            TransitionKind,
            &SigningKey,
            LifecycleStatus,
        ); 3] = [
            (
                "zz-dispute",
                "actor-2",
                "idem-d",
                TransitionKind::Dispute,
                &disputer,
                LifecycleStatus::Disputed,
            ),
            (
                "mm-appeal",
                "actor-3",
                "idem-a",
                TransitionKind::Appeal,
                &appellant,
                LifecycleStatus::Active,
            ),
            (
                "aa-withdraw",
                "actor-1",
                "idem-w",
                TransitionKind::Withdrawal,
                &signing,
                LifecycleStatus::Withdrawn,
            ),
        ];
        for (transition_id, actor, key, kind, signer, expected) in steps {
            let (twire, tsig) = signed_transition_wire(
                transition_id,
                actor,
                key,
                event_ref("event-1"),
                kind,
                &digest,
                signer,
            );
            if kind == TransitionKind::Appeal {
                // An appeal stored before appeals were refused.
                assert!(matches!(
                    ledger
                        .submit_transition(transition_submission(twire.clone(), tsig.clone()))
                        .await,
                    Err(EvidencePersistenceError::Contract(
                        EvidenceContractError::TransitionAuthorityMismatch
                    ))
                ));
                store_transition_row(
                    &store,
                    &keys,
                    &ledger,
                    twire,
                    tsig,
                    &EvidenceSigner::TrustedActor,
                )
                .await;
                continue;
            }
            assert_eq!(
                ledger
                    .submit_transition(transition_submission(twire, tsig))
                    .await
                    .unwrap(),
                expected
            );
        }
        // The journal records the live order, which is not the identifier order.
        let journaled: Vec<String> = store
            .tenant_journal(tenant().as_str(), 0, 100)
            .await
            .unwrap()
            .into_iter()
            .filter_map(|record| match record.record.event {
                StoreEvent::EvidenceTransitionStored { transition_id, .. } => Some(transition_id),
                _ => None,
            })
            .collect();
        assert_eq!(journaled, ["zz-dispute", "mm-appeal", "aa-withdraw"]);
        let mut lexicographic = journaled.clone();
        lexicographic.sort();
        assert_ne!(lexicographic, journaled);

        let mut reopened =
            DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
                .await
                .unwrap();
        assert_eq!(reopened.view(), ledger.view());
        assert_eq!(
            reopened.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Withdrawn)
        );

        // The stored appeal ended the dispute, so the author may still bring the record back.
        let (twire, tsig) = signed_transition_wire(
            "re-entry",
            "actor-1",
            "idem-r",
            event_ref("event-1"),
            TransitionKind::ReEntry,
            &digest,
            &signing,
        );
        assert_eq!(
            reopened
                .submit_transition(transition_submission(twire, tsig))
                .await
                .unwrap(),
            LifecycleStatus::Active
        );
    }

    /// Transitions stamped after the record expired are durable history like any other: they
    /// redeliver as duplicates and rebuild to the same view, erasure and its tombstone included.
    #[tokio::test]
    async fn transitions_after_expiry_persist_redeliver_and_rebuild() {
        const EXPIRED: u64 = 3_000;
        let store = InMemoryStore::new();
        let (signing, other) = (signing_key(1), signing_key(2));
        let keys = registry(&[("actor-1", &signing), ("actor-2", &other)]);
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let mut digests = Vec::new();
        for n in 1..=2 {
            let (wire, sig) = signed_event_wire(
                &format!("event-{n}"),
                "actor-1",
                &format!("idem-{n}"),
                &format!("fact-{n}"),
                &signing,
            );
            digests.push(wire.content_digest.clone());
            ledger.admit(default_submission(wire, sig)).await.unwrap();
        }
        drop(ledger);
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(EXPIRED))
                .await
                .unwrap();
        for (label, event, actor, signer, kind, expected) in [
            (
                "dispute",
                1,
                "actor-2",
                &other,
                TransitionKind::Dispute,
                LifecycleStatus::Disputed,
            ),
            (
                "withdraw",
                1,
                "actor-1",
                &signing,
                TransitionKind::Withdrawal,
                LifecycleStatus::Withdrawn,
            ),
            (
                "erase",
                2,
                "actor-2",
                &other,
                TransitionKind::Erasure,
                LifecycleStatus::Erased,
            ),
        ] {
            let (mut wire, _) = signed_transition_wire(
                label,
                actor,
                &format!("idem-{label}"),
                event_ref(&format!("event-{event}")),
                kind,
                &digests[event - 1],
                signer,
            );
            (wire.content.occurred_at, wire.content.expires_at) = (EXPIRED - 10, EXPIRED + 1_000);
            let bytes = serde_json::to_vec(&wire.content).unwrap();
            let signature = signer.sign(&bytes).to_bytes();
            wire.content_digest = sha256_hex(&bytes);
            wire.signature_sha256 = sha256_hex(&signature);
            let submission = transition_submission(wire, encode_hex(&signature));
            assert_eq!(
                ledger.submit_transition(submission.clone()).await.unwrap(),
                expected,
                "{label}"
            );
            let settled = ledger.view().clone();
            assert_eq!(
                ledger.submit_transition(submission).await.unwrap(),
                expected,
                "{label} redelivered"
            );
            assert_eq!(ledger.view(), &settled);
        }
        assert!(matches!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-2")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Erased { .. }
        ));
        let reopened = DurableEvidenceLedger::open(store, keys, tenant(), clock_at(EXPIRED))
            .await
            .unwrap();
        assert_eq!(reopened.view(), ledger.view());
    }

    /// C-C: a tombstoned record whose authoritative erasure transition was deleted out from
    /// under it must not rebuild as Active. The surviving journal event and the Erased row both
    /// contradict the missing row, and the rebuild refuses rather than resurrecting.
    #[tokio::test]
    async fn rebuild_refuses_a_deleted_erasure_transition_as_resurrection() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let eraser = signing_key(2);
        let keys = registry(&[("actor-1", &signing), ("actor-2", &eraser)]);
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let (twire, tsig) = signed_transition_wire(
            "transition-erase",
            "actor-2",
            "idem-erase",
            event_ref("event-1"),
            TransitionKind::Erasure,
            &digest,
            &eraser,
        );
        ledger
            .submit_transition(transition_submission(twire, tsig))
            .await
            .unwrap();
        assert!(matches!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Erased { .. }
        ));
        // A genuine reopen still rebuilds the erased status before the tampering.
        assert_eq!(
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap()
                .view()
                .status(&event_ref("event-1")),
            Some(LifecycleStatus::Erased)
        );

        store
            .remove_evidence_transition_for_test("tenant-1", "transition-erase")
            .unwrap();
        assert!(matches!(
            DurableEvidenceLedger::open(store, keys, tenant(), clock_at(NOW)).await,
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));
    }

    fn stored_entry(
        store: &InMemoryStore,
    ) -> impl std::future::Future<Output = PersistedEvidenceEntry> {
        let store = store.clone();
        async move {
            let row = store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap();
            let EvidencePayload::Available { record_bytes } = row.payload else {
                panic!("record should be available");
            };
            decode_evidence_entry(&record_bytes).unwrap()
        }
    }

    /// C-D: rebuild re-verifies every stored signature. A row whose content was rewritten with
    /// a recomputed unkeyed witness AND a recomputed Phase 2 content digest still fails, because
    /// the ed25519 signature covers the canonical content bytes and the tamperer has no key.
    #[tokio::test]
    async fn rebuild_refuses_tampered_record_bytes_even_with_a_recomputed_witness() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();

        let mut entry = stored_entry(&store).await;
        let PersistedRecord::Event { wire } = &mut entry.record else {
            panic!("stored record should be an event");
        };
        wire.content.room_id = id("room-2", RoomId::new);
        // The Phase 2 digest is recomputed so admission's own digest check would pass; only
        // the signature — which the tamperer cannot recompute — now disagrees.
        wire.content_digest = sha256_hex(&serde_json::to_vec(&wire.content).unwrap());
        let tampered = serde_json::to_vec(&entry).unwrap();
        store
            .overwrite_evidence_record_bytes_for_test(
                "tenant-1",
                "typed-interaction-event",
                "event-1",
                tampered,
            )
            .unwrap();

        assert!(matches!(
            DurableEvidenceLedger::open(store, keys, tenant(), clock_at(NOW)).await,
            Err(EvidencePersistenceError::CorruptLedger { reason })
                if reason.contains("signature re-verification")
        ));
    }

    /// C-D: rebuild re-runs the Section 6 gates. A stored row whose provenance was rewritten to
    /// the propagated-or-inferred channel is refused on restart exactly as at admission, even
    /// though its signature still verifies (the signature does not cover provenance).
    #[tokio::test]
    async fn rebuild_refuses_a_stored_propagated_provenance_row() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();

        let mut entry = stored_entry(&store).await;
        entry.provenance.channel = ProvenanceChannel::PropagatedOrInferred;
        let tampered = serde_json::to_vec(&entry).unwrap();
        store
            .overwrite_evidence_record_bytes_for_test(
                "tenant-1",
                "typed-interaction-event",
                "event-1",
                tampered,
            )
            .unwrap();

        assert!(matches!(
            DurableEvidenceLedger::open(store, keys, tenant(), clock_at(NOW)).await,
            Err(EvidencePersistenceError::CorruptLedger { reason })
                if reason.contains("metadata attestation")
        ));
    }

    /// C-D: an empty registry refuses to open a store that holds records. A restart that lost
    /// its governance-established keys cannot serve evidence it can no longer authenticate.
    #[tokio::test]
    async fn rebuild_refuses_an_empty_registry_when_records_exist() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();

        assert!(matches!(
            DurableEvidenceLedger::open(store.clone(), attested_keys(), tenant(), clock_at(NOW))
                .await,
            Err(EvidencePersistenceError::CorruptLedger { reason })
                if reason.contains("signature re-verification")
        ));
        // An empty store still opens under an empty registry: nothing to authenticate.
        assert!(
            DurableEvidenceLedger::open(
                InMemoryStore::new(),
                attested_keys(),
                tenant(),
                clock_at(NOW)
            )
            .await
            .is_ok()
        );
    }

    /// C-E / Ray3 / Ray4: the governor signature is stored with the roster and re-verified on
    /// every open; a stored roster whose signature or bytes were replaced is corrupt and refuses
    /// both the open and any later advance. The signature is checked before any per-entry scan,
    /// and the duplicate-handle scan is re-run on open.
    #[tokio::test]
    async fn stored_roster_signature_is_re_verified_on_open() {
        let store = InMemoryStore::new();
        let governor = signing_key(9);
        let impostor = signing_key(10);
        let mut keys = attested_keys();
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();

        // Genuine round-trip: what was published is what opens.
        let (wire, sig) = signed_roster_wire(
            1,
            vec![
                roster_entry("handle-a", "group-1", ContinuityDisposition::Established),
                roster_entry("handle-b", "group-2", ContinuityDisposition::Established),
            ],
            &governor,
        );
        publish_continuity_roster(&store, &keys, wire.clone(), &sig)
            .await
            .unwrap();
        assert_eq!(
            open_continuity_roster(&store, &keys, &tenant())
                .await
                .unwrap()
                .unwrap(),
            wire
        );
        let stored = store
            .get_continuity_roster("tenant-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.roster.signature_hex, sig);

        // Ray3: an impostor-signed roster that ALSO repeats a handle is refused for its
        // signature, before the entries are ever scanned.
        let (bad, bad_sig) = signed_roster_wire(
            2,
            vec![
                roster_entry("handle-a", "group-1", ContinuityDisposition::Established),
                roster_entry("handle-a", "group-2", ContinuityDisposition::Established),
            ],
            &impostor,
        );
        assert!(matches!(
            publish_continuity_roster(&store, &keys, bad, &bad_sig).await,
            Err(EvidencePersistenceError::SignatureVerificationFailed)
        ));

        // Tampered signature: the same bytes re-sealed by an impostor, written straight to the
        // store at the current revision. Open refuses; so does any advance past it.
        let content_bytes = serde_json::to_vec(&wire.content).unwrap();
        let forged = encode_hex(&impostor.sign(&content_bytes).to_bytes());
        store
            .put_continuity_roster(
                "tenant-1",
                &SealedContinuityRoster {
                    roster_bytes: stored.roster.roster_bytes.clone(),
                    signature_hex: forged,
                },
                Some(stored.revision),
            )
            .await
            .unwrap();
        assert!(matches!(
            open_continuity_roster(&store, &keys, &tenant()).await,
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));
        let (v2, v2_sig) = signed_roster_wire(
            2,
            vec![roster_entry(
                "handle-a",
                "group-1",
                ContinuityDisposition::Established,
            )],
            &governor,
        );
        assert!(matches!(
            publish_continuity_roster(&store, &keys, v2, &v2_sig).await,
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));

        // Ray4: a stored roster that repeats a handle — even under a genuine governor signature
        // — is corrupt on open, so the publish-time duplicate scan cannot be bypassed by writing
        // the row directly.
        let (dup, dup_sig) = signed_roster_wire(
            3,
            vec![
                roster_entry("handle-a", "group-1", ContinuityDisposition::Established),
                roster_entry("handle-a", "group-2", ContinuityDisposition::Established),
            ],
            &governor,
        );
        let revision = store
            .get_continuity_roster("tenant-1")
            .await
            .unwrap()
            .unwrap()
            .revision;
        store
            .put_continuity_roster(
                "tenant-1",
                &SealedContinuityRoster {
                    roster_bytes: serde_json::to_vec(&dup).unwrap(),
                    signature_hex: dup_sig,
                },
                Some(revision),
            )
            .await
            .unwrap();
        assert!(matches!(
            open_continuity_roster(&store, &keys, &tenant()).await,
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));
    }

    /// W-A: the live view swaps BEFORE the tombstone write. When the tombstone write fails, the
    /// durable transition row and the Erased view agree, the durable record is a pending erasure,
    /// and the next rebuild completes it — never a store that is erased while the view is Active.
    #[tokio::test]
    async fn tombstone_failure_after_view_swap_leaves_a_pending_erasure_rebuild_completes() {
        let inner = InMemoryStore::new();
        let faulty = FaultInjectedStore {
            fail_erasure: true,
            ..FaultInjectedStore::new(inner.clone())
        };
        let signing = signing_key(1);
        let eraser = signing_key(2);
        let keys = registry(&[("actor-1", &signing), ("actor-2", &eraser)]);
        let mut ledger = DurableEvidenceLedger::open(faulty, keys.clone(), tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let (twire, tsig) = signed_transition_wire(
            "transition-erase",
            "actor-2",
            "idem-erase",
            event_ref("event-1"),
            TransitionKind::Erasure,
            &digest,
            &eraser,
        );
        assert!(matches!(
            ledger
                .submit_transition(transition_submission(twire, tsig))
                .await,
            Err(EvidencePersistenceError::Store(StoreError::Backend { .. }))
        ));
        // The view already says Erased; the durable transition exists; the payload is still
        // Available: exactly a pending erasure.
        assert_eq!(
            ledger.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Erased)
        );
        assert!(
            inner
                .get_evidence_transition("tenant-1", "transition-erase")
                .await
                .unwrap()
                .is_some()
        );
        assert!(matches!(
            inner
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Available { .. }
        ));
        // The next rebuild over the healthy store completes the tombstone and agrees with the
        // view the faulty ledger already served.
        let reopened = DurableEvidenceLedger::open(inner.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        assert_eq!(reopened.view(), ledger.view());
        assert!(matches!(
            inner
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Erased { .. }
        ));
    }

    #[tokio::test]
    async fn later_duplicate_erasure_retry_uses_original_persisted_ingestion_time() {
        let inner = InMemoryStore::new();
        let faulty = FaultInjectedStore {
            fail_erasure: true,
            ..FaultInjectedStore::new(inner.clone())
        };
        let signing = signing_key(1);
        let eraser = signing_key(2);
        let keys = registry(&[("actor-1", &signing), ("actor-2", &eraser)]);
        let mut ledger = DurableEvidenceLedger::open(faulty, keys.clone(), tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let (twire, tsig) = signed_transition_wire(
            "transition-erase",
            "actor-2",
            "idem-erase",
            event_ref("event-1"),
            TransitionKind::Erasure,
            &digest,
            &eraser,
        );
        assert!(
            ledger
                .submit_transition(transition_submission(twire.clone(), tsig.clone()))
                .await
                .is_err()
        );

        ledger.store.fail_erasure = false;
        ledger.clock = clock_at(NOW + 1);
        assert_eq!(
            ledger
                .submit_transition(transition_submission(twire, tsig))
                .await
                .unwrap(),
            LifecycleStatus::Erased
        );
        let reopened = DurableEvidenceLedger::open(inner, keys, tenant(), clock_at(NOW + 1))
            .await
            .unwrap();
        assert_eq!(
            reopened.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Erased)
        );
    }

    /// W-B: durable inspection authorization enforces the STORED authority declaration. A
    /// requestor cannot widen access by presenting a declaration of their own — the free
    /// matrix function would accept a synthesized one, but the durable path never consults it.
    #[tokio::test]
    async fn inspection_is_authorized_against_the_stored_declaration_not_a_synthesized_one() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let bound = envelope_with(
            "actor-1",
            "idem-1",
            VisibilityDefault::PurposeBoundRecipient,
            PortabilityDefault::PortablePassportEvidence,
        );
        let (wire, sig) = signed_event_wire_in(bound.clone(), "event-1", "fact-1", &signing);
        let mut submission = default_submission(wire, sig);
        submission.authority = RecordAuthorityDeclaration {
            purposes: BTreeSet::from([id("capability-evidence", RegisteredPurposeId::new)]),
            conflicts: BTreeSet::from([id("other-purpose", RegisteredPurposeId::new)]),
            independence_dependencies: BTreeSet::new(),
        };
        ledger.admit(submission).await.unwrap();

        let consumer = |purpose: &str| InspectionRequestor::ApplicationConsumer {
            application_id: app(),
            purpose: id(purpose, RegisteredPurposeId::new),
        };
        assert!(
            ledger
                .authorize_inspection(&consumer("capability-evidence"), &event_ref("event-1"))
                .await
                .is_ok()
        );
        assert!(matches!(
            ledger
                .authorize_inspection(&consumer("other-purpose"), &event_ref("event-1"))
                .await,
            Err(EvidencePersistenceError::InspectionRefused)
        ));
        assert!(matches!(
            ledger
                .authorize_inspection(&consumer("unregistered"), &event_ref("event-1"))
                .await,
            Err(EvidencePersistenceError::InspectionRefused)
        ));
        // The bypass: a caller-synthesized declaration naming the unregistered purpose would
        // satisfy the bare matrix — which is exactly why the matrix is crate-internal and the
        // durable path reads the declaration from the store instead.
        let synthesized = RecordAuthorityDeclaration {
            purposes: BTreeSet::from([id("unregistered", RegisteredPurposeId::new)]),
            conflicts: BTreeSet::new(),
            independence_dependencies: BTreeSet::new(),
        };
        assert!(authorize_inspection(&consumer("unregistered"), &bound, &synthesized).is_ok());
        assert!(matches!(
            ledger
                .authorize_inspection(&consumer("unregistered"), &event_ref("event-1"))
                .await,
            Err(EvidencePersistenceError::InspectionRefused)
        ));
        // An unknown record is unknown, not authorized.
        assert!(matches!(
            ledger
                .authorize_inspection(&consumer("capability-evidence"), &event_ref("event-9"))
                .await,
            Err(EvidencePersistenceError::Contract(
                EvidenceContractError::UnknownRecord
            ))
        ));
    }

    /// W-D: the declared content digest must bind the canonical content BEFORE the duplicate
    /// delivery short-circuit trusts it. A submission that copies an admitted record's digest
    /// under that record's delivery identity — with different, genuinely signed content — is a
    /// digest mismatch, never a "duplicate", on both the record and the transition path.
    #[tokio::test]
    async fn content_digest_must_bind_content_before_the_duplicate_short_circuit() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (first, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let admitted_digest = first.content_digest.clone();
        ledger.admit(default_submission(first, sig)).await.unwrap();

        // Different content, correctly signed, same delivery identity, copied digest.
        let (mut copied, copied_sig) =
            signed_event_wire("event-2", "actor-1", "idem-1", "fact-2", &signing);
        copied.content_digest = admitted_digest.clone();
        assert!(matches!(
            ledger.admit(default_submission(copied, copied_sig)).await,
            Err(EvidencePersistenceError::Contract(
                EvidenceContractError::ContentDigestMismatch
            ))
        ));
        assert_eq!(ledger.view().record_count(), 1);
        assert_eq!(
            store.list_evidence_records("tenant-1").await.unwrap().len(),
            1
        );

        // The transition path: a withdrawal is admitted, then a re-entry copies its digest under
        // its delivery identity. Without the binding check the redelivery short-circuit would
        // return the unchanged status; with it the copy is a mismatch.
        let (withdraw, withdraw_sig) = signed_transition_wire(
            "transition-w",
            "actor-1",
            "idem-t",
            event_ref("event-1"),
            TransitionKind::Withdrawal,
            &admitted_digest,
            &signing,
        );
        let withdrawn_digest = withdraw.content_digest.clone();
        assert_eq!(
            ledger
                .submit_transition(transition_submission(withdraw, withdraw_sig))
                .await
                .unwrap(),
            LifecycleStatus::Withdrawn
        );
        let (mut reentry, reentry_sig) = signed_transition_wire(
            "transition-r",
            "actor-1",
            "idem-t",
            event_ref("event-1"),
            TransitionKind::ReEntry,
            &admitted_digest,
            &signing,
        );
        reentry.content_digest = withdrawn_digest;
        assert!(matches!(
            ledger
                .submit_transition(transition_submission(reentry, reentry_sig))
                .await,
            Err(EvidencePersistenceError::Contract(
                EvidenceContractError::ContentDigestMismatch
            ))
        ));
        assert_eq!(
            ledger.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Withdrawn)
        );
        assert_eq!(
            store
                .list_evidence_transitions("tenant-1")
                .await
                .unwrap()
                .len(),
            1
        );
    }

    /// W-E: publication is fenced by the store's compare-and-set revision. A publisher whose
    /// read raced another publisher's write is refused by the store and changes nothing.
    #[tokio::test]
    async fn stale_roster_revision_publish_is_refused_by_the_store_fence() {
        let inner = InMemoryStore::new();
        let governor = signing_key(9);
        let mut keys = attested_keys();
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        let (v1, v1_sig) = signed_roster_wire(
            1,
            vec![roster_entry(
                "handle-a",
                "group-1",
                ContinuityDisposition::Established,
            )],
            &governor,
        );
        publish_continuity_roster(&inner, &keys, v1.clone(), &v1_sig)
            .await
            .unwrap();

        // The stale publisher never saw v1 land, so its fence says "no row yet".
        let stale = FaultInjectedStore {
            stale_roster_read: true,
            ..FaultInjectedStore::new(inner.clone())
        };
        let (v2, v2_sig) = signed_roster_wire(
            2,
            vec![roster_entry(
                "handle-b",
                "group-2",
                ContinuityDisposition::Established,
            )],
            &governor,
        );
        assert!(matches!(
            publish_continuity_roster(&stale, &keys, v2.clone(), &v2_sig).await,
            Err(EvidencePersistenceError::Store(
                StoreError::RevisionConflict {
                    expected: None,
                    found: Some(1),
                }
            ))
        ));
        let stored = inner
            .get_continuity_roster("tenant-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.revision, SnapshotRevision(1));
        assert_eq!(
            open_continuity_roster(&inner, &keys, &tenant())
                .await
                .unwrap()
                .unwrap(),
            v1
        );
        // A publisher that read the current revision advances exactly once.
        publish_continuity_roster(&inner, &keys, v2, &v2_sig)
            .await
            .unwrap();
        assert_eq!(
            inner
                .get_continuity_roster("tenant-1")
                .await
                .unwrap()
                .unwrap()
                .revision,
            SnapshotRevision(2)
        );
    }

    /// W-F: the journal must be gapless. An excised middle row refuses the rebuild and every
    /// manifest derivation, rather than being read past.
    #[tokio::test]
    async fn rebuild_refuses_a_journal_with_an_excised_middle_row() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let governor = signing_key(9);
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        for (event, key, fact) in [
            ("event-1", "idem-1", "fact-1"),
            ("event-2", "idem-2", "fact-2"),
            ("event-3", "idem-3", "fact-3"),
        ] {
            let (wire, sig) = signed_event_wire(event, "actor-1", key, fact, &signing);
            ledger.admit(default_submission(wire, sig)).await.unwrap();
        }
        assert_eq!(
            store
                .tenant_journal(tenant().as_str(), 0, 100)
                .await
                .unwrap()
                .len(),
            3
        );
        // Before the excision the store reopens and seals cleanly.
        DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
            .await
            .unwrap();

        store
            .remove_journal_record_for_test(tenant().as_str(), 2)
            .unwrap();
        assert!(matches!(
            DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW)).await,
            Err(EvidencePersistenceError::CorruptLedger { reason })
                if reason.contains("not gapless")
        ));
        assert!(matches!(
            ledger
                .seal_state_manifest(|bytes| encode_hex(&governor.sign(bytes).to_bytes()))
                .await,
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));
        assert!(matches!(
            ledger.derivation_records().await,
            Err(EvidencePersistenceError::CorruptLedger { reason })
                if reason.contains("not gapless")
        ));
    }

    /// W-G: a state manifest is authenticated under the tenant's governor key before any
    /// coordinate is compared. Unsigned, impostor-signed, and silently edited manifests are all
    /// unauthenticated — never "stale", never "rolled back" — and a ledger with no governor
    /// established cannot verify even a genuine one.
    #[tokio::test]
    async fn unsigned_or_forged_manifests_are_refused_before_coordinate_comparison() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let governor = signing_key(9);
        let impostor = signing_key(10);
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let manifest_bytes = ledger
            .seal_state_manifest(|bytes| encode_hex(&governor.sign(bytes).to_bytes()))
            .await
            .unwrap();
        ledger.verify_state_manifest(&manifest_bytes).await.unwrap();
        let genuine: EvidenceStateManifest = serde_json::from_slice(&manifest_bytes).unwrap();

        let mut unsigned = genuine.clone();
        unsigned.signature_hex = String::new();
        assert!(matches!(
            ledger
                .verify_state_manifest(&serde_json::to_vec(&unsigned).unwrap())
                .await,
            Err(EvidencePersistenceError::ManifestUnauthenticated)
        ));

        let mut forged = genuine.clone();
        forged.signature_hex = encode_hex(&impostor.sign(&forged.seal_bytes().unwrap()).to_bytes());
        assert!(matches!(
            ledger
                .verify_state_manifest(&serde_json::to_vec(&forged).unwrap())
                .await,
            Err(EvidencePersistenceError::ManifestUnauthenticated)
        ));

        // An edited coordinate under the genuine signature is unauthenticated, not stale.
        let mut edited = genuine.clone();
        edited.record_count += 1;
        assert!(matches!(
            ledger
                .verify_state_manifest(&serde_json::to_vec(&edited).unwrap())
                .await,
            Err(EvidencePersistenceError::ManifestUnauthenticated)
        ));

        // No governor established: even the genuine manifest cannot be authenticated.
        let ungoverned = DurableEvidenceLedger::open(
            store.clone(),
            registry(&[("actor-1", &signing)]),
            tenant(),
            clock_at(NOW),
        )
        .await
        .unwrap();
        assert!(matches!(
            ungoverned.verify_state_manifest(&manifest_bytes).await,
            Err(EvidencePersistenceError::ManifestUnauthenticated)
        ));
    }

    /// K-S6: a manifest binds the tenant it was sealed for, checked before signature and
    /// coordinates. Tenant A's manifest is foreign to tenant B's ledger whatever else it says.
    #[tokio::test]
    async fn a_manifest_sealed_for_another_tenant_is_foreign() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let governor = signing_key(9);
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let manifest = ledger
            .seal_state_manifest(|bytes| encode_hex(&governor.sign(bytes).to_bytes()))
            .await
            .unwrap();
        ledger.verify_state_manifest(&manifest).await.unwrap();

        let other_tenant = must(TenantId::new("tenant-2"));
        let mut other_keys = attested_keys();
        other_keys
            .establish_continuity_governor(other_tenant.clone(), verifying(&governor))
            .unwrap();
        let other = DurableEvidenceLedger::open(
            InMemoryStore::new(),
            other_keys,
            other_tenant,
            clock_at(NOW),
        )
        .await
        .unwrap();
        assert!(matches!(
            other.verify_state_manifest(&manifest).await,
            Err(EvidencePersistenceError::ForeignManifestRefused)
        ));
    }

    /// K-S1: the governed bounds on authority conflicts and independence dependencies refuse at
    /// bound + 1 with the exact field named; the bound itself is admitted.
    #[tokio::test]
    async fn authority_conflicts_and_dependencies_are_bounded() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let purpose = |index: usize| id(&format!("purpose-{index}"), RegisteredPurposeId::new);

        let (wire, sig) = signed_event_wire("e-conf", "actor-1", "k-conf", "fact-1", &signing);
        let mut submission = default_submission(wire, sig);
        submission.authority = RecordAuthorityDeclaration {
            purposes: BTreeSet::from([id("capability-evidence", RegisteredPurposeId::new)]),
            conflicts: (0..=MAX_AUTHORITY_CONFLICTS).map(purpose).collect(),
            independence_dependencies: BTreeSet::new(),
        };
        assert!(matches!(
            ledger.admit(submission).await,
            Err(EvidencePersistenceError::CollectionBound {
                field: "conflicts",
                ..
            })
        ));

        let (wire, sig) = signed_event_wire("e-dep", "actor-1", "k-dep", "fact-1", &signing);
        let mut submission = default_submission(wire, sig);
        submission.authority = RecordAuthorityDeclaration {
            purposes: BTreeSet::from([id("capability-evidence", RegisteredPurposeId::new)]),
            conflicts: BTreeSet::new(),
            independence_dependencies: (0..=MAX_INDEPENDENCE_DEPENDENCIES)
                .map(|index| id(&format!("fact-{index}"), UpstreamFactId::new))
                .collect(),
        };
        assert!(matches!(
            ledger.admit(submission).await,
            Err(EvidencePersistenceError::CollectionBound {
                field: "independence_dependencies",
                ..
            })
        ));
        assert!(
            store
                .list_evidence_records("tenant-1")
                .await
                .unwrap()
                .is_empty()
        );

        // Exactly the conflict bound is admitted.
        let (wire, sig) = signed_event_wire("e-ok", "actor-1", "k-ok", "fact-1", &signing);
        let mut submission = default_submission(wire, sig);
        submission.authority = RecordAuthorityDeclaration {
            purposes: BTreeSet::from([id("capability-evidence", RegisteredPurposeId::new)]),
            conflicts: (0..MAX_AUTHORITY_CONFLICTS).map(purpose).collect(),
            independence_dependencies: BTreeSet::new(),
        };
        assert_eq!(
            ledger.admit(submission).await.unwrap(),
            DeliveryOutcome::Accepted
        );
    }

    /// K-S1: a continuity roster is bounded; bound + 1 entries refuse before anything is stored.
    #[tokio::test]
    async fn continuity_roster_entries_are_bounded() {
        let store = InMemoryStore::new();
        let governor = signing_key(9);
        let mut keys = attested_keys();
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        let entries: Vec<ContinuityEntry> = (0..=MAX_CONTINUITY_ENTRIES)
            .map(|index| {
                roster_entry(
                    &format!("handle-{index}"),
                    "group-1",
                    ContinuityDisposition::Established,
                )
            })
            .collect();
        let (wire, sig) = signed_roster_wire(1, entries, &governor);
        assert!(matches!(
            publish_continuity_roster(&store, &keys, wire, &sig).await,
            Err(EvidencePersistenceError::CollectionBound {
                field: "entries",
                ..
            })
        ));
        assert!(
            store
                .get_continuity_roster("tenant-1")
                .await
                .unwrap()
                .is_none()
        );
    }

    fn app_consumer(purpose: &str) -> InspectionRequestor {
        InspectionRequestor::ApplicationConsumer {
            application_id: app(),
            purpose: id(purpose, RegisteredPurposeId::new),
        }
    }

    /// Journal rows across every tenant these tests write under (`tenant-1` and `tenant-2`):
    /// a write that journals into the wrong tenant still moves the total.
    async fn journal_len(store: &InMemoryStore) -> usize {
        let mut total = 0;
        for tenant in ["tenant-1", "tenant-2"] {
            let mut after = 0;
            loop {
                let page = store.tenant_journal(tenant, after, 10_000).await.unwrap();
                let short = page.len() < 10_000;
                if let Some(last) = page.last() {
                    after = last.tenant_sequence;
                }
                total += page.len();
                if short {
                    break;
                }
            }
        }
        total
    }

    #[tokio::test]
    async fn remediation_persist_03_stale_two_writer_refuses_unreplayable_pairs() {
        for (label, first_kind, first_actor, first_seed, second_kind, second_actor, second_seed) in [
            (
                "withdrawal-then-dispute",
                TransitionKind::Withdrawal,
                "actor-1",
                1u8,
                TransitionKind::Dispute,
                "actor-2",
                2u8,
            ),
            (
                "revocation-then-dispute",
                TransitionKind::Revocation,
                "actor-2",
                2u8,
                TransitionKind::Dispute,
                "actor-3",
                3u8,
            ),
            (
                "revocation-then-withdrawal",
                TransitionKind::Revocation,
                "actor-2",
                2u8,
                TransitionKind::Withdrawal,
                "actor-1",
                1u8,
            ),
        ] {
            let store = InMemoryStore::new();
            let actor = signing_key(1);
            let first_key = signing_key(first_seed);
            let second_key = signing_key(second_seed);
            let keys = registry(&[
                ("actor-1", &actor),
                ("actor-2", &signing_key(2)),
                ("actor-3", &signing_key(3)),
            ]);
            let mut writer_a =
                DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                    .await
                    .unwrap();
            let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &actor);
            let digest = wire.content_digest.clone();
            writer_a.admit(default_submission(wire, sig)).await.unwrap();
            let mut writer_b =
                DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                    .await
                    .unwrap();
            let (first_wire, first_sig) = signed_transition_wire(
                &format!("transition-{label}-first"),
                first_actor,
                &format!("idem-{label}-first"),
                event_ref("event-1"),
                first_kind,
                &digest,
                &first_key,
            );
            let first_status = writer_a
                .submit_transition(transition_submission(first_wire, first_sig))
                .await
                .unwrap();
            let journal_after_first = journal_len(&store).await;
            let (second_wire, second_sig) = signed_transition_wire(
                &format!("transition-{label}-second"),
                second_actor,
                &format!("idem-{label}-second"),
                event_ref("event-1"),
                second_kind,
                &digest,
                &second_key,
            );
            let refused = writer_b
                .submit_transition(transition_submission(second_wire, second_sig))
                .await;
            assert!(
                matches!(
                    refused,
                    Err(EvidencePersistenceError::Contract(
                        EvidenceContractError::TransitionForbidden
                    ))
                ),
                "{label}: stale writer must refuse, got {refused:?}"
            );
            assert_eq!(
                writer_b.view().status(&event_ref("event-1")),
                Some(first_status),
                "{label}: stale writer resyncs to the live status"
            );
            assert_eq!(
                journal_len(&store).await,
                journal_after_first,
                "{label}: refused write must not append journal"
            );
            assert!(
                store
                    .get_evidence_transition("tenant-1", &format!("transition-{label}-second"))
                    .await
                    .unwrap()
                    .is_none(),
                "{label}: refused transition must not persist"
            );
            let reopened =
                DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
                    .await
                    .unwrap();
            assert_eq!(reopened.view(), writer_a.view(), "{label}: reopen matches");
            assert_eq!(
                reopened.view().status(&event_ref("event-1")),
                Some(first_status),
                "{label}"
            );
        }
    }

    #[tokio::test]
    async fn remediation_persist_03_simultaneous_handles_leave_one_transition() {
        let inner = InMemoryStore::new();
        let actor_one = signing_key(1);
        let actor_two = signing_key(2);
        let keys = registry(&[("actor-1", &actor_one), ("actor-2", &actor_two)]);
        let mut admitter =
            DurableEvidenceLedger::open(inner.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, signature) =
            signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &actor_one);
        let digest = wire.content_digest.clone();
        admitter
            .admit(default_submission(wire, signature))
            .await
            .unwrap();

        let barrier = Arc::new(TransitionBarrier::new());
        let shared = FaultInjectedStore {
            transition_barrier: Some(barrier),
            ..FaultInjectedStore::new(inner.clone())
        };
        let mut writer_one =
            DurableEvidenceLedger::open(shared.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let mut writer_two =
            DurableEvidenceLedger::open(shared, keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (withdrawal, withdrawal_signature) = signed_transition_wire(
            "transition-withdrawal",
            "actor-1",
            "idem-withdrawal",
            event_ref("event-1"),
            TransitionKind::Withdrawal,
            &digest,
            &actor_one,
        );
        let (dispute, dispute_signature) = signed_transition_wire(
            "transition-dispute",
            "actor-2",
            "idem-dispute",
            event_ref("event-1"),
            TransitionKind::Dispute,
            &digest,
            &actor_two,
        );

        let (withdrawal_result, dispute_result) = tokio::join!(
            writer_one.submit_transition(transition_submission(withdrawal, withdrawal_signature)),
            writer_two.submit_transition(transition_submission(dispute, dispute_signature))
        );
        let (winner_status, loser_transition, loser_delivery) =
            match (&withdrawal_result, &dispute_result) {
                (
                    Ok(status),
                    Err(EvidencePersistenceError::LifecycleRevisionConflict {
                        expected: 0,
                        found: 1,
                    }),
                ) => (
                    *status,
                    "transition-dispute",
                    EvidenceDeliveryKey {
                        tenant_id: "tenant-1".to_owned(),
                        key_epoch: 1,
                        idempotency_key: "application-1:idem-dispute".to_owned(),
                    },
                ),
                (
                    Err(EvidencePersistenceError::LifecycleRevisionConflict {
                        expected: 0,
                        found: 1,
                    }),
                    Ok(status),
                ) => (
                    *status,
                    "transition-withdrawal",
                    EvidenceDeliveryKey {
                        tenant_id: "tenant-1".to_owned(),
                        key_epoch: 1,
                        idempotency_key: "application-1:idem-withdrawal".to_owned(),
                    },
                ),
                unexpected => {
                    panic!("expected one CAS winner and one revision conflict, got {unexpected:?}")
                }
            };

        assert_eq!(
            inner
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .lifecycle_revision,
            1
        );
        assert_eq!(
            inner
                .list_evidence_transitions("tenant-1")
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(journal_len(&inner).await, 2);
        assert!(
            inner
                .get_evidence_transition("tenant-1", loser_transition)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            inner.get_evidence_delivery(&loser_delivery).await.unwrap(),
            None
        );
        assert_eq!(
            writer_one.view().status(&event_ref("event-1")),
            Some(winner_status)
        );
        assert_eq!(
            writer_two.view().status(&event_ref("event-1")),
            Some(winner_status)
        );
        let reopened =
            DurableEvidenceLedger::open(inner.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        assert_eq!(
            reopened.view().status(&event_ref("event-1")),
            Some(winner_status)
        );
        inner
            .set_evidence_lifecycle_revision_for_test(
                "tenant-1",
                "typed-interaction-event",
                "event-1",
                0,
            )
            .unwrap();
        assert!(matches!(
            DurableEvidenceLedger::open(inner, keys, tenant(), clock_at(NOW)).await,
            Err(EvidencePersistenceError::LifecycleRevisionConflict {
                expected: 0,
                found: 1,
            })
        ));
    }

    #[tokio::test]
    async fn remediation_persist_03_cancellation_and_commit_then_error_reconcile() {
        let actor = signing_key(1);
        let keys = registry(&[("actor-1", &actor)]);

        let cancelled = InMemoryStore::new();
        let cancel_store = FaultInjectedStore {
            fail_transition_before_commit: true,
            ..FaultInjectedStore::new(cancelled.clone())
        };
        let mut ledger =
            DurableEvidenceLedger::open(cancel_store, keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &actor);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let (twire, tsig) = signed_transition_wire(
            "transition-cancel",
            "actor-1",
            "idem-w",
            event_ref("event-1"),
            TransitionKind::Withdrawal,
            &digest,
            &actor,
        );
        assert!(matches!(
            ledger
                .submit_transition(transition_submission(twire, tsig))
                .await,
            Err(EvidencePersistenceError::Store(StoreError::Backend { .. }))
        ));
        assert!(!ledger.is_poisoned());
        assert_eq!(
            ledger.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Active)
        );
        assert!(
            cancelled
                .get_evidence_transition("tenant-1", "transition-cancel")
                .await
                .unwrap()
                .is_none()
        );

        let committed = InMemoryStore::new();
        let uncertain = FaultInjectedStore {
            commit_transition_then_fail: true,
            ..FaultInjectedStore::new(committed.clone())
        };
        let mut ledger =
            DurableEvidenceLedger::open(uncertain, keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &actor);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let (twire, tsig) = signed_transition_wire(
            "transition-uncertain",
            "actor-1",
            "idem-w",
            event_ref("event-1"),
            TransitionKind::Withdrawal,
            &digest,
            &actor,
        );
        assert_eq!(
            ledger
                .submit_transition(transition_submission(twire, tsig))
                .await
                .unwrap(),
            LifecycleStatus::Withdrawn
        );
        assert!(!ledger.is_poisoned());
        assert_eq!(
            ledger.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Withdrawn)
        );
        assert!(
            committed
                .get_evidence_transition("tenant-1", "transition-uncertain")
                .await
                .unwrap()
                .is_some()
        );
        let reopened =
            DurableEvidenceLedger::open(committed, keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        assert_eq!(reopened.view(), ledger.view());

        let poison_inner = InMemoryStore::new();
        let poison_store = FaultInjectedStore {
            commit_transition_then_fail: true,
            journal_tamper: JournalTamper::TransitionSha256,
            ..FaultInjectedStore::new(poison_inner.clone())
        };
        let mut ledger = DurableEvidenceLedger::open(poison_store, keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &actor);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let (twire, tsig) = signed_transition_wire(
            "transition-poison",
            "actor-1",
            "idem-w",
            event_ref("event-1"),
            TransitionKind::Withdrawal,
            &digest,
            &actor,
        );
        assert!(matches!(
            ledger
                .submit_transition(transition_submission(twire, tsig))
                .await,
            Err(EvidencePersistenceError::LedgerPoisoned)
        ));
        assert!(ledger.is_poisoned());
        assert!(matches!(
            ledger
                .authorize_inspection(&app_consumer("capability-evidence"), &event_ref("event-1"))
                .await,
            Err(EvidencePersistenceError::LedgerPoisoned)
        ));
    }

    #[tokio::test]
    async fn remediation_persist_03_dropped_transition_future_never_serves_stale_authority() {
        for point in [
            TransitionPausePoint::BeforeCommit,
            TransitionPausePoint::AfterCommit,
        ] {
            let inner = InMemoryStore::new();
            let actor = signing_key(1);
            let keys = registry(&[("actor-1", &actor)]);
            let pause = Arc::new(TransitionPause::new(point));
            let store = FaultInjectedStore {
                transition_pause: Some(pause.clone()),
                ..FaultInjectedStore::new(inner.clone())
            };
            let mut ledger =
                DurableEvidenceLedger::open(store, keys.clone(), tenant(), clock_at(NOW))
                    .await
                    .unwrap();
            let (wire, signature) =
                signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &actor);
            let digest = wire.content_digest.clone();
            ledger
                .admit(default_submission(wire, signature))
                .await
                .unwrap();
            let (transition, transition_signature) = signed_transition_wire(
                "transition-cancelled",
                "actor-1",
                "idem-cancelled",
                event_ref("event-1"),
                TransitionKind::Withdrawal,
                &digest,
                &actor,
            );
            let mut pending = Box::pin(
                ledger.submit_transition(transition_submission(transition, transition_signature)),
            );
            tokio::select! {
                result = &mut pending => {
                    panic!("transition returned before the cancellation point: {result:?}");
                }
                _ = async {
                    while !pause.reached.load(Ordering::SeqCst) {
                        tokio::task::yield_now().await;
                    }
                } => {}
            }
            drop(pending);

            assert!(ledger.is_poisoned());
            assert_eq!(ledger.view().record_count(), 0);
            assert!(matches!(
                ledger
                    .authorize_inspection(
                        &app_consumer("capability-evidence"),
                        &event_ref("event-1")
                    )
                    .await,
                Err(EvidencePersistenceError::LedgerPoisoned)
            ));

            let stored_transition = inner
                .get_evidence_transition("tenant-1", "transition-cancelled")
                .await
                .unwrap();
            let record = inner
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap();
            let reopened =
                DurableEvidenceLedger::open(inner.clone(), keys, tenant(), clock_at(NOW))
                    .await
                    .unwrap();
            match point {
                TransitionPausePoint::BeforeCommit => {
                    assert!(stored_transition.is_none());
                    assert_eq!(record.lifecycle_revision, 0);
                    assert_eq!(journal_len(&inner).await, 1);
                    assert_eq!(
                        reopened.view().status(&event_ref("event-1")),
                        Some(LifecycleStatus::Active)
                    );
                }
                TransitionPausePoint::AfterCommit => {
                    assert!(stored_transition.is_some());
                    assert_eq!(record.lifecycle_revision, 1);
                    assert_eq!(journal_len(&inner).await, 2);
                    assert_eq!(
                        reopened.view().status(&event_ref("event-1")),
                        Some(LifecycleStatus::Withdrawn)
                    );
                }
            }
        }
    }

    /// PERSIST-04 (independent review): a second handle that rebuilt before another handle
    /// committed an erasure (whose physical cleanup then failed) must still deny inspection and
    /// derivation access, because the erasure is durable even though this handle's cached view
    /// and the still-available payload both say otherwise.
    #[tokio::test]
    async fn remediation_persist_04_stale_second_handle_denies_after_durable_erasure() {
        let inner = InMemoryStore::new();
        let signing = signing_key(1);
        let eraser = signing_key(2);
        let keys = registry(&[("actor-1", &signing), ("actor-2", &eraser)]);
        let mut writer = DurableEvidenceLedger::open(
            FaultInjectedStore {
                fail_erasure: true,
                ..FaultInjectedStore::new(inner.clone())
            },
            keys.clone(),
            tenant(),
            clock_at(NOW),
        )
        .await
        .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let digest = wire.content_digest.clone();
        writer.admit(default_submission(wire, sig)).await.unwrap();

        // The stale handle rebuilds while the record is live.
        let stale =
            DurableEvidenceLedger::open(inner.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        assert!(
            stale
                .authorize_inspection(&app_consumer("capability-evidence"), &event_ref("event-1"))
                .await
                .is_ok()
        );

        let (twire, tsig) = signed_transition_wire(
            "transition-erase",
            "actor-2",
            "idem-erase",
            event_ref("event-1"),
            TransitionKind::Erasure,
            &digest,
            &eraser,
        );
        let first = writer
            .submit_transition(transition_submission(twire, tsig))
            .await;
        assert!(matches!(
            first,
            Err(EvidencePersistenceError::Store(StoreError::Backend { .. }))
        ));
        assert!(matches!(
            inner
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Available { .. }
        ));

        // The stale handle's cached view still says Active; the durable erasure wins.
        assert_eq!(
            stale.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Active)
        );
        assert!(matches!(
            stale
                .authorize_inspection(&app_consumer("capability-evidence"), &event_ref("event-1"))
                .await,
            Err(EvidencePersistenceError::InspectionRefused)
        ));
        assert!(
            stale
                .derivation_records()
                .await
                .unwrap()
                .iter()
                .all(|record| record.record.record_ref() != event_ref("event-1"))
        );
    }

    #[tokio::test]
    async fn remediation_persist_04_pending_erasure_denies_and_retry_is_honest() {
        let inner = InMemoryStore::new();
        let faulty = FaultInjectedStore {
            fail_erasure: true,
            ..FaultInjectedStore::new(inner.clone())
        };
        let signing = signing_key(1);
        let eraser = signing_key(2);
        let keys = registry(&[("actor-1", &signing), ("actor-2", &eraser)]);
        let mut ledger = DurableEvidenceLedger::open(faulty, keys.clone(), tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        assert!(
            ledger
                .authorize_inspection(&app_consumer("capability-evidence"), &event_ref("event-1"))
                .await
                .is_ok()
        );
        let (twire, tsig) = signed_transition_wire(
            "transition-erase",
            "actor-2",
            "idem-erase",
            event_ref("event-1"),
            TransitionKind::Erasure,
            &digest,
            &eraser,
        );
        let first = ledger
            .submit_transition(transition_submission(twire.clone(), tsig.clone()))
            .await;
        assert!(
            matches!(
                first,
                Err(EvidencePersistenceError::Store(StoreError::Backend { .. }))
            ),
            "first erasure must not report success with live content: {first:?}"
        );
        assert_eq!(
            ledger.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Erased)
        );
        assert!(matches!(
            inner
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Available { .. }
        ));
        assert!(matches!(
            ledger
                .authorize_inspection(&app_consumer("capability-evidence"), &event_ref("event-1"))
                .await,
            Err(EvidencePersistenceError::InspectionRefused)
        ));
        assert!(
            ledger
                .derivation_records()
                .await
                .unwrap()
                .iter()
                .all(|record| record.record.record_ref() != event_ref("event-1"))
        );
        assert!(matches!(
            inner
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Available { .. }
        ));
        let retry = ledger
            .submit_transition(transition_submission(twire, tsig))
            .await;
        assert!(
            matches!(
                retry,
                Err(EvidencePersistenceError::Store(StoreError::Backend { .. }))
                    | Err(EvidencePersistenceError::ErasureCleanupPending)
                    | Err(EvidencePersistenceError::CorruptLedger { .. })
            ),
            "retry on a still-faulty store must not confirm cleanup: {retry:?}"
        );
        assert!(matches!(
            inner
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Available { .. }
        ));

        let mut healthy = DurableEvidenceLedger::open(inner.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        assert_eq!(
            healthy.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Erased)
        );
        assert!(matches!(
            inner
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Erased { .. }
        ));
        let (retry_wire, retry_sig) = signed_transition_wire(
            "transition-erase",
            "actor-2",
            "idem-erase",
            event_ref("event-1"),
            TransitionKind::Erasure,
            &digest,
            &eraser,
        );
        assert_eq!(
            healthy
                .submit_transition(transition_submission(retry_wire, retry_sig))
                .await
                .unwrap(),
            LifecycleStatus::Erased
        );
        assert!(matches!(
            healthy
                .authorize_inspection(&app_consumer("capability-evidence"), &event_ref("event-1"))
                .await,
            Err(EvidencePersistenceError::InspectionRefused)
        ));
    }

    #[tokio::test]
    async fn remediation_persist_05_manifest_binds_payload_and_tombstone() {
        let inner = InMemoryStore::new();
        let signing = signing_key(1);
        let eraser = signing_key(2);
        let governor = signing_key(9);
        let mut keys = registry(&[("actor-1", &signing), ("actor-2", &eraser)]);
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        let sign = |bytes: &[u8]| encode_hex(&governor.sign(bytes).to_bytes());
        let faulty = FaultInjectedStore {
            fail_erasure: true,
            ..FaultInjectedStore::new(inner.clone())
        };
        let mut ledger = DurableEvidenceLedger::open(faulty, keys.clone(), tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let pre = ledger.seal_state_manifest(&sign).await.unwrap();
        ledger.verify_state_manifest(&pre).await.unwrap();
        let (twire, tsig) = signed_transition_wire(
            "transition-erase",
            "actor-2",
            "idem-erase",
            event_ref("event-1"),
            TransitionKind::Erasure,
            &digest,
            &eraser,
        );
        let _ = ledger
            .submit_transition(transition_submission(twire, tsig))
            .await;
        let pending = ledger.seal_state_manifest(&sign).await.unwrap();
        ledger.verify_state_manifest(&pending).await.unwrap();

        let completed =
            DurableEvidenceLedger::open(inner.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        assert!(matches!(
            completed.verify_state_manifest(&pending).await,
            Err(EvidencePersistenceError::StaleSnapshotRefused)
        ));
        assert!(matches!(
            completed.verify_state_manifest(&pre).await,
            Err(EvidencePersistenceError::StaleSnapshotRefused)
        ));
        let post = completed.seal_state_manifest(&sign).await.unwrap();
        completed.verify_state_manifest(&post).await.unwrap();

        let tampered = FaultInjectedStore {
            tamper_listed_tombstone_sha256: true,
            ..FaultInjectedStore::new(inner.clone())
        };
        let tampered_ledger =
            DurableEvidenceLedger::open(inner.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let sealed = tampered_ledger.seal_state_manifest(&sign).await.unwrap();
        match DurableEvidenceLedger::open(tampered, keys.clone(), tenant(), clock_at(NOW)).await {
            Ok(viewing) => {
                assert!(matches!(
                    viewing.verify_state_manifest(&sealed).await,
                    Err(EvidencePersistenceError::StaleSnapshotRefused)
                ));
            }
            Err(EvidencePersistenceError::CorruptLedger { reason }) => {
                assert!(
                    reason.contains("witness") || reason.contains("tombstone"),
                    "changed tombstone coordinates must not verify: {reason}"
                );
            }
            Err(other) => panic!("changed tombstone coordinates must not verify: {other:?}"),
        }

        let first = InMemoryStore::new();
        let second = InMemoryStore::new();
        let mut left = DurableEvidenceLedger::open(first, keys.clone(), tenant(), clock_at(NOW))
            .await
            .unwrap();
        let mut right = DurableEvidenceLedger::open(second, keys.clone(), tenant(), clock_at(NOW))
            .await
            .unwrap();
        for (ledger, ids) in [
            (&mut left, ["event-a", "event-b"]),
            (&mut right, ["event-b", "event-a"]),
        ] {
            for event_id in ids {
                let (wire, sig) = signed_event_wire(
                    event_id,
                    "actor-1",
                    &format!("idem-order-{event_id}"),
                    &format!("fact-{event_id}"),
                    &signing,
                );
                ledger.admit(default_submission(wire, sig)).await.unwrap();
            }
        }
        let left_bytes = left.seal_state_manifest(&sign).await.unwrap();
        let right_bytes = right.seal_state_manifest(&sign).await.unwrap();
        let left_manifest: EvidenceStateManifest = serde_json::from_slice(&left_bytes).unwrap();
        let right_manifest: EvidenceStateManifest = serde_json::from_slice(&right_bytes).unwrap();
        assert_eq!(left_manifest.state_digest, right_manifest.state_digest);
        assert_eq!(left_manifest.record_count, right_manifest.record_count);

        let (roster, roster_sig) = signed_roster_wire(
            1,
            vec![roster_entry(
                "handle-a",
                "group-1",
                ContinuityDisposition::Established,
            )],
            &governor,
        );
        publish_continuity_roster(&inner, &keys, roster, &roster_sig)
            .await
            .unwrap();
        completed
            .verify_state_manifest(&post)
            .await
            .expect("unrelated journal traffic must not stale an exact evidence digest");
    }

    /// Tenancy: identical local IDs under a different tenant are a disjoint partition, not a
    /// global collision. A submission naming a foreign tenant is refused by this ledger's
    /// partition fence before any signature or store work, and the tenant-2 ledger admits the
    /// same local identifiers without disturbing tenant-1 rows.
    #[tokio::test]
    async fn remediation_persist_08_foreign_tenant_evidence_is_partitioned_and_refused() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let other = signing_key(2);
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_signer(
            must(TenantId::new("tenant-2")),
            id("actor-1", MembershipHandle::new),
            verifying(&other),
        )
        .unwrap();
        let mut ledger_a =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) =
            signed_event_wire("event-shared", "actor-1", "idem-a", "fact-a", &signing);
        ledger_a.admit(default_submission(wire, sig)).await.unwrap();

        let mut envelope = envelope("actor-1", "idem-b");
        envelope.tenant_id = must(TenantId::new("tenant-2"));
        let (mut wire_b, _) = signed_event_wire_in(envelope, "event-shared", "fact-b", &other);
        let content_bytes = serde_json::to_vec(&wire_b.content).unwrap();
        wire_b.content_digest = sha256_hex(&content_bytes);
        let signature = other.sign(&content_bytes);
        wire_b.signature_sha256 = sha256_hex(&signature.to_bytes());
        let signature_hex = encode_hex(&signature.to_bytes());

        // The partition fence: this ledger refuses an envelope naming tenant-2 before it can
        // reach signature authentication or the store.
        let refused = ledger_a
            .admit(default_submission(wire_b.clone(), signature_hex.clone()))
            .await;
        assert!(
            matches!(
                refused,
                Err(EvidencePersistenceError::ForeignEvidenceRefused)
            ),
            "a foreign-tenant envelope must be refused by the partition fence: {refused:?}"
        );

        // The tenant-2 ledger admits the same local identifiers in its own partition.
        let mut ledger_b = DurableEvidenceLedger::open(
            store.clone(),
            keys.clone(),
            must(TenantId::new("tenant-2")),
            clock_at(NOW),
        )
        .await
        .unwrap();
        ledger_b
            .admit(default_submission(wire_b, signature_hex))
            .await
            .expect("tenant-2 ledger admits its own partition");

        // Each partition sees exactly its own row.
        assert_eq!(
            store.list_evidence_records("tenant-1").await.unwrap().len(),
            1
        );
        assert_eq!(
            store.list_evidence_records("tenant-2").await.unwrap().len(),
            1
        );
        assert!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-shared")
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            store
                .get_evidence_record("tenant-2", "typed-interaction-event", "event-shared")
                .await
                .unwrap()
                .is_some()
        );
        assert_eq!(
            ledger_a.view().status(&event_ref("event-shared")),
            Some(LifecycleStatus::Active)
        );
        assert_eq!(
            ledger_b.view().status(&event_ref("event-shared")),
            Some(LifecycleStatus::Active)
        );
    }

    /// Tenancy: two partitions share one gapless journal. A tenant-2 ledger rebuilt over a store
    /// holding tenant-1 rows sees an empty partition (tenant-1 events are counted for sequence
    /// but never witnessed), and a tenant-1 manifest sealed before the tenant-2 admission keeps
    /// its own counts, digest, and high water — foreign events neither stale nor contaminate it.
    #[tokio::test]
    async fn tenant_partitions_rebuild_independently_under_one_journal() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let other = signing_key(2);
        let governor = signing_key(9);
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_signer(
            must(TenantId::new("tenant-2")),
            id("actor-1", MembershipHandle::new),
            verifying(&other),
        )
        .unwrap();
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();

        let mut ledger_a =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire_a, sig_a) = signed_event_wire("event-a", "actor-1", "idem-a", "fact-a", &signing);
        ledger_a
            .admit(default_submission(wire_a, sig_a))
            .await
            .unwrap();

        // The manifest seals exactly this tenant's partition coordinates.
        let sign = |bytes: &[u8]| encode_hex(&governor.sign(bytes).to_bytes());
        let manifest_a = ledger_a.seal_state_manifest(&sign).await.unwrap();

        // A tenant-2 ledger opened over the same store rebuilds to an empty partition: the
        // tenant-1 journal events are never witnessed.
        let tenant_b = must(TenantId::new("tenant-2"));
        let mut ledger_b = DurableEvidenceLedger::open(
            store.clone(),
            keys.clone(),
            tenant_b.clone(),
            clock_at(NOW),
        )
        .await
        .unwrap();
        assert_eq!(ledger_b.view().record_count(), 0);
        assert!(
            ledger_b.view().status(&event_ref("event-a")).is_none(),
            "tenant-2 partition must not witness tenant-1 records"
        );

        // Tenant-2 admission appends to the same journal and stores in its own partition.
        let mut envelope_b = envelope("actor-1", "idem-b");
        envelope_b.tenant_id = tenant_b;
        let (wire_b, sig_b) = signed_event_wire_in(envelope_b, "event-b", "fact-b", &other);
        ledger_b
            .admit(default_submission(wire_b, sig_b))
            .await
            .unwrap();
        assert_eq!(journal_len(&store).await, 2);
        assert_eq!(
            store.list_evidence_records("tenant-1").await.unwrap().len(),
            1
        );
        assert_eq!(
            store.list_evidence_records("tenant-2").await.unwrap().len(),
            1
        );

        // The earlier tenant-1 manifest still verifies: its coordinates and digest are scoped
        // to tenant-1's partition, so the foreign event can neither stale nor contaminate it.
        let reopened_a = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        assert_eq!(reopened_a.view().record_count(), 1);
        reopened_a
            .verify_state_manifest(&manifest_a)
            .await
            .expect("tenant-1 manifest stays exact across foreign journal events");
    }

    /// PERSIST-09 (independent review): the attestation key must be a service-held secret. A
    /// storage rewriter who knows every signer's *public* key (they are needed to verify
    /// signatures, so they are not secret) must not be able to recompute the MAC over tampered
    /// metadata; the legitimate secret must; and no secret means no attestation at all.
    #[tokio::test]
    async fn remediation_persist_09_public_key_holder_cannot_recompute_attestation() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let original = stored_entry(&store).await;

        let mut tampered = original.clone();
        tampered.retention = RetentionPolicy::ErasureObligated;
        let message = entry_attestation_bytes(&tampered).unwrap();

        // Attacker model: knows the signer's verifying key and the MAC construction, holds a
        // secret of their own choosing (or the pre-fix "key" = the public key), not ours.
        let mut attacker = EvidenceKeyRegistry::new();
        attacker
            .establish_attestation_secret(verifying(&signing))
            .unwrap();
        attacker
            .establish_signer(
                tenant(),
                id("actor-1", MembershipHandle::new),
                verifying(&signing),
            )
            .unwrap();
        tampered.attestation_mac = attacker
            .attestation_mac(&tenant(), &id("actor-1", MembershipHandle::new), &message)
            .unwrap();
        assert_ne!(tampered.attestation_mac, original.attestation_mac);
        store
            .overwrite_evidence_record_bytes_for_test(
                "tenant-1",
                "typed-interaction-event",
                "event-1",
                serde_json::to_vec(&tampered).unwrap(),
            )
            .unwrap();
        match DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
            .await
        {
            Err(EvidencePersistenceError::CorruptLedger { reason })
                if reason.contains("metadata attestation") => {}
            Err(other) => panic!("public-key recomputation must be refused, got {other:?}"),
            Ok(_) => panic!("public-key recomputation must be refused, got success"),
        }

        // Positive control: the stored MAC is exactly what the real secret produces over the
        // untampered entry, and that entry still opens. (Retention is additionally bound by
        // journal witnesses, so a re-attested retention change is refused for that reason too;
        // the secret is what this test isolates.)
        let original_message = entry_attestation_bytes(&original).unwrap();
        assert_eq!(
            keys.attestation_mac(
                &tenant(),
                &id("actor-1", MembershipHandle::new),
                &original_message
            )
            .unwrap(),
            original.attestation_mac
        );
        assert_ne!(
            attacker
                .attestation_mac(
                    &tenant(),
                    &id("actor-1", MembershipHandle::new),
                    &original_message
                )
                .unwrap(),
            original.attestation_mac,
            "a different secret cannot reproduce the stored MAC even over untampered bytes"
        );
        store
            .overwrite_evidence_record_bytes_for_test(
                "tenant-1",
                "typed-interaction-event",
                "event-1",
                serde_json::to_vec(&original).unwrap(),
            )
            .unwrap();
        assert!(
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .is_ok(),
            "the service-held secret is what authenticates metadata"
        );

        // No secret: attestation refuses rather than silently degrading to an unkeyed digest.
        let mut secretless = EvidenceKeyRegistry::new();
        secretless
            .establish_signer(
                tenant(),
                id("actor-1", MembershipHandle::new),
                verifying(&signing),
            )
            .unwrap();
        assert!(matches!(
            secretless.attestation_mac(&tenant(), &id("actor-1", MembershipHandle::new), &message),
            Err(EvidencePersistenceError::AttestationSecretAbsent)
        ));
        assert!(matches!(
            secretless.establish_attestation_secret([0u8; 32]),
            Err(EvidencePersistenceError::AttestationSecretWeak)
        ));
        let mut once = EvidenceKeyRegistry::new();
        once.establish_attestation_secret(TEST_ATTESTATION_SECRET)
            .unwrap();
        assert!(matches!(
            once.establish_attestation_secret(TEST_ATTESTATION_SECRET),
            Err(EvidencePersistenceError::AttestationSecretAlreadyEstablished)
        ));
    }

    #[tokio::test]
    async fn remediation_persist_09_metadata_and_journal_witness_binding() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let eraser = signing_key(2);
        let keys = registry(&[("actor-1", &signing), ("actor-2", &eraser)]);
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();

        let (withdraw_wire, withdraw_sig) = signed_transition_wire(
            "transition-withdraw",
            "actor-1",
            "idem-withdraw",
            event_ref("event-1"),
            TransitionKind::Withdrawal,
            &digest,
            &signing,
        );
        ledger
            .submit_transition(transition_submission(withdraw_wire, withdraw_sig))
            .await
            .unwrap();

        let original = stored_entry(&store).await;
        let original_bytes = serde_json::to_vec(&original).unwrap();
        for label in [
            "authority-purpose",
            "retention",
            "provenance-opportunity",
            "ingestion-time",
        ] {
            let mut entry = original.clone();
            match label {
                "authority-purpose" => {
                    entry.authority.purposes =
                        BTreeSet::from([id("other-purpose", RegisteredPurposeId::new)]);
                }
                "retention" => entry.retention = RetentionPolicy::ErasureObligated,
                "provenance-opportunity" => {
                    entry.provenance.observation_opportunity_id =
                        id("opp-tampered", ObservationOpportunityId::new);
                }
                "ingestion-time" => entry.ingested_at_unix_seconds += 1,
                _ => unreachable!(),
            }
            store
                .overwrite_evidence_record_bytes_for_test(
                    "tenant-1",
                    "typed-interaction-event",
                    "event-1",
                    serde_json::to_vec(&entry).unwrap(),
                )
                .unwrap();
            match DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
            {
                Err(EvidencePersistenceError::CorruptLedger { reason })
                    if reason.contains("metadata attestation") => {}
                Err(other) => panic!("{label} must fail closed on metadata tamper, got {other:?}"),
                Ok(_) => panic!("{label} must fail closed on metadata tamper, got success"),
            }
            store
                .overwrite_evidence_record_bytes_for_test(
                    "tenant-1",
                    "typed-interaction-event",
                    "event-1",
                    original_bytes.clone(),
                )
                .unwrap();
        }

        let (twire, tsig) = signed_transition_wire(
            "transition-erase",
            "actor-2",
            "idem-erase",
            event_ref("event-1"),
            TransitionKind::Erasure,
            &digest,
            &eraser,
        );
        let mut healthy =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        healthy
            .submit_transition(transition_submission(twire, tsig))
            .await
            .unwrap();
        assert!(matches!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Erased { .. }
        ));

        for (label, tamper) in [
            ("record kind", JournalTamper::RecordKind),
            ("record identity", JournalTamper::RecordId),
            ("record digest", JournalTamper::RecordSha256),
            ("transition identity", JournalTamper::TransitionId),
            ("transition digest", JournalTamper::TransitionSha256),
            (
                "transition target kind",
                JournalTamper::TransitionTargetKind,
            ),
            (
                "transition target identity",
                JournalTamper::TransitionTargetId,
            ),
            ("erasure record kind", JournalTamper::ErasureRecordKind),
            ("erasure record identity", JournalTamper::ErasureRecordId),
            (
                "erasure transition identity",
                JournalTamper::ErasureTransitionId,
            ),
            (
                "erasure witness changed to existing same-target withdrawal",
                JournalTamper::ErasureExistingTransitionId,
            ),
            ("tombstone digest", JournalTamper::TombstoneSha256),
        ] {
            let wrapped = FaultInjectedStore {
                journal_tamper: tamper,
                ..FaultInjectedStore::new(store.clone())
            };
            match DurableEvidenceLedger::open(wrapped, keys.clone(), tenant(), clock_at(NOW)).await
            {
                Err(EvidencePersistenceError::CorruptLedger { .. }) => {}
                Err(other) => panic!("{label} journal witness tamper must refuse, got {other:?}"),
                Ok(_) => panic!("{label} journal witness tamper must refuse, got success"),
            }
        }

        let wrapped = FaultInjectedStore {
            tamper_tombstone_transition_id: true,
            ..FaultInjectedStore::new(store)
        };
        assert!(matches!(
            DurableEvidenceLedger::open(wrapped, keys, tenant(), clock_at(NOW)).await,
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));
    }

    /// Integration-style storage-adversary test. The override replaces the actual erased bytes
    /// returned by both point and list reads and recomputes both unkeyed witnesses available to a
    /// storage attacker: `row.tombstone_sha256` and the erasure journal's
    /// `tombstone_sha256`. It deliberately never recomputes the keyed tombstone MAC (nor any
    /// signed transition). Every retained coordinate is attacked independently.
    #[tokio::test]
    async fn v2_tombstone_mac_refuses_every_field_rewrite_even_with_recomputed_store_witnesses() {
        let inner = InMemoryStore::new();
        let signing = signing_key(1);
        let eraser = signing_key(2);
        let keys = registry(&[("actor-1", &signing), ("actor-2", &eraser)]);
        let mut writer =
            DurableEvidenceLedger::open(inner.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, signature) =
            signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let digest = wire.content_digest.clone();
        writer
            .admit(default_submission(wire, signature))
            .await
            .unwrap();
        let (erasure, erasure_signature) = signed_transition_wire(
            "transition-erase",
            "actor-2",
            "idem-erase",
            event_ref("event-1"),
            TransitionKind::Erasure,
            &digest,
            &eraser,
        );
        writer
            .submit_transition(transition_submission(erasure, erasure_signature))
            .await
            .unwrap();

        // Positive control: an untouched authenticated v2 tombstone survives reopening and an
        // authoritative post-open retention read.
        let untouched = DurableEvidenceLedger::open(
            FaultInjectedStore::new(inner.clone()),
            keys.clone(),
            tenant(),
            clock_at(NOW),
        )
        .await
        .unwrap();
        assert!(matches!(
            untouched.retention_disposition(&event_ref("event-1")).await,
            Ok(RetentionDisposition::Erased { .. })
        ));

        let attacks = [
            ("admission timestamp", TombstoneTamper::IngestedAt),
            ("expires_at", TombstoneTamper::ExpiresAt),
            ("record ID", TombstoneTamper::RecordId),
            ("record kind", TombstoneTamper::RecordKind),
            ("content digest", TombstoneTamper::ContentDigest),
            ("tenant", TombstoneTamper::Tenant),
            ("actor", TombstoneTamper::Actor),
            ("upstream_fact", TombstoneTamper::UpstreamFact),
            ("retention erasure timestamp", TombstoneTamper::ErasedAt),
            (
                "retention transition ID",
                TombstoneTamper::ErasureTransitionId,
            ),
            (
                "retention disposition",
                TombstoneTamper::RetentionDisposition,
            ),
            ("schema", TombstoneTamper::Schema),
            ("MAC", TombstoneTamper::Mac),
            (
                "legacy v1 tombstone with MAC field removed",
                TombstoneTamper::LegacyV1WithoutMac,
            ),
        ];

        for (label, attack) in attacks {
            let enabled = Arc::new(AtomicBool::new(true));
            let attacked = FaultInjectedStore {
                tombstone_tamper: Some((attack, enabled)),
                ..FaultInjectedStore::new(inner.clone())
            };
            match DurableEvidenceLedger::open(attacked, keys.clone(), tenant(), clock_at(NOW)).await
            {
                Err(EvidencePersistenceError::CorruptLedger { .. }) => {}
                Err(other) => panic!("{label} rewrite must fail closed on reopen, got {other:?}"),
                Ok(_) => panic!("{label} rewrite must fail closed on reopen, got success"),
            }

            let enabled = Arc::new(AtomicBool::new(false));
            let attacked = FaultInjectedStore {
                tombstone_tamper: Some((attack, enabled.clone())),
                ..FaultInjectedStore::new(inner.clone())
            };
            let reader =
                DurableEvidenceLedger::open(attacked, keys.clone(), tenant(), clock_at(NOW))
                    .await
                    .unwrap();
            enabled.store(true, Ordering::SeqCst);
            assert!(
                matches!(
                    reader.retention_disposition(&event_ref("event-1")).await,
                    Err(EvidencePersistenceError::CorruptLedger { .. })
                ),
                "{label} rewrite must fail closed on a post-open retention read"
            );
        }
    }

    #[tokio::test]
    async fn post_open_metadata_tamper_refuses_authorize_inspection() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let mut entry = stored_entry(&store).await;
        entry.authority.purposes =
            BTreeSet::from([id("attacker-purpose", RegisteredPurposeId::new)]);
        store
            .overwrite_evidence_record_bytes_for_test(
                "tenant-1",
                "typed-interaction-event",
                "event-1",
                serde_json::to_vec(&entry).unwrap(),
            )
            .unwrap();

        assert!(matches!(
            ledger
                .authorize_inspection(&app_consumer("attacker-purpose"), &event_ref("event-1"))
                .await,
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));
    }

    #[tokio::test]
    async fn post_open_retention_metadata_tamper_refuses_retention_disposition() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let mut entry = stored_entry(&store).await;
        entry.retention = RetentionPolicy::ErasureObligated;
        store
            .overwrite_evidence_record_bytes_for_test(
                "tenant-1",
                "typed-interaction-event",
                "event-1",
                serde_json::to_vec(&entry).unwrap(),
            )
            .unwrap();

        assert!(matches!(
            ledger.retention_disposition(&event_ref("event-1")).await,
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));
    }

    #[tokio::test]
    async fn post_open_transition_tamper_refuses_authorize_inspection() {
        let inner = InMemoryStore::new();
        let signing = signing_key(1);
        let transition_signing = signing_key(2);
        let keys = registry(&[("actor-1", &signing), ("actor-2", &transition_signing)]);
        let tamper = Arc::new(AtomicBool::new(false));
        let store = FaultInjectedStore {
            tamper_listed_transition_after_open: Some(tamper.clone()),
            ..FaultInjectedStore::new(inner)
        };
        let mut ledger = DurableEvidenceLedger::open(store, keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let (transition, transition_sig) = signed_transition_wire(
            "transition-dispute",
            "actor-2",
            "idem-transition",
            event_ref("event-1"),
            TransitionKind::Dispute,
            &digest,
            &transition_signing,
        );
        ledger
            .submit_transition(transition_submission(transition, transition_sig))
            .await
            .unwrap();

        tamper.store(true, Ordering::SeqCst);
        assert!(matches!(
            ledger
                .authorize_inspection(&app_consumer("capability-evidence"), &event_ref("event-1"))
                .await,
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));
    }

    #[tokio::test]
    async fn post_open_metadata_tamper_refuses_derivation_records() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let mut ledger = DurableEvidenceLedger::open(store.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let mut entry = stored_entry(&store).await;
        entry.ingested_at_unix_seconds += 1;
        store
            .overwrite_evidence_record_bytes_for_test(
                "tenant-1",
                "typed-interaction-event",
                "event-1",
                serde_json::to_vec(&entry).unwrap(),
            )
            .unwrap();

        assert!(matches!(
            ledger.derivation_records().await,
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));
    }

    async fn interleaved_reader_fixture() -> (
        Arc<DurableEvidenceLedger<FaultInjectedStore>>,
        DurableEvidenceLedger<InMemoryStore>,
        Arc<ReadInterleave>,
        SigningKey,
    ) {
        let inner = InMemoryStore::new();
        let signing = signing_key(1);
        let keys = registry(&[("actor-1", &signing)]);
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let mut seed =
            DurableEvidenceLedger::open(inner.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        seed.admit(default_submission(wire, sig)).await.unwrap();
        let interleave = Arc::new(ReadInterleave::new());
        let reader = DurableEvidenceLedger::open(
            FaultInjectedStore {
                read_interleave: Some(interleave.clone()),
                ..FaultInjectedStore::new(inner.clone())
            },
            keys.clone(),
            tenant(),
            clock_at(NOW),
        )
        .await
        .unwrap();
        let writer = DurableEvidenceLedger::open(inner, keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        interleave.active.store(true, Ordering::SeqCst);
        (Arc::new(reader), writer, interleave, signing)
    }

    #[tokio::test]
    async fn manifest_collection_retries_across_cooperative_writer_revision() {
        let (reader, mut writer, interleave, signing) = interleaved_reader_fixture().await;
        let read = tokio::spawn(async move {
            reader
                .seal_state_manifest(|_| "test-signature".to_owned())
                .await
        });
        while interleave.stage.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
        let (wire, sig) = signed_event_wire("event-2", "actor-1", "idem-2", "fact-2", &signing);
        writer.admit(default_submission(wire, sig)).await.unwrap();
        interleave.stage.store(2, Ordering::SeqCst);
        let bytes = read.await.unwrap().unwrap();
        let manifest: EvidenceStateManifest = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(manifest.record_count, 2);
        assert_eq!(manifest.tenant_evidence_revision, 2);
        assert!(interleave.list_calls.load(Ordering::SeqCst) >= 2);
    }

    #[tokio::test]
    async fn derivation_retries_across_cooperative_writer_revision() {
        let (reader, mut writer, interleave, signing) = interleaved_reader_fixture().await;
        let read = tokio::spawn(async move { reader.derivation_records().await });
        while interleave.stage.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
        let (wire, sig) = signed_event_wire("event-2", "actor-1", "idem-2", "fact-2", &signing);
        writer.admit(default_submission(wire, sig)).await.unwrap();
        interleave.stage.store(2, Ordering::SeqCst);
        let records = read.await.unwrap().unwrap();
        assert_eq!(records.len(), 2);
        assert!(
            records
                .iter()
                .any(|record| record.record.record_ref() == event_ref("event-2"))
        );
        assert!(interleave.list_calls.load(Ordering::SeqCst) >= 2);
    }

    #[tokio::test]
    async fn open_authenticated_derivation_cut_matches_ledger_derivation_and_manifest() {
        let store = InMemoryStore::new();
        let signing = signing_key(1);
        let governor = signing_key(9);
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_continuity_governor(tenant(), governor.verifying_key().to_bytes())
            .unwrap();
        let (roster_wire, roster_sig) = signed_roster_wire(
            1,
            vec![roster_entry(
                "actor-1",
                "cg-1",
                ContinuityDisposition::Established,
            )],
            &governor,
        );
        publish_continuity_roster(&store, &keys, roster_wire.clone(), &roster_sig)
            .await
            .unwrap();
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger.admit(default_submission(wire, sig)).await.unwrap();

        let cut = open_authenticated_derivation_cut(&store, &keys, &tenant(), |bytes| {
            encode_hex(&governor.sign(bytes).to_bytes())
        })
        .await
        .unwrap();
        let expected_records = ledger.derivation_records().await.unwrap();
        assert_eq!(cut.records.len(), expected_records.len());
        assert_eq!(
            cut.records[0].record.record_ref(),
            expected_records[0].record.record_ref()
        );
        assert_eq!(cut.roster, Some(roster_wire));
        let manifest_bytes = ledger
            .seal_state_manifest(|bytes| encode_hex(&governor.sign(bytes).to_bytes()))
            .await
            .unwrap();
        assert_eq!(cut.manifest_digest, sha256_hex(&manifest_bytes));
        ledger.verify_state_manifest(&manifest_bytes).await.unwrap();
    }

    #[tokio::test]
    async fn derivation_cut_cache_reuses_and_refreshes_tenant_history() {
        let inner = InMemoryStore::new();
        let store = FaultInjectedStore::new(inner.clone());
        let cache = DerivationCutCache::default();
        let signing = signing_key(1);
        let governor = signing_key(9);
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        let (roster, signature) = signed_roster_wire(
            1,
            vec![roster_entry(
                "actor-1",
                "cg-1",
                ContinuityDisposition::Established,
            )],
            &governor,
        );
        publish_continuity_roster(&inner, &keys, roster, &signature)
            .await
            .unwrap();
        let mut ledger =
            DurableEvidenceLedger::open(inner.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, signature) =
            signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let original_digest = wire.content_digest.clone();
        ledger
            .admit(default_submission(wire, signature))
            .await
            .unwrap();
        let sign = |bytes: &[u8]| encode_hex(&governor.sign(bytes).to_bytes());
        let first =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), sign)
                .await
                .unwrap();
        assert_eq!(store.list_calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            first.tenant_evidence_revision,
            inner
                .tenant_journal_high_water(tenant().as_str())
                .await
                .unwrap()
        );
        assert_eq!(first.records[0].record.record_ref(), event_ref("event-1"));
        let high_water_calls = store.high_water_calls.load(Ordering::SeqCst);
        let head_calls = store.head_calls.load(Ordering::SeqCst);
        let hit =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), |_| {
                panic!("cache hit signed")
            })
            .await
            .unwrap();
        assert!(Arc::ptr_eq(&first, &hit));
        assert_eq!(store.list_calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            store.high_water_calls.load(Ordering::SeqCst),
            high_water_calls
        );
        assert_eq!(store.head_calls.load(Ordering::SeqCst), head_calls + 1);

        let (wire, signature) =
            signed_event_wire("event-2", "actor-1", "idem-2", "fact-2", &signing);
        ledger
            .admit(default_submission(wire, signature))
            .await
            .unwrap();
        let second =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), sign)
                .await
                .unwrap();
        assert_eq!(store.list_calls.load(Ordering::SeqCst), 2);
        assert!(!Arc::ptr_eq(&first, &second));
        assert!(second.tenant_evidence_revision > first.tenant_evidence_revision);
        assert!(
            second
                .records
                .iter()
                .any(|row| row.record.record_ref() == event_ref("event-2"))
        );
        let hit =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), |_| {
                panic!("cache hit signed")
            })
            .await
            .unwrap();
        assert!(Arc::ptr_eq(&second, &hit));
        assert_eq!(store.list_calls.load(Ordering::SeqCst), 2);

        // The counters are process-wide and other tests move them too, so many hits must show
        // as hits and not as misses.
        let hits = EVIDENCE_CUT_CACHE_HITS.load(Ordering::Relaxed);
        let misses = EVIDENCE_CUT_CACHE_MISSES.load(Ordering::Relaxed);
        for _ in 0..1_000 {
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), sign)
                .await
                .unwrap();
        }
        assert!(EVIDENCE_CUT_CACHE_HITS.load(Ordering::Relaxed) >= hits + 1_000);
        assert!(EVIDENCE_CUT_CACHE_MISSES.load(Ordering::Relaxed) < misses + 1_000);
        let misses = EVIDENCE_CUT_CACHE_MISSES.load(Ordering::Relaxed);

        let (wire, signature) = signed_transition_wire(
            "withdraw-1",
            "actor-1",
            "idem-withdraw-1",
            event_ref("event-1"),
            TransitionKind::Withdrawal,
            &original_digest,
            &signing,
        );
        ledger
            .submit_transition(transition_submission(wire, signature))
            .await
            .unwrap();
        let withdrawn =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), sign)
                .await
                .unwrap();
        assert_eq!(store.list_calls.load(Ordering::SeqCst), 3);
        assert!(EVIDENCE_CUT_CACHE_MISSES.load(Ordering::Relaxed) > misses);
        assert_eq!(
            withdrawn
                .records
                .iter()
                .find(|row| row.record.record_ref() == event_ref("event-1"))
                .unwrap()
                .status,
            LifecycleStatus::Withdrawn
        );
        let hit =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), |_| {
                panic!("cache hit signed")
            })
            .await
            .unwrap();
        assert!(Arc::ptr_eq(&withdrawn, &hit));
        assert_eq!(store.list_calls.load(Ordering::SeqCst), 3);

        let (roster, signature) = signed_roster_wire(
            2,
            vec![roster_entry(
                "actor-1",
                "cg-1",
                ContinuityDisposition::Contested,
            )],
            &governor,
        );
        publish_continuity_roster(&inner, &keys, roster.clone(), &signature)
            .await
            .unwrap();
        let contested =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), sign)
                .await
                .unwrap();
        assert_eq!(store.list_calls.load(Ordering::SeqCst), 4);
        assert_eq!(contested.roster, Some(roster));
        let hit =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), |_| {
                panic!("cache hit signed")
            })
            .await
            .unwrap();
        assert!(Arc::ptr_eq(&contested, &hit));
        assert_eq!(store.list_calls.load(Ordering::SeqCst), 4);
    }

    #[tokio::test]
    async fn derivation_cut_cache_isolates_tenants() {
        let inner = InMemoryStore::new();
        let store = FaultInjectedStore::new(inner.clone());
        let cache = DerivationCutCache::default();
        let signing = signing_key(1);
        let governor = signing_key(9);
        let foreign_signing = signing_key(2);
        let foreign_governor = signing_key(10);
        let foreign_tenant = TenantId::new("tenant-2").unwrap();
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        keys.establish_signer(
            foreign_tenant.clone(),
            MembershipHandle::new("actor-2").unwrap(),
            verifying(&foreign_signing),
        )
        .unwrap();
        keys.establish_continuity_governor(foreign_tenant.clone(), verifying(&foreign_governor))
            .unwrap();
        let (roster, signature) = signed_roster_wire(
            1,
            vec![roster_entry(
                "actor-1",
                "cg-1",
                ContinuityDisposition::Established,
            )],
            &governor,
        );
        publish_continuity_roster(&inner, &keys, roster, &signature)
            .await
            .unwrap();
        let mut ledger =
            DurableEvidenceLedger::open(inner.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, signature) =
            signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger
            .admit(default_submission(wire, signature))
            .await
            .unwrap();
        let first =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), |bytes| {
                encode_hex(&governor.sign(bytes).to_bytes())
            })
            .await
            .unwrap();
        let mut foreign_ledger = DurableEvidenceLedger::open(
            inner.clone(),
            keys.clone(),
            foreign_tenant.clone(),
            clock_at(NOW),
        )
        .await
        .unwrap();
        let mut foreign_envelope = envelope("actor-2", "idem-foreign");
        foreign_envelope.tenant_id = foreign_tenant.clone();
        let (wire, signature) = signed_event_wire_in(
            foreign_envelope,
            "event-foreign",
            "fact-foreign",
            &foreign_signing,
        );
        foreign_ledger
            .admit(default_submission(wire, signature))
            .await
            .unwrap();
        assert_eq!(
            inner
                .tenant_journal_high_water(tenant().as_str())
                .await
                .unwrap(),
            first.tenant_evidence_revision
        );
        let hit =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), |_| {
                panic!("cache hit signed")
            })
            .await
            .unwrap();
        assert!(Arc::ptr_eq(&first, &hit));
        assert_eq!(store.list_calls.load(Ordering::SeqCst), 1);
        let foreign = open_authenticated_derivation_cut_cached(
            &store,
            &cache,
            &keys,
            &foreign_tenant,
            |bytes| encode_hex(&foreign_governor.sign(bytes).to_bytes()),
        )
        .await
        .unwrap();
        assert_eq!(store.list_calls.load(Ordering::SeqCst), 2);
        assert_eq!(foreign.tenant_id, foreign_tenant);
        assert_eq!(
            foreign.records[0].record.record_ref(),
            event_ref("event-foreign")
        );
        assert!(foreign.roster.is_none());
        let hit =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), |_| {
                panic!("cache hit signed")
            })
            .await
            .unwrap();
        assert!(Arc::ptr_eq(&first, &hit));
        assert_eq!(store.list_calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn derivation_cut_cache_does_not_regress_on_late_publication() {
        use std::time::Duration;

        let inner = InMemoryStore::new();
        let store = FaultInjectedStore::new(inner.clone());
        let cache = DerivationCutCache::default();
        let signing = signing_key(1);
        let governor = signing_key(9);
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        let (roster, signature) = signed_roster_wire(
            1,
            vec![roster_entry(
                "actor-1",
                "cg-1",
                ContinuityDisposition::Established,
            )],
            &governor,
        );
        publish_continuity_roster(&inner, &keys, roster, &signature)
            .await
            .unwrap();
        let mut ledger =
            DurableEvidenceLedger::open(inner.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, signature) =
            signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger
            .admit(default_submission(wire, signature))
            .await
            .unwrap();
        let old_revision = inner
            .tenant_journal_high_water(tenant().as_str())
            .await
            .unwrap();
        let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let old = tokio::spawn({
            let store = store.clone();
            let cache = cache.clone();
            let keys = keys.clone();
            let governor = governor.clone();
            async move {
                open_authenticated_derivation_cut_cached(
                    &store,
                    &cache,
                    &keys,
                    &tenant(),
                    move |bytes| {
                        ready_tx.send(()).unwrap();
                        release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
                        encode_hex(&governor.sign(bytes).to_bytes())
                    },
                )
                .await
                .unwrap()
            }
        });
        tokio::time::timeout(Duration::from_secs(5), ready_rx)
            .await
            .unwrap()
            .unwrap();
        let (wire, signature) =
            signed_event_wire("event-2", "actor-1", "idem-2", "fact-2", &signing);
        ledger
            .admit(default_submission(wire, signature))
            .await
            .unwrap();
        let newer =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), |bytes| {
                encode_hex(&governor.sign(bytes).to_bytes())
            })
            .await
            .unwrap();
        assert!(newer.tenant_evidence_revision > old_revision);
        release_tx.send(()).unwrap();
        let older = tokio::time::timeout(Duration::from_secs(5), old)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(older.tenant_evidence_revision, old_revision);
        let hit =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), |_| {
                panic!("cache hit signed")
            })
            .await
            .unwrap();
        assert!(Arc::ptr_eq(&newer, &hit));
        assert_eq!(store.list_calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn derivation_cut_cache_refuses_failed_refresh_and_journal_gaps() {
        let inner = InMemoryStore::new();
        let store = FaultInjectedStore::new(inner.clone());
        let cache = DerivationCutCache::default();
        let signing = signing_key(1);
        let governor = signing_key(9);
        let mut keys = registry(&[("actor-1", &signing)]);
        keys.establish_continuity_governor(tenant(), verifying(&governor))
            .unwrap();
        let (roster, signature) = signed_roster_wire(
            1,
            vec![roster_entry(
                "actor-1",
                "cg-1",
                ContinuityDisposition::Established,
            )],
            &governor,
        );
        publish_continuity_roster(&inner, &keys, roster, &signature)
            .await
            .unwrap();
        let mut ledger =
            DurableEvidenceLedger::open(inner.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, signature) =
            signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger
            .admit(default_submission(wire, signature))
            .await
            .unwrap();
        let sign = |bytes: &[u8]| encode_hex(&governor.sign(bytes).to_bytes());
        let first =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), sign)
                .await
                .unwrap();
        let (wire, signature) =
            signed_event_wire("event-2", "actor-1", "idem-2", "fact-2", &signing);
        ledger
            .admit(default_submission(wire, signature))
            .await
            .unwrap();
        let faulty = FaultInjectedStore {
            fail_list_records: true,
            ..store.clone()
        };
        assert!(matches!(open_authenticated_derivation_cut_cached(
            &faulty, &cache, &keys, &tenant(), |_| panic!("failed refresh signed"),
        ).await, Err(EvidencePersistenceError::Store(StoreError::Backend { reason }))
            if reason == "injected evidence list failure"));
        assert!(Arc::ptr_eq(
            &cache
                .state
                .lock()
                .unwrap()
                .entries
                .get(&tenant())
                .unwrap()
                .cut,
            &first
        ));
        let refreshed =
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tenant(), sign)
                .await
                .unwrap();
        assert!(refreshed.tenant_evidence_revision > first.tenant_evidence_revision);
        assert!(!Arc::ptr_eq(&first, &refreshed));
        let first_journal = inner
            .tenant_journal(tenant().as_str(), 0, 100)
            .await
            .unwrap();
        assert!(first_journal.len() > 1);
        inner
            .remove_journal_record_for_test(tenant().as_str(), first_journal[0].tenant_sequence)
            .unwrap();
        let list_calls = store.list_calls.load(Ordering::SeqCst);
        let cold = DerivationCutCache::default();
        assert!(matches!(
            open_authenticated_derivation_cut_cached(&store, &cold, &keys, &tenant(), |_| panic!(
                "journal gap signed"
            ),)
            .await,
            Err(EvidencePersistenceError::CorruptLedger { reason })
                if reason.contains("not gapless")
        ));
        assert_eq!(store.list_calls.load(Ordering::SeqCst), list_calls);
        assert!(cold.state.lock().unwrap().entries.is_empty());
    }

    /// The sole writer of a tenant reconciles every confirmed admit and transition from the
    /// journal delta and point lookups: no post-write full rebuild runs, so a bundle of N
    /// records costs O(N) reads, and the cached view still equals a fresh authenticated open.
    #[tokio::test]
    async fn sole_writer_reconciles_confirmed_writes_incrementally() {
        let inner = InMemoryStore::new();
        let actor = signing_key(1);
        let disputer = signing_key(2);
        let keys = registry(&[("actor-1", &actor), ("actor-2", &disputer)]);
        let store = FaultInjectedStore::new(inner.clone());
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let high_water_calls = store.high_water_calls.load(Ordering::SeqCst);
        let mut first_digest = None;
        for index in 1..=5 {
            let (wire, signature) = signed_event_wire(
                &format!("event-{index}"),
                "actor-1",
                &format!("idem-{index}"),
                &format!("fact-{index}"),
                &actor,
            );
            first_digest.get_or_insert_with(|| wire.content_digest.clone());
            ledger
                .admit(default_submission(wire, signature))
                .await
                .unwrap();
        }
        let (transition, transition_signature) = signed_transition_wire(
            "transition-dispute",
            "actor-2",
            "idem-dispute",
            event_ref("event-1"),
            TransitionKind::Dispute,
            first_digest.as_deref().unwrap(),
            &disputer,
        );
        assert_eq!(
            ledger
                .submit_transition(transition_submission(transition, transition_signature))
                .await
                .unwrap(),
            LifecycleStatus::Disputed
        );
        // Each confirmed write runs exactly one verified journal probe; a full stable
        // rebuild costs at least two high-water calls plus the whole-ledger lists.
        assert_eq!(
            store.high_water_calls.load(Ordering::SeqCst),
            high_water_calls + 6,
            "a sole-writer admit or transition must not rebuild the tenant ledger"
        );
        assert!(!ledger.is_poisoned());
        assert_eq!(
            ledger.observed_tenant_evidence_revision,
            inner
                .tenant_journal_high_water(tenant().as_str())
                .await
                .unwrap()
        );
        let reopened = DurableEvidenceLedger::open(inner.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        assert_eq!(reopened.view(), ledger.view());
        assert_eq!(reopened.max_ingested_at, ledger.max_ingested_at);
        assert_eq!(ledger.view().record_count(), 5);
    }

    /// A write that lands while another writer also appends to the partition is not the sole
    /// journal delta, so reconciliation falls back to a full stable rebuild and the cached
    /// view incorporates the concurrent commit rather than extrapolating the probe.
    #[tokio::test]
    async fn concurrent_partition_writer_forces_full_rebuild_fallback() {
        let inner = InMemoryStore::new();
        let actor = signing_key(1);
        let keys = registry(&[("actor-1", &actor)]);
        let pause = Arc::new(TransitionPause::new(TransitionPausePoint::AfterCommit));
        let store = FaultInjectedStore {
            transition_pause: Some(pause.clone()),
            ..FaultInjectedStore::new(inner.clone())
        };
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, signature) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &actor);
        let digest = wire.content_digest.clone();
        ledger
            .admit(default_submission(wire, signature))
            .await
            .unwrap();
        let high_water_calls = store.high_water_calls.load(Ordering::SeqCst);
        let (transition, transition_signature) = signed_transition_wire(
            "transition-withdraw",
            "actor-1",
            "idem-withdraw",
            event_ref("event-1"),
            TransitionKind::Withdrawal,
            &digest,
            &actor,
        );
        let mut pending = Box::pin(
            ledger.submit_transition(transition_submission(transition, transition_signature)),
        );
        tokio::select! {
            result = &mut pending => {
                panic!("transition returned before its commit pause: {result:?}");
            }
            _ = async {
                while !pause.reached.load(Ordering::SeqCst) {
                    tokio::task::yield_now().await;
                }
            } => {}
        }
        let mut other =
            DurableEvidenceLedger::open(inner.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, signature) = signed_event_wire("event-2", "actor-1", "idem-2", "fact-2", &actor);
        other
            .admit(default_submission(wire, signature))
            .await
            .unwrap();
        pause.release.store(true, Ordering::SeqCst);
        assert_eq!(pending.await.unwrap(), LifecycleStatus::Withdrawn);

        assert!(store.high_water_calls.load(Ordering::SeqCst) > high_water_calls);
        assert_eq!(ledger.view().record_count(), 2);
        assert_eq!(
            ledger.view().status(&event_ref("event-2")),
            Some(LifecycleStatus::Active)
        );
        let reopened = DurableEvidenceLedger::open(inner.clone(), keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        assert_eq!(reopened.view(), ledger.view());
        assert_eq!(
            ledger.observed_tenant_evidence_revision,
            reopened.observed_tenant_evidence_revision
        );
    }

    fn workload_signer(seed: u8, application: &str) -> EvidenceSigner {
        EvidenceSigner::WorkloadClient(WorkloadSigningKey {
            tenant_id: tenant(),
            application_id: id(application, ApplicationId::new),
            client_id: "client-1".to_owned(),
            key_id: "client-1-key-1".to_owned(),
            key_epoch: 1,
            verifying_key: verifying(&signing_key(seed)),
        })
    }

    fn declared(
        wire: TypedInteractionEventWire,
        signature_hex: String,
    ) -> EvidenceSubmission<TypedInteractionEventWire> {
        EvidenceSubmission {
            provenance: provenance(ProvenanceChannel::ConsumerDeclaration),
            ..default_submission(wire, signature_hex)
        }
    }

    const WORKLOAD_SEED: u8 = 7;

    /// One workload-attested event `event-1` signed by [`WORKLOAD_SEED`]'s key, over a registry
    /// with an attestation secret and no trusted signer.
    async fn stored_workload_event() -> (InMemoryStore, EvidenceKeyRegistry) {
        let store = InMemoryStore::new();
        let keys = attested_keys();
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let signing = signing_key(WORKLOAD_SEED);
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        ledger
            .admit_signed(
                declared(wire, sig),
                &workload_signer(WORKLOAD_SEED, "application-1"),
            )
            .await
            .unwrap();
        (store, keys)
    }

    fn overwrite_entry(store: &InMemoryStore, entry: &PersistedEvidenceEntry) {
        store
            .overwrite_evidence_record_bytes_for_test(
                "tenant-1",
                "typed-interaction-event",
                "event-1",
                serde_json::to_vec(entry).unwrap(),
            )
            .unwrap();
    }

    /// What a holder of the attestation secret would write: the MAC recomputed in the domain
    /// the (possibly rewritten) entry names.
    fn remac(keys: &EvidenceKeyRegistry, entry: &mut PersistedEvidenceEntry) {
        let envelope = entry.record.envelope().clone();
        entry.attestation_mac = keys
            .entry_mac(
                &entry.admitted_under,
                &envelope.tenant_id,
                &envelope.actor_handle,
                &entry_attestation_bytes(entry).unwrap(),
            )
            .unwrap();
    }

    async fn open_refusal(store: InMemoryStore, keys: EvidenceKeyRegistry) -> String {
        match DurableEvidenceLedger::open(store, keys, tenant(), clock_at(NOW)).await {
            Err(EvidencePersistenceError::CorruptLedger { reason }) => reason,
            Err(other) => panic!("expected a corrupt-ledger refusal, got {other:?}"),
            Ok(_) => panic!("a rewritten workload entry must not open"),
        }
    }

    /// The stored workload entry names its client, key and verifying key, and a reopened
    /// ledger authenticates it without any trusted signer: by the MAC and the stored key.
    #[tokio::test]
    async fn workload_entries_record_their_signing_authority_and_rebuild_by_it() {
        let (store, keys) = stored_workload_event().await;
        let entry = stored_entry(&store).await;
        assert_eq!(entry.schema_version, "ratahq-evidence-persistence-entry/3");
        assert_eq!(
            entry.admitted_under,
            AdmittedUnder::WorkloadClient {
                application_id: app(),
                client_id: "client-1".to_owned(),
                key_id: "client-1-key-1".to_owned(),
                key_epoch: 1,
                verifying_key_hex: encode_hex(&verifying(&signing_key(WORKLOAD_SEED))),
            }
        );
        let row = store
            .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.delivery.idempotency_key, "application-1:idem-1");
        let reopened = DurableEvidenceLedger::open(store, keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        assert_eq!(
            reopened.view().status(&event_ref("event-1")),
            Some(LifecycleStatus::Active)
        );
    }

    #[tokio::test]
    async fn a_tampered_workload_entry_is_refused() {
        let (store, keys) = stored_workload_event().await;
        let mut entry = stored_entry(&store).await;
        entry.ingested_at_unix_seconds -= 1;
        overwrite_entry(&store, &entry);
        assert!(
            open_refusal(store, keys)
                .await
                .contains("metadata attestation")
        );
    }

    /// Relabelling an entry's authority never moves it into the other attestation domain:
    /// the MAC kept from the original label fails, and a MAC computed in the wrong domain for
    /// the new label fails too.
    #[tokio::test]
    async fn swapping_the_attestation_domain_is_refused_both_ways() {
        let (store, keys) = stored_workload_event().await;
        let original = stored_entry(&store).await;
        let mut relabelled = original.clone();
        relabelled.admitted_under = AdmittedUnder::TrustedActor;
        overwrite_entry(&store, &relabelled);
        assert!(!open_refusal(store.clone(), keys.clone()).await.is_empty());

        // Operator to workload: an operator-signed entry relabelled as a workload of the signer's
        // own key, keeping the operator-domain MAC computed over the relabelled bytes.
        let operator = signing_key(1);
        let operator_keys = {
            let mut keys = keys.clone();
            keys.establish_signer(
                tenant(),
                id("actor-1", MembershipHandle::new),
                verifying(&operator),
            )
            .unwrap();
            keys
        };
        let store = InMemoryStore::new();
        let mut ledger = DurableEvidenceLedger::open(
            store.clone(),
            operator_keys.clone(),
            tenant(),
            clock_at(NOW),
        )
        .await
        .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &operator);
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let mut entry = stored_entry(&store).await;
        entry.provenance.channel = ProvenanceChannel::ConsumerDeclaration;
        entry.admitted_under = AdmittedUnder::WorkloadClient {
            application_id: app(),
            client_id: "client-1".to_owned(),
            key_id: "client-1-key-1".to_owned(),
            key_epoch: 1,
            verifying_key_hex: encode_hex(&verifying(&operator)),
        };
        entry.attestation_mac = operator_keys
            .attestation_mac(
                &tenant(),
                &id("actor-1", MembershipHandle::new),
                &entry_attestation_bytes(&entry).unwrap(),
            )
            .unwrap();
        overwrite_entry(&store, &entry);
        assert!(
            open_refusal(store, operator_keys)
                .await
                .contains("metadata attestation")
        );
    }

    /// Even a holder of the attestation secret cannot move a workload entry to another
    /// application: the entry's authority must be its envelope's application.
    #[tokio::test]
    async fn a_workload_entry_moved_to_another_application_is_refused() {
        let (store, keys) = stored_workload_event().await;
        let mut entry = stored_entry(&store).await;
        let AdmittedUnder::WorkloadClient { application_id, .. } = &mut entry.admitted_under else {
            panic!("stored entry should be workload-attested");
        };
        *application_id = id("application-2", ApplicationId::new);
        remac(&keys, &mut entry);
        overwrite_entry(&store, &entry);
        assert!(
            open_refusal(store, keys)
                .await
                .contains("another application")
        );
    }

    /// The stored key is what the signature is re-verified against: replacing it, even with a
    /// recomputed MAC, leaves a signature that no longer verifies.
    #[tokio::test]
    async fn a_replaced_stored_verifying_key_is_refused() {
        let (store, keys) = stored_workload_event().await;
        let mut entry = stored_entry(&store).await;
        let AdmittedUnder::WorkloadClient {
            verifying_key_hex, ..
        } = &mut entry.admitted_under
        else {
            panic!("stored entry should be workload-attested");
        };
        *verifying_key_hex = encode_hex(&verifying(&signing_key(WORKLOAD_SEED + 1)));
        remac(&keys, &mut entry);
        overwrite_entry(&store, &entry);
        assert!(
            open_refusal(store, keys)
                .await
                .contains("signature re-verification")
        );
    }

    #[tokio::test]
    async fn a_workload_entry_with_a_direct_observation_channel_is_refused() {
        let (store, keys) = stored_workload_event().await;
        let mut entry = stored_entry(&store).await;
        entry.provenance.channel = ProvenanceChannel::DirectObservation;
        remac(&keys, &mut entry);
        overwrite_entry(&store, &entry);
        assert!(
            open_refusal(store, keys)
                .await
                .contains("consumer-declaration")
        );
    }

    /// An entry in an earlier format is refused by name, never read as the current one.
    #[tokio::test]
    async fn an_earlier_entry_format_is_refused_by_name() {
        let (store, keys) = stored_workload_event().await;
        let mut entry = stored_entry(&store).await;
        entry.schema_version = "ratahq-evidence-persistence-entry/2".to_owned();
        let mut value = serde_json::to_value(&entry).unwrap();
        value.as_object_mut().unwrap().remove("admitted_under");
        store
            .overwrite_evidence_record_bytes_for_test(
                "tenant-1",
                "typed-interaction-event",
                "event-1",
                serde_json::to_vec(&value).unwrap(),
            )
            .unwrap();
        let reason = open_refusal(store, keys).await;
        assert!(
            reason.contains("ratahq-evidence-persistence-entry/2")
                && reason.contains("refuses earlier formats"),
            "{reason}"
        );
    }

    /// A workload key verifies only at its registered key epoch and only for the channel a
    /// platform can declare; both refusals leave nothing stored.
    #[tokio::test]
    async fn workload_admission_requires_the_current_epoch_and_the_declared_channel() {
        let store = InMemoryStore::new();
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), attested_keys(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let signing = signing_key(WORKLOAD_SEED);
        let signer = workload_signer(WORKLOAD_SEED, "application-1");
        let mut stale = envelope("actor-1", "idem-1");
        stale.key_epoch = 2;
        let (wire, sig) = signed_event_wire_in(stale, "event-1", "fact-1", &signing);
        assert!(matches!(
            ledger.admit_signed(declared(wire, sig), &signer).await,
            Err(EvidencePersistenceError::KeyEpochMismatch)
        ));
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        assert!(matches!(
            ledger
                .admit_signed(default_submission(wire, sig), &signer)
                .await,
            Err(EvidencePersistenceError::WorkloadChannelRefused)
        ));
        assert!(
            store
                .list_evidence_records("tenant-1")
                .await
                .unwrap()
                .is_empty()
        );
    }

    /// A workload key signs only for its own application and tenant, and the refusal stores
    /// nothing.
    #[tokio::test]
    async fn a_workload_key_outside_its_scope_is_refused() {
        let store = InMemoryStore::new();
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), attested_keys(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let signing = signing_key(WORKLOAD_SEED);
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        assert!(matches!(
            ledger
                .admit_signed(
                    declared(wire.clone(), sig.clone()),
                    &workload_signer(WORKLOAD_SEED, "application-2"),
                )
                .await,
            Err(EvidencePersistenceError::SignerScopeRefused)
        ));
        let EvidenceSigner::WorkloadClient(mut other_tenant) =
            workload_signer(WORKLOAD_SEED, "application-1")
        else {
            unreachable!()
        };
        other_tenant.tenant_id = id("tenant-2", TenantId::new);
        assert!(matches!(
            ledger
                .admit_signed(
                    declared(wire, sig),
                    &EvidenceSigner::WorkloadClient(other_tenant)
                )
                .await,
            Err(EvidencePersistenceError::SignerScopeRefused)
        ));
        assert!(
            store
                .list_evidence_records("tenant-1")
                .await
                .unwrap()
                .is_empty()
        );
    }

    /// One idempotency key, two applications of one tenant: two deliveries, each its own.
    #[tokio::test]
    async fn one_idempotency_key_in_two_applications_is_two_deliveries() {
        let store = InMemoryStore::new();
        let keys = attested_keys();
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                .await
                .unwrap();
        let signing = signing_key(WORKLOAD_SEED);
        let mut other = envelope("actor-1", "idem-1");
        other.application_id = id("application-2", ApplicationId::new);
        let (first, first_sig) =
            signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let (second, second_sig) = signed_event_wire_in(other, "event-2", "fact-2", &signing);
        let one = workload_signer(WORKLOAD_SEED, "application-1");
        let two = workload_signer(WORKLOAD_SEED, "application-2");
        for (wire, sig, signer) in [
            (first.clone(), first_sig.clone(), &one),
            (second.clone(), second_sig.clone(), &two),
        ] {
            let admitted = ledger
                .admit_signed(declared(wire, sig), signer)
                .await
                .unwrap();
            assert_eq!(admitted.outcome, DeliveryOutcome::Accepted);
        }
        let mut reopened = DurableEvidenceLedger::open(store, keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        assert_eq!(reopened.view(), ledger.view());
        for (wire, sig, signer) in [(first, first_sig, &one), (second, second_sig, &two)] {
            let replay = reopened
                .admit_signed(declared(wire, sig), signer)
                .await
                .unwrap();
            assert_eq!(replay.outcome, DeliveryOutcome::DuplicateDelivery);
        }
    }

    /// Events that workloads submitted, and the steps they take on them.
    struct WorkloadEvents {
        store: InMemoryStore,
        keys: EvidenceKeyRegistry,
        ledger: DurableEvidenceLedger<InMemoryStore>,
        steps: usize,
    }

    impl WorkloadEvents {
        /// Each `(event, application)` submitted by that application's workload.
        async fn of(events: &[(&str, &str)]) -> Self {
            let (store, keys) = (InMemoryStore::new(), attested_keys());
            let mut ledger =
                DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW))
                    .await
                    .unwrap();
            for (event, application) in events {
                let (wire, sig) = Self::event(event, application);
                let signer = workload_signer(WORKLOAD_SEED, application);
                ledger
                    .admit_signed(declared(wire, sig), &signer)
                    .await
                    .unwrap();
            }
            Self {
                store,
                keys,
                ledger,
                steps: 0,
            }
        }

        fn event(event: &str, application: &str) -> (TypedInteractionEventWire, String) {
            let mut envelope = envelope("actor-1", &format!("idem-{event}"));
            envelope.application_id = id(application, ApplicationId::new);
            signed_event_wire_in(envelope, event, "fact-1", &signing_key(WORKLOAD_SEED))
        }

        /// A transition of `event`, an event of `application-1`, signed by its workload.
        fn step(
            &mut self,
            event: &str,
            kind: TransitionKind,
            successor: Option<(&str, &str)>,
        ) -> (EvidenceLifecycleTransitionWire, String) {
            self.steps += 1;
            let step = format!("step-{}", self.steps);
            let signing = signing_key(WORKLOAD_SEED);
            let actor = if kind == TransitionKind::Erasure {
                "actor-2"
            } else {
                "actor-1"
            };
            let digest = Self::event(event, "application-1").0.content_digest;
            let (mut wire, _) = signed_transition_wire(
                &step,
                actor,
                &step,
                event_ref(event),
                kind,
                &digest,
                &signing,
            );
            wire.content.successor = successor.map(|(event, application)| SuccessorRef {
                record: event_ref(event),
                content_digest: Self::event(event, application).0.content_digest,
            });
            let bytes = serde_json::to_vec(&wire.content).unwrap();
            let signature = signing.sign(&bytes).to_bytes();
            wire.content_digest = sha256_hex(&bytes);
            wire.signature_sha256 = sha256_hex(&signature);
            (wire, encode_hex(&signature))
        }

        async fn submit(
            &mut self,
            event: &str,
            kind: TransitionKind,
            successor: Option<(&str, &str)>,
        ) -> Result<LifecycleStatus, EvidencePersistenceError> {
            let (wire, signature_hex) = self.step(event, kind, successor);
            let submission = TransitionSubmission {
                provenance: provenance(ProvenanceChannel::ConsumerDeclaration),
                ..transition_submission(wire, signature_hex)
            };
            let signer = workload_signer(WORKLOAD_SEED, "application-1");
            let admitted = self
                .ledger
                .submit_transition_signed(submission, &signer)
                .await?;
            Ok(admitted.status)
        }

        async fn reopen(&mut self) {
            let (store, keys) = (self.store.clone(), self.keys.clone());
            self.ledger = DurableEvidenceLedger::open(store, keys, tenant(), clock_at(NOW))
                .await
                .unwrap();
        }

        /// The status a trust opinion, a reliability derivation or a room projection reads.
        async fn derived_status(&self, event: &str) -> Option<LifecycleStatus> {
            let records = self.ledger.derivation_records().await.unwrap();
            let mut records = records.into_iter();
            records
                .find(|record| record.record.record_ref() == event_ref(event))
                .map(|record| record.status)
        }
    }

    /// Withdrawing and re-entering a held successor does not free it, and a reopened ledger
    /// holds the same chain, also where one of its records was erased.
    #[tokio::test]
    async fn a_held_chain_survives_re_entry_erasure_and_reopening() {
        use LifecycleStatus::{Active, Corrected, Disputed, Erased, Withdrawn};
        use TransitionKind::{Correction, Dispute, Erasure, ReEntry, Withdrawal};
        let own = "application-1";
        let names = ["first", "second", "third", "erased", "other"];
        let mut events = WorkloadEvents::of(&names.map(|name| (name, own))).await;
        for (event, kind, successor, status) in [
            ("first", Dispute, None, Disputed),
            ("second", Correction, Some(("third", own)), Corrected),
            ("first", Correction, Some(("second", own)), Corrected),
            ("third", Withdrawal, None, Withdrawn),
            ("third", ReEntry, None, Active),
        ] {
            let result = events.submit(event, kind, successor).await;
            assert_eq!(result.unwrap(), status, "{event} {kind:?}");
        }
        assert_eq!(events.derived_status("third").await, Some(Disputed));
        let live = events.ledger.view().clone();
        events.reopen().await;
        assert_eq!(events.ledger.view(), &live);
        assert_eq!(events.derived_status("third").await, Some(Disputed));

        // A record that was corrected already cannot be erased, so an erased record is only ever
        // where a chain ends: erased while held, or named as a successor afterwards.
        assert!(matches!(
            events.submit("second", Erasure, None).await,
            Err(EvidencePersistenceError::Contract(
                EvidenceContractError::TransitionForbidden
            ))
        ));
        for (event, kind, successor, status) in [
            ("erased", Erasure, None, Erased),
            ("other", Dispute, None, Disputed),
            ("other", Correction, Some(("erased", own)), Corrected),
            ("third", Erasure, None, Erased),
        ] {
            let result = events.submit(event, kind, successor).await;
            assert_eq!(result.unwrap(), status, "{event} {kind:?}");
        }
        let live = events.ledger.view().clone();
        events.reopen().await;
        assert_eq!(events.ledger.view(), &live);
        for event in names {
            assert_ne!(events.derived_status(event).await, Some(Active), "{event}");
        }
    }

    /// A dispute never takes another application's record out: not through a correction named
    /// before the dispute reached the record it corrects, and not through one that a second
    /// server stored without seeing that.
    #[tokio::test]
    async fn a_dispute_does_not_reach_a_record_another_application_submitted() {
        use TransitionKind::{Correction, Dispute};
        let (own, foreign) = ("application-1", "application-2");
        let all = [("first", own), ("second", own), ("foreign", foreign)];
        for raced in [false, true] {
            let mut events = WorkloadEvents::of(&all).await;
            events.submit("first", Dispute, None).await.unwrap();
            if !raced {
                let named = Some(("foreign", foreign));
                events.submit("second", Correction, named).await.unwrap();
            }
            let named = Some(("second", own));
            events.submit("first", Correction, named).await.unwrap();
            if raced {
                let refused = events.submit("second", Correction, Some(("foreign", foreign)));
                assert!(matches!(
                    refused.await,
                    Err(EvidencePersistenceError::Contract(
                        EvidenceContractError::UnknownRecord
                    ))
                ));
                let (wire, sig) = events.step("second", Correction, Some(("foreign", foreign)));
                let signer = workload_signer(WORKLOAD_SEED, own);
                let WorkloadEvents {
                    store,
                    keys,
                    ledger,
                    ..
                } = &events;
                store_transition_row(store, keys, ledger, wire, sig, &signer).await;
            }
            events.reopen().await;
            let status = |event| events.derived_status(event);
            assert_eq!(status("first").await, Some(LifecycleStatus::Corrected));
            assert_eq!(status("second").await, Some(LifecycleStatus::Corrected));
            assert_eq!(status("foreign").await, Some(LifecycleStatus::Active));
        }
    }

    /// The operator corrects a disputed or held record only to one of the same submitter, like a
    /// workload does. A record nobody disputed may be corrected to any stored record.
    #[tokio::test]
    async fn an_operator_correction_does_not_pass_a_dispute_to_another_submitter() {
        use LifecycleStatus::{Active, Corrected, Disputed};
        let own = "application-1";
        let signing = signing_key(WORKLOAD_SEED);
        for (disputes, through_held) in [(false, false), (true, false), (true, true)] {
            for product_first in [true, false] {
                let mut events =
                    WorkloadEvents::of(&[("product-1", own), ("product-2", own)]).await;
                // The operator signs with the actor's registered key.
                events
                    .keys
                    .establish_signer(
                        tenant(),
                        id("actor-1", MembershipHandle::new),
                        verifying(&signing),
                    )
                    .unwrap();
                events.reopen().await;
                for name in ["operator-1", "operator-2"] {
                    let (wire, sig) = WorkloadEvents::event(name, own);
                    let submission = default_submission(wire, sig);
                    events.ledger.admit(submission).await.unwrap();
                }
                let [first, same, other] = if product_first {
                    ["product-1", "product-2", "operator-1"]
                } else {
                    ["operator-1", "operator-2", "product-1"]
                };
                let mut target = first;
                let mut steps = Vec::new();
                if disputes {
                    steps.push((TransitionKind::Dispute, None, Disputed));
                }
                if through_held {
                    steps.push((TransitionKind::Correction, Some((same, own)), Corrected));
                    target = same;
                }
                for (kind, successor, status) in steps {
                    let (wire, sig) = events.step(first, kind, successor);
                    let submission = transition_submission(wire, sig);
                    let result = events.ledger.submit_transition(submission).await;
                    assert_eq!(result.unwrap(), status);
                }
                let (wire, sig) =
                    events.step(target, TransitionKind::Correction, Some((other, own)));
                let submission = transition_submission(wire, sig);
                let result = events.ledger.submit_transition(submission).await;
                if disputes {
                    assert!(matches!(
                        result,
                        Err(EvidencePersistenceError::Contract(
                            EvidenceContractError::UnknownRecord
                        ))
                    ));
                    assert_eq!(events.derived_status(target).await, Some(Disputed));
                } else {
                    assert_eq!(result.unwrap(), Corrected);
                }
                assert_eq!(events.derived_status(other).await, Some(Active));
            }
        }
    }

    #[tokio::test]
    async fn evidence_clock_returning_zero_fails_closed_c23() {
        let store = InMemoryStore::new();
        let signing = SigningKey::from_bytes(&[11; 32]);
        let mut keys = EvidenceKeyRegistry::new();
        keys.establish_attestation_secret(TEST_ATTESTATION_SECRET)
            .unwrap();
        keys.establish_signer(
            tenant(),
            id("actor-1", MembershipHandle::new),
            signing.verifying_key().to_bytes(),
        )
        .unwrap();
        let mut ledger = DurableEvidenceLedger::open(store, keys, tenant(), clock_at(0))
            .await
            .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        let err = ledger.admit(declared(wire, sig)).await.unwrap_err();
        assert!(matches!(
            err,
            EvidencePersistenceError::IngestionTimeRegressed
        ));
    }

    #[test]
    fn continuity_roster_freshness_enforces_latest_journaled_digest_c5() {
        let stored = ratahq_store::StoredContinuityRoster {
            roster: SealedContinuityRoster {
                roster_bytes: b"roster-v1".to_vec(),
                signature_hex: "00".repeat(64),
            },
            revision: SnapshotRevision(1),
        };
        let actual_sha = bytes_sha256(&stored.roster.roster_bytes);
        assert!(continuity::verify_continuity_roster_freshness(None, None).is_ok());
        assert!(
            continuity::verify_continuity_roster_freshness(Some(&stored), Some(&actual_sha))
                .is_ok()
        );
        assert!(matches!(
            continuity::verify_continuity_roster_freshness(Some(&stored), None),
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));
        assert!(matches!(
            continuity::verify_continuity_roster_freshness(None, Some(&actual_sha)),
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));
        assert!(matches!(
            continuity::verify_continuity_roster_freshness(Some(&stored), Some("deadbeef")),
            Err(EvidencePersistenceError::CorruptLedger { .. })
        ));
    }

    #[test]
    fn compute_state_coordinates_refuses_extra_orphan_delivery_bindings_c6() {
        let mut deliveries = BTreeMap::new();
        deliveries.insert(
            EvidenceDeliveryKey {
                tenant_id: "tenant-1".to_owned(),
                key_epoch: 1,
                idempotency_key: "orphan-key".to_owned(),
            },
            "a".repeat(64),
        );
        let err = compute_state_coordinates(0, &[], &[], &deliveries).unwrap_err();
        assert!(matches!(
            err,
            EvidencePersistenceError::CorruptLedger { .. }
        ));
    }

    #[tokio::test]
    async fn derivation_cut_cache_evicts_lru_tenants_beyond_capacity() {
        let store = InMemoryStore::new();
        let governor = SigningKey::from_bytes(&[23; 32]);
        let mut keys = EvidenceKeyRegistry::new();
        keys.establish_attestation_secret(TEST_ATTESTATION_SECRET)
            .unwrap();
        let cache = DerivationCutCache::with_capacity(2);
        for name in ["tenant-cut-1", "tenant-cut-2", "tenant-cut-3"] {
            let tid = TenantId::new(name).unwrap();
            open_authenticated_derivation_cut_cached(&store, &cache, &keys, &tid, |bytes| {
                encode_hex(&governor.sign(bytes).to_bytes())
            })
            .await
            .unwrap();
        }
        assert_eq!(cache.cached_tenant_count(), 2);
    }

    #[tokio::test]
    async fn historical_key_ring_verifies_master_derived_rows_after_explicit_override() {
        let store = InMemoryStore::new();
        let master: [u8; 32] = core::array::from_fn(|i| (i as u8).wrapping_mul(17).wrapping_add(9));
        let explicit_secret: [u8; 32] =
            core::array::from_fn(|i| (i as u8).wrapping_mul(19).wrapping_add(3));
        let signing = SigningKey::from_bytes(&[31; 32]);

        let mut initial_keys = EvidenceKeyRegistry::new();
        initial_keys.establish_derivation_master(master).unwrap();
        initial_keys
            .establish_signer(
                tenant(),
                id("actor-1", MembershipHandle::new),
                signing.verifying_key().to_bytes(),
            )
            .unwrap();
        let mut ledger =
            DurableEvidenceLedger::open(store.clone(), initial_keys, tenant(), clock_at(NOW))
                .await
                .unwrap();
        let (wire, sig) = signed_event_wire("event-1", "actor-1", "idem-1", "fact-1", &signing);
        assert_eq!(
            ledger.admit(declared(wire, sig)).await.unwrap(),
            DeliveryOutcome::Accepted
        );

        // Rotate: add an explicit attestation secret while keeping the historical master.
        let mut rotated_keys = EvidenceKeyRegistry::new();
        rotated_keys
            .establish_attestation_secret(explicit_secret)
            .unwrap();
        rotated_keys
            .register_historical_derivation_master(master)
            .unwrap();
        rotated_keys
            .establish_signer(
                tenant(),
                id("actor-1", MembershipHandle::new),
                signing.verifying_key().to_bytes(),
            )
            .unwrap();
        let reopened = DurableEvidenceLedger::open(store, rotated_keys, tenant(), clock_at(NOW))
            .await
            .unwrap();
        assert_eq!(reopened.view(), ledger.view());
    }
}
