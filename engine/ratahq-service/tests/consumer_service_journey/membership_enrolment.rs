use super::*;
use ratahq_service::EnrolMemberCommand;

fn enrolment(key: &str, account: &str, now: u64) -> EnrolMemberCommand {
    EnrolMemberCommand {
        idempotency_key: command_key(key),
        account_ref: account.to_owned(),
        created_at_unix_seconds: now,
    }
}

#[tokio::test]
async fn membership_enrolment_replays_across_time_and_restart_without_new_identity() {
    let store = InMemoryStore::new();
    let mut service = initialized_with(store.clone(), initial_authority()).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "enrol-manager",
        61,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("enrol-onboard"), NOW)
        .await
        .unwrap();
    let consumer = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "enrol-consumer",
        62,
    )
    .await;
    let first = service
        .enrol_member(&consumer, enrolment("enrol-first", "account-one", NOW), NOW)
        .await
        .unwrap();
    assert!(first.result.created);
    assert_eq!(first.result.state, "unclaimed");
    let revision = service.revision();
    let replay = service
        .enrol_member(
            &consumer,
            enrolment("enrol-first", "account-one", NOW + 1),
            NOW + 1,
        )
        .await
        .unwrap();
    assert_eq!(first.result_bytes, replay.result_bytes);
    assert_eq!(service.revision(), revision);
    drop(service);

    let mut service = PersistedService::start(config(), store).await.unwrap();
    let replay = service
        .enrol_member(
            &consumer,
            enrolment("enrol-first", "account-one", NOW + 2),
            NOW + 2,
        )
        .await
        .unwrap();
    assert_eq!(first.result_bytes, replay.result_bytes);
    assert_eq!(service.revision(), revision);
    let existing = service
        .enrol_member(
            &consumer,
            enrolment("enrol-existing", "account-one", NOW + 2),
            NOW + 2,
        )
        .await
        .unwrap();
    assert!(!existing.result.created);
    assert_eq!(
        existing.result.membership_handle,
        first.result.membership_handle
    );
    let view = service
        .read_authority()
        .membership(&consumer, &first.result.membership_handle, NOW + 2)
        .unwrap();
    assert_eq!(view.state, "unclaimed");
    assert_eq!(view.lifecycle, "active");
    let revision = service.revision();
    assert!(matches!(
        service
            .enrol_member(
                &consumer,
                enrolment("enrol-first", "account-two", NOW + 2),
                NOW + 2
            )
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "idempotency-conflict",
            ..
        })
    ));
    assert_eq!(service.revision(), revision);
    let history = service
        .read_authority_handle()
        .consumer_business_history(
            &consumer,
            BusinessHistoryRequest {
                kind: Some(BusinessEventKind::MembershipEnrolled),
                ..BusinessHistoryRequest::default()
            },
            NOW + 2,
        )
        .await
        .unwrap();
    assert_eq!(history.events.len(), 2);
    let states: BTreeSet<_> = history
        .events
        .iter()
        .map(|event| event.summary.state.as_deref())
        .collect();
    assert_eq!(
        states,
        BTreeSet::from([Some("created-unclaimed"), Some("existing-unclaimed")])
    );
    // A no-change enrolment receipt must remain exact even after the member leaves.
    // The test-only subject capability performs the lifecycle change independently
    // of any platform claim ceremony.
    service
        .commit(|owner| {
            let application = ratahq_identity::ApplicationId::new(CONSUMER_APPLICATION)?;
            let account = ratahq_identity::ApplicationUserId::new("account-one")?;
            let subject = owner
                .identity()
                .account_membership(&application, &account)
                .unwrap()
                .subject
                .clone();
            let capability = owner.identity().test_subject_capability(
                &subject,
                Some(&application),
                ratahq_identity::SubjectSessionClass::Ordinary,
            )?;
            let departure = owner.subject_leave_application(capability)?;
            owner.subject_close_departure(&departure)
        })
        .await
        .unwrap();
    let revision = service.revision();
    let after_departure = service
        .enrol_member(
            &consumer,
            enrolment("enrol-existing", "account-one", NOW + 3),
            NOW + 3,
        )
        .await
        .unwrap();
    assert_eq!(after_departure.result_bytes, existing.result_bytes);
    assert_eq!(service.revision(), revision);
}

#[tokio::test]
async fn membership_enrolment_cannot_be_used_as_a_cross_application_source() {
    assert_enrolled_source_refused(false).await;
    assert_enrolled_source_refused(true).await;
}

async fn assert_enrolled_source_refused(redeem_platform_invitation: bool) {
    let (mut service, caller, source) = two_app_onboarded().await;
    service.publish_sharing_for_test();
    let enrolled = service
        .enrol_member(
            &source,
            enrolment("enrol-source", "source-account", NOW),
            NOW,
        )
        .await
        .unwrap();
    let application = ratahq_identity::ApplicationId::new("application-secondary").unwrap();
    let account = ratahq_identity::ApplicationUserId::new("source-account").unwrap();
    let subject = service
        .service()
        .identity()
        .account_membership(&application, &account)
        .unwrap()
        .subject
        .as_str()
        .to_owned();
    let caller_handle =
        provision_member(&mut service, &subject, CONSUMER_APPLICATION, TENANT).await;
    if redeem_platform_invitation {
        redeem_platform_login(&mut service, &source, &enrolled.result.membership_handle).await;
    }
    const GRANT: &str = "grant-enrolment-source-0001";
    for (token, handle, key) in [
        (&caller, &caller_handle, "caller-enrol-grant"),
        (
            &source,
            &enrolled.result.membership_handle,
            "source-enrol-grant",
        ),
    ] {
        standalone_grant(&mut service, token, key, GRANT, handle).await;
    }
    let mut own = projection_request_for(&enrolled.result.membership_handle);
    own.owner_presentation_grant_id = GRANT.to_owned();
    service
        .read_authority_handle()
        .owner_presented_passport_projection(&source, own, || NOW)
        .await
        .unwrap();
    assert_eq!(
        service
            .read_authority()
            .membership(&source, &enrolled.result.membership_handle, NOW)
            .unwrap()
            .state,
        "unclaimed"
    );
    let mut cross = projection_request_for(&caller_handle);
    cross.owner_presentation_grant_id = GRANT.to_owned();
    cross.sources = vec!["application-secondary".to_owned()];
    let refused = service
        .read_authority_handle()
        .owner_presented_passport_projection(&caller, cross, || NOW)
        .await
        .unwrap_err();
    assert!(matches!(
        &refused,
        ServiceError::ConsumerRefused {
            code: "owner-presentation-refused",
            ..
        }
    ));

    // The same workload, grants and read path admit an operator-established source.
    // This control prevents a broken grant fixture from making the refusal pass.
    let caller_control = provision_member(
        &mut service,
        "operator-control",
        CONSUMER_APPLICATION,
        TENANT,
    )
    .await;
    let source_control = provision_member(
        &mut service,
        "operator-control",
        "application-secondary",
        TENANT,
    )
    .await;
    const CONTROL_GRANT: &str = "grant-operator-control-0001";
    standalone_grant(
        &mut service,
        &caller,
        "caller-control-grant",
        CONTROL_GRANT,
        &caller_control,
    )
    .await;
    standalone_grant(
        &mut service,
        &source,
        "source-control-grant",
        CONTROL_GRANT,
        &source_control,
    )
    .await;
    let mut control = projection_request_for(&caller_control);
    control.owner_presentation_grant_id = CONTROL_GRANT.to_owned();
    control.sources = vec!["application-secondary".to_owned()];
    service
        .read_authority_handle()
        .owner_presented_passport_projection(&caller, control, || NOW)
        .await
        .unwrap();

    let absent_source =
        provision_member(&mut service, "absent-source", CONSUMER_APPLICATION, TENANT).await;
    const ABSENT_GRANT: &str = "grant-absent-source-0001";
    standalone_grant(
        &mut service,
        &caller,
        "caller-absent-grant",
        ABSENT_GRANT,
        &absent_source,
    )
    .await;
    let mut absent = projection_request_for(&absent_source);
    absent.owner_presentation_grant_id = ABSENT_GRANT.to_owned();
    absent.sources = vec!["application-secondary".to_owned()];
    let absent = service
        .read_authority_handle()
        .owner_presented_passport_projection(&caller, absent, || NOW)
        .await
        .unwrap_err();
    assert_eq!(refused.to_string(), absent.to_string());
}

async fn redeem_platform_login(
    service: &mut PersistedService<InMemoryStore>,
    source: &str,
    handle: &str,
) {
    use ratahq_service::{
        IssueInvitationCommand, RedeemInvitationCommand, RegisterProviderRouteCommand,
    };
    const ISSUER: &str = "https://platform-login.example";
    const NONCE: &str = "enrolment-invitation-nonce-0001";
    let manager = token(
        service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "enrol-route-manager",
        81,
    )
    .await;
    service
        .register_provider_route(
            &manager,
            RegisterProviderRouteCommand {
                idempotency_key: command_key("enrol-platform-route"),
                created_at_unix_seconds: NOW,
                application: "application-secondary".to_owned(),
                route: "platform-login".to_owned(),
                issuer: ISSUER.to_owned(),
                client_id: "platform-client".to_owned(),
                redirect_uri: "https://ratahq.example/api/v1/subject/login/callback".to_owned(),
                authorization_endpoint: format!("{ISSUER}/authorize"),
                jwks_uri: None,
                token_endpoint_auth_method: Default::default(),
                token_endpoint: format!("{ISSUER}/token"),
                namespace_scope_kind: ratahq_identity::NamespaceScopeKind::Application,
                namespace_version: "v1".to_owned(),
                keys: vec![ratahq_identity::PinnedKey::Okp {
                    kid: "platform-key".to_owned(),
                    crv: "Ed25519".to_owned(),
                    x: base64url(signing_key(84).verifying_key().as_bytes()),
                }],
            },
            NOW,
        )
        .await
        .unwrap();
    let (_, invitation) = service
        .issue_membership_invitation(
            source,
            IssueInvitationCommand {
                idempotency_key: command_key("enrol-platform-invite"),
                created_at_unix_seconds: NOW,
                membership_handle: handle.to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let header = base64url(br#"{"alg":"EdDSA","kid":"platform-key","typ":"JWT"}"#);
    let claims = serde_json::json!({
        "iss": ISSUER, "sub": "platform-user", "aud": "platform-client",
        "nonce": NONCE, "iat": NOW, "exp": NOW + 120, "auth_time": NOW
    });
    let input = format!(
        "{header}.{}",
        base64url(&serde_json::to_vec(&claims).unwrap())
    );
    let signature = signing_key(84).sign(input.as_bytes());
    let redeemed = service
        .redeem_subject_invitation(
            RedeemInvitationCommand {
                created_at_unix_seconds: NOW,
                application: "application-secondary".to_owned(),
                route: "platform-login".to_owned(),
                invitation: invitation.unwrap(),
                id_token: format!("{input}.{}", base64url(&signature.to_bytes())),
                nonce: NONCE.to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(redeemed.result.membership_handle, handle);
}
