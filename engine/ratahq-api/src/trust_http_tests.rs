//! `POST /api/v1/passport/trust-opinion` and `GET /api/v1/evidence/platform-handle` over the
//! in-process router: exact bodies for published (release and zero-configuration) and
//! abstaining opinions, strict JSON, authentication and scope.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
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
    ControlGroupId, EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA, EvidenceContextRef, EvidenceEnvelope,
    EvidenceIdempotencyKey, EvidenceKeyRegistry, EvidenceLifecycleTransitionContent,
    EvidenceRecordRequest, EvidenceRetentionPolicy, IdentityMembershipProvisioning,
    MembershipHandle, OUTCOME_SCHEMA, ObservationOpportunityId, OutcomeContent, OutcomeId,
    OutcomeTypeId, OutcomeWire, PersistedService, PortabilityDefault, ProvenanceChannel,
    RESOLUTION_SCHEMA, RecordAuthorityDeclaration, RegisteredPurposeId, ResolutionBearing,
    ResolutionContent, ResolutionId, ResolutionWire, SubmittedEvidenceRecord,
    SubmittedProtectedReference, SubmittedProvenance, TRUST_RELEASE_SCHEMA, TransitionKind,
    TrustRelease, TrustReleaseContent, UpstreamFactId, VisibilityDefault, VocabularyPackId,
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
        PUBLIC_ISSUER, TENANT, assertion, command_request, config, exchange_token, exported,
        initialized_service_with_config_at, request, send, until, waiting_reads_leave_room,
        with_one_blocking_thread,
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
        master_secret: None,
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
    state: ConsumerAppState<InMemoryStore>,
    clock: Arc<AtomicU64>,
    referee_membership: String,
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
    members: (&str, &str),
    meaning: AssessmentMeaning,
    direction: AssessmentDirection,
) -> (String, EvidenceRecordRequest) {
    assessment_in(CONTEXT, id, members, meaning, direction)
}

fn assessment_in(
    context: &str,
    id: &str,
    (actor, subject): (&str, &str),
    meaning: AssessmentMeaning,
    direction: AssessmentDirection,
) -> (String, EvidenceRecordRequest) {
    let mut envelope = envelope(actor, id, NOW - 500);
    envelope.contexts = BTreeSet::from([EvidenceContextRef {
        context_id: ContextId::new(context).unwrap(),
        vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
        vocabulary_pack_version: 1,
    }]);
    let content = AssessmentContent {
        assessment_id: AssessmentId::new(local(id)).unwrap(),
        envelope,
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

async fn router(
    service: PersistedService<InMemoryStore>,
) -> (Router, ConsumerAppState<InMemoryStore>, Arc<AtomicU64>) {
    let mut service = service;
    let clock = Arc::new(AtomicU64::new(NOW));
    let ledger_clock = Arc::clone(&clock);
    service.set_evidence_clock(Arc::new(move || ledger_clock.load(Ordering::SeqCst)));
    let state = ConsumerAppState::for_test(
        service,
        PUBLIC_ISSUER,
        Arc::clone(&clock),
        SERVICE_LOCK_WAIT,
    )
    .unwrap();
    (consumer_router(state.clone()), state, clock)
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
    let mut memberships = Vec::new();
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
        memberships.push(provisioned.membership);
    }
    let members: [String; 5] = handles.try_into().unwrap();
    publish_roster(&store, &members).await;
    let (app, _, _) = router(service).await;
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
    let (app, state, clock) = router(service).await;
    Fixture {
        app,
        state,
        clock,
        referee_membership: memberships[1].clone(),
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
                "parameter_source": "release",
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

/// The numbers one community opinion about the target publishes, and how many of the disputed
/// records about it were left out.
async fn target_numbers(fixture: &Fixture) -> (Value, Value) {
    numbers_of(fixture, &fixture.members[2], CONTEXT).await
}

async fn numbers_of(fixture: &Fixture, subject: &str, context: &str) -> (Value, Value) {
    let body = body(fixture, subject, None, context);
    let (status, _, answer) = send(&fixture.app, post(Some(&fixture.consumer), &body)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let answer = &answer["result"];
    (
        json!([answer["favourable"], answer["unfavourable"]]),
        answer["disputed_excluded"].clone(),
    )
}

/// One transition of the referee's first vouch for the target, signed by the platform: the
/// status it leaves, or the refusal.
async fn move_vouch(fixture: &Fixture, step: &str, kind: TransitionKind, actor: &str) -> String {
    move_record(fixture, step, kind, actor, ("r-t-1", None)).await
}

/// One favourable vouch by the referee: the first one about the target, or a record to correct
/// it with.
fn vouch(
    fixture: &Fixture,
    record: &str,
    subject: &str,
    context: &str,
) -> (String, EvidenceRecordRequest) {
    assessment_in(
        context,
        record,
        (&fixture.members[1], subject),
        AssessmentMeaning::InferredCapability,
        AssessmentDirection::Favorable,
    )
}

/// Submits one record and answers its content digest.
async fn submit(fixture: &Fixture, (key, record): (String, EvidenceRecordRequest)) -> String {
    let record = serde_json::to_value(&record).unwrap();
    let path = "/api/v1/evidence/records";
    let request = command_request(path, record, &fixture.consumer, &key);
    let (status, _, body) = send(&fixture.app, request).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body["result"]["content_digest"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The same for any copy of that vouch, naming the record and digest of a successor if asked.
async fn move_record(
    fixture: &Fixture,
    step: &str,
    kind: TransitionKind,
    actor: &str,
    (record, successor): (&str, Option<(&str, &str)>),
) -> String {
    let (_, vouch) = vouch(fixture, record, &fixture.members[2], CONTEXT);
    let SubmittedEvidenceRecord::Assessment { wire } = vouch.record else {
        unreachable!()
    };
    let content: EvidenceLifecycleTransitionContent = serde_json::from_value(json!({
        "transition_id": local(step),
        "actor_handle": actor,
        "idempotency_key": delivery(step),
        "key_epoch": 1,
        "target": {"kind": "assessment", "id": local(record)},
        "kind": kind,
        "predecessor_digest": wire.content_digest,
        "successor": successor.map(|(id, digest)| json!({
            "record": {"kind": "assessment", "id": local(id)}, "content_digest": digest,
        })),
        "occurred_at": NOW - 100,
        "expires_at": NOW + 86_400,
    }))
    .unwrap();
    let (signature_sha256, content_digest, signature_hex) = sign(&content);
    let transition = json!({
        "transition": {
            "schema_version": EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA,
            "content": content,
            "signature_sha256": signature_sha256,
            "content_digest": content_digest,
        },
        "signature_hex": signature_hex,
        "provenance": {"channel": "consumer-declaration", "observation_opportunity_id": "opportunity-1"},
    });
    let (_, _, answer) = send(
        &fixture.app,
        command_request(
            "/api/v1/evidence/transitions",
            transition,
            &fixture.consumer,
            &delivery(step),
        ),
    )
    .await;
    answer["result"]["lifecycle_status"]
        .as_str()
        .or(answer["code"].as_str())
        .unwrap_or_else(|| panic!("{answer}"))
        .to_owned()
}

/// The product signs for every member, so nothing it sends can end a member's dispute about the
/// product's own record or make that record count again. It may still withdraw the record.
#[tokio::test]
async fn a_product_cannot_make_a_disputed_record_count_again() {
    use TransitionKind::{Appeal, Dispute, ReEntry, Withdrawal};
    const REFUSED: &str = "evidence-transition-forbidden";
    let fixture = fixture().await;
    let [_, referee, target, other, _] = fixture.members.each_ref().map(String::as_str);
    let platform = ratahq_contract::platform_handle(TENANT, APPLICATION);
    let counted = target_numbers(&fixture).await;

    let answer = move_vouch(&fixture, "dispute", Dispute, target).await;
    assert_eq!(answer, "disputed");
    let disputed = target_numbers(&fixture).await;
    assert_ne!(disputed.0, counted.0);
    assert_eq!(disputed.1, 1);
    for (step, actor) in [
        ("appeal-other", other),
        ("appeal-filer", target),
        ("appeal-author", referee),
        ("appeal-platform", platform.as_str()),
    ] {
        let answer = move_vouch(&fixture, step, Appeal, actor).await;
        assert_eq!(answer, REFUSED, "{step}");
    }
    assert_eq!(target_numbers(&fixture).await, disputed);

    let answer = move_vouch(&fixture, "withdraw", Withdrawal, referee).await;
    assert_eq!(answer, "withdrawn");
    let answer = move_vouch(&fixture, "re-enter", ReEntry, referee).await;
    assert_eq!(answer, REFUSED);
    // The product took the fact back, so it is no longer reported as left out.
    assert_eq!(target_numbers(&fixture).await, (disputed.0, json!(0)));
}

/// A correction of a disputed record is accepted, but every record that replaces it, directly or
/// in turn, stays out of the opinion and counts as left out. The order of the corrections does
/// not matter. Without a dispute the last record counts.
#[tokio::test]
async fn a_dispute_also_holds_the_records_that_correct_the_disputed_one() {
    use TransitionKind::{Correction, Dispute};
    let first = ("r-t-1", "r-t-1-b");
    let second = ("r-t-1-b", "r-t-1-c");
    for (disputes, order) in [
        (true, [first, second]),
        (true, [second, first]),
        (false, [first, second]),
        (false, [second, first]),
    ] {
        let fixture = fixture().await;
        let [_, referee, target, ..] = fixture.members.each_ref().map(String::as_str);
        let counted = target_numbers(&fixture).await;
        if disputes {
            let answer = move_vouch(&fixture, "dispute", Dispute, target).await;
            assert_eq!(answer, "disputed");
        }
        let expected = target_numbers(&fixture).await;
        assert_eq!(expected == counted, !disputes);
        let mut digests = BTreeMap::new();
        for copy in ["r-t-1-b", "r-t-1-c"] {
            digests.insert(
                copy,
                submit(&fixture, vouch(&fixture, copy, target, CONTEXT)).await,
            );
        }
        for (old, new) in order {
            let step = format!("correct-{old}");
            let successor = Some((new, digests[new].as_str()));
            let answer = move_record(&fixture, &step, Correction, referee, (old, successor)).await;
            assert_eq!(answer, "corrected");
        }
        assert_eq!(
            target_numbers(&fixture).await,
            expected,
            "{disputes} {order:?}"
        );
    }
}

/// A correction that names another member or another context takes the hold with it: the
/// successor stays out there, and counts there as left out.
#[tokio::test]
async fn a_dispute_follows_a_correction_to_another_member_or_context() {
    use TransitionKind::{Correction, Dispute};
    const ELSEWHERE: &str = "context-http-elsewhere";
    for (to_member, disputes) in [(true, true), (true, false), (false, true), (false, false)] {
        let fixture = fixture().await;
        let [_, referee, target, _, silent] = fixture.members.each_ref().map(String::as_str);
        let (subject, context) = if to_member {
            (silent, CONTEXT)
        } else {
            (target, ELSEWHERE)
        };
        // The defaults serve elsewhere, and answer only once the platform has spoken there.
        let platform = ratahq_contract::platform_handle(TENANT, APPLICATION);
        let attestation = assessment_in(
            ELSEWHERE,
            "platform-1",
            (&platform, referee),
            AssessmentMeaning::Observation,
            AssessmentDirection::Favorable,
        );
        submit(&fixture, attestation).await;
        let untouched = numbers_of(&fixture, subject, context).await;
        assert_eq!(untouched.1, 0);
        if disputes {
            let answer = move_vouch(&fixture, "dispute", Dispute, target).await;
            assert_eq!(answer, "disputed");
        }
        let left_out = target_numbers(&fixture).await.0;
        let digest = submit(&fixture, vouch(&fixture, "r-t-1-b", subject, context)).await;
        let correction = ("r-t-1", Some(("r-t-1-b", digest.as_str())));
        let answer = move_record(&fixture, "correct", Correction, referee, correction).await;
        assert_eq!(answer, "corrected");

        let moved = numbers_of(&fixture, subject, context).await;
        assert_eq!(moved.1, u64::from(disputes), "{to_member}");
        if disputes {
            assert_eq!(moved.0, untouched.0, "{to_member}");
            // The record itself is gone from where it was, no longer left out there.
            assert_eq!(target_numbers(&fixture).await, (left_out, json!(0)));
        } else if to_member {
            assert_ne!(moved.0, untouched.0);
        }
    }
}

/// A record nobody disputed can still be withdrawn and brought back by its author.
#[tokio::test]
async fn an_undisputed_record_can_be_withdrawn_and_brought_back() {
    use TransitionKind::{ReEntry, Withdrawal};
    let fixture = fixture().await;
    let referee = fixture.members[1].as_str();
    let counted = target_numbers(&fixture).await;
    let answer = move_vouch(&fixture, "withdraw", Withdrawal, referee).await;
    assert_eq!(answer, "withdrawn");
    assert_ne!(target_numbers(&fixture).await, counted);
    let answer = move_vouch(&fixture, "re-enter", ReEntry, referee).await;
    assert_eq!(answer, "active");
    assert_eq!(target_numbers(&fixture).await, counted);
}

#[tokio::test]
async fn abstaining_opinions_carry_no_numbers() {
    let fixture = fixture().await;
    let [_, _, target, _, silent] = &fixture.members;
    // No release for this context: the defaults serve, and the platform never spoke.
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
            "abstentions": ["no-platform-attestation"],
            "lineage": default_lineage(head(&fixture.store).await),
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
                "parameter_source": "release",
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

#[tokio::test]
async fn trust_opinions_are_counted_by_view_and_outcome() {
    let series = |view: &str, outcome: &str| {
        exported(&format!(
            "ratahq_trust_opinion_total{{view=\"{view}\",outcome=\"{outcome}\"}}"
        ))
    };
    let fixture = fixture().await;
    let [_, _, target, _, silent] = &fixture.members;
    let mut ungranted = body(&fixture, target, None, CONTEXT);
    ungranted["owner_presentation_grant_id"] = json!("owner-grant-trust-http-9");
    let hits = exported("ratahq_evidence_cut_cache_total{outcome=\"hit\"}");
    for (view, outcome, body) in [
        (
            "community",
            "computed",
            body(&fixture, target, None, CONTEXT),
        ),
        (
            "personal",
            "abstained",
            body(&fixture, target, Some(silent), CONTEXT),
        ),
        ("community", "refused", ungranted),
    ] {
        let before = series(view, outcome);
        for _ in 0..3 {
            send(&fixture.app, post(Some(&fixture.consumer), &body)).await;
        }
        assert!(series(view, outcome) >= before + 3, "{view} {outcome}");
    }
    assert!(exported("ratahq_evidence_cut_cache_total{outcome=\"hit\"}") > hits);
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
async fn waiting_opinions_leave_room_for_other_requests() {
    let fixture = fixture().await;
    let body = body(&fixture, &fixture.members[2], None, CONTEXT);
    let (status, _, expected) = send(&fixture.app, post(Some(&fixture.consumer), &body)).await;
    assert_eq!(status, StatusCode::OK, "{expected}");
    let answer = waiting_reads_leave_room(
        &fixture.app,
        &fixture.state,
        fixture.state.trust_read_permits(),
        || post(Some(&fixture.consumer), &body),
        request(
            "GET",
            "/api/v1/management/clients",
            Body::empty(),
            Some(&fixture.manager),
        ),
    )
    .await;
    assert_eq!(answer, expected);
}

/// An opinion that waited is computed for the authority of its turn: an author suspended meanwhile
/// does not count, and a token that ended meanwhile is refused before any computation.
#[test]
fn a_waiting_opinion_is_prepared_again_when_its_turn_comes() {
    with_one_blocking_thread(async {
        let fixture = fixture().await;
        let subject = &fixture.members[2];
        let before = numbers_of(&fixture, subject, CONTEXT).await;
        let turns = fixture.state.trust_read_permits();
        let all = u32::try_from(turns.available_permits()).unwrap();
        let wait = || {
            let body = body(&fixture, subject, None, CONTEXT);
            let (app, request) = (fixture.app.clone(), post(Some(&fixture.consumer), &body));
            tokio::spawn(async move { send(&app, request).await })
        };

        let held = Arc::clone(&turns).try_acquire_many_owned(all).unwrap();
        let waiting = wait();
        until(|| fixture.state.waiting_reads() == 1).await;
        fixture
            .state
            .shared_service()
            .lock()
            .await
            .commit(|owner| {
                owner.transition_identity_membership(
                    "client-http-management",
                    &fixture.referee_membership,
                    ratahq_identity::MembershipTransition::Suspend,
                    "suspended-while-an-opinion-waits",
                )
            })
            .await
            .unwrap();
        drop(held);
        let (status, _, waited) = waiting.await.unwrap();
        assert_eq!(status, StatusCode::OK, "{waited}");
        let (status, _, fresh) = send(
            &fixture.app,
            post(
                Some(&fixture.consumer),
                &body(&fixture, subject, None, CONTEXT),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{fresh}");
        assert_eq!(waited, fresh);
        let waited = &waited["result"];
        assert_ne!(
            json!([waited["favourable"], waited["unfavourable"]]),
            before.0,
            "the suspended author still counted"
        );

        let held = turns.try_acquire_many_owned(all).unwrap();
        let waiting = wait();
        until(|| fixture.state.waiting_reads() == 1).await;
        let (release, busy) = std::sync::mpsc::channel::<()>();
        let busy = tokio::task::spawn_blocking(move || busy.recv());
        fixture.clock.store(NOW + 601, Ordering::SeqCst);
        drop(held);
        let (status, _, refused) = tokio::time::timeout(Duration::from_secs(5), waiting)
            .await
            .expect("an ended token was computed for")
            .unwrap();
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{refused}");
        assert_eq!(refused["code"], "invalid-token");
        release.send(()).unwrap();
        busy.await.unwrap().unwrap();
    });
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

const DEFAULTS_DIGEST: &str =
    "sha256:d72131c852ac5d05b8e4e0516a3569709bd473fd1c177007b8e72c4766ee95f8";
const THIRTY_DAYS: u64 = 2_592_000;

fn default_lineage(head: u64) -> Value {
    json!({
        "method_id": "ratahq-evidence-flow-trust/1",
        "parameter_source": "default",
        "parameter_set_id": "ratahq-trust-defaults/1",
        "parameter_digest": DEFAULTS_DIGEST,
        "evidence_journal_head": head,
        "evaluated_at_unix_seconds": NOW - NOW % THIRTY_DAYS + THIRTY_DAYS - 1,
    })
}

fn platform_handle() -> String {
    ratahq_contract::platform_handle(TENANT, APPLICATION)
}

#[tokio::test]
async fn the_platform_handle_route_answers_its_exact_body_scope_and_method() {
    let fixture = fixture().await;
    let path = "/api/v1/evidence/platform-handle";
    let (status, headers, answer) = send(
        &fixture.app,
        request("GET", path, String::new(), Some(&fixture.consumer)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(headers[header::CONTENT_TYPE], "application/json");
    assert_eq!(
        answer,
        json!({"result": {
            "platform_handle": platform_handle(),
            "tenant_id": TENANT,
            "application_id": APPLICATION,
        }})
    );
    assert_eq!(platform_handle().len(), 32);
    assert!(!fixture.members.contains(&platform_handle()));

    assert_problem(
        &fixture.app,
        request("GET", path, String::new(), None),
        "invalid-token",
    )
    .await;
    assert_problem(
        &fixture.app,
        request("GET", path, String::new(), Some(&fixture.manager)),
        "access_token_scope_insufficient",
    )
    .await;
    assert_problem(
        &fixture.app,
        request("POST", path, "{}".to_owned(), Some(&fixture.consumer)),
        "method-not-allowed",
    )
    .await;
}

/// One platform observation, signed by the workload and naming the platform handle as actor.
fn platform_observation(id: &str, subject: &str) -> (String, EvidenceRecordRequest) {
    assessment(
        id,
        (&platform_handle(), subject),
        AssessmentMeaning::Observation,
        AssessmentDirection::Favorable,
    )
}

/// The engine's answer for the zero-configuration body: members and atoms written out by hand.
fn zero_configuration_engine(fixture: &Fixture, now: u64) -> Value {
    use ratahq_engine::trust::{
        number::Interval64,
        request::{AreaRequest, Arithmetic, assess},
    };
    // `u64` length then bytes for each field, the domain first: written out, not called.
    let mapped = |prefix: &str, domain: &str, fields: &[&str]| {
        let mut message = Vec::new();
        for field in std::iter::once(&domain).chain(fields) {
            message.extend_from_slice(&(field.len() as u64).to_be_bytes());
            message.extend_from_slice(field.as_bytes());
        }
        format!("{prefix}-{:x}", Sha256::digest(&message))
    };
    let area = mapped("a", "ratahq-trust-area/1", &[CONTEXT]);
    let fact = |id: &str| {
        mapped(
            "d",
            "ratahq-trust-dependency/1",
            &["upstream-fact", &local(&format!("fact-{id}"))],
        )
    };
    let [_, referee, target, ..] = &fixture.members;
    let platform = platform_handle();
    let mut members = vec![json!({
        "id": platform,
        "budget_key": mapped("p", "ratahq-trust-platform-budget/1", &[APPLICATION]),
        "budget_class": "independent",
    })];
    for (index, handle) in fixture.members.iter().enumerate().take(4) {
        members.push(json!({
            "id": handle,
            "budget_key": mapped("b", "ratahq-trust-budget/1", &[&format!("control-{index}")]),
            "budget_class": "independent",
        }));
    }
    members.sort_by(|left, right| left["id"].as_str().cmp(&right["id"].as_str()));
    let atom = |source: &str, target: &str, polarity: &str, class: &str, id: &str| {
        json!({
            "source": source, "target": target, "area": area, "polarity": polarity,
            "class": class, "dependency": fact(id), "observed_at": NOW - 500,
        })
    };
    let [anchor, _, _, other, _] = &fixture.members;
    // The worked vector under the defaults: no resolution counts (none is the platform's).
    let mut atoms = vec![
        atom(anchor, referee, "favourable", "vouch", "a-r-1"),
        atom(anchor, referee, "favourable", "activity-attested", "a-r-2"),
        atom(referee, target, "favourable", "vouch", "r-t-1"),
        atom(referee, target, "favourable", "vouch", "r-t-2"),
        atom(referee, target, "favourable", "activity-attested", "r-t-3"),
        atom(referee, target, "unfavourable", "vouch", "r-t-4"),
        atom(&platform, referee, "favourable", "outcome-verified", "p-r"),
        atom(&platform, target, "favourable", "outcome-verified", "p-t"),
    ];
    for case in ["case-1", "case-2", "case-3", "case-4"] {
        atoms.push(atom(
            referee,
            other,
            "favourable",
            "activity-attested",
            case,
        ));
    }
    let defaults: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/trust-opinion-response-default.json"
    ))
    .unwrap();
    assert_eq!(
        defaults["result"]["lineage"]["parameter_digest"],
        DEFAULTS_DIGEST
    );
    let request: AreaRequest = serde_json::from_value(json!({
        "area": area,
        "now": now,
        "parameters": default_parameters(),
        "evidence": {"members": members, "atoms": atoms},
        "view": {"kind": "community", "anchors": [{"member": platform, "group": "platform", "raw_weight": "1"}]},
        "targets": [target],
    }))
    .unwrap();
    let assessment = assess::<Interval64>(&request, Arithmetic::Interval64, Some(16)).unwrap();
    let mut explanation = serde_json::to_value(&assessment.explanations.unwrap()[0]).unwrap();
    explanation.as_object_mut().unwrap().remove("target");
    json!({
        "opinion": serde_json::to_value(&assessment.opinions[0]).unwrap(),
        "explanation": explanation,
    })
}

/// `ratahq-trust-defaults/1` as design §4 tabulates it, written out by hand; its digest is the
/// pinned one.
fn default_parameters() -> Value {
    let monthly = |retention: &str| json!({"kind": "retention", "retention": retention, "bucket_seconds": THIRTY_DAYS});
    let parameters = json!({
        "restart": "1/4", "decay": "1", "depth": 3, "prior_weight": "2", "base_rate": "1/2",
        "judge_prior": "1/4", "judge_prior_weight": "2",
        "class_weights": {"outcome-verified": "1", "activity-attested": "3/4", "vouch": "1/2",
            "hearsay": "1/8", "interaction": "1/20"},
        "endorsement_weight": "1/2",
        "time_decay": {"outcome-verified": monthly("17/18"), "activity-attested": monthly("17/18"),
            "vouch": monthly("17/18"), "hearsay": monthly("17/18"), "interaction": monthly("3/4")},
        "endorsement_decay": monthly("17/18"),
        "area_mapping": [],
        "pair_cap": "5",
        "budgets": {"independent": "1", "common_control": "1/2", "provisional": "1/4"},
        "clip_cap": "1", "anchor_quorum": 1, "publication_floor": "1/4",
        "bands": {"weak": "1/2", "moderate": "3", "strong": "10"},
        "lower_tail": "1/10", "decimal_places": 4, "quantile_series_terms": 4096,
        "ceilings": {"members": 200000, "atoms": 2000000, "edges": 2000000, "seed_groups": 64}
    });
    // The digest covers the parameter set's own field order, not a re-sorted JSON map.
    let set: ratahq_engine::trust::parameters::TrustParameterSet =
        serde_json::from_value(parameters.clone()).unwrap();
    assert_eq!(digest(&serde_json::to_vec(&set).unwrap()), DEFAULTS_DIGEST);
    parameters
}

#[tokio::test]
async fn a_zero_configuration_opinion_answers_its_exact_body() {
    // The fixture's service restarted with a release; this one serves the same store with none.
    let fixture = fixture().await;
    let service = PersistedService::start(service_config(Vec::new()), fixture.store.clone())
        .await
        .unwrap();
    let (app, _, _) = router(service).await;
    let [_, referee, target, ..] = &fixture.members;
    for (key, record) in [
        platform_observation("p-r", referee),
        platform_observation("p-t", target),
    ] {
        let (status, _, body) = send(
            &app,
            command_request(
                "/api/v1/evidence/records",
                serde_json::to_value(&record).unwrap(),
                &fixture.consumer,
                &key,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    let (status, _, answer) = send(
        &app,
        post(
            Some(&fixture.consumer),
            &body(&fixture, target, None, CONTEXT),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let lineage = default_lineage(head(&fixture.store).await);
    let now = lineage["evaluated_at_unix_seconds"].as_u64().unwrap();
    let engine = zero_configuration_engine(&fixture, now);
    let opinion = &engine["opinion"];
    let values = &opinion["values"];
    assert!(
        values.is_object(),
        "the scenario publishes values: {engine}"
    );
    let platform = platform_handle();
    let platform_handle = platform.as_str();
    let mut normalized_answer = answer.clone();
    let referees = normalized_answer["result"]["explanation"]["referees"]
        .as_array_mut()
        .expect("explanation carries referees");
    assert!(
        referees.iter().any(|r| {
            r["member"].as_str() == Some(platform_handle) && r["is_platform"] == json!(true)
        }),
        "platform referee must carry is_platform: true: {answer}"
    );
    for referee in referees {
        let obj = referee.as_object_mut().expect("referee is an object");
        let is_plat_member = obj.get("member").and_then(Value::as_str) == Some(platform_handle);
        assert_eq!(
            obj.remove("is_platform") == Some(json!(true)),
            is_plat_member,
            "referee is_platform attribution must match platform handle"
        );
        if let Some(path) = obj.get_mut("path").and_then(Value::as_object_mut) {
            let has_plat = path
                .get("members")
                .and_then(Value::as_array)
                .is_some_and(|members| members.iter().any(|m| m.as_str() == Some(platform_handle)));
            assert_eq!(
                path.remove("is_platform") == Some(json!(true)),
                has_plat,
                "path is_platform attribution must match platform handle presence"
            );
        }
    }
    assert_eq!(
        normalized_answer,
        json!({"result": {
            "subject": target,
            "area": CONTEXT,
            "view": "community",
            "favourable": values["favourable"],
            "unfavourable": values["unfavourable"],
            "evidence": values["evidence"],
            "expected": values["expected"],
            "lower_bound": values["lower_bound"],
            "uncertainty": values["uncertainty"],
            "band": values["band"],
            "contributing_referees": opinion["contributing_referees"],
            "distinct_dependencies": opinion["distinct_dependencies"],
            "abstentions": [],
            "disputed_excluded": 0,
            "lineage": lineage,
            "explanation": engine["explanation"],
        }})
    );
    // The published example is a real zero-configuration answer of this shape.
    let example: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/trust-opinion-response-default.json"
    ))
    .unwrap();
    for field in [
        "favourable",
        "unfavourable",
        "evidence",
        "expected",
        "lower_bound",
        "uncertainty",
        "band",
        "contributing_referees",
        "distinct_dependencies",
    ] {
        assert_eq!(example["result"][field], answer["result"][field], "{field}");
    }
}

#[tokio::test]
async fn cross_app_sources_wire_contract_accepts_empty_and_refuses_unauthorized_source() {
    let fixture = fixture().await;
    let service = PersistedService::start(service_config(Vec::new()), fixture.store.clone())
        .await
        .unwrap();
    let (app, _, _) = router(service).await;
    let [_, _, target, ..] = &fixture.members;

    let mut req_empty = body(&fixture, target, None, CONTEXT);
    req_empty["sources"] = json!([]);
    let (status, _, empty_answer) = send(&app, post(Some(&fixture.consumer), &req_empty)).await;
    assert_eq!(status, StatusCode::OK, "{empty_answer}");

    let mut req_unauth = body(&fixture, target, None, CONTEXT);
    req_unauth["sources"] = json!(["application-unauthorized-source"]);
    let (status, _, refused) = send(&app, post(Some(&fixture.consumer), &req_unauth)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    assert_eq!(refused["code"], json!("owner-presentation-refused"));
}
