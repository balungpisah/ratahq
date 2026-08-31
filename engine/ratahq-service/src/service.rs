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
use ratahq_engine::OperatorPrincipal;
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
    custody::{CustodyMaterial, ServiceCustody},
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
    pub assurance_catalog: AssuranceCatalog,
    pub max_authentication_fact_age_seconds: u64,
    pub provider_routes: ProviderRouteRegistry,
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
    custody: ServiceCustody,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PendingOperation {
    pub record: ratahq_store::OperationRecord,
    pub prune_before_unix_seconds: u64,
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
        let custody = ServiceCustody::establish(config.custody, &config.instance_id)?;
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
                custody,
            },
            MaintenanceToken { binding },
        ))
    }

    /// The public verification halves of the service's keys, for an operator to record.
    pub fn published_verification_keys(&self) -> crate::custody::PublishedVerificationKeys {
        self.custody.published_verification_keys()
    }

    pub(crate) fn client_authority(&self) -> &ClientAuthAuthority {
        &self.client_auth
    }

    pub(crate) fn client_authority_mut(&mut self) -> &mut ClientAuthAuthority {
        &mut self.client_auth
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

    /// Register a consumer application after the workload-management authority has already
    /// authenticated and fixed the role. No caller-supplied role reaches this seam.
    pub(crate) fn registry_consumer_registration(
        &mut self,
        request: ratahq_tenancy::registry::RegisterApplication,
    ) -> Result<ratahq_tenancy::domain::ApplicationId, ServiceError> {
        Ok(self.registry.register_application(request)?)
    }

    pub(crate) fn registry_consumer_tenant_registration(
        &mut self,
        record: ratahq_tenancy::record::TenantRecord,
    ) -> Result<(), ServiceError> {
        Ok(self.registry.register_tenant(
            record,
            ratahq_tenancy::domain::RegistryRole::TenantApplicationAdministrator,
        )?)
    }

    pub(crate) fn registry_consumer_transition(
        &mut self,
        request: ratahq_tenancy::registry::TransitionApplication,
    ) -> Result<(), ServiceError> {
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

    /// Run one privileged action through the whole pipeline.
    ///
    /// `competent` is the set of roles the command models as able to perform it, supplied by
    /// the command wrapper — never by the caller. `effect` receives the minted capability, a
    /// mutable register, and the admitted permit, and cannot run before all six preceding steps
    /// have passed.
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
        let (_, principal) = self.authenticate(presented, now)?;

        require_action(permission, action)?;

        if !competent.contains(&principal.role) {
            return Err(ServiceError::RoleNotCompetent {
                action,
                presented: principal.role.as_token(),
            });
        }

        let request = DecisionRequest {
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
        };

        let Self {
            identity,
            bootstrap,
            pdp,
            ..
        } = self;

        let permit = match pdp.authorize(&request) {
            Authorization::Permit(permit) => permit,
            Authorization::Denied(decision) => {
                return Err(ServiceError::AuthorizationDenied {
                    action,
                    reason: format!("{decision:?}"),
                });
            }
        };

        let admitted = pdp
            .admit(permit)
            .map_err(|staleness| ServiceError::PermitStale { action, staleness })?;

        let capability = bootstrap.grant(principal.role, principal.identity_actor.clone());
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
        let (_, principal) = self.authenticate(presented, now)?;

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

        if !competent.contains(&principal.role) {
            return Err(ServiceError::RoleNotCompetent {
                action,
                presented: principal.role.as_token(),
            });
        }

        let request = DecisionRequest {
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
        };

        let Self { directory, pdp, .. } = self;

        let permit = match pdp.authorize(&request) {
            Authorization::Permit(permit) => permit,
            Authorization::Denied(decision) => {
                return Err(ServiceError::AuthorizationDenied {
                    action,
                    reason: format!("{decision:?}"),
                });
            }
        };
        let admitted = pdp
            .admit(permit)
            .map_err(|staleness| ServiceError::PermitStale { action, staleness })?;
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

    /// A pre-command copy of the registry, for undoing a partially applied command.
    ///
    /// Crate-private: the only caller is [`crate::persistence::PersistedService::commit`].
    pub(crate) fn registry_checkpoint(&self) -> ApplicationRegistry {
        self.registry.clone()
    }

    /// Install a detached registry candidate after its exact sealed bytes are known durable.
    ///
    /// Keeping this operation synchronous is important: the genesis candidate never becomes
    /// resolvable through [`Self::registry`] while a store future is pending or cancellable.
    pub(crate) fn install_registry_candidate(&mut self, candidate: ApplicationRegistry) {
        self.registry = candidate;
    }

    /// Seal a detached candidate without first exposing it as live service state.
    pub(crate) fn seal_registry_candidate(
        &self,
        candidate: &ApplicationRegistry,
    ) -> Result<ratahq_tenancy::snapshot::SealedRegistrySnapshot, ServiceError> {
        Ok(candidate.seal(self.custody.registry_snapshot())?)
    }

    /// Install a registry restored from durable state, verifying it under configured custody.
    ///
    /// Crate-private: the only caller is [`crate::persistence::PersistedService::start`]. A public
    /// version would let a caller replace the registry at any moment, which is the swap the
    /// signature check exists to prevent.
    pub(crate) fn install_restored_registry(
        &mut self,
        sealed: &ratahq_tenancy::snapshot::SealedRegistrySnapshot,
    ) -> Result<(), ServiceError> {
        self.registry =
            ApplicationRegistry::restore_sealed(sealed, &self.custody.registry_verifying()?)?;
        Ok(())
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

    fn seal_with_registry(
        &self,
        registry: &ApplicationRegistry,
        revision: ratahq_store::SnapshotRevision,
    ) -> Result<SealedServiceState, ServiceError> {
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
        let client_authority =
            serde_json::to_vec(&self.client_auth.snapshot()).map_err(|error| {
                ServiceError::StartRefused {
                    detail: format!("the client authority did not serialize: {error}"),
                }
            })?;

        let binding_signature_hex = custody.directory_snapshot().sign_message(
            &crate::directory_snapshot::state_binding_message(
                [
                    &identity_sealed.snapshot,
                    &sessions_sealed.snapshot,
                    &decisions_sealed.snapshot,
                    &directory_bytes,
                    &registry_sealed.snapshot,
                    &client_authority,
                ],
                revision,
            ),
        );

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
    /// The returned candidate is not installed. Persistence may await safely after this returns:
    /// cancellation leaves the live service at `current_revision`, while the wrapper remains
    /// poisoned until the durable outcome is reconciled.
    pub(crate) fn stage_command<Outcome>(
        &mut self,
        current_revision: ratahq_store::SnapshotRevision,
        candidate_revision: ratahq_store::SnapshotRevision,
        command: impl FnOnce(&mut Self) -> Result<Outcome, ServiceError>,
    ) -> Result<(Outcome, SealedServiceState, Option<PendingOperation>), ServiceError> {
        let checkpoint = self.seal(current_revision)?;
        self.pending_operation = None;
        let genesis_before = self.registry.genesis_disposition().cloned();

        let outcome = match command(self) {
            Ok(outcome) => outcome,
            Err(error) => {
                self.install_sealed_candidate(&checkpoint, current_revision)?;
                return Err(error);
            }
        };

        if self.registry.genesis_disposition() != genesis_before.as_ref() {
            self.install_sealed_candidate(&checkpoint, current_revision)?;
            return Err(ServiceError::GenesisDispositionChanged);
        }

        let candidate = match self.seal(candidate_revision) {
            Ok(candidate) => candidate,
            Err(error) => {
                self.install_sealed_candidate(&checkpoint, current_revision)?;
                return Err(error);
            }
        };
        let pending_operation = self.pending_operation.take();
        self.install_sealed_candidate(&checkpoint, current_revision)?;
        Ok((outcome, candidate, pending_operation))
    }

    /// Verify and atomically install every component of a staged service state.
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

        self.custody.directory_verifying()?.verify_message(
            &crate::directory_snapshot::state_binding_message(
                [
                    &sealed.identity.snapshot,
                    &sealed.sessions.snapshot,
                    &sealed.decisions.snapshot,
                    &sealed.directory.snapshot,
                    &sealed.registry.snapshot,
                    &sealed.client_authority,
                ],
                sealed.revision,
            ),
            &sealed.binding_signature_hex,
        )?;
        self.custody
            .directory_verifying()?
            .verify_snapshot(&sealed.directory.snapshot, &sealed.directory.signature_hex)?;

        let directory: PrincipalDirectory = serde_json::from_slice(&sealed.directory.snapshot)
            .map_err(|error| ServiceError::DirectorySignatureInvalid {
                detail: format!("the verified directory snapshot did not parse: {error}"),
            })?;
        let identity = IdentityRegister::restore_sealed(
            &sealed.identity,
            &ratahq_identity::snapshot::SnapshotVerifyingKey::from_configured_hex(
                &self.custody.identity_snapshot().verification_key_hex(),
            )?,
        )?;
        let sessions = SessionAuthority::restore_sealed(
            &sealed.sessions,
            &ratahq_authn::authority_snapshot::AuthoritySnapshotVerifyingKey::from_configured_hex(
                &self.custody.authn_snapshot().verification_key_hex(),
            )?,
        )?;
        let pdp = PolicyDecisionPoint::restore_sealed(
            &sealed.decisions,
            &ratahq_authz::snapshot::SnapshotVerifyingKey::from_configured_hex(
                &self.custody.authz_snapshot().verification_key_hex(),
            )?,
        )?;
        let registry = ApplicationRegistry::restore_sealed(
            &sealed.registry,
            &self.custody.registry_verifying()?,
        )?;
        let client_auth = restore_client_authority(&sealed.client_authority)?;

        self.identity = identity;
        self.sessions = sessions;
        self.pdp = pdp;
        self.directory = directory;
        self.registry = registry;
        self.client_auth = client_auth;
        // Pending operation bytes are transaction-local and are never sealed into authority.
        self.pending_operation = None;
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
    /// guess — there is no argument shape that skips the comparison.
    ///
    /// # Instance binding
    ///
    /// The instance id arrives through `config`, exactly as at start. The restored service's
    /// administration check binds to THAT configured id, not to any instance that sealed the
    /// state: a maintenance token minted by the sealing instance is foreign to a restore under
    /// a different instance id, and only a token derived from the restoring instance's own
    /// custody and configured id can open its administration doors.
    pub fn restore_sealed(
        config: ServiceConfig,
        sealed: &SealedServiceState,
        current_revision: ratahq_store::SnapshotRevision,
    ) -> Result<Self, ServiceError> {
        let custody = ServiceCustody::establish(config.custody, &config.instance_id)?;

        // The freshness anchor: the sealed state names the store revision it was sealed at,
        // and it must BE the store's current revision — equality, not "not newer". Equality
        // is what an unreachable store cannot fake, because the caller cannot supply a value
        // it did not read.
        if sealed.revision != current_revision {
            return Err(ServiceError::StaleSealedState {
                detail: format!(
                    "sealed at revision {} but the store is at revision {}",
                    sealed.revision, current_revision
                ),
            });
        }

        // The binding next — the freshness comparison above ran first, and both refuse before
        // anything is installed. The binding is the only check that can tell a spliced
        // composite from a state that was actually sealed as one. It is recomputed over the
        // sealed state's OWN revision, which the signature therefore covers: rewriting the
        // revision to match the store's invalidates the binding.
        custody.directory_verifying()?.verify_message(
            &crate::directory_snapshot::state_binding_message(
                [
                    &sealed.identity.snapshot,
                    &sealed.sessions.snapshot,
                    &sealed.decisions.snapshot,
                    &sealed.directory.snapshot,
                    &sealed.registry.snapshot,
                    &sealed.client_authority,
                ],
                sealed.revision,
            ),
            &sealed.binding_signature_hex,
        )?;

        custody
            .directory_verifying()?
            .verify_snapshot(&sealed.directory.snapshot, &sealed.directory.signature_hex)?;
        let directory: PrincipalDirectory = serde_json::from_slice(&sealed.directory.snapshot)
            .map_err(|error| ServiceError::DirectorySignatureInvalid {
                detail: format!("the verified directory snapshot did not parse: {error}"),
            })?;

        let identity = IdentityRegister::restore_sealed(
            &sealed.identity,
            &ratahq_identity::snapshot::SnapshotVerifyingKey::from_configured_hex(
                &custody.identity_snapshot().verification_key_hex(),
            )?,
        )?;
        let sessions = SessionAuthority::restore_sealed(
            &sealed.sessions,
            &ratahq_authn::authority_snapshot::AuthoritySnapshotVerifyingKey::from_configured_hex(
                &custody.authn_snapshot().verification_key_hex(),
            )?,
        )?;
        let pdp = PolicyDecisionPoint::restore_sealed(
            &sealed.decisions,
            &ratahq_authz::snapshot::SnapshotVerifyingKey::from_configured_hex(
                &custody.authz_snapshot().verification_key_hex(),
            )?,
        )?;
        let client_auth = restore_client_authority(&sealed.client_authority)?;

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
            identity,
            bootstrap,
            sessions,
            pdp,
            directory,
            registry: ApplicationRegistry::restore_sealed(
                &sealed.registry,
                &custody.registry_verifying()?,
            )?,
            client_auth,
            pending_operation: None,
            custody,
        })
    }
}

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

const SEALED_SERVICE_STATE_FORMAT_VERSION: u32 = 4;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SealedServiceStateWire {
    format_version: u32,
    identity: ratahq_identity::snapshot::SealedRegisterSnapshot,
    sessions: ratahq_authn::authority_snapshot::SealedAuthoritySnapshot,
    decisions: ratahq_authz::snapshot::SealedPdpSnapshot,
    directory: SealedDirectorySnapshot,
    registry: ratahq_tenancy::snapshot::SealedRegistrySnapshot,
    client_authority: Vec<u8>,
    binding_signature_hex: String,
    revision: u64,
}

impl SealedServiceState {
    /// Encode the complete opaque store payload. The explicit version makes legacy-incomplete
    /// and future formats fail closed instead of being interpreted as current authority.
    pub fn to_bytes(&self) -> Result<Vec<u8>, ServiceError> {
        serde_json::to_vec(&SealedServiceStateWire {
            format_version: SEALED_SERVICE_STATE_FORMAT_VERSION,
            identity: self.identity.clone(),
            sessions: self.sessions.clone(),
            decisions: self.decisions.clone(),
            directory: self.directory.clone(),
            registry: self.registry.clone(),
            client_authority: self.client_authority.clone(),
            binding_signature_hex: self.binding_signature_hex.clone(),
            revision: self.revision.0,
        })
        .map_err(|error| ServiceError::StartRefused {
            detail: format!("the complete sealed service state did not serialize: {error}"),
        })
    }

    /// Decode the complete opaque store payload. Cryptographic and semantic revalidation still
    /// happens in [`RataHqService::restore_sealed`] or `install_sealed_candidate`.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ServiceError> {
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
        Ok(Self {
            identity: wire.identity,
            sessions: wire.sessions,
            decisions: wire.decisions,
            directory: wire.directory,
            registry: wire.registry,
            client_authority: wire.client_authority,
            binding_signature_hex: wire.binding_signature_hex,
            revision: ratahq_store::SnapshotRevision(wire.revision),
        })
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
    /// its role derived rather than supplied.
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
        let (_, principal) = self.authenticate(presented, now)?;

        require_action(permission, action)?;

        let registry_role =
            registry_role_for(principal.role).ok_or(ServiceError::RoleNotCompetent {
                action,
                presented: principal.role.as_token(),
            })?;

        let request = DecisionRequest {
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
        };

        let Self { registry, pdp, .. } = self;

        let permit = match pdp.authorize(&request) {
            Authorization::Permit(permit) => permit,
            Authorization::Denied(decision) => {
                return Err(ServiceError::AuthorizationDenied {
                    action,
                    reason: format!("{decision:?}"),
                });
            }
        };

        let admitted = pdp
            .admit(permit)
            .map_err(|staleness| ServiceError::PermitStale { action, staleness })?;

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
