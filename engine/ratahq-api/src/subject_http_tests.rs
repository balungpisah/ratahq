//! End-person login over HTTP against the dev/test OpenID provider
//! (`docs/plans/end-person-authentication.md`, P2 acceptance).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
};
use ratahq_service::{IdentityMembershipProvisioning, PersistedService, custody::CustodyMaterial};
use ratahq_store::InMemoryStore;
use ratahq_test_idp::{Knobs, TestIdp};
use serde_json::{Value, json};

use crate::{
    consumer::{ConsumerAppState, Passkeys, consumer_router},
    peer::PeerAddress,
    test_support::{
        MANAGEMENT_APPLICATION, OPERATOR, PUBLIC_ISSUER, TENANT, assertion, command_request,
        config, exchange_token, initialized_service_with_config_at, request, send,
    },
};

const APP: &str = "application-http-consumer";
const ROUTE: &str = "primary";
const CLIENT: &str = "ratahq-subject-client";
const CALLBACK: &str = "https://api.ratahq.test/api/v1/subject/login/callback";
/// The configured site of the person's page; passkeys belong to it.
const SITE: &str = "https://me.ratahq.test";
const SESSION: &str = "__Host-ratahq-subject";
const LOGIN: &str = "__Host-ratahq-subject-login";

struct World {
    app: Router,
    consumer: String,
    service: Arc<tokio::sync::Mutex<PersistedService<InMemoryStore>>>,
    state: ConsumerAppState<InMemoryStore>,
    idp: TestIdp,
    clock: Arc<AtomicU64>,
    store: InMemoryStore,
    invitations: Vec<(String, String)>,
    manager: String,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

async fn provision(
    service: &mut PersistedService<InMemoryStore>,
    application: &str,
    subject: &str,
    at: u64,
) -> (String, String) {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).unwrap();
    let secret = ratahq_identity::InvitationSecret::from_csprng_bytes(bytes);
    let (application, subject) = (application.to_owned(), subject.to_owned());
    service
        .commit(move |owner| {
            let provisioned =
                owner.provision_identity_membership(IdentityMembershipProvisioning {
                    application,
                    tenant: TENANT.to_owned(),
                    subject: subject.clone(),
                    participation_epoch: format!("epoch-{subject}"),
                    account_user: format!("user-{subject}"),
                })?;
            owner.issue_identity_invitation(&provisioned.membership, &secret, at)?;
            Ok((provisioned.handle, secret.expose_once()))
        })
        .await
        .unwrap()
}

/// [`provision`] for a person who already has a membership in another application.
async fn provision_joined(
    service: &mut PersistedService<InMemoryStore>,
    application: &str,
    subject: &str,
    at: u64,
) -> (String, String) {
    let (joined, person) = (application.to_owned(), subject.to_owned());
    service
        .commit(move |owner| {
            owner.provision_joined_membership(IdentityMembershipProvisioning {
                application: joined,
                tenant: TENANT.to_owned(),
                participation_epoch: format!("epoch-{person}"),
                account_user: format!("user-{person}"),
                subject: person,
            })
        })
        .await
        .unwrap();
    provision(service, application, subject, at).await
}

/// `jwks_uri` is where the service may fetch the provider's keys itself, if anywhere.
async fn register_route(world: &World, application: &str, jwks_uri: Option<String>) {
    let body = json!({
        "created_at_unix_seconds": world.clock.load(Ordering::SeqCst),
        "route": ROUTE,
        "issuer": world.idp.issuer(),
        "client_id": CLIENT,
        "redirect_uri": CALLBACK,
        "authorization_endpoint": world.idp.authorization_endpoint(),
        "token_endpoint": world.idp.token_endpoint(),
        "jwks_uri": jwks_uri,
        "namespace_scope_kind": "application",
        "namespace_version": "v1",
        "keys": [world.idp.pinned_key()],
    });
    let (status, _, response) = send(
        &world.app,
        command_request(
            &format!("/api/v1/management/identity/applications/{application}/provider-routes"),
            body,
            &world.manager,
            &format!("route-{application}-registration-key"),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
}

async fn world_with_store(store: InMemoryStore) -> World {
    world_configured(store, None).await
}

/// A world whose per-route start bucket is `(burst, per_second)` instead of the default.
async fn world_configured(store: InMemoryStore, route_bucket: Option<(u32, f64)>) -> World {
    world_with_custody(store, route_bucket, |_, _| {}).await
}

/// A world whose custody material is adjusted once the provider is known.
async fn world_with_custody(
    store: InMemoryStore,
    route_bucket: Option<(u32, f64)>,
    adjust: impl FnOnce(&TestIdp, &mut CustodyMaterial),
) -> World {
    let world = world_with_one_route(store, route_bucket, adjust).await;
    register_route(&world, MANAGEMENT_APPLICATION, None).await;
    world
}

/// The same world before the management application has a sign-in route of its own.
async fn world_with_one_route(
    store: InMemoryStore,
    route_bucket: Option<(u32, f64)>,
    adjust: impl FnOnce(&TestIdp, &mut CustodyMaterial),
) -> World {
    let at = now();
    let clock = Arc::new(AtomicU64::new(at));
    let idp_clock = Arc::clone(&clock);
    let idp = TestIdp::spawn(
        CLIENT,
        "idp-sub-bob",
        Arc::new(move || idp_clock.load(Ordering::SeqCst)),
    )
    .await
    .unwrap();
    let mut service_config = config(at);
    adjust(&idp, &mut service_config.custody);
    let mut service = initialized_service_with_config_at(at, store.clone(), service_config).await;
    let bob_handle = service
        .commit(|owner| {
            owner.provision_identity_membership(IdentityMembershipProvisioning {
                application: APP.to_owned(),
                tenant: TENANT.to_owned(),
                subject: "subject-bob".to_owned(),
                participation_epoch: "epoch-subject-bob".to_owned(),
                account_user: "user-subject-bob".to_owned(),
            })
        })
        .await
        .unwrap()
        .handle;
    let carol = provision(&mut service, MANAGEMENT_APPLICATION, "subject-carol", at).await;
    let state = ConsumerAppState::for_test(
        service,
        PUBLIC_ISSUER,
        Arc::clone(&clock),
        Duration::from_secs(5),
    )
    .unwrap();
    let state = match route_bucket {
        Some((burst, per_second)) => state.with_subject_route_bucket(burst, per_second).unwrap(),
        None => state,
    }
    .with_passkeys(Some(Passkeys::new(SITE).unwrap()));
    let service = Arc::clone(state.shared_service());
    let app = consumer_router(state.clone());
    let manager = exchange_token(&app, at).await;
    let consumer = consumer_token(&app, &manager, at).await;
    let bob_invitation = issue_invitation(&app, &consumer, &bob_handle, "bob-first", at)
        .await
        .1
        .unwrap();
    let bob = (bob_handle, bob_invitation);
    let world = World {
        app,
        consumer,
        service,
        state,
        idp,
        clock,
        store,
        invitations: vec![bob, carol],
        manager,
    };
    register_route(&world, APP, None).await;
    world
}

/// Onboard the consumer application and exchange its own workload (trust-submit) token.
async fn consumer_token(app: &Router, manager: &str, at: u64) -> String {
    let (status, _, onboarded) = send(
        app,
        command_request(
            "/api/v1/management/applications",
            json!({"created_at_unix_seconds": at, "application_id": APP}),
            manager,
            "onboard-consumer-subject-tests",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{onboarded}");
    let body = json!({
        "client_id": "client-http-consumer",
        "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
        "client_assertion": assertion("client-http-consumer", "consumer-http-key", 12, at, 120),
    });
    let (status, _, response) = send(
        app,
        request("POST", "/api/v1/token", body.to_string(), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    response["access_token"].as_str().unwrap().to_owned()
}

/// The application's workload issues one invitation: (status, invitation if shown, body).
async fn issue_invitation(
    app: &Router,
    token: &str,
    handle: &str,
    key: &str,
    at: u64,
) -> (StatusCode, Option<String>, Value) {
    let (status, _, body) = send(
        app,
        command_request(
            &format!("/api/v1/memberships/{handle}/invitations"),
            json!({"created_at_unix_seconds": at}),
            token,
            &format!("invite-{key:_<28}"),
        ),
    )
    .await;
    let invitation = body["result"]["invitation"].as_str().map(str::to_owned);
    (status, invitation, body)
}

/// A world whose management application is still free to become the RataHQ application.
async fn ratahq_world() -> World {
    world_with_one_route(InMemoryStore::new(), None, |_, _| {}).await
}

async fn world() -> World {
    world_with_store(InMemoryStore::new()).await
}

fn set_cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find_map(|cookie| {
            cookie
                .strip_prefix(&format!("{name}="))
                .map(|rest| rest.split(';').next().unwrap_or_default().to_owned())
        })
}

fn location(headers: &HeaderMap) -> String {
    headers
        .get(header::LOCATION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned()
}

/// One started transaction: the authorization URL and the browser-binding cookie.
async fn begin(world: &World, path: &str, body: Value) -> (String, String) {
    let (status, headers, response) = start_as(world, path, body, None, None).await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert!(headers.get_all(header::SET_COOKIE).iter().any(|cookie| {
        let cookie = cookie.to_str().unwrap();
        cookie.starts_with(LOGIN)
            && cookie.contains("Secure")
            && cookie.contains("HttpOnly")
            && cookie.contains("SameSite=Lax")
    }));
    (
        response["authorization_url"].as_str().unwrap().to_owned(),
        set_cookie_value(&headers, LOGIN).unwrap(),
    )
}

/// A start from one client address, optionally presenting a session cookie.
async fn start_as(
    world: &World,
    path: &str,
    body: Value,
    peer: Option<[u8; 4]>,
    session_cookie: Option<&str>,
) -> (StatusCode, HeaderMap, Value) {
    let mut start = request("POST", path, body.to_string(), None);
    if let Some(octets) = peer {
        start
            .extensions_mut()
            .insert(PeerAddress(std::net::SocketAddr::from((octets, 40_000))));
    }
    if let Some(cookie) = session_cookie {
        start.headers_mut().insert(
            header::COOKIE,
            format!("{SESSION}={cookie}").parse().unwrap(),
        );
    }
    send(&world.app, start).await
}

async fn begin_login(world: &World, application: &str) -> (String, String) {
    begin(
        world,
        "/api/v1/subject/login",
        json!({"application": application, "route": ROUTE}),
    )
    .await
}

async fn begin_redeem(world: &World, application: &str, invitation: &str) -> (String, String) {
    begin(
        world,
        "/api/v1/subject/invitations/redeem",
        json!({"application": application, "route": ROUTE, "invitation": invitation}),
    )
    .await
}

/// The provider's redirect back, as a request path.
fn callback_path(world: &World, authorization_url: &str) -> String {
    let target = world.idp.approve(authorization_url).unwrap();
    target
        .strip_prefix("https://api.ratahq.test")
        .unwrap()
        .to_owned()
}

async fn callback(world: &World, path: &str, cookies: &[(&str, &str)]) -> (StatusCode, HeaderMap) {
    let mut builder = Request::builder().method("GET").uri(path);
    if !cookies.is_empty() {
        let header_value = cookies
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; ");
        builder = builder.header(header::COOKIE, header_value);
    }
    let (status, headers, _) = send(&world.app, builder.body(Body::empty()).unwrap()).await;
    (status, headers)
}

/// A complete login: returns the callback outcome location and the session cookie, if any.
async fn login(world: &World, application: &str) -> (String, Option<String>) {
    login_through(world, application, ROUTE).await
}

/// [`login`] through one named provider route.
async fn login_through(world: &World, application: &str, route: &str) -> (String, Option<String>) {
    let (url, binding) = begin(
        world,
        "/api/v1/subject/login",
        json!({"application": application, "route": route}),
    )
    .await;
    let path = callback_path(world, &url);
    let (status, headers) = callback(world, &path, &[(LOGIN, &binding)]).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    (location(&headers), set_cookie_value(&headers, SESSION))
}

async fn redeem(world: &World, application: &str, invitation: &str) -> String {
    let (url, binding) = begin_redeem(world, application, invitation).await;
    let path = callback_path(world, &url);
    let (status, headers) = callback(world, &path, &[(LOGIN, &binding)]).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    location(&headers)
}

async fn session(world: &World, cookie: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("GET")
        .uri("/api/v1/subject/session")
        .header(header::COOKIE, format!("{SESSION}={cookie}"))
        .body(Body::empty())
        .unwrap();
    let (status, _, body) = send(&world.app, request).await;
    (status, body)
}

async fn logout(world: &World, cookie: &str, csrf: Option<&str>) -> StatusCode {
    let mut builder = Request::builder()
        .method("POST")
        .uri("/api/v1/subject/logout")
        .header(header::COOKIE, format!("{SESSION}={cookie}"));
    if let Some(csrf) = csrf {
        builder = builder.header("x-csrf-token", csrf);
    }
    send(&world.app, builder.body(Body::empty()).unwrap())
        .await
        .0
}

fn advance(world: &World, seconds: u64) {
    world.clock.fetch_add(seconds, Ordering::SeqCst);
}

const FAILED: &str = "/me?signin=failed";

#[tokio::test]
async fn an_invited_person_redeems_then_signs_in_and_sees_only_their_handle() {
    let world = world().await;
    let (bob_handle, bob_invitation) = world.invitations[0].clone();
    // Before redemption the IdP principal is unbound: the same outcome as any refusal.
    let (outcome, cookie) = login(&world, APP).await;
    assert_eq!((outcome.as_str(), cookie), (FAILED, None));
    assert_eq!(
        redeem(&world, APP, &bob_invitation).await,
        "/me?signin=redeemed"
    );
    let (outcome, cookie) = login(&world, APP).await;
    assert_eq!(outcome, "/me?signin=ok");
    let cookie = cookie.unwrap();
    let (status, view) = session(&world, &cookie).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["membership_handle"], bob_handle);
    assert_eq!(view["application"], APP);
    assert_eq!(view["class"], "ordinary");
    assert!(!view.to_string().contains("subject-bob"), "{view}");
    // Tenant history records the redemption by handle, never by canonical subject.
    let (status, _, history) = send(
        &world.app,
        request(
            "GET",
            "/api/v1/management/history?kind=identity-invitation-redeemed",
            Body::empty(),
            Some(&world.manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{history}");
    let events = history["events"].as_array().unwrap();
    assert_eq!(events.len(), 1, "{history}");
    assert_eq!(events[0]["target"]["resource_id"], bob_handle);
    let text = history.to_string();
    assert!(
        !text.contains("subject-bob") && !text.contains(&bob_invitation[5..]),
        "{text}"
    );
}

#[tokio::test]
async fn an_invitation_is_single_use_expires_and_binds_only_its_own_membership() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    let (_, carol_invitation) = world.invitations[1].clone();
    // Wrong membership: bob's invitation through the other application's route.
    assert_eq!(
        redeem(&world, MANAGEMENT_APPLICATION, &bob_invitation).await,
        FAILED
    );
    assert_eq!(
        redeem(&world, APP, &bob_invitation).await,
        "/me?signin=redeemed"
    );
    // Single use: the same invitation again, for another provider subject.
    world.idp.set_subject("idp-sub-mallory");
    assert_eq!(redeem(&world, APP, &bob_invitation).await, FAILED);
    // Expiry: carol's invitation is 24 h old.
    advance(&world, 24 * 60 * 60 + 1);
    world.idp.set_subject("idp-sub-carol");
    assert_eq!(
        redeem(&world, MANAGEMENT_APPLICATION, &carol_invitation).await,
        FAILED
    );
    let (outcome, _) = login(&world, MANAGEMENT_APPLICATION).await;
    assert_eq!(outcome, FAILED);
}

#[tokio::test]
async fn replayed_state_code_and_nonce_and_a_swapped_browser_cookie_are_refused() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    assert_eq!(
        redeem(&world, APP, &bob_invitation).await,
        "/me?signin=redeemed"
    );
    // Replayed state: the second use of one callback fails.
    let (url, binding) = begin_login(&world, APP).await;
    let path = callback_path(&world, &url);
    let (_, first) = callback(&world, &path, &[(LOGIN, &binding)]).await;
    assert_eq!(location(&first), "/me?signin=ok");
    let (_, replay) = callback(&world, &path, &[(LOGIN, &binding)]).await;
    assert_eq!(location(&replay), FAILED);
    assert!(set_cookie_value(&replay, SESSION).is_none());
    // The same state with a fresh, valid provider code still fails: the transaction itself is
    // single use, independent of the provider's own code reuse check.
    let fresh_code_same_state = callback_path(&world, &url);
    let (_, reused_state) = callback(&world, &fresh_code_same_state, &[(LOGIN, &binding)]).await;
    assert_eq!(location(&reused_state), FAILED);
    assert!(set_cookie_value(&reused_state, SESSION).is_none());
    // Replayed code under a fresh transaction: the provider's code is single use.
    let (fresh_url, fresh_binding) = begin_login(&world, APP).await;
    let fresh_state = url::Url::parse(&fresh_url)
        .unwrap()
        .query_pairs()
        .find(|(key, _)| key == "state")
        .unwrap()
        .1
        .into_owned();
    let old_code = url::Url::parse(&format!("https://x{path}"))
        .unwrap()
        .query_pairs()
        .find(|(key, _)| key == "code")
        .unwrap()
        .1
        .into_owned();
    let (_, reused) = callback(
        &world,
        &format!("/api/v1/subject/login/callback?state={fresh_state}&code={old_code}"),
        &[(LOGIN, &fresh_binding)],
    )
    .await;
    assert_eq!(location(&reused), FAILED);
    // Wrong nonce in the ID token.
    world.idp.set_knobs(Knobs {
        wrong_nonce: Some("nonce-from-another-transaction".to_owned()),
        ..Knobs::default()
    });
    assert_eq!(login(&world, APP).await.0, FAILED);
    world.idp.set_knobs(Knobs::default());
    // Swapped browser cookie: transaction A completed with transaction B's binding.
    let (url_a, _binding_a) = begin_login(&world, APP).await;
    let (_url_b, binding_b) = begin_login(&world, APP).await;
    let path_a = callback_path(&world, &url_a);
    let (_, swapped) = callback(&world, &path_a, &[(LOGIN, &binding_b)]).await;
    assert_eq!(location(&swapped), FAILED);
    // No cookie, and an ambiguous duplicate cookie, also fail.
    let (url_c, binding_c) = begin_login(&world, APP).await;
    let path_c = callback_path(&world, &url_c);
    let (_, duplicated) =
        callback(&world, &path_c, &[(LOGIN, &binding_c), (LOGIN, &binding_c)]).await;
    assert_eq!(location(&duplicated), FAILED);
    // An `iss` that is not the route's issuer (mix-up) fails.
    let (url_d, binding_d) = begin_login(&world, APP).await;
    let path_d = callback_path(&world, &url_d).replace("iss=http", "iss=https");
    let (_, mixed) = callback(&world, &path_d, &[(LOGIN, &binding_d)]).await;
    assert_eq!(location(&mixed), FAILED);
}

#[tokio::test]
async fn login_rotates_the_session_and_logout_requires_the_sessions_csrf_token() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    assert_eq!(
        redeem(&world, APP, &bob_invitation).await,
        "/me?signin=redeemed"
    );
    let (_, first) = login(&world, APP).await;
    let first = first.unwrap();
    // Rotation: starting a sign-in (a same-site request, so the Strict session cookie is
    // present) revokes the presented session and clears its cookie; the new sign-in then
    // issues a different one.
    let (status, start_headers, started) = start_as(
        &world,
        "/api/v1/subject/login",
        json!({"application": APP, "route": ROUTE}),
        None,
        Some(&first),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert_eq!(
        set_cookie_value(&start_headers, SESSION).as_deref(),
        Some("")
    );
    let binding = set_cookie_value(&start_headers, LOGIN).unwrap();
    let url = started["authorization_url"].as_str().unwrap().to_owned();
    assert_eq!(session(&world, &first).await.0, StatusCode::UNAUTHORIZED);
    let path = callback_path(&world, &url);
    let (_, headers) = callback(&world, &path, &[(LOGIN, &binding)]).await;
    let second = set_cookie_value(&headers, SESSION).unwrap();
    assert_ne!(first, second);
    assert_eq!(session(&world, &first).await.0, StatusCode::UNAUTHORIZED);
    let (status, view) = session(&world, &second).await;
    assert_eq!(status, StatusCode::OK);
    let csrf = view["csrf_token"].as_str().unwrap().to_owned();
    // CSRF: missing and wrong tokens refuse; the session survives them.
    assert_eq!(
        logout(&world, &second, None).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        logout(&world, &second, Some("forged")).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(session(&world, &second).await.0, StatusCode::OK);
    assert_eq!(
        logout(&world, &second, Some(&csrf)).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(session(&world, &second).await.0, StatusCode::UNAUTHORIZED);
    // A garbage cookie is the same refusal.
    assert_eq!(
        session(&world, "not-a-handle").await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn sessions_expire_when_idle_and_absolutely() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    assert_eq!(
        redeem(&world, APP, &bob_invitation).await,
        "/me?signin=redeemed"
    );
    let idle = ratahq_service::persistence::subject::SUBJECT_SESSION_IDLE_SECONDS;
    let absolute = ratahq_service::persistence::subject::SUBJECT_SESSION_ABSOLUTE_SECONDS;
    let (_, cookie) = login(&world, APP).await;
    let cookie = cookie.unwrap();
    advance(&world, idle + 1);
    assert_eq!(session(&world, &cookie).await.0, StatusCode::UNAUTHORIZED);
    // Absolute: kept busy within the idle bound, it still ends at its absolute expiry.
    let (_, cookie) = login(&world, APP).await;
    let cookie = cookie.unwrap();
    let mut elapsed = 0;
    while elapsed + idle / 2 < absolute {
        advance(&world, idle / 2);
        elapsed += idle / 2;
        assert_eq!(
            session(&world, &cookie).await.0,
            StatusCode::OK,
            "at {elapsed}"
        );
    }
    advance(&world, absolute - elapsed);
    assert_eq!(session(&world, &cookie).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn an_identity_epoch_change_revokes_every_session_of_the_membership() {
    let store = InMemoryStore::new();
    let world = world_with_store(store.clone()).await;
    let (_, bob_invitation) = world.invitations[0].clone();
    assert_eq!(
        redeem(&world, APP, &bob_invitation).await,
        "/me?signin=redeemed"
    );
    let first = login(&world, APP).await.1.unwrap();
    let second = login(&world, APP).await.1.unwrap();
    assert_eq!(session(&world, &first).await.0, StatusCode::OK);
    // An operator-channel suspension moves the membership epoch.
    suspend_bob(&world).await;
    assert_eq!(session(&world, &first).await.0, StatusCode::UNAUTHORIZED);
    // The whole family was revoked, not only the session that noticed.
    let mut family = Vec::new();
    for verifier_session in [&first, &second] {
        family.push(session(&world, verifier_session).await.0);
    }
    assert_eq!(family, vec![StatusCode::UNAUTHORIZED; 2]);
}

/// Suspend bob's membership through the operator channel of the same durable service.
async fn suspend_bob(world: &World) {
    let mut service = world.service.lock().await;
    let membership = service
        .service()
        .identity()
        .pair_reserving_membership(
            &ratahq_engine::SubjectId::new("subject-bob").unwrap(),
            &ratahq_identity::ApplicationId::new(APP).unwrap(),
        )
        .map(|record| record.membership_id.to_string())
        .unwrap();
    service
        .commit(move |owner| {
            owner.transition_identity_membership(
                "client-http-management",
                &membership,
                ratahq_identity::MembershipTransition::Suspend,
                "incident",
            )
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn a_session_survives_a_restart_and_is_revalidated_against_restored_state() {
    let store = InMemoryStore::new();
    let world = world_with_store(store.clone()).await;
    let (_, bob_invitation) = world.invitations[0].clone();
    assert_eq!(
        redeem(&world, APP, &bob_invitation).await,
        "/me?signin=redeemed"
    );
    let cookie = login(&world, APP).await.1.unwrap();
    let at = world.clock.load(Ordering::SeqCst);
    // A second process over the same durable store, with the same custody.
    let restarted = PersistedService::start(config(at), world.store.clone())
        .await
        .unwrap();
    let state = ConsumerAppState::for_test(
        restarted,
        PUBLIC_ISSUER,
        Arc::clone(&world.clock),
        Duration::from_secs(5),
    )
    .unwrap();
    let restarted_app = consumer_router(state);
    let request = Request::builder()
        .method("GET")
        .uri("/api/v1/subject/session")
        .header(header::COOKIE, format!("{SESSION}={cookie}"))
        .body(Body::empty())
        .unwrap();
    let (status, _, view) = send(&restarted_app, request).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["membership_handle"], world.invitations[0].0);
}

#[tokio::test]
async fn the_code_exchange_is_bounded_and_never_follows_the_provider() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    assert_eq!(
        redeem(&world, APP, &bob_invitation).await,
        "/me?signin=redeemed"
    );
    for knobs in [
        Knobs {
            token_redirect: Some("http://127.0.0.1:9/internal".to_owned()),
            ..Knobs::default()
        },
        Knobs {
            oversized_token_response: true,
            ..Knobs::default()
        },
        Knobs {
            token_error_status: Some(400),
            ..Knobs::default()
        },
        Knobs {
            auth_time_offset: 10_000,
            ..Knobs::default()
        },
    ] {
        world.idp.set_knobs(knobs.clone());
        assert_eq!(
            login(&world, APP).await,
            (FAILED.to_owned(), None),
            "{knobs:?}"
        );
    }
    world.idp.set_knobs(Knobs::default());
    assert_eq!(login(&world, APP).await.0, "/me?signin=ok");
    // Key rotation at the provider without a route key-set update: refused.
    world.idp.rotate_key(77, "test-idp-key-2");
    assert_eq!(login(&world, APP).await.0, FAILED);
}

#[tokio::test]
async fn unknown_routes_and_malformed_starts_are_the_same_collapsed_refusal() {
    let world = world().await;
    for body in [
        json!({"application": APP, "route": "absent"}),
        json!({"application": "application-unknown", "route": ROUTE}),
        json!({"application": "bad app", "route": ROUTE}),
    ] {
        let (status, _, problem) = send(
            &world.app,
            request("POST", "/api/v1/subject/login", body.to_string(), None),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{problem}");
        assert_eq!(problem["code"], "invalid-token");
    }
    let (status, _, _) = send(
        &world.app,
        request(
            "POST",
            "/api/v1/subject/login",
            json!({"application": APP, "route": ROUTE, "role": "admin"}).to_string(),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // A callback with no transaction at all.
    let (status, headers) =
        callback(&world, "/api/v1/subject/login/callback?state=x&code=y", &[]).await;
    assert_eq!(
        (status, location(&headers).as_str()),
        (StatusCode::SEE_OTHER, FAILED)
    );
    // A query that does not parse ends the same way.
    let (status, headers) = callback(
        &world,
        "/api/v1/subject/login/callback?state=x&state=y",
        &[],
    )
    .await;
    assert_eq!(
        (status, location(&headers).as_str()),
        (StatusCode::SEE_OTHER, FAILED)
    );
}

#[tokio::test]
async fn only_the_applications_own_workload_issues_invitations_and_sees_the_secret_once() {
    let world = world().await;
    let at = world.clock.load(Ordering::SeqCst);
    let (bob_handle, first_invitation) = world.invitations[0].clone();
    let (carol_handle, _) = world.invitations[1].clone();
    // A fresh issue shows the secret once.
    let (status, shown, body) =
        issue_invitation(&world.app, &world.consumer, &bob_handle, "bob-second", at).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let shown = shown.unwrap();
    assert!(shown.starts_with("inv1_"));
    // An exact replay returns the durable result without it.
    let (status, replayed, body) =
        issue_invitation(&world.app, &world.consumer, &bob_handle, "bob-second", at).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(replayed, None);
    assert!(!body.to_string().contains(&shown[5..]), "{body}");
    // The newest invitation is the one that redeems; the replaced first one does not.
    assert_eq!(redeem(&world, APP, &first_invitation).await, FAILED);
    assert_eq!(redeem(&world, APP, &shown).await, "/me?signin=redeemed");
    // Bob has signed in, so nobody is invited to that membership again. The receipt still answers.
    let (status, again, problem) =
        issue_invitation(&world.app, &world.consumer, &bob_handle, "bob-third", at).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    assert_eq!(problem["code"], "membership-not-admitted");
    assert_eq!(again, None);
    let (status, _, body) =
        issue_invitation(&world.app, &world.consumer, &bob_handle, "bob-second", at).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // The consumer workload of APP cannot issue for a membership of another application.
    let (status, shown_foreign, problem) = issue_invitation(
        &world.app,
        &world.consumer,
        &carol_handle,
        "carol-foreign",
        at,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    assert_eq!(problem["code"], "membership-not-admitted");
    assert_eq!(shown_foreign, None);
    // The application's platform handle is no membership: refused alike.
    let platform = ratahq_contract::platform_handle(TENANT, APP);
    let (status, shown_platform, problem) = issue_invitation(
        &world.app,
        &world.consumer,
        &platform,
        "platform-invite",
        at,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    assert_eq!(problem["code"], "membership-not-admitted");
    assert_eq!(shown_platform, None);
    // Management cannot issue at all, even for its own application's membership.
    for handle in [&bob_handle, &carol_handle] {
        let (status, shown_management, problem) =
            issue_invitation(&world.app, &world.manager, handle, "manager-issue", at).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{problem}");
        assert_eq!(problem["code"], "access_token_scope_insufficient");
        assert_eq!(shown_management, None);
    }
    // Tenant history records each issue by handle and never carries a secret.
    let (status, _, history) = send(
        &world.app,
        request(
            "GET",
            "/api/v1/management/history?kind=identity-invitation-issued",
            Body::empty(),
            Some(&world.manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{history}");
    let events = history["events"].as_array().unwrap();
    assert_eq!(events.len(), 2, "{history}");
    assert!(
        events
            .iter()
            .all(|event| event["target"]["resource_id"] == bob_handle)
    );
    let text = history.to_string();
    assert!(
        !text.contains("inv1_")
            && !text.contains(&shown[5..])
            && !text.contains(&first_invitation[5..]),
        "{text}"
    );
}

#[tokio::test]
async fn one_peer_at_its_limit_does_not_block_another_and_each_route_is_capped() {
    let per_peer = crate::consumer::SUBJECT_MAX_PENDING_PER_PEER;
    let per_route = crate::consumer::SUBJECT_MAX_PENDING_PER_ROUTE;
    // The per-route start bucket is widened here so the pending cap itself is what refuses.
    let world = world_configured(InMemoryStore::new(), Some((per_route as u32 + 16, 0.0))).await;
    let login = |application: &str| json!({"application": application, "route": ROUTE});
    for _ in 0..per_peer {
        assert_eq!(
            start_as(
                &world,
                "/api/v1/subject/login",
                login(APP),
                Some([198, 51, 100, 1]),
                None
            )
            .await
            .0,
            StatusCode::OK
        );
    }
    assert_eq!(
        start_as(
            &world,
            "/api/v1/subject/login",
            login(APP),
            Some([198, 51, 100, 1]),
            None
        )
        .await
        .0,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        start_as(
            &world,
            "/api/v1/subject/login",
            login(APP),
            Some([198, 51, 100, 2]),
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    // Fill APP's route to its cap from many distinct peers.
    let mut held = per_peer + 1;
    let mut index: u32 = 0;
    while held < per_route {
        let peer = [203, 0, (index / 250) as u8, (index % 250) as u8 + 1];
        for _ in 0..per_peer.min(per_route - held) {
            assert_eq!(
                start_as(
                    &world,
                    "/api/v1/subject/login",
                    login(APP),
                    Some(peer),
                    None
                )
                .await
                .0,
                StatusCode::OK
            );
            held += 1;
        }
        index += 1;
    }
    assert_eq!(
        start_as(
            &world,
            "/api/v1/subject/login",
            login(APP),
            Some([192, 0, 2, 200]),
            None
        )
        .await
        .0,
        StatusCode::SERVICE_UNAVAILABLE
    );
    // The other application's route is unaffected.
    assert_eq!(
        start_as(
            &world,
            "/api/v1/subject/login",
            login(MANAGEMENT_APPLICATION),
            Some([192, 0, 2, 200]),
            None
        )
        .await
        .0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_callback_without_iss_is_refused() {
    let world = world().await;
    let (_, bob_invitation) = world.invitations[0].clone();
    assert_eq!(
        redeem(&world, APP, &bob_invitation).await,
        "/me?signin=redeemed"
    );
    let (url, binding) = begin_login(&world, APP).await;
    let path = callback_path(&world, &url);
    let without_iss = path
        .split('&')
        .filter(|part| !part.starts_with("iss="))
        .collect::<Vec<_>>()
        .join("&");
    assert!(!without_iss.contains("iss="));
    let (_, headers) = callback(&world, &without_iss, &[(LOGIN, &binding)]).await;
    assert_eq!(location(&headers), FAILED);
}

#[tokio::test]
async fn the_me_document_is_served_by_the_api_with_a_strict_policy() {
    use tower::ServiceExt as _;
    let world = world().await;
    for (path, kind) in [
        ("/me", "text/html"),
        ("/static/me.js", "application/javascript"),
    ] {
        let response = world
            .app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{path}");
        let headers = response.headers();
        assert!(
            headers[header::CONTENT_TYPE]
                .to_str()
                .unwrap()
                .starts_with(kind)
        );
        let csp = headers["content-security-policy"].to_str().unwrap();
        assert!(
            csp.contains("script-src 'self'") && csp.contains("frame-ancestors 'none'"),
            "{csp}"
        );
        assert!(!csp.contains("unsafe"), "{csp}");
    }
    let script = include_str!("../static/me.js");
    assert!(!script.contains("params.get(\"application\")"));
    for forbidden in ["/operator", "/api/v1/management", "Authorization"] {
        assert!(!script.contains(forbidden), "{forbidden}");
    }
}

/// A start from one IPv6 address (each distinct /64 is its own peer key).
async fn start_from_v6(
    world: &World,
    application: &str,
    address: std::net::Ipv6Addr,
) -> StatusCode {
    let mut start = request(
        "POST",
        "/api/v1/subject/login",
        json!({"application": application, "route": ROUTE}).to_string(),
        None,
    );
    start
        .extensions_mut()
        .insert(PeerAddress(std::net::SocketAddr::from((address, 40_000))));
    send(&world.app, start).await.0
}

#[tokio::test]
async fn rotating_ipv6_prefixes_cannot_drain_one_route_past_its_start_bucket() {
    let burst = crate::consumer::SUBJECT_STARTS_BURST_PER_ROUTE;
    // The production burst, with refill off so a slow run cannot earn an extra token.
    let world = world_configured(InMemoryStore::new(), Some((burst, 0.0))).await;
    let v6 = |index: u32| {
        std::net::Ipv6Addr::new(
            0x2001,
            0x0db9,
            (index >> 16) as u16,
            index as u16,
            0,
            0,
            0,
            1,
        )
    };
    // One start from each of `burst` distinct /64s: each peer is far under its own limits.
    for index in 0..burst {
        assert_eq!(
            start_from_v6(&world, APP, v6(index)).await,
            StatusCode::OK,
            "{index}"
        );
    }
    // A fresh /64 is refused: the route's bucket, not any per-peer limit, is exhausted.
    let limited = || crate::test_support::exported("ratahq_subject_rate_limited_total");
    let before = limited();
    for index in burst..burst + 50 {
        assert_eq!(
            start_from_v6(&world, APP, v6(index)).await,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }
    // The counter is process-wide, but no other test is limited this often.
    assert!(limited() >= before + 50);
    // Far fewer than the per-route pending cap were held, so the bucket did the refusing.
    assert!(burst < crate::consumer::SUBJECT_MAX_PENDING_PER_ROUTE as u32);
    // Another route keeps its own bucket.
    assert_eq!(
        start_from_v6(&world, MANAGEMENT_APPLICATION, v6(burst + 50)).await,
        StatusCode::OK
    );
    // One peer that keeps starting is refused by its own bucket, and that is counted too.
    let before = limited();
    for _ in 0..60 {
        start_from_v6(&world, MANAGEMENT_APPLICATION, v6(burst + 50)).await;
    }
    assert!(limited() >= before + 40);
}

mod actions;
mod client_secret;
mod provider_keys;
