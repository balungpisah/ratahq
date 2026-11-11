//! The authority rows: the persisted authority (R8 phase 5,
//! `docs/plans/2026-11-10-authority-rows-design.md` sections 2, 4 and 5). Every commit collects
//! its change set from the components it touched, advances the integrity state
//! ([`crate::authority_integrity`]) and seals a head; the head is the commit's
//! `service_snapshots.snapshot_bytes` and the entity and token rows ride in the same store
//! transaction. Start-up verifies the head, loads the rows through the four component loaders
//! and installs nothing unless every check passes. The `authority_integrity` custody secret is
//! mandatory.
//!
//! The integrity state follows the components' staging exactly: a staged advance rides with
//! the staged working components and installs only where they install; a refusal, rollback or
//! ambiguous write drops it with them.
//!
//! With `cfg(test)` or the `authority-shadow-oracle` feature the state also keeps a copy of the
//! rows it wrote ([`ShadowRows`]) and checks, after every installed commit, that the rows the
//! store holds equal them and load back through the four component loaders and [`verify_load`]
//! to the live components and the running integrity state. Release builds compile none of that.

use std::collections::BTreeMap;
use std::sync::Arc;

use ratahq_engine::OperatorPrincipal;
use ratahq_identity::{domain::HandleDerivationKey, register::IdentityRegister};
use ratahq_state::RowChange;
use ratahq_store::{EntityRow, SnapshotRevision, StoredServiceSnapshot, TokenRow};
use ratahq_tenancy::registry::ApplicationRegistry;

use crate::{
    authority_integrity::{
        AUTHORITY_HEAD_COLLECTION, AdvanceContext, AuthorityAdvance, AuthorityChanges,
        AuthorityHead, AuthorityIntegrityKeys, BasePresence, CapturedRow, DurableWrites,
        IntegrityError, IntegrityState, LoadContext, TokenChecker, VerifiedAuthority, WitnessIndex,
        verify_entities as verify_entities_rows,
    },
    client_auth::{
        self, ClientAuthAuthority, ClientAuthHeadScalars, ClientAuthLoader, TokenRowChange,
    },
    custody::ServiceCustody,
    error::ServiceError,
    owner_grants::{self, OwnerGrantAuthority, OwnerGrantLoader},
};

/// The pre-command components a change set is taken against.
pub(crate) struct ComponentBases<'a> {
    pub(crate) identity: &'a IdentityRegister,
    pub(crate) registry: &'a ApplicationRegistry,
    pub(crate) client_auth: &'a ClientAuthAuthority,
    pub(crate) owner_grants: &'a OwnerGrantAuthority,
}

impl<'a> ComponentBases<'a> {
    pub(crate) fn of(core: &'a crate::service::ReadCore) -> Self {
        Self {
            identity: core.identity(),
            registry: core.registry(),
            client_auth: core.client_authority(),
            owner_grants: core.owner_grants(),
        }
    }
}

/// One command's change set, or why it could not be captured, and the head scalars of the
/// state it leaves. A capture failure refuses the command ([`AuthorityState::stage`]).
#[derive(Debug)]
pub(crate) struct CommitInput {
    pub(crate) changes: Result<AuthorityChanges, ServiceError>,
    pub(crate) scalars: ClientAuthHeadScalars,
}

/// The working copies a command touched; `None` for an untouched component.
pub(crate) struct WorkingComponents<'a> {
    pub(crate) identity: Option<&'a mut Arc<IdentityRegister>>,
    pub(crate) registry: Option<&'a mut Arc<ApplicationRegistry>>,
    pub(crate) client_auth: Option<&'a mut Arc<ClientAuthAuthority>>,
    pub(crate) owner_grants: Option<&'a mut Arc<OwnerGrantAuthority>>,
}

fn row_refusal(error: crate::client_auth::AuthorityRowRefused) -> ServiceError {
    ServiceError::PersistenceFailed {
        detail: format!("an authority row did not encode: {error}"),
    }
}

fn presence(held: bool) -> BasePresence {
    if held {
        BasePresence::Present
    } else {
        BasePresence::Absent
    }
}

/// The touched rows of every working copy against its base, draining each copy's touched keys.
///
/// The bases are the components as they stood when the touched keys were last drained: every
/// installed component was either drained here or decoded fresh. A failure leaves the working
/// copies drained, so the caller discards them with the command.
pub(crate) fn take_changes(
    bases: &ComponentBases<'_>,
    working: WorkingComponents<'_>,
) -> Result<AuthorityChanges, ServiceError> {
    let mut changes = AuthorityChanges::default();
    if let Some(identity) = working.identity {
        Arc::make_mut(identity).take_changes_with_base(bases.identity, &mut |change, held| {
            changes.rows.push(CapturedRow {
                change,
                base: presence(held),
            })
        })?;
    }
    if let Some(registry) = working.registry {
        Arc::make_mut(registry).take_changes_with_base(bases.registry, |change, held| {
            changes.rows.push(CapturedRow {
                change,
                base: presence(held),
            })
        })?;
    }
    if let Some(client_auth) = working.client_auth {
        let (rows, tokens) = (&mut changes.rows, &mut changes.tokens);
        Arc::make_mut(client_auth)
            .take_changes_with_base(
                bases.client_auth,
                |change, held| {
                    rows.push(CapturedRow {
                        change,
                        base: presence(held),
                    })
                },
                |token| tokens.push(token),
            )
            .map_err(row_refusal)?;
    }
    if let Some(owner_grants) = working.owner_grants {
        Arc::make_mut(owner_grants)
            .take_changes_with_base(bases.owner_grants, |change, held| {
                changes.rows.push(CapturedRow {
                    change,
                    base: presence(held),
                })
            })
            .map_err(row_refusal)?;
    }
    Ok(changes)
}

/// Every row and token of the four components, as inserts over an empty base: genesis, whose
/// commit writes the whole state at revision 1.
pub(crate) fn full_changes(
    components: &ComponentBases<'_>,
) -> Result<AuthorityChanges, ServiceError> {
    let mut changes = AuthorityChanges::default();
    let absent = |change| CapturedRow {
        change,
        base: BasePresence::Absent,
    };
    components
        .identity
        .rows(&mut |row| changes.rows.push(absent(row)))?;
    components
        .registry
        .rows(|row| changes.rows.push(absent(row)))?;
    let (rows, tokens) = (&mut changes.rows, &mut changes.tokens);
    components
        .client_auth
        .rows(|row| rows.push(absent(row)), |token| tokens.push(token))
        .map_err(row_refusal)?;
    components
        .owner_grants
        .rows(|row| changes.rows.push(absent(row)))
        .map_err(row_refusal)?;
    Ok(changes)
}

/// One staged commit: its integrity advance (head, rows, integrity-after, witness updates) and
/// the rows the store writes. Installs with the staged working components.
#[derive(Debug)]
pub(crate) struct StagedAuthority {
    advance: AuthorityAdvance,
    durable: DurableWrites,
}

impl StagedAuthority {
    /// The signed head this commit publishes as `service_snapshots.snapshot_bytes`.
    pub(crate) fn head_bytes(&self) -> &[u8] {
        &self.advance.head_bytes
    }

    /// The entity and token rows the durable commit carries.
    pub(crate) fn durable(&self) -> &DurableWrites {
        &self.durable
    }
}

/// The authority's integrity state at the installed revision: the running set sum and count,
/// the witness index and the last head. Present from start-up on; `head` is `None` only before
/// genesis.
pub(crate) struct AuthorityState {
    integrity: IntegrityState,
    witness: WitnessIndex,
    head: Option<AuthorityHead>,
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    rows: ShadowRows,
}

impl std::fmt::Debug for AuthorityState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AuthorityState")
            .field("integrity", &self.integrity)
            .field("witness", &self.witness)
            .field("revision", &self.head.as_ref().map(|head| head.revision))
            .finish_non_exhaustive()
    }
}

/// The configured integrity keys, or the start-up refusal that names the missing secret.
pub(crate) fn integrity_keys(
    custody: &ServiceCustody,
) -> Result<&AuthorityIntegrityKeys, ServiceError> {
    custody
        .authority_integrity()
        .ok_or_else(|| ServiceError::AuthorityRowsRefused {
            check: "integrity-secret",
            detail: "no authority_integrity custody secret is configured; the authority rows \
                     are the persisted authority and cannot be written or verified without it"
                .to_owned(),
        })
}

impl AuthorityState {
    /// The state of a store with no head and no rows: before genesis.
    pub(crate) fn empty() -> Self {
        Self {
            integrity: IntegrityState::default(),
            witness: WitnessIndex::default(),
            head: None,
            #[cfg(any(test, feature = "authority-shadow-oracle"))]
            rows: ShadowRows::default(),
        }
    }

    /// The state continued from a verified start-up load.
    fn from_verified(verified: VerifiedAuthority) -> Self {
        Self {
            integrity: verified.integrity,
            witness: verified.witness,
            head: Some(verified.head),
            #[cfg(any(test, feature = "authority-shadow-oracle"))]
            rows: ShadowRows::default(),
        }
    }

    /// Stage one commit at `revision`, the next after the installed head (revision 1 when
    /// there is no head yet: genesis). Every failure refuses the command; nothing in `self`
    /// changes until [`Self::install`].
    pub(crate) fn stage(
        &self,
        custody: &ServiceCustody,
        operator: &OperatorPrincipal,
        revision: SnapshotRevision,
        input: CommitInput,
    ) -> Result<StagedAuthority, ServiceError> {
        let changes = input.changes?;
        let expected = match &self.head {
            Some(head) => head.revision.0.checked_add(1),
            None => Some(1),
        };
        if expected != Some(revision.0) {
            return Err(ServiceError::PersistenceFailed {
                detail: format!(
                    "the authority state is at revision {:?} and cannot stage revision {revision}",
                    self.head.as_ref().map(|head| head.revision.0)
                ),
            });
        }
        let keys = integrity_keys(custody)?;
        let advance = self.integrity.advance(
            &self.witness,
            &AdvanceContext {
                keys,
                signer: custody.state_binding_signer(),
                operator: operator.as_str(),
                revision,
                scalars: &input.scalars,
            },
            &changes,
        )?;
        let durable = advance.durable_writes(keys)?;
        Ok(StagedAuthority { advance, durable })
    }

    /// Install a staged commit after its working components installed.
    pub(crate) fn install(&mut self, staged: StagedAuthority) {
        let StagedAuthority { advance, .. } = staged;
        #[cfg(any(test, feature = "authority-shadow-oracle"))]
        self.rows.apply(
            &advance.head_bytes,
            &advance.entity_writes,
            &advance.token_rows,
            &advance.token_deletes,
        );
        self.integrity = advance.integrity_after;
        self.witness.apply(advance.witness_updates);
        self.head = Some(advance.head);
    }
}

/// The four loaders, fed by collection prefix, exactly as the start-up load feeds them.
pub(crate) struct ComponentLoaders {
    identity: ratahq_identity::RegisterLoader,
    registry: ratahq_tenancy::registry::RegistryLoader,
    client_auth: Option<ClientAuthLoader>,
    owner_grants: OwnerGrantLoader,
}

/// The `&'static` collection name of a stored row, and whether a loader owns it.
fn known_collection(collection: &str) -> Option<&'static str> {
    use ratahq_tenancy::registry as tenancy;
    let tenancy_collections = [
        tenancy::META_ROWS,
        tenancy::TENANT_ROWS,
        tenancy::APPLICATION_ROWS,
        tenancy::LIFECYCLE_ROWS,
        tenancy::LIFECYCLE_TRANSITION_ROWS,
        tenancy::CREDENTIAL_EPOCH_ROWS,
        tenancy::TOMBSTONE_ROWS,
        tenancy::ATTEMPT_ROWS,
        tenancy::SINGLETON_ROWS,
    ];
    let client_collections = [
        client_auth::META_ROWS,
        client_auth::REGISTRATION_ROWS,
        client_auth::GRANT_ROWS,
        client_auth::APPLICATION_AUTHORITY_ROWS,
        client_auth::ONBOARDING_PACKAGE_ROWS,
        client_auth::CONSUMED_ONBOARDING_PACKAGE_ROWS,
        client_auth::REGISTRATION_APPROVED_ROWS,
        client_auth::ADJUDICATION_CLIENT_ROWS,
        client_auth::RETIRED_ADJUDICATOR_KEY_ROWS,
        client_auth::REGISTRATION_REQUEST_ROWS,
        client_auth::IDENTITY_PROPOSAL_ROWS,
        client_auth::ASSERTION_REPLAY_ROWS,
    ];
    let grant_collections = [
        owner_grants::GRANT_ROWS,
        owner_grants::CONSENT_REVISION_ROWS,
    ];
    ratahq_identity::IDENTITY_COLLECTIONS
        .into_iter()
        .chain(tenancy_collections)
        .chain(client_collections)
        .chain(grant_collections)
        .find(|known| *known == collection)
}

fn loader_refusal(collection: &str, key: &str, detail: String) -> IntegrityError {
    IntegrityError::RowRefusedByLoader {
        collection: collection.to_owned(),
        key: key.to_owned(),
        detail,
    }
}

impl ComponentLoaders {
    /// The handle key comes from configuration (lead decision 5); the client authority's
    /// scalars come from the verified head, so its loader is built once the head verifies.
    pub(crate) fn new(handle_key: HandleDerivationKey) -> Self {
        Self {
            identity: ratahq_identity::RegisterLoader::new(handle_key),
            registry: ratahq_tenancy::registry::RegistryLoader::new(),
            client_auth: None,
            owner_grants: OwnerGrantLoader::new(),
        }
    }

    fn client_auth(&mut self, head: &ClientAuthHeadScalars) -> &mut ClientAuthLoader {
        self.client_auth
            .get_or_insert_with(|| ClientAuthLoader::new(head.clone()))
    }

    pub(crate) fn accept(
        &mut self,
        head: &ClientAuthHeadScalars,
        row: EntityRow,
    ) -> Result<(), IntegrityError> {
        let Some(collection) = known_collection(&row.collection) else {
            return Err(IntegrityError::UnknownCollection {
                collection: row.collection,
            });
        };
        let key = row.entity_key;
        let change = RowChange {
            collection,
            key: key.clone(),
            tenant: row.tenant_id,
            value: Some(row.value_bytes),
        };
        let (prefix, _) = collection.split_once('/').unwrap_or((collection, ""));
        match prefix {
            "identity" => self
                .identity
                .accept(change)
                .map_err(|error| loader_refusal(collection, &key, error.to_string())),
            "tenancy" => self
                .registry
                .accept(&change)
                .map_err(|error| loader_refusal(collection, &key, error.to_string())),
            "client" => self
                .client_auth(head)
                .accept(&change)
                .map_err(|error| loader_refusal(collection, &key, error.to_string())),
            _ => self
                .owner_grants
                .accept(&change)
                .map_err(|error| loader_refusal(collection, &key, error.to_string())),
        }
    }

    pub(crate) fn accept_token(
        &mut self,
        head: &ClientAuthHeadScalars,
        token: TokenRow,
    ) -> Result<(), IntegrityError> {
        let client_id = token.client_id.clone();
        self.client_auth(head)
            .accept_token(&TokenRowChange {
                verifier: token.verifier,
                client_id: token.client_id,
                expires_at_unix_seconds: token.expires_at_unix_seconds,
                value: Some(token.value_bytes),
            })
            .map_err(|error| IntegrityError::TokenRefusedByLoader {
                client_id,
                detail: error.to_string(),
            })
    }

    pub(crate) fn finish(
        mut self,
        head: &ClientAuthHeadScalars,
    ) -> Result<LoadedComponents, IntegrityError> {
        let refused = |component: &str, detail: String| IntegrityError::RowRefusedByLoader {
            collection: component.to_owned(),
            key: "*".to_owned(),
            detail,
        };
        self.client_auth(head);
        Ok(LoadedComponents {
            identity: self
                .identity
                .finish()
                .map_err(|error| refused("identity", error.to_string()))?,
            registry: self
                .registry
                .finish()
                .map_err(|error| refused("tenancy", error.to_string()))?,
            client_auth: self
                .client_auth
                .take()
                .ok_or_else(|| refused("client", "no client authority loader".to_owned()))?
                .finish()
                .map_err(|error| refused("client", error.to_string()))?,
            owner_grants: self
                .owner_grants
                .finish()
                .map_err(|error| refused("grants", error.to_string()))?,
        })
    }
}

pub(crate) struct LoadedComponents {
    pub(crate) identity: IdentityRegister,
    pub(crate) registry: ApplicationRegistry,
    pub(crate) client_auth: ClientAuthAuthority,
    pub(crate) owner_grants: OwnerGrantAuthority,
}

/// Verify a head and its rows and load them through the four loaders: the start-up path of
/// design section 5, steps 2–5.
#[cfg(any(test, feature = "authority-shadow-oracle"))]
pub(crate) fn load_rows(
    context: &LoadContext<'_>,
    handle_key: HandleDerivationKey,
    head_bytes: &[u8],
    entities: impl IntoIterator<Item = EntityRow>,
    tokens: impl IntoIterator<Item = TokenRow>,
    mut inspect_row: impl FnMut(&EntityRow),
    mut inspect_token: impl FnMut(&TokenRow),
) -> Result<(VerifiedAuthority, LoadedComponents), IntegrityError> {
    let head = AuthorityHead::parse(head_bytes)?;
    let scalars = head.scalars.clone();
    let mut loaders = ComponentLoaders::new(handle_key);
    let mut tokens_seen = Vec::new();
    let verified = crate::authority_integrity::verify_load(
        context,
        head_bytes,
        entities,
        tokens,
        |row| {
            inspect_row(&row);
            loaders.accept(&scalars, row)
        },
        |token| {
            inspect_token(&token);
            tokens_seen.push(token);
            Ok(())
        },
    )?;
    // Tokens reach their loader after verify_load has checked every one of them.
    for token in tokens_seen {
        loaders.accept_token(&scalars, token)?;
    }
    let loaded = loaders.finish(&scalars)?;
    Ok((verified, loaded))
}

/// A start-up refusal of the authority rows, naming the check that failed.
#[derive(Debug)]
pub(crate) struct StartRefusal {
    pub(crate) check: &'static str,
    pub(crate) detail: String,
}

impl From<IntegrityError> for StartRefusal {
    fn from(error: IntegrityError) -> Self {
        Self {
            check: error.check(),
            detail: error.to_string(),
        }
    }
}

/// The start-up refusal of a stored format-10 composite the store refused before transfer
/// (`StoreError::LegacyCompositeHead`): identical to the head format check's own.
pub(crate) fn legacy_composite_head_refusal() -> ServiceError {
    StartRefusal::from(IntegrityError::HeadIsLegacyComposite).into()
}

impl From<StartRefusal> for ServiceError {
    fn from(refusal: StartRefusal) -> Self {
        ServiceError::AuthorityRowsRefused {
            check: refusal.check,
            detail: refusal.detail,
        }
    }
}

/// The verification context of a start-up load against the stored head row of `stored`.
fn load_context<'a>(
    custody: &'a ServiceCustody,
    verifying_key: &'a crate::state_binding::StateBindingVerifyingKey,
    operator: &'a str,
    stored: &StoredServiceSnapshot,
) -> Result<LoadContext<'a>, StartRefusal> {
    let keys = integrity_keys(custody).map_err(|_| StartRefusal {
        check: "integrity-secret",
        detail: "no authority_integrity custody secret is configured".to_owned(),
    })?;
    Ok(LoadContext {
        keys,
        verifying_key,
        operator,
        stored_revision: stored.revision,
    })
}

/// Design section 5, step 2, before any entity row is read: the stored head parses strictly
/// (format first: a format-10 composite names re-initialisation), names this operator, carries
/// a valid attribution signature and is at the store's revision. Only a head that passes may
/// bound the row read with its entity count.
pub(crate) fn verify_stored_head(
    custody: &ServiceCustody,
    operator: &str,
    stored: &StoredServiceSnapshot,
) -> Result<AuthorityHead, StartRefusal> {
    let verifying_key = custody
        .state_binding_verifying_key()
        .map_err(|error| StartRefusal {
            check: "head-signature",
            detail: error.to_string(),
        })?;
    let context = load_context(custody, &verifying_key, operator, stored)?;
    Ok(crate::authority_integrity::verify_head(
        &context,
        &stored.snapshot.snapshot_bytes,
    )?)
}

/// What a verified start-up load installs: the integrity state and the four components.
pub(crate) struct VerifiedLoad {
    pub(crate) state: AuthorityState,
    pub(crate) components: LoadedComponents,
}

/// Design section 5, steps 3 and 4 over one consistent snapshot whose head is `stored` (already
/// verified by [`verify_stored_head`]): the composition of [`verify_entities`],
/// [`EntityLoad::accept_tokens`] and [`EntityLoad::finish`] over rows held in memory.
#[cfg(test)]
pub(crate) fn verify_and_load(
    custody: &ServiceCustody,
    operator: &str,
    handle_key: HandleDerivationKey,
    stored: &StoredServiceSnapshot,
    snapshot: ratahq_store::AuthoritySnapshot,
) -> Result<VerifiedLoad, StartRefusal> {
    let mut load = verify_entities(custody, operator, handle_key, stored, snapshot.entities)?;
    load.accept_tokens(custody, operator, snapshot.tokens)?;
    load.finish()
}

/// Step one of the two-step start-up load (design section 5, steps 3 and 4): the entity rows of
/// the verified head `stored`, verified (shape, schema, MAC, revision, order, witness slot) and
/// handed to their loaders, then the set's count and head tag. A reserved phase-4 head row
/// refuses and names re-initialisation. Only the result may admit token rows: the retention
/// policy and the registered clients that bound the token read are now authenticated.
pub(crate) fn verify_entities(
    custody: &ServiceCustody,
    operator: &str,
    handle_key: HandleDerivationKey,
    stored: &StoredServiceSnapshot,
    entities: Vec<EntityRow>,
) -> Result<EntityLoad, StartRefusal> {
    if entities
        .iter()
        .any(|row| row.collection == AUTHORITY_HEAD_COLLECTION)
    {
        return Err(IntegrityError::HeadRowInvalid {
            detail: "a reserved authority/head entity row is stored: this store was written by \
                     the phase-4 dual write; re-initialise the deployment to adopt authority rows"
                .to_owned(),
        }
        .into());
    }
    let verifying_key = custody
        .state_binding_verifying_key()
        .map_err(|error| StartRefusal {
            check: "head-signature",
            detail: error.to_string(),
        })?;
    let context = load_context(custody, &verifying_key, operator, stored)?;
    let head = AuthorityHead::parse(&stored.snapshot.snapshot_bytes)?;
    let scalars = head.scalars.clone();
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    let shadow_entities = entities.clone();
    let mut loaders = ComponentLoaders::new(handle_key);
    let verified =
        verify_entities_rows(&context, &stored.snapshot.snapshot_bytes, entities, |row| {
            loaders.accept(&scalars, row)
        })?;
    let checker = TokenChecker::new(&verified.head);
    let token_budget = loaders.client_auth(&scalars).token_budget();
    Ok(EntityLoad {
        stored: stored.clone(),
        scalars,
        loaders,
        verified,
        checker,
        token_budget,
        tokens_by_client: BTreeMap::new(),
        tokens_read: 0,
        #[cfg(any(test, feature = "authority-shadow-oracle"))]
        shadow_entities,
        #[cfg(any(test, feature = "authority-shadow-oracle"))]
        shadow_tokens: Vec::new(),
    })
}

/// A start-up load whose head and entity rows verified, admitting token rows (step two).
pub(crate) struct EntityLoad {
    stored: StoredServiceSnapshot,
    scalars: ClientAuthHeadScalars,
    loaders: ComponentLoaders,
    verified: VerifiedAuthority,
    checker: TokenChecker,
    /// Every registered client at its per-client bound, from the verified rows.
    token_budget: u64,
    /// Tokens admitted per client. Only registered clients are keys.
    tokens_by_client: BTreeMap<String, usize>,
    tokens_read: u64,
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    shadow_entities: Vec<EntityRow>,
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    shadow_tokens: Vec<TokenRow>,
}

impl EntityLoad {
    /// The revision of the verified head: every token page must report it.
    pub(crate) fn revision(&self) -> SnapshotRevision {
        self.stored.revision
    }

    /// How many token rows the next page may ask for: one past what the verified rows still
    /// admit, at most `page`. Never zero, so a store with one row too many is always seen.
    pub(crate) fn token_page_limit(&self, page: usize) -> usize {
        let remaining = self.token_budget.saturating_sub(self.tokens_read);
        usize::try_from(remaining.saturating_add(1))
            .unwrap_or(usize::MAX)
            .min(page)
            .max(1)
    }

    /// Step two, one page of token rows in verifier order: each row verifies (shape, MAC,
    /// `issued_revision <= revision`, order, value agreeing with the columns), must name a
    /// registered client, and may not take that client past its per-client bound
    /// (`token-count`); the first row that would refuses before any later row is looked at.
    pub(crate) fn accept_tokens(
        &mut self,
        custody: &ServiceCustody,
        operator: &str,
        tokens: Vec<TokenRow>,
    ) -> Result<(), StartRefusal> {
        let verifying_key =
            custody
                .state_binding_verifying_key()
                .map_err(|error| StartRefusal {
                    check: "head-signature",
                    detail: error.to_string(),
                })?;
        let context = load_context(custody, &verifying_key, operator, &self.stored)?;
        for token in tokens {
            self.checker.check(&context, &token)?;
            let bound = self
                .loaders
                .client_auth(&self.scalars)
                .token_bound_of(&token.client_id)
                .map_err(|detail| StartRefusal {
                    check: "token-count",
                    detail,
                })?;
            let held = self
                .tokens_by_client
                .entry(token.client_id.clone())
                .or_insert(0);
            if *held >= bound {
                return Err(StartRefusal {
                    check: "token-count",
                    detail: format!(
                        "client {} holds more stored tokens than its per-client bound of {bound}",
                        token.client_id
                    ),
                });
            }
            *held += 1;
            self.tokens_read += 1;
            #[cfg(any(test, feature = "authority-shadow-oracle"))]
            self.shadow_tokens.push(token.clone());
            self.loaders.accept_token(&self.scalars, token)?;
        }
        Ok(())
    }

    /// The loaders finish (every check the sealed restore runs) and the loaded token bounds
    /// hold; nothing is installed here.
    pub(crate) fn finish(self) -> Result<VerifiedLoad, StartRefusal> {
        let components = self.loaders.finish(&self.scalars)?;
        components
            .client_auth
            .check_loaded_token_bounds()
            .map_err(|detail| StartRefusal {
                check: "token-count",
                detail,
            })?;
        #[allow(unused_mut)]
        let mut state = AuthorityState::from_verified(self.verified);
        #[cfg(any(test, feature = "authority-shadow-oracle"))]
        {
            state.rows = ShadowRows::seeded(
                &self.stored.snapshot.snapshot_bytes,
                &self.shadow_entities,
                &self.shadow_tokens,
            );
        }
        Ok(VerifiedLoad { state, components })
    }
}

#[cfg(any(test, feature = "authority-shadow-oracle"))]
use oracle::ShadowRows;

#[cfg(any(test, feature = "authority-shadow-oracle"))]
pub(crate) mod oracle {
    //! The test hook. Every assertion here is a panic: a divergence is a defect in change
    //! capture, a row codec, the digest or the dual write, never an operational condition.

    use std::cell::Cell;
    use std::collections::BTreeMap;

    use ratahq_identity::domain::HandleDerivationKey;
    use ratahq_store::{AuthoritySnapshot, EntityKey, EntityRow, SnapshotRevision, TokenRow};
    use sha2::{Digest, Sha256};

    use super::{AuthorityState, ComponentBases, load_rows};
    use crate::{
        authority_integrity::{IntegrityError, IntegrityState, LoadContext, StagedEntityWrite},
        custody::ServiceCustody,
    };

    /// Above this many entity rows the full load-back runs every [`FULL_LOAD_STRIDE`]th
    /// revision instead of every commit.
    /// The same cadence as the phase 2 row oracles.
    const FULL_LOAD_EVERY_COMMIT_UP_TO: usize = 512;
    const FULL_LOAD_STRIDE: u64 = 64;
    /// Above this many entity rows the incremental-against-recomputed sum check runs every
    /// [`RECOMPUTE_STRIDE`]th revision.
    const RECOMPUTE_EVERY_COMMIT_UP_TO: usize = 4_096;
    const RECOMPUTE_STRIDE: u64 = 16;
    /// The refusal fingerprint digests every row up to this many entity rows.
    const DIGEST_ROWS_UP_TO: usize = 512;

    /// The tests that build, through a seam that bypasses a command's guards, a live state the
    /// component loaders refuse (and the phase-4 composite restore refused too). Only they may
    /// take the "rows refuse" escape below.
    const KNOWN_UNRESTORABLE_STATE_TESTS: &[&str] = &[
        "service::adjudication_tests::the_shared_registration_tail_refuses_adjudication_authority_when_reached_directly",
        "service::proposal_tests::no_client_may_take_a_key_an_adjudicator_currently_holds",
    ];

    thread_local! {
        static AGREED_REFUSALS: Cell<u64> = const { Cell::new(0) };
        static STRIDED_FULL_LOADS: Cell<u64> = const { Cell::new(0) };
    }

    /// How often the "rows refuse a state only a guard-bypassing test seam builds" escape was
    /// taken.
    #[cfg(test)]
    pub(crate) fn agreed_refusals() -> u64 {
        AGREED_REFUSALS.get()
    }

    /// How often a full load ran above [`FULL_LOAD_EVERY_COMMIT_UP_TO`] rows.
    #[cfg(test)]
    pub(crate) fn strided_full_loads() -> u64 {
        STRIDED_FULL_LOADS.get()
    }

    /// The rows the writer wrote: the stand-in for `authority_entities`, `authority_tokens` and
    /// the head.
    #[derive(Clone, Debug, Default)]
    pub(crate) struct ShadowRows {
        entities: BTreeMap<EntityKey, EntityRow>,
        tokens: BTreeMap<String, TokenRow>,
        head_bytes: Option<Vec<u8>>,
        generation: u64,
    }

    impl ShadowRows {
        /// The rows a verified start-up load continues from.
        pub(super) fn seeded(
            head_bytes: &[u8],
            entities: &[EntityRow],
            tokens: &[TokenRow],
        ) -> Self {
            Self {
                entities: entities
                    .iter()
                    .map(|row| (row.key(), row.clone()))
                    .collect(),
                tokens: tokens
                    .iter()
                    .map(|token| (token.verifier.clone(), token.clone()))
                    .collect(),
                head_bytes: Some(head_bytes.to_vec()),
                generation: 1,
            }
        }

        /// Apply one commit with the store contract's exactness: an insert creates its row, a
        /// replace or delete finds exactly the row whose MAC it expects (design section 3 and
        /// section 12, adopted recommendation 3), a token delete finds its row, a token insert
        /// creates its row.
        pub(super) fn apply(
            &mut self,
            head_bytes: &[u8],
            entity_writes: &[StagedEntityWrite],
            token_rows: &[TokenRow],
            token_deletes: &[String],
        ) {
            self.check_store_contract(head_bytes, entity_writes, token_rows, token_deletes);
            for write in entity_writes {
                match write {
                    StagedEntityWrite::Insert(row) => {
                        let previous = self.entities.insert(row.key(), row.clone());
                        assert!(
                            previous.is_none(),
                            "authority oracle: insert of {}/{} found a stored row",
                            row.collection,
                            row.entity_key
                        );
                    }
                    StagedEntityWrite::Replace {
                        row,
                        expected_row_mac,
                    } => {
                        let previous = self.entities.insert(row.key(), row.clone());
                        assert!(
                            previous.is_some_and(|previous| previous.row_mac == *expected_row_mac),
                            "authority oracle: replace of {}/{} found no row with the expected MAC",
                            row.collection,
                            row.entity_key
                        );
                    }
                    StagedEntityWrite::Delete {
                        key,
                        expected_row_mac,
                    } => {
                        let previous = self.entities.remove(key);
                        assert!(
                            previous.is_some_and(|previous| previous.row_mac == *expected_row_mac),
                            "authority oracle: delete of {}/{} found no row with the expected MAC",
                            key.collection,
                            key.entity_key
                        );
                    }
                }
            }
            for verifier in token_deletes {
                assert!(
                    self.tokens.remove(verifier).is_some(),
                    "authority oracle: a token delete found no token row"
                );
            }
            for token in token_rows {
                let previous = self.tokens.insert(token.verifier.clone(), token.clone());
                assert!(
                    previous.is_none(),
                    "authority oracle: a token insert found a stored token row"
                );
            }
            self.head_bytes = Some(head_bytes.to_vec());
            self.generation += 1;
        }

        /// The store's own input gate over the commit this would be (design section 3): row
        /// shapes, one write per key, written and issued revisions equal to the commit's. The
        /// first apply is genesis or the start-up bootstrap, a whole-state export the per-commit
        /// bounds do not describe, so it is held to the row shapes only.
        fn check_store_contract(
            &self,
            head_bytes: &[u8],
            entity_writes: &[StagedEntityWrite],
            token_rows: &[TokenRow],
            token_deletes: &[String],
        ) {
            let writes: Vec<_> = entity_writes
                .iter()
                .map(StagedEntityWrite::as_store_write)
                .collect();
            let head = ratahq_store::SealedServiceSnapshot {
                snapshot_bytes: head_bytes.to_vec(),
            };
            let revision = match crate::authority_integrity::AuthorityHead::parse(head_bytes) {
                Ok(head) => head.revision,
                Err(error) => panic!("authority oracle: a staged head does not parse: {error}"),
            };
            let expected =
                (self.generation > 0).then(|| SnapshotRevision(revision.0.saturating_sub(1)));
            let commit = ratahq_store::AuthorityCommit {
                head: &head,
                expected,
                entities: &writes,
                token_inserts: token_rows,
                token_deletes,
                operation: None,
            };
            let checked = if self.generation > 0 {
                ratahq_store::check_authority_commit(&commit)
            } else {
                writes
                    .iter()
                    .try_for_each(|write| match write {
                        ratahq_store::EntityWrite::Insert(row) => {
                            ratahq_store::check_entity_row(row)
                        }
                        _ => Err(ratahq_store::StoreError::RecordRefused {
                            reason: "a first commit writes inserts only".to_owned(),
                        }),
                    })
                    .and_then(|()| {
                        token_rows
                            .iter()
                            .try_for_each(ratahq_store::check_token_row)
                    })
            };
            if let Err(error) =
                checked.and_then(|()| ratahq_store::check_authority_revisions(&commit, revision))
            {
                panic!("authority oracle: the store contract refuses revision {revision}: {error}");
            }
        }
    }

    /// A copy of the written rows, in store page order, and the head bytes.
    #[cfg(test)]
    #[derive(Clone, Debug, Eq, PartialEq)]
    pub(crate) struct ShadowSnapshot {
        pub(crate) head_bytes: Vec<u8>,
        pub(crate) entities: Vec<EntityRow>,
        pub(crate) tokens: Vec<TokenRow>,
    }

    /// What must not move when a command refuses: O(1) parts always, a digest of every row
    /// while the shadow is small.
    #[derive(Debug, Eq, PartialEq)]
    pub(crate) struct ShadowFingerprint {
        generation: u64,
        entities: usize,
        tokens: usize,
        witness: usize,
        head_bytes: Option<Vec<u8>>,
        integrity: IntegrityState,
        rows_digest: Option<[u8; 32]>,
    }

    /// Verify a snapshot and load it through the four loaders: the start-up path of design
    /// section 5, steps 2–5, over in-memory rows.
    #[cfg(test)]
    pub(crate) fn load_snapshot(
        context: &LoadContext<'_>,
        handle_key: HandleDerivationKey,
        snapshot: &ShadowSnapshot,
    ) -> Result<
        (
            crate::authority_integrity::VerifiedAuthority,
            super::LoadedComponents,
        ),
        IntegrityError,
    > {
        load_rows(
            context,
            handle_key,
            &snapshot.head_bytes,
            snapshot.entities.clone(),
            snapshot.tokens.clone(),
            |_| {},
            |_| {},
        )
    }

    fn first_difference(label: &str, live: &str, loaded: &str) -> String {
        let line = live
            .split(", ")
            .zip(loaded.split(", "))
            .find(|(left, right)| left != right);
        match line {
            Some((left, right)) => format!("{label}: live has `{left}` where rows load `{right}`"),
            None => format!(
                "{label}: lengths differ ({} against {})",
                live.len(),
                loaded.len()
            ),
        }
    }

    impl AuthorityState {
        #[cfg(test)]
        pub(crate) fn snapshot(&self) -> ShadowSnapshot {
            ShadowSnapshot {
                head_bytes: self.rows.head_bytes.clone().unwrap_or_default(),
                entities: self.rows.entities.values().cloned().collect(),
                tokens: self.rows.tokens.values().cloned().collect(),
            }
        }

        pub(crate) fn fingerprint(&self) -> ShadowFingerprint {
            let rows_digest = (self.rows.entities.len() <= DIGEST_ROWS_UP_TO).then(|| {
                let mut digest = Sha256::new();
                for row in self.rows.entities.values() {
                    digest.update(ratahq_canonical::length_prefixed([
                        row.collection.as_bytes(),
                        row.entity_key.as_bytes(),
                        row.tenant_id.as_deref().unwrap_or("\0").as_bytes(),
                        &row.schema_version.to_be_bytes(),
                        &row.written_revision.0.to_be_bytes(),
                        &row.value_bytes,
                        &row.row_mac,
                    ]));
                }
                for token in self.rows.tokens.values() {
                    digest.update(ratahq_canonical::length_prefixed([
                        token.verifier.as_bytes(),
                        token.client_id.as_bytes(),
                        &token.expires_at_unix_seconds.to_be_bytes(),
                        &token.issued_revision.0.to_be_bytes(),
                        &token.value_bytes,
                        &token.row_mac,
                    ]));
                }
                digest.finalize().into()
            });
            ShadowFingerprint {
                generation: self.rows.generation,
                entities: self.rows.entities.len(),
                tokens: self.rows.tokens.len(),
                witness: self.witness.len(),
                head_bytes: self.rows.head_bytes.clone(),
                integrity: self.integrity.clone(),
                rows_digest,
            }
        }

        /// Whether the oracle after a commit at `revision` reads the store at all: whenever
        /// either sampled check below runs.
        pub(crate) fn oracle_reads_store_at(&self, revision: SnapshotRevision) -> bool {
            let size = self.rows.entities.len();
            size <= RECOMPUTE_EVERY_COMMIT_UP_TO
                || revision.0.is_multiple_of(RECOMPUTE_STRIDE)
                || revision.0.is_multiple_of(FULL_LOAD_STRIDE)
        }

        /// The oracle, after every installed commit:
        ///
        /// - (d) the rows the store holds at `revision` (`stored`, when the oracle read them)
        ///   are exactly the written rows, and the stored head is the written head;
        /// - (c) the head parses strictly and verifies (operator, signature, revision), always;
        /// - (b) the sum recomputed from every row's fields equals the running sum — every
        ///   commit up to [`RECOMPUTE_EVERY_COMMIT_UP_TO`] rows, then every
        ///   [`RECOMPUTE_STRIDE`]th revision;
        /// - (a) the rows (the store's when read, else the written copy) load through
        ///   [`super::verify_load`] and the four component loaders to components equal to the
        ///   live ones, with the running integrity state and witness index — every commit up to
        ///   [`FULL_LOAD_EVERY_COMMIT_UP_TO`] rows, then every [`FULL_LOAD_STRIDE`]th revision.
        pub(crate) fn assert_matches_live(
            &self,
            custody: &ServiceCustody,
            operator: &str,
            handle_key: &HandleDerivationKey,
            live: &ComponentBases<'_>,
            revision: SnapshotRevision,
            stored: Option<AuthoritySnapshot>,
        ) {
            let Some(head) = &self.head else {
                panic!("authority oracle: no head after a commit at revision {revision}");
            };
            assert_eq!(
                head.revision, revision,
                "authority oracle: head revision differs from the durable revision"
            );
            let Some(keys) = custody.authority_integrity() else {
                panic!("authority oracle: no authority_integrity keys");
            };
            let verifying_key = match custody.state_binding_verifying_key() {
                Ok(key) => key,
                Err(error) => panic!("authority oracle: no verifying key: {error}"),
            };
            let context = LoadContext {
                keys,
                verifying_key: &verifying_key,
                operator,
                stored_revision: revision,
            };
            let mut head_bytes = self.rows.head_bytes.clone().unwrap_or_default();
            let mut entities: Vec<EntityRow> = self.rows.entities.values().cloned().collect();
            let mut tokens: Vec<TokenRow> = self.rows.tokens.values().cloned().collect();
            if let Some(stored) = stored {
                let Some(stored_head) = stored.head else {
                    panic!("authority oracle: the store holds no head at revision {revision}");
                };
                assert_eq!(
                    stored_head.revision, revision,
                    "authority oracle: the stored head is at another revision"
                );
                assert!(
                    stored_head.snapshot.snapshot_bytes == head_bytes,
                    "authority oracle: the stored head is not the one the writer wrote"
                );
                assert!(
                    stored.entities == entities,
                    "authority oracle: the store's rows at revision {revision} are not the \
                     written rows ({} stored, {} written)",
                    stored.entities.len(),
                    entities.len()
                );
                assert!(
                    stored.tokens == tokens,
                    "authority oracle: the store's tokens at revision {revision} are not the \
                     written tokens"
                );
                // The checks below run over the store's own rows.
                head_bytes = stored_head.snapshot.snapshot_bytes;
                entities = stored.entities;
                tokens = stored.tokens;
            }
            match crate::authority_integrity::verify_head(&context, &head_bytes) {
                Ok(parsed) => assert!(
                    parsed == *head,
                    "authority oracle: the stored head bytes are not the running head"
                ),
                Err(error) => panic!("authority oracle: head refused at {revision}: {error}"),
            }
            let size = entities.len();
            if size <= RECOMPUTE_EVERY_COMMIT_UP_TO || revision.0.is_multiple_of(RECOMPUTE_STRIDE) {
                match IntegrityState::recompute(keys, operator, entities.iter()) {
                    Ok(recomputed) => assert!(
                        recomputed == self.integrity,
                        "authority oracle: the running sum differs from the sum recomputed \
                         over {size} rows at revision {revision}"
                    ),
                    Err(error) => panic!("authority oracle: recompute refused: {error}"),
                }
            }
            if size > FULL_LOAD_EVERY_COMMIT_UP_TO {
                if !revision.0.is_multiple_of(FULL_LOAD_STRIDE) {
                    return;
                }
                STRIDED_FULL_LOADS.set(STRIDED_FULL_LOADS.get() + 1);
            }
            let loaded = load_rows(
                &context,
                handle_key.clone(),
                &head_bytes,
                entities,
                tokens,
                |_| {},
                |_| {},
            );
            let (verified, loaded) = match loaded {
                Ok(loaded) => loaded,
                // A component loader runs the restore's own checks. A live state those checks
                // refuse is reachable only through a test seam that bypasses a command's
                // guards; only the tests that build such a state may take this path.
                Err(IntegrityError::RowRefusedByLoader { .. }) => {
                    AGREED_REFUSALS.set(AGREED_REFUSALS.get() + 1);
                    let thread = std::thread::current();
                    let name = thread.name().unwrap_or("<unnamed>");
                    assert!(
                        KNOWN_UNRESTORABLE_STATE_TESTS.contains(&name),
                        "authority oracle: {name} reached a state the rows refuse to load; only \
                         {KNOWN_UNRESTORABLE_STATE_TESTS:?} may"
                    );
                    return;
                }
                Err(error) => {
                    panic!("authority oracle: rows refused at revision {revision}: {error}")
                }
            };
            assert!(
                verified.integrity == self.integrity,
                "authority oracle: the loaded integrity state differs from the running one"
            );
            assert!(
                verified.witness == self.witness,
                "authority oracle: the loaded witness index differs from the running one"
            );
            assert!(
                verified.head == *head,
                "authority oracle: the loaded head differs from the running head"
            );
            if loaded.identity != *live.identity {
                panic!(
                    "authority oracle at revision {revision}: {}",
                    first_difference(
                        "identity",
                        &format!("{:?}", live.identity),
                        &format!("{:?}", loaded.identity)
                    )
                );
            }
            let (live_registry, loaded_registry) = (
                format!("{:?}", live.registry),
                format!("{:?}", loaded.registry),
            );
            if live_registry != loaded_registry {
                panic!(
                    "authority oracle at revision {revision}: {}",
                    first_difference("registry", &live_registry, &loaded_registry)
                );
            }
            if loaded.client_auth != *live.client_auth {
                panic!(
                    "authority oracle at revision {revision}: {}",
                    first_difference(
                        "client authority",
                        &format!("{:?}", live.client_auth),
                        &format!("{:?}", loaded.client_auth)
                    )
                );
            }
            if loaded.owner_grants != *live.owner_grants {
                panic!(
                    "authority oracle at revision {revision}: {}",
                    first_difference(
                        "owner grants",
                        &format!("{:?}", live.owner_grants),
                        &format!("{:?}", loaded.owner_grants)
                    )
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "authority_rows_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "authority_rows_start_tests.rs"]
mod start_tests;
