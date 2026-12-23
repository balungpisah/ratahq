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
    let bob = step_up(&world, &bob, "link").await;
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
