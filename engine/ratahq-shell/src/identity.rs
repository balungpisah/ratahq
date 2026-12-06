//! Operator console identity section: the identity adjudication routes of
//! `docs/plans/identity-adjudication-api.md` (Phases A to C) behind `/operator/identity/*`.
//!
//! The section exists only when the shell was given its own adjudicator credential
//! (`RATAHQ_SHELL_ADJUDICATOR_CREDENTIAL_FILE`): without it every route here is `404 not-found`.
//! With it, the ordinary operator gates still apply (bearer or session cookie; writes also need
//! the session CSRF token). Upstream calls use the adjudicator credential, never the management
//! credential. One console holds one adjudicator credential, so dual control needs a second
//! operator on a second console with a second adjudicator credential.
//!
//! Canonical person ids are shown to the logged-in operator (the console is an adjudicator
//! tool) but never journaled: console journal entries name the case or proposal id instead.

use std::sync::Arc;

use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{HeaderMap, StatusCode, request::Parts},
    response::{IntoResponse, Response},
};
use ratahq_contract::{case_embeds_subject, valid_consumer_identifier, valid_operation_id};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    app::{Adjudicator, ShellState},
    console::{ManagementRecord, extract_operation_id},
    error::problem_response,
    extract::{ShellBody, ShellPath},
    operator::{gate, gate_mutation},
    request_id::RequestId,
    wire::{parse_json, read, required_idempotency_key, write},
};

/// Journal subject for person writes that name no case: the canonical id is never journaled.
const PERSON_JOURNAL_SUBJECT: &str = "identity-person";
/// Journal subject for a case id that cannot be shown to be opaque.
const CASE_JOURNAL_PLACEHOLDER: &str = "identity-case";
/// Journal subject for a proposal path segment that is not a proposal id.
const PROPOSAL_JOURNAL_PLACEHOLDER: &str = "identity-proposal";

/// The case id to journal: the operator-typed id only when it is a canonical identifier that
/// embeds none of the subjects the request names; otherwise a fixed placeholder, so a canonical
/// person id typed into a case id never reaches the journal or the activity feed.
fn journal_case<'a>(case: &'a str, subjects: &[&str]) -> &'a str {
    if valid_consumer_identifier(case)
        && !subjects
            .iter()
            .any(|subject| case_embeds_subject(case, subject))
    {
        case
    } else {
        CASE_JOURNAL_PLACEHOLDER
    }
}

/// The subjects a split's assignments name, for the case-id check.
fn split_subjects(assignments: &serde_json::Map<String, Value>) -> Vec<&str> {
    assignments
        .values()
        .filter_map(|assignment| assignment.get("subject").and_then(Value::as_str))
        .collect()
}

/// A proposal id is an operation id; nothing else is journaled.
fn journal_proposal(proposal_id: &str) -> Option<&str> {
    valid_operation_id(proposal_id).then_some(proposal_id)
}

fn identity_disabled(request_id: &RequestId) -> Response {
    problem_response(
        StatusCode::NOT_FOUND,
        "not-found",
        "identity console is not enabled".to_owned(),
        request_id.as_str(),
    )
}

/// The adjudicator, after the read gate. An absent adjudicator credential is `404` before any
/// operator authentication.
pub struct AdjudicatorRead(Arc<Adjudicator>);

/// The adjudicator, after the mutation gate (bearer, or session plus CSRF token).
pub struct AdjudicatorWrite(Arc<Adjudicator>);

fn adjudicator(state: &ShellState) -> Option<Arc<Adjudicator>> {
    state
        .operator()
        .and_then(|role| role.adjudicator())
        .map(Arc::clone)
}

impl FromRequestParts<ShellState> for AdjudicatorRead {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &ShellState,
    ) -> Result<Self, Self::Rejection> {
        let request_id = RequestId::from_extensions(&parts.extensions);
        let adjudicator = adjudicator(state).ok_or_else(|| identity_disabled(&request_id))?;
        gate(state, &parts.headers, &request_id).map_err(|refusal| *refusal)?;
        Ok(Self(adjudicator))
    }
}

impl FromRequestParts<ShellState> for AdjudicatorWrite {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &ShellState,
    ) -> Result<Self, Self::Rejection> {
        let request_id = RequestId::from_extensions(&parts.extensions);
        let adjudicator = adjudicator(state).ok_or_else(|| identity_disabled(&request_id))?;
        gate_mutation(state, &parts.headers, &request_id).map_err(|refusal| *refusal)?;
        Ok(Self(adjudicator))
    }
}

/// Parse a declared body and validate its idempotency key as the other operator writes do.
fn parse_body<T: for<'de> Deserialize<'de>>(
    headers: &HeaderMap,
    body: &[u8],
    request_id: &RequestId,
    key: impl Fn(&T) -> &str,
) -> Result<T, Box<Response>> {
    let parsed: T = parse_json(headers, body, request_id)?;
    required_idempotency_key(key(&parsed).to_owned(), request_id)?;
    Ok(parsed)
}

fn now_unix_seconds() -> u64 {
    crate::console::now_unix_ms() / 1000
}

/// Run one adjudication write and journal it. A malformed-request refusal means the
/// coordinates themselves were not acceptable: it journals only fixed placeholders, never what
/// the operator typed.
async fn journaled<F, Fut>(
    state: &ShellState,
    request_id: &RequestId,
    action: &'static str,
    (journal_subject, placeholder): (&str, &'static str),
    request_id_param: Option<&str>,
    call: F,
) -> Response
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<Value, ratahq_consumer_client::Error>>,
{
    let console = state.console();
    let journal = |status: StatusCode, code: Option<&str>, value: Option<&Value>| {
        let (subject, request_id_param) = if code == Some("malformed-request") {
            (placeholder, None)
        } else {
            (journal_subject, request_id_param)
        };
        console.record_management(ManagementRecord {
            action,
            subject,
            request_id_param,
            status: status.as_u16(),
            code: code.map(str::to_owned),
            request_id: request_id.as_str(),
            operation_id: value.and_then(extract_operation_id),
            last_state: value.and_then(|value| {
                value["result"]["proposal"]["state"]
                    .as_str()
                    .or_else(|| value["result"]["resolution"].as_str())
                    .map(str::to_owned)
            }),
        });
    };
    write(state, request_id, journal, call).await
}

/// `GET /operator/identity`: whether the section exists, and which adjudicator it acts as.
pub async fn status(AdjudicatorRead(adjudicator): AdjudicatorRead) -> Response {
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "adjudicator_client_id": adjudicator.client_id,
        })),
    )
        .into_response()
}

pub async fn person(
    State(state): State<ShellState>,
    request_id: RequestId,
    AdjudicatorRead(adjudicator): AdjudicatorRead,
    ShellPath(subject): ShellPath<String>,
) -> Response {
    read(&state, &request_id, || {
        adjudicator.client.get_identity_person(&subject)
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenCaseBody {
    case: String,
    decision: String,
    reason_class: String,
    idempotency_key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReasonBody {
    reason_class: String,
    idempotency_key: String,
}

pub async fn open_case(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    AdjudicatorWrite(adjudicator): AdjudicatorWrite,
    ShellPath(subject): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    let client = &adjudicator.client;
    let parsed: OpenCaseBody = match parse_body(&headers, &body, &request_id, |b: &OpenCaseBody| {
        &b.idempotency_key
    }) {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    let upstream = serde_json::json!({
        "created_at_unix_seconds": now_unix_seconds(),
        "case": parsed.case,
        "decision": parsed.decision,
        "reason_class": parsed.reason_class,
    });
    journaled(
        &state,
        &request_id,
        "identity-case-open",
        (
            journal_case(&parsed.case, &[&subject]),
            CASE_JOURNAL_PLACEHOLDER,
        ),
        None,
        || client.open_identity_resolution_case(&subject, &upstream, Some(&parsed.idempotency_key)),
    )
    .await
}

pub async fn close_case(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    AdjudicatorWrite(adjudicator): AdjudicatorWrite,
    ShellPath((subject, case)): ShellPath<(String, String)>,
    ShellBody(body): ShellBody,
) -> Response {
    let client = &adjudicator.client;
    let parsed: ReasonBody = match parse_body(&headers, &body, &request_id, |b: &ReasonBody| {
        &b.idempotency_key
    }) {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    let upstream = serde_json::json!({
        "created_at_unix_seconds": now_unix_seconds(),
        "reason_class": parsed.reason_class,
    });
    journaled(
        &state,
        &request_id,
        "identity-case-close",
        (journal_case(&case, &[&subject]), CASE_JOURNAL_PLACEHOLDER),
        None,
        || {
            client.close_identity_resolution_case(
                &subject,
                &case,
                &upstream,
                Some(&parsed.idempotency_key),
            )
        },
    )
    .await
}

#[derive(Clone, Copy)]
enum PersonWriteKind {
    Canonicalize,
    Compromise,
    CompleteRecovery,
}

/// Canonicalize, record a compromise, or complete a begun recovery for one person.
async fn person_write(
    state: &ShellState,
    request_id: &RequestId,
    headers: &HeaderMap,
    adjudicator: &Adjudicator,
    subject: &str,
    body: &[u8],
    kind: PersonWriteKind,
) -> Response {
    let client = &adjudicator.client;
    let parsed: ReasonBody = match parse_body(headers, body, request_id, |b: &ReasonBody| {
        &b.idempotency_key
    }) {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    let upstream = serde_json::json!({
        "created_at_unix_seconds": now_unix_seconds(),
        "reason_class": parsed.reason_class,
    });
    let key = parsed.idempotency_key;
    match kind {
        PersonWriteKind::Compromise => {
            journaled(
                state,
                request_id,
                "identity-person-compromise",
                (PERSON_JOURNAL_SUBJECT, PERSON_JOURNAL_SUBJECT),
                None,
                || client.compromise_identity_person(subject, &upstream, Some(&key)),
            )
            .await
        }
        PersonWriteKind::Canonicalize => {
            journaled(
                state,
                request_id,
                "identity-person-canonicalize",
                (PERSON_JOURNAL_SUBJECT, PERSON_JOURNAL_SUBJECT),
                None,
                || client.canonicalize_identity_person(subject, &upstream, Some(&key)),
            )
            .await
        }
        PersonWriteKind::CompleteRecovery => {
            journaled(
                state,
                request_id,
                "identity-person-recovery-complete",
                (PERSON_JOURNAL_SUBJECT, PERSON_JOURNAL_SUBJECT),
                None,
                || client.complete_identity_recovery(subject, &upstream, Some(&key)),
            )
            .await
        }
    }
}

pub async fn canonicalize(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    AdjudicatorWrite(adjudicator): AdjudicatorWrite,
    ShellPath(subject): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    person_write(
        &state,
        &request_id,
        &headers,
        &adjudicator,
        &subject,
        &body,
        PersonWriteKind::Canonicalize,
    )
    .await
}

pub async fn compromise(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    AdjudicatorWrite(adjudicator): AdjudicatorWrite,
    ShellPath(subject): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    person_write(
        &state,
        &request_id,
        &headers,
        &adjudicator,
        &subject,
        &body,
        PersonWriteKind::Compromise,
    )
    .await
}

pub async fn complete_recovery(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    AdjudicatorWrite(adjudicator): AdjudicatorWrite,
    ShellPath(subject): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    person_write(
        &state,
        &request_id,
        &headers,
        &adjudicator,
        &subject,
        &body,
        PersonWriteKind::CompleteRecovery,
    )
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MergeBody {
    case: String,
    continuing: String,
    duplicate: String,
    rebind: Vec<String>,
    reason_class: String,
    idempotency_key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SplitBody {
    case: String,
    merge_case: String,
    assignments: serde_json::Map<String, Value>,
    reason_class: String,
    idempotency_key: String,
}

pub async fn propose_merge(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    AdjudicatorWrite(adjudicator): AdjudicatorWrite,
    ShellBody(body): ShellBody,
) -> Response {
    let client = &adjudicator.client;
    let parsed: MergeBody = match parse_body(&headers, &body, &request_id, |b: &MergeBody| {
        &b.idempotency_key
    }) {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    let upstream = serde_json::json!({
        "created_at_unix_seconds": now_unix_seconds(),
        "case": parsed.case,
        "continuing": parsed.continuing,
        "duplicate": parsed.duplicate,
        "rebind": parsed.rebind,
        "reason_class": parsed.reason_class,
    });
    journaled(
        &state,
        &request_id,
        "identity-merge-propose",
        (
            journal_case(&parsed.case, &[&parsed.continuing, &parsed.duplicate]),
            CASE_JOURNAL_PLACEHOLDER,
        ),
        None,
        || client.propose_identity_change("merge", &upstream, Some(&parsed.idempotency_key)),
    )
    .await
}

pub async fn propose_split(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    AdjudicatorWrite(adjudicator): AdjudicatorWrite,
    ShellBody(body): ShellBody,
) -> Response {
    let client = &adjudicator.client;
    let parsed: SplitBody = match parse_body(&headers, &body, &request_id, |b: &SplitBody| {
        &b.idempotency_key
    }) {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    let upstream = serde_json::json!({
        "created_at_unix_seconds": now_unix_seconds(),
        "case": parsed.case,
        "merge_case": parsed.merge_case,
        "assignments": parsed.assignments,
        "reason_class": parsed.reason_class,
    });
    journaled(
        &state,
        &request_id,
        "identity-split-propose",
        (
            journal_case(&parsed.case, &split_subjects(&parsed.assignments)),
            CASE_JOURNAL_PLACEHOLDER,
        ),
        None,
        || client.propose_identity_change("split", &upstream, Some(&parsed.idempotency_key)),
    )
    .await
}

async fn proposal(
    state: &ShellState,
    request_id: &RequestId,
    adjudicator: &Adjudicator,
    kind: &'static str,
    proposal_id: &str,
) -> Response {
    read(state, request_id, || {
        adjudicator.client.get_identity_proposal(kind, proposal_id)
    })
    .await
}

pub async fn merge_proposal(
    State(state): State<ShellState>,
    request_id: RequestId,
    AdjudicatorRead(adjudicator): AdjudicatorRead,
    ShellPath(proposal_id): ShellPath<String>,
) -> Response {
    proposal(&state, &request_id, &adjudicator, "merge", &proposal_id).await
}

pub async fn split_proposal(
    State(state): State<ShellState>,
    request_id: RequestId,
    AdjudicatorRead(adjudicator): AdjudicatorRead,
    ShellPath(proposal_id): ShellPath<String>,
) -> Response {
    proposal(&state, &request_id, &adjudicator, "split", &proposal_id).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DecisionBody {
    reason_class: String,
    idempotency_key: String,
    #[serde(default)]
    expected_payload_digest: Option<String>,
}

async fn decide(
    state: &ShellState,
    request_id: &RequestId,
    headers: &HeaderMap,
    adjudicator: &Adjudicator,
    (kind, proposal_id, decision): (&'static str, &str, &str),
    body: &[u8],
) -> Response {
    let client = &adjudicator.client;
    let action = match (kind, decision) {
        ("merge", "approve") => "identity-merge-approve",
        ("merge", "withdraw") => "identity-merge-withdraw",
        ("merge", "refuse") => "identity-merge-refuse",
        ("split", "approve") => "identity-split-approve",
        ("split", "withdraw") => "identity-split-withdraw",
        ("split", "refuse") => "identity-split-refuse",
        _ => {
            return problem_response(
                StatusCode::NOT_FOUND,
                "not-found",
                "unknown proposal decision".to_owned(),
                request_id.as_str(),
            );
        }
    };
    let parsed: DecisionBody = match parse_body(headers, body, request_id, |b: &DecisionBody| {
        &b.idempotency_key
    }) {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    let mut upstream = serde_json::json!({
        "created_at_unix_seconds": now_unix_seconds(),
        "reason_class": parsed.reason_class,
    });
    if let Some(digest) = parsed.expected_payload_digest {
        upstream["expected_payload_digest"] = Value::String(digest);
    }
    let key = parsed.idempotency_key;
    journaled(
        state,
        request_id,
        action,
        (
            journal_proposal(proposal_id).unwrap_or(PROPOSAL_JOURNAL_PLACEHOLDER),
            PROPOSAL_JOURNAL_PLACEHOLDER,
        ),
        journal_proposal(proposal_id),
        || client.decide_identity_proposal(kind, proposal_id, decision, &upstream, Some(&key)),
    )
    .await
}

pub async fn decide_merge(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    AdjudicatorWrite(adjudicator): AdjudicatorWrite,
    ShellPath((proposal_id, decision)): ShellPath<(String, String)>,
    ShellBody(body): ShellBody,
) -> Response {
    decide(
        &state,
        &request_id,
        &headers,
        &adjudicator,
        ("merge", &proposal_id, &decision),
        &body,
    )
    .await
}

pub async fn decide_split(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    AdjudicatorWrite(adjudicator): AdjudicatorWrite,
    ShellPath((proposal_id, decision)): ShellPath<(String, String)>,
    ShellBody(body): ShellBody,
) -> Response {
    decide(
        &state,
        &request_id,
        &headers,
        &adjudicator,
        ("split", &proposal_id, &decision),
        &body,
    )
    .await
}
