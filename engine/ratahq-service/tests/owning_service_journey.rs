//! End-to-end journeys through the owning service, driven only through its public API.
//!
//! The unit suites prove each module's rules in isolation. These journeys prove the one claim
//! the service exists to make: a caller can never name its own role. Every test below builds a
//! real service — real custody, a real provider route with a real adapter signature, a real
//! session authority, a real decision point with an activated policy — and then names one way
//! the claim could fail.

#![allow(clippy::unwrap_used)]

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use ratahq_authn::{
    AdapterSigner, AssuranceCatalog, AssuranceProfile, AssuranceProfileId, AuthenticationFact,
    CeremonyId, CredentialHandle, FactorClass, IssuedSession, PROVIDER_ASSERTION_SCHEMA_VERSION,
    ProviderAssertion, ProviderIssuerId, ProviderNamespaceId, ProviderRoute, ProviderRouteRegistry,
    ProviderRouteWire, ProviderVerificationOutcome, RevocationCause, SessionId, SessionRejection,
    StepUpBoundary, SubjectBinding, SubjectBindingHandle, UnixSeconds,
};
use ratahq_authz::{
    ActionId, ActorId, IdentityCertainty, ObligationId, PolicyRule, PolicySet, PolicySetId,
    PolicyVersion, PurposeId, ResourceClass, ResourceInstance, ResourceScope, RuleEffect, RuleId,
};
use ratahq_engine::{OperatorPrincipal, SubjectId};
use ratahq_identity::{HandleDerivationKey, IdentityActorRole, domain::ActorRef};
use ratahq_service::{
    RataHqService, RequestedPermission, SealedServiceState, ServiceConfig, ServiceError,
    custody::CustodyMaterial,
    directory::EnrolledPrincipal,
    service::{Discharged, InstanceId, MaintenanceToken},
};
use ratahq_store::SnapshotRevision;

// ---------------------------------------------------------------------------------------
// Fixture. One tenant, one application, one resource, one purpose; three subjects, of which
// two are enrolled and one is deliberately not.
// ---------------------------------------------------------------------------------------

const APPLICATION: &str = "app-ledger";
const TENANT: &str = "tenant-north";
const OTHER_TENANT: &str = "tenant-south";
const ISSUER: &str = "issuer.first-party-relying-party";
const NAMESPACE: &str = "namespace.first-party";
const PROFILE: &str = "assurance.passkey-verified.v1";
const CREDENTIAL: &str = "credential.aaa-001";
const SESSION_KEY_ID: &str = "service-session-key.v1";

const RESOURCE_CLASS: &str = "service-command";
const RESOURCE_INSTANCE: &str = "enrolment";
const ACTION: &str = "administer";
/// Every action a typed command names. The service now refuses unless the permission presented
/// authorizes the exact action the command performs, so each one has to be a real action with
/// its own rule — a single blanket "administer" permit no longer authorizes anything.
const COMMAND_ACTIONS: [&str; 6] = [
    "enrol-principal",
    "withdraw-principal",
    "register-application",
    "register-identity-application",
    "register-tenant",
    "transition-application",
];
const PURPOSE: &str = "service-administration";
const OBLIGATION: &str = "log-access";

const ADMINISTRATOR_SUBJECT: &str = "canonical-subject-0001";
const CONTROLLER_SUBJECT: &str = "canonical-subject-0002";
const UNENROLLED_SUBJECT: &str = "canonical-subject-0003";
const NEWCOMER_SUBJECT: &str = "canonical-subject-0004";
const ADMINISTRATOR_ACTOR: &str = "actor-genesis-administrator";
const CONTROLLER_ACTOR: &str = "actor-subject-controller";
const NEWCOMER_ACTOR: &str = "actor-newcomer";

/// The operator's five signing secrets. Only the directory one varies, so a restore under a
/// foreign directory key differs from the sealing service in exactly that one respect.
const IDENTITY_SECRET: [u8; 32] = [1u8; 32];
const AUTHN_SECRET: [u8; 32] = [2u8; 32];
const AUTHZ_SECRET: [u8; 32] = [3u8; 32];
const SESSION_SECRET: [u8; 32] = [4u8; 32];
const DIRECTORY_SECRET: [u8; 32] = [5u8; 32];
const FOREIGN_DIRECTORY_SECRET: [u8; 32] = [6u8; 32];
const REGISTRY_SECRET: [u8; 32] = [7u8; 32];

const AUTHENTICATED_AT: UnixSeconds = UnixSeconds::new(1_000);
const ISSUE_AT: UnixSeconds = UnixSeconds::new(1_010);
const NOW: UnixSeconds = UnixSeconds::new(1_100);

/// Explicit freshness anchors for the non-durable journeys.
///
/// This harness has no store, so it supplies revisions itself — which is the point: every seal
/// carries a revision in its binding, and a restore names the revision it believes is current.
/// There is no revision-less path in either direction.
const EARLIER_REVISION: SnapshotRevision = SnapshotRevision(1);
const LATER_REVISION: SnapshotRevision = SnapshotRevision(2);

fn profile_id(value: &str) -> AssuranceProfileId {
    AssuranceProfileId::new(value).unwrap()
}

fn namespace() -> ProviderNamespaceId {
    ProviderNamespaceId::new(NAMESPACE).unwrap()
}

fn authn_application() -> ratahq_authn::ApplicationId {
    ratahq_authn::ApplicationId::new(APPLICATION).unwrap()
}

fn authn_tenant() -> ratahq_authn::TenantId {
    ratahq_authn::TenantId::new(TENANT).unwrap()
}

fn authz_application() -> ratahq_authz::ApplicationId {
    ratahq_authz::ApplicationId::new(APPLICATION).unwrap()
}

fn authz_tenant() -> ratahq_authz::TenantId {
    ratahq_authz::TenantId::new(TENANT).unwrap()
}

fn identity_application() -> ratahq_identity::ApplicationId {
    ratahq_identity::ApplicationId::new(APPLICATION).unwrap()
}

fn identity_tenant(value: &str) -> ratahq_identity::TenantId {
    ratahq_identity::TenantId::new(value).unwrap()
}

fn catalog() -> AssuranceCatalog {
    let passkey = AssuranceProfile {
        profile: profile_id(PROFILE),
        factor_class: FactorClass::Passkey,
        permitted_provider_namespaces: BTreeSet::from([namespace()]),
        requires_user_verification: true,
        absolute_session_lifetime_seconds: 3_600,
        idle_session_lifetime_seconds: 900,
        rank: 30,
        step_up_boundaries: BTreeSet::from([StepUpBoundary::Export]),
    };
    AssuranceCatalog::new(
        BTreeMap::from([(profile_id(PROFILE), passkey)]),
        profile_id(PROFILE),
    )
    .unwrap()
}

fn adapter_signer() -> AdapterSigner {
    AdapterSigner::from_custody_secret([7u8; 32])
}

fn route_for(application: &ratahq_authn::ApplicationId) -> ProviderRoute {
    ProviderRoute::new(ProviderRouteWire {
        provider_namespace: namespace(),
        issuer: ProviderIssuerId::new(ISSUER).unwrap(),
        application: application.clone(),
        tenant: authn_tenant(),
        audience: application.clone(),
        permitted_factor_classes: BTreeSet::from([FactorClass::Passkey]),
        require_user_verification: true,
        max_assertion_age_seconds: 120,
        accepted_clock_skew_seconds: 5,
        adapter_verifying_key_hex: adapter_signer().verifying_key_hex(),
    })
    .unwrap()
}

fn route() -> ProviderRoute {
    route_for(&authn_application())
}

fn assertion_for(application: &ratahq_authn::ApplicationId, ceremony: &str) -> ProviderAssertion {
    ProviderAssertion {
        schema_version: PROVIDER_ASSERTION_SCHEMA_VERSION.to_owned(),
        provider_namespace: namespace(),
        issuer: ProviderIssuerId::new(ISSUER).unwrap(),
        application: application.clone(),
        tenant: authn_tenant(),
        audience: application.clone(),
        factor_class: FactorClass::Passkey,
        ceremony: CeremonyId::new(ceremony).unwrap(),
        credential_handle: CredentialHandle::new(CREDENTIAL).unwrap(),
        authenticated_at: AUTHENTICATED_AT,
        assertion_expiry: UnixSeconds::new(1_300),
        user_presence: true,
        user_verification: true,
        verification_outcome: ProviderVerificationOutcome::VerifiedByExternalVerifier,
        verifier_evidence_digest:
            "sha256:2222222222222222222222222222222222222222222222222222222222222222".to_owned(),
    }
}

fn assertion(ceremony: &str) -> ProviderAssertion {
    assertion_for(&authn_application(), ceremony)
}

fn subject_binding_for(application: &ratahq_authn::ApplicationId, subject: &str) -> SubjectBinding {
    SubjectBinding::new(SubjectId::new(subject).unwrap(), application.clone())
}

fn subject_binding(subject: &str) -> SubjectBinding {
    subject_binding_for(&authn_application(), subject)
}

fn binding_handle_for(
    application: &ratahq_authn::ApplicationId,
    subject: &str,
) -> SubjectBindingHandle {
    subject_binding_for(application, subject).handle().clone()
}

fn binding_handle(subject: &str) -> SubjectBindingHandle {
    binding_handle_for(&authn_application(), subject)
}

fn principal(actor: &str, role: IdentityActorRole) -> EnrolledPrincipal {
    EnrolledPrincipal {
        authz_actor: ActorId::new(actor).unwrap(),
        identity_actor: ActorRef::new(actor).unwrap(),
        role,
        certainty: IdentityCertainty::Canonical,
    }
}

/// Operator configuration. `directory_snapshot` is a parameter so a restore can be attempted
/// under a directory key the sealing service never held.
fn config(directory_snapshot: [u8; 32]) -> ServiceConfig {
    ServiceConfig {
        operator: OperatorPrincipal::new("operator-principal").unwrap(),
        instance_id: InstanceId::new("instance-journey-v1").unwrap(),
        control_scope: (authz_tenant(), authz_application()),
        local_genesis_approval: None,
        handle_key: HandleDerivationKey::new("operator-handle-key").unwrap(),
        custody: CustodyMaterial {
            identity_snapshot: IDENTITY_SECRET,
            authn_snapshot: AUTHN_SECRET,
            authz_snapshot: AUTHZ_SECRET,
            session_signing: SESSION_SECRET,
            directory_snapshot,
            registry_snapshot: REGISTRY_SECRET,
            session_signing_key_id: SESSION_KEY_ID.to_owned(),
        },
        assurance_catalog: catalog(),
        max_authentication_fact_age_seconds: 300,
        provider_routes: ProviderRouteRegistry::from_iter([route()]),
    }
}

fn permit_rule(id: &str, actor: &str) -> PolicyRule {
    permit_rule_for(id, actor, ACTION)
}

fn permit_rule_for(id: &str, actor: &str, action: &str) -> PolicyRule {
    PolicyRule {
        rule: RuleId::new(id).unwrap(),
        effect: RuleEffect::Permit,
        actor: ActorId::new(actor).unwrap(),
        application: authz_application(),
        resource_class: ResourceClass::new(RESOURCE_CLASS).unwrap(),
        resource_scope: ResourceScope::AnyInstance,
        action: ActionId::new(action).unwrap(),
        purpose: PurposeId::new(PURPOSE).unwrap(),
        obligations: BTreeSet::from([ObligationId::new(OBLIGATION).unwrap()]),
    }
}

fn prohibit_rule_for(id: &str, actor: &str, action: &str) -> PolicyRule {
    PolicyRule {
        rule: RuleId::new(id).unwrap(),
        effect: RuleEffect::Prohibit,
        actor: ActorId::new(actor).unwrap(),
        application: authz_application(),
        resource_class: ResourceClass::new(RESOURCE_CLASS).unwrap(),
        resource_scope: ResourceScope::Instance {
            instance: ResourceInstance::new(RESOURCE_INSTANCE).unwrap(),
        },
        action: ActionId::new(action).unwrap(),
        purpose: PurposeId::new(PURPOSE).unwrap(),
        obligations: BTreeSet::new(),
    }
}

fn policy_set(version: u64, rules: Vec<PolicyRule>) -> PolicySet {
    PolicySet::new(
        PolicySetId::new("service-policy").unwrap(),
        authz_application(),
        PolicyVersion(version),
        rules,
    )
    .unwrap()
}

/// A policy set for the tenancy tests' own application. A set binds to exactly one application,
/// so rules about a second one cannot live in the first one's set.
fn registry_policy_set(version: u64, rules: Vec<PolicyRule>) -> PolicySet {
    PolicySet::new(
        PolicySetId::new("registry-policy").unwrap(),
        ratahq_authz::ApplicationId::new(tenancy::REGISTRY_APP).unwrap(),
        PolicyVersion(version),
        rules,
    )
    .unwrap()
}

/// A started service with its genesis administrator enrolled, a session-issuing provider route
/// configured, and a policy under which every enrolled actor is permitted.
///
/// Both enrolled actors hold the *same* permit rule. That is deliberate: it removes
/// authorization as an explanation for any refusal below, so a role-competence refusal can only
/// be about the role.
struct Harness {
    service: RataHqService,
    maintenance: MaintenanceToken,
}

impl Harness {
    fn start() -> Self {
        let (mut service, maintenance) = RataHqService::start(config(DIRECTORY_SECRET)).unwrap();

        service
            .enrol_genesis_principal(
                binding_handle(ADMINISTRATOR_SUBJECT),
                principal(ADMINISTRATOR_ACTOR, IdentityActorRole::TenantAdministrator),
            )
            .unwrap();

        {
            let pdp = service.policy_administration(&maintenance).unwrap();
            {
                let registry = pdp.registry_mut();
                for actor in [ADMINISTRATOR_ACTOR, CONTROLLER_ACTOR, NEWCOMER_ACTOR] {
                    registry
                        .register_actor(ActorId::new(actor).unwrap(), IdentityCertainty::Canonical)
                        .unwrap();
                }
                registry
                    .register_application(authz_application(), authz_tenant())
                    .unwrap();
                // The tenancy tests act on their own tenant and application. Authorization
                // binds an application to exactly one tenant, so the pair must exist here
                // before any permission can name it.
                registry
                    .register_application(
                        ratahq_authz::ApplicationId::new(tenancy::REGISTRY_APP).unwrap(),
                        ratahq_authz::TenantId::new(tenancy::REGISTRY_TENANT).unwrap(),
                    )
                    .unwrap();
                registry
                    .register_resource(
                        ResourceClass::new(RESOURCE_CLASS).unwrap(),
                        ResourceInstance::new(RESOURCE_INSTANCE).unwrap(),
                    )
                    .unwrap();
                registry.register_action(ActionId::new(ACTION).unwrap());
                for action in COMMAND_ACTIONS {
                    registry.register_action(ActionId::new(action).unwrap());
                }
                registry.register_purpose(PurposeId::new(PURPOSE).unwrap());
            }
            let mut registry_rules = Vec::new();
            for (index, action) in COMMAND_ACTIONS.iter().enumerate() {
                for (who, actor) in [
                    ("administrator", ADMINISTRATOR_ACTOR),
                    ("controller", CONTROLLER_ACTOR),
                    ("newcomer", NEWCOMER_ACTOR),
                ] {
                    registry_rules.push(PolicyRule {
                        application: ratahq_authz::ApplicationId::new(tenancy::REGISTRY_APP)
                            .unwrap(),
                        ..permit_rule_for(&format!("rule-{who}-registry-{index}"), actor, action)
                    });
                }
            }
            pdp.activate_policy(registry_policy_set(1, registry_rules))
                .unwrap();

            pdp.activate_policy(policy_set(1, {
                let mut rules = vec![
                    permit_rule("rule-administrator", ADMINISTRATOR_ACTOR),
                    permit_rule("rule-controller", CONTROLLER_ACTOR),
                    permit_rule("rule-newcomer", NEWCOMER_ACTOR),
                ];
                for (index, action) in COMMAND_ACTIONS.iter().enumerate() {
                    for (who, actor) in [
                        ("administrator", ADMINISTRATOR_ACTOR),
                        ("controller", CONTROLLER_ACTOR),
                        ("newcomer", NEWCOMER_ACTOR),
                    ] {
                        rules.push(permit_rule_for(
                            &format!("rule-{who}-{index}"),
                            actor,
                            action,
                        ));
                    }
                }
                rules
            }))
            .unwrap();
        }

        Self {
            service,
            maintenance,
        }
    }

    /// The whole authentication ceremony, through the public path: an adapter-signed provider
    /// assertion, accepted by the route, spent on a fact, spent in turn on a session.
    fn login(&mut self, subject: &str, ceremony: &str, id_byte: u8) -> IssuedSession {
        self.login_for(&authn_application(), subject, ceremony, id_byte)
    }

    /// The same ceremony under a named application's route. The route must already be
    /// registered with the session authority: the harness registers the fixture's own at
    /// start; any other application registers its own through `session_administration`.
    fn login_for(
        &mut self,
        application: &ratahq_authn::ApplicationId,
        subject: &str,
        ceremony: &str,
        id_byte: u8,
    ) -> IssuedSession {
        let assertion = assertion_for(application, ceremony);
        let signature = adapter_signer().sign_assertion(&assertion);
        let verified = route_for(application)
            .accept(&assertion, &signature, ISSUE_AT)
            .unwrap();
        let fact = AuthenticationFact::from_verified_assertion(
            verified,
            &subject_binding_for(application, subject),
            self.service
                .session_administration(&self.maintenance)
                .unwrap(),
            &profile_id(PROFILE),
        )
        .unwrap();
        self.service
            .open_session(&fact, SessionId::from_csprng_bytes([id_byte; 32]), ISSUE_AT)
            .unwrap()
    }

    /// A permission for the blanket `administer` action, used where the command under test is
    /// not one of the typed ones.
    fn permission(&self) -> RequestedPermission {
        self.permission_for(ACTION)
    }

    /// A permission naming one exact action against a named tenant.
    ///
    /// Commands now check the target as well as the action, so a test that acts on a tenant
    /// other than the default has to be authorized for that tenant.
    fn permission_for_tenant(&self, action: &str, tenant: &str) -> RequestedPermission {
        RequestedPermission {
            tenant: ratahq_authz::TenantId::new(tenant).unwrap(),
            ..self.permission_for(action)
        }
    }

    /// A permission naming an exact action, tenant and application.
    fn permission_for_target(
        &self,
        action: &str,
        tenant: &str,
        application: &str,
    ) -> RequestedPermission {
        RequestedPermission {
            tenant: ratahq_authz::TenantId::new(tenant).unwrap(),
            application: ratahq_authz::ApplicationId::new(application).unwrap(),
            ..self.permission_for(action)
        }
    }

    /// A permission naming one exact action, which is what the typed commands now require.
    fn permission_for(&self, action: &str) -> RequestedPermission {
        RequestedPermission {
            tenant: authz_tenant(),
            application: authz_application(),
            resource_class: ResourceClass::new(RESOURCE_CLASS).unwrap(),
            resource_instance: ResourceInstance::new(RESOURCE_INSTANCE).unwrap(),
            action: ActionId::new(action).unwrap(),
            purpose: PurposeId::new(PURPOSE).unwrap(),
            context_epoch: self.service.decisions().registry().context_epoch(),
            expected_policy_version: None,
        }
    }

    /// Enrol a subject controller through the pipeline, under the administrator's session.
    fn enrol_controller(&mut self, administrator: &SessionId) {
        let permission = self.permission_for("enrol-principal");
        self.service
            .enrol_principal(
                administrator,
                NOW,
                &permission,
                binding_handle(CONTROLLER_SUBJECT),
                principal(CONTROLLER_ACTOR, IdentityActorRole::SubjectController),
            )
            .unwrap()
            .into_outcome();
    }
}

/// Drive the typed `register-application` command, recording whether it took effect.
///
/// This used to call the public `admit` closure directly and assert on the minted capability
/// and the live permit. Those are now internal: the command is typed, so there is no seam where
/// a caller could pair an authorized action with a different effect. The guarantees they proved
/// are asserted here on outcomes instead — the identity journal records the role the service
/// derived, and a refused command leaves the register untouched.
fn admit_registering_application(
    service: &mut RataHqService,
    presented: &SessionId,
    permission: &RequestedPermission,
    tenant: &str,
    ran: &Cell<bool>,
) -> Result<(), ServiceError> {
    let outcome = service
        .register_identity_application(
            presented,
            NOW,
            permission,
            identity_application(),
            identity_tenant(tenant),
        )
        .map(Discharged::into_outcome);
    // "Reached the effect" is observable from the refusal's kind, not from the journal: a
    // command the register itself refuses (a tenant move, say) reaches the effect and writes
    // no event. Only the pipeline's own refusals mean the effect never ran.
    ran.set(matches!(outcome, Ok(()) | Err(ServiceError::Identity(_))));
    outcome
}

// ---------------------------------------------------------------------------------------
// 1. The pipeline, end to end.
// ---------------------------------------------------------------------------------------

#[test]
fn an_enrolled_administrator_with_a_verified_session_reaches_the_effect_with_a_minted_capability() {
    let mut harness = Harness::start();
    let session = harness.login(ADMINISTRATOR_SUBJECT, "ceremony.0001", 0x11);
    let permission = harness.permission_for("register-identity-application");

    let ran = Cell::new(false);
    admit_registering_application(
        &mut harness.service,
        &session.session_id,
        &permission,
        TENANT,
        &ran,
    )
    .unwrap();
    assert!(ran.get(), "the effect must have run");

    // The effect really reached the register: the command journalled an event, under the role
    // the service minted rather than any role the caller named.
    let events = harness.service.identity().events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].actor.role, IdentityActorRole::TenantAdministrator);
    assert_eq!(
        events[0].actor.actor_ref,
        ActorRef::new(ADMINISTRATOR_ACTOR).unwrap()
    );

    // A second attempt that tries to move the application to another tenant is now refused
    // BEFORE the register sees it. That is a change from the earlier behaviour and worth being
    // exact about: authorization binds an application to exactly one tenant, so a permission
    // naming (other-tenant, this-application) cannot be granted at all. The register's own
    // `ApplicationTenantImmutable` refusal is therefore unreachable through the service — it
    // remains the backstop for a caller holding the register directly, and `ratahq-identity`
    // tests it there.
    let second = Cell::new(false);
    let other_tenant_permission =
        harness.permission_for_tenant("register-identity-application", OTHER_TENANT);
    let error = admit_registering_application(
        &mut harness.service,
        &session.session_id,
        &other_tenant_permission,
        OTHER_TENANT,
        &second,
    )
    .unwrap_err();
    assert!(
        !second.get(),
        "the move must be refused before the effect, not by the register"
    );
    assert!(
        matches!(error, ServiceError::AuthorizationDenied { .. }),
        "{error:?}"
    );

    // The original binding is untouched.
    assert_eq!(
        harness.service.identity().events().len(),
        1,
        "the refused move must have written no further event"
    );
}

#[test]
fn whoami_reports_the_enrolled_principal_the_service_will_act_as() {
    let mut harness = Harness::start();
    let session = harness.login(ADMINISTRATOR_SUBJECT, "ceremony.0001", 0x12);
    let seen = harness.service.whoami(&session.session_id, NOW).unwrap();
    assert_eq!(
        seen,
        principal(ADMINISTRATOR_ACTOR, IdentityActorRole::TenantAdministrator)
    );
}

// ---------------------------------------------------------------------------------------
// 2. Role competence.
// ---------------------------------------------------------------------------------------

#[test]
fn an_enrolled_role_that_is_not_competent_for_the_action_never_reaches_the_effect() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony.0001", 0x21);
    harness.enrol_controller(&administrator.session_id);
    let controller = harness.login(CONTROLLER_SUBJECT, "ceremony.0002", 0x22);
    let permission = harness.permission_for("register-identity-application");

    // The controller holds its own permit rule, so authorization is not what refuses here.
    let ran = Cell::new(false);
    let error = admit_registering_application(
        &mut harness.service,
        &controller.session_id,
        &permission,
        TENANT,
        &ran,
    )
    .unwrap_err();

    assert!(!ran.get(), "the effect must not have run");
    assert!(
        matches!(
            error,
            ServiceError::RoleNotCompetent {
                action: "register-identity-application",
                presented: "subject-controller",
            }
        ),
        "{error:?}"
    );
    assert!(
        harness.service.identity().events().is_empty(),
        "no capability was minted, so nothing was journalled"
    );

    // The same command under the administrator's session succeeds, so the refusal above is
    // about the role and not about the command.
    let allowed = Cell::new(false);
    admit_registering_application(
        &mut harness.service,
        &administrator.session_id,
        &permission,
        TENANT,
        &allowed,
    )
    .unwrap();
    assert!(allowed.get());
}

// ---------------------------------------------------------------------------------------
// 3. Authentication alone confers nothing. The core forgery test.
// ---------------------------------------------------------------------------------------

#[test]
fn a_verified_session_whose_binding_is_not_enrolled_confers_nothing() {
    let mut harness = Harness::start();
    let stranger = harness.login(UNENROLLED_SUBJECT, "ceremony.0001", 0x31);

    // The session itself is real: the same ceremony shape issued the administrator's session,
    // and this one verifies. What it lacks is an enrolment, and the service invents none.
    assert!(
        harness
            .service
            .directory()
            .principal(&binding_handle(UNENROLLED_SUBJECT))
            .is_none()
    );

    let permission = harness.permission_for("register-identity-application");
    let ran = Cell::new(false);
    let error = admit_registering_application(
        &mut harness.service,
        &stranger.session_id,
        &permission,
        TENANT,
        &ran,
    )
    .unwrap_err();
    assert!(!ran.get(), "the effect must not have run");
    assert!(
        matches!(error, ServiceError::PrincipalNotEnrolled),
        "{error:?}"
    );

    let asked = harness
        .service
        .whoami(&stranger.session_id, NOW)
        .unwrap_err();
    assert!(
        matches!(asked, ServiceError::PrincipalNotEnrolled),
        "{asked:?}"
    );
    assert!(harness.service.identity().events().is_empty());
}

// ---------------------------------------------------------------------------------------
// 4. The session check runs first, and a failed one stops the pipeline dead.
// ---------------------------------------------------------------------------------------

#[test]
fn a_session_that_does_not_verify_is_refused_before_the_directory_is_consulted() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony.0001", 0x41);
    let permission = harness.permission_for("register-identity-application");

    // A session identifier that was never issued.
    let unknown = SessionId::from_csprng_bytes([0x99; 32]);
    let ran = Cell::new(false);
    let error =
        admit_registering_application(&mut harness.service, &unknown, &permission, TENANT, &ran)
            .unwrap_err();
    assert!(!ran.get());
    assert!(
        matches!(
            error,
            ServiceError::SessionRefused {
                rejection: SessionRejection::UnknownSession
            }
        ),
        "{error:?}"
    );

    // A revoked session of an enrolled administrator. The directory lookup would have
    // succeeded, so the refusal below can only come from the step that runs before it.
    harness
        .service
        .session_administration(&harness.maintenance)
        .unwrap()
        .revoke_session(
            &administrator.verifier,
            RevocationCause::Logout,
            UnixSeconds::new(1_050),
        );
    let after_revocation = Cell::new(false);
    let error = admit_registering_application(
        &mut harness.service,
        &administrator.session_id,
        &permission,
        TENANT,
        &after_revocation,
    )
    .unwrap_err();
    assert!(!after_revocation.get());
    assert!(
        matches!(
            error,
            ServiceError::SessionRefused {
                rejection: SessionRejection::Revoked(RevocationCause::Logout)
            }
        ),
        "{error:?}"
    );
    assert!(
        harness
            .service
            .directory()
            .principal(&binding_handle(ADMINISTRATOR_SUBJECT))
            .is_some(),
        "the enrolment is still there; the session is what failed"
    );
    assert!(harness.service.identity().events().is_empty());
}

// ---------------------------------------------------------------------------------------
// 5. The genesis seam.
// ---------------------------------------------------------------------------------------

#[test]
fn the_genesis_seam_closes_after_the_first_enrolment_and_admits_only_an_administrator() {
    let mut harness = Harness::start();
    let error = harness
        .service
        .enrol_genesis_principal(
            binding_handle(NEWCOMER_SUBJECT),
            principal(NEWCOMER_ACTOR, IdentityActorRole::TenantAdministrator),
        )
        .unwrap_err();
    assert!(
        matches!(error, ServiceError::EnrolmentRefused { ref detail } if detail.contains("genesis seam is closed")),
        "{error:?}"
    );
    assert_eq!(harness.service.directory().len(), 1);

    // A service that has enrolled nobody still refuses a genesis principal that is not a
    // tenant administrator: the seam appoints the first administrator or nothing at all.
    let mut fresh = RataHqService::start(config(DIRECTORY_SECRET)).unwrap().0;
    let error = fresh
        .enrol_genesis_principal(
            binding_handle(CONTROLLER_SUBJECT),
            principal(CONTROLLER_ACTOR, IdentityActorRole::SubjectController),
        )
        .unwrap_err();
    assert!(
        matches!(error, ServiceError::EnrolmentRefused { ref detail } if detail.contains("tenant-administrator")),
        "{error:?}"
    );
    assert!(
        fresh.directory().is_empty(),
        "the refused genesis enrolment must not have taken effect"
    );

    // And the seam is still open for the principal it was meant for.
    fresh
        .enrol_genesis_principal(
            binding_handle(ADMINISTRATOR_SUBJECT),
            principal(ADMINISTRATOR_ACTOR, IdentityActorRole::TenantAdministrator),
        )
        .unwrap();
    assert_eq!(fresh.directory().len(), 1);
}

// ---------------------------------------------------------------------------------------
// 6. Enrolment is itself an authorized command.
// ---------------------------------------------------------------------------------------

#[test]
fn enrolment_through_the_pipeline_refuses_a_session_that_is_not_an_administrators() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony.0001", 0x61);
    harness.enrol_controller(&administrator.session_id);
    let controller = harness.login(CONTROLLER_SUBJECT, "ceremony.0002", 0x62);
    let permission = harness.permission_for("enrol-principal");

    let error = harness
        .service
        .enrol_principal(
            &controller.session_id,
            NOW,
            &permission,
            binding_handle(NEWCOMER_SUBJECT),
            principal(NEWCOMER_ACTOR, IdentityActorRole::TenantAdministrator),
        )
        .unwrap_err();
    assert!(
        matches!(
            error,
            ServiceError::RoleNotCompetent {
                action: "enrol-principal",
                presented: "subject-controller",
            }
        ),
        "{error:?}"
    );
    assert!(
        harness
            .service
            .directory()
            .principal(&binding_handle(NEWCOMER_SUBJECT))
            .is_none(),
        "a controller must not be able to appoint an administrator"
    );

    // The identical enrolment under the administrator's session succeeds, so what was refused
    // above is the presented role and not the enrolment itself.
    harness
        .service
        .enrol_principal(
            &administrator.session_id,
            NOW,
            &permission,
            binding_handle(NEWCOMER_SUBJECT),
            principal(NEWCOMER_ACTOR, IdentityActorRole::TenantAdministrator),
        )
        .unwrap()
        .into_outcome();
    assert_eq!(
        harness
            .service
            .directory()
            .principal(&binding_handle(NEWCOMER_SUBJECT))
            .unwrap()
            .role,
        IdentityActorRole::TenantAdministrator
    );
}

// ---------------------------------------------------------------------------------------
// 7 and 8. Sealing and restoring the directory.
// ---------------------------------------------------------------------------------------

/// A harness whose administrator, controller, and one unenrolled stranger all hold live
/// sessions, sealed at that point. The sessions are inside the seal, so the restored service
/// can be asked the same questions the sealing one was.
fn sealed_journey() -> (Harness, SessionId, SessionId, SealedServiceState) {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony.0001", 0x71);
    harness.enrol_controller(&administrator.session_id);
    let stranger = harness.login(UNENROLLED_SUBJECT, "ceremony.0002", 0x72);
    let sealed = harness.service.seal(EARLIER_REVISION).unwrap();
    (
        harness,
        administrator.session_id,
        stranger.session_id,
        sealed,
    )
}

#[test]
fn a_sealed_service_restores_its_directory_and_still_refuses_an_unenrolled_binding() {
    let (harness, administrator, stranger, sealed) = sealed_journey();
    let mut restored = RataHqService::restore_sealed_with_records(
        config(DIRECTORY_SECRET),
        &sealed,
        EARLIER_REVISION,
        Vec::new(),
    )
    .unwrap();

    assert_eq!(restored.directory(), harness.service.directory());
    for subject in [ADMINISTRATOR_SUBJECT, CONTROLLER_SUBJECT] {
        assert_eq!(
            restored.directory().principal(&binding_handle(subject)),
            harness
                .service
                .directory()
                .principal(&binding_handle(subject)),
        );
    }

    // The restored service still runs the whole pipeline for the administrator...
    let permission = RequestedPermission {
        context_epoch: restored.decisions().registry().context_epoch(),
        ..harness.permission_for("register-identity-application")
    };
    let ran = Cell::new(false);
    admit_registering_application(&mut restored, &administrator, &permission, TENANT, &ran)
        .unwrap();
    assert!(ran.get());

    // ...and still confers nothing on a binding nobody enrolled.
    let stranger_ran = Cell::new(false);
    let error =
        admit_registering_application(&mut restored, &stranger, &permission, TENANT, &stranger_ran)
            .unwrap_err();
    assert!(!stranger_ran.get());
    assert!(
        matches!(error, ServiceError::PrincipalNotEnrolled),
        "{error:?}"
    );
}

#[test]
fn a_tampered_or_foreign_signed_directory_snapshot_is_refused_at_restore() {
    let (_harness, _administrator, _stranger, sealed) = sealed_journey();

    // One flipped byte in the directory bytes. Restoring an unsigned directory would let
    // whoever supplies the snapshot appoint themselves an administrator.
    let mut tampered = SealedServiceState {
        identity: sealed.identity.clone(),
        sessions: sealed.sessions.clone(),
        decisions: sealed.decisions.clone(),
        directory: sealed.directory.clone(),
        registry: sealed.registry.clone(),
        client_authority: sealed.client_authority.clone(),
        binding_signature_hex: sealed.binding_signature_hex.clone(),
        revision: sealed.revision,
    };
    tampered.directory.snapshot[0] ^= 0x01;
    let error = RataHqService::restore_sealed_with_records(
        config(DIRECTORY_SECRET),
        &tampered,
        EARLIER_REVISION,
        Vec::new(),
    )
    .unwrap_err();
    assert!(
        matches!(error, ServiceError::DirectorySignatureInvalid { .. }),
        "{error:?}"
    );

    // The same untouched snapshot, offered to an operator whose configured directory key is a
    // different key. The snapshot cannot nominate the key that authenticates it.
    let error = RataHqService::restore_sealed_with_records(
        config(FOREIGN_DIRECTORY_SECRET),
        &sealed,
        EARLIER_REVISION,
        Vec::new(),
    )
    .unwrap_err();
    assert!(
        matches!(error, ServiceError::DirectorySignatureInvalid { .. }),
        "{error:?}"
    );

    // The untouched snapshot under the configured key still restores, so the two refusals
    // above are about the signature and not about the snapshot being unusable.
    assert!(
        RataHqService::restore_sealed_with_records(
            config(DIRECTORY_SECRET),
            &sealed,
            EARLIER_REVISION,
            Vec::new()
        )
        .is_ok()
    );
}

/// The freshness anchor: a sealed state restores only at the revision it was sealed at.
///
/// Restores are fresh when the store is reachable and the revision is current. In this
/// non-durable journey the caller IS the party that names the current revision, so the test
/// names a different one and the restore must refuse — and at the sealed state's own revision
/// it must succeed, proving the refusal is about the revision and not about the state.
#[test]
fn a_sealed_state_restores_only_at_the_revision_it_was_sealed_at() {
    let (_harness, _administrator, _stranger, sealed) = sealed_journey();

    let error = RataHqService::restore_sealed_with_records(
        config(DIRECTORY_SECRET),
        &sealed,
        LATER_REVISION,
        Vec::new(),
    )
    .unwrap_err();
    assert!(
        matches!(error, ServiceError::StaleSealedState { .. }),
        "a sealed state offered at a revision it was not sealed at must refuse: {error:?}"
    );

    // The same state at its own revision restores, so the refusal above is the revision
    // comparison and nothing else.
    assert!(
        RataHqService::restore_sealed_with_records(
            config(DIRECTORY_SECRET),
            &sealed,
            EARLIER_REVISION,
            Vec::new()
        )
        .is_ok()
    );
}

/// A restored service's maintenance door binds to the RESTORING instance's configured id.
///
/// The sealed state carries no instance id — it arrives through the restoring operator's
/// configuration. A token minted by the sealing instance is therefore foreign to a restore
/// configured with a different id, even though both instances hold identical custody
/// secrets, and only a token minted under the restoring instance's own configured id opens
/// the door. The assertion reads the resulting registry state, not the error that came back.
#[test]
fn a_restored_service_binds_its_maintenance_door_to_the_restoring_instance_id() {
    let (harness, _administrator, _stranger, sealed) = sealed_journey();

    let mut restoring_config = config(DIRECTORY_SECRET);
    restoring_config.instance_id = InstanceId::new("instance-restored").unwrap();
    let mut restored = RataHqService::restore_sealed_with_records(
        restoring_config,
        &sealed,
        EARLIER_REVISION,
        Vec::new(),
    )
    .unwrap();

    // The attack: spend the sealing instance's token on the restored service's door and, if
    // it opens, register the attacker's tenant.
    if let Ok(registry) = restored.registry_administration(&harness.maintenance) {
        let _ = registry.register_tenant(
            tenancy::tenant_record_for("tenant-attacker"),
            ratahq_tenancy::domain::RegistryRole::TenantApplicationAdministrator,
        );
    }

    // Resulting state: the restored registry holds what was sealed — and nothing more.
    assert_eq!(
        restored.registry().tenant_count(),
        0,
        "the sealing instance's token must not have opened the restored service's registry"
    );
    assert!(
        restored
            .registry()
            .tenant(&ratahq_tenancy::domain::TenantId::new("tenant-attacker").unwrap())
            .is_none(),
        "the attacker's tenant must not resolve on the restored service"
    );

    // A token minted under the restoring instance's OWN configured id opens the door.
    let mut same_instance_config = config(DIRECTORY_SECRET);
    same_instance_config.instance_id = InstanceId::new("instance-restored").unwrap();
    let (_, restoring_token) = RataHqService::start(same_instance_config).unwrap();
    restored.registry_administration(&restoring_token).unwrap();
}

/// An instance id that names nothing binds nothing: every instance would derive the same
/// maintenance-token binding, which is precisely the shared-token defect. So it refuses.
#[test]
fn an_empty_instance_id_refuses_because_it_would_bind_nothing() {
    for candidate in ["", "   ", "\t"] {
        let error = InstanceId::new(candidate).unwrap_err();
        assert!(
            matches!(error, ServiceError::StartRefused { ref detail } if detail.contains("instance id")),
            "{candidate:?}: {error:?}"
        );
    }
}

// ---------------------------------------------------------------------------------------
// 9. An authorization denial stops the pipeline before anything is minted.
// ---------------------------------------------------------------------------------------

#[test]
fn an_explicit_prohibition_denies_the_admitted_command_and_the_effect_never_runs() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony.0001", 0x91);
    let permission = harness.permission_for("register-identity-application");

    // Proved permitted first, so the only difference below is the prohibition rule.
    let before = Cell::new(false);
    admit_registering_application(
        &mut harness.service,
        &administrator.session_id,
        &permission,
        TENANT,
        &before,
    )
    .unwrap();
    assert!(before.get());

    harness
        .service
        .policy_administration(&harness.maintenance)
        .unwrap()
        .activate_policy(policy_set(
            2,
            vec![
                permit_rule("rule-administrator", ADMINISTRATOR_ACTOR),
                permit_rule_for(
                    "rule-administrator-register",
                    ADMINISTRATOR_ACTOR,
                    "register-identity-application",
                ),
                prohibit_rule_for(
                    "rule-administrator-sealed",
                    ADMINISTRATOR_ACTOR,
                    "register-identity-application",
                ),
            ],
        ))
        .unwrap();

    let ran = Cell::new(false);
    let error = admit_registering_application(
        &mut harness.service,
        &administrator.session_id,
        &permission,
        TENANT,
        &ran,
    )
    .unwrap_err();
    assert!(!ran.get(), "the effect must not have run");
    assert!(
        matches!(
            error,
            ServiceError::AuthorizationDenied {
                action: "register-identity-application",
                ref reason,
            } if reason.contains("ExplicitProhibition")
        ),
        "{error:?}"
    );
    assert_eq!(
        harness.service.identity().events().len(),
        1,
        "only the permitted command before the prohibition was journalled"
    );
}

#[test]
fn retiring_the_active_policy_denies_every_admitted_command() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony.0001", 0x92);
    let permission = harness.permission_for("register-identity-application");

    harness
        .service
        .policy_administration(&harness.maintenance)
        .unwrap()
        .retire_policy(&authz_application(), PolicyVersion(1))
        .unwrap();

    let ran = Cell::new(false);
    let error = admit_registering_application(
        &mut harness.service,
        &administrator.session_id,
        &permission,
        TENANT,
        &ran,
    )
    .unwrap_err();
    assert!(!ran.get());
    assert!(
        matches!(
            error,
            ServiceError::AuthorizationDenied { ref reason, .. } if reason.contains("PolicyAbsent")
        ),
        "{error:?}"
    );

    // The enrolment and the session are both still good; it is the policy that is gone.
    assert_eq!(
        harness
            .service
            .whoami(&administrator.session_id, NOW)
            .unwrap()
            .role,
        IdentityActorRole::TenantAdministrator
    );
    assert!(harness.service.identity().events().is_empty());
}

// ---------------------------------------------------------------------------
// The tenant and application registry, held by the service.
//
// `ratahq-tenancy` documents that its actor role is a caller-supplied enum and that closing
// that floor is the owning service's job. These tests are that closure.
// ---------------------------------------------------------------------------

mod tenancy {
    use super::*;
    use ratahq_tenancy::{
        TenancyError,
        domain::{
            ApplicationId as TenantAppId, ApplicationLifecycleState, AssuranceTierId, AttemptId,
            ConsequenceClass, CredentialReference, DeclaredEndpoint, Environment,
            IntegrationCapabilityId, OperatorReference, QuotaClass, QuotaProfileId, RegistryRole,
            ResidencyProfileId, TenantId as TenancyTenantId, TenantKind, TransitionReason,
            UnixSeconds as TenancySeconds,
        },
        record::{
            ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
            QuotaProfile, QuotaProfileWire, TenantRecord, TenantRecordWire,
        },
        registry::RegisterApplication,
    };
    use std::collections::{BTreeMap, BTreeSet};

    pub(super) const REGISTRY_TENANT: &str = "tenant-registry-one";
    pub(super) const REGISTRY_APP: &str = "app-registry-one";
    const REGISTRY_CREDENTIAL: &str = "cred-registry-one";

    fn display() -> DisplayMetadata {
        DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Registry subject".to_owned(),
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

    pub(super) fn tenant_record() -> TenantRecord {
        tenant_record_for(REGISTRY_TENANT)
    }

    pub(super) fn tenant_record_for(tenant: &str) -> TenantRecord {
        TenantRecord::new(TenantRecordWire {
            tenant: TenancyTenantId::new(tenant).unwrap(),
            kind: TenantKind::Ordinary,
            display: display(),
            accountable_operator: OperatorReference::new("operator-north").unwrap(),
            created_at: TenancySeconds(1_000),
        })
        .unwrap()
    }

    /// A second application, for the honest-scope halves of the suspension journeys: its
    /// sessions must survive a suspension of the fixture application.
    pub(super) const OTHER_APPLICATION: &str = "app-ledger-two";

    fn application_record_for(application: &str, owning: &str) -> ApplicationRecord {
        let mut capabilities = BTreeSet::new();
        capabilities.insert(IntegrationCapabilityId::new("submit-claim").unwrap());
        ApplicationRecord::new(ApplicationRecordWire {
            application: TenantAppId::new(application).unwrap(),
            owning_tenant: TenancyTenantId::new(owning).unwrap(),
            environment: Environment::Production,
            display: display(),
            verified_operator: OperatorReference::new("operator-north").unwrap(),
            accountable_contacts: BTreeSet::new(),
            declared_endpoints: BTreeSet::<DeclaredEndpoint>::new(),
            declared_capabilities: capabilities,
            consequence_ceiling: ConsequenceClass::Ordinary,
            quota_profile: quota(),
            residency_profile: ResidencyProfileId::new("eu").unwrap(),
            assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
            effective_policy_version: ratahq_tenancy::domain::PolicyVersion(1),
            lifecycle_state: ApplicationLifecycleState::Proposed,
            credential_references: BTreeSet::new(),
            predecessor: None,
        })
        .unwrap()
    }

    /// A `proposed -> review` transition for the registry test application.
    pub(super) fn review_transition() -> ratahq_tenancy::registry::TransitionApplication {
        ratahq_tenancy::registry::TransitionApplication {
            application: TenantAppId::new(REGISTRY_APP).unwrap(),
            to: ApplicationLifecycleState::InReview,
            reason: TransitionReason::new("routine").unwrap(),
            approvals: ratahq_tenancy::lifecycle::RecordedApprovals::none(),
            actor_role: RegistryRole::TenantApplicationAdministrator,
            now: TenancySeconds(3_000),
            reactivation_credential: None,
            reactivation_rotation_window: None,
        }
    }

    /// One lifecycle transition request for a named application. Approvals are a parameter
    /// because the machine demands them on some edges and refuses them on none.
    pub(super) fn transition_for(
        application: &str,
        to: ApplicationLifecycleState,
        at: u64,
        approvals: ratahq_tenancy::lifecycle::RecordedApprovals,
    ) -> ratahq_tenancy::registry::TransitionApplication {
        ratahq_tenancy::registry::TransitionApplication {
            application: TenantAppId::new(application).unwrap(),
            to,
            reason: TransitionReason::new("routine").unwrap(),
            approvals,
            actor_role: RegistryRole::TenantApplicationAdministrator,
            now: TenancySeconds(at),
            reactivation_credential: None,
            reactivation_rotation_window: None,
        }
    }

    pub(super) fn registration_for(
        application: &str,
        owning: &str,
        claimed: RegistryRole,
    ) -> RegisterApplication {
        RegisterApplication {
            record: application_record_for(application, owning),
            attempt: AttemptId::new("attempt-one").unwrap(),
            credential: CredentialReference::new(REGISTRY_CREDENTIAL).unwrap(),
            credential_expires_at: None,
            now: TenancySeconds(2_000),
            actor_role: claimed,
        }
    }

    /// A registration request whose `actor_role` is set by the CALLER, deliberately wrongly.
    pub(super) fn registration(claimed: RegistryRole) -> RegisterApplication {
        registration_for(REGISTRY_APP, REGISTRY_TENANT, claimed)
    }

    /// The registry application owned by an arbitrary tenant, for seeding states in which the
    /// registry and the authorization registry disagree about ownership.
    fn application_record_under(owning: &str) -> ApplicationRecord {
        application_record_for(REGISTRY_APP, owning)
    }

    pub(super) fn registration_under(owning: &str) -> RegisterApplication {
        RegisterApplication {
            record: application_record_under(owning),
            ..registration(RegistryRole::TenantApplicationAdministrator)
        }
    }

    #[test]
    fn an_administrator_session_registers_a_tenant_and_an_application_through_the_pipeline() {
        let mut harness = Harness::start();
        let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
        let permission =
            harness.permission_for_target("register-tenant", REGISTRY_TENANT, REGISTRY_APP);

        harness
            .service
            .register_tenant(&administrator.session_id, NOW, &permission, tenant_record())
            .unwrap()
            .into_outcome();

        let registered = harness
            .service
            .register_application(
                &administrator.session_id,
                NOW,
                &harness.permission_for_target(
                    "register-application",
                    REGISTRY_TENANT,
                    REGISTRY_APP,
                ),
                registration(RegistryRole::TenantApplicationAdministrator),
            )
            .unwrap()
            .into_outcome();

        assert_eq!(registered.as_str(), REGISTRY_APP);
        assert_eq!(
            harness
                .service
                .registry()
                .application(&TenantAppId::new(REGISTRY_APP).unwrap())
                .unwrap()
                .owning_tenant()
                .as_str(),
            REGISTRY_TENANT
        );
    }

    /// The closure of `ratahq-tenancy`'s documented floor.
    ///
    /// A subject controller writes `TenantApplicationAdministrator` into the request — the exact
    /// forgery the registry alone cannot stop — and the service refuses on the role it derived
    /// from the session instead.
    #[test]
    fn a_controller_claiming_the_administrator_role_in_its_request_is_still_refused() {
        let mut harness = Harness::start();
        let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
        harness.enrol_controller(&administrator.session_id);
        let permission =
            harness.permission_for_target("register-tenant", REGISTRY_TENANT, REGISTRY_APP);
        harness
            .service
            .register_tenant(&administrator.session_id, NOW, &permission, tenant_record())
            .unwrap()
            .into_outcome();

        let controller = harness.login(CONTROLLER_SUBJECT, "ceremony-controller", 12);
        let error = harness
            .service
            .register_application(
                &controller.session_id,
                NOW,
                &harness.permission_for_target(
                    "register-application",
                    REGISTRY_TENANT,
                    REGISTRY_APP,
                ),
                registration(RegistryRole::TenantApplicationAdministrator),
            )
            .unwrap_err();

        assert!(
            matches!(
                error,
                ServiceError::RoleNotCompetent {
                    action: "register-application",
                    presented: "subject-controller"
                }
            ),
            "the claimed role must be discarded and the session's role used: {error:?}"
        );
        assert!(
            harness
                .service
                .registry()
                .application(&TenantAppId::new(REGISTRY_APP).unwrap())
                .is_none(),
            "the refused registration must have installed nothing"
        );
    }

    /// A constitutional policy authority maps to `ConstitutionalAuthority`, which the registry
    /// does NOT let administer. The caller claims `TenantApplicationAdministrator` in the
    /// request anyway.
    ///
    /// This is the test that proves the claimed value is *discarded* rather than merely
    /// redundant: the session's own role reaches the registry and the registry refuses on it.
    /// Without the overwrite the registry would read the caller's word and accept.
    #[test]
    fn a_claimed_registry_role_is_discarded_in_favour_of_the_sessions_own_role() {
        let mut harness = Harness::start();
        let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
        let permission = harness.permission_for("enrol-principal");
        harness
            .service
            .enrol_principal(
                &administrator.session_id,
                NOW,
                &permission,
                binding_handle(NEWCOMER_SUBJECT),
                principal(
                    NEWCOMER_ACTOR,
                    IdentityActorRole::ConstitutionalPolicyAuthority,
                ),
            )
            .unwrap()
            .into_outcome();
        let permission =
            harness.permission_for_target("register-tenant", REGISTRY_TENANT, REGISTRY_APP);
        harness
            .service
            .register_tenant(&administrator.session_id, NOW, &permission, tenant_record())
            .unwrap()
            .into_outcome();

        let policy_authority = harness.login(NEWCOMER_SUBJECT, "ceremony-policy", 13);
        let error = harness
            .service
            .register_application(
                &policy_authority.session_id,
                NOW,
                &harness.permission_for_target(
                    "register-application",
                    REGISTRY_TENANT,
                    REGISTRY_APP,
                ),
                registration(RegistryRole::TenantApplicationAdministrator),
            )
            .unwrap_err();

        assert!(
            matches!(
                error,
                ServiceError::Tenancy(TenancyError::RoleNotCompetent {
                    action: "register-application",
                    presented: RegistryRole::ConstitutionalAuthority
                })
            ),
            "the registry must refuse on the derived role, not the claimed one: {error:?}"
        );
        assert!(
            harness
                .service
                .registry()
                .application(&TenantAppId::new(REGISTRY_APP).unwrap())
                .is_none()
        );
    }

    #[test]
    fn a_session_that_does_not_verify_never_reaches_the_registry() {
        let mut harness = Harness::start();
        let permission =
            harness.permission_for_target("register-tenant", REGISTRY_TENANT, REGISTRY_APP);
        let error = harness
            .service
            .register_tenant(
                &SessionId::from_csprng_bytes([99u8; 32]),
                NOW,
                &permission,
                tenant_record(),
            )
            .unwrap_err();
        assert!(
            matches!(error, ServiceError::SessionRefused { .. }),
            "{error:?}"
        );
        assert_eq!(harness.service.registry().tenant_count(), 0);
    }

    #[test]
    fn a_registry_refusal_is_carried_through_the_service_unchanged() {
        let mut harness = Harness::start();
        let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
        let permission =
            harness.permission_for_target("register-tenant", REGISTRY_TENANT, REGISTRY_APP);
        harness
            .service
            .register_tenant(&administrator.session_id, NOW, &permission, tenant_record())
            .unwrap()
            .into_outcome();

        let error = harness
            .service
            .register_tenant(&administrator.session_id, NOW, &permission, tenant_record())
            .unwrap_err();
        assert!(
            matches!(
                error,
                ServiceError::Tenancy(TenancyError::TenantAlreadyExists { .. })
            ),
            "{error:?}"
        );
    }

    /// An application authenticates with its own credential, not a human session, so resolution
    /// is deliberately outside the session pipeline.
    #[test]
    fn an_application_resolves_with_its_own_credential_and_reports_its_owning_tenant() {
        let mut harness = Harness::start();
        let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
        let permission =
            harness.permission_for_target("register-tenant", REGISTRY_TENANT, REGISTRY_APP);
        harness
            .service
            .register_tenant(&administrator.session_id, NOW, &permission, tenant_record())
            .unwrap()
            .into_outcome();
        harness
            .service
            .register_application(
                &administrator.session_id,
                NOW,
                &harness.permission_for_target(
                    "register-application",
                    REGISTRY_TENANT,
                    REGISTRY_APP,
                ),
                registration(RegistryRole::TenantApplicationAdministrator),
            )
            .unwrap()
            .into_outcome();

        for (to, at) in [
            (ApplicationLifecycleState::InReview, 3_000),
            (ApplicationLifecycleState::Active, 3_001),
        ] {
            let approvals = if to == ApplicationLifecycleState::Active {
                ratahq_tenancy::lifecycle::RecordedApprovals::new(vec![
                    ratahq_tenancy::domain::ApprovalReference::new("approver-a").unwrap(),
                    ratahq_tenancy::domain::ApprovalReference::new("approver-b").unwrap(),
                ])
                .unwrap()
            } else {
                ratahq_tenancy::lifecycle::RecordedApprovals::none()
            };
            harness
                .service
                .transition_application(
                    &administrator.session_id,
                    NOW,
                    &harness.permission_for_target(
                        "transition-application",
                        REGISTRY_TENANT,
                        REGISTRY_APP,
                    ),
                    ratahq_tenancy::registry::TransitionApplication {
                        application: TenantAppId::new(REGISTRY_APP).unwrap(),
                        to,
                        reason: TransitionReason::new("routine").unwrap(),
                        approvals,
                        actor_role: RegistryRole::TenantApplicationAdministrator,
                        now: TenancySeconds(at),
                        reactivation_credential: None,
                        reactivation_rotation_window: None,
                    },
                )
                .unwrap()
                .into_outcome();
        }

        let outcome = harness
            .service
            .resolve_application(
                &CredentialReference::new(REGISTRY_CREDENTIAL).unwrap(),
                Environment::Production,
                TenancySeconds(4_000),
            )
            .unwrap();
        match outcome {
            ratahq_tenancy::registry::ResolutionOutcome::Resolved(context) => {
                assert_eq!(context.owning_tenant().as_str(), REGISTRY_TENANT);
            }
            other => panic!("expected Resolved, got {other:?}"),
        }
    }

    // ---------------------------------------------------------------------------
    // Suspension ends the suspended application's session capacity — and only its.
    //
    // The registry contract refuses a suspended application "new sessions, commands,
    // queries". Tenancy revokes the credential epoch; the service's typed
    // `transition_application` completes the revocation by advancing the session
    // authority's application-family epoch. These journeys are that closure.
    // ---------------------------------------------------------------------------

    /// Register a tenant and an application in the tenancy registry and bring the application
    /// to Active, under a session supplied by the caller. The two approvals the machine
    /// demands on the review -> active edge are recorded here, so the caller does not have to
    /// know the machine that well.
    fn bring_to_active(
        harness: &mut Harness,
        session: &SessionId,
        application: &str,
        tenant: &str,
    ) {
        harness
            .service
            .register_tenant(
                session,
                NOW,
                &harness.permission_for_target("register-tenant", tenant, application),
                tenant_record_for(tenant),
            )
            .unwrap()
            .into_outcome();
        harness
            .service
            .register_application(
                session,
                NOW,
                &harness.permission_for_target("register-application", tenant, application),
                registration_for(
                    application,
                    tenant,
                    RegistryRole::TenantApplicationAdministrator,
                ),
            )
            .unwrap()
            .into_outcome();
        for (to, at) in [
            (ApplicationLifecycleState::InReview, 3_000),
            (ApplicationLifecycleState::Active, 3_001),
        ] {
            let approvals = if to == ApplicationLifecycleState::Active {
                ratahq_tenancy::lifecycle::RecordedApprovals::new(vec![
                    ratahq_tenancy::domain::ApprovalReference::new("approver-a").unwrap(),
                    ratahq_tenancy::domain::ApprovalReference::new("approver-b").unwrap(),
                ])
                .unwrap()
            } else {
                ratahq_tenancy::lifecycle::RecordedApprovals::none()
            };
            harness
                .service
                .transition_application(
                    session,
                    NOW,
                    &harness.permission_for_target("transition-application", tenant, application),
                    transition_for(application, to, at, approvals),
                )
                .unwrap()
                .into_outcome();
        }
    }

    /// An UNSPENT authentication fact about the fixture application, admitted at the same
    /// instant the sessions are issued. It records the epoch that was live when it was
    /// admitted; a suspension that advances the family epoch must stop it issuing.
    fn mint_unspent_fact(harness: &mut Harness, ceremony: &str) -> AuthenticationFact {
        let assertion = assertion(ceremony);
        let signature = adapter_signer().sign_assertion(&assertion);
        let verified = route().accept(&assertion, &signature, ISSUE_AT).unwrap();
        AuthenticationFact::from_verified_assertion(
            verified,
            &subject_binding(ADMINISTRATOR_SUBJECT),
            harness
                .service
                .session_administration(&harness.maintenance)
                .unwrap(),
            &profile_id(PROFILE),
        )
        .unwrap()
    }

    /// Suspension ends the suspended application's session capacity, and no other
    /// application's.
    ///
    /// Every forbidden act is performed and the resulting STATE asserted — never which error
    /// came back:
    ///
    /// (a) a command driven by an administrator session issued while the application was
    ///     active must install nothing after suspension — the refused enrolment leaves the
    ///     directory, the identity register and the registry exactly as they were;
    /// (b) an UNSPENT fact admitted before suspension must mint no session, and the refusal
    ///     must not spend it;
    /// (c) honest scope: a session of ANOTHER application still verifies throughout.
    #[test]
    fn probe_a_suspended_application_retains_no_session_capacity() {
        let mut harness = Harness::start();

        // A session to drive the lifecycle with, then the fixture application goes
        // Proposed -> InReview -> Active in the tenancy registry.
        let bootstrap = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-bootstrap", 0x71);
        bring_to_active(&mut harness, &bootstrap.session_id, APPLICATION, TENANT);

        // The session under test, issued WHILE the application is active, and an unspent fact
        // admitted at the same instant. Both come into being below the epoch the suspension
        // must advance.
        let unspent_fact = mint_unspent_fact(&mut harness, "ceremony-unspent");
        let presuspension = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-presuspension", 0x72);

        // Honest scope: a second application with its own route, an enrolment under its own
        // subject binding, and a live session — all while the fixture application is active.
        let other_application = ratahq_authn::ApplicationId::new(OTHER_APPLICATION).unwrap();
        harness
            .service
            .session_administration(&harness.maintenance)
            .unwrap()
            .register_route(route_for(&other_application));
        harness
            .service
            .enrol_principal(
                &bootstrap.session_id,
                NOW,
                &harness.permission_for("enrol-principal"),
                binding_handle_for(&other_application, CONTROLLER_SUBJECT),
                principal(CONTROLLER_ACTOR, IdentityActorRole::SubjectController),
            )
            .unwrap()
            .into_outcome();
        let other = harness.login_for(
            &other_application,
            CONTROLLER_SUBJECT,
            "ceremony-other",
            0x73,
        );

        // The state before suspension, to which the refused attempts below must add nothing.
        let directory_before = harness.service.directory().len();
        let sessions_before = harness
            .service
            .session_administration(&harness.maintenance)
            .unwrap()
            .store()
            .len();
        let identity_events_before = harness.service.identity().events().len();
        let tenant_count_before = harness.service.registry().tenant_count();

        // Suspension, through the typed command under test.
        harness
            .service
            .transition_application(
                &bootstrap.session_id,
                NOW,
                &harness.permission_for_target("transition-application", TENANT, APPLICATION),
                transition_for(
                    APPLICATION,
                    ApplicationLifecycleState::Suspended,
                    3_002,
                    ratahq_tenancy::lifecycle::RecordedApprovals::none(),
                ),
            )
            .unwrap()
            .into_outcome();
        assert_eq!(
            harness
                .service
                .registry()
                .application(&TenantAppId::new(APPLICATION).unwrap())
                .unwrap()
                .lifecycle_state(),
            ApplicationLifecycleState::Suspended,
            "the suspension itself must have landed"
        );

        // (a) The pre-suspension administrator session has lost its capacity: it no longer
        // verifies, and a command driven by it installs nothing — the directory, the identity
        // register and the registry all stay exactly as they were.
        assert!(
            harness
                .service
                .whoami(&presuspension.session_id, NOW)
                .is_err(),
            "a session issued while the application was active must not verify after suspension"
        );
        let attempt = harness.service.enrol_principal(
            &presuspension.session_id,
            NOW,
            &harness.permission_for("enrol-principal"),
            binding_handle(NEWCOMER_SUBJECT),
            principal(NEWCOMER_ACTOR, IdentityActorRole::TenantAdministrator),
        );
        assert!(
            attempt.is_err(),
            "the suspended application's session must admit no command"
        );
        assert!(
            harness
                .service
                .directory()
                .principal(&binding_handle(NEWCOMER_SUBJECT))
                .is_none(),
            "the refused enrolment must have installed nothing"
        );
        assert_eq!(
            harness.service.directory().len(),
            directory_before,
            "the refused command must have changed nothing in the directory"
        );
        assert_eq!(
            harness.service.identity().events().len(),
            identity_events_before,
            "the refused command must have journalled nothing in the identity register"
        );
        assert_eq!(
            harness.service.registry().tenant_count(),
            tenant_count_before,
            "the refused command must have changed nothing in the registry"
        );

        // (b) The unspent pre-suspension fact mints no session, and the refusal spends
        // nothing: the ledger still holds the fact unspent, and the store gained no record.
        let mint = harness.service.open_session(
            &unspent_fact,
            SessionId::from_csprng_bytes([0x74; 32]),
            ISSUE_AT,
        );
        assert!(
            mint.is_err(),
            "an unspent fact about a suspended application must not issue a session"
        );
        let authority = harness
            .service
            .session_administration(&harness.maintenance)
            .unwrap();
        assert_eq!(
            authority.store().len(),
            sessions_before,
            "the refused issue must have stored no session record"
        );
        assert!(
            !authority.consumption_ledger().is_spent(&unspent_fact),
            "the refused issue must not have spent the fact"
        );

        // (c) Honest scope: the other application's session still verifies and resolves its
        // enrolled principal. The suspension reached one family and no other.
        assert_eq!(
            harness.service.whoami(&other.session_id, NOW).unwrap(),
            principal(CONTROLLER_ACTOR, IdentityActorRole::SubjectController),
            "a session of another application must be untouched by this suspension"
        );

        // And the registry's own state is the suspension and nothing more.
        assert_eq!(
            harness
                .service
                .registry()
                .application(&TenantAppId::new(APPLICATION).unwrap())
                .unwrap()
                .lifecycle_state(),
            ApplicationLifecycleState::Suspended
        );
    }
}

// ---------------------------------------------------------------------------
// The decision and the effect must be about the same action.
// ---------------------------------------------------------------------------

/// The reported substitution: hold a permit for a harmless action, spend it on a privileged one.
///
/// Before the action binding, `action` was a label on an error message. A permit decided for
/// `administer` would admit, and the effect could be anything the caller wrote.
#[test]
fn a_permit_for_one_action_cannot_be_spent_on_another() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);

    // A permission for the blanket action, which policy genuinely permits.
    let harmless = harness.permission();

    let error = harness
        .service
        .register_identity_application(
            &administrator.session_id,
            NOW,
            &harmless,
            identity_application(),
            identity_tenant(TENANT),
        )
        .unwrap_err();

    assert!(
        matches!(
            error,
            ServiceError::ActionMismatch {
                action: "register-identity-application",
                ref presented
            } if presented == ACTION
        ),
        "a permit for {ACTION} must not authorize register-identity-application: {error:?}"
    );
    assert!(
        harness.service.identity().events().is_empty(),
        "the refused substitution must have reached no effect"
    );
}

/// The same substitution on the registry path, where the reported attack also let the caller
/// forge the role it passed on.
#[test]
fn a_registry_permit_for_one_action_cannot_be_spent_on_another() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
    let harmless = harness.permission();

    let error = harness
        .service
        .register_tenant(
            &administrator.session_id,
            NOW,
            &harmless,
            tenancy::tenant_record(),
        )
        .unwrap_err();

    assert!(
        matches!(
            error,
            ServiceError::ActionMismatch {
                action: "register-tenant",
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(harness.service.registry().tenant_count(), 0);
}

/// Splicing: every component signature verifies, but they were not sealed together.
///
/// The attack is a rollback — take the directory from a snapshot in which a principal was still
/// enrolled, and pair it with everything else from a later one in which they were withdrawn.
/// Component signatures cannot see the difference; the binding can.
#[test]
fn components_from_two_different_seals_cannot_be_spliced_into_one_restore() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
    harness.enrol_controller(&administrator.session_id);

    let first = harness.service.seal(EARLIER_REVISION).unwrap();

    // A later state, after withdrawing the controller.
    let permission = harness.permission_for("withdraw-principal");
    harness
        .service
        .withdraw_principal(
            &administrator.session_id,
            NOW,
            &permission,
            &binding_handle(CONTROLLER_SUBJECT),
        )
        .unwrap()
        .into_outcome();
    let second = harness.service.seal(LATER_REVISION).unwrap();

    // The composite: the older directory, everything else from the newer seal.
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

    let error = RataHqService::restore_sealed_with_records(
        config(DIRECTORY_SECRET),
        &spliced,
        LATER_REVISION,
        Vec::new(),
    )
    .unwrap_err();
    assert!(
        matches!(error, ServiceError::DirectorySignatureInvalid { .. }),
        "a spliced composite must not restore: {error:?}"
    );

    // Each component of the composite is individually authentic — that is the point.
    assert!(
        RataHqService::restore_sealed_with_records(
            config(DIRECTORY_SECRET),
            &first,
            EARLIER_REVISION,
            Vec::new()
        )
        .is_ok()
    );
    assert!(
        RataHqService::restore_sealed_with_records(
            config(DIRECTORY_SECRET),
            &second,
            LATER_REVISION,
            Vec::new()
        )
        .is_ok()
    );
}

/// A permit scoped to one tenant and application must not authorize a command against another.
///
/// The action string matched, which is what made this reachable before: `require_action` alone
/// cannot tell two targets apart when they share an action name.
#[test]
fn a_permit_for_one_target_cannot_be_spent_on_another() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);

    // Correctly scoped for the registry's own application, then spent on a tenant record that
    // names a different tenant entirely.
    let permission = harness.permission_for_target(
        "register-tenant",
        tenancy::REGISTRY_TENANT,
        tenancy::REGISTRY_APP,
    );

    let error = harness
        .service
        .register_tenant(
            &administrator.session_id,
            NOW,
            &permission,
            tenancy::tenant_record_for(TENANT),
        )
        .unwrap_err();

    assert!(
        matches!(
            error,
            ServiceError::TargetMismatch {
                action: "register-tenant",
                ..
            }
        ),
        "a permit for one tenant must not register another: {error:?}"
    );
    assert_eq!(harness.service.registry().tenant_count(), 0);
}

/// `require_target` itself, on a command that uses it.
///
/// The earlier target test only exercised `register_tenant`, which has its own bespoke check —
/// so deleting `require_target` left that test green. This one registers an application whose
/// record names a different application than the permit authorizes.
#[test]
fn a_permit_for_one_application_cannot_register_another() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);

    harness
        .service
        .register_tenant(
            &administrator.session_id,
            NOW,
            &harness.permission_for_target(
                "register-tenant",
                tenancy::REGISTRY_TENANT,
                tenancy::REGISTRY_APP,
            ),
            tenancy::tenant_record(),
        )
        .unwrap()
        .into_outcome();

    // Authorized for APPLICATION under TENANT; the record names the registry's own pair.
    let wrong_target = harness.permission_for_target("register-application", TENANT, APPLICATION);
    let error = harness
        .service
        .register_application(
            &administrator.session_id,
            NOW,
            &wrong_target,
            tenancy::registration(
                ratahq_tenancy::domain::RegistryRole::TenantApplicationAdministrator,
            ),
        )
        .unwrap_err();

    assert!(
        matches!(
            error,
            ServiceError::TargetMismatch {
                action: "register-application",
                ..
            }
        ),
        "a permit for one application must not register another: {error:?}"
    );
    assert!(
        harness
            .service
            .registry()
            .application(
                &ratahq_tenancy::domain::ApplicationId::new(tenancy::REGISTRY_APP).unwrap()
            )
            .is_none()
    );
}

/// A permit for the right application but the wrong tenant must not transition it.
///
/// Comparing the application alone let a permit for `tenant-a/app-x` transition an `app-x` the
/// registry owns under `tenant-b`.
#[test]
fn a_transition_permit_for_the_wrong_tenant_is_refused() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
    let scope = harness.permission_for_target(
        "register-tenant",
        tenancy::REGISTRY_TENANT,
        tenancy::REGISTRY_APP,
    );
    harness
        .service
        .register_tenant(
            &administrator.session_id,
            NOW,
            &scope,
            tenancy::tenant_record(),
        )
        .unwrap()
        .into_outcome();
    harness
        .service
        .register_application(
            &administrator.session_id,
            NOW,
            &harness.permission_for_target(
                "register-application",
                tenancy::REGISTRY_TENANT,
                tenancy::REGISTRY_APP,
            ),
            tenancy::registration(
                ratahq_tenancy::domain::RegistryRole::TenantApplicationAdministrator,
            ),
        )
        .unwrap()
        .into_outcome();

    // Right application, wrong tenant.
    let wrong_tenant =
        harness.permission_for_target("transition-application", TENANT, tenancy::REGISTRY_APP);
    let error = harness
        .service
        .transition_application(
            &administrator.session_id,
            NOW,
            &wrong_tenant,
            tenancy::review_transition(),
        )
        .unwrap_err();

    assert!(
        matches!(
            error,
            ServiceError::TargetMismatch {
                action: "transition-application",
                ..
            }
        ),
        "{error:?}"
    );
}

/// Enrolment is authorized against the configured control scope, not against any permit that
/// happens to name a tenant. Before this, these commands compared neither dimension.
#[test]
fn an_enrolment_permit_outside_the_control_scope_is_refused() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);

    let outside = harness.permission_for_target(
        "enrol-principal",
        tenancy::REGISTRY_TENANT,
        tenancy::REGISTRY_APP,
    );
    let error = harness
        .service
        .enrol_principal(
            &administrator.session_id,
            NOW,
            &outside,
            binding_handle(NEWCOMER_SUBJECT),
            principal(NEWCOMER_ACTOR, IdentityActorRole::SubjectController),
        )
        .unwrap_err();

    assert!(
        matches!(
            error,
            ServiceError::TargetMismatch {
                action: "enrol-principal",
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(
        harness.service.directory().len(),
        1,
        "only the genesis principal"
    );
}

// ---------------------------------------------------------------------------
// Guarantee probes.
//
// Each probe performs a forbidden act and then asserts the resulting state — never WHICH
// error came back. All probes here read domain state directly, except the restore probe:
// `restore_sealed` constructs a fresh service, so the forbidden state's absence IS "no
// service exists", and it asserts that absence through the call's outcome without ever
// reading the error's identity. `scripts/falsify_guards.py` reruns them with guards
// disabled: a probe that stays green under a mutation proves the mutated line does not
// carry the guarantee, whatever its error message claims. Error variants are proved by the
// ordinary tests above, not here.
// ---------------------------------------------------------------------------

#[test]
fn probe_a_permit_for_another_action_moves_nothing_in_the_identity_register() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
    let harmless = harness.permission();

    // The attack: spend a permit decided for the blanket action on a typed command. The
    // outcome is deliberately ignored; only the state afterwards matters.
    let _ = harness.service.register_identity_application(
        &administrator.session_id,
        NOW,
        &harmless,
        identity_application(),
        identity_tenant(TENANT),
    );

    assert!(
        harness.service.identity().events().is_empty(),
        "a permit for {ACTION} must not have reached the register-identity-application effect"
    );
}

#[test]
fn probe_a_permit_for_another_application_registers_nothing() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
    harness
        .service
        .register_tenant(
            &administrator.session_id,
            NOW,
            &harness.permission_for_target(
                "register-tenant",
                tenancy::REGISTRY_TENANT,
                tenancy::REGISTRY_APP,
            ),
            tenancy::tenant_record(),
        )
        .unwrap()
        .into_outcome();

    let wrong_target = harness.permission_for_target("register-application", TENANT, APPLICATION);
    let _ = harness.service.register_application(
        &administrator.session_id,
        NOW,
        &wrong_target,
        tenancy::registration(ratahq_tenancy::domain::RegistryRole::TenantApplicationAdministrator),
    );

    assert!(
        harness
            .service
            .registry()
            .application(
                &ratahq_tenancy::domain::ApplicationId::new(tenancy::REGISTRY_APP).unwrap()
            )
            .is_none(),
        "a permit for one application must not have registered another"
    );
}

#[test]
fn probe_a_tenant_permit_for_another_tenant_registers_nothing() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
    let permission = harness.permission_for_target(
        "register-tenant",
        tenancy::REGISTRY_TENANT,
        tenancy::REGISTRY_APP,
    );

    let _ = harness.service.register_tenant(
        &administrator.session_id,
        NOW,
        &permission,
        tenancy::tenant_record_for(TENANT),
    );

    assert_eq!(
        harness.service.registry().tenant_count(),
        0,
        "a permit scoped to one tenant must not have registered a record naming another"
    );
}

#[test]
fn probe_a_transition_permit_checks_the_registrys_own_tenant() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);

    // Divergence, seeded through the maintenance door: the registry owns the application under
    // a tenant the authorization registry has never heard of. The permit below is valid for the
    // pair AUTHORIZATION believes in, so only the registry-side comparison can refuse it.
    harness
        .service
        .registry_administration(&harness.maintenance)
        .unwrap()
        .register_tenant(
            tenancy::tenant_record_for("tenant-registry-two"),
            ratahq_tenancy::domain::RegistryRole::TenantApplicationAdministrator,
        )
        .unwrap();
    harness
        .service
        .registry_administration(&harness.maintenance)
        .unwrap()
        .register_application(tenancy::registration_under("tenant-registry-two"))
        .unwrap();

    let permit_for_authz_pair = harness.permission_for_target(
        "transition-application",
        tenancy::REGISTRY_TENANT,
        tenancy::REGISTRY_APP,
    );
    let _ = harness.service.transition_application(
        &administrator.session_id,
        NOW,
        &permit_for_authz_pair,
        tenancy::review_transition(),
    );

    assert_eq!(
        harness.service.registry().lifecycle_state(
            &ratahq_tenancy::domain::ApplicationId::new(tenancy::REGISTRY_APP).unwrap()
        ),
        Some(ratahq_tenancy::domain::ApplicationLifecycleState::Proposed),
        "a permit for a tenant that does not own the application must not have transitioned it"
    );
}

#[test]
fn probe_an_out_of_scope_enrolment_permit_enrols_nobody() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
    let outside = harness.permission_for_target(
        "enrol-principal",
        tenancy::REGISTRY_TENANT,
        tenancy::REGISTRY_APP,
    );

    let _ = harness.service.enrol_principal(
        &administrator.session_id,
        NOW,
        &outside,
        binding_handle(NEWCOMER_SUBJECT),
        principal(NEWCOMER_ACTOR, IdentityActorRole::SubjectController),
    );

    assert_eq!(
        harness.service.directory().len(),
        1,
        "only the genesis principal may be enrolled"
    );
}

/// Absence probe: `restore_sealed` constructs a fresh service, so the forbidden state's
/// absence IS "no service exists". The probe reads that absence from the call's outcome and
/// never reads which error refused.
#[test]
fn probe_a_spliced_composite_never_becomes_a_service() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
    harness.enrol_controller(&administrator.session_id);
    let first = harness.service.seal(EARLIER_REVISION).unwrap();

    let permission = harness.permission_for("withdraw-principal");
    harness
        .service
        .withdraw_principal(
            &administrator.session_id,
            NOW,
            &permission,
            &binding_handle(CONTROLLER_SUBJECT),
        )
        .unwrap()
        .into_outcome();
    let second = harness.service.seal(LATER_REVISION).unwrap();

    let spliced = SealedServiceState {
        identity: second.identity,
        sessions: second.sessions,
        decisions: second.decisions,
        registry: second.registry,
        client_authority: second.client_authority,
        directory: first.directory,
        binding_signature_hex: second.binding_signature_hex,
        revision: second.revision,
    };

    assert!(
        RataHqService::restore_sealed_with_records(
            config(DIRECTORY_SECRET),
            &spliced,
            LATER_REVISION,
            Vec::new()
        )
        .is_err(),
        "components from two different seals must not restore into one service"
    );
}

/// The branch's central guarantee: a caller cannot name its own role.
///
/// The service overwrites the role in the request with the one derived from the verified
/// session. This probe hands it a forged administrator role from a session that carries a
/// non-administrator one, then reads the registry: nothing must have been registered.
///
/// It exists because deleting the overwrite left the guard manifest entirely green — the
/// guarantee the whole service exists for had no entry.
#[test]
fn probe_a_forged_registry_role_registers_nothing() {
    let mut harness = Harness::start();
    let administrator = harness.login(ADMINISTRATOR_SUBJECT, "ceremony-admin", 11);
    harness
        .service
        .register_tenant(
            &administrator.session_id,
            NOW,
            &harness.permission_for_target(
                "register-tenant",
                tenancy::REGISTRY_TENANT,
                tenancy::REGISTRY_APP,
            ),
            tenancy::tenant_record(),
        )
        .unwrap()
        .into_outcome();

    // A constitutional policy authority maps to a registry role that may NOT administer.
    harness
        .service
        .enrol_principal(
            &administrator.session_id,
            NOW,
            &harness.permission_for("enrol-principal"),
            binding_handle(NEWCOMER_SUBJECT),
            principal(
                NEWCOMER_ACTOR,
                IdentityActorRole::ConstitutionalPolicyAuthority,
            ),
        )
        .unwrap()
        .into_outcome();
    let policy_authority = harness.login(NEWCOMER_SUBJECT, "ceremony-policy", 13);

    // The attack: claim the administrator role in the request. Outcome ignored.
    let _ = harness.service.register_application(
        &policy_authority.session_id,
        NOW,
        &harness.permission_for_target(
            "register-application",
            tenancy::REGISTRY_TENANT,
            tenancy::REGISTRY_APP,
        ),
        tenancy::registration(ratahq_tenancy::domain::RegistryRole::TenantApplicationAdministrator),
    );

    assert!(
        harness
            .service
            .registry()
            .application(
                &ratahq_tenancy::domain::ApplicationId::new(tenancy::REGISTRY_APP).unwrap()
            )
            .is_none(),
        "a forged role must register nothing"
    );
}
