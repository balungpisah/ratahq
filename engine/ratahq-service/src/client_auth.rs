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
use ratahq_state::{CowMap, CowSet, Depth};
use ratahq_store::{
    ContributionChainHead, ContributionProjectionFields, ContributionRecordKind,
    ContributionRecordWrite, check_contribution_record, contribution_chain_genesis_sha256,
    contribution_chain_step_sha256, contribution_record_sha256,
};
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};

pub use ratahq_contract::{
    CLIENT_ASSERTION_TYPE, MAX_CONSUMER_IDENTIFIER_BYTES, MAX_IDEMPOTENCY_KEY_BYTES,
    MIN_IDEMPOTENCY_KEY_BYTES,
};
const MAX_ASSERTION_LIFETIME_SECONDS: u64 = 300;
/// Future-`iat` leeway absorbing a client clock running slightly ahead of the service
/// clock. `exp` stays strict and the lifetime is still bounded in both directions.
const MAX_ASSERTION_IAT_FUTURE_SKEW_SECONDS: u64 = 30;
const MAX_TOKEN_LIFETIME_SECONDS: u64 = 600;
const MAX_ASSERTION_BYTES: usize = 8 * 1024;
const MAX_SCOPES: usize = 32;
const MAX_IDEMPOTENCY_AGE_SECONDS: u64 = 7 * 24 * 60 * 60;
const MAX_IDEMPOTENCY_FUTURE_SKEW_SECONDS: u64 = 5 * 60;
const MAX_REPLAY_HORIZON_SECONDS: u64 =
    MAX_IDEMPOTENCY_AGE_SECONDS + MAX_IDEMPOTENCY_FUTURE_SKEW_SECONDS;
/// The only sealed client-authority version restore accepts. Version 12 carried the
/// `eligible_clients` set and a per-token `revoked` flag; it is refused, not migrated.
pub(crate) const CLIENT_AUTH_STATE_VERSION: u8 = 13;
/// Fairness bounds of design section 6 and lead decision 7: one client cannot crowd out
/// another, and each client's retained tokens and replay entries are bounded.
pub const DEFAULT_MAX_LIVE_TOKENS_PER_CLIENT: usize = 1_024;
pub const DEFAULT_MAX_LIVE_ASSERTIONS_PER_CLIENT: usize = 512;
/// Expired token or replay entries removed per commit and collection (a per-request bound).
/// An expired entry is refused whether or not it is still retained.
const PRUNE_BATCH: usize = 64;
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
/// Open (pending and unexpired) dual-control identity proposals the service holds at once.
pub const MAX_OPEN_IDENTITY_PROPOSALS: usize = 64;
/// Open identity proposals one adjudicator may hold, so no single proposer can fill the
/// global bound and lock the others out.
pub const MAX_OPEN_IDENTITY_PROPOSALS_PER_PROPOSER: usize = 16;
/// Closed (decided or expired) identity proposals retained for reads; older ones are pruned,
/// and the operation ledger and business history keep the audit trail.
pub const MAX_RETAINED_CLOSED_IDENTITY_PROPOSALS: usize = 256;
/// Fixed lifetime of a dual-control identity proposal: an approval must come within it.
pub const IDENTITY_PROPOSAL_TTL_SECONDS: u64 = 7 * 24 * 60 * 60;
/// Application identifiers admitted in registration filings. The service derives credential,
/// client, workload, quota, evidence-epoch, policy-scope, authority-group and issuer names
/// from it, so headroom below the 128-byte identifier ceiling is structural, not cosmetic.
pub(crate) const MAX_REGISTRATION_APPLICATION_ID_BYTES: usize = 64;
pub(crate) const MAX_REGISTRATION_SUBJECTS: usize = 8;
pub(crate) const MAX_REGISTRATION_CONTACT_BYTES: usize = 256;
pub(crate) const MAX_REGISTRATION_REASON_BYTES: usize = 512;

/// Canonical opaque consumer idempotency-key profile shared by transport and service.
pub fn validate_idempotency_key(value: &str) -> Result<(), ClientAuthError> {
    if !ratahq_contract::valid_idempotency_key(value) {
        return Err(ClientAuthError::InvalidOperation);
    }
    Ok(())
}

/// Canonical configured/workload identifier profile. Transport paths and schemas use this same
/// grammar so an identifier admitted at the edge cannot be refused only after authentication.
pub fn validate_consumer_identifier(value: &str) -> Result<(), ClientAuthError> {
    if !ratahq_contract::valid_consumer_identifier(value) {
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

impl WorkloadGrant {
    /// Whether this is `configured`, unchanged or with its end moved later by a renewal. The
    /// setup files keep the first end; the stored, later one is what counts.
    fn is_grant_or_its_renewal(&self, configured: &Self) -> bool {
        self.expires_at >= configured.expires_at
            && *self
                == Self {
                    expires_at: self.expires_at,
                    ..configured.clone()
                }
    }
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

/// The frozen payload of one dual-control identity proposal. Approval applies exactly this.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(
    deny_unknown_fields,
    tag = "kind",
    content = "payload",
    rename_all = "kebab-case"
)]
pub enum IdentityProposalPayload {
    Merge(ratahq_identity::MergeAuthorization),
    Split(ratahq_identity::SplitAuthorization),
}

impl IdentityProposalPayload {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Merge(_) => "merge",
            Self::Split(_) => "split",
        }
    }

    pub fn case(&self) -> &ratahq_identity::domain::ResolutionCaseId {
        match self {
            Self::Merge(merge) => &merge.case,
            Self::Split(split) => &split.case,
        }
    }

    /// `sha256:` digest of the payload's canonical bytes, frozen at proposal time.
    pub fn digest(&self) -> String {
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        format!("sha256:{:x}", Sha256::digest(bytes))
    }
}

/// How a dual-control identity proposal ended.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum IdentityProposalOutcome {
    Approved,
    Withdrawn,
    Refused,
}

impl IdentityProposalOutcome {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::Withdrawn => "withdrawn",
            Self::Refused => "refused",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredIdentityProposalDecision {
    pub outcome: IdentityProposalOutcome,
    pub decided_by_client_id: String,
    pub reason_class: String,
    pub decided_at_unix_seconds: u64,
    pub operation_id: String,
}

/// One dual-control identity proposal: proposed by one adjudicator, decided by another
/// (approve or refuse) or withdrawn by its proposer, or expired.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredIdentityProposal {
    pub proposal_id: String,
    pub payload: IdentityProposalPayload,
    pub payload_digest: String,
    pub proposer_client_id: String,
    /// The proposer's client epoch when it proposed. Disabling an adjudicator advances its
    /// client epoch, so a proposal whose proposer was revoked afterwards is not approvable.
    pub proposer_client_epoch: u64,
    pub proposer_reason_class: String,
    pub created_at_unix_seconds: u64,
    pub expires_at_unix_seconds: u64,
    pub decision: Option<StoredIdentityProposalDecision>,
}

impl StoredIdentityProposal {
    /// Pending, not yet decided, at the trusted `now`.
    pub fn is_open_at(&self, now: u64) -> bool {
        self.decision.is_none() && now < self.expires_at_unix_seconds
    }

    pub fn state_at(&self, now: u64) -> &'static str {
        match &self.decision {
            Some(decision) => decision.outcome.as_token(),
            None if now >= self.expires_at_unix_seconds => "expired",
            None => "pending",
        }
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

/// The sealed client authority, version 13. Serialised in sorted key order, so its bytes are
/// those of the ordered maps it replaced. The derived indexes of [`ClientAuthAuthority`] are
/// not part of it and are rebuilt by every restore.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClientAuthState {
    version: u8,
    retention_policy: Option<RetentionPolicy>,
    clock_high_water_unix_seconds: u64,
    #[serde(deserialize_with = "cow::map_three")]
    registrations: CowMap<String, RegisteredWorkloadClient>,
    #[serde(deserialize_with = "cow::map_three")]
    grants: CowMap<String, WorkloadGrant>,
    #[serde(with = "cow::byte_map_two")]
    application_authority: CowMap<String, Vec<u8>>,
    #[serde(with = "cow::byte_map_one")]
    onboarding_packages: CowMap<String, Vec<u8>>,
    /// Constant-size witness over append-only contribution rows stored with each revision.
    contribution_chain: ContributionChain,
    consumed_onboarding_packages: CowSet<String>,
    #[serde(deserialize_with = "cow::map_three")]
    replay: CowMap<String, ReplayRecord>,
    #[serde(deserialize_with = "cow::map_three")]
    tokens: CowMap<String, TokenRecord>,
    #[serde(default)]
    registration_requests: CowMap<String, StoredRegistrationRequest>,
    /// Clients created by registration approval. Unlike queue rows this set never prunes: it
    /// tells restore which non-package registrations are legitimate authority.
    #[serde(default = "cow::set_two", deserialize_with = "cow::set_two_from")]
    registration_approved_clients: CowSet<String>,
    /// Clients installed at startup as the separately accountable identity adjudicator. They
    /// are the only registrations whose grant may carry the identity-adjudication scope, and
    /// no management, onboarding or registration path can create or retarget one. Omitted
    /// from the seal when empty.
    #[serde(default, skip_serializing_if = "CowSet::is_empty")]
    adjudication_clients: CowSet<String>,
    /// Dual-control identity merge and split proposals, keyed by proposal id. Omitted from the
    /// seal when empty.
    #[serde(default, skip_serializing_if = "CowMap::is_empty")]
    identity_proposals: CowMap<String, StoredIdentityProposal>,
    /// Verifying keys of adjudicators that were rotated away or disabled. No client, adjudicator
    /// or ordinary, may register or rotate to one again. Omitted from the seal when empty.
    #[serde(
        default = "cow::set_two",
        deserialize_with = "cow::set_two_from",
        skip_serializing_if = "CowSet::is_empty"
    )]
    retired_adjudicator_keys: CowSet<[u8; 32]>,
}

/// Depths of the copy-on-write collections (design section 1): population-scale ones at
/// [`Depth::Three`], administrative ones smaller, and the serde glue that keeps them there.
pub(crate) mod cow {
    use super::*;

    pub(crate) fn map_three<'de, D, K, V>(deserializer: D) -> Result<CowMap<K, V>, D::Error>
    where
        D: Deserializer<'de>,
        K: Ord + std::hash::Hash + Clone + Deserialize<'de>,
        V: Clone + Deserialize<'de>,
    {
        CowMap::deserialize_with_depth(deserializer, Depth::Three)
    }

    pub(crate) fn set_two<K>() -> CowSet<K> {
        CowSet::with_depth(Depth::Two)
    }

    pub(crate) fn set_two_from<'de, D, K>(deserializer: D) -> Result<CowSet<K>, D::Error>
    where
        D: Deserializer<'de>,
        K: Ord + std::hash::Hash + Clone + Deserialize<'de>,
    {
        CowSet::deserialize_with_depth(deserializer, Depth::Two)
    }

    pub(crate) mod byte_map_one {
        use super::*;

        pub(crate) use crate::sealed_bytes::byte_map::serialize;

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<CowMap<String, Vec<u8>>, D::Error> {
            crate::sealed_bytes::byte_map::deserialize_with_depth(deserializer, Depth::One)
        }
    }

    pub(crate) mod byte_map_two {
        use super::*;

        pub(crate) use crate::sealed_bytes::byte_map::serialize;

        pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<CowMap<String, Vec<u8>>, D::Error> {
            crate::sealed_bytes::byte_map::deserialize_with_depth(deserializer, Depth::Two)
        }
    }
}

impl Default for ClientAuthState {
    fn default() -> Self {
        Self {
            version: CLIENT_AUTH_STATE_VERSION,
            retention_policy: Some(RetentionPolicy {
                idempotency_max_age_seconds: MAX_IDEMPOTENCY_AGE_SECONDS,
                idempotency_max_future_skew_seconds: MAX_IDEMPOTENCY_FUTURE_SKEW_SECONDS,
                replay_horizon_seconds: MAX_REPLAY_HORIZON_SECONDS,
                max_live_assertions_per_client: DEFAULT_MAX_LIVE_ASSERTIONS_PER_CLIENT,
                max_live_tokens_per_client: DEFAULT_MAX_LIVE_TOKENS_PER_CLIENT,
            }),
            clock_high_water_unix_seconds: 0,
            registrations: CowMap::with_depth(Depth::Three),
            grants: CowMap::with_depth(Depth::Three),
            application_authority: CowMap::with_depth(Depth::Two),
            onboarding_packages: CowMap::with_depth(Depth::One),
            contribution_chain: ContributionChain::default(),
            consumed_onboarding_packages: CowSet::with_depth(Depth::One),
            replay: CowMap::with_depth(Depth::Three),
            tokens: CowMap::with_depth(Depth::Three),
            registration_requests: CowMap::with_depth(Depth::One),
            registration_approved_clients: CowSet::with_depth(Depth::Two),
            adjudication_clients: CowSet::with_depth(Depth::One),
            identity_proposals: CowMap::with_depth(Depth::One),
            retired_adjudicator_keys: CowSet::with_depth(Depth::Two),
        }
    }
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

/// One issued token. Immutable after insert (design section 6): a token is invalidated only by
/// the registration and grant epochs it records, and is refused once expired whether or not it
/// is still retained.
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
///
/// Tokens and assertion-replay entries are bounded per client only (R8 phase 6): there is no
/// global cap. The retired fields `max_tokens` and `max_assertion_replays` are unknown fields
/// now, so a configuration or a stored policy row that still names them is refused at decode.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RetentionPolicy {
    pub idempotency_max_age_seconds: u64,
    pub idempotency_max_future_skew_seconds: u64,
    pub replay_horizon_seconds: u64,
    /// Retained assertion-replay entries one client may hold. Omitted from the seal at its
    /// default, [`DEFAULT_MAX_LIVE_ASSERTIONS_PER_CLIENT`].
    #[serde(
        default = "default_max_live_assertions_per_client",
        skip_serializing_if = "is_default_max_live_assertions_per_client"
    )]
    pub max_live_assertions_per_client: usize,
    /// Retained tokens one client may hold. Omitted from the seal at its default,
    /// [`DEFAULT_MAX_LIVE_TOKENS_PER_CLIENT`].
    #[serde(
        default = "default_max_live_tokens_per_client",
        skip_serializing_if = "is_default_max_live_tokens_per_client"
    )]
    pub max_live_tokens_per_client: usize,
}

fn default_max_live_assertions_per_client() -> usize {
    DEFAULT_MAX_LIVE_ASSERTIONS_PER_CLIENT
}

fn default_max_live_tokens_per_client() -> usize {
    DEFAULT_MAX_LIVE_TOKENS_PER_CLIENT
}

fn is_default_max_live_assertions_per_client(value: &usize) -> bool {
    *value == DEFAULT_MAX_LIVE_ASSERTIONS_PER_CLIENT
}

fn is_default_max_live_tokens_per_client(value: &usize) -> bool {
    *value == DEFAULT_MAX_LIVE_TOKENS_PER_CLIENT
}

/// The client authority: the sealed state, the indexes derived from it, and the contribution
/// records staged by the current command (transient, never sealed and never a row).
#[derive(Clone)]
pub struct ClientAuthAuthority {
    state: ClientAuthState,
    indexes: ClientAuthIndexes,
    pending_records: Vec<ContributionRecordWrite>,
}

/// The sealed state and the staged records; the indexes are a function of the state.
impl fmt::Debug for ClientAuthAuthority {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClientAuthAuthority")
            .field("state", &self.state)
            .field("pending_records", &self.pending_records)
            .finish_non_exhaustive()
    }
}

/// By the sealed state and the staged records; the indexes are a function of the state.
impl PartialEq for ClientAuthAuthority {
    fn eq(&self, other: &Self) -> bool {
        self.state == other.state && self.pending_records == other.pending_records
    }
}

impl Eq for ClientAuthAuthority {}

/// Indexes derived from [`ClientAuthState`], never serialised and rebuilt by every restore and
/// row load (design section 6, "Pruning"). Expiry buckets hold every retained token or replay
/// entry under its expiry second; `*_oldest` is a lower bound on every bucket key, which is
/// where the next prune starts. Counters hold each client's retained entries.
#[derive(Clone, Debug, Eq, PartialEq)]
struct ClientAuthIndexes {
    token_expiry: CowMap<u64, BTreeSet<String>>,
    token_oldest: u64,
    replay_expiry: CowMap<u64, BTreeSet<String>>,
    replay_oldest: u64,
    client_token_expiry: CowMap<String, CowMap<u64, BTreeSet<String>>>,
    client_replay_expiry: CowMap<String, CowMap<u64, BTreeSet<String>>>,
    tokens_by_client: CowMap<String, usize>,
    replays_by_client: CowMap<String, usize>,
    /// application id → `(tenant, client)` of each registration that holds it.
    applications: CowMap<String, BTreeSet<(String, String)>>,
}

impl Default for ClientAuthIndexes {
    fn default() -> Self {
        Self {
            token_expiry: CowMap::with_depth(Depth::Two),
            token_oldest: 0,
            replay_expiry: CowMap::with_depth(Depth::Two),
            replay_oldest: 0,
            client_token_expiry: CowMap::with_depth(Depth::Two),
            client_replay_expiry: CowMap::with_depth(Depth::Two),
            tokens_by_client: CowMap::with_depth(Depth::Two),
            replays_by_client: CowMap::with_depth(Depth::Two),
            applications: CowMap::with_depth(Depth::Three),
        }
    }
}

fn bucket_insert(buckets: &mut CowMap<u64, BTreeSet<String>>, second: u64, key: &str) {
    buckets
        .get_or_insert_with(second, BTreeSet::new)
        .insert(key.to_owned());
}

fn bucket_remove(buckets: &mut CowMap<u64, BTreeSet<String>>, second: u64, key: &str) {
    let emptied = buckets.get_mut(&second).is_some_and(|bucket| {
        bucket.remove(key);
        bucket.is_empty()
    });
    if emptied {
        buckets.remove(&second);
    }
}

fn client_bucket_insert(
    by_client: &mut CowMap<String, CowMap<u64, BTreeSet<String>>>,
    client_id: &str,
    second: u64,
    key: &str,
) {
    let buckets =
        by_client.get_or_insert_with(client_id.to_owned(), || CowMap::with_depth(Depth::One));
    bucket_insert(buckets, second, key);
    buckets.take_dirty();
}

fn client_bucket_remove(
    by_client: &mut CowMap<String, CowMap<u64, BTreeSet<String>>>,
    client_id: &str,
    second: u64,
    key: &str,
) {
    let emptied = by_client.get_mut(client_id).is_some_and(|buckets| {
        bucket_remove(buckets, second, key);
        buckets.take_dirty();
        buckets.is_empty()
    });
    if emptied {
        by_client.remove(client_id);
    }
}

fn count_up(counts: &mut CowMap<String, usize>, client: &str) {
    *counts.get_or_insert_with(client.to_owned(), || 0) += 1;
}

fn count_down(counts: &mut CowMap<String, usize>, client: &str) {
    let emptied = counts.get_mut(client).is_some_and(|count| {
        *count = count.saturating_sub(1);
        *count == 0
    });
    if emptied {
        counts.remove(client);
    }
}

impl ClientAuthIndexes {
    /// Every index from the state alone; the buckets' lower bounds are their exact minimum.
    fn rebuild(state: &ClientAuthState) -> Self {
        let mut indexes = Self::default();
        // Order-insensitive folds: every index is a set or a count keyed by the record.
        for (verifier, token) in state.scan_tokens() {
            indexes.add_token(verifier, token);
        }
        for (key, replay) in state.replay.unordered_iter() {
            indexes.add_replay(key, replay);
        }
        for (_, registration) in state.registrations.unordered_iter() {
            indexes.add_registration(registration);
        }
        indexes.token_oldest = indexes
            .token_expiry
            .unordered_iter()
            .map(|(second, _)| *second)
            .min()
            .unwrap_or(0);
        indexes.replay_oldest = indexes
            .replay_expiry
            .unordered_iter()
            .map(|(second, _)| *second)
            .min()
            .unwrap_or(0);
        indexes.forget_touches();
        indexes
    }

    fn add_token(&mut self, verifier: &str, token: &TokenRecord) {
        bucket_insert(&mut self.token_expiry, token.expires_at, verifier);
        client_bucket_insert(
            &mut self.client_token_expiry,
            &token.client_id,
            token.expires_at,
            verifier,
        );
        self.token_oldest = self.token_oldest.min(token.expires_at);
        count_up(&mut self.tokens_by_client, &token.client_id);
    }

    fn remove_token(&mut self, verifier: &str, token: &TokenRecord) {
        bucket_remove(&mut self.token_expiry, token.expires_at, verifier);
        client_bucket_remove(
            &mut self.client_token_expiry,
            &token.client_id,
            token.expires_at,
            verifier,
        );
        count_down(&mut self.tokens_by_client, &token.client_id);
    }

    fn add_replay(&mut self, key: &str, replay: &ReplayRecord) {
        bucket_insert(&mut self.replay_expiry, replay.expires_at, key);
        client_bucket_insert(
            &mut self.client_replay_expiry,
            &replay.client_id,
            replay.expires_at,
            key,
        );
        self.replay_oldest = self.replay_oldest.min(replay.expires_at);
        count_up(&mut self.replays_by_client, &replay.client_id);
    }

    fn remove_replay(&mut self, key: &str, replay: &ReplayRecord) {
        bucket_remove(&mut self.replay_expiry, replay.expires_at, key);
        client_bucket_remove(
            &mut self.client_replay_expiry,
            &replay.client_id,
            replay.expires_at,
            key,
        );
        count_down(&mut self.replays_by_client, &replay.client_id);
    }

    fn add_registration(&mut self, registration: &RegisteredWorkloadClient) {
        self.applications
            .get_or_insert_with(registration.application_id.clone(), BTreeSet::new)
            .insert((
                registration.tenant_id.clone(),
                registration.client_id.clone(),
            ));
    }

    fn retained_tokens_of(&self, client_id: &str) -> usize {
        self.tokens_by_client.get(client_id).copied().unwrap_or(0)
    }

    fn retained_replays_of(&self, client_id: &str) -> usize {
        self.replays_by_client.get(client_id).copied().unwrap_or(0)
    }

    /// Index touches are never rows, so they are dropped after every command.
    fn forget_touches(&mut self) {
        self.token_expiry.take_dirty();
        self.replay_expiry.take_dirty();
        self.client_token_expiry.take_dirty();
        self.client_replay_expiry.take_dirty();
        self.tokens_by_client.take_dirty();
        self.replays_by_client.take_dirty();
        self.applications.take_dirty();
    }
}

#[cfg(test)]
thread_local! {
    /// Test-only: token-map lookups and full token-map walks on this thread, so the
    /// authorization fast path can be shown to do the first a bounded number of times and the
    /// second never.
    static TOKEN_LOOKUPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static TOKEN_SCANS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl ClientAuthState {
    fn token(&self, verifier: &str) -> Option<&TokenRecord> {
        #[cfg(test)]
        TOKEN_LOOKUPS.with(|count| count.set(count.get() + 1));
        self.tokens.get(verifier)
    }

    /// Every retained token, in an order that differs between processes. The only way the
    /// token map is walked; callers needing order sort.
    fn scan_tokens(&self) -> impl Iterator<Item = (&String, &TokenRecord)> {
        #[cfg(test)]
        TOKEN_SCANS.with(|count| count.set(count.get() + 1));
        self.tokens.unordered_iter()
    }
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
        self.command(|this| {
            this.stage_contribution_record_now(
                kind,
                record_key,
                scope_key,
                record_bytes,
                projection,
            )
        })
    }

    fn stage_contribution_record_now(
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

    pub(crate) fn has_pending_records(&self) -> bool {
        !self.pending_records.is_empty()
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
            indexes: ClientAuthIndexes::default(),
            pending_records: Vec::new(),
        }
    }

    /// Every public mutating entry point runs through here. A refusal returns the state and its
    /// indexes to their pre-command values, so a refused command writes nothing (design section
    /// 2: undo is dropping the working copy). Under test, a successful command's targeted change
    /// set must equal the full row diff, its derived indexes a fresh rebuild, and the row loader
    /// its restore (`client_auth_rows`).
    fn command<T>(
        &mut self,
        run: impl FnOnce(&mut Self) -> Result<T, ClientAuthError>,
    ) -> Result<T, ClientAuthError> {
        let (state, indexes) = (self.state.clone(), self.indexes.clone());
        #[cfg(test)]
        let before = self.clone();
        let outcome = run(self);
        if outcome.is_err() {
            self.state = state;
            self.indexes = indexes;
        }
        self.indexes.forget_touches();
        #[cfg(test)]
        self.assert_change_capture(&before, outcome.as_ref().err());
        outcome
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

    /// The one validation path of both the sealed restore and the row loader: every check of
    /// [`validate_restored_state`], then the derived indexes rebuilt from the state.
    pub(crate) fn restore(state: ClientAuthState) -> Result<Self, ClientAuthError> {
        if state.version != CLIENT_AUTH_STATE_VERSION {
            return Err(ClientAuthError::UnsupportedStateVersion);
        }
        validate_restored_state(&state)?;
        let indexes = ClientAuthIndexes::rebuild(&state);
        Ok(Self {
            state,
            indexes,
            pending_records: Vec::new(),
        })
    }

    /// Test-only: an authority over a state no restore would accept, with its indexes built.
    #[cfg(test)]
    pub(crate) fn from_state_for_test(state: ClientAuthState) -> Self {
        let indexes = ClientAuthIndexes::rebuild(&state);
        Self {
            state,
            indexes,
            pending_records: Vec::new(),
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
        self.command(|this| this.register_now(registration, grant))
    }

    fn register_now(
        &mut self,
        registration: RegisteredWorkloadClient,
        grant: WorkloadGrant,
    ) -> Result<(), ClientAuthError> {
        validate_registration(&registration)?;
        validate_grant_pair(&grant, &registration)?;
        // Onboarding and registration approval share this tail. Neither may mint identity
        // adjudication authority: that principal is installed only at startup.
        if grant_carries_adjudication(&grant) {
            return Err(ClientAuthError::InvalidGrant);
        }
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
        // The adjudicator client-id namespace is reserved, so no NEW ordinary client can squat
        // the identifier a later adjudicator install would need. It is checked after the
        // idempotent branch above, so an identical re-registration of a client that predates
        // the reservation stays a no-op.
        if reserved_for_adjudicator(&registration.client_id) {
            return Err(ClientAuthError::InvalidRegistration);
        }
        // A new registration may not take a key any adjudicator holds (enabled or not) or a
        // retired adjudicator key: sharing it would let the client authenticate as the
        // adjudicator's key holder, and would block retiring that key later.
        if self.key_unavailable_for(&registration.client_id, &registration.verifying_key) {
            return Err(ClientAuthError::RegistrationConflict);
        }
        // Contribution records are namespaced by (tenant, application): a second client on
        // an occupied pair would share one ledger's claim-identifier space, so the pair may
        // be held by exactly one registered client, enabled or not.
        if self
            .indexes
            .applications
            .get(&registration.application_id)
            .is_some_and(|holders| {
                holders
                    .iter()
                    .any(|(tenant, _)| *tenant == registration.tenant_id)
            })
        {
            return Err(ClientAuthError::RegistrationConflict);
        }
        self.install_registration(registration, grant);
        Ok(())
    }

    fn install_registration(
        &mut self,
        registration: RegisteredWorkloadClient,
        grant: WorkloadGrant,
    ) {
        self.indexes.add_registration(&registration);
        self.state
            .grants
            .insert(registration.client_id.clone(), grant);
        self.state
            .registrations
            .insert(registration.client_id.clone(), registration);
    }

    /// True when any registered client already holds the application identifier, in any tenant.
    pub(crate) fn application_registered(&self, application_id: &str) -> bool {
        self.indexes.applications.contains_key(application_id)
    }

    pub(crate) fn registration_request(
        &self,
        request_id: &str,
    ) -> Option<&StoredRegistrationRequest> {
        self.state.registration_requests.get(request_id)
    }

    pub(crate) fn registration_requests(&self) -> impl Iterator<Item = &StoredRegistrationRequest> {
        self.state
            .registration_requests
            .sorted_iter()
            .map(|(_, request)| request)
    }

    pub(crate) fn pending_registration_request_count(&self) -> usize {
        self.state
            .registration_requests
            .unordered_iter()
            .filter(|(_, request)| request.decision.is_none())
            .count()
    }

    pub(crate) fn pending_registration_request_for_application(
        &self,
        application_id: &str,
    ) -> bool {
        self.state
            .registration_requests
            .unordered_iter()
            .any(|(_, request)| {
                request.decision.is_none() && request.application_id == application_id
            })
    }

    /// Remove undecided requests that have lapsed at the trusted `now`. Called inside staged
    /// filing and decision commands after `observe_service_time`, so the sealed result depends
    /// only on sealed state and the monotone service clock.
    pub(crate) fn prune_lapsed_registration_requests(&mut self, now: u64) {
        let _ = self.command(|this| {
            this.state
                .registration_requests
                .retain(|_, request| !request.lapsed_at(now));
            Ok(())
        });
    }

    /// File a new pending request. The caller guarantees a fresh request identifier; a repeat
    /// is a staged-command bug and refuses rather than overwriting the original filing.
    pub(crate) fn insert_registration_request(
        &mut self,
        request: StoredRegistrationRequest,
    ) -> Result<(), ClientAuthError> {
        self.command(|this| this.insert_registration_request_now(request))
    }

    fn insert_registration_request_now(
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
        self.command(|this| this.decide_registration_request_now(request_id, decision))
    }

    fn decide_registration_request_now(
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

    /// Record an approval-created client as legitimate authority for restore. Called after its
    /// registration installs, under the same staged command.
    pub(crate) fn admit_registration_approved_client(&mut self, client_id: &str) {
        let _ = self.command(|this| {
            this.state
                .registration_approved_clients
                .insert(client_id.to_owned());
            Ok(())
        });
    }

    /// Retain pending requests whole and the newest decided ones; the operation ledger keeps
    /// the audit trail for pruned decisions.
    fn prune_decided_registration_requests(&mut self) {
        let mut decided: Vec<(u64, String)> = self
            .state
            .registration_requests
            .sorted_iter()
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
        self.command(|this| {
            this.install_initial_now(registration, grant, onboarding_packages, retention_policy)
        })
    }

    fn install_initial_now(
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
        let mut package_clients = BTreeSet::from([client_id.clone()]);
        for (application_id, bytes) in &onboarding_packages {
            let summary = crate::consumer::validate_onboarding_package(application_id, bytes)
                .ok_or(ClientAuthError::InvalidOperation)?;
            if !package_clients.insert(summary.client_id) {
                return Err(ClientAuthError::RegistrationConflict);
            }
        }
        if self.state.registrations.is_empty()
            && self.state.grants.is_empty()
            && self.state.replay.is_empty()
            && self.state.tokens.is_empty()
        {
            self.state.retention_policy = Some(retention_policy);
            self.register_now(registration, grant)?;
            // Replaced key by key, so every replaced key is touched.
            self.state.onboarding_packages.retain(|_, _| false);
            for (application_id, bytes) in onboarding_packages {
                self.state.onboarding_packages.insert(application_id, bytes);
            }
            return Ok(());
        }
        let same_packages = self.state.onboarding_packages.len() == onboarding_packages.len()
            && onboarding_packages.iter().all(|(application_id, bytes)| {
                self.state.onboarding_packages.get(application_id) == Some(bytes)
            });
        if self.state.registrations.get(&client_id) == Some(&registration)
            && self
                .state
                .grants
                .get(&client_id)
                .is_some_and(|installed| installed.is_grant_or_its_renewal(&grant))
            && same_packages
            && self.state.retention_policy.as_ref() == Some(&retention_policy)
        {
            return Ok(());
        }
        Err(ClientAuthError::BootstrapMismatch)
    }

    /// Reconcile the startup-configured identity adjudicators with sealed authority. It runs
    /// only after the management authority is installed, never through a consumer request,
    /// and it is the adjudicators' only lifecycle: management cannot touch them. Each
    /// configured adjudicator is reconciled on its own, as below.
    ///
    /// - Not configured: an installed adjudicator is disabled (its tokens and scope stop
    ///   working).
    /// - A client not yet installed: installed. The grant must carry exactly the
    ///   identity-adjudication scope, the client id must be in the reserved adjudicator
    ///   namespace, and its key must not be any other registered client's key.
    /// - The installed client with identical configuration and key: a no-op, provided it is
    ///   enabled; a strictly later `grant.expires_at` with the same key and epoch renews it.
    ///   A disabled adjudicator is re-enabled only by a rotation.
    /// - The installed client with a different key and a strictly higher `key_epoch`: rotated
    ///   (old key and tokens refused) and enabled, with the configured grant expiry.
    /// - Anything else (a different key at an equal or lower epoch, the same key at a higher
    ///   epoch, or changed coordinates): refused, so startup fails closed.
    ///
    /// The adjudicator may share the management application's credential reference (it
    /// resolves through the same registry application) because it writes no contribution
    /// records, so the one-client-per-ledger rule in [`Self::register`] does not apply.
    pub(crate) fn reconcile_adjudicators(
        &mut self,
        configured: Vec<(RegisteredWorkloadClient, WorkloadGrant)>,
    ) -> Result<(), ClientAuthError> {
        self.command(|this| this.reconcile_adjudicators_now(configured))
    }

    fn reconcile_adjudicators_now(
        &mut self,
        configured: Vec<(RegisteredWorkloadClient, WorkloadGrant)>,
    ) -> Result<(), ClientAuthError> {
        // The configured set must itself be coherent: distinct client ids and pairwise
        // distinct keys. Keys distinct from every other registered client are checked per
        // adjudicator below.
        let mut ids = BTreeSet::new();
        let mut keys = BTreeSet::new();
        for (registration, _) in &configured {
            if !ids.insert(registration.client_id.clone())
                || !keys.insert(registration.verifying_key)
            {
                return Err(ClientAuthError::RegistrationConflict);
            }
        }
        let retired: Vec<String> = self
            .state
            .adjudication_clients
            .sorted_iter()
            .filter(|client| !ids.contains(*client))
            .cloned()
            .collect();
        for client in retired {
            self.disable_adjudicator(&client)?;
        }
        for (registration, grant) in configured {
            self.reconcile_one_adjudicator(registration, grant)?;
        }
        Ok(())
    }

    fn reconcile_one_adjudicator(
        &mut self,
        registration: RegisteredWorkloadClient,
        grant: WorkloadGrant,
    ) -> Result<(), ClientAuthError> {
        validate_registration(&registration)?;
        validate_grant_pair(&grant, &registration)?;
        if grant.scopes != [crate::consumer::ADJUDICATION_SCOPE]
            || !reserved_for_adjudicator(&registration.client_id)
        {
            return Err(ClientAuthError::InvalidGrant);
        }
        let client_id = registration.client_id.clone();
        if self.is_retired_adjudicator_key(&registration.verifying_key) {
            return Err(ClientAuthError::RegistrationConflict);
        }
        if self
            .state
            .registrations
            .unordered_iter()
            .any(|(other, existing)| {
                other != &client_id && existing.verifying_key == registration.verifying_key
            })
        {
            return Err(ClientAuthError::RegistrationConflict);
        }
        match (
            self.state.registrations.get(&client_id).cloned(),
            self.state.grants.get(&client_id).cloned(),
        ) {
            (Some(existing), Some(existing_grant)) => {
                if !self.state.adjudication_clients.contains(&client_id)
                    || !same_adjudicator_coordinates(&existing, &registration)
                    || !same_adjudicator_grant(&existing_grant, &grant)
                {
                    return Err(ClientAuthError::RegistrationConflict);
                }
                let same_key = existing.key_id == registration.key_id
                    && existing.verifying_key == registration.verifying_key;
                if same_key && existing.key_epoch == registration.key_epoch {
                    // A disabled adjudicator is re-enabled only by a rotated key.
                    if !existing.enabled {
                        return Err(ClientAuthError::RegistrationConflict);
                    }
                    // Idempotent restart, or renewal only: the key is unchanged, so no key
                    // epoch needs to advance and no token is invalidated. Only a strictly later
                    // expiry renews; shortening or rewinding it refuses (revoke by removal).
                    if grant.expires_at < existing_grant.expires_at {
                        return Err(ClientAuthError::RegistrationConflict);
                    }
                    if grant.expires_at > existing_grant.expires_at {
                        self.state
                            .grants
                            .get_mut(&client_id)
                            .ok_or(ClientAuthError::InvalidGrant)?
                            .expires_at = grant.expires_at;
                    }
                    return Ok(());
                }
                if same_key || registration.key_epoch <= existing.key_epoch {
                    return Err(ClientAuthError::RegistrationConflict);
                }
                let stored = self
                    .state
                    .registrations
                    .get_mut(&client_id)
                    .ok_or(ClientAuthError::UnknownClient)?;
                let retired_key = stored.verifying_key;
                stored.key_id = registration.key_id;
                stored.verifying_key = registration.verifying_key;
                stored.key_epoch = registration.key_epoch;
                stored.enabled = true;
                let stored_grant = self
                    .state
                    .grants
                    .get_mut(&client_id)
                    .ok_or(ClientAuthError::InvalidGrant)?;
                stored_grant.expires_at = grant.expires_at;
                self.retire_adjudicator_key(retired_key)
            }
            (None, None) => {
                if self.state.retention_policy.is_none() {
                    return Err(ClientAuthError::RetentionPolicyMissing);
                }
                if self.state.registrations.is_empty() {
                    return Err(ClientAuthError::InvalidOperation);
                }
                self.install_registration(registration, grant);
                self.state.adjudication_clients.insert(client_id);
                Ok(())
            }
            _ => Err(ClientAuthError::InvalidOperation),
        }
    }

    /// Disable one installed adjudicator: its client and grant epochs advance, so every token
    /// it holds is stale, and authentication refuses the disabled registration.
    fn disable_adjudicator(&mut self, client_id: &str) -> Result<(), ClientAuthError> {
        let registration = self
            .state
            .registrations
            .get_mut(client_id)
            .ok_or(ClientAuthError::UnknownClient)?;
        if !registration.enabled {
            return Ok(());
        }
        let retired_key = registration.verifying_key;
        registration.enabled = false;
        registration.client_epoch = registration
            .client_epoch
            .checked_add(1)
            .ok_or(ClientAuthError::LifecycleEpochExhausted)?;
        let grant = self
            .state
            .grants
            .get_mut(client_id)
            .ok_or(ClientAuthError::InvalidGrant)?;
        grant.grant_epoch = grant
            .grant_epoch
            .checked_add(1)
            .ok_or(ClientAuthError::LifecycleEpochExhausted)?;
        self.retire_adjudicator_key(retired_key)
    }

    /// True when `key` is a retired adjudicator key or is held by any installed adjudicator
    /// other than `client_id`, enabled or disabled. Ordinary clients sharing a key with each
    /// other is pre-existing, separately tested behaviour and is not changed here.
    fn key_unavailable_for(&self, client_id: &str, key: &[u8; 32]) -> bool {
        self.is_retired_adjudicator_key(key)
            || self
                .state
                .adjudication_clients
                .unordered_iter()
                .any(|adjudicator| {
                    adjudicator != client_id
                        && self
                            .state
                            .registrations
                            .get(adjudicator)
                            .is_some_and(|existing| &existing.verifying_key == key)
                })
    }

    /// Remember a retired adjudicator key. Re-retiring a remembered key is a no-op. Each new key
    /// is one row, added only by an operator's adjudicator rotation or disable at start-up
    /// reconciliation; no client request can add one (R8 phase 6 removed the set's ceiling).
    #[cfg(test)]
    fn retire_adjudicator_key_command(&mut self, key: [u8; 32]) -> Result<(), ClientAuthError> {
        self.command(|this| this.retire_adjudicator_key(key))
    }

    fn retire_adjudicator_key(&mut self, key: [u8; 32]) -> Result<(), ClientAuthError> {
        if self.state.retired_adjudicator_keys.contains(&key) {
            return Ok(());
        }
        self.state.retired_adjudicator_keys.insert(key);
        Ok(())
    }

    /// True for the verifying key of an adjudicator that was rotated away or disabled.
    pub(crate) fn is_retired_adjudicator_key(&self, key: &[u8; 32]) -> bool {
        self.state.retired_adjudicator_keys.contains(key)
    }

    /// Installed adjudicator client ids, enabled or not.
    pub(crate) fn adjudication_clients(&self) -> impl Iterator<Item = &String> {
        self.state.adjudication_clients.sorted_iter()
    }

    pub(crate) fn identity_proposal(&self, proposal_id: &str) -> Option<&StoredIdentityProposal> {
        self.state.identity_proposals.get(proposal_id)
    }

    pub(crate) fn identity_proposals(&self) -> impl Iterator<Item = &StoredIdentityProposal> {
        self.state
            .identity_proposals
            .sorted_iter()
            .map(|(_, proposal)| proposal)
    }

    /// File a new proposal. The caller has validated it under the same staged command; a
    /// repeated id is a staged-command bug and refuses. Open proposals are bounded.
    pub(crate) fn insert_identity_proposal(
        &mut self,
        proposal: StoredIdentityProposal,
        now: u64,
    ) -> Result<(), ClientAuthError> {
        self.command(|this| this.insert_identity_proposal_now(proposal, now))
    }

    fn insert_identity_proposal_now(
        &mut self,
        proposal: StoredIdentityProposal,
        now: u64,
    ) -> Result<(), ClientAuthError> {
        if self
            .state
            .identity_proposals
            .contains_key(&proposal.proposal_id)
        {
            return Err(ClientAuthError::InvalidOperation);
        }
        let open = self
            .state
            .identity_proposals
            .unordered_iter()
            .filter(|(_, existing)| existing.is_open_at(now))
            .count();
        let open_by_proposer = self
            .state
            .identity_proposals
            .unordered_iter()
            .filter(|(_, existing)| {
                existing.is_open_at(now)
                    && existing.proposer_client_id == proposal.proposer_client_id
            })
            .count();
        if open >= MAX_OPEN_IDENTITY_PROPOSALS
            || open_by_proposer >= MAX_OPEN_IDENTITY_PROPOSALS_PER_PROPOSER
        {
            return Err(ClientAuthError::TokenCapacity);
        }
        self.state
            .identity_proposals
            .insert(proposal.proposal_id.clone(), proposal);
        self.prune_closed_identity_proposals(now);
        Ok(())
    }

    /// Record the decision on an open proposal established by the caller under the same
    /// staged command; anything else refuses.
    pub(crate) fn decide_identity_proposal(
        &mut self,
        proposal_id: &str,
        decision: StoredIdentityProposalDecision,
        now: u64,
    ) -> Result<(), ClientAuthError> {
        self.command(|this| this.decide_identity_proposal_now(proposal_id, decision, now))
    }

    fn decide_identity_proposal_now(
        &mut self,
        proposal_id: &str,
        decision: StoredIdentityProposalDecision,
        now: u64,
    ) -> Result<(), ClientAuthError> {
        let Some(proposal) = self.state.identity_proposals.get_mut(proposal_id) else {
            return Err(ClientAuthError::InvalidOperation);
        };
        if !proposal.is_open_at(now) {
            return Err(ClientAuthError::InvalidOperation);
        }
        proposal.decision = Some(decision);
        self.prune_closed_identity_proposals(now);
        Ok(())
    }

    /// Test-only: end one proposal's lifetime at `now` (it stays within the bounded TTL), so
    /// expiry is testable without forging token or assertion clocks.
    #[cfg(test)]
    pub(crate) fn expire_identity_proposal_for_test(&mut self, proposal_id: &str, now: u64) {
        let _ = self.command(|this| {
            if let Some(proposal) = this.state.identity_proposals.get_mut(proposal_id) {
                proposal.created_at_unix_seconds = now - 1;
                proposal.expires_at_unix_seconds = now;
            }
            Ok(())
        });
    }

    fn prune_closed_identity_proposals(&mut self, now: u64) {
        let mut closed: Vec<(u64, String)> = self
            .state
            .identity_proposals
            .sorted_iter()
            .map(|(_, proposal)| proposal)
            .filter(|proposal| !proposal.is_open_at(now))
            .map(|proposal| {
                let closed_at = proposal
                    .decision
                    .as_ref()
                    .map_or(proposal.expires_at_unix_seconds, |decision| {
                        decision.decided_at_unix_seconds
                    });
                (closed_at, proposal.proposal_id.clone())
            })
            .collect();
        if closed.len() <= MAX_RETAINED_CLOSED_IDENTITY_PROPOSALS {
            return;
        }
        closed.sort();
        let prune = closed.len() - MAX_RETAINED_CLOSED_IDENTITY_PROPOSALS;
        for (_, proposal_id) in closed.into_iter().take(prune) {
            self.state.identity_proposals.remove(&proposal_id);
        }
    }

    /// True for a startup-installed identity adjudicator client.
    pub(crate) fn is_adjudication_client(&self, client_id: &str) -> bool {
        self.state.adjudication_clients.contains(client_id)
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
        self.command(|this| this.rotate_registered_key_now(expectation, key_id, verifying_key))
    }

    fn rotate_registered_key_now(
        &mut self,
        expectation: &LifecycleExpectation,
        key_id: String,
        verifying_key: [u8; 32],
    ) -> Result<(u64, u64, u64, bool), ClientAuthError> {
        if !valid_identifier(&key_id) || VerifyingKey::from_bytes(&verifying_key).is_err() {
            return Err(ClientAuthError::InvalidRegistration);
        }
        if self.key_unavailable_for(&expectation.client_id, &verifying_key) {
            return Err(ClientAuthError::RegistrationConflict);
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
        self.command(|this| this.disable_registered_authority_now(expectation))
    }

    fn disable_registered_authority_now(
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

    /// Extend one enabled client's grant to `until`. Its key, epochs and tokens stay valid.
    pub(crate) fn renew_registered_access(
        &mut self,
        expectation: &LifecycleExpectation,
        until: u64,
    ) -> Result<(u64, u64, u64, bool), ClientAuthError> {
        self.command(|this| {
            this.check_lifecycle_expectation(expectation)?;
            let registration = this
                .state
                .registrations
                .get(&expectation.client_id)
                .filter(|registration| registration.enabled)
                .ok_or(ClientAuthError::InvalidGrant)?;
            let epochs = (registration.client_epoch, registration.key_epoch);
            let grant = this
                .state
                .grants
                .get_mut(&expectation.client_id)
                .ok_or(ClientAuthError::InvalidGrant)?;
            grant.expires_at = grant.expires_at.max(until);
            Ok((epochs.0, epochs.1, grant.grant_epoch, true))
        })
    }

    pub(crate) fn check_lifecycle_expectation(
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
        self.state
            .registrations
            .sorted_iter()
            .map(|(_, registration)| registration)
    }

    pub(crate) fn is_registration_approved_client(&self, client_id: &str) -> bool {
        self.state.registration_approved_clients.contains(client_id)
    }

    pub(crate) fn put_application_authority(
        &mut self,
        application_id: &str,
        bytes: Vec<u8>,
    ) -> Result<(), ClientAuthError> {
        self.command(|this| this.put_application_authority_now(application_id, bytes))
    }

    fn put_application_authority_now(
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
        self.command(|this| {
            if !this
                .state
                .consumed_onboarding_packages
                .insert(application_id.to_owned())
            {
                return Err(ClientAuthError::OnboardingClosed);
            }
            Ok(())
        })
    }

    pub(crate) fn prepare_operation(
        &mut self,
        created_at_unix_seconds: u64,
        now: u64,
    ) -> Result<u64, ClientAuthError> {
        self.command(|this| this.prepare_operation_now(created_at_unix_seconds, now))
    }

    fn prepare_operation_now(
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
        self.command(|this| {
            this.observe_time(now)?;
            this.retention_policy()?;
            let registration = this
                .state
                .registrations
                .get(request.client_id)
                .cloned()
                .ok_or(ClientAuthError::UnknownClient)?;
            this.authenticate_now(request, &registration, now)
        })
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
        // An expired entry still retained is not a replay.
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

    /// The token check of a start-up load (R8 phase 5, F6): every loaded token names a
    /// registered client, and no client holds more live tokens than the stored retention
    /// policy's per-client bound, which live admission enforces and which is installed once.
    pub(crate) fn check_loaded_token_bounds(&self) -> Result<(), String> {
        if self.state.tokens.is_empty() {
            return Ok(());
        }
        let policy = self
            .retention_policy()
            .map_err(|_| "tokens are stored but no retention policy is".to_owned())?;
        for (client_id, count) in self.indexes.tokens_by_client.sorted_iter() {
            if self.state.registrations.get(client_id).is_none() {
                return Err(format!(
                    "{count} stored tokens name client {client_id}, which is not registered"
                ));
            }
            if *count > policy.max_live_tokens_per_client {
                return Err(format!(
                    "client {client_id} holds {count} stored tokens, more than its per-client \
                     bound of {}",
                    policy.max_live_tokens_per_client
                ));
            }
        }
        Ok(())
    }

    fn retention_policy(&self) -> Result<&RetentionPolicy, ClientAuthError> {
        self.state
            .retention_policy
            .as_ref()
            .ok_or(ClientAuthError::RetentionPolicyMissing)
    }

    /// Remove up to [`PRUNE_BATCH`] tokens expired at `now`, oldest expiry first.
    fn prune_expired_tokens(&mut self, now: u64) {
        let (second, doomed) = expired_batch(
            &self.indexes.token_expiry,
            self.indexes.token_oldest,
            self.state.tokens.is_empty(),
            now,
        );
        for verifier in doomed {
            self.remove_token(&verifier);
        }
        self.indexes.token_oldest = second;
    }

    /// As [`Self::prune_expired_tokens`], for assertion-replay entries.
    fn prune_expired_replays(&mut self, now: u64) {
        let (second, doomed) = expired_batch(
            &self.indexes.replay_expiry,
            self.indexes.replay_oldest,
            self.state.replay.is_empty(),
            now,
        );
        for key in doomed {
            self.remove_replay(&key);
        }
        self.indexes.replay_oldest = second;
    }

    /// Remove up to [`PRUNE_BATCH`] expired tokens belonging to `client_id` at `now`, oldest
    /// expiry first, so another client's expired entries cannot hold `client_id` at capacity.
    fn prune_expired_tokens_for_client(&mut self, client_id: &str, now: u64) {
        let Some(buckets) = self.indexes.client_token_expiry.get(client_id) else {
            return;
        };
        let (_, doomed) = expired_batch(buckets, 0, buckets.is_empty(), now);
        for verifier in doomed {
            self.remove_token(&verifier);
        }
    }

    /// As [`Self::prune_expired_tokens_for_client`], for assertion-replay entries.
    fn prune_expired_replays_for_client(&mut self, client_id: &str, now: u64) {
        let Some(buckets) = self.indexes.client_replay_expiry.get(client_id) else {
            return;
        };
        let (_, doomed) = expired_batch(buckets, 0, buckets.is_empty(), now);
        for key in doomed {
            self.remove_replay(&key);
        }
    }

    fn insert_token(&mut self, verifier: String, token: TokenRecord) {
        self.indexes.add_token(&verifier, &token);
        self.state.tokens.insert(verifier, token);
    }

    fn remove_token(&mut self, verifier: &str) {
        if let Some(token) = self.state.tokens.remove(verifier) {
            self.indexes.remove_token(verifier, &token);
        }
    }

    fn insert_replay(&mut self, key: String, replay: ReplayRecord) {
        self.remove_replay(&key);
        self.indexes.add_replay(&key, &replay);
        self.state.replay.insert(key, replay);
    }

    fn remove_replay(&mut self, key: &str) {
        if let Some(replay) = self.state.replay.remove(key) {
            self.indexes.remove_replay(key, &replay);
        }
    }

    /// Refuse a new token for `client_id` at its own bound, the only token bound.
    /// Evicts expired tokens belonging to `client_id` first so expired entries of another
    /// client cannot lock out this client on rollback.
    fn check_token_capacity(&mut self, client_id: &str, now: u64) -> Result<(), ClientAuthError> {
        let max_tokens = self.retention_policy()?.max_live_tokens_per_client;
        if self.indexes.retained_tokens_of(client_id) >= max_tokens {
            self.prune_expired_tokens_for_client(client_id, now);
            if self.indexes.retained_tokens_of(client_id) >= max_tokens {
                return Err(ClientAuthError::TokenCapacity);
            }
        }
        Ok(())
    }

    fn observe_time(&mut self, now: u64) -> Result<(), ClientAuthError> {
        if now < self.state.clock_high_water_unix_seconds {
            return Err(ClientAuthError::ClockRollback);
        }
        self.state.clock_high_water_unix_seconds = now;
        Ok(())
    }

    pub(crate) fn observe_service_time(&mut self, now: u64) -> Result<(), ClientAuthError> {
        self.command(|this| this.observe_time(now))
    }

    pub(crate) fn issue_registered_token(
        &mut self,
        authenticated: &AuthenticatedClient,
        entropy: TokenEntropy,
        now: u64,
    ) -> Result<TokenOutcome, ClientAuthError> {
        self.command(|this| this.issue_registered_token_now(authenticated, entropy, now))
    }

    fn issue_registered_token_now(
        &mut self,
        authenticated: &AuthenticatedClient,
        entropy: TokenEntropy,
        now: u64,
    ) -> Result<TokenOutcome, ClientAuthError> {
        self.observe_time(now)?;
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
        self.retention_policy()?;
        self.issue_token_now(authenticated, &grant, current, entropy, now)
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
            .token(&verifier)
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
            .token(&token_verifier(presented_token))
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
        self.command(|this| this.authenticate_now(request, registered, now))
    }

    fn authenticate_now(
        &mut self,
        request: ClientAssertionRequest<'_>,
        registered: &RegisteredWorkloadClient,
        now: u64,
    ) -> Result<AuthenticatedClient, ClientAuthError> {
        if self.state.retention_policy.is_some() {
            self.observe_time(now)?;
            self.prune_expired_replays(now);
        }
        let claims = verify_assertion(&request, registered, now)?;
        let replay_key = replay_key(&registered.client_id, &claims.jti);
        match self.state.replay.get(&replay_key) {
            Some(replay) if replay.expires_at > now => {
                return Err(ClientAuthError::AssertionReplay);
            }
            // An expired entry the bounded prune has not reached yet is not a replay.
            Some(_) => self.remove_replay(&replay_key),
            None => {}
        }
        if let Some(max_replays) = self
            .state
            .retention_policy
            .as_ref()
            .map(|policy| policy.max_live_assertions_per_client)
            && self.indexes.retained_replays_of(&registered.client_id) >= max_replays
        {
            self.prune_expired_replays_for_client(&registered.client_id, now);
            if self.indexes.retained_replays_of(&registered.client_id) >= max_replays {
                return Err(ClientAuthError::ReplayCapacity);
            }
        }
        // `&mut self` makes check-and-insert one indivisible authority operation. A durable caller
        // must commit `snapshot()` before acknowledging authentication.
        self.insert_replay(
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
        self.command(|this| this.issue_token_now(authenticated, grant, current, entropy, now))
    }

    fn issue_token_now(
        &mut self,
        authenticated: &AuthenticatedClient,
        grant: &WorkloadGrant,
        current: CurrentAuthority<'_>,
        entropy: TokenEntropy,
        now: u64,
    ) -> Result<TokenOutcome, ClientAuthError> {
        if self.state.retention_policy.is_some() {
            self.observe_time(now)?;
            self.prune_expired_tokens(now);
            self.check_token_capacity(&grant.client_id, now)?;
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
        self.insert_token(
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
            .token(&token_verifier(presented_token))
            .ok_or(ClientAuthError::InvalidToken)?;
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
}

/// The keys a bounded prune removes, oldest expiry first (each bucket in key order), and the new
/// lower bound for the buckets left. `oldest` is a lower bound on every bucket key; every entry
/// inserted later expires after `now`, so an empty collection or fully drained expired range
/// moves the bound to `now + 1`. Occupied buckets are scanned directly so empty idle gaps are
/// skipped without stepping second by second.
fn expired_batch(
    buckets: &CowMap<u64, BTreeSet<String>>,
    oldest: u64,
    empty: bool,
    now: u64,
) -> (u64, Vec<String>) {
    if empty {
        return (oldest.max(now.saturating_add(1)), Vec::new());
    }
    if oldest > now {
        return (oldest, Vec::new());
    }
    let mut expired: Vec<(u64, &BTreeSet<String>)> = buckets
        .unordered_iter()
        .filter(|(second, _)| **second <= now)
        .map(|(second, bucket)| (*second, bucket))
        .collect();
    expired.sort_unstable_by_key(|(second, _)| *second);

    let mut doomed = Vec::new();
    let mut next_oldest = oldest.max(now.saturating_add(1));
    for (second, bucket) in expired {
        let room = PRUNE_BATCH - doomed.len();
        if room == 0 {
            next_oldest = second;
            break;
        }
        let drained = bucket.len() <= room;
        doomed.extend(bucket.iter().take(room).cloned());
        if !drained {
            next_oldest = second;
            break;
        }
    }
    (next_oldest, doomed)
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
        || policy.max_live_assertions_per_client == 0
        || policy.max_live_tokens_per_client == 0
        || policy.idempotency_max_age_seconds > MAX_IDEMPOTENCY_AGE_SECONDS
        || policy.idempotency_max_future_skew_seconds > MAX_IDEMPOTENCY_FUTURE_SKEW_SECONDS
        || policy.replay_horizon_seconds > MAX_REPLAY_HORIZON_SECONDS
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    Ok(())
}

/// Validate a decoded sealed authority: every retained collection must be one live admission
/// could have produced.
/// Client ids whose `-`, `_` or `.`-separated tokens include `adjudicator` are reserved for
/// the startup-installed identity adjudicator.
pub(crate) fn reserved_for_adjudicator(client_id: &str) -> bool {
    client_id
        .split(['-', '_', '.'])
        .any(|token| token.eq_ignore_ascii_case("adjudicator"))
}

/// The adjudicator's stable coordinates: everything but its key material, epochs and state.
fn same_adjudicator_coordinates(
    existing: &RegisteredWorkloadClient,
    configured: &RegisteredWorkloadClient,
) -> bool {
    existing.client_id == configured.client_id
        && existing.token_endpoint_audience == configured.token_endpoint_audience
        && existing.workload_id == configured.workload_id
        && existing.application_id == configured.application_id
        && existing.tenant_id == configured.tenant_id
        && existing.environment == configured.environment
        && existing.credential_reference == configured.credential_reference
}

/// The adjudicator grant's stable terms: everything but its epoch and expiry.
fn same_adjudicator_grant(existing: &WorkloadGrant, configured: &WorkloadGrant) -> bool {
    existing.client_id == configured.client_id
        && existing.workload_id == configured.workload_id
        && existing.application_id == configured.application_id
        && existing.tenant_id == configured.tenant_id
        && existing.environment == configured.environment
        && existing.audience == configured.audience
        && existing.purpose == configured.purpose
        && existing.scopes == configured.scopes
        && existing.mandate_epoch == configured.mandate_epoch
        && existing.policy_root_epoch == configured.policy_root_epoch
}

/// Restore-time checks for sealed identity proposals: every proposal names installed
/// adjudicators, its frozen digest still matches its payload, its lifetime is within the TTL,
/// and its decision is consistent with who may make it.
fn validate_identity_proposals(state: &ClientAuthState) -> Result<(), ClientAuthError> {
    if state.identity_proposals.len()
        > MAX_OPEN_IDENTITY_PROPOSALS + MAX_RETAINED_CLOSED_IDENTITY_PROPOSALS
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    // Order-insensitive: every incoherence refuses with the same error.
    for (key, proposal) in state.identity_proposals.unordered_iter() {
        let coherent = key == &proposal.proposal_id
            && valid_hex_digest(key)
            && proposal.payload_digest == proposal.payload.digest()
            && state
                .adjudication_clients
                .contains(&proposal.proposer_client_id)
            && valid_identifier(&proposal.proposer_reason_class)
            && proposal.created_at_unix_seconds < proposal.expires_at_unix_seconds
            && proposal.expires_at_unix_seconds - proposal.created_at_unix_seconds
                <= IDENTITY_PROPOSAL_TTL_SECONDS
            && proposal.decision.as_ref().is_none_or(|decision| {
                let by_proposer = decision.decided_by_client_id == proposal.proposer_client_id;
                state
                    .adjudication_clients
                    .contains(&decision.decided_by_client_id)
                    && valid_identifier(&decision.reason_class)
                    && valid_hex_digest(&decision.operation_id)
                    && decision.decided_at_unix_seconds >= proposal.created_at_unix_seconds
                    && decision.decided_at_unix_seconds < proposal.expires_at_unix_seconds
                    && match decision.outcome {
                        IdentityProposalOutcome::Withdrawn => by_proposer,
                        IdentityProposalOutcome::Approved | IdentityProposalOutcome::Refused => {
                            !by_proposer
                        }
                    }
            });
        if !coherent {
            return Err(ClientAuthError::InvalidOperation);
        }
    }
    Ok(())
}

fn grant_carries_adjudication(grant: &WorkloadGrant) -> bool {
    grant
        .scopes
        .iter()
        .any(|scope| scope == crate::consumer::ADJUDICATION_SCOPE)
}

/// Every check a restore runs over a decoded state: each retained collection must be one live
/// admission could have produced. Loops whose elements can fail with different errors walk in
/// key order, so the error a corrupt state reports does not depend on hash placement.
fn validate_restored_state(state: &ClientAuthState) -> Result<(), ClientAuthError> {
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
        || state.contribution_chain.length != 0
        || !state.consumed_onboarding_packages.is_empty()
        || !state.replay.is_empty()
        || !state.tokens.is_empty()
        || !state.registration_requests.is_empty()
        || !state.registration_approved_clients.is_empty()
        || !state.adjudication_clients.is_empty()
        || !state.identity_proposals.is_empty()
        || !state.retired_adjudicator_keys.is_empty();
    match state.retention_policy.as_ref() {
        Some(policy) => validate_retention_policy(policy)?,
        None if populated || state.clock_high_water_unix_seconds != 0 => {
            return Err(ClientAuthError::RetentionPolicyMissing);
        }
        None => return Ok(()),
    }
    if state.onboarding_packages.len() > 256
        || state
            .consumed_onboarding_packages
            .unordered_iter()
            .any(|application| !state.onboarding_packages.contains_key(application))
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    let mut package_clients = BTreeSet::new();
    let mut tenant_templates = BTreeMap::new();
    for (application, bytes) in state.onboarding_packages.sorted_iter() {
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
        // The management client is the one non-package registration no approval created and
        // that is not a startup-installed identity adjudicator.
        let unapproved = state
            .registrations
            .unordered_iter()
            .filter(|(client, _)| {
                !package_clients.contains(*client)
                    && !state.registration_approved_clients.contains(*client)
                    && !state.adjudication_clients.contains(*client)
            })
            .count();
        if unapproved != 1 {
            return Err(ClientAuthError::InvalidOperation);
        }
        // An adjudicator is a registered, non-package, non-approval client whose grant is
        // exactly the adjudication scope; no other grant may carry that scope.
        for client in state.adjudication_clients.unordered_iter() {
            let exact = state
                .grants
                .get(client)
                .is_some_and(|grant| grant.scopes == [crate::consumer::ADJUDICATION_SCOPE]);
            if !exact
                || !state.registrations.contains_key(client)
                || package_clients.contains(client)
                || state.registration_approved_clients.contains(client)
            {
                return Err(ClientAuthError::InvalidOperation);
            }
        }
        if state.grants.unordered_iter().any(|(client, grant)| {
            grant_carries_adjudication(grant) && !state.adjudication_clients.contains(client)
        }) {
            return Err(ClientAuthError::InvalidGrant);
        }
        validate_identity_proposals(state)?;
        // A retired adjudicator key is never live: only a disabled adjudicator may still hold
        // it (it stays on its disabled registration), and no enabled client may.
        if state
            .registrations
            .unordered_iter()
            .any(|(_, registration)| {
                state
                    .retired_adjudicator_keys
                    .contains(&registration.verifying_key)
                    && (registration.enabled
                        || !state.adjudication_clients.contains(&registration.client_id))
            })
        {
            return Err(ClientAuthError::InvalidOperation);
        }
        if !state
            .registration_approved_clients
            .unordered_iter()
            .all(|client| state.registrations.contains_key(client))
        {
            return Err(ClientAuthError::InvalidOperation);
        }
    }
    if state.registrations.len() != state.grants.len() {
        return Err(ClientAuthError::InvalidGrant);
    }
    let mut registered_applications = BTreeSet::new();
    for (client_id, registration) in state.registrations.sorted_iter() {
        if client_id != &registration.client_id {
            return Err(ClientAuthError::InvalidRegistration);
        }
        validate_registration(registration)?;
        let grant = state
            .grants
            .get(client_id)
            .ok_or(ClientAuthError::InvalidGrant)?;
        validate_grant_pair(grant, registration)?;
        registered_applications.insert(registration.application_id.as_str());
    }
    if state
        .grants
        .unordered_iter()
        .any(|(client_id, _)| !state.registrations.contains_key(client_id))
    {
        return Err(ClientAuthError::InvalidGrant);
    }
    if state
        .application_authority
        .unordered_iter()
        .any(|(application, bytes)| {
            !valid_identifier(application)
                || bytes.is_empty()
                || bytes.len() > 1024 * 1024
                || !crate::consumer::application_authority_is_valid(bytes)
                || !registered_applications.contains(application.as_str())
        })
        || state
            .consumed_onboarding_packages
            .unordered_iter()
            .any(|id| !valid_identifier(id))
    {
        return Err(ClientAuthError::InvalidGrant);
    }
    // Every replay entry and token names a registered client (design section 1).
    if state.replay.unordered_iter().any(|(key, replay)| {
        !valid_hex_digest(key)
            || !valid_identifier(&replay.client_id)
            || replay.expires_at == 0
            || !state.registrations.contains_key(&replay.client_id)
    }) {
        return Err(ClientAuthError::InvalidOperation);
    }
    // Order-insensitive: every malformed token refuses with the same error.
    for (verifier, token) in state.scan_tokens() {
        if !valid_hex_digest(verifier)
            || !valid_identifier(&token.client_id)
            || !state.registrations.contains_key(&token.client_id)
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
    for (request_id, request) in state.registration_requests.unordered_iter() {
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
    Ok(())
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
            max_live_assertions_per_client: 2,
            max_live_tokens_per_client: 2,
        }
    }

    fn install_manager_shape(state: &mut ClientAuthState) {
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
        state
            .registrations
            .insert("client-one".to_owned(), registration);
        state.grants.insert("client-one".to_owned(), grant);
    }

    /// R8 phase 6 removed the retired-key ceiling (1,024): the set is rows the verified head
    /// counts, grown only by operator adjudicator rotation. Re-retiring a remembered key is
    /// still a no-op, and a new key past the old ceiling is remembered, not refused.
    #[test]
    fn re_retiring_a_remembered_key_is_a_no_op_and_the_set_has_no_ceiling() {
        const PAST_THE_OLD_CEILING: usize = 1_025;
        let mut authority = ClientAuthAuthority::new();
        for index in 0..PAST_THE_OLD_CEILING {
            let mut key = [0_u8; 32];
            key[..8].copy_from_slice(&(index as u64).to_le_bytes());
            authority.retire_adjudicator_key_command(key).unwrap();
        }
        assert_eq!(
            authority.state.retired_adjudicator_keys.len(),
            PAST_THE_OLD_CEILING
        );
        // Re-retiring a key already remembered succeeds without growing the set.
        authority
            .retire_adjudicator_key_command([0_u8; 32])
            .unwrap();
        assert_eq!(
            authority.state.retired_adjudicator_keys.len(),
            PAST_THE_OLD_CEILING
        );
        authority
            .retire_adjudicator_key_command([0xFF_u8; 32])
            .unwrap();
        assert!(authority.is_retired_adjudicator_key(&[0xFF_u8; 32]));
        // The remembered set restores whole: restore no longer refuses its size.
        let mut state = authority.snapshot();
        state.retention_policy = Some(policy());
        install_manager_shape(&mut state);
        let restored = ClientAuthAuthority::restore(state).unwrap();
        assert_eq!(
            restored.state.retired_adjudicator_keys.len(),
            PAST_THE_OLD_CEILING + 1
        );
    }

    #[test]
    fn an_identical_reregistration_of_a_client_predating_the_adjudicator_reservation_is_a_no_op() {
        let mut state = ClientAuthState::default();
        state.retention_policy = Some(policy());
        install_manager_shape(&mut state);
        // A client registered before the reservation existed, under a now-reserved id.
        let mut registration = state.registrations.get("client-one").unwrap().clone();
        let mut grant = state.grants.get("client-one").unwrap().clone();
        registration.client_id = "client-old-adjudicator".to_owned();
        grant.client_id = "client-old-adjudicator".to_owned();
        registration.application_id = "application-old".to_owned();
        grant.application_id = "application-old".to_owned();
        registration.verifying_key = [8; 32];
        state
            .registrations
            .insert(registration.client_id.clone(), registration.clone());
        state.grants.insert(grant.client_id.clone(), grant.clone());
        let mut authority = ClientAuthAuthority::from_state_for_test(state);
        authority
            .register(registration.clone(), grant.clone())
            .unwrap();
        // A changed re-registration still conflicts, and a new reserved id is refused.
        let mut changed = registration.clone();
        changed.key_id = "key-changed".to_owned();
        assert_eq!(
            authority.register(changed, grant.clone()),
            Err(ClientAuthError::RegistrationConflict)
        );
        let mut fresh = registration;
        fresh.client_id = "client-new-adjudicator".to_owned();
        fresh.application_id = "application-new".to_owned();
        let mut fresh_grant = grant;
        fresh_grant.client_id = "client-new-adjudicator".to_owned();
        fresh_grant.application_id = "application-new".to_owned();
        assert_eq!(
            authority.register(fresh, fresh_grant),
            Err(ClientAuthError::InvalidRegistration)
        );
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

    /// R8 phase 6: the per-client bound is the only token bound. A policy whose clients may
    /// together hold far more than the retired 10,000-token global cap validates; a per-client
    /// bound of zero still refuses.
    #[test]
    fn retention_policy_bounds_tokens_per_client_only() {
        let mut wide = policy();
        wide.max_live_tokens_per_client = 50_000;
        assert_eq!(validate_retention_policy(&wide), Ok(()));
        let mut zero = policy();
        zero.max_live_tokens_per_client = 0;
        assert_eq!(
            validate_retention_policy(&zero).unwrap_err(),
            ClientAuthError::InvalidOperation
        );
    }

    /// The retired policy fields are refused, not ignored: a configuration or a stored policy
    /// that still names `max_tokens` or `max_assertion_replays` does not decode.
    #[test]
    fn a_policy_naming_a_retired_field_does_not_decode() {
        let current = serde_json::to_value(policy()).unwrap();
        assert_eq!(
            serde_json::from_value::<RetentionPolicy>(current.clone()).unwrap(),
            policy()
        );
        for retired in ["max_tokens", "max_assertion_replays"] {
            let mut stale = current.clone();
            stale[retired] = serde_json::json!(1_024);
            let error = serde_json::from_value::<RetentionPolicy>(stale).unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains(&format!("unknown field `{retired}`")),
                "{error}"
            );
        }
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
        bounded.max_live_tokens_per_client = 1;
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
        authority.insert_token(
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

    /// R8 phase 5 load check (`token-count`): loaded tokens must name a registered client and
    /// stay within the stored policy's per-client bound.
    #[test]
    fn loaded_tokens_must_name_registered_clients_within_their_per_client_bound() {
        let token = |client: &str| TokenRecord {
            client_id: client.to_owned(),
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
        };
        let mut state = ClientAuthState::default();
        state.retention_policy = Some(policy());
        install_manager_shape(&mut state);
        assert!(
            ClientAuthAuthority::from_state_for_test(state.clone())
                .check_loaded_token_bounds()
                .is_ok()
        );
        for verifier in ["a", "b"] {
            state
                .tokens
                .insert(verifier.repeat(64), token("client-one"));
        }
        assert!(
            ClientAuthAuthority::from_state_for_test(state.clone())
                .check_loaded_token_bounds()
                .is_ok(),
            "the bound itself is admitted"
        );
        let mut over = state.clone();
        over.tokens.insert("c".repeat(64), token("client-one"));
        let refusal = ClientAuthAuthority::from_state_for_test(over)
            .check_loaded_token_bounds()
            .unwrap_err();
        assert!(refusal.contains("per-client bound of 2"), "{refusal}");
        let mut foreign = state;
        foreign
            .tokens
            .insert("d".repeat(64), token("client-unregistered"));
        let refusal = ClientAuthAuthority::from_state_for_test(foreign)
            .check_loaded_token_bounds()
            .unwrap_err();
        assert!(refusal.contains("not registered"), "{refusal}");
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

    fn signed_test_assertion(
        client_id: &str,
        key_id: &str,
        seed: u8,
        jti: &str,
        iat: u64,
        exp: u64,
    ) -> String {
        use ed25519_dalek::{Signer, SigningKey};

        let header = serde_json::json!({
            "alg": "EdDSA",
            "typ": "JWT",
            "kid": key_id,
        });
        let claims = serde_json::json!({
            "iss": client_id,
            "sub": client_id,
            "aud": "https://token.test",
            "jti": jti,
            "iat": iat,
            "exp": exp,
        });
        let signing_input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).unwrap()),
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap()),
        );
        let signature = SigningKey::from_bytes(&[seed; 32]).sign(signing_input.as_bytes());
        format!(
            "{signing_input}.{}",
            URL_SAFE_NO_PAD.encode(signature.to_bytes())
        )
    }

    fn test_workload_pair(
        client_id: &str,
        application_id: &str,
        seed: u8,
        grant_expires_at: u64,
    ) -> (RegisteredWorkloadClient, WorkloadGrant) {
        let verifying_key = ed25519_dalek::SigningKey::from_bytes(&[seed; 32])
            .verifying_key()
            .to_bytes();
        (
            RegisteredWorkloadClient {
                client_id: client_id.to_owned(),
                token_endpoint_audience: "https://token.test".to_owned(),
                key_id: format!("key-{client_id}"),
                verifying_key,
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
                expires_at: grant_expires_at,
            },
        )
    }

    #[test]
    fn cross_client_expired_tokens_do_not_lock_out_client_at_capacity() {
        let mut bounded = policy();
        bounded.max_live_tokens_per_client = 2;
        let mut authority = ClientAuthAuthority::new();
        authority.state.retention_policy = Some(bounded);

        let (reg_a, grant_a) = test_workload_pair("client-a", "app-a", 11, 10_000);
        let (reg_b, grant_b) = test_workload_pair("client-b", "app-b", 22, 10_000);
        authority.register(reg_a, grant_a.clone()).unwrap();
        authority.register(reg_b, grant_b.clone()).unwrap();

        let make_token = |grant: &WorkloadGrant, expires_at: u64| TokenRecord {
            client_id: grant.client_id.clone(),
            workload_id: grant.workload_id.clone(),
            application_id: grant.application_id.clone(),
            tenant_id: grant.tenant_id.clone(),
            environment: grant.environment.clone(),
            audience: grant.audience.clone(),
            purpose: grant.purpose.clone(),
            scopes: grant.scopes.clone(),
            client_epoch: 1,
            key_epoch: 1,
            mandate_epoch: grant.mandate_epoch,
            grant_epoch: grant.grant_epoch,
            policy_root_epoch: grant.policy_root_epoch,
            expires_at,
        };

        // Client B holds more than PRUNE_BATCH earlier expired tokens.
        for index in 0..(PRUNE_BATCH as u64 + 10) {
            authority.insert_token(
                encode_hex(&Sha256::digest(format!("client-b-{index}").as_bytes())),
                make_token(&grant_b, 100),
            );
        }
        // Client A is at its per-client cap with later expired tokens.
        for index in 0..2_u64 {
            authority.insert_token(
                encode_hex(&Sha256::digest(format!("client-a-{index}").as_bytes())),
                make_token(&grant_a, 200),
            );
        }

        let auth_a = AuthenticatedClient {
            client_id: "client-a".to_owned(),
            assertion_jti: "jti-a-1".to_owned(),
            client_epoch: 1,
            key_epoch: 1,
        };
        let first = authority.issue_registered_token(
            &auth_a,
            TokenEntropy::from_csprng([1; 32]).unwrap(),
            300,
        );
        assert!(
            first.is_ok(),
            "client-a must evict its own expired tokens rather than rolling back: {first:?}"
        );
        assert_eq!(authority.indexes.retained_tokens_of("client-a"), 1);
        assert_eq!(
            authority.indexes.client_token_expiry,
            ClientAuthIndexes::rebuild(&authority.state).client_token_expiry
        );

        // Second live token fits within the cap of 2; third live token is still refused.
        authority
            .issue_registered_token(&auth_a, TokenEntropy::from_csprng([2; 32]).unwrap(), 300)
            .unwrap();
        assert_eq!(
            authority
                .issue_registered_token(&auth_a, TokenEntropy::from_csprng([3; 32]).unwrap(), 300)
                .unwrap_err(),
            ClientAuthError::TokenCapacity
        );
    }

    #[test]
    fn cross_client_expired_replays_do_not_lock_out_client_at_capacity() {
        let mut bounded = policy();
        bounded.max_live_assertions_per_client = 2;
        let mut authority = ClientAuthAuthority::new();
        authority.state.retention_policy = Some(bounded);

        let (reg_a, grant_a) = test_workload_pair("client-a", "app-a", 33, 10_000);
        let (reg_b, grant_b) = test_workload_pair("client-b", "app-b", 44, 10_000);
        authority.register(reg_a, grant_a).unwrap();
        authority.register(reg_b, grant_b).unwrap();

        // Client B holds more than PRUNE_BATCH earlier expired replay entries.
        for index in 0..(PRUNE_BATCH as u64 + 10) {
            authority.insert_replay(
                replay_key("client-b", &format!("old-b-{index}")),
                ReplayRecord {
                    client_id: "client-b".to_owned(),
                    expires_at: 100,
                },
            );
        }
        // Client A is at its per-client replay cap with later expired entries.
        for index in 0..2_u64 {
            authority.insert_replay(
                replay_key("client-a", &format!("old-a-{index}")),
                ReplayRecord {
                    client_id: "client-a".to_owned(),
                    expires_at: 200,
                },
            );
        }

        let jwt_1 = signed_test_assertion("client-a", "key-client-a", 33, "fresh-1", 300, 400);
        let auth_1 = authority.authenticate_registered(
            ClientAssertionRequest {
                client_id: "client-a",
                client_assertion_type: CLIENT_ASSERTION_TYPE,
                client_assertion: &jwt_1,
            },
            300,
        );
        assert!(
            auth_1.is_ok(),
            "client-a must evict its own expired replays rather than rolling back: {auth_1:?}"
        );
        assert_eq!(authority.indexes.retained_replays_of("client-a"), 1);
        assert_eq!(
            authority.indexes.client_replay_expiry,
            ClientAuthIndexes::rebuild(&authority.state).client_replay_expiry
        );

        // Second live replay fits within cap of 2; third live replay is still refused.
        let jwt_2 = signed_test_assertion("client-a", "key-client-a", 33, "fresh-2", 300, 400);
        authority
            .authenticate_registered(
                ClientAssertionRequest {
                    client_id: "client-a",
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &jwt_2,
                },
                300,
            )
            .unwrap();
        let jwt_3 = signed_test_assertion("client-a", "key-client-a", 33, "fresh-3", 300, 400);
        assert_eq!(
            authority
                .authenticate_registered(
                    ClientAssertionRequest {
                        client_id: "client-a",
                        client_assertion_type: CLIENT_ASSERTION_TYPE,
                        client_assertion: &jwt_3,
                    },
                    300,
                )
                .unwrap_err(),
            ClientAuthError::ReplayCapacity
        );
    }

    #[test]
    fn idle_gap_over_4096_seconds_does_not_lock_out_tokens_or_replays() {
        let mut bounded = policy();
        bounded.max_live_tokens_per_client = 2;
        bounded.max_live_assertions_per_client = 2;
        let mut authority = ClientAuthAuthority::new();
        authority.state.retention_policy = Some(bounded);

        let (reg_a, grant_a) = test_workload_pair("client-a", "app-a", 55, 100_000);
        authority.register(reg_a, grant_a).unwrap();

        // Fill both replay and token caps at t = 1_000 (assertions expire at 1_200, tokens at 1_600).
        // Start oldest cursors at 0 so the idle gap before the first occupied bucket is also >4_096s
        // when we advance far past both the empty prefix and the expired buckets.
        let start = 10_000_u64;
        for index in 0..2_u8 {
            let jwt = signed_test_assertion(
                "client-a",
                "key-client-a",
                55,
                &format!("pre-gap-{index}"),
                start,
                start + 200,
            );
            let authenticated = authority
                .authenticate_registered(
                    ClientAssertionRequest {
                        client_id: "client-a",
                        client_assertion_type: CLIENT_ASSERTION_TYPE,
                        client_assertion: &jwt,
                    },
                    start,
                )
                .unwrap();
            authority
                .issue_registered_token(
                    &authenticated,
                    TokenEntropy::from_csprng([index + 1; 32]).unwrap(),
                    start,
                )
                .unwrap();
        }
        assert_eq!(authority.indexes.retained_replays_of("client-a"), 2);
        assert_eq!(authority.indexes.retained_tokens_of("client-a"), 2);

        // Advance well beyond 4_096 seconds of idle time.
        let after_gap = start + 50_000;
        let jwt = signed_test_assertion(
            "client-a",
            "key-client-a",
            55,
            "post-gap-1",
            after_gap,
            after_gap + 200,
        );
        let authenticated = authority
            .authenticate_registered(
                ClientAssertionRequest {
                    client_id: "client-a",
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &jwt,
                },
                after_gap,
            )
            .unwrap();
        authority
            .issue_registered_token(
                &authenticated,
                TokenEntropy::from_csprng([9; 32]).unwrap(),
                after_gap,
            )
            .unwrap();

        assert_eq!(authority.indexes.retained_replays_of("client-a"), 1);
        assert_eq!(authority.indexes.retained_tokens_of("client-a"), 1);
        assert!(authority.indexes.replay_oldest > after_gap);
        assert!(authority.indexes.token_oldest > after_gap);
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
    fn restore_refuses_every_non_current_version() {
        for version in [0, 8, 9, 10, 11, 12, 14, 255] {
            let empty = ClientAuthState {
                version,
                ..ClientAuthState::default()
            };
            assert_eq!(
                ClientAuthAuthority::restore(empty).unwrap_err(),
                ClientAuthError::UnsupportedStateVersion,
                "empty version {version}"
            );
            let mut queued = ClientAuthState {
                version,
                ..ClientAuthState::default()
            };
            queued.registration_requests.insert(
                "request-one".to_owned(),
                pending_request("request-one", "application-one"),
            );
            assert_eq!(
                ClientAuthAuthority::restore(queued).unwrap_err(),
                ClientAuthError::UnsupportedStateVersion,
                "queued version {version}"
            );
        }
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
#[path = "client_auth_rows_fixture.rs"]
pub(crate) mod rows_fixture;

#[cfg(test)]
#[path = "client_auth_rows_tests.rs"]
mod rows_tests;

#[path = "client_auth_rows.rs"]
mod rows;
pub(crate) use rows::refuse as rows_refuse;
pub use rows::{
    ADJUDICATION_CLIENT_ROWS, APPLICATION_AUTHORITY_ROWS, ASSERTION_REPLAY_ROWS,
    AuthorityRowRefused, CONSUMED_ONBOARDING_PACKAGE_ROWS, ClientAuthHeadScalars, ClientAuthLoader,
    GRANT_ROWS, IDENTITY_PROPOSAL_ROWS, META_ROWS, ONBOARDING_PACKAGE_ROWS,
    REGISTRATION_APPROVED_ROWS, REGISTRATION_REQUEST_ROWS, REGISTRATION_ROWS,
    RETIRED_ADJUDICATOR_KEY_ROWS, TokenRowChange,
};
