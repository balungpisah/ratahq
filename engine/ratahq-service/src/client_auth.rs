//! Strict confidential-workload client authentication and opaque access-token authority.
//!
//! This is deliberately not a general JWT or OAuth implementation. It accepts one fail-closed
//! `private_key_jwt` profile (`EdDSA`, a registered `kid`, scalar audience, and a fixed claim
//! vocabulary), and it issues only subjectless workload access tokens. Authorization remains a
//! separate call which consumes an externally established workload grant; this module never
//! computes trust, roles, membership, or policy.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, VerifyingKey};
use ratahq_store::{
    ContributionChainHead, ContributionProjectionFields, ContributionRecordKind,
    ContributionRecordWrite, check_contribution_record, contribution_chain_genesis_sha256,
    contribution_chain_step_sha256, contribution_record_sha256,
};
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};

pub const CLIENT_ASSERTION_TYPE: &str = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";
pub const MIN_IDEMPOTENCY_KEY_BYTES: usize = 22;
pub const MAX_IDEMPOTENCY_KEY_BYTES: usize = 128;
const MAX_ASSERTION_LIFETIME_SECONDS: u64 = 300;
/// Future-`iat` leeway absorbing a client clock running slightly ahead of the service
/// clock. `exp` stays strict and the lifetime is still bounded in both directions.
const MAX_ASSERTION_IAT_FUTURE_SKEW_SECONDS: u64 = 30;
const MAX_TOKEN_LIFETIME_SECONDS: u64 = 600;
const MAX_ASSERTION_BYTES: usize = 8 * 1024;
pub const MAX_CONSUMER_IDENTIFIER_BYTES: usize = 128;
const MAX_SCOPES: usize = 32;
const MAX_IDEMPOTENCY_AGE_SECONDS: u64 = 7 * 24 * 60 * 60;
const MAX_IDEMPOTENCY_FUTURE_SKEW_SECONDS: u64 = 5 * 60;
const MAX_REPLAY_HORIZON_SECONDS: u64 =
    MAX_IDEMPOTENCY_AGE_SECONDS + MAX_IDEMPOTENCY_FUTURE_SKEW_SECONDS;
const MAX_RETAINED_ASSERTIONS: usize = 10_000;
const MAX_RETAINED_TOKENS: usize = 10_000;
/// Pending self-service registration requests one authority may hold. Filing past this
/// refuses until the operator decides requests or they lapse.
pub(crate) const MAX_PENDING_REGISTRATION_REQUESTS: usize = 100;
/// Age at which an undecided registration request lapses. The public join path files under one
/// shared credential, so without a lapse anyone could hold the queue shut indefinitely; with it
/// a flood closes filing for at most this long after it stops. A lapsed request stops counting
/// toward the cap, is hidden from reads at the trusted `now`, and is removed deterministically
/// by the next filing or decision staged at that `now` (as expired tokens and replay entries
/// are). Its filing receipt stays in the operation ledger; the applicant may file again.
pub(crate) const PENDING_REGISTRATION_REQUEST_TTL_SECONDS: u64 = 7 * 24 * 60 * 60;
/// Decided requests retained for operator review. Older decisions prune on each new decision;
/// the operation ledger remains the audit trail for pruned rows.
pub(crate) const MAX_RETAINED_DECIDED_REGISTRATION_REQUESTS: usize = 200;
/// Application identifiers admitted in registration filings. The service derives credential,
/// client, workload, quota, evidence-epoch, policy-scope, authority-group and issuer names
/// from it, so headroom below the 128-byte identifier ceiling is structural, not cosmetic.
pub(crate) const MAX_REGISTRATION_APPLICATION_ID_BYTES: usize = 64;
pub(crate) const MAX_REGISTRATION_SUBJECTS: usize = 8;
pub(crate) const MAX_REGISTRATION_CONTACT_BYTES: usize = 256;
pub(crate) const MAX_REGISTRATION_REASON_BYTES: usize = 512;

/// Serialized `,"owner_presentation_grants":` member framing the capacity view omits:
/// separator, quoted member name, colon. The partition meter measures the map payload;
/// this constant charges its framing so the two budgets reproduce the seal exactly.
pub(crate) const OWNER_GRANT_MEMBER_BYTES: usize = b",\"owner_presentation_grants\":".len();

/// Serialized `,"owner_grant_consent_revisions":` member framing — the second trailing
/// map of the reserved grant partition.
pub(crate) const OWNER_GRANT_REVISION_MEMBER_BYTES: usize =
    b",\"owner_grant_consent_revisions\":".len();

/// Canonical opaque consumer idempotency-key profile shared by transport and service.
pub fn validate_idempotency_key(value: &str) -> Result<(), ClientAuthError> {
    if value.len() < MIN_IDEMPOTENCY_KEY_BYTES
        || value.len() > MAX_IDEMPOTENCY_KEY_BYTES
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    Ok(())
}

/// Canonical configured/workload identifier profile. Transport paths and schemas use this same
/// grammar so an identifier admitted at the edge cannot be refused only after authentication.
pub fn validate_consumer_identifier(value: &str) -> Result<(), ClientAuthError> {
    let bytes = value.as_bytes();
    if bytes.is_empty()
        || bytes.len() > MAX_CONSUMER_IDENTIFIER_BYTES
        || !bytes.first().is_some_and(u8::is_ascii_alphanumeric)
        || !bytes.last().is_some_and(u8::is_ascii_alphanumeric)
        || !bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(ClientAuthError::InvalidRegistration);
    }
    Ok(())
}

#[derive(Clone, Eq, PartialEq)]
pub struct ClientAssertionRequest<'a> {
    pub client_id: &'a str,
    pub client_assertion_type: &'a str,
    pub client_assertion: &'a str,
}

impl fmt::Debug for ClientAssertionRequest<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClientAssertionRequest")
            .field("client_id", &self.client_id)
            .field("client_assertion_type", &self.client_assertion_type)
            .field("client_assertion", &"[REDACTED]")
            .finish()
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegisteredWorkloadClient {
    pub client_id: String,
    pub token_endpoint_audience: String,
    pub key_id: String,
    pub verifying_key: [u8; 32],
    pub enabled: bool,
    pub client_epoch: u64,
    pub key_epoch: u64,
    pub workload_id: String,
    pub application_id: String,
    pub tenant_id: String,
    pub environment: String,
    /// Public custody reference bound by the tenant registry; never secret key material.
    pub credential_reference: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthenticatedClient {
    client_id: String,
    assertion_jti: String,
    client_epoch: u64,
    key_epoch: u64,
}

impl AuthenticatedClient {
    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    pub fn assertion_jti(&self) -> &str {
        &self.assertion_jti
    }
}

/// Authority established elsewhere. Supplying this value does not make it true: token issuance
/// compares every field with the registered client and records every epoch for later revalidation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorkloadGrant {
    pub client_id: String,
    pub workload_id: String,
    pub application_id: String,
    pub tenant_id: String,
    pub environment: String,
    pub audience: String,
    pub purpose: String,
    pub scopes: Vec<String>,
    pub mandate_epoch: u64,
    pub grant_epoch: u64,
    pub policy_root_epoch: u64,
    pub expires_at: u64,
}

/// One filed self-service registration request and, once decided, its decision. Pending
/// means no operator has ruled; a decision records who ruled, when, under which operation,
/// and — for approvals — the client that ruling created.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredRegistrationRequest {
    pub request_id: String,
    pub application_id: String,
    pub key_id: String,
    pub verifying_key: [u8; 32],
    pub contact: String,
    pub subjects: Vec<String>,
    pub filed_by_client_id: String,
    pub filed_at_unix_seconds: u64,
    pub decision: Option<StoredRegistrationDecision>,
}

impl StoredRegistrationRequest {
    /// True once an undecided request is `PENDING_REGISTRATION_REQUEST_TTL_SECONDS` old at the
    /// trusted `now`. Decided requests never lapse; they prune by retention count instead.
    pub(crate) fn lapsed_at(&self, now: u64) -> bool {
        self.decision.is_none()
            && now
                >= self
                    .filed_at_unix_seconds
                    .saturating_add(PENDING_REGISTRATION_REQUEST_TTL_SECONDS)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredRegistrationDecision {
    pub approved: bool,
    pub decided_by_client_id: String,
    pub decided_at_unix_seconds: u64,
    pub operation_id: String,
    pub reason: Option<String>,
    pub approved_client_id: Option<String>,
    pub approved_workload_id: Option<String>,
    pub tenant_id: Option<String>,
}

/// The identity epochs a grant was registered against. Reads match only the exact
/// binding: any membership transition — suspend, reactivate, supersede, terminate —
/// advances `membership_epoch`, so a grant bound before the fence never satisfies a
/// read prepared after it. Both epochs are `>= 1` in live state.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredGrantIdentityBinding {
    pub membership_epoch: u64,
    pub binding_epoch: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredOwnerPresentationGrant {
    pub grant_id: String,
    pub tenant_id: String,
    pub application_id: String,
    pub subject: String,
    pub purpose: crate::consumer::ContributionPurpose,
    pub recipient: String,
    pub period_start: u64,
    pub period_end: u64,
    pub registered_at_unix_seconds: u64,
    /// The identity fence this grant consented under. `None` decodes only from
    /// pre-version-11 snapshots: an unbound grant keeps its bytes — it stays
    /// withdrawable and supersedable — but satisfies no read because restore never
    /// invents epoch authority for it.
    #[serde(default)]
    pub identity: Option<StoredGrantIdentityBinding>,
}

/// Borrowed parameters of one owner-presentation-grant match: the tenant, application and
/// grant id segments of the lookup key plus the subject, purpose, recipient, period and
/// current membership epochs a caller asks the grant to cover. `period` is `(start, end)`
/// in unix seconds and matches only when the stored grant's period *contains* it — a
/// widened read is refused, never silently clipped.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OwnerPresentationGrantQuery<'a> {
    pub(crate) tenant_id: &'a str,
    pub(crate) application_id: &'a str,
    pub(crate) subject: &'a str,
    pub(crate) grant_id: &'a str,
    pub(crate) purpose: crate::consumer::ContributionPurpose,
    pub(crate) recipient: &'a str,
    pub(crate) period: (u64, u64),
    /// Live `membership_epoch`/`binding_epoch` of the membership the subject handle
    /// resolves to at call time. A grant whose stored binding differs — or has none —
    /// does not match.
    pub(crate) membership_epoch: u64,
    pub(crate) binding_epoch: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CurrentAuthority<'a> {
    pub registration: &'a RegisteredWorkloadClient,
    pub mandate_epoch: u64,
    pub grant_epoch: u64,
    pub policy_root_epoch: u64,
    pub grant_enabled: bool,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub struct TokenEntropy([u8; 32]);

impl fmt::Debug for TokenEntropy {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TokenEntropy([REDACTED])")
    }
}

impl TokenEntropy {
    /// The caller must fill this with 256 bits from the process CSPRNG. Keeping entropy injection
    /// explicit avoids hiding a weak fallback inside the authority.
    pub fn from_csprng(bytes: [u8; 32]) -> Result<Self, ClientAuthError> {
        if bytes == [0; 32] {
            return Err(ClientAuthError::InvalidEntropy);
        }
        Ok(Self(bytes))
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct TokenOutcome {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_at: u64,
    pub scope: Vec<String>,
}

impl fmt::Debug for TokenOutcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TokenOutcome")
            .field("access_token", &"[REDACTED]")
            .field("token_type", &self.token_type)
            .field("expires_at", &self.expires_at)
            .field("scope", &self.scope)
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorizedWorkload {
    pub client_id: String,
    pub workload_id: String,
    pub application_id: String,
    pub tenant_id: String,
    pub environment: String,
    pub audience: String,
    pub purpose: String,
    pub scope: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClientAuthState {
    version: u8,
    retention_policy: Option<RetentionPolicy>,
    clock_high_water_unix_seconds: u64,
    registrations: BTreeMap<String, RegisteredWorkloadClient>,
    grants: BTreeMap<String, WorkloadGrant>,
    #[serde(with = "crate::sealed_bytes::byte_map")]
    application_authority: BTreeMap<String, Vec<u8>>,
    #[serde(with = "crate::sealed_bytes::byte_map")]
    onboarding_packages: BTreeMap<String, Vec<u8>>,
    eligible_clients: BTreeSet<String>,
    /// Constant-size witness over append-only contribution rows stored with each revision.
    contribution_chain: ContributionChain,
    consumed_onboarding_packages: BTreeSet<String>,
    replay: BTreeMap<String, ReplayRecord>,
    tokens: BTreeMap<String, TokenRecord>,
    /// Self-service registration queue. Defaulted so revision-8 snapshots — sealed before any
    /// filing endpoint existed, hence empty by construction — restore into an empty queue.
    #[serde(default)]
    registration_requests: BTreeMap<String, StoredRegistrationRequest>,
    /// Clients created by registration approval. Unlike queue rows this set never prunes: it
    /// tells restore which non-package registrations are legitimate authority.
    #[serde(default)]
    registration_approved_clients: BTreeSet<String>,
    /// Standalone owner presentation grants authorizing passport projection reads even before
    /// a matching claim is submitted.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    owner_presentation_grants: BTreeMap<String, StoredOwnerPresentationGrant>,
    /// Bounded per-membership monotonic consent revisions, keyed
    /// `{tenant}\u{1f}{application}\u{1f}{subject-handle}`. Every effective grant mutation
    /// — including the first — advances the membership's revision, so a stale create or
    /// lifecycle request cannot revive consent after withdrawal, supersession, or
    /// reclamation. Entries persist after their grants are withdrawn and are reclaimed
    /// only with the membership itself. Serialized as the last member so the capacity
    /// view still omits exactly the reserved partition.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    owner_grant_consent_revisions: BTreeMap<String, u64>,
}

impl Default for ClientAuthState {
    fn default() -> Self {
        Self {
            version: 11,
            retention_policy: Some(RetentionPolicy {
                idempotency_max_age_seconds: MAX_IDEMPOTENCY_AGE_SECONDS,
                idempotency_max_future_skew_seconds: MAX_IDEMPOTENCY_FUTURE_SKEW_SECONDS,
                replay_horizon_seconds: MAX_REPLAY_HORIZON_SECONDS,
                max_assertion_replays: MAX_RETAINED_ASSERTIONS,
                max_tokens: MAX_RETAINED_TOKENS,
            }),
            clock_high_water_unix_seconds: 0,
            registrations: BTreeMap::new(),
            grants: BTreeMap::new(),
            application_authority: BTreeMap::new(),
            onboarding_packages: BTreeMap::new(),
            eligible_clients: BTreeSet::new(),
            contribution_chain: ContributionChain::default(),
            consumed_onboarding_packages: BTreeSet::new(),
            replay: BTreeMap::new(),
            tokens: BTreeMap::new(),
            registration_requests: BTreeMap::new(),
            registration_approved_clients: BTreeSet::new(),
            owner_presentation_grants: BTreeMap::new(),
            owner_grant_consent_revisions: BTreeMap::new(),
        }
    }
}

/// Borrowed serialization of the sealed authority without its owner-grant partition.
///
/// Capacity accounting charges the reserved grant partition separately: this view mirrors
/// `ClientAuthState` minus `owner_presentation_grants` so ordinary authority bytes are
/// measured against the caller's limit while [`ClientAuthAuthority::owner_grant_partition_bytes`]
/// measures the partition against its own reserve. With an empty grant map the view serializes
/// byte-identically to the state, because the grant field is the last serialized member and is
/// skipped when empty; with grants it is exactly the sealed bytes minus that trailing field.
#[derive(Serialize)]
struct ClientAuthStateView<'a> {
    version: u8,
    retention_policy: &'a Option<RetentionPolicy>,
    clock_high_water_unix_seconds: u64,
    registrations: &'a BTreeMap<String, RegisteredWorkloadClient>,
    grants: &'a BTreeMap<String, WorkloadGrant>,
    #[serde(serialize_with = "sealed_byte_map_ref")]
    application_authority: &'a BTreeMap<String, Vec<u8>>,
    #[serde(serialize_with = "sealed_byte_map_ref")]
    onboarding_packages: &'a BTreeMap<String, Vec<u8>>,
    eligible_clients: &'a BTreeSet<String>,
    contribution_chain: &'a ContributionChain,
    consumed_onboarding_packages: &'a BTreeSet<String>,
    replay: &'a BTreeMap<String, ReplayRecord>,
    tokens: &'a BTreeMap<String, TokenRecord>,
    registration_requests: &'a BTreeMap<String, StoredRegistrationRequest>,
    registration_approved_clients: &'a BTreeSet<String>,
}

fn sealed_byte_map_ref<S: serde::Serializer>(
    value: &&BTreeMap<String, Vec<u8>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    crate::sealed_bytes::byte_map::serialize(value, serializer)
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContributionChain {
    length: u64,
    head_sha256: String,
}

impl Default for ContributionChain {
    fn default() -> Self {
        Self {
            length: 0,
            head_sha256: contribution_chain_genesis_sha256(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplayRecord {
    client_id: String,
    expires_at: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TokenRecord {
    client_id: String,
    workload_id: String,
    application_id: String,
    tenant_id: String,
    environment: String,
    audience: String,
    purpose: String,
    scopes: Vec<String>,
    client_epoch: u64,
    key_epoch: u64,
    mandate_epoch: u64,
    grant_epoch: u64,
    policy_root_epoch: u64,
    expires_at: u64,
    revoked: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LifecycleExpectation {
    pub client_id: String,
    pub tenant_id: String,
    pub expected_client_epoch: u64,
    pub expected_key_epoch: u64,
    pub expected_grant_epoch: u64,
}

/// Service-owned token/assertion capacities and durable operation replay windows.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RetentionPolicy {
    pub idempotency_max_age_seconds: u64,
    pub idempotency_max_future_skew_seconds: u64,
    pub replay_horizon_seconds: u64,
    pub max_assertion_replays: usize,
    pub max_tokens: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClientAuthAuthority {
    state: ClientAuthState,
    pending_records: Vec<ContributionRecordWrite>,
    /// Derived byte ledger for the reserved owner-grant partition: map values are the
    /// canonical-seal entry bytes of one `(tenant, application)` scope / tenant summed
    /// over grant and consent-revision entries, `owner_grant_total_bytes` their overall
    /// total, and `owner_grant_revision_bytes` the revision-only slice the partition
    /// formula subtracts to recover the grant map's byte sum. Exact against the
    /// serialized members; maintained incrementally on mutation and rebuilt by restore
    /// validation, never persisted.
    owner_grant_scope_bytes: BTreeMap<String, usize>,
    owner_grant_tenant_bytes: BTreeMap<String, usize>,
    owner_grant_total_bytes: usize,
    owner_grant_revision_bytes: usize,
}

impl ClientAuthAuthority {
    pub(crate) fn stage_contribution_record(
        &mut self,
        kind: ContributionRecordKind,
        record_key: String,
        scope_key: String,
        record_bytes: Vec<u8>,
        projection: Option<ContributionProjectionFields>,
    ) -> Result<(), ClientAuthError> {
        let record = ContributionRecordWrite {
            kind,
            record_key,
            scope_key,
            record_bytes,
            projection,
        };
        check_contribution_record(&record).map_err(|_| ClientAuthError::InvalidOperation)?;
        let length = self
            .state
            .contribution_chain
            .length
            .checked_add(1)
            .ok_or(ClientAuthError::InvalidOperation)?;
        let head_sha256 = contribution_chain_step_sha256(
            &self.state.contribution_chain.head_sha256,
            kind,
            &record.record_key,
            &contribution_record_sha256(&record.record_bytes),
        );
        self.pending_records.push(record);
        self.state.contribution_chain = ContributionChain {
            length,
            head_sha256,
        };
        Ok(())
    }

    pub(crate) fn contribution_record_count(&self) -> u64 {
        self.state.contribution_chain.length
    }

    pub(crate) fn take_pending(&mut self) -> Vec<ContributionRecordWrite> {
        std::mem::take(&mut self.pending_records)
    }

    pub(crate) fn discard_pending(&mut self) {
        self.pending_records.clear();
    }

    pub(crate) fn verify_contribution_chain_head(
        &self,
        head: Option<&ContributionChainHead>,
    ) -> Result<(), ClientAuthError> {
        let matches = match head {
            None => self.state.contribution_chain.length == 0,
            Some(head) => {
                head.sequence == self.state.contribution_chain.length
                    && head.chain_sha256 == self.state.contribution_chain.head_sha256
            }
        };
        if !matches {
            return Err(ClientAuthError::InvalidOperation);
        }
        Ok(())
    }

    pub(crate) fn validate_registration_grant(
        registration: &RegisteredWorkloadClient,
        grant: &WorkloadGrant,
    ) -> Result<(), ClientAuthError> {
        validate_registration(registration)?;
        validate_grant_pair(grant, registration)
    }
    pub fn new() -> Self {
        Self {
            state: ClientAuthState::default(),
            pending_records: Vec::new(),
            owner_grant_scope_bytes: BTreeMap::new(),
            owner_grant_tenant_bytes: BTreeMap::new(),
            owner_grant_total_bytes: 0,
            owner_grant_revision_bytes: 0,
        }
    }

    /// Restore sealed authority only when the store's current contribution head matches it.
    pub fn restore_with_chain_head(
        state: ClientAuthState,
        head: Option<ContributionChainHead>,
    ) -> Result<Self, ClientAuthError> {
        let authority = Self::restore(state)?;
        authority.verify_contribution_chain_head(head.as_ref())?;
        Ok(authority)
    }

    pub(crate) fn restore(mut state: ClientAuthState) -> Result<Self, ClientAuthError> {
        if state.version == 8 {
            // Revision 8 predates the registration queue and owner presentation grants:
            // content in either under that version is a state no live transition can
            // produce.
            if !state.registration_requests.is_empty()
                || !state.registration_approved_clients.is_empty()
                || !state.owner_presentation_grants.is_empty()
                || !state.owner_grant_consent_revisions.is_empty()
            {
                return Err(ClientAuthError::UnsupportedStateVersion);
            }
            state.version = 9;
        }
        if state.version == 9 {
            // Revision 9 keyed owner presentation grants by tenant and grant id only, which
            // let one application satisfy or squat another's grant. Keys gain the
            // application segment exactly once, under validation; a collision means the
            // stored map was already corrupt, so restore refuses rather than guess.
            let mut migrated = BTreeMap::new();
            for (key, grant) in std::mem::take(&mut state.owner_presentation_grants) {
                if key != format!("{}\u{1f}{}", grant.tenant_id, grant.grant_id)
                    || migrated.insert(owner_grant_key(&grant), grant).is_some()
                {
                    return Err(ClientAuthError::UnsupportedStateVersion);
                }
            }
            state.owner_presentation_grants = migrated;
            state.version = 10;
        }
        if state.version == 10 {
            // Revision 10 lacks only the grant identity binding and consent-revision
            // ledger. Both arrive via serde defaults: every stored grant decodes
            // `identity: None` (unbound — readable by nothing, withdrawable and
            // supersedable) and the revision map starts empty, meaning every legacy
            // membership's current revision is 0.
            state.version = 11;
        }
        if state.version != 11 {
            return Err(ClientAuthError::UnsupportedStateVersion);
        }
        let ledger = validate_restored_state(&state)?;
        Ok(Self {
            state,
            owner_grant_scope_bytes: ledger.scope_bytes,
            owner_grant_tenant_bytes: ledger.tenant_bytes,
            owner_grant_total_bytes: ledger.total_bytes,
            owner_grant_revision_bytes: ledger.revision_bytes,
            ..Self::new()
        })
    }

    /// The reserved grant partition's payload — both trailing map members — written to
    /// the partition budget only; an absent partition writes nothing. The caller charges
    /// the member framings the view omits on top via [`Self::owner_grant_partition_bytes`];
    /// the two budgets together then reproduce the full seal's byte count exactly.
    /// Serializing the two maps back to back measures exactly their payloads: no framing
    /// bytes are emitted between them because the framing model lives in the member-byte
    /// constants, and [`ClientAuthStateView`] already omits both members.
    pub(crate) fn write_snapshot_grant_partition(
        &self,
        mut writer: impl std::io::Write,
    ) -> serde_json::Result<()> {
        if self.state.owner_presentation_grants.is_empty()
            && self.state.owner_grant_consent_revisions.is_empty()
        {
            return Ok(());
        }
        serde_json::to_writer(&mut writer, &self.state.owner_presentation_grants)?;
        serde_json::to_writer(&mut writer, &self.state.owner_grant_consent_revisions)
    }

    /// Bytes charged against the reserved grant partition: `None` when neither map
    /// retains entries, so an empty partition costs nothing on either budget. Exact:
    /// each present member costs its `,…:` framing plus the map's braces and one `,`
    /// separator per entry — `OWNER_GRANT_MEMBER_BYTES + 1 + Σ grants + n` and
    /// `OWNER_GRANT_REVISION_MEMBER_BYTES + 1 + Σ revisions + m` count the serialized
    /// members to the byte.
    pub(crate) fn owner_grant_partition_bytes(&self) -> Option<usize> {
        OwnerGrantLedger::partition_bytes(
            self.owner_grant_total_bytes - self.owner_grant_revision_bytes,
            self.owner_grant_revision_bytes,
            self.state.owner_presentation_grants.len(),
            self.state.owner_grant_consent_revisions.len(),
        )
    }

    /// The canonical seal. Grants stay serialized inside this state so the sealed wire
    /// format is unchanged; the reserved-partition capacity accounting lives in
    /// [`Self::write_snapshot_view`] + [`Self::write_snapshot_grant_partition`].
    pub(crate) fn write_snapshot(&self, writer: impl std::io::Write) -> serde_json::Result<()> {
        serde_json::to_writer(writer, &self.state)
    }

    /// Ordinary authority bytes: the canonical seal minus its trailing
    /// `owner_presentation_grants` member, charged against the caller's snapshot limit.
    /// Byte-identical to the full seal when no grants are retained.
    pub(crate) fn write_snapshot_view(
        &self,
        writer: impl std::io::Write,
    ) -> serde_json::Result<()> {
        serde_json::to_writer(writer, &self.view())
    }

    fn view(&self) -> ClientAuthStateView<'_> {
        let state = &self.state;
        ClientAuthStateView {
            version: state.version,
            retention_policy: &state.retention_policy,
            clock_high_water_unix_seconds: state.clock_high_water_unix_seconds,
            registrations: &state.registrations,
            grants: &state.grants,
            application_authority: &state.application_authority,
            onboarding_packages: &state.onboarding_packages,
            eligible_clients: &state.eligible_clients,
            contribution_chain: &state.contribution_chain,
            consumed_onboarding_packages: &state.consumed_onboarding_packages,
            replay: &state.replay,
            tokens: &state.tokens,
            registration_requests: &state.registration_requests,
            registration_approved_clients: &state.registration_approved_clients,
        }
    }

    pub fn snapshot(&self) -> ClientAuthState {
        self.state.clone()
    }

    /// Install one service-approved registration and grant. Neither value may be selected by
    /// an authentication or consumer request; the owning service calls this only after its
    /// management authorization and coordinate checks have succeeded.
    pub(crate) fn register(
        &mut self,
        registration: RegisteredWorkloadClient,
        grant: WorkloadGrant,
    ) -> Result<(), ClientAuthError> {
        validate_registration(&registration)?;
        validate_grant_pair(&grant, &registration)?;
        if let (Some(existing_registration), Some(existing_grant)) = (
            self.state.registrations.get(&registration.client_id),
            self.state.grants.get(&registration.client_id),
        ) {
            return if existing_registration == &registration && existing_grant == &grant {
                Ok(())
            } else {
                Err(ClientAuthError::RegistrationConflict)
            };
        }
        // Contribution records are namespaced by (tenant, application): a second client on
        // an occupied pair would share one ledger's claim-identifier space, so the pair may
        // be held by exactly one registered client, enabled or not.
        if self.state.registrations.values().any(|existing| {
            existing.tenant_id == registration.tenant_id
                && existing.application_id == registration.application_id
        }) {
            return Err(ClientAuthError::RegistrationConflict);
        }
        self.state
            .grants
            .insert(registration.client_id.clone(), grant);
        self.state
            .registrations
            .insert(registration.client_id.clone(), registration);
        Ok(())
    }

    /// True when any registered client already holds the application identifier, in any tenant.
    pub(crate) fn application_registered(&self, application_id: &str) -> bool {
        self.state
            .registrations
            .values()
            .any(|registration| registration.application_id == application_id)
    }

    pub(crate) fn registration_request(
        &self,
        request_id: &str,
    ) -> Option<&StoredRegistrationRequest> {
        self.state.registration_requests.get(request_id)
    }

    pub(crate) fn registration_requests(&self) -> impl Iterator<Item = &StoredRegistrationRequest> {
        self.state.registration_requests.values()
    }

    pub(crate) fn pending_registration_request_count(&self) -> usize {
        self.state
            .registration_requests
            .values()
            .filter(|request| request.decision.is_none())
            .count()
    }

    pub(crate) fn pending_registration_request_for_application(
        &self,
        application_id: &str,
    ) -> bool {
        self.state
            .registration_requests
            .values()
            .any(|request| request.decision.is_none() && request.application_id == application_id)
    }

    pub(crate) fn eligible_client_count(&self) -> usize {
        self.state.eligible_clients.len()
    }

    pub(crate) fn replay_token_capacity(&self) -> Option<usize> {
        self.state
            .retention_policy
            .as_ref()
            .map(|policy| policy.max_assertion_replays.min(policy.max_tokens))
    }

    /// Remove undecided requests that have lapsed at the trusted `now`. Called inside staged
    /// filing and decision commands after `observe_service_time`, so the sealed result depends
    /// only on sealed state and the monotone service clock.
    pub(crate) fn prune_lapsed_registration_requests(&mut self, now: u64) {
        self.state
            .registration_requests
            .retain(|_, request| !request.lapsed_at(now));
    }

    /// File a new pending request. The caller guarantees a fresh request identifier; a repeat
    /// is a staged-command bug and refuses rather than overwriting the original filing.
    pub(crate) fn insert_registration_request(
        &mut self,
        request: StoredRegistrationRequest,
    ) -> Result<(), ClientAuthError> {
        if self
            .state
            .registration_requests
            .contains_key(&request.request_id)
        {
            return Err(ClientAuthError::InvalidOperation);
        }
        self.state
            .registration_requests
            .insert(request.request_id.clone(), request);
        Ok(())
    }

    /// Record the decision on a pending request. Existence and pending state were established
    /// by the caller under the same staged command; anything else refuses.
    pub(crate) fn decide_registration_request(
        &mut self,
        request_id: &str,
        decision: StoredRegistrationDecision,
    ) -> Result<(), ClientAuthError> {
        let Some(request) = self.state.registration_requests.get_mut(request_id) else {
            return Err(ClientAuthError::InvalidOperation);
        };
        if request.decision.is_some() {
            return Err(ClientAuthError::InvalidOperation);
        }
        request.decision = Some(decision);
        self.prune_decided_registration_requests();
        Ok(())
    }

    /// Admit an approval-created client to token and replay capacity. Called after its
    /// registration installs, under the same staged command.
    pub(crate) fn admit_registration_approved_client(&mut self, client_id: &str) {
        self.state.eligible_clients.insert(client_id.to_owned());
        self.state
            .registration_approved_clients
            .insert(client_id.to_owned());
    }

    /// Admit one owner-presented grant into its `(tenant, application)` scope. A grant id
    /// repeats freely across applications — the scope segments of the key make them
    /// independent registrations — while the same id re-presented inside one scope must
    /// bind identical meaning.
    ///
    /// The call is a compare-and-swap on the subject membership's consent ledger:
    /// `expected_consent_revision` must equal the membership's current revision (an
    /// absent ledger entry reads as 0). Every effective registration — including the
    /// first — advances the revision exactly once, so a replay of a withdrawn,
    /// superseded, or membership-reclaimed consent refuses with
    /// [`ClientAuthError::OwnerGrantStale`] rather than reviving it. An exact replay of
    /// the stored tuple *and* identity binding is consent-neutral by construction and
    /// returns the current revision without advancing it.
    ///
    /// New grants are byte-metered: the insert refuses, mutating nothing, when grant and
    /// revision entries together would push their scope past
    /// [`crate::snapshot_capacity::MAX_OWNER_GRANT_APPLICATION_BYTES`], their tenant past
    /// [`crate::snapshot_capacity::MAX_OWNER_GRANT_TENANT_BYTES`], or the sealed partition
    /// — member framing and entry separators included — past
    /// [`crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES`]. Retained grants are
    /// never evicted; capacity is refused at admission instead.
    ///
    /// Returns the consent revision after the operation — the only value the caller may
    /// next offer as `expected_consent_revision` for this membership.
    pub(crate) fn insert_owner_presentation_grant(
        &mut self,
        grant: StoredOwnerPresentationGrant,
        expected_consent_revision: u64,
    ) -> Result<u64, ClientAuthError> {
        if grant.identity.is_none() {
            // Live admission always binds the registering membership's epochs; `None`
            // exists only on pre-version-11 restores.
            return Err(ClientAuthError::InvalidGrant);
        }
        validate_restored_owner_grant(&grant)?;
        let key = owner_grant_key(&grant);
        if let Some(existing) = self.state.owner_presentation_grants.get(&key) {
            let identical = existing.subject == grant.subject
                && existing.application_id == grant.application_id
                && existing.purpose == grant.purpose
                && existing.recipient == grant.recipient
                && existing.period_start == grant.period_start
                && existing.period_end == grant.period_end;
            if identical && existing.identity == grant.identity {
                // Consent-neutral replay: the caller already holds this consent, so no
                // expected-revision check and no advance — just the current revision.
                return Ok(self.owner_grant_consent_revision(
                    &grant.tenant_id,
                    &grant.application_id,
                    &grant.subject,
                ));
            }
            // A tuple or re-binding change under the same grant id is a lifecycle term
            // change: the caller must supersede explicitly.
            return Err(ClientAuthError::InvalidGrant);
        }
        let entry_bytes = owner_grant_entry_bytes(&key, &grant)?;
        let next_revision = self.apply_owner_grant_delta(OwnerGrantDelta {
            tenant_id: &grant.tenant_id,
            application_id: &grant.application_id,
            subject: &grant.subject,
            expected_consent_revision,
            grant_entry_added: Some(entry_bytes),
            grant_entry_removed: 0,
        })?;
        self.state.owner_presentation_grants.insert(key, grant);
        Ok(next_revision)
    }

    /// Withdraw one stored grant and advance the subject membership's consent revision.
    /// Withdrawal is identity-free: it works on suspended, terminal-bound, or
    /// pre-version-11 unbound grants because revocation is never a term change.
    pub(crate) fn withdraw_owner_presentation_grant(
        &mut self,
        tenant_id: &str,
        application_id: &str,
        grant_id: &str,
        subject: &str,
        expected_consent_revision: u64,
    ) -> Result<u64, ClientAuthError> {
        let key = format!("{tenant_id}\u{1f}{application_id}\u{1f}{grant_id}");
        let grant = self
            .state
            .owner_presentation_grants
            .get(&key)
            .ok_or(ClientAuthError::InvalidGrant)?;
        if grant.subject != subject {
            return Err(ClientAuthError::InvalidGrant);
        }
        let entry_bytes = owner_grant_entry_bytes(&key, grant)?;
        let next_revision = self.apply_owner_grant_delta(OwnerGrantDelta {
            tenant_id,
            application_id,
            subject,
            expected_consent_revision,
            grant_entry_added: None,
            grant_entry_removed: entry_bytes,
        })?;
        self.state.owner_presentation_grants.remove(&key);
        Ok(next_revision)
    }

    /// Replace one stored grant's terms wholesale and rebind it to the caller-admitted
    /// membership epochs. The caller validates admission and supplies the binding; the
    /// consent revision still applies, so a supersede replayed from a stale witness
    /// refuses rather than resurrecting superseded terms.
    pub(crate) fn supersede_owner_presentation_grant(
        &mut self,
        grant: StoredOwnerPresentationGrant,
        expected_consent_revision: u64,
    ) -> Result<u64, ClientAuthError> {
        if grant.identity.is_none() {
            return Err(ClientAuthError::InvalidGrant);
        }
        validate_restored_owner_grant(&grant)?;
        let key = owner_grant_key(&grant);
        let existing = self
            .state
            .owner_presentation_grants
            .get(&key)
            .ok_or(ClientAuthError::InvalidGrant)?;
        if existing.subject != grant.subject {
            return Err(ClientAuthError::InvalidGrant);
        }
        let old_entry_bytes = owner_grant_entry_bytes(&key, existing)?;
        let new_entry_bytes = owner_grant_entry_bytes(&key, &grant)?;
        let next_revision = self.apply_owner_grant_delta(OwnerGrantDelta {
            tenant_id: &grant.tenant_id,
            application_id: &grant.application_id,
            subject: &grant.subject,
            expected_consent_revision,
            grant_entry_added: Some(new_entry_bytes),
            grant_entry_removed: old_entry_bytes,
        })?;
        self.state.owner_presentation_grants.insert(key, grant);
        Ok(next_revision)
    }

    /// Narrow one stored grant's coverage to a strict sub-period of its stored period.
    /// Purpose, recipient and identity binding stay untouched — narrowing can never
    /// widen consent — so no re-admission is required; the revision still advances
    /// because effective consent changed.
    pub(crate) fn narrow_owner_presentation_grant(
        &mut self,
        tenant_id: &str,
        application_id: &str,
        grant_id: &str,
        subject: &str,
        period: (u64, u64),
        expected_consent_revision: u64,
    ) -> Result<u64, ClientAuthError> {
        if period.0 > period.1 {
            return Err(ClientAuthError::InvalidGrant);
        }
        let key = format!("{tenant_id}\u{1f}{application_id}\u{1f}{grant_id}");
        let grant = self
            .state
            .owner_presentation_grants
            .get(&key)
            .ok_or(ClientAuthError::InvalidGrant)?;
        if grant.subject != subject
            || period.0 < grant.period_start
            || period.1 > grant.period_end
            || (period.0 == grant.period_start && period.1 == grant.period_end)
        {
            return Err(ClientAuthError::InvalidGrant);
        }
        let old_entry_bytes = owner_grant_entry_bytes(&key, grant)?;
        let narrowed = StoredOwnerPresentationGrant {
            period_start: period.0,
            period_end: period.1,
            ..grant.clone()
        };
        let new_entry_bytes = owner_grant_entry_bytes(&key, &narrowed)?;
        let next_revision = self.apply_owner_grant_delta(OwnerGrantDelta {
            tenant_id,
            application_id,
            subject,
            expected_consent_revision,
            grant_entry_added: Some(new_entry_bytes),
            grant_entry_removed: old_entry_bytes,
        })?;
        self.state.owner_presentation_grants.insert(key, narrowed);
        Ok(next_revision)
    }

    /// The subject membership's current consent revision — 0 when nothing has ever been
    /// granted under it. Callers freeze this into read witnesses so a consent change
    /// mid-read is refused, not silently straddled.
    pub(crate) fn owner_grant_consent_revision(
        &self,
        tenant_id: &str,
        application_id: &str,
        subject: &str,
    ) -> u64 {
        let revision_key = owner_grant_consent_key(tenant_id, application_id, subject);
        *self
            .state
            .owner_grant_consent_revisions
            .get(&revision_key)
            .unwrap_or(&0)
    }

    /// Reclaim every grant and the consent-revision ledger entry belonging to one
    /// membership, in the same staged mutation that transitions it terminal. Every byte
    /// value is computed before any mutation, so a serialization failure or a ledger
    /// imbalance refuses without leaving a partial reclamation behind.
    pub(crate) fn reclaim_owner_grants_for_membership(
        &mut self,
        tenant_id: &str,
        application_id: &str,
        subject: &str,
    ) -> Result<usize, ClientAuthError> {
        let scope_key = owner_grant_scope_key(tenant_id, application_id);
        let revision_key = owner_grant_consent_key(tenant_id, application_id, subject);
        let mut removals: Vec<(String, usize)> = Vec::new();
        for (key, grant) in &self.state.owner_presentation_grants {
            if grant.tenant_id == tenant_id
                && grant.application_id == application_id
                && grant.subject == subject
            {
                removals.push((key.clone(), owner_grant_entry_bytes(key, grant)?));
            }
        }
        let revision_entry = self
            .state
            .owner_grant_consent_revisions
            .get(&revision_key)
            .copied()
            .map(|revision| owner_grant_revision_entry_bytes(&revision_key, revision))
            .transpose()?;
        let reclaimed = removals.len();
        for (key, entry_bytes) in removals {
            self.state.owner_presentation_grants.remove(&key);
            self.discharge_owner_grant_entry(&scope_key, tenant_id, entry_bytes)?;
        }
        if let Some(entry_bytes) = revision_entry {
            self.state
                .owner_grant_consent_revisions
                .remove(&revision_key);
            self.discharge_owner_grant_entry(&scope_key, tenant_id, entry_bytes)?;
            self.owner_grant_revision_bytes = self
                .owner_grant_revision_bytes
                .checked_sub(entry_bytes)
                .ok_or(ClientAuthError::InvalidOperation)?;
        }
        Ok(reclaimed)
    }

    /// Read one stored grant for the inspection route without mutating anything.
    /// The returned revision is always the membership's *current* one — also when the
    /// grant is absent — so a caller can author a compare-and-swap against it.
    pub(crate) fn inspect_owner_presentation_grant(
        &self,
        tenant_id: &str,
        application_id: &str,
        grant_id: &str,
        subject: &str,
    ) -> (Option<&StoredOwnerPresentationGrant>, u64) {
        let key = format!("{tenant_id}\u{1f}{application_id}\u{1f}{grant_id}");
        let grant = self.state.owner_presentation_grants.get(&key);
        (
            grant.filter(|grant| grant.subject == subject),
            self.owner_grant_consent_revision(tenant_id, application_id, subject),
        )
    }

    /// Apply one CAS'd grant mutation atomically: check the expected consent revision,
    /// verify scope/tenant/partition headroom over the post-mutation ledger sums, then
    /// advance the revision and reconcile every byte ledger. The caller performs the
    /// map-level grant change itself after this returns.
    fn apply_owner_grant_delta(
        &mut self,
        delta: OwnerGrantDelta<'_>,
    ) -> Result<u64, ClientAuthError> {
        let revision_key =
            owner_grant_consent_key(delta.tenant_id, delta.application_id, delta.subject);
        let current = self
            .state
            .owner_grant_consent_revisions
            .get(&revision_key)
            .copied()
            .unwrap_or(0);
        if delta.expected_consent_revision != current {
            return Err(ClientAuthError::OwnerGrantStale);
        }
        let next_revision = current
            .checked_add(1)
            .ok_or(ClientAuthError::OwnerGrantStale)?;
        let revision_is_new = !self
            .state
            .owner_grant_consent_revisions
            .contains_key(&revision_key);
        let revision_old_bytes = if revision_is_new {
            0
        } else {
            owner_grant_revision_entry_bytes(&revision_key, current)?
        };
        let revision_new_bytes = owner_grant_revision_entry_bytes(&revision_key, next_revision)?;

        // Post-mutation ledger sums, computed before any mutation happens.
        let grant_added = delta.grant_entry_added.unwrap_or(0);
        let grant_sum = self
            .owner_grant_total_bytes
            .checked_sub(self.owner_grant_revision_bytes)
            .and_then(|bytes| {
                bytes
                    .checked_add(grant_added)
                    .and_then(|bytes| bytes.checked_sub(delta.grant_entry_removed))
            })
            .ok_or(ClientAuthError::InvalidOperation)?;
        let revision_sum = self
            .owner_grant_revision_bytes
            .checked_sub(revision_old_bytes)
            .and_then(|bytes| bytes.checked_add(revision_new_bytes))
            .ok_or(ClientAuthError::InvalidOperation)?;
        let scope_key = owner_grant_scope_key(delta.tenant_id, delta.application_id);
        let scope_delta = grant_added as i128 - delta.grant_entry_removed as i128
            + (revision_new_bytes as i128 - revision_old_bytes as i128);
        let scope_bytes = (*self.owner_grant_scope_bytes.get(&scope_key).unwrap_or(&0) as i128)
            .checked_add(scope_delta)
            .filter(|bytes| *bytes >= 0)
            .ok_or(ClientAuthError::InvalidOperation)? as usize;
        let tenant_bytes = (*self
            .owner_grant_tenant_bytes
            .get(delta.tenant_id)
            .unwrap_or(&0) as i128)
            .checked_add(scope_delta)
            .filter(|bytes| *bytes >= 0)
            .ok_or(ClientAuthError::InvalidOperation)? as usize;
        if scope_bytes > crate::snapshot_capacity::MAX_OWNER_GRANT_APPLICATION_BYTES
            || tenant_bytes > crate::snapshot_capacity::MAX_OWNER_GRANT_TENANT_BYTES
            || OwnerGrantLedger::partition_bytes(
                grant_sum,
                revision_sum,
                self.state.owner_presentation_grants.len()
                    + usize::from(
                        delta.grant_entry_added.is_some() && delta.grant_entry_removed == 0,
                    )
                    - usize::from(
                        delta.grant_entry_removed > 0 && delta.grant_entry_added.is_none(),
                    ),
                self.state.owner_grant_consent_revisions.len() + usize::from(revision_is_new),
            )
            .is_some_and(|partition| {
                partition > crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES
            })
        {
            return Err(ClientAuthError::OwnerGrantCapacity);
        }

        // Mutation: the revision map write is infallible; byte-ledger moves were already
        // proven by the candidate sums above.
        self.state
            .owner_grant_consent_revisions
            .insert(revision_key, next_revision);
        if delta.grant_entry_removed > 0 {
            self.discharge_owner_grant_entry(
                &scope_key,
                delta.tenant_id,
                delta.grant_entry_removed,
            )?;
        }
        if let Some(added) = delta.grant_entry_added {
            self.charge_owner_grant_entry(&scope_key, delta.tenant_id, added)?;
        }
        if revision_new_bytes > revision_old_bytes {
            self.charge_owner_grant_entry(
                &scope_key,
                delta.tenant_id,
                revision_new_bytes - revision_old_bytes,
            )?;
        } else if revision_old_bytes > revision_new_bytes {
            self.discharge_owner_grant_entry(
                &scope_key,
                delta.tenant_id,
                revision_old_bytes - revision_new_bytes,
            )?;
        }
        self.owner_grant_revision_bytes = revision_sum;
        Ok(next_revision)
    }

    /// Add `entry_bytes` to every owner-grant byte ledger (scope, tenant, total).
    fn charge_owner_grant_entry(
        &mut self,
        scope_key: &str,
        tenant_id: &str,
        entry_bytes: usize,
    ) -> Result<(), ClientAuthError> {
        *self
            .owner_grant_scope_bytes
            .entry(scope_key.to_owned())
            .or_insert(0) += entry_bytes;
        *self
            .owner_grant_tenant_bytes
            .entry(tenant_id.to_owned())
            .or_insert(0) += entry_bytes;
        self.owner_grant_total_bytes += entry_bytes;
        Ok(())
    }

    /// Remove `entry_bytes` from every owner-grant byte ledger (scope, tenant, total);
    /// zeroed scope/tenant rows prune so the ledger stays minimal.
    fn discharge_owner_grant_entry(
        &mut self,
        scope_key: &str,
        tenant_id: &str,
        entry_bytes: usize,
    ) -> Result<(), ClientAuthError> {
        for (map, key) in [
            (&mut self.owner_grant_scope_bytes, scope_key),
            (&mut self.owner_grant_tenant_bytes, tenant_id),
        ] {
            if let Some(bytes) = map.get_mut(key) {
                *bytes = bytes
                    .checked_sub(entry_bytes)
                    .ok_or(ClientAuthError::InvalidOperation)?;
            }
        }
        for (map, key) in [
            (&mut self.owner_grant_scope_bytes, scope_key),
            (&mut self.owner_grant_tenant_bytes, tenant_id),
        ] {
            if map.get(key) == Some(&0) {
                map.remove(key);
            }
        }
        self.owner_grant_total_bytes = self
            .owner_grant_total_bytes
            .checked_sub(entry_bytes)
            .ok_or(ClientAuthError::InvalidOperation)?;
        Ok(())
    }

    /// Whether `application_id` retains a standalone grant in `tenant_id` covering this
    /// subject, purpose and recipient, a stored period that *contains* the requested one,
    /// and an identity binding that exactly equals the caller's current membership
    /// epochs. The application binds the lookup key itself: a grant other applications
    /// registered under the same tenant and grant id neither matches nor conflicts here.
    /// An unbound (pre-version-11) grant never matches — restore preserves its bytes for
    /// lifecycle management but invents no epoch authority for it.
    pub(crate) fn matches_owner_presentation_grant(
        &self,
        query: OwnerPresentationGrantQuery<'_>,
    ) -> bool {
        let key = format!(
            "{}\u{1f}{}\u{1f}{}",
            query.tenant_id, query.application_id, query.grant_id
        );
        self.state
            .owner_presentation_grants
            .get(&key)
            .is_some_and(|grant| {
                grant.application_id == query.application_id
                    && grant.subject == query.subject
                    && grant.purpose == query.purpose
                    && grant.recipient == query.recipient
                    && grant.period_start <= query.period.0
                    && grant.period_end >= query.period.1
                    && grant.identity
                        == Some(StoredGrantIdentityBinding {
                            membership_epoch: query.membership_epoch,
                            binding_epoch: query.binding_epoch,
                        })
            })
    }

    /// Retain pending requests whole and the newest decided ones; the operation ledger keeps
    /// the audit trail for pruned decisions.
    fn prune_decided_registration_requests(&mut self) {
        let mut decided: Vec<(u64, String)> = self
            .state
            .registration_requests
            .iter()
            .filter_map(|(request_id, request)| {
                request
                    .decision
                    .as_ref()
                    .map(|decision| (decision.decided_at_unix_seconds, request_id.clone()))
            })
            .collect();
        if decided.len() <= MAX_RETAINED_DECIDED_REGISTRATION_REQUESTS {
            return;
        }
        decided.sort();
        let prune = decided.len() - MAX_RETAINED_DECIDED_REGISTRATION_REQUESTS;
        for (_, request_id) in decided.into_iter().take(prune) {
            self.state.registration_requests.remove(&request_id);
        }
    }

    pub(crate) fn install_initial(
        &mut self,
        registration: RegisteredWorkloadClient,
        grant: WorkloadGrant,
        onboarding_packages: BTreeMap<String, Vec<u8>>,
        retention_policy: RetentionPolicy,
    ) -> Result<(), ClientAuthError> {
        validate_registration(&registration)?;
        validate_grant_pair(&grant, &registration)?;
        let client_id = registration.client_id.clone();
        validate_retention_policy(&retention_policy)?;
        let mut eligible_clients = BTreeSet::from([client_id.clone()]);
        for (application_id, bytes) in &onboarding_packages {
            let summary = crate::consumer::validate_onboarding_package(application_id, bytes)
                .ok_or(ClientAuthError::InvalidOperation)?;
            if !eligible_clients.insert(summary.client_id) {
                return Err(ClientAuthError::RegistrationConflict);
            }
        }
        if [
            retention_policy.max_assertion_replays,
            retention_policy.max_tokens,
        ]
        .into_iter()
        .any(|capacity| capacity < eligible_clients.len())
        {
            return Err(ClientAuthError::InvalidOperation);
        }
        if self.state.registrations.is_empty()
            && self.state.grants.is_empty()
            && self.state.replay.is_empty()
            && self.state.tokens.is_empty()
        {
            self.state.retention_policy = Some(retention_policy);
            self.register(registration, grant)?;
            self.state.onboarding_packages = onboarding_packages;
            self.state.eligible_clients = eligible_clients;
            return Ok(());
        }
        // Approvals admit clients to replay/token capacity after boot, so the restart
        // check expects the bootstrap set plus every approval-admitted client. Both sets
        // only grow, and restore validation already requires each admitted client to
        // hold a registration, so the union is exact.
        let mut expected_eligible = eligible_clients;
        expected_eligible.extend(self.state.registration_approved_clients.iter().cloned());
        if self.state.registrations.get(&client_id) == Some(&registration)
            && self.state.grants.get(&client_id) == Some(&grant)
            && self.state.onboarding_packages == onboarding_packages
            && self.state.eligible_clients == expected_eligible
            && self.state.retention_policy.as_ref() == Some(&retention_policy)
        {
            return Ok(());
        }
        Err(ClientAuthError::BootstrapMismatch)
    }

    pub(crate) fn grant(&self, client_id: &str) -> Option<&WorkloadGrant> {
        self.state.grants.get(client_id)
    }

    pub(crate) fn rotate_registered_key(
        &mut self,
        expectation: &LifecycleExpectation,
        key_id: String,
        verifying_key: [u8; 32],
    ) -> Result<(u64, u64, u64, bool), ClientAuthError> {
        if !valid_identifier(&key_id) || VerifyingKey::from_bytes(&verifying_key).is_err() {
            return Err(ClientAuthError::InvalidRegistration);
        }
        self.check_lifecycle_expectation(expectation)?;
        let registration = self
            .state
            .registrations
            .get_mut(&expectation.client_id)
            .ok_or(ClientAuthError::UnknownClient)?;
        registration.key_id = key_id;
        registration.verifying_key = verifying_key;
        registration.key_epoch = registration
            .key_epoch
            .checked_add(1)
            .ok_or(ClientAuthError::LifecycleEpochExhausted)?;
        Ok((
            registration.client_epoch,
            registration.key_epoch,
            expectation.expected_grant_epoch,
            registration.enabled,
        ))
    }

    pub(crate) fn disable_registered_authority(
        &mut self,
        expectation: &LifecycleExpectation,
    ) -> Result<(u64, u64, u64, bool), ClientAuthError> {
        self.check_lifecycle_expectation(expectation)?;
        let registration = self
            .state
            .registrations
            .get_mut(&expectation.client_id)
            .ok_or(ClientAuthError::UnknownClient)?;
        let grant = self
            .state
            .grants
            .get_mut(&expectation.client_id)
            .ok_or(ClientAuthError::InvalidGrant)?;
        registration.client_epoch = registration
            .client_epoch
            .checked_add(1)
            .ok_or(ClientAuthError::LifecycleEpochExhausted)?;
        grant.grant_epoch = grant
            .grant_epoch
            .checked_add(1)
            .ok_or(ClientAuthError::LifecycleEpochExhausted)?;
        registration.enabled = false;
        Ok((
            registration.client_epoch,
            registration.key_epoch,
            grant.grant_epoch,
            false,
        ))
    }

    fn check_lifecycle_expectation(
        &self,
        expectation: &LifecycleExpectation,
    ) -> Result<(), ClientAuthError> {
        let registration = self
            .state
            .registrations
            .get(&expectation.client_id)
            .filter(|registration| registration.tenant_id == expectation.tenant_id)
            .ok_or(ClientAuthError::ContextMismatch)?;
        let grant = self
            .state
            .grants
            .get(&expectation.client_id)
            .ok_or(ClientAuthError::ContextMismatch)?;
        if registration.client_epoch != expectation.expected_client_epoch
            || registration.key_epoch != expectation.expected_key_epoch
            || grant.grant_epoch != expectation.expected_grant_epoch
        {
            return Err(ClientAuthError::LifecycleStale);
        }
        Ok(())
    }

    pub(crate) fn registration(&self, client_id: &str) -> Option<&RegisteredWorkloadClient> {
        self.state.registrations.get(client_id)
    }

    pub(crate) fn registered_clients(&self) -> impl Iterator<Item = &RegisteredWorkloadClient> {
        self.state.registrations.values()
    }

    pub(crate) fn is_registration_approved_client(&self, client_id: &str) -> bool {
        self.state.registration_approved_clients.contains(client_id)
    }

    pub(crate) fn put_application_authority(
        &mut self,
        application_id: &str,
        bytes: Vec<u8>,
    ) -> Result<(), ClientAuthError> {
        if !valid_identifier(application_id) || bytes.is_empty() || bytes.len() > 1024 * 1024 {
            return Err(ClientAuthError::InvalidGrant);
        }
        match self.state.application_authority.get(application_id) {
            Some(existing) if existing != &bytes => Err(ClientAuthError::RegistrationConflict),
            Some(_) => Ok(()),
            None => {
                self.state
                    .application_authority
                    .insert(application_id.to_owned(), bytes);
                Ok(())
            }
        }
    }

    pub(crate) fn application_authority(&self, application_id: &str) -> Option<&[u8]> {
        self.state
            .application_authority
            .get(application_id)
            .map(Vec::as_slice)
    }

    pub(crate) fn onboarding_package(&self, application_id: &str) -> Option<&[u8]> {
        self.state
            .onboarding_packages
            .get(application_id)
            .map(Vec::as_slice)
    }

    pub(crate) fn consume_onboarding_package(
        &mut self,
        application_id: &str,
    ) -> Result<(), ClientAuthError> {
        if !self
            .state
            .consumed_onboarding_packages
            .insert(application_id.to_owned())
        {
            return Err(ClientAuthError::OnboardingClosed);
        }
        Ok(())
    }

    pub(crate) fn prepare_operation(
        &mut self,
        created_at_unix_seconds: u64,
        now: u64,
    ) -> Result<u64, ClientAuthError> {
        self.observe_time(now)?;
        let policy = self.retention_policy()?;
        let latest = now
            .checked_add(policy.idempotency_max_future_skew_seconds)
            .ok_or(ClientAuthError::InvalidOperation)?;
        let oldest = now.saturating_sub(policy.idempotency_max_age_seconds);
        if created_at_unix_seconds < oldest || created_at_unix_seconds > latest {
            return Err(ClientAuthError::OperationStale);
        }
        Ok(now.saturating_sub(policy.replay_horizon_seconds))
    }

    pub(crate) fn authenticate_registered(
        &mut self,
        request: ClientAssertionRequest<'_>,
        now: u64,
    ) -> Result<AuthenticatedClient, ClientAuthError> {
        self.observe_time(now)?;
        self.state
            .replay
            .retain(|_, replay| replay.expires_at > now);
        self.state.tokens.retain(|_, token| token.expires_at > now);
        self.retention_policy()?;
        let registration = self
            .state
            .registrations
            .get(request.client_id)
            .cloned()
            .ok_or(ClientAuthError::UnknownClient)?;
        self.authenticate(request, &registration, now)
    }

    /// Read-only filter run before a token exchange is staged. It performs every check
    /// `authenticate_registered` does except replay capacity and the replay insert, and mutates
    /// nothing, so a forged or replayed assertion is refused without sealing service state.
    /// It is not authority: the staged exchange repeats every check.
    pub(crate) fn preverify_registered(
        &self,
        request: ClientAssertionRequest<'_>,
        now: u64,
    ) -> Result<(), ClientAuthError> {
        if now < self.state.clock_high_water_unix_seconds {
            return Err(ClientAuthError::ClockRollback);
        }
        self.retention_policy()?;
        let registration = self
            .state
            .registrations
            .get(request.client_id)
            .ok_or(ClientAuthError::UnknownClient)?;
        let claims = verify_assertion(&request, registration, now)?;
        // `authenticate_registered` purges expired replay records before its lookup.
        if self
            .state
            .replay
            .get(&replay_key(&registration.client_id, &claims.jti))
            .is_some_and(|replay| replay.expires_at > now)
        {
            return Err(ClientAuthError::AssertionReplay);
        }
        Ok(())
    }

    /// Oldest creation time a retained operation may carry at `now` and still replay. The
    /// store purges below it only in amortized batches, so reads filter with it too.
    pub(crate) fn operation_replay_cutoff(&self, now: u64) -> Result<u64, ClientAuthError> {
        Ok(now.saturating_sub(self.retention_policy()?.replay_horizon_seconds))
    }

    fn retention_policy(&self) -> Result<&RetentionPolicy, ClientAuthError> {
        self.state
            .retention_policy
            .as_ref()
            .ok_or(ClientAuthError::RetentionPolicyMissing)
    }

    fn client_share(
        &self,
        client_id: &str,
        global_capacity: usize,
    ) -> Result<usize, ClientAuthError> {
        if self.state.eligible_clients.is_empty() {
            return Ok(global_capacity);
        }
        if !self.state.eligible_clients.contains(client_id) {
            return Err(ClientAuthError::InvalidOperation);
        }
        let share = global_capacity / self.state.eligible_clients.len();
        if share == 0 {
            return Err(ClientAuthError::InvalidOperation);
        }
        Ok(share)
    }

    fn observe_time(&mut self, now: u64) -> Result<(), ClientAuthError> {
        if now < self.state.clock_high_water_unix_seconds {
            return Err(ClientAuthError::ClockRollback);
        }
        self.state.clock_high_water_unix_seconds = now;
        Ok(())
    }

    pub(crate) fn observe_service_time(&mut self, now: u64) -> Result<(), ClientAuthError> {
        self.observe_time(now)
    }

    pub(crate) fn issue_registered_token(
        &mut self,
        authenticated: &AuthenticatedClient,
        entropy: TokenEntropy,
        now: u64,
    ) -> Result<TokenOutcome, ClientAuthError> {
        self.observe_time(now)?;
        self.state.tokens.retain(|_, token| token.expires_at > now);
        let registration = self
            .state
            .registrations
            .get(authenticated.client_id())
            .cloned()
            .ok_or(ClientAuthError::UnknownClient)?;
        let grant = self
            .state
            .grants
            .get(authenticated.client_id())
            .cloned()
            .ok_or(ClientAuthError::InvalidGrant)?;
        let current = CurrentAuthority {
            registration: &registration,
            mandate_epoch: grant.mandate_epoch,
            grant_epoch: grant.grant_epoch,
            policy_root_epoch: grant.policy_root_epoch,
            grant_enabled: true,
        };
        let max_tokens = self.retention_policy()?.max_tokens;
        let share = self.client_share(authenticated.client_id(), max_tokens)?;
        if self
            .state
            .tokens
            .values()
            .filter(|token| token.client_id == authenticated.client_id())
            .count()
            >= share
            || self.state.tokens.len() >= max_tokens
        {
            return Err(ClientAuthError::TokenCapacity);
        }
        self.issue_token(authenticated, &grant, current, entropy, now)
    }

    pub(crate) fn authorize_registered(
        &self,
        presented_token: &str,
        required_audience: &str,
        required_purpose: &str,
        required_scope: &str,
        now: u64,
    ) -> Result<AuthorizedWorkload, ClientAuthError> {
        let verifier = token_verifier(presented_token);
        let client_id = self
            .state
            .tokens
            .get(&verifier)
            .map(|record| record.client_id.as_str())
            .ok_or(ClientAuthError::InvalidToken)?;
        let registration = self
            .state
            .registrations
            .get(client_id)
            .ok_or(ClientAuthError::InvalidToken)?;
        let grant = self
            .state
            .grants
            .get(client_id)
            .ok_or(ClientAuthError::InvalidToken)?;
        self.authorize_operation(
            presented_token,
            required_audience,
            required_purpose,
            required_scope,
            CurrentAuthority {
                registration,
                mandate_epoch: grant.mandate_epoch,
                grant_epoch: grant.grant_epoch,
                policy_root_epoch: grant.policy_root_epoch,
                grant_enabled: true,
            },
            now,
        )
    }

    /// Authorize a service operation whose audience and purpose are fixed by the registered
    /// grant rather than supplied by the protected request.
    pub(crate) fn authorize_registered_any_context(
        &self,
        presented_token: &str,
        required_scope: &str,
        now: u64,
    ) -> Result<AuthorizedWorkload, ClientAuthError> {
        if !valid_token_shape(presented_token) {
            return Err(ClientAuthError::InvalidToken);
        }
        let record = self
            .state
            .tokens
            .get(&token_verifier(presented_token))
            .ok_or(ClientAuthError::InvalidToken)?;
        self.authorize_registered(
            presented_token,
            &record.audience,
            &record.purpose,
            required_scope,
            now,
        )
    }

    /// Parses only into untrusted wire values. Registry algorithm/key selection happens before
    /// cryptographic verification; no algorithm or key material comes from the assertion.
    pub fn authenticate(
        &mut self,
        request: ClientAssertionRequest<'_>,
        registered: &RegisteredWorkloadClient,
        now: u64,
    ) -> Result<AuthenticatedClient, ClientAuthError> {
        if self.state.retention_policy.is_some() {
            self.observe_time(now)?;
            self.state
                .replay
                .retain(|_, replay| replay.expires_at > now);
            self.state.tokens.retain(|_, token| token.expires_at > now);
        }
        let claims = verify_assertion(&request, registered, now)?;
        let replay_key = replay_key(&registered.client_id, &claims.jti);
        if self.state.replay.contains_key(&replay_key) {
            return Err(ClientAuthError::AssertionReplay);
        }
        if let Some(policy) = self.state.retention_policy.as_ref() {
            let share = self.client_share(&registered.client_id, policy.max_assertion_replays)?;
            if self
                .state
                .replay
                .values()
                .filter(|replay| replay.client_id == registered.client_id)
                .count()
                >= share
                || self.state.replay.len() >= policy.max_assertion_replays
            {
                return Err(ClientAuthError::ReplayCapacity);
            }
        }
        // `&mut self` makes check-and-insert one indivisible authority operation. A durable caller
        // must commit `snapshot()` before acknowledging authentication.
        self.state.replay.insert(
            replay_key,
            ReplayRecord {
                client_id: registered.client_id.clone(),
                expires_at: claims.exp,
            },
        );

        Ok(AuthenticatedClient {
            client_id: registered.client_id.clone(),
            assertion_jti: claims.jti,
            client_epoch: registered.client_epoch,
            key_epoch: registered.key_epoch,
        })
    }

    pub fn issue_token(
        &mut self,
        authenticated: &AuthenticatedClient,
        grant: &WorkloadGrant,
        current: CurrentAuthority<'_>,
        entropy: TokenEntropy,
        now: u64,
    ) -> Result<TokenOutcome, ClientAuthError> {
        if self.state.retention_policy.is_some() {
            self.observe_time(now)?;
            self.state.tokens.retain(|_, token| token.expires_at > now);
            let max_tokens = self.retention_policy()?.max_tokens;
            let share = self.client_share(&grant.client_id, max_tokens)?;
            if self
                .state
                .tokens
                .values()
                .filter(|token| token.client_id == grant.client_id)
                .count()
                >= share
                || self.state.tokens.len() >= max_tokens
            {
                return Err(ClientAuthError::TokenCapacity);
            }
        }
        ensure_current_authentication(authenticated, current.registration)?;
        validate_grant(grant, current, now)?;

        let expires_at = grant
            .expires_at
            .min(now.saturating_add(MAX_TOKEN_LIFETIME_SECONDS));
        let access_token = format!("rt1_{}", encode_hex(&entropy.0));
        let verifier = token_verifier(&access_token);
        if self.state.tokens.contains_key(&verifier) {
            return Err(ClientAuthError::EntropyCollision);
        }
        self.state.tokens.insert(
            verifier,
            TokenRecord {
                client_id: grant.client_id.clone(),
                workload_id: grant.workload_id.clone(),
                application_id: grant.application_id.clone(),
                tenant_id: grant.tenant_id.clone(),
                environment: grant.environment.clone(),
                audience: grant.audience.clone(),
                purpose: grant.purpose.clone(),
                scopes: grant.scopes.clone(),
                client_epoch: current.registration.client_epoch,
                key_epoch: current.registration.key_epoch,
                mandate_epoch: grant.mandate_epoch,
                grant_epoch: grant.grant_epoch,
                policy_root_epoch: grant.policy_root_epoch,
                expires_at,
                revoked: false,
            },
        );

        Ok(TokenOutcome {
            access_token,
            token_type: "Bearer",
            expires_at,
            scope: grant.scopes.clone(),
        })
    }

    /// Operation authorization is intentionally distinct from `authenticate` and token issuance.
    pub fn authorize_operation(
        &self,
        presented_token: &str,
        required_audience: &str,
        required_purpose: &str,
        required_scope: &str,
        current: CurrentAuthority<'_>,
        now: u64,
    ) -> Result<AuthorizedWorkload, ClientAuthError> {
        if self.state.retention_policy.is_some() && now < self.state.clock_high_water_unix_seconds {
            return Err(ClientAuthError::ClockRollback);
        }
        validate_registration(current.registration)?;
        if !valid_token_shape(presented_token) {
            return Err(ClientAuthError::InvalidToken);
        }
        let record = self
            .state
            .tokens
            .get(&token_verifier(presented_token))
            .ok_or(ClientAuthError::InvalidToken)?;
        if record.revoked {
            return Err(ClientAuthError::TokenRevoked);
        }
        if now >= record.expires_at {
            return Err(ClientAuthError::TokenExpired);
        }
        if !current.registration.enabled || !current.grant_enabled {
            return Err(ClientAuthError::AuthorityRevoked);
        }
        if record.client_id != current.registration.client_id
            || record.workload_id != current.registration.workload_id
            || record.application_id != current.registration.application_id
            || record.tenant_id != current.registration.tenant_id
            || record.environment != current.registration.environment
            || record.client_epoch != current.registration.client_epoch
            || record.key_epoch != current.registration.key_epoch
            || record.mandate_epoch != current.mandate_epoch
            || record.grant_epoch != current.grant_epoch
            || record.policy_root_epoch != current.policy_root_epoch
        {
            return Err(ClientAuthError::StaleAuthority);
        }
        if record.audience != required_audience || record.purpose != required_purpose {
            return Err(ClientAuthError::ContextMismatch);
        }
        if !record.scopes.iter().any(|scope| scope == required_scope) {
            return Err(ClientAuthError::InsufficientScope);
        }
        Ok(AuthorizedWorkload {
            client_id: record.client_id.clone(),
            workload_id: record.workload_id.clone(),
            application_id: record.application_id.clone(),
            tenant_id: record.tenant_id.clone(),
            environment: record.environment.clone(),
            audience: record.audience.clone(),
            purpose: record.purpose.clone(),
            scope: required_scope.to_owned(),
        })
    }

    pub fn revoke_token(&mut self, presented_token: &str) -> Result<(), ClientAuthError> {
        if !valid_token_shape(presented_token) {
            return Err(ClientAuthError::InvalidToken);
        }
        let record = self
            .state
            .tokens
            .get_mut(&token_verifier(presented_token))
            .ok_or(ClientAuthError::InvalidToken)?;
        record.revoked = true;
        Ok(())
    }
}

impl Default for ClientAuthAuthority {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClientAuthError {
    InvalidRegistration,
    RegistrationConflict,
    UnsupportedAssertionType,
    UnknownClient,
    ClientDisabled,
    MalformedAssertion,
    InvalidBase64,
    InvalidHeader,
    InvalidClaims,
    AlgorithmMismatch,
    KeyMismatch,
    InvalidRegisteredKey,
    InvalidSignature,
    IssuerSubjectMismatch,
    AudienceMismatch,
    InvalidAssertionTime,
    AssertionReplay,
    StaleAuthentication,
    InvalidGrant,
    /// A retained owner-presentation grant would exceed its scope or partition byte quota.
    OwnerGrantCapacity,
    /// The subject membership's consent ledger moved past `expected_consent_revision`:
    /// a withdrawal, supersession, narrowing, or membership-terminal reclamation already
    /// committed what the caller is replaying.
    OwnerGrantStale,
    AuthorityRevoked,
    StaleAuthority,
    InvalidEntropy,
    EntropyCollision,
    InvalidToken,
    TokenRevoked,
    TokenExpired,
    ContextMismatch,
    InsufficientScope,
    UnsupportedStateVersion,
    InvalidOperation,
    OnboardingClosed,
    BootstrapMismatch,
    RetentionPolicyMissing,
    OperationStale,
    ReplayCapacity,
    ClockRollback,
    TokenCapacity,
    LifecycleStale,
    LifecycleEpochExhausted,
}

impl ClientAuthError {
    pub const fn code(&self) -> &'static str {
        match self {
            Self::InvalidRegistration => "client_registration_invalid",
            Self::RegistrationConflict => "client_registration_conflict",
            Self::UnsupportedAssertionType => "client_assertion_type_unsupported",
            Self::UnknownClient => "client_unknown",
            Self::ClientDisabled => "client_disabled",
            Self::MalformedAssertion => "client_assertion_malformed",
            Self::InvalidBase64 => "client_assertion_base64_invalid",
            Self::InvalidHeader => "client_assertion_header_invalid",
            Self::InvalidClaims => "client_assertion_claims_invalid",
            Self::AlgorithmMismatch => "client_assertion_algorithm_mismatch",
            Self::KeyMismatch => "client_assertion_key_mismatch",
            Self::InvalidRegisteredKey => "client_registered_key_invalid",
            Self::InvalidSignature => "client_assertion_signature_invalid",
            Self::IssuerSubjectMismatch => "client_assertion_subject_mismatch",
            Self::AudienceMismatch => "client_assertion_audience_mismatch",
            Self::InvalidAssertionTime => "client_assertion_time_invalid",
            Self::AssertionReplay => "client_assertion_replayed",
            Self::StaleAuthentication => "client_authentication_stale",
            Self::InvalidGrant => "workload_grant_invalid",
            Self::OwnerGrantCapacity => "owner_grant_capacity_exhausted",
            Self::OwnerGrantStale => "owner-presentation-revision",
            Self::AuthorityRevoked => "workload_authority_revoked",
            Self::StaleAuthority => "workload_authority_stale",
            Self::InvalidEntropy => "token_entropy_invalid",
            Self::EntropyCollision => "token_entropy_collision",
            Self::InvalidToken => "access_token_invalid",
            Self::TokenRevoked => "access_token_revoked",
            Self::TokenExpired => "access_token_expired",
            Self::ContextMismatch => "access_token_context_mismatch",
            Self::InsufficientScope => "access_token_scope_insufficient",
            Self::UnsupportedStateVersion => "client_auth_state_version_unsupported",
            Self::InvalidOperation => "operation_invalid",
            Self::OnboardingClosed => "application-onboarding-closed",
            Self::BootstrapMismatch => "management-bootstrap-mismatch",
            Self::RetentionPolicyMissing => "retention-policy-missing",
            Self::OperationStale => "idempotency-window-stale",
            Self::ReplayCapacity => "assertion-replay-capacity-exhausted",
            Self::ClockRollback => "clock-rollback-refused",
            Self::TokenCapacity => "access-token-capacity-exhausted",
            Self::LifecycleStale => "client-lifecycle-stale",
            Self::LifecycleEpochExhausted => "client-lifecycle-epoch-exhausted",
        }
    }
}

impl fmt::Display for ClientAuthError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for ClientAuthError {}

#[derive(Debug)]
struct StrictHeader {
    alg: String,
    kid: String,
    typ: Option<String>,
}

impl<'de> Deserialize<'de> for StrictHeader {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(HeaderVisitor)
    }
}

struct HeaderVisitor;

impl<'de> Visitor<'de> for HeaderVisitor {
    type Value = StrictHeader;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a strict private_key_jwt header")
    }

    fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
    where
        M: MapAccess<'de>,
    {
        let mut alg = None;
        let mut kid = None;
        let mut typ = None;
        while let Some(field) = map.next_key::<String>()? {
            match field.as_str() {
                "alg" if alg.is_none() => alg = Some(map.next_value()?),
                "kid" if kid.is_none() => kid = Some(map.next_value()?),
                "typ" if typ.is_none() => typ = Some(map.next_value()?),
                "alg" => return Err(de::Error::duplicate_field("alg")),
                "kid" => return Err(de::Error::duplicate_field("kid")),
                "typ" => return Err(de::Error::duplicate_field("typ")),
                _ => return Err(de::Error::unknown_field(&field, &["alg", "kid", "typ"])),
            }
        }
        Ok(StrictHeader {
            alg: alg.ok_or_else(|| de::Error::missing_field("alg"))?,
            kid: kid.ok_or_else(|| de::Error::missing_field("kid"))?,
            typ,
        })
    }
}

#[derive(Debug)]
struct StrictClaims {
    iss: String,
    sub: String,
    aud: String,
    iat: u64,
    exp: u64,
    jti: String,
}

impl<'de> Deserialize<'de> for StrictClaims {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(ClaimsVisitor)
    }
}

struct ClaimsVisitor;

impl<'de> Visitor<'de> for ClaimsVisitor {
    type Value = StrictClaims;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("strict private_key_jwt claims")
    }

    fn visit_map<M>(self, mut map: M) -> Result<Self::Value, M::Error>
    where
        M: MapAccess<'de>,
    {
        let mut iss = None;
        let mut sub = None;
        let mut aud = None;
        let mut iat = None;
        let mut exp = None;
        let mut jti = None;
        while let Some(field) = map.next_key::<String>()? {
            match field.as_str() {
                "iss" if iss.is_none() => iss = Some(map.next_value()?),
                "sub" if sub.is_none() => sub = Some(map.next_value()?),
                "aud" if aud.is_none() => aud = Some(map.next_value()?),
                "iat" if iat.is_none() => iat = Some(map.next_value()?),
                "exp" if exp.is_none() => exp = Some(map.next_value()?),
                "jti" if jti.is_none() => jti = Some(map.next_value()?),
                "iss" => return Err(de::Error::duplicate_field("iss")),
                "sub" => return Err(de::Error::duplicate_field("sub")),
                "aud" => return Err(de::Error::duplicate_field("aud")),
                "iat" => return Err(de::Error::duplicate_field("iat")),
                "exp" => return Err(de::Error::duplicate_field("exp")),
                "jti" => return Err(de::Error::duplicate_field("jti")),
                _ => {
                    return Err(de::Error::unknown_field(
                        &field,
                        &["iss", "sub", "aud", "iat", "exp", "jti"],
                    ));
                }
            }
        }
        Ok(StrictClaims {
            iss: iss.ok_or_else(|| de::Error::missing_field("iss"))?,
            sub: sub.ok_or_else(|| de::Error::missing_field("sub"))?,
            aud: aud.ok_or_else(|| de::Error::missing_field("aud"))?,
            iat: iat.ok_or_else(|| de::Error::missing_field("iat"))?,
            exp: exp.ok_or_else(|| de::Error::missing_field("exp"))?,
            jti: jti.ok_or_else(|| de::Error::missing_field("jti"))?,
        })
    }
}

/// Every stateless check of one client assertion against its registration: registration shape,
/// assertion type, client binding, enablement, bounded strict parse, the registered EdDSA key,
/// `verify_strict`, and iss/sub/aud/jti/iat/exp. Replay state is the caller's concern.
fn verify_assertion(
    request: &ClientAssertionRequest<'_>,
    registered: &RegisteredWorkloadClient,
    now: u64,
) -> Result<StrictClaims, ClientAuthError> {
    validate_registration(registered)?;
    if request.client_assertion_type != CLIENT_ASSERTION_TYPE {
        return Err(ClientAuthError::UnsupportedAssertionType);
    }
    if request.client_id != registered.client_id {
        return Err(ClientAuthError::UnknownClient);
    }
    if !registered.enabled {
        return Err(ClientAuthError::ClientDisabled);
    }
    if request.client_assertion.len() > MAX_ASSERTION_BYTES {
        return Err(ClientAuthError::MalformedAssertion);
    }

    let mut segments = request.client_assertion.split('.');
    let encoded_header = segments.next().ok_or(ClientAuthError::MalformedAssertion)?;
    let encoded_claims = segments.next().ok_or(ClientAuthError::MalformedAssertion)?;
    let encoded_signature = segments.next().ok_or(ClientAuthError::MalformedAssertion)?;
    if segments.next().is_some()
        || encoded_header.is_empty()
        || encoded_claims.is_empty()
        || encoded_signature.is_empty()
    {
        return Err(ClientAuthError::MalformedAssertion);
    }

    let header_bytes = decode_base64url(encoded_header)?;
    let claims_bytes = decode_base64url(encoded_claims)?;
    let header: StrictHeader =
        serde_json::from_slice(&header_bytes).map_err(|_| ClientAuthError::InvalidHeader)?;
    let claims: StrictClaims =
        serde_json::from_slice(&claims_bytes).map_err(|_| ClientAuthError::InvalidClaims)?;

    // EdDSA is the only registered profile. The untrusted header may only confirm it.
    if header.alg != "EdDSA" {
        return Err(ClientAuthError::AlgorithmMismatch);
    }
    if header.kid != registered.key_id {
        return Err(ClientAuthError::KeyMismatch);
    }
    if header.typ.as_deref() != Some("JWT") {
        return Err(ClientAuthError::InvalidHeader);
    }

    let key = VerifyingKey::from_bytes(&registered.verifying_key)
        .map_err(|_| ClientAuthError::InvalidRegisteredKey)?;
    let signature_bytes = decode_base64url(encoded_signature)?;
    let signature =
        Signature::from_slice(&signature_bytes).map_err(|_| ClientAuthError::InvalidSignature)?;
    let signing_input = format!("{encoded_header}.{encoded_claims}");
    key.verify_strict(signing_input.as_bytes(), &signature)
        .map_err(|_| ClientAuthError::InvalidSignature)?;

    validate_claims(&claims, registered, now)?;
    Ok(claims)
}

fn validate_claims(
    claims: &StrictClaims,
    registered: &RegisteredWorkloadClient,
    now: u64,
) -> Result<(), ClientAuthError> {
    if claims.iss != registered.client_id || claims.sub != registered.client_id {
        return Err(ClientAuthError::IssuerSubjectMismatch);
    }
    if claims.aud != registered.token_endpoint_audience {
        return Err(ClientAuthError::AudienceMismatch);
    }
    if !valid_identifier(&claims.jti) {
        return Err(ClientAuthError::InvalidClaims);
    }
    if claims.iat > now.saturating_add(MAX_ASSERTION_IAT_FUTURE_SKEW_SECONDS)
        || claims.exp <= now
        || claims.exp <= claims.iat
        || claims.exp.saturating_sub(claims.iat) > MAX_ASSERTION_LIFETIME_SECONDS
        || now.saturating_sub(claims.iat) > MAX_ASSERTION_LIFETIME_SECONDS
    {
        return Err(ClientAuthError::InvalidAssertionTime);
    }
    Ok(())
}

fn validate_registration(registered: &RegisteredWorkloadClient) -> Result<(), ClientAuthError> {
    if !valid_identifier(&registered.client_id)
        || !valid_identifier(&registered.key_id)
        || !valid_identifier(&registered.workload_id)
        || !valid_identifier(&registered.application_id)
        || !valid_identifier(&registered.tenant_id)
        || !valid_identifier(&registered.environment)
        || !valid_identifier(&registered.credential_reference)
        || registered.token_endpoint_audience.is_empty()
        || registered.token_endpoint_audience.len() > 256
        || registered.client_epoch == 0
        || registered.key_epoch == 0
    {
        return Err(ClientAuthError::InvalidRegistration);
    }
    Ok(())
}

fn validate_retention_policy(policy: &RetentionPolicy) -> Result<(), ClientAuthError> {
    let required_horizon = policy
        .idempotency_max_age_seconds
        .checked_add(policy.idempotency_max_future_skew_seconds)
        .ok_or(ClientAuthError::InvalidOperation)?;
    if policy.idempotency_max_age_seconds == 0
        || policy.replay_horizon_seconds < required_horizon
        || policy.max_assertion_replays == 0
        || policy.max_tokens == 0
        || policy.idempotency_max_age_seconds > MAX_IDEMPOTENCY_AGE_SECONDS
        || policy.idempotency_max_future_skew_seconds > MAX_IDEMPOTENCY_FUTURE_SKEW_SECONDS
        || policy.replay_horizon_seconds > MAX_REPLAY_HORIZON_SECONDS
        || policy.max_assertion_replays > MAX_RETAINED_ASSERTIONS
        || policy.max_tokens > MAX_RETAINED_TOKENS
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    Ok(())
}

/// Named owner-grant byte ledgers restore validation rebuilds: canonical entry bytes per
/// `(tenant, application)` scope, per tenant, their combined total across both partition
/// maps, and the consent-revision slice inside that total so the grant map's own byte
/// sum stays recoverable. [`Default`] is the empty ledger a fresh authority carries.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct OwnerGrantLedger {
    scope_bytes: BTreeMap<String, usize>,
    tenant_bytes: BTreeMap<String, usize>,
    total_bytes: usize,
    revision_bytes: usize,
}

impl OwnerGrantLedger {
    /// Exact sealed bytes of the two trailing partition members given each map's entry
    /// sum and count: `,…:` member framing plus the map's braces and one separator per
    /// entry. `None` when both maps would be absent — an empty partition costs nothing.
    fn partition_bytes(
        grant_bytes: usize,
        revision_bytes: usize,
        grant_count: usize,
        revision_count: usize,
    ) -> Option<usize> {
        let grants = if grant_count == 0 {
            0
        } else {
            // `,"owner_presentation_grants":` + `{` + Σ entries + `,` × (n-1) + `}`.
            OWNER_GRANT_MEMBER_BYTES + 1 + grant_bytes + grant_count
        };
        let revisions = if revision_count == 0 {
            0
        } else {
            OWNER_GRANT_REVISION_MEMBER_BYTES + 1 + revision_bytes + revision_count
        };
        (grants + revisions > 0).then_some(grants + revisions)
    }
}

/// Validate a decoded sealed authority and return the owner-grant byte ledgers restore
/// carries forward: canonical entry bytes per `(tenant, application)` scope, per tenant,
/// plus their total. Restored grant keys must already carry the application segment
/// (revision-9 keys are migrated by `restore` before this runs), and the retained bytes
/// must fit the same quotas live admission enforces — per scope, per tenant, and the
/// partition's serialized map size — so a snapshot cannot be revived beyond what admission
/// could have produced.
fn validate_restored_state(state: &ClientAuthState) -> Result<OwnerGrantLedger, ClientAuthError> {
    if !valid_sha256(&state.contribution_chain.head_sha256)
        || (state.contribution_chain.length == 0
            && state.contribution_chain.head_sha256 != contribution_chain_genesis_sha256())
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    let populated = !state.registrations.is_empty()
        || !state.grants.is_empty()
        || !state.application_authority.is_empty()
        || !state.onboarding_packages.is_empty()
        || !state.eligible_clients.is_empty()
        || state.contribution_chain.length != 0
        || !state.consumed_onboarding_packages.is_empty()
        || !state.replay.is_empty()
        || !state.tokens.is_empty()
        || !state.registration_requests.is_empty()
        || !state.registration_approved_clients.is_empty()
        || !state.owner_presentation_grants.is_empty();
    let policy = match state.retention_policy.as_ref() {
        Some(policy) => {
            validate_retention_policy(policy)?;
            policy
        }
        None if populated || state.clock_high_water_unix_seconds != 0 => {
            return Err(ClientAuthError::RetentionPolicyMissing);
        }
        None => return Ok(OwnerGrantLedger::default()),
    };
    if state.replay.len() > policy.max_assertion_replays || state.tokens.len() > policy.max_tokens {
        return Err(ClientAuthError::InvalidOperation);
    }
    if state.onboarding_packages.len() > 256
        || state
            .consumed_onboarding_packages
            .iter()
            .any(|application| !state.onboarding_packages.contains_key(application))
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    let mut package_clients = BTreeSet::new();
    let mut tenant_templates = BTreeMap::new();
    for (application, bytes) in &state.onboarding_packages {
        if !valid_identifier(application) || bytes.is_empty() || bytes.len() > 1024 * 1024 {
            return Err(ClientAuthError::InvalidOperation);
        }
        let summary = crate::consumer::validate_onboarding_package(application, bytes)
            .ok_or(ClientAuthError::InvalidOperation)?;
        if !package_clients.insert(summary.client_id.clone()) {
            return Err(ClientAuthError::InvalidOperation);
        }
        match tenant_templates.insert(summary.tenant_id, summary.tenant_bytes.clone()) {
            Some(existing) if existing != summary.tenant_bytes => {
                return Err(ClientAuthError::InvalidOperation);
            }
            _ => {}
        }
        let registered = state.registrations.get(&summary.client_id);
        if state.consumed_onboarding_packages.contains(application) != registered.is_some() {
            return Err(ClientAuthError::InvalidOperation);
        }
    }
    if populated {
        let non_package_clients = state
            .registrations
            .keys()
            .filter(|client| !package_clients.contains(*client))
            .cloned()
            .collect::<Vec<_>>();
        // The management client is the one non-package registration no approval created.
        let unapproved = non_package_clients
            .iter()
            .filter(|client| !state.registration_approved_clients.contains(*client))
            .count();
        if unapproved != 1 {
            return Err(ClientAuthError::InvalidOperation);
        }
        if !state
            .registration_approved_clients
            .iter()
            .all(|client| state.registrations.contains_key(client))
        {
            return Err(ClientAuthError::InvalidOperation);
        }
        let mut expected_eligible = package_clients;
        expected_eligible.extend(non_package_clients);
        if state.eligible_clients != expected_eligible
            || [policy.max_assertion_replays, policy.max_tokens]
                .into_iter()
                .any(|capacity| capacity < state.eligible_clients.len())
        {
            return Err(ClientAuthError::InvalidOperation);
        }
    }
    if state.registrations.len() != state.grants.len() {
        return Err(ClientAuthError::InvalidGrant);
    }
    for (client_id, registration) in &state.registrations {
        if client_id != &registration.client_id {
            return Err(ClientAuthError::InvalidRegistration);
        }
        validate_registration(registration)?;
        let grant = state
            .grants
            .get(client_id)
            .ok_or(ClientAuthError::InvalidGrant)?;
        validate_grant_pair(grant, registration)?;
    }
    if state
        .grants
        .keys()
        .any(|client_id| !state.registrations.contains_key(client_id))
    {
        return Err(ClientAuthError::InvalidGrant);
    }
    if state
        .application_authority
        .iter()
        .any(|(application, bytes)| {
            !valid_identifier(application)
                || bytes.is_empty()
                || bytes.len() > 1024 * 1024
                || !crate::consumer::application_authority_is_valid(bytes)
                || !state
                    .registrations
                    .values()
                    .any(|registration| registration.application_id == *application)
        })
        || state
            .consumed_onboarding_packages
            .iter()
            .any(|id| !valid_identifier(id))
    {
        return Err(ClientAuthError::InvalidGrant);
    }
    if state.replay.iter().any(|(key, replay)| {
        !valid_hex_digest(key) || !valid_identifier(&replay.client_id) || replay.expires_at == 0
    }) {
        return Err(ClientAuthError::InvalidOperation);
    }
    for (verifier, token) in &state.tokens {
        if !valid_hex_digest(verifier)
            || !valid_identifier(&token.client_id)
            || !valid_identifier(&token.workload_id)
            || !valid_identifier(&token.application_id)
            || !valid_identifier(&token.tenant_id)
            || !valid_identifier(&token.environment)
            || !valid_identifier(&token.audience)
            || !valid_identifier(&token.purpose)
            || token.scopes.is_empty()
            || token.scopes.len() > MAX_SCOPES
            || token.scopes.iter().any(|scope| !valid_identifier(scope))
            || token.scopes.iter().collect::<BTreeSet<_>>().len() != token.scopes.len()
            || token.client_epoch == 0
            || token.key_epoch == 0
            || token.mandate_epoch == 0
            || token.grant_epoch == 0
            || token.policy_root_epoch == 0
            || token.expires_at == 0
        {
            return Err(ClientAuthError::InvalidToken);
        }
    }
    let mut pending = 0_usize;
    let mut decided = 0_usize;
    for (request_id, request) in &state.registration_requests {
        if request_id != &request.request_id {
            return Err(ClientAuthError::InvalidOperation);
        }
        validate_restored_registration_request(request)?;
        if request.decision.is_some() {
            decided += 1;
        } else {
            pending += 1;
        }
    }
    if pending > MAX_PENDING_REGISTRATION_REQUESTS
        || decided > MAX_RETAINED_DECIDED_REGISTRATION_REQUESTS
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    let grant_ledger = owner_partition_ledger(state)?;
    if OwnerGrantLedger::partition_bytes(
        grant_ledger.total_bytes - grant_ledger.revision_bytes,
        grant_ledger.revision_bytes,
        state.owner_presentation_grants.len(),
        state.owner_grant_consent_revisions.len(),
    )
    .is_some_and(|partition| partition > crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES)
        || grant_ledger
            .scope_bytes
            .values()
            .any(|bytes| *bytes > crate::snapshot_capacity::MAX_OWNER_GRANT_APPLICATION_BYTES)
        || grant_ledger
            .tenant_bytes
            .values()
            .any(|bytes| *bytes > crate::snapshot_capacity::MAX_OWNER_GRANT_TENANT_BYTES)
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    Ok(grant_ledger)
}

pub(crate) fn valid_registration_text(value: &str, max: usize) -> bool {
    !value.is_empty() && value.len() <= max && !value.chars().any(char::is_control)
}

fn validate_restored_registration_request(
    request: &StoredRegistrationRequest,
) -> Result<(), ClientAuthError> {
    if !valid_identifier(&request.request_id)
        || !valid_identifier(&request.application_id)
        || request.application_id.len() > MAX_REGISTRATION_APPLICATION_ID_BYTES
        || !valid_identifier(&request.key_id)
        || VerifyingKey::from_bytes(&request.verifying_key).is_err()
        || !valid_registration_text(&request.contact, MAX_REGISTRATION_CONTACT_BYTES)
        || !valid_identifier(&request.filed_by_client_id)
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    if request.subjects.is_empty()
        || request.subjects.len() > MAX_REGISTRATION_SUBJECTS
        || request
            .subjects
            .iter()
            .any(|subject| !valid_identifier(subject))
        || request.subjects.iter().collect::<BTreeSet<_>>().len() != request.subjects.len()
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    let Some(decision) = request.decision.as_ref() else {
        return Ok(());
    };
    if !valid_identifier(&decision.decided_by_client_id)
        || !valid_identifier(&decision.operation_id)
        || decision
            .reason
            .as_ref()
            .is_some_and(|reason| !valid_registration_text(reason, MAX_REGISTRATION_REASON_BYTES))
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    match (
        decision.approved,
        decision.approved_client_id.as_ref(),
        decision.approved_workload_id.as_ref(),
        decision.tenant_id.as_ref(),
    ) {
        (true, Some(client), Some(workload), Some(tenant))
            if valid_identifier(client)
                && valid_identifier(workload)
                && valid_identifier(tenant) => {}
        (false, None, None, None) if decision.reason.is_some() => {}
        _ => return Err(ClientAuthError::InvalidOperation),
    }
    Ok(())
}

fn validate_restored_owner_grant(
    grant: &StoredOwnerPresentationGrant,
) -> Result<(), ClientAuthError> {
    if validate_idempotency_key(&grant.grant_id).is_err()
        || !valid_identifier(&grant.tenant_id)
        || !valid_identifier(&grant.application_id)
        || !valid_registration_text(&grant.subject, 512)
        || !valid_registration_text(&grant.recipient, 512)
        || grant.period_start > grant.period_end
        // A zero epoch can never be produced by the identity registry's checked
        // advance; a stored zero is a corrupt or hand-built binding.
        || grant.identity.as_ref().is_some_and(|identity| {
            identity.membership_epoch == 0 || identity.binding_epoch == 0
        })
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    Ok(())
}

/// Sealed-map key for one grant: `{tenant}\u{1f}{application}\u{1f}{grant_id}`. Tenant,
/// application and grant id all carry identifier profiles that refuse `\u{1f}`, so the
/// segments can never be spoofed across fields.
fn owner_grant_key(grant: &StoredOwnerPresentationGrant) -> String {
    format!(
        "{}\u{1f}{}\u{1f}{}",
        grant.tenant_id, grant.application_id, grant.grant_id
    )
}

fn owner_grant_scope_key(tenant_id: &str, application_id: &str) -> String {
    format!("{tenant_id}\u{1f}{application_id}")
}

/// Sealed-map key for the subject membership's consent ledger:
/// `{tenant}\u{1f}{application}\u{1f}{subject-handle}`. The handle is membership-scoped
/// text rather than an identifier; `parse_owner_grant_consent_key` is the only inverse.
fn owner_grant_consent_key(tenant_id: &str, application_id: &str, subject: &str) -> String {
    format!("{tenant_id}\u{1f}{application_id}\u{1f}{subject}")
}

/// Split a consent-ledger key back into `(tenant, application, subject)`. Tenant and
/// application never contain `\u{1f}` (identifier profile), so the first two splits are
/// exact; the subject handle may not contain `\u{1f}` by construction of
/// `owner_grant_consent_key`'s callers, and this parse refuses any third separator so a
/// forged key segment can never alias another membership.
fn parse_owner_grant_consent_key(key: &str) -> Option<(&str, &str, &str)> {
    let mut parts = key.split('\u{1f}');
    let tenant_id = parts.next()?;
    let application_id = parts.next()?;
    let subject = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    Some((tenant_id, application_id, subject))
}

/// Bytes one consent-ledger entry contributes to the canonical seal: the key serialized
/// as a JSON string plus `:` plus the revision's decimal digits. Same model as
/// `owner_grant_entry_bytes`; the revision's digit width changes when it crosses a
/// power of ten, so byte accounting recomputes on every advance.
fn owner_grant_revision_entry_bytes(key: &str, revision: u64) -> Result<usize, ClientAuthError> {
    let mut meter = crate::snapshot_capacity::Budget::new(usize::MAX);
    serde_json::to_writer(&mut meter, key)
        .and_then(|()| serde_json::to_writer(&mut meter, &revision))
        .map_err(|_| ClientAuthError::InvalidOperation)?;
    Ok(meter.used() + 1)
}

/// One caller-requested mutation of the owner-grant maps: the subject membership the CAS
/// fences, the serialized grant-entry bytes being added and removed. `grant_entry_added`
/// `Some` combined with a nonzero `grant_entry_removed` replaces the row in place;
/// `None` means pure removal (withdraw); `Some` with zero removed is insertion.
struct OwnerGrantDelta<'a> {
    tenant_id: &'a str,
    application_id: &'a str,
    subject: &'a str,
    expected_consent_revision: u64,
    grant_entry_added: Option<usize>,
    grant_entry_removed: usize,
}

/// Rebuild the scope/tenant byte ledgers over the whole grant partition — grant rows and
/// consent-revision entries alike — re-validating every key. Revision keys must parse
/// into valid tenant/application identifiers plus a subject that is plausible
/// registration text; anything else is a corrupt or foreign state. The revision map's
/// byte sum is tracked separately in `revision_bytes` so partition math can recover the
/// grant map's share.
fn owner_partition_ledger(state: &ClientAuthState) -> Result<OwnerGrantLedger, ClientAuthError> {
    let mut ledger = owner_grant_ledger(&state.owner_presentation_grants)?;
    for (key, revision) in &state.owner_grant_consent_revisions {
        let Some((tenant_id, application_id, subject)) = parse_owner_grant_consent_key(key) else {
            return Err(ClientAuthError::InvalidOperation);
        };
        if !valid_identifier(tenant_id)
            || !valid_identifier(application_id)
            || !valid_registration_text(subject, 512)
        {
            return Err(ClientAuthError::InvalidOperation);
        }
        let entry_bytes = owner_grant_revision_entry_bytes(key, *revision)?;
        *ledger
            .scope_bytes
            .entry(owner_grant_scope_key(tenant_id, application_id))
            .or_insert(0) += entry_bytes;
        *ledger.tenant_bytes.entry(tenant_id.to_owned()).or_insert(0) += entry_bytes;
        ledger.total_bytes += entry_bytes;
        ledger.revision_bytes += entry_bytes;
    }
    Ok(ledger)
}

/// Bytes one map entry contributes to the canonical seal: the key serialized as a JSON
/// string plus `:` plus the grant's own serialized object. The key is serialized, not
/// measured with `len()`: each `\u{1f}` separator escapes to six bytes on the wire.
fn owner_grant_entry_bytes(
    key: &str,
    grant: &StoredOwnerPresentationGrant,
) -> Result<usize, ClientAuthError> {
    let mut meter = crate::snapshot_capacity::Budget::new(usize::MAX);
    serde_json::to_writer(&mut meter, key)
        .and_then(|()| serde_json::to_writer(&mut meter, grant))
        .map_err(|_| ClientAuthError::InvalidOperation)?;
    Ok(meter.used() + 1)
}

/// Rebuild the scope/tenant byte ledgers restore carries forward, re-validating every key
/// and grant. Strict three-segment keys only: anything else is a corrupt or foreign state.
fn owner_grant_ledger(
    grants: &BTreeMap<String, StoredOwnerPresentationGrant>,
) -> Result<OwnerGrantLedger, ClientAuthError> {
    let mut ledger = OwnerGrantLedger::default();
    for (key, grant) in grants {
        if *key != owner_grant_key(grant) {
            return Err(ClientAuthError::InvalidOperation);
        }
        validate_restored_owner_grant(grant)?;
        let entry_bytes = owner_grant_entry_bytes(key, grant)?;
        *ledger
            .scope_bytes
            .entry(owner_grant_scope_key(
                &grant.tenant_id,
                &grant.application_id,
            ))
            .or_insert(0) += entry_bytes;
        *ledger
            .tenant_bytes
            .entry(grant.tenant_id.clone())
            .or_insert(0) += entry_bytes;
        ledger.total_bytes += entry_bytes;
    }
    Ok(ledger)
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 71
        && value.starts_with("sha256:")
        && value[7..]
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn valid_hex_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn validate_grant_pair(
    grant: &WorkloadGrant,
    registration: &RegisteredWorkloadClient,
) -> Result<(), ClientAuthError> {
    if grant.client_id != registration.client_id
        || grant.workload_id != registration.workload_id
        || grant.application_id != registration.application_id
        || grant.tenant_id != registration.tenant_id
        || grant.environment != registration.environment
        || !valid_identifier(&grant.audience)
        || !valid_identifier(&grant.purpose)
        || grant.scopes.is_empty()
        || grant.scopes.len() > MAX_SCOPES
        || grant.scopes.iter().any(|scope| !valid_identifier(scope))
        || grant.scopes.iter().collect::<BTreeSet<_>>().len() != grant.scopes.len()
        || grant.mandate_epoch == 0
        || grant.grant_epoch == 0
        || grant.policy_root_epoch == 0
        || grant.expires_at == 0
    {
        return Err(ClientAuthError::InvalidGrant);
    }
    Ok(())
}

fn ensure_current_authentication(
    authenticated: &AuthenticatedClient,
    registered: &RegisteredWorkloadClient,
) -> Result<(), ClientAuthError> {
    validate_registration(registered)?;
    if !registered.enabled {
        return Err(ClientAuthError::ClientDisabled);
    }
    if authenticated.client_id != registered.client_id
        || authenticated.client_epoch != registered.client_epoch
        || authenticated.key_epoch != registered.key_epoch
    {
        return Err(ClientAuthError::StaleAuthentication);
    }
    Ok(())
}

fn validate_grant(
    grant: &WorkloadGrant,
    current: CurrentAuthority<'_>,
    now: u64,
) -> Result<(), ClientAuthError> {
    if !current.grant_enabled {
        return Err(ClientAuthError::AuthorityRevoked);
    }
    if grant.client_id != current.registration.client_id
        || grant.workload_id != current.registration.workload_id
        || grant.application_id != current.registration.application_id
        || grant.tenant_id != current.registration.tenant_id
        || grant.environment != current.registration.environment
        || grant.mandate_epoch != current.mandate_epoch
        || grant.grant_epoch != current.grant_epoch
        || grant.policy_root_epoch != current.policy_root_epoch
        || !valid_identifier(&grant.audience)
        || !valid_identifier(&grant.purpose)
        || grant.scopes.is_empty()
        || grant.scopes.len() > MAX_SCOPES
        || grant.scopes.iter().any(|scope| !valid_identifier(scope))
        || grant.scopes.iter().collect::<BTreeSet<_>>().len() != grant.scopes.len()
        || grant.expires_at <= now
    {
        return Err(ClientAuthError::InvalidGrant);
    }
    Ok(())
}

fn valid_identifier(value: &str) -> bool {
    validate_consumer_identifier(value).is_ok()
}

fn replay_key(client_id: &str, jti: &str) -> String {
    encode_hex(&Sha256::digest(format!("{client_id}\0{jti}").as_bytes()))
}

fn token_verifier(token: &str) -> String {
    encode_hex(&Sha256::digest(token.as_bytes()))
}

fn valid_token_shape(token: &str) -> bool {
    token.len() == 68
        && token.starts_with("rt1_")
        && token[4..]
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

pub(crate) fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(char::from(HEX[usize::from(byte >> 4)]));
        output.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    output
}

fn decode_base64url(input: &str) -> Result<Vec<u8>, ClientAuthError> {
    // Same unpadded URL-safe engine the confidential-workload client uses to mint assertions.
    // Empty / padded / len%4==1 stay fail-closed here so JWT segment checks cannot depend on
    // crate error-variant mapping. This is not a claim that a parser bypass was found.
    if input.is_empty() || input.contains('=') || input.len() % 4 == 1 {
        return Err(ClientAuthError::InvalidBase64);
    }
    URL_SAFE_NO_PAD
        .decode(input)
        .map_err(|_| ClientAuthError::InvalidBase64)
}

#[cfg(test)]
mod wire_profile_tests {
    use super::*;
    use base64::Engine;
    use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};

    #[test]
    fn remediation_sec_risk_03_unpadded_base64url_matches_client_engine() {
        let payloads: &[&[u8]] = &[
            b"{}",
            br#"{"alg":"EdDSA","kid":"workload-key-7","typ":"JWT"}"#,
            &[0_u8; 64],
            &[0xff_u8; 32],
        ];
        for payload in payloads {
            let encoded = URL_SAFE_NO_PAD.encode(payload);
            assert!(
                !encoded.contains('='),
                "client engine must emit unpadded segments"
            );
            assert_eq!(
                decode_base64url(&encoded).unwrap_or_else(|error| {
                    panic!("canonical client encoding must decode: {error:?}")
                }),
                *payload
            );
        }

        let padded_standard = STANDARD.encode(b"{}");
        for invalid in ["", "A", "eA==", "e9", padded_standard.as_str()] {
            assert_eq!(
                decode_base64url(invalid),
                Err(ClientAuthError::InvalidBase64),
                "fixture {invalid:?}"
            );
        }
    }
}

#[cfg(test)]
mod retention_tests {
    #![allow(clippy::field_reassign_with_default, clippy::unwrap_used)]
    use super::*;

    fn policy() -> RetentionPolicy {
        RetentionPolicy {
            idempotency_max_age_seconds: 600,
            idempotency_max_future_skew_seconds: 10,
            replay_horizon_seconds: 610,
            max_assertion_replays: 2,
            max_tokens: 2,
        }
    }

    pub(super) fn install_manager_shape(state: &mut ClientAuthState) {
        let registration = RegisteredWorkloadClient {
            client_id: "client-one".to_owned(),
            token_endpoint_audience: "https://token.test".to_owned(),
            key_id: "key-one".to_owned(),
            verifying_key: [7; 32],
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: "workload-one".to_owned(),
            application_id: "application-one".to_owned(),
            tenant_id: "tenant-one".to_owned(),
            environment: "production".to_owned(),
            credential_reference: "credential-one".to_owned(),
        };
        let grant = WorkloadGrant {
            client_id: "client-one".to_owned(),
            workload_id: "workload-one".to_owned(),
            application_id: "application-one".to_owned(),
            tenant_id: "tenant-one".to_owned(),
            environment: "production".to_owned(),
            audience: "consumer-api".to_owned(),
            purpose: "submit".to_owned(),
            scopes: vec!["trust-submit".to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            expires_at: 1_000,
        };
        state.eligible_clients.insert("client-one".to_owned());
        state
            .registrations
            .insert("client-one".to_owned(), registration);
        state.grants.insert("client-one".to_owned(), grant);
    }

    #[test]
    fn restore_refuses_semantically_invalid_onboarding_packages() {
        let mut state = ClientAuthState::default();
        state.retention_policy = Some(policy());
        install_manager_shape(&mut state);
        state
            .onboarding_packages
            .insert("application-impossible".to_owned(), br#"{}"#.to_vec());
        assert_eq!(
            ClientAuthAuthority::restore(state).unwrap_err(),
            ClientAuthError::InvalidOperation
        );
    }

    #[test]
    fn idempotency_key_profile_has_exact_shared_boundaries() {
        assert!(validate_idempotency_key("a234567890123456789012").is_ok());
        assert!(validate_idempotency_key(&"z".repeat(MAX_IDEMPOTENCY_KEY_BYTES)).is_ok());
        for invalid in [
            "a23456789012345678901",
            "a2345678901234567890.2",
            "a2345678901234567890~2",
            "a2345678901234567890 2",
            "a2345678901234567890,2",
        ] {
            assert_eq!(
                validate_idempotency_key(invalid).unwrap_err(),
                ClientAuthError::InvalidOperation
            );
        }
        assert_eq!(
            validate_idempotency_key(&"z".repeat(MAX_IDEMPOTENCY_KEY_BYTES + 1)).unwrap_err(),
            ClientAuthError::InvalidOperation
        );
    }

    #[test]
    fn consumer_identifier_profile_is_exact_at_128_bytes() {
        assert!(validate_consumer_identifier("a").is_ok());
        assert!(validate_consumer_identifier(&"a".repeat(128)).is_ok());
        assert!(validate_consumer_identifier("a-b_c.d9").is_ok());
        for invalid in [
            "-leading",
            "trailing_",
            "has:colon",
            "has/slash",
            "has space",
            "é",
        ] {
            assert_eq!(
                validate_consumer_identifier(invalid).unwrap_err(),
                ClientAuthError::InvalidRegistration
            );
        }
        assert_eq!(
            validate_consumer_identifier(&"a".repeat(129)).unwrap_err(),
            ClientAuthError::InvalidRegistration
        );
    }

    #[test]
    fn retention_policy_refuses_unbounded_token_cardinality() {
        let mut unbounded = policy();
        unbounded.max_tokens = MAX_RETAINED_TOKENS + 1;
        assert_eq!(
            validate_retention_policy(&unbounded).unwrap_err(),
            ClientAuthError::InvalidOperation
        );

        // Cardinality is not a byte/memory budget. The owning service separately
        // counts all six authority encodings before staging and before sealing.
    }

    #[test]
    fn operation_window_preserves_time_boundaries_without_retaining_receipts() {
        let mut authority = ClientAuthAuthority::new();
        authority.state.retention_policy = Some(policy());
        assert_eq!(authority.prepare_operation(100, 100).unwrap(), 0);
        assert_eq!(authority.prepare_operation(111, 711).unwrap(), 101);
        assert_eq!(
            authority.prepare_operation(110, 711).unwrap_err(),
            ClientAuthError::OperationStale
        );
        assert_eq!(authority.prepare_operation(721, 711).unwrap(), 101);
        assert_eq!(
            authority.prepare_operation(722, 711).unwrap_err(),
            ClientAuthError::OperationStale
        );
        assert_eq!(
            authority.prepare_operation(710, 710).unwrap_err(),
            ClientAuthError::ClockRollback
        );
    }

    #[test]
    fn token_capacity_prunes_expiry_before_refusing_new_issuance() {
        let mut bounded = policy();
        bounded.max_tokens = 1;
        let mut authority = ClientAuthAuthority::new();
        authority.state.retention_policy = Some(bounded);
        let registration = RegisteredWorkloadClient {
            client_id: "client-one".to_owned(),
            token_endpoint_audience: "https://token.test".to_owned(),
            key_id: "key-one".to_owned(),
            verifying_key: [7; 32],
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: "workload-one".to_owned(),
            application_id: "application-one".to_owned(),
            tenant_id: "tenant-one".to_owned(),
            environment: "production".to_owned(),
            credential_reference: "credential-one".to_owned(),
        };
        let grant = WorkloadGrant {
            client_id: "client-one".to_owned(),
            workload_id: "workload-one".to_owned(),
            application_id: "application-one".to_owned(),
            tenant_id: "tenant-one".to_owned(),
            environment: "production".to_owned(),
            audience: "consumer-api".to_owned(),
            purpose: "submit".to_owned(),
            scopes: vec!["trust-submit".to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            expires_at: 1_000,
        };
        authority.register(registration, grant).unwrap();
        authority.state.tokens.insert(
            "a".repeat(64),
            TokenRecord {
                client_id: "client-one".to_owned(),
                workload_id: "workload-one".to_owned(),
                application_id: "application-one".to_owned(),
                tenant_id: "tenant-one".to_owned(),
                environment: "production".to_owned(),
                audience: "consumer-api".to_owned(),
                purpose: "submit".to_owned(),
                scopes: vec!["trust-submit".to_owned()],
                client_epoch: 1,
                key_epoch: 1,
                mandate_epoch: 1,
                grant_epoch: 1,
                policy_root_epoch: 1,
                expires_at: 100,
                revoked: false,
            },
        );
        let authenticated = AuthenticatedClient {
            client_id: "client-one".to_owned(),
            assertion_jti: "assertion-one".to_owned(),
            client_epoch: 1,
            key_epoch: 1,
        };
        authority
            .issue_registered_token(
                &authenticated,
                TokenEntropy::from_csprng([1; 32]).unwrap(),
                100,
            )
            .unwrap();
        assert_eq!(authority.state.tokens.len(), 1);
        assert_eq!(
            authority
                .issue_registered_token(
                    &authenticated,
                    TokenEntropy::from_csprng([2; 32]).unwrap(),
                    100,
                )
                .unwrap_err(),
            ClientAuthError::TokenCapacity
        );
    }

    #[test]
    fn register_refuses_a_second_client_on_an_occupied_tenant_application() {
        fn shape(
            client_id: &str,
            application_id: &str,
        ) -> (RegisteredWorkloadClient, WorkloadGrant) {
            (
                RegisteredWorkloadClient {
                    client_id: client_id.to_owned(),
                    token_endpoint_audience: "https://token.test".to_owned(),
                    key_id: format!("key-{client_id}"),
                    verifying_key: [7; 32],
                    enabled: true,
                    client_epoch: 1,
                    key_epoch: 1,
                    workload_id: format!("workload-{client_id}"),
                    application_id: application_id.to_owned(),
                    tenant_id: "tenant-one".to_owned(),
                    environment: "production".to_owned(),
                    credential_reference: format!("credential-{client_id}"),
                },
                WorkloadGrant {
                    client_id: client_id.to_owned(),
                    workload_id: format!("workload-{client_id}"),
                    application_id: application_id.to_owned(),
                    tenant_id: "tenant-one".to_owned(),
                    environment: "production".to_owned(),
                    audience: "consumer-api".to_owned(),
                    purpose: "submit".to_owned(),
                    scopes: vec!["trust-submit".to_owned()],
                    mandate_epoch: 1,
                    grant_epoch: 1,
                    policy_root_epoch: 1,
                    expires_at: 1_000,
                },
            )
        }
        let mut authority = ClientAuthAuthority::new();
        let (registration, grant) = shape("client-one", "application-one");
        authority.register(registration, grant).unwrap();

        let (registration, grant) = shape("client-two", "application-one");
        assert_eq!(
            authority.register(registration, grant),
            Err(ClientAuthError::RegistrationConflict),
            "a second client on the occupied (tenant, application) pair must refuse"
        );

        let (registration, grant) = shape("client-two", "application-two");
        assert!(
            authority.register(registration, grant).is_ok(),
            "a different application on the same tenant remains admissible"
        );
    }
}

#[cfg(test)]
mod registration_queue_tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn pending_request(request_id: &str, application_id: &str) -> StoredRegistrationRequest {
        StoredRegistrationRequest {
            request_id: request_id.to_owned(),
            application_id: application_id.to_owned(),
            key_id: "key-one".to_owned(),
            verifying_key: [7; 32],
            contact: "applicant@example.test".to_owned(),
            subjects: vec!["carol".to_owned()],
            filed_by_client_id: "client-filer".to_owned(),
            filed_at_unix_seconds: 1_000,
            decision: None,
        }
    }

    fn refusal(request_id: &str, decided_at: u64) -> StoredRegistrationDecision {
        StoredRegistrationDecision {
            approved: false,
            decided_by_client_id: "client-manager".to_owned(),
            decided_at_unix_seconds: decided_at,
            operation_id: format!("operation-{request_id}"),
            reason: Some("out of scope".to_owned()),
            approved_client_id: None,
            approved_workload_id: None,
            tenant_id: None,
        }
    }

    #[test]
    fn restore_refuses_version_8_with_queue_content() {
        let mut state = ClientAuthState {
            version: 8,
            ..ClientAuthState::default()
        };
        state.registration_requests.insert(
            "request-one".to_owned(),
            pending_request("request-one", "application-one"),
        );
        assert_eq!(
            ClientAuthAuthority::restore(state).unwrap_err(),
            ClientAuthError::UnsupportedStateVersion
        );
    }

    #[test]
    fn restore_refuses_invalid_queue_content() {
        let mut state = ClientAuthState::default();
        let mut bad = pending_request("request-one", "application-one");
        bad.application_id = "application-way-too-long-".to_owned() + &"a".repeat(64);
        state
            .registration_requests
            .insert("request-one".to_owned(), bad);
        assert_eq!(
            ClientAuthAuthority::restore(state).unwrap_err(),
            ClientAuthError::InvalidOperation
        );
    }

    #[test]
    fn queue_rejects_repeat_filing_and_prunes_oldest_decided() {
        let mut authority = ClientAuthAuthority::new();
        authority
            .insert_registration_request(pending_request("request-one", "application-one"))
            .unwrap();
        assert_eq!(
            authority
                .insert_registration_request(pending_request("request-one", "application-one")),
            Err(ClientAuthError::InvalidOperation)
        );
        for index in 0..=MAX_RETAINED_DECIDED_REGISTRATION_REQUESTS {
            let request_id = format!("request-{index:04}");
            authority
                .insert_registration_request(pending_request(
                    &request_id,
                    &format!("app-{index:04}"),
                ))
                .unwrap();
            authority
                .decide_registration_request(
                    &request_id,
                    refusal(&request_id, 2_000 + index as u64),
                )
                .unwrap();
        }
        assert_eq!(
            authority.registration_requests().count(),
            MAX_RETAINED_DECIDED_REGISTRATION_REQUESTS + 1
        );
        // The oldest decision pruned; the still-pending filing survives pruning.
        assert!(authority.registration_request("request-0000").is_none());
        assert!(authority.registration_request("request-one").is_some());
    }

    #[test]
    fn lapsed_pending_requests_prune_at_the_trusted_now_and_decided_ones_do_not() {
        let mut authority = ClientAuthAuthority::new();
        let filed_at = pending_request("request-old", "application-old").filed_at_unix_seconds;
        let lapse = filed_at + PENDING_REGISTRATION_REQUEST_TTL_SECONDS;
        authority
            .insert_registration_request(pending_request("request-old", "application-old"))
            .unwrap();
        let mut decided = pending_request("request-decided", "application-decided");
        decided.decision = Some(refusal("request-decided", filed_at + 1));
        authority.insert_registration_request(decided).unwrap();
        let mut fresh = pending_request("request-fresh", "application-fresh");
        fresh.filed_at_unix_seconds = filed_at + 1;
        authority.insert_registration_request(fresh).unwrap();

        authority.prune_lapsed_registration_requests(lapse - 1);
        assert_eq!(authority.pending_registration_request_count(), 2);
        assert!(authority.pending_registration_request_for_application("application-old"));

        authority.prune_lapsed_registration_requests(lapse);
        assert!(authority.registration_request("request-old").is_none());
        assert!(!authority.pending_registration_request_for_application("application-old"));
        assert!(authority.registration_request("request-decided").is_some());
        assert!(authority.registration_request("request-fresh").is_some());
        assert_eq!(authority.pending_registration_request_count(), 1);

        authority.prune_lapsed_registration_requests(u64::MAX);
        assert!(authority.registration_request("request-fresh").is_none());
        assert!(authority.registration_request("request-decided").is_some());
    }
}

#[cfg(test)]
mod owner_grant_isolation_tests {
    #![allow(clippy::field_reassign_with_default, clippy::unwrap_used)]
    use super::*;
    use crate::snapshot_capacity::{
        MAX_OWNER_GRANT_APPLICATION_BYTES, MAX_OWNER_GRANT_TENANT_BYTES,
        OWNER_GRANT_PARTITION_BYTES,
    };

    fn grant(application: &str, grant_id: &str, recipient: &str) -> StoredOwnerPresentationGrant {
        StoredOwnerPresentationGrant {
            grant_id: grant_id.to_owned(),
            tenant_id: "tenant".to_owned(),
            application_id: application.to_owned(),
            subject: "subject".to_owned(),
            purpose: crate::consumer::ContributionPurpose::LivingRecord,
            recipient: recipient.to_owned(),
            period_start: 10,
            period_end: 20,
            registered_at_unix_seconds: 100,
            identity: Some(StoredGrantIdentityBinding {
                membership_epoch: 1,
                binding_epoch: 1,
            }),
        }
    }

    /// Grant ids of fixed 128-byte width (the idempotency-key ceiling) make per-entry byte
    /// metering deterministic: quota pressure is exercised by repetition, since the
    /// subject/recipient text fields cap at 512 bytes each.
    fn wide_grant(application: &str, index: usize) -> StoredOwnerPresentationGrant {
        wide_grant_in("tenant", application, index)
    }

    /// Capacity probes give every grant its own subject so each insert is the first
    /// consent under that membership — `expected_consent_revision = 0` always matches
    /// and a fresh revision row costs only a few bytes per entry.
    fn wide_grant_in(
        tenant: &str,
        application: &str,
        index: usize,
    ) -> StoredOwnerPresentationGrant {
        let mut grant = grant(
            application,
            &format!("grant-{index:04}-{}", "k".repeat(117)),
            &"r".repeat(512),
        );
        grant.subject = format!("{index:08}{}", "s".repeat(504));
        grant.tenant_id = tenant.to_owned();
        grant
    }

    /// The matching predicate at a grant's canonical tuple and stored identity binding:
    /// the application segment binds the lookup key, the stored period must contain the
    /// queried one, and the epochs must equal the binding — so only the scope and
    /// membership instance that registered the grant can satisfy it.
    fn matches(authority: &ClientAuthAuthority, grant: &StoredOwnerPresentationGrant) -> bool {
        let identity = grant
            .identity
            .clone()
            .unwrap_or(StoredGrantIdentityBinding {
                membership_epoch: 1,
                binding_epoch: 1,
            });
        authority.matches_owner_presentation_grant(OwnerPresentationGrantQuery {
            tenant_id: &grant.tenant_id,
            application_id: &grant.application_id,
            subject: &grant.subject,
            grant_id: &grant.grant_id,
            purpose: grant.purpose,
            recipient: &grant.recipient,
            period: (grant.period_start, grant.period_end),
            membership_epoch: identity.membership_epoch,
            binding_epoch: identity.binding_epoch,
        })
    }

    #[test]
    fn grant_ids_are_scoped_per_application_and_replays_are_idempotent() {
        let mut authority = ClientAuthAuthority::new();
        let shared_id = "grant-0000000000000001";
        authority
            .insert_owner_presentation_grant(grant("application-a", shared_id, "recipient"), 0)
            .unwrap();
        // The same grant id under a second application is an independent registration.
        authority
            .insert_owner_presentation_grant(grant("application-b", shared_id, "recipient"), 0)
            .unwrap();
        // Byte-identical replay inside one scope replays as success, mutating nothing.
        authority
            .insert_owner_presentation_grant(grant("application-a", shared_id, "recipient"), 0)
            .unwrap();
        // The same id rebound inside one scope refuses; the sibling scope is unaffected.
        assert_eq!(
            authority.insert_owner_presentation_grant(
                grant("application-a", shared_id, "other-recipient"),
                0,
            ),
            Err(ClientAuthError::InvalidGrant)
        );
        assert_eq!(authority.state.owner_presentation_grants.len(), 2);
        let bound = grant("application-a", shared_id, "recipient");
        assert!(matches(&authority, &bound));
        assert!(matches(
            &authority,
            &grant("application-b", shared_id, "recipient")
        ));
        // Byte quotas are a second isolation axis — per scope, per tenant, and over the
        // whole partition — and no axis ever evicts a live grant. A grant id registered in
        // a third application under a different tuple never satisfies this scope's lookup.
        let foreign = grant("application-c", shared_id, "foreign-recipient");
        assert!(!matches(&authority, &foreign));
    }

    #[test]
    fn capacity_is_a_byte_partition_refusal_and_never_evicts() {
        let mut authority = ClientAuthAuthority::new();
        // ~1 KiB entries fill one (tenant, application) scope after ~250 inserts; the next
        // insert must refuse without displacing any admitted grant.
        let mut admitted = 0_usize;
        while authority
            .insert_owner_presentation_grant(wide_grant("application-a", admitted), 0)
            .is_ok()
        {
            admitted += 1;
            assert!(admitted <= 400, "scope quota must refuse well before this");
        }
        assert_eq!(
            authority.insert_owner_presentation_grant(wide_grant("application-a", admitted), 0),
            Err(ClientAuthError::OwnerGrantCapacity)
        );
        assert_eq!(authority.state.owner_presentation_grants.len(), admitted);
        // A sibling scope keeps its own byte budget.
        authority
            .insert_owner_presentation_grant(wide_grant("application-b", 0), 0)
            .unwrap();
        // Every admitted grant still matches — nothing was evicted under pressure.
        for index in 0..admitted {
            assert!(matches(&authority, &wide_grant("application-a", index)));
        }
        // The recorded ledger must not exceed the per-scope ceiling it enforced.
        let scope = owner_grant_scope_key("tenant", "application-a");
        assert!(authority.owner_grant_scope_bytes[&scope] <= MAX_OWNER_GRANT_APPLICATION_BYTES);
    }

    #[test]
    fn tenant_byte_capacity_saturation_spares_other_tenants() {
        let mut authority = ClientAuthAuthority::new();
        // Fill two application budgets, then consume their rounding remainder through a
        // third scope. A fresh scope in the saturated tenant must refuse while another
        // tenant still admits normally.
        let mut admitted = 0_usize;
        for application in ["application-a", "application-b", "application-c"] {
            while authority
                .insert_owner_presentation_grant(wide_grant(application, admitted), 0)
                .is_ok()
            {
                admitted += 1;
                assert!(admitted <= 500, "tenant quota must refuse well before this");
            }
        }
        assert_eq!(
            authority.insert_owner_presentation_grant(wide_grant("application-d", 0), 0),
            Err(ClientAuthError::OwnerGrantCapacity)
        );
        assert!(authority.owner_grant_tenant_bytes["tenant"] <= MAX_OWNER_GRANT_TENANT_BYTES);
        authority
            .insert_owner_presentation_grant(
                wide_grant_in("tenant-other", "application-other", 0),
                0,
            )
            .unwrap();
    }

    #[test]
    fn partition_byte_capacity_refuses_before_the_global_bound() {
        let mut authority = ClientAuthAuthority::new();
        // Fill each scope to its own ceiling — two scopes saturate a tenant, so tenants
        // rotate — then probe a fresh tenant: with zero scope and zero tenant bytes a
        // refusal can only come from the global byte budget.
        let mut probe = 0_usize;
        loop {
            let tenant = format!("tenant-{probe:02}");
            let application = format!("application-{probe:02}");
            match authority
                .insert_owner_presentation_grant(wide_grant_in(&tenant, &application, 0), 0)
            {
                Err(ClientAuthError::OwnerGrantCapacity) => break,
                Ok(_) => {}
                Err(error) => panic!("unexpected refusal for a fresh scope: {error:?}"),
            }
            let mut admitted = 1_usize;
            while authority
                .insert_owner_presentation_grant(wide_grant_in(&tenant, &application, admitted), 0)
                .is_ok()
            {
                admitted += 1;
                assert!(admitted <= 400);
            }
            probe += 1;
            assert!(
                probe <= 12,
                "the 1 MiB partition must refuse new scopes by then"
            );
        }
        assert!(probe > 0, "no scopes were admitted before the refusal");
        // The charged partition — framing and separators included — stays inside its bound.
        let charged = authority.owner_grant_partition_bytes().unwrap();
        assert!(charged <= OWNER_GRANT_PARTITION_BYTES);
    }

    #[test]
    fn restore_rekeys_version_nine_grants_and_enforces_new_keys() {
        // Revision 9 stored `{tenant}\u{1f}{grant_id}` keys and no identity binding;
        // restore migrates them into the application-bound key space exactly once and
        // leaves `identity` absent. An unbound grant keeps its bytes and stays
        // withdrawable, but satisfies no read: restore invents no epoch authority for it.
        let grant_id = "grant-0000000000000001";
        let mut state = ClientAuthState::default();
        state.version = 9;
        state.retention_policy = Some(state_policy());
        super::retention_tests::install_manager_shape(&mut state);
        let mut stored = grant("application-a", grant_id, "recipient");
        stored.identity = None;
        state
            .owner_presentation_grants
            .insert(format!("tenant\u{1f}{grant_id}"), stored.clone());
        let authority = ClientAuthAuthority::restore(state).unwrap();
        assert!(!matches(&authority, &stored));
        // The grant is retrievable under its migrated key for lifecycle management.
        let (inspected, revision) = authority.inspect_owner_presentation_grant(
            "tenant",
            "application-a",
            grant_id,
            "subject",
        );
        assert_eq!(inspected, Some(&stored));
        assert_eq!(revision, 0);

        // A v9 entry already carrying a foreign key shape refuses rather than be guessed.
        let mut corrupt = ClientAuthState::default();
        corrupt.version = 9;
        corrupt.retention_policy = Some(state_policy());
        super::retention_tests::install_manager_shape(&mut corrupt);
        corrupt.owner_presentation_grants.insert(
            format!("tenant\u{1f}application-a\u{1f}{grant_id}"),
            grant("application-a", grant_id, "recipient"),
        );
        assert_eq!(
            ClientAuthAuthority::restore(corrupt).unwrap_err(),
            ClientAuthError::UnsupportedStateVersion
        );

        // Under the current revision a two-segment key is corrupt, not legacy.
        let mut wrong_key = ClientAuthState::default();
        wrong_key.retention_policy = Some(state_policy());
        super::retention_tests::install_manager_shape(&mut wrong_key);
        wrong_key.owner_presentation_grants.insert(
            format!("tenant\u{1f}{grant_id}"),
            grant("application-a", grant_id, "recipient"),
        );
        assert_eq!(
            ClientAuthAuthority::restore(wrong_key).unwrap_err(),
            ClientAuthError::InvalidOperation
        );
    }

    #[test]
    fn restore_refuses_over_quota_partitions_and_version_eight_grants() {
        // Version 8 cannot have grants at all.
        let mut legacy = ClientAuthState::default();
        legacy.version = 8;
        let seeded = grant("application-a", "grant-0000000000000001", "recipient");
        legacy
            .owner_presentation_grants
            .insert(owner_grant_key(&seeded), seeded);
        assert_eq!(
            ClientAuthAuthority::restore(legacy).unwrap_err(),
            ClientAuthError::UnsupportedStateVersion
        );

        // A snapshot carrying more scope bytes than admission could ever have produced is
        // refused rather than silently inheriting the overage.
        let mut over_scope = ClientAuthState::default();
        over_scope.retention_policy = Some(state_policy());
        super::retention_tests::install_manager_shape(&mut over_scope);
        for index in 0..400 {
            let oversized = wide_grant("application-a", index);
            over_scope
                .owner_presentation_grants
                .insert(owner_grant_key(&oversized), oversized);
        }
        assert_eq!(
            ClientAuthAuthority::restore(over_scope).unwrap_err(),
            ClientAuthError::InvalidOperation
        );
    }

    #[test]
    fn partition_view_reproduces_the_seal_bytes_exactly() {
        // Empty: the view omits the skipped member, so it must be byte-identical.
        let empty = ClientAuthAuthority::new();
        let mut plain = Vec::new();
        empty.write_snapshot_view(&mut plain).unwrap();
        let mut full = Vec::new();
        empty.write_snapshot(&mut full).unwrap();
        assert_eq!(plain, full);
        assert_eq!(empty.owner_grant_partition_bytes(), None);
        let mut partition = Vec::new();
        empty
            .write_snapshot_grant_partition(&mut partition)
            .unwrap();
        assert!(partition.is_empty());

        // Non-empty: view + the two partition members reconstruct the seal.
        let mut authority = ClientAuthAuthority::new();
        authority
            .insert_owner_presentation_grant(
                grant("application-a", "grant-0000000000000001", "recipient"),
                0,
            )
            .unwrap();
        authority
            .insert_owner_presentation_grant(
                grant("application-b", "grant-0000000000000002", "recipient"),
                0,
            )
            .unwrap();
        let mut ordinary = Vec::new();
        authority.write_snapshot_view(&mut ordinary).unwrap();
        let grants_map = serde_json::to_vec(&authority.state.owner_presentation_grants).unwrap();
        let revisions_map =
            serde_json::to_vec(&authority.state.owner_grant_consent_revisions).unwrap();
        // The partition writer concatenates both map payloads for metering.
        let mut map = Vec::new();
        authority.write_snapshot_grant_partition(&mut map).unwrap();
        let mut both = grants_map.clone();
        both.extend_from_slice(&revisions_map);
        assert_eq!(map, both);
        let mut expected = ordinary.clone();
        expected.pop(); // drop the closing `}`
        expected.extend_from_slice(b",\"owner_presentation_grants\":");
        expected.extend_from_slice(&grants_map);
        expected.extend_from_slice(b",\"owner_grant_consent_revisions\":");
        expected.extend_from_slice(&revisions_map);
        expected.push(b'}');
        let mut sealed = Vec::new();
        authority.write_snapshot(&mut sealed).unwrap();
        assert_eq!(sealed, expected);
        assert_eq!(
            authority.owner_grant_partition_bytes(),
            Some(expected.len() - ordinary.len())
        );
    }

    fn state_policy() -> RetentionPolicy {
        RetentionPolicy {
            idempotency_max_age_seconds: 600,
            idempotency_max_future_skew_seconds: 10,
            replay_horizon_seconds: 610,
            max_assertion_replays: 2,
            max_tokens: 2,
        }
    }
}
