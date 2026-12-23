//! The service refreshes a route's provider keys itself, from the address registered with it.

use ratahq_identity::{ProviderRoute, domain::ProviderRouteId};

use super::*;

/// A second route of [`APP`] that names its provider's key-set address.
const REFRESHED: &str = "refreshed";
const OK: &str = "/me?signin=ok";

/// Bob, bound, on a route the service keeps current from the provider's own address.
async fn refreshed_world() -> World {
    let world = world().await;
    let (_, invitation) = world.invitations[0].clone();
    assert_eq!(
        redeem(&world, APP, &invitation).await,
        "/me?signin=redeemed"
    );
    let (status, _, response) = send(
        &world.app,
        command_request(
            &format!("/api/v1/management/identity/applications/{APP}/provider-routes"),
            json!({
                "created_at_unix_seconds": world.clock.load(Ordering::SeqCst),
                "route": REFRESHED,
                "issuer": world.idp.issuer(),
                "client_id": CLIENT,
                "redirect_uri": CALLBACK,
                "authorization_endpoint": world.idp.authorization_endpoint(),
                "token_endpoint": world.idp.token_endpoint(),
                "jwks_uri": world.idp.jwks_uri(),
                "namespace_scope_kind": "application",
                "namespace_version": "v1",
                "keys": [world.idp.pinned_key()],
            }),
            &world.manager,
            "route-refreshed-registration-key",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    let view = &response["result"]["route"];
    assert_eq!(view["jwks_uri"], json!(world.idp.jwks_uri()));
    assert_eq!(
        view["keys_valid_until_unix_seconds"],
        json!(world.clock.load(Ordering::SeqCst) + ratahq_identity::KEY_SET_MAX_AGE_SECONDS)
    );
    world
}

async fn sign_in(world: &World) -> String {
    login_through(world, APP, REFRESHED).await.0
}

async fn route(world: &World) -> ProviderRoute {
    world
        .service
        .lock()
        .await
        .service()
        .identity()
        .provider_route(
            &ratahq_identity::ApplicationId::new(APP).unwrap(),
            &ProviderRouteId::new(REFRESHED).unwrap(),
        )
        .unwrap()
        .clone()
}

/// The recorded refreshes: (key-set version, key ids, whether the keys changed).
async fn recorded(world: &World) -> Vec<(u64, Vec<String>, bool)> {
    world
        .service
        .lock()
        .await
        .service()
        .identity()
        .events()
        .iter()
        .filter_map(|event| match &event.kind {
            ratahq_identity::IdentityEventKind::ProviderRouteKeysRefreshed {
                route,
                key_set_version,
                key_ids,
                keys_changed,
                ..
            } => {
                assert_eq!(route, REFRESHED);
                assert_eq!(event.actor.actor_ref.as_str(), "provider-key-refresh");
                assert!(!event.dependency_fence.revoke_sessions);
                Some((*key_set_version, key_ids.clone(), *keys_changed))
            }
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn sign_in_survives_the_provider_changing_its_key() {
    let world = refreshed_world().await;
    assert_eq!(sign_in(&world).await, OK);
    assert_eq!(world.idp.jwks_requests(), 0);

    world.idp.rotate_key(77, "test-idp-key-2");
    assert_eq!(sign_in(&world).await, OK);
    let route = route(&world).await;
    assert_eq!(route.key_set_version(), 2);
    assert_eq!(route.key_ids(), ["test-idp-key-2"]);
    assert_eq!(
        recorded(&world).await,
        [(2, vec!["test-idp-key-2".to_owned()], true)]
    );

    // The new key is pinned: no further request, and a route without an address never asks.
    assert_eq!(sign_in(&world).await, OK);
    assert_eq!(world.idp.jwks_requests(), 1);
    assert_eq!(login(&world, APP).await.0, FAILED);
    assert_eq!(world.idp.jwks_requests(), 1);
}

#[tokio::test]
async fn a_routine_key_change_ends_no_session() {
    let world = refreshed_world().await;
    let (outcome, cookie) = login_through(&world, APP, REFRESHED).await;
    assert_eq!(outcome, OK);
    let cookie = cookie.unwrap();
    let (status, before) = session(&world, &cookie).await;
    assert_eq!(status, StatusCode::OK, "{before}");

    world.idp.rotate_key(77, "test-idp-key-2");
    world.state.refresh_due_provider_keys().await.unwrap();
    assert_eq!(route(&world).await.key_ids(), ["test-idp-key-2"]);
    let (status, after) = session(&world, &cookie).await;
    assert_eq!(status, StatusCode::OK, "{after}");
    assert_eq!(after["membership_handle"], before["membership_handle"]);
}

#[tokio::test]
async fn an_administrator_setting_the_same_keys_starts_a_new_time_limit() {
    let world = refreshed_world().await;
    let limit = route(&world).await.keys_valid_until().unwrap();
    advance(&world, 60);
    let set_same_keys = |route: &str| {
        command_request(
            &format!("/api/v1/management/identity/applications/{APP}/provider-routes/{route}/keys"),
            json!({
                "created_at_unix_seconds": world.clock.load(Ordering::SeqCst),
                "keys": [world.idp.pinned_key()],
            }),
            &world.manager,
            &format!("same-keys-confirmation-{route}"),
        )
    };
    let (status, _, response) = send(&world.app, set_same_keys(REFRESHED)).await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert_eq!(route(&world).await.keys_valid_until(), Some(limit + 60));
    // A route without an address has no limit to move.
    let (status, _, response) = send(&world.app, set_same_keys(ROUTE)).await;
    assert_eq!(status, StatusCode::CONFLICT, "{response}");
}

/// The administrator sets the route's keys.
async fn set_keys(world: &World, keys: Vec<Value>, key: &str) -> Value {
    let (status, _, response) = send(
        &world.app,
        command_request(
            &format!(
                "/api/v1/management/identity/applications/{APP}/provider-routes/{REFRESHED}/keys"
            ),
            json!({
                "created_at_unix_seconds": world.clock.load(Ordering::SeqCst),
                "keys": keys,
            }),
            &world.manager,
            &format!("set-route-keys-{key:_<20}"),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    response["result"]["route"].clone()
}

/// The recorded events of one kind on the route, with whether each says that sessions end.
async fn events_named(world: &World, reason: &str) -> Vec<(Value, bool)> {
    let service = world.service.lock().await;
    let events = service.service().identity().events();
    events
        .iter()
        .filter(|event| event.reason_class == reason)
        .map(|event| {
            (
                serde_json::to_value(&event.kind).unwrap(),
                event.dependency_fence.revoke_sessions,
            )
        })
        .collect()
}

#[tokio::test]
async fn a_key_the_operator_dropped_stays_dropped() {
    let world = refreshed_world().await;
    let first = world.idp.pinned_key();
    world.idp.rotate_key(77, "test-idp-key-2");
    let second = world.idp.pinned_key();
    world.idp.rotate_key(41, "test-idp-key-1");
    let publish = |keys: Vec<Value>| {
        world.idp.set_knobs(Knobs {
            jwks_document: Some(json!({ "keys": keys })),
            ..Knobs::default()
        });
    };
    let view = set_keys(&world, vec![second.clone()], "drop-first").await;
    assert_eq!(view["dropped_key_ids"], json!(["test-idp-key-1"]));

    // The provider still publishes it, beside a key that is in use, and signs with it.
    publish(vec![first.clone(), second]);
    let status = world.state.refresh_due_provider_keys().await.unwrap();
    assert_eq!((status.failing, status.expired), (0, 0));
    assert_eq!(sign_in(&world).await, FAILED);
    assert_eq!(route(&world).await.key_ids(), ["test-idp-key-2"]);

    // The provider publishes nothing else: sign-in stays refused and the alert's gauge rises.
    let mut renamed = first.clone();
    renamed["kid"] = json!("test-idp-key-3");
    publish(vec![first.clone(), renamed]);
    advance(&world, 61);
    assert_eq!(sign_in(&world).await, FAILED);
    let status = world.state.refresh_due_provider_keys().await.unwrap();
    assert_eq!((status.failing, status.expired), (1, 0));
    let skipped = events_named(&world, "provider-route-dropped-keys-skipped").await;
    assert_eq!(skipped.len(), 1, "{skipped:?}");
    assert!(skipped[0].0.to_string().contains("test-idp-key-1"));

    // Only the operator brings it back.
    let view = set_keys(&world, vec![first.clone()], "bring-back").await;
    assert_eq!(view["dropped_key_ids"], json!(["test-idp-key-2"]));
    assert_eq!(sign_in(&world).await, OK);
    publish(vec![first]);
    advance(&world, 3600);
    let status = world.state.refresh_due_provider_keys().await.unwrap();
    assert_eq!(status.failing, 0);
    assert_eq!(sign_in(&world).await, OK);
}

#[tokio::test]
async fn confirming_unchanged_keys_records_that_no_session_ends() {
    let world = refreshed_world().await;
    let first = world.idp.pinned_key();
    set_keys(&world, vec![first.clone()], "unchanged").await;
    world.idp.rotate_key(77, "test-idp-key-2");
    set_keys(&world, vec![world.idp.pinned_key()], "changed").await;
    let ends: Vec<bool> = events_named(&world, "provider-route-keys-rotated")
        .await
        .into_iter()
        .map(|(_, ends)| ends)
        .collect();
    assert_eq!(ends, [false, true]);
}

#[tokio::test]
async fn a_failed_refresh_keeps_the_old_keys_until_their_time_limit() {
    let world = refreshed_world().await;
    let limit = route(&world).await.keys_valid_until().unwrap();
    world.idp.set_knobs(Knobs {
        jwks_error_status: Some(503),
        ..Knobs::default()
    });
    let status = world.state.refresh_due_provider_keys().await.unwrap();
    assert_eq!((status.failing, status.expired), (1, 0));
    assert_eq!(sign_in(&world).await, OK);

    world.clock.store(limit - 1, Ordering::SeqCst);
    assert_eq!(sign_in(&world).await, OK);
    world.clock.store(limit, Ordering::SeqCst);
    assert_eq!(sign_in(&world).await, FAILED);
    let status = world.state.refresh_due_provider_keys().await.unwrap();
    assert_eq!((status.failing, status.expired), (1, 1));
    assert_eq!(recorded(&world).await, []);

    // The provider answers again: the next sign-in works and the limit moves.
    world.idp.set_knobs(Knobs::default());
    advance(&world, 61);
    assert_eq!(sign_in(&world).await, OK);
    assert!(route(&world).await.keys_valid_until().unwrap() > limit);
    assert_eq!(
        recorded(&world).await,
        [(1, vec!["test-idp-key-1".to_owned()], false)]
    );
    let status = world.state.refresh_due_provider_keys().await.unwrap();
    assert_eq!((status.failing, status.expired), (0, 0));
}

#[tokio::test]
async fn the_scheduled_refresh_drops_a_retired_key_and_records_only_changes() {
    let world = refreshed_world().await;
    let status = world.state.refresh_due_provider_keys().await.unwrap();
    assert_eq!((status.failing, status.expired), (0, 0));
    assert_eq!(world.idp.jwks_requests(), 1);
    // Fresh and unchanged: nothing to record, and nothing due before the next interval.
    assert_eq!(recorded(&world).await, []);
    world.state.refresh_due_provider_keys().await.unwrap();
    assert_eq!(world.idp.jwks_requests(), 1);

    world.idp.rotate_key(77, "test-idp-key-2");
    advance(&world, 3600);
    world.state.refresh_due_provider_keys().await.unwrap();
    assert_eq!(world.idp.jwks_requests(), 2);
    assert_eq!(route(&world).await.key_ids(), ["test-idp-key-2"]);
    assert_eq!(recorded(&world).await.len(), 1);
    // The retired key no longer signs anyone in.
    world.idp.rotate_key(41, "test-idp-key-1");
    world.idp.set_knobs(Knobs {
        jwks_error_status: Some(503),
        ..Knobs::default()
    });
    assert_eq!(sign_in(&world).await, FAILED);
}

#[tokio::test]
async fn only_a_usable_answer_from_the_registered_address_replaces_the_keys() {
    let world = refreshed_world().await;
    let key = |seed: u8, kid: &str| {
        world.idp.rotate_key(seed, kid);
        world.idp.pinned_key()
    };
    let many: Vec<Value> = (0..9).map(|n| key(100 + n, &format!("many-{n}"))).collect();
    let padded = json!({"keys": [key(77, "test-idp-key-2")], "pad": "x".repeat(256 * 1024)});
    let twice = json!({"keys": [key(78, "test-idp-key-2"), key(77, "test-idp-key-2")]});
    for knobs in [
        Knobs {
            jwks_redirect: Some(world.idp.jwks_uri()),
            ..Knobs::default()
        },
        Knobs {
            jwks_document: Some(json!({"keys": []})),
            ..Knobs::default()
        },
        Knobs {
            jwks_document: Some(json!({"keys": many})),
            ..Knobs::default()
        },
        Knobs {
            jwks_document: Some(padded),
            ..Knobs::default()
        },
        Knobs {
            jwks_document: Some(twice),
            ..Knobs::default()
        },
    ] {
        world.idp.set_knobs(knobs.clone());
        advance(&world, 61);
        assert_eq!(sign_in(&world).await, FAILED, "{knobs:?}");
        assert_eq!(route(&world).await.key_ids(), ["test-idp-key-1"]);
    }
    assert_eq!(world.idp.jwks_requests(), 5);
    // A failed refresh is not repeated for every sign-in.
    assert_eq!(sign_in(&world).await, FAILED);
    assert_eq!(world.idp.jwks_requests(), 5);
}

#[tokio::test]
async fn a_withdrawn_route_is_not_refreshed() {
    let world = refreshed_world().await;
    let (status, _, response) = send(
        &world.app,
        command_request(
            &format!(
                "/api/v1/management/identity/applications/{APP}/provider-routes/{REFRESHED}/withdraw"
            ),
            json!({"created_at_unix_seconds": world.clock.load(Ordering::SeqCst)}),
            &world.manager,
            "route-refreshed-withdrawal-key",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    let status = world.state.refresh_due_provider_keys().await.unwrap();
    assert_eq!((status.failing, status.expired), (0, 0));
    assert_eq!(world.idp.jwks_requests(), 0);
}
