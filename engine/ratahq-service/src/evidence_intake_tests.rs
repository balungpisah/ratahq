//! Service tests for workload evidence intake (`docs/plans/2026-11-10-platform-trust-api.md` §2).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    collections::BTreeSet,
    sync::{
        Arc,
        atomic::{AtomicU8, AtomicU64, Ordering},
    },
};

use ed25519_dalek::Signer;
use ratahq_store::InMemoryStore;
use ratahq_tenancy::domain::{ApplicationId, TenantId};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{
    ServiceError,
    client_auth::{CLIENT_ASSERTION_TYPE, ClientAssertionRequest, TokenEntropy},
    consumer::{
        ClientLifecycleAction, ClientLifecycleCommand, EvidenceRecordRequest,
        EvidenceTransitionRequest, ManagementOnboardingCommand, SubmittedEvidenceRecord,
        SubmittedProtectedReference, SubmittedProvenance,
    },
    context_contracts::{
        ContextId, PortabilityDefault, RegisteredEventType, RegisteredPurposeId, RoomId,
        VisibilityDefault, VocabularyPackId,
    },
    contextual_evidence::{ContextualEvidenceCatalog, TrustedEvidenceSigner},
    custody::{EvidenceCustodyMaterial, GovernorSeedMaterial},
    evidence_contracts::*,
    evidence_intake::{EvidenceIntake, EvidenceRecordReceipt, EvidenceRecordSubmission},
    evidence_persistence::{
        EvidenceProvenance, EvidenceSigner, ObservationOpportunityId, PersistedRecord,
        ProvenanceChannel, RecordAuthorityDeclaration, RetentionPolicy, WorkloadSigningKey,
    },
    persistence::PersistedService,
    test_fixtures::*,
};

const TENANT: &str = "tenant-management";
const FOREIGN_APPLICATION: &str = "application-management";
const OPERATOR_HANDLE: &str = "operator-actor-1";
const OPERATOR_SEED: u8 = 0x51;
const ROTATED_SEED: u8 = 42;
static ENTROPY: AtomicU8 = AtomicU8::new(1);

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
    format!("evidence_{label:_<22}")
}

fn local(id: &str) -> String {
    format!("{CONSUMER_APPLICATION}:{id}")
}

fn tenant() -> TenantId {
    TenantId::new(TENANT).unwrap()
}

fn evidence_config(custody: bool) -> crate::ServiceConfig {
    let mut config = config();
    if custody {
        config.custody.evidence = EvidenceCustodyMaterial {
            attestation_secret: Some(attestation_secret()),
            governor_signing_seeds: vec![GovernorSeedMaterial {
                tenant_id: tenant(),
                seed: [77; 32],
            }],
        };
        config.contextual_evidence = ContextualEvidenceCatalog {
            trusted_signers: vec![TrustedEvidenceSigner {
                tenant_id: tenant(),
                actor_handle: MembershipHandle::new(OPERATOR_HANDLE).unwrap(),
                verifying_key_hex: hex(&signing_key(OPERATOR_SEED).verifying_key().to_bytes()),
            }],
            ..ContextualEvidenceCatalog::default()
        };
    }
    config
}

struct Fixture {
    service: PersistedService<InMemoryStore>,
    store: InMemoryStore,
    clock: Arc<AtomicU64>,
    manager: String,
    consumer: String,
    members: Vec<String>,
}

async fn token(
    service: &mut PersistedService<InMemoryStore>,
    client: &str,
    kid: &str,
    seed: u8,
) -> Result<String, ServiceError> {
    let entropy = ENTROPY.fetch_add(1, Ordering::Relaxed);
    let jwt = assertion(
        client,
        kid,
        seed,
        &format!("evidence-jti-{client}-{entropy}"),
    );
    let mut bytes = [entropy; 32];
    bytes[0] = 0x5A;
    service
        .exchange_client_assertion(
            ClientAssertionRequest {
                client_id: client,
                client_assertion_type: CLIENT_ASSERTION_TYPE,
                client_assertion: &jwt,
            },
            TokenEntropy::from_csprng(bytes).unwrap(),
            NOW,
        )
        .await
        .map(|outcome| outcome.access_token)
}

async fn fixture_with(custody: bool) -> Fixture {
    let store = InMemoryStore::new();
    let mut service = PersistedService::start(evidence_config(custody), store.clone())
        .await
        .unwrap();
    service
        .genesis(
            plan(),
            ratahq_tenancy::domain::AttemptId::new(ATTEMPT).unwrap(),
            ratahq_tenancy::domain::UnixSeconds(NOW),
        )
        .await
        .unwrap();
    service
        .commit(|owner| owner.install_initial_management_authority(initial_management_authority()))
        .await
        .unwrap();
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        MANAGEMENT_KEY,
        MANAGEMENT_SEED,
    )
    .await
    .unwrap();
    service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: key("onboard-consumer"),
                created_at_unix_seconds: NOW,
                application_id: CONSUMER_APPLICATION.to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let consumer = token(&mut service, CONSUMER_CLIENT, CONSUMER_KEY, CONSUMER_SEED)
        .await
        .unwrap();
    let mut members = Vec::new();
    for subject in ["member-one", "member-two", "member-three", "member-four"] {
        let provisioned = service
            .commit(|owner| {
                owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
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
    Fixture {
        service,
        store,
        clock,
        manager,
        consumer,
        members,
    }
}

async fn fixture() -> Fixture {
    fixture_with(true).await
}

fn envelope_in(
    application: &str,
    actor: &str,
    delivery: &str,
    visibility: VisibilityDefault,
    portability: PortabilityDefault,
) -> EvidenceEnvelope {
    EvidenceEnvelope {
        tenant_id: tenant(),
        application_id: ApplicationId::new(application).unwrap(),
        actor_handle: MembershipHandle::new(actor).unwrap(),
        idempotency_key: IdempotencyKey::new(delivery).unwrap(),
        key_epoch: 1,
        contexts: BTreeSet::from([EvidenceContextRef {
            context_id: ContextId::new("context-1").unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            vocabulary_pack_version: 1,
        }]),
        visibility,
        portability,
        occurred_at: NOW - 100,
        expires_at: NOW + 10_000,
    }
}

fn envelope(actor: &str, delivery: &str) -> EvidenceEnvelope {
    envelope_in(
        CONSUMER_APPLICATION,
        actor,
        delivery,
        VisibilityDefault::PurposeBoundRecipient,
        PortabilityDefault::PortablePassportEvidence,
    )
}

/// `(signature_sha256, content_digest, signature_hex)` for `content` under `seed`.
fn sign<C: Serialize>(content: &C, seed: u8) -> (String, String, String) {
    let bytes = serde_json::to_vec(content).unwrap();
    let signature = signing_key(seed).sign(&bytes).to_bytes();
    (digest(&signature), digest(&bytes), hex(&signature))
}

macro_rules! signed_wire {
    ($wire:ident, $schema:expr, $content:expr, $seed:expr) => {{
        let content = $content;
        let (signature_sha256, content_digest, signature_hex) = sign(&content, $seed);
        (
            $wire {
                schema_version: $schema.to_owned(),
                content,
                signature_sha256,
                content_digest,
            },
            signature_hex,
        )
    }};
}

fn request(record: SubmittedEvidenceRecord, signature_hex: String) -> EvidenceRecordRequest {
    EvidenceRecordRequest {
        record,
        signature_hex,
        provenance: SubmittedProvenance {
            channel: ProvenanceChannel::DirectObservation,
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
        retention: RetentionPolicy::ErasureObligated,
    }
}

fn assessment_content(
    application: &str,
    id: &str,
    actor: &str,
    subject: &str,
    delivery: &str,
) -> AssessmentContent {
    AssessmentContent {
        assessment_id: AssessmentId::new(format!("{application}:{id}")).unwrap(),
        envelope: envelope_in(
            application,
            actor,
            delivery,
            VisibilityDefault::PurposeBoundRecipient,
            PortabilityDefault::PortablePassportEvidence,
        ),
        subject_handle: MembershipHandle::new(subject).unwrap(),
        meaning: AssessmentMeaning::Observation,
        direction: AssessmentDirection::Favorable,
        upstream_fact: UpstreamFactId::new(format!("{application}:fact-1")).unwrap(),
    }
}

fn assessment(
    id: &str,
    actor: &str,
    subject: &str,
    delivery: &str,
    seed: u8,
) -> (AssessmentWire, String) {
    signed_wire!(
        AssessmentWire,
        ASSESSMENT_SCHEMA,
        assessment_content(CONSUMER_APPLICATION, id, actor, subject, delivery),
        seed
    )
}

fn assessment_request(
    id: &str,
    actor: &str,
    subject: &str,
    delivery: &str,
) -> EvidenceRecordRequest {
    let (wire, signature) = assessment(id, actor, subject, delivery, CONSUMER_SEED);
    request(SubmittedEvidenceRecord::Assessment { wire }, signature)
}

fn withdrawal(
    transition: &str,
    actor: &str,
    target: EvidenceRecordRef,
    predecessor: &str,
    delivery: &str,
    seed: u8,
) -> EvidenceTransitionRequest {
    let content = EvidenceLifecycleTransitionContent {
        transition_id: TransitionId::new(local(transition)).unwrap(),
        actor_handle: MembershipHandle::new(actor).unwrap(),
        idempotency_key: IdempotencyKey::new(delivery).unwrap(),
        key_epoch: 1,
        target,
        kind: TransitionKind::Withdrawal,
        predecessor_digest: predecessor.to_owned(),
        justification: None,
        successor: None,
        occurred_at: NOW - 10,
        expires_at: NOW + 1_000,
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&content, seed);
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

fn wire_key(request: &EvidenceRecordRequest) -> String {
    PersistedRecord::from(request.record.clone())
        .envelope()
        .idempotency_key
        .as_str()
        .to_owned()
}

async fn submit(
    fixture: &Fixture,
    token: &str,
    request: EvidenceRecordRequest,
) -> Result<EvidenceRecordReceipt, ServiceError> {
    let header = wire_key(&request);
    fixture
        .service
        .read_authority()
        .prepare_evidence_record(token, &header, request, NOW)?
        .submit()
        .await
}

async fn transition(
    fixture: &Fixture,
    request: EvidenceTransitionRequest,
) -> Result<crate::EvidenceTransitionReceipt, ServiceError> {
    let header = request
        .transition
        .content
        .idempotency_key
        .as_str()
        .to_owned();
    fixture
        .service
        .read_authority()
        .prepare_evidence_transition(&fixture.consumer, &header, request, NOW)?
        .submit()
        .await
}

fn code(error: ServiceError) -> (&'static str, String) {
    match error {
        ServiceError::ConsumerRefused { code, detail } => (code, detail),
        other => panic!("expected a typed refusal, got {other:?}"),
    }
}

/// Admit one record into the shared tenant ledger as another application would, bypassing
/// route authorization: the "record of another platform" the route must never disclose.
async fn foreign_record(fixture: &Fixture, id_application: &str, id: &str) {
    let actor = "foreign-actor-1";
    let (wire, signature_hex) = signed_wire!(
        AssessmentWire,
        ASSESSMENT_SCHEMA,
        AssessmentContent {
            assessment_id: AssessmentId::new(format!("{id_application}:{id}")).unwrap(),
            envelope: envelope_in(
                FOREIGN_APPLICATION,
                actor,
                &key(&format!("foreign-{id_application}-{id}")),
                VisibilityDefault::ApplicationLocal,
                PortabilityDefault::ApplicationLocal,
            ),
            subject_handle: MembershipHandle::new("foreign-subject-1").unwrap(),
            meaning: AssessmentMeaning::Observation,
            direction: AssessmentDirection::Adverse,
            upstream_fact: UpstreamFactId::new(format!("{FOREIGN_APPLICATION}:fact")).unwrap(),
        },
        MANAGEMENT_SEED
    );
    let receipt = fixture
        .service
        .evidence_intake()
        .admit_record(
            &tenant(),
            EvidenceRecordSubmission {
                record: PersistedRecord::Assessment { wire },
                signature_hex,
                provenance: EvidenceProvenance {
                    channel: ProvenanceChannel::DirectObservation,
                    source_application_id: ApplicationId::new(FOREIGN_APPLICATION).unwrap(),
                    observation_opportunity_id: ObservationOpportunityId::new("foreign").unwrap(),
                },
                authority: RecordAuthorityDeclaration {
                    purposes: BTreeSet::from([RegisteredPurposeId::new("moderation").unwrap()]),
                    conflicts: BTreeSet::new(),
                    independence_dependencies: BTreeSet::new(),
                },
                protected_references: vec![],
                retention: RetentionPolicy::RetainedUntilExpiry,
            },
            &EvidenceSigner::WorkloadClient(WorkloadSigningKey {
                tenant_id: tenant(),
                application_id: ApplicationId::new(FOREIGN_APPLICATION).unwrap(),
                verifying_key: signing_key(MANAGEMENT_SEED).verifying_key().to_bytes(),
            }),
        )
        .await
        .unwrap();
    assert_eq!(receipt.outcome, DeliveryOutcome::Accepted);
}

#[tokio::test]
async fn record_is_accepted_under_the_submitting_clients_key() {
    let fixture = fixture().await;
    let [one, two, ..] = &fixture.members[..] else {
        unreachable!()
    };
    let request = assessment_request("assessment-1", one, two, &key("accept"));
    let SubmittedEvidenceRecord::Assessment { wire } = &request.record else {
        unreachable!()
    };
    let content_digest = wire.content_digest.clone();
    let receipt = submit(&fixture, &fixture.consumer, request).await.unwrap();
    assert_eq!(
        receipt,
        EvidenceRecordReceipt {
            record: EvidenceRecordRef::Assessment(
                AssessmentId::new(local("assessment-1")).unwrap()
            ),
            content_digest,
            outcome: DeliveryOutcome::Accepted,
            ingested_at_unix_seconds: NOW,
        }
    );
}

#[tokio::test]
async fn duplicate_delivery_returns_the_original_receipt() {
    let fixture = fixture().await;
    let request = assessment_request(
        "assessment-1",
        &fixture.members[0],
        &fixture.members[1],
        &key("duplicate"),
    );
    let first = submit(&fixture, &fixture.consumer, request.clone())
        .await
        .unwrap();
    fixture.clock.store(NOW + 7, Ordering::SeqCst);
    let second = submit(&fixture, &fixture.consumer, request).await.unwrap();
    assert_eq!(first.outcome, DeliveryOutcome::Accepted);
    assert_eq!(second.outcome, DeliveryOutcome::DuplicateDelivery);
    assert_eq!(
        (
            &second.record,
            &second.content_digest,
            second.ingested_at_unix_seconds
        ),
        (&first.record, &first.content_digest, NOW)
    );
}

#[tokio::test]
async fn each_of_the_seven_kinds_is_admitted_once() {
    let fixture = fixture().await;
    let [one, two, three, four] = &fixture.members[..] else {
        unreachable!()
    };
    let seed = CONSUMER_SEED;
    let (event, event_sig) = signed_wire!(
        TypedInteractionEventWire,
        TYPED_INTERACTION_EVENT_SCHEMA,
        TypedInteractionEventContent {
            event_id: EventId::new(local("event-1")).unwrap(),
            envelope: envelope(one, &key("kind-event")),
            subject_handle: MembershipHandle::new(two.as_str()).unwrap(),
            room_id: RoomId::new("room-1").unwrap(),
            event_type: RegisteredEventType::new("typed-vote").unwrap(),
            upstream_fact: UpstreamFactId::new(local("fact-event")).unwrap(),
        },
        seed
    );
    let (assessment, assessment_sig) =
        assessment("assessment-1", one, two, &key("kind-assessment"), seed);
    let (outcome, outcome_sig) = signed_wire!(
        OutcomeWire,
        OUTCOME_SCHEMA,
        OutcomeContent {
            outcome_id: OutcomeId::new(local("outcome-1")).unwrap(),
            envelope: envelope(three, &key("kind-outcome")),
            subject_handle: MembershipHandle::new(two.as_str()).unwrap(),
            outcome_type: OutcomeTypeId::new("outcome-type-1").unwrap(),
            upstream_fact: UpstreamFactId::new(local("fact-1")).unwrap(),
            assessed_record: Some(AssessmentId::new(local("assessment-1")).unwrap()),
        },
        seed
    );
    let (resolution, resolution_sig) = signed_wire!(
        ResolutionWire,
        RESOLUTION_SCHEMA,
        ResolutionContent {
            resolution_id: ResolutionId::new(local("resolution-1")).unwrap(),
            envelope: envelope(four, &key("kind-resolution")),
            assessment_id: AssessmentId::new(local("assessment-1")).unwrap(),
            outcome_id: OutcomeId::new(local("outcome-1")).unwrap(),
            bearing: ResolutionBearing::Corroborates,
            finding_justification: "independent terminal finding".to_owned(),
        },
        seed
    );
    let (boundary, boundary_sig) = signed_wire!(
        BoundaryActionWire,
        BOUNDARY_ACTION_SCHEMA,
        BoundaryActionContent {
            boundary_action_id: BoundaryActionId::new(local("boundary-1")).unwrap(),
            envelope: envelope_in(
                CONSUMER_APPLICATION,
                one,
                &key("kind-boundary"),
                VisibilityDefault::Personal,
                PortabilityDefault::Personal,
            ),
            target_handle: MembershipHandle::new(two.as_str()).unwrap(),
            action: BoundaryActionKind::Mute,
        },
        seed
    );
    let (safety, safety_sig) = signed_wire!(
        SafetyReportWire,
        SAFETY_REPORT_SCHEMA,
        SafetyReportContent {
            safety_report_id: SafetyReportId::new(local("safety-1")).unwrap(),
            envelope: envelope_in(
                CONSUMER_APPLICATION,
                three,
                &key("kind-safety"),
                VisibilityDefault::RestrictedSafety,
                PortabilityDefault::RestrictedSafety,
            ),
            subject_handle: MembershipHandle::new(two.as_str()).unwrap(),
            justification: "reported unsafe conduct in room-1".to_owned(),
            corroborations: vec![CorroborationRef {
                source_handle: MembershipHandle::new(four.as_str()).unwrap(),
                evidence_sha256: digest(b"corroborating report"),
            }],
        },
        seed
    );
    let (claim, claim_sig) = signed_wire!(
        PortableClaimWire,
        PORTABLE_CLAIM_SCHEMA,
        PortableClaimContent {
            portable_claim_id: PortableClaimId::new(local("claim-1")).unwrap(),
            envelope: envelope(four, &key("kind-claim")),
            subject_handle: MembershipHandle::new(two.as_str()).unwrap(),
            purpose: RegisteredPurposeId::new("moderation").unwrap(),
            meaning: VouchMeaning::DirectObservation,
            registered_meaning_id: None,
        },
        seed
    );
    let requests = [
        request(SubmittedEvidenceRecord::Event { wire: event }, event_sig),
        request(
            SubmittedEvidenceRecord::Assessment { wire: assessment },
            assessment_sig,
        ),
        request(
            SubmittedEvidenceRecord::Outcome { wire: outcome },
            outcome_sig,
        ),
        request(
            SubmittedEvidenceRecord::Resolution { wire: resolution },
            resolution_sig,
        ),
        request(
            SubmittedEvidenceRecord::BoundaryAction { wire: boundary },
            boundary_sig,
        ),
        request(
            SubmittedEvidenceRecord::SafetyReport { wire: safety },
            safety_sig,
        ),
        request(
            SubmittedEvidenceRecord::PortableClaim { wire: claim },
            claim_sig,
        ),
    ];
    let mut kinds = BTreeSet::new();
    for request in &requests {
        let receipt = submit(&fixture, &fixture.consumer, request.clone())
            .await
            .unwrap();
        assert_eq!(receipt.outcome, DeliveryOutcome::Accepted, "{request:?}");
        kinds.insert(crate::evidence_persistence::record_kind_of(&receipt.record));
    }
    assert_eq!(kinds.len(), 7);
    for request in requests {
        let receipt = submit(&fixture, &fixture.consumer, request).await.unwrap();
        assert_eq!(receipt.outcome, DeliveryOutcome::DuplicateDelivery);
    }
}

#[tokio::test]
async fn foreign_scope_is_refused_identically_to_unknown() {
    let fixture = fixture().await;
    let [one, two, ..] = &fixture.members[..] else {
        unreachable!()
    };
    // An envelope naming another application of the same tenant.
    let (wire, signature) = signed_wire!(
        AssessmentWire,
        ASSESSMENT_SCHEMA,
        assessment_content(
            FOREIGN_APPLICATION,
            "assessment-x",
            one,
            two,
            &key("foreign-envelope")
        ),
        CONSUMER_SEED
    );
    let refused = submit(
        &fixture,
        &fixture.consumer,
        request(SubmittedEvidenceRecord::Assessment { wire }, signature),
    )
    .await
    .unwrap_err();
    assert_eq!(code(refused).0, "evidence-scope-refused");
    let mut content = assessment_content(
        CONSUMER_APPLICATION,
        "assessment-y",
        one,
        two,
        &key("foreign-tenant"),
    );
    content.envelope.tenant_id = TenantId::new("tenant-elsewhere").unwrap();
    let (wire, signature) = signed_wire!(AssessmentWire, ASSESSMENT_SCHEMA, content, CONSUMER_SEED);
    let refused = submit(
        &fixture,
        &fixture.consumer,
        request(SubmittedEvidenceRecord::Assessment { wire }, signature),
    )
    .await
    .unwrap_err();
    assert_eq!(code(refused).0, "evidence-scope-refused");

    // A transition naming another application's namespace refuses statically: the same
    // answer whether that application stored the record or not.
    foreign_record(&fixture, FOREIGN_APPLICATION, "stored").await;
    let mut answers = Vec::new();
    for (label, id) in [("existing", "stored"), ("missing", "never-stored")] {
        let target = EvidenceRecordRef::Assessment(
            AssessmentId::new(format!("{FOREIGN_APPLICATION}:{id}")).unwrap(),
        );
        let mut request = withdrawal(
            label,
            one,
            target,
            &digest(b"x"),
            &key(label),
            CONSUMER_SEED,
        );
        request.transition.content.transition_id = TransitionId::new(local(label)).unwrap();
        answers.push(code(transition(&fixture, request).await.unwrap_err()));
    }
    assert_eq!(answers[0].0, "evidence-scope-refused");
    assert_eq!(answers[0], answers[1]);

    // A record inside this application's namespace that another application stored refuses
    // exactly like a record that does not exist, for transitions and resolutions alike.
    foreign_record(&fixture, CONSUMER_APPLICATION, "planted").await;
    let mut answers = Vec::new();
    for (label, id) in [("planted", "planted"), ("absent", "absent")] {
        let target = EvidenceRecordRef::Assessment(AssessmentId::new(local(id)).unwrap());
        answers.push(code(
            transition(
                &fixture,
                withdrawal(
                    label,
                    one,
                    target,
                    &digest(b"x"),
                    &key(label),
                    CONSUMER_SEED,
                ),
            )
            .await
            .unwrap_err(),
        ));
    }
    for (label, assessment) in [("resolve-planted", "planted"), ("resolve-absent", "absent")] {
        let (resolution, signature) = signed_wire!(
            ResolutionWire,
            RESOLUTION_SCHEMA,
            ResolutionContent {
                resolution_id: ResolutionId::new(local(label)).unwrap(),
                envelope: envelope(two, &key(label)),
                assessment_id: AssessmentId::new(local(assessment)).unwrap(),
                outcome_id: OutcomeId::new(local("outcome-none")).unwrap(),
                bearing: ResolutionBearing::Contradicts,
                finding_justification: "finding".to_owned(),
            },
            CONSUMER_SEED
        );
        answers.push(code(
            submit(
                &fixture,
                &fixture.consumer,
                request(
                    SubmittedEvidenceRecord::Resolution { wire: resolution },
                    signature,
                ),
            )
            .await
            .unwrap_err(),
        ));
    }
    assert_eq!(answers[0].0, "evidence-record-not-found");
    assert!(
        answers.iter().all(|answer| answer == &answers[0]),
        "{answers:?}"
    );
}

#[tokio::test]
async fn actor_without_an_active_membership_is_refused() {
    let fixture = fixture().await;
    let request = assessment_request(
        "assessment-1",
        "0123456789abcdef0123456789abcdef",
        &fixture.members[1],
        &key("nonmember"),
    );
    let refused = submit(&fixture, &fixture.consumer, request)
        .await
        .unwrap_err();
    assert_eq!(code(refused).0, "membership-not-admitted");
}

#[tokio::test]
async fn signature_by_another_key_is_refused_and_leaves_no_trace() {
    let fixture = fixture().await;
    let (one, two) = (&fixture.members[0], &fixture.members[1]);
    let (wire, signature) = assessment("assessment-1", one, two, &key("forged"), MANAGEMENT_SEED);
    let refused = submit(
        &fixture,
        &fixture.consumer,
        request(SubmittedEvidenceRecord::Assessment { wire }, signature),
    )
    .await
    .unwrap_err();
    assert_eq!(code(refused).0, "evidence-signature-refused");
    let accepted = submit(
        &fixture,
        &fixture.consumer,
        assessment_request("assessment-1", one, two, &key("forged")),
    )
    .await
    .unwrap();
    assert_eq!(accepted.outcome, DeliveryOutcome::Accepted);
}

#[tokio::test]
async fn rotated_and_disabled_client_keys_are_refused() {
    let mut fixture = fixture().await;
    let (one, two) = (fixture.members[0].clone(), fixture.members[1].clone());
    let before = submit(
        &fixture,
        &fixture.consumer,
        assessment_request("before-rotation", &one, &two, &key("before")),
    )
    .await
    .unwrap();
    assert_eq!(before.outcome, DeliveryOutcome::Accepted);
    let manager = fixture.manager.clone();
    fixture
        .service
        .manage_client_lifecycle(
            &manager,
            ClientLifecycleCommand {
                idempotency_key: key("rotate"),
                created_at_unix_seconds: NOW,
                client_id: CONSUMER_CLIENT.to_owned(),
                expected_client_epoch: 1,
                expected_key_epoch: 1,
                expected_grant_epoch: 1,
                action: ClientLifecycleAction::RotateKey {
                    key_id: "consumer-key-2".to_owned(),
                    verifying_key: signing_key(ROTATED_SEED).verifying_key().to_bytes(),
                },
            },
            NOW,
        )
        .await
        .unwrap();
    let rotated = token(
        &mut fixture.service,
        CONSUMER_CLIENT,
        "consumer-key-2",
        ROTATED_SEED,
    )
    .await
    .unwrap();
    let refused = submit(
        &fixture,
        &rotated,
        assessment_request("old-key", &one, &two, &key("old-key")),
    )
    .await
    .unwrap_err();
    assert_eq!(code(refused).0, "evidence-signature-refused");
    // A fresh handle rebuilds the ledger, authenticating the record the retired key signed.
    let clock = Arc::clone(&fixture.clock);
    fixture
        .service
        .set_evidence_clock(Arc::new(move || clock.load(Ordering::SeqCst)));
    let (wire, signature) = assessment("new-key", &one, &two, &key("new-key"), ROTATED_SEED);
    let accepted = submit(
        &fixture,
        &rotated,
        request(SubmittedEvidenceRecord::Assessment { wire }, signature),
    )
    .await
    .unwrap();
    assert_eq!(accepted.outcome, DeliveryOutcome::Accepted);

    fixture
        .service
        .manage_client_lifecycle(
            &manager,
            ClientLifecycleCommand {
                idempotency_key: key("disable"),
                created_at_unix_seconds: NOW,
                client_id: CONSUMER_CLIENT.to_owned(),
                expected_client_epoch: 1,
                expected_key_epoch: 2,
                expected_grant_epoch: 1,
                action: ClientLifecycleAction::DisableAuthority,
            },
            NOW,
        )
        .await
        .unwrap();
    let (wire, signature) = assessment("disabled", &one, &two, &key("disabled"), ROTATED_SEED);
    let refused = submit(
        &fixture,
        &rotated,
        request(SubmittedEvidenceRecord::Assessment { wire }, signature),
    )
    .await
    .unwrap_err();
    assert!(
        matches!(refused, ServiceError::ClientAuth(_)),
        "{refused:?}"
    );
}

#[tokio::test]
async fn transitions_follow_the_ledger_actor_rule() {
    let fixture = fixture().await;
    let (one, two) = (&fixture.members[0], &fixture.members[1]);
    let record = submit(
        &fixture,
        &fixture.consumer,
        assessment_request("assessment-1", one, two, &key("record")),
    )
    .await
    .unwrap();
    let forbidden = withdrawal(
        "withdraw-by-other",
        two,
        record.record.clone(),
        &record.content_digest,
        &key("withdraw-other"),
        CONSUMER_SEED,
    );
    let refused = transition(&fixture, forbidden).await.unwrap_err();
    assert_eq!(code(refused).0, "evidence-transition-forbidden");

    let allowed = withdrawal(
        "withdraw",
        one,
        record.record.clone(),
        &record.content_digest,
        &key("withdraw"),
        CONSUMER_SEED,
    );
    let first = transition(&fixture, allowed.clone()).await.unwrap();
    assert_eq!(first.outcome, DeliveryOutcome::Accepted);
    assert_eq!(first.lifecycle_status, LifecycleStatus::Withdrawn);
    assert_eq!(first.record, record.record);
    assert_eq!(first.ingested_at_unix_seconds, NOW);
    fixture.clock.store(NOW + 3, Ordering::SeqCst);
    let replay = transition(&fixture, allowed).await.unwrap();
    assert_eq!(replay.outcome, DeliveryOutcome::DuplicateDelivery);
    assert_eq!(
        (replay.lifecycle_status, replay.ingested_at_unix_seconds),
        (LifecycleStatus::Withdrawn, NOW)
    );
}

#[tokio::test]
async fn operator_and_route_share_one_intake_and_one_rebuild() {
    let fixture = fixture().await;
    let (one, two, three) = (
        &fixture.members[0],
        &fixture.members[1],
        &fixture.members[2],
    );
    let routed = submit(
        &fixture,
        &fixture.consumer,
        assessment_request("routed", one, two, &key("routed")),
    )
    .await
    .unwrap();
    // The operator tool's submission: a configured trusted signer, no workload.
    let (wire, signature_hex) = signed_wire!(
        AssessmentWire,
        ASSESSMENT_SCHEMA,
        assessment_content(
            CONSUMER_APPLICATION,
            "operator",
            OPERATOR_HANDLE,
            two,
            &key("operator")
        ),
        OPERATOR_SEED
    );
    let operator = EvidenceRecordSubmission {
        record: PersistedRecord::Assessment { wire },
        signature_hex,
        provenance: EvidenceProvenance {
            channel: ProvenanceChannel::DirectObservation,
            source_application_id: ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
            observation_opportunity_id: ObservationOpportunityId::new("operator").unwrap(),
        },
        authority: RecordAuthorityDeclaration {
            purposes: BTreeSet::from([RegisteredPurposeId::new("moderation").unwrap()]),
            conflicts: BTreeSet::new(),
            independence_dependencies: BTreeSet::new(),
        },
        protected_references: vec![],
        retention: RetentionPolicy::RetainedUntilExpiry,
    };
    let receipt = fixture
        .service
        .evidence_intake()
        .admit_record(&tenant(), operator.clone(), &EvidenceSigner::TrustedActor)
        .await
        .unwrap();
    assert_eq!(receipt.outcome, DeliveryOutcome::Accepted);

    // Erase the route-submitted record, then open a second intake on the same store the way the
    // offline tool does: the rebuild authenticates trusted-signer and workload entries alike,
    // including the workload record's tombstone.
    let mut erasure = withdrawal(
        "erase",
        three,
        routed.record.clone(),
        &routed.content_digest,
        &key("erase"),
        CONSUMER_SEED,
    );
    erasure.transition.content.kind = TransitionKind::Erasure;
    let (signature_sha256, content_digest, signature_hex) =
        sign(&erasure.transition.content, CONSUMER_SEED);
    erasure.transition.signature_sha256 = signature_sha256;
    erasure.transition.content_digest = content_digest;
    erasure.signature_hex = signature_hex;
    let erased = transition(&fixture, erasure).await.unwrap();
    assert_eq!(erased.lifecycle_status, LifecycleStatus::Erased);

    let clock = Arc::clone(&fixture.clock);
    let offline = EvidenceIntake::new(
        Arc::new(fixture.store.clone()),
        Some(
            fixture
                .service
                .service()
                .core
                .contextual_evidence()
                .unwrap()
                .keys()
                .clone(),
        ),
        Arc::new(move || clock.load(Ordering::SeqCst)),
    );
    offline.prepare_tenant(&tenant()).await.unwrap();
    let replay = offline
        .admit_record(&tenant(), operator, &EvidenceSigner::TrustedActor)
        .await
        .unwrap();
    assert_eq!(replay.outcome, DeliveryOutcome::DuplicateDelivery);
    assert_eq!(
        replay.ingested_at_unix_seconds,
        receipt.ingested_at_unix_seconds
    );
}

#[tokio::test]
async fn header_key_must_equal_the_wire_key() {
    let fixture = fixture().await;
    let request = assessment_request(
        "assessment-1",
        &fixture.members[0],
        &fixture.members[1],
        &key("wire-key"),
    );
    let refused = fixture
        .service
        .read_authority()
        .prepare_evidence_record(&fixture.consumer, &key("other-key"), request, NOW)
        .err()
        .unwrap();
    assert_eq!(code(refused).0, "malformed-request");
}

#[tokio::test]
async fn identifiers_outside_the_application_namespace_are_refused() {
    let fixture = fixture().await;
    let mut request = assessment_request(
        "assessment-1",
        &fixture.members[0],
        &fixture.members[1],
        &key("namespace"),
    );
    request.authority.independence_dependencies =
        BTreeSet::from([UpstreamFactId::new("someone-else:fact").unwrap()]);
    let refused = submit(&fixture, &fixture.consumer, request)
        .await
        .unwrap_err();
    let (code, detail) = code(refused);
    assert_eq!(code, "evidence-scope-refused");
    assert!(detail.contains("independence_dependencies"), "{detail}");
}

#[tokio::test]
async fn intake_without_attestation_custody_is_unconfigured() {
    let fixture = fixture_with(false).await;
    let request = assessment_request(
        "assessment-1",
        &fixture.members[0],
        &fixture.members[1],
        &key("unconfigured"),
    );
    let refused = submit(&fixture, &fixture.consumer, request)
        .await
        .unwrap_err();
    assert_eq!(code(refused).0, "contextual-evidence-unconfigured");
}
