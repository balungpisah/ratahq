//! Service tests for workload evidence intake (`docs/plans/2026-11-10-platform-trust-api.md` §2).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicU8, AtomicU64, Ordering},
    },
};

use ed25519_dalek::Signer;
use ratahq_store::{EvidenceV2Store, InMemoryStore};
use ratahq_tenancy::domain::{ApplicationId, TenantId};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{
    ServiceError,
    client_auth::{CLIENT_ASSERTION_TYPE, ClientAssertionRequest, TokenEntropy},
    consumer::{
        ApplicationLifecycleAction, ApplicationLifecycleCommand, ClientLifecycleAction,
        ClientLifecycleCommand, EvidenceRecordRequest, EvidenceTransitionRequest,
        ManagementOnboardingCommand, SubmittedEvidenceRecord, SubmittedProtectedReference,
        SubmittedProvenance,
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
/// A second platform of the same tenant, onboarded from its own approved package.
const SECOND_APPLICATION: &str = "application-second-write-path";
const SECOND_CLIENT: &str = "client-second-write-path";
const SECOND_KEY: &str = "second-write-path-key";
const SECOND_SEED: u8 = 23;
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
            master_secret: None,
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
    /// The second platform's token and its own members.
    second: String,
    second_members: Vec<String>,
    /// A consumer-application membership that is provisioned and then suspended.
    suspended: String,
}

/// The management authority with a second approved package: another application of the same
/// tenant with its own workload client.
fn management_authority_with_second_platform() -> crate::consumer::InitialManagementAuthority {
    let mut authority = initial_management_authority();
    let mut second = authority.approved_packages[0].clone();
    second.application_template.application = ApplicationId::new(SECOND_APPLICATION).unwrap();
    second.application_template.credential_references =
        BTreeSet::from([ratahq_tenancy::domain::CredentialReference::new(
            "credential-second-write-path",
        )
        .unwrap()]);
    second.registration.client_id = SECOND_CLIENT.to_owned();
    second.registration.key_id = SECOND_KEY.to_owned();
    second.registration.verifying_key = signing_key(SECOND_SEED).verifying_key().to_bytes();
    second.registration.workload_id = "workload-second-write-path".to_owned();
    second.registration.application_id = SECOND_APPLICATION.to_owned();
    second.registration.credential_reference = "credential-second-write-path".to_owned();
    second.grant.client_id = SECOND_CLIENT.to_owned();
    second.grant.workload_id = "workload-second-write-path".to_owned();
    second.grant.application_id = SECOND_APPLICATION.to_owned();
    authority.approved_packages.push(second);
    authority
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
        .commit(|owner| {
            owner.install_initial_management_authority(management_authority_with_second_platform())
        })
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
    service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: key("onboard-second"),
                created_at_unix_seconds: NOW,
                application_id: SECOND_APPLICATION.to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let consumer = token(&mut service, CONSUMER_CLIENT, CONSUMER_KEY, CONSUMER_SEED)
        .await
        .unwrap();
    let second = token(&mut service, SECOND_CLIENT, SECOND_KEY, SECOND_SEED)
        .await
        .unwrap();
    let mut provisioned = BTreeMap::new();
    for (application, subject) in [
        (CONSUMER_APPLICATION, "member-one"),
        (CONSUMER_APPLICATION, "member-two"),
        (CONSUMER_APPLICATION, "member-three"),
        (CONSUMER_APPLICATION, "member-four"),
        (CONSUMER_APPLICATION, "member-suspended"),
        (SECOND_APPLICATION, "second-one"),
        (SECOND_APPLICATION, "second-two"),
        (SECOND_APPLICATION, "second-three"),
    ] {
        let membership = service
            .commit(|owner| {
                owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                    application: application.to_owned(),
                    tenant: TENANT.to_owned(),
                    subject: subject.to_owned(),
                    participation_epoch: format!("epoch-{subject}"),
                    account_user: format!("user-{subject}"),
                })
            })
            .await
            .unwrap();
        provisioned.insert(subject, membership);
    }
    let suspended = provisioned["member-suspended"].clone();
    service
        .commit(|owner| {
            owner.transition_identity_membership(
                MANAGEMENT_CLIENT,
                &suspended.membership,
                ratahq_identity::MembershipTransition::Suspend,
                "evidence-test",
            )
        })
        .await
        .unwrap();
    let members = ["member-one", "member-two", "member-three", "member-four"]
        .map(|subject| provisioned[subject].handle.clone())
        .to_vec();
    let second_members = ["second-one", "second-two", "second-three"]
        .map(|subject| provisioned[subject].handle.clone())
        .to_vec();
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
        second,
        second_members,
        suspended: suspended.handle,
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

/// An assessment of `content` re-epoched to `key_epoch` and signed under `seed`.
fn signed_at_epoch(
    mut content: AssessmentContent,
    key_epoch: u64,
    seed: u8,
) -> (AssessmentWire, String) {
    content.envelope.key_epoch = key_epoch;
    signed_wire!(AssessmentWire, ASSESSMENT_SCHEMA, content, seed)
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
    transition_in(
        CONSUMER_APPLICATION,
        TransitionKind::Withdrawal,
        transition,
        actor,
        target,
        predecessor,
        delivery,
        seed,
    )
}

#[allow(clippy::too_many_arguments)]
fn transition_in(
    application: &str,
    kind: TransitionKind,
    transition: &str,
    actor: &str,
    target: EvidenceRecordRef,
    predecessor: &str,
    delivery: &str,
    seed: u8,
) -> EvidenceTransitionRequest {
    let content = EvidenceLifecycleTransitionContent {
        transition_id: TransitionId::new(format!("{application}:{transition}")).unwrap(),
        actor_handle: MembershipHandle::new(actor).unwrap(),
        idempotency_key: IdempotencyKey::new(delivery).unwrap(),
        key_epoch: 1,
        target,
        kind,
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
        .submit(fixture.service.read_authority_handle())
        .await
}

async fn transition(
    fixture: &Fixture,
    request: EvidenceTransitionRequest,
) -> Result<crate::EvidenceTransitionReceipt, ServiceError> {
    transition_as(fixture, &fixture.consumer, request).await
}

async fn transition_as(
    fixture: &Fixture,
    token: &str,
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
        .prepare_evidence_transition(token, &header, request, NOW)?
        .submit(fixture.service.read_authority_handle())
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
                    channel: ProvenanceChannel::ConsumerDeclaration,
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
                client_id: MANAGEMENT_CLIENT.to_owned(),
                key_id: MANAGEMENT_KEY.to_owned(),
                key_epoch: 1,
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
    // exactly like a record that does not exist, for transitions and resolutions alike. The
    // resolutions name an outcome this application does own, so only the assessment's
    // ownership decides their answer.
    foreign_record(&fixture, CONSUMER_APPLICATION, "planted").await;
    let three = &fixture.members[2];
    let owned_outcome = owned_outcome(&fixture, three, two).await;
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
                outcome_id: owned_outcome.clone(),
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

    // Control: the same resolution over an assessment this application owns is admitted.
    let owned = submit(
        &fixture,
        &fixture.consumer,
        assessment_request("assessment-owned", one, two, &key("assessment-owned")),
    )
    .await
    .unwrap();
    let EvidenceRecordRef::Assessment(owned_assessment) = owned.record else {
        unreachable!()
    };
    let (resolution, signature) = signed_wire!(
        ResolutionWire,
        RESOLUTION_SCHEMA,
        ResolutionContent {
            resolution_id: ResolutionId::new(local("resolve-owned")).unwrap(),
            envelope: envelope(two, &key("resolve-owned")),
            assessment_id: owned_assessment,
            outcome_id: owned_outcome,
            bearing: ResolutionBearing::Contradicts,
            finding_justification: "finding".to_owned(),
        },
        CONSUMER_SEED
    );
    let resolved = submit(
        &fixture,
        &fixture.consumer,
        request(
            SubmittedEvidenceRecord::Resolution { wire: resolution },
            signature,
        ),
    )
    .await
    .unwrap();
    assert_eq!(resolved.outcome, DeliveryOutcome::Accepted);
}

/// An outcome this application owns, recorded by `actor` about `subject`.
async fn owned_outcome(fixture: &Fixture, actor: &str, subject: &str) -> OutcomeId {
    let (outcome, signature) = signed_wire!(
        OutcomeWire,
        OUTCOME_SCHEMA,
        OutcomeContent {
            outcome_id: OutcomeId::new(local("outcome-owned")).unwrap(),
            envelope: envelope(actor, &key("outcome-owned")),
            subject_handle: MembershipHandle::new(subject).unwrap(),
            outcome_type: OutcomeTypeId::new("outcome-type-1").unwrap(),
            upstream_fact: UpstreamFactId::new(local("fact-outcome")).unwrap(),
            assessed_record: None,
        },
        CONSUMER_SEED
    );
    let receipt = submit(
        fixture,
        &fixture.consumer,
        request(
            SubmittedEvidenceRecord::Outcome { wire: outcome },
            signature,
        ),
    )
    .await
    .unwrap();
    let EvidenceRecordRef::Outcome(id) = receipt.record else {
        unreachable!()
    };
    id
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
    // The new key at the retired epoch is refused: key_epoch names the client's current key.
    let (wire, signature) =
        assessment("stale-epoch", &one, &two, &key("stale-epoch"), ROTATED_SEED);
    let (refused, detail) = code(
        submit(
            &fixture,
            &rotated,
            request(SubmittedEvidenceRecord::Assessment { wire }, signature),
        )
        .await
        .unwrap_err(),
    );
    assert_eq!(refused, "evidence-signature-refused");
    assert!(detail.contains("key_epoch"), "{detail}");
    let (wire, signature) = signed_at_epoch(
        assessment_content(CONSUMER_APPLICATION, "new-key", &one, &two, &key("new-key")),
        2,
        ROTATED_SEED,
    );
    let accepted = submit(
        &fixture,
        &rotated,
        request(SubmittedEvidenceRecord::Assessment { wire }, signature),
    )
    .await
    .unwrap();
    assert_eq!(accepted.outcome, DeliveryOutcome::Accepted);
    // An identical retry of the record signed before the rotation is refused, not replayed:
    // the retired key no longer verifies. Its original receipt stays durable.
    let refused = submit(
        &fixture,
        &rotated,
        assessment_request("before-rotation", &one, &two, &key("before")),
    )
    .await
    .unwrap_err();
    assert_eq!(code(refused).0, "evidence-signature-refused");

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
    let (wire, signature) = signed_at_epoch(
        assessment_content(
            CONSUMER_APPLICATION,
            "disabled",
            &one,
            &two,
            &key("disabled"),
        ),
        2,
        ROTATED_SEED,
    );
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

/// A new directory of one test, which removes it at its end.
fn scratch_directory() -> std::path::PathBuf {
    let mut random = [0_u8; 8];
    getrandom::fill(&mut random).unwrap();
    let directory = std::env::temp_dir().join(format!("ratahq-removals-{}", hex(&random)));
    std::fs::create_dir(&directory).unwrap();
    directory
}

async fn join(
    service: &mut PersistedService<InMemoryStore>,
    who: &str,
) -> ratahq_identity::domain::MembershipId {
    let provisioned = service
        .commit(|owner| {
            owner.provision_identity_membership(crate::IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: TENANT.to_owned(),
                subject: format!("member-{who}"),
                participation_epoch: format!("epoch-{who}"),
                account_user: format!("user-{who}"),
            })
        })
        .await
        .unwrap();
    ratahq_identity::domain::MembershipId::new(provisioned.membership).unwrap()
}

/// Membership ids are a counter, which goes back with an older copy of the store. The id of a
/// listed departure that the copy does not know is not given out again: the list would end the
/// new membership at the next start.
#[tokio::test]
async fn the_id_of_a_listed_departure_is_not_issued_again() {
    let mut fixture = fixture().await;
    let older = fixture.store.detached_copy_for_test();
    let first = join(&mut fixture.service, "returning").await;
    fixture
        .service
        .commit(|owner| owner.reapply_departure(&first, ratahq_identity::DepartureStage::Closed))
        .await
        .unwrap();
    let directory = scratch_directory();
    let list = directory.join("removals.jsonl");
    fixture.service.create_removals(&list).unwrap();
    let settled = fixture.service.settle_removals(&list).await.unwrap();
    assert_eq!((settled.listed, settled.appended), (1, 1));

    let restarted = || PersistedService::start(evidence_config(true), older.clone());
    let mut restored = restarted().await.unwrap();
    let settled = restored.settle_removals(&list).await.unwrap();
    assert_eq!((settled.listed, settled.not_present), (1, 1));
    let second = join(&mut restored, "returning").await;
    assert_ne!(first, second);

    let mut again = restarted().await.unwrap();
    let settled = again.settle_removals(&list).await.unwrap();
    assert_eq!((settled.departures_applied, settled.not_present), (0, 1));
    assert_eq!(
        again
            .service()
            .identity()
            .membership(&second)
            .unwrap()
            .state,
        ratahq_identity::MembershipState::Active
    );
    std::fs::remove_dir_all(&directory).unwrap();
}

/// A copy that went on without the list can have given a departed person's membership id to
/// somebody else. Neither ending that membership nor passing over the departure is right.
#[tokio::test]
async fn a_listed_departure_whose_id_belongs_to_somebody_else_refuses_the_start() {
    let mut fixture = fixture().await;
    let older = fixture.store.detached_copy_for_test();
    let departed = join(&mut fixture.service, "leaving").await;
    fixture
        .service
        .commit(|owner| owner.reapply_departure(&departed, ratahq_identity::DepartureStage::Closed))
        .await
        .unwrap();
    let directory = scratch_directory();
    let list = directory.join("removals.jsonl");
    fixture.service.create_removals(&list).unwrap();
    fixture.service.settle_removals(&list).await.unwrap();
    let listed = std::fs::read(&list).unwrap();

    let mut other = PersistedService::start(evidence_config(true), older)
        .await
        .unwrap();
    assert_eq!(join(&mut other, "somebody-else").await, departed);
    let revision = other.revision();
    match other.settle_removals(&list).await {
        Err(ServiceError::RemovalsRefused { detail }) => {
            assert!(
                detail.starts_with("line 2 is the departure of a membership"),
                "{detail}"
            );
            assert!(!detail.contains(departed.as_str()), "{detail}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(other.revision(), revision);
    assert_eq!(std::fs::read(&list).unwrap(), listed);
    assert_eq!(
        other
            .service()
            .identity()
            .membership(&departed)
            .unwrap()
            .state,
        ratahq_identity::MembershipState::Active
    );
    std::fs::remove_dir_all(&directory).unwrap();
}

/// An erasure is undone by going back to an older copy of the store, and the removals list does
/// it again. The erased record's content is gone from that copy too.
#[tokio::test]
async fn a_listed_erasure_is_applied_again_to_an_older_copy() {
    let mut fixture = fixture().await;
    let directory = scratch_directory();
    let list = directory.join("removals.jsonl");
    fixture.service.create_removals(&list).unwrap();
    let settled = fixture.service.settle_removals(&list).await.unwrap();
    assert_eq!(settled, crate::removals::RemovalsSettled::default());

    let (one, two) = (fixture.members[0].clone(), fixture.members[1].clone());
    let record = submit(
        &fixture,
        &fixture.consumer,
        assessment_request("erased-later", &one, &two, &key("record")),
    )
    .await
    .unwrap();
    let older = fixture.store.detached_copy_for_test();
    let no_custody_store = older.detached_copy_for_test();
    let erasure = transition_in(
        CONSUMER_APPLICATION,
        TransitionKind::Erasure,
        "erase",
        &fixture.members[2],
        record.record.clone(),
        &record.content_digest,
        &key("erase"),
        CONSUMER_SEED,
    );
    let erased = transition(&fixture, erasure).await.unwrap();
    assert_eq!(erased.lifecycle_status, LifecycleStatus::Erased);

    let available = |store: InMemoryStore| async move {
        let row = store
            .evidence_records_page(TENANT, None, 10)
            .await
            .unwrap()
            .rows
            .remove(0);
        matches!(row.payload, ratahq_store::EvidencePayload::Available { .. })
    };
    assert!(!available(fixture.store.clone()).await);
    // Without the list the older copy has the content again.
    assert!(available(older.clone()).await);
    let restarted = || PersistedService::start(evidence_config(true), older.clone());
    let mut restored = restarted().await.unwrap();
    let settled = restored.settle_removals(&list).await.unwrap();
    assert_eq!(
        settled,
        crate::removals::RemovalsSettled {
            listed: 1,
            erasures_applied: 1,
            ..Default::default()
        }
    );
    assert!(!available(older.clone()).await);
    // The next start finds nothing to do.
    let settled = restarted()
        .await
        .unwrap()
        .settle_removals(&list)
        .await
        .unwrap();
    assert_eq!((settled.listed, settled.erasures_applied), (1, 0));

    // A new list takes in what the database already holds.
    let second = directory.join("second.jsonl");
    let mut restarted = restarted().await.unwrap();
    restarted.create_removals(&second).unwrap();
    let settled = restarted.settle_removals(&second).await.unwrap();
    assert_eq!((settled.listed, settled.appended), (1, 1));

    // Without evidence custody the erasure cannot be applied, so the start is refused.
    let mut without = PersistedService::start(evidence_config(false), no_custody_store)
        .await
        .unwrap();
    assert!(matches!(
        without.settle_removals(&list).await,
        Err(ServiceError::RemovalsRefused { .. })
    ));
    std::fs::remove_dir_all(&directory).unwrap();
}

/// A listed erasure wins over what became of the record in a copy that did not know it: a
/// correction and a revocation end a record, but they leave its content.
#[tokio::test]
async fn a_listed_erasure_wins_over_a_correction_or_revocation_in_an_older_copy() {
    for kind in [TransitionKind::Correction, TransitionKind::Revocation] {
        let mut fixture = fixture().await;
        let directory = scratch_directory();
        let list = directory.join("removals.jsonl");
        fixture.service.create_removals(&list).unwrap();
        fixture.service.settle_removals(&list).await.unwrap();
        let (one, two) = (fixture.members[0].clone(), fixture.members[1].clone());
        let mut receipts = Vec::new();
        for id in ["erased", "successor"] {
            let request = assessment_request(id, &one, &two, &key(id));
            receipts.push(submit(&fixture, &fixture.consumer, request).await.unwrap());
        }
        let older = fixture.store.detached_copy_for_test();
        let change = |kind, id: &str, actor: &str| {
            transition_in(
                CONSUMER_APPLICATION,
                kind,
                id,
                actor,
                receipts[0].record.clone(),
                &receipts[0].content_digest,
                &key(id),
                CONSUMER_SEED,
            )
        };
        let erasure = change(TransitionKind::Erasure, "erase", &fixture.members[2]);
        transition(&fixture, erasure).await.unwrap();

        // The older copy goes on without the list.
        let start = || PersistedService::start(evidence_config(true), older.clone());
        fixture.service = start().await.unwrap();
        fixture.service.set_evidence_clock(Arc::new(|| NOW + 5));
        let mut ended = change(kind, "end", &one);
        if kind == TransitionKind::Correction {
            ended.transition.content.successor = Some(SuccessorRef {
                record: receipts[1].record.clone(),
                content_digest: receipts[1].content_digest.clone(),
            });
        } else {
            ended = change(kind, "end", &fixture.members[3]);
        }
        let (signature_sha256, content_digest, signature_hex) =
            sign(&ended.transition.content, CONSUMER_SEED);
        ended.transition.signature_sha256 = signature_sha256;
        ended.transition.content_digest = content_digest;
        ended.signature_hex = signature_hex;
        transition(&fixture, ended).await.unwrap();
        // The author of an erasure still cannot erase a record that has ended.
        let late = change(TransitionKind::Erasure, "late", &fixture.members[2]);
        transition(&fixture, late).await.unwrap_err();

        for applied in [1, 0] {
            let settled = start().await.unwrap().settle_removals(&list).await.unwrap();
            assert_eq!(
                (settled.listed, settled.erasures_applied),
                (1, applied),
                "{kind:?}"
            );
            let row = older
                .get_evidence_record(
                    TENANT,
                    "assessment",
                    &format!("{CONSUMER_APPLICATION}:erased"),
                )
                .await
                .unwrap()
                .unwrap();
            assert!(!matches!(
                row.payload,
                ratahq_store::EvidencePayload::Available { .. }
            ));
        }
        std::fs::remove_dir_all(&directory).unwrap();
    }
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

/// One Idempotency-Key used by two platforms of one tenant is two deliveries: neither sees a
/// conflict, each replay returns that platform's own receipt, and a rebuild keeps them apart.
#[tokio::test]
async fn two_applications_of_one_tenant_keep_separate_idempotency_keys() {
    let mut fixture = fixture().await;
    let shared = key("shared-across-platforms");
    let (mine_one, mine_two) = (fixture.members[0].clone(), fixture.members[1].clone());
    let (theirs_one, theirs_two) = (
        fixture.second_members[0].clone(),
        fixture.second_members[1].clone(),
    );
    let mine = assessment_request("assessment-1", &mine_one, &mine_two, &shared);
    let (wire, signature) = signed_wire!(
        AssessmentWire,
        ASSESSMENT_SCHEMA,
        assessment_content(
            SECOND_APPLICATION,
            "assessment-1",
            &theirs_one,
            &theirs_two,
            &shared
        ),
        SECOND_SEED
    );
    let theirs = request(SubmittedEvidenceRecord::Assessment { wire }, signature);
    let their_first = submit(&fixture, &fixture.second, theirs.clone())
        .await
        .unwrap();
    let my_first = submit(&fixture, &fixture.consumer, mine.clone())
        .await
        .unwrap();
    assert_eq!(their_first.outcome, DeliveryOutcome::Accepted);
    assert_eq!(my_first.outcome, DeliveryOutcome::Accepted);
    assert_ne!(their_first.record, my_first.record);

    let shared_transition = key("shared-transition");
    let my_withdrawal = withdrawal(
        "withdraw",
        &mine_one,
        my_first.record.clone(),
        &my_first.content_digest,
        &shared_transition,
        CONSUMER_SEED,
    );
    let their_withdrawal = transition_in(
        SECOND_APPLICATION,
        TransitionKind::Withdrawal,
        "withdraw",
        &theirs_one,
        their_first.record.clone(),
        &their_first.content_digest,
        &shared_transition,
        SECOND_SEED,
    );
    for (token, request) in [
        (fixture.consumer.clone(), my_withdrawal.clone()),
        (fixture.second.clone(), their_withdrawal.clone()),
    ] {
        let applied = transition_as(&fixture, &token, request).await.unwrap();
        assert_eq!(applied.outcome, DeliveryOutcome::Accepted);
    }

    // A fresh intake rebuilds the ledger from the store; every replay is still its own.
    let clock = Arc::clone(&fixture.clock);
    fixture
        .service
        .set_evidence_clock(Arc::new(move || clock.load(Ordering::SeqCst)));
    for (token, request, first) in [
        (&fixture.consumer, mine, &my_first),
        (&fixture.second, theirs, &their_first),
    ] {
        let replay = submit(&fixture, token, request).await.unwrap();
        assert_eq!(replay.outcome, DeliveryOutcome::DuplicateDelivery);
        assert_eq!(
            (&replay.record, &replay.content_digest),
            (&first.record, &first.content_digest)
        );
    }
    for (token, request, record) in [
        (&fixture.consumer, my_withdrawal, &my_first.record),
        (&fixture.second, their_withdrawal, &their_first.record),
    ] {
        let replay = transition_as(&fixture, token, request).await.unwrap();
        assert_eq!(replay.outcome, DeliveryOutcome::DuplicateDelivery);
        assert_eq!(&replay.record, record);
    }
}

/// Records that each name `outsider` in exactly one person-handle position, every other
/// handle an admitted member.
fn records_naming(
    fixture: &Fixture,
    outsider: &str,
    label: &str,
) -> Vec<(String, EvidenceRecordRequest)> {
    let [one, two, three, ..] = &fixture.members[..] else {
        unreachable!()
    };
    let handle = |value: &str| MembershipHandle::new(value).unwrap();
    let event = |subject: &str, delivery: &str| {
        let (wire, signature) = signed_wire!(
            TypedInteractionEventWire,
            TYPED_INTERACTION_EVENT_SCHEMA,
            TypedInteractionEventContent {
                event_id: EventId::new(local(delivery)).unwrap(),
                envelope: envelope(one, &key(delivery)),
                subject_handle: handle(subject),
                room_id: RoomId::new("room-1").unwrap(),
                event_type: RegisteredEventType::new("typed-vote").unwrap(),
                upstream_fact: UpstreamFactId::new(local(delivery)).unwrap(),
            },
            CONSUMER_SEED
        );
        request(SubmittedEvidenceRecord::Event { wire }, signature)
    };
    let outcome = |subject: &str, delivery: &str| {
        let (wire, signature) = signed_wire!(
            OutcomeWire,
            OUTCOME_SCHEMA,
            OutcomeContent {
                outcome_id: OutcomeId::new(local(delivery)).unwrap(),
                envelope: envelope(one, &key(delivery)),
                subject_handle: handle(subject),
                outcome_type: OutcomeTypeId::new("outcome-type-1").unwrap(),
                upstream_fact: UpstreamFactId::new(local(delivery)).unwrap(),
                assessed_record: None,
            },
            CONSUMER_SEED
        );
        request(SubmittedEvidenceRecord::Outcome { wire }, signature)
    };
    let boundary = |target: &str, delivery: &str| {
        let (wire, signature) = signed_wire!(
            BoundaryActionWire,
            BOUNDARY_ACTION_SCHEMA,
            BoundaryActionContent {
                boundary_action_id: BoundaryActionId::new(local(delivery)).unwrap(),
                envelope: envelope_in(
                    CONSUMER_APPLICATION,
                    one,
                    &key(delivery),
                    VisibilityDefault::Personal,
                    PortabilityDefault::Personal,
                ),
                target_handle: handle(target),
                action: BoundaryActionKind::Block,
            },
            CONSUMER_SEED
        );
        request(SubmittedEvidenceRecord::BoundaryAction { wire }, signature)
    };
    let safety = |subject: &str, source: &str, delivery: &str| {
        let (wire, signature) = signed_wire!(
            SafetyReportWire,
            SAFETY_REPORT_SCHEMA,
            SafetyReportContent {
                safety_report_id: SafetyReportId::new(local(delivery)).unwrap(),
                envelope: envelope_in(
                    CONSUMER_APPLICATION,
                    one,
                    &key(delivery),
                    VisibilityDefault::RestrictedSafety,
                    PortabilityDefault::RestrictedSafety,
                ),
                subject_handle: handle(subject),
                justification: "reported unsafe conduct".to_owned(),
                corroborations: vec![CorroborationRef {
                    source_handle: handle(source),
                    evidence_sha256: digest(b"corroboration"),
                }],
            },
            CONSUMER_SEED
        );
        request(SubmittedEvidenceRecord::SafetyReport { wire }, signature)
    };
    let claim = |subject: &str, delivery: &str| {
        let (wire, signature) = signed_wire!(
            PortableClaimWire,
            PORTABLE_CLAIM_SCHEMA,
            PortableClaimContent {
                portable_claim_id: PortableClaimId::new(local(delivery)).unwrap(),
                envelope: envelope(one, &key(delivery)),
                subject_handle: handle(subject),
                purpose: RegisteredPurposeId::new("moderation").unwrap(),
                meaning: VouchMeaning::DirectObservation,
                registered_meaning_id: None,
            },
            CONSUMER_SEED
        );
        request(SubmittedEvidenceRecord::PortableClaim { wire }, signature)
    };
    let named = |field: &str| format!("{label}-{field}");
    vec![
        (
            named("actor"),
            assessment_request(&named("actor"), outsider, two, &named("actor")),
        ),
        (
            named("assessment-subject"),
            assessment_request(
                &named("assessment-subject"),
                one,
                outsider,
                &named("assessment-subject"),
            ),
        ),
        (
            named("event-subject"),
            event(outsider, &named("event-subject")),
        ),
        (
            named("outcome-subject"),
            outcome(outsider, &named("outcome-subject")),
        ),
        (
            named("boundary-target"),
            boundary(outsider, &named("boundary-target")),
        ),
        (
            named("safety-subject"),
            safety(outsider, three, &named("safety-subject")),
        ),
        (
            named("safety-source"),
            safety(two, outsider, &named("safety-source")),
        ),
        (
            named("claim-subject"),
            claim(outsider, &named("claim-subject")),
        ),
    ]
}

/// Every person handle a record names is admitted like the actor, and an unknown handle, a
/// member of another application and a suspended member all answer the same.
#[tokio::test]
async fn every_handle_a_record_names_is_admitted_and_refused_alike() {
    let fixture = fixture().await;
    let outsiders = [
        ("unknown", "0123456789abcdef0123456789abcdef".to_owned()),
        ("foreign", fixture.second_members[0].clone()),
        ("suspended", fixture.suspended.clone()),
    ];
    let mut answers = Vec::new();
    for (label, outsider) in &outsiders {
        for (position, request) in records_naming(&fixture, outsider, label) {
            let refused = submit(&fixture, &fixture.consumer, request)
                .await
                .expect_err(&position);
            answers.push((position, code(refused)));
        }
        let refused = transition(
            &fixture,
            withdrawal(
                &format!("{label}-transition"),
                outsider,
                EvidenceRecordRef::Assessment(AssessmentId::new(local("any")).unwrap()),
                &digest(b"x"),
                &key(&format!("{label}-transition")),
                CONSUMER_SEED,
            ),
        )
        .await
        .unwrap_err();
        answers.push((format!("{label}-transition-actor"), code(refused)));
    }
    let first = answers[0].1.clone();
    assert_eq!(first.0, "membership-not-admitted");
    for (position, answer) in &answers {
        assert_eq!(answer, &first, "{position}");
    }
    // Control: the same records naming members only are admitted.
    for (position, request) in records_naming(&fixture, &fixture.members[3], "member") {
        let receipt = submit(&fixture, &fixture.consumer, request)
            .await
            .expect(&position);
        assert_eq!(receipt.outcome, DeliveryOutcome::Accepted, "{position}");
    }
}

/// A platform's evidence is what the platform declares: any other provenance channel is a
/// malformed request, for records and transitions alike.
#[tokio::test]
async fn workload_provenance_is_a_platform_declaration() {
    let fixture = fixture().await;
    let (one, two) = (&fixture.members[0], &fixture.members[1]);
    for channel in [
        ProvenanceChannel::DirectObservation,
        ProvenanceChannel::PropagatedOrInferred,
    ] {
        let mut record = assessment_request("assessment-1", one, two, &key("channel"));
        record.provenance.channel = channel;
        let (refused, detail) = code(
            submit(&fixture, &fixture.consumer, record)
                .await
                .unwrap_err(),
        );
        assert_eq!(refused, "malformed-request");
        assert!(detail.contains("consumer-declaration"), "{detail}");
        let mut change = withdrawal(
            "withdraw",
            one,
            EvidenceRecordRef::Assessment(AssessmentId::new(local("assessment-1")).unwrap()),
            &digest(b"x"),
            &key("channel-transition"),
            CONSUMER_SEED,
        );
        change.provenance.channel = channel;
        assert_eq!(
            code(transition(&fixture, change).await.unwrap_err()).0,
            "malformed-request"
        );
    }
    assert!(
        fixture
            .store
            .list_evidence_records(TENANT)
            .await
            .unwrap()
            .is_empty()
    );
}

/// An operator-signed record inside this application's namespace is not the platform's: a
/// workload can neither transition it nor resolve against it, and both answer like a record
/// that does not exist.
#[tokio::test]
async fn operator_signed_records_are_not_found_by_workloads() {
    let fixture = fixture().await;
    let (one, two, three) = (
        &fixture.members[0],
        &fixture.members[1],
        &fixture.members[2],
    );
    let (wire, signature_hex) = signed_wire!(
        AssessmentWire,
        ASSESSMENT_SCHEMA,
        assessment_content(
            CONSUMER_APPLICATION,
            "operator-signed",
            OPERATOR_HANDLE,
            two,
            &key("operator-signed")
        ),
        OPERATOR_SEED
    );
    let operator = fixture
        .service
        .evidence_intake()
        .admit_record(
            &tenant(),
            EvidenceRecordSubmission {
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
            },
            &EvidenceSigner::TrustedActor,
        )
        .await
        .unwrap();
    let outcome = owned_outcome(&fixture, three, two).await;
    // The workload's own disputed record, which it may correct only to records it submitted.
    let own = assessment_request("own-disputed", one, two, &key("own-disputed"));
    let own = submit(&fixture, &fixture.consumer, own).await.unwrap();
    let step = |kind, name: &str| {
        transition_in(
            CONSUMER_APPLICATION,
            kind,
            name,
            one,
            own.record.clone(),
            &own.content_digest,
            &key(name),
            CONSUMER_SEED,
        )
    };
    transition(&fixture, step(TransitionKind::Dispute, "own-dispute"))
        .await
        .unwrap();
    let mut answers = Vec::new();
    for (label, id) in [("signed", "operator-signed"), ("absent", "never-stored")] {
        let target = EvidenceRecordRef::Assessment(AssessmentId::new(local(id)).unwrap());
        let predecessor = if label == "signed" {
            operator.content_digest.clone()
        } else {
            digest(b"x")
        };
        let mut correction = step(TransitionKind::Correction, &format!("correct-{label}"));
        correction.transition.content.successor = Some(SuccessorRef {
            record: target.clone(),
            content_digest: predecessor.clone(),
        });
        let wire = &mut correction.transition;
        (
            wire.signature_sha256,
            wire.content_digest,
            correction.signature_hex,
        ) = sign(&wire.content, CONSUMER_SEED);
        answers.push(code(transition(&fixture, correction).await.unwrap_err()));
        let dispute = transition_in(
            CONSUMER_APPLICATION,
            TransitionKind::Dispute,
            &format!("dispute-{label}"),
            one,
            target,
            &predecessor,
            &key(&format!("dispute-{label}")),
            CONSUMER_SEED,
        );
        answers.push(code(transition(&fixture, dispute).await.unwrap_err()));
        let (resolution, signature) = signed_wire!(
            ResolutionWire,
            RESOLUTION_SCHEMA,
            ResolutionContent {
                resolution_id: ResolutionId::new(local(&format!("resolve-{label}"))).unwrap(),
                envelope: envelope(one, &key(&format!("resolve-{label}"))),
                assessment_id: AssessmentId::new(local(id)).unwrap(),
                outcome_id: outcome.clone(),
                bearing: ResolutionBearing::Corroborates,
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

/// A key rotated, or a client disabled, between authorization and the write refuses the
/// write: the key is read again from the latest publication once the ledger lock is held.
#[tokio::test]
async fn a_key_rotated_or_disabled_while_the_write_waits_refuses_it() {
    let mut fixture = fixture().await;
    let (one, two) = (fixture.members[0].clone(), fixture.members[1].clone());
    let prepare = |fixture: &Fixture, id: &str| {
        let request = assessment_request(id, &one, &two, &key(id));
        let header = wire_key(&request);
        fixture
            .service
            .read_authority()
            .prepare_evidence_record(&fixture.consumer, &header, request, NOW)
            .unwrap()
    };
    let waiting = prepare(&fixture, "waits-for-rotation");
    let manager = fixture.manager.clone();
    fixture
        .service
        .manage_client_lifecycle(
            &manager,
            ClientLifecycleCommand {
                idempotency_key: key("rotate-mid-write"),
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
    let (refused, detail) = code(
        waiting
            .submit(fixture.service.read_authority_handle())
            .await
            .unwrap_err(),
    );
    assert_eq!(refused, "evidence-signature-refused");
    assert!(detail.contains("rotated or disabled"), "{detail}");
    assert!(
        fixture
            .store
            .list_evidence_records(TENANT)
            .await
            .unwrap()
            .is_empty()
    );

    let rotated = token(
        &mut fixture.service,
        CONSUMER_CLIENT,
        "consumer-key-2",
        ROTATED_SEED,
    )
    .await
    .unwrap();
    let (wire, signature) = signed_at_epoch(
        assessment_content(
            CONSUMER_APPLICATION,
            "waits-for-disable",
            &one,
            &two,
            &key("waits-for-disable"),
        ),
        2,
        ROTATED_SEED,
    );
    let request = request(SubmittedEvidenceRecord::Assessment { wire }, signature);
    let header = wire_key(&request);
    let waiting = fixture
        .service
        .read_authority()
        .prepare_evidence_record(&rotated, &header, request, NOW)
        .unwrap();
    fixture
        .service
        .manage_client_lifecycle(
            &manager,
            ClientLifecycleCommand {
                idempotency_key: key("disable-mid-write"),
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
    assert_eq!(
        code(
            waiting
                .submit(fixture.service.read_authority_handle())
                .await
                .unwrap_err()
        )
        .0,
        "evidence-signature-refused"
    );
}

/// An application suspended between authorization and the write refuses a record and an erasure
/// with the refusal authorization gives, and stores neither. Both are taken after reactivation.
#[tokio::test]
async fn an_application_suspended_while_the_write_waits_refuses_it() {
    let mut fixture = fixture().await;
    let (one, two) = (fixture.members[0].clone(), fixture.members[1].clone());
    let stored = submit(
        &fixture,
        &fixture.consumer,
        assessment_request("stored-before", &one, &two, &key("stored-before")),
    )
    .await
    .unwrap();
    let erasure = transition_in(
        CONSUMER_APPLICATION,
        TransitionKind::Erasure,
        "erase-waits",
        &fixture.members[2],
        stored.record.clone(),
        &stored.content_digest,
        &key("erase-waits"),
        CONSUMER_SEED,
    );
    let record = assessment_request("record-waits", &one, &two, &key("record-waits"));
    let reads = fixture.service.read_authority();
    let waiting_record = reads
        .prepare_evidence_record(&fixture.consumer, &wire_key(&record), record.clone(), NOW)
        .unwrap();
    let waiting_erasure = reads
        .prepare_evidence_transition(
            &fixture.consumer,
            erasure.transition.content.idempotency_key.as_str(),
            erasure.clone(),
            NOW,
        )
        .unwrap();
    let manager = fixture.manager.clone();
    let command = |label: &str, action| ApplicationLifecycleCommand {
        idempotency_key: key(label),
        created_at_unix_seconds: NOW,
        application_id: CONSUMER_APPLICATION.to_owned(),
        action,
    };
    fixture
        .service
        .manage_application_lifecycle(
            &manager,
            command("suspend-mid-write", ApplicationLifecycleAction::Suspend),
            NOW,
        )
        .await
        .unwrap();

    let refusals = [
        waiting_record
            .submit(fixture.service.read_authority_handle())
            .await
            .unwrap_err(),
        waiting_erasure
            .submit(fixture.service.read_authority_handle())
            .await
            .unwrap_err(),
        submit(&fixture, &fixture.consumer, record.clone())
            .await
            .unwrap_err(),
    ]
    .map(code);
    assert_eq!(refusals[0].0, "application-not-active");
    assert!(
        refusals.iter().all(|refusal| refusal == &refusals[0]),
        "{refusals:?}"
    );
    let entries = fixture.store.list_evidence_records(TENANT).await.unwrap();
    assert_eq!(entries.len(), 1);

    fixture
        .service
        .manage_application_lifecycle(
            &manager,
            command("reactivate-after", ApplicationLifecycleAction::Reactivate),
            NOW,
        )
        .await
        .unwrap();
    submit(&fixture, &fixture.consumer, record).await.unwrap();
    transition(&fixture, erasure).await.unwrap();
}

/// Every identifier that names a ledger identity or lookup must sit in the application's
/// namespace, and the refusal names the field.
#[tokio::test]
async fn every_identifier_must_sit_in_the_application_namespace() {
    let fixture = fixture().await;
    let (one, two, three) = (
        &fixture.members[0],
        &fixture.members[1],
        &fixture.members[2],
    );
    let elsewhere = |id: &str| format!("{SECOND_APPLICATION}:{id}");
    let mut cases: Vec<(
        &str,
        Result<EvidenceRecordRequest, EvidenceTransitionRequest>,
    )> = Vec::new();
    let mut content = assessment_content(CONSUMER_APPLICATION, "a", one, two, &key("ns-record"));
    content.assessment_id = AssessmentId::new(elsewhere("a")).unwrap();
    let (wire, signature) = signed_wire!(AssessmentWire, ASSESSMENT_SCHEMA, content, CONSUMER_SEED);
    cases.push((
        "record",
        Ok(request(
            SubmittedEvidenceRecord::Assessment { wire },
            signature,
        )),
    ));
    let mut content = assessment_content(CONSUMER_APPLICATION, "b", one, two, &key("ns-fact"));
    content.upstream_fact = UpstreamFactId::new(elsewhere("fact")).unwrap();
    let (wire, signature) = signed_wire!(AssessmentWire, ASSESSMENT_SCHEMA, content, CONSUMER_SEED);
    cases.push((
        "upstream_fact",
        Ok(request(
            SubmittedEvidenceRecord::Assessment { wire },
            signature,
        )),
    ));
    let (wire, signature) = signed_wire!(
        OutcomeWire,
        OUTCOME_SCHEMA,
        OutcomeContent {
            outcome_id: OutcomeId::new(local("c")).unwrap(),
            envelope: envelope(three, &key("ns-assessed")),
            subject_handle: MembershipHandle::new(two.as_str()).unwrap(),
            outcome_type: OutcomeTypeId::new("outcome-type-1").unwrap(),
            upstream_fact: UpstreamFactId::new(local("fact-c")).unwrap(),
            assessed_record: Some(AssessmentId::new(elsewhere("a")).unwrap()),
        },
        CONSUMER_SEED
    );
    cases.push((
        "assessed_record",
        Ok(request(
            SubmittedEvidenceRecord::Outcome { wire },
            signature,
        )),
    ));
    for (field, assessment, outcome) in [
        ("assessment_id", elsewhere("a"), local("o")),
        ("outcome_id", local("a"), elsewhere("o")),
    ] {
        let (wire, signature) = signed_wire!(
            ResolutionWire,
            RESOLUTION_SCHEMA,
            ResolutionContent {
                resolution_id: ResolutionId::new(local(field)).unwrap(),
                envelope: envelope(two, &key(&format!("ns-{field}"))),
                assessment_id: AssessmentId::new(assessment).unwrap(),
                outcome_id: OutcomeId::new(outcome).unwrap(),
                bearing: ResolutionBearing::Corroborates,
                finding_justification: "finding".to_owned(),
            },
            CONSUMER_SEED
        );
        cases.push((
            field,
            Ok(request(
                SubmittedEvidenceRecord::Resolution { wire },
                signature,
            )),
        ));
    }
    let mut dependency = assessment_request("d", one, two, &key("ns-dependency"));
    dependency.authority.independence_dependencies =
        BTreeSet::from([UpstreamFactId::new(elsewhere("fact")).unwrap()]);
    cases.push(("independence_dependencies", Ok(dependency)));
    let own_target = EvidenceRecordRef::Assessment(AssessmentId::new(local("a")).unwrap());
    let mut foreign_id = withdrawal(
        "t",
        one,
        own_target.clone(),
        &digest(b"x"),
        &key("ns-transition"),
        CONSUMER_SEED,
    );
    foreign_id.transition.content.transition_id = TransitionId::new(elsewhere("t")).unwrap();
    cases.push(("transition_id", Err(foreign_id)));
    cases.push((
        "target",
        Err(withdrawal(
            "t",
            one,
            EvidenceRecordRef::Assessment(AssessmentId::new(elsewhere("a")).unwrap()),
            &digest(b"x"),
            &key("ns-target"),
            CONSUMER_SEED,
        )),
    ));
    let mut correction = transition_in(
        CONSUMER_APPLICATION,
        TransitionKind::Correction,
        "t",
        one,
        own_target,
        &digest(b"x"),
        &key("ns-successor"),
        CONSUMER_SEED,
    );
    correction.transition.content.successor = Some(SuccessorRef {
        record: EvidenceRecordRef::Assessment(AssessmentId::new(elsewhere("b")).unwrap()),
        content_digest: digest(b"y"),
    });
    cases.push(("successor", Err(correction)));
    for (field, case) in cases {
        let refused = match case {
            Ok(record) => submit(&fixture, &fixture.consumer, record).await,
            Err(change) => transition(&fixture, change).await.map(|_| unreachable!()),
        }
        .expect_err(field);
        let (code, detail) = code(refused);
        assert_eq!(code, "evidence-scope-refused", "{field}");
        assert!(
            detail.starts_with(&format!("{field} ")),
            "{field}: {detail}"
        );
    }
}

/// An evidence store whose record listing waits for a gate, counting how often a rebuild ran.
#[derive(Clone)]
struct GatedStore {
    inner: InMemoryStore,
    gate: Arc<tokio::sync::Semaphore>,
    rebuilds: Arc<AtomicU64>,
    fault: Arc<std::sync::Mutex<Option<Fault>>>,
}

/// What goes wrong once a transition was sent to the store.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fault {
    /// It is stored, the answer is lost, and nothing can be read any more.
    AnswerLost,
    /// It is stored and answered, and then its row cannot be read.
    ReadFails,
    /// It is stored, but the answer never arrives.
    NeverAnswers,
    /// The store refuses it before writing, and then nothing can be read any more.
    NotCommitted,
}

impl GatedStore {
    fn over(inner: InMemoryStore) -> Self {
        Self {
            inner,
            gate: Arc::new(tokio::sync::Semaphore::new(16)),
            rebuilds: Arc::new(AtomicU64::new(0)),
            fault: Arc::default(),
        }
    }

    fn fault(&self) -> Option<Fault> {
        *self.fault.lock().unwrap()
    }
}

fn backend_failure() -> ratahq_store::StoreError {
    ratahq_store::StoreError::Backend {
        reason: "injected".to_owned(),
    }
}

impl ratahq_store::EvidenceV2Store for GatedStore {
    async fn put_evidence_record(
        &self,
        envelope: &ratahq_store::EvidenceRecordEnvelope,
    ) -> Result<ratahq_store::EvidencePutOutcome, ratahq_store::StoreError> {
        self.inner.put_evidence_record(envelope).await
    }

    async fn get_evidence_record(
        &self,
        tenant_id: &str,
        record_kind: &str,
        record_id: &str,
    ) -> Result<Option<ratahq_store::StoredEvidenceRecord>, ratahq_store::StoreError> {
        self.inner
            .get_evidence_record(tenant_id, record_kind, record_id)
            .await
    }

    async fn list_evidence_records(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<ratahq_store::StoredEvidenceRecord>, ratahq_store::StoreError> {
        self.rebuilds.fetch_add(1, Ordering::SeqCst);
        drop(self.gate.acquire().await);
        self.inner.list_evidence_records(tenant_id).await
    }

    async fn put_evidence_transition(
        &self,
        envelope: &ratahq_store::EvidenceTransitionEnvelope,
    ) -> Result<ratahq_store::EvidencePutOutcome, ratahq_store::StoreError> {
        if self.fault() == Some(Fault::NotCommitted) {
            return Err(ratahq_store::StoreError::NotCommitted {
                reason: "injected".to_owned(),
            });
        }
        let outcome = self.inner.put_evidence_transition(envelope).await;
        match self.fault() {
            Some(Fault::AnswerLost) => Err(backend_failure()),
            Some(Fault::NeverAnswers) => std::future::pending().await,
            _ => outcome,
        }
    }

    async fn get_evidence_transition(
        &self,
        tenant_id: &str,
        transition_id: &str,
    ) -> Result<Option<ratahq_store::StoredEvidenceTransition>, ratahq_store::StoreError> {
        if self.fault().is_some() {
            return Err(backend_failure());
        }
        self.inner
            .get_evidence_transition(tenant_id, transition_id)
            .await
    }

    async fn list_evidence_transitions(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<ratahq_store::StoredEvidenceTransition>, ratahq_store::StoreError> {
        self.inner.list_evidence_transitions(tenant_id).await
    }

    async fn erase_evidence_record(
        &self,
        request: &ratahq_store::EvidenceErasureRequest,
    ) -> Result<(), ratahq_store::StoreError> {
        self.inner.erase_evidence_record(request).await
    }

    async fn get_evidence_delivery(
        &self,
        delivery: &ratahq_store::EvidenceDeliveryKey,
    ) -> Result<Option<String>, ratahq_store::StoreError> {
        self.inner.get_evidence_delivery(delivery).await
    }

    async fn list_evidence_deliveries(
        &self,
        tenant_id: &str,
    ) -> Result<BTreeMap<ratahq_store::EvidenceDeliveryKey, String>, ratahq_store::StoreError> {
        self.inner.list_evidence_deliveries(tenant_id).await
    }

    async fn put_continuity_roster(
        &self,
        tenant_id: &str,
        roster: &ratahq_store::SealedContinuityRoster,
        expected: Option<ratahq_store::SnapshotRevision>,
    ) -> Result<ratahq_store::SnapshotRevision, ratahq_store::StoreError> {
        self.inner
            .put_continuity_roster(tenant_id, roster, expected)
            .await
    }

    async fn get_continuity_roster(
        &self,
        tenant_id: &str,
    ) -> Result<Option<ratahq_store::StoredContinuityRoster>, ratahq_store::StoreError> {
        self.inner.get_continuity_roster(tenant_id).await
    }

    async fn tenant_journal(
        &self,
        tenant_id: &str,
        after_tenant_sequence: u64,
        limit: usize,
    ) -> Result<Vec<ratahq_store::TenantJournalRecord>, ratahq_store::StoreError> {
        self.inner
            .tenant_journal(tenant_id, after_tenant_sequence, limit)
            .await
    }

    async fn tenant_journal_high_water(
        &self,
        tenant_id: &str,
    ) -> Result<u64, ratahq_store::StoreError> {
        self.inner.tenant_journal_high_water(tenant_id).await
    }

    async fn tenant_journal_head(&self, tenant_id: &str) -> Result<u64, ratahq_store::StoreError> {
        self.inner.tenant_journal_head(tenant_id).await
    }
}

/// A cold ledger open outlives a request that stops waiting for it: the open is not
/// cancelled, a request arriving meanwhile joins it, and a later one finds the ledger open —
/// one rebuild in all.
#[tokio::test]
async fn a_cold_open_outlives_a_request_that_stops_waiting() {
    let store = GatedStore {
        gate: Arc::new(tokio::sync::Semaphore::new(0)),
        ..GatedStore::over(InMemoryStore::new())
    };
    let mut keys = crate::EvidenceKeyRegistry::new();
    keys.establish_attestation_secret(attestation_secret())
        .unwrap();
    let intake = Arc::new(EvidenceIntake::new(
        Arc::new(store.clone()),
        Some(keys),
        Arc::new(|| NOW),
    ));
    assert!(
        tokio::time::timeout(
            std::time::Duration::from_millis(50),
            intake.prepare_tenant(&tenant())
        )
        .await
        .is_err(),
        "the open must still be waiting on the gate"
    );
    let joined = {
        let intake = Arc::clone(&intake);
        tokio::spawn(async move { intake.prepare_tenant(&tenant()).await })
    };
    tokio::task::yield_now().await;
    store.gate.add_permits(16);
    joined.await.unwrap().unwrap();
    intake.prepare_tenant(&tenant()).await.unwrap();
    assert_eq!(store.rebuilds.load(Ordering::SeqCst), 1);
}

/// An erasure that may be stored but is not listed marks the list as failed, so the process
/// stops and its next start lists it. A refusal that stored nothing leaves the list alone.
#[tokio::test]
async fn an_erasure_that_may_be_stored_unlisted_fails_the_list() {
    for (fault, stored) in [
        (Fault::AnswerLost, true),
        (Fault::ReadFails, true),
        (Fault::NeverAnswers, true),
        (Fault::NotCommitted, false),
    ] {
        let fixture = fixture().await;
        let record = submit(
            &fixture,
            &fixture.consumer,
            assessment_request(
                "erased-unlisted",
                &fixture.members[0],
                &fixture.members[1],
                &key("record"),
            ),
        )
        .await
        .unwrap();
        let request = transition_in(
            CONSUMER_APPLICATION,
            TransitionKind::Erasure,
            "erase",
            &fixture.members[2],
            record.record.clone(),
            &record.content_digest,
            &key("erase"),
            CONSUMER_SEED,
        );
        let submission = crate::evidence_persistence::TransitionSubmission {
            wire: request.transition,
            signature_hex: request.signature_hex,
            provenance: EvidenceProvenance {
                channel: ProvenanceChannel::ConsumerDeclaration,
                source_application_id: ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
                observation_opportunity_id: ObservationOpportunityId::new("opportunity-2").unwrap(),
            },
        };
        let signer = EvidenceSigner::WorkloadClient(WorkloadSigningKey {
            tenant_id: tenant(),
            application_id: ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
            client_id: CONSUMER_CLIENT.to_owned(),
            key_id: CONSUMER_KEY.to_owned(),
            key_epoch: 1,
            verifying_key: signing_key(CONSUMER_SEED).verifying_key().to_bytes(),
        });

        let store = GatedStore::over(fixture.store.clone());
        let mut keys = crate::EvidenceKeyRegistry::new();
        keys.establish_attestation_secret(attestation_secret())
            .unwrap();
        let intake = EvidenceIntake::new(Arc::new(store.clone()), Some(keys), Arc::new(|| NOW));
        let directory = scratch_directory();
        let path = directory.join("removals.jsonl");
        fixture.service.create_removals(&path).unwrap();
        let (list, _) = crate::removals::RemovalsList::open(
            &path,
            &evidence_config(true).operator,
            fixture.service.service().core.custody(),
        )
        .unwrap();
        let list = Arc::new(list);
        intake.list_removals(Arc::clone(&list));
        intake.prepare_tenant(&tenant()).await.unwrap();

        *store.fault.lock().unwrap() = Some(fault);
        let answer = tokio::time::timeout(
            std::time::Duration::from_millis(200),
            intake.submit_transition(&tenant(), submission, &signer),
        )
        .await;
        assert_eq!(answer.is_err(), fault == Fault::NeverAnswers, "{fault:?}");
        assert!(!matches!(answer, Ok(Ok(_))), "{fault:?}");
        let rows = store.inner.list_evidence_transitions(TENANT).await.unwrap();
        assert_eq!(rows.len(), usize::from(stored), "{fault:?}");
        assert_eq!(list.len(), 0, "{fault:?}");
        assert_eq!(list.failed(), stored, "{fault:?}");
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
