//! The owning service holds identity, registry, confidential-workload and owner-grant
//! authority. Operator provisioning and authenticated consumer commands mutate these components
//! through tracked seams; persistence turns each command's touched rows into one durable
//! authority-row commit bound to one revision (module `authority_rows`).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use ratahq_engine::{OperatorPrincipal, SubjectId};
use ratahq_tenancy::{
    GenesisPlanDigest, GenesisRegistryPlan, domain::AttemptId, registry::ApplicationRegistry,
};

use ratahq_identity::{
    capability::ConstitutionalBootstrap, domain::HandleDerivationKey, event::IdentityActorRole,
    register::IdentityRegister,
};

use crate::{
    client_auth::ClientAuthAuthority,
    custody::{ConsumerHistoryCursorMac, CustodyMaterial, ServiceCustody},
    error::ServiceError,
    owner_grants::OwnerGrantAuthority,
};

/// The operator-supplied identity of a running instance, used for configuration and logs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstanceId(String);

impl InstanceId {
    /// Build an instance id, refusing one that names nothing.
    ///
    /// Empty or whitespace-only ids cannot identify a running instance.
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
    /// The identity of this running instance for configuration and logs.
    pub instance_id: InstanceId,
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
            .field("instance_id", &self.instance_id)
            .finish_non_exhaustive()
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

/// A provisioned membership with its one-time invitation. `invitation` is shown once and
/// is never stored or logged by the service.
#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
pub struct ProvisionedInvitation {
    pub membership: String,
    pub handle: String,
    pub invitation: String,
    pub invitation_expires_at: u64,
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

/// Immutable component owner shared by live writes and durable read publications.
#[derive(Clone)]
pub(crate) struct ReadCore {
    identity: Arc<IdentityRegister>,
    registry: Arc<ApplicationRegistry>,
    client_auth: Arc<ClientAuthAuthority>,
    owner_grants: Arc<OwnerGrantAuthority>,
    custody: Arc<ServiceCustody>,
    contextual_evidence: Option<Arc<crate::contextual_evidence::ContextualEvidence>>,
    history_retention_seconds: u64,
}

/// The owning service.
pub struct RataHqService {
    pub(crate) core: ReadCore,
    bootstrap: ConstitutionalBootstrap,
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
    pub registry: bool,
    pub client_auth: bool,
    pub owner_grants: bool,
}

/// Pre-command component backups captured on first mutation during
/// [`RataHqService::stage_command`].
struct StagingBackup {
    components: LiveComponents,
}

impl std::fmt::Debug for RataHqService {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RataHqService")
            .finish_non_exhaustive()
    }
}

impl RataHqService {
    fn take_pending_contributions(&mut self) -> Vec<ratahq_store::ContributionRecordWrite> {
        if self.core.client_auth.has_pending_records() {
            self.touch_client_auth().take_pending()
        } else {
            Vec::new()
        }
    }

    fn discard_pending_contributions(&mut self) {
        if self.core.client_auth.has_pending_records() {
            self.touch_client_auth().discard_pending();
        }
    }

    /// The public verification halves of the service's keys, for an operator to record.
    pub fn published_verification_keys(&self) -> crate::custody::PublishedVerificationKeys {
        self.core.published_verification_keys()
    }

    /// Return the service-held MAC key for the consumer history cursor domain. The API adapter
    /// uses this narrow seam to authenticate opaque cursors across router rebuilds and replicas;
    /// the key is derived from stable operator custody and is never part of a wire response.
    pub fn consumer_history_cursor_mac(&self) -> ConsumerHistoryCursorMac {
        self.core.consumer_history_cursor_mac()
    }

    /// Read-only view of the identity register.
    pub fn identity(&self) -> &IdentityRegister {
        self.core.identity()
    }

    /// Read-only view of the tenant and application registry.
    pub fn registry(&self) -> &ApplicationRegistry {
        self.core.registry()
    }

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
    pub fn start(config: ServiceConfig) -> Result<Self, ServiceError> {
        let history_retention_seconds = configured_business_history_retention_seconds()?;
        let custody = ServiceCustody::establish(config.custody)?;
        let contextual_evidence = crate::contextual_evidence::ContextualEvidence::establish(
            &custody,
            &config.contextual_evidence,
        )?;
        let (identity, bootstrap) = IdentityRegister::new(config.operator, config.handle_key);
        Ok(Self {
            core: ReadCore {
                identity: Arc::new(identity),
                registry: Arc::new(ApplicationRegistry::new()),
                client_auth: Arc::new(ClientAuthAuthority::new()),
                owner_grants: Arc::new(OwnerGrantAuthority::new()),
                custody: Arc::new(custody),
                contextual_evidence: contextual_evidence.map(Arc::new),
                history_retention_seconds,
            },
            bootstrap,
            pending_operation: None,
            dirty: ComponentTracker::default(),
            staging_backup: None,
        })
    }

    pub(crate) fn client_authority_mut(&mut self) -> &mut ClientAuthAuthority {
        self.touch_client_auth()
    }

    pub(crate) fn owner_grants_mut(&mut self) -> &mut OwnerGrantAuthority {
        self.touch_owner_grants()
    }

    /// Mark one sealed component dirty, preserving its checkpoint value on the first touch
    /// during staging, then return its copy-on-write mutable value. Keeping this sequence in one
    /// helper is important: a mutating seam must capture the pre-command `Arc` before
    /// `Arc::make_mut` can clone it, and subsequent touches must not replace that original.
    fn touch_component<'a, T: Clone>(
        component: &'a mut Arc<T>,
        dirty: &mut bool,
        staging_backup: Option<&mut Option<Arc<T>>>,
    ) -> &'a mut T {
        if !*dirty {
            if let Some(slot) = staging_backup {
                *slot = Some(Arc::clone(component));
            }
            *dirty = true;
        }
        Arc::make_mut(component)
    }

    fn touch_identity(&mut self) -> &mut IdentityRegister {
        let backup = self
            .staging_backup
            .as_deref_mut()
            .map(|backup| &mut backup.components.identity);
        Self::touch_component(&mut self.core.identity, &mut self.dirty.identity, backup)
    }

    fn touch_registry(&mut self) -> &mut ApplicationRegistry {
        let backup = self
            .staging_backup
            .as_deref_mut()
            .map(|backup| &mut backup.components.registry);
        Self::touch_component(&mut self.core.registry, &mut self.dirty.registry, backup)
    }

    fn touch_client_auth(&mut self) -> &mut ClientAuthAuthority {
        let backup = self
            .staging_backup
            .as_deref_mut()
            .map(|backup| &mut backup.components.client_auth);
        Self::touch_component(
            &mut self.core.client_auth,
            &mut self.dirty.client_auth,
            backup,
        )
    }

    fn touch_owner_grants(&mut self) -> &mut OwnerGrantAuthority {
        let backup = self
            .staging_backup
            .as_deref_mut()
            .map(|backup| &mut backup.components.owner_grants);
        Self::touch_component(
            &mut self.core.owner_grants,
            &mut self.dirty.owner_grants,
            backup,
        )
    }

    /// Snapshot and mark every component dirty before a test fixture reaches component fields
    /// directly rather than through a tracked seam.
    #[cfg(all(test, ratahq_write_path_profile))]
    pub(crate) fn backup_all_for_test(&mut self) -> Result<(), ServiceError> {
        self.touch_identity();
        self.touch_registry();
        self.touch_client_auth();
        self.touch_owner_grants();
        Ok(())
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
        Ok(self.touch_registry().register_application(request)?)
    }

    pub(crate) fn registry_consumer_tenant_registration(
        &mut self,
        record: ratahq_tenancy::record::TenantRecord,
    ) -> Result<(), ServiceError> {
        Ok(self.touch_registry().register_tenant(
            record,
            ratahq_tenancy::domain::RegistryRole::TenantApplicationAdministrator,
        )?)
    }

    pub(crate) fn registry_consumer_transition(
        &mut self,
        request: ratahq_tenancy::registry::TransitionApplication,
    ) -> Result<(), ServiceError> {
        Ok(self.touch_registry().transition(request)?)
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
            .grant(IdentityActorRole::TenantAdministrator, operator.clone())?;
        // Provisioning never acts as the subject: its own role may create a provisional
        // person, join an existing person and activate a membership, and nothing else
        // (`docs/plans/end-person-authentication.md`, decision 2).
        let provisioner = self
            .bootstrap
            .grant(IdentityActorRole::IdentityProvisioner, operator.clone())?;
        let enrolment = self.bootstrap.grant_enrolment(
            tenant.clone(),
            application.clone(),
            operator,
            ratahq_identity::EnrolmentOrigin::Operator,
        );
        let identity = self.touch_identity();
        identity.register_application(&administrator, application.clone(), tenant.clone())?;
        if let Some(existing) = identity.pair_reserving_membership(&subject, &application) {
            return Ok(ProvisionedMembership {
                membership: existing.membership_id.to_string(),
                handle: existing.handle.as_str().to_owned(),
            });
        }
        let membership_id = if identity.person(&subject).is_some() {
            identity.join_application(
                &provisioner,
                &subject,
                &application,
                ratahq_identity::CreationRoute::DirectSignup,
            )?
        } else {
            let account =
                ratahq_identity::domain::ApplicationUserId::new(provisioning.account_user.clone())?;
            let epoch = ratahq_identity::domain::ParticipationEpochId::new(
                provisioning.participation_epoch.clone(),
            )?;
            identity
                .enrol_application_account(&enrolment, account, subject.clone(), epoch)?
                .membership
                .ok_or_else(|| ServiceError::ConsumerRefused {
                    code: "identity-provisioning-refused",
                    detail: "enrolment returned no membership for a created person".to_owned(),
                })?
        };
        // A join under a fully canonical person already opens Active; only a provisional
        // membership needs the activation transition.
        if identity
            .membership(&membership_id)
            .is_some_and(|membership| {
                membership.state == ratahq_identity::MembershipState::Provisional
            })
        {
            identity.transition_membership(
                &provisioner,
                &membership_id,
                ratahq_identity::MembershipTransition::Activate,
                "provisioning-activated",
            )?;
        }
        let membership =
            identity
                .membership(&membership_id)
                .ok_or_else(|| ServiceError::ConsumerRefused {
                    code: "identity-provisioning-refused",
                    detail: "a provisioned membership is not in the register".to_owned(),
                })?;
        Ok(ProvisionedMembership {
            membership: membership_id.to_string(),
            handle: membership.handle.as_str().to_owned(),
        })
    }

    pub(crate) fn enrol_declared_account(
        &mut self,
        workload: &crate::client_auth::AuthorizedWorkload,
        account: ratahq_identity::domain::ApplicationUserId,
        subject: SubjectId,
        epoch: ratahq_identity::domain::ParticipationEpochId,
    ) -> Result<ratahq_identity::CeremonyRecord, ServiceError> {
        let application = ratahq_identity::domain::ApplicationId::new(&workload.application_id)?;
        let tenant = ratahq_identity::domain::TenantId::new(&workload.tenant_id)?;
        let actor = ratahq_identity::domain::ActorRef::new(&workload.client_id)?;
        let administrator = self
            .bootstrap
            .grant(IdentityActorRole::TenantAdministrator, actor.clone())?;
        let enrolment = self.bootstrap.grant_enrolment(
            tenant.clone(),
            application.clone(),
            actor,
            ratahq_identity::EnrolmentOrigin::Workload,
        );
        let identity = self.touch_identity();
        identity.register_application(&administrator, application, tenant)?;
        Ok(identity.enrol_application_account(&enrolment, account, subject, epoch)?)
    }

    /// Apply one typed membership lifecycle transition through the operator channel, for
    /// activation, restriction, suspension, reactivation, supersession and tombstoning. The
    /// minted capability matches the transition's role class.
    ///
    /// `leave` and `close-termination` are refused: departure is the subject's own act and
    /// needs that subject's capability, which no operator channel can mint
    /// (`docs/plans/end-person-authentication.md`, decision 2).
    pub fn transition_identity_membership(
        &mut self,
        membership: &str,
        transition: ratahq_identity::MembershipTransition,
        reason_class: &str,
    ) -> Result<String, ServiceError> {
        if matches!(
            transition,
            ratahq_identity::MembershipTransition::Leave
                | ratahq_identity::MembershipTransition::CloseTermination
        ) {
            return Err(ServiceError::ConsumerRefused {
                code: "identity-authority-insufficient",
                detail: "leave and close-termination are subject actions; the operator channel \
                         cannot apply them"
                    .to_owned(),
            });
        }
        let membership_id = ratahq_identity::domain::MembershipId::new(membership)
            .map_err(ServiceError::Identity)?;
        let role = ratahq_identity::required_membership_roles(transition)[0];
        let operator = ratahq_identity::domain::ActorRef::new("identity-provisioning")
            .map_err(ServiceError::Identity)?;
        let capability = self.bootstrap.grant(role, operator)?;
        // The grants a terminal membership leaves behind are reclaimed inside the same
        // mutation: capture its consent scope before the transition so the ledger can be
        // drained by its own coordinates. The membership epochs already advanced past every
        // bound grant, so no read can ever observe the reclaimed authority again.
        let consent_scope = self.membership_consent_scope(&membership_id);
        let after = self.touch_identity().transition_membership(
            &capability,
            &membership_id,
            transition,
            reason_class,
        )?;
        self.reclaim_terminal_grants(after, consent_scope)?;
        Ok(after.as_token().to_owned())
    }

    /// The subject leaves one of its own memberships. Only that subject's ordinary
    /// [`ratahq_identity::SubjectCapability`] reaches this; the operator channel refuses
    /// `leave`. Returns the departure-class capability that alone may close the departure.
    pub fn subject_leave_application(
        &mut self,
        cap: ratahq_identity::SubjectCapability,
    ) -> Result<ratahq_identity::SubjectCapability, ServiceError> {
        let subject = cap.subject().clone();
        let application =
            cap.application()
                .cloned()
                .ok_or_else(|| ServiceError::ConsumerRefused {
                    code: "identity-authority-insufficient",
                    detail: "the subject capability names no membership".to_owned(),
                })?;
        let identity = self.touch_identity();
        identity.leave_application(&cap, &subject, &application)?;
        Ok(identity.departure_capability(cap)?)
    }

    /// The departed subject closes its own departure as `terminated`. Owner-presentation
    /// grants bound to the membership are reclaimed in the same mutation, exactly as an
    /// operator-applied terminal transition reclaims them.
    pub fn subject_close_departure(
        &mut self,
        cap: &ratahq_identity::SubjectCapability,
    ) -> Result<String, ServiceError> {
        let membership_id =
            cap.membership()
                .cloned()
                .ok_or_else(|| ServiceError::ConsumerRefused {
                    code: "identity-authority-insufficient",
                    detail: "the subject capability names no membership".to_owned(),
                })?;
        let consent_scope = self.membership_consent_scope(&membership_id);
        self.touch_identity().close_departure(cap, &membership_id)?;
        let after = self
            .core
            .identity
            .membership(&membership_id)
            .map(|membership| membership.state)
            .ok_or_else(|| ServiceError::ConsumerRefused {
                code: "identity-transition-refused",
                detail: "the closed membership is not in the register".to_owned(),
            })?;
        self.reclaim_terminal_grants(after, consent_scope)?;
        Ok(after.as_token().to_owned())
    }

    /// The subject links the principal of a fresh verified login into its own membership.
    /// Only that subject's capability with a fresh `Link` step-up reaches the register.
    pub(crate) fn subject_link_binding(
        &mut self,
        cap: &ratahq_identity::SubjectCapability,
        verified: ratahq_identity::VerifiedProviderLogin,
        now: u64,
    ) -> Result<ratahq_identity::domain::BindingId, ratahq_identity::IdentityError> {
        let subject = cap.subject().clone();
        self.touch_identity()
            .link_binding_from_login(cap, &subject, verified, now)
    }

    /// The subject enrols (or replaces) its membership's recovery codes.
    pub(crate) fn subject_enroll_recovery_codes(
        &mut self,
        cap: &ratahq_identity::SubjectCapability,
        material: &ratahq_identity::recovery::RecoveryCodeMaterial,
        now: u64,
    ) -> Result<u64, ratahq_identity::IdentityError> {
        self.touch_identity()
            .enroll_recovery_codes(cap, material, now)
    }

    /// The person begins recovery with a recovery code (no provider account needed).
    pub(crate) fn subject_begin_recovery_with_code(
        &mut self,
        code: &str,
        now: u64,
    ) -> Result<ratahq_identity::SubjectCapability, ratahq_identity::IdentityError> {
        self.touch_identity().begin_recovery_with_code(code, now)
    }

    /// The person contests a pending recovery through a provider sign-in.
    pub(crate) fn subject_contest_recovery(
        &mut self,
        cap: &ratahq_identity::SubjectCapability,
        now: u64,
    ) -> Result<(), ratahq_identity::IdentityError> {
        self.touch_identity().contest_recovery(cap, now)
    }

    /// The subject unlinks one binding of its own membership (fresh `Unlink` step-up).
    pub(crate) fn subject_unlink_binding(
        &mut self,
        cap: &ratahq_identity::SubjectCapability,
        binding: &ratahq_identity::domain::BindingId,
    ) -> Result<(), ratahq_identity::IdentityError> {
        self.touch_identity().unlink_binding(cap, binding)
    }

    fn membership_consent_scope(
        &self,
        membership_id: &ratahq_identity::domain::MembershipId,
    ) -> Option<(String, String, String)> {
        self.core
            .identity
            .membership(membership_id)
            .map(|membership| {
                (
                    membership.tenant.as_str().to_owned(),
                    membership.application.as_str().to_owned(),
                    membership.handle.as_str().to_owned(),
                )
            })
    }

    fn reclaim_terminal_grants(
        &mut self,
        after: ratahq_identity::MembershipState,
        consent_scope: Option<(String, String, String)>,
    ) -> Result<(), ServiceError> {
        if after.is_terminal()
            && let Some((tenant, application, handle)) = consent_scope
        {
            self.owner_grants_mut()
                .reclaim_owner_grants_for_membership(&tenant, &application, &handle)?;
        }
        Ok(())
    }

    /// Mint the identity-adjudicator capability for one authenticated adjudication workload and
    /// return it with the mutable register.
    ///
    /// The role is derived from the authenticated `identity-adjudication` scope the caller
    /// already proved, and re-checked here against the startup-installed adjudicator set; no
    /// request field can select it. The capability's accountable reference is the
    /// adjudicator's client id, so every journalled event names who adjudicated.
    pub(crate) fn identity_adjudication(
        &mut self,
        adjudicator: &crate::client_auth::AuthorizedWorkload,
    ) -> Result<
        (
            ratahq_identity::capability::RoleCapability,
            &mut IdentityRegister,
        ),
        ServiceError,
    > {
        if adjudicator.scope != crate::consumer::ADJUDICATION_SCOPE
            || !self
                .core
                .client_authority()
                .is_adjudication_client(&adjudicator.client_id)
        {
            return Err(ServiceError::ConsumerRefused {
                code: "identity-authority-insufficient",
                detail: "the caller lacks identity adjudication authority".to_owned(),
            });
        }
        let actor = ratahq_identity::domain::ActorRef::new(adjudicator.client_id.clone())
            .map_err(ServiceError::Identity)?;
        let capability = self
            .bootstrap
            .grant(IdentityActorRole::IdentityAdjudicator, actor)?;
        Ok((capability, self.touch_identity()))
    }

    /// Provision a membership exactly as [`Self::provision_identity_membership`] does, then
    /// issue its single-use first-binding invitation (owner decision 1). The secret comes from
    /// the caller's CSPRNG *outside* the commit, so staging stays deterministic, and is
    /// returned once: only its verifier is stored.
    pub fn provision_identity_membership_with_invitation(
        &mut self,
        provisioning: IdentityMembershipProvisioning,
        secret: ratahq_identity::InvitationSecret,
        now: u64,
    ) -> Result<ProvisionedInvitation, ServiceError> {
        let provisioned = self.provision_identity_membership(provisioning)?;
        let expires_at = self.issue_identity_invitation(&provisioned.membership, &secret, now)?;
        Ok(ProvisionedInvitation {
            membership: provisioned.membership,
            handle: provisioned.handle,
            invitation: secret.expose_once(),
            invitation_expires_at: expires_at,
        })
    }

    /// Issue (or replace) the first-binding invitation of one membership through the operator
    /// provisioning channel. Returns the expiry.
    pub fn issue_identity_invitation(
        &mut self,
        membership: &str,
        secret: &ratahq_identity::InvitationSecret,
        now: u64,
    ) -> Result<u64, ServiceError> {
        let membership = ratahq_identity::domain::MembershipId::new(membership)
            .map_err(ServiceError::Identity)?;
        let operator = ratahq_identity::domain::ActorRef::new("identity-provisioning")
            .map_err(ServiceError::Identity)?;
        let provisioner = self
            .bootstrap
            .grant(IdentityActorRole::IdentityProvisioner, operator)?;
        Ok(self
            .touch_identity()
            .issue_invitation(&provisioner, &membership, secret, now)?)
    }

    /// Issue an invitation on behalf of the application workload `client_id`: journalled under
    /// the provisioning role with the workload client as the accountable reference.
    pub(crate) fn issue_workload_invitation(
        &mut self,
        client_id: &str,
        membership: &ratahq_identity::domain::MembershipId,
        secret: &ratahq_identity::InvitationSecret,
        now: u64,
    ) -> Result<u64, ServiceError> {
        let actor = ratahq_identity::domain::ActorRef::new(client_id.to_owned())
            .map_err(ServiceError::Identity)?;
        let provisioner = self
            .bootstrap
            .grant(IdentityActorRole::IdentityProvisioner, actor)?;
        Ok(self
            .touch_identity()
            .issue_invitation(&provisioner, membership, secret, now)?)
    }

    /// Redeem a first-binding invitation with a fresh verified login (P2).
    pub(crate) fn redeem_identity_invitation(
        &mut self,
        invitation: &str,
        verified: ratahq_identity::VerifiedProviderLogin,
        now: u64,
    ) -> Result<ratahq_identity::InvitationRedemption, ServiceError> {
        Ok(self
            .touch_identity()
            .redeem_invitation(invitation, verified, now)?)
    }

    /// Mint the tenant-administrator capability for one authenticated management workload
    /// and return it with the caller's tenant and the mutable register.
    ///
    /// The role comes from the authenticated `management-onboard` scope; the tenant is the
    /// workload's own. When the client authority holds a registration of `application` under
    /// that tenant, the identity register consumes the `ApplicationId -> TenantId` fact first
    /// (idempotent). A foreign or unknown application is left for the register to refuse.
    pub(crate) fn identity_tenant_administration(
        &mut self,
        manager: &crate::client_auth::AuthorizedWorkload,
        application: &ratahq_identity::domain::ApplicationId,
    ) -> Result<
        (
            ratahq_identity::capability::RoleCapability,
            ratahq_identity::domain::TenantId,
            &mut IdentityRegister,
        ),
        ServiceError,
    > {
        if manager.scope != crate::consumer::MANAGEMENT_SCOPE {
            return Err(ServiceError::ConsumerRefused {
                code: "identity-authority-insufficient",
                detail: "the caller lacks tenant administration authority".to_owned(),
            });
        }
        let tenant = ratahq_identity::domain::TenantId::new(manager.tenant_id.clone())
            .map_err(ServiceError::Identity)?;
        let actor = ratahq_identity::domain::ActorRef::new(manager.client_id.clone())
            .map_err(ServiceError::Identity)?;
        let capability = self
            .bootstrap
            .grant(IdentityActorRole::TenantAdministrator, actor)?;
        let owned_here = self
            .core
            .client_authority()
            .registered_clients()
            .any(|registered| {
                registered.application_id == application.as_str()
                    && registered.tenant_id == manager.tenant_id
            });
        if owned_here {
            // Idempotent: a no-op, with no journal event, when the fact is already consumed.
            self.touch_identity()
                .register_application(&capability, application.clone(), tenant.clone())
                .map_err(crate::consumer::route_refusal)?;
        }
        Ok((capability, tenant, self.touch_identity()))
    }

    /// Stage one arbitrary service command and return live memory to the pre-command state.
    ///
    /// Each mutating seam captures the pre-command `Arc` of its component on first touch
    /// ([`Self::touch_component`]) and marks it dirty; untouched components are never cloned.
    /// After the command the mutated working copies are swapped aside while the pre-command
    /// originals return to `self`, so live memory is back at the installed state on every
    /// return path, before persistence awaits anything. Persistence then takes the command's
    /// change set from the working copies against the live (pre-command) components, stages
    /// the integrity advance, and installs the working copies with
    /// [`Self::install_staged_components`] only after the store acknowledges the revision.
    /// Cancellation while that write is pending leaves live memory at the pre-command state and
    /// the wrapper poisoned until the durable outcome is reconciled.
    pub(crate) fn stage_command<Outcome>(
        &mut self,
        command: impl FnOnce(&mut Self) -> Result<Outcome, ServiceError>,
    ) -> Result<(Outcome, Box<LiveComponents>, Option<PendingOperation>), ServiceError> {
        self.dirty = ComponentTracker::default();
        self.pending_operation = None;
        self.staging_backup = Some(Box::new(StagingBackup {
            components: LiveComponents::default(),
        }));
        let expected_record_count = self.core.client_auth.contribution_record_count();
        let genesis_before = self.core.registry.genesis_disposition().cloned();

        let outcome = match command(self) {
            Ok(outcome) => outcome,
            Err(error) => {
                self.rollback_staging_backup();
                return Err(error);
            }
        };

        if self.core.registry.genesis_disposition() != genesis_before.as_ref() {
            self.rollback_staging_backup();
            return Err(ServiceError::GenesisDispositionChanged);
        }

        let records = self.take_pending_contributions();
        let pending_operation = match self.pending_operation.take() {
            Some(mut pending) => {
                pending.records = records;
                pending.expected_record_count = expected_record_count;
                Some(pending)
            }
            None if records.is_empty() => None,
            None => {
                self.rollback_staging_backup();
                return Err(ServiceError::PersistenceFailed {
                    detail: "contribution records require an atomic operation publication"
                        .to_owned(),
                });
            }
        };
        // Swap, not discard: the pre-command components return to live memory exactly as the
        // error paths above leave them, while the mutated working copies ride along with the
        // staged commit for the O(1) install after durable acknowledgement.
        let components = self.take_staged_components();
        Ok((outcome, components, pending_operation))
    }

    /// Reinstate any pre-command originals captured in [`Self::staging_backup`], discarding the
    /// mutated working copies together with any transaction-local pending records.
    fn rollback_staging_backup(&mut self) {
        if let Some(backup) = self.staging_backup.take() {
            let LiveComponents {
                identity,
                registry,
                client_auth,
                owner_grants,
            } = backup.components;
            if let Some(identity) = identity {
                self.core.identity = identity;
            }
            if let Some(registry) = registry {
                self.core.registry = registry;
            }
            if let Some(client_auth) = client_auth {
                self.core.client_auth = client_auth;
            }
            self.discard_pending_contributions();
            if let Some(owner_grants) = owner_grants {
                self.core.owner_grants = owner_grants;
            }
        } else {
            self.discard_pending_contributions();
        }
        self.pending_operation = None;
        self.dirty = ComponentTracker::default();
    }

    /// Reinstate the pre-command originals captured in [`Self::staging_backup`] and return the
    /// mutated working copies that replaced them.
    fn take_staged_components(&mut self) -> Box<LiveComponents> {
        let mut components = self
            .staging_backup
            .take()
            .map(|backup| Box::new(backup.components))
            .unwrap_or_default();
        if let Some(identity) = components.identity.as_mut() {
            std::mem::swap(&mut self.core.identity, identity);
        }
        if let Some(registry) = components.registry.as_mut() {
            std::mem::swap(&mut self.core.registry, registry);
        }
        if let Some(client_auth) = components.client_auth.as_mut() {
            std::mem::swap(&mut self.core.client_auth, client_auth);
        }
        if let Some(owner_grants) = components.owner_grants.as_mut() {
            std::mem::swap(&mut self.core.owner_grants, owner_grants);
        }
        self.discard_pending_contributions();
        self.pending_operation = None;
        self.dirty = ComponentTracker::default();
        components
    }

    /// Install the working components a command staged, after its durable acknowledgement.
    /// Every touched component moves into live memory; an untouched one (`None`) keeps the
    /// live component.
    pub(crate) fn install_staged_components(&mut self, components: LiveComponents) {
        let LiveComponents {
            identity,
            registry,
            client_auth,
            owner_grants,
        } = components;
        if let Some(identity) = identity {
            self.core.identity = identity;
        }
        if let Some(registry) = registry {
            self.core.registry = registry;
        }
        self.discard_pending_contributions();
        if let Some(client_auth) = client_auth {
            self.core.client_auth = client_auth;
        }
        if let Some(owner_grants) = owner_grants {
            self.core.owner_grants = owner_grants;
        }
        self.pending_operation = None;
        self.dirty = ComponentTracker::default();
        self.staging_backup = None;
    }

    /// Install the genesis registry candidate after its durable acknowledgement.
    pub(crate) fn install_genesis_registry(&mut self, registry: ApplicationRegistry) {
        self.core.registry = Arc::new(registry);
        self.pending_operation = None;
        self.dirty = ComponentTracker::default();
        self.staging_backup = None;
    }

    /// Install the four components a verified start-up load produced. The caller has verified
    /// the head, every row, the set, the tokens and the contribution chain head first.
    pub(crate) fn install_loaded_components(
        &mut self,
        loaded: crate::authority_rows::LoadedComponents,
    ) {
        let crate::authority_rows::LoadedComponents {
            identity,
            registry,
            client_auth,
            owner_grants,
        } = loaded;
        self.core.identity = Arc::new(identity);
        self.core.registry = Arc::new(registry);
        self.core.client_auth = Arc::new(client_auth);
        self.core.owner_grants = Arc::new(owner_grants);
        self.pending_operation = None;
        self.dirty = ComponentTracker::default();
        self.staging_backup = None;
    }

    /// Test-only: every live component, including pending records, for whole-state equality.
    #[cfg(test)]
    pub(crate) fn debug_components(&self) -> String {
        format!(
            "{:?}\n{:?}\n{:?}\n{:?}\n{:?}",
            *self.core.identity,
            *self.core.registry,
            *self.core.client_auth,
            *self.core.owner_grants,
            self.pending_operation
        )
    }
}

/// The mutated working copies captured during [`RataHqService::stage_command`]. Untouched
/// components remain `None` so staging never clones them.
#[derive(Default)]
pub(crate) struct LiveComponents {
    pub identity: Option<Arc<IdentityRegister>>,
    pub registry: Option<Arc<ApplicationRegistry>>,
    pub client_auth: Option<Arc<ClientAuthAuthority>>,
    pub owner_grants: Option<Arc<OwnerGrantAuthority>>,
}

#[cfg(all(test, ratahq_write_path_profile))]
#[path = "write_path_profile.rs"]
mod write_path_profile;

/// The legacy format-10 sealed composite's wire codec.
///
/// R8 phase 5 neither writes nor restores it: the authority rows and their signed format-11
/// head are the persisted authority, and start-up refuses a stored format-10 composite with a
/// message that names re-initialisation. The codec remains only until phase 6 deletes the
/// composite format with its budgets.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SealedServiceState {
    pub identity: ratahq_identity::snapshot::SealedRegisterSnapshot,
    pub registry: ratahq_tenancy::snapshot::SealedRegistrySnapshot,
    /// Canonical client registration, grant, replay and token authority bytes. These bytes are
    /// not trusted alone: their digest is covered by `binding_signature_hex` and restore parses
    /// them only after that four-component binding verifies.
    pub client_authority: Vec<u8>,
    /// Canonical owner-presentation grant and consent-revision bytes, authenticated exactly as
    /// `client_authority` is: by the four-component binding, with no separate signature.
    pub owner_grants: Vec<u8>,
    /// A signature over the digests of all four components together and the revision.
    /// It refuses components spliced from different authoritative snapshots.
    pub binding_signature_hex: String,
    /// The durable store revision this state was sealed at.
    ///
    /// Not optional, by construction: a sealed state with no revision would be a freshness
    /// check that silently skips itself. The revision is a field of the signed binding message,
    /// so this value cannot be rewritten without invalidating `binding_signature_hex`.
    pub revision: ratahq_store::SnapshotRevision,
}

const SEALED_SERVICE_STATE_FORMAT_VERSION: u32 = 10;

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
    registry: SealedComponentWire<B, S>,
    #[serde(
        serialize_with = "crate::sealed_bytes::bytes::serialize",
        deserialize_with = "crate::sealed_bytes::bytes::deserialize_into"
    )]
    client_authority: B,
    #[serde(
        serialize_with = "crate::sealed_bytes::bytes::serialize",
        deserialize_with = "crate::sealed_bytes::bytes::deserialize_into"
    )]
    owner_grants: B,
    binding_signature_hex: S,
    revision: u64,
}

impl SealedServiceState {
    /// Stored-state faults cannot become retryable workload capacity refusals.
    fn check_stored_capacity(&self) -> Result<(), ServiceError> {
        self.check_capacity(crate::snapshot_capacity::MAX_AUTHORITY_BYTES)
            .map_err(|error| match error {
                ServiceError::ConsumerRefused {
                    code: "registration-capacity-exhausted",
                    detail,
                } => ServiceError::PersistenceFailed { detail },
                other => other,
            })
    }

    /// Canonical payload budgets over raw component lengths; no component is parsed.
    /// Identity, registry and client authority share `limit`. The owner-grant component is
    /// independently bounded by [`crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES`], and
    /// all four together never exceed [`crate::snapshot_capacity::MAX_AUTHORITY_BYTES`].
    pub(crate) fn check_capacity(&self, limit: usize) -> Result<(), ServiceError> {
        let ordinary = [
            self.identity.snapshot.len(),
            self.registry.snapshot.len(),
            self.client_authority.len(),
        ]
        .into_iter()
        .try_fold(0usize, usize::checked_add)
        .filter(|ordinary| *ordinary <= limit)
        .ok_or_else(|| crate::snapshot_capacity::refused(limit))?;
        if self.owner_grants.len() > crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES {
            return Err(crate::snapshot_capacity::refused(
                crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES,
            ));
        }
        if ordinary
            .checked_add(self.owner_grants.len())
            .is_none_or(|total| total > crate::snapshot_capacity::MAX_AUTHORITY_BYTES)
        {
            return Err(crate::snapshot_capacity::refused(
                crate::snapshot_capacity::MAX_AUTHORITY_BYTES,
            ));
        }
        // Generated signatures are fixed-size. Refuse pathological caller-built wire
        // values before JSON could allocate for them; cryptographic checks remain separate.
        for signature in [
            &self.identity.signature_hex,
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
            registry: SealedComponentWire {
                snapshot: std::borrow::Cow::Borrowed(self.registry.snapshot.as_slice()),
                signature_hex: self.registry.signature_hex.as_str(),
            },
            client_authority: std::borrow::Cow::Borrowed(self.client_authority.as_slice()),
            owner_grants: std::borrow::Cow::Borrowed(self.owner_grants.as_slice()),
            binding_signature_hex: self.binding_signature_hex.as_str(),
            revision: self.revision.0,
        })
        .map_err(|error| ServiceError::StartRefused {
            detail: format!("the complete sealed service state did not serialize: {error}"),
        })
    }

    /// Decode the legacy opaque payload's envelope. Nothing restores it any more: R8 phase 5
    /// refuses a stored format-10 composite at start-up and names re-initialisation.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ServiceError> {
        if bytes.len() > ratahq_store::MAX_SERVICE_SNAPSHOT_BYTES {
            return Err(ServiceError::PersistenceFailed {
                detail: format!(
                    "stored authority snapshot exceeds the decode budget ({} bytes)",
                    ratahq_store::MAX_SERVICE_SNAPSHOT_BYTES
                ),
            });
        }
        #[derive(Deserialize)]
        struct FormatVersion {
            format_version: u32,
        }
        // Inspect the envelope version before parsing components: legacy component fields
        // must receive the fresh-ledger refusal, not be decoded or treated as current state.
        let wire: FormatVersion =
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
        let wire: SealedServiceStateWire =
            serde_json::from_slice(bytes).map_err(|error| ServiceError::StartRefused {
                detail: format!("the complete sealed service state did not decode: {error}"),
            })?;
        let sealed = Self {
            identity: ratahq_identity::snapshot::SealedRegisterSnapshot {
                snapshot: wire.identity.snapshot,
                signature_hex: wire.identity.signature_hex,
            },
            registry: ratahq_tenancy::snapshot::SealedRegistrySnapshot {
                snapshot: wire.registry.snapshot,
                signature_hex: wire.registry.signature_hex,
            },
            client_authority: wire.client_authority,
            owner_grants: wire.owner_grants,
            binding_signature_hex: wire.binding_signature_hex,
            revision: ratahq_store::SnapshotRevision(wire.revision),
        };
        sealed.check_stored_capacity()?;
        Ok(sealed)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ratahq_engine::OperatorPrincipal;
    use ratahq_identity::HandleDerivationKey;
    use ratahq_store::SnapshotRevision;

    use super::*;
    use crate::custody::CustodyMaterial;

    const EARLIER: SnapshotRevision = SnapshotRevision(1);
    const LATER: SnapshotRevision = SnapshotRevision(2);

    fn config_with(state_binding: [u8; 32]) -> ServiceConfig {
        ServiceConfig {
            operator: OperatorPrincipal::new("operator-principal").unwrap(),
            instance_id: InstanceId::new("instance-maintain-v1").unwrap(),
            local_genesis_approval: None,
            handle_key: HandleDerivationKey::new("operator-handle-key").unwrap(),
            custody: CustodyMaterial {
                identity_snapshot: [1u8; 32],
                history_cursor_secret: [4u8; 32],
                state_binding,
                registry_snapshot: [6u8; 32],
                evidence: crate::EvidenceCustodyMaterial::default(),
                authority_integrity: Some([0xa1; 32]),
            },
            contextual_evidence: crate::ContextualEvidenceCatalog::default(),
        }
    }

    fn config() -> ServiceConfig {
        config_with([5u8; 32])
    }

    fn started() -> RataHqService {
        RataHqService::start(config()).unwrap()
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

    /// The legacy format-10 codec still decodes and budgets (until R8 phase 6); these values
    /// are only its shape, never restored as authority.
    fn legacy_sealed() -> SealedServiceState {
        SealedServiceState {
            identity: ratahq_identity::snapshot::SealedRegisterSnapshot {
                snapshot: b"{}".to_vec(),
                signature_hex: "00".repeat(64),
            },
            registry: ratahq_tenancy::snapshot::SealedRegistrySnapshot {
                snapshot: b"{}".to_vec(),
                signature_hex: "00".repeat(64),
            },
            client_authority: b"{}".to_vec(),
            owner_grants: b"{}".to_vec(),
            binding_signature_hex: "00".repeat(64),
            revision: EARLIER,
        }
    }

    /// The head and rows a whole-state commit of `service` writes at `revision` from an empty
    /// authority, exactly as genesis writes them, in store order.
    fn committed_rows(
        service: &RataHqService,
        revision: SnapshotRevision,
    ) -> (
        ratahq_store::StoredServiceSnapshot,
        ratahq_store::AuthoritySnapshot,
    ) {
        let mut state = crate::authority_rows::AuthorityState::empty();
        let mut head = None;
        for step in 1..=revision.0 {
            let changes = if step == 1 {
                crate::authority_rows::full_changes(&crate::authority_rows::ComponentBases::of(
                    &service.core,
                ))
            } else {
                Ok(Default::default())
            };
            let staged = state
                .stage(
                    &service.core.custody,
                    &OperatorPrincipal::new("operator-principal").unwrap(),
                    SnapshotRevision(step),
                    crate::authority_rows::CommitInput {
                        changes,
                        scalars: service.core.client_auth.head_scalars(),
                    },
                )
                .unwrap();
            head = Some(staged.head_bytes().to_vec());
            state.install(staged);
        }
        let mut snapshot = state.snapshot();
        snapshot.head_bytes = head.unwrap();
        let stored = ratahq_store::StoredServiceSnapshot {
            snapshot: ratahq_store::SealedServiceSnapshot {
                snapshot_bytes: snapshot.head_bytes.clone(),
            },
            revision,
        };
        let rows = ratahq_store::AuthoritySnapshot {
            head: Some(stored.clone()),
            entities: snapshot.entities,
            tokens: snapshot.tokens,
        };
        (stored, rows)
    }

    /// The check a start-up load over `stored` and `rows` refuses with, or `None`.
    fn load_refusal(
        service: &RataHqService,
        stored: &ratahq_store::StoredServiceSnapshot,
        rows: ratahq_store::AuthoritySnapshot,
    ) -> Option<&'static str> {
        crate::authority_rows::verify_and_load(
            &service.core.custody,
            "operator-principal",
            config().handle_key,
            stored,
            rows,
        )
        .err()
        .map(|refusal| refusal.check)
    }

    #[test]
    fn refused_staged_contribution_restores_checkpoint_and_discards_pending() {
        let mut service = started();
        let checkpoint = service.debug_components();
        let key = "tenant\u{1f}application\u{1f}claim";
        let outcome = service.stage_command(|owner| {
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
        assert_eq!(service.debug_components(), checkpoint);
        assert_eq!(
            service.core.client_authority().contribution_record_count(),
            0
        );
        assert!(service.take_pending_contributions().is_empty());
    }

    #[test]
    fn contribution_without_atomic_operation_refuses_and_restores_checkpoint() {
        let mut service = started();
        let checkpoint = service.debug_components();
        let key = "tenant\u{1f}application\u{1f}claim";
        let outcome = service.stage_command(|owner| {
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
        assert_eq!(service.debug_components(), checkpoint);
        assert_eq!(
            service.core.client_authority().contribution_record_count(),
            0
        );
        assert!(service.take_pending_contributions().is_empty());
    }

    /// R8 phase 5: the composite is gone; its splice protection is the set digest. A row of
    /// one authentic state spliced into another authentic state's rows (each row individually
    /// valid under the configured keys and revision) refuses, for identity rows and for the
    /// owner-grant rows alike.
    #[test]
    fn remediation_persist_10_verified_composite_rejects_spliced_components() {
        let empty = started();
        let (first_head, first) = committed_rows(&empty, EARLIER);
        let mut provisioned_service = started();
        let provisioned = provisioned_service
            .provision_identity_membership(IdentityMembershipProvisioning {
                application: "app-ledger".to_owned(),
                tenant: "tenant-north".to_owned(),
                subject: "person-one".to_owned(),
                participation_epoch: "epoch-one".to_owned(),
                account_user: "account-one".to_owned(),
            })
            .unwrap();
        let (second_head, second) = committed_rows(&provisioned_service, EARLIER);
        assert_eq!(load_refusal(&empty, &first_head, first.clone()), None);
        assert_eq!(
            load_refusal(&provisioned_service, &second_head, second.clone()),
            None
        );
        let splice = |base: &ratahq_store::AuthoritySnapshot,
                      donor: &ratahq_store::AuthoritySnapshot,
                      collection: &str| {
            let mut spliced = base.clone();
            let donor_row = donor
                .entities
                .iter()
                .find(|row| {
                    row.collection == collection
                        && base.entities.iter().any(|kept| {
                            kept.collection == row.collection
                                && kept.entity_key == row.entity_key
                                && kept.value_bytes != row.value_bytes
                        })
                })
                .unwrap()
                .clone();
            for row in &mut spliced.entities {
                if row.collection == donor_row.collection && row.entity_key == donor_row.entity_key
                {
                    *row = donor_row.clone();
                }
            }
            spliced
        };
        assert_eq!(
            load_refusal(
                &provisioned_service,
                &second_head,
                splice(&second, &first, "identity/counters")
            ),
            Some("set-digest")
        );

        // The owner-grant rows are covered by the same digest: swapping only them between two
        // authentic states refuses in both directions.
        let membership = provisioned_service
            .identity()
            .pair_reserving_membership(
                &SubjectId::new("person-one").unwrap(),
                &ratahq_identity::domain::ApplicationId::new("app-ledger").unwrap(),
            )
            .unwrap();
        let identity = crate::owner_grants::StoredGrantIdentityBinding {
            membership_epoch: membership.membership_epoch,
            binding_epoch: membership.binding_epoch,
        };
        let mut granted_service = started();
        granted_service
            .provision_identity_membership(IdentityMembershipProvisioning {
                application: "app-ledger".to_owned(),
                tenant: "tenant-north".to_owned(),
                subject: "person-one".to_owned(),
                participation_epoch: "epoch-one".to_owned(),
                account_user: "account-one".to_owned(),
            })
            .unwrap();
        granted_service
            .owner_grants_mut()
            .insert_owner_presentation_grant(
                crate::owner_grants::StoredOwnerPresentationGrant {
                    grant_id: "grant-splice-0000000001".to_owned(),
                    tenant_id: "tenant-north".to_owned(),
                    application_id: "app-ledger".to_owned(),
                    subject: provisioned.handle.clone(),
                    purpose: crate::consumer::ContributionPurpose::LivingRecord,
                    recipient: "recipient".to_owned(),
                    period_start: 1,
                    period_end: 2,
                    registered_at_unix_seconds: 1,
                    identity,
                },
                0,
            )
            .unwrap();
        let (granted_head, granted) = committed_rows(&granted_service, EARLIER);
        assert_eq!(
            load_refusal(&granted_service, &granted_head, granted.clone()),
            None
        );
        let grant_rows = |rows: &ratahq_store::AuthoritySnapshot| {
            rows.entities
                .iter()
                .filter(|row| row.collection.starts_with("grants/"))
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_ne!(grant_rows(&granted), grant_rows(&second));
        for (head, base, donor) in [
            (&second_head, &second, &granted),
            (&granted_head, &granted, &second),
        ] {
            let mut spliced = base.clone();
            spliced
                .entities
                .retain(|row| !row.collection.starts_with("grants/"));
            spliced.entities.extend(grant_rows(donor));
            spliced.entities.sort_by_key(ratahq_store::EntityRow::key);
            assert!(
                matches!(
                    load_refusal(&granted_service, head, spliced),
                    Some("set-count" | "set-digest")
                ),
                "spliced owner-grant rows must not load"
            );
        }
    }

    /// R8 phase 5: a head signed under another state-binding key, rows MACed under another
    /// integrity secret, and a signature by the configured key over another domain all refuse.
    #[test]
    fn remediation_persist_10_foreign_state_binding_key_refuses_decode() {
        use ed25519_dalek::{Signer, SigningKey};

        let service = started();
        let (stored, rows) = committed_rows(&service, EARLIER);
        assert_eq!(load_refusal(&service, &stored, rows.clone()), None);
        let foreign = RataHqService::start(config_with([8u8; 32])).unwrap();
        assert_eq!(
            load_refusal(&foreign, &stored, rows.clone()),
            Some("head-signature")
        );
        let mut other_secret = config();
        other_secret.custody.authority_integrity = Some([0xa2; 32]);
        let other_secret = RataHqService::start(other_secret).unwrap();
        assert_eq!(
            load_refusal(&other_secret, &stored, rows.clone()),
            Some("row-mac")
        );

        // Even the configured key cannot authenticate the head under another domain.
        let mut wire: serde_json::Value =
            serde_json::from_slice(&stored.snapshot.snapshot_bytes).unwrap();
        let old_domain = crate::state_binding::state_binding_message(
            [b"identity", b"registry", b"client", b"grants"],
            EARLIER,
        );
        wire["signature_hex"] = serde_json::json!(hex::encode(
            SigningKey::from_bytes(&[5u8; 32])
                .sign(&old_domain)
                .to_bytes()
        ));
        let resigned = ratahq_store::StoredServiceSnapshot {
            snapshot: ratahq_store::SealedServiceSnapshot {
                snapshot_bytes: serde_json::to_vec(&wire).unwrap(),
            },
            revision: EARLIER,
        };
        assert_eq!(
            load_refusal(&service, &resigned, rows),
            Some("head-signature")
        );
    }

    #[test]
    fn v9_sealed_state_requires_a_fresh_ledger() {
        let current = legacy_sealed().to_bytes().unwrap();
        let current: serde_json::Value = serde_json::from_slice(&current).unwrap();

        // A three-component v9 envelope is refused at the version gate, before any
        // component-shape decoding.
        let mut old = current.clone();
        old["format_version"] = serde_json::json!(9);
        old.as_object_mut().unwrap().remove("owner_grants");
        let error = SealedServiceState::from_bytes(&serde_json::to_vec(&old).unwrap()).unwrap_err();
        assert!(
            matches!(
                error,
                ServiceError::StartRefused { ref detail }
                    if detail == "sealed service state format version 9 is unsupported; expected 10"
            ),
            "{error:?}"
        );

        // At the current version the owner-grant component is a required member.
        let mut missing = current;
        missing.as_object_mut().unwrap().remove("owner_grants");
        let error =
            SealedServiceState::from_bytes(&serde_json::to_vec(&missing).unwrap()).unwrap_err();
        assert!(
            matches!(
                error,
                ServiceError::StartRefused { ref detail }
                    if detail.contains("missing field `owner_grants`")
            ),
            "{error:?}"
        );
    }

    #[test]
    fn oversized_stored_component_is_not_retryable_workload_capacity() {
        use base64::Engine as _;
        let sealed = legacy_sealed();
        let mut wire: serde_json::Value =
            serde_json::from_slice(&sealed.to_bytes().unwrap()).unwrap();
        wire["owner_grants"] =
            serde_json::Value::String(base64::engine::general_purpose::STANDARD.encode(
                vec![0_u8; crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES + 1],
            ));
        let bytes = serde_json::to_vec(&wire).unwrap();
        assert!(bytes.len() <= ratahq_store::MAX_SERVICE_SNAPSHOT_BYTES);
        assert!(matches!(
            SealedServiceState::from_bytes(&bytes),
            Err(ServiceError::PersistenceFailed { .. })
        ));
    }

    #[test]
    fn owner_grants_component_over_cap_refuses_below_ordinary_limit() {
        let mut sealed = legacy_sealed();
        sealed.owner_grants = vec![b' '; crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES + 1];
        let total = sealed.identity.snapshot.len()
            + sealed.registry.snapshot.len()
            + sealed.client_authority.len()
            + sealed.owner_grants.len();
        assert!(total <= crate::snapshot_capacity::NORMAL_AUTHORITY_BYTES);
        let error = sealed
            .check_capacity(crate::snapshot_capacity::NORMAL_AUTHORITY_BYTES)
            .unwrap_err();
        assert!(
            matches!(
                error,
                ServiceError::ConsumerRefused { code: "registration-capacity-exhausted", ref detail }
                    if detail.contains(&format!(
                        "({} bytes)",
                        crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES
                    ))
            ),
            "{error:?}"
        );
    }

    /// R8 phase 5: freshness is the start-up equality of the head's revision and the store's,
    /// not a property of the head's signature or tag.
    #[test]
    fn remediation_persist_10_decoder_does_not_absorb_restore_freshness() {
        let service = started();
        let (stored, rows) = committed_rows(&service, EARLIER);
        assert_eq!(load_refusal(&service, &stored, rows.clone()), None);
        let later = ratahq_store::StoredServiceSnapshot {
            revision: LATER,
            ..stored.clone()
        };
        assert_eq!(
            crate::authority_rows::verify_stored_head(
                &service.core.custody,
                "operator-principal",
                &later
            )
            .err()
            .map(|refusal| refusal.check),
            Some("head-revision"),
            "freshness must remain the start-up equality check"
        );
        assert_eq!(load_refusal(&service, &later, rows), Some("head-revision"));
        crate::authority_rows::verify_stored_head(
            &service.core.custody,
            "operator-principal",
            &stored,
        )
        .unwrap();
    }

    /// R8 phase 5: an advance is staged only at the revision after the installed head.
    #[test]
    fn remediation_persist_10_install_still_binds_expected_revision() {
        let service = started();
        let operator = OperatorPrincipal::new("operator-principal").unwrap();
        let input = || crate::authority_rows::CommitInput {
            changes: Ok(Default::default()),
            scalars: service.core.client_auth.head_scalars(),
        };
        let mut state = crate::authority_rows::AuthorityState::empty();
        assert!(matches!(
            state.stage(&service.core.custody, &operator, LATER, input()),
            Err(ServiceError::PersistenceFailed { .. })
        ));
        let staged = state
            .stage(&service.core.custody, &operator, EARLIER, input())
            .unwrap();
        state.install(staged);
        assert!(matches!(
            state.stage(
                &service.core.custody,
                &operator,
                SnapshotRevision(3),
                input()
            ),
            Err(ServiceError::PersistenceFailed { .. })
        ));
        state
            .stage(&service.core.custody, &operator, LATER, input())
            .unwrap();
    }
}

// R8 phase 5: the composite capacity budgets no longer apply on the command path, so these
// budget tests have no subject. They stay compiled only under the profile cfg until the lead
// replaces them (design section 8: `command_cost_is_flat_in_population`, per-client and
// per-membership fairness tests, `check_authority_commit_bounds_are_refused`).
#[cfg(all(test, ratahq_write_path_profile))]
#[path = "snapshot_capacity_tests.rs"]
mod snapshot_capacity_tests;

#[cfg(test)]
#[path = "adjudication_tests.rs"]
mod adjudication_tests;

#[cfg(test)]
#[path = "proposal_tests.rs"]
mod proposal_tests;

impl ReadCore {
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

    pub(crate) fn owner_grants(&self) -> &OwnerGrantAuthority {
        &self.owner_grants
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
        self.contextual_evidence.as_deref()
    }

    /// Read-only view of the identity register.
    pub fn identity(&self) -> &IdentityRegister {
        &self.identity
    }

    /// A detached registry copy for staging typed genesis without exposing pending state.
    pub(crate) fn registry_checkpoint(&self) -> ApplicationRegistry {
        self.registry.as_ref().clone()
    }

    /// Read-only view of the tenant and application registry.
    pub fn registry(&self) -> &ApplicationRegistry {
        &self.registry
    }
}
