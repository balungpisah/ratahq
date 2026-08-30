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
//! - **A system-created singleton tenant owns exactly one application.**
//! - **A successor inherits nothing.** Not credentials, not attempt coordinates. The
//!   predecessor link is provenance and confers no authority.
//! - **Reactivation mints a real credential epoch.** `ratahq-lifecycle` can only take the
//!   caller's word that a new epoch exists; the registry holds the ledger, so here the epoch is
//!   minted as part of the transition or the transition does not happen.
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
//! - **No genesis ceremony.** `stageGenesisRegistry` needs an Authority-module capability and a
//!   root transition context, and neither module exists. There is no quarantine, no visibility
//!   pointer, and no handoff here; the first registration is an ordinary one.
//! - **No persistence, no revision race, no concurrency.** One process's memory. The
//!   contract's strong-consistency promise is a property of a store, and there is none.
//! - **No quota enforcement.** Ceilings are recorded and readable; nothing meters against them.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};

use crate::{
    credential::{CredentialLedger, MintRequest, RotationWindow},
    domain::{
        ApplicationId, ApplicationLifecycleState, AttemptId, ConsequenceClass, CredentialEpoch,
        CredentialReference, Environment, IntegrationCapabilityId, PolicyVersion, QuotaClass,
        RegistryRole, TenantId, TenantKind, UnixSeconds,
    },
    error::TenancyError,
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
#[derive(Debug, Default)]
pub struct ApplicationRegistry {
    tenants: BTreeMap<TenantId, TenantRecord>,
    applications: BTreeMap<ApplicationId, ApplicationRecord>,
    histories: BTreeMap<ApplicationId, LifecycleHistory>,
    credentials: CredentialLedger,
    /// Identifiers permanently reserved. Never removed, never reassigned.
    tombstones: BTreeSet<ApplicationId>,
    /// Attempt coordinate to content digest, for idempotent replay.
    attempts: BTreeMap<AttemptId, String>,
    /// Which application a system-created singleton tenant owns.
    singleton_owner: BTreeMap<TenantId, ApplicationId>,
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

    // -- tenants -------------------------------------------------------------------------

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
    /// cardinality, then capacity. Ownership is checked before "already exists" so that an
    /// attempt to move an application reports *why* it was refused rather than the less
    /// specific fact that the identifier is taken.
    pub fn register_application(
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

        if self.tombstones.contains(&application) {
            return Err(TenancyError::IdentifierReserved { application });
        }

        let digest = digest_of([
            "register-application",
            application.as_str(),
            record.owning_tenant().as_str(),
            record.environment().as_token(),
            credential.as_str(),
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

        if self.applications.len() >= MAX_APPLICATIONS {
            return Err(TenancyError::RegistryCapacityExhausted {
                what: "applications",
                limit: MAX_APPLICATIONS,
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
            self.credentials.mint(MintRequest {
                application: application.clone(),
                environment,
                reference,
                created_at: now,
                expires_at: None,
                rotation_window: reactivation_rotation_window,
            })?;
            CredentialEpochSignal::NewEpochMinted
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
            if self.tombstones.len() >= MAX_TOMBSTONES {
                return Err(TenancyError::RegistryCapacityExhausted {
                    what: "tombstones",
                    limit: MAX_TOMBSTONES,
                });
            }
            // The record's configuration and secrets go; the identifier's reservation stays.
            self.applications.remove(&application);
            self.tombstones.insert(application);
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

        if !matches!(
            predecessor_state,
            ApplicationLifecycleState::Decommissioning | ApplicationLifecycleState::Tombstoned
        ) {
            return Err(TenancyError::SuccessorRequiresRetiredPredecessor {
                predecessor,
                state: predecessor_state,
            });
        }

        if request.record.predecessor() != Some(&predecessor) {
            return Err(TenancyError::SuccessorMustNotReusePredecessorMaterial {
                predecessor,
                what: "provenance link, which must name the predecessor exactly",
            });
        }

        if request.record.application() == &predecessor {
            return Err(TenancyError::SuccessorMustNotReusePredecessorMaterial {
                predecessor,
                what: "identifier",
            });
        }

        // A reference already bound to the predecessor would be refused by the ledger anyway;
        // refusing here names succession as the reason rather than leaving the caller to infer
        // it from a sharing refusal.
        if let Some(record) = self.applications.get(&predecessor)
            && record.credential_references().contains(&request.credential)
        {
            return Err(TenancyError::SuccessorMustNotReusePredecessorMaterial {
                predecessor,
                what: "credential reference",
            });
        }

        self.register_application(request)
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
            .ok_or_else(|| TenancyError::NoActiveCredential {
                application: self
                    .credentials
                    .binding(credential)
                    .map(|binding| binding.application().clone())
                    .unwrap_or_else(application_unbound),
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
    pub fn seal(
        &self,
        signer: &RegistrySnapshotSigner,
    ) -> Result<SealedRegistrySnapshot, TenancyError> {
        let document = RegistrySnapshotDocument {
            tenants: self.tenants.clone(),
            applications: self.applications.clone(),
            histories: self.histories.clone(),
            credentials: self.credentials.clone(),
            tombstones: self.tombstones.clone(),
            attempts: self.attempts.clone(),
            singleton_owner: self.singleton_owner.clone(),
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
        } = document;

        for (id, record) in &applications {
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
            if !histories.contains_key(id) {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!("application {id} has no lifecycle history"),
                });
            }
        }

        for id in histories.keys() {
            if !applications.contains_key(id) && !tombstones.contains(id) {
                return Err(TenancyError::RestoreRevalidationFailed {
                    detail: format!(
                        "lifecycle history {id} belongs to no live or tombstoned application"
                    ),
                });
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

        Ok(Self {
            tenants,
            applications,
            histories,
            credentials,
            tombstones,
            attempts,
            singleton_owner,
        })
    }

    // -- internals -----------------------------------------------------------------------

    /// Has this attempt been seen? `Ok(Some(_))` is an idempotent replay of the same content.
    fn replay(&self, attempt: &AttemptId, digest: &str) -> Result<Option<()>, TenancyError> {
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
}

fn replay_identifier((): (), application: ApplicationId) -> ApplicationId {
    application
}

/// The identifier a refusal names when the presented reference was never bound at all.
///
/// A reference the registry has never seen belongs to no application, so there is no real
/// identifier to report. This literal cannot collide with a canonical identifier: it contains a
/// space, which `validate_identifier` refuses.
fn application_unbound() -> ApplicationId {
    #[allow(clippy::expect_used)]
    ApplicationId::new("unbound-credential-reference")
        .expect("the literal is a canonical identifier")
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

    /// A registry holding one ordinary tenant and one registered application.
    fn registry_with_one_application() -> ApplicationRegistry {
        let mut registry = ApplicationRegistry::new();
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
        let mut registry = ApplicationRegistry::new();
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
        assert_eq!(registry.application_count(), 2);
    }

    #[test]
    fn registering_into_an_unknown_tenant_refuses() {
        let mut registry = ApplicationRegistry::new();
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
            1,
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
        assert_eq!(registry.application_count(), 1);
    }

    #[test]
    fn only_a_registry_administrator_may_register() {
        let mut registry = ApplicationRegistry::new();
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
        let mut registry = ApplicationRegistry::new();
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
            matches!(error, TenancyError::NoActiveCredential { .. }),
            "{error:?}"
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
        assert!(
            matches!(
                error,
                TenancyError::CredentialSharedAcrossApplications { .. }
            ),
            "the ledger refuses the shared reference: {error:?}"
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
        let mut registry = ApplicationRegistry::new();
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
        document["tenants"] = serde_json::json!({});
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
        let mut registry = ApplicationRegistry::new();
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
}
