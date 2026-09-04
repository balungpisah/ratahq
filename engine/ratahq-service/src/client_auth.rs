//! Strict confidential-workload client authentication and opaque access-token authority.
//!
//! This is deliberately not a general JWT or OAuth implementation. It accepts one fail-closed
//! `private_key_jwt` profile (`EdDSA`, a registered `kid`, scalar audience, and a fixed claim
//! vocabulary), and it issues only subjectless workload access tokens. Authorization remains a
//! separate call which consumes an externally established workload grant; this module never
//! computes trust, roles, membership, or policy.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ed25519_dalek::{Signature, VerifyingKey};
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};

pub const CLIENT_ASSERTION_TYPE: &str = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";
pub const MIN_IDEMPOTENCY_KEY_BYTES: usize = 22;
pub const MAX_IDEMPOTENCY_KEY_BYTES: usize = 128;
const MAX_ASSERTION_LIFETIME_SECONDS: u64 = 300;
const MAX_TOKEN_LIFETIME_SECONDS: u64 = 600;
const MAX_ASSERTION_BYTES: usize = 8 * 1024;
pub const MAX_CONSUMER_IDENTIFIER_BYTES: usize = 128;
const MAX_SCOPES: usize = 32;
const MAX_IDEMPOTENCY_AGE_SECONDS: u64 = 7 * 24 * 60 * 60;
const MAX_IDEMPOTENCY_FUTURE_SKEW_SECONDS: u64 = 5 * 60;
const MAX_REPLAY_HORIZON_SECONDS: u64 =
    MAX_IDEMPOTENCY_AGE_SECONDS + MAX_IDEMPOTENCY_FUTURE_SKEW_SECONDS;
const MAX_RETAINED_OPERATIONS: usize = 10_000;
const MAX_RETAINED_ASSERTIONS: usize = 10_000;
const MAX_RETAINED_TOKENS: usize = 10_000;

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
    application_authority: BTreeMap<String, Vec<u8>>,
    onboarding_packages: BTreeMap<String, Vec<u8>>,
    eligible_clients: BTreeSet<String>,
    operations: BTreeMap<String, StoredOperation>,
    /// Authoritative typed contribution claims, namespaced by tenant/application/claim id.
    /// These are part of the sealed service state; affirmative/adverse pair counts never enter
    /// this map and are derived only when a purpose-bound passport is read.
    #[serde(default)]
    contribution_claims: BTreeMap<String, Vec<u8>>,
    /// Append-only lifecycle events, namespaced by tenant/application/event id.
    #[serde(default)]
    contribution_events: BTreeMap<String, Vec<u8>>,
    /// The current participation epoch first established by an admitted typed claim.
    #[serde(default)]
    contribution_subject_epochs: BTreeMap<String, u64>,
    consumed_onboarding_packages: BTreeSet<String>,
    replay: BTreeMap<String, ReplayRecord>,
    tokens: BTreeMap<String, TokenRecord>,
}

impl Default for ClientAuthState {
    fn default() -> Self {
        Self {
            version: 4,
            retention_policy: Some(RetentionPolicy {
                idempotency_max_age_seconds: MAX_IDEMPOTENCY_AGE_SECONDS,
                idempotency_max_future_skew_seconds: MAX_IDEMPOTENCY_FUTURE_SKEW_SECONDS,
                replay_horizon_seconds: MAX_REPLAY_HORIZON_SECONDS,
                max_operations: MAX_RETAINED_OPERATIONS,
                max_assertion_replays: MAX_RETAINED_ASSERTIONS,
                max_tokens: MAX_RETAINED_TOKENS,
            }),
            clock_high_water_unix_seconds: 0,
            registrations: BTreeMap::new(),
            grants: BTreeMap::new(),
            application_authority: BTreeMap::new(),
            onboarding_packages: BTreeMap::new(),
            eligible_clients: BTreeSet::new(),
            operations: BTreeMap::new(),
            contribution_claims: BTreeMap::new(),
            contribution_events: BTreeMap::new(),
            contribution_subject_epochs: BTreeMap::new(),
            consumed_onboarding_packages: BTreeSet::new(),
            replay: BTreeMap::new(),
            tokens: BTreeMap::new(),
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

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredOperation {
    client_id: String,
    application_id: String,
    tenant_id: String,
    fingerprint: String,
    operation_kind: String,
    idempotency_key: String,
    created_at_unix_seconds: u64,
    result_sha256: String,
}

pub(crate) struct OperationPreparation {
    pub operation_id: String,
    pub client_id: String,
    pub application_id: String,
    pub tenant_id: String,
    pub operation_kind: String,
    pub idempotency_key: String,
    pub fingerprint: String,
    pub result_sha256: String,
    pub created_at_unix_seconds: u64,
    pub now: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LifecycleExpectation {
    pub client_id: String,
    pub tenant_id: String,
    pub expected_client_epoch: u64,
    pub expected_key_epoch: u64,
    pub expected_grant_epoch: u64,
}

/// Service-owned bounds for token/assertion and operation replay state.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RetentionPolicy {
    pub idempotency_max_age_seconds: u64,
    pub idempotency_max_future_skew_seconds: u64,
    pub replay_horizon_seconds: u64,
    pub max_operations: usize,
    pub max_assertion_replays: usize,
    pub max_tokens: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClientAuthAuthority {
    state: ClientAuthState,
}

impl ClientAuthAuthority {
    pub(crate) fn contribution_claim(&self, key: &str) -> Option<&[u8]> {
        self.state.contribution_claims.get(key).map(Vec::as_slice)
    }

    pub(crate) fn contribution_claims(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.state
            .contribution_claims
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_slice()))
    }

    pub(crate) fn put_contribution_claim(
        &mut self,
        key: String,
        value: Vec<u8>,
    ) -> Result<(), ClientAuthError> {
        match self.state.contribution_claims.get(&key) {
            Some(existing) if existing == &value => Ok(()),
            Some(_) => Err(ClientAuthError::OperationConflict),
            None => {
                self.state.contribution_claims.insert(key, value);
                Ok(())
            }
        }
    }

    pub(crate) fn update_contribution_claim(
        &mut self,
        key: &str,
        value: Vec<u8>,
    ) -> Result<(), ClientAuthError> {
        let existing = self
            .state
            .contribution_claims
            .get_mut(key)
            .ok_or(ClientAuthError::InvalidOperation)?;
        *existing = value;
        Ok(())
    }

    pub(crate) fn contribution_event(&self, key: &str) -> Option<&[u8]> {
        self.state.contribution_events.get(key).map(Vec::as_slice)
    }

    pub(crate) fn put_contribution_event(
        &mut self,
        key: String,
        value: Vec<u8>,
    ) -> Result<(), ClientAuthError> {
        match self.state.contribution_events.get(&key) {
            Some(existing) if existing == &value => Ok(()),
            Some(_) => Err(ClientAuthError::OperationConflict),
            None => {
                self.state.contribution_events.insert(key, value);
                Ok(())
            }
        }
    }

    pub(crate) fn establish_contribution_subject_epoch(
        &mut self,
        key: String,
        epoch: u64,
    ) -> Result<(), ClientAuthError> {
        if epoch == 0 {
            return Err(ClientAuthError::LifecycleStale);
        }
        match self.state.contribution_subject_epochs.get(&key) {
            Some(current) if *current == epoch => Ok(()),
            Some(_) => Err(ClientAuthError::LifecycleStale),
            None => {
                self.state.contribution_subject_epochs.insert(key, epoch);
                Ok(())
            }
        }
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
        }
    }

    pub fn restore(state: ClientAuthState) -> Result<Self, ClientAuthError> {
        if state.version != 4 {
            return Err(ClientAuthError::UnsupportedStateVersion);
        }
        validate_restored_state(&state)?;
        Ok(Self { state })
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
        self.state
            .grants
            .insert(registration.client_id.clone(), grant);
        self.state
            .registrations
            .insert(registration.client_id.clone(), registration);
        Ok(())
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
            retention_policy.max_operations,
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
            && self.state.operations.is_empty()
        {
            self.state.retention_policy = Some(retention_policy);
            self.register(registration, grant)?;
            self.state.onboarding_packages = onboarding_packages;
            self.state.eligible_clients = eligible_clients;
            return Ok(());
        }
        if self.state.registrations.get(&client_id) == Some(&registration)
            && self.state.grants.get(&client_id) == Some(&grant)
            && self.state.onboarding_packages == onboarding_packages
            && self.state.eligible_clients == eligible_clients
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
        preparation: OperationPreparation,
    ) -> Result<u64, ClientAuthError> {
        let OperationPreparation {
            operation_id: key,
            client_id,
            application_id,
            tenant_id,
            operation_kind,
            idempotency_key,
            fingerprint,
            result_sha256,
            created_at_unix_seconds,
            now,
        } = preparation;
        if !valid_hex_digest(&key)
            || !valid_identifier(&client_id)
            || !valid_identifier(&application_id)
            || !valid_identifier(&tenant_id)
            || !valid_identifier(&operation_kind)
            || validate_idempotency_key(&idempotency_key).is_err()
            || !valid_sha256(&fingerprint)
            || !valid_sha256(&result_sha256)
        {
            return Err(ClientAuthError::InvalidOperation);
        }
        self.observe_time(now)?;
        let policy = self.retention_policy()?.clone();
        let latest = now
            .checked_add(policy.idempotency_max_future_skew_seconds)
            .ok_or(ClientAuthError::InvalidOperation)?;
        let oldest = now.saturating_sub(policy.idempotency_max_age_seconds);
        if created_at_unix_seconds < oldest || created_at_unix_seconds > latest {
            return Err(ClientAuthError::OperationStale);
        }
        let prune_before = now.saturating_sub(policy.replay_horizon_seconds);
        self.state
            .operations
            .retain(|_, operation| operation.created_at_unix_seconds >= prune_before);
        match self.state.operations.get(&key) {
            Some(existing)
                if existing.fingerprint == fingerprint
                    && existing.result_sha256 == result_sha256 =>
            {
                Ok(prune_before)
            }
            Some(_) => Err(ClientAuthError::OperationConflict),
            None => {
                let share = self.client_share(&client_id, policy.max_operations)?;
                if self
                    .state
                    .operations
                    .values()
                    .filter(|operation| operation.client_id == client_id)
                    .count()
                    >= share
                    || self.state.operations.len() >= policy.max_operations
                {
                    return Err(ClientAuthError::OperationCapacity);
                }
                self.state.operations.insert(
                    key,
                    StoredOperation {
                        client_id,
                        application_id,
                        tenant_id,
                        fingerprint,
                        operation_kind,
                        idempotency_key,
                        created_at_unix_seconds,
                        result_sha256,
                    },
                );
                Ok(prune_before)
            }
        }
    }

    pub(crate) fn operation_matches(
        &self,
        key: &str,
        fingerprint: &str,
    ) -> Result<bool, ClientAuthError> {
        match self.state.operations.get(key) {
            Some(entry) if entry.fingerprint == fingerprint => Ok(true),
            Some(_) => Err(ClientAuthError::OperationConflict),
            None => Ok(false),
        }
    }

    pub(crate) fn operation_created_at(&self, key: &str) -> Option<u64> {
        self.state
            .operations
            .get(key)
            .map(|operation| operation.created_at_unix_seconds)
    }

    pub(crate) fn operation_key_by_id(
        &self,
        key: &str,
        client_id: &str,
        application_id: &str,
        tenant_id: &str,
    ) -> Result<Option<ratahq_store::OperationKey>, ClientAuthError> {
        match self.state.operations.get(key) {
            Some(entry)
                if entry.client_id == client_id
                    && entry.application_id == application_id
                    && entry.tenant_id == tenant_id =>
            {
                Ok(Some(ratahq_store::OperationKey {
                    client_id: entry.client_id.clone(),
                    application_id: entry.application_id.clone(),
                    tenant_id: entry.tenant_id.clone(),
                    api_major: "1".to_owned(),
                    operation_kind: entry.operation_kind.clone(),
                    idempotency_key: entry.idempotency_key.clone(),
                }))
            }
            Some(_) => Err(ClientAuthError::ContextMismatch),
            None => Ok(None),
        }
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
        let signature = Signature::from_slice(&signature_bytes)
            .map_err(|_| ClientAuthError::InvalidSignature)?;
        let signing_input = format!("{encoded_header}.{encoded_claims}");
        key.verify_strict(signing_input.as_bytes(), &signature)
            .map_err(|_| ClientAuthError::InvalidSignature)?;

        validate_claims(&claims, registered, now)?;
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
    OperationConflict,
    OnboardingClosed,
    BootstrapMismatch,
    RetentionPolicyMissing,
    OperationStale,
    OperationCapacity,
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
            Self::OperationConflict => "idempotency-conflict",
            Self::OnboardingClosed => "application-onboarding-closed",
            Self::BootstrapMismatch => "management-bootstrap-mismatch",
            Self::RetentionPolicyMissing => "retention-policy-missing",
            Self::OperationStale => "idempotency-window-stale",
            Self::OperationCapacity => "operation-capacity-exhausted",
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
    if claims.iat > now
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
        || policy.max_operations == 0
        || policy.max_assertion_replays == 0
        || policy.max_tokens == 0
        || policy.idempotency_max_age_seconds > MAX_IDEMPOTENCY_AGE_SECONDS
        || policy.idempotency_max_future_skew_seconds > MAX_IDEMPOTENCY_FUTURE_SKEW_SECONDS
        || policy.replay_horizon_seconds > MAX_REPLAY_HORIZON_SECONDS
        || policy.max_operations > MAX_RETAINED_OPERATIONS
        || policy.max_assertion_replays > MAX_RETAINED_ASSERTIONS
        || policy.max_tokens > MAX_RETAINED_TOKENS
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    Ok(())
}

fn validate_restored_state(state: &ClientAuthState) -> Result<(), ClientAuthError> {
    let populated = !state.registrations.is_empty()
        || !state.grants.is_empty()
        || !state.application_authority.is_empty()
        || !state.onboarding_packages.is_empty()
        || !state.eligible_clients.is_empty()
        || !state.operations.is_empty()
        || !state.contribution_claims.is_empty()
        || !state.contribution_events.is_empty()
        || !state.contribution_subject_epochs.is_empty()
        || !state.consumed_onboarding_packages.is_empty()
        || !state.replay.is_empty()
        || !state.tokens.is_empty();
    let policy = match state.retention_policy.as_ref() {
        Some(policy) => {
            validate_retention_policy(policy)?;
            policy
        }
        None if populated || state.clock_high_water_unix_seconds != 0 => {
            return Err(ClientAuthError::RetentionPolicyMissing);
        }
        None => return Ok(()),
    };
    if state.operations.len() > policy.max_operations
        || state.replay.len() > policy.max_assertion_replays
        || state.tokens.len() > policy.max_tokens
    {
        return Err(ClientAuthError::InvalidOperation);
    }
    if !crate::consumer::contribution_state_is_valid(
        &state.contribution_claims,
        &state.contribution_events,
        &state.contribution_subject_epochs,
    ) {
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
        if non_package_clients.len() != 1 {
            return Err(ClientAuthError::InvalidOperation);
        }
        let mut expected_eligible = package_clients;
        expected_eligible.insert(non_package_clients[0].clone());
        if state.eligible_clients != expected_eligible
            || [
                policy.max_operations,
                policy.max_assertion_replays,
                policy.max_tokens,
            ]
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
    for (operation_id, operation) in &state.operations {
        if !valid_hex_digest(operation_id)
            || !valid_identifier(&operation.client_id)
            || !valid_identifier(&operation.application_id)
            || !valid_identifier(&operation.tenant_id)
            || !valid_identifier(&operation.operation_kind)
            || validate_idempotency_key(&operation.idempotency_key).is_err()
            || !valid_sha256(&operation.fingerprint)
            || !valid_sha256(&operation.result_sha256)
            || operation.created_at_unix_seconds == 0
            || operation.created_at_unix_seconds
                > state
                    .clock_high_water_unix_seconds
                    .saturating_add(policy.idempotency_max_future_skew_seconds)
        {
            return Err(ClientAuthError::InvalidOperation);
        }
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

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(char::from(HEX[usize::from(byte >> 4)]));
        output.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    output
}

fn decode_base64url(input: &str) -> Result<Vec<u8>, ClientAuthError> {
    if input.is_empty() || input.contains('=') || input.len() % 4 == 1 {
        return Err(ClientAuthError::InvalidBase64);
    }
    let mut output = Vec::with_capacity(input.len() * 3 / 4);
    let mut accumulator = 0_u32;
    let mut bits = 0_u8;
    for byte in input.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return Err(ClientAuthError::InvalidBase64),
        };
        accumulator = (accumulator << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            output.push(((accumulator >> bits) & 0xff) as u8);
            accumulator &= if bits == 0 { 0 } else { (1_u32 << bits) - 1 };
        }
    }
    // Non-zero unused bits would admit multiple encodings of the same bytes.
    if bits > 0 && (accumulator & ((1_u32 << bits) - 1)) != 0 {
        return Err(ClientAuthError::InvalidBase64);
    }
    Ok(output)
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
            max_operations: 2,
            max_assertion_replays: 2,
            max_tokens: 2,
        }
    }

    fn operation(created_at: u64) -> StoredOperation {
        StoredOperation {
            client_id: "client-one".to_owned(),
            application_id: "application-one".to_owned(),
            tenant_id: "tenant-one".to_owned(),
            fingerprint: format!("sha256:{}", "a".repeat(64)),
            operation_kind: "submit".to_owned(),
            idempotency_key: "key-one-opaque-value-001".to_owned(),
            created_at_unix_seconds: created_at,
            result_sha256: format!("sha256:{}", "b".repeat(64)),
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
        state.eligible_clients.insert("client-one".to_owned());
        state
            .registrations
            .insert("client-one".to_owned(), registration);
        state.grants.insert("client-one".to_owned(), grant);
    }

    #[test]
    fn restore_revalidates_retention_capacity_and_canonical_operation_metadata() {
        let mut state = ClientAuthState::default();
        state.retention_policy = Some(policy());
        state.clock_high_water_unix_seconds = 100;
        install_manager_shape(&mut state);
        state.operations.insert("a".repeat(64), operation(100));
        assert!(ClientAuthAuthority::restore(state.clone()).is_ok());

        state.operations.insert("B".repeat(64), operation(100));
        assert_eq!(
            ClientAuthAuthority::restore(state).unwrap_err(),
            ClientAuthError::InvalidOperation
        );

        let mut over_capacity = ClientAuthState::default();
        let mut bounded = policy();
        bounded.max_operations = 1;
        over_capacity.retention_policy = Some(bounded);
        over_capacity.clock_high_water_unix_seconds = 100;
        install_manager_shape(&mut over_capacity);
        over_capacity
            .operations
            .insert("a".repeat(64), operation(100));
        over_capacity
            .operations
            .insert("b".repeat(64), operation(100));
        assert_eq!(
            ClientAuthAuthority::restore(over_capacity).unwrap_err(),
            ClientAuthError::InvalidOperation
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

    #[test]
    fn policy_ceiling_keeps_worst_case_authority_below_store_snapshot_limit() {
        let mut unbounded = policy();
        unbounded.max_tokens = MAX_RETAINED_TOKENS + 1;
        assert_eq!(
            validate_retention_policy(&unbounded).unwrap_err(),
            ClientAuthError::InvalidOperation
        );

        // Conservative JSON upper bound: every retained token may carry 32 maximum-length
        // scopes plus all fixed maximum-length coordinates; operations/replays receive similarly
        // padded bounds. This intentionally overcounts punctuation and map keys.
        let token_bytes = (32 + 12) * MAX_CONSUMER_IDENTIFIER_BYTES + 2_048;
        let operation_bytes = 12 * MAX_CONSUMER_IDENTIFIER_BYTES + 1_024;
        let replay_bytes = 4 * MAX_CONSUMER_IDENTIFIER_BYTES + 512;
        let worst_case = MAX_RETAINED_TOKENS * token_bytes
            + MAX_RETAINED_OPERATIONS * operation_bytes
            + MAX_RETAINED_ASSERTIONS * replay_bytes
            + 4 * 1024 * 1024;
        assert!(worst_case < ratahq_store::MAX_SERVICE_SNAPSHOT_BYTES);
    }

    #[test]
    fn operation_window_prunes_only_beyond_horizon_and_refuses_capacity_and_rollback() {
        let mut authority = ClientAuthAuthority::new();
        authority.state.retention_policy = Some(policy());
        let prepare = |authority: &mut ClientAuthAuthority, key_byte: char, created_at, now| {
            authority.prepare_operation(OperationPreparation {
                operation_id: key_byte.to_string().repeat(64),
                client_id: "client-one".to_owned(),
                application_id: "application-one".to_owned(),
                tenant_id: "tenant-one".to_owned(),
                operation_kind: "submit".to_owned(),
                idempotency_key: format!("key-{key_byte}-opaque-value-001"),
                fingerprint: format!("sha256:{}", key_byte.to_string().repeat(64)),
                result_sha256: format!("sha256:{}", "f".repeat(64)),
                created_at_unix_seconds: created_at,
                now,
            })
        };
        prepare(&mut authority, 'a', 100, 100).unwrap();
        prepare(&mut authority, 'b', 100, 100).unwrap();
        assert_eq!(
            prepare(&mut authority, 'c', 100, 100).unwrap_err(),
            ClientAuthError::OperationCapacity
        );
        // At 711 the proven cutoff is 101, so both creation-time-100 entries may be removed.
        prepare(&mut authority, 'd', 711, 711).unwrap();
        assert_eq!(authority.state.operations.len(), 1);
        assert_eq!(
            prepare(&mut authority, 'e', 100, 711).unwrap_err(),
            ClientAuthError::OperationStale
        );
        assert_eq!(
            authority.observe_service_time(710).unwrap_err(),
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
}
