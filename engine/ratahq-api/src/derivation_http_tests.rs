#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use axum::{Router, http::StatusCode};
use ed25519_dalek::{Signer, SigningKey};
use ratahq_engine::Rational;
use ratahq_service::{
    ASSESSMENT_SCHEMA, AssessmentContent, AssessmentDirection, AssessmentId, AssessmentMeaning,
    AssessmentWire, CANONICAL_CONTINUITY_ROSTER_SCHEMA, CanonicalContinuityRosterContent,
    CanonicalContinuityRosterWire, ContextDescriptorWire, ContextId, ContinuityDisposition,
    ContinuityEntry, ControlGroupId, DerivationCaps, DurableEvidenceLedger,
    EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA, EvidenceClock, EvidenceContextRef, EvidenceEnvelope,
    EvidenceKeyRegistry, EvidenceLifecycleTransitionContent, EvidenceLifecycleTransitionWire,
    EvidenceProvenance, EvidenceRecordRef, EvidenceRetentionPolicy, EvidenceSubmission,
    GovernedMapping, IdempotencyKey, IdentityMembershipProvisioning, MAPPING_SET_SCHEMA, MappingId,
    MappingSetId, MappingSetWire, MappingUse, MembershipHandle, ModerationWorkflow, NoticeVersion,
    OUTCOME_SCHEMA, ObservationOpportunityId, OutcomeContent, OutcomeId, OutcomeWire,
    PassportDerivationParameterSet, PassportDerivationParameterSetContent, PersistedService,
    PortabilityDefault, ProjectionPresentation, ProtectedContentReference, ProvenanceChannel,
    RESOLUTION_SCHEMA, ROOM_CONTEXT_DECLARATION_SCHEMA, ROOM_INFLUENCE_GROUPING_SCHEMA,
    RecordAuthorityDeclaration, RegisteredEventType, RegisteredPurposeId, ReliabilityKey,
    ResolutionBearing, ResolutionContent, ResolutionId, ResolutionWire, RoomContextDeclarationWire,
    RoomDeclarationId, RoomDiscoverability, RoomId, RoomInfluenceGrouping,
    RoomInfluenceGroupingContent, RoomInfluenceGroupingEntry, RoomModerationPolicy,
    RoomModerationPolicyContent, StewardId, SuccessorRef, TransitionId, TransitionKind,
    TransitionSubmission, TrialEligibilityDeclaration, TrialEligibilityDeclarationContent,
    TrustedEvidenceSigner, UpstreamFactId, VisibilityDefault, VocabularyConcept,
    VocabularyConceptId, VocabularyPackId, VocabularyPackKind, VocabularyPackWire,
    VocabularyRelationKind, publish_continuity_roster,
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
        initialized_service_with_config_at, request, send, until, waiting_reads_leave_room,
        with_one_blocking_thread,
    },
};

const NOW: u64 = 1_700_000_000;
const CONSUMER_APPLICATION: &str = "application-http-consumer";
const CONSUMER_CLIENT: &str = "client-http-consumer";
const GOVERNOR_SEED: [u8; 32] = [77u8; 32];
const RELIABILITY_PATH: &str = "/api/v1/passport/reliability-derivation";
const ROOM_PATH: &str = "/api/v1/passport/room-moderation-projection";
const SUBJECT_SEED: [u8; 32] = [0xC1; 32];
const OUTCOME_SEED: [u8; 32] = [0xC2; 32];
const RESOLVER_SEED: [u8; 32] = [0xC3; 32];
/// Three independent evidence actors and a distinct assessed person.
const TRIAL_ACTORS: [(&str, [u8; 32], &str); 4] = [
    ("subject-http-1", SUBJECT_SEED, "control-1"),
    ("outcome-http-1", OUTCOME_SEED, "control-2"),
    ("resolver-http-1", RESOLVER_SEED, "control-3"),
    ("target-http-1", [0xC4; 32], "control-4"),
];

fn digest<T: Serialize>(value: &T) -> String {
    format!(
        "sha256:{:x}",
        Sha256::digest(serde_json::to_vec(value).unwrap())
    )
}

fn digest_bytes(value: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(value))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn attestation_secret() -> [u8; 32] {
    // Varied bytes: EvidenceKeyRegistry refuses a constant secret as weak.
    core::array::from_fn(|index| (index as u8).wrapping_mul(31).wrapping_add(17))
}

fn governor() -> SigningKey {
    SigningKey::from_bytes(&GOVERNOR_SEED)
}

fn handle(text: &str) -> MembershipHandle {
    MembershipHandle::new(text).unwrap()
}

fn consumer_tenant() -> TenantId {
    TenantId::new(TENANT).unwrap()
}

fn consumer_app() -> ApplicationId {
    ApplicationId::new(CONSUMER_APPLICATION).unwrap()
}

fn seed_keys() -> EvidenceKeyRegistry {
    let mut keys = EvidenceKeyRegistry::new();
    keys.establish_attestation_secret(attestation_secret())
        .unwrap();
    keys.establish_continuity_governor(consumer_tenant(), governor().verifying_key().to_bytes())
        .unwrap();
    keys
}

fn roster(members: &[(&str, &str)]) -> (CanonicalContinuityRosterWire, String) {
    let content = CanonicalContinuityRosterContent {
        tenant_id: consumer_tenant(),
        roster_version: 1,
        entries: members
            .iter()
            .map(|(member, control)| ContinuityEntry {
                membership_handle: handle(member),
                control_group_id: ControlGroupId::new(*control).unwrap(),
                disposition: ContinuityDisposition::Established,
            })
            .collect(),
    };
    let bytes = serde_json::to_vec(&content).unwrap();
    let signature = governor().sign(&bytes).to_bytes();
    (
        CanonicalContinuityRosterWire {
            schema_version: CANONICAL_CONTINUITY_ROSTER_SCHEMA.into(),
            content_digest: digest(&content),
            content,
            signature_sha256: digest_bytes(&signature),
        },
        hex(&signature),
    )
}

/// The test-side ledger registry: custody secrets plus the evidence signers the served catalog
/// advertises. Ledger admission verifies signatures against exactly these identities.
fn record_keys(handle_of: impl Fn(&str) -> String) -> EvidenceKeyRegistry {
    let mut keys = seed_keys();
    for (handle_text, seed) in signer_actors() {
        keys.establish_signer(
            consumer_tenant(),
            handle(&handle_of(&handle_text)),
            SigningKey::from_bytes(&seed).verifying_key().to_bytes(),
        )
        .unwrap();
    }
    keys
}

/// `(derived handle text, signing seed)` for the provisioned actors that author evidence.
/// The assessed person (`TRIAL_ACTORS[3]`) authors nothing, so it holds no signer identity.
fn signer_actors() -> [(String, [u8; 32]); 3] {
    std::array::from_fn(|index| {
        let (subject, seed, _) = TRIAL_ACTORS[index];
        (subject.to_owned(), seed)
    })
}

fn trusted_signers(handle_of: impl Fn(&str) -> String) -> Vec<TrustedEvidenceSigner> {
    signer_actors()
        .into_iter()
        .map(|(subject, seed)| TrustedEvidenceSigner {
            tenant_id: consumer_tenant(),
            actor_handle: handle(&handle_of(subject.as_str())),
            verifying_key_hex: hex(&SigningKey::from_bytes(&seed).verifying_key().to_bytes()),
        })
        .collect()
}

/// One governed evidence envelope for the trial actors, sharing the declaration's sole context.
fn evidence_envelope(actor: &str, delivery: &str, occurred_at: u64) -> EvidenceEnvelope {
    EvidenceEnvelope {
        tenant_id: consumer_tenant(),
        application_id: consumer_app(),
        actor_handle: handle(actor),
        idempotency_key: IdempotencyKey::new(delivery).unwrap(),
        key_epoch: 1,
        contexts: BTreeSet::from([EvidenceContextRef {
            context_id: ContextId::new("context-1").unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            vocabulary_pack_version: 1,
        }]),
        visibility: VisibilityDefault::PurposeBoundRecipient,
        portability: PortabilityDefault::PortablePassportEvidence,
        occurred_at,
        expires_at: NOW + 86_400,
    }
}

fn record_submission<W>(
    wire: W,
    signature_hex: String,
    protected_references: Vec<ProtectedContentReference>,
) -> EvidenceSubmission<W> {
    EvidenceSubmission {
        wire,
        signature_hex,
        provenance: EvidenceProvenance {
            channel: ProvenanceChannel::DirectObservation,
            source_application_id: consumer_app(),
            observation_opportunity_id: ObservationOpportunityId::new("opportunity-1").unwrap(),
        },
        authority: RecordAuthorityDeclaration {
            purposes: BTreeSet::from([RegisteredPurposeId::new("moderation").unwrap()]),
            conflicts: BTreeSet::new(),
            independence_dependencies: BTreeSet::new(),
        },
        protected_references,
        retention: EvidenceRetentionPolicy::RetainedUntilExpiry,
    }
}

fn pack_wire() -> VocabularyPackWire {
    VocabularyPackWire {
        schema_version: "ratahq-vocabulary-pack/1".into(),
        pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
        version: 1,
        kind: VocabularyPackKind::ConsumerLocal,
        upstream_version: None,
        source_sha256: format!("sha256:{}", "c".repeat(64)),
        steward_id: StewardId::new("steward-1").unwrap(),
        concepts: BTreeMap::from([(
            VocabularyConceptId::new("concept-1").unwrap(),
            VocabularyConcept {
                concept_id: VocabularyConceptId::new("concept-1").unwrap(),
                preferred_label: "Context".into(),
                source_uri: None,
            },
        )]),
        relations: BTreeSet::new(),
        effective_at: NOW.saturating_sub(1_000),
        expires_at: NOW + 3_600,
    }
}

fn mapping_set_wire() -> MappingSetWire {
    MappingSetWire {
        schema_version: MAPPING_SET_SCHEMA.into(),
        mapping_set_id: MappingSetId::new("mapping-1").unwrap(),
        version: 1,
        source_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
        source_pack_version: 1,
        target_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
        target_pack_version: 1,
        mappings: BTreeMap::from([(
            MappingId::new("mapping-entry-1").unwrap(),
            GovernedMapping {
                mapping_id: MappingId::new("mapping-entry-1").unwrap(),
                source_concept_id: VocabularyConceptId::new("concept-1").unwrap(),
                target_concept_id: VocabularyConceptId::new("concept-1").unwrap(),
                relation: VocabularyRelationKind::ExactEquivalent,
                allowed_uses: BTreeSet::from([
                    MappingUse::Discovery,
                    MappingUse::ContextDeclaration,
                ]),
                allowed_purposes: BTreeSet::from([RegisteredPurposeId::new("moderation").unwrap()]),
                evidence_sha256: format!("sha256:{}", "e".repeat(64)),
                proposer_id: StewardId::new("steward-1").unwrap(),
                approver_id: StewardId::new("steward-2").unwrap(),
                effective_at: NOW.saturating_sub(1_000),
                expires_at: NOW + 3_600,
            },
        )]),
        effective_at: NOW.saturating_sub(1_000),
        expires_at: NOW + 3_600,
    }
}

fn parameters() -> PassportDerivationParameterSet {
    PassportDerivationParameterSet::build(PassportDerivationParameterSetContent {
        parameter_set_id: "consumer-http-derivation".into(),
        version: 1,
        prior_family: "contextual-beta".into(),
        prior_strength: Rational::new(2, 1),
        baseline_mode: ratahq_service::BaselineMode::LocalNeutral,
        context_baseline: Rational::new(1, 2),
        lower_tail_probability: Rational::new(1, 20),
        central_interval_tail_probability: Rational::new(1, 40),
        wilson_z_squared: Rational::new(2_401, 625),
        minimum_eligible_trials: 1,
        minimum_effective_clusters: 1,
        minimum_favorable_support: Rational::zero(),
        minimum_adverse_support: Rational::zero(),
        maximum_interval_width: Rational::one(),
        minimum_mature_resolution_rate: Rational::zero(),
        caps: DerivationCaps {
            individual: Rational::one(),
            dependency: Rational::one(),
            reciprocal_group: Rational::one(),
            principal: Rational::one(),
            control_group: Rational::one(),
        },
        reliability_bonus_ceiling: Rational::one(),
        stewardship_bonus_ceiling: Rational::zero(),
        maximum_mapping_hops: 1,
        quantile_decimal_places: 6,
        quantile_max_iterations: 128,
    })
    .unwrap()
}

fn room_declaration_wire() -> RoomContextDeclarationWire {
    RoomContextDeclarationWire {
        schema_version: ROOM_CONTEXT_DECLARATION_SCHEMA.into(),
        declaration_id: RoomDeclarationId::new("declaration-http-1").unwrap(),
        application_id: consumer_app(),
        room_id: RoomId::new("room-http-1").unwrap(),
        notice_version: NoticeVersion::new("notice-1").unwrap(),
        discoverability: RoomDiscoverability::Listed,
        primary_context: ContextDescriptorWire {
            schema_version: "ratahq-context-descriptor/1".into(),
            context_id: ContextId::new("context-1").unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            vocabulary_pack_version: 1,
            concept_id: VocabularyConceptId::new("concept-1").unwrap(),
            purposes: BTreeSet::from([RegisteredPurposeId::new("moderation").unwrap()]),
            mapping_path: vec![],
            mapped_target: None,
        },
        secondary_contexts: vec![],
        supported_event_types: BTreeSet::from([RegisteredEventType::new("typed-vote").unwrap()]),
        visibility_default: VisibilityDefault::ApplicationLocal,
        portability_default: PortabilityDefault::ApplicationLocal,
        effective_at: NOW.saturating_sub(1_000),
        expires_at: NOW + 3_600,
    }
}

fn room_policy() -> RoomModerationPolicy {
    RoomModerationPolicy::build(RoomModerationPolicyContent {
        policy_id: "policy-http-1".into(),
        version: 1,
        application_id: consumer_app(),
        room_id: RoomId::new("room-http-1").unwrap(),
        supported_event_types: BTreeSet::from([RegisteredEventType::new("typed-vote").unwrap()]),
        ordering_threshold: Rational::zero(),
        collapse_threshold: Rational::one(),
        review_queue_threshold: Rational::new(1, 2),
        presentation: ProjectionPresentation::Standard,
        workflow: ModerationWorkflow::CollapseAndReview,
        newcomer_baseline: Rational::one(),
        maximum_total_multiplier: Rational::new(2, 1),
        effective_at_unix_seconds: NOW.saturating_sub(1_000),
        expires_at_unix_seconds: NOW + 3_600,
    })
    .unwrap()
}

fn catalog(
    trusted_signers: Vec<TrustedEvidenceSigner>,
    parameters: PassportDerivationParameterSet,
) -> ratahq_service::ContextualEvidenceCatalog {
    ratahq_service::ContextualEvidenceCatalog {
        trusted_signers,
        parameter_sets: vec![ratahq_service::ScopedParameterSet {
            application_id: consumer_app(),
            parameters,
        }],
        rooms: vec![ratahq_service::RoomServingConfig {
            declaration: room_declaration_wire(),
            policy: room_policy(),
        }],
        vocabulary_packs: vec![pack_wire()],
        mapping_sets: vec![mapping_set_wire()],
        trust_releases: Vec::new(),
        trust_area_cache_entries: None,
    }
}

fn service_config_with_parameters(
    trusted_signers: Vec<TrustedEvidenceSigner>,
    parameters: PassportDerivationParameterSet,
) -> ratahq_service::ServiceConfig {
    let mut config = service_config(trusted_signers);
    config.contextual_evidence.parameter_sets = vec![ratahq_service::ScopedParameterSet {
        application_id: consumer_app(),
        parameters,
    }];
    config
}
fn service_config(trusted_signers: Vec<TrustedEvidenceSigner>) -> ratahq_service::ServiceConfig {
    let mut config = config(NOW);
    config.custody.evidence = ratahq_service::EvidenceCustodyMaterial {
        attestation_secret: Some(attestation_secret()),
        governor_signing_seeds: vec![ratahq_service::GovernorSeedMaterial {
            tenant_id: consumer_tenant(),
            seed: GOVERNOR_SEED,
        }],
        master_secret: None,
    };
    config.contextual_evidence = catalog(trusted_signers, parameters());
    config
}

/// Admit one fully bound, independently resolved trial into the served store's evidence
/// partition and return the declaration whose digests bind it. Each record is ingested at
/// its occurrence time, so the assessment commitment precedes the outcome.
async fn admit_resolved_trial(
    store: &InMemoryStore,
    member: &str,
    outcome_actor: &str,
    resolver_actor: &str,
    handle_of: impl Fn(&str) -> String,
) -> TrialEligibilityDeclaration {
    let dependency = UpstreamFactId::new("upstream-1").unwrap();
    let assessment_content = AssessmentContent {
        assessment_id: AssessmentId::new("assessment-1").unwrap(),
        envelope: evidence_envelope(member, "assessment-delivery", NOW - 300),
        subject_handle: handle(&handle_of("target-http-1")),
        meaning: AssessmentMeaning::Observation,
        direction: AssessmentDirection::Favorable,
        upstream_fact: dependency.clone(),
    };
    let assessment_bytes = serde_json::to_vec(&assessment_content).unwrap();
    let assessment_sig = SigningKey::from_bytes(&SUBJECT_SEED)
        .sign(&assessment_bytes)
        .to_bytes();
    let assessment_wire = AssessmentWire {
        schema_version: ASSESSMENT_SCHEMA.into(),
        content: assessment_content,
        signature_sha256: digest_bytes(&assessment_sig),
        content_digest: digest_bytes(&assessment_bytes),
    };

    let outcome_content = OutcomeContent {
        outcome_id: OutcomeId::new("outcome-1").unwrap(),
        envelope: evidence_envelope(outcome_actor, "outcome-delivery", NOW - 200),
        subject_handle: handle(&handle_of("target-http-1")),
        outcome_type: ratahq_service::OutcomeTypeId::new("outcome-type-1").unwrap(),
        upstream_fact: dependency.clone(),
        assessed_record: Some(AssessmentId::new("assessment-1").unwrap()),
    };
    let outcome_bytes = serde_json::to_vec(&outcome_content).unwrap();
    let outcome_sig = SigningKey::from_bytes(&OUTCOME_SEED)
        .sign(&outcome_bytes)
        .to_bytes();
    let outcome_wire = OutcomeWire {
        schema_version: OUTCOME_SCHEMA.into(),
        content: outcome_content,
        signature_sha256: digest_bytes(&outcome_sig),
        content_digest: digest_bytes(&outcome_bytes),
    };

    let resolution_content = ResolutionContent {
        resolution_id: ResolutionId::new("resolution-1").unwrap(),
        envelope: evidence_envelope(resolver_actor, "resolution-delivery", NOW - 100),
        assessment_id: AssessmentId::new("assessment-1").unwrap(),
        outcome_id: OutcomeId::new("outcome-1").unwrap(),
        bearing: ResolutionBearing::Corroborates,
        finding_justification: "independent terminal resolution".to_owned(),
    };
    let resolution_bytes = serde_json::to_vec(&resolution_content).unwrap();
    let resolution_sig = SigningKey::from_bytes(&RESOLVER_SEED)
        .sign(&resolution_bytes)
        .to_bytes();
    let resolution_wire = ResolutionWire {
        schema_version: RESOLUTION_SCHEMA.into(),
        content: resolution_content,
        signature_sha256: digest_bytes(&resolution_sig),
        content_digest: digest_bytes(&resolution_bytes),
    };

    let mut bound = declaration(member).content;
    bound.assessment_digest = assessment_wire.content_digest.clone();
    bound.outcome_digest = outcome_wire.content_digest.clone();
    bound.resolution_digest = resolution_wire.content_digest.clone();
    let bound_declaration = TrialEligibilityDeclaration::build(bound).unwrap();

    let clock = Arc::new(AtomicU64::new(NOW - 300));
    let ledger_clock = Arc::clone(&clock);
    let mut ledger = DurableEvidenceLedger::open(
        store.clone(),
        record_keys(handle_of),
        consumer_tenant(),
        Arc::new(move || ledger_clock.load(std::sync::atomic::Ordering::SeqCst)) as EvidenceClock,
    )
    .await
    .unwrap();
    ledger
        .admit(record_submission(
            assessment_wire,
            hex(&assessment_sig),
            vec![ProtectedContentReference {
                content_sha256: bound_declaration.content_digest.clone(),
                custodian_application_id: consumer_app(),
            }],
        ))
        .await
        .unwrap();
    clock.store(NOW - 200, std::sync::atomic::Ordering::SeqCst);
    ledger
        .admit(record_submission(outcome_wire, hex(&outcome_sig), vec![]))
        .await
        .unwrap();
    clock.store(NOW - 100, std::sync::atomic::Ordering::SeqCst);
    ledger
        .admit(record_submission(
            resolution_wire,
            hex(&resolution_sig),
            vec![],
        ))
        .await
        .unwrap();
    bound_declaration
}

fn grouping(content: RoomInfluenceGroupingContent) -> RoomInfluenceGrouping {
    let bytes = serde_json::to_vec(&content).unwrap();
    let signature = governor().sign(&bytes).to_bytes();
    RoomInfluenceGrouping {
        schema_version: ROOM_INFLUENCE_GROUPING_SCHEMA.into(),
        content_digest: digest(&content),
        content,
        signature_sha256: digest_bytes(&signature),
        signature_hex: hex(&signature),
    }
}

fn grouping_content(entries: Vec<RoomInfluenceGroupingEntry>) -> RoomInfluenceGroupingContent {
    RoomInfluenceGroupingContent {
        tenant_id: consumer_tenant(),
        application_id: consumer_app(),
        room_id: RoomId::new("room-http-1").unwrap(),
        projection_epoch: 2,
        frozen_at_unix_seconds: NOW,
        entries,
    }
}

fn grouping_entry(member: &str) -> RoomInfluenceGroupingEntry {
    RoomInfluenceGroupingEntry {
        membership_handle: handle(member),
        principal_group_id: "principal-1".to_owned(),
        reciprocal_group_id: "reciprocal-1".to_owned(),
    }
}

fn reliability_key(source: &str) -> ReliabilityKey {
    ReliabilityKey {
        source_continuity: handle(source),
        assessment_meaning: AssessmentMeaning::Observation,
        direction: AssessmentDirection::Favorable,
        context_id: ContextId::new("context-1").unwrap(),
        vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
        vocabulary_pack_version: 1,
        mapping_set_id: MappingSetId::new("mapping-1").unwrap(),
        mapping_set_version: 1,
        outcome_type: ratahq_service::OutcomeTypeId::new("outcome-type-1").unwrap(),
        protocol_id: "protocol-1".to_owned(),
        calculation_epoch: 1,
    }
}

fn declaration(source: &str) -> TrialEligibilityDeclaration {
    TrialEligibilityDeclaration::build(TrialEligibilityDeclarationContent {
        protocol_id: "protocol-1".to_owned(),
        declared_at_unix_seconds: NOW.saturating_sub(500),
        source_continuity: handle(source),
        assessment_meaning: AssessmentMeaning::Observation,
        direction: AssessmentDirection::Favorable,
        context: EvidenceContextRef {
            context_id: ContextId::new("context-1").unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            vocabulary_pack_version: 1,
        },
        mapping_set_id: MappingSetId::new("mapping-1").unwrap(),
        mapping_set_version: 1,
        outcome_type: ratahq_service::OutcomeTypeId::new("outcome-type-1").unwrap(),
        assessment_id: ratahq_service::AssessmentId::new("assessment-1").unwrap(),
        assessment_digest: format!("sha256:{}", "a".repeat(64)),
        outcome_id: ratahq_service::OutcomeId::new("outcome-1").unwrap(),
        outcome_digest: String::new(),
        resolution_id: ratahq_service::ResolutionId::new("resolution-1").unwrap(),
        resolution_digest: String::new(),
        canonical_dependency: UpstreamFactId::new("upstream-1").unwrap(),
        predeclared_binary_interpretation: true,
        maturity_horizon_seconds: 60,
        mature_unresolved_trials_count_toward_coverage: true,
        adequate_authority: true,
        treatment_recorded: true,
        confounding_bounded: true,
        censoring_bounded: true,
        positivity_adequate: true,
        selective_resolution_bounded: true,
        contest_stable: true,
        context_protocol_authority_stable: true,
        passport_output_independent: true,
        current_event_independent: true,
        sensitivity_stable: true,
    })
    .unwrap()
}

struct Fixture {
    app: Router,
    state: ConsumerAppState<InMemoryStore>,
    clock: Arc<AtomicU64>,
    manager: String,
    store: InMemoryStore,
    token: String,
    /// Identity-derived handle for the provisioned member; the request and roster both carry it.
    member_handle: String,
    /// The ledger registry that verifies the seeded evidence.
    keys: EvidenceKeyRegistry,
    /// The evidence-bound declaration for the seeded trial, when evidence custody is served.
    bound_declaration: Option<TrialEligibilityDeclaration>,
}

/// Build the fully served fixture: three provisioned memberships (subject plus the outcome and
/// resolver actors), one corroborated trial admitted through `DurableEvidenceLedger`, a
/// governor-signed roster covering all three actors, and a served catalog whose trusted
/// signers are exactly the actors' keys. The service is restarted over the seeded store under
/// the complete config, so the read path is the same as a cold start.
async fn fixture() -> Fixture {
    fixture_with_parameters(parameters()).await
}

async fn fixture_with_parameters(governed_parameters: PassportDerivationParameterSet) -> Fixture {
    let store = InMemoryStore::new();
    // Provision under a base config first: catalog signer entries name the derived handles,
    // which do not exist until the memberships do.
    let mut provisioning =
        initialized_service_with_config_at(NOW, store.clone(), service_config(vec![])).await;
    let mut handles = BTreeMap::new();
    for (subject, _, _) in TRIAL_ACTORS {
        let receipt = provisioning
            .commit(|service| {
                service.provision_identity_membership(IdentityMembershipProvisioning {
                    application: CONSUMER_APPLICATION.to_owned(),
                    tenant: TENANT.to_owned(),
                    subject: subject.to_owned(),
                    participation_epoch: "epoch-http-1".to_owned(),
                    account_user: format!("user-{subject}"),
                })
            })
            .await
            .unwrap();
        handles.insert(subject, receipt.handle);
    }
    drop(provisioning);
    let member_handle = handles["subject-http-1"].clone();
    let outcome_handle = handles["outcome-http-1"].clone();
    let resolver_handle = handles["resolver-http-1"].clone();

    let bound_declaration = Some(
        admit_resolved_trial(
            &store,
            &member_handle,
            &outcome_handle,
            &resolver_handle,
            |subject| handles[subject].clone(),
        )
        .await,
    );
    let (roster_wire, roster_signature) = roster(&[
        (member_handle.as_str(), "control-1"),
        (outcome_handle.as_str(), "control-2"),
        (resolver_handle.as_str(), "control-3"),
    ]);
    let keys = record_keys(|subject| handles[subject].clone());
    publish_continuity_roster(&store, &keys, roster_wire, &roster_signature)
        .await
        .unwrap();

    // Restart over the seeded store with the complete catalog — trusted signers name the
    // provisioned handles. A restore rebuilds the evidence catalog identically from config.
    let handle_of = |subject: &str| handles[subject].clone();
    let served = PersistedService::start(
        service_config_with_parameters(trusted_signers(handle_of), governed_parameters),
        store.clone(),
    )
    .await
    .unwrap();
    finish_fixture(served, bound_declaration, member_handle, store, keys).await
}

/// Build the bare fixture: one provisioned membership and a roster, no evidence custody or
/// catalog beyond what the caller's config carries. Used by the unconfigured-catalog refusals.
async fn fixture_with_config(service_config: ratahq_service::ServiceConfig) -> Fixture {
    let store = InMemoryStore::new();
    let mut provisioning =
        initialized_service_with_config_at(NOW, store.clone(), service_config).await;
    let member_handle = provisioning
        .commit(|service| {
            service.provision_identity_membership(IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: TENANT.to_owned(),
                subject: "subject-http-1".to_owned(),
                participation_epoch: "epoch-http-1".to_owned(),
                account_user: "user-subject-http-1".to_owned(),
            })
        })
        .await
        .unwrap()
        .handle;
    let (roster_wire, roster_signature) = roster(&[(member_handle.as_str(), "control-1")]);
    publish_continuity_roster(&store, &seed_keys(), roster_wire, &roster_signature)
        .await
        .unwrap();
    finish_fixture(provisioning, None, member_handle, store, seed_keys()).await
}

/// Mount the served service, onboard the consumer application, and exchange a bearer token.
async fn finish_fixture(
    served: PersistedService<InMemoryStore>,
    bound_declaration: Option<TrialEligibilityDeclaration>,
    member_handle: String,
    store: InMemoryStore,
    keys: EvidenceKeyRegistry,
) -> Fixture {
    let clock = Arc::new(AtomicU64::new(NOW));
    let state =
        ConsumerAppState::for_test(served, PUBLIC_ISSUER, Arc::clone(&clock), SERVICE_LOCK_WAIT)
            .unwrap();
    let app = consumer_router(state.clone());
    let manager = exchange_token(&app, NOW).await;
    let (status, _, body) = send(
        &app,
        command_request(
            "/api/v1/management/applications",
            json!({"created_at_unix_seconds": NOW, "application_id": CONSUMER_APPLICATION}),
            &manager,
            "derivation-http-onboard",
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
                "client_assertion": assertion(CONSUMER_CLIENT, "consumer-http-key", 12, NOW, 120),
            })
            .to_string(),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    Fixture {
        app,
        state,
        clock,
        manager,
        store,
        token: body["access_token"].as_str().unwrap().to_owned(),
        member_handle,
        keys,
        bound_declaration,
    }
}

async fn post(app: &Router, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
    let (status, _, body) = send(app, request("POST", path, body.to_string(), Some(token))).await;
    (status, body)
}

fn derivation_body(member: &str, declaration: &TrialEligibilityDeclaration) -> Value {
    json!({
        "key": serde_json::to_value(reliability_key(member)).unwrap(),
        "declarations": [serde_json::to_value(declaration).unwrap()],
        "mapping_hops": 0,
    })
}

/// The seeded bound declaration for the fully served fixture; refused paths can tamper it
/// freely since the served store never trusts request-supplied digests.
fn bound(fixture: &Fixture) -> &TrialEligibilityDeclaration {
    fixture.bound_declaration.as_ref().unwrap()
}

fn room_body(grouping: &RoomInfluenceGrouping, input: Value) -> Value {
    json!({
        "room_id": "room-http-1",
        "grouping": serde_json::to_value(grouping).unwrap(),
        "input": input,
    })
}

fn room_input(member: &str, snapshots: Vec<Value>) -> Value {
    json!({
        "projection_epoch": 2,
        "weights_frozen_at_unix_seconds": NOW,
        "voting_opens_at_unix_seconds": NOW + 100,
        "participants": [member],
        "snapshots": snapshots,
    })
}

#[tokio::test]
async fn reliability_derivation_publishes_over_admitted_evidence() {
    let fixture = fixture().await;
    let (status, body) = post(
        &fixture.app,
        RELIABILITY_PATH,
        &fixture.token,
        derivation_body(&fixture.member_handle, bound(&fixture)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // One corroborated, independently resolved trial: the sealed content must carry the exact
    // observed counts, not an empty-store baseline.
    let content = &body["content"];
    assert_eq!(content["reliability"]["state"], "published", "{body}");
    assert_eq!(content["counts"]["raw_favorable"], 1, "{body}");
    assert_eq!(content["counts"]["raw_unfavorable"], 0, "{body}");
    assert_eq!(content["counts"]["effective_favorable"], "1", "{body}");
    assert_eq!(content["counts"]["effective_unfavorable"], "0", "{body}");
    assert_eq!(
        content["counts"]["effective_independent_clusters"], 1,
        "{body}"
    );
    assert_eq!(content["counts"]["distinct_control_groups"], 3, "{body}");
    assert_eq!(
        content["counts"]["maximum_control_group_share"], "1",
        "{body}"
    );
    assert_eq!(content["counts"]["mature_resolution_rate"], "1", "{body}");
    assert_eq!(content["counts"]["mature_unresolved_count"], 0, "{body}");
    // Beta(1,1) prior plus one favorable trial: posterior mean 2/3.
    assert_eq!(
        content["reliability"]["estimate"]["posterior_mean"], "2/3",
        "{body}"
    );
    assert_eq!(
        content["input_records"].as_array().unwrap().len(),
        3,
        "{body}"
    );
    assert!(
        body["content_digest"]
            .as_str()
            .unwrap()
            .starts_with("sha256:"),
        "{body}"
    );
    // The service-stamped cutoff, never a request field, is bound into the sealed content.
    assert_eq!(content["calculation_cutoff_unix_seconds"], NOW);
}

#[tokio::test]
async fn unexplained_ledger_commitment_is_refused() {
    let fixture = fixture().await;
    // A declaration registered after the outcome cannot have precommitted it. Rebuilding the
    // declaration recomputes its digest, so the ledger's protected reference no longer
    // matches — the durable commitment is unexplained and the derivation refuses outright.
    let mut content = bound(&fixture).content.clone();
    content.declared_at_unix_seconds = NOW - 50;
    let declaration = TrialEligibilityDeclaration::build(content).unwrap();
    let (status, body) = post(
        &fixture.app,
        RELIABILITY_PATH,
        &fixture.token,
        derivation_body(&fixture.member_handle, &declaration),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "derivation-refused", "{body}");
}

#[tokio::test]
async fn room_moderation_projection_accepts_governor_signed_grouping() {
    let fixture = fixture().await;
    let (status, snapshot) = post(
        &fixture.app,
        RELIABILITY_PATH,
        &fixture.token,
        derivation_body(&fixture.member_handle, bound(&fixture)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{snapshot}");
    let grouping = grouping(grouping_content(vec![grouping_entry(
        &fixture.member_handle,
    )]));
    let (status, body) = post(
        &fixture.app,
        ROOM_PATH,
        &fixture.token,
        room_body(
            &grouping,
            room_input(&fixture.member_handle, vec![snapshot]),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let influence = &body["content"]["participant_influence"][0];
    let bonus: Rational = serde_json::from_value(influence["reliability_bonus"].clone()).unwrap();
    assert!(bonus > Rational::zero(), "{body}");
    assert_eq!(influence["basis"], "prior-reliability", "{body}");
}

/// Store an earlier assessment by the trial's assessor, dispute it if asked, and correct it
/// with the trial's assessment.
async fn correct_an_earlier_assessment(fixture: &Fixture, disputes: bool) {
    let signing = SigningKey::from_bytes(&SUBJECT_SEED);
    let member = fixture.member_handle.as_str();
    let mut ledger = DurableEvidenceLedger::open(
        fixture.store.clone(),
        fixture.keys.clone(),
        consumer_tenant(),
        Arc::new(|| NOW) as EvidenceClock,
    )
    .await
    .unwrap();
    let content = AssessmentContent {
        assessment_id: AssessmentId::new("assessment-0").unwrap(),
        envelope: evidence_envelope(member, "earlier-delivery", NOW - 400),
        subject_handle: handle("target-http-1"),
        meaning: AssessmentMeaning::Observation,
        direction: AssessmentDirection::Favorable,
        upstream_fact: UpstreamFactId::new("upstream-1").unwrap(),
    };
    let signature = signing
        .sign(&serde_json::to_vec(&content).unwrap())
        .to_bytes();
    let earlier = AssessmentWire {
        schema_version: ASSESSMENT_SCHEMA.into(),
        content_digest: digest(&content),
        content,
        signature_sha256: digest_bytes(&signature),
    };
    let earlier_digest = earlier.content_digest.clone();
    ledger
        .admit(record_submission(earlier, hex(&signature), vec![]))
        .await
        .unwrap();
    let successor = SuccessorRef {
        record: EvidenceRecordRef::Assessment(AssessmentId::new("assessment-1").unwrap()),
        content_digest: bound(fixture).content.assessment_digest.clone(),
    };
    let mut steps = vec![(TransitionKind::Correction, Some(successor))];
    if disputes {
        steps.insert(0, (TransitionKind::Dispute, None));
    }
    for (step, (kind, successor)) in steps.into_iter().enumerate() {
        let content = EvidenceLifecycleTransitionContent {
            transition_id: TransitionId::new(format!("earlier-step-{step}")).unwrap(),
            actor_handle: handle(member),
            idempotency_key: IdempotencyKey::new(format!("earlier-step-{step}")).unwrap(),
            key_epoch: 1,
            target: EvidenceRecordRef::Assessment(AssessmentId::new("assessment-0").unwrap()),
            kind,
            predecessor_digest: earlier_digest.clone(),
            justification: None,
            successor,
            occurred_at: NOW - 50,
            expires_at: NOW + 86_400,
        };
        let signature = signing
            .sign(&serde_json::to_vec(&content).unwrap())
            .to_bytes();
        ledger
            .submit_transition(TransitionSubmission {
                wire: EvidenceLifecycleTransitionWire {
                    schema_version: EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA.into(),
                    content_digest: digest(&content),
                    content,
                    signature_sha256: digest_bytes(&signature),
                },
                signature_hex: hex(&signature),
                provenance: EvidenceProvenance {
                    channel: ProvenanceChannel::DirectObservation,
                    source_application_id: consumer_app(),
                    observation_opportunity_id: ObservationOpportunityId::new("opportunity-1")
                        .unwrap(),
                },
            })
            .await
            .unwrap();
    }
}

/// An assessment that replaces a disputed one carries no reliability, and so no room influence:
/// the derivation abstains and the projection falls back to the newcomer baseline. A snapshot
/// saved before the evidence changed is refused either way.
#[tokio::test]
async fn a_replacement_of_a_disputed_assessment_carries_no_reliability_or_room_influence() {
    for disputes in [false, true] {
        let fixture = fixture().await;
        let derivation = derivation_body(&fixture.member_handle, bound(&fixture));
        let grouping = grouping(grouping_content(vec![grouping_entry(
            &fixture.member_handle,
        )]));
        let derive = || {
            post(
                &fixture.app,
                RELIABILITY_PATH,
                &fixture.token,
                derivation.clone(),
            )
        };
        let project = |snapshot: Value| {
            let input = room_input(&fixture.member_handle, vec![snapshot]);
            let body = room_body(&grouping, input);
            post(&fixture.app, ROOM_PATH, &fixture.token, body)
        };
        let (status, saved) = derive().await;
        assert_eq!(status, StatusCode::OK, "{saved}");
        assert_eq!(saved["content"]["reliability"]["state"], "published");

        correct_an_earlier_assessment(&fixture, disputes).await;
        let (status, refused) = project(saved).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
        assert_eq!(refused["code"], "projection-refused");

        let (status, snapshot) = derive().await;
        assert_eq!(status, StatusCode::OK, "{snapshot}");
        let (state, basis) = if disputes {
            ("abstained", "newcomer-baseline")
        } else {
            ("published", "prior-reliability")
        };
        assert_eq!(snapshot["content"]["reliability"]["state"], state);
        let (status, projection) = project(snapshot).await;
        assert_eq!(status, StatusCode::OK, "{projection}");
        let influence = &projection["content"]["participant_influence"][0];
        assert_eq!(influence["basis"], basis, "{projection}");
    }
}

#[tokio::test]
async fn derivation_cache_refreshes_both_routes_after_roster_change() {
    let fixture = fixture().await;
    let derivation = derivation_body(&fixture.member_handle, bound(&fixture));
    let (status, snapshot) = post(
        &fixture.app,
        RELIABILITY_PATH,
        &fixture.token,
        derivation.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{snapshot}");
    assert_eq!(snapshot["content"]["reliability"]["state"], "published");
    assert_eq!(snapshot["content"]["counts"]["raw_favorable"], 1);
    let grouping = grouping(grouping_content(vec![grouping_entry(
        &fixture.member_handle,
    )]));
    let room = room_body(
        &grouping,
        room_input(&fixture.member_handle, vec![snapshot]),
    );
    let (status, projection) = post(&fixture.app, ROOM_PATH, &fixture.token, room.clone()).await;
    assert_eq!(status, StatusCode::OK, "{projection}");
    assert_eq!(
        projection["content"]["participant_influence"][0]["basis"],
        "prior-reliability"
    );
    let (status, snapshot) = post(
        &fixture.app,
        RELIABILITY_PATH,
        &fixture.token,
        derivation.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{snapshot}");
    assert_eq!(snapshot["content"]["counts"]["raw_favorable"], 1);
    let (status, projection) = post(&fixture.app, ROOM_PATH, &fixture.token, room.clone()).await;
    assert_eq!(status, StatusCode::OK, "{projection}");
    assert_eq!(
        projection["content"]["participant_influence"][0]["basis"],
        "prior-reliability"
    );

    let stored = fixture
        .store
        .get_continuity_roster(TENANT)
        .await
        .unwrap()
        .unwrap();
    let mut wire: CanonicalContinuityRosterWire =
        serde_json::from_slice(&stored.roster.roster_bytes).unwrap();
    wire.content.roster_version = 2;
    wire.content
        .entries
        .iter_mut()
        .find(|entry| entry.membership_handle.as_str() == fixture.member_handle)
        .unwrap()
        .disposition = ContinuityDisposition::Contested;
    wire.content_digest = digest(&wire.content);
    let signature = governor()
        .sign(&serde_json::to_vec(&wire.content).unwrap())
        .to_bytes();
    wire.signature_sha256 = digest_bytes(&signature);
    publish_continuity_roster(&fixture.store, &seed_keys(), wire, &hex(&signature))
        .await
        .unwrap();

    let (status, body) = post(&fixture.app, ROOM_PATH, &fixture.token, room).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "projection-refused");
    let (status, body) = post(&fixture.app, RELIABILITY_PATH, &fixture.token, derivation).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "derivation-refused");
}

#[tokio::test]
async fn forged_declaration_digest_is_refused() {
    let fixture = fixture().await;
    let mut body = derivation_body(&fixture.member_handle, bound(&fixture));
    body["declarations"][0]["content_digest"] = Value::String(format!("sha256:{}", "0".repeat(64)));
    let (status, body) = post(&fixture.app, RELIABILITY_PATH, &fixture.token, body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "derivation-refused", "{body}");
}

#[tokio::test]
async fn forged_governor_signature_on_grouping_is_refused() {
    let fixture = fixture().await;
    let mut grouping = grouping(grouping_content(vec![grouping_entry(
        &fixture.member_handle,
    )]));
    // A signature under a key the service never established must not pass.
    let forged = SigningKey::from_bytes(&[13u8; 32]);
    let bytes = serde_json::to_vec(&grouping.content).unwrap();
    let signature = forged.sign(&bytes).to_bytes();
    grouping.signature_sha256 = digest_bytes(&signature);
    grouping.signature_hex = hex(&signature);
    let (status, body) = post(
        &fixture.app,
        ROOM_PATH,
        &fixture.token,
        room_body(&grouping, room_input(&fixture.member_handle, vec![])),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "projection-refused", "{body}");
}

#[tokio::test]
async fn foreign_tenant_grouping_is_refused_at_the_boundary() {
    let fixture = fixture().await;
    let mut content = grouping_content(vec![grouping_entry(&fixture.member_handle)]);
    content.tenant_id = TenantId::new("tenant-http-foreign").unwrap();
    let grouping = grouping(content);
    let (status, body) = post(
        &fixture.app,
        ROOM_PATH,
        &fixture.token,
        room_body(&grouping, room_input(&fixture.member_handle, vec![])),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "request-refused", "{body}");
}

#[tokio::test]
async fn tampered_grouping_content_digest_is_refused() {
    let fixture = fixture().await;
    let mut grouping = grouping(grouping_content(vec![grouping_entry(
        &fixture.member_handle,
    )]));
    grouping.content_digest = format!("sha256:{}", "f".repeat(64));
    let (status, body) = post(
        &fixture.app,
        ROOM_PATH,
        &fixture.token,
        room_body(&grouping, room_input(&fixture.member_handle, vec![])),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "projection-refused", "{body}");
}

#[tokio::test]
async fn unprovisioned_membership_is_refused_before_catalog_work() {
    let fixture = fixture().await;
    // A roster-listed handle with no Active identity membership never passes prepare.
    let (status, body) = post(
        &fixture.app,
        RELIABILITY_PATH,
        &fixture.token,
        derivation_body("ffffffffffffffffffffffffffffffff", bound(&fixture)),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "membership-not-admitted", "{body}");
}

#[tokio::test]
async fn unconfigured_contextual_evidence_refuses_both_routes() {
    // Default test config carries no evidence custody and an empty catalog.
    let fixture = fixture_with_config(config(NOW)).await;
    let (status, body) = post(
        &fixture.app,
        RELIABILITY_PATH,
        &fixture.token,
        derivation_body(&fixture.member_handle, &declaration(&fixture.member_handle)),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "contextual-evidence-unconfigured", "{body}");
    let grouping = grouping(grouping_content(vec![grouping_entry(
        &fixture.member_handle,
    )]));
    let (status, body) = post(
        &fixture.app,
        ROOM_PATH,
        &fixture.token,
        room_body(&grouping, room_input(&fixture.member_handle, vec![])),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "contextual-evidence-unconfigured", "{body}");
}

#[tokio::test]
async fn forged_snapshot_parameter_set_is_refused() {
    let fixture = fixture().await;
    let (status, snapshot) = post(
        &fixture.app,
        RELIABILITY_PATH,
        &fixture.token,
        derivation_body(&fixture.member_handle, bound(&fixture)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{snapshot}");
    // A snapshot re-admitted under a forged governed set — a 1000x bonus ceiling — is refused
    // at the cheap admissibility gate even though every internal digest is self-consistent.
    let mut forged: ratahq_service::ReliabilitySnapshot = serde_json::from_value(snapshot).unwrap();
    let mut forged_content = forged.content.parameter_set.content.clone();
    forged_content.reliability_bonus_ceiling = Rational::new(1_000, 1);
    let forged_set = PassportDerivationParameterSet::build(forged_content).unwrap();
    forged.content.parameter_set_digest = forged_set.content_digest.clone();
    forged.content.parameter_set = forged_set;
    forged.content_digest = digest(&forged.content);
    let grouping = grouping(grouping_content(vec![grouping_entry(
        &fixture.member_handle,
    )]));
    let (status, body) = post(
        &fixture.app,
        ROOM_PATH,
        &fixture.token,
        room_body(
            &grouping,
            room_input(
                &fixture.member_handle,
                vec![serde_json::to_value(&forged).unwrap()],
            ),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "projection-refused", "{body}");
}

#[tokio::test]
async fn withheld_declaration_is_refused() {
    let fixture = fixture().await;
    // The served ledger carries the bound trial's commitment, but the caller supplies no
    // declarations at all: a bare commitment digest cannot recover the withheld declaration's
    // protocol, horizon, or bearing, and fabricating it is forbidden. The derivation refuses
    // rather than computing coverage from the caller-selected remainder.
    let mut body = derivation_body(&fixture.member_handle, bound(&fixture));
    body["declarations"] = json!([]);
    let (status, body) = post(&fixture.app, RELIABILITY_PATH, &fixture.token, body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "derivation-refused", "{body}");
}

#[tokio::test]
async fn admitted_but_uncomputable_parameter_set_abstains() {
    // prior_strength 5 with one corroborated trial gives posterior Beta(7/2, 5/2), which now
    // publishes certified quantile bounds via `ratahq_engine::beta::beta_quantile_bounds`.
    let mut content = parameters().content;
    content.prior_strength = Rational::new(5, 1);
    let fixture =
        fixture_with_parameters(PassportDerivationParameterSet::build(content).unwrap()).await;
    let (status, body) = post(
        &fixture.app,
        RELIABILITY_PATH,
        &fixture.token,
        derivation_body(&fixture.member_handle, bound(&fixture)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let content = &body["content"];
    assert_eq!(content["reliability"]["state"], "published", "{body}");
    let estimate = &content["reliability"]["estimate"];
    assert_eq!(estimate["posterior_mean"], "7/12", "{body}");
    let lower: Rational =
        serde_json::from_value(estimate["conservative_lower_quantile"].clone()).unwrap();
    let central_lower: Rational =
        serde_json::from_value(estimate["central_interval_lower"].clone()).unwrap();
    let central_upper: Rational =
        serde_json::from_value(estimate["central_interval_upper"].clone()).unwrap();
    let alpha = Rational::new(7, 2);
    let beta_shape = Rational::new(5, 2);
    let limits = ratahq_engine::beta::BetaLimits::default();
    let at_lower = ratahq_engine::beta::regularized_incomplete_beta_bounds(
        &alpha,
        &beta_shape,
        &lower,
        &limits,
    )
    .unwrap();
    assert!(at_lower.0 <= Rational::new(1, 20), "{body}");
    let at_central_lower = ratahq_engine::beta::regularized_incomplete_beta_bounds(
        &alpha,
        &beta_shape,
        &central_lower,
        &limits,
    )
    .unwrap();
    assert!(at_central_lower.0 <= Rational::new(1, 40), "{body}");
    let at_central_upper = ratahq_engine::beta::regularized_incomplete_beta_bounds(
        &alpha,
        &beta_shape,
        &central_upper,
        &limits,
    )
    .unwrap();
    assert!(at_central_upper.1 >= Rational::new(39, 40), "{body}");
}

/// Both derivations run on the blocking pool: while its only thread is busy, neither answers, and
/// the threads that serve every other request stay free.
#[test]
fn both_derivations_run_off_the_async_workers() {
    with_one_blocking_thread(async {
        let fixture = fixture().await;
        let derivation = derivation_body(&fixture.member_handle, bound(&fixture));
        // The first read opens and caches the tenant's evidence, on the blocking pool too.
        let (status, snapshot) = post(
            &fixture.app,
            RELIABILITY_PATH,
            &fixture.token,
            derivation.clone(),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{snapshot}");
        let grouping = grouping(grouping_content(vec![grouping_entry(
            &fixture.member_handle,
        )]));
        let room = room_body(
            &grouping,
            room_input(&fixture.member_handle, vec![snapshot]),
        );
        for (path, body) in [(RELIABILITY_PATH, derivation), (ROOM_PATH, room)] {
            let (release, held) = std::sync::mpsc::channel::<()>();
            let busy = tokio::task::spawn_blocking(move || held.recv());
            let mut answer = Box::pin(post(&fixture.app, path, &fixture.token, body));
            let early =
                tokio::time::timeout(std::time::Duration::from_millis(300), &mut answer).await;
            assert!(early.is_err(), "{path} derived on an async worker");
            let (status, _, body) = send(
                &fixture.app,
                request(
                    "GET",
                    "/api/v1/evidence/platform-handle",
                    axum::body::Body::empty(),
                    Some(&fixture.token),
                ),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "{path} held up others: {body}");
            release.send(()).unwrap();
            busy.await.unwrap().unwrap();
            let (status, body) = answer.await;
            assert_eq!(status, StatusCode::OK, "{body}");
        }
    });
}

/// Both derivation requests of the seeded member, with their answers.
async fn derivations(fixture: &Fixture) -> [(&'static str, Value, Value); 2] {
    let derivation = derivation_body(&fixture.member_handle, bound(fixture));
    let (status, snapshot) = post(
        &fixture.app,
        RELIABILITY_PATH,
        &fixture.token,
        derivation.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{snapshot}");
    let grouping = grouping(grouping_content(vec![grouping_entry(
        &fixture.member_handle,
    )]));
    let input = room_input(&fixture.member_handle, vec![snapshot.clone()]);
    let room = room_body(&grouping, input);
    let (status, projection) = post(&fixture.app, ROOM_PATH, &fixture.token, room.clone()).await;
    assert_eq!(status, StatusCode::OK, "{projection}");
    [
        (RELIABILITY_PATH, derivation, snapshot),
        (ROOM_PATH, room, projection),
    ]
}

#[tokio::test]
async fn waiting_derivations_leave_room_for_other_requests() {
    let fixture = fixture().await;
    for (path, body, expected) in derivations(&fixture).await {
        let answer = waiting_reads_leave_room(
            &fixture.app,
            &fixture.state,
            fixture.state.trust_read_permits(),
            || request("POST", path, body.to_string(), Some(&fixture.token)),
            request(
                "GET",
                "/api/v1/management/clients",
                axum::body::Body::empty(),
                Some(&fixture.manager),
            ),
        )
        .await;
        assert_eq!(answer, expected, "{path}");
    }
}

/// A token that ends while its derivation waits, by time or by revocation, gets no result:
/// it is refused although no thread is free to compute one.
#[test]
fn a_token_that_ends_while_its_derivation_waits_gets_no_result() {
    with_one_blocking_thread(async {
        for revoked in [false, true] {
            let fixture = fixture().await;
            let requests = derivations(&fixture).await;
            let turns = fixture.state.trust_read_permits();
            let all = u32::try_from(turns.available_permits()).unwrap();
            let held = turns.try_acquire_many_owned(all).unwrap();
            let waiting = requests.map(|(path, body, _)| {
                let (app, token) = (fixture.app.clone(), fixture.token.clone());
                tokio::spawn(async move { post(&app, path, &token, body).await })
            });
            until(|| fixture.state.waiting_reads() == 2).await;
            if revoked {
                let disable = command_request(
                    &format!("/api/v1/management/clients/{CONSUMER_CLIENT}/lifecycle"),
                    json!({
                        "created_at_unix_seconds": NOW,
                        "expected_client_epoch": 1,
                        "expected_key_epoch": 1,
                        "expected_grant_epoch": 1,
                        "action": {"action": "disable-authority"},
                    }),
                    &fixture.manager,
                    "DisableWaiting_00000001",
                );
                let (status, _, body) = send(&fixture.app, disable).await;
                assert_eq!(status, StatusCode::OK, "{body}");
            } else {
                fixture.clock.store(NOW + 601, Ordering::SeqCst);
            }
            let (release, busy) = std::sync::mpsc::channel::<()>();
            let busy = tokio::task::spawn_blocking(move || busy.recv());
            drop(held);
            for one in waiting {
                let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(5), one)
                    .await
                    .expect("an ended token was computed for")
                    .unwrap();
                let expected = if revoked {
                    (StatusCode::FORBIDDEN, "workload_authority_revoked")
                } else {
                    (StatusCode::UNAUTHORIZED, "invalid-token")
                };
                assert_eq!((status, body["code"].as_str().unwrap()), expected, "{body}");
            }
            release.send(()).unwrap();
            busy.await.unwrap().unwrap();
        }
    });
}
