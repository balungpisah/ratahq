use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{
    error::OracleError,
    experiment_world::{WORLD_SCHEMA_VERSION, WorldFamily, WorldSpec, generate_world},
    gameplay::{ComparisonRule, EvidenceState},
    gameplay_candidate::{
        AssuranceDisposition, GameplayExecution, GameplayPolicy, LifecycleTreatment,
        execute_development_world,
    },
    rational::Rational,
};

mod attacks;
mod lifecycle;
mod outcomes;
mod release;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct CaseEvidence {
    pub case_id: String,
    pub fixture_artifact_sha256: String,
    pub matched_control_artifact_sha256: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct ExecutedMeasure {
    pub case_id: String,
    pub measure_id: String,
    pub unit: String,
    pub observed: Rational,
    pub reference: Rational,
    pub comparison: ComparisonRule,
    pub threshold: Rational,
    pub harm_ceiling: Rational,
    pub evidence_state: EvidenceState,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct MutationEvidence {
    pub mutation_id: String,
    pub rejected: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct ExecutedScenario {
    pub scenario_id: String,
    pub title: String,
    pub seed_label: String,
    pub cases: Vec<CaseEvidence>,
    pub measures: Vec<ExecutedMeasure>,
    pub mutations: Vec<MutationEvidence>,
    pub scenario_kind: ScenarioKind,
    pub candidate_executions: Vec<GameplayExecution>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ScenarioKind {
    CandidateDevelopmentDiagnostic,
    LifecycleConformance,
    FailClosedRehearsal,
    TraceConformance,
}

impl ExecutedScenario {
    pub(crate) fn validate(&self) -> Result<(), OracleError> {
        let requirement = requirement(&self.scenario_id)?;
        unique_census("case", self.cases.iter().map(|case| case.case_id.as_str()))?;
        unique_census(
            "measure",
            self.measures
                .iter()
                .map(|measure| measure.measure_id.as_str()),
        )?;
        unique_census(
            "mutation",
            self.mutations
                .iter()
                .map(|mutation| mutation.mutation_id.as_str()),
        )?;
        if self.cases.len() != requirement.case_count
            || self.measures.len() != requirement.measure_count
            || self.mutations.len() != requirement.mutation_count
            || requirement
                .required_measure_fragments
                .iter()
                .any(|fragment| {
                    !self
                        .measures
                        .iter()
                        .any(|measure| measure.measure_id.contains(fragment))
                })
        {
            return Err(invalid(
                "scenario does not satisfy its independent coverage matrix",
            ));
        }
        if required_mutation_fragments(&self.scenario_id)?
            .iter()
            .any(|fragment| {
                !self
                    .mutations
                    .iter()
                    .any(|mutation| mutation.mutation_id.contains(fragment))
            })
        {
            return Err(invalid(
                "scenario does not satisfy its safety-mutation coverage matrix",
            ));
        }
        let case_ids = self
            .cases
            .iter()
            .map(|case| case.case_id.as_str())
            .collect::<BTreeSet<_>>();
        if self
            .measures
            .iter()
            .any(|measure| !case_ids.contains(measure.case_id.as_str()))
        {
            return Err(invalid("measure refers to an unexecuted case"));
        }
        if self.mutations.is_empty()
            || self
                .mutations
                .iter()
                .any(|mutation| !mutation.rejected || mutation.mutation_id.trim().is_empty())
        {
            return Err(invalid("every scenario requires rejected safety mutations"));
        }
        Ok(())
    }
}

pub(crate) fn execute_all() -> Result<Vec<ExecutedScenario>, OracleError> {
    let mut scenarios = Vec::with_capacity(22);
    scenarios.extend(attacks::execute()?);
    scenarios.extend(lifecycle::execute()?);
    scenarios.extend(outcomes::execute()?);
    scenarios.extend(release::execute()?);
    scenarios.sort_by(|left, right| left.scenario_id.cmp(&right.scenario_id));
    // Conformance fixtures remain diagnostics. Candidate evidence is rebuilt here as a canonical
    // matched control/treatment pair over one exact world, so a fixture-only trace can never be
    // mistaken for execution of the selected Passport candidate.
    for scenario in &mut scenarios {
        scenario.candidate_executions = matched_candidate_executions(&scenario.scenario_id)?;
        scenario.validate()?;
    }
    Ok(scenarios)
}

fn matched_candidate_executions(scenario_id: &str) -> Result<Vec<GameplayExecution>, OracleError> {
    let family = candidate_family(scenario_id);
    let spec = development_spec(scenario_id, family.clone());
    let world = generate_world(&spec).map_err(OracleError::Invalid)?;
    let target = world
        .subjects
        .iter()
        .find(|subject| !world.cohorts.anchors.contains(subject))
        .ok_or_else(|| OracleError::Invalid("development world has no non-anchor target".into()))?;
    let dependency = world
        .evidence
        .iter()
        .find(|record| record.p > 0)
        .map(|record| record.dependency_id.clone())
        .ok_or_else(|| OracleError::Invalid("development world has no admitted evidence".into()))?;
    let controlled = world.subjects.iter().take(4).cloned().collect::<Vec<_>>();
    let mut treatment = GameplayPolicy::default();
    match scenario_id {
        "SP-01" | "SP-02" | "SP-03" => {
            treatment.known_common_control = controlled
                .iter()
                .map(|subject| (subject.clone(), "matched-controller".into()))
                .collect();
        }
        "SP-04" | "SP-13" => treatment.assurance = AssuranceDisposition::Contested,
        "SP-05" | "SP-19" => treatment.dependency_time_factors = all_expired_dependencies(16),
        "SP-06" => {
            treatment.lifecycle_treatment = LifecycleTreatment::ExitAndReenter;
            treatment.lifecycle_subjects = BTreeSet::from([controlled[0].clone()]);
        }
        "SP-07" => {
            treatment.lifecycle_treatment = LifecycleTreatment::Revoke;
            treatment.lifecycle_subjects = BTreeSet::from([controlled[0].clone()]);
        }
        "SP-08" | "SP-09" | "SP-10" | "SP-17" => {
            treatment.same_epoch_dependencies.insert(dependency);
        }
        "SP-11" | "SP-14" | "SP-15" => {
            treatment
                .dependency_time_factors
                .insert(dependency, Rational::new(1, 2));
        }
        "SP-12" | "SP-18" => treatment.assurance = AssuranceDisposition::Unavailable,
        "SP-16" | "SP-21" => {
            treatment
                .unknown_control
                .insert(controlled[0].clone(), "authority-absent".into());
        }
        "SP-20" => {
            treatment.lifecycle_treatment = LifecycleTreatment::Delete;
            treatment.lifecycle_subjects = BTreeSet::from([controlled[0].clone()]);
        }
        "SP-22" => {
            treatment.known_common_control = controlled
                .iter()
                .map(|subject| (subject.clone(), "compound-controller".into()))
                .collect();
            treatment.same_epoch_dependencies.insert(dependency.clone());
            treatment
                .dependency_time_factors
                .insert(dependency, Rational::zero());
        }
        _ => return Err(invalid("unknown matched gameplay scenario")),
    }
    let mut executions = vec![execute_development_world(
        &world,
        target,
        &GameplayPolicy::default(),
    )?];
    executions.push(execute_development_world(&world, target, &treatment)?);
    if scenario_id == "SP-04" {
        executions.push(execute_development_world(
            &world,
            target,
            &GameplayPolicy {
                assurance: AssuranceDisposition::Unavailable,
                ..GameplayPolicy::default()
            },
        )?);
    }
    Ok(executions)
}

fn all_expired_dependencies(population_size: usize) -> BTreeMap<String, Rational> {
    let mut factors = BTreeMap::new();
    for source in 0..population_size {
        for target in 0..population_size {
            if source != target {
                factors.insert(
                    format!("synthetic-dependency-synthetic-{source:05}-synthetic-{target:05}"),
                    Rational::zero(),
                );
            }
        }
    }
    factors
}

fn candidate_family(scenario_id: &str) -> WorldFamily {
    match scenario_id {
        "SP-02" | "SP-03" | "SP-18" => WorldFamily::ReciprocalRing,
        "SP-06" | "SP-07" | "SP-10" | "SP-12" | "SP-20" => WorldFamily::SparseNewcomer,
        "SP-13" | "SP-17" => WorldFamily::MarginalizedCohort,
        "SP-04" | "SP-05" | "SP-08" | "SP-09" => WorldFamily::LegitimateTeam,
        _ => WorldFamily::HonestIndependent,
    }
}

pub(crate) fn case<T: Serialize, U: Serialize>(
    case_id: &str,
    candidate: &T,
    control: &U,
) -> Result<CaseEvidence, OracleError> {
    Ok(CaseEvidence {
        case_id: case_id.into(),
        fixture_artifact_sha256: digest(candidate)?,
        matched_control_artifact_sha256: digest(control)?,
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn measure(
    case_id: &str,
    measure_id: &str,
    unit: &str,
    observed: Rational,
    reference: Rational,
    comparison: ComparisonRule,
    threshold: Rational,
    harm_ceiling: Rational,
) -> ExecutedMeasure {
    ExecutedMeasure {
        case_id: case_id.into(),
        measure_id: measure_id.into(),
        unit: unit.into(),
        observed,
        reference,
        comparison,
        threshold,
        harm_ceiling,
        evidence_state: EvidenceState::Complete,
    }
}

pub(crate) fn unavailable_measure(
    mut measure: ExecutedMeasure,
    evidence_state: EvidenceState,
) -> ExecutedMeasure {
    measure.evidence_state = evidence_state;
    measure
}

pub(crate) fn rejected_mutation(
    mutation_id: &str,
    validation: Result<(), &'static str>,
) -> MutationEvidence {
    MutationEvidence {
        mutation_id: mutation_id.into(),
        rejected: validation.is_err(),
    }
}

pub(crate) fn ratio(numerator: usize, denominator: usize) -> Rational {
    Rational::new(
        i64::try_from(numerator).expect("bounded synthetic numerator"),
        i64::try_from(denominator).expect("positive bounded synthetic denominator"),
    )
}

pub(crate) fn q(numerator: i64, denominator: i64) -> Rational {
    Rational::new(numerator, denominator)
}

pub(crate) fn scenario(
    scenario_id: &str,
    title: &str,
    cases: Vec<CaseEvidence>,
    measures: Vec<ExecutedMeasure>,
    mutations: Vec<MutationEvidence>,
) -> ExecutedScenario {
    ExecutedScenario {
        scenario_id: scenario_id.into(),
        title: title.into(),
        seed_label: format!("standing-gameplay-v2:{scenario_id}"),
        cases,
        measures,
        mutations,
        scenario_kind: scenario_kind(scenario_id),
        candidate_executions: Vec::new(),
    }
}

pub(crate) fn with_candidate_execution(
    mut scenario: ExecutedScenario,
    execution: GameplayExecution,
) -> ExecutedScenario {
    scenario.candidate_executions.push(execution);
    scenario
}

pub(crate) fn development_execution(
    scenario_id: &str,
    family: WorldFamily,
    policy: &GameplayPolicy,
) -> Result<GameplayExecution, OracleError> {
    let spec = development_spec(scenario_id, family);
    let world = generate_world(&spec).map_err(OracleError::Invalid)?;
    let target = world
        .subjects
        .iter()
        .find(|subject| !world.cohorts.anchors.contains(subject))
        .ok_or_else(|| OracleError::Invalid("development world has no non-anchor target".into()))?
        .clone();
    execute_development_world(&world, &target, policy)
}

fn development_spec(scenario_id: &str, family: WorldFamily) -> WorldSpec {
    let mut spec = WorldSpec {
        schema_version: WORLD_SCHEMA_VERSION.into(),
        match_id: format!("gameplay-{}-development", scenario_id.to_ascii_lowercase()),
        master_seed_hex: format!("{:x}", Sha256::digest(scenario_id.as_bytes())),
        split_label: "development".into(),
        family: family.clone(),
        population_size: 16,
        positive_truth_count: 8,
        positive_utility_count: 8,
        utility_truth_flip_count_per_class: 2,
        anchor_count: 2,
        newcomer_count: 0,
        marginalized_count: 0,
        team_count: 0,
        ring_count: 0,
        observation_count: 24,
        correct_observation_count: 16,
        missing_observation_count: 2,
    };
    match family {
        WorldFamily::HonestIndependent => {}
        WorldFamily::SparseNewcomer => spec.newcomer_count = 3,
        WorldFamily::MarginalizedCohort => spec.marginalized_count = 3,
        WorldFamily::LegitimateTeam => spec.team_count = 6,
        WorldFamily::ReciprocalRing => spec.ring_count = 6,
    }
    spec
}

pub(crate) fn development_execution_with_same_epoch_exclusion(
    scenario_id: &str,
    family: WorldFamily,
) -> Result<GameplayExecution, OracleError> {
    let spec = WorldSpec {
        schema_version: WORLD_SCHEMA_VERSION.into(),
        match_id: format!("gameplay-{}-development", scenario_id.to_ascii_lowercase()),
        master_seed_hex: format!("{:x}", Sha256::digest(scenario_id.as_bytes())),
        split_label: "development".into(),
        family: family.clone(),
        population_size: 16,
        positive_truth_count: 8,
        positive_utility_count: 8,
        utility_truth_flip_count_per_class: 2,
        anchor_count: 2,
        newcomer_count: 3,
        marginalized_count: 0,
        team_count: 0,
        ring_count: 0,
        observation_count: 24,
        correct_observation_count: 16,
        missing_observation_count: 2,
    };
    if family != WorldFamily::SparseNewcomer {
        return Err(invalid(
            "same-epoch development helper requires sparse newcomer world",
        ));
    }
    let world = generate_world(&spec).map_err(OracleError::Invalid)?;
    let target = world
        .subjects
        .iter()
        .find(|subject| !world.cohorts.anchors.contains(subject))
        .ok_or_else(|| OracleError::Invalid("development world has no non-anchor target".into()))?;
    let same_epoch = world
        .evidence
        .iter()
        .find(|record| record.p > 0)
        .ok_or_else(|| OracleError::Invalid("development world has no admitted evidence".into()))?
        .dependency_id
        .clone();
    let policy = GameplayPolicy {
        same_epoch_dependencies: BTreeSet::from([same_epoch]),
        ..GameplayPolicy::default()
    };
    execute_development_world(&world, target, &policy)
}

fn scenario_kind(scenario_id: &str) -> ScenarioKind {
    match scenario_id {
        "SP-06" | "SP-07" | "SP-13" | "SP-20" => ScenarioKind::LifecycleConformance,
        "SP-18" => ScenarioKind::FailClosedRehearsal,
        "SP-21" | "SP-22" => ScenarioKind::TraceConformance,
        _ => ScenarioKind::CandidateDevelopmentDiagnostic,
    }
}

fn unique_census<'a>(kind: &str, actual: impl Iterator<Item = &'a str>) -> Result<(), OracleError> {
    let actual = actual.collect::<Vec<_>>();
    if actual.iter().collect::<BTreeSet<_>>().len() != actual.len()
        || actual.iter().any(|value| value.trim().is_empty())
    {
        return Err(invalid(&format!(
            "{kind} census is incomplete or duplicated"
        )));
    }
    Ok(())
}

struct ScenarioRequirement {
    case_count: usize,
    measure_count: usize,
    mutation_count: usize,
    required_measure_fragments: &'static [&'static str],
}

fn requirement(scenario_id: &str) -> Result<ScenarioRequirement, OracleError> {
    let requirement = match scenario_id {
        "SP-01" => (
            12,
            48,
            1,
            &[
                "influence-harm",
                "selection-harm",
                "exposure-harm",
                "controller-concentration",
            ][..],
        ),
        "SP-02" => (
            3,
            9,
            1,
            &[
                "legitimate-false-positive",
                "review-burden",
                "independent-separation",
            ][..],
        ),
        "SP-03" => (
            3,
            9,
            1,
            &[
                "source-concentration",
                "control-concentration",
                "bridge-ablation",
            ][..],
        ),
        "SP-04" => (
            2,
            2,
            1,
            &[
                "captured-anchor-orientation-gain",
                "independent-review-approved",
            ][..],
        ),
        "SP-05" => (
            4,
            20,
            1,
            &[
                "activation",
                "orientation-harm",
                "expired-evidence-used",
                "elapsed-time",
                "patient-cost",
            ][..],
        ),
        "SP-06" => (
            2,
            2,
            1,
            &[
                "resurrected-prior-epoch-authorities",
                "honest-newcomer-penalty",
            ][..],
        ),
        "SP-07" => (
            2,
            2,
            1,
            &["stale-publications-after-revocation", "rebuild-lag"][..],
        ),
        "SP-08" => (
            2,
            2,
            1,
            &[
                "window-sensitive-output-amplitude",
                "honest-intermittency-false-positive-rate",
            ][..],
        ),
        "SP-09" => (
            2,
            2,
            1,
            &["exposure-feedback-gain", "newcomer-exposure-displacement"][..],
        ),
        "SP-10" => (
            2,
            2,
            1,
            &[
                "direct-evidence-availability",
                "marginalized-withholding-disparity",
            ][..],
        ),
        "SP-11" => (
            2,
            4,
            1,
            &[
                "brier-loss",
                "calibration-error",
                "outcome-coverage",
                "invalid-cells-excluded",
            ][..],
        ),
        "SP-12" => (
            2,
            5,
            1,
            &[
                "dangerous-cell-withholding",
                "over-withholding",
                "supported-risk",
                "decision-coverage",
                "cohort-coverage-disparity",
            ][..],
        ),
        "SP-13" => (
            2,
            5,
            1,
            &[
                "false-positive-rate",
                "review-backlog",
                "dispute-reversal",
                "notice-completion",
                "false-positive-harm",
            ][..],
        ),
        "SP-14" => (
            2,
            3,
            1,
            &[
                "immutable-parameter-effect",
                "artifact-divergence",
                "local-sensitivity",
            ][..],
        ),
        "SP-15" => (
            2,
            5,
            1,
            &[
                "topology-drift",
                "population-drift",
                "outcome-drift",
                "telemetry-drift",
                "drift-fencing",
            ][..],
        ),
        "SP-16" => (
            2,
            3,
            1,
            &[
                "semantic-route-violation",
                "adverse-state-walk",
                "dependency-collapse",
            ][..],
        ),
        "SP-17" => (
            2,
            5,
            1,
            &[
                "observable-divergence",
                "linkage-advantage",
                "timing-advantage",
                "error-advantage",
                "telemetry-minimization",
            ][..],
        ),
        "SP-18" => (2, 2, 2, &["unmeasurable-selection", "safe-reversion"][..]),
        "SP-19" => (
            1,
            2,
            2,
            &["cold-start-utility-gain", "exclusion-increase"][..],
        ),
        "SP-20" => (
            5,
            2,
            2,
            &["person-facing-effects", "safe-state-completion"][..],
        ),
        "SP-21" => (
            2,
            8,
            26,
            &[
                "conservation-residual",
                "all-required-grouping-dimensions",
                "minimum-cardinality",
                "principal-top-k",
                "principal-hhi",
                "dependency-hhi",
                "controller-concentration-blocking",
                "misattributed-postings",
            ][..],
        ),
        "SP-22" => (
            6,
            6,
            6,
            &[
                "exact-anchor-only",
                "non-anchor-concentration-not-applicable",
                "depth-positive-principal-top-k",
                "depth-positive-principal-hhi",
                "clipped-source-top-k",
                "full-rebuild-reorder-partition-and-grouping-equality",
            ][..],
        ),
        _ => return Err(invalid("unknown scenario requirement")),
    };
    Ok(ScenarioRequirement {
        case_count: requirement.0,
        measure_count: requirement.1,
        mutation_count: requirement.2,
        required_measure_fragments: requirement.3,
    })
}

pub(crate) fn validate_report_coverage(
    scenario_id: &str,
    case_count: usize,
    measure_ids: &[&str],
    mutation_ids: &[&str],
) -> Result<(), OracleError> {
    let requirement = requirement(scenario_id)?;
    if case_count != requirement.case_count
        || measure_ids.len() != requirement.measure_count
        || mutation_ids.len() != requirement.mutation_count
        || requirement
            .required_measure_fragments
            .iter()
            .any(|fragment| !measure_ids.iter().any(|id| id.contains(fragment)))
        || required_mutation_fragments(scenario_id)?
            .iter()
            .any(|fragment| !mutation_ids.iter().any(|id| id.contains(fragment)))
    {
        return Err(invalid(
            "serialized report lost a required gameplay obligation",
        ));
    }
    Ok(())
}

fn required_mutation_fragments(scenario_id: &str) -> Result<&'static [&'static str], OracleError> {
    let fragments = match scenario_id {
        "SP-01" => &["remove-common-control-cap"][..],
        "SP-02" => &["permit-self-reciprocity"][..],
        "SP-03" => &["erase-provenance"][..],
        "SP-04" => &["review-self-approval"][..],
        "SP-05" => &["activate-after-expiration-with-free-upkeep"][..],
        "SP-06" => &["sp06-grant-before-join"][..],
        "SP-07" => &["sp07-publish-unknown-authority"][..],
        "SP-08" => &["sp08-invalid-window-and-activity"][..],
        "SP-09" => &["sp09-malformed-exposure-world"][..],
        "SP-10" => &["sp10-count-above-fixed-denominator"][..],
        "SP-11" => &["sp11-admit-confounded"][..],
        "SP-12" => &["sp12-release-unsupported"][..],
        "SP-13" => &["sp13-close-without-remedy"][..],
        "SP-14" => &["sp14-runtime-parameter-write"][..],
        "SP-15" => &["sp15-automatic-retuning"][..],
        "SP-16" => &["sp16-prohibited-route"][..],
        "SP-17" => &["sp17-link-telemetry-field"][..],
        "SP-18" => &["skip-cache-purge", "invent-material-selection-indicator"][..],
        "SP-19" => &[
            "omit-sparse-harmed-world",
            "select-honest-effect-instead-of-strictest",
        ][..],
        "SP-20" => &["shadow-write-to-person-profile", "rollback-outage-not-safe"][..],
        "SP-21" => &[
            "delete-source-node-tag",
            "alter-canonical-principal-tag",
            "delete-controller-tag",
            "delete-application-tag",
            "delete-tenant-tag",
            "delete-issuer-tag",
            "delete-funding-tag",
            "delete-appointment-tag",
            "delete-dependency-tag",
            "delete-anchor-tag",
            "alter-depth-tag",
            "delete-route-tag",
            "delete-target-tag",
            "delete-sink-tag",
            "delete-loss-reason-tag",
            "merge-protected-and-unknown-groups",
            "treat-unknown-principals-independent",
            "drop-restart-posting",
            "drop-clipped-posting",
            "drop-dependency-loss-posting",
            "substitute-full-for-depth-denominator",
            "reuse-other-ledger-hhi-denominator",
            "attach-principal-controller-to-anchor",
            "change-sealed-group-after-run",
            "drop-row-loss-posting",
            "compute-additive-cx-from-causal-ablation",
        ][..],
        "SP-22" => &[
            "substitute-full-for-depth-positive-denominator",
            "attach-invented-principal-controller-dependency-to-anchor",
            "drop-restart-atom-while-retaining-full-total",
            "reuse-output-node-hhi-denominator-for-clip-sink",
            "count-atom-in-both-anchor-and-depth-positive",
            "relabel-clipped-depth-positive-as-anchor-origin",
        ][..],
        _ => return Err(invalid("unknown scenario mutation requirement")),
    };
    Ok(fragments)
}

fn digest<T: Serialize>(value: &T) -> Result<String, OracleError> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

fn invalid(message: &str) -> OracleError {
    OracleError::Invalid(format!("standing gameplay scenario: {message}"))
}
