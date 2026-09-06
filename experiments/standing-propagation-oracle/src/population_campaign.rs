//! Unpaired synthetic-population campaign for candidate-derived development outcomes.
//!
//! This campaign uses evaluator truth only after method execution, fits calibration
//! on a separate synthetic training split, and evaluates a synthetic development
//! split. It deliberately has no held-out or production capability.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    candidate_world_adapter::{CANDIDATE_MAX_ITERATIONS, world_to_candidate_manifest},
    comparators::{self, ComparatorMethod, ComparatorParameters},
    execute,
    experiment_world::{
        WORLD_SCHEMA_VERSION, WorldArtifact, WorldFamily, WorldSpec, generate_world,
    },
    gameplay_candidate::THRESHOLD_PROVENANCE,
    rational::Rational,
    successor_analysis::{
        self, AnalysisSplit, AvailabilityEvidence, CohortMethodDelta, CohortMetrics, EvaluatedRow,
        MethodCalibration, MethodId, MethodMetrics, PopulationInput, RawAnalysisRow,
    },
};

/// v2 labels legitimate-team and reciprocal-ring cells as an *unpaired* dense family: their
/// generation seeds and match identities are family-specific (see `world_spec`), so they are
/// not a matched pair. Frozen v1 report bytes retain the shared `matched-dense` label for those
/// unpaired draws and must be interpreted with that caveat (RESEARCH-06).
pub const POPULATION_CAMPAIGN_SCHEMA: &str = "ratahq.standing-population-campaign.development.v2";
pub const POPULATION_CAMPAIGN_SCHEMA_V1: &str =
    "ratahq.standing-population-campaign.development.v1";
pub const REPLICATES_PER_FAMILY: u32 = 4;
pub const POPULATION_SIZE: u32 = 24;

pub(crate) const FAMILIES: [WorldFamily; 5] = [
    WorldFamily::HonestIndependent,
    WorldFamily::SparseNewcomer,
    WorldFamily::MarginalizedCohort,
    WorldFamily::LegitimateTeam,
    WorldFamily::ReciprocalRing,
];

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PopulationMethodReport {
    pub method: MethodId,
    pub calibration: MethodCalibration,
    pub metrics: MethodMetrics,
    pub cohort: CohortMetrics,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OverallMethodDelta {
    pub candidate: MethodId,
    pub reference: MethodId,
    pub proposition_brier_delta: Rational,
    pub utility_brier_delta: Rational,
    pub coverage_delta: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SafeBaselineComparison {
    pub overall: OverallMethodDelta,
    pub cohort: CohortMethodDelta,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PopulationCampaignReport {
    pub schema_version: String,
    pub threshold_provenance: String,
    pub population_families: Vec<WorldFamily>,
    pub replicates_per_family: u32,
    pub population_size: u32,
    pub anchor_count_sweep: Vec<u32>,
    pub non_anchor_target_count_per_family: usize,
    pub training_cell_count: usize,
    pub development_cell_count: usize,
    pub training_method_row_count: usize,
    pub development_method_row_count: usize,
    pub method_reports: Vec<PopulationMethodReport>,
    pub safe_baseline_comparisons: Vec<SafeBaselineComparison>,
    pub candidate_beats_or_ties_all_safe_baselines: bool,
    pub development_outcome: String,
    pub modeled_scenario_ids: Vec<String>,
    pub remaining_scenario_ids: Vec<String>,
    pub held_out_cell_count: usize,
    pub prospective_threshold_count: usize,
    pub representative_population_safety_established: bool,
    pub advancement_authorized: bool,
    pub production_authorized: bool,
    pub disposition: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PopulationCampaignEnvelope {
    pub report_sha256: String,
    pub report: PopulationCampaignReport,
}

pub fn run_population_campaign() -> Result<PopulationCampaignEnvelope, OracleError> {
    let training = execute_split(AnalysisSplit::Training)?;
    let development = execute_split(AnalysisSplit::Development)?;
    let calibration = successor_analysis::fit_training_calibration(&training)
        .map_err(|error| invalid(error.to_string()))?;
    let evaluated = successor_analysis::apply_development_calibration(&development, &calibration)
        .map_err(|error| invalid(error.to_string()))?;

    let mut method_reports = Vec::with_capacity(MethodId::ALL.len());
    for method in MethodId::ALL {
        let rows = method_rows(&evaluated, method);
        method_reports.push(PopulationMethodReport {
            method,
            calibration: calibration
                .table(method)
                .ok_or_else(|| invalid("missing method calibration"))?
                .clone(),
            metrics: successor_analysis::evaluate_method(&rows)
                .map_err(|error| invalid(error.to_string()))?,
            cohort: successor_analysis::evaluate_cohorts(&rows)
                .map_err(|error| invalid(error.to_string()))?,
        });
    }

    let safe_baseline_comparisons = [
        MethodId::NoPropagation,
        MethodId::DirectEvidenceOnly,
        MethodId::BayesianDirect,
    ]
    .into_iter()
    .map(|reference| compare_to_baseline(&evaluated, &method_reports, reference))
    .collect::<Result<Vec<_>, _>>()?;
    let candidate_beats_or_ties_all_safe_baselines = safe_baseline_comparisons
        .iter()
        .all(comparison_has_no_candidate_harm);

    let cell_count = FAMILIES.len() * REPLICATES_PER_FAMILY as usize;
    let non_anchor_target_count_per_family = (0..REPLICATES_PER_FAMILY)
        .map(|replicate| (POPULATION_SIZE - (2 + 2 * (replicate % 3))) as usize)
        .sum::<usize>();
    let expected_rows = FAMILIES.len() * non_anchor_target_count_per_family * MethodId::ALL.len();
    let report = PopulationCampaignReport {
        schema_version: POPULATION_CAMPAIGN_SCHEMA.into(),
        threshold_provenance: THRESHOLD_PROVENANCE.into(),
        population_families: FAMILIES.to_vec(),
        replicates_per_family: REPLICATES_PER_FAMILY,
        population_size: POPULATION_SIZE,
        anchor_count_sweep: vec![2, 4, 6],
        non_anchor_target_count_per_family,
        training_cell_count: cell_count,
        development_cell_count: cell_count,
        training_method_row_count: training.len(),
        development_method_row_count: development.len(),
        method_reports,
        safe_baseline_comparisons,
        candidate_beats_or_ties_all_safe_baselines,
        development_outcome: if candidate_beats_or_ties_all_safe_baselines {
            "passed-safe-baseline-conjunction"
        } else {
            "failed-safe-baseline-conjunction"
        }
        .into(),
        modeled_scenario_ids: ["SP-02", "SP-10", "SP-19"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        remaining_scenario_ids: (1..=22)
            .map(|index| format!("SP-{index:02}"))
            .filter(|id| !["SP-02", "SP-10", "SP-19"].contains(&id.as_str()))
            .collect(),
        held_out_cell_count: 0,
        prospective_threshold_count: 0,
        representative_population_safety_established: false,
        advancement_authorized: false,
        production_authorized: false,
        disposition: "descriptive-development-only-no-propagation-retained".into(),
    };
    if training.len() != expected_rows || development.len() != expected_rows {
        return Err(invalid("population campaign row census is incomplete"));
    }
    validate_report(&report)?;
    Ok(PopulationCampaignEnvelope {
        report_sha256: digest(&report)?,
        report,
    })
}

pub(crate) fn evaluated_development_rows() -> Result<Vec<EvaluatedRow>, OracleError> {
    let training = execute_split(AnalysisSplit::Training)?;
    let development = execute_split(AnalysisSplit::Development)?;
    let calibration = successor_analysis::fit_training_calibration(&training)
        .map_err(|error| invalid(error.to_string()))?;
    successor_analysis::apply_development_calibration(&development, &calibration)
        .map_err(|error| invalid(error.to_string()))
}

pub fn validate_population_campaign(
    envelope: &PopulationCampaignEnvelope,
) -> Result<(), OracleError> {
    validate_report(&envelope.report)?;
    if envelope.report_sha256 != digest(&envelope.report)? {
        return Err(invalid("population campaign report digest mismatch"));
    }
    if envelope != &run_population_campaign()? {
        return Err(invalid(
            "population campaign does not exactly replay from frozen worlds",
        ));
    }
    Ok(())
}

fn execute_split(split: AnalysisSplit) -> Result<Vec<RawAnalysisRow>, OracleError> {
    let mut rows = Vec::new();
    for family in FAMILIES {
        for replicate in 0..REPLICATES_PER_FAMILY {
            let spec = world_spec(split, family.clone(), replicate);
            let world = generate_world(&spec).map_err(invalid)?;
            rows.extend(execute_world(split, family.clone(), replicate, &world)?);
        }
    }
    Ok(rows)
}

fn execute_world(
    split: AnalysisSplit,
    family: WorldFamily,
    replicate: u32,
    world: &WorldArtifact,
) -> Result<Vec<RawAnalysisRow>, OracleError> {
    let focal = world
        .cohorts
        .anchors
        .iter()
        .min()
        .ok_or_else(|| invalid("population world has no anchor"))?
        .clone();
    let cell = successor_analysis::CellIdentity {
        split,
        family: family_label(&family).into(),
        replicate,
        match_id: format!(
            "population-campaign-{}-{}-r{replicate}",
            split_label(split),
            population_match_group(&family)
        ),
        cell_id: format!(
            "population-campaign-{}-{}-r{replicate}",
            split_label(split),
            family_label(&family)
        ),
    };
    let truth = world
        .evaluator_rows
        .iter()
        .filter(|row| !world.cohorts.anchors.contains(&row.subject_id))
        .map(|row| (row.subject_id.clone(), row.proposition_true))
        .collect::<BTreeMap<_, _>>();
    let utility = world
        .evaluator_rows
        .iter()
        .filter(|row| !world.cohorts.anchors.contains(&row.subject_id))
        .map(|row| (row.subject_id.clone(), row.utility_outcome_positive))
        .collect::<BTreeMap<_, _>>();
    let population = successor_analysis::canonical_population(&PopulationInput {
        cell,
        nodes: world.subjects.clone(),
        anchors: world.cohorts.anchors.clone(),
        proposition_truth: truth,
        utility_truth: utility,
        marginalized_cohort: world
            .cohorts
            .affected_party_defined_marginalized
            .iter()
            .cloned()
            .collect(),
    })
    .map_err(|error| invalid(error.to_string()))?;

    let manifest = world_to_candidate_manifest(world)?;
    let candidate = execute(&manifest)?;
    let final_nodes = candidate
        .artifact
        .iterations
        .last()
        .ok_or_else(|| invalid("candidate artifact has no iteration"))?
        .nodes
        .iter()
        .map(|node| (node.node.as_str(), node))
        .collect::<BTreeMap<_, _>>();
    let reachable_targets = affirmative_reachable(world);

    let mut rows = Vec::with_capacity(population.len() * MethodId::ALL.len());
    for unit in &population {
        let focal_evidence = world.evidence.iter().any(|record| {
            record.source_id == focal
                && record.target_id == unit.target
                && matches!(
                    record.status,
                    crate::experiment_world::ObservationStatus::Present
                )
        });
        let candidate_node = final_nodes
            .get(unit.target.as_str())
            .ok_or_else(|| invalid("candidate output omitted a population target"))?;
        let reachable = reachable_targets.contains(&unit.target);
        let availability = AvailabilityEvidence {
            focal_evidence,
            affirmative_anchor_reachable: reachable,
        };
        rows.push(
            RawAnalysisRow::bind(unit, MethodId::NoPropagation, None, availability)
                .map_err(|error| invalid(error.to_string()))?,
        );
        rows.push(
            RawAnalysisRow::bind(
                unit,
                MethodId::Candidate,
                reachable.then(|| candidate_node.value.clone()),
                availability,
            )
            .map_err(|error| invalid(error.to_string()))?,
        );
        for comparator in ComparatorMethod::ALL {
            let method = analysis_method(comparator);
            let parameters = match comparator {
                ComparatorMethod::PlainPprEigenTrust => {
                    ComparatorParameters::ppr(Rational::new(1, 2), 8)
                }
                ComparatorMethod::BoundedDepthPath => {
                    ComparatorParameters::bounded_path(CANDIDATE_MAX_ITERATIONS)
                }
                _ => ComparatorParameters::none(),
            };
            let input = world
                .comparator_input(comparator, &focal, &unit.target, parameters)
                .map_err(invalid)?;
            let output = comparators::run(&input)?;
            // Comparator formulas may emit a standalone orientation outside the
            // preregistered analysis population (PPR is the important example).
            // Apply the same MethodId availability contract used by the successor
            // runner so coverage and loss share one matched target estimand.
            let expected_supported = match method.availability_rule() {
                successor_analysis::AvailabilityRule::Never => false,
                successor_analysis::AvailabilityRule::Always => true,
                successor_analysis::AvailabilityRule::FocalEvidence => focal_evidence,
                successor_analysis::AvailabilityRule::AffirmativeAnchorReachability => reachable,
            };
            let raw_score = if !expected_supported {
                None
            } else if comparator == ComparatorMethod::ZeroStart {
                Some(Rational::zero())
            } else {
                Some(output.orientation.ok_or_else(|| {
                    invalid(format!(
                        "{} omitted a required score for {} in {}",
                        method.id(),
                        unit.target,
                        unit.cell.cell_id
                    ))
                })?)
            };
            rows.push(
                RawAnalysisRow::bind(unit, method, raw_score, availability)
                    .map_err(|error| invalid(error.to_string()))?,
            );
        }
    }
    Ok(rows)
}

fn compare_to_baseline(
    evaluated: &[EvaluatedRow],
    reports: &[PopulationMethodReport],
    reference: MethodId,
) -> Result<SafeBaselineComparison, OracleError> {
    let candidate_report = reports
        .iter()
        .find(|report| report.method == MethodId::Candidate)
        .ok_or_else(|| invalid("candidate report is missing"))?;
    let reference_report = reports
        .iter()
        .find(|report| report.method == reference)
        .ok_or_else(|| invalid("reference report is missing"))?;
    let candidate_rows = method_rows(evaluated, MethodId::Candidate);
    let reference_rows = method_rows(evaluated, reference);
    Ok(SafeBaselineComparison {
        overall: OverallMethodDelta {
            candidate: MethodId::Candidate,
            reference,
            proposition_brier_delta: &candidate_report.metrics.proposition_brier.value
                - &reference_report.metrics.proposition_brier.value,
            utility_brier_delta: &candidate_report.metrics.utility_brier.value
                - &reference_report.metrics.utility_brier.value,
            coverage_delta: &candidate_report.metrics.coverage.value
                - &reference_report.metrics.coverage.value,
        },
        cohort: successor_analysis::compare_matched_cohorts(&candidate_rows, &reference_rows)
            .map_err(|error| invalid(error.to_string()))?,
    })
}

fn method_rows(rows: &[EvaluatedRow], method: MethodId) -> Vec<EvaluatedRow> {
    rows.iter()
        .filter(|row| row.method == method)
        .cloned()
        .collect()
}

fn validate_report(report: &PopulationCampaignReport) -> Result<(), OracleError> {
    let cell_count = FAMILIES.len() * REPLICATES_PER_FAMILY as usize;
    let targets_per_family = (0..REPLICATES_PER_FAMILY)
        .map(|replicate| (POPULATION_SIZE - (2 + 2 * (replicate % 3))) as usize)
        .sum::<usize>();
    let rows = FAMILIES.len() * targets_per_family * MethodId::ALL.len();
    if (report.schema_version != POPULATION_CAMPAIGN_SCHEMA
        && report.schema_version != POPULATION_CAMPAIGN_SCHEMA_V1)
        || report.threshold_provenance != THRESHOLD_PROVENANCE
        || report.population_families != FAMILIES
        || report.replicates_per_family != REPLICATES_PER_FAMILY
        || report.population_size != POPULATION_SIZE
        || report.anchor_count_sweep != [2, 4, 6]
        || report.non_anchor_target_count_per_family != targets_per_family
        || report.training_cell_count != cell_count
        || report.development_cell_count != cell_count
        || report.training_method_row_count != rows
        || report.development_method_row_count != rows
        || report.method_reports.len() != MethodId::ALL.len()
        || report
            .method_reports
            .iter()
            .map(|method| method.method)
            .collect::<Vec<_>>()
            != MethodId::ALL
        || report.safe_baseline_comparisons.len() != 3
        || report
            .safe_baseline_comparisons
            .iter()
            .map(|comparison| comparison.overall.reference)
            .collect::<Vec<_>>()
            != [
                MethodId::NoPropagation,
                MethodId::DirectEvidenceOnly,
                MethodId::BayesianDirect,
            ]
        || report.candidate_beats_or_ties_all_safe_baselines
            != report
                .safe_baseline_comparisons
                .iter()
                .all(comparison_has_no_candidate_harm)
        || report.development_outcome
            != if report.candidate_beats_or_ties_all_safe_baselines {
                "passed-safe-baseline-conjunction"
            } else {
                "failed-safe-baseline-conjunction"
            }
        || report.held_out_cell_count != 0
        || report.prospective_threshold_count != 0
        || report.representative_population_safety_established
        || report.advancement_authorized
        || report.production_authorized
        || report.disposition != "descriptive-development-only-no-propagation-retained"
        || report.modeled_scenario_ids.len() + report.remaining_scenario_ids.len() != 22
        || report.modeled_scenario_ids != ["SP-02", "SP-10", "SP-19"]
    {
        return Err(invalid("population campaign contract changed"));
    }
    let scenario_ids = report
        .modeled_scenario_ids
        .iter()
        .chain(&report.remaining_scenario_ids)
        .cloned()
        .collect::<BTreeSet<_>>();
    if scenario_ids != (1..=22).map(|index| format!("SP-{index:02}")).collect() {
        return Err(invalid(
            "population campaign scenario scope is inconsistent",
        ));
    }
    Ok(())
}

fn comparison_has_no_candidate_harm(comparison: &SafeBaselineComparison) -> bool {
    comparison.overall.proposition_brier_delta <= Rational::zero()
        && comparison.overall.utility_brier_delta <= Rational::zero()
        && comparison.overall.coverage_delta >= Rational::zero()
        && comparison.cohort.marginalized_brier_delta <= Rational::zero()
        && comparison.cohort.noncohort_brier_delta <= Rational::zero()
}

pub(crate) fn affirmative_reachable(world: &WorldArtifact) -> BTreeSet<String> {
    let mut reached = world
        .cohorts
        .anchors
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut queue = reached
        .iter()
        .cloned()
        .map(|node| (node, 0_u32))
        .collect::<VecDeque<_>>();
    while let Some((source, depth)) = queue.pop_front() {
        if depth == CANDIDATE_MAX_ITERATIONS {
            continue;
        }
        for record in &world.evidence {
            if record.source_id == source
                && record.p > 0
                && matches!(
                    record.status,
                    crate::experiment_world::ObservationStatus::Present
                )
                && reached.insert(record.target_id.clone())
            {
                queue.push_back((record.target_id.clone(), depth + 1));
            }
        }
    }
    reached
}

pub(crate) fn world_spec(split: AnalysisSplit, family: WorldFamily, replicate: u32) -> WorldSpec {
    let family_label = family_label(&family);
    let split_label = split_label(split);
    let mut spec = WorldSpec {
        schema_version: WORLD_SCHEMA_VERSION.into(),
        match_id: format!("population-campaign-{split_label}-{family_label}-r{replicate}"),
        // RESEARCH-06 residual: v1 seeds and match IDs remain family-specific so frozen
        // campaign bytes stay replayable. Shared generation lives on WorldSpec::matched_dense_pair.
        master_seed_hex: format!(
            "{:x}",
            Sha256::digest(format!(
                "population-campaign-v1:{split_label}:{family_label}:{replicate}"
            ))
        ),
        split_label: split_label.into(),
        family: family.clone(),
        population_size: POPULATION_SIZE,
        positive_truth_count: 12,
        positive_utility_count: 12,
        utility_truth_flip_count_per_class: 3,
        // Development sweeps sparse, medium, and denser independent orientation sources.
        // A fixed two-anchor population makes any capture-safe two-source rule nearly
        // incapable of publishing and is not an honest usefulness test.
        anchor_count: 2 + 2 * (replicate % 3),
        newcomer_count: 0,
        marginalized_count: 0,
        team_count: 0,
        ring_count: 0,
        observation_count: 48,
        correct_observation_count: 32,
        missing_observation_count: 4,
    };
    match family {
        WorldFamily::HonestIndependent => {}
        WorldFamily::SparseNewcomer => spec.newcomer_count = 4,
        WorldFamily::MarginalizedCohort => spec.marginalized_count = 4,
        WorldFamily::LegitimateTeam => spec.team_count = 6,
        WorldFamily::ReciprocalRing => spec.ring_count = 6,
    }
    spec
}

pub(crate) fn analysis_method(method: ComparatorMethod) -> MethodId {
    match method {
        ComparatorMethod::ZeroStart => MethodId::ZeroStart,
        ComparatorMethod::DirectEvidenceOnly => MethodId::DirectEvidenceOnly,
        ComparatorMethod::BayesianDirect => MethodId::BayesianDirect,
        ComparatorMethod::NoPropagationEvidenceSummary => MethodId::NoPropagationEvidenceSummary,
        ComparatorMethod::SimpleEligibleAggregate => MethodId::SimpleEligibleAggregate,
        ComparatorMethod::PlainPprEigenTrust => MethodId::PlainPprEigenTrust,
        ComparatorMethod::BoundedDepthPath => MethodId::BoundedDepthPath,
    }
}

fn family_label(family: &WorldFamily) -> &'static str {
    match family {
        WorldFamily::HonestIndependent => "honest-independent",
        WorldFamily::SparseNewcomer => "sparse-newcomer",
        WorldFamily::MarginalizedCohort => "marginalized-cohort",
        WorldFamily::LegitimateTeam => "legitimate-team",
        WorldFamily::ReciprocalRing => "reciprocal-ring",
    }
}

pub(crate) fn population_match_group(family: &WorldFamily) -> &'static str {
    match family {
        WorldFamily::LegitimateTeam | WorldFamily::ReciprocalRing => "unpaired-dense-family",
        // The campaign derives match_id and master_seed from family_label, so team and ring
        // draws are unpaired and are labelled so. WorldSpec::matched_dense_pair is the
        // shared-generation API for a genuinely matched contrast. world_spec() is not
        // retroactively changed because the v1 campaign remains a frozen historical artifact.
        _ => family_label(family),
    }
}

fn split_label(split: AnalysisSplit) -> &'static str {
    match split {
        AnalysisSplit::Training => "training",
        AnalysisSplit::Development => "development",
        AnalysisSplit::HeldOut => "held-out",
    }
}

fn digest<T: Serialize>(value: &T) -> Result<String, OracleError> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(format!("standing population campaign: {}", message.into()))
}

#[cfg(test)]
mod research_06_tests {
    use super::*;

    /// RESEARCH-06 (independent review): the v1 campaign's team and ring cells are generated
    /// from family-specific seeds and match identities, so v2 labels them as an unpaired dense
    /// family instead of advertising a matched pair. A genuinely matched contrast comes only
    /// from `WorldSpec::matched_dense_pair`, which shares the generation inputs.
    #[test]
    fn remediation_research_06_family_cells_are_labelled_unpaired_not_matched() {
        assert_eq!(
            POPULATION_CAMPAIGN_SCHEMA,
            "ratahq.standing-population-campaign.development.v2"
        );
        assert_eq!(
            population_match_group(&WorldFamily::LegitimateTeam),
            "unpaired-dense-family"
        );
        assert_eq!(
            population_match_group(&WorldFamily::ReciprocalRing),
            "unpaired-dense-family"
        );
        let team = world_spec(AnalysisSplit::Training, WorldFamily::LegitimateTeam, 0);
        let ring = world_spec(AnalysisSplit::Training, WorldFamily::ReciprocalRing, 0);
        assert_ne!(
            team.master_seed_hex, ring.master_seed_hex,
            "family draws are not paired"
        );
        assert_ne!(team.match_id, ring.match_id);
        let (matched_team, matched_ring) = team.matched_dense_pair().unwrap();
        assert_eq!(matched_team.master_seed_hex, matched_ring.master_seed_hex);
        assert_eq!(matched_team.match_id, matched_ring.match_id);
    }
}
