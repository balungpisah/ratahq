//! Claim links, the person's own grants and disputes, and the membership `state` over HTTP.
//! Test builds hold every answer to the published contract; these tests make each of these
//! operations answer.

use ed25519_dalek::Signer as _;
use ratahq_service::{RegisterProviderRouteCommand, client_auth::AuthorizedWorkload};

use ratahq_test_idp::passkey::SoftwarePasskey;

use super::{
    passkeys::{confirmed, confirmed_link, person_with_passkey, start},
    *,
};
use crate::test_support::{base64url, signing_key};

pub(super) async fn enrol(world: &World, account: &str, key: &str) -> Value {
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

pub(super) async fn claim_link(
    world: &World,
    handle: &str,
    key: &str,
) -> (StatusCode, HeaderMap, Value) {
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
pub(super) async fn claim_token(world: &World, handle: &str, key: &str) -> Value {
    let (status, _, issued) = claim_link(world, handle, key).await;
    assert_eq!(status, StatusCode::OK, "{issued}");
    issued["result"]["claim_token"].clone()
}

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

/// What the test provider answers for `sub` now, and the nonce of it.
pub(super) fn signed_id_token(world: &World, sub: &str) -> (String, &'static str) {
    let at = world.clock.load(Ordering::SeqCst);
    let nonce = "nonce-0123456789abcdef";
    let part = |value: Value| base64url(value.to_string().as_bytes());
    let input = format!(
        "{}.{}",
        part(json!({"alg": "EdDSA", "kid": "test-idp-key-1"})),
        part(json!({
            "iss": world.idp.issuer(), "aud": CLIENT, "sub": sub,
            "iat": at, "exp": at + 300, "auth_time": at, "nonce": nonce,
        }))
    );
    let signature = signing_key(41).sign(input.as_bytes());
    let id_token = format!("{input}.{}", base64url(&signature.to_bytes()));
    (id_token, nonce)
}

/// A new person signs up through that route, then signs in over HTTP: their session. The world
/// must have no product route in the management application ([`ratahq_world`]).
pub(super) async fn signed_in_to_ratahq(world: &World) -> String {
    let at = world.clock.load(Ordering::SeqCst);
    register_core_route(world, MANAGEMENT_APPLICATION).await;
    let (id_token, nonce) = signed_id_token(world, "idp-sub-dana");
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
    let token = issued["result"]["claim_token"].clone();
    // The platform's own provider is not a RataHQ sign-in. The refusal leaves the link usable.
    let class = "subject-session-class-insufficient";
    for refused in [
        accept(&world, &bob, "claim-by-platform", &token).await,
        preview(&world, &bob, &token).await,
    ] {
        assert_problem(&refused, StatusCode::FORBIDDEN, class);
    }
    let (dana, mut phone) = person_with_passkey(&world).await;
    // Nor once a RataHQ route uses the same provider.
    assert_problem(
        &accept(&world, &bob, "claim-by-platform-later", &token).await,
        StatusCode::FORBIDDEN,
        class,
    );
    // Before agreeing the person sees which product it is, and what is missing.
    let (status, headers, seen) = preview(&world, &dana, &token).await;
    assert_eq!(status, StatusCode::OK, "{seen}");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(seen["application"], APP);
    assert_eq!(seen["recovery_codes_saved"], false);
    assert_eq!(
        seen["expires_at_unix_seconds"],
        issued["result"]["expires_at_unix_seconds"]
    );
    // It needs a confirmation with the passkey, and saved recovery codes.
    assert_problem(
        &accept(&world, &dana, "claim-unconfirmed", &token).await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
    // One for adding a sign-in links no account, and neither names one it does not concern.
    let dana = confirmed(&world, &dana, "link", &mut phone).await;
    assert_problem(
        &accept(&world, &dana, "claim-confirmed-otherwise", &token).await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
    for body in [
        json!({"action": "link-account"}),
        json!({"action": "link", "claim_token": token}),
    ] {
        assert_problem(
            &start(&world, &dana, body).await,
            StatusCode::BAD_REQUEST,
            "malformed-request",
        );
    }
    let dana = confirmed_link(&world, &dana, &token, &mut phone).await;
    let (status, refused) = begin_bound(
        &world,
        "/api/v1/subject/bindings/link",
        &dana,
        json!({"route": ROUTE}),
    )
    .await
    .unwrap_err();
    assert_eq!(
        (status, refused["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("subject-step-up-required"))
    );
    // Nor another account than the one the person saw.
    let other = enrol(&world, "member-other", "enrol-other").await;
    let other = other["membership_handle"].as_str().unwrap();
    let (_, _, for_other) = claim_link(&world, other, "claim-link-other").await;
    let other_token = &for_other["result"]["claim_token"];
    assert_problem(
        &accept(&world, &dana, "claim-other-account", other_token).await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
    assert_problem(
        &accept(&world, &dana, "claim-without-codes", &token).await,
        StatusCode::CONFLICT,
        "subject-recovery-codes-required",
    );
    let dana = with_codes(&world, &dana, &mut phone).await;
    let (_, _, seen) = preview(&world, &dana, &token).await;
    assert_eq!(seen["recovery_codes_saved"], true);
    let dana = confirmed_link(&world, &dana, &token, &mut phone).await;
    let (status, headers, accepted) = accept(&world, &dana, "claim-by-person", &token).await;
    assert_eq!(status, StatusCode::OK, "{accepted}");
    assert_eq!(accepted["result"]["membership_handle"], handle);
    assert_eq!(accepted["result"]["application"], APP);
    assert_eq!(accepted["result"]["state"], "claimed");
    assert_eq!(
        accepted["result"]["ceremony_id"],
        issued["result"]["ceremony_id"]
    );
    assert!(!accepted.to_string().contains("subject-dana"), "{accepted}");
    // The confirmation is used up with the session that carried it.
    assert_eq!(session(&world, &dana).await.0, StatusCode::UNAUTHORIZED);
    let dana = set_cookie_value(&headers, SESSION).unwrap();
    assert!(
        session(&world, &dana)
            .await
            .1
            .get("step_up_action")
            .is_none_or(Value::is_null)
    );
    // A lost answer: the same request again returns the same receipt. A new one is refused.
    let (status, _, repeated) = accept(&world, &dana, "claim-by-person", &token).await;
    assert_eq!(status, StatusCode::OK, "{repeated}");
    assert_eq!(repeated, accepted);
    let confirm = json!({"action": "link-account", "claim_token": token});
    for refused in [
        preview(&world, &dana, &token).await,
        start(&world, &dana, confirm).await,
    ] {
        assert_problem(&refused, StatusCode::UNAUTHORIZED, "invalid-token");
    }
    // She has her account there now. Another link says so before she confirms anything.
    let confirm = json!({"action": "link-account", "claim_token": other_token});
    for refused in [
        preview(&world, &dana, other_token).await,
        start(&world, &dana, confirm).await,
    ] {
        assert_problem(
            &refused,
            StatusCode::CONFLICT,
            "subject-account-already-held",
        );
        assert!(refused.2["detail"].as_str().unwrap().contains(APP));
    }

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

/// Linking ends the product's own sign-in, and what the product may do with its facts under the
/// permission given before. A copy from before the link must not bring that sign-in back.
#[tokio::test]
async fn linking_ends_the_products_sign_in_and_an_older_copy_does_not_bring_it_back() {
    let mut random = [0_u8; 8];
    getrandom::fill(&mut random).unwrap();
    let directory =
        std::env::temp_dir().join(format!("ratahq-claimed-{}", u64::from_le_bytes(random)));
    std::fs::create_dir(&directory).unwrap();
    let list = directory.join("removals.jsonl");

    let world = ratahq_world().await;
    {
        let mut service = world.service.lock().await;
        service.create_removals(&list).unwrap();
        service.settle_removals(&list).await.unwrap();
    }
    let member = enrol(&world, "member-to-claim", "enrol-claim").await;
    let handle = member["membership_handle"].as_str().unwrap().to_owned();
    let at = world.clock.load(Ordering::SeqCst);
    let (status, invitation, invited) =
        issue_invitation(&world.app, &world.consumer, &handle, "member", at).await;
    assert_eq!(status, StatusCode::OK, "{invited}");
    world.idp.set_subject("idp-sub-member");
    let before = signed_in(&world, APP, &invitation.unwrap()).await;
    // The permission the person gave in the product.
    let confirmed_grant = step_up(&world, &before, "create-grant").await;
    let (status, headers, created) = post_action(
        &world,
        "/api/v1/subject/grants",
        &confirmed_grant,
        "grant-before",
        Some(json!({
            "owner_presentation_grant_id": "grant-before-link-0001",
            "purpose": "living_record",
            "recipient": "example://room/one",
            "period": {"starts_at_unix_seconds": at - 100, "ends_at_unix_seconds": at + 1_000},
            "expected_consent_revision": 0,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let before = set_cookie_value(&headers, SESSION).unwrap();
    // What the product may show of its own facts under that permission.
    let path = format!(
        "/api/v1/passport/subjects/{handle}/projection\
         ?owner_presentation_grant_id=grant-before-link-0001&purpose=living_record\
         &recipient=example%3A%2F%2Froom%2Fone\
         &period_starts_at_unix_seconds={at}&period_ends_at_unix_seconds={at}"
    );
    let shown = async |world: &World| {
        let read = request("GET", &path, Body::empty(), Some(&world.consumer));
        send(&world.app, read).await
    };
    let (status, _, body) = shown(&world).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let older = world.store.detached_copy_for_test();

    let token = claim_token(&world, &handle, "claim-link").await;
    let (dana, _) = ready_to_link(&world, &token).await;
    let (status, _, accepted) = accept(&world, &dana, "claim-by-person", &token).await;
    assert_eq!(status, StatusCode::OK, "{accepted}");
    let text = std::fs::read_to_string(&list).unwrap();
    assert_eq!(text.lines().count(), 2, "the header and the link");
    assert!(!text.contains("dana") && !text.contains(&handle), "{text}");

    let stays_out = async |world: &World| {
        assert_eq!(session(world, &before).await.0, StatusCode::UNAUTHORIZED);
        world.idp.set_subject("idp-sub-member");
        assert_eq!(login(world, APP).await.1, None);
        // The product cannot invite anybody in either, while its own data access goes on.
        let (status, _, refused) =
            issue_invitation(&world.app, &world.consumer, &handle, "member-again", at).await;
        assert_eq!(
            (status, refused["code"].as_str()),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                Some("membership-not-admitted")
            )
        );
        let read = request(
            "GET",
            &format!("/api/v1/memberships/{handle}"),
            Body::empty(),
            Some(&world.consumer),
        );
        assert_eq!(send(&world.app, read).await.0, StatusCode::OK);
        let (status, _, refused) = shown(world).await;
        assert_eq!(
            (status, refused["code"].as_str()),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                Some("owner-presentation-refused")
            )
        );
    };
    stays_out(&world).await;

    let (world, settled) = served_from(world, older.detached_copy_for_test(), Some(&list)).await;
    assert_eq!(
        (settled.links_applied, settled.not_present, settled.appended),
        (1, 0, 0)
    );
    stays_out(&world).await;
    // Only the end of that sign-in came back, not the link: the person makes it again.
    let member = enrol(&world, "member-to-claim", "enrol-again").await;
    assert_eq!(member["state"], "unclaimed");
    // The next start has nothing to do.
    let store = world.store.clone();
    let (_, settled) = served_from(world, store, Some(&list)).await;
    assert_eq!((settled.links_applied, settled.appended), (0, 0));
    std::fs::remove_dir_all(&directory).unwrap();
}

/// After a link the product permits itself nothing about the account, whatever it did before.
#[tokio::test]
async fn a_product_gives_itself_no_permission_on_a_linked_account() {
    let world = ratahq_world().await;
    let at = world.clock.load(Ordering::SeqCst);
    let member = enrol(&world, "member-to-claim", "enrol-claim").await;
    let handle = member["membership_handle"].as_str().unwrap().to_owned();
    let granting = async |path: &str, grant: &str, key: &str, terms: Value| {
        let mut asked = command_request(
            &format!("/api/v1/passport/grants{path}"),
            terms,
            &world.consumer,
            &format!("{key:_<28}"),
        );
        asked
            .headers_mut()
            .insert("owner-presentation-grant-id", grant.parse().unwrap());
        send(&world.app, asked).await
    };
    let first = "grant-before-link-0001";
    let to = |command: &str| format!("/{first}/{command}");
    let terms = |ends_at: u64, revision: u64| {
        json!({
            "subject": handle,
            "purpose": "living_record",
            "recipient": "example://room/one",
            "period_starts_at_unix_seconds": at - 100,
            "period_ends_at_unix_seconds": ends_at,
            "expected_consent_revision": revision,
        })
    };
    let mut revision = 0;
    for grant in [first, "grant-before-link-0002"] {
        let (status, _, body) = granting("", grant, grant, terms(at + 1_000, revision)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        revision = body["result"]["consent_revision"].as_u64().unwrap();
    }

    let token = claim_token(&world, &handle, "claim-link").await;
    let (dana, _) = ready_to_link(&world, &token).await;
    let (status, _, body) = accept(&world, &dana, "claim-by-person", &token).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    for (path, grant) in [
        (String::new(), "grant-after-the-link-0001"),
        (to("supersede"), first),
    ] {
        let asked = granting(&path, grant, "after-link", terms(at + 2_000, revision)).await;
        assert_problem(
            &asked,
            StatusCode::FORBIDDEN,
            "owner-presentation-needs-person",
        );
    }
    // Giving some or all of it up stays possible.
    let narrower = json!({
        "subject": handle,
        "period_starts_at_unix_seconds": at,
        "period_ends_at_unix_seconds": at + 500,
        "expected_consent_revision": revision,
    });
    let (status, _, body) = granting(&to("narrow"), first, "narrow-after", narrower).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let revision = body["result"]["consent_revision"].as_u64().unwrap();
    let withdrawal = json!({"subject": handle, "expected_consent_revision": revision});
    let (status, _, body) = granting(&to("withdraw"), first, "withdraw-after", withdrawal).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

/// A link the list could not take in stops the process, and its next start lists it.
#[tokio::test]
async fn a_link_that_is_not_listed_stops_the_service() {
    let mut random = [0_u8; 8];
    getrandom::fill(&mut random).unwrap();
    let directory =
        std::env::temp_dir().join(format!("ratahq-unlinked-{}", u64::from_le_bytes(random)));
    std::fs::create_dir(&directory).unwrap();
    let list = directory.join("removals.jsonl");
    let world = ratahq_world().await;
    let health = {
        let mut service = world.service.lock().await;
        service.create_removals(&list).unwrap();
        service.settle_removals(&list).await.unwrap();
        service.health()
    };
    let member = enrol(&world, "member-to-claim", "enrol-claim").await;
    let handle = member["membership_handle"].as_str().unwrap().to_owned();
    let token = claim_token(&world, &handle, "claim-link").await;
    let (dana, _) = ready_to_link(&world, &token).await;
    let whole = std::fs::read(&list).unwrap();
    std::fs::write(&list, b"").unwrap();
    let (status, _, _) = accept(&world, &dana, "claim-by-person", &token).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(health.status(), ratahq_service::PersistenceStatus::Poisoned);

    std::fs::write(&list, whole).unwrap();
    let store = world.store.clone();
    let (_, settled) = served_from(world, store, Some(&list)).await;
    assert_eq!((settled.listed, settled.appended), (1, 1));
    std::fs::remove_dir_all(&directory).unwrap();
}

/// A person signed in to RataHQ who has saved recovery codes and confirmed the link `token`.
pub(super) async fn ready_to_link(world: &World, token: &Value) -> (String, SoftwarePasskey) {
    let (cookie, mut phone) = person_with_passkey(world).await;
    let cookie = with_codes(world, &cookie, &mut phone).await;
    let cookie = confirmed_link(world, &cookie, token, &mut phone).await;
    (cookie, phone)
}

async fn with_codes(world: &World, cookie: &str, phone: &mut SoftwarePasskey) -> String {
    let cookie = confirmed(world, cookie, "recovery-codes", phone).await;
    let path = "/api/v1/subject/recovery-codes";
    let (status, headers, body) = post_action(world, path, &cookie, "save-codes", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    set_cookie_value(&headers, SESSION).unwrap()
}

async fn preview(world: &World, cookie: &str, token: &Value) -> (StatusCode, HeaderMap, Value) {
    let csrf = csrf_of(world, cookie).await;
    let path = "/api/v1/subject/claims/preview";
    let body = Some(json!({ "claim_token": token }));
    subject_call(world, "POST", path, cookie, Some(&csrf), None, body).await
}

pub(super) async fn accept(
    world: &World,
    cookie: &str,
    key: &str,
    token: &Value,
) -> (StatusCode, HeaderMap, Value) {
    let path = "/api/v1/subject/claims/accept";
    let body = Some(json!({ "claim_token": token }));
    post_action(world, path, cookie, key, body).await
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

/// Bob's claims in one story: what the application does and what Bob does, each with the answer.
struct DisputedClaims<'a> {
    world: &'a World,
    handle: String,
    bob: String,
    at: u64,
}

impl DisputedClaims<'_> {
    async fn put(&self, id: &str) {
        submit(
            self.world,
            claim(
                id,
                &self.handle,
                self.at,
                ContributionSensitivity::MemberVisible,
            ),
        )
        .await;
    }

    /// The application changes a claim. The answer is its state, or the code of the refusal.
    async fn change(&self, id: &str, kind: ContributionLifecycleKind, by: Option<&str>) -> String {
        let event = format!("{kind:?}-{id}-{}", by.unwrap_or("none"));
        self.change_as(event, id, kind, by).await
    }

    async fn change_as(
        &self,
        event: String,
        id: &str,
        kind: ContributionLifecycleKind,
        by: Option<&str>,
    ) -> String {
        let command = SubmitLifecycleEventCommand {
            idempotency_key: format!("{event:_<60}"),
            created_at_unix_seconds: self.at,
            expected_participation_epoch: 1,
            event: ContributionLifecycleEvent {
                event_id: event,
                target_claim_id: id.to_owned(),
                kind,
                actor: "actor-platform".to_owned(),
                reason: "the application changes its claim".to_owned(),
                occurred_at_unix_seconds: self.at,
                replacement_claim_id: by.map(str::to_owned),
            },
        };
        let mut service = self.world.service.lock().await;
        match service
            .submit_contribution_lifecycle_event(&self.world.consumer, command, self.at)
            .await
        {
            Ok(view) => serde_json::to_value(view.result.state).unwrap(),
            Err(ratahq_service::ServiceError::ConsumerRefused { code, .. }) => json!(code),
            Err(other) => panic!("{other}"),
        }
        .as_str()
        .unwrap()
        .to_owned()
    }

    async fn contest(&self, id: &str, key: &str) -> (StatusCode, HeaderMap, Value) {
        let path = format!("/api/v1/subject/claims/{id}/contest");
        post_action(self.world, &path, &self.bob, key, Some(json!({}))).await
    }

    /// What Bob's page shows of one claim: its state, whether it is final and whether it was
    /// disputed.
    async fn shown(&self, id: &str) -> (String, bool, bool) {
        let (_, view) = record(self.world, &self.bob).await;
        let claims = &view["memberships"][0]["projection"]["claims"];
        let claim = claims
            .as_array()
            .unwrap()
            .iter()
            .find(|claim| claim["claim_id"] == id)
            .unwrap();
        (
            claim["state"].as_str().unwrap().to_owned(),
            claim["finalized"].as_bool().unwrap(),
            claim["disputed"] == true,
        )
    }

    async fn counts(&self) -> Value {
        let (_, view) = record(self.world, &self.bob).await;
        view["memberships"][0]["projection"]["counts_by_type"]["test:affirmation/v1"].clone()
    }

    async fn dispute_state(&self, id: &str) -> Value {
        let path = format!("/api/v1/contribution/claims/{id}/dispute-state");
        let read = request("GET", &path, Body::empty(), Some(&self.world.consumer));
        send(&self.world.app, read).await.2
    }
}

async fn disputed_claims(world: &World) -> DisputedClaims<'_> {
    let (handle, invitation) = world.invitations[0].clone();
    DisputedClaims {
        world,
        handle,
        bob: signed_in(world, APP, &invitation).await,
        at: world.clock.load(Ordering::SeqCst),
    }
}

/// "Final" means that the application no longer changes the claim. The person can still dispute
/// it, and a disputed claim cannot be made final.
#[tokio::test]
async fn a_person_disputes_a_final_claim_and_a_disputed_claim_is_never_made_final() {
    use ContributionLifecycleKind::{
        Correction, Dispute, Finality, Revocation, Supersession, Withdrawal,
    };
    const REFUSED: &str = "lifecycle-transition-invalid";
    let world = world().await;
    let claims = disputed_claims(&world).await;

    claims.put("final-first").await;
    assert_eq!(claims.change("final-first", Finality, None).await, "final");
    assert_eq!(
        claims.shown("final-first").await,
        ("final".to_owned(), true, false)
    );
    // The application has finished with it, so it files no dispute about it either.
    assert_eq!(claims.change("final-first", Dispute, None).await, REFUSED);
    let (status, _, receipt) = claims.contest("final-first", "contest-final").await;
    assert_eq!(status, StatusCode::OK, "{receipt}");
    assert_eq!(receipt["result"]["state"], "disputed");
    assert_eq!(
        claims.shown("final-first").await,
        ("disputed".to_owned(), true, true)
    );
    assert_eq!(claims.counts().await, json!({"active": 0, "disputed": 1}));
    assert_problem(
        &claims.contest("final-first", "contest-final-again").await,
        StatusCode::UNPROCESSABLE_ENTITY,
        REFUSED,
    );
    // Taking its own disputed claim back is all that the application may still do with it, once.
    claims.put("correct").await;
    for (kind, by) in [
        (Correction, None),
        (Supersession, Some("correct")),
        (Finality, None),
    ] {
        let event = format!("disputed-{kind:?}");
        let answer = claims.change_as(event, "final-first", kind, by).await;
        assert_eq!(answer, REFUSED, "{kind:?}");
    }
    assert_eq!(
        claims.change("final-first", Withdrawal, None).await,
        "withdrawn"
    );
    assert_eq!(
        claims.shown("final-first").await,
        ("withdrawn".to_owned(), true, true)
    );
    for (kind, by) in [
        (Withdrawal, None),
        (Revocation, None),
        (Supersession, Some("correct")),
    ] {
        let event = format!("late-{kind:?}");
        let answer = claims.change_as(event, "final-first", kind, by).await;
        assert_eq!(answer, REFUSED, "{kind:?}");
    }
    assert_problem(
        &claims
            .contest("final-first", "contest-withdrawn-final")
            .await,
        StatusCode::UNPROCESSABLE_ENTITY,
        REFUSED,
    );

    claims.put("disputed-first").await;
    let (status, ..) = claims.contest("disputed-first", "contest-first").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        claims.change("disputed-first", Finality, None).await,
        REFUSED
    );
    // The application may take its own claim back, and the page still says that it was disputed.
    assert_eq!(
        claims.change("disputed-first", Withdrawal, None).await,
        "withdrawn"
    );
    assert_eq!(
        claims.shown("disputed-first").await,
        ("withdrawn".to_owned(), false, true)
    );
    // Nobody has settled the dispute yet, so the claim is not closed for good either.
    assert_eq!(
        claims.change("disputed-first", Finality, None).await,
        REFUSED
    );
    let state = claims.dispute_state("disputed-first").await;
    assert_eq!(
        (&state["state"], &state["disputed"]),
        (&json!("withdrawn"), &json!(true))
    );
    assert_eq!(state["lifecycle_event_ids"].as_array().unwrap().len(), 2);

    // A claim that Bob's application withdrew does not come back into view by a dispute.
    claims.put("withdrawn-final").await;
    claims.change("withdrawn-final", Withdrawal, None).await;
    assert_eq!(
        claims.change("withdrawn-final", Finality, None).await,
        "withdrawn"
    );
    assert_problem(
        &claims.contest("withdrawn-final", "contest-withdrawn").await,
        StatusCode::UNPROCESSABLE_ENTITY,
        REFUSED,
    );
}

/// Whatever the application does to a disputed claim first, its replacement is held as disputed.
#[tokio::test]
async fn what_replaces_a_disputed_claim_stays_disputed() {
    use ContributionLifecycleKind::{
        Correction, Expiry, Finality, Revocation, Supersession, Withdrawal,
    };
    const REFUSED: &str = "lifecycle-transition-invalid";
    let world = world().await;
    let claims = disputed_claims(&world).await;
    let mut held = 0;
    for before in [
        None,
        Some(Withdrawal),
        Some(Correction),
        Some(Revocation),
        Some(Expiry),
    ] {
        for final_replacement in [false, true] {
            let name = format!("{before:?}-{final_replacement}").replace(['(', ')'], "-");
            let [old, new, next] = ["old", "new", "next"].map(|part| format!("{part}-{name}"));
            for id in [&old, &new, &next] {
                claims.put(id).await;
            }
            let (status, ..) = claims.contest(&old, &format!("contest-{name}")).await;
            assert_eq!(status, StatusCode::OK);
            if let Some(kind) = before {
                claims.change(&old, kind, None).await;
            }
            let (state, _, _) = claims.shown(&old).await;
            // The application no longer changes a final claim, so it cannot set one aside like this.
            let holder = if final_replacement {
                assert_eq!(claims.change(&new, Finality, None).await, "final");
                assert_eq!(
                    claims.change(&old, Supersession, Some(&new)).await,
                    REFUSED,
                    "{name}"
                );
                assert_eq!(
                    claims.shown(&new).await,
                    ("final".to_owned(), true, false),
                    "{name}"
                );
                assert_eq!(claims.shown(&old).await, (state, false, true), "{name}");
                &next
            } else {
                &new
            };
            assert_eq!(
                claims.change(&old, Supersession, Some(holder)).await,
                "superseded"
            );
            held += 1;
            assert_eq!(
                claims.shown(&old).await,
                ("superseded".to_owned(), false, true),
                "{name}"
            );
            assert_eq!(
                claims.shown(holder).await,
                ("disputed".to_owned(), false, true),
                "{name}"
            );
            // The event that held it is part of its own history too.
            assert_eq!(
                claims.dispute_state(holder).await["lifecycle_event_ids"]
                    .as_array()
                    .unwrap()
                    .last()
                    .unwrap(),
                &json!(format!("Supersession-{old}-{holder}"))
            );
            // Through a chain it is the same.
            if !final_replacement {
                assert_eq!(
                    claims.change(&new, Supersession, Some(&next)).await,
                    "superseded"
                );
                assert_eq!(
                    claims.shown(&next).await,
                    ("disputed".to_owned(), false, true),
                    "{name}"
                );
            }
        }
    }
    // The final claims that were refused as a replacement count as before.
    assert_eq!(
        claims.counts().await,
        json!({"active": held / 2, "disputed": held})
    );

    // Without a dispute a replacement counts, as before.
    claims.put("plain-old").await;
    claims.put("plain-new").await;
    claims
        .change("plain-old", Supersession, Some("plain-new"))
        .await;
    assert_eq!(
        claims.shown("plain-new").await,
        ("active".to_owned(), false, false)
    );
    assert_ne!(claims.dispute_state("plain-new").await["disputed"], true);
}

/// The application cannot reach a final claim, or get past a dispute, through a second claim.
#[tokio::test]
async fn no_second_claim_leads_past_a_final_claim_or_a_dispute() {
    use ContributionLifecycleKind::{Dispute, Finality, Supersession, Withdrawal};
    const REFUSED: &str = "lifecycle-transition-invalid";
    let world = world().await;
    let claims = disputed_claims(&world).await;

    // Bob did nothing. The application disputes a helper of its own and replaces it.
    claims.put("good").await;
    claims.put("helper").await;
    assert_eq!(claims.change("good", Finality, None).await, "final");
    assert_eq!(claims.change("helper", Dispute, None).await, "disputed");
    assert_eq!(
        claims.change("helper", Supersession, Some("good")).await,
        REFUSED
    );
    assert_eq!(
        claims.shown("good").await,
        ("final".to_owned(), true, false)
    );
    assert_eq!(claims.change("good", Withdrawal, None).await, REFUSED);

    // A claim is replaced once. What comes next replaces the replacement, which Bob disputed.
    for id in ["first", "second", "third"] {
        claims.put(id).await;
    }
    assert_eq!(
        claims.change("first", Supersession, Some("second")).await,
        "superseded"
    );
    assert_eq!(
        claims.contest("second", "contest-second").await.0,
        StatusCode::OK
    );
    assert_eq!(
        claims.change("first", Supersession, Some("third")).await,
        REFUSED
    );
    assert_eq!(claims.change("first", Withdrawal, None).await, "withdrawn");
    assert_eq!(
        claims.change("first", Supersession, Some("third")).await,
        REFUSED
    );
    assert_eq!(
        claims.change("second", Supersession, Some("third")).await,
        "superseded"
    );
    assert_eq!(
        claims.shown("third").await,
        ("disputed".to_owned(), false, true)
    );
}
