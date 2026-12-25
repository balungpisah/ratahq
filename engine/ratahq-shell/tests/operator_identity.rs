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

async fn complete_recovery(
    State(upstream): State<Upstream>,
    Path(subject): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    record(
        &upstream,
        format!("POST recovery {subject}"),
        &headers,
        &body,
    );
    let parsed: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    // `reason_class` naming a registered code makes the stub refuse with exactly that code and
    // its registered status, as the API would.
    if let Some(code) = parsed["reason_class"].as_str()
        && let Some(status) = ratahq_contract::problem::canonical_status(code)
    {
        return problem(StatusCode::from_u16(status).unwrap(), code);
    }
    if parsed["reason_class"] == "unknown-upstream-code" {
        return problem(StatusCode::IM_A_TEAPOT, "not-a-registered-code");
    }
    Json(json!({"result": {"operation_id": OP_ID, "subject": subject}})).into_response()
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

async fn return_candidate(
    State(upstream): State<Upstream>,
    Path(subject): Path<String>,
    headers: HeaderMap,
) -> Response {
    record(
        &upstream,
        format!("GET return of {subject}"),
        &headers,
        &Bytes::new(),
    );
    Json(json!({"ground": "compromised", "returnable": []})).into_response()
}

async fn propose_return(
    State(upstream): State<Upstream>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    record(&upstream, "POST propose return".to_owned(), &headers, &body);
    Json(json!({"result": {"operation_id": OP_ID, "proposal": {"proposal_id": PROPOSAL, "state": "pending"}}}))
        .into_response()
}

async fn return_step(
    State(upstream): State<Upstream>,
    Path((id, step)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    record(
        &upstream,
        format!("POST return {id} {step}"),
        &headers,
        &body,
    );
    let mut answer = json!({"result": {"operation_id": OP_ID, "return_id": id}});
    if step == "notice" {
        answer["objection_code"] = json!("ob1_shown-once");
    }
    Json(answer).into_response()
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
            &format!("{identity}/persons/{{subject}}/recovery/complete"),
            post(complete_recovery),
        )
        .route(
            &format!("{identity}/persons/{{subject}}/return"),
            get(return_candidate),
        )
        .route(
            &format!("{identity}/return-proposals"),
            post(propose_return),
        )
        .route(
            &format!("{identity}/returns/{{id}}/{{*step}}"),
            post(return_step),
        )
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

const RECOVERY: &str = "/operator/identity/persons/subject-one/recovery/complete";

/// The page keeps one creation time for one write, so the shell forwards it unchanged.
const CREATED_AT: u64 = 1_800_000_000;

fn reason(reason_class: &str, key: &str) -> Value {
    json!({
        "created_at_unix_seconds": CREATED_AT,
        "reason_class": reason_class,
        "idempotency_key": key,
    })
}

/// Every identity route with a well-formed body, for the gate and 404 checks.
fn every_route() -> Vec<(reqwest::Method, String, Option<Value>)> {
    use reqwest::Method;
    let read = |path: String| (Method::GET, path, None);
    let write = |path: String| (Method::POST, path, Some(reason("review", KEY)));
    let mut routes = vec![
        read("/operator/identity".to_owned()),
        read("/operator/identity/persons/subject-one".to_owned()),
        write(RECOVERY.to_owned()),
    ];
    let returned = format!("/operator/identity/returns/{PROPOSAL}");
    routes.push(read(
        "/operator/identity/persons/subject-one/return".to_owned(),
    ));
    routes.push(write("/operator/identity/return-proposals".to_owned()));
    routes.push(read(returned.clone()));
    for step in ["notice", "notice/recorded", "stop"] {
        routes.push(write(format!("{returned}/{step}")));
    }
    for kind in ["merge", "split", "return"] {
        let proposal = format!("/operator/identity/{kind}-proposals/{PROPOSAL}");
        routes.push(read(proposal.clone()));
        routes.push(write(format!("{proposal}/approve")));
        routes.push(write(format!("{proposal}/refuse")));
    }
    routes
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
            .post(format!("{shell}{RECOVERY}"))
            .header("cookie", &cookie)
            .json(&reason("review", KEY));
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
            assert_eq!(body["created_at_unix_seconds"], CREATED_AT, "{label}");
            assert_eq!(body["reason_class"], "review", "{label}");
        }
    }
    assert!(
        calls
            .iter()
            .any(|(label, ..)| label == "POST recovery subject-one")
    );
    assert!(
        calls
            .iter()
            .any(|(label, ..)| label == &format!("POST decide merge-proposals {PROPOSAL} approve"))
    );
    // The console journal names the proposal, never the canonical subject.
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
    assert!(
        journal.contains("identity-person-recovery-complete"),
        "{journal}"
    );
    assert!(journal.contains(PROPOSAL), "{journal}");
    assert!(!journal.contains("subject-one"), "{journal}");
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
    let post = |path: String, body: Value| {
        let shell = shell.clone();
        async move { call(&shell, reqwest::Method::POST, &path, Some(body), true).await }
    };
    let proposal = format!("/operator/identity/merge-proposals/{PROPOSAL}");
    // Shell-side refusals never reach upstream.
    let (status, problem) = post(RECOVERY.to_owned(), reason("review", "short")).await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (422, Some("idempotency-key-invalid"))
    );
    let mut extra = reason("review", KEY);
    extra["role"] = json!("identity-adjudicator");
    let (status, problem) = post(RECOVERY.to_owned(), extra).await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (400, Some("malformed-request"))
    );
    // Withdrawing is the proposer's own act, through the API; the console has no such route.
    let (status, problem) = post(format!("{proposal}/withdraw"), reason("review", KEY)).await;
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

    // A registered upstream code passes through with its canonical status; an unregistered one
    // fails closed.
    let (status, problem) = post(
        RECOVERY.to_owned(),
        reason("identity-case-already-open", KEY),
    )
    .await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (409, Some("identity-case-already-open"))
    );
    let (status, problem) = post(RECOVERY.to_owned(), reason("unknown-upstream-code", KEY)).await;
    assert_eq!(
        (status, problem["code"].as_str()),
        (503, Some("dependency-unavailable"))
    );
    // A decision forwards the optional digest; a mismatch is the registered 409.
    let mut decision = reason("review", KEY);
    decision["expected_payload_digest"] = json!(format!("sha256:{}", "0".repeat(64)));
    let (status, problem) = post(format!("{proposal}/approve"), decision).await;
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

fn adjudicator_temp_dir_at(nanos: u128) -> std::path::PathBuf {
    static DIR_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let counter = DIR_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "ratahq-shell-adjudicator-{}-{nanos}-{counter}",
        std::process::id(),
    ))
}

#[test]
fn adjudicator_temp_dirs_stay_unique_at_the_same_clock_tick() {
    let fixed_nanos = 1_798_167_032_486_778_729;
    assert_ne!(
        adjudicator_temp_dir_at(fixed_nanos),
        adjudicator_temp_dir_at(fixed_nanos)
    );
}

#[cfg(unix)]
#[test]
fn the_adjudicator_credential_file_must_be_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let directory = adjudicator_temp_dir_at(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
    );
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

/// A canonical person id never reaches the journal or the activity feed: not from a person write,
/// not from a refused one, and not when typed where a proposal id belongs.
#[tokio::test]
async fn the_journal_never_records_a_person_id() {
    let (shell, _) = identity_console().await;
    for (path, reason_class, expected) in [
        (RECOVERY, "review", 200),
        (RECOVERY, "malformed-request", 400),
        (
            "/operator/identity/merge-proposals/subject-one/approve",
            "review",
            400,
        ),
    ] {
        let (status, body) = call(
            &shell,
            reqwest::Method::POST,
            path,
            Some(reason(reason_class, KEY)),
            true,
        )
        .await;
        assert_eq!(status, expected, "{path} {body}");
    }
    for path in ["/operator/operations", "/operator/activity?limit=500"] {
        let (_, body) = call(&shell, reqwest::Method::GET, path, None, true).await;
        let text = body.to_string();
        assert!(!text.contains("subject-one"), "{text}");
        assert!(text.contains("identity-person"), "{text}");
        assert!(text.contains("identity-proposal"), "{text}");
    }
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
            .post(format!("{shell}{RECOVERY}"))
            .header("authorization", format!("Bearer {TOKEN}"))
            .json(&reason(code, &format!("identity-pass-through-{index:06}")))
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

/// The request code goes to the API with the approval of a return and nowhere else. The objection
/// code goes to the browser of whoever makes the notice, and into no journal.
#[tokio::test]
async fn the_codes_of_a_return_go_only_where_they_are_needed() {
    let (shell, upstream) = identity_console().await;
    let post = async |path: &str, more: Value| {
        let mut body = reason("review", KEY);
        for (field, value) in more.as_object().unwrap() {
            body[field] = value.clone();
        }
        let path = format!("/operator/identity/{path}");
        call(&shell, reqwest::Method::POST, &path, Some(body), true).await
    };
    let codes = json!({"request_code": "rr1_from-the-person", "person_check": "known-in-person"});
    let mut filed = codes.clone();
    filed["subject"] = json!("subject-one");
    assert_eq!(post("return-proposals", filed).await.0, 200);
    let returning = format!("return-proposals/{PROPOSAL}/approve");
    assert_eq!(post(&returning, codes.clone()).await.0, 200);
    let sent = upstream.calls.lock().unwrap().clone();
    for (label, _, _, body) in &sent {
        assert_eq!(body["request_code"], "rr1_from-the-person", "{label}");
        assert_eq!(body["person_check"], "known-in-person", "{label}");
    }
    assert_eq!(sent[0].3["subject"], "subject-one");
    // No other decision takes them.
    for path in [
        format!("return-proposals/{PROPOSAL}/refuse"),
        format!("split-proposals/{PROPOSAL}/approve"),
    ] {
        let (status, problem) = post(&path, codes.clone()).await;
        assert_eq!(
            (status, problem["code"].as_str()),
            (400, Some("malformed-request")),
            "{path}"
        );
    }
    let (status, _) = post(&format!("return-proposals/{PROPOSAL}/withdraw"), json!({})).await;
    assert_eq!(status, 404);
    assert_eq!(upstream.calls.lock().unwrap().len(), sent.len());

    let notice = post(&format!("returns/{PROPOSAL}/notice"), json!({})).await;
    assert_eq!(notice.0, 200);
    assert_eq!(notice.1["objection_code"], "ob1_shown-once");
    for path in ["/operator/operations", "/operator/activity?limit=500"] {
        let (_, body) = call(&shell, reqwest::Method::GET, path, None, true).await;
        let text = body.to_string();
        assert!(text.contains("identity-return-notice-make"), "{text}");
        for secret in ["ob1_", "rr1_", "subject-one"] {
            assert!(!text.contains(secret), "{secret}: {text}");
        }
    }
}
