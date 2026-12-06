//! Operator console identity section against an in-test upstream serving the management
//! identity adjudication routes. The upstream issues one token per client id, so each identity
//! call proves it travelled under the adjudicator credential, never the management one.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use ratahq_consumer_client::Credential;
use ratahq_shell::{
    app::{ShellState, build_router},
    config::{AdjudicatorCredential, DemoRoutes, ShellConfig, ShellConfigBuilder},
};
use serde_json::{Value, json};

const TOKEN: &str = "operator-identity-secret-token-1234";
const ADJUDICATOR: &str = "client-local-adjudicator";
const PROPOSAL: &str = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";
const OP_ID: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const KEY: &str = "identity-console-key-0000001";

/// One identity request the upstream saw: method + path label, bearer, idempotency key, body.
type Call = (String, String, Option<String>, Value);

#[derive(Clone, Default)]
struct Upstream {
    calls: Arc<Mutex<Vec<Call>>>,
}

async fn token(body: Bytes) -> Response {
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let client = body["client_id"].as_str().unwrap_or("unknown").to_owned();
    let expires_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 600;
    Json(json!({
        "access_token": format!("token-{client}"),
        "token_type": "Bearer",
        "expires_at": expires_at,
        "scope": ["identity-adjudication"],
    }))
    .into_response()
}

fn record(upstream: &Upstream, label: String, headers: &HeaderMap, body: &Bytes) {
    let bearer = headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let key = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body = serde_json::from_slice(body).unwrap_or(Value::Null);
    upstream
        .calls
        .lock()
        .unwrap()
        .push((label, bearer, key, body));
}

fn problem(status: StatusCode, code: &str) -> Response {
    support::problem(status, code, "upstream refusal")
}

async fn person(
    State(upstream): State<Upstream>,
    Path(subject): Path<String>,
    headers: HeaderMap,
) -> Response {
    record(
        &upstream,
        format!("GET person {subject}"),
        &headers,
        &Bytes::new(),
    );
    Json(json!({
        "subject": subject, "disposition": "canonical", "control": "controlled",
        "resolution": "settled", "uncertainty": null, "open_case": null,
        "person_epoch": 2, "participation_epoch_status": "active"
    }))
    .into_response()
}

async fn person_write(
    State(upstream): State<Upstream>,
    Path((subject, action)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    record(
        &upstream,
        format!("POST person {subject} {action}"),
        &headers,
        &body,
    );
    let parsed: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    if parsed["case"] == "case-conflict" {
        return problem(StatusCode::CONFLICT, "identity-case-already-open");
    }
    if parsed["case"] == "case-malformed" {
        return problem(StatusCode::BAD_REQUEST, "malformed-request");
    }
    // `reason_class` naming a registered identity code makes the stub refuse with exactly that
    // code and its registered status, as the API would.
    if let Some(code) = parsed["reason_class"].as_str()
        && code.starts_with("identity-")
        && let Some(status) = ratahq_contract::problem::canonical_status(code)
    {
        return problem(StatusCode::from_u16(status).unwrap(), code);
    }
    if parsed["reason_class"] == "unknown-upstream-code" {
        return problem(StatusCode::IM_A_TEAPOT, "not-a-registered-code");
    }
    Json(json!({"result": {"operation_id": OP_ID, "subject": subject, "resolution": "contested"}}))
        .into_response()
}

async fn close(
    State(upstream): State<Upstream>,
    Path((subject, case)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    record(
        &upstream,
        format!("POST close {subject} {case}"),
        &headers,
        &body,
    );
    Json(json!({"result": {"operation_id": OP_ID, "resolution": "settled"}})).into_response()
}

async fn propose(
    State(upstream): State<Upstream>,
    Path(kind): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    record(&upstream, format!("POST propose {kind}"), &headers, &body);
    Json(json!({"result": {"operation_id": OP_ID, "proposal": {"proposal_id": PROPOSAL, "state": "pending"}}}))
        .into_response()
}

async fn proposal(
    State(upstream): State<Upstream>,
    Path((kind, id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    record(
        &upstream,
        format!("GET proposal {kind} {id}"),
        &headers,
        &Bytes::new(),
    );
    Json(json!({"proposal_id": id, "kind": kind, "state": "pending", "payload_digest": format!("sha256:{}", "a".repeat(64))}))
        .into_response()
}

async fn decide(
    State(upstream): State<Upstream>,
    Path((kind, id, decision)): Path<(String, String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    record(
        &upstream,
        format!("POST decide {kind} {id} {decision}"),
        &headers,
        &body,
    );
    let parsed: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    if parsed["expected_payload_digest"] == json!(format!("sha256:{}", "0".repeat(64))) {
        return problem(StatusCode::CONFLICT, "identity-proposal-digest-mismatch");
    }
    Json(json!({"result": {"operation_id": OP_ID, "proposal": {"proposal_id": id, "state": "approved"}}}))
        .into_response()
}

async fn spawn_upstream(upstream: Upstream) -> String {
    let identity = "/api/v1/management/identity";
    let app = Router::new()
        .route(
            "/readyz",
            get(|| async { Json(json!({"status": "ready"})) }),
        )
        .route("/api/v1/token", post(token))
        .route(&format!("{identity}/persons/{{subject}}"), get(person))
        .route(
            &format!("{identity}/persons/{{subject}}/resolution-cases/{{case}}/close"),
            post(close),
        )
        .route(
            &format!("{identity}/persons/{{subject}}/{{action}}"),
            post(person_write),
        )
        .route(&format!("{identity}/{{kind}}"), post(propose))
        .route(&format!("{identity}/{{kind}}/{{id}}"), get(proposal))
        .route(
            &format!("{identity}/{{kind}}/{{id}}/{{decision}}"),
            post(decide),
        )
        .with_state(upstream);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app.into_make_service())
            .await
            .unwrap();
    });
    format!("http://{addr}")
}

fn config(origin: &str) -> ShellConfigBuilder {
    ShellConfig::builder(
        origin,
        "https://ratahq.internal/api/v1/token",
        Credential::generate("client-management", "key-management").unwrap(),
    )
    .management(origin, TOKEN.as_bytes().to_vec())
    .http_timeout(Duration::from_secs(3))
    .demo_routes(DemoRoutes::Disabled)
}

async fn spawn_shell(origin: &str, adjudicator: Option<Credential>) -> (String, ShellState) {
    let mut config = config(origin);
    if let Some(adjudicator) = adjudicator {
        config = config.adjudicator(adjudicator);
    }
    let state = ShellState::new(config.build().unwrap()).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    let serve_state = state.clone();
    tokio::spawn(async move {
        axum::serve(
            listener,
            build_router(serve_state).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    (format!("http://{addr}"), state)
}

async fn identity_console() -> (String, Upstream) {
    let upstream = Upstream::default();
    let origin = spawn_upstream(upstream.clone()).await;
    let adjudicator = Credential::generate(ADJUDICATOR, "key-local-adjudicator").unwrap();
    let (shell, _) = spawn_shell(&origin, Some(adjudicator)).await;
    (shell, upstream)
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap()
}

async fn call(
    shell: &str,
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
    bearer: bool,
) -> (u16, Value) {
    let mut request = client().request(method, format!("{shell}{path}"));
    if bearer {
        request = request.header("authorization", format!("Bearer {TOKEN}"));
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

/// Every identity route with a well-formed body, for the gate and 404 checks.
fn every_route() -> Vec<(reqwest::Method, String, Option<Value>)> {
    let reason = json!({"reason_class": "review", "idempotency_key": KEY});
    vec![
        (reqwest::Method::GET, "/operator/identity".to_owned(), None),
        (
            reqwest::Method::GET,
            "/operator/identity/persons/subject-one".to_owned(),
            None,
        ),
        (
            reqwest::Method::POST,
            "/operator/identity/persons/subject-one/resolution-cases".to_owned(),
            Some(
                json!({"case": "case-7a", "decision": "contested", "reason_class": "review", "idempotency_key": KEY}),
            ),
        ),
        (
            reqwest::Method::POST,
            "/operator/identity/persons/subject-one/resolution-cases/case-7a/close".to_owned(),
            Some(reason.clone()),
        ),
        (
            reqwest::Method::POST,
            "/operator/identity/persons/subject-one/canonicalize".to_owned(),
            Some(reason.clone()),
        ),
        (
            reqwest::Method::POST,
            "/operator/identity/persons/subject-one/compromise".to_owned(),
            Some(reason.clone()),
        ),
        (
            reqwest::Method::POST,
            "/operator/identity/merge-proposals".to_owned(),
            Some(
                json!({"case": "case-7m1", "continuing": "subject-one", "duplicate": "subject-two", "rebind": [], "reason_class": "review", "idempotency_key": KEY}),
            ),
        ),
        (
            reqwest::Method::POST,
            "/operator/identity/split-proposals".to_owned(),
            Some(
                json!({"case": "case-7s1", "merge_case": "case-7m1", "assignments": {"mem-1": {"assignment": "ambiguous"}}, "reason_class": "review", "idempotency_key": KEY}),
            ),
        ),
        (
            reqwest::Method::GET,
            format!("/operator/identity/merge-proposals/{PROPOSAL}"),
            None,
        ),
        (
            reqwest::Method::GET,
            format!("/operator/identity/split-proposals/{PROPOSAL}"),
            None,
        ),
        (
            reqwest::Method::POST,
            format!("/operator/identity/merge-proposals/{PROPOSAL}/approve"),
            Some(reason.clone()),
        ),
        (
            reqwest::Method::POST,
            format!("/operator/identity/split-proposals/{PROPOSAL}/refuse"),
            Some(reason),
        ),
    ]
}

#[tokio::test]
async fn without_an_adjudicator_credential_every_identity_route_is_not_found() {
    let upstream = Upstream::default();
    let origin = spawn_upstream(upstream.clone()).await;
    let (shell, _) = spawn_shell(&origin, None).await;
    for (method, path, body) in every_route() {
        for bearer in [true, false] {
            let (status, problem) = call(&shell, method.clone(), &path, body.clone(), bearer).await;
            assert_eq!(status, 404, "{method} {path} {problem}");
            assert_eq!(problem["code"], "not-found");
        }
    }
    assert!(upstream.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn identity_routes_keep_the_operator_gates() {
    let (shell, upstream) = identity_console().await;
    // No bearer and no session: 401 on every route, and nothing reaches upstream.
    for (method, path, body) in every_route() {
        let (status, problem) = call(&shell, method.clone(), &path, body, false).await;
        assert_eq!(status, 401, "{method} {path} {problem}");
        assert_eq!(problem["code"], "invalid-token");
    }
    // A live session cookie without the CSRF token cannot write.
    let login = client()
        .post(format!("{shell}/operator/session"))
        .json(&json!({"token": TOKEN}))
        .send()
        .await
        .unwrap();
    assert_eq!(login.status(), 200);
    let cookie = login
        .headers()
        .get_all("set-cookie")
        .iter()
        .find_map(|value| {
            value
                .to_str()
                .ok()
                .and_then(|value| value.split(';').next())
                .filter(|pair| pair.starts_with("ratahq-operator-session="))
                .map(str::to_owned)
        })
        .unwrap();
    let csrf = login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let write = |csrf: Option<&str>| {
        let mut request = client()
            .post(format!(
                "{shell}/operator/identity/persons/subject-one/compromise"
            ))
            .header("cookie", &cookie)
            .json(&json!({"reason_class": "review", "idempotency_key": KEY}));
        if let Some(csrf) = csrf {
            request = request.header("x-csrf-token", csrf);
        }
        request
    };
    let refused = write(None).send().await.unwrap();
    assert_eq!(refused.status(), 403);
    assert_eq!(
        refused.json::<Value>().await.unwrap()["code"],
        "access-denied"
    );
    assert!(upstream.calls.lock().unwrap().is_empty());
    // The same write with the CSRF token goes through; a cookie read needs no CSRF.
    let accepted = write(Some(&csrf)).send().await.unwrap();
    assert_eq!(accepted.status(), 200);
    let read = client()
        .get(format!("{shell}/operator/identity/persons/subject-one"))
        .header("cookie", &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(read.status(), 200);
}

#[tokio::test]
async fn every_identity_route_forwards_under_the_adjudicator_credential() {
    let (shell, upstream) = identity_console().await;
    let (status, body) = call(
        &shell,
        reqwest::Method::GET,
        "/operator/identity",
        None,
        true,
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["adjudicator_client_id"], ADJUDICATOR);
    for (method, path, body) in every_route().into_iter().skip(1) {
        let (status, response) = call(&shell, method.clone(), &path, body, true).await;
        assert_eq!(status, 200, "{method} {path} {response}");
    }
    let calls = upstream.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), every_route().len() - 1);
    for (label, bearer, key, body) in &calls {
        // Every identity call carries the adjudicator's token, never the management one.
        assert_eq!(bearer, &format!("Bearer token-{ADJUDICATOR}"), "{label}");
        if label.starts_with("POST") {
            // The browser's key becomes the header; it never travels in the body.
            assert_eq!(key.as_deref(), Some(KEY), "{label}");
            assert!(body.get("idempotency_key").is_none(), "{label}");
            assert!(
                body["created_at_unix_seconds"].as_u64().unwrap() > 0,
                "{label}"
            );
            assert_eq!(body["reason_class"], "review", "{label}");
        }
    }
    assert!(
        calls
            .iter()
            .any(|(label, ..)| label == "POST close subject-one case-7a")
    );
    assert!(
        calls
            .iter()
            .any(|(label, ..)| label == &format!("POST decide merge-proposals {PROPOSAL} approve"))
    );
    // The console journal names the case or proposal, never the canonical subject.
    let (status, operations) = call(
        &shell,
        reqwest::Method::GET,
        "/operator/operations",
        None,
        true,
    )
    .await;
    assert_eq!(status, 200);
    let journal = operations.to_string();
    assert!(journal.contains("identity-person-compromise"), "{journal}");
    assert!(
        journal.contains("case-7m1") && journal.contains(PROPOSAL),
        "{journal}"
    );
    assert!(
        !journal.contains("subject-one") && !journal.contains("subject-two"),
        "{journal}"
    );
    let (_, activity) = call(
        &shell,
        reqwest::Method::GET,
        "/operator/activity?limit=500",
        None,
        true,
    )
    .await;
    assert!(!activity.to_string().contains("subject-one"), "{activity}");
}

#[tokio::test]
async fn identity_writes_validate_bodies_and_map_upstream_errors() {
    let (shell, upstream) = identity_console().await;
    let path = "/operator/identity/persons/subject-one/resolution-cases";
    let open = |case: &str, reason: &str, key: &str| json!({"case": case, "decision": "contested", "reason_class": reason, "idempotency_key": key});
    // Shell-side refusals never reach upstream.
    let (status, problem) = call(
        &shell,
        reqwest::Method::POST,
        path,
        Some(open("case-7a", "review", "short")),
        true,
    )
    .await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (422, Some("idempotency-key-invalid"))
    );
    let mut extra = open("case-7a", "review", KEY);
    extra["role"] = json!("identity-adjudicator");
    let (status, problem) = call(&shell, reqwest::Method::POST, path, Some(extra), true).await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (400, Some("malformed-request"))
    );
    let (status, problem) = call(
        &shell,
        reqwest::Method::POST,
        &format!("/operator/identity/merge-proposals/{PROPOSAL}/complete"),
        Some(json!({"reason_class": "review", "idempotency_key": KEY})),
        true,
    )
    .await;
    assert_eq!((status, problem["code"].as_str()), (404, Some("not-found")));
    let (status, problem) = call(
        &shell,
        reqwest::Method::GET,
        "/operator/identity/merge-proposals/not-hex",
        None,
        true,
    )
    .await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (400, Some("malformed-request"))
    );
    let (status, problem) = call(
        &shell,
        reqwest::Method::GET,
        "/operator/identity/persons/bad%20subject",
        None,
        true,
    )
    .await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (400, Some("malformed-request"))
    );
    assert!(upstream.calls.lock().unwrap().is_empty());

    // A registered upstream code passes through with its canonical status; an unregistered
    // one fails closed to 502.
    let (status, problem) = call(
        &shell,
        reqwest::Method::POST,
        path,
        Some(open("case-conflict", "review", KEY)),
        true,
    )
    .await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (409, Some("identity-case-already-open"))
    );
    let (status, problem) = call(
        &shell,
        reqwest::Method::POST,
        path,
        Some(open("case-7b", "unknown-upstream-code", KEY)),
        true,
    )
    .await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (503, Some("dependency-unavailable"))
    );
    // A decision forwards the optional digest; a mismatch is the registered 409.
    let (status, problem) = call(
        &shell,
        reqwest::Method::POST,
        &format!("/operator/identity/merge-proposals/{PROPOSAL}/approve"),
        Some(json!({"reason_class": "review", "idempotency_key": KEY, "expected_payload_digest": format!("sha256:{}", "0".repeat(64))})),
        true,
    )
    .await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (409, Some("identity-proposal-digest-mismatch"))
    );
    let calls = upstream.calls.lock().unwrap().clone();
    let last = calls.last().unwrap();
    assert_eq!(
        last.3["expected_payload_digest"],
        json!(format!("sha256:{}", "0".repeat(64)))
    );
    // Refusals are journaled as refused.
    let (_, operations) = call(
        &shell,
        reqwest::Method::GET,
        "/operator/operations",
        None,
        true,
    )
    .await;
    assert!(operations.to_string().contains("refused"), "{operations}");
}

#[tokio::test]
async fn the_adjudicator_credential_must_be_distinct_and_needs_the_operator_role() {
    let origin = "http://127.0.0.1:9";
    // Reusing the management credential is refused.
    let management = Credential::generate("client-management", "key-management").unwrap();
    let same = ShellConfig::builder(
        origin,
        "https://ratahq.internal/api/v1/token",
        management.clone(),
    )
    .management(origin, TOKEN.as_bytes().to_vec())
    .demo_routes(DemoRoutes::Disabled)
    .adjudicator(management)
    .build();
    assert!(same.is_err());
    // An adjudicator credential without the operator role is refused.
    let without = ShellConfig::builder(
        origin,
        "https://ratahq.internal/api/v1/token",
        Credential::generate("client-management", "key-management").unwrap(),
    )
    .adjudicator(Credential::generate(ADJUDICATOR, "key-local-adjudicator").unwrap())
    .build();
    assert!(without.is_err());
}

#[cfg(unix)]
#[test]
fn the_adjudicator_credential_file_must_be_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let directory = std::env::temp_dir().join(format!(
        "ratahq-shell-adjudicator-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("adjudicator-credential.json");
    Credential::generate(ADJUDICATOR, "key-local-adjudicator")
        .unwrap()
        .save_new(&path)
        .unwrap();
    assert!(AdjudicatorCredential::load(path.to_str().unwrap()).is_ok());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(AdjudicatorCredential::load(path.to_str().unwrap()).is_err());
    assert!(AdjudicatorCredential::load("").is_err());
    std::fs::remove_dir_all(directory).unwrap();
}

/// An operator-typed case id that embeds a named subject never reaches the journal or the
/// activity feed, whatever the upstream outcome; nor does a malformed-request refusal's case,
/// or a proposal path segment that is not a proposal id.
#[tokio::test]
async fn the_journal_never_records_a_case_id_that_embeds_a_named_subject() {
    let (shell, upstream) = identity_console().await;
    let open = |case: &str, key: &str| json!({"case": case, "decision": "contested", "reason_class": "review", "idempotency_key": key});
    // Accepted upstream (the stub does not check opacity) and still not journaled.
    let (status, _) = call(
        &shell,
        reqwest::Method::POST,
        "/operator/identity/persons/subject-one/resolution-cases",
        Some(open("case-SUBJECT-one-7", "identity-console-key-0000011")),
        true,
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &shell,
        reqwest::Method::POST,
        "/operator/identity/persons/subject-one/resolution-cases/x.subject-one/close",
        Some(json!({"reason_class": "review", "idempotency_key": "identity-console-key-0000012"})),
        true,
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &shell,
        reqwest::Method::POST,
        "/operator/identity/merge-proposals",
        Some(json!({"case": "merge-subject-two", "continuing": "subject-one", "duplicate": "subject-two", "rebind": [], "reason_class": "review", "idempotency_key": "identity-console-key-0000013"})),
        true,
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &shell,
        reqwest::Method::POST,
        "/operator/identity/split-proposals",
        Some(json!({"case": "split:subject-three", "merge_case": "case-7m1", "assignments": {"mem-1": {"assignment": "assign-to", "subject": "subject-three"}}, "reason_class": "review", "idempotency_key": "identity-console-key-0000014"})),
        true,
    )
    .await;
    assert_eq!(status, 200);
    // A malformed-request refusal journals only the placeholder, even for an opaque case.
    let (status, problem) = call(
        &shell,
        reqwest::Method::POST,
        "/operator/identity/persons/subject-one/resolution-cases",
        Some(open("case-malformed", "identity-console-key-0000015")),
        true,
    )
    .await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (400, Some("malformed-request"))
    );
    // A proposal path segment that is not a proposal id is refused locally and not journaled.
    let (status, problem) = call(
        &shell,
        reqwest::Method::POST,
        "/operator/identity/merge-proposals/subject-one/approve",
        Some(json!({"reason_class": "review", "idempotency_key": "identity-console-key-0000016"})),
        true,
    )
    .await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (400, Some("malformed-request"))
    );
    // An opaque case is still journaled as itself.
    let (status, _) = call(
        &shell,
        reqwest::Method::POST,
        "/operator/identity/persons/subject-one/resolution-cases",
        Some(open("case-7f3a", "identity-console-key-0000017")),
        true,
    )
    .await;
    assert_eq!(status, 200);

    let (_, operations) = call(
        &shell,
        reqwest::Method::GET,
        "/operator/operations",
        None,
        true,
    )
    .await;
    let (_, activity) = call(
        &shell,
        reqwest::Method::GET,
        "/operator/activity?limit=500",
        None,
        true,
    )
    .await;
    for text in [operations.to_string(), activity.to_string()] {
        for leaked in [
            "subject-one",
            "SUBJECT-one",
            "subject-two",
            "subject-three",
            "case-malformed",
        ] {
            assert!(!text.contains(leaked), "{leaked} leaked: {text}");
        }
    }
    let journal = operations.to_string();
    assert!(journal.contains("identity-case"), "{journal}");
    assert!(journal.contains("identity-proposal"), "{journal}");
    assert!(journal.contains("case-7f3a"), "{journal}");
    // Every case-carrying request still reached upstream unchanged (only the journal hides it).
    assert!(
        upstream
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|(_, _, _, body)| body["case"] == "case-SUBJECT-one-7")
    );
}

/// The console offers no Check action for identity journal entries: the shell's operation
/// lookup reads with the management credential, which never sees adjudicator receipts. The
/// whole console script runs (with the shared modules it loads) against a stub DOM, renders a
/// journal, and the rendered rows are inspected.
#[test]
fn the_console_offers_no_operation_check_for_identity_entries() {
    let script = r#"
import { readFileSync } from "node:fs";
import { join } from "node:path";
import vm from "node:vm";

const staticDir = process.argv[1];
class FakeNode {
  constructor(tag) {
    Object.assign(this, {
      tag, children: [], attributes: {}, dataset: {}, style: {}, files: [],
      hidden: false, disabled: false, checked: false, value: "", textContent: "", className: "",
      classList: { add() {}, remove() {}, toggle() {}, contains() { return false; } },
    });
  }
  addEventListener() {}
  removeEventListener() {}
  appendChild(child) { this.children.push(child); return child; }
  append(...children) { this.children.push(...children); }
  prepend(...children) { this.children.unshift(...children); }
  replaceChildren(...children) { this.children = children; }
  setAttribute(name, value) { this.attributes[name] = String(value); }
  getAttribute(name) { return this.attributes[name] ?? null; }
  removeAttribute(name) { delete this.attributes[name]; }
  querySelector() { return null; }
  querySelectorAll() { return []; }
  closest() { return null; }
}
// Any element method the console calls that the stub does not model is a harmless no-op.
const element = (tag) => new Proxy(new FakeNode(tag), {
  get(target, name) {
    if (name in target || typeof name === "symbol") return target[name];
    return () => {};
  },
});
const elements = new Map();
const documentStub = {
  hidden: false,
  body: element("body"),
  getElementById(id) {
    if (!elements.has(id)) elements.set(id, element("div"));
    return elements.get(id);
  },
  createElement: element,
  querySelectorAll() { return []; },
  addEventListener() {},
};
const notFound = JSON.stringify({ type: "about:blank", title: "Not Found", status: 404, code: "not-found", detail: "absent", request_id: "rqh-1" });
const sandbox = {
  console,
  document: documentStub,
  Node: FakeNode,
  crypto: { getRandomValues(array) { return array.fill(7); } },
  setInterval() { return 0; },
  clearInterval() {},
  setTimeout() { return 0; },
  clearTimeout() {},
  fetch: async () => ({
    ok: false,
    status: 404,
    headers: { get: (name) => (name === "content-type" ? "application/problem+json" : null) },
    text: async () => notFound,
  }),
};
sandbox.window = sandbox;
vm.createContext(sandbox);
for (const file of ["crypto.js", "ui.js", "operator.js"]) {
  vm.runInContext(readFileSync(join(staticDir, file), "utf8"), sandbox, { filename: file });
}
await new Promise((resolve) => setImmediate(resolve));

const operations = [
  { action: "identity-case-open", operation_id: "a".repeat(64) },
  { action: "identity-merge-approve", operation_id: "b".repeat(64) },
  { action: "client-lifecycle", operation_id: "c".repeat(64) },
  { action: "onboard", operation_id: "d".repeat(64) },
  { operation_id: "e".repeat(64) },
  { action: "onboard" },
].map((op, index) => ({ submitted_at_unix_ms: 1790000000000 + index, outcome: "accepted", ...op }));
sandbox.renderedOperations = operations;
vm.runInContext("state.operations = { operations: renderedOperations, capacity: 100 }; renderOperations();", sandbox);

const find = (node, tag) => (node.tag === tag ? [node] : node.children.flatMap((child) => find(child, tag)));
const body = documentStub.getElementById("operations-body");
const rows = find(body, "tbody").flatMap((tbody) => tbody.children);
const checks = rows.map((row) => find(row, "button").some((button) => button.textContent === "Check"));
console.log(JSON.stringify({ rows: rows.length, checks }));
"#;
    let output = std::process::Command::new("node")
        .arg("--input-type=module")
        .arg("-e")
        .arg(script)
        .arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("static"))
        .output()
        .expect("node must be on PATH (the gates already require it)");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rendered: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        rendered,
        json!({"rows": 6, "checks": [false, false, true, true, true, false]}),
        "identity entries and entries without an operation id offer no Check"
    );
}

/// Every registered `identity-*` problem code the API can return reaches the browser with its
/// registered status and a complete problem body, never an empty or substituted response.
#[tokio::test]
async fn every_identity_problem_code_passes_through_with_its_registered_status() {
    let (shell, _) = identity_console().await;
    let codes: Vec<(&str, u16)> = ratahq_contract::problem::CONSUMER_PROBLEM_CODES
        .iter()
        .copied()
        .filter(|(code, _)| code.starts_with("identity-"))
        .collect();
    assert!(
        codes
            .iter()
            .any(|(code, _)| *code == "identity-proposal-self-approval")
    );
    assert!(codes.len() >= 11, "{codes:?}");
    for (index, (code, status)) in codes.iter().enumerate() {
        let response = client()
            .post(format!(
                "{shell}/operator/identity/persons/subject-one/compromise"
            ))
            .header("authorization", format!("Bearer {TOKEN}"))
            .json(&json!({"reason_class": code, "idempotency_key": format!("identity-pass-through-{index:06}")}))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), *status, "{code}");
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json",
            "{code}"
        );
        let body: Value = response.json().await.unwrap();
        assert_eq!(body["code"], *code, "{code}");
        assert_eq!(body["status"], *status, "{code}");
        assert!(
            !body["detail"].as_str().unwrap_or_default().is_empty(),
            "{code}"
        );
        assert!(body["request_id"].as_str().is_some(), "{code}");
    }
}
