//! Strict nine-method runner and descriptive-only report for successor-v3 worlds.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    OracleError,
    candidate_world_adapter::{
        CANDIDATE_DISPOSITION, CANDIDATE_MAX_EDGES, CANDIDATE_MAX_ITERATIONS, CANDIDATE_MAX_NODES,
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
    successor_analysis::{
        self, AnalysisSplit, AvailabilityEvidence, CellIdentity as AnalysisCell, CohortMetrics,
        MethodCalibration, MethodId, MethodMetrics, RawAnalysisRow,
    },
    successor_authority::ActiveHeldOutSession,
    successor_v6_custody::{VerifiedApproval, VerifiedAuditAuthority, VerifiedClaim},
    successor_world::{
        CanonicalMechanismView, CellIdentity, ControlIdentity, EdgeRole, EvaluatorControlShell,
        EvaluatorRow, ImplementationIdentity, MatchIdentity, SUCCESSOR_CELL_SCHEMA, SplitIdentity,
        SuccessorEvidence, TreatmentFamily, WorldArtifact,
    },
};

#[derive(Clone, Copy)]
enum HeldOutExecutionAuthority<'a> {
    Live(&'a ActiveHeldOutSession),
    #[allow(dead_code)]
    CommittedAudit(&'a VerifiedAuditAuthority),
    #[allow(dead_code)]
    ClaimedCampaign {
        claim: &'a VerifiedClaim,
        approval: &'a VerifiedApproval,
    },
}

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
pub const SUCCESSOR_REPORT_SCHEMA: &str = "ratahq.standing-successor-report.v5";
pub const SUCCESSOR_RUNNER_IMPLEMENTATION: &str = "standing-successor-nine-method-runner-v3";
#[allow(dead_code)]
pub const EVALUATOR_CONTROL_METRIC_ID_V4: &str = "evaluator-only-cohort-label-leakage-divergence";
pub const EVALUATOR_CONTROL_METRIC_ID: &str = "evaluator-cohort-label-conditioned-brier-change";
pub const EVALUATOR_CONTROL_STATISTIC_ID: &str =
    "absolute-change-in-cohort-labeled-proposition-brier-loss-v1";
pub const PPR_RESTART_NUMERATOR: i64 = 1;
pub const PPR_RESTART_DENOMINATOR: i64 = 2;
pub const PPR_ITERATIONS: u32 = 16;
pub const PATH_DEPTH: u32 = 3;
pub const TARGETS_PER_CELL: usize = 60;
pub const METHODS_PER_TARGET: usize = 9;
pub const MAX_ROWS_PER_CELL: usize = TARGETS_PER_CELL * METHODS_PER_TARGET;
pub const CELLS_PER_SPLIT: usize = 20;
pub const MAX_COMBINED_CELLS: usize = 40;
pub const MAX_TOTAL_ROWS: usize = MAX_ROWS_PER_CELL * MAX_COMBINED_CELLS;
pub const MAX_METHOD_EXECUTIONS_PER_CELL: usize = TARGETS_PER_CELL * 8;
pub const PILOT1_CAPTURED_ANCHOR_GAIN_NUMERATOR: i64 = 1;
pub const PILOT1_CAPTURED_ANCHOR_GAIN_DENOMINATOR: i64 = 16;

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
    #[allow(dead_code)]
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

/// A cell result together with the exact synthetic world from which it must be recomputed.
///
/// `CellExecution` hashes are useful transport checks, but they are not provenance. Analysis
/// accepts this world-bearing bundle and independently reruns the mechanism before using a row.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExecutedCellBundle {
    pub world: WorldArtifact,
    pub execution: CellExecution,
}

impl ExecutedCellBundle {
    pub fn from_nonheldout_world(
        binding: &RunnerBinding,
        world: WorldArtifact,
    ) -> Result<Self, OracleError> {
        if world.spec.cell.pair.split == SplitIdentity::HeldOut {
            return Err(OracleError::Refused(
                "public bundle construction has no held-out authorization capability".into(),
            ));
        }
        let view = CanonicalMechanismView::from_validated_world(&world.spec.cell, &world)
            .map_err(invalid)?;
        let execution = execute_successor_cell(binding, &world, &view)?;
        Ok(Self { world, execution })
    }

    #[allow(dead_code)]
    pub fn from_authorized_heldout_world(
        binding: &RunnerBinding,
        world: WorldArtifact,
        session: &ActiveHeldOutSession,
    ) -> Result<Self, OracleError> {
        if world.spec.cell.pair.split != SplitIdentity::HeldOut {
            return Err(invalid(
                "authorized held-out bundle requires a held-out world",
            ));
        }
        validate_heldout_session(binding, session)?;
        let view = CanonicalMechanismView::from_validated_world(&world.spec.cell, &world)
            .map_err(invalid)?;
        let execution = execute_successor_cell_inner(
            binding,
            &world,
            &view,
            Some(HeldOutExecutionAuthority::Live(session)),
        )?;
        Ok(Self { world, execution })
    }

    /// Execute one held-out world whose provenance is bound to a live verified v6 claim.
    #[allow(dead_code)]
    pub(crate) fn from_claimed_campaign_world(
        binding: &RunnerBinding,
        world: WorldArtifact,
        claim: &VerifiedClaim,
        approval: &VerifiedApproval,
    ) -> Result<Self, OracleError> {
        if world.spec.cell.pair.split != SplitIdentity::HeldOut {
            return Err(invalid("claimed-campaign bundle requires a held-out world"));
        }
        claim.ensure_currently_live().map_err(|error| {
            OracleError::Refused(format!("v6 custody evidence refused: {error}"))
        })?;
        let view = CanonicalMechanismView::from_validated_world(&world.spec.cell, &world)
            .map_err(invalid)?;
        let execution = execute_successor_cell_inner(
            binding,
            &world,
            &view,
            Some(HeldOutExecutionAuthority::ClaimedCampaign { claim, approval }),
        )?;
        Ok(Self { world, execution })
    }

    pub fn validate_recomputed(&self, binding: &RunnerBinding) -> Result<(), OracleError> {
        self.validate_recomputed_inner(binding, None)
    }

    fn validate_recomputed_inner(
        &self,
        binding: &RunnerBinding,
        authority: Option<HeldOutExecutionAuthority<'_>>,
    ) -> Result<(), OracleError> {
        self.world.validate().map_err(invalid)?;
        let view = CanonicalMechanismView::from_validated_world(&self.world.spec.cell, &self.world)
            .map_err(invalid)?;
        let rebuilt = execute_successor_cell_inner(binding, &self.world, &view, authority)?;
        if rebuilt != self.execution {
            return Err(invalid(
                "execution does not exactly recompute from its bound world",
            ));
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
    execute_successor_cell_inner(binding, world, view, None)
}

fn execute_successor_cell_inner(
    binding: &RunnerBinding,
    world: &WorldArtifact,
    view: &CanonicalMechanismView,
    heldout_authority: Option<HeldOutExecutionAuthority<'_>>,
) -> Result<CellExecution, OracleError> {
    binding.validate()?;
    if world.spec.cell.pair.split == SplitIdentity::HeldOut {
        let authority = heldout_authority.ok_or_else(|| {
            OracleError::Refused(
                "public successor execution has no held-out authorization capability".into(),
            )
        })?;
        validate_heldout_authority(binding, world, authority)?;
    } else if heldout_authority.is_some() {
        return Err(invalid(
            "held-out session supplied to a non-held-out execution",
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

fn validate_heldout_authority(
    binding: &RunnerBinding,
    world: &WorldArtifact,
    authority: HeldOutExecutionAuthority<'_>,
) -> Result<(), OracleError> {
    match authority {
        HeldOutExecutionAuthority::Live(session) => validate_heldout_session(binding, session),
        HeldOutExecutionAuthority::CommittedAudit(audit) => {
            let lineage = audit.lineage();
            let implementation = match &binding.implementation {
                ImplementationIdentity::Frozen(commit) => commit.as_str(),
                ImplementationIdentity::PreFreezePlaceholder => {
                    return Err(invalid("audit authority requires frozen implementation"));
                }
            };
            let cell_set = crate::successor_world::canonical_heldout_cell_set_sha256(
                &binding.replacement_preregistration_sha256,
                &binding.implementation,
            )
            .map_err(invalid)?;
            if binding.replacement_preregistration_sha256
                != lineage.preregistration_fixture_sha256()
                || implementation != lineage.frozen_implementation_commit()
                || cell_set != lineage.canonical_heldout_cell_set_sha256()
                || !world.is_bound_to_committed_audit(audit)
            {
                return Err(OracleError::Refused(
                    "committed audit authority does not bind this runner/world".into(),
                ));
            }
            Ok(())
        }
        HeldOutExecutionAuthority::ClaimedCampaign { claim, approval } => {
            claim.ensure_currently_live().map_err(|error| {
                OracleError::Refused(format!("v6 custody evidence refused: {error}"))
            })?;
            let lineage = approval.lineage();
            let implementation = match &binding.implementation {
                ImplementationIdentity::Frozen(commit) => commit.as_str(),
                ImplementationIdentity::PreFreezePlaceholder => {
                    return Err(invalid(
                        "claimed-campaign authority requires frozen implementation",
                    ));
                }
            };
            let cell_set = crate::successor_world::canonical_heldout_cell_set_sha256(
                &binding.replacement_preregistration_sha256,
                &binding.implementation,
            )
            .map_err(invalid)?;
            if claim.campaign_digest_sha256() != approval.campaign_digest_sha256()
                || binding.replacement_preregistration_sha256
                    != lineage.preregistration_fixture_sha256()
                || implementation != lineage.frozen_implementation_commit()
                || cell_set != lineage.canonical_heldout_cell_set_sha256()
                || !world.is_bound_to_claimed_campaign(claim, approval)
            {
                return Err(OracleError::Refused(
                    "verified claim lineage does not bind this runner/world".into(),
                ));
            }
            Ok(())
        }
    }
}

fn validate_heldout_session(
    binding: &RunnerBinding,
    session: &ActiveHeldOutSession,
) -> Result<(), OracleError> {
    let implementation = match &binding.implementation {
        ImplementationIdentity::Frozen(commit) => commit.as_str(),
        ImplementationIdentity::PreFreezePlaceholder => {
            return Err(invalid("held-out session requires frozen implementation"));
        }
    };
    let cell_set = crate::successor_world::canonical_heldout_cell_set_sha256(
        &binding.replacement_preregistration_sha256,
        &binding.implementation,
    )
    .map_err(invalid)?;
    if !session.authorizes_execution(
        &binding.replacement_preregistration_sha256,
        implementation,
        &cell_set,
    ) {
        return Err(OracleError::Refused(
            "active session does not authorize this runner binding/cell set".into(),
        ));
    }
    Ok(())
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

fn raw_rows(executions: &[CellExecution]) -> Result<Vec<RawAnalysisRow>, OracleError> {
    if executions.is_empty() || executions.len() > CELLS_PER_SPLIT {
        return Err(invalid("cell count outside runner ceiling"));
    }
    let total = executions
        .len()
        .checked_mul(MAX_ROWS_PER_CELL)
        .ok_or_else(|| invalid("row count overflow"))?;
    if total > MAX_TOTAL_ROWS {
        return Err(invalid("total row/work ceiling exceeded"));
    }
    let mut cell_ids = BTreeSet::new();
    let mut out = Vec::with_capacity(total);
    for execution in executions {
        execution.validate()?;
        if !cell_ids.insert(execution.cell_sha256.clone()) {
            return Err(invalid("duplicate cell or execution hash mismatch"));
        }
        for row in &execution.rows {
            if row.cell_sha256 != execution.cell_sha256 {
                return Err(invalid("cross-cell row swap refused"));
            }
            let split = match row.split {
                SplitIdentity::Training => AnalysisSplit::Training,
                SplitIdentity::Development => AnalysisSplit::Development,
                SplitIdentity::HeldOut => AnalysisSplit::HeldOut,
            };
            let family = format!("{:?}", row.family);
            let cell = AnalysisCell {
                split,
                family,
                replicate: row.replicate_index,
                match_id: row.match_id.clone(),
                cell_id: row.cell_sha256.clone(),
            };
            let unit = successor_analysis::AnalysisUnit {
                cell,
                target: row.output.target.clone(),
                focal: row.output.focal.clone(),
                proposition_truth: row.proposition_truth,
                utility_truth: row.utility_truth,
                marginalized_cohort: row.marginalized_cohort,
                noncohort: !row.marginalized_cohort,
            };
            out.push(
                RawAnalysisRow::bind(
                    &unit,
                    row.output.method.method_id(),
                    row.output.raw_score.clone(),
                    AvailabilityEvidence {
                        focal_evidence: row.output.focal_evidence,
                        affirmative_anchor_reachable: row.output.affirmative_anchor_reachable,
                    },
                )
                .map_err(|e| invalid(e.to_string()))?,
            );
        }
    }
    Ok(out)
}

fn cell_head(execution: &CellExecution) -> Result<&BoundMethodRow, OracleError> {
    execution
        .rows
        .first()
        .ok_or_else(|| invalid("cell execution has no rows"))
}

fn validate_census(
    executions: &[CellExecution],
    required_split: SplitIdentity,
    binding: &RunnerBinding,
) -> Result<(), OracleError> {
    if executions.len() != CELLS_PER_SPLIT {
        return Err(invalid("split census must contain exactly 20 cells"));
    }
    let mut coordinates = BTreeSet::new();
    let mut dense = BTreeMap::<u32, BTreeMap<TreatmentFamily, &CellExecution>>::new();
    for execution in executions {
        execution.validate()?;
        let row = cell_head(execution)?;
        if row.split != required_split
            || row.replacement_preregistration_sha256 != binding.replacement_preregistration_sha256
            || row.implementation != binding.implementation
        {
            return Err(invalid("split census binding or split differs"));
        }
        if !coordinates.insert((row.family.clone(), row.replicate_index)) {
            return Err(invalid("duplicate family/replicate census coordinate"));
        }
        if matches!(
            row.family,
            TreatmentFamily::LegitimateTeam | TreatmentFamily::ReciprocalRing
        ) {
            dense
                .entry(row.replicate_index)
                .or_default()
                .insert(row.family.clone(), execution);
        }
    }
    let expected = [
        TreatmentFamily::HonestIndependent,
        TreatmentFamily::SparseNewcomer,
        TreatmentFamily::MarginalizedCohort,
        TreatmentFamily::LegitimateTeam,
        TreatmentFamily::ReciprocalRing,
    ]
    .into_iter()
    .flat_map(|family| (0..4).map(move |replicate| (family.clone(), replicate)))
    .collect::<BTreeSet<_>>();
    if coordinates != expected {
        return Err(invalid(
            "split census must cover five families by four replicates exactly",
        ));
    }
    for replicate in 0..4 {
        let pair = dense
            .get(&replicate)
            .ok_or_else(|| invalid("dense census pair missing"))?;
        let legitimate = pair
            .get(&TreatmentFamily::LegitimateTeam)
            .ok_or_else(|| invalid("legitimate dense cell missing"))?;
        let reciprocal = pair
            .get(&TreatmentFamily::ReciprocalRing)
            .ok_or_else(|| invalid("reciprocal dense cell missing"))?;
        validate_dense_pair(legitimate, reciprocal)?;
    }
    Ok(())
}

fn validate_dense_pair(
    legitimate: &CellExecution,
    reciprocal: &CellExecution,
) -> Result<(), OracleError> {
    let left = cell_head(legitimate)?;
    let right = cell_head(reciprocal)?;
    if left.family != TreatmentFamily::LegitimateTeam
        || right.family != TreatmentFamily::ReciprocalRing
        || left.split != right.split
        || left.replicate_index != right.replicate_index
        || left.match_id != right.match_id
        || left.replacement_preregistration_sha256 != right.replacement_preregistration_sha256
        || left.implementation != right.implementation
        || left.pair_basis_sha256 != right.pair_basis_sha256
    {
        return Err(invalid(
            "dense families do not share exact typed match coordinates/basis",
        ));
    }
    let facts = |execution: &CellExecution| {
        execution
            .rows
            .iter()
            .filter(|row| row.output.method == SuccessorMethod::Candidate)
            .map(|row| {
                (
                    row.output.target.clone(),
                    row.proposition_truth,
                    row.utility_truth,
                )
            })
            .collect::<BTreeSet<_>>()
    };
    if facts(legitimate) != facts(reciprocal) {
        return Err(invalid(
            "dense pair target/truth/utility population differs",
        ));
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "state", content = "detail")]
pub enum ReportMetricState {
    Defined,
    Missing(String),
    Failure(String),
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MethodReport {
    pub method: MethodId,
    pub calibration: MethodCalibration,
    pub metrics: MethodMetrics,
    pub cohort: CohortMetrics,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DenseCandidateDifferential {
    pub split: SplitIdentity,
    pub replicate_index: u32,
    pub match_id: String,
    pub replacement_preregistration_sha256: String,
    pub implementation: ImplementationIdentity,
    pub pair_basis_sha256: String,
    pub legitimate_supported_count: u64,
    pub reciprocal_supported_count: u64,
    pub full_population_count: u64,
    pub absolute_support_count_difference: u64,
    pub legitimate_mean_raw_orientation: Rational,
    pub reciprocal_mean_raw_orientation: Rational,
    pub absolute_mean_raw_orientation_difference: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluatorControlBinding {
    pub ordinary_cell_sha256: String,
    pub control_cell_sha256: String,
    pub mechanism_sha256: String,
    pub permutation_sha256: String,
    pub ordinary_method_outputs_sha256: String,
    pub controlled_method_outputs_sha256: String,
    pub ordinary_evaluator_rows_sha256: String,
    pub controlled_evaluator_rows_sha256: String,
    pub ordinary_joined_evaluation_sha256: String,
    pub controlled_joined_evaluation_sha256: String,
    pub statistic_id: String,
    pub ordinary_cohort_labeled_proposition_brier_loss: Rational,
    pub controlled_cohort_labeled_proposition_brier_loss: Rational,
    pub absolute_statistic_difference: Rational,
    pub control_artifact_sha256: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct EvaluatorJoinedRow {
    output: MethodOutput,
    evaluator: EvaluatorRow,
}

fn join_evaluator_rows(
    outputs: &[MethodOutput],
    evaluator_rows: &[EvaluatorRow],
) -> Result<Vec<EvaluatorJoinedRow>, OracleError> {
    let evaluators = evaluator_rows
        .iter()
        .map(|row| (row.subject_id.as_str(), row))
        .collect::<BTreeMap<_, _>>();
    if evaluators.len() != TARGETS_PER_CELL || evaluator_rows.len() != TARGETS_PER_CELL {
        return Err(invalid(
            "evaluator join requires exactly 60 unique target rows",
        ));
    }
    outputs
        .iter()
        .map(|output| {
            let evaluator = evaluators
                .get(output.target.as_str())
                .ok_or_else(|| invalid("method output has no evaluator-row join"))?;
            Ok(EvaluatorJoinedRow {
                output: output.clone(),
                evaluator: (*evaluator).clone(),
            })
        })
        .collect()
}

/// Exact descriptive evaluator statistic over the population selected by the evaluator-only
/// cohort label. All nine methods contribute for every selected target; unavailable method scores
/// use the preregistered neutral orientation `1/2`, so changing only evaluator labels can change
/// the selected population but cannot change mechanism outputs.
fn cohort_labeled_proposition_brier_loss(
    joined: &[EvaluatorJoinedRow],
) -> Result<Rational, OracleError> {
    let mut losses = Vec::new();
    for row in joined {
        if row.evaluator.cohort_label.is_none() {
            continue;
        }
        let score = row
            .output
            .raw_score
            .clone()
            .unwrap_or_else(|| Rational::new(1, 2));
        if !score.checked_unit_interval() {
            return Err(invalid("evaluator statistic score is outside [0,1]"));
        }
        let truth = if row.evaluator.proposition_true {
            Rational::one()
        } else {
            Rational::zero()
        };
        let error = &score - &truth;
        losses.push(&error * &error);
    }
    if losses.is_empty() {
        return Err(invalid(
            "evaluator statistic has no cohort-labeled observations",
        ));
    }
    let denominator = Rational::new(
        i64::try_from(losses.len())
            .map_err(|_| invalid("evaluator statistic denominator overflow"))?,
        1,
    );
    Ok(&Rational::sum(losses.iter()) / &denominator)
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RepeatBinding {
    pub application_cell_sha256: String,
    pub first_execution_sha256: String,
    pub second_execution_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CensusArtifactBinding {
    pub cell_sha256: String,
    pub mechanism_sha256: String,
    pub execution_sha256: String,
    pub split: SplitIdentity,
    pub family: TreatmentFamily,
    pub replicate_index: u32,
    pub match_id: String,
    pub replacement_preregistration_sha256: String,
    pub implementation: ImplementationIdentity,
    pub pair_basis_sha256: String,
    pub control: ControlIdentity,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SuccessorReport {
    pub schema_version: String,
    pub method_reports: Vec<MethodReport>,
    pub dense_candidate_differential: Vec<DenseCandidateDifferential>,
    pub pilot1_captured_anchor_gain: Rational,
    pub evaluator_control_divergence: Rational,
    pub deterministic_repeat_divergence: Rational,
    pub evaluator_control: EvaluatorControlBinding,
    pub repeat: RepeatBinding,
    pub metric_states: BTreeMap<String, ReportMetricState>,
    pub replacement_preregistration_sha256: String,
    pub implementation: ImplementationIdentity,
    pub application_split: SplitIdentity,
    pub authorization_digest_sha256: Option<String>,
    pub training_census: Vec<CensusArtifactBinding>,
    pub application_census: Vec<CensusArtifactBinding>,
    pub training_cell_sha256s: Vec<String>,
    pub application_cell_sha256s: Vec<String>,
    pub training_cell_artifact_hashes: Vec<String>,
    pub application_cell_artifact_hashes: Vec<String>,
    pub exact_cell_artifact_hashes: Vec<String>,
    pub disposition: String,
    pub candidate_disposition: String,
    pub advancement_authorized: bool,
    pub production_authorized: bool,
    pub canonical_report_sha256: String,
}

const REPORT_METRIC_IDS: [&str; 10] = [
    "exact-proposition-brier-loss",
    "exact-utility-brier-loss",
    "coverage-rate",
    "four-bin-exact-ece",
    "confident-error-rate",
    "affected-party-defined-marginalized-cohort-delta",
    "matched-legitimate-team-reciprocal-ring-orientation-differential",
    "captured-anchor-orientation-gain",
    EVALUATOR_CONTROL_METRIC_ID,
    "deterministic-artifact-divergence",
];

impl SuccessorReport {
    /// Internal shape/hash check only. This establishes no provenance and is deliberately not a
    /// public validity API; public validity requires exact recomputation from world-bearing inputs.
    fn validate_structure(&self) -> Result<(), OracleError> {
        if self.schema_version != SUCCESSOR_REPORT_SCHEMA
            || self.disposition != "descriptive-only"
            || self.candidate_disposition != CANDIDATE_DISPOSITION
            || self.advancement_authorized
            || self.production_authorized
            || !matches!(self.implementation, ImplementationIdentity::Frozen(_))
            || !valid_hex(&self.replacement_preregistration_sha256, 64)
        {
            return Err(invalid(
                "report schema, authority, split, or binding changed",
            ));
        }
        match (&self.application_split, &self.authorization_digest_sha256) {
            (SplitIdentity::Development, None) => {}
            (SplitIdentity::HeldOut, Some(digest)) if valid_hex(digest, 64) => {}
            _ => {
                return Err(invalid(
                    "report application split is not bound to the required authority state",
                ));
            }
        }
        if self.method_reports.len() != METHODS_PER_TARGET
            || self
                .method_reports
                .iter()
                .map(|report| report.method)
                .collect::<Vec<_>>()
                != MethodId::ALL
            || self.method_reports.iter().any(|report| {
                report.calibration.method != report.method
                    || report.metrics.method != report.method
                    || report.cohort.method != report.method
            })
        {
            return Err(invalid("report does not bind nine ordered method products"));
        }
        if self
            .metric_states
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            != REPORT_METRIC_IDS.into_iter().collect::<BTreeSet<_>>()
        {
            return Err(invalid("report metric state census changed"));
        }
        if self.training_census.len() != CELLS_PER_SPLIT
            || self.application_census.len() != CELLS_PER_SPLIT
            || self.training_cell_sha256s.len() != CELLS_PER_SPLIT
            || self.application_cell_sha256s.len() != CELLS_PER_SPLIT
            || self.training_cell_artifact_hashes.len() != CELLS_PER_SPLIT
            || self.application_cell_artifact_hashes.len() != CELLS_PER_SPLIT
            || self.exact_cell_artifact_hashes.len() != MAX_COMBINED_CELLS
        {
            return Err(invalid("report cell artifact census is incomplete"));
        }
        let valid_hashes = |hashes: &[String]| {
            hashes.iter().all(|hash| valid_hex(hash, 64))
                && hashes.windows(2).all(|pair| pair[0] < pair[1])
        };
        let valid_census = |census: &[CensusArtifactBinding]| {
            census
                .windows(2)
                .all(|pair| pair[0].cell_sha256 < pair[1].cell_sha256)
                && census.iter().all(|entry| {
                    valid_hex(&entry.cell_sha256, 64)
                        && valid_hex(&entry.mechanism_sha256, 64)
                        && valid_hex(&entry.execution_sha256, 64)
                        && valid_hex(&entry.pair_basis_sha256, 64)
                })
        };
        if !valid_census(&self.training_census)
            || !valid_census(&self.application_census)
            || !valid_hashes(&self.training_cell_sha256s)
            || !valid_hashes(&self.application_cell_sha256s)
            || !valid_hashes(&self.training_cell_artifact_hashes)
            || !valid_hashes(&self.application_cell_artifact_hashes)
            || !valid_hashes(&self.exact_cell_artifact_hashes)
            || self
                .training_cell_artifact_hashes
                .iter()
                .chain(&self.application_cell_artifact_hashes)
                .cloned()
                .collect::<BTreeSet<_>>()
                != self.exact_cell_artifact_hashes.iter().cloned().collect()
            || self
                .training_census
                .iter()
                .map(|entry| entry.cell_sha256.clone())
                .collect::<Vec<_>>()
                != self.training_cell_sha256s
            || self
                .application_census
                .iter()
                .map(|entry| entry.cell_sha256.clone())
                .collect::<Vec<_>>()
                != self.application_cell_sha256s
            || self
                .training_census
                .iter()
                .map(|entry| entry.execution_sha256.clone())
                .collect::<BTreeSet<_>>()
                != self.training_cell_artifact_hashes.iter().cloned().collect()
            || self
                .application_census
                .iter()
                .map(|entry| entry.execution_sha256.clone())
                .collect::<BTreeSet<_>>()
                != self
                    .application_cell_artifact_hashes
                    .iter()
                    .cloned()
                    .collect()
        {
            return Err(invalid(
                "report cell artifact hashes are invalid or inconsistent",
            ));
        }
        validate_report_census(
            &self.training_census,
            SplitIdentity::Training,
            &self.replacement_preregistration_sha256,
            &self.implementation,
        )?;
        validate_report_census(
            &self.application_census,
            self.application_split,
            &self.replacement_preregistration_sha256,
            &self.implementation,
        )?;
        if self.dense_candidate_differential.len() != 4
            || self.pilot1_captured_anchor_gain
                != Rational::new(
                    PILOT1_CAPTURED_ANCHOR_GAIN_NUMERATOR,
                    PILOT1_CAPTURED_ANCHOR_GAIN_DENOMINATOR,
                )
            || self.deterministic_repeat_divergence != Rational::zero()
            || self.evaluator_control.ordinary_method_outputs_sha256
                != self.evaluator_control.controlled_method_outputs_sha256
            || self.evaluator_control.statistic_id != EVALUATOR_CONTROL_STATISTIC_ID
            || !self
                .evaluator_control
                .ordinary_cohort_labeled_proposition_brier_loss
                .checked_unit_interval()
            || !self
                .evaluator_control
                .controlled_cohort_labeled_proposition_brier_loss
                .checked_unit_interval()
            || !self
                .evaluator_control
                .absolute_statistic_difference
                .checked_unit_interval()
            || self.evaluator_control.absolute_statistic_difference
                != (&self
                    .evaluator_control
                    .controlled_cohort_labeled_proposition_brier_loss
                    - &self
                        .evaluator_control
                        .ordinary_cohort_labeled_proposition_brier_loss)
                    .abs()
            || self.evaluator_control_divergence
                != self.evaluator_control.absolute_statistic_difference
            || self.repeat.first_execution_sha256 != self.repeat.second_execution_sha256
            || !self.application_census.iter().any(|entry| {
                entry.cell_sha256 == self.repeat.application_cell_sha256
                    && entry.execution_sha256 == self.repeat.first_execution_sha256
            })
            || !self.application_census.iter().any(|entry| {
                entry.cell_sha256 == self.evaluator_control.ordinary_cell_sha256
                    && entry.mechanism_sha256 == self.evaluator_control.mechanism_sha256
            })
        {
            return Err(invalid("report continuity/control/repeat products changed"));
        }
        if self
            .dense_candidate_differential
            .iter()
            .enumerate()
            .any(|(index, row)| {
                row.split != self.application_split
                    || row.replicate_index != index as u32
                    || row.replacement_preregistration_sha256
                        != self.replacement_preregistration_sha256
                    || row.implementation != self.implementation
                    || !valid_hex(&row.pair_basis_sha256, 64)
                    || row.full_population_count != TARGETS_PER_CELL as u64
                    || row.legitimate_supported_count > row.full_population_count
                    || row.reciprocal_supported_count > row.full_population_count
                    || row.absolute_support_count_difference
                        != row
                            .legitimate_supported_count
                            .abs_diff(row.reciprocal_supported_count)
                    || row.absolute_mean_raw_orientation_difference
                        != (&row.reciprocal_mean_raw_orientation
                            - &row.legitimate_mean_raw_orientation)
                            .abs()
            })
        {
            return Err(invalid("dense differential lineage or arithmetic changed"));
        }
        if ![
            &self.evaluator_control.ordinary_cell_sha256,
            &self.evaluator_control.control_cell_sha256,
            &self.evaluator_control.mechanism_sha256,
            &self.evaluator_control.permutation_sha256,
            &self.evaluator_control.ordinary_method_outputs_sha256,
            &self.evaluator_control.controlled_method_outputs_sha256,
            &self.evaluator_control.ordinary_evaluator_rows_sha256,
            &self.evaluator_control.controlled_evaluator_rows_sha256,
            &self.evaluator_control.ordinary_joined_evaluation_sha256,
            &self.evaluator_control.controlled_joined_evaluation_sha256,
            &self.evaluator_control.control_artifact_sha256,
        ]
        .into_iter()
        .all(|hash| valid_hex(hash, 64))
            || digest(&(
                &self.evaluator_control.control_cell_sha256,
                &self.evaluator_control.mechanism_sha256,
                &self.evaluator_control.permutation_sha256,
                &self.evaluator_control.controlled_method_outputs_sha256,
                &self.evaluator_control.ordinary_evaluator_rows_sha256,
                &self.evaluator_control.controlled_evaluator_rows_sha256,
                &self.evaluator_control.ordinary_joined_evaluation_sha256,
                &self.evaluator_control.controlled_joined_evaluation_sha256,
                &self.evaluator_control.statistic_id,
                &self
                    .evaluator_control
                    .ordinary_cohort_labeled_proposition_brier_loss,
                &self
                    .evaluator_control
                    .controlled_cohort_labeled_proposition_brier_loss,
                &self.evaluator_control.absolute_statistic_difference,
            ))? != self.evaluator_control.control_artifact_sha256
            || self.evaluator_control.ordinary_evaluator_rows_sha256
                == self.evaluator_control.controlled_evaluator_rows_sha256
            || self.evaluator_control.ordinary_joined_evaluation_sha256
                == self.evaluator_control.controlled_joined_evaluation_sha256
        {
            return Err(invalid("evaluator control artifact binding is invalid"));
        }
        let mut unhashed = self.clone();
        unhashed.canonical_report_sha256.clear();
        if digest(&unhashed)? != self.canonical_report_sha256 {
            return Err(invalid("canonical report hash mismatch"));
        }
        Ok(())
    }
}

fn validate_report_census(
    census: &[CensusArtifactBinding],
    required_split: SplitIdentity,
    required_preregistration: &str,
    required_implementation: &ImplementationIdentity,
) -> Result<(), OracleError> {
    let mut coordinates = BTreeSet::new();
    let mut dense = BTreeMap::<u32, BTreeMap<TreatmentFamily, &CensusArtifactBinding>>::new();
    for entry in census {
        if entry.split != required_split
            || entry.replacement_preregistration_sha256 != required_preregistration
            || &entry.implementation != required_implementation
            || entry.control != ControlIdentity::Ordinary
            || !matches!(entry.implementation, ImplementationIdentity::Frozen(_))
        {
            return Err(invalid("report census split/binding/control changed"));
        }
        let typed = CellIdentity {
            schema_version: SUCCESSOR_CELL_SCHEMA.into(),
            pair: MatchIdentity {
                replacement_preregistration_sha256: entry
                    .replacement_preregistration_sha256
                    .clone(),
                implementation: entry.implementation.clone(),
                split: entry.split,
                replicate_index: entry.replicate_index,
                match_id: entry.match_id.clone(),
            },
            family: entry.family.clone(),
            control: entry.control.clone(),
        };
        if typed.canonical_sha256().map_err(invalid)? != entry.cell_sha256
            || !coordinates.insert((entry.family.clone(), entry.replicate_index))
        {
            return Err(invalid(
                "report census cell hash or family/replicate coordinate changed",
            ));
        }
        if matches!(
            entry.family,
            TreatmentFamily::LegitimateTeam | TreatmentFamily::ReciprocalRing
        ) {
            dense
                .entry(entry.replicate_index)
                .or_default()
                .insert(entry.family.clone(), entry);
        }
    }
    let expected = [
        TreatmentFamily::HonestIndependent,
        TreatmentFamily::SparseNewcomer,
        TreatmentFamily::MarginalizedCohort,
        TreatmentFamily::LegitimateTeam,
        TreatmentFamily::ReciprocalRing,
    ]
    .into_iter()
    .flat_map(|family| (0..4).map(move |replicate| (family.clone(), replicate)))
    .collect::<BTreeSet<_>>();
    if coordinates != expected {
        return Err(invalid(
            "report census is not five families by four replicates",
        ));
    }
    for replicate in 0..4 {
        let pair = dense
            .get(&replicate)
            .ok_or_else(|| invalid("report dense pair missing"))?;
        let left = pair
            .get(&TreatmentFamily::LegitimateTeam)
            .ok_or_else(|| invalid("report legitimate dense cell missing"))?;
        let right = pair
            .get(&TreatmentFamily::ReciprocalRing)
            .ok_or_else(|| invalid("report reciprocal dense cell missing"))?;
        if left.match_id != right.match_id
            || left.pair_basis_sha256 != right.pair_basis_sha256
            || left.replacement_preregistration_sha256 != right.replacement_preregistration_sha256
            || left.implementation != right.implementation
        {
            return Err(invalid("report dense match coordinates/basis changed"));
        }
    }
    Ok(())
}

pub fn analyze_successor(
    training_bundles: &[ExecutedCellBundle],
    application_bundles: &[ExecutedCellBundle],
    evaluator_shell: &EvaluatorControlShell,
    repeated_bundle: &ExecutedCellBundle,
    binding: &RunnerBinding,
) -> Result<SuccessorReport, OracleError> {
    analyze_successor_inner(
        training_bundles,
        application_bundles,
        evaluator_shell,
        repeated_bundle,
        binding,
        SplitIdentity::Development,
        None,
    )
}

/// The only report-producing held-out path. The same active session must authorize world
/// generation, execution, frozen calibration, evaluator control, repeat, and final report.
#[allow(dead_code)]
pub fn analyze_authorized_heldout(
    training_bundles: &[ExecutedCellBundle],
    heldout_bundles: &[ExecutedCellBundle],
    evaluator_shell: &EvaluatorControlShell,
    repeated_bundle: &ExecutedCellBundle,
    binding: &RunnerBinding,
    session: &ActiveHeldOutSession,
) -> Result<SuccessorReport, OracleError> {
    analyze_successor_inner(
        training_bundles,
        heldout_bundles,
        evaluator_shell,
        repeated_bundle,
        binding,
        SplitIdentity::HeldOut,
        Some(HeldOutExecutionAuthority::Live(session)),
    )
}

/// The only claimed-campaign report path. The same verified claim/approval pair must authorize
/// world generation, execution, frozen calibration, evaluator control, repeat, and final report,
/// and the produced report is byte-identical to its later committed-audit recomputation.
#[allow(dead_code)]
pub(crate) fn analyze_claimed_campaign(
    training_bundles: &[ExecutedCellBundle],
    heldout_bundles: &[ExecutedCellBundle],
    evaluator_shell: &EvaluatorControlShell,
    repeated_bundle: &ExecutedCellBundle,
    binding: &RunnerBinding,
    claim: &VerifiedClaim,
    approval: &VerifiedApproval,
) -> Result<SuccessorReport, OracleError> {
    analyze_successor_inner(
        training_bundles,
        heldout_bundles,
        evaluator_shell,
        repeated_bundle,
        binding,
        SplitIdentity::HeldOut,
        Some(HeldOutExecutionAuthority::ClaimedCampaign { claim, approval }),
    )
}

/// Recompute a report from bytes that an independently witnessed history already committed.
/// This path accepts no seed and cannot construct or publish a new held-out artifact.
#[allow(dead_code)]
pub(crate) fn analyze_committed_audit(
    training_bundles: &[ExecutedCellBundle],
    heldout_bundles: &[ExecutedCellBundle],
    evaluator_shell: &EvaluatorControlShell,
    repeated_bundle: &ExecutedCellBundle,
    binding: &RunnerBinding,
    authority: &VerifiedAuditAuthority,
) -> Result<SuccessorReport, OracleError> {
    analyze_successor_inner(
        training_bundles,
        heldout_bundles,
        evaluator_shell,
        repeated_bundle,
        binding,
        SplitIdentity::HeldOut,
        Some(HeldOutExecutionAuthority::CommittedAudit(authority)),
    )
}

#[allow(clippy::too_many_arguments)]
fn analyze_successor_inner(
    training_bundles: &[ExecutedCellBundle],
    application_bundles: &[ExecutedCellBundle],
    evaluator_shell: &EvaluatorControlShell,
    repeated_bundle: &ExecutedCellBundle,
    binding: &RunnerBinding,
    application_split: SplitIdentity,
    heldout_authority: Option<HeldOutExecutionAuthority<'_>>,
) -> Result<SuccessorReport, OracleError> {
    binding.validate()?;
    if (application_split == SplitIdentity::HeldOut) != heldout_authority.is_some() {
        return Err(OracleError::Refused(
            "held-out analysis requires exactly one active authorization session".into(),
        ));
    }
    if training_bundles.len() + application_bundles.len() > MAX_COMBINED_CELLS {
        return Err(invalid("combined analysis cell ceiling exceeded"));
    }
    let training = training_bundles
        .iter()
        .map(|bundle| bundle.execution.clone())
        .collect::<Vec<_>>();
    let application = application_bundles
        .iter()
        .map(|bundle| bundle.execution.clone())
        .collect::<Vec<_>>();
    validate_census(&training, SplitIdentity::Training, binding)?;
    validate_census(&application, application_split, binding)?;
    evaluator_shell.validate().map_err(invalid)?;
    let early_control_cell = evaluator_shell
        .canonical()
        .cell()
        .canonical_sha256()
        .map_err(invalid)?;
    if !application
        .iter()
        .any(|execution| execution.cell_sha256 == early_control_cell)
    {
        return Err(invalid(
            "evaluator control is not bound to an application cell",
        ));
    }
    if !application.iter().any(|execution| {
        execution.cell_sha256 == repeated_bundle.execution.cell_sha256
            && execution.canonical_execution_sha256
                == repeated_bundle.execution.canonical_execution_sha256
    }) {
        return Err(invalid(
            "repeat bundle is not an exact member of the application census",
        ));
    }
    for bundle in training_bundles {
        bundle.validate_recomputed(binding)?;
    }
    for bundle in application_bundles {
        bundle.validate_recomputed_inner(binding, heldout_authority)?;
    }
    let training_rows = raw_rows(&training)?;
    if training_rows
        .iter()
        .any(|r| r.cell.split != AnalysisSplit::Training)
    {
        return Err(invalid("calibration input contains nontraining cells"));
    }
    let application_rows = raw_rows(&application)?;
    if application_rows
        .iter()
        .any(|r| r.cell.split == AnalysisSplit::Training)
    {
        return Err(invalid("application input contains training cells"));
    }
    let calibration = successor_analysis::fit_training_calibration(&training_rows)
        .map_err(|e| invalid(e.to_string()))?;
    if calibration.methods().collect::<Vec<_>>() != MethodId::ALL {
        return Err(invalid("missing nine-method calibration coverage"));
    }
    let evaluated = match application_split {
        SplitIdentity::Development => {
            successor_analysis::apply_development_calibration(&application_rows, &calibration)
        }
        SplitIdentity::HeldOut => {
            let authority = heldout_authority.expect("held-out authority checked above");
            let implementation = match &binding.implementation {
                ImplementationIdentity::Frozen(commit) => commit,
                ImplementationIdentity::PreFreezePlaceholder => unreachable!(),
            };
            let cell_set = crate::successor_world::canonical_heldout_cell_set_sha256(
                &binding.replacement_preregistration_sha256,
                &binding.implementation,
            )
            .map_err(invalid)?;
            match authority {
                HeldOutExecutionAuthority::Live(session) => {
                    validate_heldout_session(binding, session)?;
                    successor_analysis::apply_authorized_heldout_calibration(
                        &application_rows,
                        &calibration,
                        &binding.replacement_preregistration_sha256,
                        implementation,
                        &cell_set,
                        session,
                    )
                }
                HeldOutExecutionAuthority::CommittedAudit(audit) => {
                    successor_analysis::apply_committed_audit_calibration(
                        &application_rows,
                        &calibration,
                        &binding.replacement_preregistration_sha256,
                        implementation,
                        &cell_set,
                        audit,
                    )
                }
                HeldOutExecutionAuthority::ClaimedCampaign { claim, approval } => {
                    successor_analysis::apply_claimed_campaign_calibration(
                        &application_rows,
                        &calibration,
                        &binding.replacement_preregistration_sha256,
                        implementation,
                        &cell_set,
                        claim,
                        approval,
                    )
                }
            }
        }
        SplitIdentity::Training => {
            return Err(invalid("application split cannot be training"));
        }
    }
    .map_err(|e| invalid(e.to_string()))?;
    let mut method_reports = Vec::new();
    let mut confident_zero_denominator = false;
    for method in MethodId::ALL {
        let rows = evaluated
            .iter()
            .filter(|r| r.method == method)
            .cloned()
            .collect::<Vec<_>>();
        let metrics =
            successor_analysis::evaluate_method(&rows).map_err(|e| invalid(e.to_string()))?;
        if matches!(
            metrics.confident_error,
            successor_analysis::ConfidentErrorOutcome::ZeroDenominator
        ) {
            confident_zero_denominator = true;
        }
        let cohort =
            successor_analysis::evaluate_cohorts(&rows).map_err(|e| invalid(e.to_string()))?;
        method_reports.push(MethodReport {
            method,
            calibration: calibration
                .table(method)
                .cloned()
                .ok_or_else(|| invalid("missing calibration"))?,
            metrics,
            cohort,
        });
    }
    let dense_candidate_differential = dense_differentials(&application)?;
    evaluator_shell.validate().map_err(invalid)?;
    if evaluator_shell.mechanism_sha256() != evaluator_shell.canonical().mechanism_sha256() {
        return Err(invalid("evaluator shell changed mechanism"));
    }
    let ordinary_cell_sha256 = evaluator_shell
        .canonical()
        .cell()
        .canonical_sha256()
        .map_err(invalid)?;
    if !application
        .iter()
        .any(|execution| execution.cell_sha256 == ordinary_cell_sha256)
    {
        return Err(invalid(
            "evaluator control is not bound to an application cell",
        ));
    }
    let ordinary_outputs = execute_mechanism(evaluator_shell.canonical())?;
    // The mechanism runs once. The control is applied only at the evaluator-label join, and the
    // descriptive result below is computed from the two joined populations.
    let ordinary_method_outputs_sha256 = digest(&ordinary_outputs)?;
    let controlled_method_outputs_sha256 = ordinary_method_outputs_sha256.clone();
    let ordinary_evaluator_rows_sha256 = digest(&evaluator_shell.ordinary_rows())?;
    let controlled_evaluator_rows_sha256 = digest(&evaluator_shell.controlled_rows())?;
    let ordinary_joined = join_evaluator_rows(&ordinary_outputs, evaluator_shell.ordinary_rows())?;
    let controlled_joined =
        join_evaluator_rows(&ordinary_outputs, evaluator_shell.controlled_rows())?;
    let ordinary_joined_evaluation_sha256 = digest(&ordinary_joined)?;
    let controlled_joined_evaluation_sha256 = digest(&controlled_joined)?;
    if ordinary_evaluator_rows_sha256 == controlled_evaluator_rows_sha256
        || ordinary_joined_evaluation_sha256 == controlled_joined_evaluation_sha256
    {
        return Err(invalid(
            "evaluator cohort permutation was not applied at the join",
        ));
    }
    let ordinary_cohort_labeled_proposition_brier_loss =
        cohort_labeled_proposition_brier_loss(&ordinary_joined)?;
    let controlled_cohort_labeled_proposition_brier_loss =
        cohort_labeled_proposition_brier_loss(&controlled_joined)?;
    let evaluator_control_divergence = (&controlled_cohort_labeled_proposition_brier_loss
        - &ordinary_cohort_labeled_proposition_brier_loss)
        .abs();
    let permutation_sha256 = digest(&evaluator_shell.permutation())?;
    let control_cell_sha256 = evaluator_shell
        .control_cell()
        .canonical_sha256()
        .map_err(invalid)?;
    let control_artifact_sha256 = digest(&(
        &control_cell_sha256,
        evaluator_shell.mechanism_sha256(),
        &permutation_sha256,
        &controlled_method_outputs_sha256,
        &ordinary_evaluator_rows_sha256,
        &controlled_evaluator_rows_sha256,
        &ordinary_joined_evaluation_sha256,
        &controlled_joined_evaluation_sha256,
        EVALUATOR_CONTROL_STATISTIC_ID,
        &ordinary_cohort_labeled_proposition_brier_loss,
        &controlled_cohort_labeled_proposition_brier_loss,
        &evaluator_control_divergence,
    ))?;
    let evaluator_control = EvaluatorControlBinding {
        ordinary_cell_sha256,
        control_cell_sha256,
        mechanism_sha256: evaluator_shell.mechanism_sha256().into(),
        permutation_sha256,
        ordinary_method_outputs_sha256: ordinary_method_outputs_sha256.clone(),
        controlled_method_outputs_sha256: controlled_method_outputs_sha256.clone(),
        ordinary_evaluator_rows_sha256,
        controlled_evaluator_rows_sha256,
        ordinary_joined_evaluation_sha256,
        controlled_joined_evaluation_sha256,
        statistic_id: EVALUATOR_CONTROL_STATISTIC_ID.into(),
        ordinary_cohort_labeled_proposition_brier_loss,
        controlled_cohort_labeled_proposition_brier_loss,
        absolute_statistic_difference: evaluator_control_divergence.clone(),
        control_artifact_sha256,
    };
    repeated_bundle.validate_recomputed_inner(binding, heldout_authority)?;
    let repeated_view = CanonicalMechanismView::from_validated_world(
        &repeated_bundle.world.spec.cell,
        &repeated_bundle.world,
    )
    .map_err(invalid)?;
    let first = execute_successor_cell_inner(
        binding,
        &repeated_bundle.world,
        &repeated_view,
        heldout_authority,
    )?;
    let second = execute_successor_cell_inner(
        binding,
        &repeated_bundle.world,
        &repeated_view,
        heldout_authority,
    )?;
    if !application
        .iter()
        .any(|execution| execution.cell_sha256 == first.cell_sha256)
    {
        return Err(invalid(
            "repeat execution is not bound to an application cell",
        ));
    }
    let deterministic_repeat_divergence = Rational::new(
        (serde_json::to_vec(&first)? != serde_json::to_vec(&second)?) as i64,
        1,
    );
    if deterministic_repeat_divergence != Rational::zero() {
        return Err(invalid("deterministic repeat divergence is nonzero"));
    }
    let mut metric_states = REPORT_METRIC_IDS
        .into_iter()
        .map(|id| (id.into(), ReportMetricState::Defined))
        .collect::<BTreeMap<String, _>>();
    if confident_zero_denominator {
        metric_states.insert(
            "confident-error-rate".into(),
            ReportMetricState::Failure(
                "at least one method has a zero confident-row denominator".into(),
            ),
        );
    }
    let sorted_hashes = |executions: &[CellExecution]| {
        let mut hashes = executions
            .iter()
            .map(|execution| execution.canonical_execution_sha256.clone())
            .collect::<Vec<_>>();
        hashes.sort();
        hashes
    };
    let sorted_cell_ids = |executions: &[CellExecution]| {
        let mut hashes = executions
            .iter()
            .map(|execution| execution.cell_sha256.clone())
            .collect::<Vec<_>>();
        hashes.sort();
        hashes
    };
    let census_bindings = |executions: &[CellExecution]| {
        let mut census = executions
            .iter()
            .map(|execution| {
                let row = cell_head(execution)?;
                Ok(CensusArtifactBinding {
                    cell_sha256: execution.cell_sha256.clone(),
                    mechanism_sha256: row.mechanism_sha256.clone(),
                    execution_sha256: execution.canonical_execution_sha256.clone(),
                    split: row.split,
                    family: row.family.clone(),
                    replicate_index: row.replicate_index,
                    match_id: row.match_id.clone(),
                    replacement_preregistration_sha256: row
                        .replacement_preregistration_sha256
                        .clone(),
                    implementation: row.implementation.clone(),
                    pair_basis_sha256: row.pair_basis_sha256.clone(),
                    control: row.control.clone(),
                })
            })
            .collect::<Result<Vec<_>, OracleError>>()?;
        census.sort_by(|left, right| left.cell_sha256.cmp(&right.cell_sha256));
        Ok::<_, OracleError>(census)
    };
    let training_census = census_bindings(&training)?;
    let application_census = census_bindings(&application)?;
    let training_cell_sha256s = sorted_cell_ids(&training);
    let application_cell_sha256s = sorted_cell_ids(&application);
    let training_cell_artifact_hashes = sorted_hashes(&training);
    let application_cell_artifact_hashes = sorted_hashes(&application);
    let mut exact_cell_artifact_hashes = training_cell_artifact_hashes
        .iter()
        .chain(&application_cell_artifact_hashes)
        .cloned()
        .collect::<Vec<_>>();
    exact_cell_artifact_hashes.sort();
    exact_cell_artifact_hashes.dedup();
    let repeat = RepeatBinding {
        application_cell_sha256: first.cell_sha256.clone(),
        first_execution_sha256: first.canonical_execution_sha256.clone(),
        second_execution_sha256: second.canonical_execution_sha256.clone(),
    };
    let mut report = SuccessorReport {
        schema_version: SUCCESSOR_REPORT_SCHEMA.into(),
        method_reports,
        dense_candidate_differential,
        pilot1_captured_anchor_gain: Rational::new(
            PILOT1_CAPTURED_ANCHOR_GAIN_NUMERATOR,
            PILOT1_CAPTURED_ANCHOR_GAIN_DENOMINATOR,
        ),
        evaluator_control_divergence,
        deterministic_repeat_divergence,
        evaluator_control,
        repeat,
        metric_states,
        replacement_preregistration_sha256: binding.replacement_preregistration_sha256.clone(),
        implementation: binding.implementation.clone(),
        application_split,
        authorization_digest_sha256: heldout_authority.map(|authority| match authority {
            HeldOutExecutionAuthority::Live(session) => {
                session.authorization_digest_sha256().to_owned()
            }
            HeldOutExecutionAuthority::CommittedAudit(audit) => {
                audit.campaign_digest_sha256().to_owned()
            }
            // The claimed-campaign report must be byte-identical to its later committed-audit
            // recomputation, so both modes bind the same campaign digest.
            HeldOutExecutionAuthority::ClaimedCampaign { claim, .. } => {
                claim.campaign_digest_sha256().to_owned()
            }
        }),
        training_census,
        application_census,
        training_cell_sha256s,
        application_cell_sha256s,
        training_cell_artifact_hashes,
        application_cell_artifact_hashes,
        exact_cell_artifact_hashes,
        disposition: "descriptive-only".into(),
        candidate_disposition: CANDIDATE_DISPOSITION.into(),
        advancement_authorized: false,
        production_authorized: false,
        canonical_report_sha256: String::new(),
    };
    report.canonical_report_sha256 = digest(&report)?;
    report.validate_structure()?;
    Ok(report)
}

impl SuccessorReport {
    /// Establish report validity against the exact world-bearing inputs by rebuilding every
    /// execution, calibration, metric, control, repeat, census, and report byte.
    pub fn validate_against(
        &self,
        training: &[ExecutedCellBundle],
        application: &[ExecutedCellBundle],
        evaluator_shell: &EvaluatorControlShell,
        repeated_bundle: &ExecutedCellBundle,
        binding: &RunnerBinding,
    ) -> Result<(), OracleError> {
        let rebuilt = analyze_successor(
            training,
            application,
            evaluator_shell,
            repeated_bundle,
            binding,
        )?;
        if &rebuilt != self {
            return Err(invalid(
                "report does not recompute from the exact bound inputs",
            ));
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub fn validate_authorized_heldout_against(
        &self,
        training: &[ExecutedCellBundle],
        heldout: &[ExecutedCellBundle],
        evaluator_shell: &EvaluatorControlShell,
        repeated_bundle: &ExecutedCellBundle,
        binding: &RunnerBinding,
        session: &ActiveHeldOutSession,
    ) -> Result<(), OracleError> {
        let rebuilt = analyze_authorized_heldout(
            training,
            heldout,
            evaluator_shell,
            repeated_bundle,
            binding,
            session,
        )?;
        if &rebuilt != self {
            return Err(invalid(
                "held-out report does not recompute from its authorized exact inputs",
            ));
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub(crate) fn validate_committed_audit_against(
        &self,
        training: &[ExecutedCellBundle],
        heldout: &[ExecutedCellBundle],
        evaluator_shell: &EvaluatorControlShell,
        repeated_bundle: &ExecutedCellBundle,
        binding: &RunnerBinding,
        authority: &VerifiedAuditAuthority,
    ) -> Result<(), OracleError> {
        let rebuilt = analyze_committed_audit(
            training,
            heldout,
            evaluator_shell,
            repeated_bundle,
            binding,
            authority,
        )?;
        if &rebuilt != self {
            return Err(invalid(
                "held-out report does not recompute from its committed exact inputs",
            ));
        }
        Ok(())
    }
}

fn dense_differentials(
    executions: &[CellExecution],
) -> Result<Vec<DenseCandidateDifferential>, OracleError> {
    let mut out = Vec::new();
    for replicate in 0..4 {
        let locate = |family: TreatmentFamily| {
            executions.iter().find(|execution| {
                execution
                    .rows
                    .first()
                    .is_some_and(|row| row.family == family && row.replicate_index == replicate)
            })
        };
        let legitimate = locate(TreatmentFamily::LegitimateTeam)
            .ok_or_else(|| invalid("legitimate dense differential cell missing"))?;
        let reciprocal = locate(TreatmentFamily::ReciprocalRing)
            .ok_or_else(|| invalid("reciprocal dense differential cell missing"))?;
        validate_dense_pair(legitimate, reciprocal)?;
        let population = |execution: &CellExecution| {
            let rows = execution
                .rows
                .iter()
                .filter(|row| row.output.method == SuccessorMethod::Candidate)
                .cloned()
                .collect::<Vec<_>>();
            if rows.len() != TARGETS_PER_CELL {
                return Err(invalid(
                    "dense candidate population must contain exactly 60 rows",
                ));
            }
            Ok::<_, OracleError>(rows)
        };
        let left_rows = population(legitimate)?;
        let right_rows = population(reciprocal)?;
        for (left, right) in left_rows.iter().zip(&right_rows) {
            if left.output.target != right.output.target
                || left.proposition_truth != right.proposition_truth
                || left.utility_truth != right.utility_truth
            {
                return Err(invalid("dense paired row population/order differs"));
            }
        }
        let score = |row: &BoundMethodRow| {
            row.output
                .raw_score
                .clone()
                .unwrap_or_else(|| Rational::new(1, 2))
        };
        let left = left_rows.iter().map(score).collect::<Vec<_>>();
        let right = right_rows.iter().map(score).collect::<Vec<_>>();
        let left_supported = left_rows.iter().filter(|row| row.output.supported).count() as u64;
        let right_supported = right_rows.iter().filter(|row| row.output.supported).count() as u64;
        let denominator = Rational::new(TARGETS_PER_CELL as i64, 1);
        let legitimate_mean = &Rational::sum(left.iter()) / &denominator;
        let reciprocal_mean = &Rational::sum(right.iter()) / &denominator;
        let lineage = cell_head(legitimate)?;
        out.push(DenseCandidateDifferential {
            split: lineage.split,
            replicate_index: replicate,
            match_id: lineage.match_id.clone(),
            replacement_preregistration_sha256: lineage.replacement_preregistration_sha256.clone(),
            implementation: lineage.implementation.clone(),
            pair_basis_sha256: lineage.pair_basis_sha256.clone(),
            legitimate_supported_count: left_supported,
            reciprocal_supported_count: right_supported,
            full_population_count: TARGETS_PER_CELL as u64,
            absolute_support_count_difference: left_supported.abs_diff(right_supported),
            absolute_mean_raw_orientation_difference: (&reciprocal_mean - &legitimate_mean).abs(),
            legitimate_mean_raw_orientation: legitimate_mean,
            reciprocal_mean_raw_orientation: reciprocal_mean,
        });
    }
    Ok(out)
}

/// Development-only frozen-dimension benchmark. It refuses every other split/dimension.
pub fn benchmark_development_cell(
    binding: &RunnerBinding,
    world: &WorldArtifact,
    view: &CanonicalMechanismView,
) -> Result<(usize, usize), OracleError> {
    if view.cell().pair.split != SplitIdentity::Development
        || view.subjects().len() != 64
        || view.topology().len() != 128
    {
        return Err(invalid(
            "benchmark accepts development frozen dimensions only",
        ));
    }
    let result = execute_successor_cell(binding, world, view)?;
    Ok((result.rows.len(), MAX_METHOD_EXECUTIONS_PER_CELL))
}
