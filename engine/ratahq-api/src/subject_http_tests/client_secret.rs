//! Sign-in through a provider that demands a client secret.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ratahq_service::ProviderClientSecret;

use super::*;

const CONFIDENTIAL: &str = "confidential";
/// Carries characters that must be form-encoded before they enter the header.
const SECRET: &str = "s3cret+with/odd:chars%";

/// A world whose provider demands [`SECRET`] and whose custody holds `held` for the route,
/// except that the coordinate numbered `changed` names something else. The person is already
/// bound: the invitation was redeemed before the demand began.
async fn confidential_world(held: Option<&str>, changed: Option<usize>) -> World {
    let world = world_with_custody(InMemoryStore::new(), None, |idp, custody| {
        let mut coordinates = [APP, CONFIDENTIAL, CLIENT, &idp.token_endpoint()].map(str::to_owned);
        if let Some(changed) = changed {
            coordinates[changed].push_str("-other");
        }
        custody.provider_client_secrets = held
            .map(|secret| {
                let [application, route, client, endpoint] = coordinates;
                ProviderClientSecret::new(application, route, client, endpoint, secret.to_owned())
                    .unwrap()
            })
            .into_iter()
            .collect();
    })
    .await;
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
                "route": CONFIDENTIAL,
                "issuer": world.idp.issuer(),
                "client_id": CLIENT,
                "redirect_uri": CALLBACK,
                "authorization_endpoint": world.idp.authorization_endpoint(),
                "token_endpoint": world.idp.token_endpoint(),
                "token_endpoint_auth_method": "client_secret_basic",
                "namespace_scope_kind": "application",
                "namespace_version": "v1",
                "keys": [world.idp.pinned_key()],
            }),
            &world.manager,
            "route-confidential-registration-key",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert_eq!(
        response["result"]["route"]["token_endpoint_auth_method"],
        "client_secret_basic"
    );
    assert!(!response.to_string().contains(SECRET));
    world.idp.require_client_secret(Some(SECRET));
    world
}

#[tokio::test]
async fn sign_in_works_with_a_provider_that_demands_a_client_secret() {
    let world = confidential_world(Some(SECRET), None).await;
    assert_eq!(
        login_through(&world, APP, CONFIDENTIAL).await.0,
        "/me?signin=ok"
    );
    // A route of a public client sends no secret, and this provider now refuses it.
    assert_eq!(login(&world, APP).await.0, FAILED);
    // Nothing recorded carries the secret.
    let service = world.service.lock().await;
    let identity = serde_json::to_string(service.service().identity()).unwrap();
    assert!(identity.contains("client_secret_basic"));
    assert!(!identity.contains("s3cret"));
}

#[tokio::test]
async fn a_wrong_client_secret_is_the_ordinary_failed_sign_in() {
    let world = confidential_world(Some("another-secret"), None).await;
    assert_eq!(
        login_through(&world, APP, CONFIDENTIAL).await,
        (FAILED.to_owned(), None)
    );
}

/// The refusal is logged for the operator: it names the route and never the secret. The log
/// goes to standard error, so the sign-in above runs in a process of its own.
#[test]
fn a_refused_client_secret_is_logged_without_the_secret() {
    let (_, module) = module_path!().split_once("::").unwrap();
    let test = format!("{module}::a_wrong_client_secret_is_the_ordinary_failed_sign_in");
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test.as_str(), "--nocapture"])
        .output()
        .unwrap();
    let log = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{log}");
    let refusals: Vec<Value> = log
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .filter(|line: &Value| line["event"] == "provider-client-secret-refused")
        .collect();
    assert_eq!(refusals.len(), 1, "{log}");
    assert_eq!(refusals[0]["application"], APP);
    assert_eq!(refusals[0]["route"], CONFIDENTIAL);
    let header = STANDARD.encode(format!("{CLIENT}:another-secret"));
    for secret in ["another-secret", header.as_str()] {
        assert!(!log.contains(secret), "{log}");
    }
}

/// A secret is held for one exact application, route, client and endpoint. Without a match nobody is sent to the
/// provider, and the refusal looks like every other one.
#[tokio::test]
async fn a_route_without_its_client_secret_starts_no_sign_in() {
    for changed in [None, Some(0), Some(1), Some(2), Some(3)] {
        let world = confidential_world(changed.map(|_| SECRET), changed).await;
        let body = |route: &str| json!({"application": APP, "route": route});
        let start = |body| start_as(&world, "/api/v1/subject/login", body, None, None);
        let (status, _, refused) = start(body(CONFIDENTIAL)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (_, _, unknown) = start(body("no-such-route")).await;
        assert_eq!(
            (&refused["code"], &refused["detail"]),
            (&unknown["code"], &unknown["detail"])
        );
    }
}
