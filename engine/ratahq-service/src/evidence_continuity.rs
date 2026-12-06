//! Sealed state manifests, continuity rosters and protected-content inspection.
//!
//! Extracted from `evidence_persistence.rs` without behaviour change. The section
//! sees the ledger's private items through the parent module; the two items the
//! ledger itself needs back are `pub(super)` and re-imported by the parent.

use super::*;

// --------------------------------------------------------------------------
// State coordinates and the sealed state manifest
// --------------------------------------------------------------------------

/// The exact durable coordinates of one ledger: the tenant evidence stream's high water,
/// row and binding counts, and a digest over every stored coordinate. Derived only from
/// the store, so any ledger instance over the same store reproduces it byte-for-byte.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct StateCoordinates {
    /// Greatest committed `tenant_sequence` of this tenant's evidence stream. Only
    /// this tenant's own journal rows advance it; unrelated commits anywhere else do
    /// not move it.
    pub(super) tenant_evidence_revision: u64,
    pub(super) record_count: usize,
    pub(super) transition_count: usize,
    pub(super) delivery_count: usize,
    pub(super) state_digest: String,
}

/// The canonical inputs to the state digest, sorted so the digest is independent of the order
/// the store happens to return rows in. Payload discriminator, per-record lifecycle revision,
/// and tombstone digest are bound so neither a counter rewrite nor physical erasure can reproduce
/// a prior manifest.
#[derive(Serialize)]
struct StateDigestInput {
    records: Vec<(String, String, String, u64, String, Option<String>)>,
    transitions: Vec<(String, String)>,
    deliveries: Vec<(String, u64, String, String)>,
}

/// A sealed snapshot of the durable ledger state. It binds the tenant evidence stream's
/// high water and an exact state digest so a regressed stream is a rollback and a
/// non-reproducing state is stale; both are refused, never served. It also carries the
/// tenant it was sealed for and a governor signature over its canonical seal bytes, so a
/// manifest replayed from another tenant is foreign and a manifest nobody signed — or
/// signed with the wrong key — is unauthenticated; both are refused before any coordinate
/// is compared.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceStateManifest {
    pub schema_version: String,
    pub tenant_id: TenantId,
    /// Greatest committed `tenant_sequence` of this tenant's evidence stream at seal
    /// time — the tenant-scoped coordinate, not the store-global journal sequence.
    pub tenant_evidence_revision: u64,
    pub record_count: usize,
    pub transition_count: usize,
    pub delivery_count: usize,
    pub state_digest: String,
    pub signature_hex: String,
}

/// The exact bytes a state manifest's governor signature covers: every manifest coordinate
/// except the signature itself. Sealing signs these bytes and verification recomputes them from
/// the parsed manifest, so the signature binds the tenant and every coordinate together.
#[derive(Deserialize, Serialize)]
struct EvidenceStateManifestSeal {
    schema_version: String,
    tenant_id: TenantId,
    tenant_evidence_revision: u64,
    record_count: usize,
    transition_count: usize,
    delivery_count: usize,
    state_digest: String,
}

impl EvidenceStateManifest {
    pub(super) fn seal_bytes(&self) -> Result<Vec<u8>, EvidencePersistenceError> {
        let seal = EvidenceStateManifestSeal {
            schema_version: self.schema_version.clone(),
            tenant_id: self.tenant_id.clone(),
            tenant_evidence_revision: self.tenant_evidence_revision,
            record_count: self.record_count,
            transition_count: self.transition_count,
            delivery_count: self.delivery_count,
            state_digest: self.state_digest.clone(),
        };
        serde_json::to_vec(&seal).map_err(serialization_error)
    }
}
/// Derive the current state coordinates of ONE tenant partition from the store. Every row's
/// delivery binding must still resolve to its own witness digest; a row whose binding
/// disagrees is a divergence and refuses the derivation rather than being counted.
pub(super) async fn current_state_coordinates<S: EvidenceV2Store>(
    store: &S,
    tenant_id: &TenantId,
) -> Result<StateCoordinates, EvidencePersistenceError> {
    for _ in 0..3 {
        // Stability guard on the tenant stream's high water: the tenant-scoped
        // journal sequence is gapless and append-only, so equal waters mean the
        // identical tenant history. Unrelated commits — other tenants' evidence,
        // service-snapshot writes — never move this coordinate, so a routine commit
        // elsewhere can no longer churn a manifest snapshot into an unbounded retry.
        let before = store.tenant_journal_high_water(tenant_id.as_str()).await?;
        let coordinates = current_state_coordinates_at(store, tenant_id, before).await?;
        let after = store.tenant_journal_high_water(tenant_id.as_str()).await?;
        if before == after {
            return Ok(coordinates);
        }
    }
    Err(corrupt(
        "evidence state changed throughout a manifest snapshot read".to_owned(),
    ))
}

async fn current_state_coordinates_at<S: EvidenceV2Store>(
    store: &S,
    tenant_id: &TenantId,
    tenant_evidence_revision: u64,
) -> Result<StateCoordinates, EvidencePersistenceError> {
    // Coordinates need identities, digests, and revisions only: the payload-free listings
    // re-derive every payload digest inside the store without moving payload bytes.
    let records = store
        .list_evidence_record_coordinates(tenant_id.as_str())
        .await?;
    let transitions = store
        .list_evidence_transition_coordinates(tenant_id.as_str())
        .await?;
    let deliveries = store.list_evidence_deliveries(tenant_id.as_str()).await?;
    compute_state_coordinates(
        tenant_evidence_revision,
        &records,
        &transitions,
        &deliveries,
    )
}

pub(super) fn compute_state_coordinates(
    tenant_evidence_revision: u64,
    records: &[ratahq_store::StoredEvidenceRecordCoordinate],
    transitions: &[ratahq_store::StoredEvidenceTransitionCoordinate],
    deliveries: &BTreeMap<EvidenceDeliveryKey, String>,
) -> Result<StateCoordinates, EvidencePersistenceError> {
    if deliveries.len() != records.len() + transitions.len() {
        return Err(corrupt(format!(
            "stored evidence delivery bindings count ({}) disagrees with records ({}) + transitions ({})",
            deliveries.len(),
            records.len(),
            transitions.len()
        )));
    }
    let mut record_coordinates: Vec<(String, String, String, u64, String, Option<String>)> =
        Vec::with_capacity(records.len());
    let mut transition_coordinates: Vec<(String, String)> = Vec::with_capacity(transitions.len());
    let mut delivery_coordinates: Vec<(String, u64, String, String)> =
        Vec::with_capacity(records.len() + transitions.len());

    for row in records {
        let bound = deliveries.get(&row.delivery).map(String::as_str);
        if bound != Some(row.record_sha256.as_str()) {
            return Err(corrupt(format!(
                "stored evidence record {}/{} delivery binding disagrees with its witness",
                row.record_kind, row.record_id
            )));
        }
        let (payload_kind, tombstone_digest) = if row.erased {
            ("erased".to_owned(), row.tombstone_sha256.clone())
        } else {
            ("available".to_owned(), None)
        };
        record_coordinates.push((
            row.record_kind.clone(),
            row.record_id.clone(),
            row.record_sha256.clone(),
            row.lifecycle_revision,
            payload_kind,
            tombstone_digest,
        ));
        delivery_coordinates.push((
            row.delivery.tenant_id.clone(),
            row.delivery.key_epoch,
            row.delivery.idempotency_key.clone(),
            row.record_sha256.clone(),
        ));
    }
    for row in transitions {
        let bound = deliveries.get(&row.delivery).map(String::as_str);
        if bound != Some(row.transition_sha256.as_str()) {
            return Err(corrupt(format!(
                "stored transition {} delivery binding disagrees with its witness",
                row.transition_id
            )));
        }
        transition_coordinates.push((row.transition_id.clone(), row.transition_sha256.clone()));
        delivery_coordinates.push((
            row.delivery.tenant_id.clone(),
            row.delivery.key_epoch,
            row.delivery.idempotency_key.clone(),
            row.transition_sha256.clone(),
        ));
    }

    record_coordinates.sort();
    transition_coordinates.sort();
    delivery_coordinates.sort();
    let delivery_count = delivery_coordinates.len();

    let digest_input = StateDigestInput {
        records: record_coordinates,
        transitions: transition_coordinates,
        deliveries: delivery_coordinates,
    };
    let digest_bytes = serde_json::to_vec(&digest_input).map_err(serialization_error)?;
    Ok(StateCoordinates {
        tenant_evidence_revision,
        record_count: records.len(),
        transition_count: transitions.len(),
        delivery_count,
        state_digest: sha256_hex(&digest_bytes),
    })
}

// --------------------------------------------------------------------------
// Canonical continuity with nondisclosure
// --------------------------------------------------------------------------

/// An internal control-group identity. It is never disclosed by the budget view: the group
/// exists so shared influence can be counted without revealing which handle shares with which.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct ControlGroupId(String);

impl ControlGroupId {
    pub fn new(value: impl Into<String>) -> Result<Self, EvidenceContractError> {
        let value = value.into();
        validate_identifier("control_group_id", &value)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ControlGroupId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ControlGroupId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::new(value).map_err(serde::de::Error::custom)
    }
}

/// The continuity evidence for one membership handle. Only [`Established`](
/// ContinuityDisposition::Established) contributes to a shared-control budget; contested or
/// insufficient evidence fails closed as unavailable and never becomes suspicion or adverse
/// evidence about the handle.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContinuityDisposition {
    Established,
    Contested,
    Insufficient,
}

/// One row of a canonical continuity roster: a membership handle partitioned into an internal
/// control group under a continuity disposition.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContinuityEntry {
    pub membership_handle: MembershipHandle,
    pub control_group_id: ControlGroupId,
    pub disposition: ContinuityDisposition,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CanonicalContinuityRosterContent {
    pub tenant_id: TenantId,
    pub roster_version: u64,
    pub entries: Vec<ContinuityEntry>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CanonicalContinuityRosterWire {
    pub schema_version: String,
    pub content: CanonicalContinuityRosterContent,
    pub signature_sha256: String,
    pub content_digest: String,
}

/// The only thing continuity ever discloses: how many distinct influence budgets a set of
/// handles occupies. Never which handle shares with which, never a control-group identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ControlBudgetView {
    pub distinct_influence_budgets: usize,
}

/// Decode and re-authenticate one stored continuity roster: schema, content-digest binding,
/// the governor signature carried alongside the bytes (C-E), and the duplicate-handle scan
/// (Ray4). A stored roster that no longer validates is corruption and refuses whatever read or
/// advance touched it, rather than being trusted because it once passed.
fn decode_and_verify_stored_roster(
    keys: &EvidenceKeyRegistry,
    stored: &StoredContinuityRoster,
) -> Result<CanonicalContinuityRosterWire, EvidencePersistenceError> {
    let wire: CanonicalContinuityRosterWire = serde_json::from_slice(&stored.roster.roster_bytes)
        .map_err(|error| {
        corrupt(format!(
            "stored continuity roster does not deserialize: {error}"
        ))
    })?;
    if wire.schema_version != CANONICAL_CONTINUITY_ROSTER_SCHEMA {
        return Err(corrupt(format!(
            "stored continuity roster binds schema {}",
            wire.schema_version
        )));
    }
    let content_bytes = serde_json::to_vec(&wire.content).map_err(serialization_error)?;
    if sha256_hex(&content_bytes) != wire.content_digest {
        return Err(corrupt(
            "stored continuity roster content digest does not bind its content".to_owned(),
        ));
    }
    // C-E: re-authenticate under the tenant's governor key. The signature was stored with the
    // bytes exactly so an opener holding the verifying key need not trust the row.
    keys.verify_governor_signature(
        &wire.content.tenant_id,
        &content_bytes,
        &stored.roster.signature_hex,
        &wire.signature_sha256,
    )
    .map_err(|error| {
        corrupt(format!(
            "stored continuity roster fails governor re-authentication: {error}"
        ))
    })?;
    // Ray4: re-run the duplicate-handle scan; a stored roster that repeats a handle is corrupt.
    let mut seen = BTreeSet::new();
    for entry in &wire.content.entries {
        if !seen.insert(entry.membership_handle.clone()) {
            return Err(corrupt(
                "stored continuity roster repeats a membership handle".to_owned(),
            ));
        }
    }
    Ok(wire)
}

/// Publish one tenant's canonical continuity roster. Governor-signed, forward-only, and
/// whole-replacing under a compare-and-set revision fence: the roster version must strictly
/// advance past the stored one, the content digest must bind the exact canonical content, the
/// governor signature is authenticated before any per-entry scan, and every membership handle
/// must appear once. The write is fenced against the revision read here, so a concurrent
/// publisher cannot silently discard this one.
pub async fn publish_continuity_roster<S: EvidenceV2Store>(
    store: &S,
    keys: &EvidenceKeyRegistry,
    wire: CanonicalContinuityRosterWire,
    signature_hex: &str,
) -> Result<(), EvidencePersistenceError> {
    if wire.schema_version != CANONICAL_CONTINUITY_ROSTER_SCHEMA {
        return Err(EvidencePersistenceError::Contract(
            EvidenceContractError::UnknownSchema {
                artifact: "canonical-continuity-roster",
            },
        ));
    }
    if wire.content.entries.len() > MAX_CONTINUITY_ENTRIES {
        return Err(EvidencePersistenceError::CollectionBound {
            artifact: "canonical-continuity-roster",
            field: "entries",
        });
    }
    require_digest(&wire.signature_sha256)?;
    require_digest(&wire.content_digest)?;
    let content_bytes = serde_json::to_vec(&wire.content).map_err(serialization_error)?;
    if sha256_hex(&content_bytes) != wire.content_digest {
        return Err(EvidencePersistenceError::Contract(
            EvidenceContractError::ContentDigestMismatch,
        ));
    }
    // Ray3: authenticate the governor signature immediately after the schema and digest-format
    // checks, before any per-entry scan. An unauthenticated roster is refused without spending
    // work iterating entries an attacker may have chosen.
    keys.verify_governor_signature(
        &wire.content.tenant_id,
        &content_bytes,
        signature_hex,
        &wire.signature_sha256,
    )?;
    // The per-entry duplicate-handle scan runs only once the signature authenticates the whole.
    let mut seen = BTreeSet::new();
    for entry in &wire.content.entries {
        if !seen.insert(entry.membership_handle.clone()) {
            return Err(EvidencePersistenceError::RosterHandleDuplicate);
        }
    }
    // W-E: read the stored revision for the compare-and-set fence, and validate the stored
    // roster through the same governance-internal opener the rest of the crate uses. Forward-only
    // against the stored version; a stored roster that no longer validates refuses the advance
    // rather than being replaced over unreadable state.
    let stored = store
        .get_continuity_roster(wire.content.tenant_id.as_str())
        .await?;
    let expected = stored.as_ref().map(|row| row.revision);
    if let Some(row) = &stored {
        let current = decode_and_verify_stored_roster(keys, row)?;
        if wire.content.roster_version <= current.content.roster_version {
            return Err(EvidencePersistenceError::RosterVersionRefused);
        }
    }
    let roster_bytes = serde_json::to_vec(&wire).map_err(serialization_error)?;
    store
        .put_continuity_roster(
            wire.content.tenant_id.as_str(),
            &SealedContinuityRoster {
                roster_bytes,
                signature_hex: signature_hex.to_owned(),
            },
            expected,
        )
        .await?;
    Ok(())
}

/// Bind a stored continuity roster to the latest journaled `ContinuityRosterReplaced`
/// `roster_sha256` (R5 C5), catching stale, rolled-back, or unjournaled roster rows.
pub(crate) fn verify_continuity_roster_freshness(
    stored: Option<&StoredContinuityRoster>,
    latest_journaled_sha256: Option<&str>,
) -> Result<(), EvidencePersistenceError> {
    match (stored, latest_journaled_sha256) {
        (None, None) => Ok(()),
        (None, Some(expected)) => Err(corrupt(format!(
            "journal records continuity roster {expected} with no stored row"
        ))),
        (Some(_), None) => Err(corrupt(
            "stored continuity roster has no journal event".to_owned(),
        )),
        (Some(row), Some(expected)) => {
            let actual = bytes_sha256(&row.roster.roster_bytes);
            if actual != expected {
                return Err(corrupt(format!(
                    "stored continuity roster digest {actual} disagrees with latest journaled \
                     roster_sha256 {expected}"
                )));
            }
            Ok(())
        }
    }
}

/// Read one tenant's sealed canonical continuity roster and verify its freshness against a
/// caller-supplied journal witness `latest_journaled_sha256`, re-authenticating its governor
/// signature and re-checking its schema, content digest, and handle uniqueness.
pub(crate) async fn open_continuity_roster_with_witness<S: EvidenceV2Store>(
    store: &S,
    keys: &EvidenceKeyRegistry,
    tenant_id: &TenantId,
    latest_journaled_sha256: Option<&str>,
) -> Result<Option<CanonicalContinuityRosterWire>, EvidencePersistenceError> {
    let stored = store.get_continuity_roster(tenant_id.as_str()).await?;
    verify_continuity_roster_freshness(stored.as_ref(), latest_journaled_sha256)?;
    let Some(stored) = stored else {
        return Ok(None);
    };
    Ok(Some(decode_and_verify_stored_roster(keys, &stored)?))
}

/// Read one tenant's sealed canonical continuity roster, binding its freshness to the latest
/// journaled `roster_sha256` (R5 C5), re-authenticating its governor signature and re-checking
/// its schema, content digest, and handle uniqueness. Returns `None` when the tenant has no
/// roster. Governance-internal: the roster discloses the full handle partition, so it is not a
/// public surface — callers outside this crate answer through the counts-only
/// [`shared_control_budget`] instead.
pub(crate) async fn open_continuity_roster<S: EvidenceV2Store>(
    store: &S,
    keys: &EvidenceKeyRegistry,
    tenant_id: &TenantId,
) -> Result<Option<CanonicalContinuityRosterWire>, EvidencePersistenceError> {
    let witnesses = read_journal_witnesses(store, tenant_id).await?;
    open_continuity_roster_with_witness(
        store,
        keys,
        tenant_id,
        witnesses.latest_roster_sha256.as_deref(),
    )
    .await
}

/// Answer only *how many* distinct influence budgets a set of handles occupies. Any handle that
/// is unknown to the roster, or whose continuity is contested or insufficient, makes the whole
/// answer unavailable — a fail-closed refusal that never becomes adverse evidence.
///
/// W-I: a counts-only answer is still a bisection oracle if an arbitrary subset may be queried,
/// and the roster it reads discloses the full partition. So the requestor must be the restricted
/// safety process, and the query must name the roster's ENTIRE handle set — a strict subset is
/// refused, which is what stops pairwise probing from narrowing the partition one query at a
/// time.
pub fn shared_control_budget(
    requestor: &InspectionRequestor,
    roster: &CanonicalContinuityRosterWire,
    handles: &[MembershipHandle],
) -> Result<ControlBudgetView, EvidencePersistenceError> {
    if *requestor != InspectionRequestor::RestrictedSafetyProcess {
        return Err(EvidencePersistenceError::InspectionRefused);
    }
    if handles.is_empty() {
        return Err(EvidencePersistenceError::CollectionBound {
            artifact: "canonical-continuity-roster",
            field: "handles",
        });
    }
    // Require the full candidate handle set: the query must name every handle the roster holds,
    // exactly once as a set. A subset (or a set with a handle the roster does not hold) is
    // refused rather than answered, so no partial query leaks a partial partition.
    let roster_handles: BTreeSet<&MembershipHandle> = roster
        .content
        .entries
        .iter()
        .map(|entry| &entry.membership_handle)
        .collect();
    let requested: BTreeSet<&MembershipHandle> = handles.iter().collect();
    if requested != roster_handles {
        return Err(EvidencePersistenceError::ContinuityUnavailable);
    }
    let index: BTreeMap<&MembershipHandle, &ContinuityEntry> = roster
        .content
        .entries
        .iter()
        .map(|entry| (&entry.membership_handle, entry))
        .collect();
    let mut groups: BTreeSet<&ControlGroupId> = BTreeSet::new();
    for handle in handles {
        let entry = index
            .get(handle)
            .ok_or(EvidencePersistenceError::ContinuityUnavailable)?;
        if entry.disposition != ContinuityDisposition::Established {
            return Err(EvidencePersistenceError::ContinuityUnavailable);
        }
        groups.insert(&entry.control_group_id);
    }
    Ok(ControlBudgetView {
        distinct_influence_budgets: groups.len(),
    })
}

/// Resolve one handle's internal control group for crate-owned derivation only. Unlike
/// [`shared_control_budget`], this is not a consumer-visible counts oracle: it is crate-private and
/// its control-group identity must remain inside an in-memory derivation. Unknown, contested, or
/// insufficient continuity remains unavailable.
pub(crate) fn derivation_control_group_id<'a>(
    roster: &'a CanonicalContinuityRosterWire,
    handle: &MembershipHandle,
) -> Result<&'a ControlGroupId, EvidencePersistenceError> {
    let entry = roster
        .content
        .entries
        .iter()
        .find(|entry| &entry.membership_handle == handle)
        .ok_or(EvidencePersistenceError::ContinuityUnavailable)?;
    if entry.disposition != ContinuityDisposition::Established {
        return Err(EvidencePersistenceError::ContinuityUnavailable);
    }
    Ok(&entry.control_group_id)
}

// --------------------------------------------------------------------------
// Inspection authorization and protected-content verification
// --------------------------------------------------------------------------

/// Who is asking to inspect one evidence record. Canonical person identifiers are never
/// involved: a record actor is an application plus the membership handle that produced it, an
/// application consumer is an application plus a registered purpose.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InspectionRequestor {
    RecordActor {
        application_id: ApplicationId,
        handle: MembershipHandle,
    },
    ApplicationConsumer {
        application_id: ApplicationId,
        purpose: RegisteredPurposeId,
    },
    RestrictedSafetyProcess,
}

/// Enforce the Phase 1 visibility default as a fail-closed inspection matrix. Every branch
/// defaults to refusal; only the exact requestor a visibility scope names is admitted. Raw
/// consumer content is never carried here — this only decides whether inspection may proceed.
/// Crate-internal: the durable entry point is
/// [`DurableEvidenceLedger::authorize_inspection`], which enforces this matrix against the
/// record's STORED authority declaration rather than a caller-supplied one.
pub(crate) fn authorize_inspection(
    requestor: &InspectionRequestor,
    envelope: &EvidenceEnvelope,
    authority: &RecordAuthorityDeclaration,
) -> Result<(), EvidencePersistenceError> {
    let same_application = |application_id: &ApplicationId| {
        application_id.as_str() == envelope.application_id.as_str()
    };
    match envelope.visibility {
        VisibilityDefault::Personal => match requestor {
            InspectionRequestor::RecordActor {
                application_id,
                handle,
            } if same_application(application_id) && *handle == envelope.actor_handle => Ok(()),
            _ => Err(EvidencePersistenceError::InspectionRefused),
        },
        VisibilityDefault::ApplicationLocal => match requestor {
            InspectionRequestor::RecordActor { application_id, .. }
                if same_application(application_id) =>
            {
                Ok(())
            }
            InspectionRequestor::ApplicationConsumer { application_id, .. }
                if same_application(application_id) =>
            {
                Ok(())
            }
            _ => Err(EvidencePersistenceError::InspectionRefused),
        },
        VisibilityDefault::PurposeBoundRecipient => match requestor {
            InspectionRequestor::RecordActor { application_id, .. }
                if same_application(application_id) =>
            {
                Ok(())
            }
            InspectionRequestor::ApplicationConsumer {
                application_id,
                purpose,
            } if same_application(application_id)
                && authority.purposes.contains(purpose)
                && !authority.conflicts.contains(purpose) =>
            {
                Ok(())
            }
            _ => Err(EvidencePersistenceError::InspectionRefused),
        },
        VisibilityDefault::RestrictedSafety => match requestor {
            InspectionRequestor::RestrictedSafetyProcess => Ok(()),
            _ => Err(EvidencePersistenceError::InspectionRefused),
        },
    }
}

/// Grant protected-reference access only to bytes that re-derive the declared digest. The raw
/// content stays external; this proves a presented blob is the referenced content without ever
/// storing or returning it. A mismatch is refused, never repaired.
pub fn verify_protected_content(
    reference: &ProtectedContentReference,
    presented: &[u8],
) -> Result<(), EvidencePersistenceError> {
    require_digest(&reference.content_sha256)?;
    if sha256_hex(presented) != reference.content_sha256 {
        return Err(EvidencePersistenceError::ProtectedContentMismatch);
    }
    Ok(())
}
