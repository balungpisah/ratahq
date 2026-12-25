//! Service tests for the identity adjudication principal (Phase A of
//! `docs/plans/identity-adjudication-api.md`): the role comes from the authenticated
//! `identity-adjudication` scope, every write journals an identity event naming the
//! adjudicator client, writes are exactly-once, and management never implies the scope.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::{
    client_auth::{ClientAuthError, RegisteredWorkloadClient, WorkloadGrant},
    consumer::{
        ADJUDICATION_SCOPE, CanonicalizePersonCommand, ClientLifecycleAction,
        ClientLifecycleCommand, CloseResolutionCaseCommand, InitialAdjudicationAuthority,
        OpenResolutionCaseCommand,
    },
    persistence::PersistedService,
    test_fixtures::*,
};
use ratahq_identity::{DuplicateRiskDecision, IdentityEventKind};
use ratahq_store::InMemoryStore;

const ADJUDICATOR_CLIENT: &str = "client-adjudicator-write-path";
const ADJUDICATOR_KEY: &str = "adjudicator-write-path-key";
const ADJUDICATOR_SEED: u8 = 23;

fn adjudication_authority() -> InitialAdjudicationAuthority {
    InitialAdjudicationAuthority {
        registration: RegisteredWorkloadClient {
            client_id: ADJUDICATOR_CLIENT.to_owned(),
            token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
            key_id: ADJUDICATOR_KEY.to_owned(),
            verifying_key: signing_key(ADJUDICATOR_SEED).verifying_key().to_bytes(),
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: "workload-adjudicator-write-path".to_owned(),
            application_id: "application-management".to_owned(),
            tenant_id: "tenant-management".to_owned(),
            environment: "production".to_owned(),
            credential_reference: "credential-management-v1".to_owned(),
        },
        grant: WorkloadGrant {
            client_id: ADJUDICATOR_CLIENT.to_owned(),
            workload_id: "workload-adjudicator-write-path".to_owned(),
            application_id: "application-management".to_owned(),
            tenant_id: "tenant-management".to_owned(),
            environment: "production".to_owned(),
            audience: "ratahq-consumer-api".to_owned(),
            purpose: "identity-adjudication".to_owned(),
            scopes: vec![ADJUDICATION_SCOPE.to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            expires_at: 3_000,
        },
    }
}

async fn seeded<S: ratahq_store::Store>(store: S) -> PersistedService<S> {
    let mut service = PersistedService::start(config(), store).await.unwrap();
    service
        .genesis(
            plan(),
            ratahq_tenancy::domain::AttemptId::new(ATTEMPT).unwrap(),
            ratahq_tenancy::domain::UnixSeconds(NOW),
        )
        .await
        .unwrap();
    service
        .commit(|owner| owner.install_initial_management_authority(initial_management_authority()))
        .await
        .unwrap();
    service
        .commit(|owner| owner.reconcile_adjudication_authorities(vec![adjudication_authority()]))
        .await
        .unwrap();
    service
}

async fn token<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    client: &str,
    kid: &str,
    seed: u8,
    nonce: &str,
    entropy: u8,
) -> String {
    let jwt = assertion(client, kid, seed, nonce);
    service
        .exchange_client_assertion(
            crate::client_auth::ClientAssertionRequest {
                client_id: client,
                client_assertion_type: crate::client_auth::CLIENT_ASSERTION_TYPE,
                client_assertion: &jwt,
            },
            crate::client_auth::TokenEntropy::from_csprng([entropy; 32]).unwrap(),
            NOW,
        )
        .await
        .unwrap()
        .access_token
}

async fn provision_alice<S: ratahq_store::Store>(service: &mut PersistedService<S>) {
    service
        .commit(|owner| {
            owner.provision_identity_membership(IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: "tenant-management".to_owned(),
                subject: "alice".to_owned(),
                participation_epoch: "epoch-alice".to_owned(),
                account_user: "user-alice".to_owned(),
            })
        })
        .await
        .unwrap();
}

/// A provisional person exists only through a ceremony the service never finishes on its own,
/// so this fixture drives the register directly with service-held grants.
async fn provisional_carol(service: &mut PersistedService<InMemoryStore>) {
    service
        .commit(|owner| {
            use ratahq_identity::domain::{
                AccountNamespace, ActorRef, ApplicationAccountRef, ApplicationId,
                ApplicationUserId, NamespaceVersion, ParticipationEpochId, TenantId,
            };
            let actor = ActorRef::new("test-provisioning").unwrap();
            let admin = owner
                .bootstrap
                .grant(IdentityActorRole::TenantAdministrator, actor.clone())?;
            // Provisioning creates the provisional person; it never acts as the subject.
            let controller = owner
                .bootstrap
                .grant(IdentityActorRole::IdentityProvisioner, actor)?;
            let application = ApplicationId::new(CONSUMER_APPLICATION).unwrap();
            let identity = owner.touch_identity();
            identity.register_application(
                &admin,
                application.clone(),
                TenantId::new("tenant-management").unwrap(),
            )?;
            let authenticated = identity.authenticate_account_login(
                &controller,
                ApplicationAccountRef::new(
                    application.clone(),
                    AccountNamespace::new("local").unwrap(),
                    ApplicationUserId::new("user-carol").unwrap(),
                    NamespaceVersion::new("v1").unwrap(),
                ),
                &application,
                ratahq_identity::ProofClass::ApplicationCredential,
            )?;
            identity.create_or_bind(
                &controller,
                ratahq_identity::CreateOrBindRequest {
                    authenticated,
                    application,
                    route: ratahq_identity::CreationRoute::DirectSignup,
                    branch: ratahq_identity::CeremonyBranch::CreateProvisionalPerson {
                        subject: SubjectId::new("carol").unwrap(),
                        participation_epoch: ParticipationEpochId::new("epoch-carol").unwrap(),
                    },
                },
            )?;
            Ok(())
        })
        .await
        .unwrap();
}

fn open_command(key: &str, case: &str) -> OpenResolutionCaseCommand {
    OpenResolutionCaseCommand {
        idempotency_key: format!("adjudication_{key:_<22}"),
        created_at_unix_seconds: NOW,
        subject: "alice".to_owned(),
        case: case.to_owned(),
        decision: DuplicateRiskDecision::Contested,
        reason_class: "continuity-contested".to_owned(),
        operator_principal: String::new(),
    }
}

fn close_command(key: &str, case: &str) -> CloseResolutionCaseCommand {
    CloseResolutionCaseCommand {
        idempotency_key: format!("adjudication_{key:_<22}"),
        created_at_unix_seconds: NOW,
        subject: "alice".to_owned(),
        case: case.to_owned(),
        reason_class: "contest-dismissed".to_owned(),
        operator_principal: String::new(),
    }
}

fn refusal_code(error: ServiceError) -> &'static str {
    match error {
        ServiceError::ConsumerRefused { code, .. } => code,
        other => panic!("expected a typed refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn the_adjudication_scope_grants_the_adjudicator_role_and_each_case_write_is_journalled() {
    let mut service = seeded(InMemoryStore::new()).await;
    provision_alice(&mut service).await;
    let adjudicator = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        ADJUDICATOR_KEY,
        ADJUDICATOR_SEED,
        "adjudicator-jti-1",
        41,
    )
    .await;
    let events_before = service.service().identity().events().len();

    let opened = service
        .open_identity_resolution_case(&adjudicator, open_command("open-1", "case-1"), NOW)
        .await
        .unwrap();
    let outcome = &opened.result.0;
    assert_eq!(outcome.subject, "alice");
    assert_eq!(outcome.case.as_deref(), Some("case-1"));
    assert_eq!(outcome.resolution, "contested");
    assert_eq!(outcome.open_case.as_deref(), Some("case-1"));
    assert_eq!(outcome.adjudicator_client_id, ADJUDICATOR_CLIENT);
    assert_eq!(outcome.operator_principal, OPERATOR);
    assert_eq!(outcome.reason_class, "continuity-contested");

    // Exactly one identity event, minted under the identity-adjudicator role and naming the
    // adjudicator client as the accountable actor. The role was never on the wire.
    let events = service.service().identity().events();
    assert_eq!(events.len(), events_before + 1);
    let event = events.last().unwrap();
    assert!(matches!(
        &event.kind,
        IdentityEventKind::ResolutionCaseOpened { case, state }
            if case.as_str() == "case-1" && state == "contested"
    ));
    assert_eq!(event.actor.role, IdentityActorRole::IdentityAdjudicator);
    assert_eq!(event.actor.actor_ref.as_str(), ADJUDICATOR_CLIENT);
    // The journal records the caller's reason, not a fixed register string.
    assert_eq!(event.reason_class, "continuity-contested");

    let state = service
        .read_authority()
        .identity_person_state(&adjudicator, "alice", NOW)
        .unwrap();
    assert_eq!(state.disposition, "canonical");
    assert_eq!(state.control, "controlled");
    assert_eq!(state.uncertainty.as_deref(), Some("contested"));
    assert_eq!(state.open_case.as_deref(), Some("case-1"));

    // A second case while one is open is refused with its registered code.
    assert_eq!(
        refusal_code(
            service
                .open_identity_resolution_case(&adjudicator, open_command("open-2", "case-2"), NOW)
                .await
                .unwrap_err()
        ),
        "identity-case-already-open"
    );
    // Closing a case that is not the open one is refused; closing the open one settles.
    assert_eq!(
        refusal_code(
            service
                .close_identity_resolution_case(
                    &adjudicator,
                    close_command("close-0", "case-2"),
                    NOW
                )
                .await
                .unwrap_err()
        ),
        "identity-case-absent"
    );
    let closed = service
        .close_identity_resolution_case(&adjudicator, close_command("close-1", "case-1"), NOW)
        .await
        .unwrap();
    assert_eq!(closed.result.0.resolution, "settled");
    assert_eq!(closed.result.0.open_case, None);
    let event = service.service().identity().events().last().unwrap();
    assert!(matches!(
        &event.kind,
        IdentityEventKind::ResolutionCaseClosed { case, state }
            if case.as_str() == "case-1" && state == "contested"
    ));
    assert_eq!(event.actor.actor_ref.as_str(), ADJUDICATOR_CLIENT);
    assert_eq!(event.reason_class, "contest-dismissed");
    assert_eq!(
        service
            .read_authority()
            .identity_person_state(&adjudicator, "alice", NOW)
            .unwrap()
            .uncertainty,
        None
    );

    // An unknown person is a typed 404 code, for reads and writes alike.
    assert_eq!(
        refusal_code(
            service
                .read_authority()
                .identity_person_state(&adjudicator, "nobody", NOW)
                .unwrap_err()
        ),
        "identity-subject-unknown"
    );

    // Each committed write is a business-history entry carrying the caller's reason and the
    // adjudicator client. Tenant management reads that history, so the canonical subject is
    // never in it: no field of any adjudication event names "alice".
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "manager-jti-1",
        42,
    )
    .await;
    let page = service
        .read_authority_handle()
        .management_business_history(&manager, crate::BusinessHistoryRequest::default(), NOW)
        .await
        .unwrap();
    let adjudications: Vec<_> = page
        .events
        .iter()
        .filter(|event| event.actor_client_id == ADJUDICATOR_CLIENT)
        .collect();
    let summary = |kind| {
        adjudications
            .iter()
            .find(|event| event.kind == kind)
            .map(|event| {
                (
                    event.summary.reason_class.clone(),
                    event.summary.adjudicator_client_id.clone(),
                    event.target.secondary_id.clone(),
                )
            })
            .expect("adjudication history event")
    };
    assert_eq!(
        summary(ratahq_store::BusinessEventKind::IdentityCaseOpened),
        (
            Some("continuity-contested".to_owned()),
            Some(ADJUDICATOR_CLIENT.to_owned()),
            Some("case-1".to_owned())
        )
    );
    assert_eq!(
        summary(ratahq_store::BusinessEventKind::IdentityCaseClosed),
        (
            Some("contest-dismissed".to_owned()),
            Some(ADJUDICATOR_CLIENT.to_owned()),
            Some("case-1".to_owned())
        )
    );
    for event in &adjudications {
        let encoded = serde_json::to_string(event).unwrap();
        assert!(!encoded.contains("alice"), "{encoded}");
    }
}

#[tokio::test]
async fn adjudication_writes_replay_exactly_and_refuse_a_changed_meaning() {
    let mut service = seeded(InMemoryStore::new()).await;
    provision_alice(&mut service).await;
    let adjudicator = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        ADJUDICATOR_KEY,
        ADJUDICATOR_SEED,
        "adjudicator-jti-2",
        43,
    )
    .await;
    let first = service
        .open_identity_resolution_case(&adjudicator, open_command("replay", "case-r"), NOW)
        .await
        .unwrap();
    let events = service.service().identity().events().len();
    let replay = service
        .open_identity_resolution_case(&adjudicator, open_command("replay", "case-r"), NOW)
        .await
        .unwrap();
    assert_eq!(replay.result_bytes, first.result_bytes);
    assert_eq!(service.service().identity().events().len(), events);

    let mut changed = open_command("replay", "case-r");
    changed.decision = DuplicateRiskDecision::SuspectedDuplicate;
    assert_eq!(
        refusal_code(
            service
                .open_identity_resolution_case(&adjudicator, changed, NOW)
                .await
                .unwrap_err()
        ),
        "idempotency-conflict"
    );
}

#[tokio::test]
async fn canonicalize_adjudicates_only_a_provisional_person() {
    let mut service = seeded(InMemoryStore::new()).await;
    provisional_carol(&mut service).await;
    let adjudicator = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        ADJUDICATOR_KEY,
        ADJUDICATOR_SEED,
        "adjudicator-jti-3",
        44,
    )
    .await;
    let before = service
        .read_authority()
        .identity_person_state(&adjudicator, "carol", NOW)
        .unwrap();
    assert_eq!(before.disposition, "provisional");
    assert_eq!(before.uncertainty.as_deref(), Some("provisional"));

    let command = |key: &str| CanonicalizePersonCommand {
        idempotency_key: format!("adjudication_{key:_<22}"),
        created_at_unix_seconds: NOW,
        subject: "carol".to_owned(),
        reason_class: "duplicate-review-complete".to_owned(),
        operator_principal: String::new(),
    };
    let canonical = service
        .canonicalize_identity_person(&adjudicator, command("canonical-1"), NOW)
        .await
        .unwrap();
    assert_eq!(canonical.result.0.disposition, "canonical");
    assert_eq!(canonical.result.0.case, None);
    let event = service.service().identity().events().last().unwrap();
    assert!(matches!(
        &event.kind,
        IdentityEventKind::PersonDispositionChanged { before, after }
            if before == "provisional" && after == "canonical"
    ));
    assert_eq!(event.actor.role, IdentityActorRole::IdentityAdjudicator);
    assert_eq!(event.actor.actor_ref.as_str(), ADJUDICATOR_CLIENT);
    assert_eq!(event.reason_class, "duplicate-review-complete");

    // A canonical person cannot be canonicalized again.
    assert_eq!(
        refusal_code(
            service
                .canonicalize_identity_person(&adjudicator, command("canonical-2"), NOW)
                .await
                .unwrap_err()
        ),
        "identity-transition-refused"
    );
}

#[tokio::test]
async fn management_scope_never_implies_identity_adjudication() {
    let mut service = seeded(InMemoryStore::new()).await;
    provision_alice(&mut service).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "manager-jti-2",
        45,
    )
    .await;
    assert!(matches!(
        service
            .open_identity_resolution_case(&manager, open_command("manager-open", "case-m"), NOW)
            .await
            .unwrap_err(),
        ServiceError::ClientAuth(ClientAuthError::InsufficientScope)
    ));
    assert!(matches!(
        service
            .read_authority()
            .identity_person_state(&manager, "alice", NOW)
            .unwrap_err(),
        ServiceError::ClientAuth(ClientAuthError::InsufficientScope)
    ));

    // The manager cannot retarget the adjudicator's key or authority either.
    let rotate = ClientLifecycleCommand {
        idempotency_key: "adjudication_rotate_adjudicator".to_owned(),
        created_at_unix_seconds: NOW,
        client_id: ADJUDICATOR_CLIENT.to_owned(),
        expected_client_epoch: 1,
        expected_key_epoch: 1,
        expected_grant_epoch: 1,
        action: ClientLifecycleAction::RotateKey {
            key_id: "stolen-key".to_owned(),
            verifying_key: signing_key(MANAGEMENT_SEED).verifying_key().to_bytes(),
        },
    };
    assert_eq!(
        refusal_code(
            service
                .manage_client_lifecycle(&manager, rotate, NOW)
                .await
                .unwrap_err()
        ),
        "identity-authority-insufficient"
    );
}

#[tokio::test]
async fn startup_refuses_any_grant_but_the_adjudicators_to_carry_the_scope() {
    // A management grant that also carries identity adjudication is refused at startup.
    let mut service = PersistedService::start(config(), InMemoryStore::new())
        .await
        .unwrap();
    service
        .genesis(
            plan(),
            ratahq_tenancy::domain::AttemptId::new(ATTEMPT).unwrap(),
            ratahq_tenancy::domain::UnixSeconds(NOW),
        )
        .await
        .unwrap();
    let mut widened = initial_management_authority();
    widened.grant.scopes.push(ADJUDICATION_SCOPE.to_owned());
    assert_eq!(
        refusal_code(
            service
                .commit(|owner| owner.install_initial_management_authority(widened))
                .await
                .unwrap_err()
        ),
        "identity-authority-insufficient"
    );
    // So is an onboarding package that carries it.
    let mut package = initial_management_authority();
    package.approved_packages[0]
        .grant
        .scopes
        .push(ADJUDICATION_SCOPE.to_owned());
    assert_eq!(
        refusal_code(
            service
                .commit(|owner| owner.install_initial_management_authority(package))
                .await
                .unwrap_err()
        ),
        "identity-authority-insufficient"
    );
    service
        .commit(|owner| owner.install_initial_management_authority(initial_management_authority()))
        .await
        .unwrap();
    // An adjudicator grant that carries anything beyond the adjudication scope is refused.
    let mut broad = adjudication_authority();
    broad.grant.scopes.push("management-onboard".to_owned());
    assert_eq!(
        refusal_code(
            service
                .commit(|owner| owner.reconcile_adjudication_authorities(vec![broad]))
                .await
                .unwrap_err()
        ),
        "identity-authority-insufficient"
    );
    // The adjudicator cannot reuse the management client's identifier.
    let mut collide = adjudication_authority();
    collide.registration.client_id = MANAGEMENT_CLIENT.to_owned();
    collide.grant.client_id = MANAGEMENT_CLIENT.to_owned();
    assert!(
        service
            .commit(|owner| owner.reconcile_adjudication_authorities(vec![collide]))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn an_installed_adjudicator_survives_restart_and_reinstalls_idempotently() {
    let store = InMemoryStore::new();
    let mut service = seeded(store.clone()).await;
    provision_alice(&mut service).await;
    let adjudicator = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        ADJUDICATOR_KEY,
        ADJUDICATOR_SEED,
        "adjudicator-jti-4",
        46,
    )
    .await;
    service
        .open_identity_resolution_case(&adjudicator, open_command("restart", "case-s"), NOW)
        .await
        .unwrap();
    drop(service);

    // Restore validates the sealed adjudicator set; the same startup authority reinstalls as
    // a no-op, and the recorded case is still open.
    let mut restarted = seeded(store).await;
    let adjudicator = token(
        &mut restarted,
        ADJUDICATOR_CLIENT,
        ADJUDICATOR_KEY,
        ADJUDICATOR_SEED,
        "adjudicator-jti-5",
        47,
    )
    .await;
    assert_eq!(
        restarted
            .read_authority()
            .identity_person_state(&adjudicator, "alice", NOW)
            .unwrap()
            .open_case
            .as_deref(),
        Some("case-s")
    );
    // A different adjudicator authority for the installed client refuses.
    let mut substituted = adjudication_authority();
    substituted.registration.key_id = "substituted-key".to_owned();
    assert!(
        restarted
            .commit(|owner| owner.reconcile_adjudication_authorities(vec![substituted]))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn restore_refuses_an_adjudication_scope_outside_the_installed_adjudicator_set() {
    use crate::client_auth::{ClientAuthAuthority, ClientAuthState};

    let service = seeded(InMemoryStore::new()).await;
    let sealed =
        serde_json::to_value(service.service().core.client_authority().snapshot()).unwrap();
    let restore = |value: &serde_json::Value| {
        ClientAuthAuthority::restore(
            serde_json::from_value::<ClientAuthState>(value.clone()).unwrap(),
        )
    };
    assert_eq!(
        sealed["adjudication_clients"],
        serde_json::json!([ADJUDICATOR_CLIENT])
    );
    assert!(restore(&sealed).is_ok());

    // Dropping the adjudicator from its set leaves an unexplained second unapproved client.
    let mut forgotten = sealed.clone();
    forgotten["adjudication_clients"] = serde_json::json!([]);
    assert!(restore(&forgotten).is_err());

    // The management grant can never carry the adjudication scope.
    let mut widened = sealed.clone();
    widened["grants"][MANAGEMENT_CLIENT]["scopes"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!(ADJUDICATION_SCOPE));
    assert!(restore(&widened).is_err());

    // Nor can the management client be relabelled as an adjudicator.
    let mut relabelled = sealed.clone();
    relabelled["adjudication_clients"] = serde_json::json!([ADJUDICATOR_CLIENT, MANAGEMENT_CLIENT]);
    assert!(restore(&relabelled).is_err());

    // A state without an adjudicator seals without the field, keeping earlier bytes exact.
    let mut plain = PersistedService::start(config(), InMemoryStore::new())
        .await
        .unwrap();
    plain
        .genesis(
            plan(),
            ratahq_tenancy::domain::AttemptId::new(ATTEMPT).unwrap(),
            ratahq_tenancy::domain::UnixSeconds(NOW),
        )
        .await
        .unwrap();
    plain
        .commit(|owner| owner.install_initial_management_authority(initial_management_authority()))
        .await
        .unwrap();
    let plain = serde_json::to_value(plain.service().core.client_authority().snapshot()).unwrap();
    assert!(plain.get("adjudication_clients").is_none());
}

/// A return of the account may not be approved by whoever ended one of its memberships, so the
/// register has to know who that was.
#[tokio::test]
async fn a_membership_transition_is_recorded_under_whoever_decided_it() {
    use ratahq_identity::MembershipTransition;

    let mut service = seeded(InMemoryStore::new()).await;
    provision_alice(&mut service).await;
    let membership = service
        .service()
        .identity()
        .pair_reserving_membership(
            &SubjectId::new("alice").unwrap(),
            &ratahq_identity::ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
        )
        .unwrap()
        .membership_id
        .to_string();
    for unknown in [CONSUMER_CLIENT, "identity-provisioning", ""] {
        assert_eq!(
            refusal_code(
                service
                    .commit(|owner| owner.transition_identity_membership(
                        unknown,
                        &membership,
                        MembershipTransition::Supersede,
                        "disputed",
                    ))
                    .await
                    .unwrap_err()
            ),
            "identity-authority-insufficient"
        );
    }
    for (actor, transition) in [
        (MANAGEMENT_CLIENT, MembershipTransition::Suspend),
        (ADJUDICATOR_CLIENT, MembershipTransition::Supersede),
        (MANAGEMENT_CLIENT, MembershipTransition::Tombstone),
    ] {
        service
            .commit(|owner| {
                owner.transition_identity_membership(actor, &membership, transition, "disputed")
            })
            .await
            .unwrap();
        let events = service.service().identity().events();
        let last = events.iter().next_back().unwrap();
        assert_eq!(last.actor.actor_ref.as_str(), actor);
    }
}

async fn try_token(
    service: &mut PersistedService<InMemoryStore>,
    client: &str,
    kid: &str,
    seed: u8,
    nonce: &str,
    entropy: u8,
) -> Result<String, ServiceError> {
    let jwt = assertion(client, kid, seed, nonce);
    service
        .exchange_client_assertion(
            crate::client_auth::ClientAssertionRequest {
                client_id: client,
                client_assertion_type: crate::client_auth::CLIENT_ASSERTION_TYPE,
                client_assertion: &jwt,
            },
            crate::client_auth::TokenEntropy::from_csprng([entropy; 32]).unwrap(),
            NOW,
        )
        .await
        .map(|outcome| outcome.access_token)
}

/// The configured adjudicator with a new key at `key_epoch`.
fn rotated_authority(key_id: &str, seed: u8, key_epoch: u64) -> InitialAdjudicationAuthority {
    let mut authority = adjudication_authority();
    authority.registration.key_id = key_id.to_owned();
    authority.registration.verifying_key = signing_key(seed).verifying_key().to_bytes();
    authority.registration.key_epoch = key_epoch;
    authority
}

#[tokio::test]
async fn a_startup_without_the_adjudicator_disables_it_and_only_a_rotation_re_enables_it() {
    let mut service = seeded(InMemoryStore::new()).await;
    provision_alice(&mut service).await;
    let old = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        ADJUDICATOR_KEY,
        ADJUDICATOR_SEED,
        "lifecycle-jti-1",
        51,
    )
    .await;
    service
        .commit(|owner| owner.reconcile_adjudication_authorities(Vec::new()))
        .await
        .unwrap();
    // A disabled adjudicator's existing token and scope stop working, and it gets no new one.
    assert!(matches!(
        service
            .read_authority()
            .identity_person_state(&old, "alice", NOW)
            .unwrap_err(),
        ServiceError::ClientAuth(_)
    ));
    assert!(
        try_token(
            &mut service,
            ADJUDICATOR_CLIENT,
            ADJUDICATOR_KEY,
            ADJUDICATOR_SEED,
            "lifecycle-jti-2",
            52,
        )
        .await
        .is_err()
    );
    // Disabling is idempotent.
    service
        .commit(|owner| owner.reconcile_adjudication_authorities(Vec::new()))
        .await
        .unwrap();
    // Re-adding the same, possibly compromised, key does not re-enable it.
    assert!(
        service
            .commit(|owner| owner.reconcile_adjudication_authorities(vec![adjudication_authority()]))
            .await
            .is_err()
    );
    // A rotation (new key, higher key epoch) re-enables it under the new key only.
    service
        .commit(|owner| {
            owner.reconcile_adjudication_authorities(vec![rotated_authority(
                "adjudicator-key-2",
                24,
                2,
            )])
        })
        .await
        .unwrap();
    let fresh = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        "adjudicator-key-2",
        24,
        "lifecycle-jti-3",
        53,
    )
    .await;
    assert_eq!(
        service
            .read_authority()
            .identity_person_state(&fresh, "alice", NOW)
            .unwrap()
            .subject,
        "alice"
    );
}

#[tokio::test]
async fn a_rotation_refuses_the_old_key_and_its_tokens() {
    let mut service = seeded(InMemoryStore::new()).await;
    provision_alice(&mut service).await;
    let old = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        ADJUDICATOR_KEY,
        ADJUDICATOR_SEED,
        "rotate-jti-1",
        54,
    )
    .await;
    let mut rotated = rotated_authority("adjudicator-key-2", 24, 2);
    rotated.grant.expires_at = 2_900;
    service
        .commit(|owner| owner.reconcile_adjudication_authorities(vec![rotated.clone()]))
        .await
        .unwrap();
    assert!(
        service
            .read_authority()
            .identity_person_state(&old, "alice", NOW)
            .is_err()
    );
    assert!(
        try_token(
            &mut service,
            ADJUDICATOR_CLIENT,
            ADJUDICATOR_KEY,
            ADJUDICATOR_SEED,
            "rotate-jti-2",
            55,
        )
        .await
        .is_err()
    );
    let fresh = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        "adjudicator-key-2",
        24,
        "rotate-jti-3",
        56,
    )
    .await;
    assert!(
        service
            .read_authority()
            .identity_person_state(&fresh, "alice", NOW)
            .is_ok()
    );
    assert_eq!(
        service
            .service()
            .core
            .client_authority()
            .grant(ADJUDICATOR_CLIENT)
            .unwrap()
            .expires_at,
        2_900
    );
    // The rotated configuration is now the idempotent one.
    service
        .commit(|owner| owner.reconcile_adjudication_authorities(vec![rotated]))
        .await
        .unwrap();
}

#[tokio::test]
async fn an_adjudicator_key_downgrade_or_reuse_refuses_startup() {
    let mut service = seeded(InMemoryStore::new()).await;
    service
        .commit(|owner| {
            owner.reconcile_adjudication_authorities(vec![rotated_authority(
                "adjudicator-key-3",
                25,
                3,
            )])
        })
        .await
        .unwrap();
    for (label, refused) in [
        ("lower epoch", rotated_authority("adjudicator-key-4", 26, 2)),
        ("equal epoch", rotated_authority("adjudicator-key-4", 26, 3)),
        (
            "same key, higher epoch",
            rotated_authority("adjudicator-key-3", 25, 4),
        ),
        (
            "the management key",
            rotated_authority("adjudicator-key-5", MANAGEMENT_SEED, 5),
        ),
    ] {
        assert!(
            service
                .commit(|owner| owner.reconcile_adjudication_authorities(vec![refused]))
                .await
                .is_err(),
            "{label}"
        );
    }
    // A first install with the management client's key is refused as well. (Keys of
    // not-yet-onboarded packages are refused by the runtime loader, which sees the packages.)
    let mut fresh = seeded_without_adjudicator().await;
    let mut reused = adjudication_authority();
    reused.registration.verifying_key = signing_key(MANAGEMENT_SEED).verifying_key().to_bytes();
    assert!(
        fresh
            .commit(|owner| owner.reconcile_adjudication_authorities(vec![reused]))
            .await
            .is_err()
    );
    // And the adjudicator client id must be in the reserved namespace.
    let mut unreserved = adjudication_authority();
    unreserved.registration.client_id = "client-plain-write-path".to_owned();
    unreserved.grant.client_id = "client-plain-write-path".to_owned();
    assert!(
        fresh
            .commit(|owner| owner.reconcile_adjudication_authorities(vec![unreserved]))
            .await
            .is_err()
    );
}

async fn seeded_without_adjudicator() -> PersistedService<InMemoryStore> {
    let mut service = PersistedService::start(config(), InMemoryStore::new())
        .await
        .unwrap();
    service
        .genesis(
            plan(),
            ratahq_tenancy::domain::AttemptId::new(ATTEMPT).unwrap(),
            ratahq_tenancy::domain::UnixSeconds(NOW),
        )
        .await
        .unwrap();
    service
        .commit(|owner| owner.install_initial_management_authority(initial_management_authority()))
        .await
        .unwrap();
    service
}

/// Defence in depth behind the startup checks: the shared registration tail (onboarding and
/// registration approval) refuses an adjudication-scope grant and the reserved client-id
/// namespace even when reached directly.
#[tokio::test]
async fn the_shared_registration_tail_refuses_adjudication_authority_when_reached_directly() {
    let agreed_before = crate::authority_rows::oracle::agreed_refusals();
    let mut service = seeded_without_adjudicator().await;
    let registration = |client_id: &str| RegisteredWorkloadClient {
        client_id: client_id.to_owned(),
        token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
        key_id: "direct-key".to_owned(),
        verifying_key: signing_key(27).verifying_key().to_bytes(),
        enabled: true,
        client_epoch: 1,
        key_epoch: 1,
        workload_id: "workload-direct".to_owned(),
        application_id: "application-direct".to_owned(),
        tenant_id: "tenant-management".to_owned(),
        environment: "production".to_owned(),
        credential_reference: "credential-direct".to_owned(),
    };
    let grant = |client_id: &str, scope: &str| WorkloadGrant {
        client_id: client_id.to_owned(),
        workload_id: "workload-direct".to_owned(),
        application_id: "application-direct".to_owned(),
        tenant_id: "tenant-management".to_owned(),
        environment: "production".to_owned(),
        audience: "ratahq-consumer-api".to_owned(),
        purpose: "trust-computation".to_owned(),
        scopes: vec![scope.to_owned()],
        mandate_epoch: 1,
        grant_epoch: 1,
        policy_root_epoch: 1,
        expires_at: 3_000,
    };
    let scoped = service
        .commit(|owner| {
            owner
                .client_authority_mut()
                .register(
                    registration("client-direct"),
                    grant("client-direct", ADJUDICATION_SCOPE),
                )
                .map_err(ServiceError::from)
        })
        .await;
    assert!(
        matches!(
            scoped,
            Err(ServiceError::ClientAuth(ClientAuthError::InvalidGrant))
        ),
        "{scoped:?}"
    );
    let squatted = service
        .commit(|owner| {
            owner
                .client_authority_mut()
                .register(
                    registration("client-local-adjudicator"),
                    grant("client-local-adjudicator", "trust-submit"),
                )
                .map_err(ServiceError::from)
        })
        .await;
    assert!(
        matches!(
            squatted,
            Err(ServiceError::ClientAuth(
                ClientAuthError::InvalidRegistration
            ))
        ),
        "{squatted:?}"
    );
    // The same registration under an ordinary id and scope is accepted, so the refusals above
    // are the guards and not an unrelated precondition.
    service
        .commit(|owner| {
            owner
                .client_authority_mut()
                .register(
                    registration("client-direct"),
                    grant("client-direct", "trust-submit"),
                )
                .map_err(ServiceError::from)
        })
        .await
        .unwrap();
    assert!(crate::authority_rows::oracle::agreed_refusals() > agreed_before);
}

/// Defence in depth behind scope authorization: minting the adjudicator role re-checks that the
/// workload is an installed adjudicator, even for a workload that claims the scope.
#[tokio::test]
async fn the_adjudicator_role_is_minted_only_for_an_installed_adjudicator() {
    let mut service = seeded(InMemoryStore::new()).await;
    let workload = |client_id: &str, scope: &str| crate::client_auth::AuthorizedWorkload {
        client_id: client_id.to_owned(),
        workload_id: "workload-management-write-path".to_owned(),
        application_id: "application-management".to_owned(),
        tenant_id: "tenant-management".to_owned(),
        environment: "production".to_owned(),
        audience: "ratahq-consumer-api".to_owned(),
        purpose: "identity-adjudication".to_owned(),
        scope: scope.to_owned(),
    };
    for forged in [
        workload(MANAGEMENT_CLIENT, ADJUDICATION_SCOPE),
        workload(ADJUDICATOR_CLIENT, "management-onboard"),
    ] {
        let refused = service
            .commit(|owner| owner.identity_adjudication(&forged).map(|_| ()))
            .await;
        assert!(
            matches!(
                refused,
                Err(ServiceError::ConsumerRefused {
                    code: "identity-authority-insufficient",
                    ..
                })
            ),
            "{refused:?}"
        );
    }
    service
        .commit(|owner| {
            owner
                .identity_adjudication(&workload(ADJUDICATOR_CLIENT, ADJUDICATION_SCOPE))
                .map(|_| ())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn a_revoked_adjudicator_stays_revoked_across_restart_without_a_new_revision() {
    let store = InMemoryStore::new();
    let mut service = seeded(store.clone()).await;
    provision_alice(&mut service).await;
    let old = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        ADJUDICATOR_KEY,
        ADJUDICATOR_SEED,
        "revoke-restart-jti-1",
        61,
    )
    .await;
    // Revoke: the startup decision says a reconcile is needed, and it seals a disabled client.
    assert!(service.service().adjudication_reconcile_needed_for(&[]));
    service
        .commit(|owner| owner.reconcile_adjudication_authorities(Vec::new()))
        .await
        .unwrap();
    assert!(!service.service().adjudication_reconcile_needed_for(&[]));
    let sealed_revision = service.revision();
    drop(service);

    // Restart from the same store exactly as `main` does: genesis, management, then the
    // adjudicator decision with no adjudicator configured.
    let mut restarted = PersistedService::start(config(), store).await.unwrap();
    restarted
        .genesis(
            plan(),
            ratahq_tenancy::domain::AttemptId::new(ATTEMPT).unwrap(),
            ratahq_tenancy::domain::UnixSeconds(NOW),
        )
        .await
        .unwrap();
    restarted
        .commit(|owner| owner.install_initial_management_authority(initial_management_authority()))
        .await
        .unwrap();
    let before_reconcile = restarted.revision();
    // Nothing to reconcile, so startup commits nothing and publishes no revision.
    assert!(!restarted.service().adjudication_reconcile_needed_for(&[]));
    assert_eq!(restarted.revision(), before_reconcile);
    assert!(sealed_revision.is_some());

    // The restored client is still disabled, and its old token is still refused.
    let registration = restarted
        .service()
        .core
        .client_authority()
        .registration(ADJUDICATOR_CLIENT)
        .unwrap()
        .clone();
    assert!(!registration.enabled);
    assert!(
        restarted
            .service()
            .core
            .client_authority()
            .is_adjudication_client(ADJUDICATOR_CLIENT)
    );
    assert!(matches!(
        restarted
            .read_authority()
            .identity_person_state(&old, "alice", NOW)
            .unwrap_err(),
        ServiceError::ClientAuth(_)
    ));
    assert!(
        try_token(
            &mut restarted,
            ADJUDICATOR_CLIENT,
            ADJUDICATOR_KEY,
            ADJUDICATOR_SEED,
            "revoke-restart-jti-2",
            62,
        )
        .await
        .is_err()
    );
    // Re-adding the revoked key is still refused after the restart.
    assert!(
        restarted
            .service()
            .adjudication_reconcile_needed_for(&[adjudication_authority()])
    );
    assert!(
        restarted
            .commit(|owner| owner.reconcile_adjudication_authorities(vec![adjudication_authority()]))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn the_same_key_renews_only_to_a_later_expiry() {
    let mut service = seeded(InMemoryStore::new()).await;
    provision_alice(&mut service).await;
    let existing = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        ADJUDICATOR_KEY,
        ADJUDICATOR_SEED,
        "renew-jti-1",
        63,
    )
    .await;
    // An unchanged configuration needs no reconcile.
    assert!(
        !service
            .service()
            .adjudication_reconcile_needed_for(&[adjudication_authority()])
    );
    let mut renewed = adjudication_authority();
    renewed.grant.expires_at = 4_000;
    assert!(
        service
            .service()
            .adjudication_reconcile_needed_for(&[renewed.clone()])
    );
    service
        .commit(|owner| owner.reconcile_adjudication_authorities(vec![renewed.clone()]))
        .await
        .unwrap();
    let grant = service
        .service()
        .core
        .client_authority()
        .grant(ADJUDICATOR_CLIENT)
        .unwrap()
        .clone();
    assert_eq!(grant.expires_at, 4_000);
    assert_eq!(grant.grant_epoch, 1);
    let registration = service
        .service()
        .core
        .client_authority()
        .registration(ADJUDICATOR_CLIENT)
        .unwrap()
        .clone();
    assert_eq!(registration.key_epoch, 1);
    // The key is unchanged, so an existing token keeps working.
    assert!(
        service
            .read_authority()
            .identity_person_state(&existing, "alice", NOW)
            .is_ok()
    );
    // The renewed configuration is now the idempotent one; an earlier expiry is refused.
    assert!(
        !service
            .service()
            .adjudication_reconcile_needed_for(&[renewed.clone()])
    );
    assert!(
        service
            .commit(|owner| owner.reconcile_adjudication_authorities(vec![adjudication_authority()]))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_new_case_id_may_not_embed_the_subject_id() {
    let mut service = seeded(InMemoryStore::new()).await;
    provision_alice(&mut service).await;
    let adjudicator = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        ADJUDICATOR_KEY,
        ADJUDICATOR_SEED,
        "opaque-case-jti-1",
        64,
    )
    .await;
    for (key, case) in [
        ("embed-1", "alice"),
        ("embed-2", "case-ALICE-2"),
        ("embed-3", "alice.review"),
    ] {
        assert_eq!(
            refusal_code(
                service
                    .open_identity_resolution_case(&adjudicator, open_command(key, case), NOW)
                    .await
                    .unwrap_err()
            ),
            "malformed-request",
            "{case}"
        );
    }
    // An opaque case id opens.
    service
        .open_identity_resolution_case(&adjudicator, open_command("opaque-1", "case-7f3a"), NOW)
        .await
        .unwrap();
}

fn compromise_command(key: &str, reason_class: &str) -> crate::consumer::CompromisePersonCommand {
    crate::consumer::CompromisePersonCommand {
        idempotency_key: format!("adjudication_{key:_<22}"),
        created_at_unix_seconds: NOW,
        subject: "alice".to_owned(),
        reason_class: reason_class.to_owned(),
        operator_principal: String::new(),
    }
}

#[tokio::test]
async fn compromise_suspends_every_membership_quarantines_bindings_and_journals_the_reason() {
    let mut service = seeded(InMemoryStore::new()).await;
    let membership = service
        .commit(|owner| {
            owner.provision_identity_membership(IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: "tenant-management".to_owned(),
                subject: "alice".to_owned(),
                participation_epoch: "epoch-alice".to_owned(),
                account_user: "user-alice".to_owned(),
            })
        })
        .await
        .unwrap()
        .membership;
    let membership = ratahq_identity::domain::MembershipId::new(membership).unwrap();
    let adjudicator = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        ADJUDICATOR_KEY,
        ADJUDICATOR_SEED,
        "compromise-jti-1",
        71,
    )
    .await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "compromise-jti-2",
        72,
    )
    .await;
    assert!(matches!(
        service
            .compromise_identity_person(&manager, compromise_command("manager", "takeover"), NOW)
            .await
            .unwrap_err(),
        ServiceError::ClientAuth(ClientAuthError::InsufficientScope)
    ));
    let events_before = service.service().identity().events().len();

    let compromised = service
        .compromise_identity_person(
            &adjudicator,
            compromise_command("compromise-1", "account-takeover-reported"),
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(compromised.result.0.control, "compromised");
    assert_eq!(compromised.result.0.case, None);
    assert_eq!(
        compromised.result.0.reason_class,
        "account-takeover-reported"
    );

    // Every membership is suspended and every live binding quarantined, all journalled under
    // the adjudicator with the caller's reason.
    let identity = service.service().identity();
    assert_eq!(
        identity.membership(&membership).unwrap().state,
        ratahq_identity::MembershipState::Suspended
    );
    let new_events: Vec<_> = identity.events().iter().skip(events_before).collect();
    assert!(new_events.iter().any(|event| matches!(
        &event.kind,
        IdentityEventKind::PersonControlChanged { after, .. } if after == "compromised"
    )));
    assert!(new_events.iter().any(|event| matches!(
        &event.kind,
        IdentityEventKind::MembershipTransitioned { after, .. } if after == "suspended"
    )));
    assert!(new_events.iter().any(|event| matches!(
        &event.kind,
        IdentityEventKind::BindingTransitioned { after, .. } if after == "quarantined"
    )));
    for event in new_events {
        assert_eq!(event.reason_class, "account-takeover-reported");
        assert_eq!(event.actor.role, IdentityActorRole::IdentityAdjudicator);
        assert_eq!(event.actor.actor_ref.as_str(), ADJUDICATOR_CLIENT);
    }
    assert_eq!(
        service
            .read_authority()
            .identity_person_state(&adjudicator, "alice", NOW)
            .unwrap()
            .control,
        "compromised"
    );

    // Exact replay returns the original bytes and journals nothing; a changed meaning under the
    // same key conflicts; a second compromise under a new key is refused.
    let journalled = service.service().identity().events().len();
    let replay = service
        .compromise_identity_person(
            &adjudicator,
            compromise_command("compromise-1", "account-takeover-reported"),
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(replay.result_bytes, compromised.result_bytes);
    assert_eq!(service.service().identity().events().len(), journalled);
    assert_eq!(
        refusal_code(
            service
                .compromise_identity_person(
                    &adjudicator,
                    compromise_command("compromise-1", "credential-leak"),
                    NOW
                )
                .await
                .unwrap_err()
        ),
        "idempotency-conflict"
    );
    assert_eq!(
        refusal_code(
            service
                .compromise_identity_person(
                    &adjudicator,
                    compromise_command("compromise-2", "credential-leak"),
                    NOW
                )
                .await
                .unwrap_err()
        ),
        "identity-transition-refused"
    );

    // The history entry carries the reason and adjudicator, never the canonical subject.
    let page = service
        .read_authority_handle()
        .management_business_history(&manager, crate::BusinessHistoryRequest::default(), NOW)
        .await
        .unwrap();
    let event = page
        .events
        .iter()
        .find(|event| event.kind == ratahq_store::BusinessEventKind::IdentityPersonCompromised)
        .expect("compromise history event");
    assert_eq!(
        event.summary.reason_class.as_deref(),
        Some("account-takeover-reported")
    );
    assert_eq!(
        event.summary.adjudicator_client_id.as_deref(),
        Some(ADJUDICATOR_CLIENT)
    );
    assert_eq!(event.result_state, "compromised");
    assert!(!serde_json::to_string(event).unwrap().contains("alice"));
}

#[test]
fn case_ids_are_checked_against_the_subject_as_whole_tokens() {
    use ratahq_contract::case_embeds_subject as embeds;
    // A short subject id no longer refuses harmless case ids that merely contain its letters.
    assert!(!embeds("case-alpha-7", "al"));
    assert!(!embeds("malice-review", "alice"));
    assert!(!embeds("case-7f3a", "a"));
    // An embedded whole token (case-insensitive, any of the separators) is still refused.
    assert!(embeds("al", "al"));
    assert!(embeds("case-AL-7", "al"));
    assert!(embeds("case_alice.review", "alice"));
    assert!(embeds("case:alice", "alice"));
    // A multi-token subject is refused as a contiguous run of its tokens.
    assert!(embeds(
        "x-subject-adjudication-1-y",
        "subject-adjudication-1"
    ));
    assert!(!embeds(
        "subject-x-adjudication-1",
        "subject-adjudication-1"
    ));
}

#[tokio::test]
async fn a_short_subject_id_does_not_refuse_a_harmless_case_id() {
    let mut service = seeded(InMemoryStore::new()).await;
    service
        .commit(|owner| {
            owner.provision_identity_membership(IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: "tenant-management".to_owned(),
                subject: "al".to_owned(),
                participation_epoch: "epoch-al".to_owned(),
                account_user: "user-al".to_owned(),
            })
        })
        .await
        .unwrap();
    let adjudicator = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        ADJUDICATOR_KEY,
        ADJUDICATOR_SEED,
        "short-subject-jti-1",
        73,
    )
    .await;
    let open = |key: &str, case: &str| {
        let mut command = open_command(key, case);
        command.subject = "al".to_owned();
        command
    };
    assert_eq!(
        refusal_code(
            service
                .open_identity_resolution_case(&adjudicator, open("short-1", "case-AL-1"), NOW)
                .await
                .unwrap_err()
        ),
        "malformed-request"
    );
    service
        .open_identity_resolution_case(&adjudicator, open("short-2", "case-alpha-1"), NOW)
        .await
        .unwrap();
}

/// The operator's own access, once disabled, is not brought back by the renewal on the server.
#[tokio::test]
async fn disabled_operator_access_is_not_renewed() {
    let mut service = seeded(InMemoryStore::new()).await;
    let operator = initial_management_authority();
    service
        .commit(|owner| {
            Ok(owner.client_authority_mut().disable_registered_authority(
                &crate::client_auth::LifecycleExpectation {
                    client_id: operator.registration.client_id,
                    tenant_id: operator.registration.tenant_id,
                    expected_client_epoch: 1,
                    expected_key_epoch: 1,
                    expected_grant_epoch: 1,
                },
            )?)
        })
        .await
        .unwrap();
    let refused = service.renew_operator_access(NOW).await.unwrap_err();
    assert!(
        matches!(
            &refused,
            ServiceError::ConsumerRefused { code: "access-renewal-refused", detail }
                if detail == "disabled access cannot be renewed"
        ),
        "{refused:?}"
    );
    // No end is reported, so the alert for a missing value fires.
    assert_eq!(service.read_authority().access_ends().operator, None);
}

/// Both clients are in their last 60 days. Only the operator's row asks for a renewal: an
/// adjudicator is renewed in the startup configuration.
#[tokio::test]
async fn an_adjudicators_row_never_asks_for_a_renewal() {
    let mut service = seeded(InMemoryStore::new()).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
        "renewal-rows",
        90,
    )
    .await;
    let due: Vec<_> = service
        .read_authority()
        .management_client_inventory(&manager, NOW)
        .unwrap()
        .clients
        .into_iter()
        .map(|row| (row.client_id, row.renewal_due))
        .collect();
    let operator = initial_management_authority().registration.client_id;
    assert!(due.contains(&(operator, true)), "{due:?}");
    assert!(
        due.contains(&(ADJUDICATOR_CLIENT.to_owned(), false)),
        "{due:?}"
    );
}

/// A start accepts a stored end later than the configured one, as a renewal leaves it, and never
/// an earlier one: a longer access cannot be written into the setup files.
#[tokio::test]
async fn a_start_refuses_a_configured_end_later_than_the_stored_one() {
    let mut service = seeded(InMemoryStore::new()).await;
    let ending = |by: i64| {
        let mut configured = initial_management_authority();
        configured.grant.expires_at = configured.grant.expires_at.saturating_add_signed(by);
        configured
    };
    let later = ending(1);
    assert!(matches!(
        service
            .commit(|owner| owner.install_initial_management_authority(later))
            .await,
        Err(ServiceError::ClientAuth(ClientAuthError::BootstrapMismatch))
    ));
    let earlier = ending(-1);
    service
        .commit(|owner| owner.install_initial_management_authority(earlier))
        .await
        .unwrap();
}

/// The metrics learn when each role's access ends, and a renewal moves the end.
#[tokio::test]
async fn access_ends_follow_the_operator_and_the_adjudicators() {
    let mut service = seeded(InMemoryStore::new()).await;
    let operator = initial_management_authority();
    let first = service.read_authority().access_ends();
    assert_eq!(first.operator, Some(operator.grant.expires_at));
    assert!(first.adjudicator.is_some_and(|end| end > NOW), "{first:?}");

    service.renew_operator_access(NOW).await.unwrap();
    let after = service.read_authority().access_ends();
    assert_eq!(after.operator, Some(NOW + 365 * 24 * 60 * 60));
    assert_eq!(after.adjudicator, first.adjudicator);

    // With two adjudicators, the first one to end counts.
    let mut second = adjudication_authority();
    second.registration.client_id = "client-adjudicator-second".to_owned();
    second.registration.key_id = "adjudicator-second-key".to_owned();
    second.registration.verifying_key = signing_key(24).verifying_key().to_bytes();
    second.registration.workload_id = "workload-adjudicator-second".to_owned();
    second.grant.client_id = second.registration.client_id.clone();
    second.grant.workload_id = second.registration.workload_id.clone();
    second.grant.expires_at = NOW + 1;
    service
        .commit(move |owner| {
            owner.reconcile_adjudication_authorities(vec![adjudication_authority(), second])
        })
        .await
        .unwrap();
    assert_eq!(
        service.read_authority().access_ends().adjudicator,
        Some(NOW + 1)
    );
}

#[tokio::test]
async fn a_control_change_survives_a_postgres_restart() {
    use ratahq_engine::SubjectId;
    use ratahq_identity::{
        SubjectSessionClass, domain::ApplicationId, recovery::RecoveryCodeMaterial,
    };
    use ratahq_store_postgres::PostgresStore;
    use sqlx::postgres::PgConnectOptions;
    // postgres-gate.sh runs this by name with a database and refuses the skip below.
    let Ok(url) = std::env::var("RATAHQ_TEST_DATABASE_URL") else {
        assert!(
            std::env::var_os("RATAHQ_REQUIRE_POSTGRES").is_none(),
            "RATAHQ_REQUIRE_POSTGRES is set without RATAHQ_TEST_DATABASE_URL"
        );
        eprintln!("skipped: RATAHQ_TEST_DATABASE_URL unset");
        return;
    };
    let admin = sqlx::PgPool::connect(&url).await.unwrap();
    let schema = format!("recovery_{}", std::process::id());
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&admin)
        .await
        .unwrap();
    let options = url
        .parse::<PgConnectOptions>()
        .unwrap()
        .options([("search_path", schema.as_str())]);
    let store = PostgresStore::connect_with_options(options.clone())
        .await
        .unwrap();
    let pool = sqlx::PgPool::connect_with(options).await.unwrap();
    let mut service = seeded(store.clone()).await;
    provision_alice(&mut service).await;
    let codes =
        RecoveryCodeMaterial::from_csprng_bytes((0..10).map(|i| [i; 32]).collect()).unwrap();
    service
        .commit(|owner| {
            let cap = owner.identity().test_subject_capability(
                &SubjectId::new("alice").unwrap(),
                Some(&ApplicationId::new(CONSUMER_APPLICATION).unwrap()),
                SubjectSessionClass::Ordinary,
            )?;
            owner.subject_enroll_recovery_codes(&cap, &codes, NOW)?;
            Ok(())
        })
        .await
        .unwrap();
    service
        .begin_subject_recovery(CONSUMER_APPLICATION, &codes.expose_once()[0], None, NOW)
        .await
        .unwrap();
    let present = || async {
        sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM authority_entities WHERE operator_principal = $1 AND collection = 'identity/recovery-attempt' AND entity_key = 'alice')")
            .bind(OPERATOR).fetch_one(&pool).await.unwrap()
    };
    assert!(present().await);
    let bearer = token(
        &mut service,
        ADJUDICATOR_CLIENT,
        ADJUDICATOR_KEY,
        ADJUDICATOR_SEED,
        "compromise-jti-1",
        71,
    )
    .await;
    service
        .compromise_identity_person(&bearer, compromise_command("recovery", "takeover"), NOW)
        .await
        .unwrap();
    drop(service);
    assert!(!present().await);
    let restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        restarted
            .service()
            .identity()
            .person(&SubjectId::new("alice").unwrap())
            .unwrap()
            .control(),
        ratahq_identity::ControlState::Compromised
    );
    drop(restarted);
    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
        .execute(&admin)
        .await
        .unwrap();
}
