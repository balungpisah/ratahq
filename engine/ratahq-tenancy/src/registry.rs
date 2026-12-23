//! The application registry: the control-plane source of truth.
//!
//! This module composes [`crate::record`], [`crate::lifecycle`] and [`crate::credential`] into
//! the two operations the module catalog names — `registerOrTransition` and
//! `resolveApplication` — and enforces the invariants none of those three modules can see on
//! its own, because each is about the relationship *between* records.
//!
//! # The release-blocking invariants enforced here
//!
//! - **`ApplicationId -> TenantId` is immutable.** For the full lifetime of the identifier,
//!   including suspension. Registering a known application under a different tenant refuses; it
//!   never mutates.
//! - **A system-created singleton tenant owns exactly one application.** The upper bound is
//!   enforced at registration. The lower bound is enforced at the persistence boundary: between
//!   tenant creation and application registration the tenant necessarily lacks its application,
//!   and that transient state is legal in memory, but a commit's rows are refused while any
//!   singleton tenant still awaits its application, so such a state is never persisted.
//! - **An application is never removed.** Its identifier, its tenant and its credential reference
//!   stay taken for good, so none of them can be given to another application.
//! - **A suspended application is refused by its state, not by its credential.** Suspension keeps
//!   the credential reference and its expiry, and resolution answers
//!   [`ResolutionOutcome::Suspended`]; reactivation makes the same credential resolve again.
//!
//! # What this module does NOT establish
//!
//! - **The actor's role is still a caller-supplied enum.** [`RegistryRole`] arrives in the
//!   command. Nothing here proves the caller holds the grant it names. Closing that is the
//!   owning service's job: it derives the role from a verified session. Until a registry is
//!   held by that service, an in-process caller writes its own role for free.
//! - **Operator verification is not performed.** An [`crate::domain::OperatorReference`] is recorded, not
//!   checked. "Verified operator" in the contract means a human verified them; this records the
//!   claim.
//! - **Approvals are counted, not authenticated.** Two distinct references are two strings.
//! - **Only this owner's genesis transition is here.** [`ApplicationRegistry::stage_genesis_registry`] installs
//!   and dispositions the exact tenancy plan. The owning service still owes private capability
//!   validation, cross-owner quarantine/visibility, handoff, and durable persistence.
//! - **No store, no revision race, no concurrency.** The rows describe one process's memory;
//!   the owning service persists them and fences revisions. The contract's strong-consistency
//!   promise is a property of that store.
//! - **No quota enforcement.** Ceilings are recorded and readable; nothing meters against them.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_state::{CowMap, Depth};

use crate::{
    credential::{ApplicationCredential, ApplicationCredentialWire, CredentialLedger},
    domain::{
        ApplicationId, ApplicationLifecycleState, AttemptId, ConsequenceClass, CredentialReference,
        Environment, IntegrationCapabilityId, PolicyVersion, QuotaClass, RegistryRole, TenantId,
        TenantKind, UnixSeconds,
    },
    error::TenancyError,
    genesis::{
        GenesisDisposition, GenesisOwnerReceipt, GenesisRegistryRequest, GenesisRegistryState,
    },
    lifecycle::{LifecycleHistory, LifecycleTransition, RecordedApprovals},
    record::{ApplicationRecord, QuotaProfile, TenantRecord},
};

/// What resolving a credential reference found: one outcome per lifecycle state family.
///
/// Every non-serving state is an *answer*, not a failure: the application exists and the
/// registry knows its state. They are separate variants rather than one error because a
/// caller must be able to tell "not yet" and "stopped" apart without parsing a string.
///
/// The contract's `Denied`, `Conflict`, `Unavailable` and `Invalid` outcomes are refusals and
/// arrive as [`TenancyError`] instead.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResolutionOutcome {
    /// Active, serving ordinary traffic.
    Resolved(ApplicationContext),
    /// Registered, proposed or under review, and not yet serving.
    NotYetServing { application: ApplicationId },
    /// Not serving. No context: a suspended application's configuration is not a thing to act on.
    Suspended { application: ApplicationId },
}

/// What an application is permitted to do, for a caller that resolved it.
///
/// Deliberately not the whole record. There is no accessor here for another application, and
/// nothing that lets a holder enumerate the registry: the contract forbids an operator learning
/// whether the same human, account, or application exists elsewhere.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApplicationContext {
    application: ApplicationId,
    owning_tenant: TenantId,
    environment: Environment,
    effective_policy_version: PolicyVersion,
    consequence_ceiling: ConsequenceClass,
    declared_capabilities: BTreeSet<IntegrationCapabilityId>,
    quota_profile: QuotaProfile,
}

impl ApplicationContext {
    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    /// Always present, always the same for this identifier, never null.
    pub fn owning_tenant(&self) -> &TenantId {
        &self.owning_tenant
    }

    pub fn environment(&self) -> Environment {
        self.environment
    }

    pub fn effective_policy_version(&self) -> PolicyVersion {
        self.effective_policy_version
    }

    pub fn consequence_ceiling(&self) -> ConsequenceClass {
        self.consequence_ceiling
    }

    pub fn declared_capabilities(&self) -> &BTreeSet<IntegrationCapabilityId> {
        &self.declared_capabilities
    }

    pub fn quota_ceiling(&self, class: QuotaClass) -> u64 {
        self.quota_profile.ceiling(class)
    }
}

/// A request to register one application, with the credential it starts life holding.
pub struct RegisterApplication {
    pub record: ApplicationRecord,
    pub attempt: AttemptId,
    pub credential: CredentialReference,
    pub credential_expires_at: Option<UnixSeconds>,
    pub now: UnixSeconds,
    pub actor_role: RegistryRole,
}

/// A request to transition one application, driven through the lifecycle machine.
pub struct TransitionApplication {
    pub application: ApplicationId,
    pub to: ApplicationLifecycleState,
    pub reason: crate::domain::TransitionReason,
    pub approvals: RecordedApprovals,
    pub actor_role: RegistryRole,
    pub now: UnixSeconds,
}

/// The control-plane registry.
///
/// `Clone` is cheap: every collection is copy-on-write, so a clone shares all of it and a later
/// mutation copies only the path it touches. It exists so a caller can undo a partially applied
/// command and compute the command's change set ([`Self::take_changes`]) against the
/// pre-command copy. It is not a licence to hold a second live registry — two registries
/// against one durable row would defeat the revision fence.
///
/// Every collection scales with tenants or applications (a standalone application brings its
/// own singleton tenant), so all of them use [`Depth::Two`].
#[derive(Clone, Debug, serde::Serialize)]
#[cfg_attr(test, derive(PartialEq, Eq))]
pub struct ApplicationRegistry {
    tenants: CowMap<TenantId, TenantRecord>,
    applications: CowMap<ApplicationId, ApplicationRecord>,
    histories: CowMap<ApplicationId, LifecycleHistory>,
    credentials: CredentialLedger,
    /// Attempt coordinate to content digest, for idempotent replay.
    attempts: CowMap<AttemptId, String>,
    /// Which application a system-created singleton tenant owns.
    singleton_owner: CowMap<TenantId, ApplicationId>,
    /// Whether this namespace still requires typed genesis or has completed it.
    genesis: GenesisRegistryState,
}

impl Default for ApplicationRegistry {
    fn default() -> Self {
        Self {
            tenants: CowMap::with_depth(Depth::Two),
            applications: CowMap::with_depth(Depth::Two),
            histories: CowMap::with_depth(Depth::Two),
            credentials: CredentialLedger::default(),
            attempts: CowMap::with_depth(Depth::Two),
            singleton_owner: CowMap::with_depth(Depth::Two),
            genesis: GenesisRegistryState::default(),
        }
    }
}

impl ApplicationRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every public command runs through here. Each preflights all of its refusals before its
    /// first mutation; under test this asserts it, and asserts that the targeted change set of
    /// a successful command equals the full row diff of the states before and after it.
    fn command<T>(
        &mut self,
        run: impl FnOnce(&mut Self) -> Result<T, TenancyError>,
    ) -> Result<T, TenancyError> {
        #[cfg(test)]
        let before = self.clone();
        let outcome = run(self);
        #[cfg(test)]
        self.assert_change_capture(&before, outcome.as_ref().err());
        outcome
    }

    // -- reads ---------------------------------------------------------------------------

    pub fn tenant(&self, tenant: &TenantId) -> Option<&TenantRecord> {
        self.tenants.get(tenant)
    }

    pub fn application(&self, application: &ApplicationId) -> Option<&ApplicationRecord> {
        self.applications.get(application)
    }

    pub fn lifecycle_state(
        &self,
        application: &ApplicationId,
    ) -> Option<ApplicationLifecycleState> {
        self.histories
            .get(application)
            .map(LifecycleHistory::current_state)
    }

    /// When the application's latest transition took effect. The next one must be later.
    pub fn last_transition_at(&self, application: &ApplicationId) -> Option<UnixSeconds> {
        self.histories
            .get(application)
            .and_then(LifecycleHistory::last_effective_at)
    }

    /// Every registered tenant, in id order.
    pub fn tenant_ids(&self) -> impl Iterator<Item = &TenantId> {
        self.tenants.sorted_iter().map(|(tenant, _)| tenant)
    }

    pub fn tenant_count(&self) -> usize {
        self.tenants.len()
    }

    pub fn application_count(&self) -> usize {
        self.applications.len()
    }

    /// The immutable completed disposition, if genesis was performed through the typed seam.
    pub fn genesis_disposition(&self) -> Option<&GenesisDisposition> {
        self.genesis.disposition()
    }

    /// Whether this is the operator's own application, recorded by the approved genesis plan.
    pub fn is_genesis_application(&self, application: &ApplicationId) -> bool {
        self.genesis_disposition().is_some_and(|disposition| {
            disposition.plan().application().application() == application
        })
    }

    /// Whether this namespace is genuinely fresh and must complete typed genesis before ordinary
    /// durable mutation.
    pub fn requires_genesis(&self) -> bool {
        self.genesis.requires_genesis()
    }

    // -- genesis -------------------------------------------------------------------------

    /// Atomically install the exact first management tenant/application pair.
    ///
    /// This is intentionally not a capability validator. The owning service must consume its
    /// private local attempt-and-plan-bound capability before invoking this owner transition.
    /// Once any disposition or ordinary mutation exists, this seam never opens again.
    pub fn stage_genesis_registry(
        &mut self,
        request: GenesisRegistryRequest,
    ) -> Result<GenesisOwnerReceipt, TenancyError> {
        self.command(|registry| registry.apply_genesis(request))
    }

    fn apply_genesis(
        &mut self,
        request: GenesisRegistryRequest,
    ) -> Result<GenesisOwnerReceipt, TenancyError> {
        let GenesisRegistryRequest {
            plan,
            attempt,
            publication_revision,
            expected_plan_digest,
            now,
        } = request;
        let computed = plan.canonical_digest()?;
        if expected_plan_digest != computed {
            return Err(TenancyError::GenesisPlanDigestMismatch {
                expected: expected_plan_digest.as_str().to_owned(),
                computed: computed.as_str().to_owned(),
            });
        }

        match &self.genesis {
            GenesisRegistryState::Completed(disposition)
                if disposition.attempt() == &attempt
                    && disposition.plan_digest() == &computed
                    && disposition.publication_revision() == publication_revision =>
            {
                return Ok(disposition.receipt());
            }
            GenesisRegistryState::Completed(disposition)
                if disposition.attempt() == &attempt && disposition.plan_digest() == &computed =>
            {
                return Err(TenancyError::GenesisPublicationRevisionMismatch {
                    expected: disposition.publication_revision().get(),
                    presented: publication_revision.get(),
                });
            }
            GenesisRegistryState::Completed(disposition) if disposition.attempt() == &attempt => {
                return Err(TenancyError::GenesisPlanDigestMismatch {
                    expected: disposition.plan_digest().as_str().to_owned(),
                    computed: computed.as_str().to_owned(),
                });
            }
            GenesisRegistryState::Completed(disposition) => {
                return Err(TenancyError::GenesisAlreadyCompleted {
                    attempt: disposition.attempt().clone(),
                });
            }
            GenesisRegistryState::NeverAttempted => {}
        }
        if !self.is_completely_empty() {
            return Err(TenancyError::GenesisRegistryNotEmpty);
        }
        if now > plan.expires_at() {
            return Err(TenancyError::GenesisPlanExpired {
                expires_at: plan.expires_at(),
                now,
            });
        }
        if now < plan.tenant().created_at() {
            return Err(TenancyError::GenesisPlanMalformed {
                detail: format!(
                    "supplied evaluation time {now} precedes management tenant creation at {}",
                    plan.tenant().created_at()
                ),
            });
        }

        // Bind into a detached ledger. Even an expiry refusal therefore leaves the aggregate
        // byte-for-byte unchanged; only the fully validated ledger is installed below.
        let mut credentials = self.credentials.clone();
        credentials.bind(
            ApplicationCredentialWire {
                application: plan.application().application().clone(),
                environment: plan.application().environment(),
                reference: plan.initial_credential().clone(),
                created_at: now,
                expires_at: plan.credential_expires_at(),
            }
            .try_into()?,
        )?;

        // Everything fallible is complete. The remaining assignments replace nothing because
        // the full aggregate was proved empty, so this block is the atomic state transition.
        let tenant = plan.tenant().clone();
        let application = plan.application().clone();
        let application_id = application.application().clone();
        let disposition =
            GenesisDisposition::complete(attempt, publication_revision, computed, plan);
        let receipt = disposition.receipt();

        self.tenants.insert(tenant.tenant().clone(), tenant);
        self.histories.insert(
            application_id.clone(),
            LifecycleHistory::new(application_id.clone()),
        );
        self.applications.insert(application_id, application);
        self.credentials = credentials;
        self.genesis = GenesisRegistryState::Completed(Box::new(disposition));

        Ok(receipt)
    }

    // -- tenants -------------------------------------------------------------------------

    /// System-created singleton tenants that are still waiting for their one application.
    ///
    /// The contract says such a tenant owns *exactly* one application. The lower bound cannot
    /// be enforced at tenant registration — the tenant necessarily exists for a moment before
    /// its application does — so that window remains real, but only in memory:
    /// [`Self::check_committable`] refuses the commit's rows while this list is non-empty, so a
    /// state lacking the application is never persisted.
    pub fn singleton_tenants_without_an_application(&self) -> Vec<TenantId> {
        singleton_tenants_awaiting(&self.tenants, &self.singleton_owner)
    }

    /// Register a tenant.
    pub fn register_tenant(
        &mut self,
        record: TenantRecord,
        actor_role: RegistryRole,
    ) -> Result<(), TenancyError> {
        self.command(|registry| {
            require_registry_administrator(actor_role, "register-tenant")?;
            if registry.tenants.contains_key(record.tenant()) {
                return Err(TenancyError::TenantAlreadyExists {
                    tenant: record.tenant().clone(),
                });
            }
            registry.tenants.insert(record.tenant().clone(), record);
            Ok(())
        })
    }

    // -- registration --------------------------------------------------------------------

    /// Register one application under its one owning tenant.
    ///
    /// Refusal order matters and is fixed: attempt replay, then ownership immutability, then
    /// existence, then tenant existence, then singleton cardinality. Ownership is checked before
    /// "already exists" so that an attempt to move an application reports *why* it was refused
    /// rather than the less specific fact that the identifier is taken.
    pub fn register_application(
        &mut self,
        request: RegisterApplication,
    ) -> Result<ApplicationId, TenancyError> {
        self.command(|registry| registry.apply_registration(request))
    }

    fn apply_registration(
        &mut self,
        request: RegisterApplication,
    ) -> Result<ApplicationId, TenancyError> {
        let RegisterApplication {
            record,
            attempt,
            credential,
            credential_expires_at,
            now,
            actor_role,
        } = request;
        require_registry_administrator(actor_role, "register-application")?;

        let application = record.application().clone();

        // A new registration starts at `proposed` and nowhere else. Accepting a record that
        // declares itself `active` would install a record whose state its own history never
        // reached — the two would disagree from the first moment.
        if record.lifecycle_state() != ApplicationLifecycleState::Proposed {
            return Err(TenancyError::RecordMalformed {
                field: "lifecycle_state",
                reason: format!(
                    "a new registration begins at proposed, not {}",
                    record.lifecycle_state()
                ),
            });
        }

        // The digest covers the whole requested record, not a handful of fields. A retry that
        // reports idempotent success while the content it asked for was never installed is a
        // silent divergence between what the caller believes and what exists.
        let record_bytes =
            serde_json::to_vec(&record).map_err(|error| TenancyError::RecordSerialization {
                reason: error.to_string(),
            })?;
        let expiry = credential_expires_at.map_or_else(|| "none".to_owned(), |at| at.to_string());
        let digest = digest_of([
            "register-application",
            application.as_str(),
            record.owning_tenant().as_str(),
            record.environment().as_token(),
            credential.as_str(),
            expiry.as_str(),
            std::str::from_utf8(&record_bytes).unwrap_or("record-not-utf8"),
        ]);
        if self.replay(&attempt, &digest)?.is_some() {
            return Ok(application);
        }

        if let Some(existing) = self.applications.get(&application) {
            if existing.owning_tenant() != record.owning_tenant() {
                return Err(TenancyError::ApplicationTenantImmutable {
                    application,
                    owning_tenant: existing.owning_tenant().clone(),
                    attempted_tenant: record.owning_tenant().clone(),
                });
            }
            return Err(TenancyError::ApplicationAlreadyExists { application });
        }

        let tenant = self.tenants.get(record.owning_tenant()).ok_or_else(|| {
            TenancyError::TenantNotFound {
                tenant: record.owning_tenant().clone(),
            }
        })?;

        if tenant.kind() == TenantKind::SystemCreatedSingleton
            && let Some(existing) = self.singleton_owner.get(tenant.tenant())
        {
            return Err(TenancyError::SingletonTenantAlreadyOwnsAnApplication {
                tenant: tenant.tenant().clone(),
                existing: existing.clone(),
            });
        }

        // The credential is bound before the record is installed: a refusal (a reference already
        // bound to another application) must leave no half-registered application behind.
        self.credentials.bind(
            ApplicationCredentialWire {
                application: application.clone(),
                environment: record.environment(),
                reference: credential,
                created_at: now,
                expires_at: credential_expires_at,
            }
            .try_into()?,
        )?;

        let is_singleton = tenant.kind() == TenantKind::SystemCreatedSingleton;
        let owning_tenant = record.owning_tenant().clone();

        self.histories.insert(
            application.clone(),
            LifecycleHistory::new(application.clone()),
        );
        self.applications.insert(application.clone(), record);
        if is_singleton {
            self.singleton_owner
                .insert(owning_tenant, application.clone());
        }
        self.attempts.insert(attempt, digest);

        Ok(application)
    }

    // -- transitions ---------------------------------------------------------------------

    /// Drive one lifecycle transition.
    pub fn transition(&mut self, request: TransitionApplication) -> Result<(), TenancyError> {
        self.command(|registry| registry.apply_transition(request))
    }

    fn apply_transition(&mut self, request: TransitionApplication) -> Result<(), TenancyError> {
        let TransitionApplication {
            application,
            to,
            reason,
            approvals,
            actor_role,
            now,
        } = request;

        let from = self
            .histories
            .get(&application)
            .map(LifecycleHistory::current_state)
            .ok_or_else(|| TenancyError::ApplicationNotFound {
                application: application.clone(),
            })?;

        let transition = LifecycleTransition {
            application: application.clone(),
            from,
            to,
            reason,
            actor_role,
            approvals,
            effective_at: now,
        };

        let history = self.histories.get_mut(&application).ok_or_else(|| {
            TenancyError::ApplicationNotFound {
                application: application.clone(),
            }
        })?;
        history.record(transition)?;

        // The history is authoritative; the record mirrors it so a reader of either sees the
        // same lifecycle state.
        if let Some(record) = self.applications.get_mut(&application) {
            record.set_lifecycle_state(to);
        }

        Ok(())
    }

    // -- renewal -------------------------------------------------------------------------

    /// Extend the credential of one active or suspended application; a suspended one stays
    /// suspended. The recorded genesis plan keeps the end it was approved with; only the live
    /// credential moves.
    pub fn renew_credential(
        &mut self,
        application: &ApplicationId,
        now: UnixSeconds,
        until: UnixSeconds,
    ) -> Result<(), TenancyError> {
        self.command(|registry| {
            let refused = |detail: String| TenancyError::CredentialExpiryInvalid { detail };
            match registry.lifecycle_state(application) {
                Some(ApplicationLifecycleState::Active | ApplicationLifecycleState::Suspended) => {
                    registry.credentials.extend(application, now, until)
                }
                Some(state) => Err(refused(format!("application {application} is {state:?}"))),
                None => Err(TenancyError::ApplicationNotFound {
                    application: application.clone(),
                }),
            }
        })
    }

    /// When the credential of one application stops being accepted, if it ever does.
    pub fn credential_expiry(&self, application: &ApplicationId) -> Option<UnixSeconds> {
        self.credentials
            .credential(application)
            .and_then(ApplicationCredential::expires_at)
    }

    // -- resolution ----------------------------------------------------------------------

    /// Resolve an application from the credential reference it presented.
    ///
    /// The environment is supplied by the caller and checked, not inferred: an application
    /// registered in staging must not resolve for production traffic because the credential
    /// happened to verify.
    pub fn resolve_application(
        &self,
        credential: &CredentialReference,
        environment: Environment,
        now: UnixSeconds,
    ) -> Result<ResolutionOutcome, TenancyError> {
        let accepted = self.credentials.accepted(credential, now).ok_or_else(|| {
            match self.credentials.owner(credential) {
                Some(application) => TenancyError::NoActiveCredential {
                    application: application.clone(),
                },
                // An unbound reference names no application, so the refusal must not invent
                // one: a placeholder could collide with a real application of that name.
                None => TenancyError::CredentialReferenceUnknown {
                    reference: credential.as_str().to_owned(),
                },
            }
        })?;
        let application = accepted.application().clone();

        let record = self.applications.get(&application).ok_or_else(|| {
            TenancyError::ApplicationNotFound {
                application: application.clone(),
            }
        })?;

        if record.environment() != environment {
            return Err(TenancyError::EnvironmentMismatch {
                application,
                registered: record.environment(),
                attempted: environment,
            });
        }

        // The accepted credential carries its own environment. Checking only the record would let a
        // credential minted for one realm authenticate in another if the two ever disagreed —
        // which restore, before it revalidated this, could arrange.
        if accepted.environment() != environment {
            return Err(TenancyError::EnvironmentMismatch {
                application,
                registered: accepted.environment(),
                attempted: environment,
            });
        }

        let state = self
            .histories
            .get(&application)
            .map(LifecycleHistory::current_state)
            .ok_or_else(|| TenancyError::ApplicationNotFound {
                application: application.clone(),
            })?;

        let context = ApplicationContext {
            application: application.clone(),
            owning_tenant: record.owning_tenant().clone(),
            environment: record.environment(),
            effective_policy_version: record.effective_policy_version(),
            consequence_ceiling: record.consequence_ceiling(),
            declared_capabilities: record.declared_capabilities().clone(),
            quota_profile: record.quota_profile().clone(),
        };

        Ok(match state {
            ApplicationLifecycleState::Proposed | ApplicationLifecycleState::InReview => {
                ResolutionOutcome::NotYetServing { application }
            }
            ApplicationLifecycleState::Active => ResolutionOutcome::Resolved(context),
            ApplicationLifecycleState::Suspended => ResolutionOutcome::Suspended { application },
        })
    }

    /// Write the canonical serialized form without cloning the registry.
    pub fn write_snapshot(&self, writer: impl std::io::Write) -> serde_json::Result<()> {
        serde_json::to_writer(writer, self)
    }

    // -- committing ----------------------------------------------------------------------

    /// The checks a registry must pass before its rows are committed. [`Self::rows`] and
    /// [`Self::take_changes_with_base`] (the export and the change capture a commit writes) run
    /// them first, so no commit captures a state the loader would refuse.
    ///
    /// The singleton lower bound is enforced here, at the persistence boundary: a tenant
    /// necessarily exists for a moment before its application does, and that window is legal in
    /// memory — but the rows are the contract's durable state, so a commit is refused while any
    /// singleton tenant still awaits its one application. A pre-genesis registry may commit only
    /// while it is completely empty.
    pub fn check_committable(&self) -> Result<(), TenancyError> {
        if let Some(awaiting) = self.singleton_tenants_without_an_application().first() {
            return Err(TenancyError::SingletonTenantAwaitingApplication {
                tenant: awaiting.clone(),
            });
        }
        if self.requires_genesis() && !self.is_completely_empty() {
            return Err(TenancyError::GenesisRequired);
        }
        Ok(())
    }

    /// The cross-record checks the row loader runs. The candidate is dropped on refusal, so rows
    /// that violate an invariant never become a registry anyone can hold. The candidate is returned as a base: no touched keys.
    fn validated(mut candidate: Self) -> Result<Self, TenancyError> {
        let view = candidate.view();
        view.check_genesis_disposition()?;
        view.check_application_records()?;
        view.check_tenant_records()?;
        view.check_credential_ledger()?;
        view.check_lifecycle_histories()?;
        view.check_singleton_ownership()?;
        view.check_no_awaiting_singleton()?;
        candidate.forget_changes();
        Ok(candidate)
    }

    fn forget_changes(&mut self) {
        self.tenants.take_dirty();
        self.applications.take_dirty();
        self.histories.take_dirty();
        self.credentials.take_touched_applications();
        self.attempts.take_dirty();
        self.singleton_owner.take_dirty();
    }
}

fn cow_map<K: Ord + std::hash::Hash + Clone, V: Clone>(from: BTreeMap<K, V>) -> CowMap<K, V> {
    let mut map = CowMap::with_depth(Depth::Two);
    for (key, value) in from {
        map.insert(key, value);
    }
    map
}

/// A borrowed view over registry state — a restore or load candidate that has not yet been
/// returned, or the live registry — carrying the cross-record checks.
struct RegistryView<'a> {
    tenants: &'a CowMap<TenantId, TenantRecord>,
    applications: &'a CowMap<ApplicationId, ApplicationRecord>,
    histories: &'a CowMap<ApplicationId, LifecycleHistory>,
    credentials: &'a CredentialLedger,
    attempts: &'a CowMap<AttemptId, String>,
    singleton_owner: &'a CowMap<TenantId, ApplicationId>,
    genesis: &'a GenesisRegistryState,
}

impl RegistryView<'_> {
    /// Every collection is empty: nothing was ever registered or attempted.
    fn holds_nothing(&self) -> bool {
        self.tenants.is_empty()
            && self.applications.is_empty()
            && self.histories.is_empty()
            && self.credentials.is_empty()
            && self.attempts.is_empty()
            && self.singleton_owner.is_empty()
    }

    fn check_genesis_disposition(&self) -> Result<(), TenancyError> {
        match self.genesis {
            GenesisRegistryState::NeverAttempted if !self.holds_nothing() => {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: "non-empty registry has no durable genesis disposition".to_owned(),
                });
            }
            GenesisRegistryState::Completed(disposition) => {
                let planned_tenant = disposition.plan().tenant();
                let planned_application = disposition.plan().application();
                if self.tenants.get(planned_tenant.tenant()) != Some(planned_tenant) {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "genesis tenant {} is missing or contradicts its immutable plan",
                            planned_tenant.tenant()
                        ),
                    });
                }
                let live_origin_matches = self
                    .applications
                    .get(planned_application.application())
                    .is_some_and(|current| current.matches_genesis_origin(planned_application));
                if !live_origin_matches {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "genesis application {} is not its planned registration",
                            planned_application.application()
                        ),
                    });
                }
                if self.attempts.contains_key(disposition.attempt()) {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "genesis attempt {} is reused by the ordinary attempt ledger",
                            disposition.attempt()
                        ),
                    });
                }
                let initial = self
                    .credentials
                    .credential(planned_application.application());
                if !initial.is_some_and(|credential| {
                    credential.reference() == disposition.plan().initial_credential()
                        && credential.environment() == planned_application.environment()
                        // Renewals move the live end later; it never comes before the planned one.
                        && match (
                            credential.expires_at(),
                            disposition.plan().credential_expires_at(),
                        ) {
                            (Some(live), Some(planned)) => live >= planned,
                            (live, planned) => live == planned,
                        }
                }) {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "genesis application {} does not retain its planned initial credential",
                            planned_application.application()
                        ),
                    });
                }
            }
            GenesisRegistryState::NeverAttempted => {}
        }
        Ok(())
    }

    fn check_application_records(&self) -> Result<(), TenancyError> {
        for (id, record) in self.applications.sorted_iter() {
            // A map key that disagrees with the record it holds is the whole immutable-owner
            // invariant undone: two keys can then name one application under two tenants.
            if record.application() != id {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "application entry {id} holds a record naming {}",
                        record.application()
                    ),
                });
            }
            if !self.tenants.contains_key(record.owning_tenant()) {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "application {id} names owning tenant {} which the snapshot does not hold",
                        record.owning_tenant()
                    ),
                });
            }
            match self.histories.get(id) {
                None => {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!("application {id} has no lifecycle history"),
                    });
                }
                Some(history) => {
                    if history.application() != id {
                        return Err(TenancyError::RestoreRevalidationFailed {
                            detail: format!(
                                "history entry {id} belongs to {}",
                                history.application()
                            ),
                        });
                    }
                    // One authoritative lifecycle value. A record claiming Active while its
                    // history says Proposed is a state no sequence of operations produces.
                    if history.current_state() != record.lifecycle_state() {
                        return Err(TenancyError::RestoreRevalidationFailed {
                            detail: format!(
                                "application {id} records state {} but its history is at {}",
                                record.lifecycle_state(),
                                history.current_state()
                            ),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    fn check_tenant_records(&self) -> Result<(), TenancyError> {
        for (tenant_id, record) in self.tenants.sorted_iter() {
            if record.tenant() != tenant_id {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "tenant entry {tenant_id} holds a record naming {}",
                        record.tenant()
                    ),
                });
            }
        }
        Ok(())
    }

    // Every credential belongs to an application the snapshot holds, in that application's
    // own environment.
    fn check_credential_ledger(&self) -> Result<(), TenancyError> {
        for credential in self.credentials.sorted_iter() {
            let application = credential.application();
            let Some(record) = self.applications.get(application) else {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "the credential ledger names unknown application {application}"
                    ),
                });
            };
            if credential.environment() != record.environment() {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "the credential of {application} is bound to {} but the application is \
                         registered in {}",
                        credential.environment(),
                        record.environment()
                    ),
                });
            }
        }
        // And every application has the credential the registry bound for it.
        for (id, _) in self.applications.sorted_iter() {
            if self.credentials.credential(id).is_none() {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!("application {id} holds no credential"),
                });
            }
        }
        Ok(())
    }

    fn check_lifecycle_histories(&self) -> Result<(), TenancyError> {
        for (id, _) in self.histories.sorted_iter() {
            if !self.applications.contains_key(id) {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!("lifecycle history {id} belongs to no application"),
                });
            }
        }
        Ok(())
    }

    fn check_singleton_ownership(&self) -> Result<(), TenancyError> {
        // A singleton tenant owning two applications is unreachable through `register_application`,
        // so a snapshot containing one was either hand-built or produced by a different version.
        // Order-insensitive: only how many applications a tenant owns, and the sole one when it
        // owns exactly one, are read below.
        let mut owned: BTreeMap<TenantId, Vec<ApplicationId>> = BTreeMap::new();
        for (id, record) in self.applications.unordered_iter() {
            owned
                .entry(record.owning_tenant().clone())
                .or_default()
                .push(id.clone());
        }
        for (tenant_id, record) in self.tenants.sorted_iter() {
            if record.kind() != TenantKind::SystemCreatedSingleton {
                continue;
            }
            let held = owned.get(tenant_id).map(Vec::as_slice).unwrap_or_default();
            if held.len() > 1 {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "system-created singleton tenant {tenant_id} owns {} applications",
                        held.len()
                    ),
                });
            }
            match (held.first(), self.singleton_owner.get(tenant_id)) {
                (Some(actual), Some(recorded)) if actual == recorded => {}
                (None, None) => {}
                _ => {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "singleton ownership for tenant {tenant_id} disagrees with the \
                             applications it owns"
                        ),
                    });
                }
            }
        }

        for (tenant_id, _) in self.singleton_owner.sorted_iter() {
            match self.tenants.get(tenant_id) {
                Some(record) if record.kind() == TenantKind::SystemCreatedSingleton => {}
                _ => {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "singleton ownership recorded for tenant {tenant_id}, which is not a \
                             system-created singleton"
                        ),
                    });
                }
            }
        }
        Ok(())
    }

    fn check_no_awaiting_singleton(&self) -> Result<(), TenancyError> {
        if let Some(awaiting) = singleton_tenants_awaiting(self.tenants, self.singleton_owner)
            .into_iter()
            .next()
        {
            return Err(TenancyError::RestoreRevalidationFailed {
                detail: format!(
                    "the registry cannot be restored while system-created singleton tenant \
                     {awaiting} holds no application"
                ),
            });
        }
        Ok(())
    }
}

impl ApplicationRegistry {
    // -- internals -----------------------------------------------------------------------

    /// Has this attempt been seen? `Ok(Some(_))` is an idempotent replay of the same content.
    fn replay(&self, attempt: &AttemptId, digest: &str) -> Result<Option<()>, TenancyError> {
        if self
            .genesis
            .disposition()
            .is_some_and(|disposition| disposition.attempt() == attempt)
        {
            return Err(TenancyError::AttemptConflict {
                attempt: attempt.as_str().to_owned(),
                detail: "the coordinate is permanently reserved by genesis".to_owned(),
            });
        }
        match self.attempts.get(attempt) {
            None => Ok(None),
            Some(recorded) if recorded == digest => Ok(Some(())),
            Some(_) => Err(TenancyError::AttemptDigestMismatch {
                attempt: attempt.as_str().to_owned(),
            }),
        }
    }

    fn is_completely_empty(&self) -> bool {
        self.view().holds_nothing()
    }

    fn view(&self) -> RegistryView<'_> {
        RegistryView {
            tenants: &self.tenants,
            applications: &self.applications,
            histories: &self.histories,
            credentials: &self.credentials,
            attempts: &self.attempts,
            singleton_owner: &self.singleton_owner,
            genesis: &self.genesis,
        }
    }
}

#[path = "registry_validation.rs"]
mod validation;
use validation::*;

#[path = "registry_rows.rs"]
mod rows;
pub use rows::{
    APPLICATION_ROWS, ATTEMPT_ROWS, CREDENTIAL_ROWS, LIFECYCLE_ROWS, LIFECYCLE_TRANSITION_ROWS,
    META_ROWS, RegistryLoader, SINGLETON_ROWS, TENANT_ROWS,
};

#[cfg(test)]
mod tests;
