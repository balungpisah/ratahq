#[tokio::test]
async fn sweep_probe_foreign_registration_read_and_refusal() {
    let mut authority = initial_authority();
    authority.approved_packages.push(second_tenant_package());
    let mut service = initialized_with(InMemoryStore::new(), authority).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "sweep-manager",
        201,
    )
    .await;
    service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: "sweep-foreign-onboard-0001".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: "application-secondary".to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let foreign = token(
        &mut service,
        "client-secondary",
        "secondary-key",
        16,
        "sweep-foreign",
        202,
    )
    .await;
    let filed = service
        .file_registration_request(&foreign, filing("sweep-foreign-filing"), NOW)
        .await
        .unwrap();
    let request_id = &filed.result.request_id;
    let read = service
        .registration_request(&manager, request_id, NOW)
        .await
        .unwrap();
    assert_eq!(read.contact, "carol@example.test");
    let listed = service
        .registration_requests(&manager, "pending", NOW)
        .await
        .unwrap();
    assert!(
        listed
            .requests
            .iter()
            .any(|request| request.request_id == *request_id)
    );
    let approve = service
        .decide_registration_request(
            &manager,
            applicant_decision(
                "sweep-approve",
                request_id,
                RegistrationDecision::Approve,
                None,
            ),
            NOW,
        )
        .await;
    assert!(matches!(
        approve,
        Err(ServiceError::ConsumerRefused {
            code: "registration-tenant-mismatch",
            ..
        })
    ));
    let refused = service
        .decide_registration_request(
            &manager,
            applicant_decision(
                "sweep-refuse",
                request_id,
                RegistrationDecision::Refuse,
                Some("foreign manager veto"),
            ),
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(refused.result.decision, "refused");
    println!(
        "CONFIRMED: tenant-management can list/read tenant-secondary applicant contact, subjects and key, and durably refuse its request; approval correctly denies the same target."
    );
}
