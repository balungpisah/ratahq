//! A service-built state that populates every client-authority and owner-grant collection, for
//! the row tests and the legacy-bytes goldens of both aggregates. It drives only public service
//! commands with a fixed clock and fixed token entropy, so its sealed bytes are deterministic.

#![allow(clippy::unwrap_used)]

use ratahq_store::InMemoryStore;

use crate::{
    ClientLifecycleAction, ClientLifecycleCommand, ContributionPeriod, ContributionPurpose,
    ManagementOnboardingCommand, NarrowOwnerPresentationGrantCommand,
    RegisterOwnerPresentationGrantCommand, RegistrationDecision, RegistrationDecisionCommand,
    RegistrationFilingCommand, SupersedeOwnerPresentationGrantCommand,
    WithdrawOwnerPresentationGrantCommand,
    client_auth::{
        CLIENT_ASSERTION_TYPE, ClientAssertionRequest, RegisteredWorkloadClient, TokenEntropy,
        WorkloadGrant,
    },
    consumer::{ADJUDICATION_SCOPE, InitialAdjudicationAuthority},
    persistence::PersistedService,
    test_fixtures::*,
};

const GRANT_TENANT: &str = "tenant-management";
const FIRST_ADJUDICATOR: (&str, &str, u8) = ("client-adjudicator-rows-one", "rows-one-key", 41);
const SECOND_ADJUDICATOR: (&str, &str, u8) = ("client-adjudicator-rows-two", "rows-two-key", 42);

fn adjudicator((client_id, key_id, seed): (&str, &str, u8)) -> InitialAdjudicationAuthority {
    InitialAdjudicationAuthority {
        registration: RegisteredWorkloadClient {
            client_id: client_id.to_owned(),
            token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
            key_id: key_id.to_owned(),
            verifying_key: signing_key(seed).verifying_key().to_bytes(),
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: format!("workload-{client_id}"),
            application_id: "application-management".to_owned(),
            tenant_id: "tenant-management".to_owned(),
            environment: "production".to_owned(),
            credential_reference: "credential-management-v1".to_owned(),
        },
        grant: WorkloadGrant {
            client_id: client_id.to_owned(),
            workload_id: format!("workload-{client_id}"),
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

pub(crate) async fn exchange(
    service: &mut PersistedService<InMemoryStore>,
    (client, kid, seed): (&str, &str, u8),
    jti: &str,
    entropy: u8,
) -> String {
    let jwt = assertion(client, kid, seed, jti);
    let mut bytes = [0x5A_u8; 32];
    bytes[0] = entropy;
    service
        .exchange_client_assertion(
            ClientAssertionRequest {
                client_id: client,
                client_assertion_type: CLIENT_ASSERTION_TYPE,
                client_assertion: &jwt,
            },
            TokenEntropy::from_csprng(bytes).unwrap(),
            NOW,
        )
        .await
        .unwrap()
        .access_token
}

fn period(starts_at: u64, ends_at: u64) -> ContributionPeriod {
    ContributionPeriod {
        starts_at_unix_seconds: starts_at,
        ends_at_unix_seconds: ends_at,
    }
}

fn register_grant(
    key: &str,
    grant_id: &str,
    subject: &str,
) -> RegisterOwnerPresentationGrantCommand {
    RegisterOwnerPresentationGrantCommand {
        idempotency_key: format!("rows-grant-{key:_<14}"),
        created_at_unix_seconds: NOW,
        owner_presentation_grant_id: grant_id.to_owned(),
        subject: subject.to_owned(),
        purpose: ContributionPurpose::LivingRecord,
        recipient: "rows-recipient".to_owned(),
        period: period(1, NOW),
        expected_consent_revision: 0,
    }
}

fn filing(key: &str, application: &str, seed: u8) -> RegistrationFilingCommand {
    RegistrationFilingCommand {
        idempotency_key: format!("rows-file-{key:_<14}"),
        created_at_unix_seconds: NOW,
        application_id: application.to_owned(),
        key_id: format!("{application}-key"),
        verifying_key: signing_key(seed).verifying_key().to_bytes(),
        contact: "rows@example.test".to_owned(),
        subjects: vec![format!("{application}-subject")],
    }
}

fn decision(key: &str, request_id: &str, approve: bool) -> RegistrationDecisionCommand {
    RegistrationDecisionCommand {
        idempotency_key: format!("rows-decide-{key:_<14}"),
        created_at_unix_seconds: NOW,
        request_id: request_id.to_owned(),
        decision: if approve {
            RegistrationDecision::Approve
        } else {
            RegistrationDecision::Refuse
        },
        reason: (!approve).then(|| "rows rejection".to_owned()),
        operator_principal: String::new(),
    }
}

/// Management, an onboarded package consumer, a registration-approved client whose key was
/// rotated, two adjudicators of which one was retired (its key with it), a decided and a
/// pending registration request, owner grants that went through register, supersede, narrow
/// and withdraw, and live tokens and assertion-replay entries for three clients.
pub(crate) async fn rich_service() -> PersistedService<InMemoryStore> {
    let mut service = PersistedService::start(config(), InMemoryStore::new_with_clock(NOW))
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
        .commit(|owner| {
            owner.reconcile_adjudication_authorities(vec![
                adjudicator(FIRST_ADJUDICATOR),
                adjudicator(SECOND_ADJUDICATOR),
            ])
        })
        .await
        .unwrap();
    exchange(&mut service, FIRST_ADJUDICATOR, "rows-adjudicator-one", 1).await;
    service
        .commit(|owner| {
            owner.reconcile_adjudication_authorities(vec![adjudicator(FIRST_ADJUDICATOR)])
        })
        .await
        .unwrap();

    let management = (MANAGEMENT_CLIENT, MANAGEMENT_KEY, MANAGEMENT_SEED);
    let manager = exchange(&mut service, management, "rows-manager-one", 2).await;
    exchange(&mut service, management, "rows-manager-two", 3).await;
    service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: "rows-onboard-consumer-01".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: CONSUMER_APPLICATION.to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let consumer = exchange(
        &mut service,
        (CONSUMER_CLIENT, CONSUMER_KEY, CONSUMER_SEED),
        "rows-consumer-one",
        4,
    )
    .await;

    let mut handles = Vec::new();
    for subject in ["rows-cycled", "rows-retained", "rows-second"] {
        let provisioned = service
            .commit(|owner| {
                owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                    application: CONSUMER_APPLICATION.to_owned(),
                    tenant: GRANT_TENANT.to_owned(),
                    subject: subject.to_owned(),
                    participation_epoch: format!("epoch-{subject}"),
                    account_user: format!("account-{subject}"),
                })
            })
            .await
            .unwrap();
        handles.push(provisioned.handle);
    }
    for (index, handle) in handles.iter().enumerate() {
        service
            .register_owner_presentation_grant(
                &consumer,
                register_grant(
                    &format!("{index}"),
                    &format!("rows-grant-{index:013}"),
                    handle,
                ),
                NOW,
            )
            .await
            .unwrap();
    }
    let cycled = &handles[0];
    service
        .supersede_owner_presentation_grant(
            &consumer,
            SupersedeOwnerPresentationGrantCommand {
                idempotency_key: "rows-supersede-cycled____".to_owned(),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: "rows-grant-0000000000000".to_owned(),
                subject: cycled.clone(),
                purpose: ContributionPurpose::LivingRecord,
                recipient: "rows-recipient-superseded".to_owned(),
                period: period(1, NOW),
                expected_consent_revision: 1,
            },
            NOW,
        )
        .await
        .unwrap();
    service
        .narrow_owner_presentation_grant(
            &consumer,
            NarrowOwnerPresentationGrantCommand {
                idempotency_key: "rows-narrow-cycled_______".to_owned(),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: "rows-grant-0000000000000".to_owned(),
                subject: cycled.clone(),
                period: period(2, NOW - 1),
                expected_consent_revision: 2,
            },
            NOW,
        )
        .await
        .unwrap();
    service
        .register_owner_presentation_grant(
            &consumer,
            RegisterOwnerPresentationGrantCommand {
                expected_consent_revision: 3,
                ..register_grant("extra", "rows-grant-extra-00000000", cycled)
            },
            NOW,
        )
        .await
        .unwrap();
    service
        .withdraw_owner_presentation_grant(
            &consumer,
            WithdrawOwnerPresentationGrantCommand {
                idempotency_key: "rows-withdraw-second_____".to_owned(),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: "rows-grant-0000000000002".to_owned(),
                subject: handles[2].clone(),
                expected_consent_revision: 1,
            },
            NOW,
        )
        .await
        .unwrap();

    let approved = service
        .file_registration_request(&consumer, filing("approve", "application-rows-a", 61), NOW)
        .await
        .unwrap()
        .result
        .request_id;
    service
        .decide_registration_request(&manager, decision("approve", &approved, true), NOW)
        .await
        .unwrap();
    let refused = service
        .file_registration_request(&consumer, filing("refuse", "application-rows-r", 62), NOW)
        .await
        .unwrap()
        .result
        .request_id;
    service
        .decide_registration_request(&manager, decision("refuse", &refused, false), NOW)
        .await
        .unwrap();
    service
        .file_registration_request(&consumer, filing("pending", "application-rows-p", 63), NOW)
        .await
        .unwrap();

    let approved_client = "client-application-rows-a";
    exchange(
        &mut service,
        (approved_client, "application-rows-a-key", 61),
        "rows-approved-one",
        5,
    )
    .await;
    service
        .manage_client_lifecycle(
            &manager,
            ClientLifecycleCommand {
                idempotency_key: "rows-rotate-approved_____".to_owned(),
                created_at_unix_seconds: NOW,
                client_id: approved_client.to_owned(),
                expected_client_epoch: 1,
                expected_key_epoch: 1,
                expected_grant_epoch: 1,
                action: ClientLifecycleAction::RotateKey {
                    key_id: "application-rows-a-key-2".to_owned(),
                    verifying_key: signing_key(64).verifying_key().to_bytes(),
                },
            },
            NOW,
        )
        .await
        .unwrap();
    exchange(
        &mut service,
        (approved_client, "application-rows-a-key-2", 64),
        "rows-approved-two",
        6,
    )
    .await;
    service
}
