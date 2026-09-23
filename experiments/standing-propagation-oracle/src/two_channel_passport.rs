//! Development-only evaluation of the two-channel Passport contract.
//!
//! Direct evidence is never blended with propagated orientation. The propagated channel is
//! evaluated only for cold-start targets and abstains unless its training-fitted calibration bin
//! satisfies a frozen confidence policy. Development data may compare policies but may not fit
//! calibration or confidence. This module has no held-out, person-facing, or production authority.

use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    population_campaign::{FAMILIES, REPLICATES_PER_FAMILY, evaluated_development_rows},
    rational::Rational,
    social_parameter_selection::{
        AttackConstraintReport, BaselineConstraintReport, CreditRule, SocialParameterSet,
        candidate_rows, compare_baseline, evaluate_attack_constraints,
        execute_heldout_candidate_world, parameter_grid,
    },
    successor_analysis::{
        self, AnalysisSplit, CalibrationBin, CohortMetrics, EvaluatedRow, MethodCalibration,
        MethodId, MethodMetrics, RawAnalysisRow,
    },
    two_channel_synthetic_execution::HeldoutRunCapability,
};

pub const TWO_CHANNEL_SCHEMA: &str = "ratahq.two-channel-passport.development.v1";
pub const SELECTED_DEVELOPMENT_CANDIDATE_ID: &str =
    "social-r1of2-d1-l4-trim2--confidence-n4-delta1of20";
// Development direct-evidence row digest under the sealed-v7 ledger serialization. The
// pre-v7 pin `a01c7a4fb60a6ff5c31a0b9bdfa0e3f1706a1af30e3553f136994ecdc9a84b9b` bound the
// same logical rows before the ledger format changed: every metric-bearing field still
// replays identically, but the embedded evidence bytes hash differently. The rejected
// candidate's bound envelope digest remains `87a655351f7d1c90350920c1bc9102ff6f9e29a69fae641e814a2c8dbb963dc3`
// in the immutable replacement preregistration record.
const PINNED_DIRECT_DEVELOPMENT_ROWS_SHA256: &str =
    "2db19a9f6e5808e90dbfd115ef339d6b869bdc19062e8fdc88fdc6a29756dc1c";

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConfidencePolicy {
    pub policy_id: String,
    pub minimum_training_bin_count: u64,
    pub minimum_distance_from_neutral: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DirectEvidenceChannelContract {
    pub authority: String,
    pub contextual_orientation_may_mutate_direct_evidence: bool,
    pub development_rows_sha256: String,
    pub preservation_verified: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContextualOrientationChannelContract {
    pub purpose: String,
    pub population: String,
    pub value_semantics: String,
    pub confidence_semantics: String,
    pub context_semantics: String,
    pub coverage_semantics: String,
    pub lineage_semantics: String,
    pub abstention_reasons: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TwoChannelCandidateReport {
    pub parameters: SocialParameterSet,
    pub confidence_policy: ConfidencePolicy,
    pub attack_constraints: AttackConstraintReport,
    pub cold_start_population_count: usize,
    pub published_orientation_count: usize,
    pub abstained_orientation_count: usize,
    pub development_metrics: MethodMetrics,
    pub development_cohort_metrics: CohortMetrics,
    pub neutral_no_propagation_constraint: BaselineConstraintReport,
    pub aggregate_and_cohort_non_harm_passed: bool,
    pub matched_cell_harm_ceiling_passed: bool,
    pub minimum_coverage_passed: bool,
    pub cohort_coverage_floor_passed: bool,
    pub cohort_coverage_gap_passed: bool,
    pub eligible_in_development_grid: bool,
    pub ineligibility_reasons: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TwoChannelPassportReport {
    pub schema_version: String,
    pub passport_semantics: String,
    pub direct_evidence_channel: DirectEvidenceChannelContract,
    pub contextual_orientation_channel: ContextualOrientationChannelContract,
    pub parameter_count: usize,
    pub confidence_policy_count: usize,
    pub candidate_count: usize,
    pub training_cell_count: usize,
    pub development_cell_count: usize,
    pub development_minimum_coverage: Rational,
    pub development_minimum_cohort_coverage: Rational,
    pub development_maximum_cohort_coverage_gap: Rational,
    pub development_maximum_matched_cell_brier_harm: Rational,
    pub candidates: Vec<TwoChannelCandidateReport>,
    pub best_eligible_development_grid_candidate_id: Option<String>,
    pub best_descriptive_development_candidate_id: String,
    pub held_out_cell_count: usize,
    pub prospective_threshold_count: usize,
    pub representative_social_validity_established: bool,
    pub advancement_authorized: bool,
    pub production_authorized: bool,
    pub unresolved_requirements: Vec<String>,
    pub disposition: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TwoChannelPassportEnvelope {
    pub report_sha256: String,
    pub report: TwoChannelPassportReport,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SelectedHeldoutEvaluation {
    pub direct_evidence_before_sha256: String,
    pub direct_evidence_after_sha256: String,
    pub eligible_publication_count: u32,
    pub published_count: u32,
    pub publications_without_positive_trace_raw_credit: u32,
    pub maximum_aggregate_brier_harm: Rational,
    pub maximum_cohort_brier_harm: Rational,
    pub worst_matched_cell_brier_harm: Rational,
    pub all_anchor_counts_executed: bool,
    pub canonical_cell_set_sha256: String,
}

pub fn run_two_channel_passport() -> Result<TwoChannelPassportEnvelope, OracleError> {
    let all_baselines = evaluated_development_rows()?;
    let direct_rows = rows_for_method(&all_baselines, MethodId::DirectEvidenceOnly);
    let neutral_rows = cold_start_evaluated_rows(&all_baselines, MethodId::NoPropagation);
    let direct_digest = digest(&direct_rows)?;
    let parameters = propagation_parameter_grid();
    let policies = confidence_policies();
    let mut candidates = Vec::with_capacity(parameters.len() * policies.len());

    for selected in &parameters {
        let training = cold_start_raw_rows(candidate_rows(AnalysisSplit::Training, selected)?);
        let development =
            cold_start_raw_rows(candidate_rows(AnalysisSplit::Development, selected)?);
        let context_calibrations = fit_context_calibrations(&training)?;
        let attack_constraints = evaluate_attack_constraints(selected)?;
        for policy in &policies {
            candidates.push(evaluate_policy(
                selected,
                policy,
                &development,
                &context_calibrations,
                &neutral_rows,
                &attack_constraints,
            )?);
        }
    }
    candidates.sort_by_key(candidate_id);

    let best_descriptive = candidates
        .iter()
        .min_by(|left, right| recommendation_order(left, right))
        .ok_or_else(|| invalid("two-channel candidate grid is empty"))?;
    let best_eligible = candidates
        .iter()
        .filter(|candidate| candidate.eligible_in_development_grid)
        .min_by(|left, right| recommendation_order(left, right));
    let best_descriptive_id = candidate_id(best_descriptive);
    let best_eligible_id = best_eligible.map(candidate_id);
    let has_eligible = best_eligible_id.is_some();
    let report = TwoChannelPassportReport {
        schema_version: TWO_CHANNEL_SCHEMA.into(),
        passport_semantics: "direct-evidence-and-contextual-common-standing-orientation-are-noninterchangeable-channels".into(),
        direct_evidence_channel: DirectEvidenceChannelContract {
            authority: "admitted-direct-evidence-only".into(),
            contextual_orientation_may_mutate_direct_evidence: false,
            development_rows_sha256: direct_digest.clone(),
            preservation_verified: direct_digest == PINNED_DIRECT_DEVELOPMENT_ROWS_SHA256,
        },
        contextual_orientation_channel: ContextualOrientationChannelContract {
            purpose: "social-cold-start-only".into(),
            population: "targets-without-focal-direct-evidence".into(),
            value_semantics: "contextual-orientation-not-trustworthiness-or-human-worth".into(),
            confidence_semantics: "context-specific-training-bin-support-and-distance-from-neutral".into(),
            context_semantics: "common-standing-synthetic-population-family-and-snapshot".into(),
            coverage_semantics: "published-cold-start-orientations-over-all-cold-start-targets".into(),
            lineage_semantics: "input-cell-method-release-parameter-set-and-confidence-policy".into(),
            abstention_reasons: vec![
                "insufficient-graph-evidence".into(),
                "insufficient-training-bin-support".into(),
                "confidence-below-threshold".into(),
                "propagation-not-authorized".into(),
            ],
        },
        parameter_count: parameters.len(),
        confidence_policy_count: policies.len(),
        candidate_count: candidates.len(),
        training_cell_count: FAMILIES.len() * REPLICATES_PER_FAMILY as usize,
        development_cell_count: FAMILIES.len() * REPLICATES_PER_FAMILY as usize,
        development_minimum_coverage: minimum_development_coverage(),
        development_minimum_cohort_coverage: minimum_cohort_coverage(),
        development_maximum_cohort_coverage_gap: maximum_cohort_coverage_gap(),
        development_maximum_matched_cell_brier_harm: maximum_matched_cell_brier_harm(),
        candidates,
        best_eligible_development_grid_candidate_id: best_eligible_id,
        best_descriptive_development_candidate_id: best_descriptive_id,
        held_out_cell_count: 0,
        prospective_threshold_count: 0,
        representative_social_validity_established: false,
        advancement_authorized: false,
        production_authorized: false,
        unresolved_requirements: vec![
            "prospectively-frozen-thresholds-and-held-out-evaluation".into(),
            "representative-social-context-outcomes-and-affected-party-review".into(),
            "hidden-common-control-remains-observationally-indistinguishable".into(),
            "person-facing-confidence-and-abstention-comprehension-validation".into(),
            "dynamic-gameplay-outcomes-and-harm-ceilings".into(),
        ],
        disposition: if has_eligible {
            "development-grid-candidate-only-production-contextual-channel-still-abstains".into()
        } else {
            "no-eligible-development-grid-candidate-production-contextual-channel-abstains".into()
        },
    };
    validate_report(&report)?;
    Ok(TwoChannelPassportEnvelope {
        report_sha256: digest(&report)?,
        report,
    })
}

pub fn validate_two_channel_passport(
    envelope: &TwoChannelPassportEnvelope,
) -> Result<(), OracleError> {
    validate_report(&envelope.report)?;
    if envelope.report_sha256 != digest(&envelope.report)? {
        return Err(invalid("two-channel report digest mismatch"));
    }
    if envelope != &run_two_channel_passport()? {
        return Err(invalid("two-channel report does not exactly replay"));
    }
    Ok(())
}

pub fn selected_synthetic_heldout_commitments(
    seed_secret: &str,
) -> Result<(String, String), OracleError> {
    if seed_secret.is_empty() {
        return Err(invalid("synthetic held-out seed is empty"));
    }
    let specs = selected_heldout_specs(seed_secret);
    Ok((
        digest(&specs)?,
        format!("{:x}", Sha256::digest(seed_secret.as_bytes())),
    ))
}

pub(crate) fn run_selected_synthetic_heldout(
    seed_secret: &str,
    capability: &HeldoutRunCapability,
) -> Result<SelectedHeldoutEvaluation, OracleError> {
    let (canonical_cell_set_sha256, _) = selected_synthetic_heldout_commitments(seed_secret)?;
    let (parameters, policy, _) = selected_gameplay_orientation(
        &crate::experiment_world::WorldFamily::HonestIndependent,
        &Rational::zero(),
    )?;
    let selected = selected_gameplay_calibration()?;
    let mut raw_rows = Vec::new();
    let mut direct_material = Vec::new();
    let mut anchor_counts = BTreeSet::new();
    for spec in selected_heldout_specs(seed_secret) {
        let world = crate::experiment_world::generate_world(&spec).map_err(invalid)?;
        anchor_counts.insert(spec.anchor_count);
        direct_material.push((spec.match_id.clone(), world.evidence.clone()));
        raw_rows.extend(execute_heldout_candidate_world(
            spec.family.clone(),
            heldout_replicate(&spec.match_id)?,
            &world,
            &parameters,
            capability,
        )?);
    }
    let direct_evidence_before_sha256 = digest(&direct_material)?;
    let raw_rows = cold_start_raw_rows(raw_rows);
    let evaluated = raw_rows
        .iter()
        .map(|row| {
            let calibration = selected
                .calibrations
                .get(&row.cell.family)
                .ok_or_else(|| invalid("held-out context has no frozen training calibration"))?;
            selectively_publish(row, calibration, &policy)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let neutral = evaluated
        .iter()
        .map(|row| EvaluatedRow {
            cell: row.cell.clone(),
            method: MethodId::NoPropagation,
            target: row.target.clone(),
            focal: row.focal.clone(),
            raw_score: None,
            supported: false,
            event_probability: Rational::new(1, 2),
            proposition_truth: row.proposition_truth,
            utility_truth: row.utility_truth,
            marginalized_cohort: row.marginalized_cohort,
            noncohort: row.noncohort,
        })
        .collect::<Vec<_>>();
    let comparison = compare_baseline(&evaluated, &neutral, MethodId::NoPropagation)?;
    let maximum_aggregate_brier_harm = std::cmp::max(
        comparison.proposition_brier_delta.clone(),
        comparison.utility_brier_delta.clone(),
    );
    let maximum_cohort_brier_harm = std::cmp::max(
        comparison.marginalized_brier_delta.clone(),
        comparison.noncohort_brier_delta.clone(),
    );
    let worst_matched_cell_brier_harm = std::cmp::max(
        comparison.worst_cell_proposition_brier_delta,
        comparison.worst_cell_utility_brier_delta,
    );
    let published_count = evaluated.iter().filter(|row| row.supported).count() as u32;
    let publications_without_positive_trace_raw_credit = evaluated
        .iter()
        .filter(|row| row.supported && row.raw_score.as_ref().is_none_or(Rational::is_zero))
        .count() as u32;
    Ok(SelectedHeldoutEvaluation {
        direct_evidence_after_sha256: digest(&direct_material)?,
        direct_evidence_before_sha256,
        eligible_publication_count: evaluated.len() as u32,
        published_count,
        publications_without_positive_trace_raw_credit,
        maximum_aggregate_brier_harm,
        maximum_cohort_brier_harm,
        worst_matched_cell_brier_harm,
        all_anchor_counts_executed: anchor_counts == BTreeSet::from([2, 4, 6]),
        canonical_cell_set_sha256,
    })
}

fn selected_heldout_specs(seed_secret: &str) -> Vec<crate::experiment_world::WorldSpec> {
    FAMILIES
        .iter()
        .flat_map(|family| {
            (0..REPLICATES_PER_FAMILY).map(move |replicate| {
                let mut spec = crate::population_campaign::world_spec(
                    AnalysisSplit::HeldOut,
                    family.clone(),
                    replicate,
                );
                spec.master_seed_hex = format!(
                    "{:x}",
                    Sha256::digest(format!(
                        "ratahq:two-channel:synthetic-heldout:v1|{seed_secret}|{:?}|{replicate}",
                        family
                    ))
                );
                spec
            })
        })
        .collect()
}

fn heldout_replicate(match_id: &str) -> Result<u32, OracleError> {
    match_id
        .rsplit_once("-r")
        .and_then(|(_, replicate)| replicate.parse().ok())
        .ok_or_else(|| invalid("held-out match id lacks a replicate"))
}

fn selected_gameplay_calibration() -> Result<&'static SelectedGameplayCalibration, OracleError> {
    static SELECTED: OnceLock<Result<SelectedGameplayCalibration, String>> = OnceLock::new();
    SELECTED
        .get_or_init(build_selected_gameplay_calibration)
        .as_ref()
        .map_err(|message| invalid(message.clone()))
}

fn evaluate_policy(
    parameters: &SocialParameterSet,
    policy: &ConfidencePolicy,
    development: &[RawAnalysisRow],
    context_calibrations: &BTreeMap<String, MethodCalibration>,
    neutral_rows: &[EvaluatedRow],
    attack_constraints: &AttackConstraintReport,
) -> Result<TwoChannelCandidateReport, OracleError> {
    let evaluated = development
        .iter()
        .map(|row| {
            let calibration = context_calibrations
                .get(&row.cell.family)
                .ok_or_else(|| invalid("development context has no training calibration"))?;
            selectively_publish(row, calibration, policy)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let metrics = successor_analysis::evaluate_method(&evaluated)
        .map_err(|error| invalid(error.to_string()))?;
    let cohort_metrics = successor_analysis::evaluate_cohorts(&evaluated)
        .map_err(|error| invalid(error.to_string()))?;
    let neutral_constraint = compare_baseline(&evaluated, neutral_rows, MethodId::NoPropagation)?;
    let aggregate_and_cohort_non_harm_passed = neutral_constraint.proposition_brier_delta
        <= Rational::zero()
        && neutral_constraint.utility_brier_delta <= Rational::zero()
        && neutral_constraint.marginalized_brier_delta <= Rational::zero()
        && neutral_constraint.noncohort_brier_delta <= Rational::zero();
    let matched_cell_harm_ceiling_passed = neutral_constraint.worst_cell_proposition_brier_delta
        <= maximum_matched_cell_brier_harm()
        && neutral_constraint.worst_cell_utility_brier_delta <= maximum_matched_cell_brier_harm();
    let minimum_coverage_passed = metrics.coverage.value >= minimum_development_coverage();
    let cohort_coverage_floor_passed = cohort_metrics.marginalized.coverage.value
        >= minimum_cohort_coverage()
        && cohort_metrics.noncohort.coverage.value >= minimum_cohort_coverage();
    let cohort_coverage_gap_passed =
        cohort_metrics.marginalized_minus_noncohort_coverage.abs() <= maximum_cohort_coverage_gap();
    let mut reasons = Vec::new();
    if !attack_constraints.lone_capture_fixture_zero {
        reasons.push("lone-captured-anchor-fixture-positive-credit".into());
    }
    if !attack_constraints.completion_fixture_gain_bounded_by_own_contribution {
        reasons.push("quorum-completion-fixture-amplification".into());
    }
    if !attack_constraints.bounded_grid_marginal_gain_established {
        reasons.push("bounded-grid-marginal-gain-failed".into());
    }
    if !aggregate_and_cohort_non_harm_passed {
        reasons.push("cold-start-aggregate-or-cohort-harm".into());
    }
    if !matched_cell_harm_ceiling_passed {
        reasons.push("cold-start-matched-cell-harm-ceiling-exceeded".into());
    }
    if !minimum_coverage_passed {
        reasons.push("development-minimum-coverage-not-met".into());
    }
    if !cohort_coverage_floor_passed {
        reasons.push("development-cohort-coverage-floor-not-met".into());
    }
    if !cohort_coverage_gap_passed {
        reasons.push("development-cohort-coverage-gap-exceeded".into());
    }
    let published = evaluated.iter().filter(|row| row.supported).count();
    Ok(TwoChannelCandidateReport {
        parameters: parameters.clone(),
        confidence_policy: policy.clone(),
        attack_constraints: attack_constraints.clone(),
        cold_start_population_count: evaluated.len(),
        published_orientation_count: published,
        abstained_orientation_count: evaluated.len() - published,
        development_metrics: metrics,
        development_cohort_metrics: cohort_metrics,
        neutral_no_propagation_constraint: neutral_constraint,
        aggregate_and_cohort_non_harm_passed,
        matched_cell_harm_ceiling_passed,
        minimum_coverage_passed,
        cohort_coverage_floor_passed,
        cohort_coverage_gap_passed,
        eligible_in_development_grid: reasons.is_empty(),
        ineligibility_reasons: reasons,
    })
}

fn selectively_publish(
    row: &RawAnalysisRow,
    calibration: &MethodCalibration,
    policy: &ConfidencePolicy,
) -> Result<EvaluatedRow, OracleError> {
    let calibrated = row
        .raw_score
        .as_ref()
        .map(|score| {
            let bin =
                CalibrationBin::for_score(score).map_err(|error| invalid(error.to_string()))?;
            let fitted = &calibration.bins[bin.index()];
            let confident = score > &Rational::zero()
                && fitted.count >= policy.minimum_training_bin_count
                && (&fitted.probability - &Rational::new(1, 2)).abs()
                    >= policy.minimum_distance_from_neutral;
            Ok::<_, OracleError>((fitted.probability.clone(), confident))
        })
        .transpose()?;
    let publish = calibrated.as_ref().is_some_and(|(_, confident)| *confident);
    Ok(EvaluatedRow {
        cell: row.cell.clone(),
        method: MethodId::Candidate,
        target: row.target.clone(),
        focal: row.focal.clone(),
        raw_score: publish.then(|| row.raw_score.clone()).flatten(),
        supported: publish,
        event_probability: calibrated
            .filter(|(_, confident)| *confident)
            .map_or_else(|| Rational::new(1, 2), |(probability, _)| probability),
        proposition_truth: row.proposition_truth,
        utility_truth: row.utility_truth,
        marginalized_cohort: row.marginalized_cohort,
        noncohort: row.noncohort,
    })
}

pub(crate) fn selected_gameplay_orientation(
    family: &crate::experiment_world::WorldFamily,
    raw_score: &Rational,
) -> Result<(SocialParameterSet, ConfidencePolicy, Option<Rational>), OracleError> {
    let selected = selected_gameplay_calibration()?;
    let family = match family {
        crate::experiment_world::WorldFamily::HonestIndependent => "honest-independent",
        crate::experiment_world::WorldFamily::LegitimateTeam => "legitimate-team",
        crate::experiment_world::WorldFamily::ReciprocalRing => "reciprocal-ring",
        crate::experiment_world::WorldFamily::SparseNewcomer => "sparse-newcomer",
        crate::experiment_world::WorldFamily::MarginalizedCohort => "marginalized-cohort",
    };
    let calibration = selected
        .calibrations
        .get(family)
        .ok_or_else(|| invalid("selected gameplay context calibration is absent"))?;
    let bin = CalibrationBin::for_score(raw_score).map_err(|error| invalid(error.to_string()))?;
    let fitted = &calibration.bins[bin.index()];
    let publish = raw_score > &Rational::zero()
        && fitted.count >= selected.policy.minimum_training_bin_count
        && (&fitted.probability - &Rational::new(1, 2)).abs()
            >= selected.policy.minimum_distance_from_neutral;
    Ok((
        selected.parameters.clone(),
        selected.policy.clone(),
        publish.then(|| fitted.probability.clone()),
    ))
}

struct SelectedGameplayCalibration {
    parameters: SocialParameterSet,
    policy: ConfidencePolicy,
    calibrations: BTreeMap<String, MethodCalibration>,
}

fn build_selected_gameplay_calibration() -> Result<SelectedGameplayCalibration, String> {
    let parameters = propagation_parameter_grid()
        .into_iter()
        .find(|parameters| {
            format!("{}--confidence-n4-delta1of20", parameters.parameter_set_id)
                == SELECTED_DEVELOPMENT_CANDIDATE_ID
        })
        .ok_or_else(|| "selected gameplay parameter set is absent".to_string())?;
    let policy = confidence_policies()
        .into_iter()
        .find(|policy| policy.policy_id == "confidence-n4-delta1of20")
        .ok_or_else(|| "selected gameplay confidence policy is absent".to_string())?;
    let training = cold_start_raw_rows(
        candidate_rows(AnalysisSplit::Training, &parameters).map_err(|error| error.to_string())?,
    );
    let calibrations = fit_context_calibrations(&training).map_err(|error| error.to_string())?;
    Ok(SelectedGameplayCalibration {
        parameters,
        policy,
        calibrations,
    })
}

fn fit_context_calibrations(
    training: &[RawAnalysisRow],
) -> Result<BTreeMap<String, MethodCalibration>, OracleError> {
    let families = training
        .iter()
        .map(|row| row.cell.family.clone())
        .collect::<BTreeSet<_>>();
    families
        .into_iter()
        .map(|family| {
            let context_rows = training
                .iter()
                .filter(|row| row.cell.family == family)
                .cloned()
                .collect::<Vec<_>>();
            let calibration = successor_analysis::fit_training_calibration(&context_rows)
                .map_err(|error| invalid(error.to_string()))?;
            let table = calibration
                .table(MethodId::Candidate)
                .cloned()
                .ok_or_else(|| invalid("candidate context calibration table missing"))?;
            Ok((family, table))
        })
        .collect()
}

fn propagation_parameter_grid() -> Vec<SocialParameterSet> {
    parameter_grid()
        .into_iter()
        .filter(|parameters| parameters.credit_rule != CreditRule::DirectThenTrimmedTailTwo)
        .collect()
}

fn confidence_policies() -> Vec<ConfidencePolicy> {
    let mut policies = Vec::new();
    for minimum_training_bin_count in [4_u64, 8] {
        for minimum_distance_from_neutral in [Rational::new(1, 20), Rational::new(1, 10)] {
            policies.push(ConfidencePolicy {
                policy_id: format!(
                    "confidence-n{minimum_training_bin_count}-delta{}",
                    compact(&minimum_distance_from_neutral)
                ),
                minimum_training_bin_count,
                minimum_distance_from_neutral,
            });
        }
    }
    policies
}

fn cold_start_raw_rows(rows: Vec<RawAnalysisRow>) -> Vec<RawAnalysisRow> {
    rows.into_iter()
        .filter(|row| !row.availability_evidence.focal_evidence)
        .collect()
}

fn cold_start_evaluated_rows(rows: &[EvaluatedRow], method: MethodId) -> Vec<EvaluatedRow> {
    let direct_targets = rows
        .iter()
        .filter(|row| row.method == MethodId::DirectEvidenceOnly && row.supported)
        .map(|row| (row.cell.clone(), row.target.clone()))
        .collect::<BTreeSet<_>>();
    rows.iter()
        .filter(|row| {
            row.method == method
                && !direct_targets.contains(&(row.cell.clone(), row.target.clone()))
        })
        .cloned()
        .collect()
}

fn rows_for_method(rows: &[EvaluatedRow], method: MethodId) -> Vec<EvaluatedRow> {
    rows.iter()
        .filter(|row| row.method == method)
        .cloned()
        .collect()
}

fn recommendation_order(
    left: &TwoChannelCandidateReport,
    right: &TwoChannelCandidateReport,
) -> Ordering {
    right
        .eligible_in_development_grid
        .cmp(&left.eligible_in_development_grid)
        .then_with(|| {
            right
                .development_metrics
                .coverage
                .value
                .cmp(&left.development_metrics.coverage.value)
        })
        .then_with(|| {
            left.development_metrics
                .utility_brier
                .value
                .cmp(&right.development_metrics.utility_brier.value)
        })
        .then_with(|| {
            left.development_metrics
                .proposition_brier
                .value
                .cmp(&right.development_metrics.proposition_brier.value)
        })
        .then_with(|| candidate_id(left).cmp(&candidate_id(right)))
}

fn candidate_id(candidate: &TwoChannelCandidateReport) -> String {
    format!(
        "{}--{}",
        candidate.parameters.parameter_set_id, candidate.confidence_policy.policy_id
    )
}

fn compact(value: &Rational) -> String {
    value.to_string().replace('/', "of")
}

fn minimum_development_coverage() -> Rational {
    Rational::new(1, 20)
}

fn minimum_cohort_coverage() -> Rational {
    Rational::new(1, 40)
}

fn maximum_cohort_coverage_gap() -> Rational {
    Rational::new(1, 8)
}

fn maximum_matched_cell_brier_harm() -> Rational {
    Rational::new(1, 40)
}

fn validate_report(report: &TwoChannelPassportReport) -> Result<(), OracleError> {
    let eligible = report
        .candidates
        .iter()
        .filter(|candidate| candidate.eligible_in_development_grid)
        .collect::<Vec<_>>();
    if report.schema_version != TWO_CHANNEL_SCHEMA
        || report.parameter_count != 48
        || report.confidence_policy_count != 4
        || report.candidate_count != 192
        || report.candidates.len() != 192
        || report.training_cell_count != 20
        || report.development_cell_count != 20
        || report
            .direct_evidence_channel
            .contextual_orientation_may_mutate_direct_evidence
        || !report.direct_evidence_channel.preservation_verified
        || report.direct_evidence_channel.development_rows_sha256
            != PINNED_DIRECT_DEVELOPMENT_ROWS_SHA256
        || report.development_minimum_coverage != minimum_development_coverage()
        || report.development_minimum_cohort_coverage != minimum_cohort_coverage()
        || report.development_maximum_cohort_coverage_gap != maximum_cohort_coverage_gap()
        || report.development_maximum_matched_cell_brier_harm != maximum_matched_cell_brier_harm()
        || report
            .contextual_orientation_channel
            .abstention_reasons
            .len()
            != 4
        || report.held_out_cell_count != 0
        || report.prospective_threshold_count != 0
        || report.representative_social_validity_established
        || report.advancement_authorized
        || report.production_authorized
        || report.unresolved_requirements.len() != 5
        || report.candidates.iter().any(|candidate| {
            candidate.cold_start_population_count
                != candidate.published_orientation_count + candidate.abstained_orientation_count
                || candidate
                    .neutral_no_propagation_constraint
                    .matched_cell_count
                    != 20
                || candidate.eligible_in_development_grid
                    != candidate.ineligibility_reasons.is_empty()
                || candidate
                    .attack_constraints
                    .hidden_common_control_safety_established
                || candidate.parameters.credit_rule == CreditRule::DirectThenTrimmedTailTwo
        })
        || report.best_eligible_development_grid_candidate_id.is_some() != !eligible.is_empty()
    {
        return Err(invalid("two-channel Passport contract changed"));
    }
    let best = report
        .candidates
        .iter()
        .min_by(|left, right| recommendation_order(left, right))
        .ok_or_else(|| invalid("two-channel candidate grid is empty"))?;
    if report.best_descriptive_development_candidate_id != candidate_id(best) {
        return Err(invalid(
            "descriptive candidate is not deterministic optimum",
        ));
    }
    if let Some(selected) = &report.best_eligible_development_grid_candidate_id {
        let expected = eligible
            .into_iter()
            .min_by(|left, right| recommendation_order(left, right))
            .ok_or_else(|| invalid("eligible candidate is absent"))?;
        if selected != &candidate_id(expected) {
            return Err(invalid("eligible candidate is not deterministic optimum"));
        }
    }
    Ok(())
}

fn digest<T: Serialize>(value: &T) -> Result<String, OracleError> {
    let bytes = serde_json::to_vec(value).map_err(|error| invalid(error.to_string()))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(format!("two-channel Passport: {}", message.into()))
}
