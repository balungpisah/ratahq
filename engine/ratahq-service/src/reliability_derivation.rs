//! Additive Contextual Passport Phase 4 reliability derivation, wire schema v3.
//!
//! This module reads authenticated Phase 3 evidence and emits only in-memory, reproducible
//! snapshots. It has no API, store, projection, or production activation path.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_canonical::{is_sha256_digest, sha256_digest};
use ratahq_engine::Rational;
use ratahq_tenancy::domain::ApplicationId;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    context_contracts::{ContextId, MAX_CROSS_VOCABULARY_HOPS, MappingSetId, VocabularyPackId},
    evidence_contracts::{
        AssessmentDirection, AssessmentId, AssessmentMeaning, EvidenceContextRef,
        EvidenceRecordRef, LifecycleStatus, MembershipHandle, OutcomeId, OutcomeTypeId,
        ResolutionBearing, ResolutionId, ResolutionWire, UpstreamFactId,
    },
    evidence_persistence::{
        AuthenticatedDerivationCut, CanonicalContinuityRosterWire, DerivationLedgerRecord,
        EvidencePersistenceError, PersistedRecord, ProvenanceChannel, derivation_control_group_id,
    },
};

pub const PASSPORT_DERIVATION_PARAMETER_SCHEMA: &str = "ratahq-passport-derivation-parameters/3";
pub const RELIABILITY_SNAPSHOT_SCHEMA: &str = "ratahq-reliability-snapshot/3";
pub const TRIAL_ELIGIBILITY_DECLARATION_SCHEMA: &str = "ratahq-trial-eligibility-declaration/3";
pub const RELIABILITY_METHOD_ID: &str = "contextual-beta-conservative/3";
pub const MAX_TRIAL_DECLARATIONS: usize = 1_024;
pub const MIN_QUANTILE_DECIMAL_PLACES: u8 = 4;
pub const MAX_QUANTILE_DECIMAL_PLACES: u8 = 9;
pub const MIN_QUANTILE_ITERATIONS: u16 = 64;
pub const MAX_QUANTILE_ITERATIONS: u16 = 512;
/// Extra decimal places for certified integer-square-root brackets. Chosen so a 9-place
/// outward rounding still has a proven remainder strictly inside the last displayed digit.
const CERTIFIED_SQRT_EXTRA_PLACES: u8 = 12;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BaselineMode {
    LocalNeutral,
    DocumentedContext,
    /// Refused by parameter schema v3: no other-source population is supplied, so this is
    /// not a distinct implemented baseline.
    LeaveOneSourceOut,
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
    pub lower_tail_probability: Rational,
    pub central_interval_tail_probability: Rational,
    pub wilson_z_squared: Rational,
    pub minimum_eligible_trials: u64,
    pub minimum_effective_clusters: u64,
    pub minimum_favorable_support: Rational,
    pub minimum_adverse_support: Rational,
    pub maximum_interval_width: Rational,
    pub minimum_mature_resolution_rate: Rational,
    pub caps: DerivationCaps,
    pub reliability_bonus_ceiling: Rational,
    pub stewardship_bonus_ceiling: Rational,
    pub maximum_mapping_hops: usize,
    pub quantile_decimal_places: u8,
    pub quantile_max_iterations: u16,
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
    pub source_continuity: MembershipHandle,
    pub assessment_meaning: AssessmentMeaning,
    pub direction: AssessmentDirection,
    pub context: EvidenceContextRef,
    pub mapping_set_id: MappingSetId,
    pub mapping_set_version: u64,
    pub outcome_type: OutcomeTypeId,
    pub assessment_id: AssessmentId,
    pub assessment_digest: String,
    /// Later binding only. Not part of the prospective registration digest.
    pub outcome_id: OutcomeId,
    /// Later binding of authenticated outcome content. Empty means unbound. Not part of the
    /// prospective registration digest.
    pub outcome_digest: String,
    /// Later binding only. Not part of the prospective registration digest.
    pub resolution_id: ResolutionId,
    /// Later binding of authenticated resolution content. Empty means unbound. Not part of the
    /// prospective registration digest.
    pub resolution_digest: String,
    pub canonical_dependency: UpstreamFactId,
    /// `true` freezes the only supported interpretation: corroborates is favorable,
    /// contradicts is unfavorable, and inconclusive contributes no support.
    pub predeclared_binary_interpretation: bool,
    /// A unit becomes mature at assessment occurrence plus this pre-outcome duration.
    pub maturity_horizon_seconds: u64,
    /// The supported censoring rule counts every eligible mature unresolved unit in the same
    /// coverage denominator as resolved units.
    pub mature_unresolved_trials_count_toward_coverage: bool,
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
        let content_digest = registration_digest(&content)?;
        Ok(Self {
            schema_version: TRIAL_ELIGIBILITY_DECLARATION_SCHEMA.to_owned(),
            content,
            content_digest,
        })
    }

    fn validate_digest(&self) -> Result<(), ReliabilityDerivationError> {
        if self.schema_version != TRIAL_ELIGIBILITY_DECLARATION_SCHEMA
            || self.content_digest != registration_digest(&self.content)?
            || self.content.protocol_id.is_empty()
            || self.content.declared_at_unix_seconds == 0
            || self.content.mapping_set_version == 0
            || self.content.maturity_horizon_seconds == 0
            || !self.content.mature_unresolved_trials_count_toward_coverage
            || !is_sha256_digest(&self.content.assessment_digest)
        {
            return Err(ReliabilityDerivationError::TrialDeclarationRefused);
        }
        let outcome_bound = !self.content.outcome_digest.is_empty();
        let resolution_bound = !self.content.resolution_digest.is_empty();
        if outcome_bound != resolution_bound
            || (outcome_bound && !is_sha256_digest(&self.content.outcome_digest))
            || (resolution_bound && !is_sha256_digest(&self.content.resolution_digest))
        {
            return Err(ReliabilityDerivationError::TrialDeclarationRefused);
        }
        Ok(())
    }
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
    /// Absolute distance from the declared prior baseline, not empirical calibration error.
    pub baseline_distance_from_prior: Rational,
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
    #[error("a snapshot does not reproduce exactly")]
    SnapshotReplayMismatch,
    #[error("bounded arithmetic could not produce an encodable conservative result")]
    ArithmeticUnavailable,
    #[error(transparent)]
    Persistence(#[from] EvidencePersistenceError),
    #[error("serialization failed: {0}")]
    Serialization(String),
}

/// Derive an in-memory snapshot from an already-authenticated derivation cut.
pub(crate) fn derive_reliability_snapshot_from_cut(
    cut: &AuthenticatedDerivationCut,
    application: &ApplicationId,
    parameters: PassportDerivationParameterSet,
    input: ReliabilityDerivationInput,
) -> Result<ReliabilitySnapshot, ReliabilityDerivationError> {
    let parameters = PassportDerivationParameterSet::admit(parameters)?;
    let roster = cut
        .roster
        .as_ref()
        .ok_or(ReliabilityDerivationError::MissingLineage)?;
    derive_from_cut(
        &cut.records,
        roster,
        cut.manifest_digest.clone(),
        application,
        parameters,
        input,
    )
}

/// Cheap, durable-independent shape check: schema, outer digest, and the embedded parameter
/// set must re-admit and equal the governed set exactly. A snapshot whose carried parameters
/// were substituted (forged ceiling, relaxed bounds) fails here before any ledger read.
fn snapshot_shape_ok(
    snapshot: &ReliabilitySnapshot,
    parameters: &PassportDerivationParameterSet,
) -> bool {
    if snapshot.schema_version != RELIABILITY_SNAPSHOT_SCHEMA
        || snapshot.content.parameter_set_digest != parameters.content_digest
    {
        return false;
    }
    let Ok(content_digest) = digest_value(&snapshot.content) else {
        return false;
    };
    if snapshot.content_digest != content_digest {
        return false;
    }
    PassportDerivationParameterSet::admit(snapshot.content.parameter_set.clone())
        .map(|admitted| admitted == *parameters)
        .unwrap_or(false)
}

/// Verify byte-for-byte replay of the snapshot's declared inputs over one cut. `parameters` is
/// the governed set for the workload; the snapshot's embedded set is checked against it first.
pub(crate) fn verify_snapshot_from_cut(
    records: &[DerivationLedgerRecord],
    roster: &CanonicalContinuityRosterWire,
    manifest_digest: String,
    application: &ApplicationId,
    snapshot: &ReliabilitySnapshot,
    parameters: &PassportDerivationParameterSet,
) -> Result<(), ReliabilityDerivationError> {
    if !snapshot_shape_ok(snapshot, parameters) {
        return Err(ReliabilityDerivationError::SnapshotReplayMismatch);
    }
    // Replay under the governed parameters, not the set the snapshot carries: only a
    // byte-identical reproduction under governed authority verifies.
    let replayed = derive_from_cut(
        records,
        roster,
        manifest_digest,
        application,
        parameters.clone(),
        snapshot.content.replay_input.clone(),
    )?;
    if replayed != *snapshot {
        return Err(ReliabilityDerivationError::SnapshotReplayMismatch);
    }
    Ok(())
}

/// The terminal resolution of each resolved assessment at `cutoff`: an Active resolution that
/// occurred before the cutoff and was ingested by it. A missing key means unresolved; `None`
/// marks several qualifying resolutions, so a caller cannot erase a durable binding or choose
/// one favorable resolution from an ambiguous set. The trust evidence mapping has its own,
/// governed verification rule (`crate::trust_evidence`).
pub(crate) fn terminal_resolutions<'a>(
    records: impl IntoIterator<Item = &'a DerivationLedgerRecord>,
    cutoff: u64,
) -> BTreeMap<&'a AssessmentId, Option<&'a ResolutionWire>> {
    let mut resolutions: BTreeMap<&AssessmentId, Option<&ResolutionWire>> = BTreeMap::new();
    for record in records {
        if let PersistedRecord::Resolution { wire } = &record.record
            && record.status == LifecycleStatus::Active
            && wire.content.envelope.occurred_at < cutoff
            && record.ingested_at_unix_seconds <= cutoff
        {
            resolutions
                .entry(&wire.content.assessment_id)
                .and_modify(|resolution| *resolution = None)
                .or_insert(Some(wire));
        }
    }
    resolutions
}

struct DeclaredTrial {
    facts: BTreeSet<UpstreamFactId>,
    matures_at_unix_seconds: u64,
    source_control: String,
    resolver_control: Option<String>,
    outcome_control: Option<String>,
    independence_complete: bool,
    bearing: Option<ResolutionBearing>,
    resolution_ref: Option<EvidenceRecordRef>,
}

struct CollapsedUnit {
    matures_at_unix_seconds: u64,
    source_control: String,
    resolver_controls: BTreeSet<String>,
    outcome_controls: BTreeSet<String>,
    independence_complete: bool,
    bearing: Option<ResolutionBearing>,
    resolution_refs: BTreeSet<EvidenceRecordRef>,
    representative_facts: BTreeSet<UpstreamFactId>,
}

fn derive_from_cut(
    records: &[DerivationLedgerRecord],
    roster: &CanonicalContinuityRosterWire,
    manifest_digest: String,
    application: &ApplicationId,
    parameters: PassportDerivationParameterSet,
    input: ReliabilityDerivationInput,
) -> Result<ReliabilitySnapshot, ReliabilityDerivationError> {
    validate_input(&input, &parameters.content)?;
    // Cross-application isolation is a read bound, not a row check: records whose envelope
    // names another application are inadmissible as evidence for this derivation even when
    // they authenticate under the same tenant's keys.
    let record_index: BTreeMap<EvidenceRecordRef, &DerivationLedgerRecord> = records
        .iter()
        .filter(|record| record.record.envelope().application_id == *application)
        .map(|record| (record.record.record_ref(), record))
        .collect();
    let active_resolutions = terminal_resolutions(
        record_index.values().copied(),
        input.calculation_cutoff_unix_seconds,
    );
    let source_control_group =
        match derivation_control_group_id(roster, &input.key.source_continuity) {
            Ok(group) => Some(group.as_str().to_owned()),
            Err(EvidencePersistenceError::ContinuityUnavailable) => None,
            Err(error) => return Err(error.into()),
        };

    let mut applicable_reasons = BTreeSet::new();
    if source_control_group.is_none() {
        applicable_reasons.insert(ReliabilityAbstentionReason::CommonControlUnavailable);
    }
    let mut lineages = BTreeSet::new();
    let mut declared = Vec::new();

    for declaration in &input.declarations {
        if !declaration_matches_key(&declaration.content, &input.key) {
            continue;
        }
        declaration.validate_digest()?;
        let content = &declaration.content;
        if let Some(resolution) = active_resolutions.get(&content.assessment_id)
            && !resolution.is_some_and(|wire| {
                trial_is_bound(content) && content.resolution_id == wire.content.resolution_id
            })
        {
            return Err(ReliabilityDerivationError::TrialDeclarationRefused);
        }
        if let Some(trial) = collect_declared_trial(
            declaration,
            &record_index,
            roster,
            &input,
            source_control_group.as_deref(),
            &mut applicable_reasons,
            &mut lineages,
        )? {
            declared.push(trial);
        }
    }

    // A10: the declaration set must provably cover the durable population, never just the
    // caller's selection. Every assessment in this application-filtered cut whose authenticated
    // coordinates could register a trial for `input.key` carries the declaration digests it
    // precommitted in `protected_references`; each referenced digest must be explained by a
    // supplied declaration whose registration digest recomputes to the referenced value AND
    // whose content provably binds this exact assessment (identifier, content digest,
    // dependency, and key coordinates). A bare digest cannot recover the withheld
    // declaration's protocol, horizon, or bearing — fabricating that content is forbidden —
    // and a digest naming an unrelated declaration explains nothing. Any unexplained durable
    // commitment refuses the derivation outright: omitting an admitted mature-unresolved or
    // adverse trial, or any required commitment, can never produce a result.
    let key_context = EvidenceContextRef {
        context_id: input.key.context_id.clone(),
        vocabulary_pack_id: input.key.vocabulary_pack_id.clone(),
        vocabulary_pack_version: input.key.vocabulary_pack_version,
    };
    for record in record_index.values() {
        let PersistedRecord::Assessment { wire: assessment } = &record.record else {
            continue;
        };
        let content = &assessment.content;
        let in_scope = content.envelope.actor_handle == input.key.source_continuity
            && content.meaning == input.key.assessment_meaning
            && content.direction == input.key.direction
            && content.envelope.contexts.len() == 1
            && content.envelope.contexts.contains(&key_context);
        if !in_scope {
            continue;
        }
        for reference in &record.protected_references {
            let explained = input.declarations.iter().any(|declaration| {
                declaration.schema_version == TRIAL_ELIGIBILITY_DECLARATION_SCHEMA
                    && declaration.content_digest == reference.content_sha256
                    && registration_digest(&declaration.content)
                        .map(|digest| digest == declaration.content_digest)
                        .unwrap_or(false)
                    && declaration.content.assessment_id == content.assessment_id
                    && declaration.content.assessment_digest == record.record.content_digest()
                    && declaration.content.canonical_dependency == content.upstream_fact
                    && declaration.content.source_continuity == content.envelope.actor_handle
                    && declaration.content.assessment_meaning == content.meaning
                    && declaration.content.direction == content.direction
                    && declaration.content.context == key_context
            });
            if !explained {
                return Err(ReliabilityDerivationError::TrialDeclarationRefused);
            }
        }
    }

    let units = collapse_declared_units(&declared, &mut applicable_reasons);
    let mut adverse_records = BTreeSet::new();
    let mut known_controls = BTreeSet::new();
    if let Some(source_control) = &source_control_group {
        known_controls.insert(source_control.clone());
    }

    let mut raw_favorable = 0u64;
    let mut raw_unfavorable = 0u64;
    let mut resolved_units = Vec::new();
    for unit in &units {
        known_controls.extend(unit.resolver_controls.iter().cloned());
        known_controls.extend(unit.outcome_controls.iter().cloned());
        let Some(bearing) = unit.bearing else {
            continue;
        };
        match bearing {
            ResolutionBearing::Corroborates => raw_favorable += 1,
            ResolutionBearing::Contradicts => raw_unfavorable += 1,
            ResolutionBearing::Inconclusive => continue,
        }
        if !unit.independence_complete {
            applicable_reasons.insert(ReliabilityAbstentionReason::CommonControlUnavailable);
        }
        if input.key.direction == AssessmentDirection::Adverse
            && bearing == ResolutionBearing::Corroborates
        {
            adverse_records.extend(unit.resolution_refs.iter().cloned());
        }
        resolved_units.push(unit);
    }

    // N04: the capped-weight partition is also an abstention surface. An admitted cap whose
    // capped share cannot be certified (for example a 64-digit principal cap whose halved
    // share needs a 65-digit denominator) abstains with zero effective counts rather than
    // refusing the request; non-arithmetic failures still refuse.
    let (effective_favorable, effective_unfavorable) =
        match partition_capped_weights(&resolved_units, &parameters.content.caps) {
            Ok(weights) => weights,
            Err(ReliabilityDerivationError::ArithmeticUnavailable) => {
                applicable_reasons.insert(ReliabilityAbstentionReason::ArithmeticUnavailable);
                (Rational::zero(), Rational::zero())
            }
            Err(error) => return Err(error),
        };
    let independent_clusters = independent_support_count(&resolved_units);
    let resolved = raw_favorable + raw_unfavorable;
    let (mature_resolution_rate, mature_unresolved_count) =
        coverage_from_units(&units, input.calculation_cutoff_unix_seconds)?;
    let maximum_control_group_share = maximum_terminal_control_share(&resolved_units, resolved)?;

    if resolved < parameters.content.minimum_eligible_trials {
        applicable_reasons.insert(ReliabilityAbstentionReason::TooFewEligibleTrials);
    }
    if independent_clusters < parameters.content.minimum_effective_clusters {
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

    // A11: publish-path arithmetic is the designed abstention surface. Any part of it that
    // reports ArithmeticUnavailable (an admitted parameter set the certified closed-form
    // quantile cannot evaluate, or an unencodable intermediate) produces a valid `Abstained`
    // snapshot instead of a request-level error; non-arithmetic failures still refuse.
    let publish = || -> Result<DerivedReliability, ReliabilityDerivationError> {
        let prior_success =
            &parameters.content.prior_strength * &parameters.content.context_baseline;
        let prior_failure = &parameters.content.prior_strength
            * &(&Rational::one() - &parameters.content.context_baseline);
        // Wire closure is a prerequisite to any interval evaluation. In particular, a
        // 64-digit admitted cap that widens a posterior shape to 65 digits abstains here
        // rather than being accidentally masked by later certified-power exhaustion.
        let (alpha, beta_shape, posterior_mean) = checked_posterior_shapes(
            &prior_success,
            &prior_failure,
            &effective_favorable,
            &effective_unfavorable,
        )?;
        let lower = beta_quantile_rounded(
            &alpha,
            &beta_shape,
            &parameters.content.lower_tail_probability,
            parameters.content.quantile_decimal_places,
            parameters.content.quantile_max_iterations,
            false,
        )?;
        let central_lower = beta_quantile_rounded(
            &alpha,
            &beta_shape,
            &parameters.content.central_interval_tail_probability,
            parameters.content.quantile_decimal_places,
            parameters.content.quantile_max_iterations,
            false,
        )?;
        let central_upper_probability =
            &Rational::one() - &parameters.content.central_interval_tail_probability;
        let central_upper = beta_quantile_rounded(
            &alpha,
            &beta_shape,
            &central_upper_probability,
            parameters.content.quantile_decimal_places,
            parameters.content.quantile_max_iterations,
            true,
        )?;
        let interval_width = require_encodable(&central_upper - &central_lower)?;
        if interval_width > parameters.content.maximum_interval_width {
            return Ok(DerivedReliability::Abstained {
                reasons: [ReliabilityAbstentionReason::CredibleIntervalTooWide]
                    .into_iter()
                    .collect(),
            });
        }
        Ok(DerivedReliability::Published {
            estimate: Box::new(PublishedReliability {
                posterior_mean: posterior_mean.clone(),
                baseline_distance_from_prior: require_encodable(
                    (&posterior_mean - &parameters.content.context_baseline).abs(),
                )?,
                conservative_lower_quantile: lower,
                central_interval_lower: central_lower,
                central_interval_upper: central_upper,
            }),
        })
    };

    let reliability = if applicable_reasons.is_empty() {
        match publish() {
            Ok(reliability) => reliability,
            Err(ReliabilityDerivationError::ArithmeticUnavailable) => {
                DerivedReliability::Abstained {
                    reasons: [ReliabilityAbstentionReason::ArithmeticUnavailable]
                        .into_iter()
                        .collect(),
                }
            }
            Err(error) => return Err(error),
        }
    } else {
        DerivedReliability::Abstained {
            reasons: applicable_reasons,
        }
    };

    // Stewardship scoring has no authenticated evidence-to-outcome linkage contract yet.
    // While its governed ceiling remains zero, emit an explicit no-affirmative-eligibility
    // disposition rather than interpreting caller assertions as proof.
    let stewardship = StewardshipSummary {
        eligible_records: Vec::new(),
        bonus: Rational::zero(),
    };
    // N04: the Wilson comparator is diagnostic-only. When certified square-root bracketing
    // cannot evaluate an admitted z² (for example ~8.5e11 at 9 places overflowing the i64
    // grid), the snapshot carries the always-valid conservative lower bound of exactly zero
    // — a certified bound, never an invented estimate or a relaxed certification. The main
    // reliability abstention is unaffected by this diagnostic.
    let wilson = match wilson_lower_bound(
        raw_favorable,
        raw_unfavorable,
        &parameters.content.wilson_z_squared,
        parameters.content.quantile_decimal_places,
    ) {
        Ok(bound) => bound,
        Err(ReliabilityDerivationError::ArithmeticUnavailable) => Rational::zero(),
        Err(error) => return Err(error),
    };
    let local_mean = require_encodable(
        Rational::checked_ratio(raw_favorable + 1, resolved + 2)
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?,
    )?;
    let continuity_roster_digest = digest_value(roster)?;
    let mut dependency_cluster_digests = units
        .iter()
        .map(|unit| {
            digest_value(&(
                &unit.source_control,
                &unit.representative_facts,
                input.key.calculation_epoch,
            ))
        })
        .collect::<Result<Vec<_>, _>>()?;
    dependency_cluster_digests.sort();
    let unscaled = resolved > 0
        && independent_clusters == resolved
        && effective_favorable == Rational::new(raw_favorable as i64, 1)
        && effective_unfavorable == Rational::new(raw_unfavorable as i64, 1);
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
        key: input.key.clone(),
        counts: ReliabilityCounts {
            raw_favorable,
            raw_unfavorable,
            effective_favorable: require_encodable(effective_favorable)?,
            effective_unfavorable: require_encodable(effective_unfavorable)?,
            effective_independent_clusters: independent_clusters,
            distinct_control_groups: known_controls.len() as u64,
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
            wilson_only_available: unscaled,
        },
        stewardship,
        adverse_material: AdverseMaterialSummary {
            corroborated_records: adverse_records.into_iter().collect(),
            numeric_score: None,
        },
        replay_input: input,
    };
    let content_digest = digest_value(&content)?;
    let snapshot = ReliabilitySnapshot {
        schema_version: RELIABILITY_SNAPSHOT_SCHEMA.to_owned(),
        content,
        content_digest,
    };
    ensure_snapshot_wire_closed(&snapshot)?;
    Ok(snapshot)
}

fn declaration_matches_key(
    declaration: &TrialEligibilityDeclarationContent,
    key: &ReliabilityKey,
) -> bool {
    declaration.protocol_id == key.protocol_id
        && declaration.source_continuity == key.source_continuity
        && declaration.assessment_meaning == key.assessment_meaning
        && declaration.direction == key.direction
        && declaration.context.context_id == key.context_id
        && declaration.context.vocabulary_pack_id == key.vocabulary_pack_id
        && declaration.context.vocabulary_pack_version == key.vocabulary_pack_version
        && declaration.mapping_set_id == key.mapping_set_id
        && declaration.mapping_set_version == key.mapping_set_version
        && declaration.outcome_type == key.outcome_type
}

fn collect_declared_trial(
    declaration: &TrialEligibilityDeclaration,
    record_index: &BTreeMap<EvidenceRecordRef, &DerivationLedgerRecord>,
    roster: &CanonicalContinuityRosterWire,
    input: &ReliabilityDerivationInput,
    source_control_group: Option<&str>,
    applicable_reasons: &mut BTreeSet<ReliabilityAbstentionReason>,
    lineages: &mut BTreeSet<SnapshotRecordLineage>,
) -> Result<Option<DeclaredTrial>, ReliabilityDerivationError> {
    let content = &declaration.content;
    let bound = trial_is_bound(content);
    let assessment_ref = EvidenceRecordRef::Assessment(content.assessment_id.clone());
    let assessment_record = record_index
        .get(&assessment_ref)
        .ok_or(ReliabilityDerivationError::LedgerEvidenceMismatch)?;
    let PersistedRecord::Assessment { wire: assessment } = &assessment_record.record else {
        return Err(ReliabilityDerivationError::LedgerEvidenceMismatch);
    };
    if assessment.content_digest != content.assessment_digest {
        return Err(ReliabilityDerivationError::LedgerEvidenceMismatch);
    }
    lineages.insert(SnapshotRecordLineage {
        record: assessment_ref,
        content_digest: content.assessment_digest.clone(),
    });

    let mut outcome_record = None;
    let mut resolution_record = None;
    let mut outcome = None;
    let mut resolution = None;
    if bound {
        let outcome_ref = EvidenceRecordRef::Outcome(content.outcome_id.clone());
        let resolution_ref = EvidenceRecordRef::Resolution(content.resolution_id.clone());
        let loaded_outcome = record_index
            .get(&outcome_ref)
            .ok_or(ReliabilityDerivationError::LedgerEvidenceMismatch)?;
        let loaded_resolution = record_index
            .get(&resolution_ref)
            .ok_or(ReliabilityDerivationError::LedgerEvidenceMismatch)?;
        let (
            PersistedRecord::Outcome { wire: outcome_wire },
            PersistedRecord::Resolution {
                wire: resolution_wire,
            },
        ) = (&loaded_outcome.record, &loaded_resolution.record)
        else {
            return Err(ReliabilityDerivationError::LedgerEvidenceMismatch);
        };
        if outcome_wire.content_digest != content.outcome_digest
            || resolution_wire.content_digest != content.resolution_digest
            || outcome_wire.content.assessed_record.as_ref() != Some(&content.assessment_id)
            || resolution_wire.content.assessment_id != content.assessment_id
            || resolution_wire.content.outcome_id != content.outcome_id
        {
            return Err(ReliabilityDerivationError::LedgerEvidenceMismatch);
        }
        lineages.insert(SnapshotRecordLineage {
            record: outcome_ref,
            content_digest: content.outcome_digest.clone(),
        });
        lineages.insert(SnapshotRecordLineage {
            record: resolution_ref,
            content_digest: content.resolution_digest.clone(),
        });
        outcome_record = Some(*loaded_outcome);
        resolution_record = Some(*loaded_resolution);
        outcome = Some(outcome_wire);
        resolution = Some(resolution_wire);
    }

    let mut declaration_precommitted = assessment_record
        .protected_references
        .iter()
        .any(|reference| reference.content_sha256 == declaration.content_digest)
        && content.declared_at_unix_seconds <= assessment.content.envelope.occurred_at;
    if let Some(outcome_wire) = outcome {
        declaration_precommitted &= assessment_record.ingested_at_unix_seconds
            < outcome_wire.content.envelope.occurred_at
            && content.declared_at_unix_seconds < outcome_wire.content.envelope.occurred_at
            && assessment.content.envelope.occurred_at < outcome_wire.content.envelope.occurred_at;
    }
    if !declaration_precommitted {
        applicable_reasons.insert(ReliabilityAbstentionReason::MissingDerivationLineage);
    }
    let flags_eligible = apply_trial_refusals(content, applicable_reasons);
    let mut lifecycle_eligible = assessment_record.status == LifecycleStatus::Active
        && assessment_record.ingested_at_unix_seconds <= input.calculation_cutoff_unix_seconds
        && assessment.content.envelope.occurred_at < input.calculation_cutoff_unix_seconds;
    if let (Some(outcome_row), Some(resolution_row), Some(outcome_wire), Some(resolution_wire)) =
        (outcome_record, resolution_record, outcome, resolution)
    {
        lifecycle_eligible &= outcome_row.status == LifecycleStatus::Active
            && resolution_row.status == LifecycleStatus::Active
            && outcome_wire.content.envelope.occurred_at
                < resolution_wire.content.envelope.occurred_at
            && resolution_wire.content.envelope.occurred_at < input.calculation_cutoff_unix_seconds
            && outcome_row.ingested_at_unix_seconds <= input.calculation_cutoff_unix_seconds
            && resolution_row.ingested_at_unix_seconds <= input.calculation_cutoff_unix_seconds;
    }
    if !lifecycle_eligible {
        applicable_reasons.insert(ReliabilityAbstentionReason::MissingLifecycle);
    }
    let mut dependency_eligible = assessment.content.upstream_fact == content.canonical_dependency;
    if let Some(outcome_wire) = outcome {
        dependency_eligible &= outcome_wire.content.upstream_fact == content.canonical_dependency;
    }
    if !dependency_eligible {
        applicable_reasons.insert(ReliabilityAbstentionReason::DependencyUnbounded);
    }
    let mut registration_eligible = assessment.content.meaning == content.assessment_meaning
        && assessment.content.direction == content.direction
        && assessment.content.envelope.actor_handle == content.source_continuity
        && assessment.content.envelope.contexts.len() == 1
        && assessment
            .content
            .envelope
            .contexts
            .contains(&content.context);
    if let (Some(outcome_wire), Some(resolution_wire)) = (outcome, resolution) {
        registration_eligible &= outcome_wire.content.outcome_type == content.outcome_type
            && outcome_wire.content.envelope.contexts.len() == 1
            && outcome_wire
                .content
                .envelope
                .contexts
                .contains(&content.context)
            && resolution_wire.content.envelope.contexts.len() == 1
            && resolution_wire
                .content
                .envelope
                .contexts
                .contains(&content.context)
            && assessment.content.subject_handle == outcome_wire.content.subject_handle
            && assessment.content.envelope.tenant_id == outcome_wire.content.envelope.tenant_id
            && assessment.content.envelope.tenant_id == resolution_wire.content.envelope.tenant_id;
    }
    if !registration_eligible {
        applicable_reasons.insert(
            ReliabilityAbstentionReason::MaterialContextProtocolOutcomeContinuityOrAuthorityChange,
        );
    }
    let mut provenance_eligible =
        assessment_record.provenance.channel != ProvenanceChannel::PropagatedOrInferred;
    if let (Some(outcome_row), Some(resolution_row)) = (outcome_record, resolution_record) {
        provenance_eligible &= outcome_row.provenance.channel
            != ProvenanceChannel::PropagatedOrInferred
            && resolution_row.provenance.channel != ProvenanceChannel::PropagatedOrInferred;
    }
    if !provenance_eligible {
        applicable_reasons.insert(ReliabilityAbstentionReason::MissingProvenance);
    }
    let mut authority_eligible = !assessment_record.authority.purposes.is_empty();
    if let (Some(outcome_row), Some(resolution_row)) = (outcome_record, resolution_record) {
        authority_eligible &= !outcome_row.authority.purposes.is_empty()
            && !resolution_row.authority.purposes.is_empty();
    }
    if !authority_eligible {
        applicable_reasons.insert(
            ReliabilityAbstentionReason::MaterialContextProtocolOutcomeContinuityOrAuthorityChange,
        );
    }
    let structural_eligible = declaration_precommitted
        && lifecycle_eligible
        && dependency_eligible
        && registration_eligible
        && provenance_eligible
        && authority_eligible;
    if !structural_eligible || !flags_eligible {
        return Ok(None);
    }
    let Some(source_control) = source_control_group else {
        applicable_reasons.insert(ReliabilityAbstentionReason::CommonControlUnavailable);
        return Ok(None);
    };

    let mut facts = BTreeSet::from([content.canonical_dependency.clone()]);
    facts.extend(
        assessment_record
            .authority
            .independence_dependencies
            .iter()
            .cloned(),
    );
    let mut resolver_control = None;
    let mut outcome_control = None;
    let mut bearing = None;
    let mut resolution_ref = None;
    if let (Some(outcome_row), Some(resolution_row), Some(outcome_wire), Some(resolution_wire)) =
        (outcome_record, resolution_record, outcome, resolution)
    {
        facts.extend(
            outcome_row
                .authority
                .independence_dependencies
                .iter()
                .cloned(),
        );
        facts.extend(
            resolution_row
                .authority
                .independence_dependencies
                .iter()
                .cloned(),
        );
        resolver_control =
            optional_control_group(roster, &resolution_wire.content.envelope.actor_handle)?;
        outcome_control =
            optional_control_group(roster, &outcome_wire.content.envelope.actor_handle)?;
        bearing = Some(resolution_wire.content.bearing);
        resolution_ref = Some(EvidenceRecordRef::Resolution(content.resolution_id.clone()));
    }
    let independence_complete = if bound {
        matches!(
            (&resolver_control, &outcome_control),
            (Some(resolver), Some(outcome))
                if resolver != source_control
                    && outcome != source_control
                    && resolver != outcome
        )
    } else {
        true
    };
    if !independence_complete {
        applicable_reasons.insert(ReliabilityAbstentionReason::CommonControlUnavailable);
    }
    let matures_at_unix_seconds = assessment
        .content
        .envelope
        .occurred_at
        .checked_add(content.maturity_horizon_seconds)
        .ok_or(ReliabilityDerivationError::TrialDeclarationRefused)?;

    Ok(Some(DeclaredTrial {
        facts,
        matures_at_unix_seconds,
        source_control: source_control.to_owned(),
        resolver_control,
        outcome_control,
        independence_complete,
        bearing,
        resolution_ref,
    }))
}

fn trial_is_bound(content: &TrialEligibilityDeclarationContent) -> bool {
    // IDs are later-binding slots and may already name rows in this cut. Only authenticated
    // content digests commit a resolution; empty digests keep the trial unresolved.
    is_sha256_digest(&content.outcome_digest) && is_sha256_digest(&content.resolution_digest)
}

fn optional_control_group(
    roster: &CanonicalContinuityRosterWire,
    handle: &MembershipHandle,
) -> Result<Option<String>, ReliabilityDerivationError> {
    match derivation_control_group_id(roster, handle) {
        Ok(group) => Ok(Some(group.as_str().to_owned())),
        Err(EvidencePersistenceError::ContinuityUnavailable) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn collapse_declared_units(
    declared: &[DeclaredTrial],
    applicable_reasons: &mut BTreeSet<ReliabilityAbstentionReason>,
) -> Vec<CollapsedUnit> {
    let n = declared.len();
    let mut parent: Vec<usize> = (0..n).collect();
    let find = |parent: &mut [usize], mut index: usize| {
        let mut root = index;
        while parent[root] != root {
            root = parent[root];
        }
        while parent[index] != root {
            let next = parent[index];
            parent[index] = root;
            index = next;
        }
        root
    };
    let mut fact_owner: BTreeMap<&UpstreamFactId, usize> = BTreeMap::new();
    for (index, trial) in declared.iter().enumerate() {
        for fact in &trial.facts {
            if let Some(&other) = fact_owner.get(fact) {
                let left = find(&mut parent, index);
                let right = find(&mut parent, other);
                let (root, child) = if left <= right {
                    (left, right)
                } else {
                    (right, left)
                };
                parent[child] = root;
            } else {
                fact_owner.insert(fact, index);
            }
        }
    }

    let mut components: BTreeMap<usize, Vec<&DeclaredTrial>> = BTreeMap::new();
    for (index, trial) in declared.iter().enumerate() {
        let root = find(&mut parent, index);
        components.entry(root).or_default().push(trial);
    }
    let mut units = Vec::with_capacity(components.len());
    for trials in components.into_values() {
        let source_controls: BTreeSet<_> = trials
            .iter()
            .map(|trial| trial.source_control.clone())
            .collect();
        let resolver_controls: BTreeSet<_> = trials
            .iter()
            .filter_map(|trial| trial.resolver_control.clone())
            .collect();
        let outcome_controls: BTreeSet<_> = trials
            .iter()
            .filter_map(|trial| trial.outcome_control.clone())
            .collect();
        let bearings: BTreeSet<_> = trials.iter().filter_map(|trial| trial.bearing).collect();
        let has_bound_trial = trials.iter().any(|trial| trial.bearing.is_some());
        let independence_complete = trials.iter().all(|trial| trial.independence_complete)
            && source_controls.len() == 1
            && (!has_bound_trial || (resolver_controls.len() == 1 && outcome_controls.len() == 1));
        if !independence_complete {
            applicable_reasons.insert(ReliabilityAbstentionReason::CommonControlUnavailable);
        }
        if bearings.len() > 1 {
            applicable_reasons.insert(ReliabilityAbstentionReason::DependencyUnbounded);
        }
        let representative_facts = trials
            .iter()
            .flat_map(|trial| trial.facts.iter().cloned())
            .collect();
        let resolution_refs = trials
            .iter()
            .filter_map(|trial| trial.resolution_ref.clone())
            .collect();
        units.push(CollapsedUnit {
            matures_at_unix_seconds: trials
                .iter()
                .map(|trial| trial.matures_at_unix_seconds)
                .max()
                .unwrap_or(u64::MAX),
            source_control: source_controls.into_iter().next().unwrap_or_default(),
            resolver_controls,
            outcome_controls,
            independence_complete,
            bearing: (bearings.len() == 1)
                .then(|| bearings.iter().next().copied())
                .flatten(),
            resolution_refs,
            representative_facts,
        });
    }
    units.sort_by(|left, right| {
        left.representative_facts
            .cmp(&right.representative_facts)
            .then_with(|| left.resolver_controls.cmp(&right.resolver_controls))
            .then_with(|| left.outcome_controls.cmp(&right.outcome_controls))
            .then_with(|| {
                left.matures_at_unix_seconds
                    .cmp(&right.matures_at_unix_seconds)
            })
    });
    units
}

fn partition_capped_weights(
    units: &[&CollapsedUnit],
    caps: &DerivationCaps,
) -> Result<(Rational, Rational), ReliabilityDerivationError> {
    if units.is_empty() {
        return Ok((Rational::zero(), Rational::zero()));
    }
    let mut dependency_sizes: BTreeMap<String, u64> = BTreeMap::new();
    let mut reciprocal_sizes: BTreeMap<String, u64> = BTreeMap::new();
    let mut principal_sizes: BTreeMap<String, u64> = BTreeMap::new();
    let mut control_sizes: BTreeMap<String, u64> = BTreeMap::new();
    let keys: Vec<(String, String, String, String)> = units
        .iter()
        .map(|unit| {
            (
                dependency_partition_key(unit),
                reciprocal_partition_key(unit),
                unit.source_control.clone(),
                control_partition_key(unit),
            )
        })
        .collect();
    for (dependency, reciprocal, principal, control) in &keys {
        *dependency_sizes.entry(dependency.clone()).or_insert(0) += 1;
        *reciprocal_sizes.entry(reciprocal.clone()).or_insert(0) += 1;
        *principal_sizes.entry(principal.clone()).or_insert(0) += 1;
        *control_sizes.entry(control.clone()).or_insert(0) += 1;
    }
    let mut effective_favorable = Rational::zero();
    let mut effective_unfavorable = Rational::zero();
    for (unit, (dependency, reciprocal, principal, control)) in units.iter().zip(keys) {
        let Some(bearing) = unit.bearing else {
            continue;
        };
        if bearing == ResolutionBearing::Inconclusive {
            continue;
        }
        let weight = unit_weight(
            caps,
            *dependency_sizes.get(&dependency).unwrap_or(&1),
            *reciprocal_sizes.get(&reciprocal).unwrap_or(&1),
            *principal_sizes.get(&principal).unwrap_or(&1),
            *control_sizes.get(&control).unwrap_or(&1),
        )?;
        match bearing {
            ResolutionBearing::Corroborates => {
                effective_favorable = &effective_favorable + &weight;
            }
            ResolutionBearing::Contradicts => {
                effective_unfavorable = &effective_unfavorable + &weight;
            }
            ResolutionBearing::Inconclusive => {}
        }
    }
    Ok((
        require_encodable(effective_favorable)?,
        require_encodable(effective_unfavorable)?,
    ))
}

fn unit_weight(
    caps: &DerivationCaps,
    dependency_n: u64,
    reciprocal_n: u64,
    principal_n: u64,
    control_n: u64,
) -> Result<Rational, ReliabilityDerivationError> {
    let share = |cap: &Rational, size: u64| -> Result<Rational, ReliabilityDerivationError> {
        cap.checked_div(&Rational::new(size as i64, 1))
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)
    };
    Ok(Rational::one()
        .min_ref(&caps.individual)
        .min_ref(&share(&caps.dependency, dependency_n)?)
        .min_ref(&share(&caps.reciprocal_group, reciprocal_n)?)
        .min_ref(&share(&caps.principal, principal_n)?)
        .min_ref(&share(&caps.control_group, control_n)?))
}

fn dependency_partition_key(unit: &CollapsedUnit) -> String {
    unit.representative_facts
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn reciprocal_partition_key(unit: &CollapsedUnit) -> String {
    unit.resolver_controls
        .iter()
        .cloned()
        .collect::<Vec<_>>()
        .join(",")
}

fn control_partition_key(unit: &CollapsedUnit) -> String {
    unit.outcome_controls
        .iter()
        .cloned()
        .collect::<Vec<_>>()
        .join(",")
}

fn independent_support_count(units: &[&CollapsedUnit]) -> u64 {
    let conclusive: Vec<&&CollapsedUnit> = units
        .iter()
        .filter(|unit| {
            unit.independence_complete
                && matches!(
                    unit.bearing,
                    Some(ResolutionBearing::Corroborates | ResolutionBearing::Contradicts)
                )
        })
        .collect();
    let n = conclusive.len();
    if n == 0 {
        return 0;
    }
    let mut parent: Vec<usize> = (0..n).collect();
    let find = |parent: &mut [usize], mut index: usize| {
        let mut root = index;
        while parent[root] != root {
            root = parent[root];
        }
        while parent[index] != root {
            let next = parent[index];
            parent[index] = root;
            index = next;
        }
        root
    };
    for left_index in 0..n {
        for right_index in (left_index + 1)..n {
            let left = conclusive[left_index];
            let right = conclusive[right_index];
            let shares_terminal_control = left
                .resolver_controls
                .iter()
                .chain(&left.outcome_controls)
                .any(|control| {
                    right.resolver_controls.contains(control)
                        || right.outcome_controls.contains(control)
                });
            if shares_terminal_control {
                let left_root = find(&mut parent, left_index);
                let right_root = find(&mut parent, right_index);
                let (root, child) = if left_root <= right_root {
                    (left_root, right_root)
                } else {
                    (right_root, left_root)
                };
                parent[child] = root;
            }
        }
    }
    (0..n)
        .map(|index| find(&mut parent, index))
        .collect::<BTreeSet<_>>()
        .len() as u64
}

fn coverage_from_units(
    units: &[CollapsedUnit],
    cutoff: u64,
) -> Result<(Rational, u64), ReliabilityDerivationError> {
    // Both terms range over this exact deduplicated population. Maturity was frozen in each
    // prospective declaration; a collapsed dependent unit matures only after every constituent
    // trial has matured, so order and later parameter changes cannot alter membership.
    let mature: Vec<&CollapsedUnit> = units
        .iter()
        .filter(|unit| unit.matures_at_unix_seconds <= cutoff)
        .collect();
    let mature_eligible = mature.len() as u64;
    let mature_resolved = mature
        .iter()
        .filter(|unit| {
            matches!(
                unit.bearing,
                Some(ResolutionBearing::Corroborates | ResolutionBearing::Contradicts)
            )
        })
        .count() as u64;
    let rate =
        Rational::checked_ratio(mature_resolved, mature_eligible).unwrap_or_else(Rational::zero);
    Ok((
        require_encodable(rate)?,
        mature_eligible.saturating_sub(mature_resolved),
    ))
}

fn maximum_terminal_control_share(
    units: &[&CollapsedUnit],
    resolved: u64,
) -> Result<Rational, ReliabilityDerivationError> {
    if resolved == 0 {
        return Ok(Rational::zero());
    }
    let mut sizes: BTreeMap<&str, u64> = BTreeMap::new();
    for unit in units {
        let controls: BTreeSet<&str> = unit
            .resolver_controls
            .iter()
            .chain(&unit.outcome_controls)
            .map(String::as_str)
            .collect();
        for control in controls {
            *sizes.entry(control).or_insert(0) += 1;
        }
    }
    let maximum = sizes.values().copied().max().unwrap_or(0);
    require_encodable(Rational::checked_ratio(maximum, resolved).unwrap_or_else(Rational::zero))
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
    if value.baseline_mode == BaselineMode::LeaveOneSourceOut {
        return Err(ReliabilityDerivationError::ParameterBound("baseline_mode"));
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
        ("prior_strength", &value.prior_strength),
        ("context_baseline", &value.context_baseline),
        ("lower_tail_probability", &value.lower_tail_probability),
        (
            "central_interval_tail_probability",
            &value.central_interval_tail_probability,
        ),
        ("wilson_z_squared", &value.wilson_z_squared),
        (
            "minimum_favorable_support",
            &value.minimum_favorable_support,
        ),
        ("minimum_adverse_support", &value.minimum_adverse_support),
        ("maximum_interval_width", &value.maximum_interval_width),
        (
            "minimum_mature_resolution_rate",
            &value.minimum_mature_resolution_rate,
        ),
        ("individual_cap", &value.caps.individual),
        ("dependency_cap", &value.caps.dependency),
        ("reciprocal_group_cap", &value.caps.reciprocal_group),
        ("principal_cap", &value.caps.principal),
        ("control_group_cap", &value.caps.control_group),
        (
            "reliability_bonus_ceiling",
            &value.reliability_bonus_ceiling,
        ),
        (
            "stewardship_bonus_ceiling",
            &value.stewardship_bonus_ceiling,
        ),
    ] {
        if !rational.is_encodable() {
            return Err(ReliabilityDerivationError::ParameterBound(name));
        }
    }
    for (name, rational) in [
        ("context_baseline", &value.context_baseline),
        ("maximum_interval_width", &value.maximum_interval_width),
        (
            "minimum_mature_resolution_rate",
            &value.minimum_mature_resolution_rate,
        ),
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
    if !value.stewardship_bonus_ceiling.is_zero() || value.reliability_bonus_ceiling.is_negative() {
        return Err(ReliabilityDerivationError::ParameterBound("bonus_ceiling"));
    }
    if value.quantile_decimal_places < MIN_QUANTILE_DECIMAL_PLACES
        || value.quantile_decimal_places > MAX_QUANTILE_DECIMAL_PLACES
        || value.quantile_max_iterations < MIN_QUANTILE_ITERATIONS
        || value.quantile_max_iterations > MAX_QUANTILE_ITERATIONS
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
    if input.declarations.len() > MAX_TRIAL_DECLARATIONS {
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

fn checked_posterior_shapes(
    prior_success: &Rational,
    prior_failure: &Rational,
    effective_favorable: &Rational,
    effective_unfavorable: &Rational,
) -> Result<(Rational, Rational, Rational), ReliabilityDerivationError> {
    let alpha = require_encodable(prior_success + effective_favorable)?;
    let beta = require_encodable(prior_failure + effective_unfavorable)?;
    let total = require_encodable(&alpha + &beta)?;
    let mean = require_encodable(
        alpha
            .checked_div(&total)
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?,
    )?;
    Ok((alpha, beta, mean))
}

fn beta_quantile_rounded(
    alpha: &Rational,
    beta: &Rational,
    probability: &Rational,
    decimal_places: u8,
    iterations: u16,
    round_up: bool,
) -> Result<Rational, ReliabilityDerivationError> {
    if alpha.is_zero()
        || alpha.is_negative()
        || beta.is_zero()
        || beta.is_negative()
        || !probability.checked_unit_interval()
        || probability.is_zero()
        || probability == &Rational::one()
    {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    let (lower, upper) =
        certified_beta_quantile(alpha, beta, probability, decimal_places, iterations)?;
    if lower > upper {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    let grid_step = Rational::one()
        .checked_div(&pow10(u32::from(decimal_places))?)
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    if &upper - &lower > grid_step {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    decimal_outward_rational(
        if round_up { &upper } else { &lower },
        decimal_places,
        round_up,
    )
}

fn shape_is_one(value: &Rational) -> bool {
    value == &Rational::one()
}

fn certified_beta_quantile(
    alpha: &Rational,
    beta: &Rational,
    probability: &Rational,
    decimal_places: u8,
    terms: u16,
) -> Result<(Rational, Rational), ReliabilityDerivationError> {
    let one = Rational::one();
    // Exact closed forms for Beta(1,1), Beta(a,1) with CDF x^a, and Beta(1,b) with CDF 1-(1-x)^b.
    // General posteriors (alpha != 1 && beta != 1) delegate to the certified incomplete-beta
    // quantile bracket in `ratahq_engine::beta::beta_quantile_bounds`.
    if shape_is_one(alpha) && shape_is_one(beta) {
        return Ok((probability.clone(), probability.clone()));
    }
    if shape_is_one(beta) {
        return certified_power(probability, alpha, terms);
    }
    if shape_is_one(alpha) {
        let complement = &one - probability;
        if complement.is_zero() {
            return Ok((one.clone(), one.clone()));
        }
        if complement.is_negative() {
            return Err(ReliabilityDerivationError::ArithmeticUnavailable);
        }
        let (lo, hi) = certified_power(&complement, beta, terms)?;
        let lower = if hi >= one {
            Rational::zero()
        } else {
            &one - &hi
        };
        let upper = if lo >= one {
            Rational::zero()
        } else {
            &one - &lo
        };
        if lower > upper {
            return Err(ReliabilityDerivationError::ArithmeticUnavailable);
        }
        Ok((lower, upper))
    } else {
        // 4*d + 4 bisection steps yields a bracket <= 2^-(4d+4) << 10^-d (e.g. 2^-40 for d=9)
        // while avoiding unnecessary quadratic tail work in the hypergeometric series.
        let target_steps = u32::from(decimal_places)
            .saturating_mul(4)
            .saturating_add(4)
            .min(ratahq_engine::beta::DEFAULT_MAX_BISECTION_STEPS);
        let limits = ratahq_engine::beta::BetaLimits::with_bisection_steps(
            u32::from(terms).min(target_steps),
        );
        ratahq_engine::beta::beta_quantile_bounds(alpha, beta, probability, &limits)
            .map_err(|_| ReliabilityDerivationError::ArithmeticUnavailable)
    }
}

fn certified_power(
    base: &Rational,
    exponent: &Rational,
    terms: u16,
) -> Result<(Rational, Rational), ReliabilityDerivationError> {
    if exponent == &Rational::one() {
        return Ok((base.clone(), base.clone()));
    }
    if exponent == &Rational::new(2, 1) {
        return certified_sqrt_bracket(base, CERTIFIED_SQRT_EXTRA_PLACES);
    }
    let (ln_lo, ln_hi) = ln_bound(base, terms)?;
    let y_lo = ln_lo
        .checked_div(exponent)
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    let y_hi = ln_hi
        .checked_div(exponent)
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    let (exp_lo, _) = exp_bound(&y_lo, terms)?;
    let (_, exp_hi) = exp_bound(&y_hi, terms)?;
    let lower = if exp_lo.is_negative() {
        Rational::zero()
    } else {
        exp_lo
    };
    let upper = if exp_hi > Rational::one() {
        Rational::one()
    } else {
        exp_hi
    };
    Ok((lower, upper))
}

fn ln_bound(x: &Rational, terms: u16) -> Result<(Rational, Rational), ReliabilityDerivationError> {
    if x.is_zero() || x.is_negative() || x > &Rational::one() {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    if x == &Rational::one() {
        return Ok((Rational::zero(), Rational::zero()));
    }
    let half = Rational::new(1, 2);
    let mut reduced = x.clone();
    let mut halves = 0_i64;
    while reduced < half {
        reduced = &reduced + &reduced;
        halves += 1;
        if halves > 10_000 {
            return Err(ReliabilityDerivationError::ArithmeticUnavailable);
        }
    }
    let (ln2_lo, ln2_hi) = ln2_bound(terms)?;
    let (m_lo, m_hi) = ln_on_half_to_one(&reduced, terms)?;
    let k = Rational::new(halves, 1);
    Ok((&m_lo - &(&k * &ln2_hi), &m_hi - &(&k * &ln2_lo)))
}

fn ln2_bound(terms: u16) -> Result<(Rational, Rational), ReliabilityDerivationError> {
    let (lo, hi) = atanh_bound(&Rational::new(1, 3), terms)?;
    Ok((&lo + &lo, &hi + &hi))
}

fn ln_on_half_to_one(
    x: &Rational,
    terms: u16,
) -> Result<(Rational, Rational), ReliabilityDerivationError> {
    let numerator = x - &Rational::one();
    let denominator = x + &Rational::one();
    let u = numerator
        .checked_div(&denominator)
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    let (lo, hi) = atanh_bound(&u, terms)?;
    Ok((&lo + &lo, &hi + &hi))
}

fn atanh_bound(
    u: &Rational,
    terms: u16,
) -> Result<(Rational, Rational), ReliabilityDerivationError> {
    if u.abs() >= Rational::one() {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    let u2 = u * u;
    let one_minus_u2 = &Rational::one() - &u2;
    if one_minus_u2.is_zero() || one_minus_u2.is_negative() {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    let mut sum = Rational::zero();
    let mut odd_power = u.clone();
    let mut remainder = Rational::one();
    let threshold = Rational::new(1, 1_000_000_000_000_000_000);
    for n in 0..terms {
        let denom = Rational::new(2 * i64::from(n) + 1, 1);
        let term = odd_power
            .checked_div(&denom)
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
        sum = &sum + &term;
        odd_power = &odd_power * &u2;
        remainder = odd_power
            .abs()
            .checked_div(&(&Rational::new(2 * i64::from(n) + 3, 1) * &one_minus_u2))
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
        if remainder < threshold {
            break;
        }
    }
    if remainder >= Rational::one() {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    Ok((&sum - &remainder, &sum + &remainder))
}

fn exp_bound(y: &Rational, terms: u16) -> Result<(Rational, Rational), ReliabilityDerivationError> {
    if y.is_zero() {
        return Ok((Rational::one(), Rational::one()));
    }
    if y.is_negative() {
        let (lo, hi) = exp_positive(&(&Rational::zero() - y), terms)?;
        let inv_hi = Rational::one()
            .checked_div(&hi)
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
        let inv_lo = Rational::one()
            .checked_div(&lo)
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
        return Ok((inv_hi, inv_lo));
    }
    exp_positive(y, terms)
}

fn exp_positive(
    t: &Rational,
    terms: u16,
) -> Result<(Rational, Rational), ReliabilityDerivationError> {
    let n = i64::from(terms);
    if t.is_negative() || t >= &Rational::new(n + 1, 1) {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    let mut sum = Rational::one();
    let mut term = Rational::one();
    let threshold = Rational::new(1, 1_000_000_000_000_000_000);
    for k in 1..=terms {
        let k_r = Rational::new(i64::from(k), 1);
        term = term
            .checked_div(&k_r)
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
        term = &term * t;
        sum = &sum + &term;

        // The Taylor terms need not decrease at the start when t > 1. Wait until the next-term
        // ratio is below one, then dominate every remaining (smaller-ratio) term geometrically.
        let ratio = t
            .checked_div(&Rational::new(i64::from(k) + 1, 1))
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
        if ratio >= Rational::one() {
            continue;
        }
        let next_term = &term * &ratio;
        let remainder = next_term
            .checked_div(&(&Rational::one() - &ratio))
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
        if remainder < threshold {
            return Ok((sum.clone(), &sum + &remainder));
        }
    }
    Err(ReliabilityDerivationError::ArithmeticUnavailable)
}

fn wilson_lower_bound(
    successes: u64,
    failures: u64,
    z_squared: &Rational,
    decimal_places: u8,
) -> Result<Rational, ReliabilityDerivationError> {
    // Published value is a lower bound on the exact Wilson expression: square roots are replaced
    // by certified upper brackets, then floored outward. This is not a binomial coverage proof.
    // Independent reference for 7/10 successes with z²=2401/625 at 6 places: [0.396770, 0.396773].
    let n = successes + failures;
    if n == 0 {
        return require_encodable(Rational::zero());
    }
    let n_r = Rational::new(n as i64, 1);
    let one = Rational::one();
    let two = Rational::new(2, 1);
    let four = Rational::new(4, 1);
    let p_hat = Rational::new(successes as i64, 1)
        .checked_div(&n_r)
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    let pq_over_n = (&p_hat * &(&one - &p_hat))
        .checked_div(&n_r)
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    let n_squared = &n_r * &n_r;
    let z2_over_4n2 = z_squared
        .checked_div(&(&four * &n_squared))
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    let radicand = &pq_over_n + &z2_over_4n2;
    let extra = decimal_places.saturating_add(4).max(8);
    let sqrt_r_upper = certified_sqrt_upper(&radicand, extra)?;
    let z_upper = certified_sqrt_upper(z_squared, extra)?;
    let radius = &z_upper * &sqrt_r_upper;
    let half_z2_over_n = z_squared
        .checked_div(&(&two * &n_r))
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    let center_num = &p_hat + &half_z2_over_n;
    let denom = &one
        + &z_squared
            .checked_div(&n_r)
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    let lower = (&center_num - &radius)
        .checked_div(&denom)
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    let clipped = if lower.is_negative() {
        Rational::zero()
    } else {
        lower
    };
    decimal_outward_rational(&clipped, decimal_places, false)
}

fn certified_sqrt_bracket(
    value: &Rational,
    extra_places: u8,
) -> Result<(Rational, Rational), ReliabilityDerivationError> {
    let upper = certified_sqrt_upper(value, extra_places)?;
    let denom = pow10(u32::from(extra_places))?;
    let step = Rational::one()
        .checked_div(&denom)
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    let lower = if upper > step {
        &upper - &step
    } else {
        Rational::zero()
    };
    Ok((lower, upper))
}

fn certified_sqrt_upper(
    value: &Rational,
    extra_places: u8,
) -> Result<Rational, ReliabilityDerivationError> {
    if value.is_negative() {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    if value.is_zero() {
        return Ok(Rational::zero());
    }
    let denom = pow10(u32::from(extra_places))?;
    let mut high = 1_i64;
    loop {
        let candidate = Rational::new(high, 1)
            .checked_div(&denom)
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
        if &(&candidate * &candidate) >= value {
            break;
        }
        high = high
            .checked_mul(2)
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    }
    let mut low = 0_i64;
    while low + 1 < high {
        let mid = low + (high - low) / 2;
        let candidate = Rational::new(mid, 1)
            .checked_div(&denom)
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
        if &(&candidate * &candidate) >= value {
            high = mid;
        } else {
            low = mid;
        }
    }
    Rational::new(high, 1)
        .checked_div(&denom)
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)
}

fn decimal_outward_rational(
    value: &Rational,
    decimal_places: u8,
    round_up: bool,
) -> Result<Rational, ReliabilityDerivationError> {
    if value.is_negative() {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    let scale = pow10(u32::from(decimal_places))?;
    let scaled = value * &scale;
    let floor = floor_to_i64(&scaled)?;
    let floor_r = Rational::new(floor, 1);
    let ceil = if scaled == floor_r {
        floor
    } else {
        floor
            .checked_add(1)
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?
    };
    let numerator = if round_up { ceil } else { floor };
    let result = Rational::new(numerator, 1)
        .checked_div(&scale)
        .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    if result > Rational::one() {
        return require_encodable(Rational::one());
    }
    require_encodable(result)
}

fn floor_to_i64(value: &Rational) -> Result<i64, ReliabilityDerivationError> {
    if value.is_negative() {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    let mut high = 1_i64;
    loop {
        if &Rational::new(high, 1) > value {
            break;
        }
        high = high
            .checked_mul(2)
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
        if high > 1_000_000_000_000 {
            return Err(ReliabilityDerivationError::ArithmeticUnavailable);
        }
    }
    let mut low = 0_i64;
    while low + 1 < high {
        let mid = low + (high - low) / 2;
        if &Rational::new(mid, 1) <= value {
            low = mid;
        } else {
            high = mid;
        }
    }
    Ok(low)
}

fn pow10(exp: u32) -> Result<Rational, ReliabilityDerivationError> {
    let mut value = 1_i64;
    for _ in 0..exp {
        value = value
            .checked_mul(10)
            .ok_or(ReliabilityDerivationError::ArithmeticUnavailable)?;
    }
    Ok(Rational::new(value, 1))
}

fn require_encodable(value: Rational) -> Result<Rational, ReliabilityDerivationError> {
    if value.is_encodable() {
        Ok(value)
    } else {
        Err(ReliabilityDerivationError::ArithmeticUnavailable)
    }
}

fn ensure_snapshot_wire_closed(
    snapshot: &ReliabilitySnapshot,
) -> Result<(), ReliabilityDerivationError> {
    let bytes = serde_json::to_vec(snapshot)
        .map_err(|error| ReliabilityDerivationError::Serialization(error.to_string()))?;
    let parsed: ReliabilitySnapshot = serde_json::from_slice(&bytes)
        .map_err(|_| ReliabilityDerivationError::ArithmeticUnavailable)?;
    if parsed != *snapshot {
        return Err(ReliabilityDerivationError::ArithmeticUnavailable);
    }
    Ok(())
}

fn registration_digest(
    content: &TrialEligibilityDeclarationContent,
) -> Result<String, ReliabilityDerivationError> {
    #[derive(Serialize)]
    struct ProspectiveTrialRegistration<'a> {
        schema: &'static str,
        protocol_id: &'a str,
        declared_at_unix_seconds: u64,
        source_continuity: &'a MembershipHandle,
        assessment_meaning: AssessmentMeaning,
        direction: AssessmentDirection,
        context: &'a EvidenceContextRef,
        mapping_set_id: &'a MappingSetId,
        mapping_set_version: u64,
        outcome_type: &'a OutcomeTypeId,
        assessment_id: &'a AssessmentId,
        assessment_digest: &'a str,
        canonical_dependency: &'a UpstreamFactId,
        predeclared_binary_interpretation: bool,
        maturity_horizon_seconds: u64,
        mature_unresolved_trials_count_toward_coverage: bool,
        adequate_authority: bool,
        treatment_recorded: bool,
        confounding_bounded: bool,
        censoring_bounded: bool,
        positivity_adequate: bool,
        selective_resolution_bounded: bool,
        contest_stable: bool,
        context_protocol_authority_stable: bool,
        passport_output_independent: bool,
        current_event_independent: bool,
        sensitivity_stable: bool,
    }
    digest_value(&ProspectiveTrialRegistration {
        schema: TRIAL_ELIGIBILITY_DECLARATION_SCHEMA,
        protocol_id: &content.protocol_id,
        declared_at_unix_seconds: content.declared_at_unix_seconds,
        source_continuity: &content.source_continuity,
        assessment_meaning: content.assessment_meaning,
        direction: content.direction,
        context: &content.context,
        mapping_set_id: &content.mapping_set_id,
        mapping_set_version: content.mapping_set_version,
        outcome_type: &content.outcome_type,
        assessment_id: &content.assessment_id,
        assessment_digest: &content.assessment_digest,
        canonical_dependency: &content.canonical_dependency,
        predeclared_binary_interpretation: content.predeclared_binary_interpretation,
        maturity_horizon_seconds: content.maturity_horizon_seconds,
        mature_unresolved_trials_count_toward_coverage: content
            .mature_unresolved_trials_count_toward_coverage,
        adequate_authority: content.adequate_authority,
        treatment_recorded: content.treatment_recorded,
        confounding_bounded: content.confounding_bounded,
        censoring_bounded: content.censoring_bounded,
        positivity_adequate: content.positivity_adequate,
        selective_resolution_bounded: content.selective_resolution_bounded,
        contest_stable: content.contest_stable,
        context_protocol_authority_stable: content.context_protocol_authority_stable,
        passport_output_independent: content.passport_output_independent,
        current_event_independent: content.current_event_independent,
        sensitivity_stable: content.sensitivity_stable,
    })
}

fn digest_value<T: Serialize>(value: &T) -> Result<String, ReliabilityDerivationError> {
    let bytes = serde_json::to_vec(value)
        .map_err(|error| ReliabilityDerivationError::Serialization(error.to_string()))?;
    Ok(sha256_digest(&bytes))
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
                individual: Rational::new(10, 1),
                dependency: Rational::one(),
                reciprocal_group: Rational::new(10, 1),
                principal: Rational::new(10, 1),
                control_group: Rational::new(10, 1),
            },
            reliability_bonus_ceiling: Rational::zero(),
            stewardship_bonus_ceiling: Rational::zero(),
            maximum_mapping_hops: 1,
            quantile_decimal_places: 6,
            quantile_max_iterations: 128,
        })
        .unwrap()
    }

    fn eligible_content() -> TrialEligibilityDeclarationContent {
        TrialEligibilityDeclarationContent {
            protocol_id: "protocol-1".into(),
            declared_at_unix_seconds: 90,
            source_continuity: MembershipHandle::new("source-1").unwrap(),
            assessment_meaning: AssessmentMeaning::Observation,
            direction: AssessmentDirection::Favorable,
            context: context(),
            mapping_set_id: MappingSetId::new("mapping-1").unwrap(),
            mapping_set_version: 1,
            outcome_type: OutcomeTypeId::new("binary-support").unwrap(),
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
        }
    }

    fn application() -> ApplicationId {
        ApplicationId::new("application-1").unwrap()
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
            entries: vec![
                ContinuityEntry {
                    membership_handle: MembershipHandle::new("source-1").unwrap(),
                    control_group_id: ControlGroupId::new("control-1").unwrap(),
                    disposition: ContinuityDisposition::Established,
                },
                ContinuityEntry {
                    membership_handle: MembershipHandle::new("observer-1").unwrap(),
                    control_group_id: ControlGroupId::new("control-2").unwrap(),
                    disposition: ContinuityDisposition::Established,
                },
                ContinuityEntry {
                    membership_handle: MembershipHandle::new("resolver-1").unwrap(),
                    control_group_id: ControlGroupId::new("control-3").unwrap(),
                    disposition: ContinuityDisposition::Established,
                },
            ],
        };
        let roster = CanonicalContinuityRosterWire {
            schema_version: CANONICAL_CONTINUITY_ROSTER_SCHEMA.into(),
            content_digest: digest_value(&roster_content).unwrap(),
            content: roster_content,
            signature_sha256: digest64('4'),
        };
        let mapping_set_id = MappingSetId::new("mapping-1").unwrap();
        let declaration = TrialEligibilityDeclaration::build(TrialEligibilityDeclarationContent {
            protocol_id: "protocol-1".into(),
            declared_at_unix_seconds: 90,
            source_continuity: MembershipHandle::new("source-1").unwrap(),
            assessment_meaning: AssessmentMeaning::Observation,
            direction: AssessmentDirection::Favorable,
            context: context(),
            mapping_set_id: mapping_set_id.clone(),
            mapping_set_version: 1,
            outcome_type: OutcomeTypeId::new("binary-support").unwrap(),
            assessment_id,
            assessment_digest,
            outcome_id,
            outcome_digest,
            resolution_id,
            resolution_digest,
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
        records[0].protected_references = vec![ProtectedContentReference {
            content_sha256: declaration.content_digest.clone(),
            custodian_application_id: ApplicationId::new("application-1").unwrap(),
        }];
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
                source_continuity: MembershipHandle::new(source).unwrap(),
                assessment_meaning: AssessmentMeaning::Observation,
                direction: AssessmentDirection::Favorable,
                context: context(),
                mapping_set_id: input.key.mapping_set_id.clone(),
                mapping_set_version: input.key.mapping_set_version,
                outcome_type: OutcomeTypeId::new("binary-support").unwrap(),
                assessment_id,
                assessment_digest: digest64('a'),
                outcome_id,
                outcome_digest: digest64('b'),
                resolution_id,
                resolution_digest: digest64('c'),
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
            .unwrap(),
        );
        refresh_trial_commitment(records, input, input.declarations.len() - 1, start);
        ensure_roster(roster, source, "control-1");
        ensure_roster(
            roster,
            &format!("observer-{index}"),
            &format!("outcome-control-{index}"),
        );
        ensure_roster(
            roster,
            &format!("resolver-{index}"),
            &format!("resolver-control-{index}"),
        );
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
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        let replay = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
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
    fn outward_rounding_is_monotone_conservative() {
        let coarse_lower = beta_quantile_rounded(
            &Rational::new(2, 1),
            &Rational::one(),
            &Rational::new(1, 20),
            4,
            128,
            false,
        )
        .unwrap();
        let fine_lower = beta_quantile_rounded(
            &Rational::new(2, 1),
            &Rational::one(),
            &Rational::new(1, 20),
            8,
            256,
            false,
        )
        .unwrap();
        let coarse_upper = beta_quantile_rounded(
            &Rational::new(2, 1),
            &Rational::one(),
            &Rational::new(19, 20),
            4,
            128,
            true,
        )
        .unwrap();
        let fine_upper = beta_quantile_rounded(
            &Rational::new(2, 1),
            &Rational::one(),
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
        assert_refused(|value| value.caps.individual = Rational::zero());
        assert_refused(|value| value.caps.dependency = Rational::zero());
        assert_refused(|value| value.caps.reciprocal_group = Rational::zero());
        assert_refused(|value| value.caps.principal = Rational::zero());
        assert_refused(|value| value.caps.control_group = Rational::zero());
        assert_refused(|value| value.caps.control_group = Rational::new(1_025, 1));
        assert_refused(|value| value.reliability_bonus_ceiling = Rational::new(-1, 1));
        assert_refused(|value| value.stewardship_bonus_ceiling = Rational::new(1, 10));
        assert_refused(|value| {
            let factor: Rational =
                "1/9999999999999999999999999999999999999999999999999999999999999999"
                    .parse()
                    .unwrap();
            value.caps.individual = &factor * &factor;
        });
        assert_refused(|value| value.baseline_mode = BaselineMode::LeaveOneSourceOut);
        assert_refused(|value| value.maximum_mapping_hops = 0);
        assert_refused(|value| value.maximum_mapping_hops = MAX_CROSS_VOCABULARY_HOPS + 1);
        assert_refused(|value| value.quantile_decimal_places = MIN_QUANTILE_DECIMAL_PLACES - 1);
        assert_refused(|value| value.quantile_decimal_places = MAX_QUANTILE_DECIMAL_PLACES + 1);
        assert_refused(|value| value.quantile_max_iterations = MIN_QUANTILE_ITERATIONS - 1);
        assert_refused(|value| value.quantile_max_iterations = MAX_QUANTILE_ITERATIONS + 1);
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
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert!(
            abstention_reasons(&snapshot).contains(&ReliabilityAbstentionReason::MissingLifecycle)
        );
    }

    #[test]
    fn invariant_2_current_event_self_weighting_refuses() {
        let (mut records, roster, mut input) = exact_cut();
        input.declarations[0].content.current_event_independent = false;
        refresh_trial_commitment(&mut records, &mut input, 0, 0);
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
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
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert!(
            abstention_reasons(&snapshot)
                .contains(&ReliabilityAbstentionReason::SelfValidatingOutput)
        );
    }

    #[test]
    fn invariant_4_propagated_values_refuse_reentry_as_truth() {
        let (mut records, roster, input) = exact_cut();
        records[0].provenance.channel = ProvenanceChannel::PropagatedOrInferred;
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert!(
            abstention_reasons(&snapshot).contains(&ReliabilityAbstentionReason::MissingProvenance)
        );
    }

    #[test]
    fn invariant_5_majority_self_resolution_refuses() {
        let (mut records, roster, mut input) = exact_cut();
        input.declarations[0].content.adequate_authority = false;
        refresh_trial_commitment(&mut records, &mut input, 0, 0);
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert!(abstention_reasons(&snapshot).contains(
            &ReliabilityAbstentionReason::MaterialContextProtocolOutcomeContinuityOrAuthorityChange
        ));
    }

    #[test]
    fn invariant_6_observation_and_confounding_remain_explicit() {
        let (mut records, roster, mut input) = exact_cut();
        input.declarations[0].content.confounding_bounded = false;
        refresh_trial_commitment(&mut records, &mut input, 0, 0);
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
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
        ensure_roster(&mut roster, "observer-2", "control-2");
        ensure_roster(&mut roster, "resolver-2", "control-3");
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert_eq!(snapshot.content.counts.effective_independent_clusters, 1);
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
    }

    #[test]
    fn invariant_8_unrelated_source_population_cannot_multiply_budget() {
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
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
        assert!(matches!(
            snapshot.content.reliability,
            DerivedReliability::Published { .. }
        ));
    }

    /// A corroborated and a contradicted trial of one source are counted side by side: neither
    /// removes the other, and a corroborated adverse record is listed without a score.
    #[test]
    fn invariant_9_favorable_and_adverse_never_cancel() {
        let (mut records, mut roster, mut input) = exact_cut();
        append_trial(
            &mut records,
            &mut roster,
            &mut input,
            2,
            "source-1",
            "dependency-2",
            ResolutionBearing::Contradicts,
        );
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        let counts = &snapshot.content.counts;
        assert_eq!((counts.raw_favorable, counts.raw_unfavorable), (1, 1));
        assert_eq!(counts.effective_favorable, Rational::one());
        assert_eq!(counts.effective_unfavorable, Rational::one());

        let (mut records, roster, mut input) = exact_cut();
        let PersistedRecord::Assessment { wire } = &mut records[0].record else {
            unreachable!();
        };
        wire.content.direction = AssessmentDirection::Adverse;
        wire.content_digest = digest_value(&wire.content).unwrap();
        input.key.direction = AssessmentDirection::Adverse;
        input.declarations[0].content.direction = AssessmentDirection::Adverse;
        refresh_trial_commitment(&mut records, &mut input, 0, 0);
        let adverse = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert_eq!(
            adverse.content.adverse_material.corroborated_records,
            vec![EvidenceRecordRef::Resolution(
                ResolutionId::new("resolution-1").unwrap()
            )]
        );
        assert!(adverse.content.adverse_material.numeric_score.is_none());
    }

    /// A trial that never got an outcome gives no result. It is not counted against the source.
    #[test]
    fn invariant_10_missing_evidence_is_abstention_not_adverse() {
        let (mut records, roster, mut input) = exact_cut();
        records.truncate(1);
        input.declarations[0].content.outcome_digest.clear();
        input.declarations[0].content.resolution_digest.clear();
        input.declarations[0] =
            TrialEligibilityDeclaration::build(input.declarations[0].content.clone()).unwrap();
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert!(
            abstention_reasons(&snapshot)
                .contains(&ReliabilityAbstentionReason::TooFewEligibleTrials)
        );
        let counts = &snapshot.content.counts;
        assert_eq!(counts.mature_unresolved_count, 1);
        assert_eq!((counts.raw_favorable, counts.raw_unfavorable), (0, 0));
        assert_eq!(counts.effective_unfavorable, Rational::zero());
        let adverse = &snapshot.content.adverse_material;
        assert!(adverse.corroborated_records.is_empty() && adverse.numeric_score.is_none());
    }

    #[test]
    fn invariant_12_nonreproducing_snapshot_refuses() {
        let (records, roster, input) = exact_cut();
        let mut snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        snapshot.content.counts.raw_favorable = 99;
        snapshot.content_digest = digest_value(&snapshot.content).unwrap();
        assert!(matches!(
            verify_snapshot_from_cut(
                &records,
                &roster,
                digest64('7'),
                &application(),
                &snapshot,
                &parameters()
            ),
            Err(ReliabilityDerivationError::SnapshotReplayMismatch)
        ));
    }

    /// A snapshot names the evidence state it was derived from. It is refused against any other
    /// state: a later one, an earlier one after a rollback, or another tenant's. The replay
    /// writes the state it really ran over, so a rewritten name is refused too.
    #[test]
    fn a_snapshot_of_another_evidence_state_refuses() {
        let (records, roster, input) = exact_cut();
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        let verify = |snapshot: &ReliabilitySnapshot, state: char| {
            verify_snapshot_from_cut(
                &records,
                &roster,
                digest64(state),
                &application(),
                snapshot,
                &parameters(),
            )
        };
        verify(&snapshot, '7').unwrap();
        assert!(matches!(
            verify(&snapshot, '8'),
            Err(ReliabilityDerivationError::SnapshotReplayMismatch)
        ));
        let mut forged = snapshot;
        forged.content.evidence_state_manifest_digest = digest64('8');
        forged.content_digest = digest_value(&forged.content).unwrap();
        assert!(matches!(
            verify(&forged, '7'),
            Err(ReliabilityDerivationError::SnapshotReplayMismatch)
        ));
    }

    #[test]
    fn post_outcome_trial_declaration_without_durable_precommit_refuses() {
        let (mut records, roster, input) = exact_cut();
        records[0].protected_references.clear();
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert_eq!(snapshot.content.counts.raw_favorable, 0);
        assert!(
            abstention_reasons(&snapshot)
                .contains(&ReliabilityAbstentionReason::MissingDerivationLineage)
        );
    }

    /// A10: a durable assessment whose prospective trial declaration the caller withholds
    /// leaves an unexplained commitment digest. Because a bare digest cannot recover the
    /// withheld declaration's protocol, maturity horizon, or bearing — and fabricating that
    /// content is forbidden — the derivation refuses instead of computing coverage from the
    /// caller-selected remainder. The omission can therefore never improve a result.
    #[test]
    fn withheld_trial_declaration_refuses_derivation() {
        let (mut records, roster, input) = exact_cut();
        let withheld_content = TrialEligibilityDeclarationContent {
            assessment_id: AssessmentId::new("assessment-withheld").unwrap(),
            assessment_digest: digest64('w'),
            outcome_id: OutcomeId::new("outcome-withheld").unwrap(),
            outcome_digest: digest64('x'),
            resolution_id: ResolutionId::new("resolution-withheld").unwrap(),
            resolution_digest: digest64('y'),
            canonical_dependency: UpstreamFactId::new("dependency-2").unwrap(),
            ..eligible_content()
        };
        let withheld = TrialEligibilityDeclaration::build(withheld_content).unwrap();
        let assessment_content = AssessmentContent {
            assessment_id: AssessmentId::new("assessment-withheld").unwrap(),
            envelope: envelope("source-1", "withheld-delivery", 150),
            subject_handle: MembershipHandle::new("subject-1").unwrap(),
            meaning: AssessmentMeaning::Observation,
            direction: AssessmentDirection::Favorable,
            upstream_fact: UpstreamFactId::new("dependency-2").unwrap(),
        };
        let assessment = AssessmentWire {
            schema_version: crate::ASSESSMENT_SCHEMA.into(),
            content_digest: digest_value(&assessment_content).unwrap(),
            content: assessment_content,
            signature_sha256: digest64('9'),
        };
        let mut record = ledger_record(PersistedRecord::Assessment { wire: assessment }, 160);
        record.protected_references = vec![ProtectedContentReference {
            content_sha256: withheld.content_digest.clone(),
            custodian_application_id: ApplicationId::new("application-1").unwrap(),
        }];
        records.push(record);
        assert!(matches!(
            derive_from_cut(
                &records,
                &roster,
                digest64('7'),
                &application(),
                parameters(),
                input
            ),
            Err(ReliabilityDerivationError::TrialDeclarationRefused)
        ));
    }

    /// A10: every durable commitment must be explained — omitting the entire declaration set
    /// leaves the bound trial's commitment unexplained and refuses.
    #[test]
    fn missing_all_declarations_refuses_derivation() {
        let (records, roster, mut input) = exact_cut();
        input.declarations.clear();
        assert!(matches!(
            derive_from_cut(
                &records,
                &roster,
                digest64('7'),
                &application(),
                parameters(),
                input
            ),
            Err(ReliabilityDerivationError::TrialDeclarationRefused)
        ));
    }

    /// A10: withholding the adverse trial's declaration removes the only contradicting unit,
    /// which would otherwise raise the published score — the refusal makes that impossible.
    #[test]
    fn withheld_adverse_trial_declaration_refuses_derivation() {
        let (mut records, mut roster, mut input) = exact_cut();
        append_trial(
            &mut records,
            &mut roster,
            &mut input,
            2,
            "source-1",
            "dependency-2",
            ResolutionBearing::Contradicts,
        );
        input.declarations.pop();
        assert!(matches!(
            derive_from_cut(
                &records,
                &roster,
                digest64('7'),
                &application(),
                parameters(),
                input
            ),
            Err(ReliabilityDerivationError::TrialDeclarationRefused)
        ));
    }

    #[test]
    fn review_resolution_unbinding_cannot_hide_an_adverse_trial() {
        let (mut records, mut roster, mut input) = exact_cut();
        append_trial(
            &mut records,
            &mut roster,
            &mut input,
            2,
            "source-1",
            "dependency-2",
            ResolutionBearing::Contradicts,
        );
        let honest = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        let DerivedReliability::Published { estimate } = &honest.content.reliability else {
            panic!("Beta(2, 2) mixed evidence must publish via certified beta quantile");
        };
        assert_eq!(honest.content.counts.raw_favorable, 1);
        assert_eq!(honest.content.counts.raw_unfavorable, 1);
        assert_eq!(estimate.posterior_mean, Rational::new(1, 2));
        // For Beta(2, 2), I_x(2, 2) = 3x^2 - 2x^3 exactly.
        let beta_2_2_cdf = |x: &Rational| {
            let x2 = x * x;
            let x3 = &x2 * x;
            &(&Rational::new(3, 1) * &x2) - &(&Rational::new(2, 1) * &x3)
        };
        assert!(beta_2_2_cdf(&estimate.conservative_lower_quantile) <= Rational::new(1, 20));
        assert!(beta_2_2_cdf(&estimate.central_interval_lower) <= Rational::new(1, 40));
        assert!(beta_2_2_cdf(&estimate.central_interval_upper) >= Rational::new(39, 40));
        input.declarations[1].content.outcome_digest.clear();
        input.declarations[1].content.resolution_digest.clear();
        input.declarations[1].validate_digest().unwrap();
        let result = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        );
        assert!(matches!(
            result,
            Err(ReliabilityDerivationError::TrialDeclarationRefused)
        ));
    }

    #[test]
    fn review_resolution_selection_cannot_hide_a_conflicting_resolution() {
        let (mut records, roster, input) = exact_cut();
        let PersistedRecord::Resolution { wire } = &records[2].record else {
            unreachable!();
        };
        let mut conflicting = wire.clone();
        conflicting.content.resolution_id = ResolutionId::new("resolution-conflicting").unwrap();
        conflicting.content.envelope =
            envelope("resolver-1", "conflicting-resolution-delivery", 300);
        conflicting.content.bearing = ResolutionBearing::Contradicts;
        conflicting.content_digest = digest_value(&conflicting.content).unwrap();
        records.push(ledger_record(
            PersistedRecord::Resolution { wire: conflicting },
            310,
        ));
        assert!(matches!(
            derive_from_cut(
                &records,
                &roster,
                digest64('7'),
                &application(),
                parameters(),
                input
            ),
            Err(ReliabilityDerivationError::TrialDeclarationRefused)
        ));
    }

    #[test]
    fn review_resolution_binding_respects_lifecycle_and_both_cutoff_clocks() {
        let (records, roster, mut input) = exact_cut();
        input.declarations[0].content.outcome_digest.clear();
        input.declarations[0].content.resolution_digest.clear();
        let cutoff = input.calculation_cutoff_unix_seconds;
        for (occurred, ingested, status, requires_binding) in [
            (cutoff - 1, cutoff, LifecycleStatus::Active, true),
            (cutoff, cutoff, LifecycleStatus::Active, false),
            (cutoff - 1, cutoff + 1, LifecycleStatus::Active, false),
            (300, 310, LifecycleStatus::Disputed, false),
        ] {
            let mut cut = records.clone();
            cut[2].status = status;
            cut[2].ingested_at_unix_seconds = ingested;
            let PersistedRecord::Resolution { wire } = &mut cut[2].record else {
                unreachable!();
            };
            wire.content.envelope.occurred_at = occurred;
            wire.content_digest = digest_value(&wire.content).unwrap();
            let result = derive_from_cut(
                &cut,
                &roster,
                digest64('7'),
                &application(),
                parameters(),
                input.clone(),
            );
            if requires_binding {
                assert!(matches!(
                    result,
                    Err(ReliabilityDerivationError::TrialDeclarationRefused)
                ));
            } else {
                let snapshot = result.unwrap();
                assert_eq!(snapshot.content.counts.raw_favorable, 0);
                assert_eq!(snapshot.content.counts.raw_unfavorable, 0);
                assert_eq!(snapshot.content.counts.mature_unresolved_count, 1);
            }
        }
    }

    /// Mixed-evidence posterior Beta(2, 2) now publishes certified quantile bounds via
    /// `ratahq_engine::beta::beta_quantile_bounds`, while brackets exceeding policy tolerance
    /// still abstain conservatively with `ArithmeticUnavailable`.
    #[test]
    fn uncomputable_posterior_shape_abstains_inside_valid_snapshot() {
        let (mut records, mut roster, mut input) = exact_cut();
        append_trial(
            &mut records,
            &mut roster,
            &mut input,
            2,
            "source-1",
            "dependency-2",
            ResolutionBearing::Contradicts,
        );
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        let DerivedReliability::Published { estimate } = &snapshot.content.reliability else {
            panic!("Beta(2, 2) must publish via certified beta quantile");
        };
        assert_eq!(estimate.posterior_mean, Rational::new(1, 2));
        let grid_step = Rational::new(1, 1_000_000);
        let beta_2_2_cdf = |x: &Rational| {
            let x2 = x * x;
            let x3 = &x2 * x;
            &(&Rational::new(3, 1) * &x2) - &(&Rational::new(2, 1) * &x3)
        };
        assert!(beta_2_2_cdf(&estimate.conservative_lower_quantile) <= Rational::new(1, 20));
        assert!(
            beta_2_2_cdf(&(&estimate.conservative_lower_quantile + &grid_step))
                >= Rational::new(1, 20)
        );
        assert!(beta_2_2_cdf(&estimate.central_interval_lower) <= Rational::new(1, 40));
        assert!(
            beta_2_2_cdf(&(&estimate.central_interval_lower + &grid_step)) >= Rational::new(1, 40)
        );
        assert!(beta_2_2_cdf(&estimate.central_interval_upper) >= Rational::new(39, 40));
        assert!(
            beta_2_2_cdf(&(&estimate.central_interval_upper - &grid_step)) <= Rational::new(39, 40)
        );
        // Too few bisection iterations leaves a bracket wider than the 10^-6 grid step and
        // must abstain conservatively.
        assert!(matches!(
            beta_quantile_rounded(
                &Rational::new(2, 1),
                &Rational::new(2, 1),
                &Rational::new(1, 20),
                6,
                10,
                false,
            ),
            Err(ReliabilityDerivationError::ArithmeticUnavailable)
        ));
    }

    #[test]
    fn caller_named_source_continuity_must_match_authenticated_assessment() {
        let (records, roster, mut input) = exact_cut();
        input.key.source_continuity = MembershipHandle::new("other-source").unwrap();
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert_eq!(snapshot.content.counts.raw_favorable, 0);
        assert!(
            abstention_reasons(&snapshot)
                .contains(&ReliabilityAbstentionReason::TooFewEligibleTrials)
        );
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
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert!(matches!(
            snapshot.content.reliability,
            DerivedReliability::Published { .. }
        ));
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
    }

    #[test]
    fn unknown_control_is_typed_abstention_not_accusation() {
        let (records, mut roster, input) = exact_cut();
        roster.content.entries[0].disposition = ContinuityDisposition::Contested;
        roster.content_digest = digest_value(&roster.content).unwrap();
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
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
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
        assert_eq!(snapshot.content.counts.effective_favorable, Rational::one());
        assert!(matches!(
            snapshot.content.reliability,
            DerivedReliability::Published { .. }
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
        for index in 2..=12 {
            ensure_roster(&mut roster, &format!("observer-{index}"), "control-2");
            ensure_roster(&mut roster, &format!("resolver-{index}"), "control-3");
        }
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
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
        for index in 1..=12 {
            ensure_roster(
                &mut roster,
                &format!("resolver-{index}"),
                "ring-reciprocal-control",
            );
        }
        let mut capped = parameters().content;
        capped.caps.reciprocal_group = Rational::new(2, 1);
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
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
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
        assert!(
            abstention_reasons(&snapshot).contains(&ReliabilityAbstentionReason::MissingProvenance)
        );
    }

    fn ensure_roster(roster: &mut CanonicalContinuityRosterWire, handle: &str, group: &str) {
        let membership = MembershipHandle::new(handle).unwrap();
        let control = ControlGroupId::new(group).unwrap();
        if let Some(entry) = roster
            .content
            .entries
            .iter_mut()
            .find(|entry| entry.membership_handle == membership)
        {
            entry.control_group_id = control;
            entry.disposition = ContinuityDisposition::Established;
        } else {
            roster.content.entries.push(ContinuityEntry {
                membership_handle: membership,
                control_group_id: control,
                disposition: ContinuityDisposition::Established,
            });
        }
        roster.content_digest = digest_value(&roster.content).unwrap();
    }

    fn rebind_declaration(
        input: &mut ReliabilityDerivationInput,
        records: &[DerivationLedgerRecord],
    ) {
        let declaration = &mut input.declarations[0].content;
        declaration.assessment_digest = records[0].record.content_digest().to_owned();
        if let PersistedRecord::Outcome { wire } = &records[1].record {
            declaration.outcome_id = wire.content.outcome_id.clone();
            declaration.outcome_digest = wire.content_digest.clone();
        }
        if let PersistedRecord::Resolution { wire } = &records[2].record {
            declaration.resolution_id = wire.content.resolution_id.clone();
            declaration.resolution_digest = wire.content_digest.clone();
        }
        input.declarations[0] = TrialEligibilityDeclaration::build(declaration.clone()).unwrap();
    }

    #[test]
    fn remediation_math_02_chronological_register_before_outcome() {
        let (records, roster, mut input) = exact_cut();
        let registered = input.declarations[0].content_digest.clone();
        let protected = records[0].protected_references.clone();
        input.declarations[0].content.outcome_id = OutcomeId::new("unbound-outcome").unwrap();
        input.declarations[0].content.resolution_id =
            ResolutionId::new("unbound-resolution").unwrap();
        input.declarations[0].content.outcome_digest.clear();
        input.declarations[0].content.resolution_digest.clear();
        input.declarations[0] =
            TrialEligibilityDeclaration::build(input.declarations[0].content.clone()).unwrap();
        assert_eq!(input.declarations[0].content_digest, registered);
        assert_eq!(records[0].protected_references, protected);
        let unresolved = derive_from_cut(
            &records[..1],
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        assert_eq!(unresolved.content.counts.raw_favorable, 0);
        assert_eq!(unresolved.content.counts.raw_unfavorable, 0);
        rebind_declaration(&mut input, &records);
        assert_eq!(input.declarations[0].content_digest, registered);
        assert_eq!(records[0].protected_references, protected);
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert!(matches!(
            snapshot.content.reliability,
            DerivedReliability::Published { .. }
        ));
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
    }

    #[test]
    fn remediation_math_02_registration_binds_every_prospective_coordinate_only() {
        let original = eligible_content();
        let registration = TrialEligibilityDeclaration::build(original.clone()).unwrap();

        let mut future_binding = original.clone();
        future_binding.outcome_id = OutcomeId::new("later-outcome").unwrap();
        future_binding.outcome_digest = digest64('d');
        future_binding.resolution_id = ResolutionId::new("later-resolution").unwrap();
        future_binding.resolution_digest = digest64('e');
        assert_eq!(
            TrialEligibilityDeclaration::build(future_binding)
                .unwrap()
                .content_digest,
            registration.content_digest
        );

        let mutations: [fn(&mut TrialEligibilityDeclarationContent); 16] = [
            |content| content.protocol_id = "other-protocol".into(),
            |content| content.source_continuity = MembershipHandle::new("other-source").unwrap(),
            |content| content.assessment_meaning = AssessmentMeaning::InferredCapability,
            |content| content.direction = AssessmentDirection::Adverse,
            |content| content.context.context_id = ContextId::new("other-context").unwrap(),
            |content| content.context.vocabulary_pack_version += 1,
            |content| content.mapping_set_id = MappingSetId::new("other-mapping").unwrap(),
            |content| content.mapping_set_version += 1,
            |content| content.outcome_type = OutcomeTypeId::new("other-outcome-type").unwrap(),
            |content| content.assessment_id = AssessmentId::new("other-assessment").unwrap(),
            |content| content.assessment_digest = digest64('f'),
            |content| {
                content.canonical_dependency = UpstreamFactId::new("other-dependency").unwrap()
            },
            |content| content.predeclared_binary_interpretation = false,
            |content| content.maturity_horizon_seconds += 1,
            |content| content.mature_unresolved_trials_count_toward_coverage = false,
            |content| content.censoring_bounded = false,
        ];
        for mutate in mutations {
            let mut changed = original.clone();
            mutate(&mut changed);
            assert_ne!(
                TrialEligibilityDeclaration::build(changed)
                    .unwrap()
                    .content_digest,
                registration.content_digest
            );
        }
        let mut missing_horizon = original.clone();
        missing_horizon.maturity_horizon_seconds = 0;
        assert!(matches!(
            TrialEligibilityDeclaration::build(missing_horizon)
                .unwrap()
                .validate_digest(),
            Err(ReliabilityDerivationError::TrialDeclarationRefused)
        ));
        let mut ambiguous_censoring = original;
        ambiguous_censoring.mature_unresolved_trials_count_toward_coverage = false;
        assert!(matches!(
            TrialEligibilityDeclaration::build(ambiguous_censoring)
                .unwrap()
                .validate_digest(),
            Err(ReliabilityDerivationError::TrialDeclarationRefused)
        ));
    }

    #[test]

    fn remediation_math_02_post_outcome_and_tampered_commitment_refuse() {
        let (mut records, roster, mut input) = exact_cut();
        input.declarations[0].content.declared_at_unix_seconds = 250;
        input.declarations[0] =
            TrialEligibilityDeclaration::build(input.declarations[0].content.clone()).unwrap();
        records[0].protected_references = vec![ProtectedContentReference {
            content_sha256: input.declarations[0].content_digest.clone(),
            custodian_application_id: ApplicationId::new("application-1").unwrap(),
        }];
        let post_outcome = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        assert!(
            abstention_reasons(&post_outcome)
                .contains(&ReliabilityAbstentionReason::MissingDerivationLineage)
        );

        let (mut records, roster, input) = exact_cut();
        records[0].ingested_at_unix_seconds = 250;
        let durably_late = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert!(
            abstention_reasons(&durably_late)
                .contains(&ReliabilityAbstentionReason::MissingDerivationLineage)
        );

        let (records, roster, mut input) = exact_cut();
        input.declarations[0]
            .content
            .predeclared_binary_interpretation = false;
        input.declarations[0] =
            TrialEligibilityDeclaration::build(input.declarations[0].content.clone()).unwrap();
        // The rebuilt declaration no longer matches the digest the durable commitment
        // precommitted: the ledger ref is unexplained, so the derivation refuses outright
        // rather than dropping the trial and abstaining.
        assert!(matches!(
            derive_from_cut(
                &records,
                &roster,
                digest64('7'),
                &application(),
                parameters(),
                input
            ),
            Err(ReliabilityDerivationError::TrialDeclarationRefused)
        ));

        let (records, roster, mut input) = exact_cut();
        input.declarations[0].content.resolution_id =
            ResolutionId::new("other-resolution").unwrap();
        input.declarations[0] =
            TrialEligibilityDeclaration::build(input.declarations[0].content.clone()).unwrap();
        // Refusal is the contract; resolution completeness may reject before ledger lookup.
        assert!(
            derive_from_cut(
                &records,
                &roster,
                digest64('7'),
                &application(),
                parameters(),
                input
            )
            .is_err()
        );
    }

    /// MATH-02: a prospective declaration must commit to the *kind* of outcome it will be
    /// judged by, and that commitment must still hold when the outcome actually lands.
    ///
    /// `remediation_math_02_registration_binds_every_prospective_coordinate_only` only proves
    /// that editing `outcome_type` changes the declaration's own digest. Nothing exercised a
    /// declaration registering `other-outcome-type` against a real `binary-support` outcome,
    /// which is the retrofitting this ticket exists to prevent.
    ///
    /// What this test locks is the behaviour, not one line. Deleting the `outcome_type`
    /// comparison in `registration_eligible` does not change the result, because a declaration
    /// naming another outcome type no longer matches an outcome record at all and the trial is
    /// dropped before that comparison is reached. Forcing that same branch false does break the
    /// honest cut, so the branch is live rather than dead; it is redundant with the upstream
    /// match. Both layers are left in place deliberately.
    #[test]
    fn remediation_math_02_registered_outcome_type_must_match_the_settled_outcome() {
        let (mut records, roster, mut input) = exact_cut();
        let honest = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        assert!(
            matches!(
                honest.content.reliability,
                DerivedReliability::Published { .. }
            ),
            "control: the unmodified cut publishes, so the abstention below is caused by the \
             outcome-type mismatch alone"
        );
        assert_eq!(honest.content.counts.raw_favorable, 1);

        // Register against a different kind of outcome than the one that actually settles.
        // The declaration stays internally valid: rebuild it and re-point the protected
        // reference, so only the registration/outcome mismatch is under test.
        input.declarations[0].content.outcome_type =
            OutcomeTypeId::new("other-outcome-type").unwrap();
        input.declarations[0] =
            TrialEligibilityDeclaration::build(input.declarations[0].content.clone()).unwrap();
        records[0].protected_references = vec![ProtectedContentReference {
            content_sha256: input.declarations[0].content_digest.clone(),
            custodian_application_id: ApplicationId::new("application-1").unwrap(),
        }];

        let mismatched = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert!(
            matches!(
                mismatched.content.reliability,
                DerivedReliability::Abstained { .. }
            ),
            "a declaration registered against another outcome type must not be settled by this \
             one; actual = {:?}",
            mismatched.content.reliability
        );
        assert_eq!(
            mismatched.content.counts.raw_favorable, 0,
            "the mismatched trial must not be counted at all"
        );
        assert_eq!(
            mismatched.content.counts.effective_independent_clusters, 0,
            "a mismatched registration must contribute no independent evidence"
        );
        // The recorded reasons are the downstream TooFewEligibleTrials /
        // TooFewIndependentTerminalClusters rather than
        // MaterialContextProtocolOutcomeContinuityOrAuthorityChange: the ineligible trial is
        // dropped before its own reason reaches the published set. The refusal is what this
        // ticket needs; the coarser reason is recorded here so the behaviour is not mistaken
        // for a bug later.
    }

    #[test]
    fn remediation_math_02_unforeseen_unfavorable_still_derives() {
        let one = Rational::one();
        let two = Rational::new(2, 1);
        for (numerator, denominator, round_up) in [(1, 20, false), (1, 40, false), (39, 40, true)] {
            beta_quantile_rounded(
                &one,
                &two,
                &Rational::new(numerator, denominator),
                6,
                128,
                round_up,
            )
            .unwrap();
        }
        let (mut records, roster, mut input) = exact_cut();
        let registered = input.declarations[0].content_digest.clone();
        let PersistedRecord::Resolution { wire } = &mut records[2].record else {
            unreachable!();
        };
        wire.content.bearing = ResolutionBearing::Contradicts;
        wire.content_digest = digest_value(&wire.content).unwrap();
        rebind_declaration(&mut input, &records);
        assert_eq!(input.declarations[0].content_digest, registered);
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert_eq!(snapshot.content.counts.raw_unfavorable, 1);
        assert_eq!(snapshot.content.counts.raw_favorable, 0);
        assert!(matches!(
            snapshot.content.reliability,
            DerivedReliability::Published { .. }
        ));
    }

    #[test]
    fn remediation_math_03_transitive_declared_dependencies_collapse_permutation_invariant() {
        let (mut records, mut roster, mut input) = exact_cut();
        append_trial(
            &mut records,
            &mut roster,
            &mut input,
            2,
            "source-1",
            "dependency-2",
            ResolutionBearing::Corroborates,
        );
        append_trial(
            &mut records,
            &mut roster,
            &mut input,
            3,
            "source-1",
            "dependency-3",
            ResolutionBearing::Corroborates,
        );
        records[3]
            .authority
            .independence_dependencies
            .insert(UpstreamFactId::new("dependency-1").unwrap());
        records[6]
            .authority
            .independence_dependencies
            .insert(UpstreamFactId::new("dependency-2").unwrap());
        let first = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        input.declarations.reverse();
        let permuted = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert_eq!(first.content.counts.raw_favorable, 1);
        assert_eq!(first.content.counts.effective_independent_clusters, 0);
        assert!(
            abstention_reasons(&first)
                .contains(&ReliabilityAbstentionReason::CommonControlUnavailable)
        );
        assert_eq!(first.content.counts, permuted.content.counts);
        assert_eq!(first.content.reliability, permuted.content.reliability);
        assert_eq!(
            first.content.dependency_cluster_digests,
            permuted.content.dependency_cluster_digests
        );
    }

    #[test]
    fn remediation_math_03_same_controller_adjudication_abstains_even_for_singleton() {
        let (records, mut roster, input) = exact_cut();
        ensure_roster(&mut roster, "resolver-1", "control-1");
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
        assert_eq!(snapshot.content.counts.effective_independent_clusters, 0);
        assert!(
            abstention_reasons(&snapshot)
                .contains(&ReliabilityAbstentionReason::CommonControlUnavailable)
        );
    }

    #[test]
    fn remediation_math_03_partition_caps_vary_independently() {
        let (mut records, mut roster, mut input) = exact_cut();
        for index in 2..=4 {
            append_trial(
                &mut records,
                &mut roster,
                &mut input,
                index,
                "source-1",
                &format!("partition-dependency-{index}"),
                ResolutionBearing::Corroborates,
            );
        }
        ensure_roster(&mut roster, "resolver-1", "reciprocal-a");
        ensure_roster(&mut roster, "resolver-2", "reciprocal-a");
        ensure_roster(&mut roster, "resolver-3", "reciprocal-b");
        ensure_roster(&mut roster, "resolver-4", "reciprocal-b");
        let base = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        assert_eq!(base.content.counts.raw_favorable, 4);
        assert_eq!(base.content.counts.effective_independent_clusters, 2);
        let mut reciprocal = parameters().content;
        reciprocal.caps.reciprocal_group = Rational::one();
        let reciprocal_snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            PassportDerivationParameterSet::build(reciprocal).unwrap(),
            input.clone(),
        )
        .unwrap();
        assert_eq!(
            reciprocal_snapshot.content.counts.effective_favorable,
            Rational::new(2, 1)
        );
        let mut principal = parameters().content;
        principal.caps.principal = Rational::one();
        let principal_snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            PassportDerivationParameterSet::build(principal).unwrap(),
            input.clone(),
        )
        .unwrap();
        assert_eq!(
            principal_snapshot.content.counts.effective_favorable,
            Rational::one()
        );
        let mut control = parameters().content;
        control.caps.control_group = Rational::one();
        let mut control_roster = roster.clone();
        for index in 1..=4 {
            ensure_roster(
                &mut control_roster,
                &format!("observer-{index}"),
                "shared-outcome-control",
            );
        }
        let control_snapshot = derive_from_cut(
            &records,
            &control_roster,
            digest64('7'),
            &application(),
            PassportDerivationParameterSet::build(control).unwrap(),
            input,
        )
        .unwrap();
        assert_eq!(
            control_snapshot.content.counts.effective_favorable,
            Rational::one()
        );
        assert_eq!(
            control_snapshot
                .content
                .counts
                .effective_independent_clusters,
            1
        );
        assert_ne!(
            reciprocal_snapshot.content.counts.effective_favorable,
            principal_snapshot.content.counts.effective_favorable
        );
    }

    #[test]
    fn remediation_math_03_unknown_terminal_control_abstains_for_each_singleton_role() {
        for handle in ["resolver-1", "observer-1"] {
            let (records, mut roster, input) = exact_cut();
            let membership = MembershipHandle::new(handle).unwrap();
            let entry = roster
                .content
                .entries
                .iter_mut()
                .find(|entry| entry.membership_handle == membership)
                .unwrap();
            entry.disposition = ContinuityDisposition::Contested;
            roster.content_digest = digest_value(&roster.content).unwrap();
            let snapshot = derive_from_cut(
                &records,
                &roster,
                digest64('7'),
                &application(),
                parameters(),
                input,
            )
            .unwrap();
            assert_eq!(snapshot.content.counts.raw_favorable, 1);
            assert_eq!(snapshot.content.counts.effective_independent_clusters, 0);
            assert!(
                abstention_reasons(&snapshot)
                    .contains(&ReliabilityAbstentionReason::CommonControlUnavailable)
            );
        }
    }

    #[test]
    fn remediation_math_04_duplicate_permutation_and_unrelated_population_are_invariant() {
        let (mut records, mut roster, mut input) = exact_cut();
        let baseline = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        input.declarations.push(input.declarations[0].clone());
        let duplicated = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        assert_eq!(baseline.content.counts, duplicated.content.counts);
        assert_eq!(baseline.content.reliability, duplicated.content.reliability);
        assert_eq!(
            baseline.content.dependency_cluster_digests,
            duplicated.content.dependency_cluster_digests
        );
        append_trial(
            &mut records,
            &mut roster,
            &mut input,
            2,
            "source-1",
            "dependency-1",
            ResolutionBearing::Corroborates,
        );
        ensure_roster(&mut roster, "observer-2", "control-2");
        ensure_roster(&mut roster, "resolver-2", "control-3");
        let first = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        assert_eq!(first.content.counts.raw_favorable, 1);
        assert_eq!(first.content.counts.mature_resolution_rate, Rational::one());
        assert_eq!(first.content.counts.mature_unresolved_count, 0);
        input.declarations.reverse();
        let reversed = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        assert_eq!(first.content.counts, reversed.content.counts);
        assert_eq!(first.content.reliability, reversed.content.reliability);
        assert_eq!(
            first.content.dependency_cluster_digests,
            reversed.content.dependency_cluster_digests
        );

        let mut extra = records[0].clone();
        if let PersistedRecord::Assessment { wire } = &mut extra.record {
            wire.content.assessment_id = AssessmentId::new("assessment-unrelated").unwrap();
            wire.content.envelope.idempotency_key =
                IdempotencyKey::new("assessment-unrelated").unwrap();
            // Unrelated means out of this key's authenticated scope: an Adverse assessment
            // can never register a Favorable trial, so its commitments are never required
            // to be explained by this derivation's declaration set.
            wire.content.direction = AssessmentDirection::Adverse;
            wire.content_digest = digest_value(&wire.content).unwrap();
        }
        records.push(extra);
        let with_unrelated_record = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        assert_eq!(
            with_unrelated_record.content.counts,
            reversed.content.counts
        );
        assert_eq!(
            with_unrelated_record.content.reliability,
            reversed.content.reliability
        );

        let extra_digest = records.last().unwrap().record.content_digest().to_owned();
        let mut other = input.declarations[0].content.clone();
        other.protocol_id = "other-protocol".into();
        other.assessment_id = AssessmentId::new("assessment-unrelated").unwrap();
        other.assessment_digest = extra_digest;
        other.outcome_digest.clear();
        other.resolution_digest.clear();
        let mut other_declaration = TrialEligibilityDeclaration::build(other).unwrap();
        other_declaration.schema_version = "unrelated-population-wire/1".into();
        records.last_mut().unwrap().protected_references = vec![ProtectedContentReference {
            content_sha256: other_declaration.content_digest.clone(),
            custodian_application_id: ApplicationId::new("application-1").unwrap(),
        }];
        input.declarations.push(other_declaration);
        let mut other_outcome = input.declarations[0].content.clone();
        other_outcome.outcome_type = OutcomeTypeId::new("unrelated-outcome-family").unwrap();
        input
            .declarations
            .push(TrialEligibilityDeclaration::build(other_outcome).unwrap());
        let with_unrelated_declaration = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert_eq!(
            with_unrelated_declaration.content.counts,
            reversed.content.counts
        );
        assert_eq!(
            with_unrelated_declaration.content.reliability,
            reversed.content.reliability
        );
        assert_eq!(
            with_unrelated_declaration
                .content
                .dependency_cluster_digests,
            reversed.content.dependency_cluster_digests
        );
    }

    #[test]
    fn remediation_math_04_unresolved_and_mixed_maturity_are_order_independent() {
        let (mut records, roster, mut input) = exact_cut();
        input.declarations[0].content.outcome_digest.clear();
        input.declarations[0].content.resolution_digest.clear();
        input.declarations[0] =
            TrialEligibilityDeclaration::build(input.declarations[0].content.clone()).unwrap();
        records.truncate(1);
        let unresolved = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        assert_eq!(unresolved.content.counts.mature_unresolved_count, 1);
        assert_eq!(
            unresolved.content.counts.mature_resolution_rate,
            Rational::zero()
        );

        input.declarations.push(input.declarations[0].clone());
        let duplicated_unresolved = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert_eq!(
            unresolved.content.counts,
            duplicated_unresolved.content.counts
        );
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
        input.declarations[0].content.maturity_horizon_seconds = 2_000;
        input.declarations[0].content.outcome_digest.clear();
        input.declarations[0].content.resolution_digest.clear();
        input.declarations[0] =
            TrialEligibilityDeclaration::build(input.declarations[0].content.clone()).unwrap();
        records[0].protected_references = vec![ProtectedContentReference {
            content_sha256: input.declarations[0].content_digest.clone(),
            custodian_application_id: ApplicationId::new("application-1").unwrap(),
        }];
        // The first trial is genuinely unresolved in this cut, not a cleared binding to
        // its still-active durable outcome and resolution.
        records.drain(1..3);
        let mixed_a = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        input.declarations.reverse();
        let mixed_b = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert_eq!(mixed_a.content.counts.raw_favorable, 1);
        assert_eq!(
            mixed_a.content.counts.mature_resolution_rate,
            Rational::zero()
        );
        assert_eq!(mixed_a.content.counts.mature_unresolved_count, 0);
        assert_eq!(mixed_a.content.counts, mixed_b.content.counts);
        assert_eq!(mixed_a.content.reliability, mixed_b.content.reliability);
    }

    fn rational_power(base: &Rational, exponent: u32) -> Rational {
        (0..exponent).fold(Rational::one(), |value, _| &value * base)
    }

    #[test]
    fn remediation_math_05_tiny_upper_bound_encloses_independent_decimal_oracle() {
        let alpha: Rational =
            "4565734503139250752470978910609866684572572942632772757567527/125000000000000000000000000000000000000000000000000000000000000"
                .parse()
                .unwrap();
        let lower = beta_quantile_rounded(
            &alpha,
            &Rational::one(),
            &Rational::new(39, 40),
            9,
            128,
            false,
        )
        .unwrap();
        let upper = beta_quantile_rounded(
            &alpha,
            &Rational::one(),
            &Rational::new(39, 40),
            9,
            128,
            true,
        )
        .unwrap();
        // Python Decimal(110), evaluating p^(1/a) independently of this implementation, gives
        // 0.500000000000000000000000000000000000000000000000000000000000005389...
        let denominator = format!("1{}", "0".repeat(63));
        let oracle_floor: Rational = format!(
            "{}/{}",
            "500000000000000000000000000000000000000000000000000000000000005", denominator
        )
        .parse()
        .unwrap();
        let oracle_ceiling: Rational = format!(
            "{}/{}",
            "500000000000000000000000000000000000000000000000000000000000006", denominator
        )
        .parse()
        .unwrap();
        assert!(lower <= oracle_floor);
        assert!(oracle_ceiling <= upper);
        assert_eq!(lower.to_string().parse::<Rational>().unwrap(), lower);
        assert_eq!(upper.to_string().parse::<Rational>().unwrap(), upper);
    }

    #[test]
    fn remediation_math_05_closed_forms_have_independent_algebraic_enclosures() {
        for shape in [2, 5, 10] {
            for probability in [Rational::new(1, 40), Rational::new(39, 40)] {
                let lower = beta_quantile_rounded(
                    &Rational::new(shape, 1),
                    &Rational::one(),
                    &probability,
                    9,
                    256,
                    false,
                )
                .unwrap();
                let upper = beta_quantile_rounded(
                    &Rational::new(shape, 1),
                    &Rational::one(),
                    &probability,
                    9,
                    256,
                    true,
                )
                .unwrap();
                assert!(rational_power(&lower, shape as u32) <= probability);
                assert!(rational_power(&upper, shape as u32) >= probability);

                let complement = &Rational::one() - &probability;
                let reflected_lower = beta_quantile_rounded(
                    &Rational::one(),
                    &Rational::new(shape, 1),
                    &probability,
                    9,
                    256,
                    false,
                )
                .unwrap();
                let reflected_upper = beta_quantile_rounded(
                    &Rational::one(),
                    &Rational::new(shape, 1),
                    &probability,
                    9,
                    256,
                    true,
                )
                .unwrap();
                assert!(
                    rational_power(&(&Rational::one() - &reflected_lower), shape as u32)
                        >= complement
                );
                assert!(
                    rational_power(&(&Rational::one() - &reflected_upper), shape as u32)
                        <= complement
                );
            }
        }
        let mixed_alpha = Rational::new(3, 2);
        let mixed_beta = Rational::new(5, 2);
        let mixed_p = Rational::new(1, 20);
        let mixed_lower =
            beta_quantile_rounded(&mixed_alpha, &mixed_beta, &mixed_p, 9, 256, false).unwrap();
        let mixed_upper =
            beta_quantile_rounded(&mixed_alpha, &mixed_beta, &mixed_p, 9, 256, true).unwrap();
        assert!(mixed_lower <= mixed_upper);
        assert!(&mixed_upper - &mixed_lower <= Rational::new(2, 1_000_000_000));
        let limits = ratahq_engine::beta::BetaLimits::default();
        let cdf_lower = ratahq_engine::beta::regularized_incomplete_beta_bounds(
            &mixed_alpha,
            &mixed_beta,
            &mixed_lower,
            &limits,
        )
        .unwrap();
        let cdf_upper = ratahq_engine::beta::regularized_incomplete_beta_bounds(
            &mixed_alpha,
            &mixed_beta,
            &mixed_upper,
            &limits,
        )
        .unwrap();
        assert!(cdf_lower.0 <= mixed_p && mixed_p <= cdf_upper.1);
        assert!(exp_positive(&Rational::new(3, 1), 64).is_ok());
        assert!(matches!(
            exp_positive(&Rational::new(65, 1), 64),
            Err(ReliabilityDerivationError::ArithmeticUnavailable)
        ));
        assert!(matches!(
            exp_positive(&Rational::new(64, 1), 64),
            Err(ReliabilityDerivationError::ArithmeticUnavailable)
        ));
    }

    #[test]
    fn remediation_math_05_wilson_lower_bound_matches_independent_references() {
        // Pinned to the exact published value, not a window. The 2026-09-08 independent
        // review showed the previous `<= 396773/1000000 && >= 396770/1000000` window cannot
        // see sub-ulp internal error: returning a lower bracket from `certified_sqrt_upper`
        // falsifies its certified-upper claim outright and still lands inside the window.
        // 396773/1000000 is the value an independent Python `Decimal`-100 oracle predicts.
        let wilson = wilson_lower_bound(7, 3, &Rational::new(2_401, 625), 6).unwrap();
        assert_eq!(
            wilson,
            Rational::new(396_773, 1_000_000),
            "wilson_lower_bound(7, 3, 2401/625, 6) must equal the oracle value exactly"
        );
        assert_eq!(wilson.to_string().parse::<Rational>().unwrap(), wilson);
        assert_eq!(
            wilson_lower_bound(0, 0, &Rational::new(2_401, 625), 6).unwrap(),
            Rational::zero()
        );
        for (successes, z_squared) in [
            (1, Rational::new(1, 100)),
            (5, Rational::new(2_401, 625)),
            (1_024, Rational::new(1_024, 1)),
        ] {
            assert_eq!(
                wilson_lower_bound(0, successes, &z_squared, 6).unwrap(),
                Rational::zero()
            );
            // For all successes Wilson simplifies algebraically to n/(n+z²).
            let n = Rational::new(successes as i64, 1);
            let exact = n.checked_div(&(&n + &z_squared)).unwrap();
            let lower = wilson_lower_bound(successes, 0, &z_squared, 6).unwrap();
            assert!(lower <= exact);
            assert!(&exact - &lower <= Rational::new(1, 1_000_000));
        }
    }

    #[test]
    fn remediation_math_06_wire_guard_abstains_on_exact_65_digit_posterior_before_intervals() {
        let cap: Rational = "1/9999999999999999999999999999999999999999999999999999999999999999"
            .parse()
            .unwrap();
        let widened_alpha = &Rational::one() + &cap;
        assert_eq!(
            widened_alpha.to_string(),
            "10000000000000000000000000000000000000000000000000000000000000000/9999999999999999999999999999999999999999999999999999999999999999"
        );
        assert!(!widened_alpha.is_encodable());
        assert!(matches!(
            checked_posterior_shapes(&Rational::one(), &Rational::one(), &cap, &Rational::zero(),),
            Err(ReliabilityDerivationError::ArithmeticUnavailable)
        ));

        let (records, roster, input) = exact_cut();
        let mut content = parameters().content;
        content.caps.individual = cap;
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            PassportDerivationParameterSet::build(content).unwrap(),
            input,
        )
        .unwrap();
        assert!(
            abstention_reasons(&snapshot)
                .contains(&ReliabilityAbstentionReason::ArithmeticUnavailable)
        );
    }

    #[test]
    fn remediation_math_06_adjacent_64_digit_posterior_publishes_and_round_trips() {
        let cap: Rational = "1/999999999999999999999999999999999999999999999999999999999999999"
            .parse()
            .unwrap();
        let (_, _, mean) =
            checked_posterior_shapes(&Rational::one(), &Rational::one(), &cap, &Rational::zero())
                .unwrap();
        assert_eq!(
            mean.to_string(),
            "1000000000000000000000000000000000000000000000000000000000000000/1999999999999999999999999999999999999999999999999999999999999999"
        );
        assert!(mean.is_encodable());

        let (records, roster, input) = exact_cut();
        let mut content = parameters().content;
        content.caps.individual = cap;
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            PassportDerivationParameterSet::build(content).unwrap(),
            input,
        )
        .unwrap();
        let bytes = serde_json::to_vec(&snapshot).unwrap();
        assert_eq!(
            serde_json::from_slice::<ReliabilitySnapshot>(&bytes).unwrap(),
            snapshot
        );
    }

    #[test]
    fn remediation_math_06_published_rationals_round_trip_fromstr() {
        let (records, roster, input) = exact_cut();
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        let DerivedReliability::Published { estimate } = &snapshot.content.reliability else {
            panic!("expected publication");
        };
        for value in [
            &estimate.posterior_mean,
            &estimate.baseline_distance_from_prior,
            &estimate.conservative_lower_quantile,
            &estimate.central_interval_lower,
            &estimate.central_interval_upper,
            &snapshot.content.counts.effective_favorable,
            &snapshot.content.counts.effective_unfavorable,
            &snapshot.content.counts.mature_resolution_rate,
            &snapshot.content.counts.maximum_control_group_share,
            &snapshot.content.comparators.local_unpooled_beta_mean,
            &snapshot.content.comparators.wilson_lower_bound,
        ] {
            assert!(value.is_encodable());
            assert_eq!(
                value.to_string().parse::<Rational>().unwrap(),
                value.clone()
            );
        }
        let bytes = serde_json::to_vec(&snapshot).unwrap();
        let parsed: ReliabilitySnapshot = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed, snapshot);
        for encoded in [
            "1/3",
            "-1/3",
            "9999999999999999999999999999999999999999999999999999999999999999/1",
            "1/9999999999999999999999999999999999999999999999999999999999999999",
        ] {
            let value: Rational = encoded.parse().unwrap();
            assert!(value.is_encodable());
            assert_eq!(value.to_string().parse::<Rational>().unwrap(), value);
        }
    }

    /// MATH-09: stewardship stays quarantined, and the ticket's own regression proves it.
    ///
    /// Codex C reopened MATH-09 over related-evidence matching, an ignored `constructive_kind`
    /// and a vacuous source-binding test. None of that code exists now: the scoring path was
    /// removed rather than repaired, `eligible_records` and `bonus` are constructed empty and
    /// zero, and `PassportDerivationParameterSet` refuses any non-zero
    /// `stewardship_bonus_ceiling`.
    ///
    /// That refusal was only covered by `every_governed_parameter_bound_refuses`, which the
    /// `remediation_math_09` filter does not run, so deleting the ceiling guard left this
    /// ticket's regression green. This test puts the quarantine under MATH-09's own name.
    #[test]
    fn remediation_math_09_stewardship_stays_quarantined_and_unscorable() {
        // The governed ceiling may not be lifted: enabling stewardship scoring is a parameter
        // change this schema refuses outright, not a runtime toggle.
        let mut lifted = parameters().content;
        lifted.stewardship_bonus_ceiling = Rational::new(1, 10);
        assert!(
            PassportDerivationParameterSet::build(lifted).is_err(),
            "a non-zero stewardship bonus ceiling must be refused at parameter admission"
        );

        // And a real derivation emits no affirmative stewardship of any kind.
        let (records, roster, input) = exact_cut();
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input,
        )
        .unwrap();
        assert!(
            snapshot.content.stewardship.eligible_records.is_empty(),
            "no record may be claimed as stewardship-eligible while the contract is absent"
        );
        assert!(
            snapshot.content.stewardship.bonus.is_zero(),
            "the stewardship bonus must remain exactly zero"
        );
    }

    #[test]
    fn remediation_math_09_zero_bonus_emits_no_affirmative_stewardship_eligibility() {
        let (records, roster, input) = exact_cut();
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        assert!(snapshot.content.stewardship.eligible_records.is_empty());
        assert_eq!(snapshot.content.stewardship.bonus, Rational::zero());
        assert_eq!(snapshot.content.input_records.len(), 3);

        let mut legacy_input = serde_json::to_value(input).unwrap();
        legacy_input
            .as_object_mut()
            .unwrap()
            .insert("stewardship".into(), serde_json::json!([]));
        assert!(
            serde_json::from_value::<ReliabilityDerivationInput>(legacy_input).is_err(),
            "schema v3 must not accept unauthenticated stewardship assertions"
        );
    }

    #[test]
    fn remediation_math_10_schema_v3_removes_inert_options_and_build_identity_claims() {
        let parameter_set = parameters();
        let encoded_parameters = serde_json::to_value(&parameter_set.content).unwrap();
        let parameter_object = encoded_parameters.as_object().unwrap();
        for retired in [
            "exact_context_fallback",
            "maturity_horizon_seconds",
            "calibration_rule",
            "recency_decay",
            "vocabulary_transfer",
            "transfer_family_strength",
            "maximum_context_count",
            "drift_shutdown_limit",
            "rollback_on_manifest_mismatch",
        ] {
            assert!(!parameter_object.contains_key(retired));
            let mut with_retired = encoded_parameters.clone();
            with_retired
                .as_object_mut()
                .unwrap()
                .insert(retired.to_owned(), serde_json::Value::Bool(true));
            assert!(
                serde_json::from_value::<PassportDerivationParameterSetContent>(with_retired)
                    .is_err()
            );
        }

        let mut legacy_parameters = parameter_set.clone();
        legacy_parameters.schema_version = "ratahq-passport-derivation-parameters/2".into();
        assert!(matches!(
            PassportDerivationParameterSet::admit(legacy_parameters),
            Err(ReliabilityDerivationError::ParameterSchemaRefused)
        ));

        let (records, roster, input) = exact_cut();
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameter_set.clone(),
            input.clone(),
        )
        .unwrap();
        let encoded_snapshot = serde_json::to_value(&snapshot).unwrap();
        assert!(
            !encoded_snapshot["content"]
                .as_object()
                .unwrap()
                .contains_key("code_build_identity")
        );
        let estimate = encoded_snapshot["content"]["reliability"]["estimate"]
            .as_object()
            .unwrap();
        assert!(estimate.contains_key("baseline_distance_from_prior"));
        assert!(!estimate.contains_key("calibration_delta_from_baseline"));

        let mut legacy_snapshot = snapshot;
        legacy_snapshot.schema_version = "ratahq-reliability-snapshot/2".into();
        assert!(matches!(
            verify_snapshot_from_cut(
                &records,
                &roster,
                digest64('7'),
                &application(),
                &legacy_snapshot,
                &parameter_set
            ),
            Err(ReliabilityDerivationError::SnapshotReplayMismatch)
        ));
        let mut legacy_declaration = input.declarations[0].clone();
        legacy_declaration.schema_version = "ratahq-trial-eligibility-declaration/2".into();
        assert!(matches!(
            legacy_declaration.validate_digest(),
            Err(ReliabilityDerivationError::TrialDeclarationRefused)
        ));

        let mut documented = parameters().content;
        documented.baseline_mode = BaselineMode::DocumentedContext;
        documented.context_baseline = Rational::new(1, 10);
        let documented = PassportDerivationParameterSet::build(documented).unwrap();
        // Posterior Beta(6/5, 9/5) now publishes certified quantile bounds via beta_quantile_bounds.
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            documented,
            input,
        )
        .unwrap();
        let DerivedReliability::Published { estimate } = &snapshot.content.reliability else {
            panic!("Beta(6/5, 9/5) must publish via certified beta quantile");
        };
        assert_eq!(estimate.posterior_mean, Rational::new(2, 5));
        let alpha = Rational::new(6, 5);
        let beta_shape = Rational::new(9, 5);
        let limits = ratahq_engine::beta::BetaLimits::default();
        let at_lower = ratahq_engine::beta::regularized_incomplete_beta_bounds(
            &alpha,
            &beta_shape,
            &estimate.conservative_lower_quantile,
            &limits,
        )
        .unwrap();
        assert!(at_lower.0 <= Rational::new(1, 20));
        let at_upper = ratahq_engine::beta::regularized_incomplete_beta_bounds(
            &alpha,
            &beta_shape,
            &estimate.central_interval_upper,
            &limits,
        )
        .unwrap();
        assert!(at_upper.1 >= Rational::new(39, 40));
        let mut local_wrong = parameters().content;
        local_wrong.context_baseline = Rational::new(1, 10);
        assert!(PassportDerivationParameterSet::build(local_wrong).is_err());
        let mut leave_one_out = parameters().content;
        leave_one_out.baseline_mode = BaselineMode::LeaveOneSourceOut;
        assert!(PassportDerivationParameterSet::build(leave_one_out).is_err());
    }

    /// N04: an admitted principal cap (`1/(10^64 - 1)`, exactly 64 digits) whose capped share
    /// needs a 65-digit denominator must produce a valid `ArithmeticUnavailable`-abstained
    /// snapshot with zero effective counts — never a request-level refusal and never a
    /// silently rounded or truncated weight.
    #[test]
    fn review_arithmetic_capped_principal_weight_unavailable_abstains() {
        let cap: Rational = "1/9999999999999999999999999999999999999999999999999999999999999999"
            .parse()
            .unwrap();
        assert_eq!(
            cap.checked_div(&Rational::new(2, 1)).unwrap().to_string(),
            "1/19999999999999999999999999999999999999999999999999999999999999998",
            "the two-principal share must need the unencodable 65-digit denominator"
        );

        let (mut records, mut roster, mut input) = exact_cut();
        append_trial(
            &mut records,
            &mut roster,
            &mut input,
            2,
            "source-1",
            "dependency-2",
            ResolutionBearing::Contradicts,
        );
        let mut content = parameters().content;
        content.caps.principal = cap;
        let parameters = PassportDerivationParameterSet::build(content).unwrap();
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters.clone(),
            input,
        )
        .unwrap();
        assert_eq!(
            abstention_reasons(&snapshot),
            &[ReliabilityAbstentionReason::ArithmeticUnavailable]
                .into_iter()
                .collect()
        );
        // Effective counts are honestly zero — no invented or silently rounded weights — while
        // the raw tallies still report the authenticated evidence.
        assert_eq!(
            snapshot.content.counts.effective_favorable,
            Rational::zero()
        );
        assert_eq!(
            snapshot.content.counts.effective_unfavorable,
            Rational::zero()
        );
        assert!(!snapshot.content.comparators.wilson_only_available);
        assert_eq!(snapshot.content.counts.raw_favorable, 1);
        assert_eq!(snapshot.content.counts.raw_unfavorable, 1);
        let bytes = serde_json::to_vec(&snapshot).unwrap();
        assert_eq!(
            serde_json::from_slice::<ReliabilitySnapshot>(&bytes).unwrap(),
            snapshot
        );
        verify_snapshot_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            &snapshot,
            &parameters,
        )
        .unwrap();
    }

    /// N04: an admitted `wilson_z_squared` (~8.5e11) whose exact certified square-root bracket
    /// overflows the i64 grid at 9 published places must not refuse the request. The snapshot
    /// publishes with the always-valid conservative Wilson lower bound of exactly zero — a
    /// certified bound, not an invented estimate or a relaxed certification.
    #[test]
    fn review_arithmetic_huge_wilson_z_squared_publishes_conservative_zero() {
        let (records, roster, input) = exact_cut();
        let mut content = parameters().content;
        content.wilson_z_squared = Rational::new(850_000_000_000, 1);
        content.quantile_decimal_places = 9;
        let parameters = PassportDerivationParameterSet::build(content).unwrap();
        let snapshot = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters.clone(),
            input,
        )
        .unwrap();
        assert!(
            matches!(
                snapshot.content.reliability,
                DerivedReliability::Published { .. }
            ),
            "the main reliability estimate must still publish; only the Wilson diagnostic
             is unavailable"
        );
        let wilson = &snapshot.content.comparators.wilson_lower_bound;
        assert_eq!(*wilson, Rational::zero());
        assert!(wilson.is_encodable());
        let bytes = serde_json::to_vec(&snapshot).unwrap();
        assert_eq!(
            serde_json::from_slice::<ReliabilitySnapshot>(&bytes).unwrap(),
            snapshot
        );
        verify_snapshot_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            &snapshot,
            &parameters,
        )
        .unwrap();
    }

    #[test]
    fn derive_reliability_snapshot_from_cut_matches_derive_from_cut() {
        let (records, roster, input) = exact_cut();
        let cut = AuthenticatedDerivationCut {
            tenant_id: TenantId::new("tenant-1").unwrap(),
            tenant_evidence_revision: 0,
            records: records.clone(),
            expiries: crate::evidence_persistence::distinct_expiries(&records),
            areas: crate::trust_evidence::AreaIndex::default(),
            roster: Some(roster.clone()),
            manifest_digest: digest64('7'),
        };
        let expected = derive_from_cut(
            &records,
            &roster,
            digest64('7'),
            &application(),
            parameters(),
            input.clone(),
        )
        .unwrap();
        let actual =
            derive_reliability_snapshot_from_cut(&cut, &application(), parameters(), input)
                .unwrap();
        assert_eq!(actual, expected);
    }
}
