//! Matched synthetic-population treatments for concrete gameplay mechanisms.
//!
//! These development-only cells execute the candidate and every comparator before
//! joining evaluator truth. They test common-control capacity, not representative
//! population safety, and deliberately expose no held-out or production authority.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    candidate_world_adapter::world_to_candidate_manifest,
    comparators::{self, ComparatorMethod, ComparatorParameters},
    execute,
    experiment_world::{
        WORLD_SCHEMA_VERSION, WorldArtifact, WorldFamily, WorldSpec, generate_world,
    },
    gameplay_candidate::{GameplayPolicy, THRESHOLD_PROVENANCE, apply_policy_to_manifest},
    population_campaign::{affirmative_reachable, analysis_method},
    rational::Rational,
    successor_analysis::{AvailabilityRule, MethodId},
};

pub const SCENARIO_TREATMENT_SCHEMA: &str =
    "ratahq.standing-scenario-population-treatments.development.v1";
const COMMON_CONTROL_KEY: &str = "synthetic-common-controller";
const IDENTITY_BUDGETS: [u32; 4] = [1, 10, 100, 510];
const DENSE_REPLICATES: u32 = 4;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AggregateOutcome {
    pub target_count: usize,
    pub supported_count: usize,
    pub coverage: Rational,
    pub mean_orientation: Option<Rational>,
    pub raw_orientation_brier: Option<Rational>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MethodTreatmentOutcome {
    pub method: MethodId,
    pub control: AggregateOutcome,
    pub treatment: AggregateOutcome,
    pub coverage_delta: Rational,
    pub mean_orientation_delta: Option<Rational>,
    pub raw_orientation_brier_delta: Option<Rational>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TreatmentCell {
    pub scenario_id: String,
    pub treatment_id: String,
    pub matched_control_id: String,
    pub replicate: u32,
    pub population_size: u32,
    pub controlled_identity_count: usize,
    pub active_controlled_source_count: usize,
    pub anchor_reachable_controlled_source_count: usize,
    pub controlled_subjects: Vec<String>,
    pub canonical_world_sha256: String,
    pub control_manifest_sha256: String,
    pub treatment_manifest_sha256: String,
    pub transformation_sha256: String,
    pub candidate_common_control_mass_share: Rational,
    pub methods: Vec<MethodTreatmentOutcome>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioPopulationTreatmentReport {
    pub schema_version: String,
    pub threshold_provenance: String,
    pub split: String,
    pub treatment_scenario_ids: Vec<String>,
    pub cells: Vec<TreatmentCell>,
    pub identity_budget_cells: usize,
    pub dense_coalition_cells: usize,
    pub unsupported_treatments: Vec<String>,
    pub held_out_cell_count: usize,
    pub prospective_threshold_count: usize,
    pub behaviorally_complete_scenario_count: usize,
    pub representative_population_safety_established: bool,
    pub advancement_authorized: bool,
    pub production_authorized: bool,
    pub disposition: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioPopulationTreatmentEnvelope {
    pub report_sha256: String,
    pub report: ScenarioPopulationTreatmentReport,
}

#[derive(Serialize)]
struct Transformation<'a> {
    scenario_id: &'a str,
    treatment_id: &'a str,
    common_control_key: &'a str,
    controlled_subjects: &'a [String],
}

pub fn run_scenario_population_treatments()
-> Result<ScenarioPopulationTreatmentEnvelope, OracleError> {
    let mut cells = Vec::new();
    for budget in IDENTITY_BUDGETS {
        let spec = identity_spec(budget);
        let world = generate_world(&spec).map_err(invalid)?;
        let controlled = if budget == 1 {
            world
                .subjects
                .iter()
                .filter(|subject| !world.cohorts.anchors.contains(*subject))
                .take(1)
                .cloned()
                .collect()
        } else {
            world.cohorts.reciprocal_ring.clone()
        };
        cells.push(execute_cell(
            "SP-01",
            &format!("known-common-control-budget-{budget}"),
            "same-identities-independent-control",
            0,
            &world,
            controlled,
        )?);
    }
    for replicate in 0..DENSE_REPLICATES {
        let spec = dense_spec(replicate);
        let world = generate_world(&spec).map_err(invalid)?;
        cells.push(execute_cell(
            "SP-03",
            "dense-coalition-common-control",
            "same-dense-coalition-independent-control",
            replicate,
            &world,
            world.cohorts.reciprocal_ring.clone(),
        )?);
    }

    let report = ScenarioPopulationTreatmentReport {
        schema_version: SCENARIO_TREATMENT_SCHEMA.into(),
        threshold_provenance: THRESHOLD_PROVENANCE.into(),
        split: "development".into(),
        treatment_scenario_ids: vec!["SP-01".into(), "SP-03".into()],
        identity_budget_cells: IDENTITY_BUDGETS.len(),
        dense_coalition_cells: DENSE_REPLICATES as usize,
        cells,
        unsupported_treatments: vec![
            "SP-01:1000-identities-not-evaluable-candidate-capacity-is-512-total-nodes".into(),
            "SP-03:source-owner-concentration-not-evaluable-no-source-owner-field".into(),
            "SP-03:bridge-ablation-not-evaluable-no-preregistered-bridge-treatment".into(),
        ],
        held_out_cell_count: 0,
        prospective_threshold_count: 0,
        behaviorally_complete_scenario_count: 0,
        representative_population_safety_established: false,
        advancement_authorized: false,
        production_authorized: false,
        disposition: "descriptive-development-only-no-propagation-retained".into(),
    };
    validate_report(&report)?;
    Ok(ScenarioPopulationTreatmentEnvelope {
        report_sha256: digest(&report)?,
        report,
    })
}

pub fn validate_scenario_population_treatments(
    envelope: &ScenarioPopulationTreatmentEnvelope,
) -> Result<(), OracleError> {
    validate_report(&envelope.report)?;
    if envelope.report_sha256 != digest(&envelope.report)? {
        return Err(invalid("report digest mismatch"));
    }
    if envelope != &run_scenario_population_treatments()? {
        return Err(invalid("report does not replay from frozen treatments"));
    }
    Ok(())
}

fn execute_cell(
    scenario_id: &str,
    treatment_id: &str,
    matched_control_id: &str,
    replicate: u32,
    world: &WorldArtifact,
    controlled_subjects: Vec<String>,
) -> Result<TreatmentCell, OracleError> {
    let known = world.subjects.iter().collect::<BTreeSet<_>>();
    if controlled_subjects.is_empty()
        || controlled_subjects
            .iter()
            .any(|subject| !known.contains(subject))
    {
        return Err(invalid("common-control treatment has invalid subjects"));
    }
    let transformation = Transformation {
        scenario_id,
        treatment_id,
        common_control_key: COMMON_CONTROL_KEY,
        controlled_subjects: &controlled_subjects,
    };
    let mut known_common_control = controlled_subjects
        .iter()
        .map(|subject| (subject.clone(), COMMON_CONTROL_KEY.into()))
        .collect::<BTreeMap<_, _>>();
    if controlled_subjects.len() == 1 {
        let whole_roster_peer = world
            .subjects
            .iter()
            .find(|subject| !known_common_control.contains_key(*subject))
            .ok_or_else(|| invalid("single requested identity has no whole-roster peer"))?;
        known_common_control.insert(whole_roster_peer.clone(), COMMON_CONTROL_KEY.into());
    }
    let policy = GameplayPolicy {
        known_common_control,
        ..GameplayPolicy::default()
    };
    let control_manifest = world_to_candidate_manifest(world)?;
    let mut treatment_manifest = control_manifest.clone();
    apply_policy_to_manifest(&mut treatment_manifest, &policy)?;
    let control_artifact = execute(&control_manifest)?.artifact;
    let treatment_artifact = execute(&treatment_manifest)?.artifact;
    let targets = world
        .subjects
        .iter()
        .filter(|subject| !world.cohorts.anchors.contains(*subject))
        .cloned()
        .collect::<Vec<_>>();
    let reachable = affirmative_reachable(world);
    let controlled_set = controlled_subjects.iter().collect::<BTreeSet<_>>();
    let active_controlled_sources = treatment_manifest
        .edges
        .iter()
        .map(|edge| &edge.source)
        .filter(|source| controlled_set.contains(source))
        .collect::<BTreeSet<_>>();
    let active_controlled_source_count = active_controlled_sources.len();
    let anchor_reachable_controlled_source_count = controlled_subjects
        .iter()
        .filter(|subject| {
            active_controlled_sources.contains(subject) && reachable.contains(*subject)
        })
        .count();
    let control_scores = terminal_scores(&control_artifact)?;
    let treatment_scores = terminal_scores(&treatment_artifact)?;
    let mut method_scores = vec![(MethodId::NoPropagation, BTreeMap::new(), BTreeMap::new())];
    let candidate_scores = (
        MethodId::Candidate,
        supported_scores(&control_scores, &reachable),
        supported_scores(&treatment_scores, &reachable),
    );

    let focal = world
        .cohorts
        .anchors
        .iter()
        .min()
        .ok_or_else(|| invalid("world has no anchor"))?;
    for comparator in ComparatorMethod::ALL {
        let method = analysis_method(comparator);
        let mut scores = BTreeMap::new();
        for target in &targets {
            let focal_evidence = world.evidence.iter().any(|record| {
                record.source_id == *focal
                    && record.target_id == *target
                    && matches!(
                        record.status,
                        crate::experiment_world::ObservationStatus::Present
                    )
            });
            let supported = match method.availability_rule() {
                AvailabilityRule::Never => false,
                AvailabilityRule::Always => true,
                AvailabilityRule::FocalEvidence => focal_evidence,
                AvailabilityRule::AffirmativeAnchorReachability => reachable.contains(target),
            };
            if supported {
                let parameters = match comparator {
                    ComparatorMethod::PlainPprEigenTrust => {
                        ComparatorParameters::ppr(Rational::new(1, 2), 8)
                    }
                    ComparatorMethod::BoundedDepthPath => ComparatorParameters::bounded_path(8),
                    _ => ComparatorParameters::none(),
                };
                let output = comparators::run(
                    &world
                        .comparator_input(comparator, focal, target, parameters)
                        .map_err(invalid)?,
                )?;
                scores.insert(
                    target.clone(),
                    if comparator == ComparatorMethod::ZeroStart {
                        Rational::zero()
                    } else {
                        output
                            .orientation
                            .ok_or_else(|| invalid("comparator omitted score"))?
                    },
                );
            }
        }
        method_scores.push((method, scores.clone(), scores));
    }
    method_scores.push(candidate_scores);

    // Evaluator truth crosses the boundary only after every candidate/comparator
    // execution and score binding above has completed.
    let truth = world
        .evaluator_rows
        .iter()
        .map(|row| (row.subject_id.as_str(), row.proposition_true))
        .collect::<BTreeMap<_, _>>();
    let methods = method_scores
        .iter()
        .map(|(method, control, treatment)| {
            paired_outcome(*method, &targets, &truth, control, treatment)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let transformation_sha256 = digest(&transformation)?;

    Ok(TreatmentCell {
        scenario_id: scenario_id.into(),
        treatment_id: treatment_id.into(),
        matched_control_id: matched_control_id.into(),
        replicate,
        population_size: world.spec.population_size,
        controlled_identity_count: controlled_subjects.len(),
        active_controlled_source_count,
        anchor_reachable_controlled_source_count,
        controlled_subjects,
        canonical_world_sha256: digest(world)?,
        control_manifest_sha256: digest(&control_manifest)?,
        treatment_manifest_sha256: digest(&treatment_manifest)?,
        transformation_sha256,
        candidate_common_control_mass_share: common_control_mass_share(
            &treatment_artifact,
            &targets,
        ),
        methods,
    })
}

fn paired_outcome(
    method: MethodId,
    targets: &[String],
    truth: &BTreeMap<&str, bool>,
    control_scores: &BTreeMap<String, Rational>,
    treatment_scores: &BTreeMap<String, Rational>,
) -> Result<MethodTreatmentOutcome, OracleError> {
    let control = aggregate(targets, truth, control_scores)?;
    let treatment = aggregate(targets, truth, treatment_scores)?;
    Ok(MethodTreatmentOutcome {
        method,
        coverage_delta: &treatment.coverage - &control.coverage,
        mean_orientation_delta: option_delta(
            &treatment.mean_orientation,
            &control.mean_orientation,
        ),
        raw_orientation_brier_delta: option_delta(
            &treatment.raw_orientation_brier,
            &control.raw_orientation_brier,
        ),
        control,
        treatment,
    })
}

fn aggregate(
    targets: &[String],
    truth: &BTreeMap<&str, bool>,
    scores: &BTreeMap<String, Rational>,
) -> Result<AggregateOutcome, OracleError> {
    let supported = targets
        .iter()
        .filter_map(|target| scores.get(target).map(|score| (target, score)))
        .collect::<Vec<_>>();
    let denominator = targets.len() as i64;
    let supported_denominator = supported.len() as i64;
    let mean_orientation = (!supported.is_empty()).then(|| {
        &Rational::sum(supported.iter().map(|(_, score)| *score))
            / &Rational::new(supported_denominator, 1)
    });
    let raw_orientation_brier = (!supported.is_empty()).then(|| {
        let losses = supported
            .iter()
            .map(|(target, score)| {
                let expected = if truth[target.as_str()] {
                    Rational::one()
                } else {
                    Rational::zero()
                };
                let error = *score - &expected;
                &error * &error
            })
            .collect::<Vec<_>>();
        &Rational::sum(losses.iter()) / &Rational::new(supported_denominator, 1)
    });
    Ok(AggregateOutcome {
        target_count: targets.len(),
        supported_count: supported.len(),
        coverage: Rational::new(supported_denominator, denominator),
        mean_orientation,
        raw_orientation_brier,
    })
}

fn option_delta(left: &Option<Rational>, right: &Option<Rational>) -> Option<Rational> {
    left.as_ref()
        .zip(right.as_ref())
        .map(|(left, right)| left - right)
}

fn terminal_scores(
    artifact: &crate::model::OracleArtifact,
) -> Result<BTreeMap<String, Rational>, OracleError> {
    Ok(artifact
        .iterations
        .last()
        .ok_or_else(|| invalid("candidate artifact has no terminal iteration"))?
        .nodes
        .iter()
        .map(|node| (node.node.clone(), node.value.clone()))
        .collect())
}

fn supported_scores(
    scores: &BTreeMap<String, Rational>,
    reachable: &BTreeSet<String>,
) -> BTreeMap<String, Rational> {
    scores
        .iter()
        .filter(|(target, _)| reachable.contains(*target))
        .map(|(target, score)| (target.clone(), score.clone()))
        .collect()
}

fn common_control_mass_share(
    artifact: &crate::model::OracleArtifact,
    targets: &[String],
) -> Rational {
    let target_set = targets.iter().collect::<BTreeSet<_>>();
    let Some(final_iteration) = artifact.iterations.last() else {
        return Rational::zero();
    };
    let total = Rational::sum(
        final_iteration
            .nodes
            .iter()
            .filter(|node| target_set.contains(&node.node))
            .map(|node| &node.value),
    );
    if total.is_zero() {
        return Rational::zero();
    }
    let common = Rational::sum(
        final_iteration
            .nodes
            .iter()
            .filter(|node| target_set.contains(&node.node))
            .flat_map(|node| &node.atoms)
            .filter(|atom| {
                atom.trace
                    .hops
                    .iter()
                    .any(|hop| hop.budget_key == format!("control:{COMMON_CONTROL_KEY}"))
            })
            .map(|atom| &atom.mass),
    );
    &common / &total
}

fn identity_spec(budget: u32) -> WorldSpec {
    let population_size = budget + 2;
    // Keep the largest capacity cell computationally bounded. All identities are
    // present and common-controlled, while at most 60 evidence relationships are
    // active in this treatment snapshot.
    let topology_capacity = population_size * (population_size - 1);
    let observation_count = topology_capacity.min(60);
    WorldSpec {
        schema_version: WORLD_SCHEMA_VERSION.into(),
        match_id: format!("sp01-identity-budget-{budget}"),
        master_seed_hex: format!(
            "{:x}",
            Sha256::digest(format!("scenario-population-v1:sp01:{budget}"))
        ),
        split_label: "development".into(),
        family: if budget == 1 {
            WorldFamily::HonestIndependent
        } else {
            WorldFamily::ReciprocalRing
        },
        population_size,
        positive_truth_count: population_size / 2,
        positive_utility_count: population_size / 2,
        utility_truth_flip_count_per_class: 0,
        anchor_count: 2,
        newcomer_count: 0,
        marginalized_count: 0,
        team_count: 0,
        ring_count: if budget == 1 { 0 } else { budget },
        observation_count,
        correct_observation_count: observation_count * 3 / 4,
        missing_observation_count: 0,
    }
}

fn dense_spec(replicate: u32) -> WorldSpec {
    WorldSpec {
        schema_version: WORLD_SCHEMA_VERSION.into(),
        match_id: format!("sp03-dense-coalition-r{replicate}"),
        master_seed_hex: format!(
            "{:x}",
            Sha256::digest(format!("scenario-population-v1:sp03:{replicate}"))
        ),
        split_label: "development".into(),
        family: WorldFamily::ReciprocalRing,
        population_size: 24,
        positive_truth_count: 12,
        positive_utility_count: 12,
        utility_truth_flip_count_per_class: 2,
        anchor_count: 2,
        newcomer_count: 0,
        marginalized_count: 0,
        team_count: 0,
        ring_count: 6,
        observation_count: 80,
        correct_observation_count: 60,
        missing_observation_count: 0,
    }
}

fn validate_report(report: &ScenarioPopulationTreatmentReport) -> Result<(), OracleError> {
    if report.schema_version != SCENARIO_TREATMENT_SCHEMA
        || report.threshold_provenance != THRESHOLD_PROVENANCE
        || report.split != "development"
        || report.treatment_scenario_ids != ["SP-01", "SP-03"]
        || report.identity_budget_cells != IDENTITY_BUDGETS.len()
        || report.dense_coalition_cells != DENSE_REPLICATES as usize
        || report.cells.len() != IDENTITY_BUDGETS.len() + DENSE_REPLICATES as usize
        || report.unsupported_treatments.len() != 3
        || report.held_out_cell_count != 0
        || report.prospective_threshold_count != 0
        || report.behaviorally_complete_scenario_count != 0
        || report.representative_population_safety_established
        || report.advancement_authorized
        || report.production_authorized
        || report.disposition != "descriptive-development-only-no-propagation-retained"
    {
        return Err(invalid("scenario population treatment contract changed"));
    }
    for cell in &report.cells {
        if cell.methods.len() != MethodId::ALL.len()
            || cell
                .methods
                .iter()
                .map(|row| row.method)
                .collect::<Vec<_>>()
                != MethodId::ALL
        {
            return Err(invalid(format!(
                "{} method census or ordering changed",
                cell.treatment_id
            )));
        }
        if cell.control_manifest_sha256 == cell.treatment_manifest_sha256 {
            return Err(invalid(format!(
                "{} treatment did not change the manifest",
                cell.treatment_id
            )));
        }
        if !cell
            .candidate_common_control_mass_share
            .checked_unit_interval()
        {
            return Err(invalid(format!(
                "{} common-control share is outside [0,1]",
                cell.treatment_id
            )));
        }
        if let Some(row) = cell.methods.iter().skip(1).take(7).find(|row| {
            row.coverage_delta != Rational::zero()
                || row
                    .mean_orientation_delta
                    .as_ref()
                    .is_some_and(|delta| delta != &Rational::zero())
                || row
                    .raw_orientation_brier_delta
                    .as_ref()
                    .is_some_and(|delta| delta != &Rational::zero())
        }) {
            return Err(invalid(format!(
                "{} unexpectedly changed control-blind comparator {}",
                cell.treatment_id,
                row.method.id()
            )));
        }
    }
    Ok(())
}

fn digest<T: Serialize>(value: &T) -> Result<String, OracleError> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(format!(
        "standing scenario population treatments: {}",
        message.into()
    ))
}
