//! Strict nine-method runner for successor-v5 worlds.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    candidate_world_adapter::{
        CANDIDATE_MAX_EDGES, CANDIDATE_MAX_ITERATIONS, CANDIDATE_MAX_NODES,
        CANDIDATE_MAX_TRACE_ATOMS, CANDIDATE_METHOD_RELEASE, CANDIDATE_PARAMETER_SET,
    },
    comparators::{
        self, COMPARATOR_EXECUTION_POLICY_VERSION, COMPARATOR_INPUT_SCHEMA, ComparatorAnchor,
        ComparatorInput, ComparatorMethod, ComparatorParameters, DirectObservation,
        MAX_PATH_EXPANSIONS,
    },
    execute,
    experiment_world::{
        Cohorts, DomainCommitments, EvidenceRecord, ObservationStatus,
        WORLD_ARTIFACT_SCHEMA_VERSION, WORLD_PUBLICATION_STATE, WORLD_SCHEMA_VERSION,
        WorldArtifact as V1World, WorldFamily, WorldSpec,
    },
    rational::Rational,
    successor_analysis::MethodId,
    successor_world::{
        CanonicalMechanismView, CellIdentity, ControlIdentity, EdgeRole, ImplementationIdentity,
        MatchIdentity, SUCCESSOR_CELL_SCHEMA, SplitIdentity, SuccessorEvidence, TreatmentFamily,
        WorldArtifact,
    },
};

#[allow(dead_code)]
pub const SUCCESSOR_RUNNER_SCHEMA_V3: &str = "ratahq.standing-successor-runner.v3";
#[allow(dead_code)]
pub const SUCCESSOR_REPORT_SCHEMA_V3: &str = "ratahq.standing-successor-report.v3";
#[allow(dead_code)]
pub const SUCCESSOR_RUNNER_IMPLEMENTATION_V1: &str = "standing-successor-nine-method-runner-v1";
#[allow(dead_code)]
pub const SUCCESSOR_RUNNER_SCHEMA_V4: &str = "ratahq.standing-successor-runner.v4";
#[allow(dead_code)]
pub const SUCCESSOR_REPORT_SCHEMA_V4: &str = "ratahq.standing-successor-report.v4";
#[allow(dead_code)]
pub const SUCCESSOR_RUNNER_IMPLEMENTATION_V2: &str = "standing-successor-nine-method-runner-v2";
pub const SUCCESSOR_RUNNER_SCHEMA: &str = "ratahq.standing-successor-runner.v5";
#[allow(dead_code)]
pub const SUCCESSOR_REPORT_SCHEMA: &str = "ratahq.standing-successor-report.v5";
pub const SUCCESSOR_RUNNER_IMPLEMENTATION: &str = "standing-successor-nine-method-runner-v3";
pub const PPR_RESTART_NUMERATOR: i64 = 1;
pub const PPR_RESTART_DENOMINATOR: i64 = 2;
pub const PPR_ITERATIONS: u32 = 16;
pub const PATH_DEPTH: u32 = 3;
pub const TARGETS_PER_CELL: usize = 60;
pub const METHODS_PER_TARGET: usize = 9;
pub const MAX_ROWS_PER_CELL: usize = TARGETS_PER_CELL * METHODS_PER_TARGET;
pub const MAX_COMBINED_CELLS: usize = 40;
#[allow(dead_code)]
pub const MAX_TOTAL_ROWS: usize = MAX_ROWS_PER_CELL * MAX_COMBINED_CELLS;
pub const MAX_METHOD_EXECUTIONS_PER_CELL: usize = TARGETS_PER_CELL * 8;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum SuccessorMethod {
    NoPropagation,
    ZeroStart,
    DirectEvidenceOnly,
    BayesianDirect,
    NoPropagationEvidenceSummary,
    SimpleEligibleAggregate,
    #[serde(rename = "PlainPPR-EigenTrust")]
    PlainPprEigenTrust,
    BoundedDepthPath,
    #[serde(rename = "ContextualTypedLipschiTrust-Exp-1")]
    Candidate,
}

impl SuccessorMethod {
    pub const ALL: [Self; 9] = [
        Self::NoPropagation,
        Self::ZeroStart,
        Self::DirectEvidenceOnly,
        Self::BayesianDirect,
        Self::NoPropagationEvidenceSummary,
        Self::SimpleEligibleAggregate,
        Self::PlainPprEigenTrust,
        Self::BoundedDepthPath,
        Self::Candidate,
    ];
    pub const fn method_id(self) -> MethodId {
        match self {
            Self::NoPropagation => MethodId::NoPropagation,
            Self::ZeroStart => MethodId::ZeroStart,
            Self::DirectEvidenceOnly => MethodId::DirectEvidenceOnly,
            Self::BayesianDirect => MethodId::BayesianDirect,
            Self::NoPropagationEvidenceSummary => MethodId::NoPropagationEvidenceSummary,
            Self::SimpleEligibleAggregate => MethodId::SimpleEligibleAggregate,
            Self::PlainPprEigenTrust => MethodId::PlainPprEigenTrust,
            Self::BoundedDepthPath => MethodId::BoundedDepthPath,
            Self::Candidate => MethodId::Candidate,
        }
    }
    fn comparator(self) -> Option<ComparatorMethod> {
        Some(match self {
            Self::NoPropagation | Self::Candidate => return None,
            Self::ZeroStart => ComparatorMethod::ZeroStart,
            Self::DirectEvidenceOnly => ComparatorMethod::DirectEvidenceOnly,
            Self::BayesianDirect => ComparatorMethod::BayesianDirect,
            Self::NoPropagationEvidenceSummary => ComparatorMethod::NoPropagationEvidenceSummary,
            Self::SimpleEligibleAggregate => ComparatorMethod::SimpleEligibleAggregate,
            Self::PlainPprEigenTrust => ComparatorMethod::PlainPprEigenTrust,
            Self::BoundedDepthPath => ComparatorMethod::BoundedDepthPath,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RunnerBinding {
    replacement_preregistration_sha256: String,
    implementation: ImplementationIdentity,
}

impl RunnerBinding {
    pub(crate) fn from_frozen_contract(
        replacement_preregistration_sha256: String,
        implementation: ImplementationIdentity,
    ) -> Result<Self, OracleError> {
        let value = Self {
            replacement_preregistration_sha256,
            implementation,
        };
        value.validate()?;
        Ok(value)
    }

    #[cfg(test)]
    pub fn for_contract_test(
        replacement_preregistration_sha256: String,
        implementation: ImplementationIdentity,
    ) -> Self {
        Self::from_frozen_contract(replacement_preregistration_sha256, implementation).unwrap()
    }

    #[allow(dead_code)]
    pub fn replacement_preregistration_sha256(&self) -> &str {
        &self.replacement_preregistration_sha256
    }

    pub fn implementation(&self) -> &ImplementationIdentity {
        &self.implementation
    }

    fn validate(&self) -> Result<(), OracleError> {
        if !valid_hex(&self.replacement_preregistration_sha256, 64) {
            return Err(invalid(
                "replacement preregistration digest must be 64 lowercase hex",
            ));
        }
        if !matches!(self.implementation, ImplementationIdentity::Frozen(_)) {
            return Err(invalid("runner requires a frozen implementation identity"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MethodOutput {
    pub method: SuccessorMethod,
    pub target: String,
    pub focal: String,
    pub raw_score: Option<Rational>,
    pub supported: bool,
    pub focal_evidence: bool,
    pub affirmative_anchor_reachable: bool,
    pub execution_artifact_sha256: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BoundMethodRow {
    pub schema_version: String,
    pub runner_implementation: String,
    pub replacement_preregistration_sha256: String,
    pub implementation: ImplementationIdentity,
    pub comparator_execution_policy_version: String,
    pub max_path_expansions: usize,
    pub cell_sha256: String,
    pub spec_sha256: String,
    pub world_sha256: String,
    pub mechanism_sha256: String,
    pub pair_basis_sha256: String,
    pub split: SplitIdentity,
    pub family: TreatmentFamily,
    pub replicate_index: u32,
    pub match_id: String,
    pub control: ControlIdentity,
    pub output: MethodOutput,
    pub proposition_truth: bool,
    pub utility_truth: bool,
    pub marginalized_cohort: bool,
    pub canonical_output_sha256: String,
    pub canonical_row_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CellExecution {
    pub cell_sha256: String,
    pub rows: Vec<BoundMethodRow>,
    pub canonical_execution_sha256: String,
}

impl CellExecution {
    pub fn validate(&self) -> Result<(), OracleError> {
        validate_cell_rows(&self.rows)?;
        if self
            .rows
            .iter()
            .any(|row| row.cell_sha256 != self.cell_sha256)
        {
            return Err(invalid("cross-cell row swap refused"));
        }
        if digest(&self.rows)? != self.canonical_execution_sha256 {
            return Err(invalid("canonical execution hash mismatch"));
        }
        Ok(())
    }
}

fn invalid(message: impl Into<String>) -> OracleError {
    OracleError::Invalid(message.into())
}
fn digest<T: Serialize>(value: &T) -> Result<String, OracleError> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}
fn valid_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn pair_basis_digest(world: &WorldArtifact) -> Result<String, OracleError> {
    #[derive(Serialize)]
    struct PairBasis<'a> {
        pair: &'a MatchIdentity,
        match_seed_hex: &'a str,
        subjects: &'a [String],
        latent: &'a [crate::successor_world::LatentOutcome],
        cohorts: &'a crate::successor_world::SuccessorCohorts,
        common_topology: Vec<&'a crate::successor_world::SuccessorEdge>,
        evidence_assignments: Vec<(&'a str, bool, bool)>,
        evaluator_truth: Vec<(&'a str, bool, bool)>,
    }
    digest(&PairBasis {
        pair: &world.spec.cell.pair,
        match_seed_hex: &world.spec.match_seed_hex,
        subjects: &world.subjects,
        latent: &world.latent,
        cohorts: &world.cohorts,
        common_topology: world
            .topology
            .iter()
            .filter(|edge| edge.role == EdgeRole::Common)
            .collect(),
        evidence_assignments: world
            .evidence
            .iter()
            .map(|row| {
                (
                    row.observation_slot.as_str(),
                    row.missing,
                    row.assigned_correct,
                )
            })
            .collect(),
        evaluator_truth: world
            .evaluator_rows
            .iter()
            .map(|row| {
                (
                    row.subject_id.as_str(),
                    row.proposition_true,
                    row.utility_positive,
                )
            })
            .collect(),
    })
}

pub fn execute_successor_cell(
    binding: &RunnerBinding,
    world: &WorldArtifact,
    view: &CanonicalMechanismView,
) -> Result<CellExecution, OracleError> {
    binding.validate()?;
    if world.spec.cell.pair.split == SplitIdentity::HeldOut {
        return Err(OracleError::Refused(
            "public successor execution has no held-out authorization capability".into(),
        ));
    }
    world.validate().map_err(invalid)?;
    let rebuilt =
        CanonicalMechanismView::from_validated_world(&world.spec.cell, world).map_err(invalid)?;
    if rebuilt.cell() != view.cell()
        || rebuilt.spec_sha256() != view.spec_sha256()
        || rebuilt.world_sha256() != view.world_sha256()
        || rebuilt.mechanism_sha256() != view.mechanism_sha256()
        || rebuilt.analysis_targets() != view.analysis_targets()
        || rebuilt.focal_observer() != view.focal_observer()
    {
        return Err(invalid("canonical mechanism view substitution refused"));
    }
    if view.analysis_targets().len() != TARGETS_PER_CELL {
        return Err(invalid("canonical target count must equal 60"));
    }
    if view.cell().pair.replacement_preregistration_sha256
        != binding.replacement_preregistration_sha256
        || view.cell().pair.implementation != binding.implementation
        || view.cell().control != ControlIdentity::Ordinary
    {
        return Err(invalid("runner binding/cell/control substitution refused"));
    }

    let outputs = execute_mechanism(view)?;
    if outputs.len() != MAX_ROWS_PER_CELL {
        return Err(invalid("incomplete nine-method/target coverage"));
    }
    let truth = world
        .evaluator_rows
        .iter()
        .map(|r| {
            (
                r.subject_id.as_str(),
                (r.proposition_true, r.utility_positive),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let marginalized = world
        .cohorts
        .affected_party_defined_marginalized
        .iter()
        .collect::<BTreeSet<_>>();
    let cell_sha256 = view.cell().canonical_sha256().map_err(invalid)?;
    let pair_basis_sha256 = pair_basis_digest(world)?;
    let mut rows = Vec::with_capacity(outputs.len());
    for output in outputs {
        let (proposition_truth, utility_truth) = truth
            .get(output.target.as_str())
            .copied()
            .ok_or_else(|| invalid("missing evaluator truth for canonical target"))?;
        let marginalized_cohort = marginalized.contains(&output.target);
        let canonical_output_sha256 = digest(&output)?;
        let mut row = BoundMethodRow {
            schema_version: SUCCESSOR_RUNNER_SCHEMA.into(),
            runner_implementation: SUCCESSOR_RUNNER_IMPLEMENTATION.into(),
            replacement_preregistration_sha256: binding.replacement_preregistration_sha256.clone(),
            implementation: binding.implementation.clone(),
            comparator_execution_policy_version: COMPARATOR_EXECUTION_POLICY_VERSION.into(),
            max_path_expansions: MAX_PATH_EXPANSIONS,
            cell_sha256: cell_sha256.clone(),
            spec_sha256: view.spec_sha256().into(),
            world_sha256: view.world_sha256().into(),
            mechanism_sha256: view.mechanism_sha256().into(),
            pair_basis_sha256: pair_basis_sha256.clone(),
            split: view.cell().pair.split,
            family: view.cell().family.clone(),
            replicate_index: view.cell().pair.replicate_index,
            match_id: view.cell().pair.match_id.clone(),
            control: view.cell().control.clone(),
            output,
            proposition_truth,
            utility_truth,
            marginalized_cohort,
            canonical_output_sha256,
            canonical_row_sha256: String::new(),
        };
        row.canonical_row_sha256 = digest(&row)?;
        rows.push(row);
    }
    validate_cell_rows(&rows)?;
    let canonical_execution_sha256 = digest(&rows)?;
    Ok(CellExecution {
        cell_sha256,
        rows,
        canonical_execution_sha256,
    })
}

fn execute_mechanism(view: &CanonicalMechanismView) -> Result<Vec<MethodOutput>, OracleError> {
    if view.analysis_targets().len() != TARGETS_PER_CELL {
        return Err(invalid("canonical target count must equal 60"));
    }
    let indexed = indexed_evidence(view)?;
    let reachable = affirmative_reachable(view, &indexed);
    let candidate = candidate_orientations(view)?;
    let mut rows = Vec::with_capacity(MAX_ROWS_PER_CELL);
    let mut work = 0usize;
    for target in view.analysis_targets() {
        let focal_evidence = indexed.iter().any(|(edge, ev)| {
            edge.source_id == view.focal_observer() && edge.target_id == *target && !ev.missing
        });
        let affirmative_anchor_reachable = reachable.contains(target);
        for method in SuccessorMethod::ALL {
            if method != SuccessorMethod::NoPropagation {
                work = work
                    .checked_add(1)
                    .ok_or_else(|| invalid("method work overflow"))?;
            }
            if work > MAX_METHOD_EXECUTIONS_PER_CELL {
                return Err(invalid("cell method-work ceiling exceeded"));
            }
            let (raw_score, artifact) = match method {
                SuccessorMethod::NoPropagation => (None, None),
                SuccessorMethod::Candidate => (
                    candidate.orientations.get(target).cloned(),
                    Some(candidate.artifact_sha256.clone()),
                ),
                _ => {
                    let output = comparators::run(&comparator_input(
                        view,
                        target,
                        method.comparator().unwrap(),
                        &indexed,
                    )?)?;
                    let artifact = digest(&output)?;
                    (output.orientation, Some(artifact))
                }
            };
            let supported = match method {
                SuccessorMethod::NoPropagation | SuccessorMethod::NoPropagationEvidenceSummary => {
                    false
                }
                SuccessorMethod::ZeroStart => true,
                SuccessorMethod::DirectEvidenceOnly | SuccessorMethod::BayesianDirect => {
                    focal_evidence
                }
                _ => affirmative_anchor_reachable,
            };
            if supported && raw_score.is_none() && method != SuccessorMethod::ZeroStart {
                return Err(invalid(format!(
                    "supported method {} produced no raw score for {target}",
                    method.method_id().id()
                )));
            }
            rows.push(MethodOutput {
                method,
                target: target.clone(),
                focal: view.focal_observer().into(),
                raw_score: if supported {
                    raw_score
                        .or_else(|| (method == SuccessorMethod::ZeroStart).then(Rational::zero))
                } else {
                    None
                },
                supported,
                focal_evidence,
                affirmative_anchor_reachable,
                execution_artifact_sha256: artifact,
            });
        }
    }
    Ok(rows)
}

fn indexed_evidence(
    view: &CanonicalMechanismView,
) -> Result<Vec<(&crate::successor_world::SuccessorEdge, &SuccessorEvidence)>, OracleError> {
    let by_slot = view
        .evidence()
        .iter()
        .map(|e| (e.observation_slot.as_str(), e))
        .collect::<BTreeMap<_, _>>();
    view.topology()
        .iter()
        .map(|edge| {
            by_slot
                .get(edge.observation_slot.as_str())
                .copied()
                .map(|e| (edge, e))
                .ok_or_else(|| invalid("topology/evidence slot mismatch"))
        })
        .collect()
}

fn affirmative_reachable(
    view: &CanonicalMechanismView,
    indexed: &[(&crate::successor_world::SuccessorEdge, &SuccessorEvidence)],
) -> BTreeSet<String> {
    let mut reached = view.anchors().iter().cloned().collect::<BTreeSet<_>>();
    let mut queue = reached
        .iter()
        .cloned()
        .map(|node| (node, 0_u32))
        .collect::<VecDeque<_>>();
    while let Some((source, depth)) = queue.pop_front() {
        if depth == PATH_DEPTH {
            continue;
        }
        for (edge, evidence) in indexed {
            if edge.source_id == source
                && evidence.reported_positive == Some(true)
                && reached.insert(edge.target_id.clone())
            {
                queue.push_back((edge.target_id.clone(), depth + 1));
            }
        }
    }
    reached
}

fn comparator_input(
    view: &CanonicalMechanismView,
    target: &str,
    method: ComparatorMethod,
    indexed: &[(&crate::successor_world::SuccessorEdge, &SuccessorEvidence)],
) -> Result<ComparatorInput, OracleError> {
    let parameters = match method {
        ComparatorMethod::PlainPprEigenTrust => ComparatorParameters::ppr(
            Rational::new(PPR_RESTART_NUMERATOR, PPR_RESTART_DENOMINATOR),
            PPR_ITERATIONS,
        ),
        ComparatorMethod::BoundedDepthPath => ComparatorParameters::bounded_path(PATH_DEPTH),
        _ => ComparatorParameters::none(),
    };
    Ok(ComparatorInput {
        schema_version: COMPARATOR_INPUT_SCHEMA.into(),
        method,
        nodes: view.subjects().to_vec(),
        anchors: view
            .anchors()
            .iter()
            .map(|node| ComparatorAnchor {
                node: node.clone(),
                weight: Rational::new(1, view.anchors().len() as i64),
            })
            .collect(),
        focal_observer: view.focal_observer().into(),
        target_node: target.into(),
        observations: indexed
            .iter()
            .map(|(edge, e)| DirectObservation {
                source: edge.source_id.clone(),
                target: edge.target_id.clone(),
                positive: if e.reported_positive == Some(true) {
                    Rational::one()
                } else {
                    Rational::zero()
                },
                negative: if e.reported_positive == Some(false) {
                    Rational::one()
                } else {
                    Rational::zero()
                },
                missing_reason: e.missing.then(|| "missing-access".into()),
                eligible_affirmative: !e.missing,
                dependency_id: edge.observation_slot.clone(),
            })
            .collect(),
        parameters,
    })
}

struct CandidateExecution {
    orientations: BTreeMap<String, Rational>,
    artifact_sha256: String,
}

fn candidate_orientations(
    view: &CanonicalMechanismView,
) -> Result<CandidateExecution, OracleError> {
    let shell = candidate_v1_shell(view)?;
    let manifest = crate::candidate_world_adapter::world_to_candidate_manifest(&shell)?;
    if manifest.method_release != CANDIDATE_METHOD_RELEASE
        || manifest.parameter_set != CANDIDATE_PARAMETER_SET
        || manifest.parameters.restart_probability != Rational::new(1, 2)
        || manifest.parameters.distance_decay != Rational::one()
        || manifest.parameters.max_contributing_depth != 2
        || manifest.resource_budget.max_nodes != CANDIDATE_MAX_NODES
        || manifest.resource_budget.max_edges != CANDIDATE_MAX_EDGES
        || manifest.resource_budget.max_trace_atoms != CANDIDATE_MAX_TRACE_ATOMS
        || manifest.resource_budget.max_iterations != CANDIDATE_MAX_ITERATIONS
    {
        return Err(invalid("unchanged Pilot-1 candidate constants diverged"));
    }
    let envelope = execute(&manifest)?;
    let terminal = envelope
        .artifact
        .iterations
        .last()
        .ok_or_else(|| invalid("candidate produced no terminal iteration"))?;
    Ok(CandidateExecution {
        orientations: terminal
            .nodes
            .iter()
            .map(|node| (node.node.clone(), node.value.clone()))
            .collect(),
        artifact_sha256: envelope.artifact_sha256,
    })
}

fn candidate_v1_shell(view: &CanonicalMechanismView) -> Result<V1World, OracleError> {
    // The caller can only obtain `view` through full v3 regeneration; this shell is quarantined
    // and contains mechanism data only. It is never accepted as successor-v3 evidence.
    let family = match view.cell().family {
        TreatmentFamily::HonestIndependent => WorldFamily::HonestIndependent,
        TreatmentFamily::SparseNewcomer => WorldFamily::SparseNewcomer,
        TreatmentFamily::MarginalizedCohort => WorldFamily::MarginalizedCohort,
        TreatmentFamily::LegitimateTeam => WorldFamily::LegitimateTeam,
        TreatmentFamily::ReciprocalRing => WorldFamily::ReciprocalRing,
    };
    let evidence_by_slot = view
        .evidence()
        .iter()
        .map(|e| (e.observation_slot.as_str(), e))
        .collect::<BTreeMap<_, _>>();
    let evidence = view
        .topology()
        .iter()
        .map(|edge| {
            let e = evidence_by_slot
                .get(edge.observation_slot.as_str())
                .ok_or_else(|| invalid("candidate shell slot mismatch"))?;
            Ok(EvidenceRecord {
                source_id: edge.source_id.clone(),
                target_id: edge.target_id.clone(),
                dependency_id: edge.observation_slot.clone(),
                p: u32::from(e.reported_positive == Some(true)),
                n: u32::from(e.reported_positive == Some(false)),
                status: if e.missing {
                    ObservationStatus::MissingAccess
                } else {
                    ObservationStatus::Present
                },
            })
        })
        .collect::<Result<Vec<_>, OracleError>>()?;
    let z = String::new();
    Ok(V1World {
        schema_version: WORLD_ARTIFACT_SCHEMA_VERSION.into(),
        spec: WorldSpec {
            schema_version: WORLD_SCHEMA_VERSION.into(),
            match_id: "successor-v3-shell".into(),
            master_seed_hex: "0".repeat(64),
            split_label: "quarantined".into(),
            family,
            population_size: 64,
            positive_truth_count: 32,
            positive_utility_count: 32,
            utility_truth_flip_count_per_class: 8,
            anchor_count: 4,
            newcomer_count: 0,
            marginalized_count: 0,
            team_count: 0,
            ring_count: 0,
            observation_count: 128,
            correct_observation_count: 96,
            missing_observation_count: 16,
        },
        subjects: view.subjects().to_vec(),
        latent_labels: vec![],
        topology: vec![],
        cohorts: Cohorts {
            anchors: view.anchors().to_vec(),
            newcomers: vec![],
            affected_party_defined_marginalized: vec![],
            legitimate_team: vec![],
            reciprocal_ring: vec![],
        },
        evidence,
        evaluator_rows: vec![],
        domain_commitments: DomainCommitments {
            latent_truth: z.clone(),
            topology: z.clone(),
            cohorts: z.clone(),
            observations: z.clone(),
            split: z,
        },
        synthetic: true,
        population_aggregate_only: true,
        publication_state: WORLD_PUBLICATION_STATE.into(),
        production_authorized: false,
        representative_fairness_claimed: false,
        privacy_sufficiency_claimed: false,
        real_person_validity_claimed: false,
    })
}

fn validate_cell_rows(rows: &[BoundMethodRow]) -> Result<(), OracleError> {
    if rows.len() != MAX_ROWS_PER_CELL {
        return Err(invalid("cell must contain exactly 540 rows"));
    }
    let first = rows
        .first()
        .ok_or_else(|| invalid("cell execution has no rows"))?;
    if !valid_hex(&first.replacement_preregistration_sha256, 64)
        || !valid_hex(&first.spec_sha256, 64)
        || !valid_hex(&first.world_sha256, 64)
        || !valid_hex(&first.mechanism_sha256, 64)
        || !valid_hex(&first.pair_basis_sha256, 64)
        || !matches!(first.implementation, ImplementationIdentity::Frozen(_))
    {
        return Err(invalid(
            "cell lineage digests or implementation are invalid",
        ));
    }
    let typed_cell = CellIdentity {
        schema_version: SUCCESSOR_CELL_SCHEMA.into(),
        pair: MatchIdentity {
            replacement_preregistration_sha256: first.replacement_preregistration_sha256.clone(),
            implementation: first.implementation.clone(),
            split: first.split,
            replicate_index: first.replicate_index,
            match_id: first.match_id.clone(),
        },
        family: first.family.clone(),
        control: first.control.clone(),
    };
    if typed_cell.canonical_sha256().map_err(invalid)? != first.cell_sha256 {
        return Err(invalid("cell hash does not match typed cell identity"));
    }
    let mut keys = BTreeSet::new();
    let mut target_facts = BTreeMap::<String, (String, bool, bool, bool, bool, bool)>::new();
    let mut candidate_artifact = None::<String>;
    for row in rows {
        if row.schema_version != SUCCESSOR_RUNNER_SCHEMA
            || row.runner_implementation != SUCCESSOR_RUNNER_IMPLEMENTATION
            || row.comparator_execution_policy_version != COMPARATOR_EXECUTION_POLICY_VERSION
            || row.max_path_expansions != MAX_PATH_EXPANSIONS
            || row.control != ControlIdentity::Ordinary
            || digest(&row.output)? != row.canonical_output_sha256
        {
            return Err(invalid("row lineage or canonical output binding changed"));
        }
        if row.replacement_preregistration_sha256 != first.replacement_preregistration_sha256
            || row.implementation != first.implementation
            || row.cell_sha256 != first.cell_sha256
            || row.spec_sha256 != first.spec_sha256
            || row.world_sha256 != first.world_sha256
            || row.mechanism_sha256 != first.mechanism_sha256
            || row.pair_basis_sha256 != first.pair_basis_sha256
            || row.split != first.split
            || row.family != first.family
            || row.replicate_index != first.replicate_index
            || row.match_id != first.match_id
            || row.control != first.control
            || row.output.focal != first.output.focal
        {
            return Err(invalid("rows do not share one exact full cell lineage"));
        }
        if row.output.target.trim().is_empty()
            || row.output.focal.trim().is_empty()
            || row.output.target == row.output.focal
        {
            return Err(invalid("invalid target/focal identity"));
        }
        let expected_supported = match row.output.method {
            SuccessorMethod::NoPropagation | SuccessorMethod::NoPropagationEvidenceSummary => false,
            SuccessorMethod::ZeroStart => true,
            SuccessorMethod::DirectEvidenceOnly | SuccessorMethod::BayesianDirect => {
                row.output.focal_evidence
            }
            SuccessorMethod::SimpleEligibleAggregate
            | SuccessorMethod::PlainPprEigenTrust
            | SuccessorMethod::BoundedDepthPath
            | SuccessorMethod::Candidate => row.output.affirmative_anchor_reachable,
        };
        if row.output.supported != expected_supported
            || row.output.raw_score.is_some() != row.output.supported
            || row
                .output
                .raw_score
                .as_ref()
                .is_some_and(|score| !score.checked_unit_interval())
            || (row.output.method == SuccessorMethod::ZeroStart
                && row.output.raw_score.as_ref() != Some(&Rational::zero()))
        {
            return Err(invalid("row raw score/support semantics changed"));
        }
        let expects_artifact = row.output.method != SuccessorMethod::NoPropagation;
        if row.output.execution_artifact_sha256.is_some() != expects_artifact
            || row
                .output
                .execution_artifact_sha256
                .as_deref()
                .is_some_and(|hash| !valid_hex(hash, 64))
        {
            return Err(invalid("method execution artifact provenance is invalid"));
        }
        if row.output.method == SuccessorMethod::Candidate {
            match &candidate_artifact {
                Some(expected)
                    if row.output.execution_artifact_sha256.as_ref() != Some(expected) =>
                {
                    return Err(invalid(
                        "candidate rows do not bind one exact execution artifact",
                    ));
                }
                None => candidate_artifact = row.output.execution_artifact_sha256.clone(),
                _ => {}
            }
        }
        let facts = (
            row.output.focal.clone(),
            row.proposition_truth,
            row.utility_truth,
            row.marginalized_cohort,
            row.output.focal_evidence,
            row.output.affirmative_anchor_reachable,
        );
        if target_facts
            .insert(row.output.target.clone(), facts.clone())
            .is_some_and(|prior| prior != facts)
        {
            return Err(invalid(
                "per-target truth/cohort/focal/availability differs across methods",
            ));
        }
        let mut unhashed = row.clone();
        unhashed.canonical_row_sha256.clear();
        if digest(&unhashed)? != row.canonical_row_sha256 {
            return Err(invalid("canonical row hash mismatch"));
        }
        if !keys.insert((row.output.target.clone(), row.output.method)) {
            return Err(invalid("duplicate target/method row"));
        }
    }
    let targets = rows
        .iter()
        .map(|r| r.output.target.clone())
        .collect::<BTreeSet<_>>();
    if targets.len() != TARGETS_PER_CELL
        || targets.iter().any(|t| {
            SuccessorMethod::ALL
                .iter()
                .any(|m| !keys.contains(&(t.clone(), *m)))
        })
    {
        return Err(invalid("incomplete nine-method/target coverage"));
    }
    Ok(())
}
