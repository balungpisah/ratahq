//! End-person actions and self-view over HTTP (`docs/plans/end-person-authentication.md`, P3
//! acceptance): step-up, leave → departure → close, link (two transactions), unlink with a
//! consequence acknowledgment, and the person's own record.

use axum::{body::Body, http::Request};
use ratahq_service::{
    AffectedParties, ContributionClaimType, ContributionLifecycleEvent, ContributionLifecycleKind,
    ContributionOrigin, ContributionPeriod, ContributionPurpose, ContributionSensitivity,
    SubmitLifecycleEventCommand, SubmitTypedClaimCommand, TestimonyVantage,
    UnstampedContributionClaimEnvelope, UnstampedTypedClaim,
};

use super::*;

mod grants;
mod journey;
mod linked_accounts;
mod passkeys;
mod person_controls;
mod recovery;
mod removed_sign_ins;
mod returns;
mod served_page;

const LEFT: &str = "subject-left";

/// The invited person redeems, then signs in: their ordinary session cookie.
async fn signed_in(world: &World, application: &str, invitation: &str) -> String {
    assert_eq!(
        redeem(world, application, invitation).await,
        "/me?signin=redeemed"
    );
    let (outcome, cookie) = login(world, application).await;
    assert_eq!(outcome, "/me?signin=ok");
    cookie.unwrap()
}

/// A complete login started from another client address (its own start bucket).
async fn login_from(world: &World, application: &str, peer: [u8; 4]) -> (String, Option<String>) {
    let (status, headers, response) = start_as(
        world,
        "/api/v1/subject/login",
        json!({"application": application, "route": ROUTE}),
        Some(peer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    let url = response["authorization_url"].as_str().unwrap().to_owned();
    let binding = set_cookie_value(&headers, LOGIN).unwrap();
    let path = callback_path(world, &url);
    let (status, headers) = callback(world, &path, &[(LOGIN, &binding)]).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    (location(&headers), set_cookie_value(&headers, SESSION))
}

async fn csrf_of(world: &World, cookie: &str) -> String {
    let (status, view) = session(world, cookie).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    view["csrf_token"].as_str().unwrap().to_owned()
}

/// One request carrying the session cookie, the session's CSRF token (looked up unless
/// `csrf` overrides it), and optionally an `Idempotency-Key` and a JSON body.
async fn subject_call(
    world: &World,
    method: &str,
    path: &str,
    cookie: &str,
    csrf: Option<&str>,
    idempotency_key: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header(header::COOKIE, format!("{SESSION}={cookie}"));
    if let Some(csrf) = csrf {
        builder = builder.header("x-csrf-token", csrf);
    }
    if let Some(key) = idempotency_key {
        builder = builder.header("idempotency-key", format!("{key:_<28}"));
    }
    let request = match body {
        Some(body) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    send(&world.app, request).await
}

async fn post_action(
    world: &World,
    path: &str,
    cookie: &str,
    key: &str,
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let csrf = csrf_of(world, cookie).await;
    subject_call(world, "POST", path, cookie, Some(&csrf), Some(key), body).await
}

async fn leave(world: &World, cookie: &str, key: &str) -> (StatusCode, HeaderMap, Value) {
    post_action(
        world,
        "/api/v1/subject/memberships/current/leave",
        cookie,
        key,
        None,
    )
    .await
}

async fn close(world: &World, cookie: &str, key: &str) -> (StatusCode, HeaderMap, Value) {
    post_action(
        world,
        "/api/v1/subject/memberships/current/close-departure",
        cookie,
        key,
        None,
    )
    .await
}

/// Start a session-bound sign-in (`/subject/step-up` or `/subject/bindings/link`): the
/// authorization URL and the browser binding, or the refusal.
async fn begin_bound(
    world: &World,
    path: &str,
    cookie: &str,
    body: Value,
) -> Result<(String, String), (StatusCode, Value)> {
    let csrf = csrf_of(world, cookie).await;
    let (status, headers, response) =
        subject_call(world, "POST", path, cookie, Some(&csrf), None, Some(body)).await;
    if status != StatusCode::OK {
        return Err((status, response));
    }
    let url = response["authorization_url"].as_str().unwrap().to_owned();
    // A session-bound flow forces a fresh provider authentication and keeps the session.
    assert!(
        url.contains("prompt=login") && url.contains("max_age=0"),
        "{url}"
    );
    assert!(set_cookie_value(&headers, SESSION).is_none());
    Ok((url, set_cookie_value(&headers, LOGIN).unwrap()))
}

/// The provider's redirect back for a session-bound flow. Like a real cross-site redirect it
/// carries only the `Lax` browser binding, never the `Strict` session cookie.
async fn finish_bound(world: &World, url: &str, binding: &str) -> (String, Option<String>) {
    let path = callback_path(world, url);
    let (status, headers) = callback(world, &path, &[(LOGIN, binding)]).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    (location(&headers), set_cookie_value(&headers, SESSION))
}

/// A completed step-up for `action`: the rotated session cookie.
async fn step_up(world: &World, cookie: &str, action: &str) -> String {
    let (url, binding) = begin_bound(
        world,
        "/api/v1/subject/step-up",
        cookie,
        json!({"route": ROUTE, "action": action}),
    )
    .await
    .unwrap();
    let (outcome, rotated) = finish_bound(world, &url, &binding).await;
    assert_eq!(outcome, format!("/me?stepup={action}"));
    let rotated = rotated.unwrap();
    assert_ne!(rotated, cookie);
    // Rotation: the pre-step-up session is gone.
    assert_eq!(session(world, cookie).await.0, StatusCode::UNAUTHORIZED);
    rotated
}

/// A link sign-in: the outcome and, on `link=ok`, the rotated session cookie (the link
/// consumed the step-up).
async fn link_with(
    world: &World,
    cookie: &str,
    provider_subject: &str,
) -> (String, Option<String>) {
    let (url, binding) = begin_bound(
        world,
        "/api/v1/subject/bindings/link",
        cookie,
        json!({"route": ROUTE}),
    )
    .await
    .unwrap();
    world.idp.set_subject(provider_subject);
    let (outcome, rotated) = finish_bound(world, &url, &binding).await;
    assert_eq!(rotated.is_some(), outcome == "/me?link=ok", "{outcome}");
    (outcome, rotated)
}

async fn bindings(world: &World, cookie: &str) -> (StatusCode, Value) {
    let (status, _, body) = subject_call(
        world,
        "GET",
        "/api/v1/subject/bindings",
        cookie,
        None,
        None,
        None,
    )
    .await;
    (status, body)
}

async fn record(world: &World, cookie: &str) -> (StatusCode, Value) {
    let (status, _, body) = subject_call(
        world,
        "GET",
        "/api/v1/subject/record",
        cookie,
        None,
        None,
        None,
    )
    .await;
    (status, body)
}

async fn history(world: &World, kind: &str) -> Vec<Value> {
    let (status, _, history) = send(
        &world.app,
        request(
            "GET",
            &format!("/api/v1/management/history?kind={kind}"),
            Body::empty(),
            Some(&world.manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{history}");
    history["events"].as_array().unwrap().clone()
}

async fn all_history(world: &World) -> Value {
    let (status, _, history) = send(
        &world.app,
        request(
            "GET",
            "/api/v1/management/history",
            Body::empty(),
            Some(&world.manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{history}");
    history
}

fn assert_problem(response: &(StatusCode, HeaderMap, Value), status: StatusCode, code: &str) {
    assert_eq!(response.0, status, "{}", response.2);
    assert_eq!(response.2["code"], code, "{}", response.2);
}

/// Some providers send the time of the last sign-in only when the request names it.
#[tokio::test]
async fn a_step_up_asks_the_provider_for_the_time_of_the_last_sign_in() {
    let world = world().await;
    let (_, invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &invitation).await;
    world.idp.set_knobs(Knobs {
        auth_time_only_on_request: true,
        ..Knobs::default()
    });
    let stepped = step_up(&world, &cookie, "leave").await;
    // Asking is not enough: a time from before the step-up began is still refused.
    world.idp.set_knobs(Knobs {
        auth_time_only_on_request: true,
        auth_time_offset: -3600,
        ..Knobs::default()
    });
    let (url, binding) = begin_bound(
        &world,
        "/api/v1/subject/step-up",
        &stepped,
        json!({"route": ROUTE, "action": "link"}),
    )
    .await
    .unwrap();
    assert_eq!(
        finish_bound(&world, &url, &binding).await,
        ("/me?stepup=failed".to_owned(), None)
    );
}

#[tokio::test]
async fn every_action_needs_a_fresh_step_up_for_itself_and_the_right_session_class() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    let (_, listed) = bindings(&world, &cookie).await;
    let own_ref = listed["bindings"][0]["binding_ref"]
        .as_str()
        .unwrap()
        .to_owned();
    let unlink_body = json!({
        "binding_ref": own_ref,
        "acknowledged_consequence": "removes-last-sign-in",
    });
    let required = StatusCode::UNAUTHORIZED;
    // Nothing stepped up: leave, unlink and the link start are refused.
    assert_problem(
        &leave(&world, &cookie, "leave-plain").await,
        required,
        "subject-step-up-required",
    );
    assert_problem(
        &post_action(
            &world,
            "/api/v1/subject/bindings/unlink",
            &cookie,
            "unlink-plain",
            Some(unlink_body.clone()),
        )
        .await,
        required,
        "subject-step-up-required",
    );
    let refused = begin_bound(
        &world,
        "/api/v1/subject/bindings/link",
        &cookie,
        json!({"route": ROUTE}),
    )
    .await
    .unwrap_err();
    assert_eq!(
        (refused.0, refused.1["code"].as_str()),
        (required, Some("subject-step-up-required"))
    );
    // Wrong class: an ordinary session cannot close a departure.
    assert_problem(
        &close(&world, &cookie, "close-ordinary").await,
        StatusCode::FORBIDDEN,
        "subject-session-class-insufficient",
    );
    // A step-up for link satisfies neither leave nor unlink.
    let cookie = step_up(&world, &cookie, "link").await;
    let (_, view) = session(&world, &cookie).await;
    assert_eq!(view["step_up_action"], "link");
    assert_problem(
        &leave(&world, &cookie, "leave-after-link").await,
        required,
        "subject-step-up-required",
    );
    // A step-up whose provider authentication predates the transaction (silent SSO), or
    // that carries no auth_time at all, fails and leaves the session as it was.
    for knobs in [
        // Inside max_age, but authenticated two minutes before this step-up started.
        Knobs {
            auth_time_offset: -120,
            ..Knobs::default()
        },
        Knobs {
            auth_time_offset: -400,
            ..Knobs::default()
        },
        Knobs {
            omit_auth_time: true,
            ..Knobs::default()
        },
    ] {
        world.idp.set_knobs(knobs);
        let (url, binding) = begin_bound(
            &world,
            "/api/v1/subject/step-up",
            &cookie,
            json!({"route": ROUTE, "action": "leave"}),
        )
        .await
        .unwrap();
        let (outcome, rotated) = finish_bound(&world, &url, &binding).await;
        assert_eq!((outcome.as_str(), rotated), ("/me?stepup=failed", None));
    }
    world.idp.set_knobs(Knobs::default());
    assert_problem(
        &leave(&world, &cookie, "leave-after-failed").await,
        required,
        "subject-step-up-required",
    );
    // A fresh leave step-up ages out after five minutes.
    let cookie = step_up(&world, &cookie, "leave").await;
    advance(&world, ratahq_identity::STEP_UP_MAX_AGE_SECONDS + 1);
    assert_problem(
        &leave(&world, &cookie, "leave-aged-out").await,
        required,
        "subject-step-up-required",
    );
    // A session-bound start without the session's CSRF token, or with another session's
    // cookie, is the collapsed refusal.
    let (status, _, problem) = subject_call(
        &world,
        "POST",
        "/api/v1/subject/step-up",
        &cookie,
        Some("A".repeat(43).as_str()),
        None,
        Some(json!({"route": ROUTE, "action": "leave"})),
    )
    .await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("invalid-token"))
    );
    // The membership is untouched by every refusal above.
    let (_, view) = session(&world, &cookie).await;
    assert_eq!(view["class"], "ordinary");
    assert!(history(&world, LEFT).await.is_empty());
}

#[tokio::test]
async fn leave_fences_every_session_and_only_the_departure_session_closes_it() {
    let world = world().await;
    let (bob_handle, bob_invitation) = world.invitations[0].clone();
    let first = signed_in(&world, APP, &bob_invitation).await;
    let (_, second) = login(&world, APP).await;
    let second = second.unwrap();
    let first = step_up(&world, &first, "leave").await;
    let (status, headers, left) = leave(&world, &first, "bob-leaves").await;
    assert_eq!(status, StatusCode::OK, "{left}");
    assert_eq!(left["result"]["state"], "leaving");
    assert_eq!(left["result"]["membership_handle"], bob_handle);
    let departure = set_cookie_value(&headers, SESSION).unwrap();
    // Every other session of the membership is fenced, and so is the one that left.
    assert_eq!(session(&world, &second).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(session(&world, &first).await.0, StatusCode::UNAUTHORIZED);
    let (status, view) = session(&world, &departure).await;
    assert_eq!(
        (status, view["class"].as_str()),
        (StatusCode::OK, Some("departure"))
    );
    // A sign-in into the leaving membership earns only another departure session.
    let (outcome, cookie) = login(&world, APP).await;
    assert_eq!(outcome, "/me?signin=ok");
    let (_, view) = session(&world, &cookie.unwrap()).await;
    assert_eq!(view["class"], "departure");
    // The departure class closes and does nothing else.
    let forbidden = StatusCode::FORBIDDEN;
    let class = "subject-session-class-insufficient";
    assert_problem(
        &leave(&world, &departure, "leave-again").await,
        forbidden,
        class,
    );
    let (status, body) = bindings(&world, &departure).await;
    assert_eq!((status, body["code"].as_str()), (forbidden, Some(class)));
    let (status, body) = record(&world, &departure).await;
    assert_eq!((status, body["code"].as_str()), (forbidden, Some(class)));
    let refused = begin_bound(
        &world,
        "/api/v1/subject/step-up",
        &departure,
        json!({"route": ROUTE, "action": "link"}),
    )
    .await
    .unwrap_err();
    assert_eq!(
        (refused.0, refused.1["code"].as_str()),
        (forbidden, Some(class))
    );
    // The leave consumed its step-up: closing needs a new one.
    assert_problem(
        &close(&world, &departure, "bob-closes-unstepped").await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
    let departure = step_up(&world, &departure, "leave").await;
    let (status, headers, closed) = close(&world, &departure, "bob-closes").await;
    assert_eq!(status, StatusCode::OK, "{closed}");
    assert_eq!(closed["result"]["state"], "terminated");
    assert!(
        headers
            .get_all(header::SET_COOKIE)
            .iter()
            .any(|value| value.to_str().unwrap().starts_with(&format!("{SESSION}=;")))
    );
    assert_eq!(
        session(&world, &departure).await.0,
        StatusCode::UNAUTHORIZED
    );
    // Tenant history: two subject-left events by handle, never the canonical subject.
    let events = history(&world, LEFT).await;
    let states: Vec<&str> = events
        .iter()
        .map(|event| event["result_state"].as_str().unwrap())
        .collect();
    assert_eq!(events.len(), 2, "{events:?}");
    assert!(
        states.contains(&"leaving") && states.contains(&"terminated"),
        "{states:?}"
    );
    assert!(
        events
            .iter()
            .all(|event| event["target"]["resource_id"] == bob_handle)
    );
    let text = all_history(&world).await.to_string();
    assert!(!text.contains("subject-bob"), "{text}");
}

/// The same world served from another copy of its store, after settling `list` if one is given.
async fn served_from(
    world: World,
    store: InMemoryStore,
    list: Option<&std::path::Path>,
) -> (World, ratahq_service::removals::RemovalsSettled) {
    let at = world.clock.load(Ordering::SeqCst);
    let mut service = PersistedService::start(config(at), store.clone())
        .await
        .unwrap();
    let mut settled = Default::default();
    if let Some(list) = list {
        settled = service.settle_removals(list).await.unwrap();
    }
    let state = ConsumerAppState::for_test(
        service,
        PUBLIC_ISSUER,
        Arc::clone(&world.clock),
        Duration::from_secs(5),
    )
    .unwrap()
    .with_passkeys(Some(Passkeys::new(SITE).unwrap()));
    let service = Arc::clone(state.shared_service());
    let world = World {
        app: consumer_router(state),
        service,
        store,
        ..world
    };
    (world, settled)
}

/// Going back to an older copy of the store brings a person back who left. With the removals
/// list the departure is applied again before anybody is served.
#[tokio::test]
async fn a_person_who_left_stays_gone_after_an_older_copy_is_restored() {
    let mut random = [0_u8; 8];
    getrandom::fill(&mut random).unwrap();
    let directory =
        std::env::temp_dir().join(format!("ratahq-departures-{}", u64::from_le_bytes(random)));
    std::fs::create_dir(&directory).unwrap();
    let list = directory.join("removals.jsonl");

    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let before = signed_in(&world, APP, &bob_invitation).await;
    world.service.lock().await.create_removals(&list).unwrap();
    let settled = world
        .service
        .lock()
        .await
        .settle_removals(&list)
        .await
        .unwrap();
    assert_eq!(settled, Default::default());
    let older = world.store.detached_copy_for_test();

    let cookie = step_up(&world, &before, "leave").await;
    let (status, headers, left) = leave(&world, &cookie, "bob-leaves").await;
    assert_eq!(status, StatusCode::OK, "{left}");
    let check_closure = |path: &std::path::Path, replayed: bool| {
        let text = std::fs::read_to_string(path).unwrap();
        assert_eq!(text.lines().count(), 3);
        let last: serde_json::Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
        assert_eq!(last["removal"]["stage"], "closed");
        assert_eq!(last["removal"]["replayed_close"], replayed);
    };
    let lines = || std::fs::read_to_string(&list).unwrap().lines().count();
    assert_eq!(lines(), 2, "the header and the departure");
    let only_left = std::fs::read(&list).unwrap();
    let departure = set_cookie_value(&headers, SESSION).unwrap();
    let departure = step_up(&world, &departure, "leave").await;
    let (status, _, closed) = close(&world, &departure, "bob-closes").await;
    assert_eq!(status, StatusCode::OK, "{closed}");
    check_closure(&list, false);
    assert!(!std::fs::read_to_string(&list).unwrap().contains("bob"));

    // Without the list the older copy knows Bob, and his old session works again.
    let (world, _) = served_from(world, older.detached_copy_for_test(), None).await;
    let (status, view) = session(&world, &before).await;
    assert_eq!(
        (status, view["class"].as_str()),
        (StatusCode::OK, Some("ordinary"))
    );

    // With the list as it was after leaving, only a departure session is left for him.
    let partial = directory.join("partial.jsonl");
    std::fs::write(&partial, only_left).unwrap();
    let (world, settled) = served_from(world, older.detached_copy_for_test(), Some(&partial)).await;
    assert_eq!((settled.listed, settled.departures_applied), (1, 1));
    assert_eq!(session(&world, &before).await.0, StatusCode::UNAUTHORIZED);
    let (_, cookie) = login(&world, APP).await;
    let departure = cookie.unwrap();
    let (_, view) = session(&world, &departure).await;
    assert_eq!(view["class"], "departure");
    let departure = step_up(&world, &departure, "leave").await;
    let (status, _, closed) = close(&world, &departure, "close-after-replay").await;
    assert_eq!(status, StatusCode::OK, "{closed}");
    check_closure(&partial, true);

    // With the whole list the departure is closed, and he cannot sign in at all.
    let (world, settled) = served_from(world, older.clone(), Some(&list)).await;
    assert_eq!((settled.listed, settled.departures_applied), (2, 1));
    assert_eq!(settled.appended, 0);
    assert_eq!(session(&world, &before).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(login(&world, APP).await.1, None);
    // The next start finds nothing to do.
    let (_, settled) = served_from(world, older, Some(&list)).await;
    assert_eq!((settled.listed, settled.departures_applied), (2, 0));
    std::fs::remove_dir_all(&directory).unwrap();
}

/// A departure the list could not take in stops the process, and its next start lists it.
#[tokio::test]
async fn a_departure_that_is_not_listed_stops_the_service() {
    let mut random = [0_u8; 8];
    getrandom::fill(&mut random).unwrap();
    let directory =
        std::env::temp_dir().join(format!("ratahq-unlisted-{}", u64::from_le_bytes(random)));
    std::fs::create_dir(&directory).unwrap();
    let list = directory.join("removals.jsonl");
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    let health = {
        let mut service = world.service.lock().await;
        service.create_removals(&list).unwrap();
        service.settle_removals(&list).await.unwrap();
        service.health()
    };
    let cookie = step_up(&world, &cookie, "leave").await;
    let whole = std::fs::read(&list).unwrap();
    std::fs::write(&list, b"").unwrap();
    let (status, _, _) = leave(&world, &cookie, "bob-leaves").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(health.status(), ratahq_service::PersistenceStatus::Poisoned);

    std::fs::write(&list, whole).unwrap();
    let store = world.store.clone();
    let (_, settled) = served_from(world, store, Some(&list)).await;
    assert_eq!((settled.listed, settled.appended), (1, 1));
    std::fs::remove_dir_all(&directory).unwrap();
}

#[tokio::test]
async fn a_departure_steps_up_again_with_the_account_that_left_to_close() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    let cookie = step_up(&world, &cookie, "leave").await;
    let (_, headers, _) = leave(&world, &cookie, "bob-leaves-slowly").await;
    let departure = set_cookie_value(&headers, SESSION).unwrap();
    advance(&world, ratahq_identity::STEP_UP_MAX_AGE_SECONDS + 1);
    assert_problem(
        &close(&world, &departure, "close-too-late").await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
    // Another account cannot step the departure up.
    world.idp.set_subject("idp-sub-mallory");
    let (url, binding) = begin_bound(
        &world,
        "/api/v1/subject/step-up",
        &departure,
        json!({"route": ROUTE, "action": "leave"}),
    )
    .await
    .unwrap();
    assert_eq!(
        finish_bound(&world, &url, &binding).await,
        ("/me?stepup=failed".to_owned(), None)
    );
    world.idp.set_subject("idp-sub-bob");
    let departure = step_up(&world, &departure, "leave").await;
    let (status, _, closed) = close(&world, &departure, "close-after-reproof").await;
    assert_eq!(status, StatusCode::OK, "{closed}");
    assert_eq!(closed["result"]["state"], "terminated");
}

#[tokio::test]
async fn link_takes_its_own_fresh_login_and_a_principal_bound_elsewhere_reveals_nothing() {
    let world = world().await;
    let (bob_handle, bob_invitation) = world.invitations[0].clone();
    // Dave is another person of the same application, already bound to idp-sub-dave.
    let (_, dave_invitation) = {
        let mut service = world.service.lock().await;
        let at = world.clock.load(Ordering::SeqCst);
        provision(&mut service, APP, "subject-dave", at).await
    };
    world.idp.set_subject("idp-sub-dave");
    assert_eq!(
        redeem(&world, APP, &dave_invitation).await,
        "/me?signin=redeemed"
    );
    world.idp.set_subject("idp-sub-bob");
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    let cookie = step_up(&world, &cookie, "link").await;
    let before = all_history(&world).await;
    // Dave's account: the same conflict outcome whoever holds it; nothing changes.
    assert_eq!(
        link_with(&world, &cookie, "idp-sub-dave").await.0,
        "/me?link=conflict"
    );
    assert_eq!(all_history(&world).await, before);
    let (_, listed) = bindings(&world, &cookie).await;
    assert_eq!(listed["bindings"].as_array().unwrap().len(), 1);
    // The link login must itself be fresh for its own transaction: a silent SSO from two
    // minutes before it started (inside max_age), or no auth_time at all, fails.
    for knobs in [
        Knobs {
            auth_time_offset: -120,
            ..Knobs::default()
        },
        Knobs {
            omit_auth_time: true,
            ..Knobs::default()
        },
    ] {
        world.idp.set_knobs(knobs);
        assert_eq!(
            link_with(&world, &cookie, "idp-sub-bob-second").await.0,
            "/me?link=failed"
        );
    }
    world.idp.set_knobs(Knobs::default());
    let (outcome, rotated) = link_with(&world, &cookie, "idp-sub-bob-second").await;
    assert_eq!(outcome, "/me?link=ok");
    // Single use: the link consumed the step-up. The session was rotated, the old cookie is
    // gone, and a second link needs a new step-up.
    assert_eq!(session(&world, &cookie).await.0, StatusCode::UNAUTHORIZED);
    let cookie = rotated.unwrap();
    let (_, view) = session(&world, &cookie).await;
    assert!(view.get("step_up_action").is_none(), "{view}");
    let refused = begin_bound(
        &world,
        "/api/v1/subject/bindings/link",
        &cookie,
        json!({"route": ROUTE}),
    )
    .await
    .unwrap_err();
    assert_eq!(
        (refused.0, refused.1["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("subject-step-up-required"))
    );
    let (_, listed) = bindings(&world, &cookie).await;
    assert_eq!(listed["bindings"].as_array().unwrap().len(), 2, "{listed}");
    let linked = history(&world, "subject-binding-linked").await;
    assert_eq!(linked.len(), 1, "{linked:?}");
    assert_eq!(linked[0]["target"]["resource_id"], bob_handle);
    // The linked account now signs in to the same membership.
    world.idp.set_subject("idp-sub-bob-second");
    let (outcome, second) = login(&world, APP).await;
    assert_eq!(outcome, "/me?signin=ok");
    let (_, view) = session(&world, &second.unwrap()).await;
    assert_eq!(view["membership_handle"], bob_handle);
    let text = all_history(&world).await.to_string();
    assert!(
        !text.contains("subject-bob") && !text.contains("subject-dave"),
        "{text}"
    );
}

/// Bob has two sign-ins and is signed in. Once their provider's route is gone, no login comes
/// through either, so neither counts as another one that is left.
#[tokio::test]
async fn unlink_counts_no_sign_in_whose_provider_is_gone() {
    let world = world().await;
    let (_, invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &invitation).await;
    let cookie = step_up(&world, &cookie, "link").await;
    let cookie = link_with(&world, &cookie, "idp-sub-bob-second").await.1;
    let cookie = cookie.unwrap();
    let told = async |world: &World| {
        let (_, listed) = bindings(world, &cookie).await;
        let mut told: Vec<_> = listed["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["unlink_consequence"].as_str().unwrap().to_owned())
            .collect();
        told.sort();
        told
    };
    assert_eq!(
        told(&world).await,
        ["ends-this-session", "removes-one-sign-in"]
    );
    let path =
        format!("/api/v1/management/identity/applications/{APP}/provider-routes/{ROUTE}/withdraw");
    let command = json!({"created_at_unix_seconds": world.clock.load(Ordering::SeqCst)});
    let withdrawal = command_request(&path, command, &world.manager, "both-lose-their-route-key");
    let (status, _, response) = send(&world.app, withdrawal).await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert_eq!(
        told(&world).await,
        ["removes-last-sign-in", "removes-last-sign-in"]
    );
}

#[tokio::test]
async fn unlink_names_its_consequence_and_refuses_a_stale_or_foreign_reference() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let (_, carol_invitation) = world.invitations[1].clone();
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    let cookie = step_up(&world, &cookie, "link").await;
    let (outcome, cookie) = link_with(&world, &cookie, "idp-sub-bob-second").await;
    assert_eq!(outcome, "/me?link=ok");
    let cookie = cookie.unwrap();
    world.idp.set_subject("idp-sub-bob");
    let cookie = step_up(&world, &cookie, "unlink").await;
    let (_, listed) = bindings(&world, &cookie).await;
    let entries = listed["bindings"].as_array().unwrap().clone();
    assert_eq!(entries.len(), 2, "{listed}");
    let current = entries
        .iter()
        .find(|entry| entry["current_session"] == true)
        .unwrap();
    let other = entries
        .iter()
        .find(|entry| entry["current_session"] == false)
        .unwrap();
    assert_eq!(current["unlink_consequence"], "ends-this-session");
    assert_eq!(other["unlink_consequence"], "removes-one-sign-in");
    // References are per session: another session of the same person sees other values.
    let (_, again) = login(&world, APP).await;
    let (_, relisted) = bindings(&world, &again.unwrap()).await;
    let relisted_refs: Vec<&str> = relisted["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["binding_ref"].as_str().unwrap())
        .collect();
    assert!(!relisted_refs.contains(&other["binding_ref"].as_str().unwrap()));
    let unlink = |reference: Value, acknowledged: &str| json!({"binding_ref": reference, "acknowledged_consequence": acknowledged});
    // The wrong acknowledgment refuses and changes nothing.
    assert_problem(
        &post_action(
            &world,
            "/api/v1/subject/bindings/unlink",
            &cookie,
            "unlink-wrong-ack",
            Some(unlink(other["binding_ref"].clone(), "ends-this-session")),
        )
        .await,
        StatusCode::CONFLICT,
        "subject-confirmation-required",
    );
    // Another person's reference names nothing in this session.
    world.idp.set_subject("idp-sub-carol");
    let carol = signed_in(&world, MANAGEMENT_APPLICATION, &carol_invitation).await;
    let (_, carol_listed) = bindings(&world, &carol).await;
    let carol_ref = carol_listed["bindings"][0]["binding_ref"].clone();
    assert_problem(
        &post_action(
            &world,
            "/api/v1/subject/bindings/unlink",
            &cookie,
            "unlink-foreign",
            Some(unlink(carol_ref, "removes-one-sign-in")),
        )
        .await,
        StatusCode::NOT_FOUND,
        "not-found",
    );
    assert_eq!(history(&world, "subject-binding-unlinked").await.len(), 0);
    // The acknowledged consequence unlinks the other sign-in; this session continues, rotated.
    let (status, headers, unlinked) = post_action(
        &world,
        "/api/v1/subject/bindings/unlink",
        &cookie,
        "unlink-other",
        Some(unlink(other["binding_ref"].clone(), "removes-one-sign-in")),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{unlinked}");
    assert_eq!(unlinked["session_ended"], false);
    assert_eq!(session(&world, &cookie).await.0, StatusCode::UNAUTHORIZED);
    let cookie = set_cookie_value(&headers, SESSION).unwrap();
    let (_, listed) = bindings(&world, &cookie).await;
    let last = listed["bindings"][0].clone();
    assert_eq!(listed["bindings"].as_array().unwrap().len(), 1);
    assert_eq!(last["unlink_consequence"], "removes-last-sign-in");
    world.idp.set_subject("idp-sub-bob-second");
    assert_eq!(
        login_from(&world, APP, [198, 51, 100, 77]).await,
        (FAILED.to_owned(), None)
    );
    // One unlink step-up cannot unlink twice: the second unlink needs a new step-up.
    assert_problem(
        &post_action(
            &world,
            "/api/v1/subject/bindings/unlink",
            &cookie,
            "unlink-last-reused",
            Some(unlink(last["binding_ref"].clone(), "removes-last-sign-in")),
        )
        .await,
        StatusCode::UNAUTHORIZED,
        "subject-step-up-required",
    );
    world.idp.set_subject("idp-sub-bob");
    let cookie = step_up(&world, &cookie, "unlink").await;
    let (_, listed) = bindings(&world, &cookie).await;
    let last = listed["bindings"][0].clone();
    // Unlinking the last sign-in ends this session and every future sign-in.
    let (status, headers, unlinked) = post_action(
        &world,
        "/api/v1/subject/bindings/unlink",
        &cookie,
        "unlink-last",
        Some(unlink(last["binding_ref"].clone(), "removes-last-sign-in")),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{unlinked}");
    assert_eq!(unlinked["session_ended"], true);
    assert!(headers.get(header::SET_COOKIE).is_some());
    assert_eq!(session(&world, &cookie).await.0, StatusCode::UNAUTHORIZED);
    world.idp.set_subject("idp-sub-bob");
    assert_eq!(login(&world, APP).await, (FAILED.to_owned(), None));
    assert_eq!(history(&world, "subject-binding-unlinked").await.len(), 2);
}

fn claim(
    claim_id: &str,
    handle: &str,
    at: u64,
    sensitivity: ContributionSensitivity,
) -> UnstampedTypedClaim {
    UnstampedTypedClaim {
        claim_id: claim_id.to_owned(),
        signal_type: "test:affirmation/v1".to_owned(),
        category: ContributionClaimType::Affirmation,
        origin: ContributionOrigin::Human,
        envelope: UnstampedContributionClaimEnvelope {
            actor: "actor-platform-reviewer".to_owned(),
            subject: handle.to_owned(),
            activity_context: "context".to_owned(),
            vantage: Some(TestimonyVantage::Direct),
            authority: "authority".to_owned(),
            audience_purpose: ContributionPurpose::LivingRecord,
            evidence_uris: vec!["test://evidence/affirmation".to_owned()],
            known_gaps: "none".to_owned(),
            activity_at_unix_seconds: at - 10,
            observed_at_unix_seconds: at - 9,
            claimed_at_unix_seconds: at - 8,
            book_open_at_unix_seconds: at - 20,
            consent_grant_id: "grant".to_owned(),
            consent_recipient: "recipient".to_owned(),
            consent_period: ContributionPeriod {
                starts_at_unix_seconds: at - 100,
                ends_at_unix_seconds: at + 100,
            },
            contest_path: format!("https://platform.example/contest/{claim_id}"),
            sensitivity,
            processing_basis: "basis".to_owned(),
            jurisdiction: "jurisdiction".to_owned(),
            affected_parties: AffectedParties::Available(vec![]),
        },
        domain: None,
        claim_text: None,
        basis: None,
        modifier: None,
        stake: None,
        outcome: None,
        criteria: None,
        role_label: None,
        period: None,
        assisted_by: None,
        supersedes: None,
        value: Some(json!({"expression": "negative"})),
        incentive_context: None,
    }
}

async fn submit(world: &World, claim: UnstampedTypedClaim) {
    let at = world.clock.load(Ordering::SeqCst);
    let key = format!("claim-{:_<24}", claim.claim_id);
    world
        .service
        .lock()
        .await
        .submit_typed_claim(
            &world.consumer,
            SubmitTypedClaimCommand {
                idempotency_key: key,
                created_at_unix_seconds: at,
                expected_participation_epoch: 1,
                claim,
            },
            at,
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn the_self_view_shows_only_the_signed_in_membership_and_marks_confidential_claims() {
    let world = world().await;
    let (bob_handle, bob_invitation) = world.invitations[0].clone();
    let (carol_handle, carol_invitation) = world.invitations[1].clone();
    let at = world.clock.load(Ordering::SeqCst);
    // Bob also holds a membership of the other application (a test-only fixture joins them).
    let (bob_second_handle, bob_second_invitation) = {
        let mut service = world.service.lock().await;
        provision_joined(&mut service, MANAGEMENT_APPLICATION, "subject-bob", at).await
    };
    submit(
        &world,
        claim(
            "claim-active",
            &bob_handle,
            at,
            ContributionSensitivity::MemberVisible,
        ),
    )
    .await;
    submit(
        &world,
        claim(
            "claim-disputed",
            &bob_handle,
            at,
            ContributionSensitivity::MemberVisible,
        ),
    )
    .await;
    submit(
        &world,
        claim(
            "claim-confidential",
            &bob_handle,
            at,
            ContributionSensitivity::Confidential,
        ),
    )
    .await;
    world
        .service
        .lock()
        .await
        .submit_contribution_lifecycle_event(
            &world.consumer,
            SubmitLifecycleEventCommand {
                idempotency_key: "dispute-claim-disputed-key".to_owned(),
                created_at_unix_seconds: at,
                expected_participation_epoch: 1,
                event: ContributionLifecycleEvent {
                    event_id: "event-dispute-1".to_owned(),
                    target_claim_id: "claim-disputed".to_owned(),
                    kind: ContributionLifecycleKind::Dispute,
                    actor: "actor-platform-reviewer".to_owned(),
                    reason: "subject contests".to_owned(),
                    occurred_at_unix_seconds: at,
                    replacement_claim_id: None,
                },
            },
            at,
        )
        .await
        .unwrap();
    let bob = signed_in(&world, APP, &bob_invitation).await;
    world.idp.set_subject("idp-sub-carol");
    let carol = signed_in(&world, MANAGEMENT_APPLICATION, &carol_invitation).await;
    let history_before = all_history(&world).await;
    let (status, bob_record) = record(&world, &bob).await;
    assert_eq!(status, StatusCode::OK, "{bob_record}");
    // Owner decision 2026-10-26: only the membership this session signed in through. Bob's
    // membership of the other application is not shown.
    let memberships = bob_record["memberships"].as_array().unwrap();
    assert_eq!(memberships.len(), 1, "{bob_record}");
    let app = &memberships[0];
    assert_eq!(app["membership_handle"], bob_handle);
    assert_eq!(app["application"], APP);
    assert_eq!(app["state"], "active");
    assert_eq!(app["current_session"], true);
    let claims = app["projection"]["claims"].as_array().unwrap();
    let ids: Vec<&str> = claims
        .iter()
        .map(|claim| claim["claim_id"].as_str().unwrap())
        .collect();
    // Newest first: all share an activity time, so the latest change leads — the dispute,
    // then the confidential claim, then the active one. The confidential claim is shown to
    // bob himself and marked (owner decision 2026-10-26).
    assert_eq!(
        ids,
        vec!["claim-disputed", "claim-confidential", "claim-active"]
    );
    assert_eq!(claims[0]["state"], "disputed");
    assert_eq!(claims[2]["state"], "active");
    let confidential: Vec<bool> = claims
        .iter()
        .map(|claim| claim["confidential"].as_bool().unwrap())
        .collect();
    assert_eq!(confidential, vec![false, true, false]);
    assert_eq!(
        claims[0]["contest_path"],
        "https://platform.example/contest/claim-disputed"
    );
    assert_eq!(
        app["projection"]["counts_by_type"]["test:affirmation/v1"],
        json!({"active": 2, "disputed": 1})
    );
    // Nothing about anyone else, and no canonical id, appears; nothing is journaled.
    let text = bob_record.to_string();
    for forbidden in [
        carol_handle.as_str(),
        bob_second_handle.as_str(),
        MANAGEMENT_APPLICATION,
        "subject-carol",
        "subject-bob",
        "actor-platform-reviewer",
    ] {
        assert!(!text.contains(forbidden), "{forbidden} in {text}");
    }
    let (status, carol_record) = record(&world, &carol).await;
    assert_eq!(status, StatusCode::OK, "{carol_record}");
    assert_eq!(carol_record["memberships"].as_array().unwrap().len(), 1);
    assert_eq!(
        carol_record["memberships"][0]["membership_handle"],
        carol_handle
    );
    let text = carol_record.to_string();
    assert!(
        !text.contains(&bob_handle) && !text.contains("claim-active"),
        "{text}"
    );
    assert_eq!(all_history(&world).await, history_before);
    // Signed in through the other application, bob sees only that membership: nothing of
    // the first application's handle, claims or counts.
    world.idp.set_subject("idp-sub-bob-management");
    let bob_second = signed_in(&world, MANAGEMENT_APPLICATION, &bob_second_invitation).await;
    let before_second_read = all_history(&world).await;
    let (status, second_record) = record(&world, &bob_second).await;
    assert_eq!(status, StatusCode::OK, "{second_record}");
    let memberships = second_record["memberships"].as_array().unwrap();
    assert_eq!(memberships.len(), 1, "{second_record}");
    assert_eq!(memberships[0]["membership_handle"], bob_second_handle);
    assert_eq!(memberships[0]["application"], MANAGEMENT_APPLICATION);
    let text = second_record.to_string();
    for forbidden in [
        bob_handle.as_str(),
        APP,
        "claim-active",
        "claim-confidential",
        "test:affirmation/v1",
        "subject-bob",
    ] {
        assert!(!text.contains(forbidden), "{forbidden} in {text}");
    }
    assert_eq!(all_history(&world).await, before_second_read);
}

#[tokio::test]
async fn the_self_view_pages_through_its_own_claims_and_refuses_any_other_cursor() {
    let world = world().await;
    let (bob_handle, bob_invitation) = world.invitations[0].clone();
    let at = world.clock.load(Ordering::SeqCst);
    let (dave_handle, _) =
        provision(&mut *world.service.lock().await, APP, "subject-dave", at).await;
    for (id, handle) in [
        ("claim-1", &bob_handle),
        ("claim-dave", &dave_handle),
        ("claim-2", &bob_handle),
        ("claim-3", &bob_handle),
    ] {
        submit(
            &world,
            claim(id, handle, at, ContributionSensitivity::MemberVisible),
        )
        .await;
    }
    let bob = signed_in(&world, APP, &bob_invitation).await;
    // From here on, a read that touches the other person's claim cannot succeed.
    world
        .store
        .damage_contribution_record_for_test(
            &ratahq_engine::OperatorPrincipal::new(OPERATOR).unwrap(),
            &format!("{TENANT}\u{1f}{APP}\u{1f}claim-dave"),
        )
        .unwrap();
    let page = |query: String| {
        let (world, bob) = (&world, &bob);
        async move {
            let path = format!("/api/v1/subject/record?{query}");
            let (status, _, body) = subject_call(world, "GET", &path, bob, None, None, None).await;
            (status, body)
        }
    };
    let mut seen = Vec::new();
    let mut query = "limit=1".to_owned();
    loop {
        let (status, body) = page(query).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let projection = &body["memberships"][0]["projection"];
        for claim in projection["claims"].as_array().unwrap() {
            seen.push(claim["claim_id"].as_str().unwrap().to_owned());
        }
        assert!(seen.len() <= 3, "{seen:?}");
        let Some(cursor) = projection["next_cursor"].as_str() else {
            break;
        };
        query = format!("limit=1&after_claim_id={cursor}");
    }
    assert_eq!(seen, ["claim-3", "claim-2", "claim-1"]);
    // Neither a claim that does not exist nor a cursor of another shape continues anything.
    for cursor in ["claim-unknown", "claim-1%1Fx", ""] {
        let (status, body) = page(format!("after_claim_id={cursor}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{cursor}: {body}");
        assert_eq!(body["code"], "malformed-request", "{cursor}");
    }
}

#[tokio::test]
async fn the_self_view_refuses_another_persons_claim_like_an_unknown_one() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let at = world.clock.load(Ordering::SeqCst);
    let (dave_handle, _) =
        provision(&mut *world.service.lock().await, APP, "subject-dave", at).await;
    submit(
        &world,
        claim(
            "claim-dave",
            &dave_handle,
            at,
            ContributionSensitivity::MemberVisible,
        ),
    )
    .await;
    let bob = signed_in(&world, APP, &bob_invitation).await;
    let mut answers = Vec::new();
    for cursor in ["claim-dave", "claim-unknown"] {
        let path = format!("/api/v1/subject/record?after_claim_id={cursor}");
        let (status, _, body) = subject_call(&world, "GET", &path, &bob, None, None, None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{cursor}: {body}");
        answers.push((body["code"].clone(), body["detail"].clone()));
    }
    assert_eq!(answers[0], answers[1]);
}

#[tokio::test]
async fn a_suspended_membership_signs_in_to_a_read_only_rights_session_that_sees_its_record() {
    let world = world().await;
    let (bob_handle, bob_invitation) = world.invitations[0].clone();
    let at = world.clock.load(Ordering::SeqCst);
    submit(
        &world,
        claim(
            "claim-held",
            &bob_handle,
            at,
            ContributionSensitivity::MemberVisible,
        ),
    )
    .await;
    let ordinary = signed_in(&world, APP, &bob_invitation).await;
    let application = ratahq_identity::domain::ApplicationId::new(APP).unwrap();
    let handle: ratahq_identity::MembershipHandle =
        serde_json::from_value(json!(bob_handle)).unwrap();
    world
        .service
        .lock()
        .await
        .commit(move |owner| {
            let membership = owner
                .identity()
                .membership_by_handle(&application, &handle)
                .unwrap()
                .membership_id
                .to_string();
            owner.transition_identity_membership(
                "client-http-management",
                &membership,
                ratahq_identity::MembershipTransition::Suspend,
                "policy",
            )
        })
        .await
        .unwrap();
    // The suspension moved the membership epoch: the ordinary session is gone.
    assert_eq!(session(&world, &ordinary).await.0, StatusCode::UNAUTHORIZED);
    let (outcome, rights) = login(&world, APP).await;
    assert_eq!(outcome, "/me?signin=ok");
    let rights = rights.unwrap();
    let (_, view) = session(&world, &rights).await;
    assert_eq!(view["class"], "rights-recovery");
    let (status, held) = record(&world, &rights).await;
    assert_eq!(status, StatusCode::OK, "{held}");
    assert_eq!(held["memberships"][0]["state"], "suspended");
    assert_eq!(
        held["memberships"][0]["projection"]["claims"][0]["claim_id"],
        "claim-held"
    );
    // Read-only: no step-up, no leave, no bindings management.
    let forbidden = StatusCode::FORBIDDEN;
    let class = "subject-session-class-insufficient";
    let refused = begin_bound(
        &world,
        "/api/v1/subject/step-up",
        &rights,
        json!({"route": ROUTE, "action": "leave"}),
    )
    .await
    .unwrap_err();
    assert_eq!(
        (refused.0, refused.1["code"].as_str()),
        (forbidden, Some(class))
    );
    assert_problem(
        &leave(&world, &rights, "rights-leave").await,
        forbidden,
        class,
    );
    let (status, body) = bindings(&world, &rights).await;
    assert_eq!((status, body["code"].as_str()), (forbidden, Some(class)));
}

#[test]
fn the_me_script_renders_server_values_as_text_and_calls_only_subject_routes() {
    let script = include_str!("../../static/me.js");
    for forbidden in [
        "outerHTML",
        "insertAdjacentHTML",
        "eval(",
        "/api/v1/management",
    ] {
        assert!(!script.contains(forbidden), "{forbidden}");
    }
    let authored_me_source = concat!(
        include_str!("../../../../web/src/surfaces/me/MeApp.tsx"),
        include_str!("../../../../web/src/surfaces/me/returning.tsx"),
    );
    for forbidden in [
        "innerHTML",
        "dangerouslySetInnerHTML",
        "outerHTML",
        "insertAdjacentHTML",
        "eval(",
        "/api/v1/management",
    ] {
        assert!(
            !authored_me_source.contains(forbidden),
            "the page must not contain {forbidden}"
        );
    }
    for route in [
        "/api/v1/subject/record",
        "/api/v1/subject/bindings",
        "/api/v1/subject/step-up",
        "/api/v1/subject/bindings/link",
        "/api/v1/subject/bindings/unlink",
        "/api/v1/subject/memberships/current/leave",
        "/api/v1/subject/memberships/current/close-departure",
        "/api/v1/subject/recovery-codes",
        "/api/v1/subject/recovery/attempts",
        "/api/v1/subject/recovery/contest",
        "/api/v1/subject/returns/request",
        "/api/v1/subject/returns/request-code",
        "/api/v1/subject/returns/complete",
        "/api/v1/subject/returns/object",
        "/api/v1/subject/open-leaves",
    ] {
        assert!(script.contains(route), "{route}");
    }
    let document = include_str!("../../static/me.html");
    assert!(!document.contains("<script>") && !document.contains(" onclick"));
}

#[tokio::test]
async fn a_lost_leave_response_is_recovered_by_replaying_it_or_by_signing_in_again() {
    let world = world().await;
    let (bob_handle, bob_invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    // Another session of bob's, logged out before the leave.
    let (_, logged_out) = login_from(&world, APP, [198, 51, 100, 78]).await;
    let logged_out = logged_out.unwrap();
    let logged_out_csrf = csrf_of(&world, &logged_out).await;
    assert_eq!(
        logout(&world, &logged_out, Some(&logged_out_csrf)).await,
        StatusCode::NO_CONTENT
    );
    let cookie = step_up(&world, &cookie, "leave").await;
    let csrf = csrf_of(&world, &cookie).await;
    let leave_path = "/api/v1/subject/memberships/current/leave";
    let (status, _, first) = subject_call(
        &world,
        "POST",
        leave_path,
        &cookie,
        Some(&csrf),
        Some("bob-lost"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    // The response (and its departure cookie) is lost. The leave revoked this session, but
    // its exact replay resumes a departure session with the original receipt.
    let (status, headers, replay) = subject_call(
        &world,
        "POST",
        leave_path,
        &cookie,
        Some(&csrf),
        Some("bob-lost"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{replay}");
    assert_eq!(replay["result"], first["result"]);
    let resumed = set_cookie_value(&headers, SESSION).unwrap();
    let (_, view) = session(&world, &resumed).await;
    assert_eq!(
        (view["class"].as_str(), view["membership_handle"].as_str()),
        (Some("departure"), Some(bob_handle.as_str()))
    );
    // Bounded: another key, a wrong CSRF token, or a late replay resumes nothing; a second
    // replay replaces the first resumed session.
    let (status, _, refused) = subject_call(
        &world,
        "POST",
        leave_path,
        &cookie,
        Some(&csrf),
        Some("bob-other-key"),
        None,
    )
    .await;
    assert_eq!(
        (status, refused["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("invalid-token"))
    );
    // A session revoked by anything but this leave (here: logout) resumes nothing.
    let (status, _, _) = subject_call(
        &world,
        "POST",
        leave_path,
        &logged_out,
        Some(&logged_out_csrf),
        Some("bob-lost"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let wrong = "A".repeat(43);
    let (status, _, _) = subject_call(
        &world,
        "POST",
        leave_path,
        &cookie,
        Some(&wrong),
        Some("bob-lost"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, headers, _) = subject_call(
        &world,
        "POST",
        leave_path,
        &cookie,
        Some(&csrf),
        Some("bob-lost"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let replaced = set_cookie_value(&headers, SESSION).unwrap();
    assert_eq!(session(&world, &resumed).await.0, StatusCode::UNAUTHORIZED);
    let (status, view) = session(&world, &replaced).await;
    assert_eq!(
        (status, view["class"].as_str()),
        (StatusCode::OK, Some("departure"))
    );
    advance(
        &world,
        ratahq_service::persistence::subject::SUBJECT_LEAVE_RESUME_SECONDS + 1,
    );
    let (status, _, _) = subject_call(
        &world,
        "POST",
        leave_path,
        &cookie,
        Some(&csrf),
        Some("bob-lost"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // The person signs in again instead and gets a departure session limited to closing.
    let (outcome, departure) = login(&world, APP).await;
    assert_eq!(outcome, "/me?signin=ok");
    let departure = departure.unwrap();
    let (_, view) = session(&world, &departure).await;
    assert_eq!(view["class"], "departure");
    assert_problem(
        &leave(&world, &departure, "leave-from-departure").await,
        StatusCode::FORBIDDEN,
        "subject-session-class-insufficient",
    );
    let departure = step_up(&world, &departure, "leave").await;
    let (status, _, closed) = close(&world, &departure, "bob-closes-after-loss").await;
    assert_eq!(status, StatusCode::OK, "{closed}");
    assert_eq!(closed["result"]["state"], "terminated");
    assert_eq!(login(&world, APP).await, (FAILED.to_owned(), None));
}

#[tokio::test]
async fn only_the_session_that_left_resumes_its_departure_never_a_sibling() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let cookie = signed_in(&world, APP, &bob_invitation).await;
    // A sibling session of the same membership, live at the leave, so revoked with `left`.
    let (_, sibling) = login_from(&world, APP, [198, 51, 100, 79]).await;
    let sibling = sibling.unwrap();
    let sibling_csrf = csrf_of(&world, &sibling).await;
    let cookie = step_up(&world, &cookie, "leave").await;
    let csrf = csrf_of(&world, &cookie).await;
    let leave_path = "/api/v1/subject/memberships/current/leave";
    let call = |cookie: String, csrf: String| {
        let world = &world;
        async move {
            subject_call(
                world,
                "POST",
                leave_path,
                &cookie,
                Some(&csrf),
                Some("bob-lost-sibling"),
                None,
            )
            .await
        }
    };
    let (status, _, left) = call(cookie.clone(), csrf.clone()).await;
    assert_eq!(status, StatusCode::OK, "{left}");
    assert_eq!(session(&world, &sibling).await.0, StatusCode::UNAUTHORIZED);
    // The leaving session resumes its departure.
    let (status, headers, _) = call(cookie.clone(), csrf.clone()).await;
    assert_eq!(status, StatusCode::OK);
    let departure = set_cookie_value(&headers, SESSION).unwrap();
    // The sibling, with the same key and its own CSRF token, is refused and changes nothing.
    let (status, headers, refused) = call(sibling.clone(), sibling_csrf.clone()).await;
    assert_eq!(
        (status, refused["code"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("invalid-token"))
    );
    assert!(set_cookie_value(&headers, SESSION).is_none());
    let (status, view) = session(&world, &departure).await;
    assert_eq!(
        (status, view["class"].as_str()),
        (StatusCode::OK, Some("departure"))
    );
}
