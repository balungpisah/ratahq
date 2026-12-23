//! The person's own presentation grants on `/me`: create, list and withdraw over HTTP.

use super::*;

const GRANTS: &str = "/api/v1/subject/grants";

async fn list(world: &World, cookie: &str) -> Value {
    let (status, _, view) = subject_call(world, "GET", GRANTS, cookie, None, None, None).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    view
}

fn create_body(world: &World, grant_id: &str, expected_consent_revision: u64) -> Value {
    let at = world.clock.load(Ordering::SeqCst);
    json!({
        "owner_presentation_grant_id": grant_id,
        "purpose": "living_record",
        "recipient": "recipient-reader",
        "period": {"starts_at_unix_seconds": at, "ends_at_unix_seconds": at + 3_600},
        "expected_consent_revision": expected_consent_revision,
    })
}

#[tokio::test]
async fn a_live_grant_is_listed_and_withdrawn_with_what_the_list_returns() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let (_, carol_invitation) = world.invitations[1].clone();
    let bob = signed_in(&world, APP, &bob_invitation).await;
    assert_eq!(
        list(&world, &bob).await,
        json!({"consent_revision": 0, "grants": []})
    );
    let bob = step_up(&world, &bob, "create-grant").await;
    let body = create_body(&world, "owner-grant-live-0000001", 0);
    let (status, headers, created) =
        post_action(&world, GRANTS, &bob, "grant-create", Some(body.clone())).await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let bob = set_cookie_value(&headers, SESSION).unwrap();

    let listed = list(&world, &bob).await;
    assert_eq!(listed["consent_revision"], 1, "{listed}");
    let grants = listed["grants"].as_array().unwrap();
    assert_eq!(grants.len(), 1, "{listed}");
    let grant = &grants[0];
    assert_eq!(grant["grant_id"], body["owner_presentation_grant_id"]);
    assert_eq!(grant["purpose"], body["purpose"]);
    assert_eq!(grant["recipient"], body["recipient"]);
    assert_eq!(
        grant["period_ends_at_unix_seconds"],
        body["period"]["ends_at_unix_seconds"]
    );

    // Another person's list never shows it: a member of another application, or one of the
    // same application.
    let at = world.clock.load(Ordering::SeqCst);
    let (_, dave_invitation) =
        provision(&mut *world.service.lock().await, APP, "subject-dave", at).await;
    for (application, provider_subject, invitation) in [
        (MANAGEMENT_APPLICATION, "idp-sub-carol", carol_invitation),
        (APP, "idp-sub-dave", dave_invitation),
    ] {
        world.idp.set_subject(provider_subject);
        let other = signed_in(&world, application, &invitation).await;
        assert_eq!(
            list(&world, &other).await,
            json!({"consent_revision": 0, "grants": []}),
            "{provider_subject}"
        );
    }

    // Withdraw with nothing but the listed id and revision; the list is then empty.
    let (status, _, withdrawn) = post_action(
        &world,
        &format!("{GRANTS}/{}/withdraw", grant["grant_id"].as_str().unwrap()),
        &bob,
        "grant-withdraw",
        Some(json!({"expected_consent_revision": listed["consent_revision"]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{withdrawn}");
    assert_eq!(
        list(&world, &bob).await,
        json!({"consent_revision": 2, "grants": []})
    );
}

/// A refused create is an answer about the grant, not about the sign-in: the session and its
/// unused step-up stay, so the person can correct the request and send it again.
#[tokio::test]
async fn a_refused_create_keeps_the_session_and_a_committed_one_uses_up_the_step_up() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let bob = signed_in(&world, APP, &bob_invitation).await;
    // Without a step-up the create is refused, and the session stays.
    assert_problem(
        &post_action(
            &world,
            GRANTS,
            &bob,
            "grant-plain",
            Some(create_body(&world, "owner-grant-refused-001", 0)),
        )
        .await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
    let bob = step_up(&world, &bob, "create-grant").await;
    let first = create_body(&world, "owner-grant-refused-001", 0);
    let (status, headers, created) =
        post_action(&world, GRANTS, &bob, "grant-first", Some(first.clone())).await;
    assert_eq!(status, StatusCode::OK, "{created}");
    // The committed create used up the step-up: the old session is gone, its successor has none.
    assert_eq!(session(&world, &bob).await.0, StatusCode::UNAUTHORIZED);
    let bob = set_cookie_value(&headers, SESSION).unwrap();
    assert!(
        session(&world, &bob)
            .await
            .1
            .get("step_up_action")
            .is_none()
    );

    let bob = step_up(&world, &bob, "create-grant").await;
    let mut other_terms = first;
    other_terms["recipient"] = json!("recipient-other");
    other_terms["expected_consent_revision"] = json!(1);
    for (key, body) in [
        // A consent revision that has moved on.
        (
            "grant-stale",
            create_body(&world, "owner-grant-refused-002", 0),
        ),
        // Other terms under an id that is already granted.
        ("grant-changed", other_terms),
    ] {
        let (status, headers, problem) = post_action(&world, GRANTS, &bob, key, Some(body)).await;
        assert!(status.is_client_error(), "{key}: {status} {problem}");
        assert_ne!(status, StatusCode::UNAUTHORIZED, "{key}: {problem}");
        assert!(set_cookie_value(&headers, SESSION).is_none(), "{key}");
        let (status, view) = session(&world, &bob).await;
        assert_eq!(status, StatusCode::OK, "{key}: {view}");
        assert_eq!(view["step_up_action"], "create-grant", "{key}");
    }
    let listed = list(&world, &bob).await;
    assert_eq!(listed["consent_revision"], 1, "{listed}");
    assert_eq!(listed["grants"].as_array().unwrap().len(), 1, "{listed}");

    // The corrected request succeeds in the same session.
    let (status, headers, created) = post_action(
        &world,
        GRANTS,
        &bob,
        "grant-second",
        Some(create_body(&world, "owner-grant-refused-002", 1)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    assert_eq!(session(&world, &bob).await.0, StatusCode::UNAUTHORIZED);
    let bob = set_cookie_value(&headers, SESSION).unwrap();

    // A real sign-in failure still ends it: the membership's identity epoch moved.
    let bob = step_up(&world, &bob, "create-grant").await;
    let csrf = csrf_of(&world, &bob).await;
    suspend_bob(&world).await;
    let refused = subject_call(
        &world,
        "POST",
        GRANTS,
        &bob,
        Some(&csrf),
        Some("grant-suspended"),
        Some(create_body(&world, "owner-grant-refused-003", 2)),
    )
    .await;
    assert_problem(&refused, StatusCode::UNAUTHORIZED, "invalid-token");
    assert_eq!(session(&world, &bob).await.0, StatusCode::UNAUTHORIZED);
}

/// The late form of the same rule: a create repeated after its replay horizon is refused by the
/// retained history, and that refusal keeps the session too.
#[tokio::test]
async fn a_create_repeated_after_its_replay_horizon_is_refused_and_keeps_the_session() {
    const REPLAY_HORIZON: u64 = 7 * 24 * 60 * 60;
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let bob = signed_in(&world, APP, &bob_invitation).await;
    let bob = step_up(&world, &bob, "create-grant").await;
    let body = create_body(&world, "owner-grant-repeated-01", 0);
    let created = post_action(&world, GRANTS, &bob, "grant-once", Some(body.clone())).await;
    assert_eq!(created.0, StatusCode::OK, "{}", created.2);

    advance(&world, REPLAY_HORIZON + 301);
    let bob = login(&world, APP).await.1.unwrap();
    let bob = step_up(&world, &bob, "create-grant").await;
    assert_problem(
        &post_action(&world, GRANTS, &bob, "grant-once", Some(body)).await,
        StatusCode::CONFLICT,
        "idempotency-conflict",
    );
    let (status, view) = session(&world, &bob).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["step_up_action"], "create-grant");
}

/// A confirmation counts only for the action it was made for: none made for another action
/// creates a grant, and one made for a grant does nothing else.
#[tokio::test]
async fn a_grant_needs_a_confirmation_made_for_creating_a_grant() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let mut bob = signed_in(&world, APP, &bob_invitation).await;
    for action in ["leave", "link", "unlink", "recovery-codes"] {
        bob = step_up(&world, &bob, action).await;
        assert_problem(
            &post_action(
                &world,
                GRANTS,
                &bob,
                &format!("grant-by-{action}"),
                Some(create_body(&world, "owner-grant-confirm-001", 0)),
            )
            .await,
            StatusCode::UNAUTHORIZED,
            "subject-step-up-required",
        );
        // The refusal used nothing up.
        assert_eq!(session(&world, &bob).await.1["step_up_action"], action);
    }
    assert_eq!(list(&world, &bob).await["grants"], json!([]));

    let bob = step_up(&world, &bob, "create-grant").await;
    let own_ref = bindings(&world, &bob).await.1["bindings"][0]["binding_ref"].clone();
    for (path, body) in [
        ("/api/v1/subject/memberships/current/leave", None),
        ("/api/v1/subject/recovery-codes", None),
        (
            "/api/v1/subject/bindings/link",
            Some(json!({"route": ROUTE})),
        ),
        (
            "/api/v1/subject/bindings/unlink",
            Some(json!({
                "binding_ref": own_ref,
                "acknowledged_consequence": "removes-last-sign-in",
            })),
        ),
    ] {
        assert_problem(
            &post_action(&world, path, &bob, "other-by-create-grant", body).await,
            StatusCode::UNAUTHORIZED,
            "subject-step-up-required",
        );
    }
    let (status, headers, created) = post_action(
        &world,
        GRANTS,
        &bob,
        "grant-confirmed",
        Some(create_body(&world, "owner-grant-confirm-001", 0)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    // Single use: the next grant needs its own confirmation.
    let bob = set_cookie_value(&headers, SESSION).unwrap();
    assert_problem(
        &post_action(
            &world,
            GRANTS,
            &bob,
            "grant-second",
            Some(create_body(&world, "owner-grant-confirm-002", 1)),
        )
        .await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
}
