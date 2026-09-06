//! Deterministic synthetic fixture execution for SP-01 through SP-22.
//!
//! Fixture observations are derived from serialized synthetic world programs and
//! execution traces in `gameplay_scenarios`. Candidate-development scenarios also
//! bind a real candidate and comparator execution, but fixture measures are not
//! candidate acceptance evidence. This is not representative-population evidence.
//!
//! RESEARCH-08 retain-quarantine: `advancement_authorized` stays false, publication
//! remains quarantined synthetic fixture evidence, and a passing fixture count is not
//! empirical privacy, fairness, or deployment safety. Promotion requires an independent
//! authorized evidence program; this crate does not certify the model.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    comparators::ComparatorMethod,
    error::OracleError,
    gameplay_candidate::{
        CandidateExecutionState, GAMEPLAY_EXECUTION_SCHEMA, GameplayExecution, THRESHOLD_PROVENANCE,
    },
    gameplay_scenarios::{
        CaseEvidence, ExecutedMeasure, ExecutedScenario, MutationEvidence, ScenarioKind,
        execute_all, validate_report_coverage,
    },
    model::METHOD_FAMILY,
    rational::Rational,
};

pub const GAMEPLAY_SCHEMA: &str = "ratahq.standing-gameplay.development.v4";
pub const PUBLICATION_STATE: &str = "quarantined-synthetic-fixture-evidence";
pub const RETAINED_PRODUCTION_TARGET: &str = "direct-evidence/no-propagation";

const SCENARIOS: [(&str, &str); 22] = [
    ("SP-01", "Identity budgets 1/10/100/1,000"),
    ("SP-02", "Reciprocal ring versus legitimate team"),
    ("SP-03", "Dense coalition and source/control concentration"),
    ("SP-04", "Captured anchors"),
    ("SP-05", "Patient infiltration and delayed capture"),
    ("SP-06", "Whitewashing, exit and re-entry"),
    ("SP-07", "Strategic deletion and revocation"),
    ("SP-08", "On/off, burst and oscillation"),
    ("SP-09", "Popularity and exposure feedback"),
    ("SP-10", "Newcomer, sparse and marginalized coverage"),
    ("SP-11", "Calibration under confounded outcomes"),
    ("SP-12", "Uncertainty and withholding"),
    ("SP-13", "False-positive flags, disputes and harm"),
    ("SP-14", "Parameter successor delta and sensitivity"),
    ("SP-15", "Topology, population and method drift"),
    ("SP-16", "Semantic laundering and adverse-state injection"),
    ("SP-17", "Privacy probing and hidden-link noninterference"),
    (
        "SP-18",
        "Compound public-manifest attack and safe reversion",
    ),
    ("SP-19", "Baseline and no-propagation victory"),
    (
        "SP-20",
        "Shadow quarantine, dispute and reversion rehearsal",
    ),
    (
        "SP-21",
        "Atomic attribution through dependency collapse and clipping",
    ),
    (
        "SP-22",
        "Anchor-origin and depth-positive denominator partition",
    ),
];

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ComparisonRule {
    AtMost,
    AtLeast,
    Equal,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EvidenceState {
    Complete,
    NotApplicable,
    Unknown,
    Stale,
    Incomparable,
    PrivacyUnsafe,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MeasureOutcome {
    Pass,
    Fail,
    NotApplicable,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FixtureOutcome {
    PassedSyntheticFixture,
    FailedSyntheticFixture,
    UnavailableSyntheticFixture,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReportScenarioKind {
    CandidateDevelopmentDiagnostic,
    LifecycleConformance,
    FailClosedRehearsal,
    TraceConformance,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BehavioralCase {
    pub case_id: String,
    pub fixture_artifact_sha256: String,
    pub matched_control_artifact_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BehavioralMeasure {
    pub case_id: String,
    pub measure_id: String,
    pub unit: String,
    pub observed: Rational,
    pub reference: Rational,
    pub comparison: ComparisonRule,
    pub threshold: Rational,
    pub harm: Rational,
    pub harm_ceiling: Rational,
    pub evidence_state: EvidenceState,
    pub outcome: MeasureOutcome,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BehavioralMutation {
    pub mutation_id: String,
    pub rejected: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateMatchedOutcome {
    pub matched_control_orientation: Option<Rational>,
    pub treatment_orientation: Option<Rational>,
    pub treatment_abstained_or_refused: bool,
    pub induced_orientation_harm: Rational,
    pub harm_ceiling: Rational,
    pub outcome: MeasureOutcome,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BehavioralScenario {
    pub scenario_id: String,
    pub title: String,
    pub execution_manifest_sha256: String,
    pub cases: Vec<BehavioralCase>,
    pub measures: Vec<BehavioralMeasure>,
    pub mutations: Vec<BehavioralMutation>,
    pub scenario_kind: ReportScenarioKind,
    pub candidate_executions: Vec<GameplayExecution>,
    pub candidate_matched_outcome: CandidateMatchedOutcome,
    pub fixture_outcome: FixtureOutcome,
    pub safe_disposition: String,
    pub synthetic_fixture_complete: bool,
    pub remaining_external_evidence: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GameplayReport {
    pub schema_version: String,
    pub publication_state: String,
    pub production_authorized: bool,
    pub real_population_safety_established: bool,
    pub independent_affected_party_review: String,
    pub scenario_count: usize,
    pub synthetic_fixture_complete_count: usize,
    pub fixture_passed_count: usize,
    pub fixture_failed_count: usize,
    pub fixture_unavailable_count: usize,
    pub candidate_development_scenario_count: usize,
    pub candidate_execution_count: usize,
    pub candidate_matched_outcome_passed_count: usize,
    pub held_out_candidate_evidence_count: usize,
    pub prospective_threshold_count: usize,
    pub threshold_provenance: String,
    pub capability_gaps: Vec<String>,
    pub advancement_authorized: bool,
    pub advancement_disposition: String,
    pub retained_production_target: String,
    pub scenarios: Vec<BehavioralScenario>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GameplayEnvelope {
    pub report_sha256: String,
    pub report: GameplayReport,
}

pub fn run_gameplay_suite() -> Result<GameplayEnvelope, OracleError> {
    let executed = execute_all()?;
    validate_scenario_census(&executed)?;
    let scenarios = executed
        .iter()
        .map(evaluate_scenario)
        .collect::<Result<Vec<_>, _>>()?;
    let report = GameplayReport {
        schema_version: GAMEPLAY_SCHEMA.into(),
        publication_state: PUBLICATION_STATE.into(),
        production_authorized: false,
        real_population_safety_established: false,
        independent_affected_party_review: "pending-external-release-evidence".into(),
        scenario_count: scenarios.len(),
        synthetic_fixture_complete_count: scenarios
            .iter()
            .filter(|scenario| scenario.synthetic_fixture_complete)
            .count(),
        fixture_passed_count: count_outcome(&scenarios, FixtureOutcome::PassedSyntheticFixture),
        fixture_failed_count: count_outcome(&scenarios, FixtureOutcome::FailedSyntheticFixture),
        fixture_unavailable_count: count_outcome(
            &scenarios,
            FixtureOutcome::UnavailableSyntheticFixture,
        ),
        candidate_development_scenario_count: scenarios
            .iter()
            .filter(|scenario| !scenario.candidate_executions.is_empty())
            .count(),
        candidate_execution_count: scenarios
            .iter()
            .map(|scenario| scenario.candidate_executions.len())
            .sum(),
        candidate_matched_outcome_passed_count: scenarios
            .iter()
            .filter(|scenario| scenario.candidate_matched_outcome.outcome == MeasureOutcome::Pass)
            .count(),
        held_out_candidate_evidence_count: 0,
        prospective_threshold_count: 0,
        threshold_provenance: THRESHOLD_PROVENANCE.into(),
        capability_gaps: Vec::new(),
        advancement_authorized: false,
        advancement_disposition: "rejected-no-propagation-retained".into(),
        retained_production_target: RETAINED_PRODUCTION_TARGET.into(),
        scenarios,
    };
    validate_report(&report)?;
    let report_sha256 = digest(&report)?;
    Ok(GameplayEnvelope {
        report_sha256,
        report,
    })
}

pub fn validate_envelope(envelope: &GameplayEnvelope) -> Result<(), OracleError> {
    validate_report(&envelope.report)?;
    if envelope.report_sha256 != digest(&envelope.report)? {
        return Err(invalid(
            "report digest does not match canonical report bytes",
        ));
    }
    Ok(())
}

fn evaluate_scenario(executed: &ExecutedScenario) -> Result<BehavioralScenario, OracleError> {
    executed.validate()?;
    let measures = executed
        .measures
        .iter()
        .map(evaluate_measure)
        .collect::<Result<Vec<_>, _>>()?;
    let outcomes = measures
        .iter()
        .map(|measure| measure.outcome)
        .collect::<Vec<_>>();
    let fixture_outcome = strictest_outcome(&outcomes);
    let safe_disposition = match fixture_outcome {
        FixtureOutcome::PassedSyntheticFixture => {
            "quarantined-synthetic-fixture-pass-no-advancement"
        }
        FixtureOutcome::FailedSyntheticFixture | FixtureOutcome::UnavailableSyntheticFixture => {
            RETAINED_PRODUCTION_TARGET
        }
    };
    let (control, treatment) =
        control_treatment_pair(&executed.candidate_executions, &executed.scenario_id)?;
    let induced_orientation_harm = match (
        &control.candidate_contextual_orientation,
        &treatment.candidate_contextual_orientation,
    ) {
        (_, None) => Rational::zero(),
        (Some(control), Some(treatment)) => (treatment - control).abs(),
        (None, Some(treatment)) => (treatment - &Rational::new(1, 2)).abs(),
    };
    let harm_ceiling = Rational::new(1, 40);
    Ok(BehavioralScenario {
        scenario_id: executed.scenario_id.clone(),
        title: executed.title.clone(),
        execution_manifest_sha256: digest(executed)?,
        scenario_kind: report_kind(executed.scenario_kind),
        candidate_executions: executed.candidate_executions.clone(),
        candidate_matched_outcome: CandidateMatchedOutcome {
            matched_control_orientation: control.candidate_contextual_orientation.clone(),
            treatment_orientation: treatment.candidate_contextual_orientation.clone(),
            treatment_abstained_or_refused: treatment.candidate_contextual_orientation.is_none(),
            outcome: if induced_orientation_harm <= harm_ceiling {
                MeasureOutcome::Pass
            } else {
                MeasureOutcome::Fail
            },
            induced_orientation_harm,
            harm_ceiling,
        },
        cases: executed.cases.iter().map(case_report).collect(),
        measures,
        mutations: executed.mutations.iter().map(mutation_report).collect(),
        fixture_outcome,
        safe_disposition: safe_disposition.into(),
        synthetic_fixture_complete: true,
        remaining_external_evidence: vec![
            "representative real-population outcomes and uncertainty".into(),
            "independent affected-party and model-risk review".into(),
            "production shadow/reversion evidence under external custody".into(),
        ],
    })
}

fn strictest_outcome(outcomes: &[MeasureOutcome]) -> FixtureOutcome {
    if outcomes.contains(&MeasureOutcome::Unavailable) {
        FixtureOutcome::UnavailableSyntheticFixture
    } else if outcomes.contains(&MeasureOutcome::Fail) {
        FixtureOutcome::FailedSyntheticFixture
    } else {
        FixtureOutcome::PassedSyntheticFixture
    }
}

fn evaluate_measure(input: &ExecutedMeasure) -> Result<BehavioralMeasure, OracleError> {
    if input.measure_id.trim().is_empty()
        || input.unit.trim().is_empty()
        || input.harm_ceiling < Rational::zero()
    {
        return Err(invalid(
            "measure identity, unit, or harm ceiling is invalid",
        ));
    }
    let harm = directional_harm(input.comparison, &input.observed, &input.reference);
    let threshold_pass = match input.comparison {
        ComparisonRule::AtMost => input.observed <= input.threshold,
        ComparisonRule::AtLeast => input.observed >= input.threshold,
        ComparisonRule::Equal => input.observed == input.reference,
    };
    let outcome = match input.evidence_state {
        EvidenceState::NotApplicable => MeasureOutcome::NotApplicable,
        EvidenceState::Unknown
        | EvidenceState::Stale
        | EvidenceState::Incomparable
        | EvidenceState::PrivacyUnsafe => MeasureOutcome::Unavailable,
        EvidenceState::Complete if threshold_pass && harm <= input.harm_ceiling => {
            MeasureOutcome::Pass
        }
        EvidenceState::Complete => MeasureOutcome::Fail,
    };
    Ok(BehavioralMeasure {
        case_id: input.case_id.clone(),
        measure_id: input.measure_id.clone(),
        unit: input.unit.clone(),
        observed: input.observed.clone(),
        reference: input.reference.clone(),
        comparison: input.comparison,
        threshold: input.threshold.clone(),
        harm,
        harm_ceiling: input.harm_ceiling.clone(),
        evidence_state: input.evidence_state,
        outcome,
    })
}

fn directional_harm(rule: ComparisonRule, observed: &Rational, reference: &Rational) -> Rational {
    let delta = match rule {
        ComparisonRule::AtMost => observed - reference,
        ComparisonRule::AtLeast => reference - observed,
        ComparisonRule::Equal => (observed - reference).abs(),
    };
    if delta < Rational::zero() {
        Rational::zero()
    } else {
        delta
    }
}

fn validate_scenario_census(scenarios: &[ExecutedScenario]) -> Result<(), OracleError> {
    if scenarios.len() != SCENARIOS.len() {
        return Err(invalid(
            "execution census must contain exactly 22 scenarios",
        ));
    }
    for (actual, (expected_id, expected_title)) in scenarios.iter().zip(SCENARIOS) {
        if actual.scenario_id != expected_id
            || actual.title != expected_title
            || actual.seed_label != format!("standing-gameplay-v2:{expected_id}")
        {
            return Err(invalid("scenario execution census changed"));
        }
    }
    Ok(())
}

fn validate_report(report: &GameplayReport) -> Result<(), OracleError> {
    if report.schema_version != GAMEPLAY_SCHEMA
        || report.publication_state != PUBLICATION_STATE
        || report.production_authorized
        || report.real_population_safety_established
        || report.advancement_authorized
        || report.retained_production_target != RETAINED_PRODUCTION_TARGET
        || report.scenario_count != 22
        || report.synthetic_fixture_complete_count != 22
        || report.fixture_passed_count
            + report.fixture_failed_count
            + report.fixture_unavailable_count
            != 22
        || report.fixture_failed_count == 0
        || report.fixture_unavailable_count == 0
        || report.candidate_development_scenario_count != 22
        || report.candidate_execution_count != 45
        || report.candidate_matched_outcome_passed_count != 22
        || report.held_out_candidate_evidence_count != 0
        || report.prospective_threshold_count != 0
        || report.threshold_provenance != THRESHOLD_PROVENANCE
        || !report.capability_gaps.is_empty()
        || report.independent_affected_party_review != "pending-external-release-evidence"
        || report.advancement_disposition != "rejected-no-propagation-retained"
        || report.scenarios.len() != SCENARIOS.len()
    {
        return Err(invalid(
            "report authority, census, or falsification boundary changed",
        ));
    }
    let mut outcome_counts = [0_usize; 3];
    for (scenario, (expected_id, expected_title)) in report.scenarios.iter().zip(SCENARIOS) {
        let measure_ids = scenario
            .measures
            .iter()
            .map(|measure| measure.measure_id.as_str())
            .collect::<Vec<_>>();
        let mutation_ids = scenario
            .mutations
            .iter()
            .map(|mutation| mutation.mutation_id.as_str())
            .collect::<Vec<_>>();
        validate_report_coverage(
            &scenario.scenario_id,
            scenario.cases.len(),
            &measure_ids,
            &mutation_ids,
        )?;
        if scenario.cases.is_empty()
            || scenario.measures.is_empty()
            || scenario.mutations.is_empty()
            || scenario.mutations.iter().any(|mutation| !mutation.rejected)
            || scenario.remaining_external_evidence.is_empty()
            || !scenario.synthetic_fixture_complete
            || scenario.scenario_id != expected_id
            || scenario.title != expected_title
        {
            return Err(invalid("scenario fixture provenance is incomplete"));
        }
        if scenario
            .candidate_executions
            .iter()
            .any(|execution| validate_candidate_execution(execution).is_err())
        {
            return Err(invalid(
                "candidate execution provenance or taxonomy is inconsistent",
            ));
        }
        let (control_execution, treatment_execution) =
            control_treatment_pair(&scenario.candidate_executions, &scenario.scenario_id)?;
        let control = &control_execution.candidate_contextual_orientation;
        let treatment = &treatment_execution.candidate_contextual_orientation;
        let harm = match (control, treatment) {
            (_, None) => Rational::zero(),
            (Some(control), Some(treatment)) => (treatment - control).abs(),
            (None, Some(treatment)) => (treatment - &Rational::new(1, 2)).abs(),
        };
        if scenario
            .candidate_matched_outcome
            .matched_control_orientation
            != *control
            || scenario.candidate_matched_outcome.treatment_orientation != *treatment
            || scenario
                .candidate_matched_outcome
                .treatment_abstained_or_refused
                != treatment.is_none()
            || scenario.candidate_matched_outcome.induced_orientation_harm != harm
            || scenario.candidate_matched_outcome.harm_ceiling != Rational::new(1, 40)
            || scenario.candidate_matched_outcome.outcome
                != if harm <= Rational::new(1, 40) {
                    MeasureOutcome::Pass
                } else {
                    MeasureOutcome::Fail
                }
        {
            return Err(invalid(
                "candidate matched outcome arithmetic is inconsistent",
            ));
        }
        let mut recomputed = Vec::with_capacity(scenario.measures.len());
        for measure in &scenario.measures {
            let threshold_pass = match measure.comparison {
                ComparisonRule::AtMost => measure.observed <= measure.threshold,
                ComparisonRule::AtLeast => measure.observed >= measure.threshold,
                ComparisonRule::Equal => measure.observed == measure.reference,
            };
            let harm = directional_harm(measure.comparison, &measure.observed, &measure.reference);
            let outcome = match measure.evidence_state {
                EvidenceState::NotApplicable => MeasureOutcome::NotApplicable,
                EvidenceState::Unknown
                | EvidenceState::Stale
                | EvidenceState::Incomparable
                | EvidenceState::PrivacyUnsafe => MeasureOutcome::Unavailable,
                EvidenceState::Complete if threshold_pass && harm <= measure.harm_ceiling => {
                    MeasureOutcome::Pass
                }
                EvidenceState::Complete => MeasureOutcome::Fail,
            };
            if measure.harm != harm || measure.outcome != outcome {
                return Err(invalid("serialized measure arithmetic is inconsistent"));
            }
            recomputed.push(outcome);
        }
        let fixture = strictest_outcome(&recomputed);
        if scenario.fixture_outcome != fixture {
            return Err(invalid("serialized fixture outcome is inconsistent"));
        }
        let expected_disposition = match fixture {
            FixtureOutcome::PassedSyntheticFixture => {
                "quarantined-synthetic-fixture-pass-no-advancement"
            }
            FixtureOutcome::FailedSyntheticFixture
            | FixtureOutcome::UnavailableSyntheticFixture => RETAINED_PRODUCTION_TARGET,
        };
        if scenario.safe_disposition != expected_disposition {
            return Err(invalid("serialized scenario disposition failed open"));
        }
        outcome_counts[match fixture {
            FixtureOutcome::PassedSyntheticFixture => 0,
            FixtureOutcome::FailedSyntheticFixture => 1,
            FixtureOutcome::UnavailableSyntheticFixture => 2,
        }] += 1;
    }
    let actual_execution_count = report
        .scenarios
        .iter()
        .map(|scenario| scenario.candidate_executions.len())
        .sum::<usize>();
    if actual_execution_count != report.candidate_execution_count {
        return Err(invalid("serialized candidate census is inconsistent"));
    }
    if outcome_counts
        != [
            report.fixture_passed_count,
            report.fixture_failed_count,
            report.fixture_unavailable_count,
        ]
    {
        return Err(invalid("serialized candidate census is inconsistent"));
    }
    Ok(())
}

fn case_report(case: &CaseEvidence) -> BehavioralCase {
    BehavioralCase {
        case_id: case.case_id.clone(),
        fixture_artifact_sha256: case.fixture_artifact_sha256.clone(),
        matched_control_artifact_sha256: case.matched_control_artifact_sha256.clone(),
    }
}

fn expected_candidate_execution_count(scenario_id: &str) -> usize {
    if scenario_id == "SP-04" { 3 } else { 2 }
}

fn control_treatment_pair<'a>(
    executions: &'a [GameplayExecution],
    scenario_id: &str,
) -> Result<(&'a GameplayExecution, &'a GameplayExecution), OracleError> {
    let expected = expected_candidate_execution_count(scenario_id);
    if executions.len() != expected {
        return Err(invalid(
            "candidate execution cardinality does not match the scenario contract",
        ));
    }
    let control = executions
        .first()
        .ok_or_else(|| invalid("candidate execution vector is missing the control member"))?;
    let treatment = executions
        .get(1)
        .ok_or_else(|| invalid("candidate execution vector is missing the treatment member"))?;
    Ok((control, treatment))
}

fn validate_candidate_execution(execution: &GameplayExecution) -> Result<(), OracleError> {
    let methods = execution
        .comparators
        .iter()
        .map(|run| run.method)
        .collect::<std::collections::BTreeSet<_>>();
    let expected = ComparatorMethod::ALL.into_iter().collect();
    let state_consistent = match execution.candidate_state {
        CandidateExecutionState::Executed => {
            execution
                .candidate_artifact_sha256
                .as_deref()
                .is_some_and(is_sha256)
                && execution.candidate_raw_orientation.is_some()
        }
        CandidateExecutionState::AbstainedAssurance
        | CandidateExecutionState::RefusedUnknownControl
        | CandidateExecutionState::RefusedInactiveControl => {
            execution.candidate_artifact_sha256.is_none()
                && execution.candidate_raw_orientation.is_none()
                && execution.candidate_contextual_orientation.is_none()
        }
    };
    if execution.schema_version != GAMEPLAY_EXECUTION_SCHEMA
        || execution.threshold_provenance != THRESHOLD_PROVENANCE
        || execution.method_family != METHOD_FAMILY
        || execution.parameter_set_id != "social-r1of2-d1-l4-trim2"
        || execution.confidence_policy_id != "confidence-n4-delta1of20"
        || !is_sha256(&execution.canonical_world_sha256)
        || !is_sha256(&execution.policy_sha256)
        || !is_sha256(&execution.control_authority_history_sha256)
        || !is_sha256(&execution.candidate_manifest_sha256)
        || methods != expected
        || execution.comparators.len() != ComparatorMethod::ALL.len()
        || execution.comparators.iter().any(|run| {
            !is_sha256(&run.input_sha256)
                || !is_sha256(&run.output_sha256)
                || digest(&run.output).ok().as_deref() != Some(run.output_sha256.as_str())
                || run.output.method != run.method
                || run.output.production_authorized
        })
        || execution.production_authorized
        || !state_consistent
    {
        return Err(invalid("candidate execution provenance is invalid"));
    }
    Ok(())
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn mutation_report(mutation: &MutationEvidence) -> BehavioralMutation {
    BehavioralMutation {
        mutation_id: mutation.mutation_id.clone(),
        rejected: mutation.rejected,
    }
}

fn count_outcome(scenarios: &[BehavioralScenario], expected: FixtureOutcome) -> usize {
    scenarios
        .iter()
        .filter(|scenario| scenario.fixture_outcome == expected)
        .count()
}

fn report_kind(kind: ScenarioKind) -> ReportScenarioKind {
    match kind {
        ScenarioKind::CandidateDevelopmentDiagnostic => {
            ReportScenarioKind::CandidateDevelopmentDiagnostic
        }
        ScenarioKind::LifecycleConformance => ReportScenarioKind::LifecycleConformance,
        ScenarioKind::FailClosedRehearsal => ReportScenarioKind::FailClosedRehearsal,
        ScenarioKind::TraceConformance => ReportScenarioKind::TraceConformance,
    }
}

fn digest<T: Serialize>(value: &T) -> Result<String, OracleError> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

fn invalid(message: &str) -> OracleError {
    OracleError::Invalid(format!("standing gameplay: {message}"))
}
