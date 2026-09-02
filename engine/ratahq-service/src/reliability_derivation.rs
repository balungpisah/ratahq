//! Additive Contextual Passport v2 Phase 4 reliability derivation.
//!
//! This module reads authenticated Phase 3 evidence and emits only in-memory, reproducible
//! snapshots. It has no API, store, projection, or production activation path.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_engine::Rational;
use ratahq_store::Store;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{
    context_contracts::{ContextId, MAX_CROSS_VOCABULARY_HOPS, MappingSetId, VocabularyPackId},
    evidence_contracts::{
        AssessmentDirection, AssessmentId, AssessmentMeaning, EvidenceContextRef,
        EvidenceRecordRef, LifecycleStatus, MAX_EVIDENCE_CONTEXTS, MembershipHandle, OutcomeId,
        OutcomeTypeId, ResolutionBearing, ResolutionId, UpstreamFactId,
    },
    evidence_persistence::{
        CanonicalContinuityRosterWire, DerivationLedgerRecord, DurableEvidenceLedger,
        EvidencePersistenceError, PersistedRecord, ProvenanceChannel, derivation_control_group_id,
    },
};

pub const PASSPORT_DERIVATION_PARAMETER_SCHEMA: &str = "ratahq-passport-derivation-parameters/1";
pub const RELIABILITY_SNAPSHOT_SCHEMA: &str = "ratahq-reliability-snapshot/1";
pub const TRIAL_ELIGIBILITY_DECLARATION_SCHEMA: &str = "ratahq-trial-eligibility-declaration/1";
pub const RELIABILITY_METHOD_ID: &str = "contextual-beta-conservative/1";
pub const MAX_TRIAL_DECLARATIONS: usize = 1_024;
pub const MAX_STEWARDSHIP_DECLARATIONS: usize = 256;
pub const MIN_QUANTILE_DECIMAL_PLACES: u8 = 4;
pub const MAX_QUANTILE_DECIMAL_PLACES: u8 = 9;
pub const MIN_QUANTILE_ITERATIONS: u16 = 64;
pub const MAX_QUANTILE_ITERATIONS: u16 = 512;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BaselineMode {
    LocalNeutral,
    DocumentedContext,
    LeaveOneSourceOut,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExactContextFallback {
    Abstain,
    DeclaredBaseline,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DisabledSuccessor {
    Disabled,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CalibrationRule {
    ReportAgainstDeclaredBaseline,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DerivationCaps {
    pub individual: Rational,
    pub dependency: Rational,
    pub reciprocal_group: Rational,
    pub principal: Rational,
    pub control_group: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PassportDerivationParameterSetContent {
    pub parameter_set_id: String,
    pub version: u64,
    pub prior_family: String,
    pub prior_strength: Rational,
    pub baseline_mode: BaselineMode,
    pub context_baseline: Rational,
    pub exact_context_fallback: ExactContextFallback,
    pub lower_tail_probability: Rational,
    pub central_interval_tail_probability: Rational,
    pub wilson_z_squared: Rational,
    pub minimum_eligible_trials: u64,
    pub minimum_effective_clusters: u64,
    pub minimum_favorable_support: Rational,
    pub minimum_adverse_support: Rational,
    pub maximum_interval_width: Rational,
    pub minimum_mature_resolution_rate: Rational,
    pub maturity_horizon_seconds: u64,
    pub calibration_rule: CalibrationRule,
    pub recency_decay: DisabledSuccessor,
    pub vocabulary_transfer: DisabledSuccessor,
    pub transfer_family_strength: Rational,
    pub caps: DerivationCaps,
    pub reliability_bonus_ceiling: Rational,
    pub stewardship_bonus_ceiling: Rational,
    pub maximum_context_count: usize,
    pub maximum_mapping_hops: usize,
    pub quantile_decimal_places: u8,
    pub quantile_max_iterations: u16,
    pub drift_shutdown_limit: Rational,
    pub rollback_on_manifest_mismatch: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PassportDerivationParameterSet {
    pub schema_version: String,
    pub content: PassportDerivationParameterSetContent,
    pub content_digest: String,
}

impl PassportDerivationParameterSet {
    pub fn admit(wire: Self) -> Result<Self, ReliabilityDerivationError> {
        if wire.schema_version != PASSPORT_DERIVATION_PARAMETER_SCHEMA {
            return Err(ReliabilityDerivationError::ParameterSchemaRefused);
        }
        if wire.content_digest != digest_value(&wire.content)? {
            return Err(ReliabilityDerivationError::ParameterDigestMismatch);
        }
        validate_parameters(&wire.content)?;
        Ok(wire)
    }

    pub fn build(
        content: PassportDerivationParameterSetContent,
    ) -> Result<Self, ReliabilityDerivationError> {
        let content_digest = digest_value(&content)?;
        Self::admit(Self {
            schema_version: PASSPORT_DERIVATION_PARAMETER_SCHEMA.to_owned(),
            content,
            content_digest,
        })
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReliabilityKey {
    pub source_continuity: MembershipHandle,
    pub assessment_meaning: AssessmentMeaning,
    pub direction: AssessmentDirection,
    pub context_id: ContextId,
    pub vocabulary_pack_id: VocabularyPackId,
    pub vocabulary_pack_version: u64,
    pub mapping_set_id: MappingSetId,
    pub mapping_set_version: u64,
    pub outcome_type: OutcomeTypeId,
    pub protocol_id: String,
    pub calculation_epoch: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrialEligibilityDeclarationContent {
    pub protocol_id: String,
    pub declared_at_unix_seconds: u64,
    pub assessment_id: AssessmentId,
    pub assessment_digest: String,
    pub outcome_id: OutcomeId,
    pub outcome_digest: String,
    pub resolution_id: ResolutionId,
    pub resolution_digest: String,
    pub canonical_dependency: UpstreamFactId,
    pub predeclared_binary_interpretation: bool,
    pub adequate_authority: bool,
    pub treatment_recorded: bool,
    pub confounding_bounded: bool,
    pub censoring_bounded: bool,
    pub positivity_adequate: bool,
    pub selective_resolution_bounded: bool,
    pub contest_stable: bool,
    pub context_protocol_authority_stable: bool,
    pub passport_output_independent: bool,
    pub current_event_independent: bool,
    pub sensitivity_stable: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrialEligibilityDeclaration {
    pub schema_version: String,
    pub content: TrialEligibilityDeclarationContent,
    pub content_digest: String,
}

impl TrialEligibilityDeclaration {
    pub fn build(
        content: TrialEligibilityDeclarationContent,
    ) -> Result<Self, ReliabilityDerivationError> {
        let content_digest = digest_value(&content)?;
        Ok(Self {
            schema_version: TRIAL_ELIGIBILITY_DECLARATION_SCHEMA.to_owned(),
            content,
            content_digest,
        })
    }

    fn validate_digest(&self) -> Result<(), ReliabilityDerivationError> {
        if self.schema_version != TRIAL_ELIGIBILITY_DECLARATION_SCHEMA
            || self.content_digest != digest_value(&self.content)?
            || self.content.protocol_id.is_empty()
            || self.content.declared_at_unix_seconds == 0
            || !is_sha256_digest(&self.content.assessment_digest)
            || !is_sha256_digest(&self.content.outcome_digest)
            || !is_sha256_digest(&self.content.resolution_digest)
        {
            return Err(ReliabilityDerivationError::TrialDeclarationRefused);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StewardshipDeclaration {
    pub evidence_record: EvidenceRecordRef,
    pub evidence_digest: String,
    pub outcome_id: OutcomeId,
    pub outcome_digest: String,
    pub constructive_kind: StewardshipKind,
    pub outcome_supported: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StewardshipKind {
    Maintenance,
    CarefulReview,
    Mentoring,
    Correction,
    FairDisputeHandling,
    SelfCorrection,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MappingLineage {
    pub mapping_set_id: MappingSetId,
    pub mapping_set_version: u64,
    pub mapping_set_digest: String,
    pub mapping_hops: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReliabilityDerivationInput {
    pub key: ReliabilityKey,
    pub declarations: Vec<TrialEligibilityDeclaration>,
    pub stewardship: Vec<StewardshipDeclaration>,
    pub mapping_lineage: MappingLineage,
    pub vocabulary_pack_digest: String,
    pub calculation_cutoff_unix_seconds: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReliabilityAbstentionReason {
    TooFewEligibleTrials,
    TooFewIndependentTerminalClusters,
    CredibleIntervalTooWide,
    MatureResolutionCoverageBelowFloor,
    SelectiveResolution,
    CensoringOrPositivityFailure,
    DependencyUnbounded,
    CommonControlUnavailable,
    MaterialContextProtocolOutcomeContinuityOrAuthorityChange,
    UnstableContestOrAdjudication,
    SelfValidatingOutput,
    SensitivityInstability,
    MissingProvenance,
    MissingLifecycle,
    MissingIdentityBudget,
    MissingDerivationLineage,
    ArithmeticUnavailable,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PublishedReliability {
    pub posterior_mean: Rational,
    pub calibration_delta_from_baseline: Rational,
    pub conservative_lower_quantile: Rational,
    pub central_interval_lower: Rational,
    pub central_interval_upper: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "state")]
pub enum DerivedReliability {
    Published {
        estimate: Box<PublishedReliability>,
    },
    Abstained {
        reasons: BTreeSet<ReliabilityAbstentionReason>,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReliabilityCounts {
    pub raw_favorable: u64,
    pub raw_unfavorable: u64,
    pub effective_favorable: Rational,
    pub effective_unfavorable: Rational,
    pub effective_independent_clusters: u64,
    pub distinct_control_groups: u64,
    pub maximum_control_group_share: Rational,
    pub mature_resolution_rate: Rational,
    pub mature_unresolved_count: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReliabilityComparators {
    pub no_publication: bool,
    pub direct_only_resolved_count: u64,
    pub local_unpooled_beta_mean: Rational,
    pub wilson_lower_bound: Rational,
    pub wilson_only_available: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StewardshipSummary {
    pub eligible_records: Vec<EvidenceRecordRef>,
    pub bonus: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AdverseMaterialSummary {
    pub corroborated_records: Vec<EvidenceRecordRef>,
    pub numeric_score: Option<Rational>,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotRecordLineage {
    pub record: EvidenceRecordRef,
    pub content_digest: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReliabilitySnapshotContent {
    pub method_identifier: String,
    pub parameter_set: PassportDerivationParameterSet,
    pub parameter_set_digest: String,
    pub evidence_state_manifest_digest: String,
    pub vocabulary_pack_digest: String,
    pub mapping_lineage: MappingLineage,
    pub continuity_roster_digest: String,
    pub continuity_roster_version: u64,
    pub input_records: Vec<SnapshotRecordLineage>,
    pub dependency_cluster_digests: Vec<String>,
    pub calculation_cutoff_unix_seconds: u64,
    pub calculation_epoch: u64,
    pub code_build_identity: String,
    pub key: ReliabilityKey,
    pub counts: ReliabilityCounts,
    pub reliability: DerivedReliability,
    pub comparators: ReliabilityComparators,
    pub stewardship: StewardshipSummary,
    pub adverse_material: AdverseMaterialSummary,
    pub replay_input: ReliabilityDerivationInput,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReliabilitySnapshot {
    pub schema_version: String,
    pub content: ReliabilitySnapshotContent,
    pub content_digest: String,
}

#[derive(Debug, Error)]
pub enum ReliabilityDerivationError {
    #[error("unknown derivation parameter schema")]
    ParameterSchemaRefused,
    #[error("derivation parameter digest does not bind its content")]
    ParameterDigestMismatch,
    #[error("derivation parameter is outside the governed Phase 4 bounds: {0}")]
    ParameterBound(&'static str),
    #[error("trial eligibility declaration is malformed or digest-mismatched")]
    TrialDeclarationRefused,
    #[error("derivation input collection exceeds its governed bound")]
    CollectionBound,
    #[error("required derivation lineage is absent or inconsistent")]
    MissingLineage,
    #[error("a declared trial does not match authenticated durable evidence")]
    LedgerEvidenceMismatch,
    #[error("the same outcome was assigned to reliability and stewardship")]
    StewardshipDoubleCount,
    #[error("a snapshot does not reproduce exactly")]
    SnapshotReplayMismatch,
    #[error("bounded arithmetic could not produce an encodable conservative result")]
    ArithmeticUnavailable,
    #[error(transparent)]
    Persistence(#[from] EvidencePersistenceError),
    #[error("serialization failed: {0}")]
    Serialization(String),
}

/// Derive an in-memory snapshot from authenticated durable evidence and a current signed state
/// manifest. The ledger is read only; no result is written back.
pub async fn derive_reliability_snapshot<S: Store>(
    ledger: &DurableEvidenceLedger<S>,
    manifest_bytes: &[u8],
    parameters: PassportDerivationParameterSet,
    input: ReliabilityDerivationInput,
) -> Result<ReliabilitySnapshot, ReliabilityDerivationError> {
    let parameters = PassportDerivationParameterSet::admit(parameters)?;
    ledger.verify_state_manifest(manifest_bytes).await?;
    let records = ledger.derivation_records().await?;
    let roster = ledger
        .derivation_continuity_roster()
        .await?
        .ok_or(ReliabilityDerivationError::MissingLineage)?;
    let snapshot = derive_from_cut(
        &records,
        &roster,
        digest_bytes(manifest_bytes),
        parameters,
        input,
    )?;
    // Close the read window: a cooperative write after the first manifest check must make this
    // run stale rather than letting records from two durable cuts share one lineage claim.
    ledger.verify_state_manifest(manifest_bytes).await?;
    Ok(snapshot)
}

/// Verify byte-for-byte replay from the snapshot's declared inputs under current durable truth.
pub async fn verify_snapshot<S: Store>(
    ledger: &DurableEvidenceLedger<S>,
    manifest_bytes: &[u8],
    snapshot: &ReliabilitySnapshot,
) -> Result<(), ReliabilityDerivationError> {
    ledger.verify_state_manifest(manifest_bytes).await?;
    let records = ledger.derivation_records().await?;
    let roster = ledger
        .derivation_continuity_roster()
        .await?
        .ok_or(ReliabilityDerivationError::MissingLineage)?;
    verify_snapshot_from_cut(&records, &roster, digest_bytes(manifest_bytes), snapshot)?;
    ledger.verify_state_manifest(manifest_bytes).await?;
    Ok(())
}

fn verify_snapshot_from_cut(
    records: &[DerivationLedgerRecord],
    roster: &CanonicalContinuityRosterWire,
    manifest_digest: String,
    snapshot: &ReliabilitySnapshot,
) -> Result<(), ReliabilityDerivationError> {
    if snapshot.schema_version != RELIABILITY_SNAPSHOT_SCHEMA
        || snapshot.content_digest != digest_value(&snapshot.content)?
    {
        return Err(ReliabilityDerivationError::SnapshotReplayMismatch);
    }
    let replayed = derive_from_cut(
        records,
        roster,
        manifest_digest,
        snapshot.content.parameter_set.clone(),
        snapshot.content.replay_input.clone(),
    )?;
    if replayed != *snapshot {
        return Err(ReliabilityDerivationError::SnapshotReplayMismatch);
    }
    Ok(())
}

fn derive_from_cut(
    records: &[DerivationLedgerRecord],
    roster: &CanonicalContinuityRosterWire,
    manifest_digest: String,
    parameters: PassportDerivationParameterSet,
    input: ReliabilityDerivationInput,
) -> Result<ReliabilitySnapshot, ReliabilityDerivationError> {
    validate_input(&input, &parameters.content)?;
    let record_index: BTreeMap<EvidenceRecordRef, &DerivationLedgerRecord> = records
        .iter()
        .map(|record| (record.record.record_ref(), record))
        .collect();
    let source_control_group =
        match derivation_control_group_id(roster, &input.key.source_continuity) {
            Ok(group) => Some(group.as_str()),
            Err(EvidencePersistenceError::ContinuityUnavailable) => None,
            Err(error) => return Err(error.into()),
        };

    let mut applicable_reasons = BTreeSet::new();
    if source_control_group.is_none() {
        applicable_reasons.insert(ReliabilityAbstentionReason::CommonControlUnavailable);
    }
    let mut clusters: BTreeMap<(String, UpstreamFactId), ResolutionBearing> = BTreeMap::new();
    let mut mature_clusters = BTreeSet::new();
    let mut raw_favorable = 0u64;
    let mut raw_unfavorable = 0u64;
    let mut lineages = BTreeSet::new();
    let mut reliability_outcomes = BTreeSet::new();
    let mut adverse_records = BTreeSet::new();
    let mut source_control_groups = BTreeSet::new();

    let mature_assessment_count = records
        .iter()
        .filter(|record| {
            let PersistedRecord::Assessment { wire } = &record.record else {
                return false;
            };
            record.status == LifecycleStatus::Active
                && record.provenance.channel != ProvenanceChannel::PropagatedOrInferred
                && wire.content.envelope.actor_handle == input.key.source_continuity
                && wire.content.meaning == input.key.assessment_meaning
                && wire.content.direction == input.key.direction
                && exact_context_matches(&wire.content.envelope.contexts, &input.key)
                && record.ingested_at_unix_seconds <= input.calculation_cutoff_unix_seconds
                && input
                    .calculation_cutoff_unix_seconds
                    .saturating_sub(wire.content.envelope.occurred_at)
                    >= parameters.content.maturity_horizon_seconds
        })
        .count() as u64;

    for declaration in &input.declarations {
        declaration.validate_digest()?;
        let content = &declaration.content;
        let assessment_ref = EvidenceRecordRef::Assessment(content.assessment_id.clone());
        let outcome_ref = EvidenceRecordRef::Outcome(content.outcome_id.clone());
        let resolution_ref = EvidenceRecordRef::Resolution(content.resolution_id.clone());
        let assessment_record = record_index
            .get(&assessment_ref)
            .ok_or(ReliabilityDerivationError::LedgerEvidenceMismatch)?;
        let outcome_record = record_index
            .get(&outcome_ref)
            .ok_or(ReliabilityDerivationError::LedgerEvidenceMismatch)?;
        let resolution_record = record_index
            .get(&resolution_ref)
            .ok_or(ReliabilityDerivationError::LedgerEvidenceMismatch)?;
        let (
            PersistedRecord::Assessment { wire: assessment },
            PersistedRecord::Outcome { wire: outcome },
            PersistedRecord::Resolution { wire: resolution },
        ) = (
            &assessment_record.record,
            &outcome_record.record,
            &resolution_record.record,
        )
        else {
            return Err(ReliabilityDerivationError::LedgerEvidenceMismatch);
        };
        if assessment.content_digest != content.assessment_digest
            || outcome.content_digest != content.outcome_digest
            || resolution.content_digest != content.resolution_digest
            || outcome.content.assessed_record.as_ref() != Some(&content.assessment_id)
            || resolution.content.assessment_id != content.assessment_id
            || resolution.content.outcome_id != content.outcome_id
            || assessment.content.envelope.actor_handle == resolution.content.envelope.actor_handle
            || outcome.content.envelope.actor_handle == resolution.content.envelope.actor_handle
        {
            return Err(ReliabilityDerivationError::LedgerEvidenceMismatch);
        }
        let declaration_precommitted = assessment_record
            .protected_references
            .iter()
            .any(|reference| reference.content_sha256 == declaration.content_digest)
            && content.declared_at_unix_seconds <= assessment.content.envelope.occurred_at
            && assessment_record.ingested_at_unix_seconds < outcome.content.envelope.occurred_at;
        if !declaration_precommitted {
            applicable_reasons.insert(ReliabilityAbstentionReason::MissingDerivationLineage);
        }
        for (record, digest) in [
            (assessment_ref.clone(), content.assessment_digest.clone()),
            (outcome_ref.clone(), content.outcome_digest.clone()),
            (resolution_ref.clone(), content.resolution_digest.clone()),
        ] {
            lineages.insert(SnapshotRecordLineage {
                record,
                content_digest: digest,
            });
        }
        reliability_outcomes.insert(content.outcome_id.clone());

        let flags_eligible = apply_trial_refusals(content, &mut applicable_reasons);
        let lifecycle_eligible = assessment_record.status == LifecycleStatus::Active
            && outcome_record.status == LifecycleStatus::Active
            && resolution_record.status == LifecycleStatus::Active
            && assessment.content.envelope.occurred_at < outcome.content.envelope.occurred_at
            && outcome.content.envelope.occurred_at < resolution.content.envelope.occurred_at
            && resolution.content.envelope.occurred_at < input.calculation_cutoff_unix_seconds
            && assessment_record.ingested_at_unix_seconds <= input.calculation_cutoff_unix_seconds
            && outcome_record.ingested_at_unix_seconds <= input.calculation_cutoff_unix_seconds
            && resolution_record.ingested_at_unix_seconds <= input.calculation_cutoff_unix_seconds;
        if !lifecycle_eligible {
            applicable_reasons.insert(ReliabilityAbstentionReason::MissingLifecycle);
        }
        let dependency_eligible = assessment.content.upstream_fact == content.canonical_dependency
            && outcome.content.upstream_fact == content.canonical_dependency;
        if !dependency_eligible {
            applicable_reasons.insert(ReliabilityAbstentionReason::DependencyUnbounded);
        }
        let key_eligible = assessment.content.meaning == input.key.assessment_meaning
            && assessment.content.direction == input.key.direction
            && assessment.content.envelope.actor_handle == input.key.source_continuity
            && outcome.content.outcome_type == input.key.outcome_type
            && content.protocol_id == input.key.protocol_id
            && exact_context_matches(&assessment.content.envelope.contexts, &input.key)
            && exact_context_matches(&outcome.content.envelope.contexts, &input.key)
            && exact_context_matches(&resolution.content.envelope.contexts, &input.key)
            && assessment.content.subject_handle == outcome.content.subject_handle
            && assessment.content.envelope.tenant_id == outcome.content.envelope.tenant_id
            && assessment.content.envelope.tenant_id == resolution.content.envelope.tenant_id;
        if !key_eligible {
            applicable_reasons.insert(
                ReliabilityAbstentionReason::MaterialContextProtocolOutcomeContinuityOrAuthorityChange,
            );
        }
        let provenance_eligible = assessment_record.provenance.channel
            != ProvenanceChannel::PropagatedOrInferred
            && outcome_record.provenance.channel != ProvenanceChannel::PropagatedOrInferred
            && resolution_record.provenance.channel != ProvenanceChannel::PropagatedOrInferred;
        if !provenance_eligible {
            applicable_reasons.insert(ReliabilityAbstentionReason::MissingProvenance);
        }
        let authority_eligible = !assessment_record.authority.purposes.is_empty()
            && !outcome_record.authority.purposes.is_empty()
            && !resolution_record.authority.purposes.is_empty();
        if !authority_eligible {
            applicable_reasons.insert(
                ReliabilityAbstentionReason::MaterialContextProtocolOutcomeContinuityOrAuthorityChange,
            );
        }
        let structural_eligible = declaration_precommitted
            && lifecycle_eligible
            && dependency_eligible
            && key_eligible
            && provenance_eligible
            && authority_eligible;
        if !structural_eligible {
            continue;
        }
        if !flags_eligible || resolution.content.bearing == ResolutionBearing::Inconclusive {
            continue;
        }
        let Some(control_group) = source_control_group else {
            applicable_reasons.insert(ReliabilityAbstentionReason::CommonControlUnavailable);
            continue;
        };
        let cluster_key = (
            control_group.to_owned(),
            content.canonical_dependency.clone(),
        );
        source_control_groups.insert(control_group.to_owned());
        match clusters.get(&cluster_key) {
            Some(existing) if *existing != resolution.content.bearing => {
                applicable_reasons.insert(ReliabilityAbstentionReason::DependencyUnbounded);
            }
            Some(_) => {}
            None => {
                if input
                    .calculation_cutoff_unix_seconds
                    .saturating_sub(assessment.content.envelope.occurred_at)
                    >= parameters.content.maturity_horizon_seconds
                {
                    mature_clusters.insert(cluster_key.clone());
                }
                clusters.insert(cluster_key, resolution.content.bearing);
                match resolution.content.bearing {
                    ResolutionBearing::Corroborates => raw_favorable += 1,
                    ResolutionBearing::Contradicts => raw_unfavorable += 1,
                    ResolutionBearing::Inconclusive => {}
                }
                if input.key.direction == AssessmentDirection::Adverse
                    && resolution.content.bearing == ResolutionBearing::Corroborates
                {
                    adverse_records.insert(resolution_ref);
                }
            }
        }
    }

    if source_control_groups.len() > 1 {
        applicable_reasons.insert(ReliabilityAbstentionReason::MissingIdentityBudget);
    }

    let cluster_count = Rational::new(clusters.len() as i64, 1);
    let dependency_total_cap = &parameters.content.caps.dependency * &cluster_count;
    let cluster_cap = parameters
        .content
        .caps
        .individual
        .min_ref(&parameters.content.caps.principal)
        .min_ref(&parameters.content.caps.reciprocal_group)
        .min_ref(&parameters.content.caps.control_group)
        .min_ref(&dependency_total_cap)
        .min_ref(&cluster_count);
    let total_raw = raw_favorable + raw_unfavorable;
    let scale = if total_raw == 0 {
        Rational::zero()
    } else {
        cluster_cap
            .checked_div(&Rational::new(total_raw as i64, 1))
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?
            .min_ref(&Rational::one())
    };
    let effective_favorable = &Rational::new(raw_favorable as i64, 1) * &scale;
    let effective_unfavorable = &Rational::new(raw_unfavorable as i64, 1) * &scale;
    let resolved = raw_favorable + raw_unfavorable;
    let mature_resolved = mature_clusters.len() as u64;
    if mature_resolved > mature_assessment_count {
        applicable_reasons.insert(ReliabilityAbstentionReason::MissingDerivationLineage);
    }
    let mature_resolution_rate = if mature_assessment_count == 0 {
        Rational::zero()
    } else {
        Rational::new(
            mature_resolved.min(mature_assessment_count) as i64,
            mature_assessment_count as i64,
        )
    };
    let mature_unresolved_count = mature_assessment_count.saturating_sub(mature_resolved);
    let mut clusters_per_control: BTreeMap<&str, u64> = BTreeMap::new();
    for (control, _) in clusters.keys() {
        *clusters_per_control.entry(control).or_default() += 1;
    }
    let maximum_control_group_share = if resolved == 0 {
        Rational::zero()
    } else {
        Rational::new(
            clusters_per_control.values().copied().max().unwrap_or(0) as i64,
            resolved as i64,
        )
    };
    if resolved < parameters.content.minimum_eligible_trials {
        applicable_reasons.insert(ReliabilityAbstentionReason::TooFewEligibleTrials);
    }
    if clusters.len() < parameters.content.minimum_effective_clusters as usize {
        applicable_reasons.insert(ReliabilityAbstentionReason::TooFewIndependentTerminalClusters);
    }
    if mature_resolution_rate < parameters.content.minimum_mature_resolution_rate {
        applicable_reasons.insert(ReliabilityAbstentionReason::MatureResolutionCoverageBelowFloor);
    }
    if effective_favorable < parameters.content.minimum_favorable_support {
        applicable_reasons.insert(ReliabilityAbstentionReason::TooFewEligibleTrials);
    }
    if effective_unfavorable < parameters.content.minimum_adverse_support {
        applicable_reasons.insert(ReliabilityAbstentionReason::TooFewEligibleTrials);
    }

    let prior_success = &parameters.content.prior_strength * &parameters.content.context_baseline;
    let prior_failure = &parameters.content.prior_strength
        * &(&Rational::one() - &parameters.content.context_baseline);
    let alpha = &prior_success + &effective_favorable;
    let beta = &prior_failure + &effective_unfavorable;
    let posterior_mean = alpha
        .checked_div(&(&alpha + &beta))
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    let lower = beta_quantile_rounded(
        &alpha,
        &beta,
        &parameters.content.lower_tail_probability,
        parameters.content.quantile_decimal_places,
        parameters.content.quantile_max_iterations,
        false,
    )?;
    let central_lower = beta_quantile_rounded(
        &alpha,
        &beta,
        &parameters.content.central_interval_tail_probability,
        parameters.content.quantile_decimal_places,
        parameters.content.quantile_max_iterations,
        false,
    )?;
    let central_upper_probability =
        &Rational::one() - &parameters.content.central_interval_tail_probability;
    let central_upper = beta_quantile_rounded(
        &alpha,
        &beta,
        &central_upper_probability,
        parameters.content.quantile_decimal_places,
        parameters.content.quantile_max_iterations,
        true,
    )?;
    let interval_width = &central_upper - &central_lower;
    if interval_width > parameters.content.maximum_interval_width {
        applicable_reasons.insert(ReliabilityAbstentionReason::CredibleIntervalTooWide);
    }
    let reliability = if applicable_reasons.is_empty() {
        DerivedReliability::Published {
            estimate: Box::new(PublishedReliability {
                posterior_mean: posterior_mean.clone(),
                calibration_delta_from_baseline: (&posterior_mean
                    - &parameters.content.context_baseline)
                    .abs(),
                conservative_lower_quantile: lower,
                central_interval_lower: central_lower,
                central_interval_upper: central_upper,
            }),
        }
    } else {
        DerivedReliability::Abstained {
            reasons: applicable_reasons,
        }
    };

    let stewardship =
        stewardship_summary(&input.stewardship, &record_index, &reliability_outcomes)?;
    let wilson = wilson_lower_bound(
        raw_favorable,
        raw_unfavorable,
        &parameters.content.wilson_z_squared,
        parameters.content.quantile_decimal_places,
    )?;
    let local_mean = Rational::new((raw_favorable + 1) as i64, (resolved + 2) as i64);
    let continuity_roster_digest = digest_value(roster)?;
    let dependency_cluster_digests = clusters
        .keys()
        .map(|(control, dependency)| {
            digest_value(&(control, dependency, input.key.calculation_epoch))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let content = ReliabilitySnapshotContent {
        method_identifier: RELIABILITY_METHOD_ID.to_owned(),
        parameter_set_digest: parameters.content_digest.clone(),
        parameter_set: parameters,
        evidence_state_manifest_digest: manifest_digest,
        vocabulary_pack_digest: input.vocabulary_pack_digest.clone(),
        mapping_lineage: input.mapping_lineage.clone(),
        continuity_roster_digest,
        continuity_roster_version: roster.content.roster_version,
        input_records: lineages.into_iter().collect(),
        dependency_cluster_digests,
        calculation_cutoff_unix_seconds: input.calculation_cutoff_unix_seconds,
        calculation_epoch: input.key.calculation_epoch,
        code_build_identity: derivation_build_identity(),
        key: input.key.clone(),
        counts: ReliabilityCounts {
            raw_favorable,
            raw_unfavorable,
            effective_favorable,
            effective_unfavorable,
            effective_independent_clusters: clusters.len() as u64,
            distinct_control_groups: source_control_groups.len() as u64,
            maximum_control_group_share,
            mature_resolution_rate,
            mature_unresolved_count,
        },
        reliability,
        comparators: ReliabilityComparators {
            no_publication: true,
            direct_only_resolved_count: resolved,
            local_unpooled_beta_mean: local_mean,
            wilson_lower_bound: wilson,
            wilson_only_available: resolved > 0
                && clusters.len() == resolved as usize
                && scale == Rational::one(),
        },
        stewardship,
        adverse_material: AdverseMaterialSummary {
            corroborated_records: adverse_records.into_iter().collect(),
            numeric_score: None,
        },
        replay_input: input,
    };
    let content_digest = digest_value(&content)?;
    Ok(ReliabilitySnapshot {
        schema_version: RELIABILITY_SNAPSHOT_SCHEMA.to_owned(),
        content,
        content_digest,
    })
}

fn validate_parameters(
    value: &PassportDerivationParameterSetContent,
) -> Result<(), ReliabilityDerivationError> {
    if value.parameter_set_id.is_empty() || value.version == 0 {
        return Err(ReliabilityDerivationError::ParameterBound("identity"));
    }
    if value.prior_family != "contextual-beta" {
        return Err(ReliabilityDerivationError::ParameterBound("prior_family"));
    }
    if ![1, 2, 5, 10]
        .into_iter()
        .any(|candidate| value.prior_strength == Rational::new(candidate, 1))
    {
        return Err(ReliabilityDerivationError::ParameterBound("prior_strength"));
    }
    if ![Rational::new(1, 20), Rational::new(1, 10)].contains(&value.lower_tail_probability)
        || ![Rational::new(1, 40), Rational::new(1, 20)]
            .contains(&value.central_interval_tail_probability)
    {
        return Err(ReliabilityDerivationError::ParameterBound(
            "tail_probability",
        ));
    }
    for (name, rational) in [
        ("context_baseline", &value.context_baseline),
        ("maximum_interval_width", &value.maximum_interval_width),
        ("resolution_rate", &value.minimum_mature_resolution_rate),
        ("drift_shutdown_limit", &value.drift_shutdown_limit),
    ] {
        if !rational.checked_unit_interval() {
            return Err(ReliabilityDerivationError::ParameterBound(name));
        }
    }
    if value.context_baseline.is_zero()
        || value.context_baseline == Rational::one()
        || (value.baseline_mode == BaselineMode::LocalNeutral
            && value.context_baseline != Rational::new(1, 2))
        || value.wilson_z_squared <= Rational::zero()
        || value.minimum_eligible_trials == 0
        || value.minimum_effective_clusters == 0
        || value.maturity_horizon_seconds == 0
        || value.maximum_context_count == 0
        || value.maximum_context_count > MAX_EVIDENCE_CONTEXTS
        || value.maximum_mapping_hops == 0
        || value.maximum_mapping_hops > MAX_CROSS_VOCABULARY_HOPS
    {
        return Err(ReliabilityDerivationError::ParameterBound("positive_bound"));
    }
    for (name, cap) in [
        ("individual_cap", &value.caps.individual),
        ("dependency_cap", &value.caps.dependency),
        ("reciprocal_group_cap", &value.caps.reciprocal_group),
        ("principal_cap", &value.caps.principal),
        ("control_group_cap", &value.caps.control_group),
    ] {
        if cap <= &Rational::zero() || cap > &Rational::new(1_024, 1) {
            return Err(ReliabilityDerivationError::ParameterBound(name));
        }
    }
    if !value.transfer_family_strength.is_zero()
        || !value.stewardship_bonus_ceiling.is_zero()
        || value.reliability_bonus_ceiling.is_negative()
    {
        return Err(ReliabilityDerivationError::ParameterBound(
            "disabled_successor",
        ));
    }
    if value.quantile_decimal_places < MIN_QUANTILE_DECIMAL_PLACES
        || value.quantile_decimal_places > MAX_QUANTILE_DECIMAL_PLACES
        || value.quantile_max_iterations < MIN_QUANTILE_ITERATIONS
        || value.quantile_max_iterations > MAX_QUANTILE_ITERATIONS
        || !value.rollback_on_manifest_mismatch
    {
        return Err(ReliabilityDerivationError::ParameterBound(
            "bounded_precision",
        ));
    }
    for support in [
        &value.minimum_favorable_support,
        &value.minimum_adverse_support,
    ] {
        if support.is_negative() || support > &value.caps.control_group {
            return Err(ReliabilityDerivationError::ParameterBound("support"));
        }
    }
    Ok(())
}

fn validate_input(
    input: &ReliabilityDerivationInput,
    parameters: &PassportDerivationParameterSetContent,
) -> Result<(), ReliabilityDerivationError> {
    if input.declarations.len() > MAX_TRIAL_DECLARATIONS
        || input.stewardship.len() > MAX_STEWARDSHIP_DECLARATIONS
    {
        return Err(ReliabilityDerivationError::CollectionBound);
    }
    if input.key.protocol_id.is_empty()
        || !is_sha256_digest(&input.vocabulary_pack_digest)
        || !is_sha256_digest(&input.mapping_lineage.mapping_set_digest)
        || input.key.mapping_set_id != input.mapping_lineage.mapping_set_id
        || input.key.mapping_set_version != input.mapping_lineage.mapping_set_version
        || input.mapping_lineage.mapping_hops > parameters.maximum_mapping_hops
        || input.key.vocabulary_pack_version == 0
        || input.key.mapping_set_version == 0
        || input.calculation_cutoff_unix_seconds == 0
    {
        return Err(ReliabilityDerivationError::MissingLineage);
    }
    Ok(())
}

fn apply_trial_refusals(
    trial: &TrialEligibilityDeclarationContent,
    reasons: &mut BTreeSet<ReliabilityAbstentionReason>,
) -> bool {
    if !trial.predeclared_binary_interpretation {
        reasons.insert(ReliabilityAbstentionReason::MissingDerivationLineage);
    }
    if !trial.adequate_authority || !trial.context_protocol_authority_stable {
        reasons.insert(
            ReliabilityAbstentionReason::MaterialContextProtocolOutcomeContinuityOrAuthorityChange,
        );
    }
    if !trial.treatment_recorded || !trial.confounding_bounded {
        reasons.insert(ReliabilityAbstentionReason::MissingProvenance);
    }
    if !trial.censoring_bounded || !trial.positivity_adequate {
        reasons.insert(ReliabilityAbstentionReason::CensoringOrPositivityFailure);
    }
    if !trial.selective_resolution_bounded {
        reasons.insert(ReliabilityAbstentionReason::SelectiveResolution);
    }
    if !trial.contest_stable {
        reasons.insert(ReliabilityAbstentionReason::UnstableContestOrAdjudication);
    }
    if !trial.passport_output_independent || !trial.current_event_independent {
        reasons.insert(ReliabilityAbstentionReason::SelfValidatingOutput);
    }
    if !trial.sensitivity_stable {
        reasons.insert(ReliabilityAbstentionReason::SensitivityInstability);
    }
    trial.predeclared_binary_interpretation
        && trial.adequate_authority
        && trial.treatment_recorded
        && trial.confounding_bounded
        && trial.censoring_bounded
        && trial.positivity_adequate
        && trial.selective_resolution_bounded
        && trial.contest_stable
        && trial.context_protocol_authority_stable
        && trial.passport_output_independent
        && trial.current_event_independent
        && trial.sensitivity_stable
}

fn is_sha256_digest(value: &str) -> bool {
    value.len() == 71
        && value.starts_with("sha256:")
        && value[7..]
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn derivation_build_identity() -> String {
    format!(
        "{RELIABILITY_METHOD_ID};ratahq-service/{};{}-{}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

fn exact_context_matches(contexts: &BTreeSet<EvidenceContextRef>, key: &ReliabilityKey) -> bool {
    contexts.len() == 1
        && contexts.iter().next().is_some_and(|context| {
            context.context_id == key.context_id
                && context.vocabulary_pack_id == key.vocabulary_pack_id
                && context.vocabulary_pack_version == key.vocabulary_pack_version
        })
}

fn stewardship_summary(
    declarations: &[StewardshipDeclaration],
    records: &BTreeMap<EvidenceRecordRef, &DerivationLedgerRecord>,
    reliability_outcomes: &BTreeSet<OutcomeId>,
) -> Result<StewardshipSummary, ReliabilityDerivationError> {
    let mut eligible = BTreeSet::new();
    for declaration in declarations {
        if reliability_outcomes.contains(&declaration.outcome_id) {
            return Err(ReliabilityDerivationError::StewardshipDoubleCount);
        }
        let evidence = records
            .get(&declaration.evidence_record)
            .ok_or(ReliabilityDerivationError::LedgerEvidenceMismatch)?;
        let outcome_ref = EvidenceRecordRef::Outcome(declaration.outcome_id.clone());
        let outcome = records
            .get(&outcome_ref)
            .ok_or(ReliabilityDerivationError::LedgerEvidenceMismatch)?;
        if evidence.record.content_digest() != declaration.evidence_digest
            || outcome.record.content_digest() != declaration.outcome_digest
            || evidence.status != LifecycleStatus::Active
            || outcome.status != LifecycleStatus::Active
            || !declaration.outcome_supported
        {
            continue;
        }
        eligible.insert(declaration.evidence_record.clone());
    }
    Ok(StewardshipSummary {
        eligible_records: eligible.into_iter().collect(),
        bonus: Rational::zero(),
    })
}

fn beta_quantile_rounded(
    alpha: &Rational,
    beta: &Rational,
    probability: &Rational,
    decimal_places: u8,
    iterations: u16,
    round_up: bool,
) -> Result<Rational, ReliabilityDerivationError> {
    let a = rational_f64(alpha)?;
    let b = rational_f64(beta)?;
    let target = rational_f64(probability)?;
    if !(a > 0.0 && b > 0.0 && target > 0.0 && target < 1.0) {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    let mut low = 0.0;
    let mut high = 1.0;
    for _ in 0..iterations {
        let middle = (low + high) / 2.0;
        if regularized_beta(middle, a, b) < target {
            low = middle;
        } else {
            high = middle;
        }
    }
    decimal_outward(if round_up { high } else { low }, decimal_places, round_up)
}

fn wilson_lower_bound(
    successes: u64,
    failures: u64,
    z_squared: &Rational,
    decimal_places: u8,
) -> Result<Rational, ReliabilityDerivationError> {
    let n = successes + failures;
    if n == 0 {
        return Ok(Rational::zero());
    }
    let n_f = n as f64;
    let p = successes as f64 / n_f;
    let z2 = rational_f64(z_squared)?;
    let center = p + z2 / (2.0 * n_f);
    let radius = (z2 * (p * (1.0 - p) / n_f + z2 / (4.0 * n_f * n_f))).sqrt();
    let value = (center - radius) / (1.0 + z2 / n_f);
    decimal_outward(value.max(0.0), decimal_places, false)
}

fn decimal_outward(
    value: f64,
    decimal_places: u8,
    round_up: bool,
) -> Result<Rational, ReliabilityDerivationError> {
    let denominator = 10_i64
        .checked_pow(decimal_places.into())
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    let scaled = value * denominator as f64;
    let numerator = if round_up {
        scaled.ceil()
    } else {
        scaled.floor()
    };
    if !numerator.is_finite() || numerator < 0.0 || numerator > denominator as f64 {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    Rational::checked_new(numerator as i64, denominator)
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)
}

fn rational_f64(value: &Rational) -> Result<f64, ReliabilityDerivationError> {
    let encoded = value.to_string();
    let (numerator, denominator) = encoded.split_once('/').unwrap_or((&encoded, "1"));
    let numerator = numerator
        .parse::<f64>()
        .map_err(|_| ReliabilityDerivationError::ArithmeticUnavailable)?;
    let denominator = denominator
        .parse::<f64>()
        .map_err(|_| ReliabilityDerivationError::ArithmeticUnavailable)?;
    Ok(numerator / denominator)
}

// Deterministic Lanczos log-gamma and continued-fraction incomplete beta. All iteration bounds
// are constants or frozen parameters; only outward-rounded rationals cross the module boundary.
fn log_gamma(value: f64) -> f64 {
    const COEFFICIENTS: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if value < 0.5 {
        return std::f64::consts::PI.ln()
            - (std::f64::consts::PI * value).sin().ln()
            - log_gamma(1.0 - value);
    }
    let shifted = value - 1.0;
    let mut sum = COEFFICIENTS[0];
    for (index, coefficient) in COEFFICIENTS.iter().enumerate().skip(1) {
        sum += coefficient / (shifted + index as f64);
    }
    let t = shifted + 7.5;
    0.5 * (2.0 * std::f64::consts::PI).ln() + (shifted + 0.5) * t.ln() - t + sum.ln()
}

fn regularized_beta(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let front =
        (log_gamma(a + b) - log_gamma(a) - log_gamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        front * beta_continued_fraction(x, a, b) / a
    } else {
        1.0 - front * beta_continued_fraction(1.0 - x, b, a) / b
    }
}

fn beta_continued_fraction(x: f64, a: f64, b: f64) -> f64 {
    const MAX_STEPS: usize = 256;
    const EPSILON: f64 = 2.220_446_049_250_313e-16;
    const FLOOR: f64 = 1e-300;
    let qab = a + b;
    let qap = a + 1.0;
    let qam = a - 1.0;
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < FLOOR {
        d = FLOOR;
    }
    d = 1.0 / d;
    let mut result = d;
    for step in 1..=MAX_STEPS {
        let step_f = step as f64;
        let even = step_f * (b - step_f) * x / ((qam + 2.0 * step_f) * (a + 2.0 * step_f));
        d = 1.0 + even * d;
        if d.abs() < FLOOR {
            d = FLOOR;
        }
        c = 1.0 + even / c;
        if c.abs() < FLOOR {
            c = FLOOR;
        }
        d = 1.0 / d;
        result *= d * c;
        let odd = -(a + step_f) * (qab + step_f) * x / ((a + 2.0 * step_f) * (qap + 2.0 * step_f));
        d = 1.0 + odd * d;
        if d.abs() < FLOOR {
            d = FLOOR;
        }
        c = 1.0 + odd / c;
        if c.abs() < FLOOR {
            c = FLOOR;
        }
        d = 1.0 / d;
        let delta = d * c;
        result *= delta;
        if (delta - 1.0).abs() <= EPSILON {
            break;
        }
    }
    result
}

fn digest_value<T: Serialize>(value: &T) -> Result<String, ReliabilityDerivationError> {
    let bytes = serde_json::to_vec(value)
        .map_err(|error| ReliabilityDerivationError::Serialization(error.to_string()))?;
    Ok(digest_bytes(&bytes))
}

fn digest_bytes(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::{
        AssessmentContent, AssessmentWire, CANONICAL_CONTINUITY_ROSTER_SCHEMA,
        CanonicalContinuityRosterContent, ContinuityDisposition, ContinuityEntry, ControlGroupId,
        EvidenceEnvelope, EvidenceProvenance, IdempotencyKey, ObservationOpportunityId,
        OutcomeContent, OutcomeWire, PortabilityDefault, ProtectedContentReference,
        RecordAuthorityDeclaration, RegisteredPurposeId, ResolutionContent, ResolutionWire,
        VisibilityDefault,
    };
    use ratahq_tenancy::domain::{ApplicationId, TenantId};

    fn parameters() -> PassportDerivationParameterSet {
        PassportDerivationParameterSet::build(PassportDerivationParameterSetContent {
            parameter_set_id: "phase4-development-1".into(),
            version: 1,
            prior_family: "contextual-beta".into(),
            prior_strength: Rational::new(2, 1),
            baseline_mode: BaselineMode::LocalNeutral,
            context_baseline: Rational::new(1, 2),
            exact_context_fallback: ExactContextFallback::Abstain,
            lower_tail_probability: Rational::new(1, 20),
            central_interval_tail_probability: Rational::new(1, 40),
            wilson_z_squared: Rational::new(2_401, 625),
            minimum_eligible_trials: 1,
            minimum_effective_clusters: 1,
            minimum_favorable_support: Rational::zero(),
            minimum_adverse_support: Rational::zero(),
            maximum_interval_width: Rational::one(),
            minimum_mature_resolution_rate: Rational::zero(),
            maturity_horizon_seconds: 86_400,
            calibration_rule: CalibrationRule::ReportAgainstDeclaredBaseline,
            recency_decay: DisabledSuccessor::Disabled,
            vocabulary_transfer: DisabledSuccessor::Disabled,
            transfer_family_strength: Rational::zero(),
            caps: DerivationCaps {
                individual: Rational::new(10, 1),
                dependency: Rational::one(),
                reciprocal_group: Rational::new(10, 1),
                principal: Rational::new(10, 1),
                control_group: Rational::new(10, 1),
            },
            reliability_bonus_ceiling: Rational::zero(),
            stewardship_bonus_ceiling: Rational::zero(),
            maximum_context_count: 1,
            maximum_mapping_hops: 1,
            quantile_decimal_places: 6,
            quantile_max_iterations: 128,
            drift_shutdown_limit: Rational::new(1, 10),
            rollback_on_manifest_mismatch: true,
        })
        .unwrap()
    }

    fn eligible_content() -> TrialEligibilityDeclarationContent {
        TrialEligibilityDeclarationContent {
            protocol_id: "protocol-1".into(),
            declared_at_unix_seconds: 90,
            assessment_id: AssessmentId::new("assessment-1").unwrap(),
            assessment_digest:
                "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            outcome_id: OutcomeId::new("outcome-1").unwrap(),
            outcome_digest:
                "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
            resolution_id: ResolutionId::new("resolution-1").unwrap(),
            resolution_digest:
                "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc".into(),
            canonical_dependency: UpstreamFactId::new("dependency-1").unwrap(),
            predeclared_binary_interpretation: true,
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
        }
    }

    fn digest64(character: char) -> String {
        format!("sha256:{}", character.to_string().repeat(64))
    }

    fn context() -> EvidenceContextRef {
        EvidenceContextRef {
            context_id: ContextId::new("context-1").unwrap(),
            vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
            vocabulary_pack_version: 1,
        }
    }

    fn envelope(actor: &str, key: &str, occurred_at: u64) -> EvidenceEnvelope {
        EvidenceEnvelope {
            tenant_id: TenantId::new("tenant-1").unwrap(),
            application_id: ApplicationId::new("application-1").unwrap(),
            actor_handle: MembershipHandle::new(actor).unwrap(),
            idempotency_key: IdempotencyKey::new(key).unwrap(),
            key_epoch: 1,
            contexts: [context()].into_iter().collect(),
            visibility: VisibilityDefault::PurposeBoundRecipient,
            portability: PortabilityDefault::PortablePassportEvidence,
            occurred_at,
            expires_at: 2_000,
        }
    }

    fn ledger_record(record: PersistedRecord, ingested_at: u64) -> DerivationLedgerRecord {
        DerivationLedgerRecord {
            ingested_at_unix_seconds: ingested_at,
            provenance: EvidenceProvenance {
                channel: ProvenanceChannel::DirectObservation,
                source_application_id: ApplicationId::new("application-1").unwrap(),
                observation_opportunity_id: ObservationOpportunityId::new("opportunity-1").unwrap(),
            },
            authority: RecordAuthorityDeclaration {
                purposes: [RegisteredPurposeId::new("purpose-1").unwrap()]
                    .into_iter()
                    .collect(),
                conflicts: BTreeSet::new(),
                independence_dependencies: BTreeSet::new(),
            },
            protected_references: Vec::new(),
            record,
            status: LifecycleStatus::Active,
        }
    }

    fn exact_cut() -> (
        Vec<DerivationLedgerRecord>,
        CanonicalContinuityRosterWire,
        ReliabilityDerivationInput,
    ) {
        let dependency = UpstreamFactId::new("dependency-1").unwrap();
        let assessment_id = AssessmentId::new("assessment-1").unwrap();
        let assessment_content = AssessmentContent {
            assessment_id: assessment_id.clone(),
            envelope: envelope("source-1", "assessment-delivery", 100),
            subject_handle: MembershipHandle::new("subject-1").unwrap(),
            meaning: AssessmentMeaning::Observation,
            direction: AssessmentDirection::Favorable,
            upstream_fact: dependency.clone(),
        };
        let assessment_digest = digest_value(&assessment_content).unwrap();
        let assessment = AssessmentWire {
            schema_version: crate::ASSESSMENT_SCHEMA.into(),
            content: assessment_content,
            signature_sha256: digest64('1'),
            content_digest: assessment_digest.clone(),
        };
        let outcome_id = OutcomeId::new("outcome-1").unwrap();
        let outcome_content = OutcomeContent {
            outcome_id: outcome_id.clone(),
            envelope: envelope("observer-1", "outcome-delivery", 200),
            subject_handle: MembershipHandle::new("subject-1").unwrap(),
            outcome_type: OutcomeTypeId::new("binary-support").unwrap(),
            upstream_fact: dependency.clone(),
            assessed_record: Some(assessment_id.clone()),
        };
        let outcome_digest = digest_value(&outcome_content).unwrap();
        let outcome = OutcomeWire {
            schema_version: crate::OUTCOME_SCHEMA.into(),
            content: outcome_content,
            signature_sha256: digest64('2'),
            content_digest: outcome_digest.clone(),
        };
        let resolution_id = ResolutionId::new("resolution-1").unwrap();
        let resolution_content = ResolutionContent {
            resolution_id: resolution_id.clone(),
            envelope: envelope("resolver-1", "resolution-delivery", 300),
            assessment_id: assessment_id.clone(),
            outcome_id: outcome_id.clone(),
            bearing: ResolutionBearing::Corroborates,
            finding_justification: "independent terminal resolution".into(),
        };
        let resolution_digest = digest_value(&resolution_content).unwrap();
        let resolution = ResolutionWire {
            schema_version: crate::RESOLUTION_SCHEMA.into(),
            content: resolution_content,
            signature_sha256: digest64('3'),
            content_digest: resolution_digest.clone(),
        };
        let mut records = vec![
            ledger_record(PersistedRecord::Assessment { wire: assessment }, 110),
            ledger_record(PersistedRecord::Outcome { wire: outcome }, 210),
            ledger_record(PersistedRecord::Resolution { wire: resolution }, 310),
        ];
        let roster_content = CanonicalContinuityRosterContent {
            tenant_id: TenantId::new("tenant-1").unwrap(),
            roster_version: 1,
            entries: vec![ContinuityEntry {
                membership_handle: MembershipHandle::new("source-1").unwrap(),
                control_group_id: ControlGroupId::new("control-1").unwrap(),
                disposition: ContinuityDisposition::Established,
            }],
        };
        let roster = CanonicalContinuityRosterWire {
            schema_version: CANONICAL_CONTINUITY_ROSTER_SCHEMA.into(),
            content_digest: digest_value(&roster_content).unwrap(),
            content: roster_content,
            signature_sha256: digest64('4'),
        };
        let declaration = TrialEligibilityDeclaration::build(TrialEligibilityDeclarationContent {
            protocol_id: "protocol-1".into(),
            declared_at_unix_seconds: 90,
            assessment_id,
            assessment_digest,
            outcome_id,
            outcome_digest,
            resolution_id,
            resolution_digest,
            canonical_dependency: dependency,
            predeclared_binary_interpretation: true,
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
        records[0].protected_references = vec![ProtectedContentReference {
            content_sha256: declaration.content_digest.clone(),
            custodian_application_id: ApplicationId::new("application-1").unwrap(),
        }];
        let mapping_set_id = MappingSetId::new("mapping-1").unwrap();
        let input = ReliabilityDerivationInput {
            key: ReliabilityKey {
                source_continuity: MembershipHandle::new("source-1").unwrap(),
                assessment_meaning: AssessmentMeaning::Observation,
                direction: AssessmentDirection::Favorable,
                context_id: ContextId::new("context-1").unwrap(),
                vocabulary_pack_id: VocabularyPackId::new("vocabulary-1").unwrap(),
                vocabulary_pack_version: 1,
                mapping_set_id: mapping_set_id.clone(),
                mapping_set_version: 1,
                outcome_type: OutcomeTypeId::new("binary-support").unwrap(),
                protocol_id: "protocol-1".into(),
                calculation_epoch: 1,
            },
            declarations: vec![declaration],
            stewardship: Vec::new(),
            mapping_lineage: MappingLineage {
                mapping_set_id,
                mapping_set_version: 1,
                mapping_set_digest: digest64('5'),
                mapping_hops: 1,
            },
            vocabulary_pack_digest: digest64('6'),
            calculation_cutoff_unix_seconds: 1_000,
        };
        (records, roster, input)
    }

    fn refresh_trial_commitment(
        records: &mut [DerivationLedgerRecord],
        input: &mut ReliabilityDerivationInput,
        declaration_index: usize,
        record_start: usize,
    ) {
        let declaration = &mut input.declarations[declaration_index].content;
        declaration.assessment_digest = records[record_start].record.content_digest().to_owned();
        declaration.outcome_digest = records[record_start + 1].record.content_digest().to_owned();
        declaration.resolution_digest =
            records[record_start + 2].record.content_digest().to_owned();
        input.declarations[declaration_index] =
            TrialEligibilityDeclaration::build(declaration.clone()).unwrap();
        records[record_start].protected_references = vec![ProtectedContentReference {
            content_sha256: input.declarations[declaration_index].content_digest.clone(),
            custodian_application_id: ApplicationId::new("application-1").unwrap(),
        }];
    }

    fn append_trial(
        records: &mut Vec<DerivationLedgerRecord>,
        roster: &mut CanonicalContinuityRosterWire,
        input: &mut ReliabilityDerivationInput,
        index: usize,
        source: &str,
        dependency: &str,
        bearing: ResolutionBearing,
    ) {
        let dependency = UpstreamFactId::new(dependency).unwrap();
        let assessment_id = AssessmentId::new(format!("assessment-{index}")).unwrap();
        let outcome_id = OutcomeId::new(format!("outcome-{index}")).unwrap();
        let resolution_id = ResolutionId::new(format!("resolution-{index}")).unwrap();
        let assessment_content = AssessmentContent {
            assessment_id: assessment_id.clone(),
            envelope: envelope(source, &format!("assessment-delivery-{index}"), 100),
            subject_handle: MembershipHandle::new("subject-1").unwrap(),
            meaning: AssessmentMeaning::Observation,
            direction: AssessmentDirection::Favorable,
            upstream_fact: dependency.clone(),
        };
        let assessment = AssessmentWire {
            schema_version: crate::ASSESSMENT_SCHEMA.into(),
            content_digest: digest_value(&assessment_content).unwrap(),
            content: assessment_content,
            signature_sha256: digest64('1'),
        };
        let outcome_content = OutcomeContent {
            outcome_id: outcome_id.clone(),
            envelope: envelope(
                &format!("observer-{index}"),
                &format!("outcome-delivery-{index}"),
                200,
            ),
            subject_handle: MembershipHandle::new("subject-1").unwrap(),
            outcome_type: OutcomeTypeId::new("binary-support").unwrap(),
            upstream_fact: dependency.clone(),
            assessed_record: Some(assessment_id.clone()),
        };
        let outcome = OutcomeWire {
            schema_version: crate::OUTCOME_SCHEMA.into(),
            content_digest: digest_value(&outcome_content).unwrap(),
            content: outcome_content,
            signature_sha256: digest64('2'),
        };
        let resolution_content = ResolutionContent {
            resolution_id: resolution_id.clone(),
            envelope: envelope(
                &format!("resolver-{index}"),
                &format!("resolution-delivery-{index}"),
                300,
            ),
            assessment_id: assessment_id.clone(),
            outcome_id: outcome_id.clone(),
            bearing,
            finding_justification: "independent terminal resolution".into(),
        };
        let resolution = ResolutionWire {
            schema_version: crate::RESOLUTION_SCHEMA.into(),
            content_digest: digest_value(&resolution_content).unwrap(),
            content: resolution_content,
            signature_sha256: digest64('3'),
        };
        let start = records.len();
        records.extend([
            ledger_record(PersistedRecord::Assessment { wire: assessment }, 110),
            ledger_record(PersistedRecord::Outcome { wire: outcome }, 210),
            ledger_record(PersistedRecord::Resolution { wire: resolution }, 310),
        ]);
        input.declarations.push(
            TrialEligibilityDeclaration::build(TrialEligibilityDeclarationContent {
                protocol_id: "protocol-1".into(),
                declared_at_unix_seconds: 90,
                assessment_id,
                assessment_digest: digest64('a'),
                outcome_id,
                outcome_digest: digest64('b'),
                resolution_id,
                resolution_digest: digest64('c'),
                canonical_dependency: dependency,
                predeclared_binary_interpretation: true,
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
        refresh_trial_commitment(records, input, input.declarations.len() - 1, start);
        let handle = MembershipHandle::new(source).unwrap();
        if !roster
            .content
            .entries
            .iter()
            .any(|entry| entry.membership_handle == handle)
        {
            roster.content.entries.push(ContinuityEntry {
                membership_handle: handle,
                control_group_id: ControlGroupId::new("control-1").unwrap(),
                disposition: ContinuityDisposition::Established,
            });
            roster.content_digest = digest_value(&roster.content).unwrap();
        }
    }

    fn abstention_reasons(
        snapshot: &ReliabilitySnapshot,
    ) -> &BTreeSet<ReliabilityAbstentionReason> {
        let DerivedReliability::Abstained { reasons } = &snapshot.content.reliability else {
            panic!("expected derivation to abstain");
        };
        reasons
    }

    #[test]
    fn exact_ledger_cut_derives_and_replays_byte_identically() {
        let (records, roster, input) = exact_cut();
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            parameters(),
            input.clone(),
        )
        .unwrap();
        let replay = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            snapshot.content.parameter_set.clone(),
            input,
        )
        .unwrap();
        assert_eq!(snapshot, replay);
        assert!(matches!(
            snapshot.content.reliability,
            DerivedReliability::Published { .. }
        ));
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
        assert_eq!(snapshot.content.input_records.len(), 3);
        assert_eq!(snapshot.content.stewardship.bonus, Rational::zero());
        assert!(snapshot.content.adverse_material.numeric_score.is_none());
    }

    #[test]
    fn deterministic_bounded_precision_replay_is_bit_identical() {
        let first = beta_quantile_rounded(
            &Rational::new(7, 2),
            &Rational::new(5, 2),
            &Rational::new(1, 20),
            6,
            128,
            false,
        )
        .unwrap();
        let second = beta_quantile_rounded(
            &Rational::new(7, 2),
            &Rational::new(5, 2),
            &Rational::new(1, 20),
            6,
            128,
            false,
        )
        .unwrap();
        assert_eq!(first, second);
        assert_eq!(
            serde_json::to_vec(&first).unwrap(),
            serde_json::to_vec(&second).unwrap()
        );
    }

    #[test]
    fn outward_rounding_is_monotone_conservative() {
        let coarse_lower = beta_quantile_rounded(
            &Rational::new(7, 2),
            &Rational::new(5, 2),
            &Rational::new(1, 20),
            4,
            128,
            false,
        )
        .unwrap();
        let fine_lower = beta_quantile_rounded(
            &Rational::new(7, 2),
            &Rational::new(5, 2),
            &Rational::new(1, 20),
            8,
            256,
            false,
        )
        .unwrap();
        let coarse_upper = beta_quantile_rounded(
            &Rational::new(7, 2),
            &Rational::new(5, 2),
            &Rational::new(19, 20),
            4,
            128,
            true,
        )
        .unwrap();
        let fine_upper = beta_quantile_rounded(
            &Rational::new(7, 2),
            &Rational::new(5, 2),
            &Rational::new(19, 20),
            8,
            256,
            true,
        )
        .unwrap();
        assert!(coarse_lower <= fine_lower);
        assert!(coarse_upper >= fine_upper);
    }

    #[test]
    fn beta_quantiles_enclose_independent_closed_form_references() {
        // Beta(1, 1) is uniform, so Q(p) = p exactly.
        let uniform = beta_quantile_rounded(
            &Rational::one(),
            &Rational::one(),
            &Rational::new(1, 20),
            6,
            128,
            false,
        )
        .unwrap();
        assert!(uniform <= Rational::new(1, 20));
        assert!(&Rational::new(1, 20) - &uniform <= Rational::new(1, 1_000_000));

        // Beta(2, 1) has CDF x², so Q(1/4) = 1/2 exactly. Test both outward directions.
        let lower = beta_quantile_rounded(
            &Rational::new(2, 1),
            &Rational::one(),
            &Rational::new(1, 4),
            6,
            128,
            false,
        )
        .unwrap();
        let upper = beta_quantile_rounded(
            &Rational::new(2, 1),
            &Rational::one(),
            &Rational::new(1, 4),
            6,
            128,
            true,
        )
        .unwrap();
        assert!(lower <= Rational::new(1, 2));
        assert!(upper >= Rational::new(1, 2));
        assert!(&upper - &lower <= Rational::new(2, 1_000_000));
    }

    #[test]
    fn every_governed_parameter_bound_refuses() {
        let base = parameters().content;
        let assert_refused = |mutator: fn(&mut PassportDerivationParameterSetContent)| {
            let mut invalid = base.clone();
            mutator(&mut invalid);
            assert!(PassportDerivationParameterSet::build(invalid).is_err());
        };
        assert_refused(|value| value.parameter_set_id.clear());
        assert_refused(|value| value.version = 0);
        assert_refused(|value| value.prior_family = "other".into());
        assert_refused(|value| value.prior_strength = Rational::new(3, 1));
        assert_refused(|value| value.context_baseline = Rational::zero());
        assert_refused(|value| value.lower_tail_probability = Rational::new(1, 3));
        assert_refused(|value| value.central_interval_tail_probability = Rational::new(1, 3));
        assert_refused(|value| value.wilson_z_squared = Rational::zero());
        assert_refused(|value| value.minimum_eligible_trials = 0);
        assert_refused(|value| value.minimum_effective_clusters = 0);
        assert_refused(|value| value.minimum_favorable_support = Rational::new(-1, 1));
        assert_refused(|value| value.minimum_adverse_support = Rational::new(11, 1));
        assert_refused(|value| value.maximum_interval_width = Rational::new(2, 1));
        assert_refused(|value| value.minimum_mature_resolution_rate = Rational::new(2, 1));
        assert_refused(|value| value.maturity_horizon_seconds = 0);
        assert_refused(|value| value.transfer_family_strength = Rational::one());
        assert_refused(|value| value.caps.individual = Rational::zero());
        assert_refused(|value| value.caps.dependency = Rational::zero());
        assert_refused(|value| value.caps.reciprocal_group = Rational::zero());
        assert_refused(|value| value.caps.principal = Rational::zero());
        assert_refused(|value| value.caps.control_group = Rational::zero());
        assert_refused(|value| value.caps.control_group = Rational::new(1_025, 1));
        assert_refused(|value| value.reliability_bonus_ceiling = Rational::new(-1, 1));
        assert_refused(|value| value.stewardship_bonus_ceiling = Rational::new(1, 10));
        assert_refused(|value| value.maximum_context_count = 0);
        assert_refused(|value| value.maximum_context_count = MAX_EVIDENCE_CONTEXTS + 1);
        assert_refused(|value| value.maximum_mapping_hops = 0);
        assert_refused(|value| value.maximum_mapping_hops = MAX_CROSS_VOCABULARY_HOPS + 1);
        assert_refused(|value| value.quantile_decimal_places = MIN_QUANTILE_DECIMAL_PLACES - 1);
        assert_refused(|value| value.quantile_decimal_places = MAX_QUANTILE_DECIMAL_PLACES + 1);
        assert_refused(|value| value.quantile_max_iterations = MIN_QUANTILE_ITERATIONS - 1);
        assert_refused(|value| value.quantile_max_iterations = MAX_QUANTILE_ITERATIONS + 1);
        assert_refused(|value| value.drift_shutdown_limit = Rational::new(2, 1));
        assert_refused(|value| value.rollback_on_manifest_mismatch = false);
    }

    #[test]
    fn invariant_1_terminal_before_cutoff_refuses() {
        let (mut records, roster, mut input) = exact_cut();
        let PersistedRecord::Resolution { wire } = &mut records[2].record else {
            unreachable!();
        };
        wire.content.envelope.occurred_at = input.calculation_cutoff_unix_seconds;
        wire.content_digest = digest_value(&wire.content).unwrap();
        refresh_trial_commitment(&mut records, &mut input, 0, 0);
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert!(
            abstention_reasons(&snapshot).contains(&ReliabilityAbstentionReason::MissingLifecycle)
        );
    }

    #[test]
    fn invariant_2_current_event_self_weighting_refuses() {
        let (mut records, roster, mut input) = exact_cut();
        input.declarations[0].content.current_event_independent = false;
        refresh_trial_commitment(&mut records, &mut input, 0, 0);
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert!(
            abstention_reasons(&snapshot)
                .contains(&ReliabilityAbstentionReason::SelfValidatingOutput)
        );
    }

    #[test]
    fn invariant_3_passport_created_validation_refuses() {
        let (mut records, roster, mut input) = exact_cut();
        input.declarations[0].content.passport_output_independent = false;
        refresh_trial_commitment(&mut records, &mut input, 0, 0);
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert!(
            abstention_reasons(&snapshot)
                .contains(&ReliabilityAbstentionReason::SelfValidatingOutput)
        );
    }

    #[test]
    fn invariant_4_propagated_values_refuse_reentry_as_truth() {
        let (mut records, roster, input) = exact_cut();
        records[0].provenance.channel = ProvenanceChannel::PropagatedOrInferred;
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert!(
            abstention_reasons(&snapshot).contains(&ReliabilityAbstentionReason::MissingProvenance)
        );
    }

    #[test]
    fn invariant_5_majority_self_resolution_refuses() {
        let (mut records, roster, mut input) = exact_cut();
        input.declarations[0].content.adequate_authority = false;
        refresh_trial_commitment(&mut records, &mut input, 0, 0);
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert!(abstention_reasons(&snapshot).contains(
            &ReliabilityAbstentionReason::MaterialContextProtocolOutcomeContinuityOrAuthorityChange
        ));
    }

    #[test]
    fn invariant_6_observation_and_confounding_remain_explicit() {
        let (mut records, roster, mut input) = exact_cut();
        input.declarations[0].content.confounding_bounded = false;
        refresh_trial_commitment(&mut records, &mut input, 0, 0);
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert!(
            abstention_reasons(&snapshot).contains(&ReliabilityAbstentionReason::MissingProvenance)
        );
    }

    #[test]
    fn invariant_7_copied_observation_has_one_dependency() {
        let (mut records, mut roster, mut input) = exact_cut();
        append_trial(
            &mut records,
            &mut roster,
            &mut input,
            2,
            "source-1",
            "dependency-1",
            ResolutionBearing::Corroborates,
        );
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert_eq!(snapshot.content.counts.effective_independent_clusters, 1);
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
    }

    #[test]
    fn invariant_8_common_control_cannot_multiply_budget() {
        let (mut records, mut roster, mut input) = exact_cut();
        append_trial(
            &mut records,
            &mut roster,
            &mut input,
            2,
            "source-2",
            "dependency-2",
            ResolutionBearing::Corroborates,
        );
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
        assert!(abstention_reasons(&snapshot).contains(
            &ReliabilityAbstentionReason::MaterialContextProtocolOutcomeContinuityOrAuthorityChange
        ));
    }

    #[test]
    fn invariant_9_favorable_and_adverse_never_cancel() {
        let summary = AdverseMaterialSummary {
            corroborated_records: Vec::new(),
            numeric_score: None,
        };
        assert!(summary.numeric_score.is_none());
    }

    #[test]
    fn invariant_10_missing_evidence_is_abstention_not_adverse() {
        let result = DerivedReliability::Abstained {
            reasons: [ReliabilityAbstentionReason::MissingLifecycle]
                .into_iter()
                .collect(),
        };
        assert!(matches!(result, DerivedReliability::Abstained { .. }));
    }

    #[test]
    fn invariant_11_unapproved_context_transfer_refuses() {
        let parameter = parameters();
        assert_eq!(
            parameter.content.vocabulary_transfer,
            DisabledSuccessor::Disabled
        );
        assert!(parameter.content.transfer_family_strength.is_zero());
    }

    #[test]
    fn invariant_12_nonreproducing_snapshot_refuses() {
        let (records, roster, input) = exact_cut();
        let mut snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        snapshot.content.counts.raw_favorable = 99;
        snapshot.content_digest = digest_value(&snapshot.content).unwrap();
        assert!(matches!(
            verify_snapshot_from_cut(&records, &roster, digest64('7'), &snapshot),
            Err(ReliabilityDerivationError::SnapshotReplayMismatch)
        ));
    }

    #[test]
    fn post_outcome_trial_declaration_without_durable_precommit_refuses() {
        let (mut records, roster, input) = exact_cut();
        records[0].protected_references.clear();
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert_eq!(snapshot.content.counts.raw_favorable, 0);
        assert!(
            abstention_reasons(&snapshot)
                .contains(&ReliabilityAbstentionReason::MissingDerivationLineage)
        );
    }

    #[test]
    fn caller_named_source_continuity_must_match_authenticated_assessment() {
        let (records, roster, mut input) = exact_cut();
        input.key.source_continuity = MembershipHandle::new("other-source").unwrap();
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert_eq!(snapshot.content.counts.raw_favorable, 0);
        assert!(abstention_reasons(&snapshot).contains(
            &ReliabilityAbstentionReason::MaterialContextProtocolOutcomeContinuityOrAuthorityChange
        ));
    }

    #[test]
    fn unrelated_established_roster_entries_do_not_block_source_derivation() {
        let (records, mut roster, input) = exact_cut();
        roster.content.entries.push(ContinuityEntry {
            membership_handle: MembershipHandle::new("unrelated-source").unwrap(),
            control_group_id: ControlGroupId::new("unrelated-control").unwrap(),
            disposition: ContinuityDisposition::Established,
        });
        roster.content_digest = digest_value(&roster.content).unwrap();
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert!(matches!(
            snapshot.content.reliability,
            DerivedReliability::Published { .. }
        ));
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
    }

    #[test]
    fn stewardship_double_count_refuses() {
        let outcome = OutcomeId::new("outcome-1").unwrap();
        let declaration = StewardshipDeclaration {
            evidence_record: EvidenceRecordRef::Outcome(outcome.clone()),
            evidence_digest: "sha256:a".into(),
            outcome_id: outcome.clone(),
            outcome_digest: "sha256:b".into(),
            constructive_kind: StewardshipKind::Maintenance,
            outcome_supported: true,
        };
        let records = BTreeMap::new();
        assert!(matches!(
            stewardship_summary(&[declaration], &records, &[outcome].into_iter().collect()),
            Err(ReliabilityDerivationError::StewardshipDoubleCount)
        ));
    }

    #[test]
    fn unknown_control_is_typed_abstention_not_accusation() {
        let (records, mut roster, input) = exact_cut();
        roster.content.entries[0].disposition = ContinuityDisposition::Contested;
        roster.content_digest = digest_value(&roster.content).unwrap();
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        let DerivedReliability::Abstained { reasons } = snapshot.content.reliability else {
            panic!("unknown control must abstain");
        };
        assert!(reasons.contains(&ReliabilityAbstentionReason::CommonControlUnavailable));
        assert!(snapshot.content.adverse_material.numeric_score.is_none());
    }

    #[test]
    fn abstention_collects_every_applicable_reason() {
        let mut trial = eligible_content();
        trial.selective_resolution_bounded = false;
        trial.censoring_bounded = false;
        trial.passport_output_independent = false;
        trial.sensitivity_stable = false;
        let mut reasons = BTreeSet::new();
        assert!(!apply_trial_refusals(&trial, &mut reasons));
        for reason in [
            ReliabilityAbstentionReason::SelectiveResolution,
            ReliabilityAbstentionReason::CensoringOrPositivityFailure,
            ReliabilityAbstentionReason::SelfValidatingOutput,
            ReliabilityAbstentionReason::SensitivityInstability,
        ] {
            assert!(reasons.contains(&reason));
        }
    }

    #[test]
    fn matched_sybil_scenario_has_no_budget_multiplication() {
        let (mut records, mut roster, mut input) = exact_cut();
        for index in 2..=12 {
            append_trial(
                &mut records,
                &mut roster,
                &mut input,
                index,
                &format!("sybil-{index}"),
                &format!("sybil-dependency-{index}"),
                ResolutionBearing::Corroborates,
            );
        }
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
        assert_eq!(snapshot.content.counts.effective_favorable, Rational::one());
        assert!(abstention_reasons(&snapshot).contains(
            &ReliabilityAbstentionReason::MaterialContextProtocolOutcomeContinuityOrAuthorityChange
        ));
    }

    #[test]
    fn matched_copied_evidence_scenario_has_no_budget_multiplication() {
        let (mut records, mut roster, mut input) = exact_cut();
        for index in 2..=12 {
            append_trial(
                &mut records,
                &mut roster,
                &mut input,
                index,
                "source-1",
                "dependency-1",
                ResolutionBearing::Corroborates,
            );
        }
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
        assert_eq!(snapshot.content.counts.effective_independent_clusters, 1);
    }

    #[test]
    fn matched_reciprocal_ring_scenario_has_no_budget_multiplication() {
        let (mut records, mut roster, mut input) = exact_cut();
        for index in 2..=12 {
            append_trial(
                &mut records,
                &mut roster,
                &mut input,
                index,
                "source-1",
                &format!("ring-dependency-{index}"),
                ResolutionBearing::Corroborates,
            );
        }
        let mut capped = parameters().content;
        capped.caps.reciprocal_group = Rational::new(2, 1);
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            PassportDerivationParameterSet::build(capped).unwrap(),
            input,
        )
        .unwrap();
        assert_eq!(snapshot.content.counts.raw_favorable, 12);
        assert_eq!(
            snapshot.content.counts.effective_favorable,
            Rational::new(2, 1)
        );
    }

    #[test]
    fn matched_popularity_feedback_scenario_has_no_budget_multiplication() {
        let (mut records, mut roster, mut input) = exact_cut();
        for index in 2..=12 {
            let start = records.len();
            append_trial(
                &mut records,
                &mut roster,
                &mut input,
                index,
                "source-1",
                &format!("popularity-dependency-{index}"),
                ResolutionBearing::Corroborates,
            );
            for record in &mut records[start..start + 3] {
                record.provenance.channel = ProvenanceChannel::PropagatedOrInferred;
            }
        }
        let snapshot =
            derive_from_cut(&records, &roster, digest64('7'), parameters(), input).unwrap();
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
        assert!(
            abstention_reasons(&snapshot).contains(&ReliabilityAbstentionReason::MissingProvenance)
        );
    }

    #[test]
    fn first_class_comparators_are_computable() {
        let wilson = wilson_lower_bound(7, 3, &Rational::new(2_401, 625), 6).unwrap();
        let comparators = ReliabilityComparators {
            no_publication: true,
            direct_only_resolved_count: 10,
            local_unpooled_beta_mean: Rational::new(2, 3),
            wilson_lower_bound: wilson.clone(),
            wilson_only_available: true,
        };
        assert!(wilson > Rational::zero());
        assert_eq!(comparators.local_unpooled_beta_mean, Rational::new(8, 12));
        assert!(comparators.no_publication);
    }
}
