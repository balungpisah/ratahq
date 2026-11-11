//! The authority rows beside the legacy composite (R8 phases 3 and 4,
//! `docs/plans/2026-11-10-authority-rows-design.md` section 7): every commit collects its change
//! set from the components it touched, advances the integrity state
//! ([`crate::authority_integrity`]) and seals a head. With a configured `authority_integrity`
//! secret the rows and the head ride in the same store transaction as the composite, which
//! stays the authority; start-up loads them back and refuses unless they equal the restored
//! composite exactly. Without the secret the shadow runs in process only, under a key that dies
//! with the process, and no row is ever written.
//!
//! The shadow follows the components' staging exactly: a staged advance rides with the staged
//! candidate and installs only where the candidate installs; a refusal, rollback or ambiguous
//! write drops it with the candidate.
//!
//! With `cfg(test)` or the `authority-shadow-oracle` feature the shadow also keeps the rows it
//! wrote ([`ShadowRows`]) and checks, after every installed commit, that the rows the store
//! holds equal them and load back through the four component loaders and [`verify_load`] to the
//! live components and the running integrity state. Release builds compile none of that.

use std::sync::{Arc, Once};

use ratahq_engine::OperatorPrincipal;
use ratahq_identity::{domain::HandleDerivationKey, register::IdentityRegister};
use ratahq_state::RowChange;
use ratahq_store::{
    AUTHORITY_ROW_MAC_BYTES, EntityKey, EntityRow, MAX_AUTHORITY_COMMIT_VALUE_BYTES,
    MAX_ENTITY_WRITES_PER_COMMIT, SnapshotRevision, TokenRow,
};
use ratahq_tenancy::registry::ApplicationRegistry;

use crate::{
    authority_integrity::{
        AUTHORITY_HEAD_COLLECTION, AUTHORITY_HEAD_KEY, AdvanceContext, AuthorityAdvance,
        AuthorityChanges, AuthorityHead, BasePresence, CapturedRow, DurableWrites, HeadRowWrite,
        IntegrityError, IntegrityState, LoadContext, VerifiedAuthority, WitnessIndex,
        verify_head_row, verify_load,
    },
    client_auth::{
        self, ClientAuthAuthority, ClientAuthHeadScalars, ClientAuthLoader, TokenRowChange,
    },
    custody::ServiceCustody,
    error::ServiceError,
    owner_grants::{self, OwnerGrantAuthority, OwnerGrantLoader},
};

type Mac = [u8; AUTHORITY_ROW_MAC_BYTES];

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
/// state it leaves. A capture failure is the shadow's to judge ([`AuthorityShadow::stage`]):
/// fatal for durable rows, tolerated for an in-process shadow.
#[derive(Debug)]
pub(crate) struct ShadowInput {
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

/// Every row and token of the four components, as inserts over an empty base: genesis, the
/// bootstrap and the start-up comparison.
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

/// One staged commit's advance and, for a durable shadow, the rows the commit writes. Installs
/// with its candidate.
#[derive(Debug)]
pub(crate) struct StagedAuthority {
    advance: Option<AuthorityAdvance>,
    durable: Option<DurableWrites>,
}

impl StagedAuthority {
    /// The rows the durable commit carries; `None` when no row is written.
    pub(crate) fn durable(&self) -> Option<&DurableWrites> {
        self.durable.as_ref()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ShadowMode {
    /// Rows and head are written with every commit and verified at every start.
    Durable,
    /// No secret is configured: the shadow runs under a process-local key, writes nothing and
    /// never decides whether a command or a start succeeds.
    InProcess,
    /// An in-process shadow that failed once; nothing is captured for the rest of the process.
    Disabled,
}

static SHADOW_DISABLED_LOGGED: Once = Once::new();

/// The writer's integrity state, witness index and last head, held beside the checkpoint.
pub(crate) struct AuthorityShadow {
    integrity: IntegrityState,
    witness: WitnessIndex,
    head: Option<AuthorityHead>,
    /// The MAC of the head row the store holds, which the next durable commit replaces.
    head_row_mac: Option<Mac>,
    mode: ShadowMode,
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    rows: ShadowRows,
}

impl std::fmt::Debug for AuthorityShadow {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AuthorityShadow")
            .field("mode", &self.mode)
            .field("integrity", &self.integrity)
            .field("witness", &self.witness)
            .field("revision", &self.head.as_ref().map(|head| head.revision))
            .finish_non_exhaustive()
    }
}

/// Whether a shadow failure is fatal even for an in-process shadow: every test build keeps it
/// fatal so a capture or codec defect cannot hide behind the availability rule.
const SHADOW_FAILURES_ARE_FATAL: bool = cfg!(any(test, feature = "authority-shadow-oracle"));

impl AuthorityShadow {
    fn with_mode(mode: ShadowMode) -> Self {
        Self {
            integrity: IntegrityState::default(),
            witness: WitnessIndex::default(),
            head: None,
            head_row_mac: None,
            mode,
            #[cfg(any(test, feature = "authority-shadow-oracle"))]
            rows: ShadowRows::default(),
        }
    }

    /// The shadow of a store with no head and no rows: durable exactly when the configured
    /// keys are not process-local.
    pub(crate) fn empty(custody: &ServiceCustody) -> Self {
        Self::with_mode(if custody.authority_integrity().is_ephemeral() {
            ShadowMode::InProcess
        } else {
            ShadowMode::Durable
        })
    }

    /// The in-process shadow of a state restored from the legacy composite at `revision`, for
    /// a deployment without the secret: every row written at that revision, nothing stored. A
    /// failure disables the shadow (logged once) instead of refusing start.
    pub(crate) fn in_process(
        custody: &ServiceCustody,
        operator: &OperatorPrincipal,
        revision: SnapshotRevision,
        components: &ComponentBases<'_>,
    ) -> Result<Self, ServiceError> {
        let mut shadow = Self::with_mode(ShadowMode::InProcess);
        let input = ShadowInput {
            changes: full_changes(components),
            scalars: components.client_auth.head_scalars(),
        };
        let staged = shadow.stage(custody, operator, revision, input)?;
        shadow.install(staged);
        Ok(shadow)
    }

    /// The durable shadow continued from a verified start-up load.
    fn from_verified(verified: VerifiedAuthority, head_row_mac: Mac) -> Self {
        Self {
            integrity: verified.integrity,
            witness: verified.witness,
            head: Some(verified.head),
            head_row_mac: Some(head_row_mac),
            mode: ShadowMode::Durable,
            #[cfg(any(test, feature = "authority-shadow-oracle"))]
            rows: ShadowRows::default(),
        }
    }

    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    pub(crate) fn is_durable(&self) -> bool {
        self.mode == ShadowMode::Durable
    }

    /// An in-process shadow survives its own failure by switching off (design review R3);
    /// a durable one refuses.
    fn tolerate(&mut self, error: ServiceError) -> Result<StagedAuthority, ServiceError> {
        self.tolerate_with_policy(error, SHADOW_FAILURES_ARE_FATAL)
    }

    fn tolerate_with_policy(
        &mut self,
        error: ServiceError,
        oracle: bool,
    ) -> Result<StagedAuthority, ServiceError> {
        if self.mode != ShadowMode::InProcess || oracle {
            return Err(error);
        }
        self.mode = ShadowMode::Disabled;
        SHADOW_DISABLED_LOGGED.call_once(|| {
            ratahq_telemetry::log::log(
                ratahq_telemetry::log::Level::Error,
                "authority-shadow-disabled",
                &[(
                    "detail",
                    serde_json::Value::from(
                        "the in-process authority row shadow failed and is off until restart; \
                         the sealed composite is unaffected",
                    ),
                )],
            );
        });
        Ok(StagedAuthority {
            advance: None,
            durable: None,
        })
    }

    /// Stage one commit at `revision`, the next after the shadow's head (any revision when
    /// there is no head yet: genesis or bootstrap). A durable shadow also builds the commit's
    /// rows, which refuses process-local keys.
    pub(crate) fn stage(
        &mut self,
        custody: &ServiceCustody,
        operator: &OperatorPrincipal,
        revision: SnapshotRevision,
        input: ShadowInput,
    ) -> Result<StagedAuthority, ServiceError> {
        if self.mode == ShadowMode::Disabled {
            return Ok(StagedAuthority {
                advance: None,
                durable: None,
            });
        }
        let changes = match input.changes {
            Ok(changes) => changes,
            Err(error) => return self.tolerate(error),
        };
        if let Some(head) = &self.head
            && head.revision.0.checked_add(1) != Some(revision.0)
        {
            return self.tolerate(ServiceError::PersistenceFailed {
                detail: format!(
                    "the authority shadow is at revision {} and cannot stage revision {revision}",
                    head.revision
                ),
            });
        }
        let keys = custody.authority_integrity();
        let advance = match self.integrity.advance(
            &self.witness,
            &AdvanceContext {
                keys,
                signer: custody.state_binding_signer(),
                operator: operator.as_str(),
                revision,
                scalars: &input.scalars,
            },
            &changes,
        ) {
            Ok(advance) => advance,
            Err(error) => return self.tolerate(error.into()),
        };
        let durable = match self.mode {
            ShadowMode::Durable => Some(advance.durable_writes(
                keys,
                operator.as_str(),
                match self.head_row_mac {
                    None => HeadRowWrite::Insert,
                    Some(previous) => HeadRowWrite::Replace(previous),
                },
            )?),
            ShadowMode::InProcess | ShadowMode::Disabled => None,
        };
        Ok(StagedAuthority {
            advance: Some(advance),
            durable,
        })
    }

    /// Install a staged commit after its candidate installed.
    pub(crate) fn install(&mut self, staged: StagedAuthority) {
        let StagedAuthority { advance, durable } = staged;
        let Some(advance) = advance else {
            return;
        };
        #[cfg(any(test, feature = "authority-shadow-oracle"))]
        self.rows.apply(
            &advance.head_bytes,
            &advance.entity_writes,
            &advance.token_rows,
            &advance.token_deletes,
        );
        if let Some(mac) = durable.as_ref().and_then(DurableWrites::head_row_mac) {
            self.head_row_mac = Some(mac);
        }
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

impl LoadedComponents {
    /// The first component that differs from `live`, by name. Registry equality is its
    /// complete `Debug` rendering, as in the phase 2 row oracles: the type has no `PartialEq`
    /// outside tests.
    pub(crate) fn first_difference(&self, live: &ComponentBases<'_>) -> Option<&'static str> {
        if self.identity != *live.identity {
            return Some("identity");
        }
        if format!("{:?}", self.registry) != format!("{:?}", live.registry) {
            return Some("registry");
        }
        if self.client_auth != *live.client_auth {
            return Some("client-authority");
        }
        if self.owner_grants != *live.owner_grants {
            return Some("owner-grants");
        }
        None
    }
}

/// Verify a head and its rows and load them through the four loaders: the start-up path of
/// design section 5, steps 2–5.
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
    let verified = verify_load(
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

impl From<StartRefusal> for ServiceError {
    fn from(refusal: StartRefusal) -> Self {
        ServiceError::AuthorityRowsRefused {
            check: refusal.check,
            detail: refusal.detail,
        }
    }
}

/// Split the reserved head row out of a snapshot's entity rows.
pub(crate) fn split_head_row(mut entities: Vec<EntityRow>) -> (Option<EntityRow>, Vec<EntityRow>) {
    let key = EntityKey {
        collection: AUTHORITY_HEAD_COLLECTION.to_owned(),
        entity_key: AUTHORITY_HEAD_KEY.to_owned(),
    };
    match entities.binary_search_by(|row| row.key().cmp(&key)) {
        Ok(at) => {
            let head = entities.remove(at);
            (Some(head), entities)
        }
        Err(_) => (None, entities),
    }
}

/// One row as the export of a state writes it: what a stored row must equal exactly.
struct ExportedRow {
    collection: &'static str,
    key: String,
    tenant: Option<String>,
    value: Vec<u8>,
}

struct Export {
    rows: Vec<ExportedRow>,
    tokens: Vec<TokenRowChange>,
}

fn export(components: &ComponentBases<'_>) -> Result<Export, StartRefusal> {
    let changes = full_changes(components).map_err(|error| StartRefusal {
        check: "export",
        detail: error.to_string(),
    })?;
    let mut rows = Vec::with_capacity(changes.rows.len());
    for captured in changes.rows {
        let change = captured.change;
        let Some(value) = change.value else {
            return Err(StartRefusal {
                check: "export",
                detail: "a full export emitted a deletion".to_owned(),
            });
        };
        rows.push(ExportedRow {
            collection: change.collection,
            key: change.key,
            tenant: change.tenant,
            value,
        });
    }
    rows.sort_by(|left, right| (left.collection, &left.key).cmp(&(right.collection, &right.key)));
    let mut tokens = changes.tokens;
    tokens.sort_by(|left, right| left.verifier.cmp(&right.verifier));
    Ok(Export { rows, tokens })
}

/// The startup read cannot exceed the restored state's row and token counts. A smaller head
/// count tightens that bound, but an unverified head cannot enlarge it. The reserved head row
/// is counted separately.
pub(crate) struct StartLimits {
    pub(crate) rows: u64,
    pub(crate) tokens: u64,
}

pub(crate) fn start_limits(
    components: &ComponentBases<'_>,
    head_entity_count: Option<u64>,
) -> Result<StartLimits, StartRefusal> {
    let export = export(components)?;
    Ok(StartLimits {
        rows: head_entity_count
            .map_or(export.rows.len() as u64, |count| {
                count.min(export.rows.len() as u64)
            })
            .saturating_add(1),
        tokens: export.tokens.len() as u64,
    })
}

/// The start-up cross-check (phase 4): the stored head row and rows verify, load through the
/// four loaders to components equal to the ones the composite restored, hold exactly the rows
/// and tokens a fresh export of the restored state would write, and carry its head scalars.
/// The shadow then continues from the verified load. Every failure names its check.
///
/// The running sum cannot equal a fresh bootstrap's: every MAC binds the revision that wrote
/// its row. What a fresh bootstrap fixes is checked instead: the same keys (so the same witness
/// slots), the same count and the same bytes in every row.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cross_check(
    custody: &ServiceCustody,
    operator: &str,
    handle_key: HandleDerivationKey,
    stored_revision: SnapshotRevision,
    restored: &ComponentBases<'_>,
    head_row: EntityRow,
    entities: Vec<EntityRow>,
    tokens: Vec<TokenRow>,
) -> Result<AuthorityShadow, StartRefusal> {
    let keys = custody.authority_integrity();
    if keys.is_ephemeral() {
        return Err(StartRefusal {
            check: "integrity-secret",
            detail: "durable authority rows exist but no authority_integrity custody secret is \
                     configured; a process-local key cannot verify them"
                .to_owned(),
        });
    }
    let verifying_key = custody
        .state_binding_verifying_key()
        .map_err(|error| StartRefusal {
            check: "head-signature",
            detail: error.to_string(),
        })?;
    let context = LoadContext {
        keys,
        verifying_key: &verifying_key,
        operator,
        stored_revision,
    };
    let head_bytes = verify_head_row(&context, &head_row)?;
    let export = export(restored)?;
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    let seeded = ShadowRows::seeded(&head_bytes, &entities, &tokens);

    let mut expected_rows = export.rows.iter();
    let mut row_mismatch: Option<String> = None;
    let mut expected_tokens = export.tokens.iter();
    let mut token_mismatch: Option<String> = None;
    let (verified, loaded) = load_rows(
        &context,
        handle_key,
        &head_bytes,
        entities,
        tokens,
        |row| {
            if row_mismatch.is_some() {
                return;
            }
            let equal = expected_rows.next().is_some_and(|expected| {
                expected.collection == row.collection
                    && expected.key == row.entity_key
                    && expected.tenant == row.tenant_id
                    && expected.value == row.value_bytes
            });
            if !equal {
                row_mismatch = Some(format!(
                    "stored row {}/{} is not the restored state's row at that position",
                    row.collection, row.entity_key
                ));
            }
        },
        |token| {
            if token_mismatch.is_some() {
                return;
            }
            let equal = expected_tokens.next().is_some_and(|expected| {
                expected.verifier == token.verifier
                    && expected.client_id == token.client_id
                    && expected.expires_at_unix_seconds == token.expires_at_unix_seconds
                    && expected.value.as_deref() == Some(token.value_bytes.as_slice())
            });
            if !equal {
                token_mismatch = Some(format!(
                    "a stored token of client {} is not the restored state's token at that \
                     position",
                    token.client_id
                ));
            }
        },
    )?;
    if let Some(detail) = row_mismatch {
        return Err(StartRefusal {
            check: "row-content",
            detail,
        });
    }
    if expected_rows.next().is_some() {
        return Err(StartRefusal {
            check: "row-content",
            detail: "the restored state has rows the store does not hold".to_owned(),
        });
    }
    if let Some(detail) = token_mismatch {
        return Err(StartRefusal {
            check: "token-content",
            detail,
        });
    }
    if expected_tokens.next().is_some() {
        return Err(StartRefusal {
            check: "token-content",
            detail: "the restored state has tokens the store does not hold".to_owned(),
        });
    }
    if let Some(component) = loaded.first_difference(restored) {
        return Err(StartRefusal {
            check: "component",
            detail: format!(
                "the {component} component loaded from rows differs from the restored composite"
            ),
        });
    }
    if verified.head.scalars != restored.client_auth.head_scalars() {
        return Err(StartRefusal {
            check: "head-scalars",
            detail: "the head's clock and contribution chain scalars differ from the restored \
                     composite's"
                .to_owned(),
        });
    }
    #[allow(unused_mut)]
    let mut shadow = AuthorityShadow::from_verified(verified, head_row.row_mac);
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    {
        shadow.rows = seeded;
    }
    Ok(shadow)
}

/// One commit of a bootstrap: its revision and the rows it writes. Only the last writes the
/// head row.
pub(crate) struct BootstrapCommit {
    pub(crate) revision: SnapshotRevision,
    pub(crate) writes: DurableWrites,
}

/// Room left in every bootstrap commit for the head row.
const HEAD_ROW_RESERVE_BYTES: usize = 64 * 1024;

enum BootstrapOp {
    TokenDelete(String),
    Row(CapturedRow),
    TokenInsert(TokenRowChange),
}

impl BootstrapOp {
    fn value_bytes(&self) -> usize {
        match self {
            Self::TokenDelete(_) => 0,
            Self::Row(captured) => captured.change.value.as_ref().map_or(0, Vec::len),
            Self::TokenInsert(token) => token.value.as_ref().map_or(0, Vec::len),
        }
    }
}

/// The commits that make the stored rows the export of `restored` (phase 4 bootstrap rule).
///
/// `stored_entities` and `stored_tokens` are whatever a headless store holds: nothing after an
/// upgrade, or the prefix an interrupted bootstrap left. A stored row is kept only when its MAC
/// verifies and its bytes are exactly the export's; every other row is replaced or deleted, and
/// missing rows are inserted, so the result is the export whatever the prefix was. The commits
/// run at `stored_revision + 1 ..= stored_revision + k`, each within the store's per-commit
/// bounds; only the last writes the head row, so a crash between two of them leaves rows
/// without a head, which the next start bootstraps again from the composite.
pub(crate) fn bootstrap_plan(
    custody: &ServiceCustody,
    operator: &OperatorPrincipal,
    stored_revision: SnapshotRevision,
    restored: &ComponentBases<'_>,
    stored_entities: &[EntityRow],
    stored_tokens: &[TokenRow],
    max_writes: usize,
) -> Result<Vec<BootstrapCommit>, ServiceError> {
    let max_writes = max_writes.clamp(2, MAX_ENTITY_WRITES_PER_COMMIT);
    let keys = custody.authority_integrity();
    if keys.is_ephemeral() {
        return Err(IntegrityError::EphemeralKey.into());
    }
    let target = full_changes(restored)?;
    let scalars = restored.client_auth.head_scalars();
    let (mut integrity, mut witness) = IntegrityState::adopt_unverified(keys, stored_entities)?;
    let stored: std::collections::BTreeMap<(&str, &str), &EntityRow> = stored_entities
        .iter()
        .map(|row| ((row.collection.as_str(), row.entity_key.as_str()), row))
        .collect();
    let mut targeted = std::collections::BTreeSet::new();
    let mut ops = Vec::new();
    let mut row_ops = Vec::new();
    for captured in target.rows {
        let change = captured.change;
        targeted.insert((change.collection, change.key.clone()));
        let held = stored
            .get(&(change.collection, change.key.as_str()))
            .copied();
        let keep = held.is_some_and(|row| {
            row.schema_version == crate::authority_integrity::ENTITY_SCHEMA_VERSION
                && row.written_revision <= stored_revision
                && row.tenant_id == change.tenant
                && change.value.as_deref() == Some(row.value_bytes.as_slice())
                && keys
                    .row_mac(operator.as_str(), row)
                    .is_some_and(|mac| crate::authority_integrity::tags_equal(&mac, &row.row_mac))
        });
        if !keep {
            row_ops.push(BootstrapOp::Row(CapturedRow {
                change,
                base: presence(held.is_some()),
            }));
        }
    }
    for row in stored_entities {
        let Some(collection) = known_collection(&row.collection) else {
            return Err(StartRefusal {
                check: "row-collection",
                detail: format!(
                    "a headless store holds a row of unknown collection {}",
                    row.collection
                ),
            }
            .into());
        };
        if !targeted.contains(&(collection, row.entity_key.clone())) {
            row_ops.push(BootstrapOp::Row(CapturedRow {
                change: RowChange {
                    collection,
                    key: row.entity_key.clone(),
                    tenant: row.tenant_id.clone(),
                    value: None,
                },
                base: BasePresence::Present,
            }));
        }
    }
    let stored_by_verifier: std::collections::BTreeMap<&str, &TokenRow> = stored_tokens
        .iter()
        .map(|token| (token.verifier.as_str(), token))
        .collect();
    let mut kept_tokens = std::collections::BTreeSet::new();
    let mut insert_ops = Vec::new();
    for token in target.tokens {
        let keep = stored_by_verifier
            .get(token.verifier.as_str())
            .is_some_and(|row| {
                row.client_id == token.client_id
                    && row.expires_at_unix_seconds == token.expires_at_unix_seconds
                    && row.issued_revision <= stored_revision
                    && token.value.as_deref() == Some(row.value_bytes.as_slice())
                    && crate::authority_integrity::tags_equal(
                        &keys.token_mac(operator.as_str(), row),
                        &row.row_mac,
                    )
            });
        if keep {
            kept_tokens.insert(token.verifier.clone());
        } else {
            insert_ops.push(BootstrapOp::TokenInsert(token));
        }
    }
    for token in stored_tokens {
        if !kept_tokens.contains(&token.verifier) {
            ops.push(BootstrapOp::TokenDelete(token.verifier.clone()));
        }
    }
    ops.extend(row_ops);
    ops.extend(insert_ops);

    let mut chunks: Vec<Vec<BootstrapOp>> = vec![Vec::new()];
    let (mut count, mut bytes) = (0_usize, 0_usize);
    let mut deleted_here = std::collections::BTreeSet::new();
    for op in ops {
        let size = op.value_bytes();
        let clashes = matches!(&op, BootstrapOp::TokenInsert(token)
            if deleted_here.contains(&token.verifier));
        if count + 1 > max_writes - 1
            || bytes + size > MAX_AUTHORITY_COMMIT_VALUE_BYTES - HEAD_ROW_RESERVE_BYTES
            || clashes
        {
            chunks.push(Vec::new());
            (count, bytes) = (0, 0);
            deleted_here.clear();
        }
        if let BootstrapOp::TokenDelete(verifier) = &op {
            deleted_here.insert(verifier.clone());
        }
        count += 1;
        bytes += size;
        if let Some(chunk) = chunks.last_mut() {
            chunk.push(op);
        }
    }

    let last = chunks.len();
    let mut commits = Vec::with_capacity(last);
    for (index, chunk) in chunks.into_iter().enumerate() {
        let revision = stored_revision
            .0
            .checked_add(index as u64 + 1)
            .map(SnapshotRevision)
            .ok_or_else(|| ServiceError::PersistenceFailed {
                detail: "the bootstrap would exhaust the revision numbering".to_owned(),
            })?;
        let mut changes = AuthorityChanges::default();
        for op in chunk {
            match op {
                BootstrapOp::Row(captured) => changes.rows.push(captured),
                BootstrapOp::TokenInsert(token) => changes.tokens.push(token),
                BootstrapOp::TokenDelete(verifier) => {
                    let client_id = stored_by_verifier
                        .get(verifier.as_str())
                        .map(|token| token.client_id.clone())
                        .unwrap_or_default();
                    changes.tokens.push(TokenRowChange {
                        verifier,
                        client_id,
                        expires_at_unix_seconds: 0,
                        value: None,
                    });
                }
            }
        }
        let advance = integrity.advance(
            &witness,
            &AdvanceContext {
                keys,
                signer: custody.state_binding_signer(),
                operator: operator.as_str(),
                revision,
                scalars: &scalars,
            },
            &changes,
        )?;
        let head = if index + 1 == last {
            HeadRowWrite::Insert
        } else {
            HeadRowWrite::Omit
        };
        let writes = advance.durable_writes(keys, operator.as_str(), head)?;
        integrity = advance.integrity_after;
        witness.apply(advance.witness_updates);
        commits.push(BootstrapCommit { revision, writes });
    }
    Ok(commits)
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

    use super::{AuthorityShadow, ComponentBases, load_rows, split_head_row};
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
    /// sealed restore itself refuses. Only they may take the "both refuse" escape below.
    const KNOWN_UNRESTORABLE_STATE_TESTS: &[&str] = &[
        "service::adjudication_tests::the_shared_registration_tail_refuses_adjudication_authority_when_reached_directly",
        "service::proposal_tests::no_client_may_take_a_key_an_adjudicator_currently_holds",
    ];

    thread_local! {
        static AGREED_REFUSALS: Cell<u64> = const { Cell::new(0) };
        static STRIDED_FULL_LOADS: Cell<u64> = const { Cell::new(0) };
    }

    /// How often the "rows refuse and the legacy restore refuses too" escape was taken.
    #[cfg(test)]
    pub(crate) fn agreed_refusals() -> u64 {
        AGREED_REFUSALS.get()
    }

    /// How often a full load ran above [`FULL_LOAD_EVERY_COMMIT_UP_TO`] rows.
    #[cfg(test)]
    pub(crate) fn strided_full_loads() -> u64 {
        STRIDED_FULL_LOADS.get()
    }

    /// The rows the shadow wrote: the stand-in for `authority_entities` (without the head
    /// row), `authority_tokens` and the head.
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
                            "authority shadow: insert of {}/{} found a stored row",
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
                            "authority shadow: replace of {}/{} found no row with the expected MAC",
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
                            "authority shadow: delete of {}/{} found no row with the expected MAC",
                            key.collection,
                            key.entity_key
                        );
                    }
                }
            }
            for verifier in token_deletes {
                assert!(
                    self.tokens.remove(verifier).is_some(),
                    "authority shadow: a token delete found no token row"
                );
            }
            for token in token_rows {
                let previous = self.tokens.insert(token.verifier.clone(), token.clone());
                assert!(
                    previous.is_none(),
                    "authority shadow: a token insert found a stored token row"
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
                Err(error) => panic!("authority shadow: a staged head does not parse: {error}"),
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
                panic!("authority shadow: the store contract refuses revision {revision}: {error}");
            }
        }
    }

    /// A copy of the shadow's rows, in store page order, without the head row.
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
        head_row_mac: Option<[u8; 32]>,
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

    impl AuthorityShadow {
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
                head_row_mac: self.head_row_mac,
                integrity: self.integrity.clone(),
                rows_digest,
            }
        }

        /// Whether the oracle after a commit at `revision` reads the store at all: whenever
        /// either sampled check below runs.
        pub(crate) fn oracle_reads_store_at(&self, revision: SnapshotRevision) -> bool {
            let size = self.rows.entities.len();
            self.is_durable()
                && (size <= RECOMPUTE_EVERY_COMMIT_UP_TO
                    || revision.0.is_multiple_of(RECOMPUTE_STRIDE)
                    || revision.0.is_multiple_of(FULL_LOAD_STRIDE))
        }

        /// The phase 3 proof, after every installed commit, extended to the durable rows:
        ///
        /// - (d) for a durable shadow, the rows the store holds at `revision` (`stored`, when
        ///   the oracle read them) are exactly the shadow's, head row included;
        /// - (c) the head parses strictly and verifies (operator, signature, revision), always;
        /// - (b) the sum recomputed from every row's fields equals the running sum — every
        ///   commit up to [`RECOMPUTE_EVERY_COMMIT_UP_TO`] rows, then every
        ///   [`RECOMPUTE_STRIDE`]th revision;
        /// - (a) the rows (the store's when read, else the shadow's) load through
        ///   [`super::verify_load`] and the four component loaders to components equal to the
        ///   live ones, with the running integrity state and witness index — every commit up to
        ///   [`FULL_LOAD_EVERY_COMMIT_UP_TO`] rows, then every [`FULL_LOAD_STRIDE`]th revision.
        #[allow(clippy::too_many_arguments)]
        pub(crate) fn assert_matches_live(
            &self,
            custody: &ServiceCustody,
            operator: &str,
            handle_key: &HandleDerivationKey,
            live: &ComponentBases<'_>,
            revision: SnapshotRevision,
            stored: Option<AuthoritySnapshot>,
            legacy_restore_refuses: impl FnOnce() -> bool,
        ) {
            if self.mode == super::ShadowMode::Disabled {
                return;
            }
            let Some(head) = &self.head else {
                panic!("authority shadow: no head after a commit at revision {revision}");
            };
            assert_eq!(
                head.revision, revision,
                "authority shadow: head revision differs from the durable revision"
            );
            let keys = custody.authority_integrity();
            let verifying_key = match custody.state_binding_verifying_key() {
                Ok(key) => key,
                Err(error) => panic!("authority shadow: no verifying key: {error}"),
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
                let (head_row, stored_entities) = split_head_row(stored.entities);
                let Some(head_row) = head_row else {
                    panic!("authority shadow: the store holds no head row at revision {revision}");
                };
                assert!(
                    Some(head_row.row_mac) == self.head_row_mac,
                    "authority shadow: the stored head row is not the one the shadow wrote"
                );
                match crate::authority_integrity::verify_head_row(&context, &head_row) {
                    Ok(bytes) => assert!(
                        bytes == head_bytes,
                        "authority shadow: the stored head row carries another head"
                    ),
                    Err(error) => panic!("authority shadow: stored head row refused: {error}"),
                }
                assert!(
                    stored_entities == entities,
                    "authority shadow: the store's rows at revision {revision} are not the \
                     shadow's ({} stored, {} written)",
                    stored_entities.len(),
                    entities.len()
                );
                assert!(
                    stored.tokens == tokens,
                    "authority shadow: the store's tokens at revision {revision} are not the \
                     shadow's"
                );
                // The checks below run over the store's own rows.
                head_bytes = head_row.value_bytes;
                entities = stored_entities;
                tokens = stored.tokens;
            }
            match crate::authority_integrity::verify_head(&context, &head_bytes) {
                Ok(parsed) => assert!(
                    parsed == *head,
                    "authority shadow: the stored head bytes are not the running head"
                ),
                Err(error) => panic!("authority shadow: head refused at {revision}: {error}"),
            }
            let size = entities.len();
            if size <= RECOMPUTE_EVERY_COMMIT_UP_TO || revision.0.is_multiple_of(RECOMPUTE_STRIDE) {
                match IntegrityState::recompute(keys, operator, entities.iter()) {
                    Ok(recomputed) => assert!(
                        recomputed == self.integrity,
                        "authority shadow: the running sum differs from the sum recomputed \
                         over {size} rows at revision {revision}"
                    ),
                    Err(error) => panic!("authority shadow: recompute refused: {error}"),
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
                // A component loader runs the sealed restore's own checks. A live state those
                // checks refuse (reached through a test seam that bypasses a command's
                // guards) refuses the legacy restart too; agreement in refusal is the
                // property, as in the phase 2 row oracles. Only the tests that build such a
                // state may take this path.
                Err(IntegrityError::RowRefusedByLoader { .. }) if legacy_restore_refuses() => {
                    AGREED_REFUSALS.set(AGREED_REFUSALS.get() + 1);
                    let thread = std::thread::current();
                    let name = thread.name().unwrap_or("<unnamed>");
                    assert!(
                        KNOWN_UNRESTORABLE_STATE_TESTS.contains(&name),
                        "authority shadow: {name} reached a state both the rows and the legacy \
                         restore refuse; only {KNOWN_UNRESTORABLE_STATE_TESTS:?} may"
                    );
                    return;
                }
                Err(error) => {
                    panic!("authority shadow: rows refused at revision {revision}: {error}")
                }
            };
            assert!(
                verified.integrity == self.integrity,
                "authority shadow: the loaded integrity state differs from the running one"
            );
            assert!(
                verified.witness == self.witness,
                "authority shadow: the loaded witness index differs from the running one"
            );
            assert!(
                verified.head == *head,
                "authority shadow: the loaded head differs from the running head"
            );
            if loaded.identity != *live.identity {
                panic!(
                    "authority shadow at revision {revision}: {}",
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
                    "authority shadow at revision {revision}: {}",
                    first_difference("registry", &live_registry, &loaded_registry)
                );
            }
            if loaded.client_auth != *live.client_auth {
                panic!(
                    "authority shadow at revision {revision}: {}",
                    first_difference(
                        "client authority",
                        &format!("{:?}", live.client_auth),
                        &format!("{:?}", loaded.client_auth)
                    )
                );
            }
            if loaded.owner_grants != *live.owner_grants {
                panic!(
                    "authority shadow at revision {revision}: {}",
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
