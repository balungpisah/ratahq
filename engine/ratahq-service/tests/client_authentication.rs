use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signer, SigningKey};
use pretty_assertions::assert_eq;
use ratahq_service::client_auth::{
    CLIENT_ASSERTION_TYPE, ClientAssertionRequest, ClientAuthAuthority, ClientAuthError,
    CurrentAuthority, RegisteredWorkloadClient, TokenEntropy, WorkloadGrant,
};
use std::sync::{Arc, Barrier, Mutex};

mod common;
#[path = "common/managed_service_fixture.rs"]
mod managed;

const NOW: u64 = 1_800_000_000;

fn signing_key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn registration() -> RegisteredWorkloadClient {
    RegisteredWorkloadClient {
        client_id: "client-production".to_owned(),
        token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
        key_id: "workload-key-7".to_owned(),
        verifying_key: signing_key().verifying_key().to_bytes(),
        enabled: true,
        client_epoch: 11,
        key_epoch: 7,
        workload_id: "workload-ingest".to_owned(),
        application_id: "application-alpha".to_owned(),
        tenant_id: "tenant-alpha".to_owned(),
        environment: "production".to_owned(),
        credential_reference: "credential-production".to_owned(),
    }
}

fn assertion(header: &str, claims: &str, key: &SigningKey) -> String {
    let encoded_header = encode_base64url(header.as_bytes());
    let encoded_claims = encode_base64url(claims.as_bytes());
    let signing_input = format!("{encoded_header}.{encoded_claims}");
    let signature = key.sign(signing_input.as_bytes());
    format!(
        "{signing_input}.{}",
        encode_base64url(&signature.to_bytes())
    )
}

fn valid_assertion(jti: &str) -> String {
    assertion(
        r#"{"alg":"EdDSA","kid":"workload-key-7","typ":"JWT"}"#,
        &format!(
            r#"{{"iss":"client-production","sub":"client-production","aud":"https://api.ratahq.test/v1/token","iat":{NOW},"exp":{},"jti":"{jti}"}}"#,
            NOW + 120
        ),
        &signing_key(),
    )
}

fn request<'a>(jwt: &'a str) -> ClientAssertionRequest<'a> {
    ClientAssertionRequest {
        client_id: "client-production",
        client_assertion_type: CLIENT_ASSERTION_TYPE,
        client_assertion: jwt,
    }
}

fn grant() -> WorkloadGrant {
    WorkloadGrant {
        client_id: "client-production".to_owned(),
        workload_id: "workload-ingest".to_owned(),
        application_id: "application-alpha".to_owned(),
        tenant_id: "tenant-alpha".to_owned(),
        environment: "production".to_owned(),
        audience: "ratahq-consumer-api".to_owned(),
        purpose: "submit-evidence".to_owned(),
        scopes: vec!["evidence-submit".to_owned()],
        mandate_epoch: 3,
        grant_epoch: 5,
        policy_root_epoch: 13,
        expires_at: NOW + 900,
    }
}

fn current(registration: &RegisteredWorkloadClient) -> CurrentAuthority<'_> {
    CurrentAuthority {
        registration,
        mandate_epoch: 3,
        grant_epoch: 5,
        policy_root_epoch: 13,
        grant_enabled: true,
    }
}

#[test]
fn strict_private_key_jwt_profile_is_fail_closed() {
    let registered = registration();
    let valid = valid_assertion("strict-valid");
    assert!(
        ClientAuthAuthority::new()
            .authenticate(request(&valid), &registered, NOW)
            .is_ok()
    );

    let cases = [
        (
            "unknown-header",
            r#"{"alg":"EdDSA","kid":"workload-key-7","typ":"JWT","x":1}"#,
            r#"{"iss":"client-production","sub":"client-production","aud":"https://api.ratahq.test/v1/token","iat":1800000000,"exp":1800000120,"jti":"a"}"#,
            ClientAuthError::InvalidHeader,
        ),
        (
            "duplicate-header",
            r#"{"alg":"EdDSA","alg":"EdDSA","kid":"workload-key-7","typ":"JWT"}"#,
            r#"{"iss":"client-production","sub":"client-production","aud":"https://api.ratahq.test/v1/token","iat":1800000000,"exp":1800000120,"jti":"b"}"#,
            ClientAuthError::InvalidHeader,
        ),
        (
            "algorithm-confusion",
            r#"{"alg":"none","kid":"workload-key-7","typ":"JWT"}"#,
            r#"{"iss":"client-production","sub":"client-production","aud":"https://api.ratahq.test/v1/token","iat":1800000000,"exp":1800000120,"jti":"c"}"#,
            ClientAuthError::AlgorithmMismatch,
        ),
        (
            "input-selected-key",
            r#"{"alg":"EdDSA","kid":"attacker-key","typ":"JWT"}"#,
            r#"{"iss":"client-production","sub":"client-production","aud":"https://api.ratahq.test/v1/token","iat":1800000000,"exp":1800000120,"jti":"d"}"#,
            ClientAuthError::KeyMismatch,
        ),
        (
            "duplicate-claim",
            r#"{"alg":"EdDSA","kid":"workload-key-7","typ":"JWT"}"#,
            r#"{"iss":"client-production","iss":"client-production","sub":"client-production","aud":"https://api.ratahq.test/v1/token","iat":1800000000,"exp":1800000120,"jti":"e"}"#,
            ClientAuthError::InvalidClaims,
        ),
        (
            "array-audience",
            r#"{"alg":"EdDSA","kid":"workload-key-7","typ":"JWT"}"#,
            r#"{"iss":"client-production","sub":"client-production","aud":["https://api.ratahq.test/v1/token"],"iat":1800000000,"exp":1800000120,"jti":"f"}"#,
            ClientAuthError::InvalidClaims,
        ),
        (
            "missing-jti",
            r#"{"alg":"EdDSA","kid":"workload-key-7","typ":"JWT"}"#,
            r#"{"iss":"client-production","sub":"client-production","aud":"https://api.ratahq.test/v1/token","iat":1800000000,"exp":1800000120}"#,
            ClientAuthError::InvalidClaims,
        ),
        (
            "excessive-lifetime",
            r#"{"alg":"EdDSA","kid":"workload-key-7","typ":"JWT"}"#,
            r#"{"iss":"client-production","sub":"client-production","aud":"https://api.ratahq.test/v1/token","iat":1800000000,"exp":1800000301,"jti":"g"}"#,
            ClientAuthError::InvalidAssertionTime,
        ),
        (
            "future-iat-beyond-leeway",
            r#"{"alg":"EdDSA","kid":"workload-key-7","typ":"JWT"}"#,
            r#"{"iss":"client-production","sub":"client-production","aud":"https://api.ratahq.test/v1/token","iat":1800000031,"exp":1800000151,"jti":"i"}"#,
            ClientAuthError::InvalidAssertionTime,
        ),
    ];

    for (name, header, claims, expected) in cases {
        let jwt = assertion(header, claims, &signing_key());
        assert_eq!(
            ClientAuthAuthority::new().authenticate(request(&jwt), &registered, NOW),
            Err(expected),
            "fixture {name}"
        );
    }

    // An `iat` inside the 30-second future leeway absorbs a client clock running ahead of
    // the service clock; `exp` remains strict.
    let skewed = assertion(
        r#"{"alg":"EdDSA","kid":"workload-key-7","typ":"JWT"}"#,
        r#"{"iss":"client-production","sub":"client-production","aud":"https://api.ratahq.test/v1/token","iat":1800000030,"exp":1800000150,"jti":"skewed"}"#,
        &signing_key(),
    );
    assert!(
        ClientAuthAuthority::new()
            .authenticate(request(&skewed), &registered, NOW)
            .is_ok()
    );

    let wrong_audience = assertion(
        r#"{"alg":"EdDSA","kid":"workload-key-7","typ":"JWT"}"#,
        r#"{"iss":"client-production","sub":"client-production","aud":"https://evil.test/token","iat":1800000000,"exp":1800000120,"jti":"h"}"#,
        &signing_key(),
    );
    assert_eq!(
        ClientAuthAuthority::new().authenticate(request(&wrong_audience), &registered, NOW),
        Err(ClientAuthError::AudienceMismatch)
    );

    // A decoder that ignores unused low bits would accept each as an alias of another byte
    // sequence. This profile requires the single canonical unpadded base64url spelling.
    for noncanonical in ["e9.e30.AA", "e31.e30.AA"] {
        assert_eq!(
            ClientAuthAuthority::new().authenticate(request(noncanonical), &registered, NOW),
            Err(ClientAuthError::InvalidBase64)
        );
    }
}

#[tokio::test]
#[allow(clippy::unwrap_used)]
async fn assertion_replay_and_stale_authority_refuse_across_restart() {
    // Across a real restart (`PersistedService::start` over the same store): an assertion
    // exchanged before the restart is refused as a replay after it, and the refusal changes
    // nothing; a fresh assertion still exchanges.
    let store = ratahq_store::InMemoryStore::new();
    let mut before = managed::managed(store.clone()).await;
    let token = managed::try_exchange(&mut before, "one-use-across-restart", managed::NOW, 7)
        .await
        .unwrap();
    assert!(token.starts_with("rt1_"));
    let revision = before.revision();
    drop(before);
    let mut restarted = ratahq_service::PersistedService::start(managed::config(), store.clone())
        .await
        .unwrap();
    assert_eq!(restarted.revision(), revision);
    let fingerprint = restarted.state_fingerprint_for_test().unwrap();
    assert!(matches!(
        managed::try_exchange(&mut restarted, "one-use-across-restart", managed::NOW, 8).await,
        Err(ratahq_service::ServiceError::ClientAuth(
            ClientAuthError::AssertionReplay
        ))
    ));
    assert_eq!(restarted.state_fingerprint_for_test().unwrap(), fingerprint);
    assert_eq!(restarted.revision(), revision);
    assert!(!restarted.is_poisoned());
    // Stale authority across the restart: the restored token still authorizes, and the
    // restored replay window still refuses after a second restart.
    assert!(
        restarted
            .service()
            .authorize(&token, "management-onboard", managed::NOW)
            .is_ok()
    );
    managed::try_exchange(&mut restarted, "fresh-after-restart", managed::NOW, 9)
        .await
        .unwrap();
    drop(restarted);
    let mut again = ratahq_service::PersistedService::start(managed::config(), store)
        .await
        .unwrap();
    assert!(matches!(
        managed::try_exchange(&mut again, "fresh-after-restart", managed::NOW, 10).await,
        Err(ratahq_service::ServiceError::ClientAuth(
            ClientAuthError::AssertionReplay
        ))
    ));

    // The component rules the restart relies on.
    let registered = registration();
    let jwt = valid_assertion("one-use-across-restart");
    let mut authority = ClientAuthAuthority::new();
    let authenticated = authority
        .authenticate(request(&jwt), &registered, NOW)
        .unwrap_or_else(|error| panic!("valid fixture must authenticate: {error:?}"));
    assert_eq!(authenticated.client_id(), "client-production");
    assert_eq!(authenticated.assertion_jti(), "one-use-across-restart");
    assert_eq!(
        authority.authenticate(request(&jwt), &registered, NOW),
        Err(ClientAuthError::AssertionReplay)
    );

    // The component codec is not the restart path; an unconfigured standalone authentication
    // cache it produces is not a restorable service authority either.
    let serialized = serde_json::to_vec(&authority.snapshot())
        .unwrap_or_else(|error| panic!("state must serialize: {error}"));
    let restored_state = serde_json::from_slice(&serialized)
        .unwrap_or_else(|error| panic!("state must deserialize: {error}"));
    assert_eq!(
        ClientAuthAuthority::restore_with_chain_head(restored_state, None),
        Err(ClientAuthError::InvalidOperation),
        "an unconfigured standalone authentication cache is not a restorable service authority"
    );

    let mut rotated = registered.clone();
    rotated.key_epoch += 1;
    rotated.key_id = "workload-key-8".to_owned();
    assert_eq!(
        authority.issue_token(
            &authenticated,
            &grant(),
            current(&rotated),
            TokenEntropy::from_csprng([8; 32])
                .unwrap_or_else(|error| panic!("entropy must be accepted: {error:?}")),
            NOW,
        ),
        Err(ClientAuthError::StaleAuthentication)
    );

    let mut revoked = registered.clone();
    revoked.enabled = false;
    let revoked_jwt = valid_assertion("revoked-client");
    assert_eq!(
        authority.authenticate(request(&revoked_jwt), &revoked, NOW),
        Err(ClientAuthError::ClientDisabled)
    );

    let concurrent = Arc::new(Mutex::new(ClientAuthAuthority::new()));
    let barrier = Arc::new(Barrier::new(3));
    let concurrent_jwt = valid_assertion("concurrent-one-use");
    let mut handles = Vec::new();
    for _ in 0..2 {
        let shared = Arc::clone(&concurrent);
        let start = Arc::clone(&barrier);
        let jwt = concurrent_jwt.clone();
        let registered = registered.clone();
        handles.push(std::thread::spawn(move || {
            start.wait();
            shared
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .authenticate(request(&jwt), &registered, NOW)
        }));
    }
    barrier.wait();
    let results: Vec<_> = handles
        .into_iter()
        .map(|handle| {
            handle
                .join()
                .unwrap_or_else(|_| panic!("replay worker must not panic"))
        })
        .collect();
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|result| **result == Err(ClientAuthError::AssertionReplay))
            .count(),
        1
    );
}

#[test]
fn opaque_workload_tokens_are_bounded_and_separately_authorized() {
    let registered = registration();
    let jwt = valid_assertion("token-issue");
    let mut authority = ClientAuthAuthority::new();
    let authenticated = authority
        .authenticate(request(&jwt), &registered, NOW)
        .unwrap_or_else(|error| panic!("valid fixture must authenticate: {error:?}"));
    let token = authority
        .issue_token(
            &authenticated,
            &grant(),
            current(&registered),
            TokenEntropy::from_csprng([9; 32])
                .unwrap_or_else(|error| panic!("entropy must be accepted: {error:?}")),
            NOW,
        )
        .unwrap_or_else(|error| panic!("valid grant must issue: {error:?}"));

    assert!(token.access_token.starts_with("rt1_"));
    assert_eq!(token.access_token.len(), 68);
    assert_eq!(token.expires_at, NOW + 600);
    let persisted = serde_json::to_string(&authority.snapshot())
        .unwrap_or_else(|error| panic!("state must serialize: {error}"));
    assert!(!persisted.contains(&token.access_token));
    assert!(!persisted.contains(&"09".repeat(32)));

    let authorized = authority
        .authorize_operation(
            &token.access_token,
            "ratahq-consumer-api",
            "submit-evidence",
            "evidence-submit",
            current(&registered),
            NOW + 1,
        )
        .unwrap_or_else(|error| panic!("valid token must authorize: {error:?}"));
    assert_eq!(authorized.workload_id, "workload-ingest");
    assert_eq!(authorized.tenant_id, "tenant-alpha");

    let stale_epochs = CurrentAuthority {
        registration: &registered,
        mandate_epoch: 4,
        grant_epoch: 5,
        policy_root_epoch: 13,
        grant_enabled: true,
    };
    assert_eq!(
        authority.authorize_operation(
            &token.access_token,
            "ratahq-consumer-api",
            "submit-evidence",
            "evidence-submit",
            stale_epochs,
            NOW + 1,
        ),
        Err(ClientAuthError::StaleAuthority)
    );

    assert_eq!(
        authority.authorize_operation(
            &token.access_token,
            "ratahq-consumer-api",
            "submit-evidence",
            "admin-all",
            current(&registered),
            NOW + 1,
        ),
        Err(ClientAuthError::InsufficientScope)
    );

    let restored_state = serde_json::from_str(&persisted)
        .unwrap_or_else(|error| panic!("state must deserialize: {error}"));
    assert_eq!(
        ClientAuthAuthority::restore_with_chain_head(restored_state, None),
        Err(ClientAuthError::InvalidOperation),
        "only a fully installed service authority is restartable"
    );
    // A token is invalidated only through the epochs it recorded: a rotated key (or a disabled
    // client) advances them, and no per-token revocation exists.
    let rotated = RegisteredWorkloadClient {
        key_epoch: registered.key_epoch + 1,
        ..registered.clone()
    };
    assert_eq!(
        authority.authorize_operation(
            &token.access_token,
            "ratahq-consumer-api",
            "submit-evidence",
            "evidence-submit",
            current(&rotated),
            NOW + 1,
        ),
        Err(ClientAuthError::StaleAuthority)
    );
    // Its lifetime is bounded: refused from its expiry on, whether or not it is still retained.
    assert_eq!(
        authority.authorize_operation(
            &token.access_token,
            "ratahq-consumer-api",
            "submit-evidence",
            "evidence-submit",
            current(&registered),
            token.expires_at,
        ),
        Err(ClientAuthError::TokenExpired)
    );

    // And its client's retained assertions are bounded: at the default per-client bound the
    // next authentication refuses, whatever other clients hold.
    let mut authority = ClientAuthAuthority::new();
    for index in 0..ratahq_service::client_auth::DEFAULT_MAX_LIVE_ASSERTIONS_PER_CLIENT {
        let jwt = valid_assertion(&format!("bounded-{index}"));
        authority
            .authenticate(request(&jwt), &registered, NOW)
            .unwrap_or_else(|error| panic!("authentication {index} must pass: {error:?}"));
    }
    let jwt = valid_assertion("bounded-over");
    assert_eq!(
        authority.authenticate(request(&jwt), &registered, NOW),
        Err(ClientAuthError::ReplayCapacity)
    );
}

#[test]
fn authentication_is_never_operation_authorization() {
    let registered = registration();
    let jwt = valid_assertion("authn-not-authz");
    let mut authority = ClientAuthAuthority::new();
    let authenticated = authority
        .authenticate(request(&jwt), &registered, NOW)
        .unwrap_or_else(|error| panic!("valid fixture must authenticate: {error:?}"));

    assert_eq!(
        authority.authorize_operation(
            &jwt,
            "ratahq-consumer-api",
            "submit-evidence",
            "evidence-submit",
            current(&registered),
            NOW,
        ),
        Err(ClientAuthError::InvalidToken)
    );
    assert_eq!(
        authority.authorize_operation(
            "operator-token",
            "ratahq-consumer-api",
            "submit-evidence",
            "evidence-submit",
            current(&registered),
            NOW,
        ),
        Err(ClientAuthError::InvalidToken)
    );
    assert_eq!(
        authority.authorize_operation(
            "registry://credential-reference",
            "ratahq-consumer-api",
            "submit-evidence",
            "evidence-submit",
            current(&registered),
            NOW,
        ),
        Err(ClientAuthError::InvalidToken)
    );
    assert_eq!(
        authority.authorize_operation(
            "raw-private-key-material",
            "ratahq-consumer-api",
            "submit-evidence",
            "evidence-submit",
            current(&registered),
            NOW,
        ),
        Err(ClientAuthError::InvalidToken)
    );

    let mut foreign_grant = grant();
    foreign_grant.tenant_id = "caller-selected-tenant".to_owned();
    assert_eq!(
        authority.issue_token(
            &authenticated,
            &foreign_grant,
            current(&registered),
            TokenEntropy::from_csprng([10; 32])
                .unwrap_or_else(|error| panic!("entropy must be accepted: {error:?}")),
            NOW,
        ),
        Err(ClientAuthError::InvalidGrant)
    );
}

fn encode_base64url(input: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(input)
}

#[test]
fn remediation_sec_risk_03_client_engine_jwt_segments_authenticate() {
    let registered = registration();
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"EdDSA","kid":"workload-key-7","typ":"JWT"}"#);
    let claims = URL_SAFE_NO_PAD.encode(
        format!(
            r#"{{"iss":"client-production","sub":"client-production","aud":"https://api.ratahq.test/v1/token","iat":{NOW},"exp":{},"jti":"client-engine"}}"#,
            NOW + 120
        )
        .as_bytes(),
    );
    let signing_input = format!("{header}.{claims}");
    let signature = signing_key().sign(signing_input.as_bytes());
    let jwt = format!(
        "{signing_input}.{}",
        URL_SAFE_NO_PAD.encode(signature.to_bytes())
    );
    assert!(
        ClientAuthAuthority::new()
            .authenticate(request(&jwt), &registered, NOW)
            .is_ok()
    );
}
