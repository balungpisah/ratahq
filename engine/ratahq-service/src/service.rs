//! The owning service holds identity, registry, confidential-workload and owner-grant
//! authority. Operator provisioning and authenticated consumer commands mutate these components
//! through tracked seams; persistence turns each command's touched rows into one durable
//! authority-row commit bound to one revision (module `authority_rows`).

use std::sync::Arc;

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
    /// Who left the relations of listed splits, once the removals list is settled.
    pub(crate) split_departures: Option<Arc<crate::removals::SplitDepartures>>,
    /// Every return the removals list says is over, once it is settled.
    pub(crate) returns_over:
        Option<Arc<std::collections::BTreeSet<ratahq_identity::domain::ReturnId>>>,
    /// Whether a read may include another application's records. Sharing between applications
    /// is not published yet, so this is `false` in every build; only tests of the unpublished
    /// path change it (`PersistedService::publish_sharing_for_test`).
    sharing_published: bool,
}

/// The owning service.
pub struct RataHqService {
    pub(crate) core: ReadCore,
    bootstrap: ConstitutionalBootstrap,
    pending_operation: Option<PendingOperation>,
    /// Which authority components have been mutated since the last staging reset.
    /// [`Self::stage_command`] resets this before the command runs; every mutating seam sets
    /// its flag, so only touched components become working copies and contribute rows.
    dirty: ComponentTracker,
    /// Active backup during [`Self::stage_command`]; `None` outside staging. Each mutating seam
    /// snapshots its component into this backup before the first mutation, so untouched
    /// components are never cloned.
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

/// One flag per authority component, set when a service method mutates it.
///
/// Staging resets the tracker before the command runs: a `false` flag means the component
/// still equals the live one, so it has no working copy and contributes no rows.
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
                split_departures: None,
                returns_over: None,
                sharing_published: false,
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

    /// Mark one authority component dirty, preserving its pre-command value on the first touch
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

    pub(crate) fn note_subject_leave(
        &mut self,
        membership: &ratahq_identity::MembershipId,
    ) -> Result<(), ServiceError> {
        let backup = self
            .staging_backup
            .as_deref_mut()
            .map(|backup| &mut backup.components.identity);
        Self::touch_component(&mut self.core.identity, &mut self.dirty.identity, backup)
            .mark_departure_notified(&self.bootstrap, membership)?;
        Ok(())
    }

    pub(crate) fn pending_history(&mut self) -> Option<&mut ratahq_store::BusinessHistoryWrite> {
        self.pending_operation.as_mut().map(|op| &mut op.history)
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

    pub(crate) fn registry_consumer_renewal(
        &mut self,
        application: &ratahq_tenancy::domain::ApplicationId,
        now: ratahq_tenancy::domain::UnixSeconds,
        until: ratahq_tenancy::domain::UnixSeconds,
    ) -> Result<(), ServiceError> {
        Ok(self
            .touch_registry()
            .renew_credential(application, now, until)?)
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
    /// membership unchanged. A call for a subject that already names a person elsewhere is
    /// refused: entering a further application is that person's own decision, not the operator's
    /// (`docs/plans/end-person-authentication.md`, approved exception of 2026-10-26, now ended).
    pub fn provision_identity_membership(
        &mut self,
        provisioning: IdentityMembershipProvisioning,
    ) -> Result<ProvisionedMembership, ServiceError> {
        self.provision_membership(provisioning, false)
    }

    /// TEST FIXTURES ONLY: provision as above, but also join a person who already exists to a
    /// further application. No release build contains this method
    /// (`scripts/security/check_release_features.py`).
    #[cfg(any(test, feature = "operator-join"))]
    pub fn provision_joined_membership(
        &mut self,
        provisioning: IdentityMembershipProvisioning,
    ) -> Result<ProvisionedMembership, ServiceError> {
        self.provision_membership(provisioning, true)
    }

    fn provision_membership(
        &mut self,
        provisioning: IdentityMembershipProvisioning,
        join_existing_person: bool,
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
        // person and activate its membership; the join of an existing person is left to test
        // fixtures (`docs/plans/end-person-authentication.md`, decision 2).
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
            if !join_existing_person {
                return Err(ServiceError::ConsumerRefused {
                    code: "identity-provisioning-refused",
                    detail: "the declared subject is already a person without a membership in \
                             this application; provisioning does not add an existing person to \
                             an application"
                        .to_owned(),
                });
            }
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
    /// `actor` is the client id of whoever decided it, the operator or an identity adjudicator,
    /// and history names them. Whoever ends a membership may not approve the return of its
    /// person's account.
    ///
    /// `leave` and `close-termination` are refused: departure is the subject's own act and
    /// needs that subject's capability, which no operator channel can mint
    /// (`docs/plans/end-person-authentication.md`, decision 2).
    pub fn transition_identity_membership(
        &mut self,
        actor: &str,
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
        if !self.core.decides_memberships(actor) {
            return Err(ServiceError::ConsumerRefused {
                code: "identity-authority-insufficient",
                detail: "the actor is neither the operator's client nor an identity adjudicator"
                    .to_owned(),
            });
        }
        let membership_id = ratahq_identity::domain::MembershipId::new(membership)
            .map_err(ServiceError::Identity)?;
        let role = ratahq_identity::required_membership_roles(transition)[0];
        let actor =
            ratahq_identity::domain::ActorRef::new(actor).map_err(ServiceError::Identity)?;
        let capability = self.bootstrap.grant(role, actor)?;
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
        self.subject_leave_with_id(cap, ratahq_identity::register::DepartureId::fresh()?)
    }

    pub(crate) fn subject_leave_application_at(
        &mut self,
        cap: ratahq_identity::SubjectCapability,
        now: u64,
    ) -> Result<ratahq_identity::SubjectCapability, ServiceError> {
        self.subject_leave_with_id_at(
            cap,
            ratahq_identity::register::DepartureId::fresh()?,
            Some(now),
        )
    }

    pub(crate) fn subject_leave_with_id(
        &mut self,
        cap: ratahq_identity::SubjectCapability,
        id: ratahq_identity::register::DepartureId,
    ) -> Result<ratahq_identity::SubjectCapability, ServiceError> {
        self.subject_leave_with_id_at(cap, id, None)
    }

    fn subject_leave_with_id_at(
        &mut self,
        cap: ratahq_identity::SubjectCapability,
        id: ratahq_identity::register::DepartureId,
        now: Option<u64>,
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
        match now {
            Some(now) => {
                identity.leave_application_with_id_at(&cap, &subject, &application, id, now)?
            }
            None => identity.leave_application_with_id(&cap, &subject, &application, id)?,
        };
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
        // Closing the one of RataHQ closes those of the linked accounts with it.
        let linked: Vec<_> = self
            .core
            .identity
            .linked_departures(cap.subject())
            .into_iter()
            .map(|linked| (self.membership_consent_scope(&linked), linked))
            .collect();
        self.touch_identity().close_departure(cap, &membership_id)?;
        for (scope, linked) in linked {
            if let Some(after) = self
                .core
                .identity
                .membership(&linked)
                .map(|membership| membership.state)
            {
                self.reclaim_terminal_grants(after, scope)?;
            }
        }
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

    /// The returned person's decision about an open leave. Grants of a membership that ends are
    /// reclaimed as when a departure is closed.
    pub(crate) fn decide_open_leave(
        &mut self,
        cap: &ratahq_identity::SubjectCapability,
        membership: &ratahq_identity::domain::MembershipId,
        decision: ratahq_identity::LeaveDecision,
    ) -> Result<ratahq_identity::DecidedLeave, ServiceError> {
        let consent_scope = self.membership_consent_scope(membership);
        let decided = self
            .touch_identity()
            .decide_open_leave(cap, membership, decision)
            .map_err(crate::consumer::subject_action_refusal)?;
        self.reclaim_terminal_grants(decided.state, consent_scope)?;
        Ok(decided)
    }

    /// Complete the return that waits for this login. Products told of a leave that ends with
    /// it hear that it was cancelled. Answers whose account it is.
    pub(crate) fn complete_account_return(
        &mut self,
        verified: ratahq_identity::VerifiedProviderLogin,
        now: u64,
    ) -> Result<ratahq_engine::SubjectId, ServiceError> {
        self.client_authority_mut().observe_service_time(now)?;
        let completion = self.touch_identity().complete_return(verified, now)?;
        let subject = self
            .identity()
            .person_of_return(&completion.return_id)
            .cloned()
            .ok_or_else(|| ServiceError::PersistenceFailed {
                detail: "a completed return names nobody".to_owned(),
            })?;
        self.record_completed_return(&completion, now)?;
        self.publish_leave_cancellations(completion.cancelled_leaves, now)?;
        Ok(subject)
    }

    /// Stop an open return for whoever has its objection code.
    pub(crate) fn object_to_open_return(
        &mut self,
        return_id: &ratahq_identity::domain::ReturnId,
        now: u64,
    ) -> Result<(), ServiceError> {
        // `touch_identity`, written out so that the bootstrap stays borrowable beside it.
        let backup = self
            .staging_backup
            .as_deref_mut()
            .map(|backup| &mut backup.components.identity);
        Ok(
            Self::touch_component(&mut self.core.identity, &mut self.dirty.identity, backup)
                .object_to_return(&self.bootstrap, return_id, now)?,
        )
    }

    /// Close the access that the removals list says was closed, where this copy still has it
    /// open. Answers for how many people it was.
    pub(crate) fn close_listed_access(
        &mut self,
        people: &[ratahq_identity::ClosedPerson],
        over: &std::collections::BTreeSet<ratahq_identity::domain::ReturnId>,
        now: u64,
    ) -> Result<u64, ServiceError> {
        let cap = self.removals_authority()?;
        let mut closed = 0;
        for person in people {
            closed += u64::from(
                self.touch_identity()
                    .close_listed_access(&cap, person, over, now)?,
            );
        }
        Ok(closed)
    }

    /// Stop the returns that the removals list says are over, where this copy still has them
    /// open.
    pub(crate) fn stop_listed_returns(
        &mut self,
        returns: &[ratahq_identity::domain::ReturnId],
        now: u64,
    ) -> Result<(), ServiceError> {
        let cap = self.removals_authority()?;
        for id in returns {
            self.touch_identity().stop_listed_return(&cap, id, now)?;
        }
        Ok(())
    }

    fn removals_authority(&self) -> Result<ratahq_identity::RoleCapability, ServiceError> {
        let actor = ratahq_identity::domain::ActorRef::new("removals-list")?;
        Ok(self
            .bootstrap
            .grant(IdentityActorRole::ConstitutionalPolicyAuthority, actor)?)
    }

    /// Never give out the id of a listed departure again; see
    /// [`ratahq_identity::IdentityRegister::retire_membership_id`].
    pub(crate) fn retire_membership_id(
        &mut self,
        departed: &ratahq_identity::domain::MembershipId,
    ) -> Result<(), ServiceError> {
        Ok(self.touch_identity().retire_membership_id(departed)?)
    }

    pub(crate) fn end_listed_split_access(
        &mut self,
        case: &ratahq_identity::domain::ResolutionCaseId,
        now: u64,
        leaves: &ratahq_identity::ListedLeaves,
    ) -> Result<(), ServiceError> {
        let actor = ratahq_identity::domain::ActorRef::new("removals-list")?;
        let cap = self
            .bootstrap
            .grant(IdentityActorRole::ConstitutionalPolicyAuthority, actor)?;
        let merged_at = self.merges_applied_at();
        let recorded = self
            .identity()
            .merge_record(case)
            .map(|merge| merge.cancelled_leaves.clone())
            .unwrap_or_default();
        self.touch_identity()
            .settle_listed_split(&cap, case, now, &merged_at, leaves)?;
        self.record_leave_cancellations(case, &recorded, now)?;
        Ok(())
    }

    /// Apply the listed links and unlinks that this copy lacks.
    pub(crate) fn apply_listed_links(
        &mut self,
        links: &std::collections::BTreeMap<
            ratahq_identity::domain::MembershipId,
            ratahq_identity::ListedLink,
        >,
    ) -> Result<(), ServiceError> {
        let actor = ratahq_identity::domain::ActorRef::new("removals-list")?;
        let cap = self
            .bootstrap
            .grant(IdentityActorRole::ConstitutionalPolicyAuthority, actor)?;
        // Whom this copy still has a link of, before it ends. Where the last entry is a link, the
        // one here ended before that.
        let linked: Vec<_> = links
            .iter()
            .filter_map(|(id, last)| {
                let held = self.core.identity.membership(id)?;
                (last.linked_by.is_none() || held.sign_in_ended_by_link()).then_some(held)
            })
            .map(|held| (held.membership_id.clone(), held.subject.clone()))
            .collect();
        self.touch_identity().apply_listed_links(&cap, links)?;
        for (id, person) in linked {
            self.end_unlinked_permissions(&id, &person)?;
        }
        Ok(())
    }

    /// Close the sign-ins whose removal this copy lacks, `most` in one commit. Answers how many.
    pub(crate) fn apply_listed_sign_ins(
        &mut self,
        listed: &[ratahq_identity::ListedSignIn],
        most: usize,
    ) -> Result<u64, ServiceError> {
        let cap = self.list_capability()?;
        let applied = self
            .touch_identity()
            .apply_listed_sign_ins(&cap, listed, most)?;
        Ok(applied.closed as u64)
    }

    /// Whether [`Self::apply_listed_sign_ins`] would change anything.
    pub(crate) fn lacks_listed_sign_ins(
        &self,
        listed: &[ratahq_identity::ListedSignIn],
    ) -> Result<bool, ServiceError> {
        let cap = self.list_capability()?;
        let mut tried = self.identity().clone();
        Ok(tried.apply_listed_sign_ins(&cap, listed, 1)?.entries > 0)
    }

    fn list_capability(&self) -> Result<ratahq_identity::RoleCapability, ServiceError> {
        let actor = ratahq_identity::domain::ActorRef::new("removals-list")?;
        Ok(self
            .bootstrap
            .grant(IdentityActorRole::ConstitutionalPolicyAuthority, actor)?)
    }

    /// End every permission that ends with the link of `account`: those on the account, and
    /// [those elsewhere](Self::end_permissions_elsewhere).
    pub(crate) fn end_unlinked_permissions(
        &mut self,
        account: &ratahq_identity::domain::MembershipId,
        person: &ratahq_engine::SubjectId,
    ) -> Result<(), ServiceError> {
        let Some((tenant, application, handle)) = self.membership_consent_scope(account) else {
            return Ok(());
        };
        self.end_permissions_elsewhere(account, person)?;
        self.owner_grants_mut().withdraw_membership_grants(
            &tenant,
            &application,
            &handle,
            |_| true,
        )?;
        Ok(())
    }

    /// End the permissions on the other accounts of `person` that name the application of
    /// `account`, which they unlink or leave. They stay where the person has another account
    /// there.
    pub(crate) fn end_permissions_elsewhere(
        &mut self,
        account: &ratahq_identity::domain::MembershipId,
        person: &ratahq_engine::SubjectId,
    ) -> Result<(), ServiceError> {
        let Some((_, application, _)) = self.membership_consent_scope(account) else {
            return Ok(());
        };
        for id in self.core.accounts_naming(person, account) {
            if let Some((tenant, other, handle)) = self.membership_consent_scope(&id) {
                self.owner_grants_mut().withdraw_membership_grants(
                    &tenant,
                    &other,
                    &handle,
                    |grant| grant.recipient == application,
                )?;
            }
        }
        Ok(())
    }

    /// Cancel leaves a listed split cancelled, where this copy lacks that split's merge.
    pub(crate) fn cancel_listed_leaves(
        &mut self,
        leaves: &std::collections::BTreeSet<String>,
        now: u64,
    ) -> Result<(), ServiceError> {
        let actor = ratahq_identity::domain::ActorRef::new("removals-list")?;
        let cap = self
            .bootstrap
            .grant(IdentityActorRole::ConstitutionalPolicyAuthority, actor)?;
        let cancelled = self
            .touch_identity()
            .cancel_listed_leaves(&cap, leaves, now)?;
        self.publish_leave_cancellations(cancelled, now)
    }

    /// Apply a departure again that this service, restored from an older backup, no longer has.
    /// Only the removals list calls this: it holds what the person already did. Grants are
    /// reclaimed exactly as when the person closes the departure.
    #[cfg(test)]
    pub(crate) fn reapply_departure(
        &mut self,
        membership_id: &ratahq_identity::domain::MembershipId,
        stage: ratahq_identity::DepartureStage,
    ) -> Result<bool, ServiceError> {
        self.apply_recorded_departure(membership_id, stage, None, None)
    }
    pub(crate) fn apply_recorded_departure(
        &mut self,
        membership_id: &ratahq_identity::MembershipId,
        stage: ratahq_identity::DepartureStage,
        facts: Option<(&str, Option<&ratahq_identity::domain::BindingId>, bool)>,
        now: Option<u64>,
    ) -> Result<bool, ServiceError> {
        let actor = ratahq_identity::domain::ActorRef::new("removals-list")?;
        let consent_scope = self.membership_consent_scope(membership_id);
        // Whose linked account this copy still has open.
        let linked_by = self
            .core
            .identity
            .membership(membership_id)
            .filter(|held| self.core.identity.is_linked_account(held))
            .map(|held| held.subject.clone());
        // `touch_identity`, written out so that the bootstrap stays borrowable beside it.
        let backup = self
            .staging_backup
            .as_deref_mut()
            .map(|backup| &mut backup.components.identity);
        let identity =
            Self::touch_component(&mut self.core.identity, &mut self.dirty.identity, backup);
        let applied = match facts {
            Some(facts) => identity.replay_listed_departure_at(
                &self.bootstrap,
                actor,
                membership_id,
                stage,
                facts,
                now,
            )?,
            None => identity.reapply_departure(&self.bootstrap, actor, membership_id, stage)?,
        };
        if let Some(after) = self
            .core
            .identity
            .membership(membership_id)
            .map(|membership| membership.state)
            .filter(|_| applied)
        {
            self.reclaim_terminal_grants(after, consent_scope)?;
            if let Some(person) = linked_by {
                self.end_permissions_elsewhere(membership_id, &person)?;
            }
        }
        Ok(applied)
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

    /// The identity register, for the person's own passkey commands.
    pub(crate) fn identity_register(&mut self) -> &mut ratahq_identity::IdentityRegister {
        self.touch_identity()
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

    /// The subject accepts a workload-initiated claim link from a RataHQ-core OIDC session,
    /// re-parenting an `Unclaimed` membership onto the signed-in human's canonical subject
    /// without changing its membership handle.
    pub(crate) fn subject_claim_membership(
        &mut self,
        cap: &ratahq_identity::SubjectCapability,
        target_membership_id: &ratahq_identity::domain::MembershipId,
        ceremony_id: &str,
        now: u64,
    ) -> Result<ratahq_identity::MembershipRecord, ratahq_identity::IdentityError> {
        self.touch_identity().claim_unclaimed_membership(
            cap,
            target_membership_id,
            ceremony_id,
            now,
        )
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

    /// Mint one identity role for an action the service performs itself, with no caller.
    pub(crate) fn identity_service_role(
        &mut self,
        role: IdentityActorRole,
        actor: ratahq_identity::domain::ActorRef,
    ) -> Result<
        (
            ratahq_identity::capability::RoleCapability,
            &mut IdentityRegister,
        ),
        ServiceError,
    > {
        let capability = self.bootstrap.grant(role, actor)?;
        Ok((capability, self.touch_identity()))
    }

    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    pub(crate) fn operator_for_test(
        &self,
        role: IdentityActorRole,
    ) -> Result<ratahq_identity::capability::RoleCapability, ServiceError> {
        let actor = ratahq_identity::domain::ActorRef::new("test-operator".to_owned())?;
        Ok(self.bootstrap.grant(role, actor)?)
    }

    /// Test hook: end the sign-in behind a RataHQ session, as if the person had lost only that one.
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    #[doc(hidden)]
    pub fn end_sign_in_for_test(
        &mut self,
        (application, route): (&str, &str),
        (id_token, nonce): (&str, &str),
        now: u64,
    ) -> Result<(), ServiceError> {
        use ratahq_identity::{
            BindingTransition, LoginExpectation,
            domain::{ApplicationId, ProviderRouteId},
        };
        let adjudicator = self.operator_for_test(IdentityActorRole::IdentityAdjudicator)?;
        let identity = self.touch_identity();
        let login = identity.verify_provider_login(
            &ApplicationId::new(application.to_owned())?,
            &ProviderRouteId::new(route.to_owned())?,
            id_token,
            &LoginExpectation {
                nonce,
                now_unix_seconds: now,
                max_age_seconds: None,
            },
        )?;
        let session = identity.login_session_capability(login, now)?;
        if let Some(sign_in) = session.binding().cloned() {
            identity.transition_binding(
                &adjudicator,
                &sign_in,
                BindingTransition::Revoke,
                "control-review",
            )?;
        }
        Ok(())
    }

    /// Test hook: sign a new person up through a RataHQ-core route. No supported operation
    /// does this yet.
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    #[doc(hidden)]
    pub fn sign_up_through_core_route_for_test(
        &mut self,
        (application, route): (&str, &str),
        subject: &str,
        (id_token, nonce): (&str, &str),
        now: u64,
    ) -> Result<(), ServiceError> {
        use ratahq_identity::{
            CeremonyBranch, CreationRoute, LoginExpectation, MembershipTransition,
            domain::{ApplicationId, ParticipationEpochId, ProviderRouteId},
        };
        let policy = self.operator_for_test(IdentityActorRole::ConstitutionalPolicyAuthority)?;
        let adjudicator = self.operator_for_test(IdentityActorRole::IdentityAdjudicator)?;
        let provisioner = self.operator_for_test(IdentityActorRole::IdentityProvisioner)?;
        let subject =
            SubjectId::new(subject.to_owned()).map_err(ratahq_identity::IdentityError::from)?;
        let identity = self.touch_identity();
        let login = identity.verify_provider_login(
            &ApplicationId::new(application.to_owned())?,
            &ProviderRouteId::new(route.to_owned())?,
            id_token,
            &LoginExpectation {
                nonce,
                now_unix_seconds: now,
                max_age_seconds: None,
            },
        )?;
        let person = CeremonyBranch::CreateProvisionalPerson {
            subject: subject.clone(),
            participation_epoch: ParticipationEpochId::new(format!("epoch-{}", subject.as_str()))?,
        };
        let signed_up =
            identity.create_or_bind_from_login(login, now, CreationRoute::Oauth, person)?;
        identity.activate_participation_epoch(&policy, &subject)?;
        identity.canonicalize_person(&adjudicator, &subject, "duplicate-review-complete")?;
        if let Some(membership) = signed_up.membership {
            identity.transition_membership(
                &provisioner,
                &membership,
                MembershipTransition::Activate,
                "epoch-activated",
            )?;
        }
        Ok(())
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
                history_cursor_secret: [4u8; 32],
                state_binding,
                evidence: crate::EvidenceCustodyMaterial::default(),
                authority_integrity: Some([0xa1; 32]),
                provider_client_secrets: Vec::new(),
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
            // The two grant sets differ in size, so the verified head's count refuses first.
            assert_ne!(spliced.entities.len(), base.entities.len());
            assert_eq!(
                load_refusal(&granted_service, head, spliced),
                Some("set-count"),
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
        wire["signature_hex"] = serde_json::json!(hex::encode(
            SigningKey::from_bytes(&[5u8; 32])
                .sign(b"another domain")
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

#[cfg(test)]
#[path = "command_cost_tests.rs"]
mod command_cost_tests;

#[cfg(test)]
#[path = "adjudication_tests.rs"]
mod adjudication_tests;

#[cfg(test)]
#[path = "proposal_tests.rs"]
mod proposal_tests;

impl ReadCore {
    pub(crate) fn split_departures(&self) -> Option<&crate::removals::SplitDepartures> {
        self.split_departures.as_deref()
    }

    pub(crate) fn sharing_published(&self) -> bool {
        self.sharing_published
    }

    #[cfg(any(test, feature = "unpublished-sharing"))]
    pub(crate) fn publish_sharing_for_test(&mut self) {
        self.sharing_published = true;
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
