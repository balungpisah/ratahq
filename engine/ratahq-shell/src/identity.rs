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

use std::future::Future;
use std::sync::Arc;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use ratahq_consumer_client::{ConsumerClient, valid_consumer_identifier};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    app::ShellState,
    console::{ManagementRecord, extract_operation_id},
    error::{
        client_error_response, map_client_error_with_retry, problem_response,
        problem_response_with_retry,
    },
    extract::{ShellBody, ShellPath},
    operator::{gate, gate_mutation},
    request_id::RequestId,
};

/// Journal subject for person writes that name no case: the canonical id is never journaled.
const PERSON_JOURNAL_SUBJECT: &str = "identity-person";
/// Journal subject for a case id that cannot be shown to be opaque.
const CASE_JOURNAL_PLACEHOLDER: &str = "identity-case";
/// Journal subject for a proposal path segment that is not a proposal id.
const PROPOSAL_JOURNAL_PLACEHOLDER: &str = "identity-proposal";

fn id_tokens(value: &str) -> Vec<String> {
    value
        .split(['-', '_', '.', ':'])
        .map(str::to_ascii_lowercase)
        .collect()
}

/// The service's whole-token check (ratahq-service `case_embeds_subject`): the case carries
/// the subject as a run of whole `-`/`_`/`.`/`:`-separated tokens, ignoring case.
fn case_embeds_subject(case: &str, subject: &str) -> bool {
    let case = id_tokens(case);
    let subject = id_tokens(subject);
    !subject.is_empty()
        && subject.len() <= case.len()
        && case
            .windows(subject.len())
            .any(|window| window == subject.as_slice())
}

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

/// A proposal id is 64 lowercase hexadecimal characters; nothing else is journaled.
fn journal_proposal(proposal_id: &str) -> Option<&str> {
    (proposal_id.len() == 64
        && proposal_id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    .then_some(proposal_id)
}

fn identity_disabled(request_id: &RequestId) -> Response {
    problem_response(
        StatusCode::NOT_FOUND,
        "not-found",
        "identity console is not enabled".to_owned(),
        request_id.as_str(),
    )
}

fn malformed(request_id: &RequestId) -> Response {
    problem_response(
        StatusCode::BAD_REQUEST,
        "malformed-request",
        "request body is not the declared shape".to_owned(),
        request_id.as_str(),
    )
}

fn capacity(request_id: &RequestId) -> Response {
    problem_response(
        StatusCode::SERVICE_UNAVAILABLE,
        "dependency-unavailable",
        "upstream request capacity is exhausted".to_owned(),
        request_id.as_str(),
    )
}

/// The adjudicator client, after the read gate. Absent credential is `404` before any gate.
fn read_access(
    state: &ShellState,
    headers: &HeaderMap,
    request_id: &RequestId,
) -> Result<Arc<ConsumerClient>, Box<Response>> {
    let Some(client) = state.adjudicator_client() else {
        return Err(Box::new(identity_disabled(request_id)));
    };
    gate(state, headers, request_id)?;
    Ok(client)
}

/// The adjudicator client, after the mutation gate (bearer, or session plus CSRF token).
fn write_access(
    state: &ShellState,
    headers: &HeaderMap,
    request_id: &RequestId,
) -> Result<Arc<ConsumerClient>, Box<Response>> {
    let Some(client) = state.adjudicator_client() else {
        return Err(Box::new(identity_disabled(request_id)));
    };
    gate_mutation(state, headers, request_id)?;
    Ok(client)
}

/// Parse a declared body and validate its idempotency key as the other operator writes do.
fn parse_body<T: for<'de> Deserialize<'de>>(
    body: &[u8],
    request_id: &RequestId,
    key: impl Fn(&T) -> &str,
) -> Result<T, Box<Response>> {
    let parsed: T = serde_json::from_slice(body).map_err(|_| Box::new(malformed(request_id)))?;
    if !crate::config::valid_idempotency_key(key(&parsed)) {
        return Err(Box::new(problem_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "idempotency-key-invalid",
            "idempotency key is invalid".to_owned(),
            request_id.as_str(),
        )));
    }
    Ok(parsed)
}

fn now_unix_seconds() -> u64 {
    crate::console::now_unix_ms() / 1000
}

/// Run one adjudication write under an upstream permit and journal it.
async fn write<F, Fut>(
    state: &ShellState,
    request_id: &RequestId,
    action: &'static str,
    (journal_subject, placeholder): (&str, &'static str),
    request_id_param: Option<&str>,
    call: F,
) -> Response
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<Value, ratahq_consumer_client::Error>>,
{
    let console = state.console();
    let journal = |status: StatusCode, code: Option<String>, value: Option<&Value>| {
        // A malformed-request refusal means the coordinates themselves were not acceptable:
        // journal only fixed placeholders for it, never what the operator typed.
        let malformed = code.as_deref() == Some("malformed-request");
        let (subject, request_id_param) = if malformed {
            (placeholder, None)
        } else {
            (journal_subject, request_id_param)
        };
        console.record_management(ManagementRecord {
            action,
            subject,
            request_id_param,
            status: status.as_u16(),
            code,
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
    let Ok(_permit) = state.try_upstream_permit() else {
        journal(
            StatusCode::SERVICE_UNAVAILABLE,
            Some("dependency-unavailable".to_owned()),
            None,
        );
        return capacity(request_id);
    };
    match call().await {
        Ok(value) => {
            journal(StatusCode::OK, None, Some(&value));
            (StatusCode::OK, Json(value)).into_response()
        }
        Err(error) => {
            let (status, code, detail, retry_after) = map_client_error_with_retry(error);
            journal(status, Some(code.clone()), None);
            problem_response_with_retry(status, &code, detail, request_id.as_str(), retry_after)
        }
    }
}

async fn read<F, Fut>(state: &ShellState, request_id: &RequestId, call: F) -> Response
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<Value, ratahq_consumer_client::Error>>,
{
    let Ok(_permit) = state.try_upstream_permit() else {
        return capacity(request_id);
    };
    match call().await {
        Ok(value) => (StatusCode::OK, Json(value)).into_response(),
        Err(error) => client_error_response(error, request_id.as_str()),
    }
}

/// `GET /operator/identity`: whether the section exists, and which adjudicator it acts as.
pub async fn status(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
) -> Response {
    if let Err(refusal) = read_access(&state, &headers, &request_id) {
        return *refusal;
    }
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "adjudicator_client_id": state.adjudicator_client_id(),
        })),
    )
        .into_response()
}

pub async fn person(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath(subject): ShellPath<String>,
) -> Response {
    let client = match read_access(&state, &headers, &request_id) {
        Ok(client) => client,
        Err(refusal) => return *refusal,
    };
    read(&state, &request_id, || client.get_identity_person(&subject)).await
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
    ShellPath(subject): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    let client = match write_access(&state, &headers, &request_id) {
        Ok(client) => client,
        Err(refusal) => return *refusal,
    };
    let parsed: OpenCaseBody =
        match parse_body(&body, &request_id, |b: &OpenCaseBody| &b.idempotency_key) {
            Ok(parsed) => parsed,
            Err(refusal) => return *refusal,
        };
    let upstream = serde_json::json!({
        "created_at_unix_seconds": now_unix_seconds(),
        "case": parsed.case,
        "decision": parsed.decision,
        "reason_class": parsed.reason_class,
    });
    write(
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
    ShellPath((subject, case)): ShellPath<(String, String)>,
    ShellBody(body): ShellBody,
) -> Response {
    let client = match write_access(&state, &headers, &request_id) {
        Ok(client) => client,
        Err(refusal) => return *refusal,
    };
    let parsed: ReasonBody =
        match parse_body(&body, &request_id, |b: &ReasonBody| &b.idempotency_key) {
            Ok(parsed) => parsed,
            Err(refusal) => return *refusal,
        };
    let upstream = serde_json::json!({
        "created_at_unix_seconds": now_unix_seconds(),
        "reason_class": parsed.reason_class,
    });
    write(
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

/// Canonicalize (`compromise == false`) or record a compromise of one person.
async fn person_write(
    state: &ShellState,
    request_id: &RequestId,
    headers: &HeaderMap,
    subject: &str,
    body: &[u8],
    compromise: bool,
) -> Response {
    let client = match write_access(state, headers, request_id) {
        Ok(client) => client,
        Err(refusal) => return *refusal,
    };
    let parsed: ReasonBody = match parse_body(body, request_id, |b: &ReasonBody| &b.idempotency_key)
    {
        Ok(parsed) => parsed,
        Err(refusal) => return *refusal,
    };
    let upstream = serde_json::json!({
        "created_at_unix_seconds": now_unix_seconds(),
        "reason_class": parsed.reason_class,
    });
    let key = parsed.idempotency_key;
    if compromise {
        write(
            state,
            request_id,
            "identity-person-compromise",
            (PERSON_JOURNAL_SUBJECT, PERSON_JOURNAL_SUBJECT),
            None,
            || client.compromise_identity_person(subject, &upstream, Some(&key)),
        )
        .await
    } else {
        write(
            state,
            request_id,
            "identity-person-canonicalize",
            (PERSON_JOURNAL_SUBJECT, PERSON_JOURNAL_SUBJECT),
            None,
            || client.canonicalize_identity_person(subject, &upstream, Some(&key)),
        )
        .await
    }
}

pub async fn canonicalize(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath(subject): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    person_write(&state, &request_id, &headers, &subject, &body, false).await
}

pub async fn compromise(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath(subject): ShellPath<String>,
    ShellBody(body): ShellBody,
) -> Response {
    person_write(&state, &request_id, &headers, &subject, &body, true).await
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
    ShellBody(body): ShellBody,
) -> Response {
    let client = match write_access(&state, &headers, &request_id) {
        Ok(client) => client,
        Err(refusal) => return *refusal,
    };
    let parsed: MergeBody = match parse_body(&body, &request_id, |b: &MergeBody| &b.idempotency_key)
    {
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
    write(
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
    ShellBody(body): ShellBody,
) -> Response {
    let client = match write_access(&state, &headers, &request_id) {
        Ok(client) => client,
        Err(refusal) => return *refusal,
    };
    let parsed: SplitBody = match parse_body(&body, &request_id, |b: &SplitBody| &b.idempotency_key)
    {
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
    write(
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
    headers: &HeaderMap,
    kind: &'static str,
    proposal_id: &str,
) -> Response {
    let client = match read_access(state, headers, request_id) {
        Ok(client) => client,
        Err(refusal) => return *refusal,
    };
    read(state, request_id, || {
        client.get_identity_proposal(kind, proposal_id)
    })
    .await
}

pub async fn merge_proposal(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath(proposal_id): ShellPath<String>,
) -> Response {
    proposal(&state, &request_id, &headers, "merge", &proposal_id).await
}

pub async fn split_proposal(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath(proposal_id): ShellPath<String>,
) -> Response {
    proposal(&state, &request_id, &headers, "split", &proposal_id).await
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
    kind: &'static str,
    proposal_id: &str,
    decision: &str,
    body: &[u8],
) -> Response {
    let client = match write_access(state, headers, request_id) {
        Ok(client) => client,
        Err(refusal) => return *refusal,
    };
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
    let parsed: DecisionBody =
        match parse_body(body, request_id, |b: &DecisionBody| &b.idempotency_key) {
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
    write(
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
    ShellPath((proposal_id, decision)): ShellPath<(String, String)>,
    ShellBody(body): ShellBody,
) -> Response {
    decide(
        &state,
        &request_id,
        &headers,
        "merge",
        &proposal_id,
        &decision,
        &body,
    )
    .await
}

pub async fn decide_split(
    State(state): State<ShellState>,
    request_id: RequestId,
    headers: HeaderMap,
    ShellPath((proposal_id, decision)): ShellPath<(String, String)>,
    ShellBody(body): ShellBody,
) -> Response {
    decide(
        &state,
        &request_id,
        &headers,
        "split",
        &proposal_id,
        &decision,
        &body,
    )
    .await
}
