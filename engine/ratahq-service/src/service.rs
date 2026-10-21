//! The owning service.
//!
//! [`RataHqService`] holds the only [`IdentityRegister`], [`SessionAuthority`] and
//! [`PolicyDecisionPoint`] in the system, together with the
//! [`ConstitutionalBootstrap`] and every signing key. None of them is reachable from outside.
//!
//! # The pipeline
//!
//! Every privileged command runs through `admit`, in this fixed order:
//!
//! 1. the presented session is verified by the session authority;
//! 2. the verified subject binding is looked up in the service's own
//!    [`PrincipalDirectory`] — the caller's request is never consulted for who the actor is;
//! 3. the enrolled role is checked against the roles the command models as competent;
//! 4. an authorization decision is taken for the derived actor;
//! 5. the permit is admitted, which revalidates it and borrows the decision point for the rest
//!    of the effect;
//! 6. only then is a [`RoleCapability`] minted from the held bootstrap, for the enrolled role;
//! 7. the identity command runs with that capability, inside the permit's life.
//!
//! There is no ordering in which a caller can supply a role, and no accessor that hands one
//! out. Steps 5 and 6 cannot be reordered: the capability does not exist until the permit has
//! been admitted.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use ratahq_authn::domain::UnixSeconds;
use ratahq_authn::{
    AssuranceCatalog, RevocationCause,
    domain::SubjectBindingHandle,
    fact::AuthenticationFact,
    provider::ProviderRouteRegistry,
    session::{IssuedSession, SessionAuthority, SessionId, VerifiedSession},
};
use ratahq_authz::{
    decision::{Authorization, DecisionRequest, PermitToAct},
    domain::{
        ActionId, ApplicationId, ContextEpoch, ObligationId, PolicyVersion, PurposeId,
        ResourceClass, ResourceInstance, TenantId,
    },
    pdp::PolicyDecisionPoint,
};
use ratahq_engine::{OperatorPrincipal, SubjectId};
use ratahq_tenancy::{
    GenesisPlanDigest, GenesisRegistryPlan,
    domain::{ApplicationLifecycleState, AttemptId, RegistryRole},
    registry::ApplicationRegistry,
};

use ratahq_identity::{
    capability::{ConstitutionalBootstrap, RoleCapability},
    domain::HandleDerivationKey,
    event::IdentityActorRole,
    register::IdentityRegister,
};

use crate::{
    client_auth::{ClientAuthAuthority, ClientAuthState},
    custody::{ConsumerHistoryCursorMac, CustodyMaterial, ServiceCustody},
    directory::{EnrolledPrincipal, PrincipalDirectory},
    directory_snapshot::SealedDirectorySnapshot,
    error::ServiceError,
};

/// The identity of one RUNNING instance of the service, supplied by the operator.
///
/// Two services started from identical custody secrets are the same key authority. They are
/// still two running instances, and their maintenance tokens must not be interchangeable — so
/// the token is bound to a digest over the key authority AND this identifier, and the
/// administration check compares against that instance-bound value.
///
/// # What this type does and does not hold
///
/// The code holds one half of the guarantee exactly: DISTINCT instance ids over identical
/// custody secrets derive distinct token bindings, because distinct inputs to the digest
/// cannot collide. It cannot hold the other half — that two deployments were actually handed
/// DISTINCT ids. Two instances configured with the same id and the same secrets still share a
/// token, and nothing in this process can observe that. Instance-id uniqueness is
/// deployment-held; see the crate documentation's residual-floor section.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstanceId(String);

impl InstanceId {
    /// Build an instance id, refusing one that names nothing.
    ///
    /// An empty or whitespace-only id contributes nothing to the token binding — every
    /// instance would derive the same binding, which is precisely the shared-token defect
    /// this type exists to make configurable away. The id must be unique per running
    /// instance; enforcing that uniqueness is the deployment's work, not this type's.
    pub fn new(id: impl Into<String>) -> Result<Self, ServiceError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(ServiceError::StartRefused {
                detail: "the instance id is empty; it must name this running instance, and \
                         must be unique per running instance"
                    .to_owned(),
            });
        }
        Ok(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One local operator approval fixed in startup configuration before durable genesis can run.
///
/// This is deliberately configuration, not an external-custody claim: it proves only that the
/// caller of [`crate::persistence::PersistedService::genesis`] submitted the exact attempt and
/// complete tenancy plan selected by the local operator at startup. Fields are private and the
/// digest is computed by the checked constructor, so neither coordinate can be substituted after
/// configuration is built.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalGenesisApproval {
    attempt: AttemptId,
    plan_digest: GenesisPlanDigest,
}

impl LocalGenesisApproval {
    /// Approve exactly `attempt` and the complete canonical digest of `plan`.
    pub fn new(attempt: AttemptId, plan: &GenesisRegistryPlan) -> Result<Self, ServiceError> {
        Ok(Self {
            attempt,
            plan_digest: plan.canonical_digest()?,
        })
    }

    pub fn attempt(&self) -> &AttemptId {
        &self.attempt
    }

    pub fn plan_digest(&self) -> &GenesisPlanDigest {
        &self.plan_digest
    }
}

/// Everything the service needs to start. All of it is operator-supplied configuration; none of
/// it comes from an artifact the service later reads.
pub struct ServiceConfig {
    pub operator: OperatorPrincipal,
    /// The identity of this running instance, bound into the maintenance token at start.
    ///
    /// Must be unique per running instance. Two services started from identical custody
    /// secrets derive distinct maintenance tokens exactly when their instance ids differ;
    /// the uniqueness of the ids themselves is deployment-held — see [`InstanceId`].
    pub instance_id: InstanceId,
    /// The tenant and application enrolment and withdrawal are authorized against.
    ///
    /// The principal directory is service-wide: an enrolment is not about any one tenant's
    /// application, so there was no target to compare and those commands checked neither
    /// dimension — a permit for *any* tenant authorized them. Naming the control scope in
    /// configuration gives them one without inventing policy the contracts do not state.
    pub control_scope: (TenantId, ApplicationId),
    /// The optional, exact local approval that permits this startup to perform durable genesis.
    ///
    /// `None` is appropriate for a service that will not initialize a durable registry. It makes
    /// [`crate::persistence::PersistedService::genesis`] refuse before staging any candidate.
    pub local_genesis_approval: Option<LocalGenesisApproval>,
    pub handle_key: HandleDerivationKey,
    pub custody: CustodyMaterial,
    /// The governed contextual-evidence serving catalog: parameter sets, room declarations,
    /// moderation policies, packs, mapping sets, and trusted signers for the derivation
    /// routes. Empty disables the boundary — its routes then refuse as unconfigured.
    pub contextual_evidence: crate::contextual_evidence::ContextualEvidenceCatalog,
    pub assurance_catalog: AssuranceCatalog,
    pub max_authentication_fact_age_seconds: u64,
    pub provider_routes: ProviderRouteRegistry,
}

/// Runtime retention for committed business history and registration archives.  Keeping this
/// deployment knob outside the sealed authority avoids rewriting old snapshots while still
/// validating it before a service can accept writes.  A missing value uses the reviewed one-year
/// default; invalid or overlong values fail closed at startup.
pub(crate) fn configured_business_history_retention_seconds() -> Result<u64, ServiceError> {
    let Some(raw) = std::env::var_os("RATAHQ_HISTORY_RETENTION_SECONDS") else {
        return Ok(ratahq_store::DEFAULT_BUSINESS_HISTORY_RETENTION_SECONDS);
    };
    let raw = raw.to_str().ok_or_else(|| ServiceError::StartRefused {
        detail: "RATAHQ_HISTORY_RETENTION_SECONDS must be ASCII decimal seconds".to_owned(),
    })?;
    let seconds = raw.parse::<u64>().map_err(|_| ServiceError::StartRefused {
        detail: "RATAHQ_HISTORY_RETENTION_SECONDS must be decimal seconds".to_owned(),
    })?;
    if seconds == 0 || seconds > ratahq_store::MAX_BUSINESS_HISTORY_RETENTION_SECONDS {
        return Err(ServiceError::StartRefused {
            detail: format!(
                "RATAHQ_HISTORY_RETENTION_SECONDS must be between 1 and {}",
                ratahq_store::MAX_BUSINESS_HISTORY_RETENTION_SECONDS
            ),
        });
    }
    Ok(seconds)
}

impl std::fmt::Debug for ServiceConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ServiceConfig")
            .field(
                "max_authentication_fact_age_seconds",
                &self.max_authentication_fact_age_seconds,
            )
            .finish_non_exhaustive()
    }
}

/// The shape of the permission being asked about, minus the actor.
///
/// The actor is deliberately absent: the service fills it in from the verified session. A
/// caller cannot name one, because this type has no field for one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestedPermission {
    pub tenant: TenantId,
    pub application: ApplicationId,
    pub resource_class: ResourceClass,
    pub resource_instance: ResourceInstance,
    pub action: ActionId,
    pub purpose: PurposeId,
    pub context_epoch: ContextEpoch,
    pub expected_policy_version: Option<PolicyVersion>,
}

/// Authenticated actor plus the decision request the service will ask about.
///
/// Built only after session verification and directory lookup. The actor and certainty come
/// from enrolment; every other decision dimension is copied from the caller-supplied permission
/// shape, which has no actor field. Domain-specific competence checks, registry-role
/// translation, capability minting, and control-scope targeting stay at the command that uses
/// this context — this type does not become a command-framework abstraction.
struct AuthorizationContext {
    principal: EnrolledPrincipal,
    request: DecisionRequest,
}

impl AuthorizationContext {
    fn bind(principal: EnrolledPrincipal, permission: &RequestedPermission) -> Self {
        Self {
            request: DecisionRequest {
                actor: principal.authz_actor.clone(),
                actor_certainty: principal.certainty,
                tenant: permission.tenant.clone(),
                application: permission.application.clone(),
                resource_class: permission.resource_class.clone(),
                resource_instance: permission.resource_instance.clone(),
                action: permission.action.clone(),
                purpose: permission.purpose.clone(),
                context_epoch: permission.context_epoch,
                expected_policy_version: permission.expected_policy_version,
            },
            principal,
        }
    }

    fn require_competent(
        &self,
        action: &'static str,
        competent: &'static [IdentityActorRole],
    ) -> Result<(), ServiceError> {
        if competent.contains(&self.principal.role) {
            return Ok(());
        }
        Err(ServiceError::RoleNotCompetent {
            action,
            presented: self.principal.role.as_token(),
        })
    }

    fn registry_role(&self, action: &'static str) -> Result<RegistryRole, ServiceError> {
        registry_role_for(self.principal.role).ok_or(ServiceError::RoleNotCompetent {
            action,
            presented: self.principal.role.as_token(),
        })
    }

    /// Authorize and admit the bound request. Role minting and the command effect stay with
    /// the caller so identity, directory, and registry paths cannot share a capability type.
    fn admit_decision<'a>(
        &self,
        pdp: &'a mut PolicyDecisionPoint,
        action: &'static str,
    ) -> Result<PermitToAct<'a>, ServiceError> {
        let permit = match pdp.authorize(&self.request) {
            Authorization::Permit(permit) => permit,
            Authorization::Denied(decision) => {
                return Err(ServiceError::AuthorizationDenied {
                    action,
                    reason: format!("{decision:?}"),
                });
            }
        };
        pdp.admit(permit)
            .map_err(|staleness| ServiceError::PermitStale { action, staleness })
    }
}

/// Proof that the holder is the party that started this service.
///
/// The three `*_administration` accessors bypass the authorization pipeline entirely. That is
/// unavoidable today — who may activate a policy, withdraw a provider route, or bootstrap a
/// registry is a governance question the authorization contract does not answer — but an
/// *ambient* bypass, reachable from any `&mut RataHqService`, is not. Requiring this token
/// means the bypass is reachable only from the code that started the service, and every use of
/// it is greppable.
///
/// It stops nothing that a caller holding `&mut RataHqService` could not do by other means in
/// the same address space. What it removes is the accident: a caller reaching for
/// `registry_administration()` because it was there.
///
/// Not `Clone`, not `Deserialize`, no public constructor. Returned exactly once, by
/// [`RataHqService::start`].
pub struct MaintenanceToken {
    /// The instance binding this token opens. A zero-sized token opened every service, because
    /// there was nothing in it to compare: starting a throwaway service yielded a token that
    /// worked on any other. Binding it to the custody alone still shared one token between
    /// every service started from the same secrets — they are the same key authority. The
    /// binding is a digest over that authority AND the instance id this service was started
    /// with, so two services from identical secrets hold distinct tokens exactly when their
    /// instance ids differ. Uniqueness of the ids themselves is deployment-held, not
    /// code-enforced — two instances handed the same id and the same secrets still share a
    /// token.
    binding: String,
}

impl MaintenanceToken {
    pub(crate) fn binding(&self) -> &str {
        &self.binding
    }
}

impl std::fmt::Debug for MaintenanceToken {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("MaintenanceToken").finish()
    }
}

/// One intentional operator provisioning: the application the membership binds, the tenant
/// that owns it, the canonical person subject, and the account credential the ceremony
/// authenticates. Every field is plain text so the command can cross the durable boundary.
#[derive(Clone, Debug)]
pub struct IdentityMembershipProvisioning {
    /// Application the membership binds; registered in the same tenant first when absent.
    pub application: String,
    /// Owning tenant of that application.
    pub tenant: String,
    /// Canonical person subject. An absent subject creates the person; a present one joins.
    pub subject: String,
    /// Participation epoch the created person opens with.
    pub participation_epoch: String,
    /// Application-local user the creation ceremony authenticates as.
    pub account_user: String,
}

/// The provisioned membership as the outside world may name it: the membership id for
/// lifecycle commands and the derived handle for claims and projection subjects.
#[derive(Clone, Debug)]
pub struct ProvisionedMembership {
    /// `MembershipId` text for `transition_identity_membership`.
    pub membership: String,
    /// `MembershipHandle` text — the only subject coordinate applications may carry.
    pub handle: String,
}

/// The owning service.
pub struct RataHqService {
    control_scope: (TenantId, ApplicationId),
    identity: IdentityRegister,
    bootstrap: ConstitutionalBootstrap,
    sessions: SessionAuthority,
    pdp: PolicyDecisionPoint,
    directory: PrincipalDirectory,
    registry: ApplicationRegistry,
    client_auth: ClientAuthAuthority,
    pending_operation: Option<PendingOperation>,
    /// Which sealed authority components have been mutated since the last staging reset.
    /// Checkpoint staging resets this before the command runs; every mutating seam sets
    /// its flag so the candidate seal can reuse the checkpoint's bytes for untouched
    /// components instead of re-serializing and re-signing them.
    dirty: ComponentTracker,
    /// Active checkpoint backup during [`Self::stage_command_on_checkpoint`]; `None` outside
    /// staging. Each mutating seam snapshots its component into this backup before the first
    /// mutation, so untouched components are neither cloned nor decoded from the checkpoint.
    staging_backup: Option<Box<StagingBackup>>,
    custody: ServiceCustody,
    /// The established governed catalog for the served derivation boundary; `None` when no
    /// evidence custody or catalog is configured. Config-derived, never sealed — a restore
    /// rebuilds it identically from `ServiceConfig`.
    contextual_evidence: Option<crate::contextual_evidence::ContextualEvidence>,
    history_retention_seconds: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PendingOperation {
    pub record: ratahq_store::OperationRecord,
    pub prune_before_unix_seconds: u64,
    pub records: Vec<ratahq_store::ContributionRecordWrite>,
    pub expected_record_count: u64,
    pub history: ratahq_store::BusinessHistoryWrite,
}

/// One flag per sealed authority component, set when a service method mutates it.
///
/// Checkpoint staging resets the tracker before the command runs and reads it before the
/// candidate is sealed: a `false` flag means the component still equals the checkpoint's
/// verified decode, so its sealed bytes can be reused without serializing or signing the
/// live component again.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ComponentTracker {
    pub identity: bool,
    pub sessions: bool,
    pub pdp: bool,
    pub directory: bool,
    pub registry: bool,
    pub client_auth: bool,
}

/// A sealed candidate plus the exact mutated live components it was sealed from.
///
/// `unchanged` records which candidate components carry byte-identical copies of the
/// checkpoint's sealed components. After the durable store acknowledges the candidate's
/// revision, [`RataHqService::install_staged_candidate`] installs the `Some(...)` fields of
/// `components` in O(1) with no deserialization and no signature verification — except the
/// decision point, whose process-local decision cache and event log are deliberately outside
/// the seal: a changed `decisions` component still takes one verified decode so installed live
/// state continues to equal the candidate's decode exactly.
pub(crate) struct StagedCandidate {
    pub candidate: SealedServiceState,
    // Boxed: the persistence wrapper holds the staged candidate across durable-write awaits,
    // and an unboxed `LiveComponents` would inflate the async state machine past the stack.
    pub components: Box<LiveComponents>,
    pub unchanged: ComponentTracker,
}

/// Working-copy backups captured on first mutation during [`RataHqService::stage_command_on_checkpoint`].
struct StagingBackup {
    checkpoint_sessions: Option<ratahq_authn::authority_snapshot::SealedAuthoritySnapshot>,
    components: LiveComponents,
}

impl std::fmt::Debug for RataHqService {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RataHqService")
            .field("enrolled_principals", &self.directory.len())
            .finish_non_exhaustive()
    }
}

impl RataHqService {
    /// Start the service.
    ///
    /// This is the only constructor. It takes the [`ConstitutionalBootstrap`] returned by
    /// [`IdentityRegister::new`] and keeps it; no accessor returns it.
    ///
    /// Be exact about what that buys. [`ConstitutionalBootstrap`] is a stateless token, so a
    /// caller can construct its own register, take its own bootstrap, and mint itself a
    /// `TenantAdministrator` capability whenever it likes. What it cannot do is apply that
    /// capability to *this* service's state: every identity command needs `&mut
    /// IdentityRegister`, and the service exposes its register only through
    /// [`Self::identity`], which is immutable. The protection is the absence of a mutable
    /// path, not the scarcity of the token.
    pub fn start(config: ServiceConfig) -> Result<(Self, MaintenanceToken), ServiceError> {
        let control_scope = config.control_scope.clone();
        let history_retention_seconds = configured_business_history_retention_seconds()?;
        let custody = ServiceCustody::establish(config.custody, &config.instance_id)?;
        let contextual_evidence = crate::contextual_evidence::ContextualEvidence::establish(
            &custody,
            &config.contextual_evidence,
        )?;
        // The token binds to THIS instance, not merely to the key authority: two services
        // started from identical custody secrets are the same authority but distinct running
        // instances, and their tokens must not be interchangeable. The binding folds the
        // configured instance id into the authority digest.
        let binding = custody.instance_binding().to_owned();
        let (identity, bootstrap) = IdentityRegister::new(config.operator, config.handle_key);
        let sessions = SessionAuthority::new(
            custody.session_verification()?,
            config.assurance_catalog,
            config.max_authentication_fact_age_seconds,
            config.provider_routes,
        )?;

        Ok((
            Self {
                control_scope,
                identity,
                bootstrap,
                sessions,
                pdp: PolicyDecisionPoint::new(),
                directory: PrincipalDirectory::new(),
                registry: ApplicationRegistry::new(),
                client_auth: ClientAuthAuthority::new(),
                pending_operation: None,
                dirty: ComponentTracker::default(),
                staging_backup: None,
                custody,
                contextual_evidence,
                history_retention_seconds,
            },
            MaintenanceToken { binding },
        ))
    }

    /// The public verification halves of the service's keys, for an operator to record.
    pub fn published_verification_keys(&self) -> crate::custody::PublishedVerificationKeys {
        self.custody.published_verification_keys()
    }

    /// Return the service-held MAC key for the consumer history cursor domain. The API adapter
    /// uses this narrow seam to authenticate opaque cursors across router rebuilds and replicas;
    /// the key is derived from stable operator custody and is never part of a wire response.
    pub fn consumer_history_cursor_mac(&self) -> ConsumerHistoryCursorMac {
        self.custody.history_cursor_mac()
    }

    pub(crate) fn client_authority(&self) -> &ClientAuthAuthority {
        &self.client_auth
    }

    pub(crate) fn client_authority_mut(&mut self) -> &mut ClientAuthAuthority {
        self.touch_client_auth();
        &mut self.client_auth
    }

    fn touch_identity(&mut self) {
        if !self.dirty.identity {
            if let Some(backup) = self.staging_backup.as_deref_mut() {
                backup.components.identity = Some(self.identity.clone());
            }
            self.dirty.identity = true;
        }
    }

    fn touch_pdp(&mut self) {
        if !self.dirty.pdp {
            if let Some(backup) = self.staging_backup.as_deref_mut() {
                backup.components.pdp = Some(self.pdp.clone());
            }
            self.dirty.pdp = true;
        }
    }

    fn touch_directory(&mut self) {
        if !self.dirty.directory {
            if let Some(backup) = self.staging_backup.as_deref_mut() {
                backup.components.directory = Some(self.directory.clone());
            }
            self.dirty.directory = true;
        }
    }

    fn touch_registry(&mut self) {
        if !self.dirty.registry {
            if let Some(backup) = self.staging_backup.as_deref_mut() {
                backup.components.registry = Some(self.registry.clone());
            }
            self.dirty.registry = true;
        }
    }

    fn touch_client_auth(&mut self) {
        if !self.dirty.client_auth {
            if let Some(backup) = self.staging_backup.as_deref_mut() {
                backup.components.client_auth = Some(self.client_auth.clone());
            }
            self.dirty.client_auth = true;
        }
    }

    /// Decode a working copy of `SessionAuthority` from the checkpoint on first session
    /// mutation during staging, setting the live original aside in the backup.
    fn touch_sessions(&mut self) -> Result<(), ServiceError> {
        if !self.dirty.sessions {
            if let Some(backup) = self.staging_backup.as_deref_mut()
                && let Some(checkpoint_sessions) = backup.checkpoint_sessions.as_ref()
            {
                let sessions =
                    decode_sessions(&self.custody, checkpoint_sessions).map_err(|error| {
                        ServiceError::CheckpointReinstallFailed {
                            detail: error.to_string(),
                        }
                    })?;
                backup.components.sessions = Some(std::mem::replace(&mut self.sessions, sessions));
            }
            self.dirty.sessions = true;
        }
        Ok(())
    }

    /// Snapshot and mark every component dirty before a test fixture reaches component fields
    /// directly rather than through a tracked seam.
    #[cfg(test)]
    pub(crate) fn backup_all_for_test(&mut self) -> Result<(), ServiceError> {
        self.touch_identity();
        self.touch_sessions()?;
        self.touch_pdp();
        self.touch_directory();
        self.touch_registry();
        self.touch_client_auth();
        Ok(())
    }

    pub(crate) fn history_retention_seconds(&self) -> u64 {
        self.history_retention_seconds
    }

    /// The held custody, so the derivation fetch can sign manifests under the per-tenant
    /// governor and the catalog can build its key registry at prepare time.
    pub(crate) fn custody(&self) -> &ServiceCustody {
        &self.custody
    }

    /// The established governed derivation catalog, when evidence custody or catalog was
    /// configured at start. `None` means the derivation boundary serves nothing.
    pub(crate) fn contextual_evidence(
        &self,
    ) -> Option<&crate::contextual_evidence::ContextualEvidence> {
        self.contextual_evidence.as_ref()
    }

    pub(crate) fn verify_contribution_chain_head(
        &self,
        head: Option<&ratahq_store::ContributionChainHead>,
    ) -> Result<(), ServiceError> {
        self.client_auth
            .verify_contribution_chain_head(head)
            .map_err(|error| ServiceError::StartRefused {
                detail: format!(
                    "the contribution ledger does not match its sealed authority: {error}"
                ),
            })
    }

    pub(crate) fn stage_pending_operation(
        &mut self,
        pending: PendingOperation,
    ) -> Result<(), ServiceError> {
        if self.pending_operation.replace(pending).is_some() {
            return Err(ServiceError::StartRefused {
                detail: "one service command attempted to publish multiple operation results"
                    .to_owned(),
            });
        }
        Ok(())
    }

    pub(crate) fn stage_registration_archive(
        &mut self,
        archive: ratahq_store::RegistrationArchiveRecord,
    ) -> Result<(), ServiceError> {
        let Some(pending) = self.pending_operation.as_mut() else {
            return Err(ServiceError::PersistenceFailed {
                detail: "registration archive has no staged operation".to_owned(),
            });
        };
        if pending.history.registration_archive.is_some() {
            return Err(ServiceError::StartRefused {
                detail: "one service command attempted to publish multiple registration archives"
                    .to_owned(),
            });
        }
        pending.history.registration_archive = Some(archive);
        Ok(())
    }

    /// Register a consumer application after the workload-management authority has already
    /// authenticated and fixed the role. No caller-supplied role reaches this seam.
    pub(crate) fn registry_consumer_registration(
        &mut self,
        request: ratahq_tenancy::registry::RegisterApplication,
    ) -> Result<ratahq_tenancy::domain::ApplicationId, ServiceError> {
        self.touch_registry();
        Ok(self.registry.register_application(request)?)
    }

    pub(crate) fn registry_consumer_tenant_registration(
        &mut self,
        record: ratahq_tenancy::record::TenantRecord,
    ) -> Result<(), ServiceError> {
        self.touch_registry();
        Ok(self.registry.register_tenant(
            record,
            ratahq_tenancy::domain::RegistryRole::TenantApplicationAdministrator,
        )?)
    }

    pub(crate) fn registry_consumer_transition(
        &mut self,
        request: ratahq_tenancy::registry::TransitionApplication,
    ) -> Result<(), ServiceError> {
        self.touch_registry();
        Ok(self.registry.transition(request)?)
    }

    /// Read-only view of the enrolled principals.
    pub fn directory(&self) -> &PrincipalDirectory {
        &self.directory
    }

    /// Read-only view of the identity register.
    pub fn identity(&self) -> &IdentityRegister {
        &self.identity
    }

    /// Read-only view of the decision point.
    pub fn decisions(&self) -> &PolicyDecisionPoint {
        &self.pdp
    }

    /// Mutable access to the decision point, for policy administration.
    ///
    /// This is a named residual floor, not an oversight. Who may activate or retire a policy is
    /// not itself decided by `ratahq-authz`, so the service cannot route policy administration
    /// through its own pipeline without deciding that question first. Until it does, an
    /// in-process caller with `&mut RataHqService` can administer policy. See the crate
    /// documentation.
    pub fn policy_administration(
        &mut self,
        token: &MaintenanceToken,
    ) -> Result<&mut PolicyDecisionPoint, ServiceError> {
        self.custody.check_authority(token)?;
        self.touch_pdp();
        Ok(&mut self.pdp)
    }

    /// Mutable access to the registry, for administration outside the session pipeline.
    ///
    /// The same named residual floor as [`Self::policy_administration`], and for the same reason:
    /// an in-process caller holding `&mut RataHqService` can administer the registry directly and
    /// bypass `admit_registry`. The pipeline is what closes `ratahq-tenancy`'s
    /// caller-supplied-role floor, so a caller that comes through here reopens it.
    ///
    /// It exists because the durable boundary needs a way to drive the registry without standing
    /// up a login ceremony, and because policy and session administration already have the same
    /// seam. Prefer the typed commands — [`Self::register_tenant`],
    /// [`Self::register_application`], [`Self::transition_application`] — for anything a session
    /// should authorize.
    ///
    /// One consequence is worth naming exactly: session-revocation propagation is carried by the
    /// typed [`Self::transition_application`], so a suspension driven through THIS door advances
    /// the registry's lifecycle and revokes the credential epoch, but does not advance the
    /// session authority's family epoch. A caller that transitions through here owns any
    /// matching session revocation itself.
    pub fn registry_administration(
        &mut self,
        token: &MaintenanceToken,
    ) -> Result<&mut ApplicationRegistry, ServiceError> {
        self.custody.check_authority(token)?;
        self.touch_registry();
        Ok(&mut self.registry)
    }

    /// Mutable access to the session authority, for route and revocation administration.
    ///
    /// Same residual floor as [`Self::policy_administration`].
    pub fn session_administration(
        &mut self,
        token: &MaintenanceToken,
    ) -> Result<&mut SessionAuthority, ServiceError> {
        self.custody.check_authority(token)?;
        self.touch_sessions()?;
        Ok(&mut self.sessions)
    }

    /// Issue a session from a consumed authentication fact.
    ///
    /// The fact must have been minted by the session authority's own provider routes, which
    /// require an adapter signature. The service adds nothing to that check; it holds the
    /// signing key so the caller cannot.
    pub fn open_session(
        &mut self,
        fact: &AuthenticationFact,
        session_id: SessionId,
        now: UnixSeconds,
    ) -> Result<IssuedSession, ServiceError> {
        self.touch_sessions()?;
        let Self {
            sessions, custody, ..
        } = self;
        Ok(sessions.issue(custody.session_signer(), fact, session_id, now)?)
    }

    /// Verify a presented session and return the principal the service will act as.
    ///
    /// Public so a caller can ask "who am I, as far as the service is concerned" without
    /// performing an action. It returns a clone of the enrolled record, not a capability: a
    /// principal record is a description, and confers nothing.
    pub fn whoami(
        &mut self,
        presented: &SessionId,
        now: UnixSeconds,
    ) -> Result<EnrolledPrincipal, ServiceError> {
        let (_, principal) = self.authenticate(presented, now)?;
        Ok(principal)
    }

    /// Verify the session and resolve the enrolled principal. The whole of step 1 and step 2.
    fn authenticate(
        &mut self,
        presented: &SessionId,
        now: UnixSeconds,
    ) -> Result<(VerifiedSession, EnrolledPrincipal), ServiceError> {
        self.touch_sessions()?;
        let Self {
            sessions,
            directory,
            ..
        } = self;
        let verified = sessions
            .verify(presented, now)
            .map_err(|rejection| ServiceError::SessionRefused { rejection })?;
        let principal = directory
            .principal(verified.subject_binding())
            .cloned()
            .ok_or(ServiceError::PrincipalNotEnrolled)?;
        Ok((verified, principal))
    }

    /// Verify the session, resolve the enrolled principal, and bind the decision request.
    ///
    /// This is the shared prefix of every privileged command: who the actor is comes from the
    /// service's own directory, never from the permission. What the actor may mint, and which
    /// state the effect mutates, stay at the domain-specific admit path that follows.
    fn authorization_context(
        &mut self,
        presented: &SessionId,
        now: UnixSeconds,
        permission: &RequestedPermission,
    ) -> Result<AuthorizationContext, ServiceError> {
        let (_, principal) = self.authenticate(presented, now)?;
        Ok(AuthorizationContext::bind(principal, permission))
    }

    /// Run one privileged action through the whole pipeline.
    ///
    /// `competent` is the set of roles the command models as able to perform it, supplied by
    /// the command wrapper — never by the caller. `effect` receives the minted capability, a
    /// mutable register, and the admitted permit, and cannot run before all six preceding steps
    /// have passed. Capability minting stays here: directory and registry commands do not share
    /// this identity-domain grant.
    pub(crate) fn admit<Outcome>(
        &mut self,
        presented: &SessionId,
        now: UnixSeconds,
        action: &'static str,
        competent: &'static [IdentityActorRole],
        permission: &RequestedPermission,
        effect: impl FnOnce(
            &mut IdentityRegister,
            &RoleCapability,
            &PermitToAct<'_>,
        ) -> Result<Outcome, ServiceError>,
    ) -> Result<Discharged<Outcome>, ServiceError> {
        let context = self.authorization_context(presented, now, permission)?;

        require_action(permission, action)?;
        context.require_competent(action, competent)?;

        self.touch_identity();
        self.touch_pdp();
        let Self {
            identity,
            bootstrap,
            pdp,
            ..
        } = self;

        let admitted = context.admit_decision(pdp, action)?;
        let capability = bootstrap.grant(
            context.principal.role,
            context.principal.identity_actor.clone(),
        );
        let obligations = admitted.obligations().clone();

        Ok(Discharged {
            outcome: effect(identity, &capability, &admitted)?,
            obligations,
        })
    }

    /// Register an application in the identity register, through the pipeline.
    ///
    /// A typed command rather than a closure: the caller names the application and tenant, and
    /// the service supplies the capability. There is no seam where a caller could substitute a
    /// different effect for the one that was authorized.
    pub fn register_identity_application(
        &mut self,
        presented: &SessionId,
        now: UnixSeconds,
        permission: &RequestedPermission,
        application: ratahq_identity::domain::ApplicationId,
        tenant: ratahq_identity::domain::TenantId,
    ) -> Result<Discharged<()>, ServiceError> {
        // A distinct action from the registry's application registration. One string naming
        // two independent effects means policy cannot permit one and refuse the other.
        require_action(permission, "register-identity-application")?;
        require_target(
            permission,
            "register-identity-application",
            tenant.as_str(),
            application.as_str(),
        )?;
        self.admit(
            presented,
            now,
            "register-identity-application",
            &[IdentityActorRole::TenantAdministrator],
            permission,
            move |identity, capability, _| {
                Ok(identity.register_application(capability, application, tenant)?)
            },
        )
    }

    /// Provision an active identity membership through the operator channel.
    ///
    /// This is an intentional lifecycle command, not an authorization: it mints the ceremony
    /// capabilities from the service-held bootstrap and drives the register's own create-or-
    /// bind, participation-epoch activation, canonicalization, and membership activation in
    /// order. No request, workload credential, claim, or grant can reach it — its only entry
    /// point is the in-process durable command channel, the same trust level as genesis.
    ///
    /// A second call for the same (subject, application) pair returns the pair-reserving
    /// membership unchanged. A call for a subject that already names a canonical person joins
    /// that person to the application instead of creating a second human record.
    pub fn provision_identity_membership(
        &mut self,
        provisioning: IdentityMembershipProvisioning,
    ) -> Result<ProvisionedMembership, ServiceError> {
        self.touch_identity();
        let application =
            ratahq_identity::domain::ApplicationId::new(provisioning.application.clone())
                .map_err(ServiceError::Identity)?;
        let tenant = ratahq_identity::domain::TenantId::new(provisioning.tenant.clone())
            .map_err(ServiceError::Identity)?;
        let subject = SubjectId::new(provisioning.subject.clone()).map_err(|error| {
            ServiceError::ConsumerRefused {
                code: "identity-provisioning-refused",
                detail: format!("subject is not a canonical identifier: {error}"),
            }
        })?;
        let operator = ratahq_identity::domain::ActorRef::new("identity-provisioning")
            .map_err(ServiceError::Identity)?;
        let administrator = self
            .bootstrap
            .grant(IdentityActorRole::TenantAdministrator, operator.clone());
        let controller = self
            .bootstrap
            .grant(IdentityActorRole::SubjectController, operator.clone());
        let policy = self.bootstrap.grant(
            IdentityActorRole::ConstitutionalPolicyAuthority,
            operator.clone(),
        );
        let adjudicator = self
            .bootstrap
            .grant(IdentityActorRole::IdentityAdjudicator, operator);
        self.identity
            .register_application(&administrator, application.clone(), tenant)?;
        if let Some(existing) = self
            .identity
            .pair_reserving_membership(&subject, &application)
        {
            return Ok(ProvisionedMembership {
                membership: existing.membership_id.to_string(),
                handle: existing.handle.as_str().to_owned(),
            });
        }
        let membership_id = if self.identity.person(&subject).is_some() {
            self.identity.join_application(
                &controller,
                &subject,
                &application,
                ratahq_identity::CreationRoute::DirectSignup,
            )?
        } else {
            let account = ratahq_identity::domain::ApplicationAccountRef::new(
                application.clone(),
                ratahq_identity::domain::AccountNamespace::new("local")
                    .map_err(ServiceError::Identity)?,
                ratahq_identity::domain::ApplicationUserId::new(provisioning.account_user.clone())
                    .map_err(ServiceError::Identity)?,
                ratahq_identity::domain::NamespaceVersion::new("v1")
                    .map_err(ServiceError::Identity)?,
            );
            let authenticated = self.identity.authenticate_account_login(
                &controller,
                account,
                &application,
                ratahq_identity::ProofClass::ApplicationCredential,
            )?;
            let record = self.identity.create_or_bind(
                &controller,
                ratahq_identity::CreateOrBindRequest {
                    authenticated,
                    application: application.clone(),
                    route: ratahq_identity::CreationRoute::DirectSignup,
                    branch: ratahq_identity::CeremonyBranch::CreateProvisionalPerson {
                        subject: subject.clone(),
                        participation_epoch: ratahq_identity::domain::ParticipationEpochId::new(
                            provisioning.participation_epoch.clone(),
                        )
                        .map_err(ServiceError::Identity)?,
                    },
                },
            )?;
            self.identity
                .activate_participation_epoch(&policy, &subject)?;
            self.identity.canonicalize_person(&adjudicator, &subject)?;
            record
                .membership
                .clone()
                .ok_or_else(|| ServiceError::ConsumerRefused {
                    code: "identity-provisioning-refused",
                    detail: "create-or-bind returned no membership for a created person".to_owned(),
                })?
        };
        // A join under a fully canonical person already opens Active; only a provisional
        // membership needs the activation transition.
        if self
            .identity
            .membership(&membership_id)
            .is_some_and(|membership| {
                membership.state == ratahq_identity::MembershipState::Provisional
            })
        {
            self.identity.transition_membership(
                &controller,
                &membership_id,
                ratahq_identity::MembershipTransition::Activate,
                "provisioning-activated",
            )?;
        }
        let membership = self.identity.membership(&membership_id).ok_or_else(|| {
            ServiceError::ConsumerRefused {
                code: "identity-provisioning-refused",
                detail: "a provisioned membership is not in the register".to_owned(),
            }
        })?;
        Ok(ProvisionedMembership {
            membership: membership_id.to_string(),
            handle: membership.handle.as_str().to_owned(),
        })
    }

    /// Apply one typed membership lifecycle transition through the operator channel, for
    /// suspension, departure, termination, and recovery states the provisioning command
    /// deliberately cannot reach. The minted capability matches the transition's role class.
    pub fn transition_identity_membership(
        &mut self,
        membership: &str,
        transition: ratahq_identity::MembershipTransition,
        reason_class: &str,
    ) -> Result<String, ServiceError> {
        self.touch_identity();
        let membership_id = ratahq_identity::domain::MembershipId::new(membership)
            .map_err(ServiceError::Identity)?;
        let role = ratahq_identity::required_membership_roles(transition)[0];
        let operator = ratahq_identity::domain::ActorRef::new("identity-provisioning")
            .map_err(ServiceError::Identity)?;
        let capability = self.bootstrap.grant(role, operator);
        // The grants a terminal membership leaves behind are reclaimed inside the same
        // mutation: capture its consent scope before the transition so the ledger can be
        // drained by its own coordinates. The membership epochs already advanced past every
        // bound grant, so no read can ever observe the reclaimed authority again.
        let consent_scope = self.identity.membership(&membership_id).map(|membership| {
            (
                membership.tenant.as_str().to_owned(),
                membership.application.as_str().to_owned(),
                membership.handle.as_str().to_owned(),
            )
        });
        let after = self.identity.transition_membership(
            &capability,
            &membership_id,
            transition,
            reason_class,
        )?;
        if after.is_terminal()
            && let Some((tenant, application, handle)) = consent_scope
        {
            self.client_authority_mut()
                .reclaim_owner_grants_for_membership(&tenant, &application, &handle)?;
        }
        Ok(after.as_token().to_owned())
    }

    /// Open an adjudication case that marks a person suspected-duplicate or contested through
    /// the operator channel, so dependent flows can be exercised without inventing dispute
    /// state outside the register's journal.
    pub fn open_identity_resolution_case(
        &mut self,
        subject: &str,
        case: &str,
        decision: ratahq_identity::DuplicateRiskDecision,
    ) -> Result<(), ServiceError> {
        self.touch_identity();
        let subject = SubjectId::new(subject).map_err(|error| ServiceError::ConsumerRefused {
            code: "identity-provisioning-refused",
            detail: format!("subject is not a canonical identifier: {error}"),
        })?;
        let case =
            ratahq_identity::domain::ResolutionCaseId::new(case).map_err(ServiceError::Identity)?;
        let operator = ratahq_identity::domain::ActorRef::new("identity-provisioning")
            .map_err(ServiceError::Identity)?;
        let adjudicator = self
            .bootstrap
            .grant(IdentityActorRole::IdentityAdjudicator, operator);
        self.identity
            .open_resolution_case(&adjudicator, &subject, case, decision)?;
        Ok(())
    }

    /// Run one directory command through the pipeline.
    ///
    /// Enrolment used to admit a no-op, drop the permit, and mutate the directory afterwards.
    /// Every gate still ran, but the effect happened outside the borrow that
    /// [`ratahq_authz::decision::PermitToAct`] exists to hold — so a policy change between the
    /// decision and the effect could not be seen. The mutation now happens inside it.
    fn admit_directory<Outcome>(
        &mut self,
        presented: &SessionId,
        now: UnixSeconds,
        action: &'static str,
        competent: &'static [IdentityActorRole],
        permission: &RequestedPermission,
        effect: impl FnOnce(&mut PrincipalDirectory, &PermitToAct<'_>) -> Result<Outcome, ServiceError>,
    ) -> Result<Discharged<Outcome>, ServiceError> {
        let context = self.authorization_context(presented, now, permission)?;

        require_action(permission, action)?;
        // The directory is service-wide, so the target is the configured control scope rather
        // than any one application. Without this these commands compared neither dimension,
        // which meant a permit for any tenant authorized an enrolment.
        require_target(
            permission,
            action,
            self.control_scope.0.as_str(),
            self.control_scope.1.as_str(),
        )?;
        context.require_competent(action, competent)?;

        self.touch_directory();
        self.touch_pdp();
        let Self { directory, pdp, .. } = self;
        let admitted = context.admit_decision(pdp, action)?;
        let obligations = admitted.obligations().clone();

        Ok(Discharged {
            outcome: effect(directory, &admitted)?,
            obligations,
        })
    }

    /// Enrol a principal, through the pipeline.
    ///
    /// Enrolment is itself an authorized command: only a `TenantAdministrator` may perform it,
    /// and only with a live permit. That is what stops the first caller through the door from
    /// making itself an administrator.
    pub fn enrol_principal(
        &mut self,
        presented: &SessionId,
        now: UnixSeconds,
        permission: &RequestedPermission,
        binding: SubjectBindingHandle,
        principal: EnrolledPrincipal,
    ) -> Result<Discharged<()>, ServiceError> {
        self.admit_directory(
            presented,
            now,
            "enrol-principal",
            &[IdentityActorRole::TenantAdministrator],
            permission,
            move |directory, _| directory.enrol(binding, principal),
        )
    }

    /// Withdraw an enrolment, through the pipeline.
    pub fn withdraw_principal(
        &mut self,
        presented: &SessionId,
        now: UnixSeconds,
        permission: &RequestedPermission,
        binding: &SubjectBindingHandle,
    ) -> Result<Discharged<EnrolledPrincipal>, ServiceError> {
        self.admit_directory(
            presented,
            now,
            "withdraw-principal",
            &[IdentityActorRole::TenantAdministrator],
            permission,
            move |directory, _| directory.withdraw(binding),
        )
    }

    /// Enrol the first principal, at startup, before any session can exist.
    ///
    /// A chicken-and-egg seam that is stated rather than hidden: enrolment requires an
    /// administrator session, and no administrator session can exist until someone is enrolled.
    /// This method is the genesis seam. It refuses once the directory is non-empty, so it
    /// cannot be used as a back door after start-up — but whoever holds `&mut RataHqService`
    /// at start-up decides the first administrator, and that is a residual floor.
    pub fn enrol_genesis_principal(
        &mut self,
        binding: SubjectBindingHandle,
        principal: EnrolledPrincipal,
    ) -> Result<(), ServiceError> {
        self.touch_directory();
        self.touch_pdp();
        if !self.directory.is_empty() {
            return Err(ServiceError::EnrolmentRefused {
                detail: "the genesis seam is closed once any principal is enrolled".to_owned(),
            });
        }
        if principal.role != IdentityActorRole::TenantAdministrator {
            return Err(ServiceError::EnrolmentRefused {
                detail: format!(
                    "the genesis principal must be a tenant-administrator, not {}",
                    principal.role.as_token()
                ),
            });
        }
        self.directory.enrol(binding, principal)
    }

    /// A detached registry copy for staging typed genesis without exposing pending state.
    pub(crate) fn registry_checkpoint(&self) -> ApplicationRegistry {
        self.registry.clone()
    }

    /// Seal all authoritative state under the service's own keys.
    ///
    /// Every component is signed, the directory included. A snapshot that could be restored
    /// without a signature would let whoever supplies it appoint themselves an administrator,
    /// which is the forgery the whole pipeline exists to prevent.
    ///
    /// `revision` is the durable store revision this state is anchored to — the one the caller
    /// last read from or wrote to the store. It is a field of the signed binding, not metadata
    /// beside it, so restore can refuse a sealed state whose revision is not current: the
    /// signature proves the six components and this revision were sealed as one.
    pub fn seal(
        &self,
        revision: ratahq_store::SnapshotRevision,
    ) -> Result<SealedServiceState, ServiceError> {
        self.seal_with_registry(&self.registry, revision)
    }

    /// Count canonical authority bytes without cloning the growing collections. The sealed
    /// client authority's owner-presentation grants are charged against their reserved
    /// partition, not `limit`: neither side of the split can crowd out the other. The
    /// returned total is ordinary bytes plus partition bytes — the exact serialized size of
    /// the seal the store would publish.
    pub(crate) fn check_snapshot_capacity(
        &self,
        registry: &ApplicationRegistry,
        limit: usize,
    ) -> Result<usize, ServiceError> {
        let mut budget = crate::snapshot_capacity::Budget::new(limit);
        let mut grant_budget = crate::snapshot_capacity::Budget::new(
            crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES,
        );
        let result = (|| {
            self.identity.write_snapshot(&mut budget)?;
            self.sessions.write_snapshot(&mut budget)?;
            self.pdp.write_snapshot(&mut budget)?;
            serde_json::to_writer(&mut budget, &self.directory)?;
            registry.write_snapshot(&mut budget)?;
            self.client_auth.write_snapshot_view(&mut budget)
        })();
        result.map_err(|_: serde_json::Error| crate::snapshot_capacity::refused(limit))?;
        // The partition meter sees the map payload; the serialized `,"owner_presentation_grants":`
        // member framing is charged on top so the two budgets split the seal exactly. An
        // absent partition charges nothing.
        let partition_result = (|| {
            self.client_auth
                .write_snapshot_grant_partition(&mut grant_budget)?;
            if let Some(partition) = self.client_auth.owner_grant_partition_bytes() {
                grant_budget
                    .charge(partition - grant_budget.used())
                    .map_err(serde_json::Error::io)?;
            }
            Ok(())
        })();
        partition_result.map_err(|_: serde_json::Error| {
            crate::snapshot_capacity::refused(crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES)
        })?;
        let total = budget.used() + grant_budget.used();
        // Only reserve-limit callers can reach this: `limit` is at most the publication
        // bound, but the partition spends band bytes ordinary admission never could, so a
        // reserve-recovered state proves here that view plus partition still seals.
        if total > crate::snapshot_capacity::MAX_AUTHORITY_BYTES {
            return Err(crate::snapshot_capacity::refused(
                crate::snapshot_capacity::MAX_AUTHORITY_BYTES,
            ));
        }
        Ok(total)
    }

    /// Seal a detached registry candidate together with every other authoritative component.
    pub(crate) fn seal_with_registry(
        &self,
        registry: &ApplicationRegistry,
        revision: ratahq_store::SnapshotRevision,
    ) -> Result<SealedServiceState, ServiceError> {
        self.check_snapshot_capacity(registry, crate::snapshot_capacity::MAX_AUTHORITY_BYTES)?;
        let Self {
            identity,
            sessions,
            pdp,
            directory,
            custody,
            ..
        } = self;

        let directory_bytes =
            serde_json::to_vec(directory).map_err(|error| ServiceError::StartRefused {
                detail: format!("the principal directory did not serialize: {error}"),
            })?;
        let signature_hex = custody.directory_snapshot().sign_snapshot(&directory_bytes);

        let identity_sealed = identity.seal(custody.identity_snapshot())?;
        let sessions_sealed = sessions.seal(custody.authn_snapshot())?;
        let decisions_sealed = pdp.seal(custody.authz_snapshot())?;
        let registry_sealed = registry.seal(custody.registry_snapshot())?;
        let mut client_authority = Vec::new();
        self.client_auth
            .write_snapshot(&mut client_authority)
            .map_err(|error| ServiceError::StartRefused {
                detail: format!("the client authority did not serialize: {error}"),
            })?;

        let binding_signature_hex =
            custody
                .directory_snapshot()
                .sign_message(&composite_binding_message(
                    &identity_sealed.snapshot,
                    &sessions_sealed.snapshot,
                    &decisions_sealed.snapshot,
                    &directory_bytes,
                    &registry_sealed.snapshot,
                    &client_authority,
                    revision,
                ));

        Ok(SealedServiceState {
            identity: identity_sealed,
            sessions: sessions_sealed,
            decisions: decisions_sealed,
            registry: registry_sealed,
            client_authority,
            directory: SealedDirectorySnapshot {
                snapshot: directory_bytes,
                signature_hex,
            },
            binding_signature_hex,
            revision,
        })
    }

    /// Stage one arbitrary service command as a sealed candidate and restore the live checkpoint.
    ///
    /// The command runs against live state, then this method reseals the candidate and
    /// reinstalls the checkpoint taken before the command. Live memory is therefore back at
    /// `current_revision` before this returns — it is not left ahead of the store. Persistence
    /// may await the durable write after this returns: cancellation leaves the live service at
    /// that checkpoint, while the wrapper remains poisoned until the durable outcome is
    /// reconciled. The candidate is installed only after the store acknowledges the matching
    /// revision.
    ///
    /// The persistence wrapper stages through [`Self::stage_command_on_checkpoint`] whenever it
    /// holds the sealed state live memory was decoded from, and falls back to this method
    /// otherwise (a restored snapshot that does not reseal byte-identically).
    pub(crate) fn stage_command<Outcome>(
        &mut self,
        current_revision: ratahq_store::SnapshotRevision,
        candidate_revision: ratahq_store::SnapshotRevision,
        command: impl FnOnce(&mut Self) -> Result<Outcome, ServiceError>,
    ) -> Result<(Outcome, SealedServiceState, Option<PendingOperation>), ServiceError> {
        let checkpoint = self.seal(current_revision)?;
        self.pending_operation = None;
        let expected_record_count = self.client_auth.contribution_record_count();
        let genesis_before = self.registry.genesis_disposition().cloned();

        let outcome = match command(self) {
            Ok(outcome) => outcome,
            Err(error) => {
                self.reinstall_checkpoint(&checkpoint, current_revision)?;
                return Err(error);
            }
        };

        if self.registry.genesis_disposition() != genesis_before.as_ref() {
            self.reinstall_checkpoint(&checkpoint, current_revision)?;
            return Err(ServiceError::GenesisDispositionChanged);
        }

        let candidate = match self.seal(candidate_revision) {
            Ok(candidate) => candidate,
            Err(error) => {
                self.reinstall_checkpoint(&checkpoint, current_revision)?;
                return Err(error);
            }
        };
        let records = self.client_auth.take_pending();
        let pending_operation = match self.pending_operation.take() {
            Some(mut pending) => {
                pending.records = records;
                pending.expected_record_count = expected_record_count;
                Some(pending)
            }
            None if records.is_empty() => None,
            None => {
                self.reinstall_checkpoint(&checkpoint, current_revision)?;
                return Err(ServiceError::PersistenceFailed {
                    detail: "contribution records require an atomic operation publication"
                        .to_owned(),
                });
            }
        };
        self.reinstall_checkpoint(&checkpoint, current_revision)?;
        Ok((outcome, candidate, pending_operation))
    }

    /// Stage one command exactly as [`Self::stage_command`] does, without re-sealing or
    /// re-decoding untouched checkpoint components.
    ///
    /// `checkpoint` must be the sealed state at the current durable revision whose verified
    /// decode every live component equals; the persistence wrapper keeps that sealed state for
    /// exactly this purpose. Each mutating seam captures a backup of its component on first
    /// mutation — cloning a `Clone` component, or decoding `checkpoint.sessions` for the
    /// non-`Clone` session authority — and marks its flag in `self.dirty`. Untouched
    /// components are never cloned, decoded, re-serialized, or re-signed. The mutated working
    /// copies are then swapped aside while the checkpoint originals return to `self`, so live
    /// memory is back at the checkpoint on every return path as with [`Self::stage_command`],
    /// and the returned [`StagedCandidate`] installs in O(1) once the durable write
    /// acknowledges.
    pub(crate) fn stage_command_on_checkpoint<Outcome>(
        &mut self,
        checkpoint: &mut SealedServiceState,
        candidate_revision: ratahq_store::SnapshotRevision,
        command: impl FnOnce(&mut Self) -> Result<Outcome, ServiceError>,
    ) -> Result<(Outcome, StagedCandidate, Option<PendingOperation>), ServiceError> {
        // Refuse incompatible checkpoints before running the command.
        checkpoint.check_capacity(crate::snapshot_capacity::MAX_AUTHORITY_BYTES)?;
        self.dirty = ComponentTracker::default();
        self.pending_operation = None;
        let placeholder_sessions = ratahq_authn::authority_snapshot::SealedAuthoritySnapshot {
            snapshot: Vec::new(),
            signature_hex: String::new(),
        };
        self.staging_backup = Some(Box::new(StagingBackup {
            checkpoint_sessions: Some(std::mem::replace(
                &mut checkpoint.sessions,
                placeholder_sessions,
            )),
            components: LiveComponents::default(),
        }));
        let expected_record_count = self.client_auth.contribution_record_count();
        let genesis_before = self.registry.genesis_disposition().cloned();

        let outcome = match command(self) {
            Ok(outcome) => outcome,
            Err(error) => {
                self.rollback_staging_backup(checkpoint);
                return Err(error);
            }
        };

        if self.registry.genesis_disposition() != genesis_before.as_ref() {
            self.rollback_staging_backup(checkpoint);
            return Err(ServiceError::GenesisDispositionChanged);
        }

        if let Some(backup) = self.staging_backup.as_deref_mut()
            && let Some(sessions) = backup.checkpoint_sessions.take()
        {
            checkpoint.sessions = sessions;
        }

        let dirty = self.dirty;
        let (candidate, unchanged) =
            match self.seal_from_checkpoint(checkpoint, dirty, candidate_revision) {
                Ok(sealed) => sealed,
                Err(error) => {
                    self.rollback_staging_backup(checkpoint);
                    return Err(error);
                }
            };
        let records = self.client_auth.take_pending();
        let pending_operation = match self.pending_operation.take() {
            Some(mut pending) => {
                pending.records = records;
                pending.expected_record_count = expected_record_count;
                Some(pending)
            }
            None if records.is_empty() => None,
            None => {
                self.rollback_staging_backup(checkpoint);
                return Err(ServiceError::PersistenceFailed {
                    detail: "contribution records require an atomic operation publication"
                        .to_owned(),
                });
            }
        };
        // Swap, not discard: the checkpoint components return to live memory exactly as the
        // error paths above leave them, while the mutated working copies ride along inside
        // the staged candidate for the O(1) install after durable acknowledgement.
        let components = self.take_staged_components();
        Ok((
            outcome,
            StagedCandidate {
                candidate,
                components,
                unchanged,
            },
            pending_operation,
        ))
    }

    /// Seal the live components as one candidate, reusing the checkpoint's signed bytes for
    /// every component `dirty` proves was not touched by the command.
    ///
    /// A dirty component is sealed exactly as [`Self::seal_with_registry`] seals it; when the
    /// result still equals the checkpoint's sealed component byte for byte, the mask records
    /// it as unchanged so the install keeps the checkpoint's live component rather than
    /// taking an equal-value replacement. The composite binding signature and the sealed
    /// capacity check cover the whole candidate either way, so the emitted state is
    /// byte-identical to what [`Self::seal`] would produce for the same live components.
    fn seal_from_checkpoint(
        &self,
        checkpoint: &SealedServiceState,
        dirty: ComponentTracker,
        revision: ratahq_store::SnapshotRevision,
    ) -> Result<(SealedServiceState, ComponentTracker), ServiceError> {
        let Self {
            identity,
            sessions,
            pdp,
            directory,
            custody,
            ..
        } = self;
        let mut unchanged = ComponentTracker::default();

        // Same component order as `seal_with_registry`, so error precedence matches.
        let directory = if dirty.directory {
            let snapshot =
                serde_json::to_vec(directory).map_err(|error| ServiceError::StartRefused {
                    detail: format!("the principal directory did not serialize: {error}"),
                })?;
            let signature_hex = custody.directory_snapshot().sign_snapshot(&snapshot);
            let sealed = SealedDirectorySnapshot {
                snapshot,
                signature_hex,
            };
            unchanged.directory = sealed == checkpoint.directory;
            sealed
        } else {
            unchanged.directory = true;
            checkpoint.directory.clone()
        };
        let identity = if dirty.identity {
            let sealed = identity.seal(custody.identity_snapshot())?;
            unchanged.identity = sealed == checkpoint.identity;
            sealed
        } else {
            unchanged.identity = true;
            checkpoint.identity.clone()
        };
        let sessions = if dirty.sessions {
            let sealed = sessions.seal(custody.authn_snapshot())?;
            unchanged.sessions = sealed == checkpoint.sessions;
            sealed
        } else {
            unchanged.sessions = true;
            checkpoint.sessions.clone()
        };
        let decisions = if dirty.pdp {
            let sealed = pdp.seal(custody.authz_snapshot())?;
            unchanged.pdp = sealed == checkpoint.decisions;
            sealed
        } else {
            unchanged.pdp = true;
            checkpoint.decisions.clone()
        };
        let registry = if dirty.registry {
            let sealed = self.registry.seal(custody.registry_snapshot())?;
            unchanged.registry = sealed == checkpoint.registry;
            sealed
        } else {
            unchanged.registry = true;
            checkpoint.registry.clone()
        };
        let client_authority = if dirty.client_auth {
            let mut bytes = Vec::new();
            self.client_auth
                .write_snapshot(&mut bytes)
                .map_err(|error| ServiceError::StartRefused {
                    detail: format!("the client authority did not serialize: {error}"),
                })?;
            unchanged.client_auth = bytes == checkpoint.client_authority;
            bytes
        } else {
            unchanged.client_auth = true;
            checkpoint.client_authority.clone()
        };

        let binding_signature_hex =
            custody
                .directory_snapshot()
                .sign_message(&composite_binding_message(
                    &identity.snapshot,
                    &sessions.snapshot,
                    &decisions.snapshot,
                    &directory.snapshot,
                    &registry.snapshot,
                    &client_authority,
                    revision,
                ));

        let candidate = SealedServiceState {
            identity,
            sessions,
            decisions,
            registry,
            client_authority,
            directory,
            binding_signature_hex,
            revision,
        };
        // O(1) length summation over already-sealed bytes — exactly the budget
        // `seal_with_registry` enforces before serializing, without metering a second pass.
        candidate.check_capacity(crate::snapshot_capacity::MAX_AUTHORITY_BYTES)?;
        Ok((candidate, unchanged))
    }

    /// Reinstate any checkpoint originals captured in [`Self::staging_backup`], discarding the
    /// mutated working copies together with any transaction-local pending records.
    fn rollback_staging_backup(&mut self, checkpoint: &mut SealedServiceState) {
        if let Some(backup) = self.staging_backup.take() {
            if let Some(checkpoint_sessions) = backup.checkpoint_sessions {
                checkpoint.sessions = checkpoint_sessions;
            }
            let LiveComponents {
                identity,
                sessions,
                pdp,
                directory,
                registry,
                client_auth,
            } = backup.components;
            if let Some(identity) = identity {
                self.identity = identity;
            }
            if let Some(sessions) = sessions {
                self.sessions = sessions;
            }
            if let Some(pdp) = pdp {
                self.pdp = pdp;
            }
            if let Some(directory) = directory {
                self.directory = directory;
            }
            if let Some(registry) = registry {
                self.registry = registry;
            }
            self.client_auth.discard_pending();
            if let Some(client_auth) = client_auth {
                self.client_auth = client_auth;
            }
        } else {
            self.client_auth.discard_pending();
        }
        self.pending_operation = None;
        self.dirty = ComponentTracker::default();
    }

    /// Reinstate the checkpoint originals captured in [`Self::staging_backup`] and return the
    /// mutated working copies that replaced them.
    ///
    /// Used on the success path of [`Self::stage_command_on_checkpoint`]: live memory goes
    /// back to the checkpoint while the durable write is awaited, and the returned working
    /// copies — already mutated by the command — ride inside the staged candidate so the
    /// acknowledged install needs no decode.
    fn take_staged_components(&mut self) -> Box<LiveComponents> {
        let mut components = self
            .staging_backup
            .take()
            .map(|backup| Box::new(backup.components))
            .unwrap_or_default();
        if let Some(identity) = components.identity.as_mut() {
            std::mem::swap(&mut self.identity, identity);
        }
        if let Some(sessions) = components.sessions.as_mut() {
            std::mem::swap(&mut self.sessions, sessions);
        }
        if let Some(pdp) = components.pdp.as_mut() {
            std::mem::swap(&mut self.pdp, pdp);
        }
        if let Some(directory) = components.directory.as_mut() {
            std::mem::swap(&mut self.directory, directory);
        }
        if let Some(registry) = components.registry.as_mut() {
            std::mem::swap(&mut self.registry, registry);
        }
        if let Some(client_auth) = components.client_auth.as_mut() {
            std::mem::swap(&mut self.client_auth, client_auth);
        }
        self.client_auth.discard_pending();
        self.pending_operation = None;
        self.dirty = ComponentTracker::default();
        components
    }

    /// Install a candidate staged by [`Self::stage_command_on_checkpoint`] after its durable
    /// acknowledgement, and return the sealed state for the wrapper to cache as the next
    /// checkpoint.
    ///
    /// The result equals [`Self::install_sealed_candidate`] on the same candidate: for every
    /// component whose sealed bytes changed, the already-mutated working copy moves into
    /// live memory — it is exactly the state those bytes were sealed from — and a component
    /// whose bytes equal the checkpoint's keeps the checkpoint's live component. The six-
    /// component binding signature is not re-verified: it authenticates bytes read from
    /// storage, and this candidate was sealed by this process and never left memory.
    ///
    /// The decision point is the one component that still decodes: its decision cache and
    /// event log are deliberately outside the seal, so installing a mutated working copy
    /// would install process-local state a fresh decode does not carry. One verified decode
    /// on a changed `decisions` component keeps installed live memory exactly equal to the
    /// candidate's decode, which is what the staging oracle compares.
    pub(crate) fn install_staged_candidate(
        &mut self,
        staged: StagedCandidate,
        expected_revision: ratahq_store::SnapshotRevision,
    ) -> Result<SealedServiceState, ServiceError> {
        if staged.candidate.revision != expected_revision {
            return Err(ServiceError::StaleSealedState {
                detail: format!(
                    "sealed at revision {} but installation expected revision {}",
                    staged.candidate.revision, expected_revision
                ),
            });
        }
        let StagedCandidate {
            candidate,
            components,
            unchanged,
        } = staged;
        // The only fallible step runs before anything installs.
        let pdp = (!unchanged.pdp)
            .then(|| decode_decisions(&self.custody, &candidate.decisions))
            .transpose()?;
        let LiveComponents {
            identity,
            sessions,
            pdp: _,
            directory,
            registry,
            client_auth,
        } = *components;

        if !unchanged.identity
            && let Some(identity) = identity
        {
            self.identity = identity;
        }
        if !unchanged.sessions
            && let Some(sessions) = sessions
        {
            self.sessions = sessions;
        }
        if let Some(pdp) = pdp {
            self.pdp = pdp;
        }
        if !unchanged.directory
            && let Some(directory) = directory
        {
            self.directory = directory;
        }
        if !unchanged.registry
            && let Some(registry) = registry
        {
            self.registry = registry;
        }
        self.client_auth.discard_pending();
        if !unchanged.client_auth
            && let Some(client_auth) = client_auth
        {
            self.client_auth = client_auth;
        }
        self.pending_operation = None;
        self.dirty = ComponentTracker::default();
        self.staging_backup = None;
        Ok(candidate)
    }

    /// Test-only: every live component, including process-local state no seal covers (the
    /// decision cache and event log, pending records), for whole-state equality checks.
    #[cfg(test)]
    pub(crate) fn debug_components(&self) -> String {
        format!(
            "{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}",
            self.identity,
            self.sessions,
            self.pdp,
            self.directory,
            self.registry,
            self.client_auth,
            self.pending_operation
        )
    }

    /// Reinstall the checkpoint after a staging failure. A failed reinstall leaves live
    /// memory uncertain relative to durable state, so it reports as
    /// [`ServiceError::CheckpointReinstallFailed`] for the persistence wrapper to poison on.
    fn reinstall_checkpoint(
        &mut self,
        checkpoint: &SealedServiceState,
        current_revision: ratahq_store::SnapshotRevision,
    ) -> Result<(), ServiceError> {
        self.install_sealed_candidate(checkpoint, current_revision)
            .map_err(|error| ServiceError::CheckpointReinstallFailed {
                detail: error.to_string(),
            })
    }

    /// Verify and atomically install every component of a staged service state.
    ///
    /// Expected-revision binding stays here, not in the decoder: a candidate is installed only
    /// at the revision persistence asked for. Cryptographic verification of the six components
    /// is the private verified-composite decoder.
    pub(crate) fn install_sealed_candidate(
        &mut self,
        sealed: &SealedServiceState,
        expected_revision: ratahq_store::SnapshotRevision,
    ) -> Result<(), ServiceError> {
        if sealed.revision != expected_revision {
            return Err(ServiceError::StaleSealedState {
                detail: format!(
                    "sealed at revision {} but installation expected revision {}",
                    sealed.revision, expected_revision
                ),
            });
        }

        let verified = VerifiedComposite::decode(&self.custody, sealed)?;
        self.identity = verified.identity;
        self.sessions = verified.sessions;
        self.pdp = verified.pdp;
        self.directory = verified.directory;
        self.registry = verified.registry;
        self.client_auth.discard_pending();
        self.client_auth = verified.client_auth;
        // Pending operation bytes are transaction-local and are never sealed into authority.
        self.pending_operation = None;
        self.dirty = ComponentTracker::default();
        self.staging_backup = None;
        Ok(())
    }

    /// Rehydrate a service from sealed state, under freshly established custody.
    ///
    /// Custody comes from the operator's configuration, never from the snapshot. Each component
    /// is verified under the key the operator configured before any of it is installed, and the
    /// service is only assembled once every component has verified: a partially restored
    /// service would be a service whose state nobody signed.
    ///
    /// # Freshness
    ///
    /// Restores are fresh when the store is reachable and the revision is current.
    /// `current_revision` is the revision the caller has JUST read from the durable store; the
    /// sealed state refuses unless its own bound revision equals it exactly. An older sealed
    /// revision would roll durable state back to a complete but superseded one; a sealed
    /// revision the store has never reached claims a lineage the store does not know. Either
    /// difference refuses with [`ServiceError::StaleSealedState`]. A caller that cannot reach
    /// the store cannot supply a current revision, and must refuse rather than call this with a
    /// guess — there is no argument shape that skips the comparison. The decoder below does not
    /// perform this check: freshness is this equality, not a property of signature verification.
    ///
    /// # Instance binding
    ///
    /// The instance id arrives through `config`, exactly as at start. The restored service's
    /// administration check binds to THAT configured id, not to any instance that sealed the
    /// state: a maintenance token minted by the sealing instance is foreign to a restore under
    /// a different instance id, and only a token derived from the restoring instance's own
    /// custody and configured id can open its administration doors. Custody is established
    /// here, before decode, so instance binding cannot be folded into cryptographic restore.
    ///
    /// The durable contribution chain head must match the sealed count and digest exactly.
    /// An absent head is accepted only for an empty sealed chain. This O(1) check does not
    /// replay historical rows; contribution reads query the store and verify returned bytes.
    pub fn restore_sealed_with_chain_head(
        config: ServiceConfig,
        sealed: &SealedServiceState,
        current_revision: ratahq_store::SnapshotRevision,
        head: Option<ratahq_store::ContributionChainHead>,
    ) -> Result<Self, ServiceError> {
        let service = Self::restore_sealed(config, sealed, current_revision)?;
        service.verify_contribution_chain_head(head.as_ref())?;
        Ok(service)
    }

    /// Composite-only restore for the persistence boundary, which verifies the durable chain
    /// head before returning any service to callers.
    pub(crate) fn restore_sealed(
        config: ServiceConfig,
        sealed: &SealedServiceState,
        current_revision: ratahq_store::SnapshotRevision,
    ) -> Result<Self, ServiceError> {
        let history_retention_seconds = configured_business_history_retention_seconds()?;
        let custody = ServiceCustody::establish(config.custody, &config.instance_id)?;
        let contextual_evidence = crate::contextual_evidence::ContextualEvidence::establish(
            &custody,
            &config.contextual_evidence,
        )?;

        // The freshness anchor: the sealed state names the store revision it was sealed at,
        // and it must BE the store's current revision — equality, not "not newer". Equality
        // is what an unreachable store cannot fake, because the caller cannot supply a value
        // it did not read. This comparison runs first, before decode installs anything.
        if sealed.revision != current_revision {
            return Err(ServiceError::StaleSealedState {
                detail: format!(
                    "sealed at revision {} but the store is at revision {}",
                    sealed.revision, current_revision
                ),
            });
        }

        let verified = VerifiedComposite::decode(&custody, sealed)?;

        // This is sound ONLY because `ConstitutionalBootstrap` is a stateless unit type, so a
        // bootstrap taken from a throwaway register mints the same capabilities as one taken
        // from the restored register. If a bootstrap ever gains register-bound state, this line
        // becomes a real defect: it would mint against the wrong register.
        //
        // The bootstrap from this construction is dropped: the restored register carries the
        // state, and the service keeps the bootstrap it needs for minting from the fresh
        // register below.
        let (_, bootstrap) = IdentityRegister::new(config.operator, config.handle_key);

        Ok(Self {
            control_scope: config.control_scope.clone(),
            identity: verified.identity,
            bootstrap,
            sessions: verified.sessions,
            pdp: verified.pdp,
            directory: verified.directory,
            registry: verified.registry,
            client_auth: verified.client_auth,
            pending_operation: None,
            dirty: ComponentTracker::default(),
            staging_backup: None,
            custody,
            contextual_evidence,
            history_retention_seconds,
        })
    }
}

/// Canonical binding over the six sealed component byte vectors and the revision they claim.
///
/// Signing and verification use the same helper so a seal cannot cover a different tuple than
/// restore checks. Each component is still restored under its own configured key; this message
/// is the composite binding, not a merged cryptographic domain.
fn composite_binding_message(
    identity: &[u8],
    sessions: &[u8],
    decisions: &[u8],
    directory: &[u8],
    registry: &[u8],
    client_authority: &[u8],
    revision: ratahq_store::SnapshotRevision,
) -> Vec<u8> {
    crate::directory_snapshot::state_binding_message(
        [
            identity,
            sessions,
            decisions,
            directory,
            registry,
            client_authority,
        ],
        revision,
    )
}

/// Six components restored under configured keys after the composite binding verifies.
///
/// This is authentication and parsing of a sealed composite, not freshness or instance
/// identity. Callers compare `sealed.revision` with the store's current revision (restore) or
/// the expected installation revision (candidate install) before decoding, and they establish
/// custody from the operator's configured instance id independently. Identity, session,
/// authorization, registry, directory, and client-authority keys remain distinct.
struct VerifiedComposite {
    identity: IdentityRegister,
    sessions: SessionAuthority,
    pdp: PolicyDecisionPoint,
    directory: PrincipalDirectory,
    registry: ApplicationRegistry,
    client_auth: ClientAuthAuthority,
}

impl VerifiedComposite {
    fn decode(custody: &ServiceCustody, sealed: &SealedServiceState) -> Result<Self, ServiceError> {
        sealed.check_capacity(crate::snapshot_capacity::MAX_AUTHORITY_BYTES)?;
        // The binding is the only check that can tell a spliced composite from a state that
        // was actually sealed as one. It is recomputed over the sealed state's OWN revision,
        // which the signature therefore covers: rewriting the revision to match the store
        // invalidates the binding. Equality with the store's current revision is a separate
        // freshness check at restore, not this decoder.
        let directory_key = custody.directory_verifying()?;
        directory_key.verify_message(
            &composite_binding_message(
                &sealed.identity.snapshot,
                &sealed.sessions.snapshot,
                &sealed.decisions.snapshot,
                &sealed.directory.snapshot,
                &sealed.registry.snapshot,
                &sealed.client_authority,
                sealed.revision,
            ),
            &sealed.binding_signature_hex,
        )?;
        directory_key
            .verify_snapshot(&sealed.directory.snapshot, &sealed.directory.signature_hex)?;

        let directory = parse_verified_directory(&sealed.directory)?;
        let identity = decode_identity(custody, &sealed.identity)?;
        let sessions = decode_sessions(custody, &sealed.sessions)?;
        let pdp = decode_decisions(custody, &sealed.decisions)?;
        let registry = decode_registry(custody, &sealed.registry)?;
        let client_auth = restore_client_authority(&sealed.client_authority)?;

        Ok(Self {
            identity,
            sessions,
            pdp,
            directory,
            registry,
            client_auth,
        })
    }
}

/// The mutated working copies captured during [`RataHqService::stage_command_on_checkpoint`].
/// Untouched components remain `None` so staging never clones or decodes them.
#[derive(Default)]
pub(crate) struct LiveComponents {
    pub identity: Option<IdentityRegister>,
    pub sessions: Option<SessionAuthority>,
    pub pdp: Option<PolicyDecisionPoint>,
    pub directory: Option<PrincipalDirectory>,
    pub registry: Option<ApplicationRegistry>,
    pub client_auth: Option<ClientAuthAuthority>,
}

fn parse_verified_directory(
    sealed: &SealedDirectorySnapshot,
) -> Result<PrincipalDirectory, ServiceError> {
    serde_json::from_slice(&sealed.snapshot).map_err(|error| {
        ServiceError::DirectorySignatureInvalid {
            detail: format!("the verified directory snapshot did not parse: {error}"),
        }
    })
}

fn decode_identity(
    custody: &ServiceCustody,
    sealed: &ratahq_identity::snapshot::SealedRegisterSnapshot,
) -> Result<IdentityRegister, ServiceError> {
    Ok(IdentityRegister::restore_sealed(
        sealed,
        &ratahq_identity::snapshot::SnapshotVerifyingKey::from_configured_hex(
            &custody.identity_snapshot().verification_key_hex(),
        )?,
    )?)
}

fn decode_sessions(
    custody: &ServiceCustody,
    sealed: &ratahq_authn::authority_snapshot::SealedAuthoritySnapshot,
) -> Result<SessionAuthority, ServiceError> {
    Ok(SessionAuthority::restore_sealed(
        sealed,
        &ratahq_authn::authority_snapshot::AuthoritySnapshotVerifyingKey::from_configured_hex(
            &custody.authn_snapshot().verification_key_hex(),
        )?,
    )?)
}

fn decode_decisions(
    custody: &ServiceCustody,
    sealed: &ratahq_authz::snapshot::SealedPdpSnapshot,
) -> Result<PolicyDecisionPoint, ServiceError> {
    Ok(PolicyDecisionPoint::restore_sealed(
        sealed,
        &ratahq_authz::snapshot::SnapshotVerifyingKey::from_configured_hex(
            &custody.authz_snapshot().verification_key_hex(),
        )?,
    )?)
}

fn decode_registry(
    custody: &ServiceCustody,
    sealed: &ratahq_tenancy::snapshot::SealedRegistrySnapshot,
) -> Result<ApplicationRegistry, ServiceError> {
    Ok(ApplicationRegistry::restore_sealed(
        sealed,
        &custody.registry_verifying()?,
    )?)
}

#[cfg(all(test, ratahq_write_path_profile))]
#[path = "write_path_profile.rs"]
mod write_path_profile;

fn restore_client_authority(bytes: &[u8]) -> Result<ClientAuthAuthority, ServiceError> {
    let state: ClientAuthState =
        serde_json::from_slice(bytes).map_err(|error| ServiceError::StartRefused {
            detail: format!("the bound client authority did not decode: {error}"),
        })?;
    Ok(ClientAuthAuthority::restore(state)?)
}

/// Every sealed component of the service's state, signed under the service's keys.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SealedServiceState {
    pub identity: ratahq_identity::snapshot::SealedRegisterSnapshot,
    pub sessions: ratahq_authn::authority_snapshot::SealedAuthoritySnapshot,
    pub decisions: ratahq_authz::snapshot::SealedPdpSnapshot,
    pub directory: SealedDirectorySnapshot,
    pub registry: ratahq_tenancy::snapshot::SealedRegistrySnapshot,
    /// Canonical client registration, grant, replay and token authority bytes. These bytes are
    /// not trusted alone: their digest is covered by `binding_signature_hex` and restore parses
    /// them only after that six-component binding verifies.
    pub client_authority: Vec<u8>,
    /// A signature over the digests of all six components together, AND the revision.
    ///
    /// Each component proves it was sealed by this operator. Only this proves they were sealed
    /// at the same moment. Without it, components signed at different times can be spliced —
    /// an older directory onto a newer session authority — and every individual signature still
    /// verifies while the composite restores authority that was withdrawn.
    pub binding_signature_hex: String,
    /// The durable store revision this state was sealed at.
    ///
    /// Not optional, by construction: a sealed state with no revision would be a freshness
    /// check that silently skips itself. The revision is a field of the signed binding message,
    /// so this value cannot be rewritten without invalidating `binding_signature_hex`.
    pub revision: ratahq_store::SnapshotRevision,
}

const SEALED_SERVICE_STATE_FORMAT_VERSION: u32 = 8;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SealedComponentWire<B: AsRef<[u8]> + From<Vec<u8>> = Vec<u8>, S = String> {
    #[serde(
        serialize_with = "crate::sealed_bytes::bytes::serialize",
        deserialize_with = "crate::sealed_bytes::bytes::deserialize_into"
    )]
    snapshot: B,
    signature_hex: S,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SealedServiceStateWire<B: AsRef<[u8]> + From<Vec<u8>> = Vec<u8>, S = String> {
    format_version: u32,
    identity: SealedComponentWire<B, S>,
    sessions: SealedComponentWire<B, S>,
    decisions: SealedComponentWire<B, S>,
    directory: SealedComponentWire<B, S>,
    registry: SealedComponentWire<B, S>,
    #[serde(
        serialize_with = "crate::sealed_bytes::bytes::serialize",
        deserialize_with = "crate::sealed_bytes::bytes::deserialize_into"
    )]
    client_authority: B,
    binding_signature_hex: S,
    revision: u64,
}

impl SealedServiceState {
    /// Canonical payload budgets. The hard publication limit always covers every byte;
    /// ordinary commits reserve a separate partition for standalone presentation grants.
    pub(crate) fn check_capacity(&self, limit: usize) -> Result<(), ServiceError> {
        let lengths = [
            self.identity.snapshot.len(),
            self.sessions.snapshot.len(),
            self.decisions.snapshot.len(),
            self.directory.snapshot.len(),
            self.registry.snapshot.len(),
            self.client_authority.len(),
        ];
        let total = lengths.into_iter().try_fold(0usize, |total, length| {
            total
                .checked_add(length)
                .filter(|total| *total <= crate::snapshot_capacity::MAX_AUTHORITY_BYTES)
                .ok_or_else(|| {
                    crate::snapshot_capacity::refused(crate::snapshot_capacity::MAX_AUTHORITY_BYTES)
                })
        })?;
        // Most snapshots fit without partition accounting. When the combined payload
        // exceeds the ordinary budget, measure the candidate itself: staging has already
        // restored live memory, whose grant map may differ from this candidate.
        if total > limit {
            #[derive(Deserialize)]
            struct GrantPartition<'a> {
                #[serde(borrow)]
                owner_presentation_grants: Option<&'a serde_json::value::RawValue>,
                #[serde(borrow)]
                owner_grant_consent_revisions: Option<&'a serde_json::value::RawValue>,
            }
            let partition: GrantPartition<'_> = serde_json::from_slice(&self.client_authority)
                .map_err(|_| crate::snapshot_capacity::refused(limit))?;
            let grant_bytes = partition.owner_presentation_grants.map_or(0, |grants| {
                crate::client_auth::OWNER_GRANT_MEMBER_BYTES + grants.get().len()
            }) + partition
                .owner_grant_consent_revisions
                .map_or(0, |revisions| {
                    crate::client_auth::OWNER_GRANT_REVISION_MEMBER_BYTES + revisions.get().len()
                });
            if grant_bytes > crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES {
                return Err(crate::snapshot_capacity::refused(
                    crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES,
                ));
            }
            if total
                .checked_sub(grant_bytes)
                .is_none_or(|ordinary| ordinary > limit)
            {
                return Err(crate::snapshot_capacity::refused(limit));
            }
        }
        // Generated signatures are fixed-size. Refuse pathological caller-built wire
        // values before JSON could allocate for them; cryptographic checks remain separate.
        for signature in [
            &self.identity.signature_hex,
            &self.sessions.signature_hex,
            &self.decisions.signature_hex,
            &self.directory.signature_hex,
            &self.registry.signature_hex,
            &self.binding_signature_hex,
        ] {
            if signature.len() > 128 {
                return Err(crate::snapshot_capacity::refused(limit));
            }
        }
        Ok(())
    }

    /// Encode the complete opaque store payload. The explicit version makes legacy-incomplete
    /// and future formats fail closed instead of being interpreted as current authority.
    pub fn to_bytes(&self) -> Result<Vec<u8>, ServiceError> {
        self.check_capacity(crate::snapshot_capacity::MAX_AUTHORITY_BYTES)?;
        serde_json::to_vec(&SealedServiceStateWire {
            format_version: SEALED_SERVICE_STATE_FORMAT_VERSION,
            identity: SealedComponentWire {
                snapshot: std::borrow::Cow::Borrowed(self.identity.snapshot.as_slice()),
                signature_hex: self.identity.signature_hex.as_str(),
            },
            sessions: SealedComponentWire {
                snapshot: std::borrow::Cow::Borrowed(self.sessions.snapshot.as_slice()),
                signature_hex: self.sessions.signature_hex.as_str(),
            },
            decisions: SealedComponentWire {
                snapshot: std::borrow::Cow::Borrowed(self.decisions.snapshot.as_slice()),
                signature_hex: self.decisions.signature_hex.as_str(),
            },
            directory: SealedComponentWire {
                snapshot: std::borrow::Cow::Borrowed(self.directory.snapshot.as_slice()),
                signature_hex: self.directory.signature_hex.as_str(),
            },
            registry: SealedComponentWire {
                snapshot: std::borrow::Cow::Borrowed(self.registry.snapshot.as_slice()),
                signature_hex: self.registry.signature_hex.as_str(),
            },
            client_authority: std::borrow::Cow::Borrowed(self.client_authority.as_slice()),
            binding_signature_hex: self.binding_signature_hex.as_str(),
            revision: self.revision.0,
        })
        .map_err(|error| ServiceError::StartRefused {
            detail: format!("the complete sealed service state did not serialize: {error}"),
        })
    }

    /// Decode the complete opaque store payload. Cryptographic and semantic revalidation still
    /// happens in [`RataHqService::restore_sealed_with_chain_head`] or `install_sealed_candidate`.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ServiceError> {
        if bytes.len() > ratahq_store::MAX_SERVICE_SNAPSHOT_BYTES {
            return Err(crate::snapshot_capacity::refused(
                ratahq_store::MAX_SERVICE_SNAPSHOT_BYTES,
            ));
        }
        let wire: SealedServiceStateWire =
            serde_json::from_slice(bytes).map_err(|error| ServiceError::StartRefused {
                detail: format!("the complete sealed service state did not decode: {error}"),
            })?;
        if wire.format_version != SEALED_SERVICE_STATE_FORMAT_VERSION {
            return Err(ServiceError::StartRefused {
                detail: format!(
                    "sealed service state format version {} is unsupported; expected {}",
                    wire.format_version, SEALED_SERVICE_STATE_FORMAT_VERSION
                ),
            });
        }
        let sealed = Self {
            identity: ratahq_identity::snapshot::SealedRegisterSnapshot {
                snapshot: wire.identity.snapshot,
                signature_hex: wire.identity.signature_hex,
            },
            sessions: ratahq_authn::authority_snapshot::SealedAuthoritySnapshot {
                snapshot: wire.sessions.snapshot,
                signature_hex: wire.sessions.signature_hex,
            },
            decisions: ratahq_authz::snapshot::SealedPdpSnapshot {
                snapshot: wire.decisions.snapshot,
                signature_hex: wire.decisions.signature_hex,
            },
            directory: SealedDirectorySnapshot {
                snapshot: wire.directory.snapshot,
                signature_hex: wire.directory.signature_hex,
            },
            registry: ratahq_tenancy::snapshot::SealedRegistrySnapshot {
                snapshot: wire.registry.snapshot,
                signature_hex: wire.registry.signature_hex,
            },
            client_authority: wire.client_authority,
            binding_signature_hex: wire.binding_signature_hex,
            revision: ratahq_store::SnapshotRevision(wire.revision),
        };
        sealed.check_capacity(crate::snapshot_capacity::MAX_AUTHORITY_BYTES)?;
        Ok(sealed)
    }
}

/// What a command produced, together with the obligations its permit named.
///
/// `ratahq-authz` states that the permit is the only holder of the obligations an enforcement
/// point must discharge, and that they are discharged while the effect runs. Typed commands
/// removed the caller's access to the permit, which removed its access to the obligations —
/// so they are returned here instead. This does not discharge them; nothing in this service
/// can, because what discharging means is specific to the obligation. It makes them impossible
/// to be unaware of.
#[derive(Debug)]
#[must_use = "the obligations this permit named still have to be discharged"]
pub struct Discharged<Outcome> {
    outcome: Outcome,
    obligations: BTreeSet<ObligationId>,
}

impl<Outcome> Discharged<Outcome> {
    /// The obligations the permit named. Empty means the policy attached none.
    pub fn obligations(&self) -> &BTreeSet<ObligationId> {
        &self.obligations
    }

    /// Take the outcome, acknowledging the obligations have been dealt with.
    pub fn into_outcome(self) -> Outcome {
        self.outcome
    }
}

/// Refuse unless the permission names the tenant and application the effect will touch.
///
/// The decision is taken over `permission.tenant` and `permission.application`. If the effect
/// then names a different pair, the permit authorized one target and the command changed
/// another — `require_action` alone cannot see that, because both carry the same action string.
fn require_target(
    permission: &RequestedPermission,
    action: &'static str,
    tenant: &str,
    application: &str,
) -> Result<(), ServiceError> {
    if permission.tenant.as_str() == tenant && permission.application.as_str() == application {
        return Ok(());
    }
    Err(ServiceError::TargetMismatch {
        action,
        authorized: format!("{}/{}", permission.tenant, permission.application),
        attempted: format!("{tenant}/{application}"),
    })
}

/// Refuse unless the permission being admitted authorizes the action this command performs.
///
/// Without this, `action` is a label on an error message and nothing more: a decision taken for
/// a harmless action would admit a permit that a privileged effect then used. The decision and
/// the effect have to be about the same thing.
fn require_action(
    permission: &RequestedPermission,
    action: &'static str,
) -> Result<(), ServiceError> {
    if permission.action.as_str() == action {
        return Ok(());
    }
    Err(ServiceError::ActionMismatch {
        action,
        presented: permission.action.to_string(),
    })
}

/// The registry role an enrolled identity role carries, if it carries one.
///
/// Two vocabularies meet here and they are not the same vocabulary. `ratahq-identity` models who
/// may act on *people*; `ratahq-tenancy` models who may act on the *control plane*. Only two
/// roles correspond, and the rest deliberately map to nothing rather than to something
/// plausible: silently granting registry administration to a role that was never reviewed for it
/// is exactly the "one undifferentiated super-role" the registry contract forbids.
///
/// `SubjectController` in particular maps to `None`. Someone who may link their own accounts has
/// no business registering applications.
fn registry_role_for(role: IdentityActorRole) -> Option<RegistryRole> {
    match role {
        IdentityActorRole::TenantAdministrator => {
            Some(RegistryRole::TenantApplicationAdministrator)
        }
        IdentityActorRole::ConstitutionalPolicyAuthority => {
            Some(RegistryRole::ConstitutionalAuthority)
        }
        IdentityActorRole::SubjectController
        | IdentityActorRole::IdentityAdjudicator
        | IdentityActorRole::IndependentReviewer
        | IdentityActorRole::ApplicationOperator
        | IdentityActorRole::SupportPersonnel => None,
    }
}

impl RataHqService {
    /// Read-only view of the tenant and application registry.
    pub fn registry(&self) -> &ApplicationRegistry {
        &self.registry
    }

    /// Run one registry command through the whole pipeline.
    ///
    /// The same seven steps as [`Self::admit`], with one substitution at the end: instead of
    /// minting a [`RoleCapability`], the derived identity role is translated into a
    /// [`RegistryRole`] and handed to the effect. The registry checks competence against that
    /// value — and because it comes from the verified session's enrolment rather than from the
    /// caller's request, `ratahq-tenancy`'s documented floor ("the actor's role is a
    /// caller-supplied enum") does not apply to a registry held here.
    ///
    /// This is the pipeline for registry commands, but it is not the *only* way to reach the
    /// registry: [`Self::registry_administration`] hands out `&mut` access to a holder of a
    /// [`MaintenanceToken`] for explicit local-custody post-handoff maintenance. Typed durable
    /// genesis does not receive or expose that token. What this method guarantees is narrower
    /// and worth stating exactly — a caller *without* the token has no mutable maintenance path
    /// to the registry, and every command that goes through here has its action authorized and
    /// its role derived rather than supplied. The shared authorization context does not mint a
    /// registry role on its own: translation stays here so identity capability minting cannot
    /// be confused with tenancy competence.
    pub(crate) fn admit_registry<Outcome>(
        &mut self,
        presented: &SessionId,
        now: UnixSeconds,
        action: &'static str,
        permission: &RequestedPermission,
        effect: impl FnOnce(
            &mut ApplicationRegistry,
            RegistryRole,
            &PermitToAct<'_>,
        ) -> Result<Outcome, ServiceError>,
    ) -> Result<Discharged<Outcome>, ServiceError> {
        let context = self.authorization_context(presented, now, permission)?;

        require_action(permission, action)?;
        let registry_role = context.registry_role(action)?;

        self.touch_registry();
        self.touch_pdp();
        let Self { registry, pdp, .. } = self;
        let admitted = context.admit_decision(pdp, action)?;

        let obligations = admitted.obligations().clone();
        Ok(Discharged {
            outcome: effect(registry, registry_role, &admitted)?,
            obligations,
        })
    }

    /// Register a tenant, through the pipeline.
    pub fn register_tenant(
        &mut self,
        presented: &SessionId,
        now: UnixSeconds,
        permission: &RequestedPermission,
        record: ratahq_tenancy::record::TenantRecord,
    ) -> Result<Discharged<()>, ServiceError> {
        require_action(permission, "register-tenant")?;
        if permission.tenant.as_str() != record.tenant().as_str() {
            return Err(ServiceError::TargetMismatch {
                action: "register-tenant",
                authorized: permission.tenant.to_string(),
                attempted: record.tenant().to_string(),
            });
        }
        self.admit_registry(
            presented,
            now,
            "register-tenant",
            permission,
            |registry, role, _| Ok(registry.register_tenant(record, role)?),
        )
    }

    /// Register an application, through the pipeline.
    ///
    /// The request's `actor_role` field is overwritten with the role derived from the session.
    /// A caller that sets it to `TenantApplicationAdministrator` gains nothing: whatever it
    /// wrote is discarded before the registry sees it.
    pub fn register_application(
        &mut self,
        presented: &SessionId,
        now: UnixSeconds,
        permission: &RequestedPermission,
        mut request: ratahq_tenancy::registry::RegisterApplication,
    ) -> Result<Discharged<ratahq_tenancy::domain::ApplicationId>, ServiceError> {
        require_action(permission, "register-application")?;
        require_target(
            permission,
            "register-application",
            request.record.owning_tenant().as_str(),
            request.record.application().as_str(),
        )?;
        self.admit_registry(
            presented,
            now,
            "register-application",
            permission,
            move |registry, role, _| {
                request.actor_role = role;
                Ok(registry.register_application(request)?)
            },
        )
    }

    /// Transition an application's lifecycle, through the pipeline.
    ///
    /// As with registration, the request's `actor_role` is replaced by the derived role.
    ///
    /// # Suspension ends the application's session capacity
    ///
    /// The registry contract refuses a suspended application "new sessions, commands,
    /// queries". Tenancy's own transition revokes the application's credential epoch; this
    /// command completes the revocation by advancing the session authority's
    /// application-family epoch once the transition has landed, so both halves of session
    /// capacity end at the transition: sessions issued before suspension stop verifying, and
    /// unspent authentication facts about the application stop issuing.
    ///
    /// Decommissioning and tombstoning deliberately do NOT carry this call. The contract's
    /// session-ending language — "reject new sessions" — belongs to suspension alone; a
    /// decommissioning application still settles its in-flight operations, and tombstoning is
    /// only reachable through decommissioning, by which point the record is leaving the
    /// registry.
    ///
    /// # Which path carries this
    ///
    /// Only this typed command does. [`Self::registry_administration`] hands the registry out
    /// as `&mut` to a maintenance-token holder, and a transition driven through that door does
    /// not advance the session authority: that door is the residual floor documented on it,
    /// and a caller that transitions through it owns any matching session revocation itself.
    pub fn transition_application(
        &mut self,
        presented: &SessionId,
        now: UnixSeconds,
        permission: &RequestedPermission,
        mut request: ratahq_tenancy::registry::TransitionApplication,
    ) -> Result<Discharged<()>, ServiceError> {
        require_action(permission, "transition-application")?;
        // Both dimensions. Comparing the application alone let a permit for tenant-a/app-x
        // transition an app-x that the registry owns under tenant-b: authorization and the
        // registry can disagree about an application's tenant, and the permit is only about
        // the pair it names.
        let owning_tenant = self
            .registry
            .application(&request.application)
            .map(|record| record.owning_tenant().to_string())
            .ok_or_else(|| {
                ServiceError::Tenancy(ratahq_tenancy::TenancyError::ApplicationNotFound {
                    application: request.application.clone(),
                })
            })?;
        require_target(
            permission,
            "transition-application",
            &owning_tenant,
            request.application.as_str(),
        )?;
        let target = request.application.clone();
        let to = request.to;
        let discharged = self.admit_registry(
            presented,
            now,
            "transition-application",
            permission,
            move |registry, role, _| {
                request.actor_role = role;
                Ok(registry.transition(request)?)
            },
        )?;
        // The transition landed, so the registry holds this identifier under its own grammar;
        // the session authority's grammar is the same grammar, so the conversion cannot fail
        // for an identifier the registry just acted on — the `?` guards the invariant, not a
        // caller-reachable case.
        if to == ApplicationLifecycleState::Suspended {
            self.touch_sessions()?;
            let family = ratahq_authn::ApplicationId::new(target.as_str())?;
            self.sessions.revoke_application_family(
                &family,
                RevocationCause::ApplicationSuspension,
                now,
            );
        }
        Ok(discharged)
    }

    /// Resolve an application from the credential reference it presented.
    ///
    /// Deliberately NOT behind `admit_registry`. This is an application authenticating
    /// itself with its own credential, not a human acting in a session, so there is no session to
    /// verify and no enrolled principal to look up. The credential is the authentication.
    pub fn resolve_application(
        &self,
        credential: &ratahq_tenancy::domain::CredentialReference,
        environment: ratahq_tenancy::domain::Environment,
        now: ratahq_tenancy::domain::UnixSeconds,
    ) -> Result<ratahq_tenancy::registry::ResolutionOutcome, ServiceError> {
        Ok(self
            .registry
            .resolve_application(credential, environment, now)?)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::{BTreeMap, BTreeSet};

    use ratahq_authn::domain::SubjectBindingHandle;
    use ratahq_authn::{
        AssuranceCatalog, AssuranceProfile, AssuranceProfileId, FactorClass, ProviderNamespaceId,
        ProviderRouteRegistry,
    };
    use ratahq_authz::policy::PolicyRule;
    use ratahq_authz::{
        ActionId, ActorId, ApplicationId, ContextEpoch, IdentityCertainty, ObligationId, PolicySet,
        PolicySetId, PolicyVersion, PurposeId, ResourceClass, ResourceInstance, ResourceScope,
        RuleEffect, RuleId, TenantId,
    };
    use ratahq_engine::OperatorPrincipal;
    use ratahq_identity::{HandleDerivationKey, domain::ActorRef, event::IdentityActorRole};
    use ratahq_store::SnapshotRevision;

    use super::*;
    use crate::custody::CustodyMaterial;

    const ACTION: &str = "enrol-principal";
    const ACTOR: &str = "actor-genesis-administrator";
    const CONTROLLER_ACTOR: &str = "actor-subject-controller";
    const EARLIER: SnapshotRevision = SnapshotRevision(1);
    const LATER: SnapshotRevision = SnapshotRevision(2);

    fn enrolled(actor: &str, role: IdentityActorRole) -> EnrolledPrincipal {
        EnrolledPrincipal {
            authz_actor: ActorId::new(actor).unwrap(),
            identity_actor: ActorRef::new(actor).unwrap(),
            role,
            certainty: IdentityCertainty::Canonical,
        }
    }

    fn permission(action: &str) -> RequestedPermission {
        RequestedPermission {
            tenant: TenantId::new("tenant-north").unwrap(),
            application: ApplicationId::new("app-ledger").unwrap(),
            resource_class: ResourceClass::new("service-command").unwrap(),
            resource_instance: ResourceInstance::new("enrolment").unwrap(),
            action: ActionId::new(action).unwrap(),
            purpose: PurposeId::new("service-administration").unwrap(),
            context_epoch: ContextEpoch(1),
            expected_policy_version: None,
        }
    }

    fn catalog() -> AssuranceCatalog {
        let profile = AssuranceProfileId::new("assurance.passkey-verified.v1").unwrap();
        let namespace = ProviderNamespaceId::new("namespace.first-party").unwrap();
        let passkey = AssuranceProfile {
            profile: profile.clone(),
            factor_class: FactorClass::Passkey,
            permitted_provider_namespaces: BTreeSet::from([namespace]),
            requires_user_verification: true,
            absolute_session_lifetime_seconds: 3_600,
            idle_session_lifetime_seconds: 900,
            rank: 30,
            step_up_boundaries: BTreeSet::new(),
        };
        AssuranceCatalog::new(BTreeMap::from([(profile.clone(), passkey)]), profile).unwrap()
    }

    fn config_with(directory_snapshot: [u8; 32]) -> ServiceConfig {
        ServiceConfig {
            operator: OperatorPrincipal::new("operator-principal").unwrap(),
            instance_id: InstanceId::new("instance-maintain-v1").unwrap(),
            control_scope: (
                TenantId::new("tenant-north").unwrap(),
                ApplicationId::new("app-ledger").unwrap(),
            ),
            local_genesis_approval: None,
            handle_key: HandleDerivationKey::new("operator-handle-key").unwrap(),
            custody: CustodyMaterial {
                identity_snapshot: [1u8; 32],
                authn_snapshot: [2u8; 32],
                authz_snapshot: [3u8; 32],
                session_signing: [4u8; 32],
                directory_snapshot,
                registry_snapshot: [6u8; 32],
                session_signing_key_id: "service-session-key.v1".to_owned(),
                evidence: crate::EvidenceCustodyMaterial::default(),
            },
            contextual_evidence: crate::ContextualEvidenceCatalog::default(),
            assurance_catalog: catalog(),
            max_authentication_fact_age_seconds: 300,
            provider_routes: ProviderRouteRegistry::from_iter([]),
        }
    }

    fn config() -> ServiceConfig {
        config_with([5u8; 32])
    }

    fn binding(seed: u8) -> SubjectBindingHandle {
        SubjectBindingHandle::parse(format!("sha256:{}", format!("{seed:02x}").repeat(32))).unwrap()
    }

    fn started() -> RataHqService {
        RataHqService::start(config()).unwrap().0
    }

    fn contribution_projection_fields() -> ratahq_store::ContributionProjectionFields {
        ratahq_store::ContributionProjectionFields {
            grant_id: "grant".to_owned(),
            purpose: "living_record".to_owned(),
            recipient: "recipient".to_owned(),
            consent_start: 0,
            consent_end: 1,
            activity_at: 0,
            confidential: false,
            signal_type: "test:affirmation/v1".to_owned(),
            state: ratahq_store::ContributionProjectionState::Active,
        }
    }

    #[test]
    fn refused_staged_contribution_restores_checkpoint_and_discards_pending() {
        let mut service = started();
        let checkpoint = service.seal(EARLIER).unwrap().to_bytes().unwrap();
        let key = "tenant\u{1f}application\u{1f}claim";
        let outcome = service.stage_command(EARLIER, LATER, |owner| {
            owner.client_authority_mut().stage_contribution_record(
                ratahq_store::ContributionRecordKind::Claim,
                key.to_owned(),
                "tenant\u{1f}application\u{1f}subject".to_owned(),
                br#"{"claim":"transaction-local"}"#.to_vec(),
                Some(contribution_projection_fields()),
            )?;
            Err::<(), _>(ServiceError::ConsumerRefused {
                code: "injected-refusal",
                detail: "refuse after staging a contribution".to_owned(),
            })
        });
        assert!(matches!(
            outcome,
            Err(ServiceError::ConsumerRefused {
                code: "injected-refusal",
                ..
            })
        ));
        assert_eq!(
            service.seal(EARLIER).unwrap().to_bytes().unwrap(),
            checkpoint
        );
        assert_eq!(service.client_authority().contribution_record_count(), 0);
        assert!(service.client_authority_mut().take_pending().is_empty());
    }

    #[test]
    fn contribution_without_atomic_operation_refuses_and_restores_checkpoint() {
        let mut service = started();
        let checkpoint = service.seal(EARLIER).unwrap().to_bytes().unwrap();
        let key = "tenant\u{1f}application\u{1f}claim";
        let outcome = service.stage_command(EARLIER, LATER, |owner| {
            owner.client_authority_mut().stage_contribution_record(
                ratahq_store::ContributionRecordKind::Claim,
                key.to_owned(),
                "tenant\u{1f}application\u{1f}subject".to_owned(),
                br#"{"claim":"transaction-local"}"#.to_vec(),
                Some(contribution_projection_fields()),
            )?;
            Ok(())
        });
        assert!(matches!(
            outcome,
            Err(ServiceError::PersistenceFailed { .. })
        ));
        assert_eq!(
            service.seal(EARLIER).unwrap().to_bytes().unwrap(),
            checkpoint
        );
        assert_eq!(service.client_authority().contribution_record_count(), 0);
        assert!(service.client_authority_mut().take_pending().is_empty());
    }

    fn prepared_pdp(actor: &str, action: &str, prohibit: bool) -> PolicyDecisionPoint {
        let mut pdp = PolicyDecisionPoint::new();
        {
            let registry = pdp.registry_mut();
            registry
                .register_actor(ActorId::new(actor).unwrap(), IdentityCertainty::Canonical)
                .unwrap();
            registry
                .register_application(
                    ApplicationId::new("app-ledger").unwrap(),
                    TenantId::new("tenant-north").unwrap(),
                )
                .unwrap();
            registry
                .register_resource(
                    ResourceClass::new("service-command").unwrap(),
                    ResourceInstance::new("enrolment").unwrap(),
                )
                .unwrap();
            registry.register_action(ActionId::new(action).unwrap());
            registry.register_action(ActionId::new("administer").unwrap());
            registry.register_purpose(PurposeId::new("service-administration").unwrap());
        }
        let application = ApplicationId::new("app-ledger").unwrap();
        let mut rules = vec![PolicyRule {
            rule: RuleId::new("rule-permit").unwrap(),
            effect: RuleEffect::Permit,
            actor: ActorId::new(actor).unwrap(),
            application: application.clone(),
            resource_class: ResourceClass::new("service-command").unwrap(),
            resource_scope: ResourceScope::AnyInstance,
            action: ActionId::new(action).unwrap(),
            purpose: PurposeId::new("service-administration").unwrap(),
            obligations: BTreeSet::from([ObligationId::new("log-access").unwrap()]),
        }];
        if prohibit {
            rules.push(PolicyRule {
                rule: RuleId::new("rule-prohibit").unwrap(),
                effect: RuleEffect::Prohibit,
                actor: ActorId::new(actor).unwrap(),
                application: application.clone(),
                resource_class: ResourceClass::new("service-command").unwrap(),
                resource_scope: ResourceScope::Instance {
                    instance: ResourceInstance::new("enrolment").unwrap(),
                },
                action: ActionId::new(action).unwrap(),
                purpose: PurposeId::new("service-administration").unwrap(),
                obligations: BTreeSet::new(),
            });
        }
        pdp.activate_policy(
            PolicySet::new(
                PolicySetId::new("service-policy").unwrap(),
                application,
                PolicyVersion(1),
                rules,
            )
            .unwrap(),
        )
        .unwrap();
        pdp
    }

    #[test]
    fn remediation_persist_10_authorization_context_fills_actor_from_principal() {
        let principal = enrolled(ACTOR, IdentityActorRole::TenantAdministrator);
        let asked = permission(ACTION);
        let context = AuthorizationContext::bind(principal.clone(), &asked);
        assert_eq!(context.request.actor, principal.authz_actor);
        assert_eq!(context.request.actor_certainty, principal.certainty);
        assert_eq!(context.request.tenant, asked.tenant);
        assert_eq!(context.request.application, asked.application);
        assert_eq!(context.request.action, asked.action);
        assert_eq!(context.request.purpose, asked.purpose);
    }

    #[test]
    fn remediation_persist_10_action_mismatch_is_independent_of_role() {
        let asked = permission("administer");
        let error = require_action(&asked, ACTION).unwrap_err();
        assert!(
            matches!(
                error,
                ServiceError::ActionMismatch {
                    action: ACTION,
                    ref presented
                } if presented == "administer"
            ),
            "{error:?}"
        );
        AuthorizationContext::bind(
            enrolled(ACTOR, IdentityActorRole::TenantAdministrator),
            &asked,
        )
        .require_competent(ACTION, &[IdentityActorRole::TenantAdministrator])
        .unwrap();
    }

    #[test]
    fn remediation_persist_10_role_competence_is_independent_of_authorization() {
        let asked = permission(ACTION);
        let context = AuthorizationContext::bind(
            enrolled(CONTROLLER_ACTOR, IdentityActorRole::SubjectController),
            &asked,
        );
        let error = context
            .require_competent(ACTION, &[IdentityActorRole::TenantAdministrator])
            .unwrap_err();
        assert!(
            matches!(
                error,
                ServiceError::RoleNotCompetent {
                    action: ACTION,
                    presented: "subject-controller",
                }
            ),
            "{error:?}"
        );
        let mut pdp = prepared_pdp(CONTROLLER_ACTOR, ACTION, false);
        let permitted = AuthorizationContext::bind(
            enrolled(CONTROLLER_ACTOR, IdentityActorRole::SubjectController),
            &asked,
        )
        .admit_decision(&mut pdp, ACTION);
        assert!(
            permitted.is_ok(),
            "authorization must not be what refuses an incompetent role: {permitted:?}"
        );
    }

    #[test]
    fn remediation_persist_10_registry_role_mapping_refuses_unmapped_roles() {
        let context = AuthorizationContext::bind(
            enrolled(CONTROLLER_ACTOR, IdentityActorRole::SubjectController),
            &permission("register-tenant"),
        );
        let error = context.registry_role("register-tenant").unwrap_err();
        assert!(
            matches!(
                error,
                ServiceError::RoleNotCompetent {
                    action: "register-tenant",
                    ..
                }
            ),
            "{error:?}"
        );
        let admin = AuthorizationContext::bind(
            enrolled(ACTOR, IdentityActorRole::TenantAdministrator),
            &permission("register-tenant"),
        );
        assert_eq!(
            admin.registry_role("register-tenant").unwrap(),
            RegistryRole::TenantApplicationAdministrator
        );
    }

    #[test]
    fn remediation_persist_10_explicit_prohibition_denies_independently_of_role() {
        let asked = permission(ACTION);
        let context = AuthorizationContext::bind(
            enrolled(ACTOR, IdentityActorRole::TenantAdministrator),
            &asked,
        );
        context
            .require_competent(ACTION, &[IdentityActorRole::TenantAdministrator])
            .unwrap();
        let mut permitted_pdp = prepared_pdp(ACTOR, ACTION, false);
        context.admit_decision(&mut permitted_pdp, ACTION).unwrap();
        let mut prohibited_pdp = prepared_pdp(ACTOR, ACTION, true);
        let error = context
            .admit_decision(&mut prohibited_pdp, ACTION)
            .unwrap_err();
        assert!(
            matches!(
                error,
                ServiceError::AuthorizationDenied { action: ACTION, ref reason }
                    if reason.contains("ExplicitProhibition")
            ),
            "{error:?}"
        );
    }

    #[test]
    fn remediation_persist_10_target_mismatch_is_independent_of_action() {
        let asked = permission(ACTION);
        require_action(&asked, ACTION).unwrap();
        let error = require_target(&asked, ACTION, "tenant-south", "app-ledger").unwrap_err();
        assert!(
            matches!(error, ServiceError::TargetMismatch { action: ACTION, .. }),
            "{error:?}"
        );
    }

    #[test]
    fn remediation_persist_10_verified_composite_rejects_spliced_components() {
        let empty = started();
        let first = empty.seal(EARLIER).unwrap();
        let mut enrolled_service = started();
        enrolled_service
            .enrol_genesis_principal(
                binding(1),
                enrolled(ACTOR, IdentityActorRole::TenantAdministrator),
            )
            .unwrap();
        let second = enrolled_service.seal(EARLIER).unwrap();
        let spliced = SealedServiceState {
            identity: second.identity.clone(),
            sessions: second.sessions.clone(),
            decisions: second.decisions.clone(),
            registry: second.registry.clone(),
            client_authority: second.client_authority.clone(),
            directory: first.directory.clone(),
            binding_signature_hex: second.binding_signature_hex.clone(),
            revision: second.revision,
        };
        let error = match VerifiedComposite::decode(&enrolled_service.custody, &spliced) {
            Ok(_) => panic!("a spliced composite must not decode"),
            Err(error) => error,
        };
        assert!(
            matches!(error, ServiceError::DirectorySignatureInvalid { .. }),
            "a spliced composite must not decode: {error:?}"
        );
        VerifiedComposite::decode(&empty.custody, &first).unwrap();
        VerifiedComposite::decode(&enrolled_service.custody, &second).unwrap();
    }

    #[test]
    fn remediation_persist_10_foreign_directory_key_refuses_decode() {
        let mut service = started();
        service
            .enrol_genesis_principal(
                binding(1),
                enrolled(ACTOR, IdentityActorRole::TenantAdministrator),
            )
            .unwrap();
        let sealed = service.seal(EARLIER).unwrap();
        let (foreign, _) = RataHqService::start(config_with([8u8; 32])).unwrap();
        let error = match VerifiedComposite::decode(&foreign.custody, &sealed) {
            Ok(_) => panic!("a foreign directory key must not decode"),
            Err(error) => error,
        };
        assert!(
            matches!(error, ServiceError::DirectorySignatureInvalid { .. }),
            "{error:?}"
        );
        VerifiedComposite::decode(&service.custody, &sealed).unwrap();
    }

    #[test]
    fn remediation_persist_10_decoder_does_not_absorb_restore_freshness() {
        let service = started();
        let sealed = service.seal(EARLIER).unwrap();
        VerifiedComposite::decode(&service.custody, &sealed).unwrap();
        let error = RataHqService::restore_sealed(config(), &sealed, LATER).unwrap_err();
        assert!(
            matches!(error, ServiceError::StaleSealedState { .. }),
            "freshness must remain the restore equality check: {error:?}"
        );
        RataHqService::restore_sealed(config(), &sealed, EARLIER).unwrap();
    }

    #[test]
    fn remediation_persist_10_install_still_binds_expected_revision() {
        let mut service = started();
        let sealed = service.seal(EARLIER).unwrap();
        VerifiedComposite::decode(&service.custody, &sealed).unwrap();
        let error = service
            .install_sealed_candidate(&sealed, LATER)
            .unwrap_err();
        assert!(
            matches!(error, ServiceError::StaleSealedState { .. }),
            "{error:?}"
        );
        service.install_sealed_candidate(&sealed, EARLIER).unwrap();
    }
}

#[cfg(test)]
#[path = "snapshot_capacity_tests.rs"]
mod snapshot_capacity_tests;
