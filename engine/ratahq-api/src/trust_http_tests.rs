//! `POST /api/v1/passport/trust-opinion` over the in-process router: exact bodies for a
//! published and two abstaining opinions, strict JSON, authentication and scope.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    collections::BTreeSet,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use ed25519_dalek::{Signer, SigningKey};
use ratahq_service::{
    ASSESSMENT_SCHEMA, AssessmentContent, AssessmentDirection, AssessmentId, AssessmentMeaning,
    AssessmentWire, CANONICAL_CONTINUITY_ROSTER_SCHEMA, CanonicalContinuityRosterContent,
    CanonicalContinuityRosterWire, ContextId, ContinuityDisposition, ContinuityEntry,
    ControlGroupId, EvidenceContextRef, EvidenceEnvelope, EvidenceIdempotencyKey,
    EvidenceKeyRegistry, EvidenceRecordRequest, EvidenceRetentionPolicy,
    IdentityMembershipProvisioning, MembershipHandle, OUTCOME_SCHEMA, ObservationOpportunityId,
    OutcomeContent, OutcomeId, OutcomeTypeId, OutcomeWire, PersistedService, PortabilityDefault,
    ProvenanceChannel, RESOLUTION_SCHEMA, RecordAuthorityDeclaration, RegisteredPurposeId,
    ResolutionBearing, ResolutionContent, ResolutionId, ResolutionWire, SubmittedEvidenceRecord,
    SubmittedProtectedReference, SubmittedProvenance, TRUST_RELEASE_SCHEMA, TrustRelease,
    TrustReleaseContent, UpstreamFactId, VisibilityDefault, VocabularyPackId,
    publish_continuity_roster,
};
use ratahq_store::{EvidenceV2Store, InMemoryStore};
use ratahq_tenancy::domain::{ApplicationId, TenantId};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{
    consumer::{ConsumerAppState, SERVICE_LOCK_WAIT, consumer_router},
    test_support::{
        PUBLIC_ISSUER, TENANT, assertion, command_request, config, exchange_token,
        initialized_service_with_config_at, request, send,
    },
};

const NOW: u64 = 1_700_000_000;
const APPLICATION: &str = "application-http-consumer";
const CLIENT: &str = "client-http-consumer";
const CLIENT_SEED: u8 = 12;
const CONTEXT: &str = "context-http-trust";
const GOVERNOR_SEED: [u8; 32] = [77; 32];
const GRANT: &str = "owner-grant-trust-http-1";
const RECIPIENT: &str = "recipient-http-trust";
const PATH: &str = "/api/v1/passport/trust-opinion";

fn attestation_secret() -> [u8; 32] {
    core::array::from_fn(|index| (index as u8).wrapping_mul(31).wrapping_add(17))
}

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn governor() -> SigningKey {
    SigningKey::from_bytes(&GOVERNOR_SEED)
}

fn tenant() -> TenantId {
    TenantId::new(TENANT).unwrap()
}

fn local(id: &str) -> String {
    format!("{APPLICATION}:{id}")
}

fn delivery(id: &str) -> String {
    format!("trust_http_{:_<16}", id.replace('-', "_"))
}

fn service_config(releases: Vec<TrustRelease>) -> ratahq_service::ServiceConfig {
    let mut config = config(NOW);
    config.custody.evidence = ratahq_service::EvidenceCustodyMaterial {
        attestation_secret: Some(attestation_secret()),
        governor_signing_seeds: vec![ratahq_service::GovernorSeedMaterial {
            tenant_id: tenant(),
            seed: GOVERNOR_SEED,
        }],
    };
    config.contextual_evidence.trust_releases = releases;
    config
}

/// The worked-vector parameters of `docs/plans/2026-11-10-trust-math-v2.md` §9, no decay.
fn parameters() -> Value {
    let disabled = json!({"kind": "disabled"});
    json!({
        "restart": "1/2", "decay": "1", "depth": 2, "prior_weight": "2", "base_rate": "1/2",
        "judge_prior": "1/2", "judge_prior_weight": "2",
        "class_weights": {"outcome-verified": "1", "activity-attested": "1", "vouch": "1",
            "hearsay": "1", "interaction": "1"},
        "endorsement_weight": "1",
        "time_decay": {"outcome-verified": disabled, "activity-attested": disabled,
            "vouch": disabled, "hearsay": disabled, "interaction": disabled},
        "endorsement_decay": disabled,
        "area_mapping": [],
        "pair_cap": "1000000",
        "budgets": {"independent": "1", "common_control": "1", "provisional": "1"},
        "clip_cap": "1", "anchor_quorum": 1, "publication_floor": "0",
        "bands": {"weak": "1/2", "moderate": "2", "strong": "8"},
        "lower_tail": "1/20", "decimal_places": 4, "quantile_series_terms": 4096,
        "ceilings": {"members": 1000, "atoms": 1000, "edges": 1000, "seed_groups": 8}
    })
}

/// The worked vector's resolutions are the anchor's and the target's, so both verify.
fn signed_release(anchor: &str, target: &str) -> TrustRelease {
    let content: TrustReleaseContent = serde_json::from_value(json!({
        "tenant_id": TENANT,
        "application_id": APPLICATION,
        "context_id": CONTEXT,
        "parameters": parameters(),
        "anchors": [{"membership_handle": anchor, "anchor_group": "anchor-group-0", "raw_weight": "1"}],
        "verifiers": [anchor, target],
        "effective_at_unix_seconds": NOW - 1_000,
        "expires_at_unix_seconds": NOW + 1_000,
    }))
    .unwrap();
    let bytes = serde_json::to_vec(&content).unwrap();
    let signature = governor().sign(&bytes).to_bytes();
    TrustRelease {
        schema_version: TRUST_RELEASE_SCHEMA.to_owned(),
        content,
        content_digest: digest(&bytes),
        signature_sha256: digest(&signature),
        signature_hex: hex(&signature),
    }
}

struct Fixture {
    app: Router,
    store: InMemoryStore,
    consumer: String,
    manager: String,
    /// anchor, referee, target, other, silent.
    members: [String; 5],
    release: TrustRelease,
}

fn envelope(actor: &str, id: &str, occurred_at: u64) -> EvidenceEnvelope {
    EvidenceEnvelope {
        tenant_id: tenant(),
        application_id: ApplicationId::new(APPLICATION).unwrap(),
        actor_handle: MembershipHandle::new(actor).unwrap(),
        idempotency_key: EvidenceIdempotencyKey::new(delivery(id)).unwrap(),
        key_epoch: 1,
        contexts: BTreeSet::from([EvidenceContextRef {
            context_id: ContextId::new(CONTEXT).unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            vocabulary_pack_version: 1,
        }]),
        visibility: VisibilityDefault::PurposeBoundRecipient,
        portability: PortabilityDefault::PortablePassportEvidence,
        occurred_at,
        expires_at: NOW + 86_400,
    }
}

fn sign<C: Serialize>(content: &C) -> (String, String, String) {
    let bytes = serde_json::to_vec(content).unwrap();
    let signature = SigningKey::from_bytes(&[CLIENT_SEED; 32])
        .sign(&bytes)
        .to_bytes();
    (digest(&signature), digest(&bytes), hex(&signature))
}

fn submission(record: SubmittedEvidenceRecord, signature_hex: String) -> EvidenceRecordRequest {
    EvidenceRecordRequest {
        record,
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

fn assessment(
    id: &str,
    (actor, subject): (&str, &str),
    meaning: AssessmentMeaning,
    direction: AssessmentDirection,
) -> (String, EvidenceRecordRequest) {
    let content = AssessmentContent {
        assessment_id: AssessmentId::new(local(id)).unwrap(),
        envelope: envelope(actor, id, NOW - 500),
        subject_handle: MembershipHandle::new(subject).unwrap(),
        meaning,
        direction,
        upstream_fact: UpstreamFactId::new(local(&format!("fact-{id}"))).unwrap(),
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&content);
    (
        delivery(id),
        submission(
            SubmittedEvidenceRecord::Assessment {
                wire: AssessmentWire {
                    schema_version: ASSESSMENT_SCHEMA.to_owned(),
                    content,
                    signature_sha256,
                    content_digest,
                },
            },
            signature_hex,
        ),
    )
}

/// An outcome by `actor` about `subject` for `assessed`, and a resolution by `resolver`.
fn verified(
    case: &str,
    (actor, subject, resolver): (&str, &str, &str),
    bearing: ResolutionBearing,
) -> Vec<(String, EvidenceRecordRequest)> {
    let outcome = OutcomeContent {
        outcome_id: OutcomeId::new(local(&format!("o-{case}"))).unwrap(),
        envelope: envelope(actor, &format!("o-{case}"), NOW - 490),
        subject_handle: MembershipHandle::new(subject).unwrap(),
        outcome_type: OutcomeTypeId::new("delivered").unwrap(),
        upstream_fact: UpstreamFactId::new(local(&format!("fact-{case}"))).unwrap(),
        assessed_record: Some(AssessmentId::new(local(case)).unwrap()),
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&outcome);
    let outcome = (
        delivery(&format!("o-{case}")),
        submission(
            SubmittedEvidenceRecord::Outcome {
                wire: OutcomeWire {
                    schema_version: OUTCOME_SCHEMA.to_owned(),
                    content: outcome,
                    signature_sha256,
                    content_digest,
                },
            },
            signature_hex,
        ),
    );
    let resolution = ResolutionContent {
        resolution_id: ResolutionId::new(local(&format!("res-{case}"))).unwrap(),
        envelope: envelope(resolver, &format!("res-{case}"), NOW - 480),
        assessment_id: AssessmentId::new(local(case)).unwrap(),
        outcome_id: OutcomeId::new(local(&format!("o-{case}"))).unwrap(),
        bearing,
        finding_justification: "independent finding".to_owned(),
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&resolution);
    let resolution = (
        delivery(&format!("res-{case}")),
        submission(
            SubmittedEvidenceRecord::Resolution {
                wire: ResolutionWire {
                    schema_version: RESOLUTION_SCHEMA.to_owned(),
                    content: resolution,
                    signature_sha256,
                    content_digest,
                },
            },
            signature_hex,
        ),
    );
    vec![outcome, resolution]
}

/// The worked vector (`docs/plans/2026-11-10-trust-math-v2.md` §9) as ledger records.
fn worked_vector(members: &[String; 5]) -> Vec<(String, EvidenceRecordRequest)> {
    use AssessmentDirection::{Adverse, Favorable};
    use AssessmentMeaning::{InferredCapability, Observation};
    let [a, r, t, x, _] = members.each_ref().map(String::as_str);
    let mut records = vec![
        assessment("a-r-1", (a, r), InferredCapability, Favorable),
        assessment("a-r-2", (a, r), Observation, Favorable),
    ];
    records.extend(verified(
        "a-r-2",
        (x, r, t),
        ResolutionBearing::Corroborates,
    ));
    records.extend([
        assessment("r-t-1", (r, t), InferredCapability, Favorable),
        assessment("r-t-2", (r, t), InferredCapability, Favorable),
        assessment("r-t-3", (r, t), Observation, Favorable),
        assessment("r-t-4", (r, t), InferredCapability, Adverse),
    ]);
    for (case, bearing) in [
        ("case-1", ResolutionBearing::Corroborates),
        ("case-2", ResolutionBearing::Corroborates),
        ("case-3", ResolutionBearing::Corroborates),
        ("case-4", ResolutionBearing::Contradicts),
    ] {
        records.push(assessment(case, (r, x), Observation, Favorable));
        records.extend(verified(case, (t, x, a), bearing));
    }
    records
}

async fn router(service: PersistedService<InMemoryStore>) -> Router {
    let mut service = service;
    let clock = Arc::new(AtomicU64::new(NOW));
    let ledger_clock = Arc::clone(&clock);
    service.set_evidence_clock(Arc::new(move || ledger_clock.load(Ordering::SeqCst)));
    consumer_router(
        ConsumerAppState::for_test(service, PUBLIC_ISSUER, clock, SERVICE_LOCK_WAIT).unwrap(),
    )
}

async fn publish_roster(store: &InMemoryStore, members: &[String]) {
    let content = CanonicalContinuityRosterContent {
        tenant_id: tenant(),
        roster_version: 1,
        entries: members
            .iter()
            .enumerate()
            .map(|(index, handle)| ContinuityEntry {
                membership_handle: MembershipHandle::new(handle.as_str()).unwrap(),
                control_group_id: ControlGroupId::new(format!("control-{index}")).unwrap(),
                disposition: ContinuityDisposition::Established,
            })
            .collect(),
    };
    let bytes = serde_json::to_vec(&content).unwrap();
    let signature = governor().sign(&bytes).to_bytes();
    let mut keys = EvidenceKeyRegistry::new();
    keys.establish_attestation_secret(attestation_secret())
        .unwrap();
    keys.establish_continuity_governor(tenant(), governor().verifying_key().to_bytes())
        .unwrap();
    publish_continuity_roster(
        store,
        &keys,
        CanonicalContinuityRosterWire {
            schema_version: CANONICAL_CONTINUITY_ROSTER_SCHEMA.to_owned(),
            content_digest: digest(&bytes),
            content,
            signature_sha256: digest(&signature),
        },
        &hex(&signature),
    )
    .await
    .unwrap();
}

async fn fixture() -> Fixture {
    let store = InMemoryStore::new();
    let mut service =
        initialized_service_with_config_at(NOW, store.clone(), service_config(Vec::new())).await;
    let mut handles = Vec::new();
    for subject in ["anchor", "referee", "target", "other", "silent"] {
        let provisioned = service
            .commit(|owner| {
                owner.provision_identity_membership(IdentityMembershipProvisioning {
                    application: APPLICATION.to_owned(),
                    tenant: TENANT.to_owned(),
                    subject: format!("trust-{subject}"),
                    participation_epoch: format!("epoch-trust-{subject}"),
                    account_user: format!("user-trust-{subject}"),
                })
            })
            .await
            .unwrap();
        handles.push(provisioned.handle);
    }
    let members: [String; 5] = handles.try_into().unwrap();
    publish_roster(&store, &members).await;
    let app = router(service).await;
    let manager = exchange_token(&app, NOW).await;
    let (status, _, body) = send(
        &app,
        command_request(
            "/api/v1/management/applications",
            json!({"created_at_unix_seconds": NOW, "application_id": APPLICATION}),
            &manager,
            "trust-http-onboarding-key-1",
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
                "client_id": CLIENT,
                "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
                "client_assertion": assertion(CLIENT, "consumer-http-key", CLIENT_SEED, NOW, 120),
            })
            .to_string(),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let consumer = body["access_token"].as_str().unwrap().to_owned();
    for (key, record) in worked_vector(&members) {
        let (status, _, body) = send(
            &app,
            command_request(
                "/api/v1/evidence/records",
                serde_json::to_value(&record).unwrap(),
                &consumer,
                &key,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    for (subject, grant) in [
        (&members[2], GRANT),
        (&members[4], "owner-grant-trust-http-2"),
    ] {
        let mut grant_request = command_request(
            "/api/v1/passport/grants",
            json!({
                "subject": subject,
                "purpose": "standing_evidence",
                "recipient": RECIPIENT,
                "period_starts_at_unix_seconds": NOW - 1_000,
                "period_ends_at_unix_seconds": NOW + 1_000,
                "expected_consent_revision": 0,
            }),
            &consumer,
            &delivery(grant),
        );
        grant_request
            .headers_mut()
            .insert("owner-presentation-grant-id", grant.parse().unwrap());
        let (status, _, body) = send(&app, grant_request).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    drop(app);
    let release = signed_release(&members[0], &members[2]);
    let service = PersistedService::start(service_config(vec![release.clone()]), store.clone())
        .await
        .unwrap();
    Fixture {
        app: router(service).await,
        store,
        consumer,
        manager,
        members,
        release,
    }
}

fn body(fixture: &Fixture, subject: &str, view: Option<&str>, context: &str) -> Value {
    let mut body = json!({
        "subject": subject,
        "context_id": context,
        "view": if view.is_some() { "personal" } else { "community" },
        "owner_presentation_grant_id": if subject == fixture.members[4] { "owner-grant-trust-http-2" } else { GRANT },
        "purpose": "standing_evidence",
        "recipient": RECIPIENT,
        "period": {"starts_at_unix_seconds": NOW - 1_000, "ends_at_unix_seconds": NOW + 1_000},
        "explain": true,
    });
    if let Some(viewer) = view {
        body["viewer"] = json!(viewer);
    }
    body
}

fn post(token: Option<&str>, body: &Value) -> Request<Body> {
    request("POST", PATH, body.to_string(), token)
}

async fn head(store: &InMemoryStore) -> u64 {
    store.tenant_journal_head(TENANT).await.unwrap()
}

#[tokio::test]
async fn a_published_opinion_answers_its_exact_body() {
    let fixture = fixture().await;
    let [anchor, referee, target, ..] = &fixture.members;
    let (status, headers, answer) = send(
        &fixture.app,
        post(
            Some(&fixture.consumer),
            &body(&fixture, target, None, CONTEXT),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(headers[header::CONTENT_TYPE], "application/json");
    let parameters = serde_json::to_vec(&fixture.release.content.parameters).unwrap();
    assert_eq!(
        answer,
        json!({"result": {
            "subject": target,
            "area": CONTEXT,
            "view": "community",
            "favourable": "0.4999",
            "unfavourable": "0.1667",
            "evidence": "0.6666",
            "expected": "0.5624",
            "lower_bound": "0.1198",
            "uncertainty": "0.7501",
            "band": "weak",
            "contributing_referees": 1,
            "distinct_dependencies": 4,
            "abstentions": [],
            "disputed_excluded": 0,
            "lineage": {
                "method_id": "ratahq-evidence-flow-trust/1",
                "release_digest": fixture.release.content_digest,
                "parameter_digest": digest(&parameters),
                "evidence_journal_head": head(&fixture.store).await,
            },
            "explanation": {
                "referees": [{
                    "member": referee,
                    "referee_weight": "0.1666",
                    "weight": "0.6666",
                    "evidence": [
                        {"class": "activity-attested", "polarity": "favourable", "amount": "1.0000"},
                        {"class": "vouch", "polarity": "favourable", "amount": "2.0000"},
                        {"class": "vouch", "polarity": "unfavourable", "amount": "1.0000"},
                    ],
                    "path": {"members": [anchor, referee], "mass": "0.0833"},
                }],
                "omitted": 0,
            },
        }})
    );
}

#[tokio::test]
async fn abstaining_opinions_carry_no_numbers() {
    let fixture = fixture().await;
    let [_, _, target, _, silent] = &fixture.members;
    let (status, _, unreleased) = send(
        &fixture.app,
        post(
            Some(&fixture.consumer),
            &body(&fixture, target, None, "context-http-unreleased"),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{unreleased}");
    assert_eq!(
        unreleased,
        json!({"result": {
            "subject": target,
            "area": "context-http-unreleased",
            "view": "community",
            "abstentions": ["release-unavailable"],
            "lineage": {"method_id": "ratahq-evidence-flow-trust/1"},
        }})
    );

    let (status, _, unreachable) = send(
        &fixture.app,
        post(
            Some(&fixture.consumer),
            &body(&fixture, target, Some(silent), CONTEXT),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{unreachable}");
    let parameters = serde_json::to_vec(&fixture.release.content.parameters).unwrap();
    assert_eq!(
        unreachable,
        json!({"result": {
            "subject": target,
            "area": CONTEXT,
            "view": "personal",
            "viewer": silent,
            "contributing_referees": 0,
            "distinct_dependencies": 0,
            "abstentions": ["no-reachable-referee"],
            "disputed_excluded": 0,
            "lineage": {
                "method_id": "ratahq-evidence-flow-trust/1",
                "release_digest": fixture.release.content_digest,
                "parameter_digest": digest(&parameters),
                "evidence_journal_head": head(&fixture.store).await,
            },
            "explanation": {
                "withheld_because": ["no-reachable-referee"],
                "referees": [],
                "omitted": 0,
            },
        }})
    );

    let (status, _, no_evidence) = send(
        &fixture.app,
        post(
            Some(&fixture.consumer),
            &body(&fixture, silent, None, CONTEXT),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{no_evidence}");
    assert_eq!(no_evidence["result"]["abstentions"], json!(["no-evidence"]));
    for withheld in [
        "favourable",
        "unfavourable",
        "evidence",
        "expected",
        "lower_bound",
        "uncertainty",
        "band",
    ] {
        assert!(no_evidence["result"].get(withheld).is_none(), "{withheld}");
    }
}

async fn assert_problem(app: &Router, request: Request<Body>, code: &str) {
    let (status, headers, problem) = send(app, request).await;
    let registered = ratahq_contract::problem::canonical_status(code).unwrap();
    assert_eq!(status.as_u16(), registered, "{code}: {problem}");
    assert_eq!(problem["code"], code, "{problem}");
    assert_eq!(
        headers[header::CONTENT_TYPE],
        "application/problem+json",
        "{code}"
    );
}

#[tokio::test]
async fn the_route_is_strict_json_bearer_only_and_submission_scoped() {
    let fixture = fixture().await;
    let target = &fixture.members[2];
    let valid = body(&fixture, target, None, CONTEXT);

    let mut unknown = valid.clone();
    unknown["score"] = json!(1);
    assert_problem(
        &fixture.app,
        post(Some(&fixture.consumer), &unknown),
        "malformed-request",
    )
    .await;
    let mut unknown_view = valid.clone();
    unknown_view["view"] = json!("global");
    assert_problem(
        &fixture.app,
        post(Some(&fixture.consumer), &unknown_view),
        "malformed-request",
    )
    .await;
    let mut missing = valid.clone();
    missing.as_object_mut().unwrap().remove("context_id");
    assert_problem(
        &fixture.app,
        post(Some(&fixture.consumer), &missing),
        "malformed-request",
    )
    .await;
    let mut text = post(Some(&fixture.consumer), &valid);
    text.headers_mut()
        .insert(header::CONTENT_TYPE, "text/plain".parse().unwrap());
    assert_problem(&fixture.app, text, "unsupported-media-type").await;
    assert_problem(
        &fixture.app,
        request("POST", PATH, "{\"subject\":", Some(&fixture.consumer)),
        "malformed-request",
    )
    .await;

    assert_problem(&fixture.app, post(None, &valid), "invalid-token").await;
    assert_problem(
        &fixture.app,
        post(Some(&fixture.manager), &valid),
        "access_token_scope_insufficient",
    )
    .await;

    let mut community_with_viewer = valid.clone();
    community_with_viewer["viewer"] = json!(fixture.members[0]);
    assert_problem(
        &fixture.app,
        post(Some(&fixture.consumer), &community_with_viewer),
        "malformed-request",
    )
    .await;
    let mut ungranted = valid;
    ungranted["owner_presentation_grant_id"] = json!("owner-grant-trust-http-9");
    assert_problem(
        &fixture.app,
        post(Some(&fixture.consumer), &ungranted),
        "owner-presentation-refused",
    )
    .await;
}

#[test]
fn contract_request_fixtures_match_the_wire_adapter() {
    use ratahq_service::{TrustOpinionRequest, TrustOpinionView};
    let personal: TrustOpinionRequest = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/trust-opinion-request-personal.json"
    ))
    .unwrap();
    assert_eq!(personal.view, TrustOpinionView::Personal);
    assert!(personal.viewer.is_some() && personal.explain);
    let community: TrustOpinionRequest = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/trust-opinion-request.json"
    ))
    .unwrap();
    assert_eq!(community.view, TrustOpinionView::Community);
    for refused in [
        include_str!(
            "../../../api/production-consumer-v1/fixtures/negative/trust-opinion-request-unknown-field.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/negative/trust-opinion-request-unknown-view.json"
        ),
    ] {
        assert!(serde_json::from_str::<TrustOpinionRequest>(refused).is_err());
    }
}
