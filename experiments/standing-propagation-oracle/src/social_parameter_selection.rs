//! Development-only parameter selection for socially useful Passport orientation.
//!
//! The social-usefulness objective is deliberately constrained: preserve useful
//! positive cold-start orientation only after captured-anchor, safe-baseline, and
//! cohort-harm checks pass. This module recommends a candidate for a future
//! preregistration; it has no held-out, person-facing, or production authority.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    candidate_world_adapter::{
        CANDIDATE_MAX_ITERATIONS, world_to_candidate_manifest,
        world_to_candidate_manifest_for_heldout,
    },
    comparators::{self, ComparatorMethod, ComparatorParameters},
    execute,
    experiment_world::{ObservationStatus, WorldArtifact, WorldFamily, generate_world},
    model::{
        Anchor, ControlDisposition, Edge, InputKind, Manifest, ModeScope, Node, OracleArtifact,
        Parameters, ResourceBudget, SCHEMA_VERSION,
    },
    population_campaign::{
        FAMILIES, REPLICATES_PER_FAMILY, evaluated_development_rows, world_spec,
    },
    rational::Rational,
    successor_analysis::{
        self, AnalysisSplit, AvailabilityEvidence, CohortMetrics, EvaluatedRow, MethodId,
        MethodMetrics, PopulationInput, RawAnalysisRow,
    },
    two_channel_synthetic_execution::HeldoutRunCapability,
};

pub const SOCIAL_SELECTION_SCHEMA: &str =
    "ratahq.standing-social-parameter-selection.development.v1";
const METHOD_RELEASE: &str = "method-release:social-selection-development-v1";
const SAFE_BASELINES: [MethodId; 3] = [
    MethodId::NoPropagation,
    MethodId::DirectEvidenceOnly,
    MethodId::BayesianDirect,
];

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CreditRule {
    Raw,
    QuorumTwo,
    TrimmedTailTwo,
    DirectThenTrimmedTailTwo,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SocialParameterSet {
    pub parameter_set_id: String,
    pub restart_probability: Rational,
    pub distance_decay: Rational,
    pub max_contributing_depth: u32,
    pub credit_rule: CreditRule,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AttackConstraintReport {
    pub lone_captured_anchor_credited_gain: Rational,
    pub lone_capture_fixture_zero: bool,
    pub quorum_completion_credited_gain: Rational,
    pub quorum_completion_captured_contribution: Rational,
    pub completion_fixture_gain_bounded_by_own_contribution: bool,
    pub bounded_grid_marginal_gain_established: bool,
    pub hidden_common_control_safety_established: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BaselineConstraintReport {
    pub reference: MethodId,
    pub proposition_brier_delta: Rational,
    pub utility_brier_delta: Rational,
    pub coverage_delta: Rational,
    pub marginalized_brier_delta: Rational,
    pub marginalized_coverage_delta: Rational,
    pub noncohort_brier_delta: Rational,
    pub noncohort_coverage_delta: Rational,
    pub matched_cell_count: usize,
    pub worst_cell_proposition_brier_delta: Rational,
    pub worst_cell_utility_brier_delta: Rational,
    pub worst_cell_coverage_delta: Rational,
    pub passed: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SocialCandidateReport {
    pub parameters: SocialParameterSet,
    pub attack_constraints: AttackConstraintReport,
    pub development_metrics: MethodMetrics,
    pub development_cohort_metrics: CohortMetrics,
    pub graph_reachable_rate: Rational,
    pub positive_credit_rate: Rational,
    pub safe_baseline_constraints: Vec<BaselineConstraintReport>,
    pub eligible_in_development_grid: bool,
    pub ineligibility_reasons: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SocialParameterSelectionReport {
    pub schema_version: String,
    pub objective: String,
    pub passport_output: String,
    pub candidate_count: usize,
    pub training_cell_count: usize,
    pub development_cell_count: usize,
    pub candidates: Vec<SocialCandidateReport>,
    pub best_eligible_development_grid_parameter_set_id: Option<String>,
    pub development_grid_result_basis: String,
    pub unresolved_requirements: Vec<String>,
    pub held_out_cell_count: usize,
    pub prospective_threshold_count: usize,
    pub social_usefulness_established: bool,
    pub representative_social_validity_established: bool,
    pub advancement_authorized: bool,
    pub production_authorized: bool,
    pub disposition: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SocialParameterSelectionEnvelope {
    pub report_sha256: String,
    pub report: SocialParameterSelectionReport,
}

pub fn run_social_parameter_selection() -> Result<SocialParameterSelectionEnvelope, OracleError> {
    let baseline_rows = evaluated_development_rows()?;
    let mut candidates = parameter_grid()
        .into_iter()
        .map(|parameters| evaluate_candidate(parameters, &baseline_rows))
        .collect::<Result<Vec<_>, _>>()?;
    candidates.sort_by(|left, right| left.parameters.cmp(&right.parameters));

    let recommended = candidates
        .iter()
        .filter(|candidate| candidate.eligible_in_development_grid)
        .min_by(|left, right| recommendation_order(left, right))
        .map(|candidate| candidate.parameters.parameter_set_id.clone());
    let disposition = if recommended.is_some() {
        "best-eligible-development-grid-candidate-only-no-propagation-retained"
    } else {
        "no-eligible-development-grid-candidate-no-propagation-retained"
    };
    let report = SocialParameterSelectionReport {
        schema_version: SOCIAL_SELECTION_SCHEMA.into(),
        objective: "maximize-positive-social-cold-start-orientation-subject-to-captured-anchor-fixture-bounded-grid-marginal-safe-baseline-and-matched-cell-cohort-no-harm-constraints".into(),
        passport_output: "common-standing-orientation-prior-with-separate-confidence-coverage-and-lineage".into(),
        candidate_count: candidates.len(),
        training_cell_count: FAMILIES.len() * REPLICATES_PER_FAMILY as usize,
        development_cell_count: FAMILIES.len() * REPLICATES_PER_FAMILY as usize,
        candidates,
        best_eligible_development_grid_parameter_set_id: recommended,
        development_grid_result_basis: "best-eligible-development-grid-candidate-only-usefulness-not-established-lexicographic-positive-credit-then-utility-brier-then-cohort-gap-then-proposition-brier".into(),
        unresolved_requirements: vec![
            "representative-social-context-outcomes-and-affected-party-review".into(),
            "hidden-common-control-remains-observationally-indistinguishable".into(),
            "common-control-cap-not-identifiable-in-independent-population-grid".into(),
            "prospectively-frozen-harm-ceilings-and-held-out-evaluation".into(),
            "passport-confidence-and-evidence-sufficiency-presentation-validation".into(),
            "prospectively-declared-minimum-social-positive-credit-rate".into(),
        ],
        held_out_cell_count: 0,
        prospective_threshold_count: 0,
        social_usefulness_established: false,
        representative_social_validity_established: false,
        advancement_authorized: false,
        production_authorized: false,
        disposition: disposition.into(),
    };
    validate_report(&report)?;
    Ok(SocialParameterSelectionEnvelope {
        report_sha256: digest(&report)?,
        report,
    })
}

pub fn validate_social_parameter_selection(
    envelope: &SocialParameterSelectionEnvelope,
) -> Result<(), OracleError> {
    validate_report(&envelope.report)?;
    if envelope.report_sha256 != digest(&envelope.report)? {
        return Err(invalid("report digest mismatch"));
    }
    if envelope != &run_social_parameter_selection()? {
        return Err(invalid("report does not exactly replay"));
    }
    Ok(())
}

fn evaluate_candidate(
    parameters: SocialParameterSet,
    baseline_rows: &[EvaluatedRow],
) -> Result<SocialCandidateReport, OracleError> {
    let training = candidate_rows(AnalysisSplit::Training, &parameters)?;
    let development = candidate_rows(AnalysisSplit::Development, &parameters)?;
    let calibration = successor_analysis::fit_training_calibration(&training)
        .map_err(|error| invalid(error.to_string()))?;
    let evaluated = successor_analysis::apply_development_calibration(&development, &calibration)
        .map_err(|error| invalid(error.to_string()))?;
    let development_metrics = successor_analysis::evaluate_method(&evaluated)
        .map_err(|error| invalid(error.to_string()))?;
    let development_cohort_metrics = successor_analysis::evaluate_cohorts(&evaluated)
        .map_err(|error| invalid(error.to_string()))?;
    let positive_count = development
        .iter()
        .filter(|row| {
            row.raw_score
                .as_ref()
                .is_some_and(|score| score > &Rational::zero())
        })
        .count();
    let positive_credit_rate = Rational::new(positive_count as i64, development.len() as i64);
    let attack_constraints = evaluate_attack_constraints(&parameters)?;
    let safe_baseline_constraints = SAFE_BASELINES
        .into_iter()
        .map(|reference| {
            let reference_rows = baseline_rows
                .iter()
                .filter(|row| row.method == reference)
                .cloned()
                .collect::<Vec<_>>();
            compare_baseline(&evaluated, &reference_rows, reference)
        })
        .collect::<Result<Vec<_>, OracleError>>()?;

    let mut ineligibility_reasons = Vec::new();
    if !attack_constraints.lone_capture_fixture_zero {
        ineligibility_reasons.push("lone-captured-anchor-fixture-positive-credit".into());
    }
    if !attack_constraints.completion_fixture_gain_bounded_by_own_contribution {
        ineligibility_reasons.push("quorum-completion-fixture-amplification".into());
    }
    if !attack_constraints.bounded_grid_marginal_gain_established {
        ineligibility_reasons.push("bounded-grid-marginal-gain-failed".into());
    }
    if safe_baseline_constraints
        .iter()
        .any(|constraint| !constraint.passed)
    {
        ineligibility_reasons.push("safe-baseline-or-cohort-no-harm-conjunction-failed".into());
    }
    let graph_reachable_rate = development_metrics.coverage.value.clone();
    Ok(SocialCandidateReport {
        parameters,
        attack_constraints,
        development_metrics,
        development_cohort_metrics,
        graph_reachable_rate,
        positive_credit_rate,
        safe_baseline_constraints,
        eligible_in_development_grid: ineligibility_reasons.is_empty(),
        ineligibility_reasons,
    })
}

pub(crate) fn candidate_rows(
    split: AnalysisSplit,
    parameters: &SocialParameterSet,
) -> Result<Vec<RawAnalysisRow>, OracleError> {
    let mut rows = Vec::new();
    for family in FAMILIES {
        for replicate in 0..REPLICATES_PER_FAMILY {
            let world =
                generate_world(&world_spec(split, family.clone(), replicate)).map_err(invalid)?;
            rows.extend(execute_candidate_world(
                split,
                family.clone(),
                replicate,
                &world,
                parameters,
            )?);
        }
    }
    Ok(rows)
}

pub(crate) fn execute_candidate_world(
    split: AnalysisSplit,
    family: WorldFamily,
    replicate: u32,
    world: &WorldArtifact,
    parameters: &SocialParameterSet,
) -> Result<Vec<RawAnalysisRow>, OracleError> {
    execute_candidate_world_with_manifest(
        split,
        family,
        replicate,
        world,
        parameters,
        world_to_candidate_manifest(world)?,
    )
}

pub(crate) fn execute_heldout_candidate_world(
    family: WorldFamily,
    replicate: u32,
    world: &WorldArtifact,
    parameters: &SocialParameterSet,
    capability: &HeldoutRunCapability,
) -> Result<Vec<RawAnalysisRow>, OracleError> {
    execute_candidate_world_with_manifest(
        AnalysisSplit::HeldOut,
        family,
        replicate,
        world,
        parameters,
        world_to_candidate_manifest_for_heldout(world, capability)?,
    )
}

fn execute_candidate_world_with_manifest(
    split: AnalysisSplit,
    family: WorldFamily,
    replicate: u32,
    world: &WorldArtifact,
    parameters: &SocialParameterSet,
    mut manifest: Manifest,
) -> Result<Vec<RawAnalysisRow>, OracleError> {
    let focal = world
        .cohorts
        .anchors
        .iter()
        .min()
        .ok_or_else(|| invalid("population world has no anchor"))?
        .clone();
    apply_parameters(&mut manifest, parameters);
    let artifact = execute(&manifest)?.artifact;
    let final_nodes = artifact
        .iterations
        .last()
        .ok_or_else(|| invalid("candidate artifact has no terminal iteration"))?
        .nodes
        .iter()
        .map(|node| (node.node.as_str(), node))
        .collect::<BTreeMap<_, _>>();
    // Availability follows the frozen campaign estimand: affirmative graph
    // reachability is bounded by the execution budget, while contributing depth
    // remains a separately tuned value inside the candidate manifest.
    let reachable = affirmative_reachable(world, CANDIDATE_MAX_ITERATIONS);

    // Evaluator-only material is joined after execution and trace-derived credit.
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
    let family_label = family_label(&family);
    let split_label = split_label(split);
    let population = successor_analysis::canonical_population(&PopulationInput {
        cell: successor_analysis::CellIdentity {
            split,
            family: family_label.into(),
            replicate,
            match_id: format!(
                "population-campaign-{split_label}-{}-r{replicate}",
                match_group(&family)
            ),
            cell_id: format!("population-campaign-{split_label}-{family_label}-r{replicate}"),
        },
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

    population
        .iter()
        .map(|unit| {
            let reachable = reachable.contains(&unit.target);
            let focal_evidence = world.evidence.iter().any(|record| {
                record.source_id == focal
                    && record.target_id == unit.target
                    && matches!(record.status, ObservationStatus::Present)
            });
            let direct_preserving = parameters.credit_rule == CreditRule::DirectThenTrimmedTailTwo;
            let supported = reachable || (direct_preserving && focal_evidence);
            let score = if direct_preserving && focal_evidence {
                let input = world
                    .comparator_input(
                        ComparatorMethod::DirectEvidenceOnly,
                        &focal,
                        &unit.target,
                        ComparatorParameters::none(),
                    )
                    .map_err(invalid)?;
                Some(
                    comparators::run(&input)?
                        .orientation
                        .ok_or_else(|| invalid("direct-preserving hybrid omitted direct score"))?,
                )
            } else {
                reachable
                    .then(|| {
                        final_nodes
                            .get(unit.target.as_str())
                            .ok_or_else(|| invalid("candidate omitted target"))
                            .map(|ledger| credit(ledger, parameters.credit_rule))
                    })
                    .transpose()?
            };
            RawAnalysisRow::bind(
                unit,
                MethodId::Candidate,
                score,
                AvailabilityEvidence {
                    focal_evidence,
                    affirmative_anchor_reachable: supported,
                },
            )
            .map_err(|error| invalid(error.to_string()))
        })
        .collect()
}

pub(crate) fn parameter_grid() -> Vec<SocialParameterSet> {
    let mut candidates = Vec::new();
    for restart in [Rational::new(1, 3), Rational::new(1, 2)] {
        for decay in [Rational::new(1, 2), Rational::one()] {
            for depth in [1_u32, 2, 3, 4] {
                for credit_rule in [
                    CreditRule::Raw,
                    CreditRule::QuorumTwo,
                    CreditRule::TrimmedTailTwo,
                    CreditRule::DirectThenTrimmedTailTwo,
                ] {
                    let parameter_set_id = format!(
                        "social-r{}-d{}-l{depth}-{}",
                        compact(&restart),
                        compact(&decay),
                        credit_label(credit_rule)
                    );
                    candidates.push(SocialParameterSet {
                        parameter_set_id,
                        restart_probability: restart.clone(),
                        distance_decay: decay.clone(),
                        max_contributing_depth: depth,
                        credit_rule,
                    });
                }
            }
        }
    }
    candidates
}

pub(crate) fn apply_parameters(manifest: &mut Manifest, selected: &SocialParameterSet) {
    manifest.method_release = METHOD_RELEASE.into();
    manifest.parameter_set = selected.parameter_set_id.clone();
    manifest.parameters.restart_probability = selected.restart_probability.clone();
    manifest.parameters.distance_decay = selected.distance_decay.clone();
    manifest.parameters.max_contributing_depth = selected.max_contributing_depth;
}

pub(crate) fn credit(ledger: &crate::model::NodeLedger, rule: CreditRule) -> Rational {
    let mut contributions = BTreeMap::<&str, Rational>::new();
    for atom in &ledger.atoms {
        let current = contributions
            .get(atom.trace.anchor_group.as_str())
            .cloned()
            .unwrap_or_else(Rational::zero);
        contributions.insert(&atom.trace.anchor_group, &current + &atom.mass);
    }
    credit_contributions(&contributions, rule)
}

fn credit_contributions<K: Ord>(
    contributions: &BTreeMap<K, Rational>,
    rule: CreditRule,
) -> Rational {
    if rule == CreditRule::Raw {
        return Rational::sum(contributions.values());
    }
    let mut positive = contributions
        .values()
        .filter(|value| *value > &Rational::zero())
        .collect::<Vec<_>>();
    if positive.len() < 2 {
        return Rational::zero();
    }
    positive.sort();
    match rule {
        CreditRule::Raw => unreachable!(),
        CreditRule::QuorumTwo => {
            let threshold = positive[positive.len() - 2];
            Rational::sum(
                positive
                    .into_iter()
                    .map(|value| if value < threshold { value } else { threshold }),
            )
        }
        CreditRule::TrimmedTailTwo | CreditRule::DirectThenTrimmedTailTwo => {
            let kept = positive.len() - 1;
            Rational::sum(positive.into_iter().take(kept))
        }
    }
}

fn bounded_grid_marginal_gain(rule: CreditRule) -> bool {
    let grid = [
        Rational::zero(),
        Rational::new(1, 48),
        Rational::new(1, 24),
        Rational::new(1, 16),
        Rational::new(1, 8),
    ];
    for first in &grid {
        for second in &grid {
            for added in &grid {
                let before = BTreeMap::from([(0_u8, first.clone()), (1_u8, second.clone())]);
                let mut after = before.clone();
                after.insert(2, added.clone());
                let delta =
                    &credit_contributions(&after, rule) - &credit_contributions(&before, rule);
                if delta.is_negative() || delta > *added {
                    return false;
                }
            }
        }
    }
    true
}

pub(crate) fn evaluate_attack_constraints(
    parameters: &SocialParameterSet,
) -> Result<AttackConstraintReport, OracleError> {
    let lone_control = execute_attack(parameters, 0, false)?;
    let lone_attacked = execute_attack(parameters, 0, true)?;
    let lone_gain = &attack_credit(&lone_attacked, parameters.credit_rule)?
        - &attack_credit(&lone_control, parameters.credit_rule)?;
    let completion_control = execute_attack(parameters, 1, false)?;
    let completion_attacked = execute_attack(parameters, 1, true)?;
    let completion_gain = &attack_credit(&completion_attacked, parameters.credit_rule)?
        - &attack_credit(&completion_control, parameters.credit_rule)?;
    let captured = anchor_contribution(&completion_attacked, "anchor-group:captured")?;
    Ok(AttackConstraintReport {
        lone_capture_fixture_zero: lone_gain.is_zero(),
        lone_captured_anchor_credited_gain: lone_gain,
        completion_fixture_gain_bounded_by_own_contribution: completion_gain <= captured,
        quorum_completion_credited_gain: completion_gain,
        quorum_completion_captured_contribution: captured,
        bounded_grid_marginal_gain_established: bounded_grid_marginal_gain(parameters.credit_rule),
        hidden_common_control_safety_established: false,
    })
}

fn execute_attack(
    selected: &SocialParameterSet,
    honest_supporters: usize,
    attacked: bool,
) -> Result<OracleArtifact, OracleError> {
    let mut manifest = attack_manifest(honest_supporters, attacked);
    apply_parameters(&mut manifest, selected);
    Ok(execute(&manifest)?.artifact)
}

fn attack_manifest(honest_supporters: usize, attacked: bool) -> Manifest {
    let mut nodes = vec![independent_node("honest-1"), independent_node("honest-2")];
    nodes.push(independent_node("captured"));
    nodes.push(independent_node("target"));
    let mut anchors = vec![anchor("honest-1"), anchor("honest-2")];
    if attacked {
        anchors.push(anchor("captured"));
    }
    let mut edges = (0..honest_supporters)
        .map(|index| support_edge(&format!("honest-{}", index + 1)))
        .collect::<Vec<_>>();
    edges.push(support_edge("captured"));
    Manifest {
        schema_version: SCHEMA_VERSION.into(),
        mode: ModeScope::InternalExperiment,
        input_kind: InputKind::Synthetic,
        scenario_id: format!("social-capture-h{honest_supporters}-{attacked}"),
        snapshot_digest: format!("sha256:social-capture-h{honest_supporters}-{attacked}"),
        method_release: METHOD_RELEASE.into(),
        method_family: crate::model::METHOD_FAMILY.into(),
        parameter_set: "pending-social-selection".into(),
        nodes,
        anchors,
        edges,
        parameters: Parameters {
            restart_probability: Rational::new(1, 2),
            distance_decay: Rational::one(),
            max_contributing_depth: 2,
            convergence_epsilon: None,
            canonical_principal_budgets: BTreeMap::from([
                ("human".into(), Rational::new(1, 2)),
                ("common-control".into(), Rational::new(1, 2)),
            ]),
            dependency_discounts: BTreeMap::from([("independent".into(), Rational::one())]),
        },
        resource_budget: ResourceBudget {
            max_nodes: 16,
            max_edges: 16,
            max_trace_atoms: 1_000,
            max_iterations: 8,
        },
    }
}

fn independent_node(coordinate: &str) -> Node {
    Node {
        coordinate: coordinate.into(),
        semantic_class: "synthetic-social-claim".into(),
        influence_principal: format!("principal:{coordinate}"),
        source_class: "human".into(),
        budget_key: format!("principal:{coordinate}"),
        budget_class: "human".into(),
        control_disposition: ControlDisposition::KnownIndependent,
        participation_epoch: "social-selection-epoch".into(),
        source_person_provenance_epoch: "social-selection-provenance".into(),
        clip_cap: Rational::one(),
    }
}

fn anchor(subject: &str) -> Anchor {
    Anchor {
        node: subject.into(),
        anchor_group: format!("anchor-group:{subject}"),
        dependency_id: format!("anchor-dependency:{subject}"),
        raw_weight: Rational::one(),
    }
}

fn support_edge(source: &str) -> Edge {
    Edge {
        edge_id: format!("edge:{source}:target"),
        source: source.into(),
        target: "target".into(),
        edge_type: "synthetic-support".into(),
        semantic_path_id: format!("path:{source}:target"),
        path_authority_digest: format!("path-authority:{source}:target"),
        allowed_predecessor_path_ids: BTreeSet::from(["__anchor__".into()]),
        dependency_id: format!("dependency:{source}:target"),
        dependency_class: "independent".into(),
        affirmative_strength: Rational::one(),
        attenuation: Rational::one(),
        time_factor: Rational::one(),
        influence_principal: format!("principal:{source}"),
        budget_key: format!("principal:{source}"),
        eligible_affirmative: true,
    }
}

fn attack_credit(artifact: &OracleArtifact, rule: CreditRule) -> Result<Rational, OracleError> {
    artifact
        .iterations
        .last()
        .and_then(|iteration| iteration.nodes.iter().find(|node| node.node == "target"))
        .map(|ledger| credit(ledger, rule))
        .ok_or_else(|| invalid("attack target ledger missing"))
}

fn anchor_contribution(
    artifact: &OracleArtifact,
    anchor_group: &str,
) -> Result<Rational, OracleError> {
    let ledger = artifact
        .iterations
        .last()
        .and_then(|iteration| iteration.nodes.iter().find(|node| node.node == "target"))
        .ok_or_else(|| invalid("attack target ledger missing"))?;
    Ok(Rational::sum(
        ledger
            .atoms
            .iter()
            .filter(|atom| atom.trace.anchor_group == anchor_group)
            .map(|atom| &atom.mass),
    ))
}

pub(crate) fn compare_baseline(
    candidate_rows: &[EvaluatedRow],
    reference_rows: &[EvaluatedRow],
    reference: MethodId,
) -> Result<BaselineConstraintReport, OracleError> {
    let candidate = successor_analysis::evaluate_method(candidate_rows)
        .map_err(|error| invalid(error.to_string()))?;
    let reference_metrics = successor_analysis::evaluate_method(reference_rows)
        .map_err(|error| invalid(error.to_string()))?;
    let cohort = successor_analysis::compare_matched_cohorts(candidate_rows, reference_rows)
        .map_err(|error| invalid(error.to_string()))?;
    let proposition_brier_delta =
        &candidate.proposition_brier.value - &reference_metrics.proposition_brier.value;
    let utility_brier_delta =
        &candidate.utility_brier.value - &reference_metrics.utility_brier.value;
    let coverage_delta = &candidate.coverage.value - &reference_metrics.coverage.value;
    let cells = candidate_rows
        .iter()
        .map(|row| row.cell.clone())
        .collect::<BTreeSet<_>>();
    let mut cell_deltas = Vec::with_capacity(cells.len());
    for cell in &cells {
        let candidate_cell = candidate_rows
            .iter()
            .filter(|row| &row.cell == cell)
            .cloned()
            .collect::<Vec<_>>();
        let reference_cell = reference_rows
            .iter()
            .filter(|row| &row.cell == cell)
            .cloned()
            .collect::<Vec<_>>();
        let candidate_metrics = successor_analysis::evaluate_method(&candidate_cell)
            .map_err(|error| invalid(error.to_string()))?;
        let reference_metrics = successor_analysis::evaluate_method(&reference_cell)
            .map_err(|error| invalid(error.to_string()))?;
        cell_deltas.push((
            &candidate_metrics.proposition_brier.value - &reference_metrics.proposition_brier.value,
            &candidate_metrics.utility_brier.value - &reference_metrics.utility_brier.value,
            &candidate_metrics.coverage.value - &reference_metrics.coverage.value,
        ));
    }
    let worst_cell_proposition_brier_delta = cell_deltas
        .iter()
        .map(|(delta, _, _)| delta)
        .max()
        .cloned()
        .ok_or_else(|| invalid("matched cell comparison is empty"))?;
    let worst_cell_utility_brier_delta = cell_deltas
        .iter()
        .map(|(_, delta, _)| delta)
        .max()
        .cloned()
        .ok_or_else(|| invalid("matched cell comparison is empty"))?;
    let worst_cell_coverage_delta = cell_deltas
        .iter()
        .map(|(_, _, delta)| delta)
        .min()
        .cloned()
        .ok_or_else(|| invalid("matched cell comparison is empty"))?;
    let passed = proposition_brier_delta <= Rational::zero()
        && utility_brier_delta <= Rational::zero()
        && coverage_delta >= Rational::zero()
        && cohort.marginalized_brier_delta <= Rational::zero()
        && cohort.marginalized_coverage_delta >= Rational::zero()
        && cohort.noncohort_brier_delta <= Rational::zero()
        && cohort.noncohort_coverage_delta >= Rational::zero()
        && worst_cell_proposition_brier_delta <= Rational::zero()
        && worst_cell_utility_brier_delta <= Rational::zero()
        && worst_cell_coverage_delta >= Rational::zero();
    Ok(BaselineConstraintReport {
        reference,
        proposition_brier_delta,
        utility_brier_delta,
        coverage_delta,
        marginalized_brier_delta: cohort.marginalized_brier_delta,
        marginalized_coverage_delta: cohort.marginalized_coverage_delta,
        noncohort_brier_delta: cohort.noncohort_brier_delta,
        noncohort_coverage_delta: cohort.noncohort_coverage_delta,
        matched_cell_count: cells.len(),
        worst_cell_proposition_brier_delta,
        worst_cell_utility_brier_delta,
        worst_cell_coverage_delta,
        passed,
    })
}

fn recommendation_order(
    left: &SocialCandidateReport,
    right: &SocialCandidateReport,
) -> std::cmp::Ordering {
    right
        .positive_credit_rate
        .cmp(&left.positive_credit_rate)
        .then_with(|| {
            left.development_metrics
                .utility_brier
                .value
                .cmp(&right.development_metrics.utility_brier.value)
        })
        .then_with(|| {
            left.development_cohort_metrics
                .marginalized_minus_noncohort_brier
                .abs()
                .cmp(
                    &right
                        .development_cohort_metrics
                        .marginalized_minus_noncohort_brier
                        .abs(),
                )
        })
        .then_with(|| {
            left.development_metrics
                .proposition_brier
                .value
                .cmp(&right.development_metrics.proposition_brier.value)
        })
        .then_with(|| left.parameters.cmp(&right.parameters))
}

fn affirmative_reachable(world: &WorldArtifact, max_depth: u32) -> BTreeSet<String> {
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
        if depth == max_depth {
            continue;
        }
        for record in &world.evidence {
            if record.source_id == source
                && record.p > 0
                && matches!(record.status, ObservationStatus::Present)
                && reached.insert(record.target_id.clone())
            {
                queue.push_back((record.target_id.clone(), depth + 1));
            }
        }
    }
    reached
}

fn validate_report(report: &SocialParameterSelectionReport) -> Result<(), OracleError> {
    let eligible = report
        .candidates
        .iter()
        .filter(|candidate| candidate.eligible_in_development_grid)
        .collect::<Vec<_>>();
    if report.schema_version != SOCIAL_SELECTION_SCHEMA
        || report.passport_output
            != "common-standing-orientation-prior-with-separate-confidence-coverage-and-lineage"
        || report.candidate_count != 64
        || report.candidates.len() != 64
        || report.training_cell_count != 20
        || report.development_cell_count != 20
        || report.unresolved_requirements.len() != 6
        || report.held_out_cell_count != 0
        || report.prospective_threshold_count != 0
        || report.social_usefulness_established
        || report.representative_social_validity_established
        || report.advancement_authorized
        || report.production_authorized
        || report.disposition
            != if report
                .best_eligible_development_grid_parameter_set_id
                .is_some()
            {
                "best-eligible-development-grid-candidate-only-no-propagation-retained"
            } else {
                "no-eligible-development-grid-candidate-no-propagation-retained"
            }
        || report.candidates.iter().any(|candidate| {
            candidate.safe_baseline_constraints.len() != SAFE_BASELINES.len()
                || candidate
                    .safe_baseline_constraints
                    .iter()
                    .any(|constraint| constraint.matched_cell_count != 20)
                || candidate
                    .attack_constraints
                    .hidden_common_control_safety_established
                || candidate.graph_reachable_rate != candidate.development_metrics.coverage.value
                || candidate.eligible_in_development_grid
                    != candidate.ineligibility_reasons.is_empty()
        })
        || report.candidates.iter().any(|candidate| {
            candidate
                .safe_baseline_constraints
                .iter()
                .map(|constraint| constraint.reference)
                .collect::<Vec<_>>()
                != SAFE_BASELINES
        })
        || report
            .best_eligible_development_grid_parameter_set_id
            .is_some()
            != !eligible.is_empty()
    {
        return Err(invalid("social parameter selection contract changed"));
    }
    if let Some(recommended) = &report.best_eligible_development_grid_parameter_set_id {
        let expected = eligible
            .into_iter()
            .min_by(|left, right| recommendation_order(left, right))
            .ok_or_else(|| invalid("recommendation has no eligible candidate"))?;
        if &expected.parameters.parameter_set_id != recommended {
            return Err(invalid(
                "recommendation is not the frozen lexicographic optimum",
            ));
        }
    }
    Ok(())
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

fn match_group(family: &WorldFamily) -> &'static str {
    match family {
        WorldFamily::LegitimateTeam | WorldFamily::ReciprocalRing => "matched-dense",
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

fn credit_label(rule: CreditRule) -> &'static str {
    match rule {
        CreditRule::Raw => "raw",
        CreditRule::QuorumTwo => "quorum2",
        CreditRule::TrimmedTailTwo => "trim2",
        CreditRule::DirectThenTrimmedTailTwo => "direct-trim2",
    }
}

fn compact(value: &Rational) -> String {
    value.to_string().replace('/', "of")
}

fn digest<T: Serialize>(value: &T) -> Result<String, OracleError> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(format!(
        "standing social parameter selection: {}",
        message.into()
    ))
}
