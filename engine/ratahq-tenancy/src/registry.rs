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
//!   including suspension, decommission and tombstone. Registering a known application under a
//!   different tenant refuses; it never mutates.
//! - **A tombstoned identifier is never reassigned.** The tombstone outlives the record.
//! - **A system-created singleton tenant owns exactly one application — over its whole
//!   lifetime.** The upper bound is enforced at registration and outlives tombstones: the
//!   registry remembers that the tenant held its application, and refuses a second one forever,
//!   not only while the first lives. The lower bound is enforced at the persistence boundary:
//!   between tenant creation and application registration the tenant necessarily lacks its
//!   application, and that transient state is legal in memory — but `seal` refuses to produce
//!   a snapshot while any singleton tenant still awaits its application, so such a state is
//!   never persisted.
//! - **A successor inherits nothing.** Not credentials, not attempt coordinates. The
//!   predecessor link is provenance and confers no authority.
//! - **Reactivation mints a real credential epoch.** `ratahq-lifecycle` can only take the
//!   caller's word that a new epoch exists; the registry holds the ledger, so here the epoch is
//!   minted as part of the transition, named on the lifecycle signal, and re-checked on restore.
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
//! - **No store, no revision race, no concurrency.** Sealing serialises one process's memory;
//!   the owning service persists it and fences revisions. The contract's strong-consistency
//!   promise is a property of that store.
//! - **No quota enforcement.** Ceilings are recorded and readable; nothing meters against them.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_state::{CowMap, CowSet, Depth};

use crate::{
    credential::{CredentialLedger, MintRequest, RotationWindow},
    domain::{
        ApplicationId, ApplicationLifecycleState, AttemptId, ConsequenceClass, CredentialEpoch,
        CredentialEpochState, CredentialReference, Environment, IntegrationCapabilityId,
        PolicyVersion, QuotaClass, RegistryRole, TenantId, TenantKind, UnixSeconds,
    },
    error::TenancyError,
    genesis::{
        GenesisDisposition, GenesisOwnerReceipt, GenesisRegistryRequest, GenesisRegistryState,
    },
    lifecycle::{
        CredentialEpochSignal, LifecycleHistory, LifecycleTransition, RecordedApprovals,
        is_reactivation,
    },
    record::{ApplicationRecord, QuotaProfile, TenantRecord},
    snapshot::{
        RegistrySnapshotDocument, RegistrySnapshotSigner, RegistrySnapshotVerifyingKey,
        SealedRegistrySnapshot, decode_document,
    },
};

/// The most tenants one registry holds.
pub const MAX_TENANTS: usize = 10_000;
/// The most application identifiers one registry ever holds: live applications and tombstones
/// together. It is the registry's one application capacity.
///
/// A tombstoned identifier keeps its reservation and its credential history for the registry's
/// whole lifetime — its credential references are never reusable, and a successor's
/// inheritance check reads them — so this bounds registrations over the registry's lifetime,
/// not only the live count. Each registration records exactly one replay attempt and each
/// identifier exactly one credential-ledger entry, so neither can outgrow it.
pub const MAX_APPLICATION_IDENTIFIERS: usize = 4_096;

/// What resolving a credential reference found: one outcome per lifecycle state family.
///
/// Every non-serving state is an *answer*, not a failure: the application exists and the
/// registry knows its state. They are separate variants rather than one error because a
/// caller must be able to tell "not yet", "narrowed", "stopped", "retiring" and "gone" apart
/// without parsing a string.
///
/// The contract's `Denied`, `Conflict`, `Unavailable` and `Invalid` outcomes are refusals and
/// arrive as [`TenancyError`] instead.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResolutionOutcome {
    /// Active, serving ordinary traffic.
    Resolved(ApplicationContext),
    /// Serving, but narrowed. The context is returned so a caller can honour the narrowing.
    Restricted(ApplicationContext),
    /// Registered, proposed or under review, and not yet serving.
    NotYetServing { application: ApplicationId },
    /// Not serving. No context: a suspended application's configuration is not a thing to act on.
    Suspended { application: ApplicationId },
    /// Decommissioning: authority frozen on the way to a tombstone. Never serves again.
    Retiring { application: ApplicationId },
    /// Not serving and never will again under this identifier.
    Tombstoned { application: ApplicationId },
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
    credential_epoch: CredentialEpoch,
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

    /// The credential epoch that authenticated this resolution.
    pub fn credential_epoch(&self) -> CredentialEpoch {
        self.credential_epoch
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
    /// Supplied only when the transition reactivates a suspended application. The registry mints
    /// the epoch itself; this names the custody reference it should bind.
    pub reactivation_credential: Option<CredentialReference>,
    pub reactivation_rotation_window: Option<RotationWindow>,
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
    /// Identifiers permanently reserved. Never removed, never reassigned.
    tombstones: CowSet<ApplicationId>,
    /// Attempt coordinate to content digest, for idempotent replay.
    attempts: CowMap<AttemptId, String>,
    /// The tenant each tombstoned application belonged to. Tombstoning deletes the record, and
    /// the succession checks still need its owning tenant.
    tombstoned_tenant: CowMap<ApplicationId, TenantId>,
    /// Which application a system-created singleton tenant owns.
    singleton_owner: CowMap<TenantId, ApplicationId>,
    /// Which application a system-created singleton tenant has EVER owned.
    ///
    /// Tombstoning clears [`Self::singleton_owner`] — it must, the record is gone — but this
    /// record survives it: the tenant's one application is spent forever, and registration
    /// refuses a second for the tenant's whole lifetime. Without it, tombstone-then-reregister
    /// would install two applications over one singleton tenant's lifetime.
    singleton_ever_owned: CowMap<TenantId, ApplicationId>,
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
            tombstones: CowSet::with_depth(Depth::Two),
            attempts: CowMap::with_depth(Depth::Two),
            tombstoned_tenant: CowMap::with_depth(Depth::Two),
            singleton_owner: CowMap::with_depth(Depth::Two),
            singleton_ever_owned: CowMap::with_depth(Depth::Two),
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

    /// Whether this identifier is permanently reserved by a tombstone.
    pub fn is_reserved(&self, application: &ApplicationId) -> bool {
        self.tombstones.contains(application)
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

        // Mint into a detached ledger. Even an expiry refusal therefore leaves the aggregate
        // byte-for-byte unchanged; only the fully validated ledger is installed below.
        let mut credentials = self.credentials.clone();
        credentials.mint(MintRequest {
            application: plan.application().application().clone(),
            environment: plan.application().environment(),
            reference: plan.initial_credential().clone(),
            created_at: now,
            expires_at: plan.credential_expires_at(),
            rotation_window: None,
        })?;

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
    /// its application does — so that window remains real, but only in memory: [`Self::seal`]
    /// refuses to produce a snapshot while this list is non-empty, so a state lacking the
    /// application is never persisted. A tenant whose application was tombstoned is NOT
    /// waiting: it held its one application, and the lifetime upper bound in
    /// [`Self::register_application`] refuses it a second.
    pub fn singleton_tenants_without_an_application(&self) -> Vec<TenantId> {
        singleton_tenants_awaiting(
            &self.tenants,
            &self.singleton_owner,
            &self.singleton_ever_owned,
        )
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
            if registry.tenants.len() >= MAX_TENANTS {
                return Err(TenancyError::RegistryCapacityExhausted {
                    what: "tenants",
                    limit: MAX_TENANTS,
                });
            }
            registry.tenants.insert(record.tenant().clone(), record);
            Ok(())
        })
    }

    // -- registration --------------------------------------------------------------------

    /// Register one application under its one owning tenant.
    ///
    /// Refusal order matters and is fixed: reserved identifier, then attempt replay, then
    /// ownership immutability, then existence, then tenant existence, then singleton
    /// cardinality — current ownership, then the lifetime record — then capacity. Ownership is
    /// checked before "already exists" so that an attempt to move an application reports *why*
    /// it was refused rather than the less specific fact that the identifier is taken.
    pub fn register_application(
        &mut self,
        request: RegisterApplication,
    ) -> Result<ApplicationId, TenancyError> {
        self.command(|registry| registry.register_application_inner(request, false))
    }

    /// `allow_predecessor` is true only for [`Self::register_successor`], which has already
    /// validated the link. Ordinary registration must never carry one.
    fn register_application_inner(
        &mut self,
        request: RegisterApplication,
        allow_predecessor: bool,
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

        if self.tombstones.contains(&application) {
            return Err(TenancyError::IdentifierReserved { application });
        }

        // Only `register_successor` may set a predecessor. Accepting one here would let a
        // caller claim provenance while skipping every succession check.
        if !allow_predecessor && record.predecessor().is_some() {
            return Err(TenancyError::RecordMalformed {
                field: "predecessor",
                reason: "a provenance link is set by register_successor, not by registration"
                    .to_owned(),
            });
        }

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

        // The lifetime upper bound. Tombstoning clears the current-ownership entry — it must,
        // the record is gone — so checking current ownership alone would let a second
        // application be registered once the first is tombstoned. The registry remembers the
        // tenancy happened, and refuses a second application for the tenant's whole lifetime.
        if tenant.kind() == TenantKind::SystemCreatedSingleton
            && let Some(held) = self.singleton_ever_owned.get(tenant.tenant())
        {
            return Err(TenancyError::SingletonTenantAlreadyHeldItsApplication {
                tenant: tenant.tenant().clone(),
                held: held.clone(),
            });
        }

        // The one capacity, proved before installation. Attempts and ledger entries are one
        // per identifier, so this also proves their room.
        if self.applications.len() + self.tombstones.len() >= MAX_APPLICATION_IDENTIFIERS {
            return Err(TenancyError::RegistryCapacityExhausted {
                what: "application identifiers",
                limit: MAX_APPLICATION_IDENTIFIERS,
            });
        }

        // The credential is minted before the record is installed: a mint refusal (a reference
        // already bound to another application or environment) must leave no half-registered
        // application behind.
        self.credentials.mint(MintRequest {
            application: application.clone(),
            environment: record.environment(),
            reference: credential,
            created_at: now,
            expires_at: credential_expires_at,
            rotation_window: None,
        })?;

        let is_singleton = tenant.kind() == TenantKind::SystemCreatedSingleton;
        let owning_tenant = record.owning_tenant().clone();

        self.histories.insert(
            application.clone(),
            LifecycleHistory::new(application.clone()),
        );
        self.applications.insert(application.clone(), record);
        if is_singleton {
            self.singleton_owner
                .insert(owning_tenant.clone(), application.clone());
            // The lifetime record outlives the tombstone and is never cleared.
            self.singleton_ever_owned
                .insert(owning_tenant, application.clone());
        }
        self.attempts.insert(attempt, digest);

        Ok(application)
    }

    // -- transitions ---------------------------------------------------------------------

    /// Drive one lifecycle transition.
    ///
    /// Reactivation is the interesting case. The lifecycle machine requires a signal that a new
    /// credential epoch exists, but it holds no ledger and can only believe the caller. Here the
    /// registry mints the epoch itself and passes the signal only once the mint has succeeded,
    /// so the signal reports something that happened rather than something asserted.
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
            reactivation_credential,
            reactivation_rotation_window,
        } = request;

        let from = self
            .histories
            .get(&application)
            .map(LifecycleHistory::current_state)
            .ok_or_else(|| TenancyError::ApplicationNotFound {
                application: application.clone(),
            })?;

        let reactivating = is_reactivation(from, to);

        // Every refusal gate runs before the first mutation. Minting a credential and *then*
        // discovering the transition is refused leaves the credential installed: it is not
        // usable while the application stays suspended, but a later legitimate reactivation
        // rotates it out through a window in which it authenticates. A refused command must
        // not be able to plant one.
        let candidate = LifecycleTransition {
            application: application.clone(),
            from,
            to,
            reason: reason.clone(),
            actor_role,
            approvals: approvals.clone(),
            credential_epoch: if reactivating {
                // Preflight only needs the variant; the recorded transition names the minted
                // epoch after the ledger returns it.
                CredentialEpochSignal::NewEpochMinted(CredentialEpoch(1))
            } else {
                CredentialEpochSignal::NoNewEpoch
            },
            effective_at: now,
        };
        self.histories
            .get(&application)
            .ok_or_else(|| TenancyError::ApplicationNotFound {
                application: application.clone(),
            })?
            .check(&candidate)?;

        let credential_epoch = if reactivating {
            let reference = reactivation_credential.ok_or(
                TenancyError::ReactivationRequiresNewCredentialEpoch {
                    application: application.clone(),
                },
            )?;
            let environment = self
                .applications
                .get(&application)
                .ok_or_else(|| TenancyError::ApplicationNotFound {
                    application: application.clone(),
                })?
                .environment();
            let minted = self.credentials.mint(MintRequest {
                application: application.clone(),
                environment,
                reference,
                created_at: now,
                expires_at: None,
                rotation_window: reactivation_rotation_window,
            })?;
            CredentialEpochSignal::NewEpochMinted(minted)
        } else {
            CredentialEpochSignal::NoNewEpoch
        };

        let transition = LifecycleTransition {
            application: application.clone(),
            from,
            to,
            reason,
            actor_role,
            approvals,
            credential_epoch,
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

        // Suspension revokes the application's live credential. The contract requires it, and
        // without it "suspended" would only stop the lifecycle state machine while the
        // application's credential kept authenticating. Revocation is final, so reactivation
        // must mint a fresh epoch rather than rotate this one — which is what makes the
        // reactivation mint above real work rather than a formality.
        if to == ApplicationLifecycleState::Suspended
            && let Some(active) = self.credentials.active_epoch(&application)
        {
            let epoch = active.epoch();
            self.credentials.revoke(&application, epoch)?;
        }

        if to == ApplicationLifecycleState::Tombstoned {
            // The record's configuration and secrets go; the identifier's reservation stays. A
            // tombstone moves an identifier, it adds none, so it needs no capacity.
            if let Some(record) = self.applications.remove(&application) {
                self.tombstoned_tenant
                    .insert(application.clone(), record.owning_tenant().clone());
            }
            self.tombstones.insert(application.clone());
            // A singleton tenant's ownership entry must go with its application, or the
            // registry seals a snapshot recording an owner for an application it no longer
            // holds — which its own restore refuses to load.
            self.singleton_owner
                .retain(|_, owned| owned != &application);
        }

        Ok(())
    }

    // -- succession ----------------------------------------------------------------------

    /// Register a successor application under a new tenant.
    ///
    /// A tenant change never mutates `ApplicationId -> TenantId`. It decommissions the old
    /// application and registers a new identifier, which inherits nothing: not credentials, not
    /// attempt coordinates. The predecessor link is provenance, and provenance grants nothing.
    pub fn register_successor(
        &mut self,
        predecessor: ApplicationId,
        request: RegisterApplication,
    ) -> Result<ApplicationId, TenancyError> {
        self.command(|registry| registry.apply_successor(predecessor, request))
    }

    fn apply_successor(
        &mut self,
        predecessor: ApplicationId,
        request: RegisterApplication,
    ) -> Result<ApplicationId, TenancyError> {
        let predecessor_state = self
            .histories
            .get(&predecessor)
            .map(LifecycleHistory::current_state)
            .ok_or_else(|| TenancyError::PredecessorNotFound {
                application: predecessor.clone(),
            })?;

        if request.record.predecessor() != Some(&predecessor) {
            return Err(TenancyError::SuccessorMustNotReusePredecessorMaterial {
                predecessor,
                what: "provenance link, which must name the predecessor exactly",
            });
        }

        // The predecessor's own credential references, taken from the ledger rather than from
        // the record: a tombstoned predecessor has no record left.
        let inherited: BTreeSet<CredentialReference> = self
            .credentials
            .epochs(&predecessor)
            .map(|epoch| epoch.reference().clone())
            .collect();

        if inherited.contains(&request.credential) {
            return Err(TenancyError::SuccessorMustNotReusePredecessorMaterial {
                predecessor,
                what: "credential reference",
            });
        }

        // Not only the credential actually being registered: the successor record must not
        // even *list* one of the predecessor's references.
        if request
            .record
            .credential_references()
            .iter()
            .any(|reference| inherited.contains(reference))
        {
            return Err(TenancyError::SuccessorMustNotReusePredecessorMaterial {
                predecessor,
                what: "credential reference in its declared set",
            });
        }

        let predecessor_tenant = self
            .applications
            .get(&predecessor)
            .map(|record| record.owning_tenant().clone())
            .or_else(|| self.tombstoned_tenant.get(&predecessor).cloned());
        // Retirement, non-self identifier, and different-tenant are the publication
        // checks restore reuses. Credential and provenance-link shape stay here because
        // they read the registration request, which a snapshot does not carry.
        check_successor_cross_record(
            &predecessor,
            Some(predecessor_state),
            predecessor_tenant.as_ref(),
            &request.record,
        )?;

        self.register_application_inner(request, true)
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
        let accepted = self
            .credentials
            .accepted_epoch(credential, now)
            .ok_or_else(|| match self.credentials.binding(credential) {
                Some(binding) => TenancyError::NoActiveCredential {
                    application: binding.application().clone(),
                },
                // An unbound reference names no application, so the refusal must not invent
                // one: a placeholder could collide with a real application of that name.
                None => TenancyError::CredentialReferenceUnknown {
                    reference: credential.as_str().to_owned(),
                },
            })?;
        let application = accepted.application().clone();
        let epoch = accepted.epoch();

        if self.tombstones.contains(&application) {
            return Ok(ResolutionOutcome::Tombstoned { application });
        }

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

        // The accepted epoch carries its own environment. Checking only the record would let a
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
            credential_epoch: epoch,
        };

        Ok(match state {
            ApplicationLifecycleState::Proposed | ApplicationLifecycleState::InReview => {
                ResolutionOutcome::NotYetServing { application }
            }
            ApplicationLifecycleState::Active => ResolutionOutcome::Resolved(context),
            ApplicationLifecycleState::Restricted => ResolutionOutcome::Restricted(context),
            ApplicationLifecycleState::Suspended => ResolutionOutcome::Suspended { application },
            ApplicationLifecycleState::Decommissioning => {
                ResolutionOutcome::Retiring { application }
            }
            ApplicationLifecycleState::Tombstoned => ResolutionOutcome::Tombstoned { application },
        })
    }

    /// Write the canonical snapshot without cloning the registry or signing it.
    pub fn write_snapshot(&self, writer: impl std::io::Write) -> serde_json::Result<()> {
        serde_json::to_writer(writer, self)
    }

    // -- sealing -------------------------------------------------------------------------

    /// Seal the whole registry under a custody-held key.
    ///
    /// The singleton lower bound is enforced here, at the persistence boundary: a tenant
    /// necessarily exists for a moment before its application does, and that window is legal in
    /// memory — but a snapshot is the contract's durable state, so sealing refuses while any
    /// singleton tenant still awaits its one application.
    pub fn seal(
        &self,
        signer: &RegistrySnapshotSigner,
    ) -> Result<SealedRegistrySnapshot, TenancyError> {
        if let Some(awaiting) = self.singleton_tenants_without_an_application().first() {
            return Err(TenancyError::SingletonTenantAwaitingApplication {
                tenant: awaiting.clone(),
            });
        }
        if self.requires_genesis() && !self.is_completely_empty() {
            return Err(TenancyError::GenesisRequired);
        }
        self.view().check_reactivation_chronology()?;
        let bytes =
            serde_json::to_vec(self).map_err(|error| TenancyError::RecordSerialization {
                reason: error.to_string(),
            })?;
        let signature_hex = signer.sign_snapshot(&bytes);
        Ok(SealedRegistrySnapshot {
            snapshot: bytes,
            signature_hex,
        })
    }

    /// Rehydrate a registry from a sealed snapshot.
    ///
    /// Three gates, in this order, and none of them is skippable:
    ///
    /// 1. the domain-separated signature verifies under the configured key;
    /// 2. every record revalidates as it decodes — each nested `TryFrom` runs, so a history
    ///    whose transitions do not chain, or a ledger with two active epochs, refuses here;
    /// 3. the cross-record invariants below, which no single record can see.
    ///
    /// A correctly signed but internally inconsistent snapshot is the real threat: whoever holds
    /// the signing key could otherwise install a registry that no sequence of operations could
    /// have produced. Step 3 exists for exactly that.
    pub fn restore_sealed(
        sealed: &SealedRegistrySnapshot,
        verifying_key: &RegistrySnapshotVerifyingKey,
    ) -> Result<Self, TenancyError> {
        if sealed.signature_hex.is_empty() {
            return Err(TenancyError::SnapshotSignatureInvalid {
                detail: "signature is missing".to_owned(),
            });
        }
        verifying_key.verify_snapshot(&sealed.snapshot, &sealed.signature_hex)?;

        let document = decode_document(&sealed.snapshot)?;
        let RegistrySnapshotDocument {
            tenants,
            applications,
            histories,
            credentials,
            tombstones,
            attempts,
            singleton_owner,
            singleton_ever_owned,
            tombstoned_tenant,
            genesis,
        } = document;

        // The declared bounds size the legacy sealed blob; the row path has none.
        if tenants.len() > MAX_TENANTS
            || applications.len() + tombstones.len() > MAX_APPLICATION_IDENTIFIERS
            || attempts.len() > MAX_APPLICATION_IDENTIFIERS
        {
            return Err(TenancyError::RestoreRevalidationFailed {
                detail: "a collection in the snapshot exceeds the registry's declared bounds"
                    .to_owned(),
            });
        }

        Self::validated(Self {
            tenants: cow_map(tenants),
            applications: cow_map(applications),
            histories: cow_map(histories),
            credentials,
            tombstones: cow_set(tombstones),
            attempts: cow_map(attempts),
            singleton_owner: cow_map(singleton_owner),
            singleton_ever_owned: cow_map(singleton_ever_owned),
            tombstoned_tenant: cow_map(tombstoned_tenant),
            genesis,
        })
    }

    /// The cross-record checks shared by the sealed-snapshot restore and the row loader. The
    /// candidate is dropped on refusal, so bytes or rows that violate an invariant never become
    /// a registry anyone can hold. The candidate is returned as a base: no touched keys.
    fn validated(mut candidate: Self) -> Result<Self, TenancyError> {
        let view = candidate.view();
        view.check_genesis_disposition()?;
        view.check_application_records()?;
        view.check_tenant_records()?;
        view.check_credential_ledger()?;
        view.check_lifecycle_histories()?;
        view.check_tombstones()?;
        view.check_singleton_ownership()?;
        view.check_singleton_lifetime()?;
        view.check_live_credentials_and_provenance()?;
        view.check_no_awaiting_singleton()?;
        view.check_reactivation_chronology()?;
        candidate.forget_changes();
        Ok(candidate)
    }

    fn forget_changes(&mut self) {
        self.tenants.take_dirty();
        self.applications.take_dirty();
        self.histories.take_dirty();
        self.credentials.forget_changes();
        self.tombstones.take_dirty();
        self.attempts.take_dirty();
        self.tombstoned_tenant.take_dirty();
        self.singleton_owner.take_dirty();
        self.singleton_ever_owned.take_dirty();
    }
}

fn cow_map<K: Ord + std::hash::Hash + Clone, V: Clone>(from: BTreeMap<K, V>) -> CowMap<K, V> {
    let mut map = CowMap::with_depth(Depth::Two);
    for (key, value) in from {
        map.insert(key, value);
    }
    map
}

fn cow_set<K: Ord + std::hash::Hash + Clone>(from: BTreeSet<K>) -> CowSet<K> {
    let mut set = CowSet::with_depth(Depth::Two);
    for key in from {
        set.insert(key);
    }
    set
}

/// A borrowed view over registry state — a restore or load candidate that has not yet been
/// returned, or the live registry — carrying the cross-record checks.
struct RegistryView<'a> {
    tenants: &'a CowMap<TenantId, TenantRecord>,
    applications: &'a CowMap<ApplicationId, ApplicationRecord>,
    histories: &'a CowMap<ApplicationId, LifecycleHistory>,
    credentials: &'a CredentialLedger,
    tombstones: &'a CowSet<ApplicationId>,
    attempts: &'a CowMap<AttemptId, String>,
    singleton_owner: &'a CowMap<TenantId, ApplicationId>,
    singleton_ever_owned: &'a CowMap<TenantId, ApplicationId>,
    tombstoned_tenant: &'a CowMap<ApplicationId, TenantId>,
    genesis: &'a GenesisRegistryState,
}

impl RegistryView<'_> {
    /// Every collection is empty: nothing was ever registered or attempted.
    fn holds_nothing(&self) -> bool {
        self.tenants.is_empty()
            && self.applications.is_empty()
            && self.histories.is_empty()
            && self.credentials.application_count() == 0
            && self.tombstones.is_empty()
            && self.attempts.is_empty()
            && self.tombstoned_tenant.is_empty()
            && self.singleton_owner.is_empty()
            && self.singleton_ever_owned.is_empty()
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
                let terminal_origin_matches =
                    self.tombstones.contains(planned_application.application())
                        && self
                            .tombstoned_tenant
                            .get(planned_application.application())
                            == Some(planned_tenant.tenant());
                if !live_origin_matches && !terminal_origin_matches {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "genesis application {} is neither its planned live registration nor its terminal tombstone",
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
                let initial_epoch = self
                    .credentials
                    .epoch(planned_application.application(), CredentialEpoch(1));
                if !initial_epoch.is_some_and(|epoch| {
                    epoch.reference() == disposition.plan().initial_credential()
                        && epoch.environment() == planned_application.environment()
                        && epoch.expires_at() == disposition.plan().credential_expires_at()
                }) {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "genesis application {} does not retain its exact planned initial credential epoch",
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
            if self.tombstones.contains(id) {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "application {id} is both live and tombstoned; an identifier is one or \
                         the other"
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
        for application in self.credentials.applications() {
            match self.applications.get(application) {
                None if self.tombstones.contains(application) => {}
                None => {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "credential ledger holds epochs for unknown application {application}"
                        ),
                    });
                }
                Some(record) => {
                    for epoch in self.credentials.epochs(application) {
                        if epoch.environment() != record.environment() {
                            return Err(TenancyError::RestoreRevalidationFailed {
                                detail: format!(
                                    "credential epoch {} of {application} is bound to {} but the \
                                     application is registered in {}",
                                    epoch.epoch(),
                                    epoch.environment(),
                                    record.environment()
                                ),
                            });
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn check_lifecycle_histories(&self) -> Result<(), TenancyError> {
        for (id, history) in self.histories.sorted_iter() {
            if !self.applications.contains_key(id) && !self.tombstones.contains(id) {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "lifecycle history {id} belongs to no live or tombstoned application"
                    ),
                });
            }
            // Checked for every history, not only live ones: a tombstoned entry whose history
            // names a different application, or is not actually at tombstoned, is a state no
            // sequence of operations produces.
            if history.application() != id {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!("history entry {id} belongs to {}", history.application()),
                });
            }
            if self.tombstones.contains(id)
                && history.current_state() != ApplicationLifecycleState::Tombstoned
            {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "application {id} is tombstoned but its history is at {}",
                        history.current_state()
                    ),
                });
            }
        }
        Ok(())
    }

    // Every tombstone must carry its history and its former tenant, or the succession
    // checks that read them silently stop applying after a restore.
    fn check_tombstones(&self) -> Result<(), TenancyError> {
        for id in self.tombstones.sorted_iter() {
            if !self.histories.contains_key(id) {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!("tombstoned application {id} has no lifecycle history"),
                });
            }
            match self.tombstoned_tenant.get(id) {
                None => {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!("tombstoned application {id} records no former tenant"),
                    });
                }
                // The value, not merely the key. A forged former owner naming a tenant the
                // snapshot does not hold would restore and then defeat the same-tenant
                // successor check, which reads exactly this map.
                Some(tenant) if !self.tenants.contains_key(tenant) => {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "tombstoned application {id} records former tenant {tenant}, which \
                             the snapshot does not hold"
                        ),
                    });
                }
                Some(tenant) => {
                    // A singleton tenant's one application is spent forever; the lifetime
                    // record is what keeps that fact past the tombstone. A tombstoned
                    // application of a singleton tenant that the record does not name is a
                    // state no sequence of operations produces.
                    if self
                        .tenants
                        .get(tenant)
                        .is_some_and(|record| record.kind() == TenantKind::SystemCreatedSingleton)
                        && self.singleton_ever_owned.get(tenant) != Some(id)
                    {
                        return Err(TenancyError::RestoreRevalidationFailed {
                            detail: format!(
                                "tombstoned application {id} belonged to singleton tenant \
                                 {tenant}, but the singleton lifetime record does not name it"
                            ),
                        });
                    }
                }
            }
        }
        // Tombstoning writes both together, and one authority row holds both.
        for (id, _) in self.tombstoned_tenant.sorted_iter() {
            if !self.tombstones.contains(id) {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!("application {id} records a former tenant but no tombstone"),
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

    // The singleton lifetime record. A tenant's one application is spent forever, so a
    // snapshot claiming the tenant held one application while it owns a different one
    // describes two applications over one lifetime — unreachable through registration,
    // because registration refuses a second application for a tenant that ever held one.
    fn check_singleton_lifetime(&self) -> Result<(), TenancyError> {
        for (tenant_id, ever_held) in self.singleton_ever_owned.sorted_iter() {
            match self.tenants.get(tenant_id) {
                Some(record) if record.kind() == TenantKind::SystemCreatedSingleton => {}
                _ => {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "singleton lifetime record names tenant {tenant_id}, which is not a \
                             system-created singleton the snapshot holds"
                        ),
                    });
                }
            }
            match self.singleton_owner.get(tenant_id) {
                Some(live) if live != ever_held => {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "singleton tenant {tenant_id} records having held {ever_held} but \
                             owns {live}: two applications over one lifetime"
                        ),
                    });
                }
                Some(_) => {}
                None => {
                    // The tenant's one application is gone, so it must be the tombstone the
                    // snapshot carries under exactly this tenant — not merely absent.
                    let retired = self.tombstones.contains(ever_held)
                        && self.tombstoned_tenant.get(ever_held) == Some(tenant_id);
                    if !retired {
                        return Err(TenancyError::RestoreRevalidationFailed {
                            detail: format!(
                                "singleton tenant {tenant_id} records having held {ever_held}, \
                                 which the snapshot neither owns alive nor holds tombstoned \
                                 under it"
                            ),
                        });
                    }
                }
            }
        }

        for (tenant_id, application_id) in self.singleton_owner.sorted_iter() {
            if self.singleton_ever_owned.get(tenant_id) != Some(application_id) {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "singleton tenant {tenant_id} owns {application_id} but its lifetime \
                         record names a different application"
                    ),
                });
            }
        }
        Ok(())
    }

    fn check_live_credentials_and_provenance(&self) -> Result<(), TenancyError> {
        // Every live application must have the credential the registry minted for it. An empty
        // ledger beside a live record is not reachable through registration.
        for (id, record) in self.applications.sorted_iter() {
            if self.credentials.epochs(id).next().is_none() {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!("application {id} holds no credential epoch"),
                });
            }
            // A serving application with every epoch revoked is not reachable either: only
            // suspension revokes, and suspension is not a serving state.
            if record.lifecycle_state().serves_ordinary_traffic()
                && self.credentials.active_epoch(id).is_none()
            {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "application {id} is {} but holds no active credential epoch",
                        record.lifecycle_state()
                    ),
                });
            }
            // A provenance link is set only by `register_successor`, which requires a retired,
            // non-self, different-tenant predecessor. Restore must not install one no such call
            // ever validated.
            if let Some(predecessor) = record.predecessor() {
                let predecessor_state = if self.tombstones.contains(predecessor) {
                    Some(ApplicationLifecycleState::Tombstoned)
                } else {
                    self.applications
                        .get(predecessor)
                        .map(ApplicationRecord::lifecycle_state)
                        .or_else(|| {
                            self.histories
                                .get(predecessor)
                                .map(LifecycleHistory::current_state)
                        })
                };
                let predecessor_tenant = self
                    .applications
                    .get(predecessor)
                    .map(ApplicationRecord::owning_tenant)
                    .or_else(|| self.tombstoned_tenant.get(predecessor));
                check_successor_cross_record(
                    predecessor,
                    predecessor_state,
                    predecessor_tenant,
                    record,
                )
                .map_err(|error| TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "application {id} successor provenance is unrestorable: {error}"
                    ),
                })?;
            }
        }
        Ok(())
    }

    fn check_no_awaiting_singleton(&self) -> Result<(), TenancyError> {
        if let Some(awaiting) = singleton_tenants_awaiting(
            self.tenants,
            self.singleton_owner,
            self.singleton_ever_owned,
        )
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

    fn check_reactivation_chronology(&self) -> Result<(), TenancyError> {
        for (_, history) in self.histories.sorted_iter() {
            check_reactivation_epoch_chronology(history, self.credentials)?;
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
            tombstones: &self.tombstones,
            attempts: &self.attempts,
            singleton_owner: &self.singleton_owner,
            singleton_ever_owned: &self.singleton_ever_owned,
            tombstoned_tenant: &self.tombstoned_tenant,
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
    APPLICATION_ROWS, ATTEMPT_ROWS, CREDENTIAL_EPOCH_ROWS, LIFECYCLE_ROWS,
    LIFECYCLE_TRANSITION_ROWS, META_ROWS, RegistryLoader, SINGLETON_ROWS, TENANT_ROWS,
    TOMBSTONE_ROWS,
};

#[cfg(test)]
mod tests;
