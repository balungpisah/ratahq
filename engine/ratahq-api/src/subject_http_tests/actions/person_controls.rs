//! Claim links, the person's own grants and disputes, and the membership `state` over HTTP.
//! Test builds hold every answer to the published contract; these tests make each of these
//! operations answer.

use ed25519_dalek::Signer as _;
use ratahq_service::{RegisterProviderRouteCommand, client_auth::AuthorizedWorkload};

use super::*;
use crate::test_support::{base64url, signing_key};

async fn enrol(world: &World, account: &str, key: &str) -> Value {
    let (status, _, body) = send(
        &world.app,
        command_request(
            "/api/v1/memberships",
            json!({"account_ref": account}),
            &world.consumer,
            &format!("{key:_<28}"),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["result"].clone()
}

async fn claim_link(world: &World, handle: &str, key: &str) -> (StatusCode, HeaderMap, Value) {
    let mut link = request(
        "POST",
        &format!("/api/v1/memberships/{handle}/claim-links"),
        Body::empty(),
        Some(&world.consumer),
    );
    link.headers_mut()
        .insert("idempotency-key", format!("{key:_<28}").parse().unwrap());
    send(&world.app, link).await
}

/// Make the test provider a RataHQ sign-in route of `application`.
async fn register_core_route(world: &World, application: &str) {
    let at = world.clock.load(Ordering::SeqCst);
    let manager = AuthorizedWorkload {
        client_id: "client-http-management".to_owned(),
        workload_id: "workload-http-management".to_owned(),
        application_id: MANAGEMENT_APPLICATION.to_owned(),
        tenant_id: TENANT.to_owned(),
        environment: "production".to_owned(),
        audience: "ratahq-consumer-api".to_owned(),
        purpose: "management".to_owned(),
        scope: "management-onboard".to_owned(),
    };
    let command: RegisterProviderRouteCommand = serde_json::from_value(json!({
        "idempotency_key": "core-route-registration-key",
        "created_at_unix_seconds": at,
        "application": application,
        "route": ROUTE,
        "issuer": world.idp.issuer(),
        "client_id": CLIENT,
        "redirect_uri": CALLBACK,
        "authorization_endpoint": world.idp.authorization_endpoint(),
        "token_endpoint": world.idp.token_endpoint(),
        "namespace_scope_kind": "application",
        "namespace_version": "v1",
        "keys": [world.idp.pinned_key()],
    }))
    .unwrap();
    world
        .service
        .lock()
        .await
        .commit(move |owner| owner.register_core_provider_route_for_test(&manager, &command))
        .await
        .unwrap();
}

/// A new person signs up through that route, then signs in over HTTP: their session. The world
/// must have no product route in the management application ([`ratahq_world`]).
pub(super) async fn signed_in_to_ratahq(world: &World) -> String {
    let at = world.clock.load(Ordering::SeqCst);
    register_core_route(world, MANAGEMENT_APPLICATION).await;
    let nonce = "nonce-0123456789abcdef";
    let part = |value: Value| base64url(value.to_string().as_bytes());
    let input = format!(
        "{}.{}",
        part(json!({"alg": "EdDSA", "kid": "test-idp-key-1"})),
        part(json!({
            "iss": world.idp.issuer(), "aud": CLIENT, "sub": "idp-sub-dana",
            "iat": at, "exp": at + 300, "auth_time": at, "nonce": nonce,
        }))
    );
    let signature = signing_key(41).sign(input.as_bytes());
    let id_token = format!("{input}.{}", base64url(&signature.to_bytes()));
    world
        .service
        .lock()
        .await
        .commit(move |owner| {
            owner.sign_up_through_core_route_for_test(
                (MANAGEMENT_APPLICATION, ROUTE),
                "subject-dana",
                (&id_token, nonce),
                at,
            )
        })
        .await
        .unwrap();
    world.idp.set_subject("idp-sub-dana");
    let (outcome, cookie) = login(world, MANAGEMENT_APPLICATION).await;
    assert_eq!(outcome, "/me?signin=ok");
    cookie.unwrap()
}

#[tokio::test]
async fn an_operator_declared_membership_says_so_to_its_platform() {
    let world = world().await;
    let (bob_handle, _) = world.invitations[0].clone();
    let (status, _, read) = send(
        &world.app,
        request(
            "GET",
            &format!("/api/v1/memberships/{bob_handle}"),
            Body::empty(),
            Some(&world.consumer),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(
        read["result"],
        json!({"membership_handle": bob_handle, "state": "operator-declared", "lifecycle": "active"})
    );
    // Enrolling the account the operator already set up reports the membership it has.
    assert_eq!(
        enrol(&world, "user-subject-bob", "enrol-bob").await,
        json!({"membership_handle": bob_handle, "state": "operator-declared", "created": false})
    );
}

#[tokio::test]
async fn a_claim_link_is_accepted_only_from_a_ratahq_sign_in_and_keeps_the_handle() {
    let world = ratahq_world().await;
    let member = enrol(&world, "member-to-claim", "enrol-claim").await;
    assert_eq!(member["state"], "unclaimed");
    let handle = member["membership_handle"].as_str().unwrap().to_owned();
    let (_, bob_invitation) = world.invitations[0].clone();
    let bob = signed_in(&world, APP, &bob_invitation).await;

    let (status, _, issued) = claim_link(&world, &handle, "claim-link").await;
    assert_eq!(status, StatusCode::OK, "{issued}");
    assert_eq!(issued["result"]["membership_handle"], handle);
    let accept = async |session: &str, key: &str| {
        post_action(
            &world,
            "/api/v1/subject/claims/accept",
            session,
            key,
            Some(json!({"claim_token": issued["result"]["claim_token"]})),
        )
        .await
    };
    // The platform's own provider is not a RataHQ sign-in. The refusal leaves the link usable.
    assert_problem(
        &accept(&bob, "claim-by-platform").await,
        StatusCode::FORBIDDEN,
        "subject-session-class-insufficient",
    );
    let dana = signed_in_to_ratahq(&world).await;
    // Nor once a RataHQ route uses the same provider.
    assert_problem(
        &accept(&bob, "claim-by-platform-later").await,
        StatusCode::FORBIDDEN,
        "subject-session-class-insufficient",
    );
    let (status, _, accepted) = accept(&dana, "claim-by-person").await;
    assert_eq!(status, StatusCode::OK, "{accepted}");
    assert_eq!(accepted["result"]["membership_handle"], handle);
    assert_eq!(accepted["result"]["application"], APP);
    assert_eq!(accepted["result"]["state"], "claimed");
    assert_eq!(
        accepted["result"]["ceremony_id"],
        issued["result"]["ceremony_id"]
    );
    assert!(!accepted.to_string().contains("subject-dana"), "{accepted}");
    // A lost answer: the same request again returns the same receipt. A new one is refused.
    let (status, _, repeated) = accept(&dana, "claim-by-person").await;
    assert_eq!(status, StatusCode::OK, "{repeated}");
    assert_eq!(repeated, accepted);
    assert_problem(
        &accept(&dana, "claim-second-time").await,
        StatusCode::UNAUTHORIZED,
        "invalid-token",
    );

    let again = enrol(&world, "member-to-claim", "enrol-claimed").await;
    assert_eq!(
        again,
        json!({"membership_handle": handle, "state": "claimed", "created": false})
    );
    assert_problem(
        &claim_link(&world, &handle, "claim-again").await,
        StatusCode::UNPROCESSABLE_ENTITY,
        "membership-not-admitted",
    );
}

/// A claim gives the membership its person's subject. The person leaves it; a copy from before the
/// claim knows it under the subject its platform had declared, and must end it all the same.
#[tokio::test]
async fn a_claimed_membership_that_was_left_stays_gone_in_a_copy_from_before_the_claim() {
    let mut random = [0_u8; 8];
    getrandom::fill(&mut random).unwrap();
    let directory =
        std::env::temp_dir().join(format!("ratahq-claimed-{}", u64::from_le_bytes(random)));
    std::fs::create_dir(&directory).unwrap();
    let list = directory.join("removals.jsonl");

    let world = ratahq_world().await;
    world.service.lock().await.create_removals(&list).unwrap();
    world
        .service
        .lock()
        .await
        .settle_removals(&list)
        .await
        .unwrap();
    let member = enrol(&world, "member-to-claim", "enrol-claim").await;
    let handle = member["membership_handle"].as_str().unwrap().to_owned();
    let (status, invitation, invited) = issue_invitation(
        &world.app,
        &world.consumer,
        &handle,
        "member",
        world.clock.load(Ordering::SeqCst),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{invited}");
    world.idp.set_subject("idp-sub-member");
    let before = signed_in(&world, APP, &invitation.unwrap()).await;

    let older = world.store.detached_copy_for_test();

    let claimant = signed_in_to_ratahq(&world).await;
    let (status, _, issued) = claim_link(&world, &handle, "claim-link").await;
    assert_eq!(status, StatusCode::OK, "{issued}");
    let (status, _, accepted) = post_action(
        &world,
        "/api/v1/subject/claims/accept",
        &claimant,
        "claim-by-person",
        Some(json!({"claim_token": issued["result"]["claim_token"]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{accepted}");
    world.idp.set_subject("idp-sub-member");
    let (outcome, member) = login(&world, APP).await;
    assert_eq!(outcome, "/me?signin=ok");
    let member = step_up(&world, &member.unwrap(), "leave").await;
    let (status, _, left) = leave(&world, &member, "member-leaves").await;
    assert_eq!(status, StatusCode::OK, "{left}");

    let (world, settled) = served_from(world, older, Some(&list)).await;
    assert_eq!(
        (
            settled.departures_applied,
            settled.not_present,
            settled.appended
        ),
        (1, 0, 0)
    );
    assert_eq!(session(&world, &before).await.0, StatusCode::UNAUTHORIZED);
    std::fs::remove_dir_all(&directory).unwrap();
}

async fn grants(world: &World, cookie: &str) -> Value {
    let (status, _, body) = subject_call(
        world,
        "GET",
        "/api/v1/subject/grants",
        cookie,
        None,
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

#[tokio::test]
async fn a_person_creates_narrows_and_withdraws_their_own_grant() {
    let world = world().await;
    let (bob_handle, bob_invitation) = world.invitations[0].clone();
    let at = world.clock.load(Ordering::SeqCst);
    let bob = signed_in(&world, APP, &bob_invitation).await;
    assert_eq!(
        grants(&world, &bob).await,
        json!({"consent_revision": 0, "grants": []})
    );
    let grant = "person-made-grant-0001";
    let create = json!({
        "owner_presentation_grant_id": grant,
        "purpose": "living_record",
        "recipient": "example://room/one",
        "period": {"starts_at_unix_seconds": at - 100, "ends_at_unix_seconds": at + 1_000},
        "expected_consent_revision": 0,
    });
    assert_problem(
        &post_action(
            &world,
            "/api/v1/subject/grants",
            &bob,
            "grant-plain",
            Some(create.clone()),
        )
        .await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
    let bob = step_up(&world, &bob, "create-grant").await;
    let (status, headers, created) = post_action(
        &world,
        "/api/v1/subject/grants",
        &bob,
        "grant-create",
        Some(create),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    assert_eq!(created["result"]["subject"], bob_handle);
    assert_eq!(created["result"]["consent_revision"], 1);
    let bob = set_cookie_value(&headers, SESSION).unwrap();
    assert_eq!(grants(&world, &bob).await["consent_revision"], 1);

    let shorter = json!({"starts_at_unix_seconds": at - 50, "ends_at_unix_seconds": at + 500});
    let (status, _, narrowed) = post_action(
        &world,
        &format!("/api/v1/subject/grants/{grant}/narrow"),
        &bob,
        "grant-narrow",
        Some(json!({"period": shorter, "expected_consent_revision": 1})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{narrowed}");
    assert_eq!(narrowed["result"]["period"], shorter);
    assert_eq!(narrowed["result"]["consent_revision"], 2);

    let path = format!("/api/v1/subject/grants/{grant}/withdraw");
    assert_problem(
        &post_action(
            &world,
            &path,
            &bob,
            "grant-withdraw-stale",
            Some(json!({"expected_consent_revision": 1})),
        )
        .await,
        StatusCode::CONFLICT,
        "owner-presentation-revision",
    );
    let (status, _, withdrawn) = post_action(
        &world,
        &path,
        &bob,
        "grant-withdraw",
        Some(json!({"expected_consent_revision": 2})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{withdrawn}");
    assert_eq!(withdrawn["result"]["consent_revision"], 3);
    assert_eq!(
        grants(&world, &bob).await,
        json!({"consent_revision": 3, "grants": []})
    );
}

#[tokio::test]
async fn a_person_pages_their_record_and_disputes_a_claim_about_themselves() {
    let world = world().await;
    let (bob_handle, bob_invitation) = world.invitations[0].clone();
    let at = world.clock.load(Ordering::SeqCst);
    for id in ["claim-page-one", "claim-page-two"] {
        submit(
            &world,
            claim(id, &bob_handle, at, ContributionSensitivity::MemberVisible),
        )
        .await;
    }
    let bob = signed_in(&world, APP, &bob_invitation).await;
    let page = async |query: &str| {
        let path = format!("/api/v1/subject/record{query}");
        subject_call(&world, "GET", &path, &bob, None, None, None).await
    };
    let (status, _, first) = page("?limit=1").await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let first = &first["memberships"][0]["projection"];
    assert_eq!(first["truncated"], true);
    let cursor = first["next_cursor"].as_str().unwrap();
    let (status, _, last) = page(&format!("?limit=1&after_claim_id={cursor}")).await;
    assert_eq!(status, StatusCode::OK, "{last}");
    let last = &last["memberships"][0]["projection"];
    assert_eq!(last["truncated"], false);
    assert!(last.get("next_cursor").is_none(), "{last}");
    assert_ne!(
        first["claims"][0]["claim_id"],
        last["claims"][0]["claim_id"]
    );
    for malformed in ["?limit=many", "?page=2"] {
        assert_problem(
            &page(malformed).await,
            StatusCode::BAD_REQUEST,
            "malformed-request",
        );
    }

    let contest = async |claim_id: &str, key: &str, body: Value| {
        let path = format!("/api/v1/subject/claims/{claim_id}/contest");
        post_action(&world, &path, &bob, key, Some(body)).await
    };
    let (status, _, disputed) = contest(
        "claim-page-one",
        "contest-one",
        json!({"reason": "That was someone else."}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{disputed}");
    let (status, _, disputed) = contest("claim-page-two", "contest-two", json!({})).await;
    assert_eq!(status, StatusCode::OK, "{disputed}");
    assert_problem(
        &contest("claim-of-nobody", "contest-none", json!({})).await,
        StatusCode::NOT_FOUND,
        "claim-not-found",
    );
    let (_, view) = record(&world, &bob).await;
    assert_eq!(
        view["memberships"][0]["projection"]["counts_by_type"]["test:affirmation/v1"],
        json!({"active": 0, "disputed": 2})
    );
}
