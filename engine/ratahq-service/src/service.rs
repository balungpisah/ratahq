//! The owning service holds identity, registry, confidential-workload and owner-grant
//! authority. Operator provisioning and authenticated consumer commands mutate these components
//! through tracked seams; sealed publication binds their exact bytes to one durable revision.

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
    owner_grants::{OwnerGrantAuthority, OwnerGrantState},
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

/// A sealed candidate plus the exact mutated live components it was sealed from.
///
/// `unchanged` records which candidate components carry byte-identical copies of the
/// checkpoint's sealed components. After the durable store acknowledges the candidate's
/// revision, [`RataHqService::install_staged_candidate`] installs the `Some(...)` fields of
/// `components` in O(1) with no deserialization and no signature verification.
pub(crate) struct StagedCandidate {
    pub candidate: SealedServiceState,
    // Boxed: the persistence wrapper holds the staged candidate across durable-write awaits,
    // and an unboxed `LiveComponents` would inflate the async state machine past the stack.
    pub components: Box<LiveComponents>,
    pub unchanged: ComponentTracker,
}

/// Working-copy backups captured on first mutation during [`RataHqService::stage_command_on_checkpoint`].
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

    /// Seal all authoritative state under the service's own keys.
    ///
    /// Component signatures and a composite binding authenticate all authoritative bytes.
    ///
    /// `revision` is the durable store revision this state is anchored to — the one the caller
    /// last read from or wrote to the store. It is a field of the signed binding, not metadata
    /// beside it, so restore can refuse a sealed state whose revision is not current: the
    /// signature proves the four components and this revision were sealed as one.
    pub fn seal(
        &self,
        revision: ratahq_store::SnapshotRevision,
    ) -> Result<SealedServiceState, ServiceError> {
        self.core.seal(revision)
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
    #[cfg(test)]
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
    ///
    /// Live memory is reinstalled by decode, so the command's change set for the authority-row
    /// shadow is taken here, from the working copies against the pre-command components.
    pub(crate) fn stage_command<Outcome>(
        &mut self,
        current_revision: ratahq_store::SnapshotRevision,
        candidate_revision: ratahq_store::SnapshotRevision,
        command: impl FnOnce(&mut Self) -> Result<Outcome, ServiceError>,
    ) -> Result<
        (
            Outcome,
            SealedServiceState,
            Option<PendingOperation>,
            crate::authority_rows::ShadowInput,
        ),
        ServiceError,
    > {
        let checkpoint = self.seal(current_revision)?;
        self.pending_operation = None;
        self.dirty = ComponentTracker::default();
        let before = LiveComponents {
            identity: Some(Arc::clone(&self.core.identity)),
            registry: Some(Arc::clone(&self.core.registry)),
            client_auth: Some(Arc::clone(&self.core.client_auth)),
            owner_grants: Some(Arc::clone(&self.core.owner_grants)),
        };
        let expected_record_count = self.core.client_auth.contribution_record_count();
        let genesis_before = self.core.registry.genesis_disposition().cloned();

        let outcome = match command(self) {
            Ok(outcome) => outcome,
            Err(error) => {
                self.reinstall_checkpoint(&checkpoint, current_revision)?;
                return Err(error);
            }
        };

        if self.core.registry.genesis_disposition() != genesis_before.as_ref() {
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
        let records = self.take_pending_contributions();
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
        let shadow = match self.take_reference_changes(&before) {
            Ok(shadow) => shadow,
            Err(error) => {
                self.reinstall_checkpoint(&checkpoint, current_revision)?;
                return Err(error);
            }
        };
        self.reinstall_checkpoint(&checkpoint, current_revision)?;
        Ok((outcome, candidate, pending_operation, shadow))
    }

    /// The reference path's change set: every touched live component against its pre-command
    /// `Arc` in `before`.
    fn take_reference_changes(
        &mut self,
        before: &LiveComponents,
    ) -> Result<crate::authority_rows::ShadowInput, ServiceError> {
        let (Some(identity), Some(registry), Some(client_auth), Some(owner_grants)) = (
            before.identity.as_deref(),
            before.registry.as_deref(),
            before.client_auth.as_deref(),
            before.owner_grants.as_deref(),
        ) else {
            return Err(ServiceError::PersistenceFailed {
                detail: "the reference staging path lost a pre-command component".to_owned(),
            });
        };
        let dirty = self.dirty;
        let scalars = self.core.client_auth.head_scalars();
        let changes = crate::authority_rows::take_changes(
            &crate::authority_rows::ComponentBases {
                identity,
                registry,
                client_auth,
                owner_grants,
            },
            crate::authority_rows::WorkingComponents {
                identity: dirty.identity.then_some(&mut self.core.identity),
                registry: dirty.registry.then_some(&mut self.core.registry),
                client_auth: dirty.client_auth.then_some(&mut self.core.client_auth),
                owner_grants: dirty.owner_grants.then_some(&mut self.core.owner_grants),
            },
        )?;
        Ok(crate::authority_rows::ShadowInput { changes, scalars })
    }

    /// Stage one command exactly as [`Self::stage_command`] does, without re-sealing or
    /// re-decoding untouched checkpoint components.
    ///
    /// `checkpoint` must be the sealed state at the current durable revision whose verified
    /// decode every live component equals; the persistence wrapper keeps that sealed state for
    /// exactly this purpose. Each mutating seam captures a backup of its component on first
    /// mutation and marks its flag in `self.dirty`. Untouched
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
        checkpoint.check_stored_capacity()?;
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

        let dirty = self.dirty;
        let (candidate, unchanged) =
            match self
                .core
                .seal_from_checkpoint(checkpoint, dirty, candidate_revision)
            {
                Ok(sealed) => sealed,
                Err(error) => {
                    self.rollback_staging_backup();
                    return Err(error);
                }
            };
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

    /// Reinstate any checkpoint originals captured in [`Self::staging_backup`], discarding the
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

    /// Install a candidate staged by [`Self::stage_command_on_checkpoint`] after its durable
    /// acknowledgement, and return the sealed state for the wrapper to cache as the next
    /// checkpoint.
    ///
    /// The result equals [`Self::install_sealed_candidate`] on the same candidate: for every
    /// component whose sealed bytes changed, the already-mutated working copy moves into
    /// live memory — it is exactly the state those bytes were sealed from — and a component
    /// whose bytes equal the checkpoint's keeps the checkpoint's live component. The four-
    /// component binding signature is not re-verified: it authenticates bytes read from
    /// storage, and this candidate was sealed by this process and never left memory.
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
        let LiveComponents {
            identity,
            registry,
            client_auth,
            owner_grants,
        } = *components;

        if !unchanged.identity
            && let Some(identity) = identity
        {
            self.core.identity = identity;
        }
        if !unchanged.registry
            && let Some(registry) = registry
        {
            self.core.registry = registry;
        }
        self.discard_pending_contributions();
        if !unchanged.client_auth
            && let Some(client_auth) = client_auth
        {
            self.core.client_auth = client_auth;
        }
        if !unchanged.owner_grants
            && let Some(owner_grants) = owner_grants
        {
            self.core.owner_grants = owner_grants;
        }
        self.pending_operation = None;
        self.dirty = ComponentTracker::default();
        self.staging_backup = None;
        Ok(candidate)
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
    /// at the revision persistence asked for. Cryptographic verification of the four components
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

        let verified = VerifiedComposite::decode(&self.core.custody, sealed)?;
        self.core.identity = Arc::new(verified.identity);
        self.core.registry = Arc::new(verified.registry);
        self.core.client_auth = Arc::new(verified.client_auth);
        self.core.owner_grants = Arc::new(verified.owner_grants);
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
        service.core.verify_contribution_chain_head(head.as_ref())?;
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
        let custody = ServiceCustody::establish(config.custody)?;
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
            core: ReadCore {
                identity: Arc::new(verified.identity),
                registry: Arc::new(verified.registry),
                client_auth: Arc::new(verified.client_auth),
                owner_grants: Arc::new(verified.owner_grants),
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
}

/// Canonical binding over the four sealed component byte vectors and their revision.
///
/// Signing and verification use the same helper so a seal cannot cover a different tuple than
/// restore checks. Identity and registry are still restored under their own configured keys;
/// client authority and owner grants are authenticated only by this composite binding.
fn composite_binding_message(
    identity: &[u8],
    registry: &[u8],
    client_authority: &[u8],
    owner_grants: &[u8],
    revision: ratahq_store::SnapshotRevision,
) -> Vec<u8> {
    crate::state_binding::state_binding_message(
        [identity, registry, client_authority, owner_grants],
        revision,
    )
}

/// Four components authenticated under configured keys after the composite binding verifies.
/// Callers separately check the durable revision before decoding.
struct VerifiedComposite {
    identity: IdentityRegister,
    registry: ApplicationRegistry,
    client_auth: ClientAuthAuthority,
    owner_grants: OwnerGrantAuthority,
}

impl VerifiedComposite {
    fn decode(custody: &ServiceCustody, sealed: &SealedServiceState) -> Result<Self, ServiceError> {
        sealed.check_stored_capacity()?;
        // The binding is the only check that can tell a spliced composite from a state that
        // was actually sealed as one. It is recomputed over the sealed state's OWN revision,
        // which the signature therefore covers: rewriting the revision to match the store
        // invalidates the binding. Equality with the store's current revision is a separate
        // freshness check at restore, not this decoder.
        custody.state_binding_verifying_key()?.verify_message(
            &composite_binding_message(
                &sealed.identity.snapshot,
                &sealed.registry.snapshot,
                &sealed.client_authority,
                &sealed.owner_grants,
                sealed.revision,
            ),
            &sealed.binding_signature_hex,
        )?;
        let identity = decode_identity(custody, &sealed.identity)?;
        let registry = decode_registry(custody, &sealed.registry)?;
        let client_auth = restore_client_authority(&sealed.client_authority)?;
        let owner_grants = restore_owner_grants(&sealed.owner_grants)?;

        Ok(Self {
            identity,
            registry,
            client_auth,
            owner_grants,
        })
    }
}

/// The mutated working copies captured during [`RataHqService::stage_command_on_checkpoint`].
/// Untouched components remain `None` so staging never clones or decodes them.
#[derive(Default)]
pub(crate) struct LiveComponents {
    pub identity: Option<Arc<IdentityRegister>>,
    pub registry: Option<Arc<ApplicationRegistry>>,
    pub client_auth: Option<Arc<ClientAuthAuthority>>,
    pub owner_grants: Option<Arc<OwnerGrantAuthority>>,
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
    let state = ClientAuthAuthority::decode_sealed_state(bytes)
        .map_err(|detail| ServiceError::StartRefused { detail })?;
    Ok(ClientAuthAuthority::restore(state)?)
}

fn restore_owner_grants(bytes: &[u8]) -> Result<OwnerGrantAuthority, ServiceError> {
    let state: OwnerGrantState =
        serde_json::from_slice(bytes).map_err(|error| ServiceError::StartRefused {
            detail: format!("the bound owner grants did not decode: {error}"),
        })?;
    Ok(OwnerGrantAuthority::restore(state)?)
}

/// Every sealed component of the service's state, signed under the service's keys.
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

    /// Decode the complete opaque store payload. Cryptographic and semantic revalidation still
    /// happens in [`RataHqService::restore_sealed_with_chain_head`] or `install_sealed_candidate`.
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
        assert_eq!(
            service.core.client_authority().contribution_record_count(),
            0
        );
        assert!(service.take_pending_contributions().is_empty());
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
        assert_eq!(
            service.core.client_authority().contribution_record_count(),
            0
        );
        assert!(service.take_pending_contributions().is_empty());
    }

    #[test]
    fn remediation_persist_10_verified_composite_rejects_spliced_components() {
        let empty = started();
        let first = empty.seal(EARLIER).unwrap();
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
        let second = provisioned_service.seal(EARLIER).unwrap();
        let spliced = SealedServiceState {
            identity: first.identity.clone(),
            registry: second.registry.clone(),
            client_authority: second.client_authority.clone(),
            owner_grants: second.owner_grants.clone(),
            binding_signature_hex: second.binding_signature_hex.clone(),
            revision: second.revision,
        };
        let error = match VerifiedComposite::decode(&provisioned_service.core.custody, &spliced) {
            Ok(_) => panic!("a spliced composite must not decode"),
            Err(error) => error,
        };
        assert!(
            matches!(error, ServiceError::StateBindingInvalid { .. }),
            "a spliced composite must not decode: {error:?}"
        );
        VerifiedComposite::decode(&empty.core.custody, &first).unwrap();
        VerifiedComposite::decode(&provisioned_service.core.custody, &second).unwrap();

        // The owner-grant component is bound independently: swapping only its bytes between
        // two same-key, same-revision snapshots refuses in both directions.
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
        provisioned_service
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
        let granted = provisioned_service.seal(EARLIER).unwrap();
        assert_ne!(granted.owner_grants, second.owner_grants);
        VerifiedComposite::decode(&provisioned_service.core.custody, &granted).unwrap();
        for (base, owner_grants) in [
            (&second, granted.owner_grants.clone()),
            (&granted, second.owner_grants.clone()),
        ] {
            let spliced = SealedServiceState {
                owner_grants,
                ..base.clone()
            };
            assert!(
                matches!(
                    VerifiedComposite::decode(&provisioned_service.core.custody, &spliced),
                    Err(ServiceError::StateBindingInvalid { .. })
                ),
                "a spliced owner-grant component must not decode"
            );
        }
    }

    #[test]
    fn remediation_persist_10_foreign_state_binding_key_refuses_decode() {
        use ed25519_dalek::{Signer, SigningKey};

        let service = started();
        let mut sealed = service.seal(EARLIER).unwrap();
        let foreign = RataHqService::start(config_with([8u8; 32])).unwrap();
        let error = match VerifiedComposite::decode(&foreign.core.custody, &sealed) {
            Ok(_) => panic!("a foreign state binding key must not decode"),
            Err(error) => error,
        };
        assert!(
            matches!(error, ServiceError::StateBindingInvalid { .. }),
            "{error:?}"
        );
        VerifiedComposite::decode(&service.core.custody, &sealed).unwrap();

        // Even the configured key cannot authenticate the new tuple under the old domain.
        let mut old_domain = composite_binding_message(
            &sealed.identity.snapshot,
            &sealed.registry.snapshot,
            &sealed.client_authority,
            &sealed.owner_grants,
            sealed.revision,
        );
        let domain_end = 8 + crate::state_binding::SERVICE_STATE_SIGNING_DOMAIN.len();
        old_domain[domain_end - 1] = b'6';
        sealed.binding_signature_hex = hex::encode(
            SigningKey::from_bytes(&[5u8; 32])
                .sign(&old_domain)
                .to_bytes(),
        );
        assert!(matches!(
            VerifiedComposite::decode(&service.core.custody, &sealed),
            Err(ServiceError::StateBindingInvalid { .. })
        ));
    }

    #[test]
    fn v9_sealed_state_requires_a_fresh_ledger() {
        let current = started().seal(EARLIER).unwrap().to_bytes().unwrap();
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
        let sealed = started().seal(EARLIER).unwrap();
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
        let mut sealed = started().seal(EARLIER).unwrap();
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

    #[test]
    fn remediation_persist_10_decoder_does_not_absorb_restore_freshness() {
        let service = started();
        let sealed = service.seal(EARLIER).unwrap();
        VerifiedComposite::decode(&service.core.custody, &sealed).unwrap();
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
        VerifiedComposite::decode(&service.core.custody, &sealed).unwrap();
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

    /// Read-only view of the identity register.
    pub fn identity(&self) -> &IdentityRegister {
        &self.identity
    }

    /// A detached registry copy for staging typed genesis without exposing pending state.
    pub(crate) fn registry_checkpoint(&self) -> ApplicationRegistry {
        self.registry.as_ref().clone()
    }

    /// Seal all authoritative state under the service's own keys.
    ///
    /// Component signatures and a composite binding authenticate all authoritative bytes.
    ///
    /// `revision` is the durable store revision this state is anchored to — the one the caller
    /// last read from or wrote to the store. It is a field of the signed binding, not metadata
    /// beside it, so restore can refuse a sealed state whose revision is not current: the
    /// signature proves the four components and this revision were sealed as one.
    pub fn seal(
        &self,
        revision: ratahq_store::SnapshotRevision,
    ) -> Result<SealedServiceState, ServiceError> {
        self.seal_with_registry(&self.registry, revision)
    }

    /// Count canonical authority bytes without cloning the growing collections. Identity,
    /// registry and client authority are metered together against `limit`; the owner-grant
    /// component's exact length comes from its O(1) ledger and is bounded separately by
    /// [`crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES`], so neither budget can crowd
    /// out the other. The returned total covers all four components — the exact raw payload
    /// the seal would publish — and never exceeds the hard publication bound.
    pub(crate) fn check_snapshot_capacity(
        &self,
        registry: &ApplicationRegistry,
        limit: usize,
    ) -> Result<usize, ServiceError> {
        let mut budget = crate::snapshot_capacity::Budget::new(limit);
        let result = (|| {
            self.identity.write_snapshot(&mut budget)?;
            registry.write_snapshot(&mut budget)?;
            self.client_auth.write_snapshot(&mut budget)
        })();
        result.map_err(|_: serde_json::Error| crate::snapshot_capacity::refused(limit))?;
        let owner_grants = self.owner_grants.serialized_len();
        if owner_grants > crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES {
            return Err(crate::snapshot_capacity::refused(
                crate::snapshot_capacity::OWNER_GRANT_PARTITION_BYTES,
            ));
        }
        budget
            .used()
            .checked_add(owner_grants)
            .filter(|total| *total <= crate::snapshot_capacity::MAX_AUTHORITY_BYTES)
            .ok_or_else(|| {
                crate::snapshot_capacity::refused(crate::snapshot_capacity::MAX_AUTHORITY_BYTES)
            })
    }

    /// Seal a detached registry candidate together with every other authoritative component.
    pub(crate) fn seal_with_registry(
        &self,
        registry: &ApplicationRegistry,
        revision: ratahq_store::SnapshotRevision,
    ) -> Result<SealedServiceState, ServiceError> {
        self.check_snapshot_capacity(registry, crate::snapshot_capacity::MAX_AUTHORITY_BYTES)?;
        let Self {
            identity, custody, ..
        } = self;

        let identity_sealed = identity.seal(custody.identity_snapshot())?;
        let registry_sealed = registry.seal(custody.registry_snapshot())?;
        let mut client_authority = Vec::new();
        self.client_auth
            .write_snapshot(&mut client_authority)
            .map_err(|error| ServiceError::StartRefused {
                detail: format!("the client authority did not serialize: {error}"),
            })?;
        let mut owner_grants = Vec::with_capacity(self.owner_grants.serialized_len());
        self.owner_grants
            .write_snapshot(&mut owner_grants)
            .map_err(|error| ServiceError::StartRefused {
                detail: format!("the owner grants did not serialize: {error}"),
            })?;

        let binding_signature_hex =
            custody
                .state_binding_signer()
                .sign_message(&composite_binding_message(
                    &identity_sealed.snapshot,
                    &registry_sealed.snapshot,
                    &client_authority,
                    &owner_grants,
                    revision,
                ));

        Ok(SealedServiceState {
            identity: identity_sealed,
            registry: registry_sealed,
            client_authority,
            owner_grants,
            binding_signature_hex,
            revision,
        })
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
            identity, custody, ..
        } = self;
        let mut unchanged = ComponentTracker::default();

        let identity = if dirty.identity {
            let sealed = identity.seal(custody.identity_snapshot())?;
            unchanged.identity = sealed == checkpoint.identity;
            sealed
        } else {
            unchanged.identity = true;
            checkpoint.identity.clone()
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
        let owner_grants = if dirty.owner_grants {
            let mut bytes = Vec::with_capacity(self.owner_grants.serialized_len());
            self.owner_grants
                .write_snapshot(&mut bytes)
                .map_err(|error| ServiceError::StartRefused {
                    detail: format!("the owner grants did not serialize: {error}"),
                })?;
            unchanged.owner_grants = bytes == checkpoint.owner_grants;
            bytes
        } else {
            unchanged.owner_grants = true;
            checkpoint.owner_grants.clone()
        };

        let binding_signature_hex =
            custody
                .state_binding_signer()
                .sign_message(&composite_binding_message(
                    &identity.snapshot,
                    &registry.snapshot,
                    &client_authority,
                    &owner_grants,
                    revision,
                ));

        let candidate = SealedServiceState {
            identity,
            registry,
            client_authority,
            owner_grants,
            binding_signature_hex,
            revision,
        };
        // O(1) length summation over already-sealed bytes — exactly the budget
        // `seal_with_registry` enforces before serializing, without metering a second pass.
        candidate.check_capacity(crate::snapshot_capacity::MAX_AUTHORITY_BYTES)?;
        Ok((candidate, unchanged))
    }

    /// Read-only view of the tenant and application registry.
    pub fn registry(&self) -> &ApplicationRegistry {
        &self.registry
    }

    /// Shadow oracle only: whether the legacy seal of the live components fails to decode, so
    /// a restart from the composite would refuse this state too.
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    pub(crate) fn legacy_round_trip_refuses(
        &self,
        revision: ratahq_store::SnapshotRevision,
    ) -> bool {
        self.seal(revision)
            .and_then(|sealed| VerifiedComposite::decode(&self.custody, &sealed))
            .is_err()
    }
}
