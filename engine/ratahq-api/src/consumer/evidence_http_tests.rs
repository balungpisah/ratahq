//! `/api/v1/evidence/records` and `/api/v1/evidence/transitions` over the in-process router.
use std::collections::BTreeSet;

use axum::http::{Request, header};

use ratahq_service::{
    ASSESSMENT_SCHEMA, AssessmentContent, AssessmentDirection, AssessmentId, AssessmentMeaning,
    AssessmentWire, ContextId, EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA, EvidenceContextRef,
    EvidenceEnvelope, EvidenceIdempotencyKey, EvidenceLifecycleTransitionContent,
    EvidenceLifecycleTransitionWire, EvidenceRecordRef, EvidenceRecordRequest,
    EvidenceRetentionPolicy, EvidenceTransitionRequest, MembershipHandle, ObservationOpportunityId,
    PortabilityDefault, ProvenanceChannel, RecordAuthorityDeclaration, RegisteredPurposeId,
    SubmittedEvidenceRecord, SubmittedProtectedReference, SubmittedProvenance, TransitionId,
    TransitionKind, UpstreamFactId, VisibilityDefault, VocabularyPackId,
};
use ratahq_tenancy::domain::{ApplicationId, TenantId};
use serde::Serialize;
use serde_json::Value;

use super::*;
use crate::{
    consumer::{MAX_COMMAND_BODY_BYTES, MAX_IN_FLIGHT_REQUESTS},
    test_support::exported,
};

const CONSUMER_APPLICATION: &str = "application-http-consumer";
const CONSUMER_CLIENT: &str = "client-http-consumer";
const CONSUMER_SEED: u8 = 12;
const RECORDS: &str = "/api/v1/evidence/records";
const TRANSITIONS: &str = "/api/v1/evidence/transitions";

struct EvidenceFixture {
    app: Router,
    state: ConsumerAppState<GatedStore>,
    gate: Arc<ReadGate>,
    consumer: String,
    manager: String,
    members: Vec<String>,
}

fn attestation_secret() -> [u8; 32] {
    core::array::from_fn(|index| (index as u8).wrapping_mul(31).wrapping_add(17))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

fn key(label: &str) -> String {
    format!("evidence_http_{label:_<18}")
}

fn local(id: &str) -> String {
    format!("{CONSUMER_APPLICATION}:{id}")
}

async fn evidence_fixture() -> EvidenceFixture {
    let gate = Arc::new(ReadGate::new());
    let mut config = crate::test_support::config(NOW);
    config.custody.evidence = ratahq_service::EvidenceCustodyMaterial {
        attestation_secret: Some(attestation_secret()),
        governor_signing_seeds: vec![],
        master_secret: None,
    };
    let mut service = crate::test_support::initialized_service_with_config_at(
        NOW,
        GatedStore {
            inner: InMemoryStore::new(),
            gate: Arc::clone(&gate),
        },
        config,
    )
    .await;
    let mut members = Vec::new();
    for subject in ["evidence-one", "evidence-two", "evidence-three"] {
        let provisioned = service
            .commit(|owner| {
                owner.provision_identity_membership(IdentityMembershipProvisioning {
                    application: CONSUMER_APPLICATION.to_owned(),
                    tenant: TENANT.to_owned(),
                    subject: subject.to_owned(),
                    participation_epoch: format!("epoch-{subject}"),
                    account_user: format!("user-{subject}"),
                })
            })
            .await
            .unwrap();
        members.push(provisioned.handle);
    }
    let clock = Arc::new(AtomicU64::new(NOW));
    let ledger_clock = Arc::clone(&clock);
    service.set_evidence_clock(Arc::new(move || ledger_clock.load(Ordering::SeqCst)));
    let state =
        ConsumerAppState::for_test(service, PUBLIC_ISSUER, clock, SERVICE_LOCK_WAIT).unwrap();
    let app = consumer_router(state.clone());
    let manager = exchange_token(&app, NOW).await;
    let (status, _, body) = send(
        &app,
        command_request(
            "/api/v1/management/applications",
            json!({"created_at_unix_seconds": NOW, "application_id": CONSUMER_APPLICATION}),
            &manager,
            "evidence-http-onboarding",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, _, body) = send(
        &app,
        request(
            "POST",
            "/api/v1/token",
            json!({
                "client_id": CONSUMER_CLIENT,
                "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
                "client_assertion": assertion(CONSUMER_CLIENT, "consumer-http-key", CONSUMER_SEED, NOW, 120),
            })
            .to_string(),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    EvidenceFixture {
        app,
        state,
        gate,
        consumer: body["access_token"].as_str().unwrap().to_owned(),
        manager,
        members,
    }
}

fn sign<C: Serialize>(content: &C, seed: u8) -> (String, String, String) {
    let bytes = serde_json::to_vec(content).unwrap();
    let signature = SigningKey::from_bytes(&[seed; 32]).sign(&bytes).to_bytes();
    (digest(&signature), digest(&bytes), hex(&signature))
}

fn envelope(actor: &str, delivery: &str) -> EvidenceEnvelope {
    EvidenceEnvelope {
        tenant_id: TenantId::new(TENANT).unwrap(),
        application_id: ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
        actor_handle: MembershipHandle::new(actor).unwrap(),
        idempotency_key: EvidenceIdempotencyKey::new(delivery).unwrap(),
        key_epoch: 1,
        contexts: BTreeSet::from([EvidenceContextRef {
            context_id: ContextId::new("context-1").unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            vocabulary_pack_version: 1,
        }]),
        visibility: VisibilityDefault::PurposeBoundRecipient,
        portability: PortabilityDefault::PortablePassportEvidence,
        occurred_at: NOW - 60,
        expires_at: NOW + 86_400,
    }
}

fn assessment_with(
    id: &str,
    actor: &str,
    subject: &str,
    delivery: &str,
    seed: u8,
) -> EvidenceRecordRequest {
    let content = AssessmentContent {
        assessment_id: AssessmentId::new(id).unwrap(),
        envelope: envelope(actor, delivery),
        subject_handle: MembershipHandle::new(subject).unwrap(),
        meaning: AssessmentMeaning::Observation,
        direction: AssessmentDirection::Favorable,
        upstream_fact: UpstreamFactId::new(local("fact-1")).unwrap(),
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&content, seed);
    EvidenceRecordRequest {
        record: SubmittedEvidenceRecord::Assessment {
            wire: AssessmentWire {
                schema_version: ASSESSMENT_SCHEMA.to_owned(),
                content,
                signature_sha256,
                content_digest,
            },
        },
        signature_hex,
        provenance: SubmittedProvenance {
            channel: ProvenanceChannel::ConsumerDeclaration,
            observation_opportunity_id: ObservationOpportunityId::new("opportunity-1").unwrap(),
        },
        authority: RecordAuthorityDeclaration {
            purposes: BTreeSet::from([RegisteredPurposeId::new("moderation").unwrap()]),
            conflicts: BTreeSet::new(),
            independence_dependencies: BTreeSet::new(),
        },
        protected_references: vec![SubmittedProtectedReference {
            content_sha256: digest(b"platform-held content"),
        }],
        retention: EvidenceRetentionPolicy::RetainedUntilExpiry,
    }
}

fn assessment(fixture: &EvidenceFixture, id: &str, delivery: &str) -> EvidenceRecordRequest {
    assessment_with(
        &local(id),
        &fixture.members[0],
        &fixture.members[1],
        delivery,
        CONSUMER_SEED,
    )
}

fn withdrawal(
    actor: &str,
    target: &Value,
    predecessor: &str,
    transition: &str,
    delivery: &str,
) -> EvidenceTransitionRequest {
    let content = EvidenceLifecycleTransitionContent {
        transition_id: TransitionId::new(local(transition)).unwrap(),
        actor_handle: MembershipHandle::new(actor).unwrap(),
        idempotency_key: EvidenceIdempotencyKey::new(delivery).unwrap(),
        key_epoch: 1,
        target: serde_json::from_value::<EvidenceRecordRef>(target.clone()).unwrap(),
        kind: TransitionKind::Withdrawal,
        predecessor_digest: predecessor.to_owned(),
        justification: None,
        successor: None,
        occurred_at: NOW - 10,
        expires_at: NOW + 3_600,
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&content, CONSUMER_SEED);
    EvidenceTransitionRequest {
        transition: EvidenceLifecycleTransitionWire {
            schema_version: EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA.to_owned(),
            content,
            signature_sha256,
            content_digest,
        },
        signature_hex,
        provenance: SubmittedProvenance {
            channel: ProvenanceChannel::ConsumerDeclaration,
            observation_opportunity_id: ObservationOpportunityId::new("opportunity-2").unwrap(),
        },
    }
}

fn evidence_request(path: &str, body: &impl Serialize, token: &str, key: &str) -> Request<Body> {
    command_request(path, serde_json::to_value(body).unwrap(), token, key)
}

async fn post_record(
    fixture: &EvidenceFixture,
    body: &EvidenceRecordRequest,
    delivery: &str,
) -> (StatusCode, Value) {
    let (status, _, body) = send(
        &fixture.app,
        evidence_request(RECORDS, body, &fixture.consumer, delivery),
    )
    .await;
    (status, body)
}

fn assessment_digest(request: &EvidenceRecordRequest) -> String {
    match &request.record {
        SubmittedEvidenceRecord::Assessment { wire } => wire.content_digest.clone(),
        _ => unreachable!(),
    }
}

#[tokio::test]
async fn record_and_transition_answer_their_exact_receipts() {
    let fixture = evidence_fixture().await;
    let delivery = key("record");
    let record = assessment(&fixture, "assessment-1", &delivery);
    let record_digest = assessment_digest(&record);
    let expected = |outcome: &str| {
        json!({"result": {
            "record": {"kind": "assessment", "id": local("assessment-1")},
            "content_digest": record_digest,
            "outcome": outcome,
            "ingested_at_unix_seconds": NOW,
        }})
    };
    let (status, body) = post_record(&fixture, &record, &delivery).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, expected("accepted"));
    let (status, body) = post_record(&fixture, &record, &delivery).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, expected("duplicate-delivery"));

    let transition_delivery = key("withdraw");
    let target = json!({"kind": "assessment", "id": local("assessment-1")});
    let transition = withdrawal(
        &fixture.members[0],
        &target,
        &record_digest,
        "withdraw-1",
        &transition_delivery,
    );
    let transition_digest = transition.transition.content_digest.clone();
    let (status, _, body) = send(
        &fixture.app,
        evidence_request(
            TRANSITIONS,
            &transition,
            &fixture.consumer,
            &transition_delivery,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        json!({"result": {
            "transition_id": local("withdraw-1"),
            "record": target,
            "content_digest": transition_digest,
            "outcome": "accepted",
            "lifecycle_status": "withdrawn",
            "ingested_at_unix_seconds": NOW,
        }})
    );
}

#[tokio::test]
async fn evidence_intake_is_counted_by_kind_and_outcome() {
    let series = |kind: &str, outcome: &str| {
        exported(&format!(
            "ratahq_evidence_intake_total{{kind=\"{kind}\",outcome=\"{outcome}\"}}"
        ))
    };
    let fixture = evidence_fixture().await;
    let delivery = key("counted");
    let record = assessment(&fixture, "counted", &delivery);
    let before = ["accepted", "replayed", "refused"].map(|outcome| series("record", outcome));
    for _ in 0..3 {
        let (status, body) = post_record(&fixture, &record, &delivery).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    // Refused by the service, and refused before the handler runs.
    let (status, _) = post_record(&fixture, &record, &key("other")).await;
    assert!(status.is_client_error());
    let (status, _, _) = send(
        &fixture.app,
        request("POST", RECORDS, "{", Some(&fixture.consumer)),
    )
    .await;
    assert!(status.is_client_error());
    assert!(series("record", "accepted") > before[0]);
    assert!(series("record", "replayed") >= before[1] + 2);
    assert!(series("record", "refused") >= before[2] + 2);

    let before = ["accepted", "refused"].map(|outcome| series("transition", outcome));
    let delivery = key("counted-withdraw");
    let transition = withdrawal(
        &fixture.members[0],
        &json!({"kind": "assessment", "id": local("counted")}),
        &assessment_digest(&record),
        "counted-withdraw",
        &delivery,
    );
    for (presented, accepted) in [(&key("other-withdraw"), false), (&delivery, true)] {
        let (status, _, body) = send(
            &fixture.app,
            evidence_request(TRANSITIONS, &transition, &fixture.consumer, presented),
        )
        .await;
        assert_eq!(status.is_success(), accepted, "{body}");
    }
    assert!(series("transition", "accepted") > before[0]);
    assert!(series("transition", "refused") > before[1]);
}

#[tokio::test]
async fn evidence_routes_take_exactly_one_matching_idempotency_key() {
    let fixture = evidence_fixture().await;
    let delivery = key("header");
    let record = assessment(&fixture, "assessment-1", &delivery);
    let transition = withdrawal(
        &fixture.members[0],
        &json!({"kind": "assessment", "id": local("assessment-1")}),
        &assessment_digest(&record),
        "withdraw-1",
        &key("transition-header"),
    );
    for (path, body, wire_key) in [
        (
            RECORDS,
            serde_json::to_value(&record).unwrap(),
            delivery.clone(),
        ),
        (
            TRANSITIONS,
            serde_json::to_value(&transition).unwrap(),
            key("transition-header"),
        ),
    ] {
        let missing = request("POST", path, body.to_string(), Some(&fixture.consumer));
        let (status, _, problem) = send(&fixture.app, missing).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{problem}");
        assert_eq!(problem["code"], "malformed-request");

        let mut duplicated = command_request(path, body.clone(), &fixture.consumer, &wire_key);
        duplicated
            .headers_mut()
            .append("idempotency-key", wire_key.parse().unwrap());
        let (status, _, problem) = send(&fixture.app, duplicated).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{problem}");
        assert_eq!(problem["code"], "malformed-request");

        let mismatched = command_request(path, body, &fixture.consumer, &key("another-key"));
        let (status, _, problem) = send(&fixture.app, mismatched).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{problem}");
        assert_eq!(problem["code"], "malformed-request");
        assert!(
            problem["detail"]
                .as_str()
                .unwrap()
                .contains("Idempotency-Key"),
            "{problem}"
        );
    }
    assert_eq!(fixture.gate.evidence_writes.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn evidence_routes_refuse_unknown_fields_and_oversized_bodies() {
    let fixture = evidence_fixture().await;
    let delivery = key("strict");
    let record = serde_json::to_value(assessment(&fixture, "assessment-1", &delivery)).unwrap();
    let mut top = record.clone();
    top["source_application_id"] = json!(CONSUMER_APPLICATION);
    let mut tagged = record.clone();
    tagged["record"]["extra"] = json!(true);
    let mut provenance = record.clone();
    provenance["provenance"]["source_application_id"] = json!("application-elsewhere");
    let mut reference = record.clone();
    reference["protected_references"][0]["custodian_application_id"] = json!("elsewhere");
    for body in [top, tagged, provenance, reference] {
        let (status, _, problem) = send(
            &fixture.app,
            command_request(RECORDS, body, &fixture.consumer, &delivery),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{problem}");
        assert_eq!(problem["code"], "malformed-request");
    }
    let oversized = format!(r#"{{"padding":"{}"}}"#, "x".repeat(MAX_COMMAND_BODY_BYTES));
    for path in [RECORDS, TRANSITIONS] {
        let mut oversized_request =
            request("POST", path, oversized.clone(), Some(&fixture.consumer));
        oversized_request
            .headers_mut()
            .insert("idempotency-key", delivery.parse().unwrap());
        let (status, _, problem) = send(&fixture.app, oversized_request).await;
        assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{problem}");
        assert_eq!(problem["code"], "payload-too-large");
    }
    assert_eq!(fixture.gate.evidence_writes.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn evidence_routes_require_the_submission_scope() {
    let fixture = evidence_fixture().await;
    let delivery = key("scope");
    let record = assessment(&fixture, "assessment-1", &delivery);
    let (status, _, problem) = send(
        &fixture.app,
        evidence_request(RECORDS, &record, &fixture.manager, &delivery),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{problem}");
    assert_eq!(problem["code"], "access_token_scope_insufficient");
    let mut anonymous = evidence_request(RECORDS, &record, &fixture.consumer, &delivery);
    anonymous.headers_mut().remove(header::AUTHORIZATION);
    let (status, _, problem) = send(&fixture.app, anonymous).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{problem}");
    assert_eq!(problem["code"], "invalid-token");
    assert_eq!(fixture.gate.evidence_writes.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn every_evidence_problem_code_is_reachable_with_its_registered_status() {
    let fixture = evidence_fixture().await;
    let (one, two, three) = (
        &fixture.members[0],
        &fixture.members[1],
        &fixture.members[2],
    );
    let delivery = key("stored");
    let stored = assessment(&fixture, "stored", &delivery);
    let (status, body) = post_record(&fixture, &stored, &delivery).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let stored_target = json!({"kind": "assessment", "id": local("stored")});

    let mut cases: Vec<(&str, Value)> = Vec::new();
    let mut record_case = |code, body: EvidenceRecordRequest, delivery: String| {
        cases.push((
            code,
            json!({"path": RECORDS, "body": body, "key": delivery}),
        ));
    };
    let invalid = key("self-directed");
    record_case(
        "evidence-record-invalid",
        assessment_with(&local("self"), one, one, &invalid, CONSUMER_SEED),
        invalid,
    );
    let forged = key("forged");
    record_case(
        "evidence-signature-refused",
        assessment_with(&local("forged"), one, two, &forged, 99),
        forged,
    );
    let outside = key("outside");
    record_case(
        "evidence-scope-refused",
        assessment_with("elsewhere:assessment", one, two, &outside, CONSUMER_SEED),
        outside,
    );
    let reused = key("reused-identity");
    record_case(
        "evidence-record-conflict",
        assessment_with(&local("stored"), one, three, &reused, CONSUMER_SEED),
        reused,
    );
    let mut transition_case = |code, body: EvidenceTransitionRequest| {
        let delivery = body.transition.content.idempotency_key.as_str().to_owned();
        cases.push((
            code,
            json!({"path": TRANSITIONS, "body": body, "key": delivery}),
        ));
    };
    transition_case(
        "evidence-record-not-found",
        withdrawal(
            one,
            &json!({"kind": "assessment", "id": local("absent")}),
            &digest(b"absent"),
            "withdraw-absent",
            &key("absent"),
        ),
    );
    transition_case(
        "evidence-transition-forbidden",
        withdrawal(
            two,
            &stored_target,
            &assessment_digest(&stored),
            "withdraw-other",
            &key("other-actor"),
        ),
    );
    for (code, case) in cases {
        let request = command_request(
            case["path"].as_str().unwrap(),
            case["body"].clone(),
            &fixture.consumer,
            case["key"].as_str().unwrap(),
        );
        assert_problem(&fixture.app, request, code).await;
    }

    fixture
        .gate
        .fail_evidence_writes
        .store(true, Ordering::SeqCst);
    let failing = key("unavailable");
    assert_problem(
        &fixture.app,
        evidence_request(
            RECORDS,
            &assessment(&fixture, "unavailable", &failing),
            &fixture.consumer,
            &failing,
        ),
        "evidence-unavailable",
    )
    .await;
    fixture
        .gate
        .fail_evidence_writes
        .store(false, Ordering::SeqCst);
    let (status, body) = post_record(
        &fixture,
        &assessment(&fixture, "unavailable", &failing),
        &failing,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["result"]["outcome"], "accepted");
}

async fn assert_problem(app: &Router, request: Request<Body>, code: &str) {
    let (status, headers, problem) = send(app, request).await;
    let registered = ratahq_contract::problem::canonical_status(code).unwrap();
    assert_eq!(status.as_u16(), registered, "{code}: {problem}");
    assert_eq!(problem["code"], code, "{problem}");
    assert_eq!(problem["status"], registered, "{problem}");
    assert_eq!(
        headers[header::CONTENT_TYPE],
        "application/problem+json",
        "{code}"
    );
}

#[tokio::test]
async fn client_disconnect_after_the_body_is_read_does_not_cancel_the_write() {
    let fixture = evidence_fixture().await;
    let delivery = key("disconnect");
    let record = assessment(&fixture, "disconnect", &delivery);
    fixture
        .gate
        .gate_evidence_writes
        .store(true, Ordering::SeqCst);
    let caller = tokio::spawn({
        let app = fixture.app.clone();
        let request = evidence_request(RECORDS, &record, &fixture.consumer, &delivery);
        async move { send(&app, request).await }
    });
    fixture.gate.wait_for_reads(1).await;
    caller.abort();
    assert!(caller.await.unwrap_err().is_cancelled());
    assert_eq!(
        fixture.state.in_flight_permits().available_permits(),
        MAX_IN_FLIGHT_REQUESTS - 1,
        "the abandoned write still holds its admission"
    );
    assert_eq!(fixture.gate.evidence_writes.load(Ordering::SeqCst), 0);
    fixture
        .gate
        .gate_evidence_writes
        .store(false, Ordering::SeqCst);
    fixture.gate.release.add_permits(1);
    tokio::time::timeout(DEADLINE, async {
        while fixture.state.in_flight_permits().available_permits() != MAX_IN_FLIGHT_REQUESTS {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(fixture.gate.evidence_writes.load(Ordering::SeqCst), 1);
    let (status, body) = post_record(&fixture, &record, &delivery).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["result"]["outcome"], "duplicate-delivery");
    assert_eq!(fixture.gate.evidence_writes.load(Ordering::SeqCst), 1);
}
