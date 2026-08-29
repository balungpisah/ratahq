//! Operator HTTP shell for the RataHQ first-party engine.
//!
//! # What this crate is
//!
//! A **small operator tool**: an HTTP adapter that lets one operator drive the engine and
//! its store from a local process. It is routing, extraction and response mapping and
//! nothing else. No domain rule lives in a handler: every acceptance, refusal, digest,
//! disposition, attribution and score in a response was produced by [`ratahq_engine`] or by
//! a [`ratahq_store::Store`] implementation, and refusal text passes through verbatim.
//!
//! Per the runtime decision (`knowledge/architecture/runtime-http-and-worker-execution-decision.md`),
//! Tokio 1.x is the one runtime and Axum 0.8.x is the HTTP adapter. Axum owns routing,
//! extraction and response adaptation only; `axum` and `http` types never define identity,
//! authority, refusal or trust semantics here, and none of them appear in the engine.
//!
//! # What this crate is NOT
//!
//! It is **not** the public application API. The contracts in
//! `knowledge/architecture/application-api-and-event-contract.md` and
//! `knowledge/architecture/api-schema-evolution-and-retention.md` describe a future
//! public-facing API with its own compatibility, versioning, retention and event
//! obligations. This shell conforms to none of them and claims none of them: its request
//! and response bodies are the engine and store types' own serde forms, and they will
//! change whenever those types change.
//!
//! # Authentication: interim, and stated as such
//!
//! Every endpoint except `GET /health` requires `authorization: Bearer <token>`, compared
//! against a single operator token supplied to the process at startup. This is an **interim
//! operator-token gate for a localhost operator tool**. It is explicitly *not* the selected
//! authentication stack of
//! `knowledge/architecture/authentication-and-cryptographic-stack-decision.md`: there is no
//! identity, no session, no key management, no rotation, no audience, no expiry, and one
//! shared secret for all callers. It must be replaced before any non-local deployment.
//!
//! # Endpoints
//!
//! | Method | Path | Body in | Body out |
//! | --- | --- | --- | --- |
//! | GET | `/health` (no auth) | — | `{"status":"ok"}` |
//! | PUT | `/roster` | `FirstPartyControlRoster` | 204 |
//! | GET | `/roster/{operator}` | — | `FirstPartyControlRoster` |
//! | PUT | `/snapshot` | `ObservationSnapshot` | 204 |
//! | POST | `/manifest` | [`ManifestRequest`] | `MechanismManifest` |
//! | GET | `/manifest/{mechanism_sha256}` | — | `MechanismManifest` |
//! | POST | `/artifact` | `ExecutionArtifact` | [`ArtifactStored`] |
//! | POST | `/attribution` | [`ArtifactRequest`] | `AttributionSet` |
//! | POST | `/scores` | [`ArtifactRequest`] | `AnchorRelativeScores` |
//! | GET | `/journal?after=&limit=` | — | [`JournalPage`] |

pub mod error;
pub mod extract;

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post, put},
};
use ratahq_engine::{
    AnchorRelativeScores, AttributionSet, ExecutionArtifact, FirstPartyControlRoster,
    MechanismManifest, ObservationSnapshot, OperatorPrincipal, anchor_relative_scores, attribute,
};
use ratahq_store::{JournalRecord, Store};
use serde::{Deserialize, Serialize};

use crate::{
    error::ApiError,
    extract::{ApiJson, ApiQuery, OperatorAuth},
};

/// Largest journal page this shell will serve, whatever the caller asks for.
pub const MAX_JOURNAL_LIMIT: usize = 1000;
/// Page size used when the caller names none.
pub const DEFAULT_JOURNAL_LIMIT: usize = 100;
/// Shortest operator token the binary will start with. Not a strength claim; a floor that
/// keeps an accidentally empty environment variable from becoming an open door.
pub const MIN_OPERATOR_TOKEN_BYTES: usize = 16;

/// Everything a handler may reach: the store, and the operator token this process was
/// started with. Nothing domain-shaped lives here.
#[derive(Debug)]
pub struct AppState<S> {
    store: Arc<S>,
    operator_token: Arc<str>,
}

impl<S> AppState<S> {
    /// Construct the shared state. The token-strength floor lives here, not only in the
    /// bundled binary, so a reuser of the router cannot accidentally deploy a one-byte
    /// token: fewer than 16 bytes refuses.
    pub fn new(store: Arc<S>, operator_token: impl Into<Arc<str>>) -> Result<Self, &'static str> {
        let operator_token: Arc<str> = operator_token.into();
        if operator_token.len() < 16 {
            return Err("operator token must be at least 16 bytes");
        }
        Ok(Self {
            store,
            operator_token,
        })
    }

    pub fn store(&self) -> &S {
        &self.store
    }

    pub fn operator_token(&self) -> &str {
        &self.operator_token
    }
}

// Derived `Clone` would demand `S: Clone`; the state is two `Arc`s and is always cheap.
impl<S> Clone for AppState<S> {
    fn clone(&self) -> Self {
        Self {
            store: Arc::clone(&self.store),
            operator_token: Arc::clone(&self.operator_token),
        }
    }
}

/// Ask for the manifest of one stored snapshot under one stored roster.
///
/// The operator principal is named explicitly because a roster is keyed by it and a
/// snapshot deliberately does not carry one: the engine refuses to let a consumer describe
/// its own control structure, so the shell cannot infer the roster from the snapshot either.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestRequest {
    pub consumer_id: String,
    pub snapshot_epoch: String,
    pub operator_principal: String,
}

/// Name one stored execution artifact by its content digest.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ArtifactRequest {
    pub artifact_sha256: String,
}

/// The digest the store assigned to a newly stored artifact.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ArtifactStored {
    pub artifact_sha256: String,
}

/// Journal paging parameters. Both are optional; `limit` is capped at [`MAX_JOURNAL_LIMIT`].
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JournalQuery {
    pub after: Option<u64>,
    pub limit: Option<usize>,
}

/// One page of the append-only journal, with the cursor to pass as the next `after`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JournalPage {
    pub records: Vec<JournalRecord>,
    /// The `after` value that continues this page. Equal to the requested `after` when the
    /// page is empty, so a caller polling a quiet journal does not skip records.
    pub next_after: u64,
}

/// The operator router. Every route is an adapter over exactly one engine or store call.
pub fn router<S: Store + 'static>(state: AppState<S>) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/roster", put(put_roster::<S>))
        .route("/roster/{operator}", get(get_roster::<S>))
        .route("/snapshot", put(put_snapshot::<S>))
        .route("/manifest", post(post_manifest::<S>))
        .route("/manifest/{mechanism_sha256}", get(get_manifest::<S>))
        .route("/artifact", post(post_artifact::<S>))
        .route("/attribution", post(post_attribution::<S>))
        .route("/scores", post(post_scores::<S>))
        .route("/journal", get(get_journal::<S>))
        .fallback(|| async {
            ApiError::NotFound {
                resource: "route".to_owned(),
            }
        })
        .method_not_allowed_fallback(|| async {
            (
                axum::http::StatusCode::METHOD_NOT_ALLOWED,
                axum::Json(serde_json::json!({
                    "error": "method not allowed for this route",
                    "kind": "method-not-allowed",
                })),
            )
        })
        .with_state(state)
}

/// Liveness only. It reports that this process is answering, and nothing about the store,
/// the engine, or any operator's data — so it needs no token.
async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

async fn put_roster<S: Store>(
    State(state): State<AppState<S>>,
    _auth: OperatorAuth,
    ApiJson(roster): ApiJson<FirstPartyControlRoster>,
) -> Result<StatusCode, ApiError> {
    state.store().put_roster(&roster).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn get_roster<S: Store>(
    State(state): State<AppState<S>>,
    _auth: OperatorAuth,
    Path(operator): Path<String>,
) -> Result<Json<FirstPartyControlRoster>, ApiError> {
    let operator = OperatorPrincipal::new(operator).map_err(|error| ApiError::InvalidPath {
        field: "operator_principal",
        reason: error.to_string(),
    })?;
    state
        .store()
        .get_roster(&operator)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::NotFound {
            resource: format!("roster for operator {operator}"),
        })
}

async fn put_snapshot<S: Store>(
    State(state): State<AppState<S>>,
    _auth: OperatorAuth,
    ApiJson(snapshot): ApiJson<ObservationSnapshot>,
) -> Result<StatusCode, ApiError> {
    state.store().put_snapshot(&snapshot).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Load the named snapshot and roster, let the engine build the manifest, store it, return
/// it. The three domain facts here — that the roster is a separate operator input, that an
/// incomplete roster refuses the whole manifest, and what the digest covers — all live in
/// [`ObservationSnapshot::to_mechanism_manifest`], not here.
async fn post_manifest<S: Store>(
    State(state): State<AppState<S>>,
    _auth: OperatorAuth,
    ApiJson(request): ApiJson<ManifestRequest>,
) -> Result<Json<MechanismManifest>, ApiError> {
    let operator = OperatorPrincipal::new(request.operator_principal.clone()).map_err(|error| {
        ApiError::MalformedRequest {
            reason: error.to_string(),
        }
    })?;
    let snapshot = state
        .store()
        .get_snapshot(&request.consumer_id, &request.snapshot_epoch)
        .await?
        .ok_or_else(|| ApiError::NotFound {
            resource: format!(
                "snapshot {}/{}",
                request.consumer_id, request.snapshot_epoch
            ),
        })?;
    let roster = state
        .store()
        .get_roster(&operator)
        .await?
        .ok_or_else(|| ApiError::NotFound {
            resource: format!("roster for operator {operator}"),
        })?;
    let manifest = snapshot.to_mechanism_manifest(&roster)?;
    state.store().put_manifest(&manifest).await?;
    Ok(Json(manifest))
}

async fn get_manifest<S: Store>(
    State(state): State<AppState<S>>,
    _auth: OperatorAuth,
    Path(mechanism_sha256): Path<String>,
) -> Result<Json<MechanismManifest>, ApiError> {
    state
        .store()
        .get_manifest(&mechanism_sha256)
        .await?
        .map(Json)
        .ok_or_else(|| ApiError::NotFound {
            resource: format!("manifest {mechanism_sha256}"),
        })
}

/// Structural validation of the artifact happens in the store, which calls the engine's own
/// [`ExecutionArtifact::validate`]. The shell only reports the digest it was given back.
async fn post_artifact<S: Store>(
    State(state): State<AppState<S>>,
    _auth: OperatorAuth,
    ApiJson(artifact): ApiJson<ExecutionArtifact>,
) -> Result<Json<ArtifactStored>, ApiError> {
    let artifact_sha256 = state.store().put_artifact(&artifact).await?;
    Ok(Json(ArtifactStored { artifact_sha256 }))
}

async fn post_attribution<S: Store>(
    State(state): State<AppState<S>>,
    _auth: OperatorAuth,
    ApiJson(request): ApiJson<ArtifactRequest>,
) -> Result<Json<AttributionSet>, ApiError> {
    let artifact = load_artifact(&state, &request.artifact_sha256).await?;
    Ok(Json(attribute(&artifact)?))
}

async fn post_scores<S: Store>(
    State(state): State<AppState<S>>,
    _auth: OperatorAuth,
    ApiJson(request): ApiJson<ArtifactRequest>,
) -> Result<Json<AnchorRelativeScores>, ApiError> {
    let artifact = load_artifact(&state, &request.artifact_sha256).await?;
    Ok(Json(anchor_relative_scores(&artifact)?))
}

async fn get_journal<S: Store>(
    State(state): State<AppState<S>>,
    _auth: OperatorAuth,
    ApiQuery(query): ApiQuery<JournalQuery>,
) -> Result<Json<JournalPage>, ApiError> {
    let after = query.after.unwrap_or(0);
    let limit = query
        .limit
        .unwrap_or(DEFAULT_JOURNAL_LIMIT)
        .min(MAX_JOURNAL_LIMIT);
    let records = state.store().journal(after, limit).await?;
    let next_after = records
        .last()
        .map_or(after, |record: &JournalRecord| record.sequence);
    Ok(Json(JournalPage {
        records,
        next_after,
    }))
}

/// The one artifact lookup both read endpoints share, so "absent artifact" is one 404 and
/// not two.
async fn load_artifact<S: Store>(
    state: &AppState<S>,
    artifact_sha256: &str,
) -> Result<ExecutionArtifact, ApiError> {
    state
        .store()
        .get_artifact(artifact_sha256)
        .await?
        .ok_or_else(|| ApiError::NotFound {
            resource: format!("artifact {artifact_sha256}"),
        })
}
