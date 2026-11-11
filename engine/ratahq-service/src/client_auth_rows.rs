//! Client authority as authority rows (R8, `docs/plans/2026-11-10-authority-rows-design.md`
//! section 1, "Client authority" table): a full export, the change set of the commands since a
//! base, and a loader that rebuilds the authority from rows through the same checks as the
//! sealed restore.
//!
//! Row values are JSON through the records' existing codecs (lead decision 10). Registrations
//! and grants carry their tenant; every other row is authority-wide and carries none. The
//! service clock and the contribution chain head are head scalars ([`ClientAuthHeadScalars`]),
//! never rows. Tokens are a separate kind ([`TokenRowChange`]) for the token table, which sits
//! outside the digest (design section 6); assertion-replay entries are ordinary rows inside it
//! (lead decision 3). The staged contribution records are transient and never rows.

use std::fmt;

use ratahq_state::RowChange;
use serde::de::DeserializeOwned;

use super::*;

/// The retention policy. Key `-`. Absent until the management authority installs one.
pub const META_ROWS: &str = "client/meta";
pub const REGISTRATION_ROWS: &str = "client/registration";
pub const GRANT_ROWS: &str = "client/grant";
pub const APPLICATION_AUTHORITY_ROWS: &str = "client/application-authority";
pub const ONBOARDING_PACKAGE_ROWS: &str = "client/onboarding-package";
pub const CONSUMED_ONBOARDING_PACKAGE_ROWS: &str = "client/consumed-onboarding-package";
pub const REGISTRATION_APPROVED_ROWS: &str = "client/registration-approved";
pub const ADJUDICATION_CLIENT_ROWS: &str = "client/adjudication-client";
/// Keyed by the lowercase hex of the verifying key.
pub const RETIRED_ADJUDICATOR_KEY_ROWS: &str = "client/retired-adjudicator-key";
pub const REGISTRATION_REQUEST_ROWS: &str = "client/registration-request";
pub const IDENTITY_PROPOSAL_ROWS: &str = "client/identity-proposal";
/// Keyed by `sha256(client \0 jti)` hex.
pub const ASSERTION_REPLAY_ROWS: &str = "client/assertion-replay";

const META_KEY: &str = "-";

/// One token-table row to insert or delete. Token rows are never updated: a token is inserted
/// once and deleted when pruned.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TokenRowChange {
    /// 64 lowercase hex characters: the SHA-256 of the bearer token.
    pub verifier: String,
    pub client_id: String,
    pub expires_at_unix_seconds: u64,
    /// The token record's JSON; `None` deletes the row.
    pub value: Option<Vec<u8>>,
}

/// The client-authority scalars the head carries instead of rows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClientAuthHeadScalars {
    pub clock_high_water_unix_seconds: u64,
    pub contribution_chain_length: u64,
    pub contribution_chain_head_sha256: String,
}

/// A row set that cannot be exported or loaded, with what was wrong with it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorityRowRefused {
    pub detail: String,
}

impl fmt::Display for AuthorityRowRefused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.detail)
    }
}

impl std::error::Error for AuthorityRowRefused {}

pub(crate) fn refuse(detail: String) -> AuthorityRowRefused {
    AuthorityRowRefused { detail }
}

#[derive(PartialEq, Serialize)]
struct MetaRow<'a> {
    retention_policy: &'a RetentionPolicy,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MetaRowWire {
    retention_policy: RetentionPolicy,
}

#[derive(PartialEq, Serialize)]
struct BytesRow<'a> {
    application_id: &'a str,
    #[serde(serialize_with = "crate::sealed_bytes::bytes::serialize")]
    bytes: &'a [u8],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BytesRowWire {
    application_id: String,
    #[serde(deserialize_with = "crate::sealed_bytes::bytes::deserialize")]
    bytes: Vec<u8>,
}

#[derive(PartialEq, Serialize)]
struct ApplicationRow<'a> {
    application_id: &'a str,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplicationRowWire {
    application_id: String,
}

#[derive(PartialEq, Serialize)]
struct ClientRow<'a> {
    client_id: &'a str,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClientRowWire {
    client_id: String,
}

#[derive(PartialEq, Serialize)]
struct KeyRow<'a> {
    verifying_key: &'a [u8; 32],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyRowWire {
    verifying_key: [u8; 32],
}

/// A row's value, typed, so a change is found by comparing values and only changed rows are
/// encoded.
#[derive(PartialEq, Serialize)]
#[serde(untagged)]
enum RowValue<'a> {
    Meta(MetaRow<'a>),
    Registration(&'a RegisteredWorkloadClient),
    Grant(&'a WorkloadGrant),
    Bytes(BytesRow<'a>),
    Application(ApplicationRow<'a>),
    Client(ClientRow<'a>),
    Key(KeyRow<'a>),
    Request(&'a StoredRegistrationRequest),
    Proposal(&'a StoredIdentityProposal),
    Replay(&'a ReplayRecord),
}

impl RowValue<'_> {
    /// Equal values; a value both states share (the same allocation) is equal without a
    /// field-by-field comparison.
    fn same_as(&self, other: &Self) -> bool {
        let shared = match (self, other) {
            (Self::Registration(left), Self::Registration(right)) => std::ptr::eq(*left, *right),
            (Self::Grant(left), Self::Grant(right)) => std::ptr::eq(*left, *right),
            (Self::Request(left), Self::Request(right)) => std::ptr::eq(*left, *right),
            (Self::Proposal(left), Self::Proposal(right)) => std::ptr::eq(*left, *right),
            (Self::Replay(left), Self::Replay(right)) => std::ptr::eq(*left, *right),
            _ => false,
        };
        shared || self == other
    }
}

struct Row<'a> {
    collection: &'static str,
    key: String,
    tenant: Option<&'a str>,
    value: RowValue<'a>,
}

impl Row<'_> {
    fn same_as(&self, other: &Self) -> bool {
        self.tenant == other.tenant && self.value.same_as(&other.value)
    }

    fn encode(&self) -> Result<RowChange, AuthorityRowRefused> {
        let value = serde_json::to_vec(&self.value).map_err(|error| {
            refuse(format!(
                "row {} {} does not encode: {error}",
                self.collection, self.key
            ))
        })?;
        Ok(RowChange {
            collection: self.collection,
            key: self.key.clone(),
            tenant: self.tenant.map(str::to_owned),
            value: Some(value),
        })
    }

    fn deletion(&self) -> RowChange {
        RowChange {
            collection: self.collection,
            key: self.key.clone(),
            tenant: self.tenant.map(str::to_owned),
            value: None,
        }
    }
}

struct TokenRow<'a> {
    verifier: &'a str,
    record: &'a TokenRecord,
}

impl TokenRow<'_> {
    fn encode(&self) -> Result<TokenRowChange, AuthorityRowRefused> {
        let value = serde_json::to_vec(self.record)
            .map_err(|error| refuse(format!("token {} does not encode: {error}", self.verifier)))?;
        Ok(TokenRowChange {
            value: Some(value),
            ..self.deletion()
        })
    }

    fn deletion(&self) -> TokenRowChange {
        TokenRowChange {
            verifier: self.verifier.to_owned(),
            client_id: self.record.client_id.clone(),
            expires_at_unix_seconds: self.record.expires_at,
            value: None,
        }
    }
}

impl ClientAuthAuthority {
    pub fn head_scalars(&self) -> ClientAuthHeadScalars {
        ClientAuthHeadScalars {
            clock_high_water_unix_seconds: self.state.clock_high_water_unix_seconds,
            contribution_chain_length: self.state.contribution_chain.length,
            contribution_chain_head_sha256: self.state.contribution_chain.head_sha256.clone(),
        }
    }

    fn meta_row(&self) -> Option<Row<'_>> {
        let retention_policy = self.state.retention_policy.as_ref()?;
        Some(Row {
            collection: META_ROWS,
            key: META_KEY.to_owned(),
            tenant: None,
            value: RowValue::Meta(MetaRow { retention_policy }),
        })
    }

    fn registration_row(&self, client: &str) -> Option<Row<'_>> {
        let registration = self.state.registrations.get(client)?;
        Some(Row {
            collection: REGISTRATION_ROWS,
            key: client.to_owned(),
            tenant: Some(&registration.tenant_id),
            value: RowValue::Registration(registration),
        })
    }

    fn grant_row(&self, client: &str) -> Option<Row<'_>> {
        let grant = self.state.grants.get(client)?;
        Some(Row {
            collection: GRANT_ROWS,
            key: client.to_owned(),
            tenant: Some(&grant.tenant_id),
            value: RowValue::Grant(grant),
        })
    }

    fn bytes_row<'a>(
        collection: &'static str,
        map: &'a CowMap<String, Vec<u8>>,
        application: &'a str,
    ) -> Option<Row<'a>> {
        let bytes = map.get(application)?;
        Some(Row {
            collection,
            key: application.to_owned(),
            tenant: None,
            value: RowValue::Bytes(BytesRow {
                application_id: application,
                bytes,
            }),
        })
    }

    fn application_authority_row<'a>(&'a self, application: &'a str) -> Option<Row<'a>> {
        Self::bytes_row(
            APPLICATION_AUTHORITY_ROWS,
            &self.state.application_authority,
            application,
        )
    }

    fn onboarding_package_row<'a>(&'a self, application: &'a str) -> Option<Row<'a>> {
        Self::bytes_row(
            ONBOARDING_PACKAGE_ROWS,
            &self.state.onboarding_packages,
            application,
        )
    }

    fn consumed_row<'a>(&self, application: &'a str) -> Option<Row<'a>> {
        self.state
            .consumed_onboarding_packages
            .contains(application)
            .then(|| Row {
                collection: CONSUMED_ONBOARDING_PACKAGE_ROWS,
                key: application.to_owned(),
                tenant: None,
                value: RowValue::Application(ApplicationRow {
                    application_id: application,
                }),
            })
    }

    fn client_set_row<'a>(
        collection: &'static str,
        set: &CowSet<String>,
        client: &'a str,
    ) -> Option<Row<'a>> {
        set.contains(client).then(|| Row {
            collection,
            key: client.to_owned(),
            tenant: None,
            value: RowValue::Client(ClientRow { client_id: client }),
        })
    }

    fn approved_row<'a>(&self, client: &'a str) -> Option<Row<'a>> {
        Self::client_set_row(
            REGISTRATION_APPROVED_ROWS,
            &self.state.registration_approved_clients,
            client,
        )
    }

    fn adjudication_row<'a>(&self, client: &'a str) -> Option<Row<'a>> {
        Self::client_set_row(
            ADJUDICATION_CLIENT_ROWS,
            &self.state.adjudication_clients,
            client,
        )
    }

    fn retired_key_row<'a>(&self, key: &'a [u8; 32]) -> Option<Row<'a>> {
        self.state
            .retired_adjudicator_keys
            .contains(key)
            .then(|| Row {
                collection: RETIRED_ADJUDICATOR_KEY_ROWS,
                key: encode_hex(key),
                tenant: None,
                value: RowValue::Key(KeyRow { verifying_key: key }),
            })
    }

    fn request_row(&self, request: &str) -> Option<Row<'_>> {
        let stored = self.state.registration_requests.get(request)?;
        Some(Row {
            collection: REGISTRATION_REQUEST_ROWS,
            key: request.to_owned(),
            tenant: None,
            value: RowValue::Request(stored),
        })
    }

    fn proposal_row(&self, proposal: &str) -> Option<Row<'_>> {
        let stored = self.state.identity_proposals.get(proposal)?;
        Some(Row {
            collection: IDENTITY_PROPOSAL_ROWS,
            key: proposal.to_owned(),
            tenant: None,
            value: RowValue::Proposal(stored),
        })
    }

    fn replay_row(&self, key: &str) -> Option<Row<'_>> {
        let replay = self.state.replay.get(key)?;
        Some(Row {
            collection: ASSERTION_REPLAY_ROWS,
            key: key.to_owned(),
            tenant: None,
            value: RowValue::Replay(replay),
        })
    }

    fn token_row<'a>(&'a self, verifier: &'a str) -> Option<TokenRow<'a>> {
        let record = self.state.tokens.get(verifier)?;
        Some(TokenRow { verifier, record })
    }

    /// Visit every row, collection by collection, each in key order.
    fn each_row<'a>(
        &'a self,
        mut visit: impl FnMut(Row<'a>) -> Result<(), AuthorityRowRefused>,
    ) -> Result<(), AuthorityRowRefused> {
        let state = &self.state;
        let rows = self
            .meta_row()
            .into_iter()
            .chain(
                state
                    .registrations
                    .sorted_iter()
                    .filter_map(|(client, _)| self.registration_row(client)),
            )
            .chain(
                state
                    .grants
                    .sorted_iter()
                    .filter_map(|(client, _)| self.grant_row(client)),
            )
            .chain(
                state
                    .application_authority
                    .sorted_iter()
                    .filter_map(|(application, _)| self.application_authority_row(application)),
            )
            .chain(
                state
                    .onboarding_packages
                    .sorted_iter()
                    .filter_map(|(application, _)| self.onboarding_package_row(application)),
            )
            .chain(
                state
                    .consumed_onboarding_packages
                    .sorted_iter()
                    .filter_map(|application| self.consumed_row(application)),
            )
            .chain(
                state
                    .registration_approved_clients
                    .sorted_iter()
                    .filter_map(|client| self.approved_row(client)),
            )
            .chain(
                state
                    .adjudication_clients
                    .sorted_iter()
                    .filter_map(|client| self.adjudication_row(client)),
            )
            .chain(
                state
                    .retired_adjudicator_keys
                    .sorted_iter()
                    .filter_map(|key| self.retired_key_row(key)),
            )
            .chain(
                state
                    .registration_requests
                    .sorted_iter()
                    .filter_map(|(request, _)| self.request_row(request)),
            )
            .chain(
                state
                    .identity_proposals
                    .sorted_iter()
                    .filter_map(|(proposal, _)| self.proposal_row(proposal)),
            )
            .chain(
                state
                    .replay
                    .sorted_iter()
                    .filter_map(|(key, _)| self.replay_row(key)),
            );
        for row in rows {
            visit(row)?;
        }
        Ok(())
    }

    /// Every token, in verifier order.
    fn each_token(&self) -> Vec<TokenRow<'_>> {
        let mut tokens: Vec<TokenRow<'_>> = self
            .state
            .scan_tokens()
            .map(|(verifier, record)| TokenRow { verifier, record })
            .collect();
        tokens.sort_unstable_by(|left, right| left.verifier.cmp(right.verifier));
        tokens
    }

    /// Every row and every token of the authority: genesis, tests and the change-capture oracle.
    pub fn rows(
        &self,
        mut emit_row: impl FnMut(RowChange),
        mut emit_token: impl FnMut(TokenRowChange),
    ) -> Result<(), AuthorityRowRefused> {
        self.each_row(|row| {
            emit_row(row.encode()?);
            Ok(())
        })?;
        for token in self.each_token() {
            emit_token(token.encode()?);
        }
        Ok(())
    }

    /// The rows and tokens written and deleted since `base`, draining the touched keys.
    ///
    /// Correct when `base` is the authority as it stood when the touched keys were last drained
    /// (or one they were never set on, such as one just restored or loaded): only a touched key
    /// is compared, and a touched key whose value is unchanged yields nothing. The keys are
    /// drained even if encoding fails, so the caller must then discard this authority.
    pub fn take_changes(
        &mut self,
        base: &Self,
        mut emit_row: impl FnMut(RowChange),
        emit_token: impl FnMut(TokenRowChange),
    ) -> Result<(), AuthorityRowRefused> {
        self.take_changes_with_base(base, |row, _| emit_row(row), emit_token)
    }

    /// [`Self::take_changes`], also reporting whether `base` held each emitted row's key.
    pub(crate) fn take_changes_with_base(
        &mut self,
        base: &Self,
        mut emit_row: impl FnMut(RowChange, bool),
        mut emit_token: impl FnMut(TokenRowChange),
    ) -> Result<(), AuthorityRowRefused> {
        let state = &mut self.state;
        let registrations = state.registrations.take_dirty();
        let grants = state.grants.take_dirty();
        let application_authority = state.application_authority.take_dirty();
        let onboarding_packages = state.onboarding_packages.take_dirty();
        let consumed = state.consumed_onboarding_packages.take_dirty();
        let approved = state.registration_approved_clients.take_dirty();
        let adjudication = state.adjudication_clients.take_dirty();
        let retired = state.retired_adjudicator_keys.take_dirty();
        let requests = state.registration_requests.take_dirty();
        let proposals = state.identity_proposals.take_dirty();
        let replay = state.replay.take_dirty();
        let tokens = state.tokens.take_dirty();
        self.indexes.forget_touches();

        let this = &*self;
        let mut compare = |before: Option<Row<'_>>, after: Option<Row<'_>>| {
            match (before, after) {
                (Some(before), Some(after)) if before.same_as(&after) => {}
                (before, Some(after)) => emit_row(after.encode()?, before.is_some()),
                (Some(before), None) => emit_row(before.deletion(), true),
                (None, None) => {}
            }
            Ok::<(), AuthorityRowRefused>(())
        };
        compare(base.meta_row(), this.meta_row())?;
        for client in &registrations {
            compare(base.registration_row(client), this.registration_row(client))?;
        }
        for client in &grants {
            compare(base.grant_row(client), this.grant_row(client))?;
        }
        for application in &application_authority {
            compare(
                base.application_authority_row(application),
                this.application_authority_row(application),
            )?;
        }
        for application in &onboarding_packages {
            compare(
                base.onboarding_package_row(application),
                this.onboarding_package_row(application),
            )?;
        }
        for application in &consumed {
            compare(
                base.consumed_row(application),
                this.consumed_row(application),
            )?;
        }
        for client in &approved {
            compare(base.approved_row(client), this.approved_row(client))?;
        }
        for client in &adjudication {
            compare(base.adjudication_row(client), this.adjudication_row(client))?;
        }
        for key in &retired {
            compare(base.retired_key_row(key), this.retired_key_row(key))?;
        }
        for request in &requests {
            compare(base.request_row(request), this.request_row(request))?;
        }
        for proposal in &proposals {
            compare(base.proposal_row(proposal), this.proposal_row(proposal))?;
        }
        for key in &replay {
            compare(base.replay_row(key), this.replay_row(key))?;
        }
        for verifier in &tokens {
            match (base.token_row(verifier), this.token_row(verifier)) {
                (Some(before), Some(after)) if before.record == after.record => {}
                (_, Some(after)) => emit_token(after.encode()?),
                (Some(before), None) => emit_token(before.deletion()),
                (None, None) => {}
            }
        }
        Ok(())
    }
}

/// Rebuilds a client authority from its rows and tokens, presented in any order.
///
/// [`Self::accept`] and [`Self::accept_token`] decode each row through its record's codec and
/// refuse a row whose key or tenant disagrees with its content, a duplicate, an unknown
/// collection and a deletion. [`Self::finish`] runs every check the sealed restore runs, through
/// the same code (`ClientAuthAuthority::restore`), which also refuses replay entries and
/// tokens naming an unregistered client, and rebuilds the derived indexes.
pub struct ClientAuthLoader {
    state: ClientAuthState,
    meta_seen: bool,
}

fn decode<T: DeserializeOwned>(
    collection: &str,
    key: &str,
    value: &[u8],
) -> Result<T, AuthorityRowRefused> {
    serde_json::from_slice(value)
        .map_err(|error| refuse(format!("row {collection} {key} does not decode: {error}")))
}

fn require_key(row: &RowChange, content: &str) -> Result<(), AuthorityRowRefused> {
    if row.key != content {
        return Err(refuse(format!(
            "row {} {} holds content naming {content}",
            row.collection, row.key
        )));
    }
    Ok(())
}

fn require_tenant(row: &RowChange, expected: Option<&str>) -> Result<(), AuthorityRowRefused> {
    if row.tenant.as_deref() != expected {
        return Err(refuse(format!(
            "row {} {} carries tenant {:?} but its content belongs to {expected:?}",
            row.collection, row.key, row.tenant
        )));
    }
    Ok(())
}

fn duplicate(row: &RowChange) -> AuthorityRowRefused {
    refuse(format!(
        "row {} {} is presented twice",
        row.collection, row.key
    ))
}

fn insert_unique<V: Clone>(
    map: &mut CowMap<String, V>,
    row: &RowChange,
    value: V,
) -> Result<(), AuthorityRowRefused> {
    if map.insert(row.key.clone(), value).is_some() {
        return Err(duplicate(row));
    }
    Ok(())
}

impl ClientAuthLoader {
    pub fn new(head: ClientAuthHeadScalars) -> Self {
        Self {
            state: ClientAuthState {
                retention_policy: None,
                clock_high_water_unix_seconds: head.clock_high_water_unix_seconds,
                contribution_chain: ContributionChain {
                    length: head.contribution_chain_length,
                    head_sha256: head.contribution_chain_head_sha256,
                },
                ..ClientAuthState::default()
            },
            meta_seen: false,
        }
    }

    pub fn accept(&mut self, row: &RowChange) -> Result<(), AuthorityRowRefused> {
        let Some(value) = row.value.as_deref() else {
            return Err(refuse(format!(
                "row {} {} is a deletion, not a row",
                row.collection, row.key
            )));
        };
        let state = &mut self.state;
        let (collection, key) = (row.collection, row.key.as_str());
        match collection {
            META_ROWS => {
                require_key(row, META_KEY)?;
                require_tenant(row, None)?;
                let meta: MetaRowWire = decode(collection, key, value)?;
                if std::mem::replace(&mut self.meta_seen, true) {
                    return Err(duplicate(row));
                }
                state.retention_policy = Some(meta.retention_policy);
            }
            REGISTRATION_ROWS => {
                let registration: RegisteredWorkloadClient = decode(collection, key, value)?;
                require_key(row, &registration.client_id)?;
                require_tenant(row, Some(&registration.tenant_id))?;
                insert_unique(&mut state.registrations, row, registration)?;
            }
            GRANT_ROWS => {
                let grant: WorkloadGrant = decode(collection, key, value)?;
                require_key(row, &grant.client_id)?;
                require_tenant(row, Some(&grant.tenant_id))?;
                insert_unique(&mut state.grants, row, grant)?;
            }
            APPLICATION_AUTHORITY_ROWS | ONBOARDING_PACKAGE_ROWS => {
                let bytes: BytesRowWire = decode(collection, key, value)?;
                require_key(row, &bytes.application_id)?;
                require_tenant(row, None)?;
                let map = if collection == APPLICATION_AUTHORITY_ROWS {
                    &mut state.application_authority
                } else {
                    &mut state.onboarding_packages
                };
                insert_unique(map, row, bytes.bytes)?;
            }
            CONSUMED_ONBOARDING_PACKAGE_ROWS => {
                let consumed: ApplicationRowWire = decode(collection, key, value)?;
                require_key(row, &consumed.application_id)?;
                require_tenant(row, None)?;
                if !state
                    .consumed_onboarding_packages
                    .insert(consumed.application_id)
                {
                    return Err(duplicate(row));
                }
            }
            REGISTRATION_APPROVED_ROWS | ADJUDICATION_CLIENT_ROWS => {
                let client: ClientRowWire = decode(collection, key, value)?;
                require_key(row, &client.client_id)?;
                require_tenant(row, None)?;
                let set = if collection == REGISTRATION_APPROVED_ROWS {
                    &mut state.registration_approved_clients
                } else {
                    &mut state.adjudication_clients
                };
                if !set.insert(client.client_id) {
                    return Err(duplicate(row));
                }
            }
            RETIRED_ADJUDICATOR_KEY_ROWS => {
                let retired: KeyRowWire = decode(collection, key, value)?;
                require_key(row, &encode_hex(&retired.verifying_key))?;
                require_tenant(row, None)?;
                if !state.retired_adjudicator_keys.insert(retired.verifying_key) {
                    return Err(duplicate(row));
                }
            }
            REGISTRATION_REQUEST_ROWS => {
                let request: StoredRegistrationRequest = decode(collection, key, value)?;
                require_key(row, &request.request_id)?;
                require_tenant(row, None)?;
                insert_unique(&mut state.registration_requests, row, request)?;
            }
            IDENTITY_PROPOSAL_ROWS => {
                let proposal: StoredIdentityProposal = decode(collection, key, value)?;
                require_key(row, &proposal.proposal_id)?;
                require_tenant(row, None)?;
                insert_unique(&mut state.identity_proposals, row, proposal)?;
            }
            ASSERTION_REPLAY_ROWS => {
                let replay: ReplayRecord = decode(collection, key, value)?;
                require_tenant(row, None)?;
                insert_unique(&mut state.replay, row, replay)?;
            }
            other => {
                return Err(refuse(format!(
                    "row collection {other} does not belong to the client authority"
                )));
            }
        }
        Ok(())
    }

    pub fn accept_token(&mut self, token: &TokenRowChange) -> Result<(), AuthorityRowRefused> {
        let Some(value) = token.value.as_deref() else {
            return Err(refuse(format!(
                "token {} is a deletion, not a row",
                token.verifier
            )));
        };
        let record: TokenRecord = decode("token", &token.verifier, value)?;
        if record.client_id != token.client_id || record.expires_at != token.expires_at_unix_seconds
        {
            return Err(refuse(format!(
                "token {} carries client {} expiring {} but its content names client {} \
                 expiring {}",
                token.verifier,
                token.client_id,
                token.expires_at_unix_seconds,
                record.client_id,
                record.expires_at
            )));
        }
        if self
            .state
            .tokens
            .insert(token.verifier.clone(), record)
            .is_some()
        {
            return Err(refuse(format!(
                "token {} is presented twice",
                token.verifier
            )));
        }
        Ok(())
    }

    /// The live tokens `client_id` may hold, from the rows accepted so far: the retention
    /// policy's per-client bound when `client_id` is registered. Start-up asks only once every
    /// entity row has verified (count and head tag), so the answer is authenticated and may
    /// bound the token read.
    pub fn token_bound_of(&self, client_id: &str) -> Result<usize, String> {
        let policy = self
            .state
            .retention_policy
            .as_ref()
            .ok_or_else(|| "tokens are stored but no retention policy is".to_owned())?;
        if self.state.registrations.get(client_id).is_none() {
            return Err(format!(
                "a stored token names client {client_id}, which is not registered"
            ));
        }
        Ok(policy.max_live_tokens_per_client)
    }

    /// The most token rows the accepted rows admit together: every registered client at its
    /// per-client bound. Zero without a retention policy.
    pub fn token_budget(&self) -> u64 {
        self.state.retention_policy.as_ref().map_or(0, |policy| {
            (self.state.registrations.len() as u64)
                .saturating_mul(policy.max_live_tokens_per_client as u64)
        })
    }

    pub fn finish(self) -> Result<ClientAuthAuthority, AuthorityRowRefused> {
        let mut state = self.state;
        // Loaded maps are a base, not a change.
        state.registrations.take_dirty();
        state.grants.take_dirty();
        state.application_authority.take_dirty();
        state.onboarding_packages.take_dirty();
        state.consumed_onboarding_packages.take_dirty();
        state.replay.take_dirty();
        state.tokens.take_dirty();
        state.registration_requests.take_dirty();
        state.registration_approved_clients.take_dirty();
        state.adjudication_clients.take_dirty();
        state.identity_proposals.take_dirty();
        state.retired_adjudicator_keys.take_dirty();
        ClientAuthAuthority::restore(state).map_err(|error| {
            refuse(format!(
                "client authority rows do not restore: {}",
                error.code()
            ))
        })
    }
}

/// Every row keyed by collection and key, and every token keyed by verifier.
#[cfg(test)]
pub(crate) type RowSet = (
    BTreeMap<(&'static str, String), RowChange>,
    BTreeMap<String, TokenRowChange>,
);

#[cfg(test)]
const FULL_CHECK_EVERY_COMMAND_UP_TO: usize = 512;
#[cfg(test)]
const FULL_CHECK_STRIDE: usize = 64;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
impl ClientAuthAuthority {
    pub(crate) fn row_set(&self) -> RowSet {
        let (mut rows, mut tokens) = (BTreeMap::new(), BTreeMap::new());
        self.rows(
            |row| {
                let key = (row.collection, row.key.clone());
                assert!(rows.insert(key, row).is_none(), "a row is emitted twice");
            },
            |token| {
                let key = token.verifier.clone();
                assert!(
                    tokens.insert(key, token).is_none(),
                    "a token is emitted twice"
                );
            },
        )
        .unwrap();
        (rows, tokens)
    }

    /// The change set from `base` to `self` computed by brute force over every row.
    pub(crate) fn full_row_diff(&self, base: &Self) -> RowSet {
        let mut before: BTreeMap<(&'static str, String), Row<'_>> = BTreeMap::new();
        base.each_row(|row| {
            before.insert((row.collection, row.key.clone()), row);
            Ok(())
        })
        .unwrap();
        let mut rows = BTreeMap::new();
        self.each_row(|after| {
            let key = (after.collection, after.key.clone());
            match before.remove(&key) {
                Some(previous) if previous.same_as(&after) => {}
                _ => {
                    rows.insert(key, after.encode()?);
                }
            }
            Ok(())
        })
        .unwrap();
        for (key, removed) in before {
            rows.insert(key, removed.deletion());
        }
        let mut before: BTreeMap<&str, TokenRow<'_>> = base
            .each_token()
            .into_iter()
            .map(|token| (token.verifier, token))
            .collect();
        let mut tokens = BTreeMap::new();
        for after in self.each_token() {
            match before.remove(after.verifier) {
                Some(previous) if previous.record == after.record => {}
                _ => {
                    tokens.insert(after.verifier.to_owned(), after.encode().unwrap());
                }
            }
        }
        for (verifier, removed) in before {
            tokens.insert(verifier.to_owned(), removed.deletion());
        }
        (rows, tokens)
    }

    /// The targeted change set from `base`, taken from a copy so the live touched keys stay.
    pub(crate) fn targeted_changes(&self, base: &Self) -> RowSet {
        let mut probe = self.clone();
        let (mut rows, mut tokens) = (BTreeMap::new(), BTreeMap::new());
        probe
            .take_changes(
                base,
                |row| {
                    let key = (row.collection, row.key.clone());
                    assert!(rows.insert(key, row).is_none(), "a change is emitted twice");
                },
                |token| {
                    let key = token.verifier.clone();
                    assert!(
                        tokens.insert(key, token).is_none(),
                        "a token change is emitted twice"
                    );
                },
            )
            .unwrap();
        (rows, tokens)
    }

    /// The authority the loader builds from this authority's rows and head scalars.
    pub(crate) fn load_from_rows(&self) -> Result<Self, AuthorityRowRefused> {
        let (rows, tokens) = self.row_set();
        let mut loader = ClientAuthLoader::new(self.head_scalars());
        for row in rows.values() {
            loader.accept(row)?;
        }
        for token in tokens.values() {
            loader.accept_token(token)?;
        }
        loader.finish()
    }

    /// The loader over this authority's rows agrees with the sealed restore of its snapshot:
    /// both refuse, or both build the same authority with the same indexes.
    pub(crate) fn assert_rows_load_as_restore(&self) {
        let restored = Self::restore(self.snapshot());
        match (self.load_from_rows(), restored) {
            (Ok(loaded), Ok(restored)) => {
                assert!(
                    loaded == restored,
                    "the row loader differs from the restore"
                );
                assert_eq!(
                    loaded.indexes, restored.indexes,
                    "the row loader's indexes differ from the restore's"
                );
            }
            (Err(refused), Err(error)) => assert!(
                refused.detail.ends_with(error.code()),
                "the row loader refused for {refused} but the restore for {error:?}"
            ),
            (loaded, restored) => panic!(
                "the row loader and the restore disagree: {:?} against {:?}",
                loaded.map(|_| ()),
                restored.map(|_| ())
            ),
        }
    }

    /// The live indexes equal a fresh rebuild from the state. The buckets' lower bounds need
    /// only stay at or below the rebuild's exact minimum.
    pub(crate) fn assert_indexes_match_a_rebuild(&self) {
        let rebuilt = ClientAuthIndexes::rebuild(&self.state);
        let live = &self.indexes;
        assert!(
            live.token_expiry == rebuilt.token_expiry
                && live.replay_expiry == rebuilt.replay_expiry
                && live.tokens_by_client == rebuilt.tokens_by_client
                && live.replays_by_client == rebuilt.replays_by_client
                && live.applications == rebuilt.applications,
            "derived indexes drifted from the records they index"
        );
        assert!(
            live.token_expiry.is_empty() || live.token_oldest <= rebuilt.token_oldest,
            "a token expiry bucket lies below the prune cursor"
        );
        assert!(
            live.replay_expiry.is_empty() || live.replay_oldest <= rebuilt.replay_oldest,
            "a replay expiry bucket lies below the prune cursor"
        );
    }

    fn checked_size(&self) -> usize {
        let state = &self.state;
        state.registrations.len()
            + state.tokens.len()
            + state.replay.len()
            + state.registration_requests.len()
            + state.identity_proposals.len()
            + state.retired_adjudicator_keys.len()
    }

    /// After every refused command: no state and no change set. After a successful command: the
    /// targeted change set equals the full row diff, the indexes a fresh rebuild, and the row
    /// loader the restore. Those are O(state), so above [`FULL_CHECK_EVERY_COMMAND_UP_TO`]
    /// retained entries they run at every [`FULL_CHECK_STRIDE`]th size.
    pub(super) fn assert_change_capture(&self, before: &Self, refusal: Option<&ClientAuthError>) {
        match refusal {
            Some(error) => {
                assert!(
                    self.state == before.state,
                    "a refused command ({error:?}) left state behind"
                );
                let targeted = self.targeted_changes(before);
                assert!(
                    targeted.0.is_empty() && targeted.1.is_empty(),
                    "a refused command ({error:?}) left a change set: {targeted:?}"
                );
            }
            None => {
                let size = self.checked_size();
                if size <= FULL_CHECK_EVERY_COMMAND_UP_TO || size.is_multiple_of(FULL_CHECK_STRIDE)
                {
                    assert_eq!(
                        self.targeted_changes(before),
                        self.full_row_diff(before),
                        "the targeted change set differs from the full row diff"
                    );
                    self.assert_indexes_match_a_rebuild();
                    self.assert_rows_load_as_restore();
                }
            }
        }
    }
}
