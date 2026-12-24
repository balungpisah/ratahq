//! Passkeys of the RataHQ account over HTTP, with a passkey made in software and the test clock.
//! The first one is added after a provider sign-in, which only test builds allow.

use ratahq_test_idp::passkey::SoftwarePasskey;

use super::{person_controls::register_core_route, *};
use crate::passport_concurrency::GatedStore;

const LIST: &str = "/api/v1/subject/passkeys";
const CONFIRMATION: &str = "/api/v1/subject/passkeys/confirmation";
const HOURS_72: u64 = 72 * 60 * 60;

type Answer = (StatusCode, HeaderMap, Value);

/// A person signed in to RataHQ itself.
async fn person(world: &World) -> String {
    let (_, invitation) = world.invitations[1].clone();
    world.idp.set_subject("idp-sub-carol");
    let cookie = signed_in(world, MANAGEMENT_APPLICATION, &invitation).await;
    register_core_route(world, MANAGEMENT_APPLICATION).await;
    cookie
}

async fn signed_in_again(world: &World) -> String {
    let (outcome, cookie) = login(world, MANAGEMENT_APPLICATION).await;
    assert_eq!(outcome, "/me?signin=ok");
    cookie.unwrap()
}

async fn call(world: &World, path: &str, cookie: &str, body: Option<Value>) -> Answer {
    let csrf = csrf_of(world, cookie).await;
    subject_call(world, "POST", path, cookie, Some(&csrf), None, body).await
}

async fn listed(world: &World, cookie: &str) -> Vec<Value> {
    let (status, _, body) = subject_call(world, "GET", LIST, cookie, None, None, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["passkeys"].as_array().unwrap().clone()
}

async fn start_confirming(world: &World, cookie: &str, action: &str) -> Answer {
    let path = format!("{CONFIRMATION}/start");
    call(world, &path, cookie, Some(json!({ "action": action }))).await
}

/// Confirm `action` with the passkey: the whole answer.
async fn confirming(
    world: &World,
    cookie: &str,
    action: &str,
    passkey: &mut SoftwarePasskey,
) -> Answer {
    let (status, _, begun) = start_confirming(world, cookie, action).await;
    assert_eq!(status, StatusCode::OK, "{begun}");
    let credential = passkey.get(&begun["options"]);
    call(
        world,
        CONFIRMATION,
        cookie,
        Some(json!({"ceremony": begun["ceremony"], "credential": credential})),
    )
    .await
}

/// The rotated session after a confirmation that worked.
async fn confirmed(
    world: &World,
    cookie: &str,
    action: &str,
    passkey: &mut SoftwarePasskey,
) -> String {
    let (status, headers, body) = confirming(world, cookie, action, passkey).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "action": action }));
    let rotated = set_cookie_value(&headers, SESSION).unwrap();
    assert_eq!(session(world, cookie).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(session(world, &rotated).await.1["step_up_action"], action);
    rotated
}

/// Start an addition: the body that completes it.
async fn addition(world: &World, cookie: &str, name: &str, passkey: &mut SoftwarePasskey) -> Value {
    let (status, _, begun) = call(world, &format!("{LIST}/start"), cookie, None).await;
    assert_eq!(status, StatusCode::OK, "{begun}");
    json!({
        "ceremony": begun["ceremony"],
        "name": name,
        "credential": passkey.create(&begun["options"]),
    })
}

/// Add a passkey with the step-up the session already carries: the next session.
async fn added(
    world: &World,
    cookie: &str,
    name: &str,
    key: &str,
    passkey: &mut SoftwarePasskey,
) -> (String, Value) {
    let body = addition(world, cookie, name, passkey).await;
    let (status, headers, body) = post_action(world, LIST, cookie, key, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["result"]["state"], "added");
    (set_cookie_value(&headers, SESSION).unwrap(), body)
}

/// A person with one passkey.
async fn person_with_passkey(world: &World) -> (String, SoftwarePasskey) {
    let cookie = person(world).await;
    let cookie = step_up(world, &cookie, "add-passkey").await;
    let mut phone = SoftwarePasskey::new(SITE, 1);
    let (cookie, _) = added(world, &cookie, "Phone", "add-phone", &mut phone).await;
    (cookie, phone)
}

fn removal(passkey: &str) -> String {
    format!("{LIST}/{passkey}/removal")
}

async fn begin_step_up(world: &World, cookie: &str, action: &str) -> (StatusCode, Value) {
    begin_bound(
        world,
        "/api/v1/subject/step-up",
        cookie,
        json!({"route": ROUTE, "action": action}),
    )
    .await
    .unwrap_err()
}

#[tokio::test]
async fn once_there_is_a_passkey_it_confirms_what_the_account_does() {
    let world = world().await;
    let (cookie, mut phone) = person_with_passkey(&world).await;
    for action in ["leave", "link", "unlink", "recovery-codes", "create-grant"] {
        let refused = begin_step_up(&world, &cookie, action).await;
        assert_eq!((refused.0, refused.1["code"].as_str().unwrap()), REFUSED);
    }
    // Recovery codes, then a second sign-in, then leaving: each with its own confirmation.
    let cookie = confirmed(&world, &cookie, "recovery-codes", &mut phone).await;
    let codes = "/api/v1/subject/recovery-codes";
    let (status, headers, body) = post_action(&world, codes, &cookie, "codes", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let cookie = set_cookie_value(&headers, SESSION).unwrap();
    let cookie = confirmed(&world, &cookie, "link", &mut phone).await;
    let (outcome, cookie) = link_with(&world, &cookie, "idp-sub-carol-second").await;
    assert_eq!(outcome, "/me?link=ok");
    let cookie = confirmed(&world, &cookie.unwrap(), "leave", &mut phone).await;
    let (status, headers, body) = leave(&world, &cookie, "leave-ratahq").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // Leaving was confirmed with the passkey; closing it for good takes the provider sign-in.
    let departure = set_cookie_value(&headers, SESSION).unwrap();
    world.idp.set_subject("idp-sub-carol");
    let departure = step_up(&world, &departure, "leave").await;
    let (status, _, body) = close(&world, &departure, "close-ratahq").await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn a_confirmation_ends_when_its_passkey_is_removed() {
    let world = world().await;
    let (cookie, mut phone) = person_with_passkey(&world).await;
    let cookie = confirmed(&world, &cookie, "add-passkey", &mut phone).await;
    let mut laptop = SoftwarePasskey::new(SITE, 2);
    added(&world, &cookie, "Laptop", "add-laptop", &mut laptop).await;
    advance(&world, HOURS_72);
    let cookie = signed_in_again(&world).await;
    let cookie = confirmed(&world, &cookie, "remove-passkey", &mut phone).await;
    let (status, _, asked) = post_action(
        &world,
        &removal("passkey-2"),
        &cookie,
        "remove-laptop",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{asked}");

    advance(&world, HOURS_72 - 1);
    let cookie = signed_in_again(&world).await;
    let cookie = confirmed(&world, &cookie, "recovery-codes", &mut laptop).await;
    advance(&world, 1);
    let (_, view) = session(&world, &cookie).await;
    assert!(view.get("step_up_action").is_none(), "{view}");
    for (path, body) in [
        ("/api/v1/subject/recovery-codes", None),
        ("/api/v1/subject/grants", Some(grant_body(&world))),
    ] {
        assert_problem(
            &post_action(&world, path, &cookie, "after-removal", body).await,
            StatusCode::UNAUTHORIZED,
            "subject-step-up-required",
        );
    }
}

#[tokio::test]
async fn a_grant_from_the_account_needs_its_passkey_too() {
    let world = world().await;
    // Another session, confirmed with the provider sign-in before there was a passkey.
    let first = person(&world).await;
    let other = signed_in_again(&world).await;
    let other = step_up(&world, &other, "create-grant").await;
    let first = step_up(&world, &first, "add-passkey").await;
    let mut phone = SoftwarePasskey::new(SITE, 1);
    let (cookie, _) = added(&world, &first, "Phone", "add-phone", &mut phone).await;
    // The session no longer shows the confirmation that stopped counting.
    let (_, view) = session(&world, &other).await;
    assert!(view.get("step_up_action").is_none(), "{view}");
    let grant = grant_body(&world);
    let create = async |cookie: &str| {
        post_action(
            &world,
            "/api/v1/subject/grants",
            cookie,
            "account-grant",
            Some(grant.clone()),
        )
        .await
    };
    assert_problem(
        &create(&other).await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
    // A passkey confirmation counts only for the action it was made for.
    let cookie = confirmed(&world, &cookie, "leave", &mut phone).await;
    assert_problem(
        &create(&cookie).await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
    let cookie = confirmed(&world, &cookie, "create-grant", &mut phone).await;
    let (status, _, body) = create(&cookie).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

fn grant_body(world: &World) -> Value {
    let at = world.clock.load(Ordering::SeqCst);
    json!({
        "owner_presentation_grant_id": "account-made-grant-0001",
        "purpose": "living_record",
        "recipient": "example://room/one",
        "period": {"starts_at_unix_seconds": at - 100, "ends_at_unix_seconds": at + 1_000},
        "expected_consent_revision": 0,
    })
}

const REFUSED: (StatusCode, &str) = (StatusCode::UNPROCESSABLE_ENTITY, "passkey-refused");

#[tokio::test]
async fn a_person_adds_a_second_passkey_with_the_first_and_names_both() {
    let world = world().await;
    let (cookie, mut phone) = person_with_passkey(&world).await;
    // The step-up was used up with the addition.
    assert_problem(
        &call(&world, &format!("{LIST}/start"), &cookie, None).await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
    // From now on a provider sign-in does not confirm another one.
    let refused = begin_bound(
        &world,
        "/api/v1/subject/step-up",
        &cookie,
        json!({"route": ROUTE, "action": "add-passkey"}),
    )
    .await
    .unwrap_err();
    assert_eq!((refused.0, refused.1["code"].as_str().unwrap()), REFUSED);

    let cookie = confirmed(&world, &cookie, "add-passkey", &mut phone).await;
    let mut laptop = SoftwarePasskey::new(SITE, 2);
    let body = addition(&world, &cookie, "Laptop", &mut laptop).await;
    let (status, headers, first) =
        post_action(&world, LIST, &cookie, "add-laptop", Some(body.clone())).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let cookie = set_cookie_value(&headers, SESSION).unwrap();
    // An exact repeat answers the same receipt and changes nothing.
    let (status, headers, again) =
        post_action(&world, LIST, &cookie, "add-laptop", Some(body.clone())).await;
    assert_eq!((status, again), (StatusCode::OK, first));
    assert!(set_cookie_value(&headers, SESSION).is_none());

    let passkeys = listed(&world, &cookie).await;
    let names: Vec<_> = passkeys.iter().map(|passkey| &passkey["name"]).collect();
    assert_eq!(names, ["Phone", "Laptop"]);
    assert!(passkeys[0]["last_used_at_unix_seconds"].is_u64());
    assert!(passkeys[1].get("last_used_at_unix_seconds").is_none());
    let events = history(&world, "subject-passkey-added").await;
    assert_eq!(events.len(), 2);
    let text = json!(events).to_string();
    assert!(
        !text.contains("Laptop") && !text.contains(&laptop.credential_id()),
        "{text}"
    );
}

#[tokio::test]
async fn a_removal_takes_effect_after_72_hours_unless_another_method_cancels_it() {
    let world = world().await;
    let (cookie, mut phone) = person_with_passkey(&world).await;
    let cookie = confirmed(&world, &cookie, "add-passkey", &mut phone).await;
    let mut laptop = SoftwarePasskey::new(SITE, 2);
    let (cookie, _) = added(&world, &cookie, "Laptop", "add-laptop", &mut laptop).await;
    // Both are new: neither confirms a removal or the cancelling of one.
    for action in ["remove-passkey", "cancel-passkey-removal"] {
        assert_problem(
            &start_confirming(&world, &cookie, action).await,
            REFUSED.0,
            REFUSED.1,
        );
    }

    advance(&world, HOURS_72);
    let cookie = signed_in_again(&world).await;
    assert_problem(
        &post_action(&world, &removal("passkey-2"), &cookie, "remove-plain", None).await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
    let cookie = confirmed(&world, &cookie, "remove-passkey", &mut phone).await;
    assert_problem(
        &post_action(&world, &removal("passkey-9"), &cookie, "remove-none", None).await,
        StatusCode::NOT_FOUND,
        "not-found",
    );
    let asked_at = world.clock.load(Ordering::SeqCst);
    let (status, headers, asked) =
        post_action(&world, &removal("passkey-2"), &cookie, "remove-first", None).await;
    assert_eq!(status, StatusCode::OK, "{asked}");
    assert_eq!(asked["result"]["state"], "removal-requested");
    assert_eq!(
        asked["result"]["removal_effective_at_unix_seconds"],
        asked_at + HOURS_72
    );
    let cookie = set_cookie_value(&headers, SESSION).unwrap();
    assert_eq!(
        listed(&world, &cookie).await[1]["removal_effective_at_unix_seconds"],
        asked_at + HOURS_72
    );

    // The provider sign-in is another method: it cancels the removal.
    let cookie = step_up(&world, &cookie, "cancel-passkey-removal").await;
    let cancel = format!("{}/cancel", removal("passkey-2"));
    let (status, headers, cancelled) =
        post_action(&world, &cancel, &cookie, "cancel-first", None).await;
    assert_eq!(status, StatusCode::OK, "{cancelled}");
    assert_eq!(cancelled["result"]["state"], "removal-cancelled");
    let cookie = set_cookie_value(&headers, SESSION).unwrap();
    assert!(
        listed(&world, &cookie).await[1]
            .get("removal_effective_at_unix_seconds")
            .is_none()
    );

    // Asked for again and left alone, it takes effect.
    let cookie = confirmed(&world, &cookie, "remove-passkey", &mut phone).await;
    let (status, _, asked) =
        post_action(&world, &removal("passkey-2"), &cookie, "remove-again", None).await;
    assert_eq!(status, StatusCode::OK, "{asked}");
    advance(&world, HOURS_72 - 1);
    let cookie = signed_in_again(&world).await;
    assert_eq!(listed(&world, &cookie).await.len(), 2);
    advance(&world, 1);
    let left = listed(&world, &cookie).await;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["name"], "Phone");
}

#[tokio::test]
async fn a_counter_that_goes_back_is_refused_and_one_that_stays_zero_is_not() {
    let world = world().await;
    let (cookie, mut phone) = person_with_passkey(&world).await;
    let cookie = confirmed(&world, &cookie, "add-passkey", &mut phone).await;
    phone.counter = Some(9);
    let cookie = confirmed(&world, &cookie, "add-passkey", &mut phone).await;
    phone.counter = Some(3);
    let used_at = listed(&world, &cookie).await[0]["last_used_at_unix_seconds"].clone();
    advance(&world, 5);
    assert_problem(
        &confirming(&world, &cookie, "add-passkey", &mut phone).await,
        REFUSED.0,
        REFUSED.1,
    );
    // The session stays, and the refused use is not a use.
    let passkeys = listed(&world, &cookie).await;
    assert_eq!(passkeys[0]["last_used_at_unix_seconds"], used_at);
    phone.counter = Some(20);
    confirmed(&world, &cookie, "add-passkey", &mut phone).await;
}

#[tokio::test]
async fn a_ceremony_is_for_one_session_once_within_five_minutes() {
    let world = world().await;
    let (cookie, mut phone) = person_with_passkey(&world).await;
    let refuse = async |cookie: &str, body: &Value| {
        assert_problem(
            &call(&world, CONFIRMATION, cookie, Some(body.clone())).await,
            REFUSED.0,
            REFUSED.1,
        );
    };
    let begun = async |cookie: &str, phone: &mut SoftwarePasskey| {
        let (status, _, begun) = start_confirming(&world, cookie, "add-passkey").await;
        assert_eq!(status, StatusCode::OK, "{begun}");
        json!({"ceremony": begun["ceremony"], "credential": phone.get(&begun["options"])})
    };
    // Too late.
    let late = begun(&cookie, &mut phone).await;
    advance(&world, 300);
    refuse(&cookie, &late).await;
    // Another session of the same person.
    let other = signed_in_again(&world).await;
    let mine = begun(&cookie, &mut phone).await;
    refuse(&other, &mine).await;
    // A wrong answer ends the ceremony, so the right answer comes too late.
    let right = begun(&cookie, &mut phone).await;
    let mut wrong = right.clone();
    wrong["credential"]["response"]["signature"] = json!("AA");
    refuse(&cookie, &wrong).await;
    refuse(&cookie, &right).await;
}

#[tokio::test]
async fn an_addition_belongs_to_the_session_that_started_it() {
    let world = world().await;
    let (cookie, mut phone) = person_with_passkey(&world).await;
    let other = signed_in_again(&world).await;
    let cookie = confirmed(&world, &cookie, "add-passkey", &mut phone).await;
    let other = confirmed(&world, &other, "add-passkey", &mut phone).await;
    let mut laptop = SoftwarePasskey::new(SITE, 2);
    let body = addition(&world, &cookie, "Laptop", &mut laptop).await;
    assert_problem(
        &post_action(&world, LIST, &other, "add-elsewhere", Some(body)).await,
        REFUSED.0,
        REFUSED.1,
    );
    assert_eq!(listed(&world, &cookie).await.len(), 1);
}

#[tokio::test]
async fn a_change_waits_for_its_confirmation_to_be_used_up() {
    let mut world = world().await;
    let (cookie, mut phone) = person_with_passkey(&world).await;
    // The same service over a store that can refuse to end a session.
    let store = GatedStore::over(world.store.clone());
    let at = world.clock.load(Ordering::SeqCst);
    let service = PersistedService::start(config(at), store.clone())
        .await
        .unwrap();
    let state = ConsumerAppState::for_test(
        service,
        PUBLIC_ISSUER,
        Arc::clone(&world.clock),
        Duration::from_secs(5),
    )
    .unwrap()
    .with_passkeys(Some(Passkeys::new(SITE).unwrap()));
    world.app = consumer_router(state);

    let cookie = confirmed(&world, &cookie, "add-passkey", &mut phone).await;
    let mut laptop = SoftwarePasskey::new(SITE, 2);
    let body = addition(&world, &cookie, "Laptop", &mut laptop).await;
    store.gate.fail_session_ends.store(true, Ordering::SeqCst);
    let (status, _, answer) =
        post_action(&world, LIST, &cookie, "add-interrupted", Some(body)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{answer}");
    store.gate.fail_session_ends.store(false, Ordering::SeqCst);
    // Nothing changed, so the confirmation still serves its one change.
    assert_eq!(listed(&world, &cookie).await.len(), 1);
    let (after, _) = added(&world, &cookie, "Laptop", "add-after", &mut laptop).await;
    assert_eq!(listed(&world, &after).await.len(), 2);
    assert_eq!(session(&world, &cookie).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_confirmation_about_passkeys_does_not_create_a_grant() {
    let world = world().await;
    let (cookie, mut phone) = person_with_passkey(&world).await;
    let cookie = confirmed(&world, &cookie, "add-passkey", &mut phone).await;
    let grant = grant_body(&world);
    assert_problem(
        &post_action(
            &world,
            "/api/v1/subject/grants",
            &cookie,
            "account-grant",
            Some(grant),
        )
        .await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
}

#[tokio::test]
async fn only_a_ratahq_sign_in_on_a_configured_site_has_passkeys() {
    let world = world().await;
    let (_, invitation) = world.invitations[0].clone();
    let product = signed_in(&world, APP, &invitation).await;
    let class = "subject-session-class-insufficient";
    assert_problem(
        &subject_call(&world, "GET", LIST, &product, None, None, None).await,
        StatusCode::FORBIDDEN,
        class,
    );
    assert_problem(
        &start_confirming(&world, &product, "add-passkey").await,
        StatusCode::FORBIDDEN,
        class,
    );
    let refused = begin_bound(
        &world,
        "/api/v1/subject/step-up",
        &product,
        json!({"route": ROUTE, "action": "add-passkey"}),
    )
    .await
    .unwrap_err();
    assert_eq!(
        (refused.0, refused.1["code"].as_str()),
        (StatusCode::FORBIDDEN, Some(class))
    );

    let (cookie, _) = person_with_passkey(&world).await;
    assert_problem(
        &start_confirming(&world, &cookie, "sign-in").await,
        StatusCode::BAD_REQUEST,
        "malformed-request",
    );
    let body = Some(json!({"action": "add-passkey"}));
    let path = format!("{CONFIRMATION}/start");
    let without_token =
        subject_call(&world, "POST", &path, &cookie, None, None, body.clone()).await;
    assert!(without_token.0.is_client_error(), "{}", without_token.2);
    // The same service without a configured site.
    let state = ConsumerAppState::from_shared(Arc::clone(&world.service), PUBLIC_ISSUER).unwrap();
    let world = World {
        app: consumer_router(state),
        ..world
    };
    assert_problem(
        &call(&world, &path, &cookie, body).await,
        REFUSED.0,
        REFUSED.1,
    );
}

#[tokio::test]
async fn leaving_erases_the_passkey_row_across_service_restarts() {
    async fn passkey_rows(world: &World) -> usize {
        let service = world.service.lock().await;
        let mut count = 0;
        service
            .service()
            .identity()
            .rows(&mut |row| {
                if row.collection == "identity/passkeys" {
                    count += 1;
                }
            })
            .unwrap();
        count
    }

    let world = world().await;
    let (cookie, mut phone) = person_with_passkey(&world).await;
    assert_eq!(passkey_rows(&world).await, 1);
    let cookie = confirmed(&world, &cookie, "leave", &mut phone).await;
    let (status, _, body) = leave(&world, &cookie, "leave-ratahq").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let after = world.store.detached_copy_for_test();
    let (world, _) = served_from(world, after, None).await;
    assert_eq!(passkey_rows(&world).await, 0);
}
