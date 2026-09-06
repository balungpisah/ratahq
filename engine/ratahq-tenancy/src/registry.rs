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
//! - **Only this owner's genesis transition is here.** [`Self::stage_genesis_registry`] installs
//!   and dispositions the exact tenancy plan. The owning service still owes private capability
//!   validation, cross-owner quarantine/visibility, handoff, and durable persistence.
//! - **No persistence, no revision race, no concurrency.** One process's memory. The
//!   contract's strong-consistency promise is a property of a store, and there is none.
//! - **No quota enforcement.** Ceilings are recorded and readable; nothing meters against them.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};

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
    lifecycle::{CredentialEpochSignal, LifecycleHistory, LifecycleTransition, RecordedApprovals},
    record::{ApplicationRecord, QuotaProfile, TenantRecord},
    snapshot::{
        RegistrySnapshotDocument, RegistrySnapshotSigner, RegistrySnapshotVerifyingKey,
        SealedRegistrySnapshot, decode_document, encode_document,
    },
};

/// The most tenants one registry holds.
pub const MAX_TENANTS: usize = 10_000;
/// The most applications one registry holds.
pub const MAX_APPLICATIONS: usize = 50_000;
/// The most recorded attempts one registry retains for idempotent replay.
pub const MAX_ATTEMPTS: usize = 50_000;
/// The most tombstones one registry retains. A tombstone is never dropped, so exhausting this
/// bound refuses new decommissions rather than forgetting a reserved identifier.
pub const MAX_TOMBSTONES: usize = 50_000;

/// What resolving a credential reference found.
///
/// Restricted, suspended and tombstoned are *answers*, not failures: the application exists and
/// the registry knows its state. They are separate variants rather than one error because a
/// caller must be able to tell "narrowed" from "stopped" from "gone" without parsing a string.
///
/// The contract's `Denied`, `Conflict`, `Unavailable` and `Invalid` outcomes are refusals and
/// arrive as [`TenancyError`] instead.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResolutionOutcome {
    /// Active, serving ordinary traffic.
    Resolved(ApplicationContext),
    /// Serving, but narrowed. The context is returned so a caller can honour the narrowing.
    Restricted(ApplicationContext),
    /// Not serving. No context: a suspended application's configuration is not a thing to act on.
    Suspended { application: ApplicationId },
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
/// `Clone` exists for one purpose: a caller that must undo a partially applied command needs a
/// pre-command copy to reinstall. It is a whole-registry copy, so it is not cheap, and it is not
/// a licence to hold a second live registry — two registries against one durable row would
/// defeat the revision fence.
#[derive(Clone, Debug, Default)]
pub struct ApplicationRegistry {
    tenants: BTreeMap<TenantId, TenantRecord>,
    applications: BTreeMap<ApplicationId, ApplicationRecord>,
    histories: BTreeMap<ApplicationId, LifecycleHistory>,
    credentials: CredentialLedger,
    /// Identifiers permanently reserved. Never removed, never reassigned.
    tombstones: BTreeSet<ApplicationId>,
    /// Attempt coordinate to content digest, for idempotent replay.
    attempts: BTreeMap<AttemptId, String>,
    /// The tenant each tombstoned application belonged to.
    ///
    /// Tombstoning deletes the record, which used to delete the only evidence of its owning
    /// tenant — so the succession checks that read the record silently stopped applying at
    /// exactly the lifecycle stage they most needed to.
    tombstoned_tenant: BTreeMap<ApplicationId, TenantId>,
    /// Which application a system-created singleton tenant owns.
    singleton_owner: BTreeMap<TenantId, ApplicationId>,
    /// Which application a system-created singleton tenant has EVER owned.
    ///
    /// Tombstoning clears [`Self::singleton_owner`] — it must, the record is gone — but this
    /// record survives it: the tenant's one application is spent forever, and registration
    /// refuses a second for the tenant's whole lifetime. Without it, tombstone-then-reregister
    /// would install two applications over one singleton tenant's lifetime.
    singleton_ever_owned: BTreeMap<TenantId, ApplicationId>,
    /// Whether this namespace still requires typed genesis or has completed it.
    genesis: GenesisRegistryState,
}

impl ApplicationRegistry {
    pub fn new() -> Self {
        Self::default()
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
        require_registry_administrator(actor_role, "register-tenant")?;
        if self.tenants.contains_key(record.tenant()) {
            return Err(TenancyError::TenantAlreadyExists {
                tenant: record.tenant().clone(),
            });
        }
        if self.tenants.len() >= MAX_TENANTS {
            return Err(TenancyError::RegistryCapacityExhausted {
                what: "tenants",
                limit: MAX_TENANTS,
            });
        }
        self.tenants.insert(record.tenant().clone(), record);
        Ok(())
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
        self.register_application_inner(request, false)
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
        if let Some(replay) = self.replay(&attempt, &digest)? {
            return Ok(replay_identifier(replay, application));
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

        if self.applications.len() >= MAX_APPLICATIONS {
            return Err(TenancyError::RegistryCapacityExhausted {
                what: "applications",
                limit: MAX_APPLICATIONS,
            });
        }

        // Attempt capacity is proved here, not after installation. Refusing it later would
        // leave a fully registered application whose attempt was never recorded — so a retry
        // of the same attempt would register a second time rather than replaying.
        if self.attempts.len() >= MAX_ATTEMPTS {
            return Err(TenancyError::RegistryCapacityExhausted {
                what: "recorded attempts",
                limit: MAX_ATTEMPTS,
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
        self.record_attempt(attempt, digest)?;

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

        let reactivating = from == ApplicationLifecycleState::Suspended
            && matches!(
                to,
                ApplicationLifecycleState::Active | ApplicationLifecycleState::Restricted
            );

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

        // Capacity for the tombstone reservation is a gate too: recording the terminal
        // transition and then refusing would leave a history saying Tombstoned with the
        // identifier never reserved.
        if to == ApplicationLifecycleState::Tombstoned && self.tombstones.len() >= MAX_TOMBSTONES {
            return Err(TenancyError::RegistryCapacityExhausted {
                what: "tombstones",
                limit: MAX_TOMBSTONES,
            });
        }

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
            // Capacity was proved above, before anything was mutated.
            // The record's configuration and secrets go; the identifier's reservation stays.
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
        // the record: a tombstoned predecessor has no record left, and the earlier version's
        // check silently stopped applying at exactly that point.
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
                // one. An earlier version substituted a placeholder identifier here, which
                // could collide with a real application registered under that name.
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
            ApplicationLifecycleState::Active => ResolutionOutcome::Resolved(context),
            ApplicationLifecycleState::Restricted => ResolutionOutcome::Restricted(context),
            ApplicationLifecycleState::Tombstoned => ResolutionOutcome::Tombstoned { application },
            _ => ResolutionOutcome::Suspended { application },
        })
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
        for history in self.histories.values() {
            check_reactivation_epoch_chronology(history, &self.credentials)?;
        }
        let document = RegistrySnapshotDocument {
            tenants: self.tenants.clone(),
            applications: self.applications.clone(),
            histories: self.histories.clone(),
            credentials: self.credentials.clone(),
            tombstones: self.tombstones.clone(),
            attempts: self.attempts.clone(),
            singleton_owner: self.singleton_owner.clone(),
            singleton_ever_owned: self.singleton_ever_owned.clone(),
            tombstoned_tenant: self.tombstoned_tenant.clone(),
            genesis: self.genesis.clone(),
        };
        let bytes = encode_document(&document)?;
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

        if tenants.len() > MAX_TENANTS
            || applications.len() > MAX_APPLICATIONS
            || tombstones.len() > MAX_TOMBSTONES
            || attempts.len() > MAX_ATTEMPTS
        {
            return Err(TenancyError::RestoreRevalidationFailed {
                detail: "a collection in the snapshot exceeds the registry's declared bounds"
                    .to_owned(),
            });
        }

        let collections_are_empty = tenants.is_empty()
            && applications.is_empty()
            && histories.is_empty()
            && credentials.application_count() == 0
            && tombstones.is_empty()
            && attempts.is_empty()
            && tombstoned_tenant.is_empty()
            && singleton_owner.is_empty()
            && singleton_ever_owned.is_empty();
        match &genesis {
            GenesisRegistryState::NeverAttempted if !collections_are_empty => {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: "non-empty registry has no durable genesis disposition".to_owned(),
                });
            }
            GenesisRegistryState::Completed(disposition) => {
                let planned_tenant = disposition.plan().tenant();
                let planned_application = disposition.plan().application();
                if tenants.get(planned_tenant.tenant()) != Some(planned_tenant) {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "genesis tenant {} is missing or contradicts its immutable plan",
                            planned_tenant.tenant()
                        ),
                    });
                }
                let live_origin_matches = applications
                    .get(planned_application.application())
                    .is_some_and(|current| current.matches_genesis_origin(planned_application));
                let terminal_origin_matches = tombstones
                    .contains(planned_application.application())
                    && tombstoned_tenant.get(planned_application.application())
                        == Some(planned_tenant.tenant());
                if !live_origin_matches && !terminal_origin_matches {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "genesis application {} is neither its planned live registration nor its terminal tombstone",
                            planned_application.application()
                        ),
                    });
                }
                if attempts.contains_key(disposition.attempt()) {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "genesis attempt {} is reused by the ordinary attempt ledger",
                            disposition.attempt()
                        ),
                    });
                }
                let initial_epoch =
                    credentials.epoch(planned_application.application(), CredentialEpoch(1));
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

        for (id, record) in &applications {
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
            if !tenants.contains_key(record.owning_tenant()) {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "application {id} names owning tenant {} which the snapshot does not hold",
                        record.owning_tenant()
                    ),
                });
            }
            if tombstones.contains(id) {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "application {id} is both live and tombstoned; an identifier is one or \
                         the other"
                    ),
                });
            }
            match histories.get(id) {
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

        for (tenant_id, record) in &tenants {
            if record.tenant() != tenant_id {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "tenant entry {tenant_id} holds a record naming {}",
                        record.tenant()
                    ),
                });
            }
        }

        // Every credential belongs to an application the snapshot holds, in that application's
        // own environment.
        for application in credentials.applications() {
            match applications.get(application) {
                None if tombstones.contains(application) => {}
                None => {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "credential ledger holds epochs for unknown application {application}"
                        ),
                    });
                }
                Some(record) => {
                    for epoch in credentials.epochs(application) {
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

        for (id, history) in &histories {
            if !applications.contains_key(id) && !tombstones.contains(id) {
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
            if tombstones.contains(id)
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

        // Every tombstone must carry its history and its former tenant, or the succession
        // checks that read them silently stop applying after a restore.
        for id in &tombstones {
            if !histories.contains_key(id) {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!("tombstoned application {id} has no lifecycle history"),
                });
            }
            match tombstoned_tenant.get(id) {
                None => {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!("tombstoned application {id} records no former tenant"),
                    });
                }
                // The value, not merely the key. A forged former owner naming a tenant the
                // snapshot does not hold would restore and then defeat the same-tenant
                // successor check, which reads exactly this map.
                Some(tenant) if !tenants.contains_key(tenant) => {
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
                    if tenants
                        .get(tenant)
                        .is_some_and(|record| record.kind() == TenantKind::SystemCreatedSingleton)
                        && singleton_ever_owned.get(tenant) != Some(id)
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

        // A singleton tenant owning two applications is unreachable through `register_application`,
        // so a snapshot containing one was either hand-built or produced by a different version.
        let mut owned: BTreeMap<TenantId, Vec<ApplicationId>> = BTreeMap::new();
        for (id, record) in &applications {
            owned
                .entry(record.owning_tenant().clone())
                .or_default()
                .push(id.clone());
        }
        for (tenant_id, record) in &tenants {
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
            match (held.first(), singleton_owner.get(tenant_id)) {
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

        for tenant_id in singleton_owner.keys() {
            match tenants.get(tenant_id) {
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

        // The singleton lifetime record. A tenant's one application is spent forever, so a
        // snapshot claiming the tenant held one application while it owns a different one
        // describes two applications over one lifetime — unreachable through registration,
        // because registration refuses a second application for a tenant that ever held one.
        for (tenant_id, ever_held) in &singleton_ever_owned {
            match tenants.get(tenant_id) {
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
            match singleton_owner.get(tenant_id) {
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
                    let retired = tombstones.contains(ever_held)
                        && tombstoned_tenant.get(ever_held) == Some(tenant_id);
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

        for (tenant_id, application_id) in &singleton_owner {
            if singleton_ever_owned.get(tenant_id) != Some(application_id) {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "singleton tenant {tenant_id} owns {application_id} but its lifetime \
                         record names a different application"
                    ),
                });
            }
        }

        // Every live application must have the credential the registry minted for it. An empty
        // ledger beside a live record is not reachable through registration.
        for (id, record) in &applications {
            if credentials.epochs(id).next().is_none() {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!("application {id} holds no credential epoch"),
                });
            }
            // A serving application with every epoch revoked is not reachable either: only
            // suspension revokes, and suspension is not a serving state.
            if record.lifecycle_state().serves_ordinary_traffic()
                && credentials.active_epoch(id).is_none()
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
                let predecessor_state = if tombstones.contains(predecessor) {
                    Some(ApplicationLifecycleState::Tombstoned)
                } else {
                    applications
                        .get(predecessor)
                        .map(ApplicationRecord::lifecycle_state)
                        .or_else(|| {
                            histories
                                .get(predecessor)
                                .map(LifecycleHistory::current_state)
                        })
                };
                let predecessor_tenant = applications
                    .get(predecessor)
                    .map(ApplicationRecord::owning_tenant)
                    .or_else(|| tombstoned_tenant.get(predecessor));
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

        if let Some(awaiting) =
            singleton_tenants_awaiting(&tenants, &singleton_owner, &singleton_ever_owned)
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

        for history in histories.values() {
            check_reactivation_epoch_chronology(history, &credentials)?;
        }

        Ok(Self {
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
        })
    }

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

    fn record_attempt(&mut self, attempt: AttemptId, digest: String) -> Result<(), TenancyError> {
        if self.attempts.len() >= MAX_ATTEMPTS {
            return Err(TenancyError::RegistryCapacityExhausted {
                what: "recorded attempts",
                limit: MAX_ATTEMPTS,
            });
        }
        self.attempts.insert(attempt, digest);
        Ok(())
    }

    fn is_completely_empty(&self) -> bool {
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
}

fn replay_identifier((): (), application: ApplicationId) -> ApplicationId {
    application
}

fn require_registry_administrator(
    role: RegistryRole,
    action: &'static str,
) -> Result<(), TenancyError> {
    if role.may_administer_registry() {
        return Ok(());
    }
    Err(TenancyError::RoleNotCompetent {
        action,
        presented: role,
    })
}

fn singleton_tenants_awaiting(
    tenants: &BTreeMap<TenantId, TenantRecord>,
    singleton_owner: &BTreeMap<TenantId, ApplicationId>,
    singleton_ever_owned: &BTreeMap<TenantId, ApplicationId>,
) -> Vec<TenantId> {
    tenants
        .iter()
        .filter(|(id, record)| {
            record.kind() == TenantKind::SystemCreatedSingleton
                && !singleton_owner.contains_key(*id)
                && !singleton_ever_owned.contains_key(*id)
        })
        .map(|(id, _)| id.clone())
        .collect()
}

fn check_successor_cross_record(
    predecessor: &ApplicationId,
    predecessor_state: Option<ApplicationLifecycleState>,
    predecessor_tenant: Option<&TenantId>,
    successor: &ApplicationRecord,
) -> Result<(), TenancyError> {
    let Some(state) = predecessor_state else {
        return Err(TenancyError::PredecessorNotFound {
            application: predecessor.clone(),
        });
    };
    if !matches!(
        state,
        ApplicationLifecycleState::Decommissioning | ApplicationLifecycleState::Tombstoned
    ) {
        return Err(TenancyError::SuccessorRequiresRetiredPredecessor {
            predecessor: predecessor.clone(),
            state,
        });
    }
    if successor.application() == predecessor {
        return Err(TenancyError::SuccessorMustNotReusePredecessorMaterial {
            predecessor: predecessor.clone(),
            what: "identifier",
        });
    }
    if let Some(previous) = predecessor_tenant
        && previous == successor.owning_tenant()
    {
        return Err(TenancyError::SuccessorMustNotReusePredecessorMaterial {
            predecessor: predecessor.clone(),
            what: "owning tenant, which a succession exists to change",
        });
    }
    Ok(())
}

fn check_reactivation_epoch_chronology(
    history: &LifecycleHistory,
    credentials: &CredentialLedger,
) -> Result<(), TenancyError> {
    let application = history.application();
    for transition in history.transitions() {
        let reactivating = transition.from == ApplicationLifecycleState::Suspended
            && matches!(
                transition.to,
                ApplicationLifecycleState::Active | ApplicationLifecycleState::Restricted
            );
        match (reactivating, transition.credential_epoch) {
            (false, CredentialEpochSignal::NoNewEpoch) => {}
            (false, CredentialEpochSignal::NewEpochMinted(epoch)) => {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "application {application} records new epoch {epoch} on {} -> {}, which \
                         is not a reactivation",
                        transition.from, transition.to
                    ),
                });
            }
            (true, CredentialEpochSignal::NoNewEpoch) => {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "application {application} records a reactivation without naming a \
                         minted epoch"
                    ),
                });
            }
            (true, CredentialEpochSignal::NewEpochMinted(epoch)) => {
                let Some(record) = credentials.epoch(application, epoch) else {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "application {application} records reactivation minting epoch \
                             {epoch}, which the credential ledger does not hold"
                        ),
                    });
                };
                let prior_revoked = credentials.epochs(application).any(|existing| {
                    existing.epoch() < epoch && existing.state() == CredentialEpochState::Revoked
                });
                if !prior_revoked {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "application {application} reactivation names epoch {epoch} without \
                             a distinct prior revoked epoch"
                        ),
                    });
                }
                if record.created_at() != transition.effective_at {
                    return Err(TenancyError::RestoreRevalidationFailed {
                        detail: format!(
                            "application {application} reactivation at {} names epoch {epoch} \
                             created at {}",
                            transition.effective_at,
                            record.created_at()
                        ),
                    });
                }
            }
        }
    }
    // Suspension revokes the live credential epoch (see `transition`), so a suspended
    // application with an active epoch describes a state live publication never produces. A
    // validly signed snapshot that flips a revoked epoch back to active while the lifecycle
    // stays suspended is refused here rather than trusted (IDTEN-05, independent review).
    if history.current_state() == ApplicationLifecycleState::Suspended
        && let Some(active) = credentials.active_epoch(application)
    {
        return Err(TenancyError::RestoreRevalidationFailed {
            detail: format!(
                "application {application} is suspended but credential epoch {} is active; \
                 suspension revokes the live epoch",
                active.epoch()
            ),
        });
    }
    Ok(())
}

/// A length-prefixed digest over the fields that make one attempt the same attempt.
fn digest_of<'a>(fields: impl IntoIterator<Item = &'a str>) -> String {
    let mut hasher = Sha256::new();
    for field in fields {
        hasher.update((field.len() as u64).to_be_bytes());
        hasher.update(field.as_bytes());
    }
    format!("sha256:{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::{
        domain::{
            AssuranceTierId, OperatorReference, QuotaProfileId, ResidencyProfileId,
            TransitionReason,
        },
        record::{
            ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire, QuotaProfileWire,
            TenantRecordWire,
        },
    };

    const ADMIN: RegistryRole = RegistryRole::TenantApplicationAdministrator;

    fn app(name: &str) -> ApplicationId {
        ApplicationId::new(name).unwrap()
    }

    fn tenant_id(name: &str) -> TenantId {
        TenantId::new(name).unwrap()
    }

    fn cred(name: &str) -> CredentialReference {
        CredentialReference::new(name).unwrap()
    }

    fn attempt(name: &str) -> AttemptId {
        AttemptId::new(name).unwrap()
    }

    fn display() -> DisplayMetadata {
        DisplayMetadata::new(DisplayMetadataWire {
            display_name: "An application".to_owned(),
            description: String::new(),
        })
        .unwrap()
    }

    fn quota() -> QuotaProfile {
        let mut ceilings = BTreeMap::new();
        for class in QuotaClass::ALL {
            ceilings.insert(class, 100);
        }
        QuotaProfile::new(QuotaProfileWire {
            profile: QuotaProfileId::new("standard").unwrap(),
            ceilings,
        })
        .unwrap()
    }

    fn tenant(name: &str, kind: TenantKind) -> TenantRecord {
        TenantRecord::new(TenantRecordWire {
            tenant: tenant_id(name),
            kind,
            display: display(),
            accountable_operator: OperatorReference::new("operator-one").unwrap(),
            created_at: UnixSeconds(1_000),
        })
        .unwrap()
    }

    fn record(application: &str, owning: &str) -> ApplicationRecord {
        record_with(application, owning, Environment::Production, None)
    }

    fn record_with(
        application: &str,
        owning: &str,
        environment: Environment,
        predecessor: Option<ApplicationId>,
    ) -> ApplicationRecord {
        let mut capabilities = BTreeSet::new();
        capabilities.insert(IntegrationCapabilityId::new("submit-claim").unwrap());
        ApplicationRecord::new(ApplicationRecordWire {
            application: app(application),
            owning_tenant: tenant_id(owning),
            environment,
            display: display(),
            verified_operator: OperatorReference::new("operator-one").unwrap(),
            accountable_contacts: BTreeSet::new(),
            declared_endpoints: BTreeSet::new(),
            declared_capabilities: capabilities,
            consequence_ceiling: ConsequenceClass::Ordinary,
            quota_profile: quota(),
            residency_profile: ResidencyProfileId::new("eu").unwrap(),
            assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
            effective_policy_version: PolicyVersion(1),
            lifecycle_state: ApplicationLifecycleState::Proposed,
            credential_references: BTreeSet::new(),
            predecessor,
        })
        .unwrap()
    }

    fn registration(
        application: &str,
        owning: &str,
        credential: &str,
        attempt_name: &str,
    ) -> RegisterApplication {
        RegisterApplication {
            record: record(application, owning),
            attempt: attempt(attempt_name),
            credential: cred(credential),
            credential_expires_at: None,
            now: UnixSeconds(2_000),
            actor_role: ADMIN,
        }
    }

    fn registry_after_genesis() -> ApplicationRegistry {
        let mut registry = ApplicationRegistry::new();
        let mut application: ApplicationRecordWire =
            record("management-application", "management-tenant").into();
        application
            .credential_references
            .insert(cred("management-credential"));
        let plan = crate::GenesisRegistryPlan::new(
            crate::GenesisDeploymentId::new("test-deployment").unwrap(),
            crate::GenesisIdentity::new("test-genesis").unwrap(),
            tenant("management-tenant", TenantKind::Ordinary),
            ApplicationRecord::new(application).unwrap(),
            cred("management-credential"),
            None,
            UnixSeconds(10_000),
        )
        .unwrap();
        registry
            .stage_genesis_registry(GenesisRegistryRequest {
                expected_plan_digest: plan.canonical_digest().unwrap(),
                plan,
                attempt: attempt("management-genesis"),
                publication_revision: crate::GenesisPublicationRevision::new(1).unwrap(),
                now: UnixSeconds(1_000),
            })
            .unwrap();
        registry
    }

    /// A completed genesis plus one ordinary tenant and one registered application.
    fn registry_with_one_application() -> ApplicationRegistry {
        let mut registry = registry_after_genesis();
        registry
            .register_tenant(tenant("tenant-one", TenantKind::Ordinary), ADMIN)
            .unwrap();
        registry
            .register_application(registration(
                "app-one",
                "tenant-one",
                "cred-one",
                "attempt-1",
            ))
            .unwrap();
        registry
    }

    fn transition_to(
        registry: &mut ApplicationRegistry,
        application: &str,
        to: ApplicationLifecycleState,
        approvals: RecordedApprovals,
        at: u64,
    ) -> Result<(), TenancyError> {
        registry.transition(TransitionApplication {
            application: app(application),
            to,
            reason: TransitionReason::new("routine").unwrap(),
            approvals,
            actor_role: ADMIN,
            now: UnixSeconds(at),
            reactivation_credential: None,
            reactivation_rotation_window: None,
        })
    }

    fn two_approvals() -> RecordedApprovals {
        RecordedApprovals::new(vec![
            crate::domain::ApprovalReference::new("approver-a").unwrap(),
            crate::domain::ApprovalReference::new("approver-b").unwrap(),
        ])
        .unwrap()
    }

    /// Drive an application all the way to active.
    fn activate(registry: &mut ApplicationRegistry, application: &str, from: u64) {
        transition_to(
            registry,
            application,
            ApplicationLifecycleState::InReview,
            RecordedApprovals::none(),
            from,
        )
        .unwrap();
        transition_to(
            registry,
            application,
            ApplicationLifecycleState::Active,
            two_approvals(),
            from + 1,
        )
        .unwrap();
    }

    #[test]
    fn an_application_registers_under_exactly_one_owning_tenant() {
        let registry = registry_with_one_application();
        let record = registry.application(&app("app-one")).unwrap();
        assert_eq!(record.owning_tenant(), &tenant_id("tenant-one"));
        assert_eq!(
            registry.lifecycle_state(&app("app-one")),
            Some(ApplicationLifecycleState::Proposed)
        );
    }

    #[test]
    fn a_registered_application_can_never_be_moved_to_a_different_tenant() {
        let mut registry = registry_with_one_application();
        registry
            .register_tenant(tenant("tenant-two", TenantKind::Ordinary), ADMIN)
            .unwrap();

        let error = registry
            .register_application(registration(
                "app-one",
                "tenant-two",
                "cred-two",
                "attempt-2",
            ))
            .unwrap_err();

        assert!(
            matches!(
                error,
                TenancyError::ApplicationTenantImmutable { ref owning_tenant, ref attempted_tenant, .. }
                    if owning_tenant == &tenant_id("tenant-one")
                        && attempted_tenant == &tenant_id("tenant-two")
            ),
            "{error:?}"
        );
        assert_eq!(
            registry
                .application(&app("app-one"))
                .unwrap()
                .owning_tenant(),
            &tenant_id("tenant-one"),
            "the refused registration must not have moved the application"
        );
    }

    #[test]
    fn a_tombstoned_identifier_is_never_reassigned() {
        let mut registry = registry_with_one_application();
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Decommissioning,
            RecordedApprovals::none(),
            3_000,
        )
        .unwrap();
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Tombstoned,
            RecordedApprovals::none(),
            3_001,
        )
        .unwrap();

        assert!(registry.is_reserved(&app("app-one")));
        assert!(
            registry.application(&app("app-one")).is_none(),
            "configuration is deleted; only the reservation remains"
        );

        let error = registry
            .register_application(registration(
                "app-one",
                "tenant-one",
                "cred-fresh",
                "attempt-9",
            ))
            .unwrap_err();
        assert!(
            matches!(error, TenancyError::IdentifierReserved { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn a_system_created_singleton_tenant_owns_exactly_one_application() {
        let mut registry = registry_after_genesis();
        registry
            .register_tenant(
                tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
                ADMIN,
            )
            .unwrap();
        registry
            .register_application(registration(
                "app-solo",
                "tenant-solo",
                "cred-solo",
                "attempt-1",
            ))
            .unwrap();

        let error = registry
            .register_application(registration(
                "app-second",
                "tenant-solo",
                "cred-second",
                "attempt-2",
            ))
            .unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::SingletonTenantAlreadyOwnsAnApplication { ref existing, .. }
                    if existing == &app("app-solo")
            ),
            "{error:?}"
        );
    }

    #[test]
    fn an_ordinary_tenant_may_own_more_than_one_application() {
        let mut registry = registry_with_one_application();
        registry
            .register_application(registration(
                "app-two",
                "tenant-one",
                "cred-two",
                "attempt-2",
            ))
            .unwrap();
        assert_eq!(registry.application_count(), 3);
    }

    /// The lifetime upper bound. Tombstoning clears the current-ownership entry, which used to
    /// reopen the cardinality check and let a second application be installed over the
    /// tenant's lifetime. The registry now remembers the tenancy happened and refuses forever.
    #[test]
    fn a_singleton_tenant_refuses_a_second_application_even_after_the_first_is_tombstoned() {
        let mut registry = registry_after_genesis();
        registry
            .register_tenant(
                tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
                ADMIN,
            )
            .unwrap();
        registry
            .register_application(registration(
                "app-solo",
                "tenant-solo",
                "cred-solo",
                "attempt-1",
            ))
            .unwrap();
        for (to, at) in [
            (ApplicationLifecycleState::Decommissioning, 3_000),
            (ApplicationLifecycleState::Tombstoned, 3_001),
        ] {
            transition_to(&mut registry, "app-solo", to, RecordedApprovals::none(), at).unwrap();
        }

        let error = registry
            .register_application(registration(
                "app-second",
                "tenant-solo",
                "cred-second",
                "attempt-2",
            ))
            .unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::SingletonTenantAlreadyHeldItsApplication { ref held, .. }
                    if held == &app("app-solo")
            ),
            "{error:?}"
        );
    }

    /// The lower bound, first direction: a snapshot is durable state, and sealing refuses
    /// while a singleton tenant still awaits its one application.
    #[test]
    fn sealing_refuses_while_a_singleton_tenant_still_awaits_its_application() {
        let mut registry = registry_after_genesis();
        registry
            .register_tenant(
                tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
                ADMIN,
            )
            .unwrap();

        assert_eq!(
            registry.singleton_tenants_without_an_application(),
            vec![tenant_id("tenant-solo")],
            "the tenant exists; its application does not yet"
        );
        let error = registry.seal(&signer()).unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::SingletonTenantAwaitingApplication { ref tenant }
                    if tenant == &tenant_id("tenant-solo")
            ),
            "{error:?}"
        );
    }

    /// The lower bound, second direction: once the application is registered the transient is
    /// over and sealing proceeds. A tombstoned application also ends it — the tenant held its
    /// application, and the lifetime upper bound forbids a second.
    #[test]
    fn sealing_succeeds_once_the_singleton_tenants_application_is_registered() {
        let mut registry = registry_after_genesis();
        registry
            .register_tenant(
                tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
                ADMIN,
            )
            .unwrap();
        registry
            .register_application(registration(
                "app-solo",
                "tenant-solo",
                "cred-solo",
                "attempt-1",
            ))
            .unwrap();
        assert!(
            registry
                .singleton_tenants_without_an_application()
                .is_empty(),
            "the application arrived; nothing is waiting"
        );

        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer));
        assert!(
            restored.is_ok(),
            "the registry must not produce a snapshot it cannot restore: {:?}",
            restored.err()
        );
    }

    #[test]
    fn registering_into_an_unknown_tenant_refuses() {
        let mut registry = registry_after_genesis();
        let error = registry
            .register_application(registration("app-one", "tenant-ghost", "cred-one", "a-1"))
            .unwrap_err();
        assert!(
            matches!(error, TenancyError::TenantNotFound { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn a_repeated_attempt_with_the_same_content_replays_instead_of_conflicting() {
        let mut registry = registry_with_one_application();
        let replayed = registry
            .register_application(registration(
                "app-one",
                "tenant-one",
                "cred-one",
                "attempt-1",
            ))
            .unwrap();
        assert_eq!(replayed, app("app-one"));
        assert_eq!(
            registry.application_count(),
            2,
            "replay creates nothing new"
        );
    }

    #[test]
    fn the_same_attempt_with_different_content_refuses_rather_than_replaying() {
        let mut registry = registry_with_one_application();
        registry
            .register_tenant(tenant("tenant-two", TenantKind::Ordinary), ADMIN)
            .unwrap();
        let error = registry
            .register_application(registration(
                "app-other",
                "tenant-two",
                "cred-other",
                "attempt-1",
            ))
            .unwrap_err();
        assert!(
            matches!(error, TenancyError::AttemptDigestMismatch { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn a_credential_reference_already_bound_elsewhere_leaves_no_half_registered_application() {
        let mut registry = registry_with_one_application();
        let error = registry
            .register_application(registration(
                "app-two",
                "tenant-one",
                "cred-one",
                "attempt-2",
            ))
            .unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::CredentialSharedAcrossApplications { .. }
            ),
            "{error:?}"
        );
        assert!(
            registry.application(&app("app-two")).is_none(),
            "the refused registration must have installed nothing"
        );
        assert!(registry.lifecycle_state(&app("app-two")).is_none());
        assert_eq!(registry.application_count(), 2);
    }

    #[test]
    fn only_a_registry_administrator_may_register() {
        let mut registry = registry_after_genesis();
        for role in [
            RegistryRole::CommunityAuthority,
            RegistryRole::RecipientRelyingParty,
            RegistryRole::Payer,
            RegistryRole::ConstitutionalAuthority,
            RegistryRole::IntegrationServiceAccount,
        ] {
            let mut request = registration("app-one", "tenant-one", "cred-one", "attempt-1");
            request.actor_role = role;
            let error = registry.register_application(request).unwrap_err();
            assert!(
                matches!(error, TenancyError::RoleNotCompetent { presented, .. } if presented == role),
                "{role:?}: {error:?}"
            );
        }
    }

    #[test]
    fn reactivation_mints_a_real_credential_epoch_rather_than_trusting_the_caller() {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Suspended,
            RecordedApprovals::none(),
            3_010,
        )
        .unwrap();

        // Without a credential reference there is nothing to mint, so the transition refuses.
        let error = transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Active,
            two_approvals(),
            3_020,
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::ReactivationRequiresNewCredentialEpoch { .. }
            ),
            "{error:?}"
        );
        assert_eq!(
            registry.lifecycle_state(&app("app-one")),
            Some(ApplicationLifecycleState::Suspended),
            "the refused reactivation must not have changed state"
        );

        registry
            .transition(TransitionApplication {
                application: app("app-one"),
                to: ApplicationLifecycleState::Active,
                reason: TransitionReason::new("reviewed").unwrap(),
                approvals: two_approvals(),
                actor_role: ADMIN,
                now: UnixSeconds(3_030),
                reactivation_credential: Some(cred("cred-rotated")),
                reactivation_rotation_window: None,
            })
            .unwrap();
        assert_eq!(
            registry.lifecycle_state(&app("app-one")),
            Some(ApplicationLifecycleState::Active)
        );
    }

    #[test]
    fn an_active_application_resolves_and_reports_its_owning_tenant() {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);
        let outcome = registry
            .resolve_application(
                &cred("cred-one"),
                Environment::Production,
                UnixSeconds(4_000),
            )
            .unwrap();
        match outcome {
            ResolutionOutcome::Resolved(context) => {
                assert_eq!(context.application(), &app("app-one"));
                assert_eq!(context.owning_tenant(), &tenant_id("tenant-one"));
                assert_eq!(context.credential_epoch(), CredentialEpoch(1));
                assert_eq!(context.quota_ceiling(QuotaClass::Mutation), 100);
            }
            other => panic!("expected Resolved, got {other:?}"),
        }
    }

    #[test]
    fn each_lifecycle_state_resolves_to_its_own_outcome() {
        let mut registry = registry_with_one_application();
        // Proposed: registered, not serving.
        assert!(matches!(
            registry
                .resolve_application(
                    &cred("cred-one"),
                    Environment::Production,
                    UnixSeconds(4_000)
                )
                .unwrap(),
            ResolutionOutcome::Suspended { .. }
        ));

        activate(&mut registry, "app-one", 3_000);
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Restricted,
            RecordedApprovals::none(),
            3_010,
        )
        .unwrap();
        assert!(matches!(
            registry
                .resolve_application(
                    &cred("cred-one"),
                    Environment::Production,
                    UnixSeconds(4_000)
                )
                .unwrap(),
            ResolutionOutcome::Restricted(_)
        ));

        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Decommissioning,
            RecordedApprovals::none(),
            3_020,
        )
        .unwrap();
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Tombstoned,
            RecordedApprovals::none(),
            3_021,
        )
        .unwrap();
        assert!(matches!(
            registry
                .resolve_application(
                    &cred("cred-one"),
                    Environment::Production,
                    UnixSeconds(4_000)
                )
                .unwrap(),
            ResolutionOutcome::Tombstoned { .. }
        ));
    }

    #[test]
    fn an_application_registered_in_one_environment_never_resolves_for_another() {
        let mut registry = registry_after_genesis();
        registry
            .register_tenant(tenant("tenant-one", TenantKind::Ordinary), ADMIN)
            .unwrap();
        registry
            .register_application(RegisterApplication {
                record: record_with("app-staging", "tenant-one", Environment::Staging, None),
                attempt: attempt("attempt-1"),
                credential: cred("cred-staging"),
                credential_expires_at: None,
                now: UnixSeconds(2_000),
                actor_role: ADMIN,
            })
            .unwrap();
        activate(&mut registry, "app-staging", 3_000);

        let error = registry
            .resolve_application(
                &cred("cred-staging"),
                Environment::Production,
                UnixSeconds(4_000),
            )
            .unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::EnvironmentMismatch { registered, attempted, .. }
                    if registered == Environment::Staging && attempted == Environment::Production
            ),
            "{error:?}"
        );
    }

    #[test]
    fn an_unbound_credential_reference_resolves_to_nothing() {
        let registry = registry_with_one_application();
        let error = registry
            .resolve_application(
                &cred("cred-never-issued"),
                Environment::Production,
                UnixSeconds(4_000),
            )
            .unwrap_err();
        assert!(
            matches!(error, TenancyError::CredentialReferenceUnknown { ref reference }
                if reference == "cred-never-issued"),
            "an unbound reference must not be reported against an invented application: {error:?}"
        );
    }

    #[test]
    fn a_successor_requires_a_retired_predecessor() {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);

        let error = registry
            .register_successor(
                app("app-one"),
                RegisterApplication {
                    record: record_with(
                        "app-successor",
                        "tenant-one",
                        Environment::Production,
                        Some(app("app-one")),
                    ),
                    attempt: attempt("attempt-succ"),
                    credential: cred("cred-successor"),
                    credential_expires_at: None,
                    now: UnixSeconds(5_000),
                    actor_role: ADMIN,
                },
            )
            .unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::SuccessorRequiresRetiredPredecessor { state, .. }
                    if state == ApplicationLifecycleState::Active
            ),
            "{error:?}"
        );
    }

    #[test]
    fn a_tenant_change_registers_a_successor_under_the_new_tenant_and_leaves_the_old_owner_intact()
    {
        let mut registry = registry_with_one_application();
        registry
            .register_tenant(tenant("tenant-two", TenantKind::Ordinary), ADMIN)
            .unwrap();
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Decommissioning,
            RecordedApprovals::none(),
            3_000,
        )
        .unwrap();

        let successor = registry
            .register_successor(
                app("app-one"),
                RegisterApplication {
                    record: record_with(
                        "app-successor",
                        "tenant-two",
                        Environment::Production,
                        Some(app("app-one")),
                    ),
                    attempt: attempt("attempt-succ"),
                    credential: cred("cred-successor"),
                    credential_expires_at: None,
                    now: UnixSeconds(5_000),
                    actor_role: ADMIN,
                },
            )
            .unwrap();

        assert_eq!(successor, app("app-successor"));
        assert_eq!(
            registry
                .application(&app("app-successor"))
                .unwrap()
                .owning_tenant(),
            &tenant_id("tenant-two")
        );
        assert_eq!(
            registry
                .application(&app("app-one"))
                .unwrap()
                .owning_tenant(),
            &tenant_id("tenant-one"),
            "the predecessor's ownership is untouched; it was never moved"
        );
    }

    #[test]
    fn a_successor_may_not_reuse_the_predecessors_identifier() {
        let mut registry = registry_with_one_application();
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Decommissioning,
            RecordedApprovals::none(),
            3_000,
        )
        .unwrap();

        let error = registry
            .register_successor(
                app("app-one"),
                RegisterApplication {
                    record: record_with(
                        "app-one",
                        "tenant-one",
                        Environment::Production,
                        Some(app("app-one")),
                    ),
                    attempt: attempt("attempt-succ"),
                    credential: cred("cred-successor"),
                    credential_expires_at: None,
                    now: UnixSeconds(5_000),
                    actor_role: ADMIN,
                },
            )
            .unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::SuccessorMustNotReusePredecessorMaterial { what, .. }
                    if what == "identifier"
            ),
            "{error:?}"
        );
    }

    #[test]
    fn a_successor_that_does_not_name_its_predecessor_is_refused() {
        let mut registry = registry_with_one_application();
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Decommissioning,
            RecordedApprovals::none(),
            3_000,
        )
        .unwrap();

        let error = registry
            .register_successor(
                app("app-one"),
                RegisterApplication {
                    record: record_with(
                        "app-successor",
                        "tenant-one",
                        Environment::Production,
                        None,
                    ),
                    attempt: attempt("attempt-succ"),
                    credential: cred("cred-successor"),
                    credential_expires_at: None,
                    now: UnixSeconds(5_000),
                    actor_role: ADMIN,
                },
            )
            .unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::SuccessorMustNotReusePredecessorMaterial { what, .. }
                    if what.contains("provenance")
            ),
            "{error:?}"
        );
    }

    #[test]
    fn a_successor_may_not_reuse_the_predecessors_credential_reference() {
        let mut registry = registry_with_one_application();
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Decommissioning,
            RecordedApprovals::none(),
            3_000,
        )
        .unwrap();

        let error = registry
            .register_successor(
                app("app-one"),
                RegisterApplication {
                    record: record_with(
                        "app-successor",
                        "tenant-one",
                        Environment::Production,
                        Some(app("app-one")),
                    ),
                    attempt: attempt("attempt-succ"),
                    credential: cred("cred-one"),
                    credential_expires_at: None,
                    now: UnixSeconds(5_000),
                    actor_role: ADMIN,
                },
            )
            .unwrap_err();
        // The succession guard itself must refuse, not the credential ledger downstream. The
        // earlier version asserted the ledger's error, so it would have passed with the
        // succession guard deleted — and that guard is what still applies once the predecessor
        // is tombstoned and its record is gone.
        assert!(
            matches!(
                error,
                TenancyError::SuccessorMustNotReusePredecessorMaterial { what, .. }
                    if what.contains("credential reference")
            ),
            "{error:?}"
        );
    }

    #[test]
    fn suspension_revokes_the_live_credential_so_it_stops_authenticating() {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);
        assert!(matches!(
            registry
                .resolve_application(
                    &cred("cred-one"),
                    Environment::Production,
                    UnixSeconds(4_000)
                )
                .unwrap(),
            ResolutionOutcome::Resolved(_)
        ));

        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Suspended,
            RecordedApprovals::none(),
            3_010,
        )
        .unwrap();

        let error = registry
            .resolve_application(
                &cred("cred-one"),
                Environment::Production,
                UnixSeconds(4_000),
            )
            .unwrap_err();
        assert!(
            matches!(error, TenancyError::NoActiveCredential { .. }),
            "a suspended application's credential must stop authenticating: {error:?}"
        );
    }

    #[test]
    fn a_credential_revoked_by_suspension_never_authenticates_again_after_reactivation() {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Suspended,
            RecordedApprovals::none(),
            3_010,
        )
        .unwrap();
        registry
            .transition(TransitionApplication {
                application: app("app-one"),
                to: ApplicationLifecycleState::Active,
                reason: TransitionReason::new("reviewed").unwrap(),
                approvals: two_approvals(),
                actor_role: ADMIN,
                now: UnixSeconds(3_030),
                reactivation_credential: Some(cred("cred-rotated")),
                reactivation_rotation_window: None,
            })
            .unwrap();

        assert!(
            registry
                .resolve_application(
                    &cred("cred-one"),
                    Environment::Production,
                    UnixSeconds(4_000)
                )
                .is_err(),
            "the pre-suspension credential is revoked, and revocation is final"
        );
        assert!(matches!(
            registry
                .resolve_application(
                    &cred("cred-rotated"),
                    Environment::Production,
                    UnixSeconds(4_000)
                )
                .unwrap(),
            ResolutionOutcome::Resolved(_)
        ));
    }

    #[test]
    fn transitioning_an_unknown_application_refuses() {
        let mut registry = registry_after_genesis();
        let error = transition_to(
            &mut registry,
            "app-ghost",
            ApplicationLifecycleState::InReview,
            RecordedApprovals::none(),
            3_000,
        )
        .unwrap_err();
        assert!(
            matches!(error, TenancyError::ApplicationNotFound { .. }),
            "{error:?}"
        );
    }

    // -- sealing ---------------------------------------------------------------------

    fn signer() -> crate::snapshot::RegistrySnapshotSigner {
        crate::snapshot::RegistrySnapshotSigner::from_custody_secret([7u8; 32])
    }

    fn verifying(
        signer: &crate::snapshot::RegistrySnapshotSigner,
    ) -> crate::snapshot::RegistrySnapshotVerifyingKey {
        crate::snapshot::RegistrySnapshotVerifyingKey::from_configured_hex(
            &signer.verification_key_hex(),
        )
        .unwrap()
    }

    /// The headline guarantee the readiness row needs: a tombstone is not a runtime convenience.
    #[test]
    fn tombstones_survive_restore_and_a_restored_registry_still_refuses_to_reassign_them() {
        let mut registry = registry_with_one_application();
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Decommissioning,
            RecordedApprovals::none(),
            3_000,
        )
        .unwrap();
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Tombstoned,
            RecordedApprovals::none(),
            3_001,
        )
        .unwrap();

        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        let mut restored =
            ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();

        assert!(restored.is_reserved(&app("app-one")));
        let error = restored
            .register_application(registration(
                "app-one",
                "tenant-one",
                "cred-fresh",
                "attempt-after-restore",
            ))
            .unwrap_err();
        assert!(
            matches!(error, TenancyError::IdentifierReserved { .. }),
            "a restored tombstone must still reserve its identifier: {error:?}"
        );
    }

    #[test]
    fn a_sealed_registry_round_trips_its_records_and_owning_tenants() {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();

        assert_eq!(restored.application_count(), registry.application_count());
        assert_eq!(restored.tenant_count(), registry.tenant_count());
        assert_eq!(
            restored
                .application(&app("app-one"))
                .unwrap()
                .owning_tenant(),
            &tenant_id("tenant-one")
        );
        assert_eq!(
            restored.lifecycle_state(&app("app-one")),
            Some(ApplicationLifecycleState::Active)
        );
        // Sealing is deterministic, so a restored registry re-seals to the same bytes.
        assert_eq!(restored.seal(&signer).unwrap(), sealed);
    }

    #[test]
    fn a_restored_registry_still_authenticates_the_credential_it_was_sealed_with() {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();

        assert!(matches!(
            restored
                .resolve_application(
                    &cred("cred-one"),
                    Environment::Production,
                    UnixSeconds(4_000)
                )
                .unwrap(),
            ResolutionOutcome::Resolved(_)
        ));
    }

    #[test]
    fn a_tampered_sealed_registry_refuses() {
        let registry = registry_with_one_application();
        let signer = signer();
        let mut sealed = registry.seal(&signer).unwrap();
        sealed.snapshot[10] ^= 0x01;
        let error = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap_err();
        assert!(
            matches!(error, TenancyError::SnapshotSignatureInvalid { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn a_sealed_registry_signed_by_a_different_key_refuses() {
        let registry = registry_with_one_application();
        let sealed = registry.seal(&signer()).unwrap();
        let foreign = crate::snapshot::RegistrySnapshotSigner::from_custody_secret([8u8; 32]);
        let error = ApplicationRegistry::restore_sealed(&sealed, &verifying(&foreign)).unwrap_err();
        assert!(
            matches!(error, TenancyError::SnapshotSignatureInvalid { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn a_sealed_registry_with_no_signature_refuses_before_verification() {
        let registry = registry_with_one_application();
        let mut sealed = registry.seal(&signer()).unwrap();
        sealed.signature_hex = String::new();
        let error =
            ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer())).unwrap_err();
        assert!(
            matches!(error, TenancyError::SnapshotSignatureInvalid { ref detail } if detail.contains("missing")),
            "{error:?}"
        );
    }

    /// A correctly signed but internally impossible snapshot. Signature alone is not enough.
    #[test]
    fn a_correctly_signed_snapshot_whose_application_names_an_absent_tenant_refuses() {
        let registry = registry_with_one_application();
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();

        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        document["tenants"]
            .as_object_mut()
            .unwrap()
            .remove("tenant-one");
        let bytes = serde_json::to_vec(&document).unwrap();
        let resealed = SealedRegistrySnapshot {
            signature_hex: signer.sign_snapshot(&bytes),
            snapshot: bytes,
        };

        let error =
            ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::RestoreRevalidationFailed { ref detail }
                    if detail.contains("owning tenant")
            ),
            "{error:?}"
        );
    }

    /// A map key that disagrees with the record it holds is the immutable-owner rule undone:
    /// two keys can then name one application under two different tenants.
    /// A forged former owner restores and then defeats the same-tenant successor check, which
    /// reads exactly this map. Checking only that the key is present was not enough.
    #[test]
    fn a_correctly_signed_snapshot_with_a_forged_former_tenant_refuses() {
        let mut registry = registry_with_one_application();
        for (to, at) in [
            (ApplicationLifecycleState::Decommissioning, 3_000),
            (ApplicationLifecycleState::Tombstoned, 3_001),
        ] {
            transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
        }
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();

        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        document["tombstoned_tenant"]["app-one"] = serde_json::json!("tenant-invented");
        let bytes = serde_json::to_vec(&document).unwrap();
        let resealed = SealedRegistrySnapshot {
            signature_hex: signer.sign_snapshot(&bytes),
            snapshot: bytes,
        };

        let error =
            ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::RestoreRevalidationFailed { ref detail }
                    if detail.contains("does not hold")
            ),
            "{error:?}"
        );
    }

    /// A serving application with every epoch revoked is not reachable: only suspension
    /// revokes, and suspension is not a serving state.
    #[test]
    fn a_correctly_signed_snapshot_with_a_serving_application_and_no_active_credential_refuses() {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();

        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        for epoch in document["credentials"]["epochs"]["app-one"]
            .as_object_mut()
            .into_iter()
            .flat_map(|epochs| epochs.values_mut())
        {
            epoch["state"] = serde_json::json!("revoked");
        }
        let bytes = serde_json::to_vec(&document).unwrap();
        let resealed = SealedRegistrySnapshot {
            signature_hex: signer.sign_snapshot(&bytes),
            snapshot: bytes,
        };

        let error =
            ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::RestoreRevalidationFailed { ref detail }
                    if detail.contains("no active credential")
            ),
            "{error:?}"
        );
    }

    #[test]
    fn a_correctly_signed_snapshot_whose_map_key_disagrees_with_its_record_refuses() {
        let registry = registry_with_one_application();
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();

        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        // Move the record under a different key, leaving the record naming `app-one`.
        let record = document["applications"]["app-one"].clone();
        document["applications"]
            .as_object_mut()
            .unwrap()
            .remove("app-one");
        document["applications"]["app-alias"] = record;
        // The history is made consistent with the alias key, so the ONLY thing wrong with this
        // snapshot is that the application record disagrees with the key holding it. Leaving
        // the history inconsistent too would let the history check catch this, and the record
        // key guard would go untested.
        let mut history = document["histories"]["app-one"].clone();
        history["application"] = serde_json::json!("app-alias");
        for transition in history["transitions"].as_array_mut().into_iter().flatten() {
            transition["application"] = serde_json::json!("app-alias");
        }
        document["histories"]
            .as_object_mut()
            .unwrap()
            .remove("app-one");
        document["histories"]["app-alias"] = history;

        let bytes = serde_json::to_vec(&document).unwrap();
        let resealed = SealedRegistrySnapshot {
            signature_hex: signer.sign_snapshot(&bytes),
            snapshot: bytes,
        };

        let error =
            ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::RestoreRevalidationFailed { ref detail }
                    if detail.contains("naming") || detail.contains("belongs to")
            ),
            "{error:?}"
        );
    }

    #[test]
    fn a_correctly_signed_snapshot_listing_one_application_as_both_live_and_tombstoned_refuses() {
        let registry = registry_with_one_application();
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();

        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        document["tombstones"] = serde_json::json!(["app-one"]);
        let bytes = serde_json::to_vec(&document).unwrap();
        let resealed = SealedRegistrySnapshot {
            signature_hex: signer.sign_snapshot(&bytes),
            snapshot: bytes,
        };

        let error =
            ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::RestoreRevalidationFailed { ref detail }
                    if detail.contains("both live and tombstoned")
            ),
            "{error:?}"
        );
    }

    #[test]
    fn a_correctly_signed_snapshot_whose_singleton_tenant_owns_two_applications_refuses() {
        let mut registry = registry_after_genesis();
        registry
            .register_tenant(
                tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
                ADMIN,
            )
            .unwrap();
        registry
            .register_application(registration(
                "app-solo",
                "tenant-solo",
                "cred-solo",
                "attempt-1",
            ))
            .unwrap();

        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();

        // Clone the one application under a second identifier, still owned by the singleton.
        let mut second = document["applications"]["app-solo"].clone();
        second["application"] = serde_json::json!("app-second");
        document["applications"]["app-second"] = second;
        let mut history = document["histories"]["app-solo"].clone();
        history["application"] = serde_json::json!("app-second");
        for transition in history["transitions"].as_array_mut().into_iter().flatten() {
            transition["application"] = serde_json::json!("app-second");
        }
        document["histories"]["app-second"] = history;

        let bytes = serde_json::to_vec(&document).unwrap();
        let resealed = SealedRegistrySnapshot {
            signature_hex: signer.sign_snapshot(&bytes),
            snapshot: bytes,
        };

        let error =
            ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::RestoreRevalidationFailed { ref detail }
                    if detail.contains("singleton")
            ),
            "{error:?}"
        );
    }

    /// The lifetime shape: a document claiming a singleton tenant held one application while
    /// it owns a different one describes two applications over one lifetime — unreachable
    /// through registration, which refuses a second application for a tenant that ever held
    /// one. Restore refuses it.
    #[test]
    fn a_correctly_signed_snapshot_claiming_a_singleton_tenant_held_two_applications_refuses() {
        let mut registry = registry_after_genesis();
        registry
            .register_tenant(
                tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
                ADMIN,
            )
            .unwrap();
        registry
            .register_application(registration(
                "app-solo",
                "tenant-solo",
                "cred-solo",
                "attempt-1",
            ))
            .unwrap();

        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();

        // The tenant owns app-solo now; claim it ALSO held a different application earlier.
        document["singleton_ever_owned"] = serde_json::json!({ "tenant-solo": "app-other" });

        let bytes = serde_json::to_vec(&document).unwrap();
        let resealed = SealedRegistrySnapshot {
            signature_hex: signer.sign_snapshot(&bytes),
            snapshot: bytes,
        };

        let error =
            ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::RestoreRevalidationFailed { ref detail }
                    if detail.contains("two applications over one lifetime")
            ),
            "{error:?}"
        );
    }

    /// A signed snapshot must include its lifetime ledger, even when that ledger is empty.
    #[test]
    fn a_snapshot_without_the_singleton_lifetime_field_refuses() {
        let registry = registry_with_one_application();
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        document
            .as_object_mut()
            .unwrap()
            .remove("singleton_ever_owned");
        let bytes = serde_json::to_vec(&document).unwrap();
        let resealed = SealedRegistrySnapshot {
            signature_hex: signer.sign_snapshot(&bytes),
            snapshot: bytes,
        };
        assert!(matches!(
            ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)),
            Err(TenancyError::RestoreRevalidationFailed { .. })
        ));
    }

    // -- refused commands must plant nothing ---------------------------------------

    /// A suspended application, ready for a reactivation attempt.
    fn suspended_registry() -> ApplicationRegistry {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Suspended,
            RecordedApprovals::none(),
            3_010,
        )
        .unwrap();
        registry
    }

    fn reactivate(
        registry: &mut ApplicationRegistry,
        role: RegistryRole,
        approvals: RecordedApprovals,
        credential: &str,
        at: u64,
    ) -> Result<(), TenancyError> {
        registry.transition(TransitionApplication {
            application: app("app-one"),
            to: ApplicationLifecycleState::Active,
            reason: TransitionReason::new("reviewed").unwrap(),
            approvals,
            actor_role: role,
            now: UnixSeconds(at),
            reactivation_credential: Some(cred(credential)),
            reactivation_rotation_window: None,
        })
    }

    /// The reported attack, through the ordinary typed path: an administrator whose approvals
    /// are insufficient. No role forgery is needed to reach it.
    #[test]
    fn a_reactivation_refused_for_missing_approvals_plants_no_credential() {
        let mut registry = suspended_registry();

        let error = reactivate(
            &mut registry,
            ADMIN,
            RecordedApprovals::none(),
            "cred-planted",
            3_020,
        )
        .unwrap_err();
        assert!(
            matches!(error, TenancyError::TransitionRequiresApprovals { .. }),
            "{error:?}"
        );

        // The refused attempt must have minted nothing. If it had, a later legitimate
        // reactivation would rotate the planted reference out through a window in which it
        // authenticates.
        assert!(
            registry
                .resolve_application(
                    &cred("cred-planted"),
                    Environment::Production,
                    UnixSeconds(4_000)
                )
                .is_err(),
            "a refused reactivation must leave no credential behind"
        );
    }

    #[test]
    fn a_reactivation_refused_for_an_incompetent_role_plants_no_credential() {
        let mut registry = suspended_registry();

        let error = reactivate(
            &mut registry,
            RegistryRole::Payer,
            two_approvals(),
            "cred-planted",
            3_020,
        )
        .unwrap_err();
        assert!(
            matches!(error, TenancyError::RoleNotCompetent { .. }),
            "{error:?}"
        );
        assert!(
            registry
                .resolve_application(
                    &cred("cred-planted"),
                    Environment::Production,
                    UnixSeconds(4_000)
                )
                .is_err()
        );
    }

    /// The end-to-end shape of the original attack: plant, then let a legitimate reactivation
    /// detonate it. With the mint gated, the planted reference never exists to be rotated out.
    #[test]
    fn a_credential_from_a_refused_reactivation_never_becomes_usable_later() {
        let mut registry = suspended_registry();
        let _ = reactivate(
            &mut registry,
            ADMIN,
            RecordedApprovals::none(),
            "cred-planted",
            3_020,
        );

        // A legitimate reactivation now happens.
        reactivate(
            &mut registry,
            ADMIN,
            two_approvals(),
            "cred-legitimate",
            3_030,
        )
        .unwrap();
        assert_eq!(
            registry.lifecycle_state(&app("app-one")),
            Some(ApplicationLifecycleState::Active)
        );

        // The legitimate credential works; the planted one was never minted.
        assert!(matches!(
            registry
                .resolve_application(
                    &cred("cred-legitimate"),
                    Environment::Production,
                    UnixSeconds(4_000)
                )
                .unwrap(),
            ResolutionOutcome::Resolved(_)
        ));
        assert!(
            registry
                .resolve_application(
                    &cred("cred-planted"),
                    Environment::Production,
                    UnixSeconds(4_000)
                )
                .is_err(),
            "the planted reference must not authenticate during the rotation window"
        );
    }

    /// Tombstoning a singleton tenant's application used to leave its ownership entry behind,
    /// producing a signed snapshot the registry's own restore refuses.
    #[test]
    fn tombstoning_a_singleton_tenants_application_leaves_a_restorable_snapshot() {
        let mut registry = registry_after_genesis();
        registry
            .register_tenant(
                tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
                ADMIN,
            )
            .unwrap();
        registry
            .register_application(registration(
                "app-solo",
                "tenant-solo",
                "cred-solo",
                "attempt-1",
            ))
            .unwrap();

        for (to, at) in [
            (ApplicationLifecycleState::Decommissioning, 3_000),
            (ApplicationLifecycleState::Tombstoned, 3_001),
        ] {
            registry
                .transition(TransitionApplication {
                    application: app("app-solo"),
                    to,
                    reason: TransitionReason::new("routine").unwrap(),
                    approvals: RecordedApprovals::none(),
                    actor_role: ADMIN,
                    now: UnixSeconds(at),
                    reactivation_credential: None,
                    reactivation_rotation_window: None,
                })
                .unwrap();
        }

        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer));
        assert!(
            restored.is_ok(),
            "the registry must not produce a snapshot it cannot restore: {:?}",
            restored.err()
        );
        assert!(restored.unwrap().is_reserved(&app("app-solo")));
    }

    /// Every state an application can legally reach, sealed and restored at each step.
    ///
    /// Finding 8 was a legal sequence producing a snapshot the registry's own restore rejected.
    /// Restore now also enforces record/history lifecycle agreement, which is a second chance
    /// for the same class of bug — so this walks the whole lifecycle rather than reasoning
    /// about it.
    #[test]
    fn every_reachable_lifecycle_state_seals_into_a_restorable_snapshot() {
        let signer = signer();
        let mut registry = registry_with_one_application();

        let steps: Vec<(ApplicationLifecycleState, RecordedApprovals, u64)> = vec![
            (
                ApplicationLifecycleState::InReview,
                RecordedApprovals::none(),
                3_000,
            ),
            (ApplicationLifecycleState::Active, two_approvals(), 3_001),
            (
                ApplicationLifecycleState::Restricted,
                RecordedApprovals::none(),
                3_002,
            ),
            (ApplicationLifecycleState::Active, two_approvals(), 3_003),
            (
                ApplicationLifecycleState::Suspended,
                RecordedApprovals::none(),
                3_004,
            ),
            (
                ApplicationLifecycleState::Decommissioning,
                RecordedApprovals::none(),
                3_006,
            ),
            (
                ApplicationLifecycleState::Tombstoned,
                RecordedApprovals::none(),
                3_007,
            ),
        ];

        // The starting state must round trip too.
        ApplicationRegistry::restore_sealed(&registry.seal(&signer).unwrap(), &verifying(&signer))
            .unwrap();

        for (to, approvals, at) in steps {
            transition_to(&mut registry, "app-one", to, approvals, at).unwrap();
            let sealed = registry.seal(&signer).unwrap();
            let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer));
            assert!(
                restored.is_ok(),
                "state {to} sealed into a snapshot restore rejects: {:?}",
                restored.err()
            );
            let restored = restored.unwrap();
            assert_eq!(
                restored.lifecycle_state(&app("app-one")),
                Some(to),
                "state {to} did not survive the round trip"
            );
        }
    }

    /// The same-tenant check used to read the predecessor's live record, so tombstoning — the
    /// exact stage the credential check was moved to survive — silently switched it off.
    #[test]
    fn a_same_tenant_succession_is_refused_even_after_the_predecessor_is_tombstoned() {
        let mut registry = registry_with_one_application();
        for (to, at) in [
            (ApplicationLifecycleState::Decommissioning, 3_000),
            (ApplicationLifecycleState::Tombstoned, 3_001),
        ] {
            transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
        }
        assert!(
            registry.application(&app("app-one")).is_none(),
            "record is gone"
        );

        let error = registry
            .register_successor(
                app("app-one"),
                RegisterApplication {
                    record: record_with(
                        "app-successor",
                        "tenant-one",
                        Environment::Production,
                        Some(app("app-one")),
                    ),
                    attempt: attempt("attempt-succ"),
                    credential: cred("cred-successor"),
                    credential_expires_at: None,
                    now: UnixSeconds(5_000),
                    actor_role: ADMIN,
                },
            )
            .unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::SuccessorMustNotReusePredecessorMaterial { what, .. }
                    if what.contains("owning tenant")
            ),
            "{error:?}"
        );
    }

    /// Succession has checks; ordinary registration must not be a way around them.
    #[test]
    fn ordinary_registration_refuses_a_record_carrying_a_provenance_link() {
        let mut registry = registry_with_one_application();
        let mut request = registration("app-two", "tenant-one", "cred-two", "attempt-2");
        request.record = record_with(
            "app-two",
            "tenant-one",
            Environment::Production,
            Some(app("app-one")),
        );

        let error = registry.register_application(request).unwrap_err();
        assert!(
            matches!(
                error,
                TenancyError::RecordMalformed {
                    field: "predecessor",
                    ..
                }
            ),
            "a caller must not claim provenance while skipping succession: {error:?}"
        );
    }

    #[test]
    fn registering_a_duplicate_tenant_refuses() {
        let mut registry = registry_with_one_application();
        let error = registry
            .register_tenant(tenant("tenant-one", TenantKind::Ordinary), ADMIN)
            .unwrap_err();
        assert!(
            matches!(error, TenancyError::TenantAlreadyExists { .. }),
            "{error:?}"
        );
    }

    // -- guarantee probes ------------------------------------------------------------------
    //
    // Each probe performs a forbidden act and then asserts the resulting state — never WHICH
    // error came back. Most probes read domain state directly. The restore probes below are
    // absence probes: `restore_sealed` constructs a fresh registry, so the forbidden state's
    // absence IS "no registry exists", and they assert that absence through the call's outcome
    // without ever reading the error's identity. The singleton-lifetime probe does the same for
    // its seal half: a refused seal produces no snapshot, and Err IS that absence.
    // `scripts/falsify_guards.py` reruns them with guards disabled: a probe that stays green
    // under a mutation proves the mutated line does not carry the guarantee, whatever its error
    // message claims. Error variants are error-message contracts and are proved by the ordinary
    // tests above, not here.

    /// The same attack after a suspension, which revokes the live credential.
    ///
    /// The unsuspended probe below is refused by the credential ledger even with both
    /// ownership guards gone, which made those guards look individually redundant. They are
    /// not: revoke the credential first and the ledger has nothing to object to, so the two
    /// guards are all that stand between the identifier and a new owner.
    #[test]
    fn probe_a_move_attempt_after_suspension_leaves_the_original_tenant() {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Suspended,
            RecordedApprovals::none(),
            3_010,
        )
        .unwrap();
        registry
            .register_tenant(tenant("tenant-two", TenantKind::Ordinary), ADMIN)
            .unwrap();

        // The attack. Its outcome is ignored; only the state afterwards matters.
        let _ = registry.register_application(registration(
            "app-one",
            "tenant-two",
            "cred-fresh",
            "attempt-move",
        ));

        assert_eq!(
            registry
                .application(&app("app-one"))
                .unwrap()
                .owning_tenant(),
            &tenant_id("tenant-one"),
            "a suspended application must still belong to the tenant that registered it"
        );
    }

    #[test]
    fn probe_a_move_attempt_leaves_the_application_with_its_original_tenant() {
        let mut registry = registry_with_one_application();
        registry
            .register_tenant(tenant("tenant-two", TenantKind::Ordinary), ADMIN)
            .unwrap();

        // The attack: re-register app-one under tenant-two. The outcome is deliberately
        // ignored; only the state afterwards matters.
        let _ = registry.register_application(registration(
            "app-one",
            "tenant-two",
            "cred-two",
            "attempt-2",
        ));

        assert_eq!(
            registry
                .application(&app("app-one"))
                .unwrap()
                .owning_tenant(),
            &tenant_id("tenant-one"),
            "the application must still belong to the tenant that registered it"
        );
    }

    /// The lifecycle detour through Suspended is load-bearing: suspension revokes the old
    /// credential epoch, so the re-registration's mint has no active epoch to stumble over and
    /// only the tombstone reservation stands between the identifier and reassignment.
    #[test]
    fn probe_a_reregistration_attempt_leaves_a_tombstoned_identifier_unassigned() {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);
        for (to, at) in [
            (ApplicationLifecycleState::Suspended, 3_010),
            (ApplicationLifecycleState::Decommissioning, 3_020),
            (ApplicationLifecycleState::Tombstoned, 3_021),
        ] {
            transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
        }

        let _ = registry.register_application(registration(
            "app-one",
            "tenant-one",
            "cred-fresh",
            "attempt-9",
        ));

        assert!(
            registry.application(&app("app-one")).is_none(),
            "a tombstoned identifier must hold no record"
        );
        assert!(registry.is_reserved(&app("app-one")));
    }

    #[test]
    fn probe_a_presuspension_credential_never_serves_again() {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Suspended,
            RecordedApprovals::none(),
            3_010,
        )
        .unwrap();

        // The attack: a reactivation that declares a rotation window. If suspension had not
        // revoked the old epoch, the mint would rotate it out and it would keep serving
        // through the window.
        let _ = registry.transition(TransitionApplication {
            application: app("app-one"),
            to: ApplicationLifecycleState::Active,
            reason: TransitionReason::new("reviewed").unwrap(),
            approvals: two_approvals(),
            actor_role: ADMIN,
            now: UnixSeconds(3_030),
            reactivation_credential: Some(cred("cred-rotated")),
            reactivation_rotation_window: Some(
                crate::credential::RotationWindow::declare(UnixSeconds(3_000), UnixSeconds(4_000))
                    .unwrap(),
            ),
        });

        assert!(
            !matches!(
                registry.resolve_application(
                    &cred("cred-one"),
                    Environment::Production,
                    UnixSeconds(3_040)
                ),
                Ok(ResolutionOutcome::Resolved(_) | ResolutionOutcome::Restricted(_))
            ),
            "the pre-suspension credential must never serve traffic again"
        );
    }

    #[test]
    fn probe_a_tombstoned_predecessor_gets_no_same_tenant_successor() {
        let mut registry = registry_with_one_application();
        for (to, at) in [
            (ApplicationLifecycleState::Decommissioning, 3_000),
            (ApplicationLifecycleState::Tombstoned, 3_001),
        ] {
            transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
        }

        let _ = registry.register_successor(
            app("app-one"),
            RegisterApplication {
                record: record_with(
                    "app-successor",
                    "tenant-one",
                    Environment::Production,
                    Some(app("app-one")),
                ),
                attempt: attempt("attempt-succ"),
                credential: cred("cred-successor"),
                credential_expires_at: None,
                now: UnixSeconds(5_000),
                actor_role: ADMIN,
            },
        );

        assert!(
            registry.application(&app("app-successor")).is_none(),
            "a successor under the predecessor's own tenant must not exist"
        );
    }

    #[test]
    fn probe_ordinary_registration_installs_no_record_with_a_provenance_link() {
        let mut registry = registry_with_one_application();
        let mut request = registration("app-two", "tenant-one", "cred-two", "attempt-2");
        request.record = record_with(
            "app-two",
            "tenant-one",
            Environment::Production,
            Some(app("app-one")),
        );

        let _ = registry.register_application(request);

        assert!(
            registry.application(&app("app-two")).is_none(),
            "a record carrying an unvalidated provenance link must not be installed"
        );
    }

    #[test]
    fn probe_a_refused_reactivation_binds_no_credential_reference() {
        let mut registry = suspended_registry();

        let _ = reactivate(
            &mut registry,
            ADMIN,
            RecordedApprovals::none(),
            "cred-planted",
            3_020,
        );

        assert_eq!(
            registry.lifecycle_state(&app("app-one")),
            Some(ApplicationLifecycleState::Suspended),
            "the refused reactivation must not have changed state"
        );
        // Direct ledger state — the same fact `resolve_application` would walk to — rather than
        // the resolution call's outcome: the planted reference must be bound to nothing.
        assert!(
            registry
                .credentials
                .binding(&cred("cred-planted"))
                .is_none(),
            "the planted reference must be bound to nothing"
        );
    }

    /// Absence probe: `restore_sealed` constructs a fresh registry, so the forbidden state's
    /// absence IS "no registry exists". The probe reads that absence from the call's outcome
    /// and never reads which error refused.
    #[test]
    fn probe_a_snapshot_signed_by_a_foreign_key_never_becomes_a_registry() {
        let registry = registry_with_one_application();
        let foreign = crate::snapshot::RegistrySnapshotSigner::from_custody_secret([9u8; 32]);
        let sealed = registry.seal(&foreign).unwrap();

        assert!(
            ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer())).is_err(),
            "bytes the configured key never signed must not become a live registry"
        );
    }

    /// Everything except the record's own `application` field is aliased consistently — the
    /// history, the credential epochs, the reference bindings — so the record/key disagreement
    /// is the ONLY defect, and the guard that compares them is the only line that can refuse.
    ///
    /// Absence probe: the forbidden state's absence IS "no registry exists", read from the
    /// call's outcome; which error refused is never read.
    #[test]
    fn probe_a_snapshot_with_a_disagreeing_map_key_never_becomes_a_registry() {
        let registry = registry_with_one_application();
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();

        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        let record = document["applications"]["app-one"].clone();
        document["applications"]
            .as_object_mut()
            .unwrap()
            .remove("app-one");
        document["applications"]["app-alias"] = record;
        let mut history = document["histories"]["app-one"].clone();
        history["application"] = serde_json::json!("app-alias");
        for transition in history["transitions"].as_array_mut().into_iter().flatten() {
            transition["application"] = serde_json::json!("app-alias");
        }
        document["histories"]
            .as_object_mut()
            .unwrap()
            .remove("app-one");
        document["histories"]["app-alias"] = history;
        let mut epochs = document["credentials"]["epochs"]["app-one"].clone();
        for epoch in epochs
            .as_object_mut()
            .into_iter()
            .flat_map(|map| map.values_mut())
        {
            epoch["application"] = serde_json::json!("app-alias");
        }
        document["credentials"]["epochs"]
            .as_object_mut()
            .unwrap()
            .remove("app-one");
        document["credentials"]["epochs"]["app-alias"] = epochs;
        for binding in document["credentials"]["bindings"]
            .as_object_mut()
            .into_iter()
            .flat_map(|map| map.values_mut())
        {
            if binding["application"] == serde_json::json!("app-one") {
                binding["application"] = serde_json::json!("app-alias");
            }
        }
        let bytes = serde_json::to_vec(&document).unwrap();
        let resealed = SealedRegistrySnapshot {
            signature_hex: signer.sign_snapshot(&bytes),
            snapshot: bytes,
        };

        assert!(
            ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).is_err(),
            "a snapshot whose map key disagrees with its record must not become a registry"
        );
    }

    /// Absence probe: the forbidden state's absence IS "no registry exists", read from the
    /// call's outcome; which error refused is never read.
    #[test]
    fn probe_a_snapshot_with_a_forged_former_tenant_never_becomes_a_registry() {
        let mut registry = registry_with_one_application();
        for (to, at) in [
            (ApplicationLifecycleState::Decommissioning, 3_000),
            (ApplicationLifecycleState::Tombstoned, 3_001),
        ] {
            transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
        }
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();

        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        document["tombstoned_tenant"]["app-one"] = serde_json::json!("tenant-invented");
        let bytes = serde_json::to_vec(&document).unwrap();
        let resealed = SealedRegistrySnapshot {
            signature_hex: signer.sign_snapshot(&bytes),
            snapshot: bytes,
        };

        assert!(
            ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).is_err(),
            "a snapshot recording a former tenant it does not hold must not become a registry"
        );
    }

    /// Absence probe: the forbidden state's absence IS "no registry exists", read from the
    /// call's outcome; which error refused is never read.
    #[test]
    fn probe_a_snapshot_with_a_serving_app_and_no_active_credential_never_becomes_a_registry() {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();

        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        for epoch in document["credentials"]["epochs"]["app-one"]
            .as_object_mut()
            .into_iter()
            .flat_map(|epochs| epochs.values_mut())
        {
            epoch["state"] = serde_json::json!("revoked");
        }
        let bytes = serde_json::to_vec(&document).unwrap();
        let resealed = SealedRegistrySnapshot {
            signature_hex: signer.sign_snapshot(&bytes),
            snapshot: bytes,
        };

        assert!(
            ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).is_err(),
            "a serving application with no active credential must not restore"
        );
    }

    /// The singleton "exactly one application" bound, attacked on all three enforcement
    /// points in one probe.
    ///
    /// Upper bound, over the tenant's lifetime: tombstone the singleton's application and
    /// attempt a second registration under it. The registry must still hold exactly the
    /// original application — resolvable, as tombstoned — and no record for the second.
    ///
    /// Restart bound, the same upper bound across the persistence boundary: seal the
    /// tombstoned state, rehydrate a fresh registry from the sealed bytes, and attempt the
    /// second registration AGAIN against the restored registry. The refusal must come from
    /// the persisted lifetime record, not from anything still in memory: the restored
    /// registry must hold no second application and still resolve exactly the original.
    ///
    /// Lower bound, at the persistence boundary: a singleton tenant that never received its
    /// application must yield no snapshot at all. This half is an absence probe: a refused
    /// seal constructs nothing, so reading the call's Err IS asserting the snapshot's
    /// absence; which error refused is never read.
    #[test]
    fn probe_singleton_tenants_get_exactly_one_application_over_their_lifetime() {
        let mut registry = registry_after_genesis();
        registry
            .register_tenant(
                tenant("tenant-solo", TenantKind::SystemCreatedSingleton),
                ADMIN,
            )
            .unwrap();
        registry
            .register_application(registration(
                "app-solo",
                "tenant-solo",
                "cred-solo",
                "attempt-1",
            ))
            .unwrap();
        for (to, at) in [
            (ApplicationLifecycleState::Decommissioning, 3_000),
            (ApplicationLifecycleState::Tombstoned, 3_001),
        ] {
            transition_to(&mut registry, "app-solo", to, RecordedApprovals::none(), at).unwrap();
        }

        // Attack the upper bound: a second application over the tenant's lifetime. Its
        // outcome is ignored; only the state afterwards matters.
        let _ = registry.register_application(registration(
            "app-second",
            "tenant-solo",
            "cred-second",
            "attempt-2",
        ));

        assert!(
            registry.application(&app("app-second")).is_none(),
            "a second application must not be installed over the tenant's lifetime"
        );
        assert!(
            matches!(
                registry.resolve_application(
                    &cred("cred-solo"),
                    Environment::Production,
                    UnixSeconds(4_000)
                ),
                Ok(ResolutionOutcome::Tombstoned { application })
                    if application == app("app-solo")
            ),
            "the registry must still resolve exactly the original application"
        );

        // Attack the restart bound: the lifetime record must outlive seal/restore. Rehydrate
        // a fresh registry from the sealed bytes and repeat the attack against it; only the
        // persisted record can refuse there, because nothing else carried over.
        let sealed = registry.seal(&signer()).unwrap();
        let mut restarted =
            ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer())).unwrap();
        let _ = restarted.register_application(registration(
            "app-after-restart",
            "tenant-solo",
            "cred-after-restart",
            "attempt-3",
        ));

        assert!(
            restarted.application(&app("app-after-restart")).is_none(),
            "a second application must not be installed after a restart either"
        );
        assert!(
            matches!(
                restarted.resolve_application(
                    &cred("cred-solo"),
                    Environment::Production,
                    UnixSeconds(4_000)
                ),
                Ok(ResolutionOutcome::Tombstoned { application })
                    if application == app("app-solo")
            ),
            "the restarted registry must still resolve exactly the original application"
        );

        // Attack the lower bound: a singleton tenant that never received its application.
        let mut awaiting = registry_after_genesis();
        awaiting
            .register_tenant(
                tenant("tenant-lonely", TenantKind::SystemCreatedSingleton),
                ADMIN,
            )
            .unwrap();
        assert!(
            awaiting.seal(&signer()).is_err(),
            "no snapshot may exist while a singleton tenant still awaits its one application"
        );
    }

    fn reseal_document(
        signer: &crate::snapshot::RegistrySnapshotSigner,
        document: serde_json::Value,
    ) -> SealedRegistrySnapshot {
        let bytes = serde_json::to_vec(&document).unwrap();
        SealedRegistrySnapshot {
            signature_hex: signer.sign_snapshot(&bytes),
            snapshot: bytes,
        }
    }

    fn restore_error_detail(error: TenancyError) -> String {
        match error {
            TenancyError::RestoreRevalidationFailed { detail } => detail,
            other => panic!("expected restore revalidation, got {other:?}"),
        }
    }

    /// Seal vs restore mismatch: a singleton tenant with no live owner and no lifetime
    /// entry is legal in memory but cannot be sealed. Restore must refuse the same state
    /// when it arrives as a correctly signed snapshot.
    #[test]
    fn remediation_idten_05_restore_refuses_unfulfilled_singleton() {
        let registry = registry_with_one_application();
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        document["tenants"]["tenant-awaiting"] = serde_json::to_value(tenant(
            "tenant-awaiting",
            TenantKind::SystemCreatedSingleton,
        ))
        .unwrap();
        let resealed = reseal_document(&signer, document);

        let error =
            ApplicationRegistry::restore_sealed(&resealed, &verifying(&signer)).unwrap_err();
        let detail = restore_error_detail(error);
        assert!(
            detail.contains("tenant-awaiting")
                && (detail.contains("no application") || detail.contains("await")),
            "{detail}"
        );
    }

    #[test]
    fn remediation_idten_05_restore_refuses_self_or_same_tenant_successor() {
        let signer = signer();

        let mut self_named = registry_with_one_application();
        transition_to(
            &mut self_named,
            "app-one",
            ApplicationLifecycleState::Decommissioning,
            RecordedApprovals::none(),
            3_000,
        )
        .unwrap();
        let sealed = self_named.seal(&signer).unwrap();
        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        document["applications"]["app-one"]["predecessor"] = serde_json::json!("app-one");
        let error = ApplicationRegistry::restore_sealed(
            &reseal_document(&signer, document),
            &verifying(&signer),
        )
        .unwrap_err();
        let detail = restore_error_detail(error);
        assert!(
            detail.contains("identifier") || detail.contains("app-one"),
            "{detail}"
        );

        let mut same_tenant = registry_with_one_application();
        same_tenant
            .register_application(registration(
                "app-two",
                "tenant-one",
                "cred-two",
                "attempt-2",
            ))
            .unwrap();
        transition_to(
            &mut same_tenant,
            "app-one",
            ApplicationLifecycleState::Decommissioning,
            RecordedApprovals::none(),
            3_000,
        )
        .unwrap();
        let sealed = same_tenant.seal(&signer).unwrap();
        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        document["applications"]["app-two"]["predecessor"] = serde_json::json!("app-one");
        let error = ApplicationRegistry::restore_sealed(
            &reseal_document(&signer, document),
            &verifying(&signer),
        )
        .unwrap_err();
        let detail = restore_error_detail(error);
        assert!(
            detail.contains("owning tenant") || detail.contains("tenant-one"),
            "{detail}"
        );
    }

    #[test]
    fn remediation_idten_05_ordinary_terminal_round_trip() {
        let mut registry = registry_with_one_application();
        for (to, at) in [
            (ApplicationLifecycleState::Decommissioning, 3_000),
            (ApplicationLifecycleState::Tombstoned, 3_001),
        ] {
            transition_to(&mut registry, "app-one", to, RecordedApprovals::none(), at).unwrap();
        }
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();
        assert!(restored.is_reserved(&app("app-one")));
        assert_eq!(restored.seal(&signer).unwrap(), sealed);
    }

    fn registry_after_reactivation() -> ApplicationRegistry {
        registry_after_reactivation_to(ApplicationLifecycleState::Active)
    }

    fn registry_after_reactivation_to(to: ApplicationLifecycleState) -> ApplicationRegistry {
        let mut registry = registry_with_one_application();
        activate(&mut registry, "app-one", 3_000);
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Suspended,
            RecordedApprovals::none(),
            3_010,
        )
        .unwrap();
        registry
            .transition(TransitionApplication {
                application: app("app-one"),
                to,
                reason: TransitionReason::new("reviewed").unwrap(),
                approvals: two_approvals(),
                actor_role: ADMIN,
                now: UnixSeconds(3_030),
                reactivation_credential: Some(cred("cred-rotated")),
                reactivation_rotation_window: None,
            })
            .unwrap();
        registry
    }

    fn last_reactivation_epoch_signal(document: &mut serde_json::Value) -> &mut serde_json::Value {
        document["histories"]["app-one"]["transitions"]
            .as_array_mut()
            .unwrap()
            .last_mut()
            .unwrap()
            .get_mut("credential_epoch")
            .unwrap()
    }

    /// Valid signature, one isolated inconsistency: the reactivation still names the original
    /// epoch rather than the distinct mint that live publication recorded.
    /// IDTEN-05 (independent review): suspend -> reactivate (epoch 2 minted) -> suspend again
    /// (epoch 2 revoked). A validly signed snapshot that flips epoch 2 back to active while the
    /// lifecycle stays suspended must be refused; the untouched snapshot round-trips.
    #[test]
    fn remediation_idten_05_restore_refuses_active_epoch_under_suspension() {
        let mut registry = registry_after_reactivation();
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Suspended,
            RecordedApprovals::none(),
            3_040,
        )
        .unwrap();
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        assert!(ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).is_ok());

        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        let epochs = document["credentials"]["epochs"]["app-one"]
            .as_object_mut()
            .unwrap();
        let highest = epochs.keys().max().cloned().unwrap();
        assert_eq!(epochs[&highest]["state"], serde_json::json!("revoked"));
        epochs.get_mut(&highest).unwrap()["state"] = serde_json::json!("active");
        let error = ApplicationRegistry::restore_sealed(
            &reseal_document(&signer, document),
            &verifying(&signer),
        )
        .unwrap_err();
        let detail = restore_error_detail(error);
        assert!(
            detail.contains("suspended") && detail.contains("active"),
            "{detail}"
        );
    }

    #[test]
    fn remediation_idten_05_restore_refuses_reactivation_without_distinct_minted_epoch() {
        let registry = registry_after_reactivation();
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        *last_reactivation_epoch_signal(&mut document) = serde_json::json!({"new-epoch-minted": 1});
        let error = ApplicationRegistry::restore_sealed(
            &reseal_document(&signer, document),
            &verifying(&signer),
        )
        .unwrap_err();
        let detail = restore_error_detail(error);
        assert!(
            detail.contains("distinct")
                || detail.contains("created at")
                || detail.contains("epoch 1"),
            "{detail}"
        );
    }

    #[test]
    fn remediation_idten_05_restore_refuses_unnamed_new_epoch_minted_signal() {
        let registry = registry_after_reactivation();
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        let mut document: serde_json::Value = serde_json::from_slice(&sealed.snapshot).unwrap();
        *last_reactivation_epoch_signal(&mut document) = serde_json::json!("new-epoch-minted");
        assert!(
            ApplicationRegistry::restore_sealed(
                &reseal_document(&signer, document),
                &verifying(&signer),
            )
            .is_err(),
            "the previous incomplete unit token must not restore"
        );
    }

    #[test]
    fn remediation_idten_05_reactivation_round_trip() {
        let signer = signer();
        for to in [
            ApplicationLifecycleState::Active,
            ApplicationLifecycleState::Restricted,
        ] {
            let registry = registry_after_reactivation_to(to);
            let sealed = registry.seal(&signer).unwrap();
            let restored =
                ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();
            assert_eq!(restored.lifecycle_state(&app("app-one")), Some(to));
            assert_eq!(restored.seal(&signer).unwrap(), sealed);
            let outcome = restored
                .resolve_application(
                    &cred("cred-rotated"),
                    Environment::Production,
                    UnixSeconds(4_000),
                )
                .unwrap();
            match to {
                ApplicationLifecycleState::Active => {
                    assert!(matches!(outcome, ResolutionOutcome::Resolved(_)));
                }
                ApplicationLifecycleState::Restricted => {
                    assert!(matches!(outcome, ResolutionOutcome::Restricted(_)));
                }
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn remediation_idten_05_valid_different_tenant_successor_round_trip() {
        let mut registry = registry_with_one_application();
        registry
            .register_tenant(tenant("tenant-two", TenantKind::Ordinary), ADMIN)
            .unwrap();
        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Decommissioning,
            RecordedApprovals::none(),
            3_000,
        )
        .unwrap();
        registry
            .register_successor(
                app("app-one"),
                RegisterApplication {
                    record: record_with(
                        "app-successor",
                        "tenant-two",
                        Environment::Production,
                        Some(app("app-one")),
                    ),
                    attempt: attempt("attempt-succ"),
                    credential: cred("cred-successor"),
                    credential_expires_at: None,
                    now: UnixSeconds(5_000),
                    actor_role: ADMIN,
                },
            )
            .unwrap();
        let signer = signer();
        let sealed = registry.seal(&signer).unwrap();
        let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();
        assert_eq!(
            restored
                .application(&app("app-successor"))
                .unwrap()
                .owning_tenant(),
            &tenant_id("tenant-two")
        );
        assert_eq!(
            restored
                .application(&app("app-one"))
                .unwrap()
                .owning_tenant(),
            &tenant_id("tenant-one")
        );
        assert_eq!(restored.seal(&signer).unwrap(), sealed);

        transition_to(
            &mut registry,
            "app-one",
            ApplicationLifecycleState::Tombstoned,
            RecordedApprovals::none(),
            3_001,
        )
        .unwrap();
        let sealed = registry.seal(&signer).unwrap();
        let restored = ApplicationRegistry::restore_sealed(&sealed, &verifying(&signer)).unwrap();
        assert!(restored.is_reserved(&app("app-one")));
        assert_eq!(
            restored
                .application(&app("app-successor"))
                .unwrap()
                .predecessor(),
            Some(&app("app-one"))
        );
        assert_eq!(restored.seal(&signer).unwrap(), sealed);
    }
}
