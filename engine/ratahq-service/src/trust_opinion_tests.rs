//! Trust opinions through the persisted service over the in-memory store: evidence submitted
//! through the workload evidence path, a published continuity roster, a registered
//! owner-presentation grant and a governor-signed release (`docs/plans/2026-11-10-platform-
//! trust-api.md` §4, §5), plus the cache's own behaviour.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicU8, AtomicU64, Ordering},
    },
};

use ed25519_dalek::{Signer, SigningKey};
use ratahq_engine::{
    Rational,
    trust::{opinion::Band, parameters::TimeDecay},
};
use ratahq_store::InMemoryStore;
use ratahq_tenancy::domain::{ApplicationId, TenantId};
use serde::Serialize;

use super::*;
use crate::{
    client_auth::{CLIENT_ASSERTION_TYPE, ClientAssertionRequest, TokenEntropy},
    consumer::{
        EvidenceRecordRequest, EvidenceTransitionRequest, ManagementOnboardingCommand,
        RegisterOwnerPresentationGrantCommand, SubmittedEvidenceRecord,
        SubmittedProtectedReference, SubmittedProvenance, WithdrawOwnerPresentationGrantCommand,
    },
    context_contracts::{
        ContextId, PortabilityDefault, RegisteredEventType, RegisteredPurposeId, RoomId,
        VisibilityDefault, VocabularyPackId,
    },
    contextual_evidence::ContextualEvidenceCatalog,
    custody::{EvidenceCustodyMaterial, GovernorSeedMaterial},
    evidence_contracts::*,
    evidence_persistence::{
        CANONICAL_CONTINUITY_ROSTER_SCHEMA, CanonicalContinuityRosterContent,
        CanonicalContinuityRosterWire, ContinuityDisposition, ContinuityEntry, ControlGroupId,
        EvidenceKeyRegistry, ObservationOpportunityId, ProvenanceChannel,
        RecordAuthorityDeclaration, RetentionPolicy, publish_continuity_roster,
    },
    persistence::PersistedService,
    test_fixtures::*,
    trust_opinion::tests_support::{parameter_set, release_content, sign_release},
    trust_release::TrustRelease,
};

const TENANT: &str = "tenant-management";
const FOREIGN_APPLICATION: &str = "application-management";
const CONTEXT: &str = "context-1";
const GOVERNOR_SEED: [u8; 32] = [77; 32];
const GRANT: &str = "grant-trust-opinion-target";
const RECIPIENT: &str = "recipient-trust";
static ENTROPY: AtomicU8 = AtomicU8::new(1);

fn attestation_secret() -> [u8; 32] {
    core::array::from_fn(|index| (index as u8).wrapping_mul(31).wrapping_add(17))
}

fn governor() -> SigningKey {
    SigningKey::from_bytes(&GOVERNOR_SEED)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn digest(bytes: &[u8]) -> String {
    ratahq_canonical::sha256_digest(bytes)
}

fn key(label: &str) -> String {
    format!("trust_opinion_{label:_<20}")
}

fn local(id: &str) -> String {
    format!("{CONSUMER_APPLICATION}:{id}")
}

fn tenant() -> TenantId {
    TenantId::new(TENANT).unwrap()
}

/// The explicit evidence custody most tests run under: the attestation secret and the
/// tenant's governor seed, no master.
fn explicit_custody() -> EvidenceCustodyMaterial {
    EvidenceCustodyMaterial {
        attestation_secret: Some(attestation_secret()),
        governor_signing_seeds: vec![GovernorSeedMaterial {
            tenant_id: tenant(),
            seed: GOVERNOR_SEED,
        }],
        master_secret: None,
    }
}

fn config(releases: Vec<TrustRelease>) -> crate::ServiceConfig {
    config_with(explicit_custody(), releases)
}

fn config_with(
    evidence: EvidenceCustodyMaterial,
    releases: Vec<TrustRelease>,
) -> crate::ServiceConfig {
    let mut config = crate::test_fixtures::config();
    config.custody.evidence = evidence;
    config.contextual_evidence = ContextualEvidenceCatalog {
        trust_releases: releases,
        ..ContextualEvidenceCatalog::default()
    };
    config
}

/// The members of the scenario: the anchor (also the personal viewer), the referee, the
/// target, a fourth member the referee assessed with verified outcomes, a member with no
/// evidence, and a member of another application.
struct Members {
    anchor: String,
    referee: String,
    target: String,
    other: String,
    silent: String,
    foreign: String,
}

struct Fixture {
    service: PersistedService<InMemoryStore>,
    store: InMemoryStore,
    consumer: String,
    members: Members,
    /// Membership id by scenario role, for lifecycle transitions.
    memberships: BTreeMap<&'static str, String>,
}

async fn token(
    service: &mut PersistedService<InMemoryStore>,
    client: &str,
    kid: &str,
    seed: u8,
) -> String {
    let entropy = ENTROPY.fetch_add(1, Ordering::Relaxed);
    let jwt = assertion(client, kid, seed, &format!("trust-jti-{client}-{entropy}"));
    let mut bytes = [entropy; 32];
    bytes[0] = 0x6B;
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
        .unwrap()
        .access_token
}

fn set_clock(service: &mut PersistedService<InMemoryStore>) {
    let clock = Arc::new(AtomicU64::new(NOW));
    service.set_evidence_clock(Arc::new(move || clock.load(Ordering::SeqCst)));
}

/// Genesis, onboarding, members, roster: everything a release needs to name its anchors.
async fn provisioned() -> Fixture {
    let store = InMemoryStore::new();
    let mut service = PersistedService::start(config(Vec::new()), store.clone())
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
    .await;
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
    let consumer = token(&mut service, CONSUMER_CLIENT, CONSUMER_KEY, CONSUMER_SEED).await;
    let mut handles = BTreeMap::new();
    let mut memberships = BTreeMap::new();
    for (application, subject) in [
        (CONSUMER_APPLICATION, "anchor"),
        (CONSUMER_APPLICATION, "referee"),
        (CONSUMER_APPLICATION, "target"),
        (CONSUMER_APPLICATION, "other"),
        (CONSUMER_APPLICATION, "silent"),
        (FOREIGN_APPLICATION, "foreign"),
    ] {
        let provisioned = service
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
        handles.insert(subject, provisioned.handle);
        memberships.insert(subject, provisioned.membership);
    }
    set_clock(&mut service);
    let members = Members {
        anchor: handles["anchor"].clone(),
        referee: handles["referee"].clone(),
        target: handles["target"].clone(),
        other: handles["other"].clone(),
        silent: handles["silent"].clone(),
        foreign: handles["foreign"].clone(),
    };
    let fixture = Fixture {
        service,
        store,
        consumer,
        members,
        memberships,
    };
    let members = &fixture.members;
    publish_roster(
        &fixture.store,
        1,
        &[
            &members.anchor,
            &members.referee,
            &members.target,
            &members.other,
            &members.silent,
        ],
    )
    .await;
    fixture
}

fn governor_keys() -> EvidenceKeyRegistry {
    let mut keys = EvidenceKeyRegistry::new();
    keys.establish_attestation_secret(attestation_secret())
        .unwrap();
    keys.establish_continuity_governor(tenant(), governor().verifying_key().to_bytes())
        .unwrap();
    keys
}

async fn publish_roster(store: &InMemoryStore, version: u64, established: &[&String]) {
    let entries: Vec<(&String, ContinuityDisposition)> = established
        .iter()
        .map(|handle| (*handle, ContinuityDisposition::Established))
        .collect();
    publish_roster_entries(store, version, &entries).await;
}

/// A roster of `(handle, disposition)` entries, each in its own control group.
async fn publish_roster_entries(
    store: &InMemoryStore,
    version: u64,
    entries: &[(&String, ContinuityDisposition)],
) {
    let content = CanonicalContinuityRosterContent {
        tenant_id: tenant(),
        roster_version: version,
        entries: entries
            .iter()
            .enumerate()
            .map(|(index, (handle, disposition))| ContinuityEntry {
                membership_handle: MembershipHandle::new(handle.as_str()).unwrap(),
                control_group_id: ControlGroupId::new(format!("control-{index}")).unwrap(),
                disposition: *disposition,
            })
            .collect(),
    };
    let bytes = serde_json::to_vec(&content).unwrap();
    let signature = governor().sign(&bytes).to_bytes();
    let wire = CanonicalContinuityRosterWire {
        schema_version: CANONICAL_CONTINUITY_ROSTER_SCHEMA.to_owned(),
        content_digest: digest(&bytes),
        content,
        signature_sha256: digest(&signature),
    };
    publish_continuity_roster(store, &governor_keys(), wire, &hex(&signature))
        .await
        .unwrap();
}

/// Restart the service over the same store with `releases` in its catalog.
async fn restart(fixture: Fixture, releases: Vec<TrustRelease>) -> Fixture {
    restart_with(fixture, explicit_custody(), releases).await
}

/// Restart the service over the same store under `evidence` custody.
async fn restart_with(
    fixture: Fixture,
    evidence: EvidenceCustodyMaterial,
    releases: Vec<TrustRelease>,
) -> Fixture {
    let Fixture {
        service,
        store,
        consumer,
        members,
        memberships,
    } = fixture;
    drop(service);
    let mut service = PersistedService::start(config_with(evidence, releases), store.clone())
        .await
        .unwrap();
    set_clock(&mut service);
    Fixture {
        service,
        store,
        consumer,
        members,
        memberships,
    }
}

/// Suspends the membership of scenario role `role`: it is no longer admitted.
async fn suspend(fixture: &mut Fixture, role: &str) {
    transition(
        fixture,
        role,
        ratahq_identity::MembershipTransition::Suspend,
    )
    .await;
}

async fn transition(
    fixture: &mut Fixture,
    role: &str,
    transition: ratahq_identity::MembershipTransition,
) {
    let membership = fixture.memberships[role].clone();
    fixture
        .service
        .commit(|owner| {
            owner.transition_identity_membership(
                MANAGEMENT_CLIENT,
                &membership,
                transition,
                "trust-opinion-test",
            )
        })
        .await
        .unwrap();
}

fn release(fixture: &Fixture, window: (u64, u64)) -> TrustRelease {
    release_with(fixture, window, parameter_set())
}

/// The scenario's release: the anchor seeds the community view; the anchor and the target
/// are the verifiers, because the worked vector's resolutions are theirs.
fn release_with(
    fixture: &Fixture,
    window: (u64, u64),
    parameters: ratahq_engine::trust::parameters::TrustParameterSet,
) -> TrustRelease {
    let mut content = release_content(
        TENANT,
        CONSUMER_APPLICATION,
        CONTEXT,
        &[&fixture.members.anchor],
        parameters,
        window,
    );
    content.verifiers = Some(vec![
        MembershipHandle::new(fixture.members.anchor.as_str()).unwrap(),
        MembershipHandle::new(fixture.members.target.as_str()).unwrap(),
    ]);
    sign_release(content, &governor())
}

fn envelope(actor: &str, delivery: &str, occurred_at: u64) -> EvidenceEnvelope {
    EvidenceEnvelope {
        tenant_id: tenant(),
        application_id: ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
        actor_handle: MembershipHandle::new(actor).unwrap(),
        idempotency_key: IdempotencyKey::new(delivery).unwrap(),
        key_epoch: 1,
        contexts: BTreeSet::from([EvidenceContextRef {
            context_id: ContextId::new(CONTEXT).unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            vocabulary_pack_version: 1,
        }]),
        visibility: VisibilityDefault::PurposeBoundRecipient,
        portability: PortabilityDefault::PortablePassportEvidence,
        occurred_at,
        expires_at: NOW + 10_000,
    }
}

fn sign<C: Serialize>(content: &C) -> (String, String, String) {
    let bytes = serde_json::to_vec(content).unwrap();
    let signature = signing_key(CONSUMER_SEED).sign(&bytes).to_bytes();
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
        retention: RetentionPolicy::RetainedUntilExpiry,
    }
}

fn assessment(
    id: &str,
    actor: &str,
    subject: &str,
    meaning: AssessmentMeaning,
    direction: AssessmentDirection,
    occurred_at: u64,
) -> EvidenceRecordRequest {
    let content = AssessmentContent {
        assessment_id: AssessmentId::new(local(id)).unwrap(),
        envelope: envelope(actor, &key(id), occurred_at),
        subject_handle: MembershipHandle::new(subject).unwrap(),
        meaning,
        direction,
        upstream_fact: UpstreamFactId::new(local(&format!("fact-{id}"))).unwrap(),
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&content);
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
    )
}

fn outcome(
    id: &str,
    actor: &str,
    subject: &str,
    assessed: &str,
    occurred_at: u64,
) -> EvidenceRecordRequest {
    let content = OutcomeContent {
        outcome_id: OutcomeId::new(local(id)).unwrap(),
        envelope: envelope(actor, &key(id), occurred_at),
        subject_handle: MembershipHandle::new(subject).unwrap(),
        outcome_type: OutcomeTypeId::new("delivered").unwrap(),
        upstream_fact: UpstreamFactId::new(local(&format!("fact-{assessed}"))).unwrap(),
        assessed_record: Some(AssessmentId::new(local(assessed)).unwrap()),
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&content);
    submission(
        SubmittedEvidenceRecord::Outcome {
            wire: OutcomeWire {
                schema_version: OUTCOME_SCHEMA.to_owned(),
                content,
                signature_sha256,
                content_digest,
            },
        },
        signature_hex,
    )
}

fn resolution(
    id: &str,
    actor: &str,
    assessment: &str,
    outcome: &str,
    bearing: ResolutionBearing,
    occurred_at: u64,
) -> EvidenceRecordRequest {
    let content = ResolutionContent {
        resolution_id: ResolutionId::new(local(id)).unwrap(),
        envelope: envelope(actor, &key(id), occurred_at),
        assessment_id: AssessmentId::new(local(assessment)).unwrap(),
        outcome_id: OutcomeId::new(local(outcome)).unwrap(),
        bearing,
        finding_justification: "independent finding".to_owned(),
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&content);
    submission(
        SubmittedEvidenceRecord::Resolution {
            wire: ResolutionWire {
                schema_version: RESOLUTION_SCHEMA.to_owned(),
                content,
                signature_sha256,
                content_digest,
            },
        },
        signature_hex,
    )
}

fn event(id: &str, actor: &str, subject: &str, occurred_at: u64) -> EvidenceRecordRequest {
    let content = TypedInteractionEventContent {
        event_id: EventId::new(local(id)).unwrap(),
        envelope: envelope(actor, &key(id), occurred_at),
        subject_handle: MembershipHandle::new(subject).unwrap(),
        room_id: RoomId::new("room-1").unwrap(),
        event_type: RegisteredEventType::new("typed-vote").unwrap(),
        upstream_fact: UpstreamFactId::new(local(&format!("fact-{id}"))).unwrap(),
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&content);
    submission(
        SubmittedEvidenceRecord::Event {
            wire: TypedInteractionEventWire {
                schema_version: TYPED_INTERACTION_EVENT_SCHEMA.to_owned(),
                content,
                signature_sha256,
                content_digest,
            },
        },
        signature_hex,
    )
}

fn record_digest(request: &EvidenceRecordRequest) -> String {
    crate::evidence_persistence::PersistedRecord::from(request.record.clone())
        .content_digest()
        .to_owned()
}

async fn submit(fixture: &Fixture, request: EvidenceRecordRequest) {
    let header = crate::evidence_persistence::PersistedRecord::from(request.record.clone())
        .envelope()
        .idempotency_key
        .as_str()
        .to_owned();
    fixture
        .service
        .read_authority()
        .prepare_evidence_record(&fixture.consumer, &header, request, NOW)
        .unwrap()
        .submit(fixture.service.read_authority_handle())
        .await
        .unwrap();
}

/// The worked vector of `docs/plans/2026-11-10-trust-math-v2.md` §9 as ledger records: the
/// anchor A vouches for the referee R and has one observation of R corroborated by an outcome;
/// R vouches for the target T twice, observes T once and gives one adverse vouch; R's four
/// observations of a fourth member resolve three times corroborating and once contradicting,
/// so R's judgement records are 3 corroborated, 1 contradicted. Resolvers are distinct from the
/// assessment and outcome actors, as the ledger requires, and are the release's verifiers.
fn worked_vector(members: &Members) -> Vec<EvidenceRecordRequest> {
    use AssessmentDirection::{Adverse, Favorable};
    use AssessmentMeaning::{InferredCapability, Observation};
    let (a, r, t, x) = (
        members.anchor.as_str(),
        members.referee.as_str(),
        members.target.as_str(),
        members.other.as_str(),
    );
    let t0 = NOW - 500;
    let mut records = vec![
        assessment("a-r-1", a, r, InferredCapability, Favorable, t0),
        assessment("a-r-2", a, r, Observation, Favorable, t0),
        outcome("o-a-r-2", x, r, "a-r-2", t0 + 10),
        resolution(
            "res-a-r-2",
            t,
            "a-r-2",
            "o-a-r-2",
            ResolutionBearing::Corroborates,
            t0 + 20,
        ),
        assessment("r-t-1", r, t, InferredCapability, Favorable, t0),
        assessment("r-t-2", r, t, InferredCapability, Favorable, t0 + 1),
        assessment("r-t-3", r, t, Observation, Favorable, t0 + 2),
        assessment("r-t-4", r, t, InferredCapability, Adverse, t0 + 3),
    ];
    for (case, bearing) in [
        ("case-1", ResolutionBearing::Corroborates),
        ("case-2", ResolutionBearing::Corroborates),
        ("case-3", ResolutionBearing::Corroborates),
        ("case-4", ResolutionBearing::Contradicts),
    ] {
        records.push(assessment(case, r, x, Observation, Favorable, t0));
        records.push(outcome(&format!("o-{case}"), t, x, case, t0 + 10));
        records.push(resolution(
            &format!("res-{case}"),
            a,
            case,
            &format!("o-{case}"),
            bearing,
            t0 + 20,
        ));
    }
    records
}

async fn register_grant(fixture: &mut Fixture, period: (u64, u64)) {
    let consumer = fixture.consumer.clone();
    fixture
        .service
        .register_owner_presentation_grant(
            &consumer,
            RegisterOwnerPresentationGrantCommand {
                idempotency_key: key("grant"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: GRANT.to_owned(),
                subject: fixture.members.target.clone(),
                purpose: ContributionPurpose::StandingEvidence,
                recipient: RECIPIENT.to_owned(),
                period: ContributionPeriod {
                    starts_at_unix_seconds: period.0,
                    ends_at_unix_seconds: period.1,
                },
                expected_consent_revision: 0,
            },
            NOW,
        )
        .await
        .unwrap();
}

const GRANT_PERIOD: (u64, u64) = (NOW - 1_000, NOW + 1_000);
const WINDOW: (u64, u64) = (NOW - 1_000, NOW + 1_000);

/// The scenario with its evidence, its grant and a release in effect.
async fn served() -> Fixture {
    let mut fixture = provisioned().await;
    for record in worked_vector(&fixture.members) {
        submit(&fixture, record).await;
    }
    register_grant(&mut fixture, GRANT_PERIOD).await;
    let release = release(&fixture, WINDOW);
    restart(fixture, vec![release]).await
}

fn request(fixture: &Fixture, view: TrustOpinionView, viewer: Option<&str>) -> TrustOpinionRequest {
    TrustOpinionRequest {
        subject: fixture.members.target.clone(),
        context_id: ContextId::new(CONTEXT).unwrap(),
        view,
        viewer: viewer.map(str::to_owned),
        sources: Vec::new(),
        owner_presentation_grant_id: GRANT.to_owned(),
        purpose: ContributionPurpose::StandingEvidence,
        recipient: RECIPIENT.to_owned(),
        period: ContributionPeriod {
            starts_at_unix_seconds: GRANT_PERIOD.0,
            ends_at_unix_seconds: GRANT_PERIOD.1,
        },
        explain: true,
    }
}

fn community(fixture: &Fixture) -> TrustOpinionRequest {
    request(fixture, TrustOpinionView::Community, None)
}

async fn read(
    fixture: &Fixture,
    request: TrustOpinionRequest,
) -> Result<TrustOpinionAnswer, ServiceError> {
    read_at(fixture, request, NOW).await
}

/// Disputes the record `target` (with predecessor `disputed`) as member `actor`.
async fn dispute(
    fixture: &Fixture,
    label: &str,
    actor: &str,
    target: EvidenceRecordRef,
    disputed: &EvidenceRecordRequest,
) {
    let content = EvidenceLifecycleTransitionContent {
        transition_id: TransitionId::new(local(&format!("dispute-{label}"))).unwrap(),
        actor_handle: MembershipHandle::new(actor).unwrap(),
        idempotency_key: IdempotencyKey::new(key(&format!("dispute-{label}"))).unwrap(),
        key_epoch: 1,
        target,
        kind: TransitionKind::Dispute,
        predecessor_digest: record_digest(disputed),
        justification: Some("the subject contests this record".to_owned()),
        successor: None,
        occurred_at: NOW - 10,
        expires_at: NOW + 1_000,
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&content);
    let transition = EvidenceTransitionRequest {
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
    };
    fixture
        .service
        .read_authority()
        .prepare_evidence_transition(
            &fixture.consumer,
            &key(&format!("dispute-{label}")),
            transition,
            NOW,
        )
        .unwrap()
        .submit(fixture.service.read_authority_handle())
        .await
        .unwrap();
}

async fn read_at(
    fixture: &Fixture,
    request: TrustOpinionRequest,
    now: u64,
) -> Result<TrustOpinionAnswer, ServiceError> {
    let authority = fixture.service.read_authority();
    let prepared = authority.prepare_trust_opinion(&fixture.consumer, request, now)?;
    let fetched = prepared.fetch().await;
    fixture
        .service
        .read_authority()
        .finalize_trust_opinion(fetched, now)
}

fn code(result: Result<TrustOpinionAnswer, ServiceError>) -> &'static str {
    match result {
        Err(ServiceError::ConsumerRefused { code, .. }) => code,
        other => panic!("expected a typed refusal, got {other:?}"),
    }
}

fn assert_worked_vector(answer: &TrustOpinionAnswer, fixture: &Fixture) {
    // The Interval64 golden values of the worked vector (`ratahq-cli` trust golden output).
    assert_eq!(answer.favourable.as_deref(), Some("0.4999"));
    assert_eq!(answer.unfavourable.as_deref(), Some("0.1667"));
    assert_eq!(answer.evidence.as_deref(), Some("0.6666"));
    assert_eq!(answer.expected.as_deref(), Some("0.5624"));
    assert_eq!(answer.lower_bound.as_deref(), Some("0.1198"));
    assert_eq!(answer.uncertainty.as_deref(), Some("0.7501"));
    assert_eq!(answer.band, Some(Band::Weak));
    assert_eq!(answer.contributing_referees, Some(1));
    assert_eq!(answer.distinct_dependencies, Some(4));
    assert!(answer.abstentions.is_empty());
    assert_eq!(answer.disputed_excluded, Some(0));
    let explanation = answer.explanation.as_ref().unwrap();
    assert_eq!(explanation.referees.len(), 1);
    let referee = &explanation.referees[0];
    assert_eq!(referee.member, fixture.members.referee);
    assert_eq!(referee.referee_weight, "0.1666");
    assert_eq!(referee.weight, "0.6666");
    assert_eq!(
        referee.path.as_ref().unwrap().members,
        vec![
            fixture.members.anchor.clone(),
            fixture.members.referee.clone()
        ]
    );
}

#[tokio::test]
async fn community_and_personal_opinions_reproduce_the_worked_vector() {
    let fixture = served().await;
    let answer = read(&fixture, community(&fixture)).await.unwrap();
    assert_worked_vector(&answer, &fixture);
    assert_eq!(answer.view, TrustOpinionView::Community);
    assert_eq!(answer.subject, fixture.members.target);
    assert_eq!(answer.area.as_str(), CONTEXT);
    let lineage = &answer.lineage;
    assert_eq!(lineage.method_id, "ratahq-evidence-flow-trust/1");
    let release = release(&fixture, WINDOW);
    assert_eq!(
        lineage.release_digest.as_deref(),
        Some(release.content_digest.as_str())
    );
    assert_eq!(
        lineage.parameter_digest.as_deref(),
        Some(digest(&serde_json::to_vec(&release.content.parameters).unwrap()).as_str())
    );
    assert!(lineage.evidence_journal_head.unwrap() > 0);
    assert_eq!(
        lineage.evaluated_at_unix_seconds, None,
        "no decay is configured"
    );

    let personal = read(
        &fixture,
        request(
            &fixture,
            TrustOpinionView::Personal,
            Some(&fixture.members.anchor),
        ),
    )
    .await
    .unwrap();
    assert_worked_vector(&personal, &fixture);
    assert_eq!(
        personal.viewer.as_deref(),
        Some(fixture.members.anchor.as_str())
    );
}

#[tokio::test]
async fn a_repeated_read_is_served_from_the_cache_and_new_evidence_rebuilds() {
    let fixture = served().await;
    let first = read(&fixture, community(&fixture)).await.unwrap();
    let second = read(&fixture, community(&fixture)).await.unwrap();
    assert_eq!(first, second);
    assert_eq!(fixture.service.read_authority().trust_area_builds(), 1);
    let personal = request(
        &fixture,
        TrustOpinionView::Personal,
        Some(&fixture.members.anchor),
    );
    read(&fixture, personal).await.unwrap();
    assert_eq!(
        fixture.service.read_authority().trust_area_builds(),
        1,
        "a personal view runs on the cached graph"
    );

    submit(
        &fixture,
        event(
            "e-x-t",
            &fixture.members.other,
            &fixture.members.target,
            NOW - 100,
        ),
    )
    .await;
    let after = read(&fixture, community(&fixture)).await.unwrap();
    assert_eq!(fixture.service.read_authority().trust_area_builds(), 2);
    assert!(
        after.lineage.evidence_journal_head.unwrap() > first.lineage.evidence_journal_head.unwrap()
    );
    assert_ne!(after.favourable, first.favourable, "the interaction counts");
    assert_eq!(after.distinct_dependencies, Some(5));
}

#[tokio::test]
async fn concurrent_first_reads_share_one_build() {
    let fixture = served().await;
    let (left, right) = tokio::join!(
        read(&fixture, community(&fixture)),
        read(
            &fixture,
            request(
                &fixture,
                TrustOpinionView::Personal,
                Some(&fixture.members.anchor)
            )
        ),
    );
    assert_worked_vector(&left.unwrap(), &fixture);
    assert_worked_vector(&right.unwrap(), &fixture);
    assert_eq!(fixture.service.read_authority().trust_area_builds(), 1);
}

#[tokio::test]
async fn a_disputed_record_is_counted_and_left_out() {
    let fixture = served().await;
    let disputed = assessment(
        "r-t-1",
        &fixture.members.referee,
        &fixture.members.target,
        AssessmentMeaning::InferredCapability,
        AssessmentDirection::Favorable,
        NOW - 500,
    );
    let content = EvidenceLifecycleTransitionContent {
        transition_id: TransitionId::new(local("dispute-r-t-1")).unwrap(),
        actor_handle: MembershipHandle::new(fixture.members.target.as_str()).unwrap(),
        idempotency_key: IdempotencyKey::new(key("dispute")).unwrap(),
        key_epoch: 1,
        target: EvidenceRecordRef::Assessment(AssessmentId::new(local("r-t-1")).unwrap()),
        kind: TransitionKind::Dispute,
        predecessor_digest: record_digest(&disputed),
        justification: Some("the target contests this vouch".to_owned()),
        successor: None,
        occurred_at: NOW - 10,
        expires_at: NOW + 1_000,
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&content);
    let transition = EvidenceTransitionRequest {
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
    };
    fixture
        .service
        .read_authority()
        .prepare_evidence_transition(&fixture.consumer, &key("dispute"), transition, NOW)
        .unwrap()
        .submit(fixture.service.read_authority_handle())
        .await
        .unwrap();
    let answer = read(&fixture, community(&fixture)).await.unwrap();
    assert_eq!(answer.disputed_excluded, Some(1));
    assert_eq!(answer.distinct_dependencies, Some(3));
    assert_ne!(answer.favourable.as_deref(), Some("0.4999"));
}

/// `request` with its envelope expiring at `expires_at`, signed again.
fn expiring_at(mut request: EvidenceRecordRequest, expires_at: u64) -> EvidenceRecordRequest {
    macro_rules! resign {
        ($wire:expr) => {{
            $wire.content.envelope.expires_at = expires_at;
            let (signature_sha256, content_digest, signature_hex) = sign(&$wire.content);
            $wire.signature_sha256 = signature_sha256;
            $wire.content_digest = content_digest;
            request.signature_hex = signature_hex;
        }};
    }
    match &mut request.record {
        SubmittedEvidenceRecord::Assessment { wire } => resign!(wire),
        SubmittedEvidenceRecord::Outcome { wire } => resign!(wire),
        SubmittedEvidenceRecord::Resolution { wire } => resign!(wire),
        other => panic!("the worked vector has no {other:?}"),
    }
    request
}

const EXPIRES: u64 = NOW + 60;
const AFTER_EXPIRY: u64 = NOW + 120;

/// The served scenario with every record expiring at `EXPIRES`, and its evidence clock.
async fn served_expiring() -> (Fixture, Arc<AtomicU64>) {
    let mut fixture = provisioned().await;
    for record in worked_vector(&fixture.members) {
        submit(&fixture, expiring_at(record, EXPIRES)).await;
    }
    register_grant(&mut fixture, GRANT_PERIOD).await;
    let release = release(&fixture, WINDOW);
    let mut fixture = restart(fixture, vec![release]).await;
    let clock = Arc::new(AtomicU64::new(NOW));
    let ledger_clock = Arc::clone(&clock);
    fixture
        .service
        .set_evidence_clock(Arc::new(move || ledger_clock.load(Ordering::SeqCst)));
    (fixture, clock)
}

/// Every record counts until its `expires_at` and none from it on, in both views; an opinion
/// whose evidence has all expired abstains and carries no number. The first read past the
/// expiry is not served from the graph or the opinion cached before it.
#[tokio::test]
async fn evidence_counts_until_exactly_its_expiry_and_a_cached_opinion_does_not_outlive_it() {
    let (fixture, _) = served_expiring().await;
    let builds = || fixture.service.read_authority().trust_area_builds();
    let personal = || {
        request(
            &fixture,
            TrustOpinionView::Personal,
            Some(&fixture.members.anchor),
        )
    };
    for now in [NOW, EXPIRES - 1] {
        let live = read_at(&fixture, community(&fixture), now).await.unwrap();
        assert_worked_vector(&live, &fixture);
        let live = read_at(&fixture, personal(), now).await.unwrap();
        assert!(live.favourable.is_some());
    }
    assert_eq!(builds(), 1, "no expiry was crossed");
    for now in [EXPIRES, EXPIRES + 1] {
        for view in [community(&fixture), personal()] {
            let expired = read_at(&fixture, view, now).await.unwrap();
            assert_eq!(expired.abstentions, vec![TrustAbstention::NoEvidence]);
            assert_eq!(expired.favourable, None);
            assert_eq!(expired.unfavourable, None);
            assert_eq!(expired.expected, None);
            assert_eq!(expired.lower_bound, None);
        }
    }
    assert_eq!(builds(), 2, "one graph past the expiry");
    // A read of an earlier moment gets that moment's answer again.
    let live = read_at(&fixture, community(&fixture), EXPIRES - 1)
        .await
        .unwrap();
    assert_worked_vector(&live, &fixture);
}

/// Expiry is judged at the serving time, not at the end of the decay bucket it falls in: inside
/// one bucket the opinion changes exactly at the expiry.
#[tokio::test]
async fn an_expiry_inside_a_decay_bucket_counts_from_that_moment() {
    let mut fixture = provisioned().await;
    for record in worked_vector(&fixture.members) {
        submit(&fixture, expiring_at(record, EXPIRES)).await;
    }
    register_grant(&mut fixture, GRANT_PERIOD).await;
    let mut parameters = parameter_set();
    parameters.time_decay.vouch = TimeDecay::Retention {
        retention: Rational::new(1, 2),
        bucket_seconds: 1_000_000,
    };
    let release = release_with(&fixture, WINDOW, parameters);
    let fixture = restart(fixture, vec![release]).await;
    let before = read_at(&fixture, community(&fixture), EXPIRES - 1)
        .await
        .unwrap();
    let at = read_at(&fixture, community(&fixture), EXPIRES)
        .await
        .unwrap();
    assert_eq!(
        before.lineage.evaluated_at_unix_seconds, at.lineage.evaluated_at_unix_seconds,
        "one bucket"
    );
    assert!(before.favourable.is_some());
    assert_eq!(at.abstentions, vec![TrustAbstention::NoEvidence]);
}

/// The subject may still contest a record after it expired. The dispute, filed before or after,
/// changes nothing about an expired record: it counts neither as evidence nor as disputed.
#[tokio::test]
async fn a_dispute_of_an_expired_record_changes_no_opinion() {
    for disputed_at in [NOW, AFTER_EXPIRY] {
        let mut fixture = provisioned().await;
        let vouch = expiring_at(
            assessment(
                "r-t-1",
                &fixture.members.referee,
                &fixture.members.target,
                AssessmentMeaning::InferredCapability,
                AssessmentDirection::Favorable,
                NOW - 500,
            ),
            EXPIRES,
        );
        let expiring_digest = record_digest(&vouch);
        for record in worked_vector(&fixture.members) {
            let candidate = expiring_at(record.clone(), EXPIRES);
            let is_vouch = record_digest(&candidate) == expiring_digest;
            submit(&fixture, if is_vouch { candidate } else { record }).await;
        }
        register_grant(&mut fixture, GRANT_PERIOD).await;
        let release = release(&fixture, WINDOW);
        let mut fixture = restart(fixture, vec![release]).await;
        let clock = Arc::new(AtomicU64::new(NOW));
        let ledger_clock = Arc::clone(&clock);
        fixture
            .service
            .set_evidence_clock(Arc::new(move || ledger_clock.load(Ordering::SeqCst)));
        let undisputed = read_at(&fixture, community(&fixture), AFTER_EXPIRY)
            .await
            .unwrap();
        assert_eq!(undisputed.disputed_excluded, Some(0));
        assert_eq!(undisputed.distinct_dependencies, Some(3));

        clock.store(disputed_at, Ordering::SeqCst);
        dispute(
            &fixture,
            "r-t-1",
            &fixture.members.target,
            EvidenceRecordRef::Assessment(AssessmentId::new(local("r-t-1")).unwrap()),
            &vouch,
        )
        .await;
        let live = read_at(&fixture, community(&fixture), EXPIRES - 1)
            .await
            .unwrap();
        assert_eq!(live.disputed_excluded, Some(1), "it has not expired yet");
        let expired = read_at(&fixture, community(&fixture), AFTER_EXPIRY)
            .await
            .unwrap();
        assert_eq!(expired.disputed_excluded, Some(0));
        assert_eq!(
            (expired.favourable, expired.unfavourable, expired.evidence),
            (
                undisputed.favourable,
                undisputed.unfavourable,
                undisputed.evidence
            )
        );
    }
}

#[tokio::test]
async fn members_without_evidence_get_the_engine_abstentions_and_no_numbers() {
    let mut fixture = provisioned().await;
    for record in worked_vector(&fixture.members) {
        submit(&fixture, record).await;
    }
    register_grant(&mut fixture, GRANT_PERIOD).await;
    let consumer = fixture.consumer.clone();
    fixture
        .service
        .register_owner_presentation_grant(
            &consumer,
            RegisterOwnerPresentationGrantCommand {
                idempotency_key: key("grant-silent"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: "grant-trust-opinion-silent".to_owned(),
                subject: fixture.members.silent.clone(),
                purpose: ContributionPurpose::StandingEvidence,
                recipient: RECIPIENT.to_owned(),
                period: ContributionPeriod {
                    starts_at_unix_seconds: GRANT_PERIOD.0,
                    ends_at_unix_seconds: GRANT_PERIOD.1,
                },
                expected_consent_revision: 0,
            },
            NOW,
        )
        .await
        .unwrap();
    let release = release(&fixture, WINDOW);
    let fixture = restart(fixture, vec![release]).await;

    let unseen = read(
        &fixture,
        request(
            &fixture,
            TrustOpinionView::Personal,
            Some(&fixture.members.silent),
        ),
    )
    .await
    .unwrap();
    assert_eq!(
        unseen.abstentions,
        vec![TrustAbstention::NoReachableReferee]
    );
    assert_eq!(unseen.favourable, None);
    assert_eq!(unseen.lower_bound, None);
    assert_eq!(unseen.band, None);
    assert_eq!(unseen.contributing_referees, Some(0));
    let explanation = unseen.explanation.unwrap();
    assert!(explanation.referees.is_empty());
    assert_eq!(
        explanation.withheld_because,
        vec![TrustAbstention::NoReachableReferee]
    );

    let mut no_evidence = community(&fixture);
    no_evidence.subject = fixture.members.silent.clone();
    no_evidence.owner_presentation_grant_id = "grant-trust-opinion-silent".to_owned();
    let answer = read(&fixture, no_evidence).await.unwrap();
    assert_eq!(answer.abstentions, vec![TrustAbstention::NoEvidence]);
    assert_eq!(answer.expected, None);
    assert_eq!(answer.disputed_excluded, Some(0));
}

/// `release-unavailable` means only "a release is configured for this scope and cannot serve".
#[tokio::test]
async fn release_unavailable_is_one_typed_answer_for_every_cause() {
    let base = || async {
        let mut fixture = provisioned().await;
        for record in worked_vector(&fixture.members) {
            submit(&fixture, record).await;
        }
        register_grant(&mut fixture, GRANT_PERIOD).await;
        fixture
    };
    let assert_unavailable = |answer: TrustOpinionAnswer, digest: Option<&str>| {
        assert_eq!(
            answer.abstentions,
            vec![TrustAbstention::ReleaseUnavailable]
        );
        assert_eq!(answer.favourable, None);
        assert_eq!(answer.expected, None);
        assert_eq!(answer.contributing_referees, None);
        assert_eq!(answer.disputed_excluded, None);
        assert_eq!(answer.explanation, None);
        assert_eq!(answer.lineage.parameter_source, ParameterSource::Release);
        assert_eq!(answer.lineage.parameter_set_id, None);
        assert_eq!(answer.lineage.release_digest.as_deref(), digest);
    };

    let fixture = base().await;
    let expired = release(&fixture, (NOW - 1_000, NOW));
    let digest = expired.content_digest.clone();
    let fixture = restart(fixture, vec![expired]).await;
    assert_unavailable(
        read(&fixture, community(&fixture)).await.unwrap(),
        Some(&digest),
    );

    let fixture = base().await;
    let future = release(&fixture, (NOW + 1, NOW + 1_000));
    let digest = future.content_digest.clone();
    let fixture = restart(fixture, vec![future]).await;
    assert_unavailable(
        read(&fixture, community(&fixture)).await.unwrap(),
        Some(&digest),
    );

    // The anchor is an admitted member but its continuity entry is no longer established.
    let fixture = base().await;
    publish_roster(
        &fixture.store,
        2,
        &[&fixture.members.referee, &fixture.members.target],
    )
    .await;
    let current = release(&fixture, WINDOW);
    let digest = current.content_digest.clone();
    let fixture = restart(fixture, vec![current]).await;
    let answer = read(&fixture, community(&fixture)).await.unwrap();
    assert!(answer.lineage.evidence_journal_head.is_some());
    assert_unavailable(answer, Some(&digest));

    // An anchor that is not a member of this application.
    let fixture = base().await;
    let foreign = sign_release(
        release_content(
            TENANT,
            CONSUMER_APPLICATION,
            CONTEXT,
            &[&fixture.members.foreign],
            parameter_set(),
            WINDOW,
        ),
        &governor(),
    );
    let digest = foreign.content_digest.clone();
    let fixture = restart(fixture, vec![foreign]).await;
    assert_unavailable(
        read(&fixture, community(&fixture)).await.unwrap(),
        Some(&digest),
    );
}

#[tokio::test]
async fn an_invalid_configured_release_refuses_start() {
    let fixture = provisioned().await;
    let store = fixture.store.clone();
    let forged = sign_release(
        release(&fixture, WINDOW).content,
        &SigningKey::from_bytes(&[9; 32]),
    );
    let mut tampered = release(&fixture, WINDOW);
    tampered.content.anchors[0].raw_weight = Rational::from_integer(2);
    let mut unknown_schema = release(&fixture, WINDOW);
    unknown_schema.schema_version = "ratahq-trust-release/0".to_owned();
    let twice = vec![release(&fixture, WINDOW), release(&fixture, (NOW, NOW + 5))];
    drop(fixture);
    for releases in [vec![forged], vec![tampered], vec![unknown_schema], twice] {
        let refused = PersistedService::start(config(releases), store.clone()).await;
        assert!(
            matches!(refused, Err(ServiceError::StartRefused { .. })),
            "{:?}",
            refused.err()
        );
    }
}

#[tokio::test]
async fn the_target_must_have_presented_a_matching_grant() {
    let fixture = provisioned().await;
    for record in worked_vector(&fixture.members) {
        submit(&fixture, record).await;
    }
    let release = release(&fixture, WINDOW);
    let fixture_without_grant = restart(fixture, vec![release.clone()]).await;
    assert_eq!(
        code(read(&fixture_without_grant, community(&fixture_without_grant)).await),
        "owner-presentation-refused"
    );

    let mut fixture = fixture_without_grant;
    register_grant(&mut fixture, GRANT_PERIOD).await;
    let fixture = restart(fixture, vec![release.clone()]).await;
    read(&fixture, community(&fixture)).await.unwrap();

    let mut wider = community(&fixture);
    wider.period.ends_at_unix_seconds += 1;
    assert_eq!(
        code(read(&fixture, wider).await),
        "owner-presentation-refused"
    );
    let mut other_recipient = community(&fixture);
    other_recipient.recipient = "recipient-other".to_owned();
    assert_eq!(
        code(read(&fixture, other_recipient).await),
        "owner-presentation-refused"
    );
    let mut other_purpose = community(&fixture);
    other_purpose.purpose = ContributionPurpose::LivingRecord;
    assert_eq!(
        code(read(&fixture, other_purpose).await),
        "owner-presentation-refused"
    );
    let mut ended = community(&fixture);
    ended.period.ends_at_unix_seconds = NOW - 1;
    assert_eq!(
        code(read(&fixture, ended).await),
        "owner-presentation-refused",
        "the period must cover the serving time"
    );

    let mut fixture = fixture;
    let consumer = fixture.consumer.clone();
    let target = fixture.members.target.clone();
    fixture
        .service
        .withdraw_owner_presentation_grant(
            &consumer,
            WithdrawOwnerPresentationGrantCommand {
                idempotency_key: key("withdraw-grant"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: GRANT.to_owned(),
                subject: target,
                expected_consent_revision: 1,
            },
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(
        code(read(&fixture, community(&fixture)).await),
        "owner-presentation-refused"
    );
}

#[tokio::test]
async fn the_viewer_and_the_view_shape_are_checked() {
    let fixture = served().await;
    let foreign_viewer = request(
        &fixture,
        TrustOpinionView::Personal,
        Some(&fixture.members.foreign),
    );
    assert_eq!(
        code(read(&fixture, foreign_viewer).await),
        "membership-not-admitted"
    );
    let unknown_viewer = request(&fixture, TrustOpinionView::Personal, Some(&"f".repeat(32)));
    assert_eq!(
        code(read(&fixture, unknown_viewer).await),
        "membership-not-admitted"
    );
    let mut foreign_subject = community(&fixture);
    foreign_subject.subject = fixture.members.foreign.clone();
    assert_eq!(
        code(read(&fixture, foreign_subject).await),
        "membership-not-admitted"
    );
    assert_eq!(
        code(
            read(
                &fixture,
                request(
                    &fixture,
                    TrustOpinionView::Community,
                    Some(&fixture.members.anchor)
                )
            )
            .await
        ),
        "malformed-request"
    );
    assert_eq!(
        code(
            read(
                &fixture,
                request(&fixture, TrustOpinionView::Personal, None)
            )
            .await
        ),
        "malformed-request"
    );
}

#[tokio::test]
async fn decay_quantises_serving_time_and_a_new_bucket_rebuilds() {
    let mut fixture = provisioned().await;
    for record in worked_vector(&fixture.members) {
        submit(&fixture, record).await;
    }
    register_grant(&mut fixture, GRANT_PERIOD).await;
    let mut parameters = parameter_set();
    parameters.time_decay.vouch = TimeDecay::Retention {
        retention: Rational::new(1, 2),
        bucket_seconds: 400,
    };
    let release = release_with(&fixture, WINDOW, parameters);
    let fixture = restart(fixture, vec![release]).await;
    let at = |now: u64| read_at(&fixture, community(&fixture), now);
    let first = at(NOW).await.unwrap();
    assert_eq!(
        first.lineage.evaluated_at_unix_seconds,
        Some(NOW - NOW % 400 + 399)
    );
    let same_bucket = at(NOW - NOW % 400 + 399).await.unwrap();
    assert_eq!(same_bucket, first);
    assert_eq!(fixture.service.read_authority().trust_area_builds(), 1);
    let next_bucket = at(NOW - NOW % 400 + 400).await.unwrap();
    assert_eq!(
        next_bucket.lineage.evaluated_at_unix_seconds,
        Some(NOW - NOW % 400 + 799)
    );
    assert_eq!(fixture.service.read_authority().trust_area_builds(), 2);
    assert_ne!(
        next_bucket.favourable, first.favourable,
        "the referee's vouches aged one more bucket"
    );
}

fn key_for(head: u64, release: &str, bucket: Option<u64>) -> AreaKey {
    AreaKey {
        scope: AreaScope {
            tenant: tenant(),
            application: ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
            context: ContextId::new(CONTEXT).unwrap(),
            governance: release.to_owned(),
        },
        bucket,
        journal_head: head,
        last_expiry: None,
        excluded_sources: Vec::new(),
        excluded_cross_app_sources: Vec::new(),
        cross_app_sources: Vec::new(),
    }
}

fn empty_area() -> Arc<CachedArea> {
    let mapped = crate::trust_evidence::map_area(
        &[],
        None,
        &crate::trust_evidence::AreaSelection {
            application: &ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
            context: &ContextId::new(CONTEXT).unwrap(),
            platform: &platform_handle_of(
                &tenant(),
                &ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
            ),
            anchors: Vec::new(),
            verifiers: BTreeSet::new(),
            excluded_sources: &BTreeSet::new(),
            cutoff: 0,
            serving_time: 0,
        },
        &[],
    )
    .unwrap();
    Arc::new(build_area(mapped, &parameter_set().validate().unwrap(), 0).unwrap())
}

async fn take(cache: &TrustAreaCache, key: AreaKey) -> Arc<CachedArea> {
    cache
        .get_or_build(key, || async { Ok(empty_area()) })
        .await
        .unwrap()
}

#[tokio::test]
async fn every_key_component_selects_its_own_graph() {
    let cache = TrustAreaCache::default();
    let base = take(&cache, key_for(1, "release-a", None)).await;
    assert!(Arc::ptr_eq(
        &base,
        &take(&cache, key_for(1, "release-a", None)).await
    ));
    assert_eq!(cache.builds(), 1);
    take(&cache, key_for(1, "release-b", None)).await;
    assert_eq!(cache.builds(), 2, "a release change rebuilds");
    take(&cache, key_for(1, "release-a", Some(400))).await;
    assert_eq!(cache.builds(), 3, "a bucket change rebuilds");
    take(&cache, key_for(2, "release-a", None)).await;
    assert_eq!(cache.builds(), 4, "a journal head change rebuilds");
    let mut crossed = key_for(2, "release-a", None);
    crossed.last_expiry = Some(NOW);
    take(&cache, crossed).await;
    assert_eq!(cache.builds(), 5, "a crossed expiry rebuilds");
    assert!(!cache.cached_keys().contains(&key_for(2, "release-a", None)));
    assert!(
        !cache.cached_keys().contains(&key_for(1, "release-a", None)),
        "the newer head evicted the older one of its scope"
    );
}

#[tokio::test]
async fn an_older_completion_never_displaces_a_newer_head() {
    let cache = TrustAreaCache::default();
    let newer = take(&cache, key_for(5, "release-a", None)).await;
    take(&cache, key_for(4, "release-a", None)).await;
    assert_eq!(cache.cached_keys(), vec![key_for(5, "release-a", None)]);
    assert!(Arc::ptr_eq(
        &newer,
        &take(&cache, key_for(5, "release-a", None)).await
    ));
}

#[tokio::test]
async fn single_flight_shares_one_build_and_a_failure_is_not_cached() {
    let cache = TrustAreaCache::default();
    let gate = Arc::new(tokio::sync::Notify::new());
    let slow = {
        let gate = Arc::clone(&gate);
        let cache = cache.clone();
        async move {
            cache
                .get_or_build(key_for(1, "release-a", None), || async move {
                    gate.notified().await;
                    Ok(empty_area())
                })
                .await
                .unwrap()
        }
    };
    let follower = {
        let cache = cache.clone();
        async move {
            tokio::task::yield_now().await;
            cache
                .get_or_build(key_for(1, "release-a", None), || async {
                    panic!("the follower must not build")
                })
                .await
                .unwrap()
        }
    };
    let release = async {
        tokio::task::yield_now().await;
        tokio::task::yield_now().await;
        gate.notify_one();
    };
    let (left, right, ()) = tokio::join!(slow, follower, release);
    assert!(Arc::ptr_eq(&left, &right));
    assert_eq!(cache.builds(), 1);

    let failed = cache
        .get_or_build(key_for(2, "release-a", None), || async {
            Err(ServiceError::ConsumerRefused {
                code: "derivation-refused",
                detail: "build failed".to_owned(),
            })
        })
        .await;
    assert!(failed.is_err());
    take(&cache, key_for(2, "release-a", None)).await;
    assert_eq!(cache.builds(), 3, "the failed build is retried");
}

#[tokio::test]
async fn the_cache_holds_a_bounded_number_of_areas() {
    let cache = TrustAreaCache::default();
    for index in 0..(DEFAULT_CACHED_AREAS as u64 + 8) {
        take(&cache, key_for(1, &format!("release-{index:03}"), None)).await;
    }
    let keys = cache.cached_keys();
    assert_eq!(keys.len(), DEFAULT_CACHED_AREAS);
    assert!(
        !keys.contains(&key_for(1, "release-000", None)),
        "least recently used goes first"
    );
}

/// The cache is shared by every tenant. One that fills it replaces its own areas, not the area
/// of a tenant that holds fewer.
#[tokio::test]
async fn a_tenant_with_many_areas_evicts_its_own_first() {
    let cache = TrustAreaCache::with_capacity(4);
    let mut quiet = key_for(1, "release-quiet", None);
    quiet.scope.tenant = TenantId::new("tenant-quiet").unwrap();
    take(&cache, quiet.clone()).await;
    for index in 0..20 {
        take(&cache, key_for(1, &format!("release-{index:03}"), None)).await;
    }
    let keys = cache.cached_keys();
    assert_eq!(keys.len(), 4);
    assert!(keys.contains(&quiet), "{keys:?}");
}

/// A context that no evidence is about takes no place in the cache, however many a caller names.
#[tokio::test]
async fn contexts_without_evidence_are_answered_without_being_kept() {
    let fixture = served().await;
    let served = read(&fixture, community(&fixture)).await.unwrap();
    let kept = || fixture.service.read_authority().trust_area_keys();
    let before = kept();
    assert_eq!(before.len(), 1);
    for index in 0..(DEFAULT_CACHED_AREAS + 4) {
        let mut unknown = request(
            &fixture,
            TrustOpinionView::Personal,
            Some(&fixture.members.anchor),
        );
        unknown.context_id = ContextId::new(format!("context-unknown-{index}")).unwrap();
        let answer = read(&fixture, unknown).await.unwrap();
        assert!(answer.abstentions.contains(&TrustAbstention::NoEvidence));
    }
    assert_eq!(kept(), before);
    assert_eq!(read(&fixture, community(&fixture)).await.unwrap(), served);
}

#[test]
fn evaluation_time_is_constant_without_decay_and_the_last_second_of_the_bucket_with_it() {
    assert_eq!(evaluation_time(None, 12_345), (None, u64::MAX));
    assert_eq!(evaluation_time(Some(100), 12_345), (Some(12_300), 12_399));
    assert_eq!(evaluation_time(Some(100), 12_300), (Some(12_300), 12_399));
    assert_eq!(evaluation_time(Some(100), 12_399), (Some(12_300), 12_399));
    assert_eq!(evaluation_time(Some(1), 12_345), (Some(12_345), 12_345));
    assert_eq!(
        evaluation_time(Some(100), u64::MAX),
        (Some(u64::MAX - u64::MAX % 100), u64::MAX)
    );
}

/// Evidence observed inside the current decay bucket, before serving time, counts as soon as
/// the evidence journal head moves — not from the next bucket boundary.
#[tokio::test]
async fn evidence_observed_inside_the_current_bucket_counts_at_once() {
    let mut fixture = provisioned().await;
    for record in worked_vector(&fixture.members) {
        submit(&fixture, record).await;
    }
    register_grant(&mut fixture, GRANT_PERIOD).await;
    let mut parameters = parameter_set();
    parameters.time_decay.vouch = TimeDecay::Retention {
        retention: Rational::new(1, 2),
        bucket_seconds: 300,
    };
    let release = release_with(&fixture, WINDOW, parameters);
    let fixture = restart(fixture, vec![release]).await;
    let bucket_start = NOW - NOW % 300;
    let observed_at = NOW - 100;
    assert!(
        observed_at > bucket_start,
        "the record is observed inside the bucket"
    );
    let before = read_at(&fixture, community(&fixture), NOW).await.unwrap();
    submit(
        &fixture,
        event(
            "e-x-t",
            &fixture.members.other,
            &fixture.members.target,
            observed_at,
        ),
    )
    .await;
    let after = read_at(&fixture, community(&fixture), NOW).await.unwrap();
    assert_eq!(
        after.lineage.evaluated_at_unix_seconds,
        Some(bucket_start + 299)
    );
    assert!(
        after.lineage.evidence_journal_head.unwrap()
            > before.lineage.evidence_journal_head.unwrap()
    );
    assert_ne!(
        after.favourable, before.favourable,
        "the interaction observed after the bucket start counts"
    );
}

/// The community chain runs once per cached area: reads that miss the opinion memo reuse the
/// kept chain run, and a personal read does not touch it.
#[tokio::test]
async fn the_community_chain_runs_once_per_cached_area() {
    let fixture = served().await;
    let mut plain = community(&fixture);
    plain.explain = false;
    let plain = read(&fixture, plain).await.unwrap();
    let explained = read(&fixture, community(&fixture)).await.unwrap();
    assert!(plain.explanation.is_none());
    read(
        &fixture,
        request(
            &fixture,
            TrustOpinionView::Personal,
            Some(&fixture.members.anchor),
        ),
    )
    .await
    .unwrap();
    assert_eq!(fixture.service.read_authority().trust_area_builds(), 1);
    assert_eq!(fixture.service.read_authority().trust_community_runs(), 1);
    assert_eq!(
        (&plain.favourable, &plain.unfavourable, &plain.band),
        (
            &explained.favourable,
            &explained.unfavourable,
            &explained.band
        )
    );
    assert!(explained.explanation.is_some());
}

#[tokio::test]
async fn disputed_excluded_counts_only_records_about_the_target() {
    let fixture = served().await;
    let about_target = assessment(
        "r-t-1",
        &fixture.members.referee,
        &fixture.members.target,
        AssessmentMeaning::InferredCapability,
        AssessmentDirection::Favorable,
        NOW - 500,
    );
    dispute(
        &fixture,
        "r-t-1",
        &fixture.members.target,
        EvidenceRecordRef::Assessment(AssessmentId::new(local("r-t-1")).unwrap()),
        &about_target,
    )
    .await;
    let about_other = assessment(
        "case-1",
        &fixture.members.referee,
        &fixture.members.other,
        AssessmentMeaning::Observation,
        AssessmentDirection::Favorable,
        NOW - 500,
    );
    dispute(
        &fixture,
        "case-1",
        &fixture.members.other,
        EvidenceRecordRef::Assessment(AssessmentId::new(local("case-1")).unwrap()),
        &about_other,
    )
    .await;
    let answer = read(&fixture, community(&fixture)).await.unwrap();
    assert_eq!(
        answer.disputed_excluded,
        Some(1),
        "the dispute about another member is not this answer's"
    );
}

#[tokio::test]
async fn a_resource_ceiling_leaves_the_counts_absent() {
    let mut fixture = provisioned().await;
    for record in worked_vector(&fixture.members) {
        submit(&fixture, record).await;
    }
    register_grant(&mut fixture, GRANT_PERIOD).await;
    let mut parameters = parameter_set();
    parameters.ceilings.members = 2;
    let release = release_with(&fixture, WINDOW, parameters);
    let fixture = restart(fixture, vec![release]).await;
    let answer = read(&fixture, community(&fixture)).await.unwrap();
    assert_eq!(
        answer.abstentions,
        vec![TrustAbstention::ResourceBudgetExceeded]
    );
    assert_eq!(answer.contributing_referees, None);
    assert_eq!(answer.distinct_dependencies, None);
    assert_eq!(answer.favourable, None);
    let wire = serde_json::to_value(&answer).unwrap();
    assert!(wire.get("contributing_referees").is_none());
    assert!(wire.get("distinct_dependencies").is_none());
}

/// Only an entry that DECLARES a disposition other than established makes the viewer's control
/// unknown; a viewer the roster does not name is provisional and is served.
#[tokio::test]
async fn a_viewer_without_an_established_entry_abstains_with_viewer_control_unknown() {
    let fixture = served().await;
    let members = &fixture.members;
    publish_roster(
        &fixture.store,
        2,
        &[
            &members.anchor,
            &members.referee,
            &members.target,
            &members.other,
        ],
    )
    .await;
    let unrostered = read(
        &fixture,
        request(
            &fixture,
            TrustOpinionView::Personal,
            Some(&fixture.members.silent),
        ),
    )
    .await
    .unwrap();
    assert_eq!(
        unrostered.abstentions,
        vec![TrustAbstention::NoReachableReferee],
        "a viewer without an entry is computed: it has no evidence, so it reaches nobody"
    );
    for (version, disposition) in [
        (3, ContinuityDisposition::Contested),
        (4, ContinuityDisposition::Insufficient),
    ] {
        publish_roster_entries(
            &fixture.store,
            version,
            &[
                (&members.anchor, ContinuityDisposition::Established),
                (&members.referee, ContinuityDisposition::Established),
                (&members.target, ContinuityDisposition::Established),
                (&members.other, ContinuityDisposition::Established),
                (&members.silent, disposition),
            ],
        )
        .await;
        let declared = read(
            &fixture,
            request(
                &fixture,
                TrustOpinionView::Personal,
                Some(&fixture.members.silent),
            ),
        )
        .await
        .unwrap();
        assert_eq!(
            declared.abstentions,
            vec![TrustAbstention::ViewerControlUnknown],
            "{disposition:?}"
        );
    }
    let answer = read(
        &fixture,
        request(
            &fixture,
            TrustOpinionView::Personal,
            Some(&fixture.members.silent),
        ),
    )
    .await
    .unwrap();
    assert_eq!(
        answer.abstentions,
        vec![TrustAbstention::ViewerControlUnknown]
    );
    assert_eq!(answer.favourable, None);
    assert_eq!(answer.contributing_referees, None);
    assert_eq!(answer.disputed_excluded, None);
    assert_eq!(answer.explanation, None);
    assert!(answer.lineage.release_digest.is_some());
    assert!(answer.lineage.evidence_journal_head.is_some());
    let community = read(&fixture, community(&fixture)).await.unwrap();
    assert_worked_vector(&community, &fixture);
}

#[tokio::test]
async fn every_verifier_must_be_an_admitted_established_member() {
    let base = || async {
        let mut fixture = provisioned().await;
        for record in worked_vector(&fixture.members) {
            submit(&fixture, record).await;
        }
        register_grant(&mut fixture, GRANT_PERIOD).await;
        fixture
    };
    let with_verifiers = |fixture: &Fixture, verifiers: &[&String]| {
        let mut content = release(fixture, WINDOW).content;
        content.verifiers = Some(
            verifiers
                .iter()
                .map(|handle| MembershipHandle::new(handle.as_str()).unwrap())
                .collect(),
        );
        sign_release(content, &governor())
    };

    let fixture = base().await;
    let foreign = with_verifiers(
        &fixture,
        &[&fixture.members.anchor, &fixture.members.foreign],
    );
    let fixture = restart(fixture, vec![foreign]).await;
    let answer = read(&fixture, community(&fixture)).await.unwrap();
    assert_eq!(
        answer.abstentions,
        vec![TrustAbstention::ReleaseUnavailable]
    );
    assert_eq!(
        answer.lineage.evidence_journal_head, None,
        "refused at prepare"
    );

    let fixture = base().await;
    let members = &fixture.members;
    publish_roster(
        &fixture.store,
        2,
        &[
            &members.anchor,
            &members.referee,
            &members.target,
            &members.other,
        ],
    )
    .await;
    let unestablished = with_verifiers(
        &fixture,
        &[&fixture.members.anchor, &fixture.members.silent],
    );
    let fixture = restart(fixture, vec![unestablished]).await;
    let answer = read(&fixture, community(&fixture)).await.unwrap();
    assert_eq!(
        answer.abstentions,
        vec![TrustAbstention::ReleaseUnavailable]
    );
    assert!(
        answer.lineage.evidence_journal_head.is_some(),
        "refused against the cut's roster"
    );
    assert_eq!(answer.favourable, None);
}

/// A member that leaves between two reads stops counting, and is never named again.
#[tokio::test]
async fn a_source_that_leaves_between_two_reads_stops_counting() {
    let fixture = served().await;
    submit(
        &fixture,
        event(
            "e-x-t",
            &fixture.members.other,
            &fixture.members.target,
            NOW - 100,
        ),
    )
    .await;
    let before = read(&fixture, community(&fixture)).await.unwrap();
    let other = fixture.members.other.clone();
    let named = |answer: &TrustOpinionAnswer| {
        answer
            .explanation
            .as_ref()
            .unwrap()
            .referees
            .iter()
            .any(|referee| referee.member == other)
    };
    assert!(named(&before), "the interaction's author is a referee");
    assert_ne!(before.favourable.as_deref(), Some("0.4999"));

    let mut fixture = fixture;
    suspend(&mut fixture, "other").await;
    let after = read(&fixture, community(&fixture)).await.unwrap();
    assert!(!named(&after), "a departed member is never named");
    assert_eq!(
        after.lineage.evidence_journal_head,
        before.lineage.evidence_journal_head
    );
    assert_worked_vector(&after, &fixture);
    assert_eq!(
        fixture.service.read_authority().trust_area_builds(),
        2,
        "admission is part of the cache key"
    );
}

/// The answer without a suspended source is the answer from before that source reported: every
/// other number, count and explanation is the same, and reactivation restores the exact earlier
/// answer.
#[tokio::test]
async fn a_suspended_source_stops_counting_and_nothing_else_changes() {
    // The two views; the journal head is the only field that may differ between equal answers.
    async fn both(fixture: &Fixture) -> [TrustOpinionAnswer; 2] {
        let anchor = fixture.members.anchor.clone();
        let mut answers = [
            read(fixture, community(fixture)).await.unwrap(),
            read(
                fixture,
                request(fixture, TrustOpinionView::Personal, Some(&anchor)),
            )
            .await
            .unwrap(),
        ];
        for answer in &mut answers {
            assert!(answer.lineage.evidence_journal_head.take().is_some());
        }
        answers
    }

    let mut fixture = served().await;
    let without = both(&fixture).await;
    let report = assessment(
        "m-x-t",
        &fixture.members.other,
        &fixture.members.target,
        AssessmentMeaning::InferredCapability,
        AssessmentDirection::Favorable,
        NOW - 100,
    );
    submit(&fixture, report).await;
    let with = both(&fixture).await;
    for (with, without) in with.iter().zip(&without) {
        assert_ne!(with.favourable, without.favourable, "the report counts");
        assert_eq!(
            with.contributing_referees,
            without.contributing_referees.map(|count| count + 1)
        );
    }

    suspend(&mut fixture, "other").await;
    assert_eq!(both(&fixture).await, without);

    transition(
        &mut fixture,
        "other",
        ratahq_identity::MembershipTransition::Reactivate,
    )
    .await;
    assert_eq!(both(&fixture).await, with);
}

async fn prepared_and_fetched(
    fixture: &Fixture,
    request: TrustOpinionRequest,
    now: u64,
) -> crate::FetchedTrustOpinion<InMemoryStore> {
    fixture
        .service
        .read_authority()
        .prepare_trust_opinion(&fixture.consumer, request, now)
        .unwrap()
        .fetch()
        .await
}

fn assert_lapsed(answer: &TrustOpinionAnswer) {
    assert_eq!(
        answer.abstentions,
        vec![TrustAbstention::ReleaseUnavailable]
    );
    assert_eq!(answer.favourable, None);
    assert_eq!(answer.contributing_referees, None);
    assert_eq!(answer.explanation, None);
    assert!(answer.lineage.release_digest.is_some());
}

#[tokio::test]
async fn an_anchor_leaving_between_prepare_and_finalize_answers_release_unavailable() {
    let mut fixture = served().await;
    let fetched = prepared_and_fetched(&fixture, community(&fixture), NOW).await;
    suspend(&mut fixture, "anchor").await;
    let answer = fixture
        .service
        .read_authority()
        .finalize_trust_opinion(fetched, NOW)
        .unwrap();
    assert_lapsed(&answer);
    assert!(answer.lineage.evidence_journal_head.is_some());
}

#[tokio::test]
async fn a_release_window_closing_between_prepare_and_finalize_answers_release_unavailable() {
    let mut fixture = provisioned().await;
    for record in worked_vector(&fixture.members) {
        submit(&fixture, record).await;
    }
    register_grant(&mut fixture, GRANT_PERIOD).await;
    let closing = release(&fixture, (NOW - 1_000, NOW + 1));
    let fixture = restart(fixture, vec![closing]).await;
    let fetched = prepared_and_fetched(&fixture, community(&fixture), NOW).await;
    let answer = fixture
        .service
        .read_authority()
        .finalize_trust_opinion(fetched, NOW + 1)
        .unwrap();
    assert_lapsed(&answer);
}

#[tokio::test]
async fn a_decay_bucket_ending_between_prepare_and_finalize_answers_release_unavailable() {
    let mut fixture = provisioned().await;
    for record in worked_vector(&fixture.members) {
        submit(&fixture, record).await;
    }
    register_grant(&mut fixture, GRANT_PERIOD).await;
    let mut parameters = parameter_set();
    parameters.time_decay.vouch = TimeDecay::Retention {
        retention: Rational::new(1, 2),
        bucket_seconds: 400,
    };
    let release = release_with(&fixture, WINDOW, parameters);
    let fixture = restart(fixture, vec![release]).await;
    let last_second = NOW - NOW % 400 + 399;
    let fetched = prepared_and_fetched(&fixture, community(&fixture), last_second).await;
    let same_bucket = fixture
        .service
        .read_authority()
        .finalize_trust_opinion(fetched, last_second)
        .unwrap();
    assert!(same_bucket.abstentions.is_empty());
    let fetched = prepared_and_fetched(&fixture, community(&fixture), last_second).await;
    let next_bucket = fixture
        .service
        .read_authority()
        .finalize_trust_opinion(fetched, last_second + 1)
        .unwrap();
    assert_lapsed(&next_bucket);
}

#[tokio::test]
async fn a_grant_withdrawn_between_prepare_and_finalize_is_refused() {
    let mut fixture = served().await;
    let fetched = prepared_and_fetched(&fixture, community(&fixture), NOW).await;
    let consumer = fixture.consumer.clone();
    let target = fixture.members.target.clone();
    fixture
        .service
        .withdraw_owner_presentation_grant(
            &consumer,
            WithdrawOwnerPresentationGrantCommand {
                idempotency_key: key("withdraw-mid-read"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: GRANT.to_owned(),
                subject: target,
                expected_consent_revision: 1,
            },
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(
        code(
            fixture
                .service
                .read_authority()
                .finalize_trust_opinion(fetched, NOW)
        ),
        "owner-presentation-refused"
    );
}

#[tokio::test]
async fn a_build_whose_caller_went_away_completes_and_a_retry_joins_it() {
    let cache = TrustAreaCache::default();
    let gate = Arc::new(tokio::sync::Notify::new());
    let first = {
        let cache = cache.clone();
        let gate = Arc::clone(&gate);
        tokio::spawn(async move {
            cache
                .get_or_build(key_for(1, "release-a", None), || async move {
                    gate.notified().await;
                    Ok(empty_area())
                })
                .await
        })
    };
    while cache.builds() == 0 {
        tokio::task::yield_now().await;
    }
    first.abort();
    assert!(first.await.unwrap_err().is_cancelled());
    gate.notify_one();
    let joined = cache
        .get_or_build(key_for(1, "release-a", None), || async {
            panic!("the retry must join the running build")
        })
        .await
        .unwrap();
    assert_eq!(cache.builds(), 1);
    assert!(Arc::ptr_eq(
        &joined,
        &take(&cache, key_for(1, "release-a", None)).await
    ));
}

#[tokio::test]
async fn a_newer_decay_bucket_evicts_the_older_buckets_of_its_scope() {
    let cache = TrustAreaCache::default();
    take(&cache, key_for(1, "release-a", Some(0))).await;
    take(&cache, key_for(1, "release-b", Some(0))).await;
    take(&cache, key_for(1, "release-a", Some(400))).await;
    let keys = cache.cached_keys();
    assert!(!keys.contains(&key_for(1, "release-a", Some(0))));
    assert!(
        keys.contains(&key_for(1, "release-b", Some(0))),
        "another scope keeps its bucket"
    );
    assert!(keys.contains(&key_for(1, "release-a", Some(400))));
    take(&cache, key_for(1, "release-a", Some(0))).await;
    assert!(
        !cache
            .cached_keys()
            .contains(&key_for(1, "release-a", Some(0))),
        "a read of an older bucket is answered without being cached"
    );
    assert_eq!(cache.builds(), 4);
}

#[tokio::test]
async fn cut_opens_of_one_tenant_are_serial_and_other_tenants_proceed() {
    let cache = TrustAreaCache::default();
    let running = Arc::new(AtomicU64::new(0));
    let peak = Arc::new(AtomicU64::new(0));
    let open = |tenant: &'static str| {
        let cache = cache.clone();
        let running = Arc::clone(&running);
        let peak = Arc::clone(&peak);
        async move {
            cache
                .open_cut_serially(&TenantId::new(tenant).unwrap(), || async {
                    let now = running.fetch_add(1, Ordering::SeqCst) + 1;
                    peak.fetch_max(now, Ordering::SeqCst);
                    for _ in 0..4 {
                        tokio::task::yield_now().await;
                    }
                    running.fetch_sub(1, Ordering::SeqCst);
                })
                .await
        }
    };
    tokio::join!(open("tenant-a"), open("tenant-a"), open("tenant-a"));
    assert_eq!(peak.load(Ordering::SeqCst), 1);
    peak.store(0, Ordering::SeqCst);
    tokio::join!(open("tenant-a"), open("tenant-b"));
    assert_eq!(peak.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn the_cache_bound_is_configurable_and_checked_at_start() {
    let cache = TrustAreaCache::with_capacity(2);
    for index in 0..4 {
        take(&cache, key_for(1, &format!("release-{index}"), None)).await;
    }
    assert_eq!(cache.cached_keys().len(), 2);

    let fixture = provisioned().await;
    let store = fixture.store.clone();
    let release = release(&fixture, WINDOW);
    drop(fixture);
    for (entries, starts) in [
        (Some(0), false),
        (Some(MAX_CACHED_AREAS + 1), false),
        (Some(1), true),
        (None, true),
    ] {
        let mut config = config(vec![release.clone()]);
        config.contextual_evidence.trust_area_cache_entries = entries;
        let started = PersistedService::start(config, store.clone()).await;
        assert_eq!(started.is_ok(), starts, "{entries:?}");
    }
}

#[path = "trust_opinion_scenario_tests.rs"]
mod scenarios;

// Zero configuration (`docs/plans/2026-11-10-platform-trust-api.md` §4): no release, the
// built-in defaults, the platform handle as the one anchor and verifier.

fn platform() -> String {
    platform_handle_of(
        &tenant(),
        &ApplicationId::new(CONSUMER_APPLICATION).unwrap(),
    )
    .as_str()
    .to_owned()
}

async fn try_submit(
    fixture: &Fixture,
    request: EvidenceRecordRequest,
) -> Result<crate::EvidenceRecordReceipt, ServiceError> {
    let header = crate::evidence_persistence::PersistedRecord::from(request.record.clone())
        .envelope()
        .idempotency_key
        .as_str()
        .to_owned();
    fixture
        .service
        .read_authority()
        .prepare_evidence_record(&fixture.consumer, &header, request, NOW)?
        .submit(fixture.service.read_authority_handle())
        .await
}

fn refusal<T: std::fmt::Debug>(result: Result<T, ServiceError>) -> &'static str {
    match result {
        Err(ServiceError::ConsumerRefused { code, .. }) => code,
        other => panic!("expected a typed refusal, got {other:?}"),
    }
}

/// The worked vector, the anchor's own observation of the target and the target's grant,
/// served with no release and no restart. Under the defaults the worked vector alone stays
/// below the publication floor for a viewer two hops away (`insufficient-evidence`); the
/// direct observation makes the personal view publish.
async fn unconfigured() -> Fixture {
    let mut fixture = provisioned().await;
    for record in worked_vector(&fixture.members) {
        submit(&fixture, record).await;
    }
    submit(
        &fixture,
        assessment(
            "a-t-direct",
            &fixture.members.anchor,
            &fixture.members.target,
            AssessmentMeaning::Observation,
            AssessmentDirection::Favorable,
            NOW - 400,
        ),
    )
    .await;
    register_grant(&mut fixture, GRANT_PERIOD).await;
    fixture
}

fn assert_default_lineage(answer: &TrustOpinionAnswer) {
    let lineage = &answer.lineage;
    assert_eq!(lineage.parameter_source, ParameterSource::Default);
    assert_eq!(lineage.parameter_set_id, Some("ratahq-trust-defaults/1"));
    assert_eq!(lineage.release_digest, None);
    assert_eq!(
        lineage.parameter_digest.as_deref(),
        Some(
            crate::trust_release::trust_defaults()
                .unwrap()
                .parameter_digest
                .as_str()
        )
    );
    assert_eq!(
        lineage.evaluated_at_unix_seconds,
        Some(evaluation_time(Some(2_592_000), NOW).1),
        "the defaults age evidence in 30-day buckets"
    );
}

fn personal_from_anchor(fixture: &Fixture) -> TrustOpinionRequest {
    request(
        fixture,
        TrustOpinionView::Personal,
        Some(&fixture.members.anchor),
    )
}

#[tokio::test]
async fn without_a_release_the_defaults_serve_every_context_of_the_evidence() {
    let fixture = unconfigured().await;
    let personal = read(&fixture, personal_from_anchor(&fixture))
        .await
        .unwrap();
    assert!(personal.abstentions.is_empty(), "{personal:?}");
    assert!(personal.expected.is_some() && personal.band.is_some());
    assert_default_lineage(&personal);

    // A context nobody declared and no evidence names is served too, not refused.
    let mut elsewhere = personal_from_anchor(&fixture);
    elsewhere.context_id = ContextId::new("context-undeclared").unwrap();
    let answer = read(&fixture, elsewhere).await.unwrap();
    assert!(
        answer.abstentions.contains(&TrustAbstention::NoEvidence),
        "{answer:?}"
    );
    assert_eq!(answer.expected, None);
    assert_default_lineage(&answer);
}

#[tokio::test]
async fn a_release_overrides_the_defaults_for_its_own_context_only() {
    let fixture = unconfigured().await;
    let mut other_context = release(&fixture, WINDOW).content;
    other_context.context_id = ContextId::new("context-2").unwrap();
    let other_context = sign_release(other_context, &governor());
    let fixture = restart(fixture, vec![other_context]).await;
    let answer = read(&fixture, personal_from_anchor(&fixture))
        .await
        .unwrap();
    assert_default_lineage(&answer);

    let current = release(&fixture, WINDOW);
    let fixture = restart(fixture, vec![current.clone()]).await;
    let answer = read(&fixture, community(&fixture)).await.unwrap();
    assert!(answer.abstentions.is_empty(), "{answer:?}");
    assert_eq!(answer.lineage.parameter_source, ParameterSource::Release);
    assert_eq!(answer.lineage.parameter_set_id, None);
    assert_eq!(
        answer.lineage.release_digest.as_deref(),
        Some(current.content_digest.as_str())
    );
}

/// `no-platform-attestation` holds exactly while the platform handle has no outgoing referral
/// edge: unfavourable and interaction evidence by the platform create none; a favourable
/// first-hand report does. The personal view answers throughout.
#[tokio::test]
async fn no_platform_attestation_holds_exactly_while_the_platform_row_is_empty() {
    let fixture = unconfigured().await;
    let assert_abstains = |answer: TrustOpinionAnswer| {
        assert_eq!(
            answer.abstentions,
            vec![TrustAbstention::NoPlatformAttestation]
        );
        for value in [
            &answer.favourable,
            &answer.unfavourable,
            &answer.evidence,
            &answer.expected,
            &answer.lower_bound,
            &answer.uncertainty,
        ] {
            assert_eq!(value, &None);
        }
        assert_eq!(answer.band, None);
        assert_eq!(answer.contributing_referees, None);
        assert_eq!(answer.disputed_excluded, None);
        assert_eq!(answer.explanation, None);
        assert_default_lineage(&answer);
    };
    let platform = platform();
    assert_abstains(read(&fixture, community(&fixture)).await.unwrap());

    submit(
        &fixture,
        assessment(
            "p-t-adverse",
            &platform,
            &fixture.members.target,
            AssessmentMeaning::Observation,
            AssessmentDirection::Adverse,
            NOW - 50,
        ),
    )
    .await;
    submit(
        &fixture,
        event("p-r-event", &platform, &fixture.members.referee, NOW - 40),
    )
    .await;
    assert_abstains(read(&fixture, community(&fixture)).await.unwrap());
    let personal = read(&fixture, personal_from_anchor(&fixture))
        .await
        .unwrap();
    assert!(personal.expected.is_some(), "{personal:?}");

    submit(
        &fixture,
        assessment(
            "p-r-order",
            &platform,
            &fixture.members.referee,
            AssessmentMeaning::Observation,
            AssessmentDirection::Favorable,
            NOW - 30,
        ),
    )
    .await;
    let answer = read(&fixture, community(&fixture)).await.unwrap();
    assert!(
        !answer
            .abstentions
            .contains(&TrustAbstention::NoPlatformAttestation),
        "{answer:?}"
    );
    assert!(answer.expected.is_some(), "{answer:?}");
    assert_default_lineage(&answer);
    let explanation = answer.explanation.unwrap();
    assert!(
        explanation
            .referees
            .iter()
            .any(|referee| referee.member == platform),
        "the platform's own adverse report about the target counts"
    );
    for referee in &explanation.referees {
        if let Some(path) = &referee.path {
            assert_eq!(
                path.members[0], platform,
                "every path starts at the platform"
            );
        }
    }
}

/// The platform's word is evidence like any other: once its only attestation has expired, the
/// community view has no platform attestation again.
#[tokio::test]
async fn an_expired_platform_attestation_leaves_no_platform_attestation() {
    let fixture = unconfigured().await;
    let attestation = assessment(
        "p-r-order",
        &platform(),
        &fixture.members.referee,
        AssessmentMeaning::Observation,
        AssessmentDirection::Favorable,
        NOW - 30,
    );
    submit(&fixture, expiring_at(attestation, EXPIRES)).await;
    let attested = read_at(&fixture, community(&fixture), EXPIRES - 1)
        .await
        .unwrap();
    assert!(
        !attested
            .abstentions
            .contains(&TrustAbstention::NoPlatformAttestation),
        "{attested:?}"
    );
    let expired = read_at(&fixture, community(&fixture), EXPIRES)
        .await
        .unwrap();
    assert_eq!(
        expired.abstentions,
        vec![TrustAbstention::NoPlatformAttestation]
    );
}

#[tokio::test]
async fn the_platform_handle_is_never_a_target_or_a_viewer() {
    let fixture = unconfigured().await;
    let mut as_target = community(&fixture);
    as_target.subject = platform();
    assert_eq!(
        code(read(&fixture, as_target).await),
        "membership-not-admitted"
    );
    let as_viewer = request(&fixture, TrustOpinionView::Personal, Some(&platform()));
    assert_eq!(
        code(read(&fixture, as_viewer).await),
        "membership-not-admitted"
    );
}

fn boundary_action(id: &str, actor: &str, target: &str) -> EvidenceRecordRequest {
    let mut envelope = envelope(actor, &key(id), NOW - 20);
    envelope.visibility = VisibilityDefault::Personal;
    envelope.portability = PortabilityDefault::Personal;
    let content = BoundaryActionContent {
        boundary_action_id: BoundaryActionId::new(local(id)).unwrap(),
        envelope,
        target_handle: MembershipHandle::new(target).unwrap(),
        action: BoundaryActionKind::Block,
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&content);
    submission(
        SubmittedEvidenceRecord::BoundaryAction {
            wire: BoundaryActionWire {
                schema_version: BOUNDARY_ACTION_SCHEMA.to_owned(),
                content,
                signature_sha256,
                content_digest,
            },
        },
        signature_hex,
    )
}

fn safety_report(
    id: &str,
    actor: &str,
    subject: &str,
    corroborator: &str,
) -> EvidenceRecordRequest {
    let mut envelope = envelope(actor, &key(id), NOW - 20);
    envelope.visibility = VisibilityDefault::RestrictedSafety;
    envelope.portability = PortabilityDefault::RestrictedSafety;
    let content = SafetyReportContent {
        safety_report_id: SafetyReportId::new(local(id)).unwrap(),
        envelope,
        subject_handle: MembershipHandle::new(subject).unwrap(),
        justification: "reported conduct".to_owned(),
        corroborations: vec![CorroborationRef {
            source_handle: MembershipHandle::new(corroborator).unwrap(),
            evidence_sha256: digest(b"corroborating evidence"),
        }],
    };
    let (signature_sha256, content_digest, signature_hex) = sign(&content);
    submission(
        SubmittedEvidenceRecord::SafetyReport {
            wire: SafetyReportWire {
                schema_version: SAFETY_REPORT_SCHEMA.to_owned(),
                content,
                signature_sha256,
                content_digest,
            },
        },
        signature_hex,
    )
}

#[tokio::test]
async fn the_platform_handle_is_admitted_only_as_its_own_applications_actor() {
    let fixture = provisioned().await;
    let members = &fixture.members;
    let platform = platform();
    let observation = |id: &str, actor: &str, subject: &str| {
        assessment(
            id,
            actor,
            subject,
            AssessmentMeaning::Observation,
            AssessmentDirection::Favorable,
            NOW - 20,
        )
    };
    try_submit(
        &fixture,
        observation("p-as-actor", &platform, &members.referee),
    )
    .await
    .unwrap();
    try_submit(
        &fixture,
        boundary_action("p-blocks", &platform, &members.target),
    )
    .await
    .unwrap();

    let foreign_platform =
        platform_handle_of(&tenant(), &ApplicationId::new(FOREIGN_APPLICATION).unwrap());
    let unknown = "0".repeat(31) + "9";
    for (label, refused) in [
        (
            "subject",
            observation("p-as-subject", &members.referee, &platform),
        ),
        (
            "boundary target",
            boundary_action("p-blocked", &members.referee, &platform),
        ),
        (
            "corroboration source",
            safety_report(
                "p-corroborates",
                &members.referee,
                &members.target,
                &platform,
            ),
        ),
        (
            "another application's platform handle as actor",
            observation(
                "foreign-platform",
                foreign_platform.as_str(),
                &members.referee,
            ),
        ),
    ] {
        assert_eq!(
            refusal(try_submit(&fixture, refused).await),
            "membership-not-admitted",
            "{label}"
        );
    }
    // The same refusal as a handle that is no member at all.
    assert_eq!(
        refusal(
            try_submit(
                &fixture,
                observation("unknown-subject", &members.referee, &unknown)
            )
            .await
        ),
        "membership-not-admitted"
    );
}

/// The platform may record an outcome and the resolution that names it (design §4); it never
/// resolves an assessment it authored. The ledger rebuilds what it admitted.
#[tokio::test]
async fn the_platform_resolves_its_own_outcome_never_its_own_assessment_and_rebuilds() {
    let mut fixture = provisioned().await;
    let members = &fixture.members;
    let platform = platform();
    for record in [
        assessment(
            "r-t-obs",
            &members.referee,
            &members.target,
            AssessmentMeaning::Observation,
            AssessmentDirection::Favorable,
            NOW - 60,
        ),
        outcome("o-r-t-obs", &platform, &members.target, "r-t-obs", NOW - 50),
        resolution(
            "res-r-t-obs",
            &platform,
            "r-t-obs",
            "o-r-t-obs",
            ResolutionBearing::Corroborates,
            NOW - 40,
        ),
        assessment(
            "p-r-obs",
            &platform,
            &members.referee,
            AssessmentMeaning::Observation,
            AssessmentDirection::Favorable,
            NOW - 60,
        ),
        outcome(
            "o-p-r-obs",
            &members.target,
            &members.referee,
            "p-r-obs",
            NOW - 50,
        ),
        assessment(
            "p-t-obs",
            &platform,
            &members.target,
            AssessmentMeaning::Observation,
            AssessmentDirection::Favorable,
            NOW - 60,
        ),
    ] {
        try_submit(&fixture, record).await.unwrap();
    }
    assert_eq!(
        refusal(
            try_submit(
                &fixture,
                resolution(
                    "res-p-r-obs",
                    &platform,
                    "p-r-obs",
                    "o-p-r-obs",
                    ResolutionBearing::Corroborates,
                    NOW - 40,
                ),
            )
            .await
        ),
        "evidence-transition-forbidden"
    );
    register_grant(&mut fixture, GRANT_PERIOD).await;
    let before = read(&fixture, community(&fixture)).await.unwrap();
    assert!(before.expected.is_some(), "{before:?}");
    let explanation = before.explanation.as_ref().unwrap();
    let referee = explanation
        .referees
        .iter()
        .find(|referee| referee.member == fixture.members.referee)
        .unwrap();
    assert_eq!(
        referee.evidence[0].class,
        ratahq_engine::trust::signal::EvidenceClass::OutcomeVerified,
        "the platform's resolution verified the referee's observation"
    );

    // A new instance rebuilds the tenant's ledger from the store, platform entries included.
    let fixture = restart(fixture, Vec::new()).await;
    let after = read(&fixture, community(&fixture)).await.unwrap();
    assert_eq!(after, before);
    let again = try_submit(
        &fixture,
        resolution(
            "res-r-t-obs",
            &platform,
            "r-t-obs",
            "o-r-t-obs",
            ResolutionBearing::Corroborates,
            NOW - 40,
        ),
    )
    .await
    .unwrap();
    assert_eq!(again.outcome, DeliveryOutcome::DuplicateDelivery);
}

/// A viewer the roster does not name is a provisional member: its personal view is published,
/// under the provisional budget. Before, it was answered `viewer-control-unknown`.
#[tokio::test]
async fn a_viewer_without_a_roster_entry_gets_a_published_personal_view() {
    let fixture = unconfigured().await;
    let established = read(&fixture, personal_from_anchor(&fixture))
        .await
        .unwrap();
    assert!(established.abstentions.is_empty(), "{established:?}");
    let members = &fixture.members;
    publish_roster(
        &fixture.store,
        2,
        &[
            &members.referee,
            &members.target,
            &members.other,
            &members.silent,
        ],
    )
    .await;
    let provisional = read(&fixture, personal_from_anchor(&fixture))
        .await
        .unwrap();
    assert!(provisional.abstentions.is_empty(), "{provisional:?}");
    assert!(provisional.expected.is_some() && provisional.band.is_some());
    assert_default_lineage(&provisional);
    assert_ne!(
        provisional.favourable, established.favourable,
        "the viewer's row now spends the provisional budget (1/4), not the independent one"
    );
}

/// An explicit custody entry wins over the evidence master: a ledger and a roster written
/// under the explicit keys still open once a master is added, which they could not if the
/// tenant's keys were derived from it.
#[tokio::test]
async fn an_explicit_custody_entry_wins_over_the_evidence_master() {
    let fixture = served().await;
    let before = read(&fixture, community(&fixture)).await.unwrap();
    let release = release(&fixture, WINDOW);
    let mut with_master = explicit_custody();
    with_master.master_secret = Some(core::array::from_fn(|index| {
        (index as u8).wrapping_mul(7).wrapping_add(5)
    }));
    let fixture = restart_with(fixture, with_master, vec![release]).await;
    let after = read(&fixture, community(&fixture)).await.unwrap();
    assert_eq!(after, before);
    assert_worked_vector(&after, &fixture);
}
