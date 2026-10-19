//! End-to-end tests of the operator shell, driven in-process through
//! `tower::ServiceExt::oneshot`. No socket is opened and no network is touched.
//!
//! The values asserted in the happy path are the engine's own exact outputs for a small
//! fixture, written out longhand rather than recomputed here: a test that recomputed the
//! expectation with the same code under test would assert nothing.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{collections::BTreeMap, sync::Arc};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use ratahq_api::{AppState, MAX_JOURNAL_LIMIT, router};
use ratahq_engine::{
    AnchorDesignation, ConsumerId, ControlDisposition, ControllerId, DependencyId,
    EXECUTION_ARTIFACT_SCHEMA_VERSION, ExecutionArtifact, FirstPartyControlRoster,
    MechanismManifest, NodeTerminal, Observation, ObservationSnapshot, OperatorPrincipal, Rational,
    SnapshotEpoch, SourceHopReceipt, SubjectId, TraceAtom,
};
use ratahq_store::{EngineArtifactStore, InMemoryStore};
use serde_json::{Value, json};
use tower::ServiceExt;

const TOKEN: &str = "operator-token-0123456789";
const OPERATOR: &str = "operator-principal";
const CONSUMER: &str = "consumer.makeup";
const EPOCH: &str = "epoch.1";

// --------------------------------------------------------------------------
// Fixture: three subjects, two anchors, two observations (one supported, one tied).
// --------------------------------------------------------------------------

fn subject(value: &str) -> SubjectId {
    SubjectId::new(value).unwrap()
}

fn roster() -> FirstPartyControlRoster {
    FirstPartyControlRoster {
        operator_principal: OperatorPrincipal::new(OPERATOR).unwrap(),
        entries: [
            (subject("person-00"), ControllerId::new("carol").unwrap()),
            (subject("person-01"), ControllerId::new("dave").unwrap()),
            (subject("person-02"), ControllerId::new("erin").unwrap()),
        ]
        .into(),
    }
}

/// `tied_adverse` flips the second observation from a tie to a clear adverse majority,
/// which changes the snapshot's content under the same (consumer, epoch) key.
fn snapshot(tied_adverse: u32) -> ObservationSnapshot {
    ObservationSnapshot {
        consumer_id: ConsumerId::new(CONSUMER).unwrap(),
        snapshot_epoch: SnapshotEpoch::new(EPOCH).unwrap(),
        subjects: vec![
            subject("person-00"),
            subject("person-01"),
            subject("person-02"),
        ],
        anchors: vec![
            AnchorDesignation {
                subject: subject("person-00"),
                raw_weight: Rational::one(),
            },
            AnchorDesignation {
                subject: subject("person-01"),
                raw_weight: Rational::one(),
            },
        ],
        observations: vec![
            Observation {
                source: subject("person-00"),
                target: subject("person-02"),
                dependency: DependencyId::new("review.00.02").unwrap(),
                affirmative: 3,
                adverse: 1,
            },
            Observation {
                source: subject("person-01"),
                target: subject("person-02"),
                dependency: DependencyId::new("review.01.02").unwrap(),
                affirmative: 1,
                adverse: tied_adverse,
            },
        ],
        display: Default::default(),
    }
}

/// An artifact hand-built the way `ratahq_engine::execution`'s own tests build one, bound to
/// the digest of the manifest the shell just stored. Nothing in this repository executes
/// propagation, so the artifact is written, not produced.
fn artifact(manifest_sha256: &str) -> ExecutionArtifact {
    ExecutionArtifact {
        schema_version: EXECUTION_ARTIFACT_SCHEMA_VERSION.to_owned(),
        manifest_sha256: manifest_sha256.to_owned(),
        publication_state: "quarantined-internal-experiment".to_owned(),
        production_authorized: false,
        anchor_vector: [
            ("anchor-group:person-00".to_owned(), Rational::new(1, 2)),
            ("anchor-group:person-01".to_owned(), Rational::new(1, 2)),
        ]
        .into(),
        nodes: vec![
            // The anchor's own origin mass: an atom with no hops is legal.
            NodeTerminal {
                subject: subject("person-00"),
                value: Rational::new(1, 2),
                atoms: vec![TraceAtom {
                    mass: Rational::new(1, 2),
                    anchor_group: "anchor-group:person-00".to_owned(),
                    hops: Vec::new(),
                }],
            },
            NodeTerminal {
                subject: subject("person-02"),
                value: Rational::new(1, 8),
                atoms: vec![TraceAtom {
                    mass: Rational::new(1, 8),
                    anchor_group: "anchor-group:person-00".to_owned(),
                    hops: vec![SourceHopReceipt {
                        source: subject("person-00"),
                        target: subject("person-02"),
                        influence_principal: "principal:person-00".to_owned(),
                        control_disposition: ControlDisposition::KnownIndependent,
                        budget_key: "principal:person-00".to_owned(),
                        source_participation_epoch: "participation.person-00".to_owned(),
                        source_person_provenance_epoch: "provenance.person-00".to_owned(),
                        dependency: DependencyId::new("review.00.02").unwrap(),
                    }],
                }],
            },
        ],
        sinks: Vec::new(),
        principal_budget_sinks: Vec::new(),
    }
}

// --------------------------------------------------------------------------
// Transport helpers.
// --------------------------------------------------------------------------

fn app() -> Router {
    router(
        AppState::new(Arc::new(InMemoryStore::new()), TOKEN)
            .expect("test token satisfies the strength floor"),
    )
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, body)
}

fn authed(method: &str, path: &str, body: Option<Value>) -> Request<Body> {
    build(method, path, body, Some(TOKEN))
}

fn build(method: &str, path: &str, body: Option<Value>, token: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    match body {
        Some(body) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(&body).unwrap()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    }
}

fn value_of<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap()
}

/// Drive roster → snapshot → manifest and return the stored manifest.
async fn seed_manifest(app: &Router) -> MechanismManifest {
    let (status, _) = send(app, authed("PUT", "/roster", Some(value_of(&roster())))).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send(
        app,
        authed("PUT", "/snapshot", Some(value_of(&snapshot(1)))),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, body) = send(
        app,
        authed(
            "POST",
            "/manifest",
            Some(json!({
                "consumer_id": CONSUMER,
                "snapshot_epoch": EPOCH,
                "operator_principal": OPERATOR,
            })),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    serde_json::from_value(body).unwrap()
}

// --------------------------------------------------------------------------
// Auth.
// --------------------------------------------------------------------------

#[tokio::test]
async fn unmatched_routes_and_methods_answer_in_the_problem_shape() {
    let app = app();
    let missing = send(&app, build("GET", "/nonexistent", None, Some(TOKEN))).await;
    assert_eq!(missing.0, StatusCode::NOT_FOUND);
    assert_eq!(missing.1["kind"], "not-found");
    // axum pins the 405 status; the body is still this crate's problem shape.
    let wrong_method = send(&app, build("POST", "/health", None, Some(TOKEN))).await;
    assert_eq!(wrong_method.0, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(wrong_method.1["kind"], "method-not-allowed");
}

#[tokio::test]
async fn the_bearer_scheme_is_case_insensitive_but_the_token_is_not() {
    let app = app();
    let mut lowercase = build("GET", "/journal", None, None);
    lowercase.headers_mut().insert(
        header::AUTHORIZATION,
        format!("bearer {TOKEN}").parse().unwrap(),
    );
    assert_eq!(send(&app, lowercase).await.0, StatusCode::OK);
    let mut wrong_case_token = build("GET", "/journal", None, None);
    wrong_case_token.headers_mut().insert(
        header::AUTHORIZATION,
        format!("Bearer {}", TOKEN.to_uppercase()).parse().unwrap(),
    );
    assert_eq!(
        send(&app, wrong_case_token).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn a_weak_token_cannot_construct_the_state_at_all() {
    assert!(AppState::new(Arc::new(InMemoryStore::new()), "short").is_err());
}

#[tokio::test]
async fn health_is_served_without_a_token() {
    let (status, body) = send(&app(), build("GET", "/health", None, None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ok" }));
}

#[tokio::test]
async fn every_other_endpoint_refuses_a_missing_token() {
    let app = app();
    for (method, path) in [
        ("GET", "/journal"),
        ("GET", "/roster/operator-principal"),
        ("PUT", "/roster"),
        ("PUT", "/snapshot"),
        ("POST", "/manifest"),
        ("POST", "/artifact"),
        ("POST", "/attribution"),
        ("POST", "/scores"),
        ("GET", "/manifest/sha256:whatever"),
    ] {
        let (status, body) = send(&app, build(method, path, None, None)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
        assert_eq!(body["kind"], "unauthorized", "{method} {path}");
    }
}

#[tokio::test]
async fn a_wrong_token_is_unauthorized() {
    let app = app();
    // Same length as the real token, differing in one byte: the comparison is not a prefix
    // test.
    let mut wrong = TOKEN.to_owned();
    wrong.pop();
    wrong.push('X');
    let (status, body) = send(&app, build("GET", "/journal", None, Some(&wrong))).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["kind"], "unauthorized");

    let (status, _) = send(&app, build("GET", "/journal", None, Some("short"))).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

// --------------------------------------------------------------------------
// The happy path, with the engine's exact values.
// --------------------------------------------------------------------------

#[tokio::test]
async fn the_operator_path_runs_from_roster_to_anchor_relative_scores() {
    let app = app();
    let manifest = seed_manifest(&app).await;

    // The engine's manifest: one admitted edge, one counted tied exclusion, and control
    // dispositions for exactly the snapshot population.
    let mechanism = value_of(&manifest.mechanism);
    assert_eq!(mechanism["execution_authorization"], "withheld");
    assert_eq!(mechanism["subjects"].as_array().unwrap().len(), 3);
    assert_eq!(
        mechanism["subjects"][0]["disposition"]["state"],
        "known-independent"
    );
    assert_eq!(mechanism["anchors"].as_array().unwrap().len(), 2);
    assert_eq!(
        mechanism["anchors"][0]["anchor_group"],
        "anchor-group:person-00"
    );
    let edges = mechanism["edges"].as_array().unwrap();
    assert_eq!(edges.len(), 1);
    assert_eq!(edges[0]["edge_id"], "edge:person-00:person-02:review.00.02");
    assert_eq!(edges[0]["affirmative_strength"], "3/4");
    assert_eq!(edges[0]["influence_principal"], "principal:person-00");
    assert_eq!(
        mechanism["exclusions"],
        json!({
            "canonical_observations": 2,
            "admitted": 1,
            "excluded_adverse_majority": 0,
            "excluded_tied": 1,
            "excluded_total": 1,
            "excluded": [{
                "observation": {
                    "source": "person-01",
                    "target": "person-02",
                    "dependency": "review.01.02",
                    "affirmative": 1,
                    "adverse": 1,
                },
                "reason": "tied-not-support",
            }],
        })
    );

    // The stored manifest is retrievable under its own digest and is byte-identical.
    let (status, fetched) = send(
        &app,
        authed(
            "GET",
            &format!("/manifest/{}", manifest.mechanism_sha256),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched, value_of(&manifest));

    // The artifact binds that exact digest.
    let artifact = artifact(&manifest.mechanism_sha256);
    let (status, body) = send(&app, authed("POST", "/artifact", Some(value_of(&artifact)))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let artifact_sha256 = body["artifact_sha256"].as_str().unwrap().to_owned();
    assert!(artifact_sha256.starts_with("sha256:"));

    let request = json!({ "artifact_sha256": artifact_sha256 });

    // Attribution: exact per-anchor-group bookkeeping, conserving against each value.
    let (status, attribution) =
        send(&app, authed("POST", "/attribution", Some(request.clone()))).await;
    assert_eq!(status, StatusCode::OK, "{attribution}");
    assert_eq!(attribution["manifest_sha256"], manifest.mechanism_sha256);
    assert_eq!(attribution["subjects"]["person-00"]["value"], "1/2");
    assert_eq!(
        attribution["subjects"]["person-00"]["contributions"]["anchor-group:person-00"]["total"],
        "1/2"
    );
    assert_eq!(attribution["subjects"]["person-02"]["value"], "1/8");
    assert_eq!(
        attribution["subjects"]["person-02"]["contributions"]["anchor-group:person-00"]["total"],
        "1/8"
    );
    // person-01 bought none of person-02's value, so it is simply absent, not zeroed in.
    assert!(
        attribution["subjects"]["person-02"]["contributions"]["anchor-group:person-01"].is_null()
    );
    assert_eq!(attribution["sinks"], json!({}));

    // Scores: mass divided by the normalized restart weight, dense in the designated groups.
    let (status, scores) = send(&app, authed("POST", "/scores", Some(request))).await;
    assert_eq!(status, StatusCode::OK, "{scores}");
    assert_eq!(scores["manifest_sha256"], manifest.mechanism_sha256);
    assert_eq!(
        scores["anchor_vector"],
        json!({ "anchor-group:person-00": "1/2", "anchor-group:person-01": "1/2" })
    );
    assert_eq!(
        scores["scores"],
        json!({
            "person-00": { "anchor-group:person-00": "1", "anchor-group:person-01": "0" },
            "person-02": { "anchor-group:person-00": "1/4", "anchor-group:person-01": "0" },
        })
    );
    assert_eq!(
        scores["group_mass"]["person-02"],
        json!({ "anchor-group:person-00": "1/8", "anchor-group:person-01": "0" })
    );

    // The roster read-back is the roster that was written.
    let (status, read_roster) =
        send(&app, authed("GET", &format!("/roster/{OPERATOR}"), None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(read_roster, value_of(&roster()));
}

// --------------------------------------------------------------------------
// Refusals.
// --------------------------------------------------------------------------

#[tokio::test]
async fn a_second_snapshot_under_one_epoch_conflicts() {
    let app = app();
    let (status, _) = send(
        &app,
        authed("PUT", "/snapshot", Some(value_of(&snapshot(1)))),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    // Byte-identical content is idempotent, not a conflict.
    let (status, _) = send(
        &app,
        authed("PUT", "/snapshot", Some(value_of(&snapshot(1)))),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    // Different content under the same (consumer, epoch) key is refused, not merged.
    let (status, body) = send(
        &app,
        authed("PUT", "/snapshot", Some(value_of(&snapshot(5)))),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["kind"], "immutable-conflict");
    assert_eq!(
        body["error"],
        "immutable record snapshot consumer.makeup/epoch.1 already exists with different content"
    );
}

#[tokio::test]
async fn an_artifact_claiming_production_authority_is_refused() {
    let app = app();
    let manifest = seed_manifest(&app).await;
    let mut invalid = artifact(&manifest.mechanism_sha256);
    invalid.production_authorized = true;
    let (status, body) = send(&app, authed("POST", "/artifact", Some(value_of(&invalid)))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["kind"], "refused");
    // The engine's own words, carried verbatim through the store and the shell.
    assert_eq!(
        body["error"],
        "record refused before storage: execution artifact refused: artifact claims production authority"
    );
}

#[tokio::test]
async fn an_incomplete_roster_refuses_the_whole_manifest() {
    let app = app();
    let mut partial = roster();
    partial.entries.remove(&subject("person-02"));
    send(&app, authed("PUT", "/roster", Some(value_of(&partial)))).await;
    send(
        &app,
        authed("PUT", "/snapshot", Some(value_of(&snapshot(1)))),
    )
    .await;
    let (status, body) = send(
        &app,
        authed(
            "POST",
            "/manifest",
            Some(json!({
                "consumer_id": CONSUMER,
                "snapshot_epoch": EPOCH,
                "operator_principal": OPERATOR,
            })),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["kind"], "refused");
    assert_eq!(
        body["error"],
        "control roster is incomplete: subject person-02 is unknown-or-unavailable (first-party-roster-entry-absent)"
    );
}

#[tokio::test]
async fn absent_records_are_not_found() {
    let app = app();
    for (method, path, body) in [
        ("GET", "/manifest/sha256:0000".to_owned(), None),
        ("GET", format!("/roster/{OPERATOR}"), None),
        (
            "POST",
            "/attribution".to_owned(),
            Some(json!({ "artifact_sha256": "sha256:0000" })),
        ),
        (
            "POST",
            "/scores".to_owned(),
            Some(json!({ "artifact_sha256": "sha256:0000" })),
        ),
        (
            "POST",
            "/manifest".to_owned(),
            Some(json!({
                "consumer_id": CONSUMER,
                "snapshot_epoch": EPOCH,
                "operator_principal": OPERATOR,
            })),
        ),
    ] {
        let (status, response) = send(&app, authed(method, &path, body)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
        assert_eq!(response["kind"], "not-found", "{method} {path}");
    }
}

#[tokio::test]
async fn malformed_input_is_a_bad_request() {
    let app = app();
    // Not JSON at all.
    let request = Request::builder()
        .method("PUT")
        .uri("/roster")
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{not json"))
        .unwrap();
    let (status, body) = send(&app, request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["kind"], "malformed-request");

    // Well-formed JSON carrying an identifier the engine's own deserializer refuses.
    let (status, body) = send(
        &app,
        authed(
            "PUT",
            "/roster",
            Some(json!({ "operator_principal": "not a principal", "entries": {} })),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["kind"], "malformed-request");

    // A path segment that is not a canonical operator principal.
    let (status, body) = send(&app, authed("GET", "/roster/not%20a%20principal", None)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["kind"], "malformed-request");
}

// --------------------------------------------------------------------------
// Journal paging.
// --------------------------------------------------------------------------

#[tokio::test]
async fn the_journal_pages_by_sequence_and_caps_the_limit() {
    let app = app();
    let manifest = seed_manifest(&app).await;
    send(
        &app,
        authed(
            "POST",
            "/artifact",
            Some(value_of(&artifact(&manifest.mechanism_sha256))),
        ),
    )
    .await;

    // roster, snapshot, manifest, artifact.
    let (status, page) = send(&app, authed("GET", "/journal", None)).await;
    assert_eq!(status, StatusCode::OK);
    let kinds: Vec<&str> = page["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| record["event"]["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        vec![
            "roster-replaced",
            "snapshot-stored",
            "manifest-stored",
            "artifact-stored"
        ]
    );
    assert_eq!(page["next_after"], 4);

    let (status, page) = send(&app, authed("GET", "/journal?after=2&limit=1", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["records"].as_array().unwrap().len(), 1);
    assert_eq!(page["records"][0]["sequence"], 3);
    assert_eq!(page["next_after"], 3);

    // An exhausted journal returns the caller's own cursor rather than resetting it.
    let (status, page) = send(&app, authed("GET", "/journal?after=4", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["records"], json!([]));
    assert_eq!(page["next_after"], 4);

    // An oversized limit is capped, not refused.
    let (status, page) = send(&app, authed("GET", "/journal?limit=100000", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["records"].as_array().unwrap().len(), 4);

    // An unknown query parameter is a malformed request, not a silently ignored one.
    let (status, body) = send(&app, authed("GET", "/journal?afterr=1", None)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["kind"], "malformed-request");
}

#[tokio::test]
async fn the_manifest_digest_the_store_returns_is_the_one_the_engine_computed() {
    let app = app();
    let manifest = seed_manifest(&app).await;
    // A cross-check the shell itself never performs: the digest names the mechanism bytes.
    manifest.verify_digest().unwrap();
    let recorded: BTreeMap<String, Value> =
        serde_json::from_value(value_of(&manifest.mechanism)).unwrap();
    assert_eq!(
        recorded["schema_version"],
        json!("ratahq-mechanism-manifest/1")
    );
}

/// CLOSE-01 gap 5: the journal limit cap actually truncates. With one record more than
/// `MAX_JOURNAL_LIMIT` stored, an oversized limit returns exactly the cap and a cursor that
/// reaches the remainder on the next page.
#[tokio::test]
async fn remediation_close_01_gap5_journal_limit_cap_truncates_beyond_max() {
    let store = Arc::new(InMemoryStore::new());
    for index in 0..=MAX_JOURNAL_LIMIT {
        let mut record = snapshot(1);
        record.snapshot_epoch = SnapshotEpoch::new(format!("epoch-{index:05}")).unwrap();
        store.put_snapshot(&record).await.unwrap();
    }
    let app = router(AppState::new(store, TOKEN).expect("test token satisfies the strength floor"));

    let (status, page) = send(&app, authed("GET", "/journal?limit=100000", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["records"].as_array().unwrap().len(), MAX_JOURNAL_LIMIT);
    assert_eq!(page["next_after"], MAX_JOURNAL_LIMIT);

    let (status, page) = send(
        &app,
        authed(
            "GET",
            &format!("/journal?after={MAX_JOURNAL_LIMIT}&limit=100000"),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["records"].as_array().unwrap().len(), 1);
    assert_eq!(page["records"][0]["sequence"], MAX_JOURNAL_LIMIT + 1);
    assert_eq!(page["next_after"], MAX_JOURNAL_LIMIT + 1);
}
