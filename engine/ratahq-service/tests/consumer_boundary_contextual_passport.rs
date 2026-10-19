#![allow(clippy::unwrap_used)]

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use ed25519_dalek::{Signer, SigningKey};
use ratahq_engine::Rational;
use ratahq_service::{
    ASSESSMENT_SCHEMA, Assessment, AssessmentContent, AssessmentDirection, AssessmentId,
    AssessmentMeaning, AssessmentWire, BaselineMode, CANONICAL_CONTINUITY_ROSTER_SCHEMA,
    CanonicalContinuityRosterContent, CanonicalContinuityRosterWire, ContextDescriptorWire,
    ContextId, ContinuityDisposition, ContinuityEntry, ControlGroupId, DerivationCaps,
    DurableEvidenceLedger, EvidenceClock, EvidenceContextRef, EvidenceEnvelope,
    EvidenceKeyRegistry, EvidenceProvenance, EvidenceRetentionPolicy, EvidenceSubmission,
    IdempotencyKey, MAX_GROUP_IDENTIFIER_BYTES, MAX_ROOM_PARTICIPANTS, MappingLineage,
    MappingSetId, MembershipHandle, ModerationWorkflow, NoticeVersion, OUTCOME_SCHEMA,
    ObservationOpportunityId, Outcome, OutcomeContent, OutcomeId, OutcomeTypeId, OutcomeWire,
    PassportDerivationParameterSet, PassportDerivationParameterSetContent, PortabilityDefault,
    ProjectionPresentation, ProtectedContentReference, ProvenanceChannel, RESOLUTION_SCHEMA,
    ROOM_CONTEXT_DECLARATION_SCHEMA, ROOM_INFLUENCE_GROUPING_SCHEMA, RecordAuthorityDeclaration,
    RegisteredEventType, RegisteredPurposeId, ReliabilityDerivationError,
    ReliabilityDerivationInput, ReliabilityKey, ReliabilitySnapshot, Resolution, ResolutionBearing,
    ResolutionContent, ResolutionId, ResolutionWire, RoomContextDeclaration,
    RoomContextDeclarationWire, RoomDeclarationId, RoomDiscoverability, RoomId,
    RoomInfluenceGrouping, RoomInfluenceGroupingContent, RoomInfluenceGroupingEntry,
    RoomModerationPolicy, RoomModerationPolicyContent, RoomModerationProjection,
    RoomModerationProjectionError, RoomModerationProjectionInput, StewardId,
    TRIAL_ELIGIBILITY_DECLARATION_SCHEMA, TrialEligibilityDeclaration,
    TrialEligibilityDeclarationContent, UpstreamFactId, VisibilityDefault, VocabularyConcept,
    VocabularyConceptId, VocabularyPack, VocabularyPackId, VocabularyPackKind, VocabularyPackWire,
    derive_reliability_snapshot, project_room_moderation, publish_continuity_roster,
    verify_room_moderation_projection, verify_snapshot,
};
use ratahq_store::InMemoryStore;
use ratahq_tenancy::domain::{ApplicationId, TenantId};
use serde::Serialize;
use sha2::{Digest, Sha256};

const NOW: u64 = 1_000;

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
fn tenant() -> TenantId {
    TenantId::new("tenant-1").unwrap()
}
fn app() -> ApplicationId {
    ApplicationId::new("application-1").unwrap()
}
fn handle(s: &str) -> MembershipHandle {
    MembershipHandle::new(s).unwrap()
}
fn envelope(actor: &str, delivery: &str, occurred_at: u64) -> EvidenceEnvelope {
    EvidenceEnvelope {
        tenant_id: tenant(),
        application_id: app(),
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
        expires_at: 2_000,
    }
}
fn submission<W>(
    wire: W,
    signature_hex: String,
    protected_references: Vec<ProtectedContentReference>,
) -> EvidenceSubmission<W> {
    EvidenceSubmission {
        wire,
        signature_hex,
        provenance: EvidenceProvenance {
            channel: ProvenanceChannel::DirectObservation,
            source_application_id: app(),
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
fn parameters() -> PassportDerivationParameterSetContent {
    PassportDerivationParameterSetContent {
        parameter_set_id: "consumer-phase4".into(),
        version: 1,
        prior_family: "contextual-beta".into(),
        prior_strength: Rational::new(2, 1),
        baseline_mode: BaselineMode::LocalNeutral,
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
    }
}
fn governed() -> PassportDerivationParameterSet {
    PassportDerivationParameterSet::build(parameters()).unwrap()
}
fn derivation_input() -> ReliabilityDerivationInput {
    let mapping = MappingSetId::new("mapping-1").unwrap();
    ReliabilityDerivationInput {
        key: ReliabilityKey {
            source_continuity: handle("source-1"),
            assessment_meaning: AssessmentMeaning::Observation,
            direction: AssessmentDirection::Favorable,
            context_id: ContextId::new("context-1").unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            vocabulary_pack_version: 1,
            mapping_set_id: mapping.clone(),
            mapping_set_version: 1,
            outcome_type: OutcomeTypeId::new("binary-support").unwrap(),
            protocol_id: "protocol-1".into(),
            calculation_epoch: 1,
        },
        declarations: vec![],
        mapping_lineage: MappingLineage {
            mapping_set_id: mapping,
            mapping_set_version: 1,
            mapping_set_digest: format!("sha256:{}", "a".repeat(64)),
            mapping_hops: 1,
        },
        vocabulary_pack_digest: format!("sha256:{}", "b".repeat(64)),
        calculation_cutoff_unix_seconds: 500,
    }
}
fn roster(governor: &SigningKey) -> (CanonicalContinuityRosterWire, String) {
    let content = CanonicalContinuityRosterContent {
        tenant_id: tenant(),
        roster_version: 1,
        entries: vec![
            ContinuityEntry {
                membership_handle: handle("source-1"),
                control_group_id: ControlGroupId::new("control-1").unwrap(),
                disposition: ContinuityDisposition::Established,
            },
            ContinuityEntry {
                membership_handle: handle("source-2"),
                control_group_id: ControlGroupId::new("control-2").unwrap(),
                disposition: ContinuityDisposition::Established,
            },
            // Independence requires known control groups for the outcome observer and the
            // resolver; unknown continuity abstains with CommonControlUnavailable.
            ContinuityEntry {
                membership_handle: handle("observer-1"),
                control_group_id: ControlGroupId::new("control-3").unwrap(),
                disposition: ContinuityDisposition::Established,
            },
            ContinuityEntry {
                membership_handle: handle("resolver-1"),
                control_group_id: ControlGroupId::new("control-4").unwrap(),
                disposition: ContinuityDisposition::Established,
            },
        ],
    };
    let bytes = serde_json::to_vec(&content).unwrap();
    let signature = governor.sign(&bytes).to_bytes();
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
fn room() -> RoomContextDeclaration {
    let concept = VocabularyConceptId::new("concept-1").unwrap();
    let pack = VocabularyPack::admit(
        VocabularyPackWire {
            schema_version: "ratahq-vocabulary-pack/1".into(),
            pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            version: 1,
            kind: VocabularyPackKind::ConsumerLocal,
            upstream_version: None,
            source_sha256: format!("sha256:{}", "c".repeat(64)),
            steward_id: StewardId::new("steward-1").unwrap(),
            concepts: BTreeMap::from([(
                concept.clone(),
                VocabularyConcept {
                    concept_id: concept.clone(),
                    preferred_label: "Context".into(),
                    source_uri: None,
                },
            )]),
            relations: BTreeSet::new(),
            effective_at: 1,
            expires_at: 2_000,
        },
        NOW,
    )
    .unwrap();
    let key = (pack.wire().pack_id.clone(), 1);
    RoomContextDeclaration::admit(
        RoomContextDeclarationWire {
            schema_version: ROOM_CONTEXT_DECLARATION_SCHEMA.into(),
            declaration_id: RoomDeclarationId::new("declaration-1").unwrap(),
            application_id: app(),
            room_id: RoomId::new("room-1").unwrap(),
            notice_version: NoticeVersion::new("notice-1").unwrap(),
            discoverability: RoomDiscoverability::Listed,
            primary_context: ContextDescriptorWire {
                schema_version: "ratahq-context-descriptor/1".into(),
                context_id: ContextId::new("context-1").unwrap(),
                vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
                vocabulary_pack_version: 1,
                concept_id: concept,
                purposes: BTreeSet::from([RegisteredPurposeId::new("moderation").unwrap()]),
                mapping_path: vec![],
                mapped_target: None,
            },
            secondary_contexts: vec![],
            supported_event_types: BTreeSet::from(
                [RegisteredEventType::new("typed-vote").unwrap()],
            ),
            visibility_default: VisibilityDefault::ApplicationLocal,
            portability_default: PortabilityDefault::ApplicationLocal,
            effective_at: 1,
            expires_at: 2_000,
        },
        &BTreeMap::from([(key, pack)]),
        &BTreeMap::new(),
        NOW,
    )
    .unwrap()
}
fn policy() -> RoomModerationPolicy {
    RoomModerationPolicy::build(RoomModerationPolicyContent {
        policy_id: "policy-1".into(),
        version: 1,
        application_id: app(),
        room_id: RoomId::new("room-1").unwrap(),
        supported_event_types: BTreeSet::from([RegisteredEventType::new("typed-vote").unwrap()]),
        ordering_threshold: Rational::zero(),
        collapse_threshold: Rational::one(),
        review_queue_threshold: Rational::new(1, 2),
        presentation: ProjectionPresentation::Standard,
        workflow: ModerationWorkflow::CollapseAndReview,
        newcomer_baseline: Rational::one(),
        maximum_total_multiplier: Rational::new(2, 1),
        effective_at_unix_seconds: 1,
        expires_at_unix_seconds: 2_000,
    })
    .unwrap()
}
fn grouping(
    governor: &SigningKey,
    entries: Vec<RoomInfluenceGroupingEntry>,
) -> RoomInfluenceGrouping {
    let content = RoomInfluenceGroupingContent {
        tenant_id: tenant(),
        application_id: app(),
        room_id: RoomId::new("room-1").unwrap(),
        projection_epoch: 2,
        frozen_at_unix_seconds: 600,
        entries,
    };
    let bytes = serde_json::to_vec(&content).unwrap();
    let signature = governor.sign(&bytes).to_bytes();
    RoomInfluenceGrouping {
        schema_version: ROOM_INFLUENCE_GROUPING_SCHEMA.into(),
        content_digest: digest(&content),
        content,
        signature_sha256: digest_bytes(&signature),
        signature_hex: hex(&signature),
    }
}

fn resign_grouping(governor: &SigningKey, value: &mut RoomInfluenceGrouping) {
    value.content_digest = digest(&value.content);
    let signature = governor
        .sign(&serde_json::to_vec(&value.content).unwrap())
        .to_bytes();
    value.signature_sha256 = digest_bytes(&signature);
    value.signature_hex = hex(&signature);
}

#[test]
fn phase4_parameter_admission_exact_errors_and_boundaries() {
    let good = PassportDerivationParameterSet::build(parameters()).unwrap();
    let bytes = serde_json::to_vec(&good).unwrap();
    assert_eq!(
        bytes,
        serde_json::to_vec(
            &serde_json::from_slice::<PassportDerivationParameterSet>(&bytes).unwrap()
        )
        .unwrap()
    );
    let mut bad = good.clone();
    bad.schema_version = "bad".into();
    assert!(matches!(
        PassportDerivationParameterSet::admit(bad),
        Err(ReliabilityDerivationError::ParameterSchemaRefused)
    ));
    let mut bad = good;
    bad.content_digest = format!("sha256:{}", "0".repeat(64));
    assert!(matches!(
        PassportDerivationParameterSet::admit(bad),
        Err(ReliabilityDerivationError::ParameterDigestMismatch)
    ));
    for (prior, accepted) in [(0, false), (1, true), (10, true), (11, false)] {
        let mut value = parameters();
        value.prior_strength = Rational::new(prior, 1);
        let result = PassportDerivationParameterSet::build(value);
        if accepted {
            assert!(result.is_ok(), "prior strength {prior}");
        } else {
            assert!(matches!(
                result,
                Err(ReliabilityDerivationError::ParameterBound("prior_strength"))
            ));
        }
    }
    for (places, iterations, accepted) in [
        (4, 64, true),
        (9, 512, true),
        (10, 512, false),
        (9, 513, false),
    ] {
        let mut value = parameters();
        value.quantile_decimal_places = places;
        value.quantile_max_iterations = iterations;
        let result = PassportDerivationParameterSet::build(value);
        if accepted {
            assert!(result.is_ok());
        } else {
            assert!(matches!(
                result,
                Err(ReliabilityDerivationError::ParameterBound(
                    "bounded_precision"
                ))
            ));
        }
    }
}

#[tokio::test]
async fn phase4_public_input_collection_and_lineage_boundaries_are_exact() {
    let governor = SigningKey::from_bytes(&[9; 32]);
    let store = InMemoryStore::new();
    let mut keys = EvidenceKeyRegistry::new();
    keys.establish_attestation_secret([
        0x5a, 0x11, 0x7c, 0x03, 0x9e, 0x42, 0xd8, 0x67, 0x2b, 0xf0, 0x15, 0xa9, 0x3c, 0x88, 0x51,
        0xe6, 0x0d, 0x74, 0xbb, 0x29, 0x93, 0x4f, 0xc1, 0x6a, 0xd2, 0x38, 0x7e, 0x05, 0xac, 0x61,
        0x1f, 0xe9,
    ])
    .unwrap();
    keys.establish_continuity_governor(tenant(), governor.verifying_key().to_bytes())
        .unwrap();
    let (r, s) = roster(&governor);
    publish_continuity_roster(&store, &keys, r, &s)
        .await
        .unwrap();
    let ledger =
        DurableEvidenceLedger::open(store, keys, tenant(), Arc::new(|| NOW) as EvidenceClock)
            .await
            .unwrap();
    let manifest = ledger
        .seal_state_manifest(|b| hex(&governor.sign(b).to_bytes()))
        .await
        .unwrap();
    let params = || PassportDerivationParameterSet::build(parameters()).unwrap();

    let empty =
        derive_reliability_snapshot(&ledger, &manifest, &app(), params(), derivation_input())
            .await
            .unwrap();
    assert_eq!(empty.content.counts.raw_favorable, 0);

    let declaration = TrialEligibilityDeclaration::build(TrialEligibilityDeclarationContent {
        protocol_id: "protocol-1".into(),
        declared_at_unix_seconds: 1,
        source_continuity: handle("source-1"),
        assessment_meaning: AssessmentMeaning::Observation,
        direction: AssessmentDirection::Favorable,
        context: EvidenceContextRef {
            context_id: ContextId::new("context-1").unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            vocabulary_pack_version: 1,
        },
        mapping_set_id: MappingSetId::new("mapping-1").unwrap(),
        mapping_set_version: 1,
        outcome_type: OutcomeTypeId::new("binary-support").unwrap(),
        assessment_id: AssessmentId::new("missing-a").unwrap(),
        assessment_digest: format!("sha256:{}", "a".repeat(64)),
        outcome_id: OutcomeId::new("missing-o").unwrap(),
        outcome_digest: format!("sha256:{}", "b".repeat(64)),
        resolution_id: ResolutionId::new("missing-r").unwrap(),
        resolution_digest: format!("sha256:{}", "c".repeat(64)),
        canonical_dependency: UpstreamFactId::new("missing-d").unwrap(),
        predeclared_binary_interpretation: true,
        maturity_horizon_seconds: 1,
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
    .unwrap();
    for (count, expected_bound) in [(1_024, false), (1_025, true)] {
        let mut input = derivation_input();
        input.declarations = vec![declaration.clone(); count];
        let result = derive_reliability_snapshot(&ledger, &manifest, &app(), params(), input).await;
        if expected_bound {
            assert!(matches!(
                result,
                Err(ReliabilityDerivationError::CollectionBound)
            ));
        } else {
            assert!(matches!(
                result,
                Err(ReliabilityDerivationError::LedgerEvidenceMismatch)
            ));
        }
    }
    let mut duplicate = derivation_input();
    duplicate.declarations = vec![declaration.clone(), declaration];
    assert!(matches!(
        derive_reliability_snapshot(&ledger, &manifest, &app(), params(), duplicate).await,
        Err(ReliabilityDerivationError::LedgerEvidenceMismatch)
    ));
    for mutate in [0, 1] {
        let mut input = derivation_input();
        if mutate == 0 {
            input.calculation_cutoff_unix_seconds = 0;
        } else {
            input.mapping_lineage.mapping_set_id = MappingSetId::new("wrong-mapping").unwrap();
        }
        assert!(matches!(
            derive_reliability_snapshot(&ledger, &manifest, &app(), params(), input).await,
            Err(ReliabilityDerivationError::MissingLineage)
        ));
    }
}

#[tokio::test]
async fn malformed_declaration_is_refused_at_derivation_not_build() {
    let governor = SigningKey::from_bytes(&[9; 32]);
    let store = InMemoryStore::new();
    let mut keys = EvidenceKeyRegistry::new();
    keys.establish_attestation_secret([
        0x5a, 0x11, 0x7c, 0x03, 0x9e, 0x42, 0xd8, 0x67, 0x2b, 0xf0, 0x15, 0xa9, 0x3c, 0x88, 0x51,
        0xe6, 0x0d, 0x74, 0xbb, 0x29, 0x93, 0x4f, 0xc1, 0x6a, 0xd2, 0x38, 0x7e, 0x05, 0xac, 0x61,
        0x1f, 0xe9,
    ])
    .unwrap();
    keys.establish_continuity_governor(tenant(), governor.verifying_key().to_bytes())
        .unwrap();
    let (r, s) = roster(&governor);
    publish_continuity_roster(&store, &keys, r, &s)
        .await
        .unwrap();
    let ledger =
        DurableEvidenceLedger::open(store, keys, tenant(), Arc::new(|| NOW) as EvidenceClock)
            .await
            .unwrap();
    let manifest = ledger
        .seal_state_manifest(|b| hex(&governor.sign(b).to_bytes()))
        .await
        .unwrap();
    let mut input = derivation_input();
    input.declarations.push(
        TrialEligibilityDeclaration::build(TrialEligibilityDeclarationContent {
            protocol_id: "protocol-1".into(),
            declared_at_unix_seconds: 0,
            source_continuity: handle("source-1"),
            assessment_meaning: AssessmentMeaning::Observation,
            direction: AssessmentDirection::Favorable,
            context: EvidenceContextRef {
                context_id: ContextId::new("context-1").unwrap(),
                vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
                vocabulary_pack_version: 1,
            },
            mapping_set_id: MappingSetId::new("mapping-1").unwrap(),
            mapping_set_version: 1,
            outcome_type: OutcomeTypeId::new("binary-support").unwrap(),
            assessment_id: serde_json::from_str("\"a\"").unwrap(),
            assessment_digest: "".into(),
            outcome_id: serde_json::from_str("\"o\"").unwrap(),
            outcome_digest: "".into(),
            resolution_id: serde_json::from_str("\"r\"").unwrap(),
            resolution_digest: "".into(),
            canonical_dependency: serde_json::from_str("\"d\"").unwrap(),
            predeclared_binary_interpretation: true,
            maturity_horizon_seconds: 1,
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
        .unwrap(),
    );
    assert_eq!(
        input.declarations[0].schema_version,
        TRIAL_ELIGIBILITY_DECLARATION_SCHEMA
    );
    assert!(matches!(
        derive_reliability_snapshot(
            &ledger,
            &manifest,
            &app(),
            PassportDerivationParameterSet::build(parameters()).unwrap(),
            input
        )
        .await,
        Err(ReliabilityDerivationError::TrialDeclarationRefused)
    ));
}

#[tokio::test]
async fn real_phase4_snapshot_drives_real_phase5_and_reopens_byte_identically() {
    let governor = SigningKey::from_bytes(&[9; 32]);
    let source = SigningKey::from_bytes(&[10; 32]);
    let observer = SigningKey::from_bytes(&[11; 32]);
    let resolver = SigningKey::from_bytes(&[12; 32]);
    let store = InMemoryStore::new();
    let mut keys = EvidenceKeyRegistry::new();
    keys.establish_attestation_secret([
        0x5a, 0x11, 0x7c, 0x03, 0x9e, 0x42, 0xd8, 0x67, 0x2b, 0xf0, 0x15, 0xa9, 0x3c, 0x88, 0x51,
        0xe6, 0x0d, 0x74, 0xbb, 0x29, 0x93, 0x4f, 0xc1, 0x6a, 0xd2, 0x38, 0x7e, 0x05, 0xac, 0x61,
        0x1f, 0xe9,
    ])
    .unwrap();
    keys.establish_continuity_governor(tenant(), governor.verifying_key().to_bytes())
        .unwrap();
    for (actor, key) in [
        ("source-1", &source),
        ("observer-1", &observer),
        ("resolver-1", &resolver),
    ] {
        keys.establish_signer(tenant(), handle(actor), key.verifying_key().to_bytes())
            .unwrap();
    }
    let (r, s) = roster(&governor);
    publish_continuity_roster(&store, &keys, r, &s)
        .await
        .unwrap();
    let admission_clock = Arc::new(AtomicU64::new(110));
    let clock_state = admission_clock.clone();
    let mut ledger = DurableEvidenceLedger::open(
        store.clone(),
        keys.clone(),
        tenant(),
        Arc::new(move || clock_state.fetch_add(100, Ordering::SeqCst)) as EvidenceClock,
    )
    .await
    .unwrap();
    let dependency = UpstreamFactId::new("dependency-1").unwrap();
    let assessment_id = AssessmentId::new("assessment-1").unwrap();
    let assessment_content = AssessmentContent {
        assessment_id: assessment_id.clone(),
        envelope: envelope("source-1", "assessment-delivery", 100),
        subject_handle: handle("subject-1"),
        meaning: AssessmentMeaning::Observation,
        direction: AssessmentDirection::Favorable,
        upstream_fact: dependency.clone(),
    };
    let assessment_bytes = serde_json::to_vec(&assessment_content).unwrap();
    let assessment_sig = source.sign(&assessment_bytes).to_bytes();
    let assessment_wire = AssessmentWire {
        schema_version: ASSESSMENT_SCHEMA.into(),
        content: assessment_content,
        signature_sha256: digest_bytes(&assessment_sig),
        content_digest: digest_bytes(&assessment_bytes),
    };
    Assessment::admit(assessment_wire.clone(), NOW).unwrap();

    let outcome_id = OutcomeId::new("outcome-1").unwrap();
    let outcome_content = OutcomeContent {
        outcome_id: outcome_id.clone(),
        envelope: envelope("observer-1", "outcome-delivery", 200),
        subject_handle: handle("subject-1"),
        outcome_type: OutcomeTypeId::new("binary-support").unwrap(),
        upstream_fact: dependency.clone(),
        assessed_record: Some(assessment_id.clone()),
    };
    let outcome_bytes = serde_json::to_vec(&outcome_content).unwrap();
    let outcome_sig = observer.sign(&outcome_bytes).to_bytes();
    let outcome_wire = OutcomeWire {
        schema_version: OUTCOME_SCHEMA.into(),
        content: outcome_content,
        signature_sha256: digest_bytes(&outcome_sig),
        content_digest: digest_bytes(&outcome_bytes),
    };
    Outcome::admit(outcome_wire.clone(), NOW).unwrap();

    let resolution_id = ResolutionId::new("resolution-1").unwrap();
    let resolution_content = ResolutionContent {
        resolution_id: resolution_id.clone(),
        envelope: envelope("resolver-1", "resolution-delivery", 300),
        assessment_id: assessment_id.clone(),
        outcome_id: outcome_id.clone(),
        bearing: ResolutionBearing::Corroborates,
        finding_justification: "independent terminal resolution".into(),
    };
    let resolution_bytes = serde_json::to_vec(&resolution_content).unwrap();
    let resolution_sig = resolver.sign(&resolution_bytes).to_bytes();
    let resolution_wire = ResolutionWire {
        schema_version: RESOLUTION_SCHEMA.into(),
        content: resolution_content,
        signature_sha256: digest_bytes(&resolution_sig),
        content_digest: digest_bytes(&resolution_bytes),
    };
    Resolution::admit(resolution_wire.clone(), NOW).unwrap();

    let declaration = TrialEligibilityDeclaration::build(TrialEligibilityDeclarationContent {
        protocol_id: "protocol-1".into(),
        declared_at_unix_seconds: 90,
        source_continuity: handle("source-1"),
        assessment_meaning: AssessmentMeaning::Observation,
        direction: AssessmentDirection::Favorable,
        context: EvidenceContextRef {
            context_id: ContextId::new("context-1").unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            vocabulary_pack_version: 1,
        },
        mapping_set_id: MappingSetId::new("mapping-1").unwrap(),
        mapping_set_version: 1,
        outcome_type: OutcomeTypeId::new("binary-support").unwrap(),
        assessment_id,
        assessment_digest: assessment_wire.content_digest.clone(),
        outcome_id,
        outcome_digest: outcome_wire.content_digest.clone(),
        resolution_id,
        resolution_digest: resolution_wire.content_digest.clone(),
        canonical_dependency: dependency,
        predeclared_binary_interpretation: true,
        maturity_horizon_seconds: 1,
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
    .unwrap();
    ledger
        .admit(submission(
            assessment_wire,
            hex(&assessment_sig),
            vec![ProtectedContentReference {
                content_sha256: declaration.content_digest.clone(),
                custodian_application_id: app(),
            }],
        ))
        .await
        .unwrap();
    ledger
        .admit(submission(outcome_wire, hex(&outcome_sig), vec![]))
        .await
        .unwrap();
    ledger
        .admit(submission(resolution_wire, hex(&resolution_sig), vec![]))
        .await
        .unwrap();
    let manifest = ledger
        .seal_state_manifest(|b| hex(&governor.sign(b).to_bytes()))
        .await
        .unwrap();
    let mut real_input = derivation_input();
    real_input.declarations.push(declaration);
    let snapshot = derive_reliability_snapshot(
        &ledger,
        &manifest,
        &app(),
        PassportDerivationParameterSet::build(parameters()).unwrap(),
        real_input.clone(),
    )
    .await
    .unwrap();
    assert_eq!(snapshot.content.counts.raw_favorable, 1);
    assert!(
        matches!(
            snapshot.content.reliability,
            ratahq_service::DerivedReliability::Published { .. }
        ),
        "{:?}",
        snapshot.content.reliability
    );
    verify_snapshot(&ledger, &manifest, &app(), &snapshot, &governed())
        .await
        .unwrap();
    // A08: a snapshot carrying a substituted (still self-consistent) parameter set refuses at
    // the governed-parameter gate, before any durable replay work.
    let mut forged_params = snapshot.clone();
    forged_params
        .content
        .parameter_set
        .content
        .reliability_bonus_ceiling = Rational::new(1_000, 1);
    let forged_set =
        PassportDerivationParameterSet::build(forged_params.content.parameter_set.content.clone())
            .unwrap();
    forged_params.content.parameter_set = forged_set.clone();
    forged_params.content.parameter_set_digest = forged_set.content_digest.clone();
    forged_params.content_digest = digest(&forged_params.content);
    assert!(matches!(
        verify_snapshot(&ledger, &manifest, &app(), &forged_params, &governed()).await,
        Err(ReliabilityDerivationError::SnapshotReplayMismatch)
    ));
    let snapshot_bytes = serde_json::to_vec(&snapshot).unwrap();
    assert_eq!(
        snapshot,
        serde_json::from_slice::<ReliabilitySnapshot>(&snapshot_bytes).unwrap()
    );
    let entries = vec![RoomInfluenceGroupingEntry {
        membership_handle: handle("source-1"),
        principal_group_id: "principal-1".into(),
        reciprocal_group_id: "reciprocal-1".into(),
    }];
    let grouping = grouping(&governor, entries);
    let room = room();
    let input = RoomModerationProjectionInput {
        projection_epoch: 2,
        weights_frozen_at_unix_seconds: 600,
        voting_opens_at_unix_seconds: 700,
        participants: vec![handle("source-1")],
        snapshots: vec![snapshot.clone()],
    };
    let projection_input = |snapshots| RoomModerationProjectionInput {
        projection_epoch: 2,
        weights_frozen_at_unix_seconds: 600,
        voting_opens_at_unix_seconds: 700,
        participants: vec![handle("source-1")],
        snapshots,
    };
    let mut malformed_digest = snapshot.clone();
    malformed_digest.content_digest = format!("sha256:{}", "0".repeat(64));
    let mut current_epoch = snapshot.clone();
    current_epoch.content.calculation_epoch = 2;
    current_epoch.content.key.calculation_epoch = 2;
    current_epoch.content_digest = digest(&current_epoch.content);
    let mut wrong_context = snapshot.clone();
    wrong_context.content.key.context_id = ContextId::new("wrong-context").unwrap();
    wrong_context.content_digest = digest(&wrong_context.content);
    for snapshots in [
        vec![malformed_digest],
        vec![snapshot.clone(), snapshot.clone()],
        vec![current_epoch],
        vec![wrong_context],
    ] {
        assert!(matches!(
            project_room_moderation(
                &ledger,
                &manifest,
                &room,
                &governed(),
                policy(),
                grouping.clone(),
                projection_input(snapshots)
            )
            .await,
            Err(RoomModerationProjectionError::SnapshotRefused)
        ));
    }
    // D07: duplicated/non-participant snapshots refuse at the cheap admissibility gate before
    // any durable read — even with manifest bytes that cannot verify.
    for snapshots in [
        vec![snapshot.clone(), snapshot.clone()],
        vec![forged_params.clone()],
    ] {
        assert!(matches!(
            project_room_moderation(
                &ledger,
                b"garbage-manifest",
                &room,
                &governed(),
                policy(),
                grouping.clone(),
                projection_input(snapshots)
            )
            .await,
            Err(RoomModerationProjectionError::SnapshotRefused)
        ));
    }
    let projection = project_room_moderation(
        &ledger,
        &manifest,
        &room,
        &governed(),
        policy(),
        grouping.clone(),
        input,
    )
    .await
    .unwrap();
    verify_room_moderation_projection(
        &ledger,
        &manifest,
        &room,
        &governed(),
        grouping.clone(),
        &projection,
    )
    .await
    .unwrap();
    let bytes = serde_json::to_vec(&projection).unwrap();
    assert_eq!(
        bytes,
        serde_json::to_vec(&serde_json::from_slice::<RoomModerationProjection>(&bytes).unwrap())
            .unwrap()
    );
    let reopened =
        DurableEvidenceLedger::open(store, keys, tenant(), Arc::new(|| NOW) as EvidenceClock)
            .await
            .unwrap();
    let manifest2 = reopened
        .seal_state_manifest(|b| hex(&governor.sign(b).to_bytes()))
        .await
        .unwrap();
    assert_eq!(manifest, manifest2);
    let snapshot2 = derive_reliability_snapshot(
        &reopened,
        &manifest2,
        &app(),
        PassportDerivationParameterSet::build(parameters()).unwrap(),
        real_input,
    )
    .await
    .unwrap();
    assert_eq!(snapshot, snapshot2);
    let projection2 = project_room_moderation(
        &reopened,
        &manifest2,
        &room,
        &governed(),
        policy(),
        grouping,
        RoomModerationProjectionInput {
            projection_epoch: 2,
            weights_frozen_at_unix_seconds: 600,
            voting_opens_at_unix_seconds: 700,
            participants: vec![handle("source-1")],
            snapshots: vec![snapshot2],
        },
    )
    .await
    .unwrap();
    assert_eq!(projection, projection2);
}

#[test]
fn phase5_policy_has_exact_schema_digest_bound_and_grid_refusals() {
    let good = policy();
    let mut bad = good.clone();
    bad.schema_version = "bad".into();
    assert!(matches!(
        RoomModerationPolicy::admit(bad),
        Err(RoomModerationProjectionError::PolicySchemaRefused)
    ));
    let mut bad = good;
    bad.content_digest = format!("sha256:{}", "0".repeat(64));
    assert!(matches!(
        RoomModerationPolicy::admit(bad),
        Err(RoomModerationProjectionError::PolicyDigestMismatch)
    ));
    for (multiplier, accepted) in [
        (Rational::one(), true),
        (Rational::new(5, 4), true),
        (Rational::new(3, 2), true),
        (Rational::new(2, 1), true),
        (Rational::new(3, 1), false),
    ] {
        let mut content = policy().content;
        content.maximum_total_multiplier = multiplier;
        let result = RoomModerationPolicy::build(content);
        if accepted {
            assert!(result.is_ok());
        } else {
            assert!(matches!(
                result,
                Err(RoomModerationProjectionError::PolicyBound("identity"))
            ));
        }
    }
}

#[tokio::test]
async fn phase5_grouping_empty_duplicate_unsorted_and_identifier_boundaries_are_exact() {
    let governor = SigningKey::from_bytes(&[9; 32]);
    let store = InMemoryStore::new();
    let mut keys = EvidenceKeyRegistry::new();
    keys.establish_attestation_secret([
        0x5a, 0x11, 0x7c, 0x03, 0x9e, 0x42, 0xd8, 0x67, 0x2b, 0xf0, 0x15, 0xa9, 0x3c, 0x88, 0x51,
        0xe6, 0x0d, 0x74, 0xbb, 0x29, 0x93, 0x4f, 0xc1, 0x6a, 0xd2, 0x38, 0x7e, 0x05, 0xac, 0x61,
        0x1f, 0xe9,
    ])
    .unwrap();
    keys.establish_continuity_governor(tenant(), governor.verifying_key().to_bytes())
        .unwrap();
    let (r, s) = roster(&governor);
    publish_continuity_roster(&store, &keys, r, &s)
        .await
        .unwrap();
    let ledger =
        DurableEvidenceLedger::open(store, keys, tenant(), Arc::new(|| NOW) as EvidenceClock)
            .await
            .unwrap();
    let manifest = ledger
        .seal_state_manifest(|b| hex(&governor.sign(b).to_bytes()))
        .await
        .unwrap();
    let room = room();
    let input = || RoomModerationProjectionInput {
        projection_epoch: 2,
        weights_frozen_at_unix_seconds: 600,
        voting_opens_at_unix_seconds: 700,
        participants: vec![handle("source-1")],
        snapshots: vec![],
    };
    for entries in [
        vec![],
        vec![
            RoomInfluenceGroupingEntry {
                membership_handle: handle("source-1"),
                principal_group_id: "p".into(),
                reciprocal_group_id: "r".into()
            };
            2
        ],
        vec![RoomInfluenceGroupingEntry {
            membership_handle: handle("source-1"),
            principal_group_id: "x".repeat(MAX_GROUP_IDENTIFIER_BYTES + 1),
            reciprocal_group_id: "r".into(),
        }],
    ] {
        assert!(matches!(
            project_room_moderation(
                &ledger,
                &manifest,
                &room,
                &governed(),
                policy(),
                grouping(&governor, entries),
                input()
            )
            .await,
            Err(RoomModerationProjectionError::GroupingRefused)
        ));
    }

    for participants in [vec![], vec![handle("source-1"), handle("source-1")]] {
        let mut bad_input = input();
        bad_input.participants = participants;
        assert!(matches!(
            project_room_moderation(
                &ledger,
                &manifest,
                &room,
                &governed(),
                policy(),
                grouping(
                    &governor,
                    vec![RoomInfluenceGroupingEntry {
                        membership_handle: handle("source-1"),
                        principal_group_id: "p".into(),
                        reciprocal_group_id: "r".into()
                    }]
                ),
                bad_input
            )
            .await,
            Err(RoomModerationProjectionError::ProjectionInputRefused)
        ));
    }
    let mut too_many = input();
    too_many.participants = (0..=MAX_ROOM_PARTICIPANTS)
        .map(|n| handle(&format!("participant-{n}")))
        .collect();
    assert!(matches!(
        project_room_moderation(
            &ledger,
            &manifest,
            &room,
            &governed(),
            policy(),
            grouping(
                &governor,
                vec![RoomInfluenceGroupingEntry {
                    membership_handle: handle("source-1"),
                    principal_group_id: "p".into(),
                    reciprocal_group_id: "r".into()
                }]
            ),
            too_many
        )
        .await,
        Err(RoomModerationProjectionError::ProjectionInputRefused)
    ));

    let valid_entries = || {
        vec![RoomInfluenceGroupingEntry {
            membership_handle: handle("source-1"),
            principal_group_id: "p".into(),
            reciprocal_group_id: "r".into(),
        }]
    };
    let incomplete = grouping(
        &governor,
        vec![RoomInfluenceGroupingEntry {
            membership_handle: handle("source-2"),
            principal_group_id: "p".into(),
            reciprocal_group_id: "r".into(),
        }],
    );
    assert!(matches!(
        project_room_moderation(
            &ledger,
            &manifest,
            &room,
            &governed(),
            policy(),
            incomplete,
            input()
        )
        .await,
        Err(RoomModerationProjectionError::GroupingRefused)
    ));
    for kind in 0..3 {
        let mut bad_grouping = grouping(&governor, valid_entries());
        let bad_input = input();
        match kind {
            0 => bad_grouping.content.room_id = RoomId::new("foreign-room").unwrap(),
            1 => bad_grouping.content.frozen_at_unix_seconds = 601,
            _ => bad_grouping.content.projection_epoch = 1,
        }
        resign_grouping(&governor, &mut bad_grouping);
        assert!(matches!(
            project_room_moderation(
                &ledger,
                &manifest,
                &room,
                &governed(),
                policy(),
                bad_grouping,
                bad_input
            )
            .await,
            Err(RoomModerationProjectionError::ProjectionInputRefused)
        ));
    }
    let mut unauthenticated = grouping(&governor, valid_entries());
    unauthenticated.signature_hex.replace_range(0..2, "00");
    assert!(matches!(
        project_room_moderation(
            &ledger,
            &manifest,
            &room,
            &governed(),
            policy(),
            unauthenticated,
            input()
        )
        .await,
        Err(RoomModerationProjectionError::GroupingUnauthenticated)
    ));
    let max = "x".repeat(MAX_GROUP_IDENTIFIER_BYTES);
    assert!(
        project_room_moderation(
            &ledger,
            &manifest,
            &room,
            &governed(),
            policy(),
            grouping(
                &governor,
                vec![RoomInfluenceGroupingEntry {
                    membership_handle: handle("source-1"),
                    principal_group_id: max,
                    reciprocal_group_id: "r".into()
                }]
            ),
            input()
        )
        .await
        .is_ok()
    );
    let unsorted = vec![handle("source-2"), handle("source-1")];
    let projection = project_room_moderation(
        &ledger,
        &manifest,
        &room,
        &governed(),
        policy(),
        grouping(
            &governor,
            unsorted
                .iter()
                .cloned()
                .map(|membership_handle| RoomInfluenceGroupingEntry {
                    membership_handle,
                    principal_group_id: "p".into(),
                    reciprocal_group_id: "r".into(),
                })
                .collect(),
        ),
        RoomModerationProjectionInput {
            projection_epoch: 2,
            weights_frozen_at_unix_seconds: 600,
            voting_opens_at_unix_seconds: 700,
            participants: unsorted,
            snapshots: vec![],
        },
    )
    .await
    .unwrap();
    assert_eq!(
        projection
            .content
            .participant_influence
            .iter()
            .map(|influence| influence.membership_handle.as_str())
            .collect::<Vec<_>>(),
        vec!["source-1", "source-2"]
    );
}

#[test]
fn public_constants_expose_phase5_collection_boundaries() {
    assert_eq!(MAX_ROOM_PARTICIPANTS, 1_024);
    assert_eq!(MAX_GROUP_IDENTIFIER_BYTES, 128);
}
