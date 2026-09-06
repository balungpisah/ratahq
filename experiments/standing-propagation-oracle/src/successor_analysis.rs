//! Exact, descriptive-only analysis primitives for the standing successor experiment.
//!
//! This module deliberately knows nothing about world generation or method execution.  A runner
//! must first bind method outputs to the canonical target population, then fit calibration on
//! training rows and apply the frozen tables to a non-training split.

use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

use serde::{Deserialize, Serialize};

use crate::rational::Rational;
use crate::successor_authority::ActiveHeldOutSession;
use crate::successor_v6_custody::{VerifiedApproval, VerifiedAuditAuthority, VerifiedClaim};

pub const CANDIDATE_METHOD_ID: &str = "ContextualTypedLipschiTrust-Exp-1";
pub const CALIBRATION_BIN_COUNT: usize = 4;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnalysisError(pub String);

impl fmt::Display for AnalysisError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for AnalysisError {}

fn invalid(message: impl Into<String>) -> AnalysisError {
    AnalysisError(message.into())
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AnalysisSplit {
    Training,
    Development,
    HeldOut,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum MethodId {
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

impl MethodId {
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

    pub const fn id(self) -> &'static str {
        match self {
            Self::NoPropagation => "NoPropagation",
            Self::ZeroStart => "ZeroStart",
            Self::DirectEvidenceOnly => "DirectEvidenceOnly",
            Self::BayesianDirect => "BayesianDirect",
            Self::NoPropagationEvidenceSummary => "NoPropagationEvidenceSummary",
            Self::SimpleEligibleAggregate => "SimpleEligibleAggregate",
            Self::PlainPprEigenTrust => "PlainPPR-EigenTrust",
            Self::BoundedDepthPath => "BoundedDepthPath",
            Self::Candidate => CANDIDATE_METHOD_ID,
        }
    }

    pub const fn availability_rule(self) -> AvailabilityRule {
        match self {
            Self::NoPropagation | Self::NoPropagationEvidenceSummary => AvailabilityRule::Never,
            Self::ZeroStart => AvailabilityRule::Always,
            Self::DirectEvidenceOnly | Self::BayesianDirect => AvailabilityRule::FocalEvidence,
            Self::SimpleEligibleAggregate
            | Self::PlainPprEigenTrust
            | Self::BoundedDepthPath
            | Self::Candidate => AvailabilityRule::AffirmativeAnchorReachability,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AvailabilityRule {
    Never,
    Always,
    FocalEvidence,
    AffirmativeAnchorReachability,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AvailabilityEvidence {
    pub focal_evidence: bool,
    pub affirmative_anchor_reachable: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CellIdentity {
    pub split: AnalysisSplit,
    pub family: String,
    pub replicate: u32,
    pub match_id: String,
    pub cell_id: String,
}

impl CellIdentity {
    fn validate(&self) -> Result<(), AnalysisError> {
        if self.family.trim().is_empty()
            || self.match_id.trim().is_empty()
            || self.cell_id.trim().is_empty()
        {
            return Err(invalid(
                "cell family, match_id and cell_id must be nonempty",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PopulationInput {
    pub cell: CellIdentity,
    pub nodes: Vec<String>,
    pub anchors: Vec<String>,
    pub proposition_truth: BTreeMap<String, bool>,
    pub utility_truth: BTreeMap<String, bool>,
    pub marginalized_cohort: BTreeSet<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisUnit {
    pub cell: CellIdentity,
    pub target: String,
    pub focal: String,
    pub proposition_truth: bool,
    pub utility_truth: bool,
    pub marginalized_cohort: bool,
    pub noncohort: bool,
}

/// Produces exactly one ordered unit per non-anchor target.  Input ordering has no effect.
pub fn canonical_population(input: &PopulationInput) -> Result<Vec<AnalysisUnit>, AnalysisError> {
    input.cell.validate()?;
    let nodes = canonical_nonempty_set(&input.nodes, "node")?;
    let anchors = canonical_nonempty_set(&input.anchors, "anchor")?;
    if anchors.is_empty() {
        return Err(invalid("at least one anchor is required"));
    }
    if !anchors.is_subset(&nodes) {
        return Err(invalid("every anchor must be a known node"));
    }
    let targets = nodes.difference(&anchors).cloned().collect::<BTreeSet<_>>();
    if targets.is_empty() {
        return Err(invalid(
            "analysis population must contain a non-anchor target",
        ));
    }
    if input
        .proposition_truth
        .keys()
        .cloned()
        .collect::<BTreeSet<_>>()
        != targets
        || input.utility_truth.keys().cloned().collect::<BTreeSet<_>>() != targets
    {
        return Err(invalid(
            "truth maps must bind exactly the non-anchor target set",
        ));
    }
    if !input.marginalized_cohort.is_subset(&targets) {
        return Err(invalid(
            "marginalized cohort must be a subset of non-anchor targets",
        ));
    }
    let focal = anchors
        .iter()
        .next()
        .expect("nonempty checked above")
        .clone();
    targets
        .into_iter()
        .map(|target| {
            let marginalized_cohort = input.marginalized_cohort.contains(&target);
            Ok(AnalysisUnit {
                cell: input.cell.clone(),
                proposition_truth: *input
                    .proposition_truth
                    .get(&target)
                    .ok_or_else(|| invalid("missing proposition truth"))?,
                utility_truth: *input
                    .utility_truth
                    .get(&target)
                    .ok_or_else(|| invalid("missing utility truth"))?,
                target,
                focal: focal.clone(),
                marginalized_cohort,
                noncohort: !marginalized_cohort,
            })
        })
        .collect()
}

fn canonical_nonempty_set(
    values: &[String],
    label: &str,
) -> Result<BTreeSet<String>, AnalysisError> {
    if values.iter().any(|value| value.trim().is_empty()) {
        return Err(invalid(format!("{label} identifiers must be nonempty")));
    }
    let set = values.iter().cloned().collect::<BTreeSet<_>>();
    if set.len() != values.len() {
        return Err(invalid(format!("{label} identifiers must be unique")));
    }
    Ok(set)
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RawAnalysisRow {
    pub cell: CellIdentity,
    pub method: MethodId,
    pub target: String,
    pub focal: String,
    pub raw_score: Option<Rational>,
    pub supported: bool,
    pub availability_evidence: AvailabilityEvidence,
    pub proposition_truth: bool,
    pub utility_truth: bool,
    pub marginalized_cohort: bool,
    pub noncohort: bool,
}

impl RawAnalysisRow {
    pub fn bind(
        unit: &AnalysisUnit,
        method: MethodId,
        raw_score: Option<Rational>,
        evidence: AvailabilityEvidence,
    ) -> Result<Self, AnalysisError> {
        validate_unit(unit)?;
        let supported = match method.availability_rule() {
            AvailabilityRule::Never => false,
            AvailabilityRule::Always => true,
            AvailabilityRule::FocalEvidence => evidence.focal_evidence,
            AvailabilityRule::AffirmativeAnchorReachability => {
                evidence.affirmative_anchor_reachable
            }
        };
        if raw_score.is_some() != supported {
            return Err(invalid(
                "raw score must be present exactly when the method is supported",
            ));
        }
        if let Some(score) = &raw_score
            && !score.checked_unit_interval()
        {
            return Err(invalid("supported raw score must be in the unit interval"));
        }
        if method == MethodId::ZeroStart && raw_score.as_ref() != Some(&Rational::zero()) {
            return Err(invalid(
                "ZeroStart must emit its supported raw score as exact zero",
            ));
        }
        Ok(Self {
            cell: unit.cell.clone(),
            method,
            target: unit.target.clone(),
            focal: unit.focal.clone(),
            raw_score,
            supported,
            availability_evidence: evidence,
            proposition_truth: unit.proposition_truth,
            utility_truth: unit.utility_truth,
            marginalized_cohort: unit.marginalized_cohort,
            noncohort: unit.noncohort,
        })
    }
}

fn validate_unit(unit: &AnalysisUnit) -> Result<(), AnalysisError> {
    unit.cell.validate()?;
    if unit.target.trim().is_empty() || unit.focal.trim().is_empty() || unit.target == unit.focal {
        return Err(invalid(
            "analysis target and distinct focal must be nonempty",
        ));
    }
    if unit.marginalized_cohort == unit.noncohort {
        return Err(invalid(
            "marginalized and noncohort flags must be exact complements",
        ));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CalibrationBin {
    ZeroToQuarter,
    QuarterToHalf,
    HalfToThreeQuarters,
    ThreeQuartersToOne,
}

impl CalibrationBin {
    pub const ALL: [Self; 4] = [
        Self::ZeroToQuarter,
        Self::QuarterToHalf,
        Self::HalfToThreeQuarters,
        Self::ThreeQuartersToOne,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::ZeroToQuarter => 0,
            Self::QuarterToHalf => 1,
            Self::HalfToThreeQuarters => 2,
            Self::ThreeQuartersToOne => 3,
        }
    }

    pub fn for_score(score: &Rational) -> Result<Self, AnalysisError> {
        if !score.checked_unit_interval() {
            return Err(invalid("calibration score must be in the unit interval"));
        }
        if score < &Rational::new(1, 4) {
            Ok(Self::ZeroToQuarter)
        } else if score < &Rational::new(1, 2) {
            Ok(Self::QuarterToHalf)
        } else if score < &Rational::new(3, 4) {
            Ok(Self::HalfToThreeQuarters)
        } else {
            Ok(Self::ThreeQuartersToOne)
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BinCalibration {
    pub bin: CalibrationBin,
    pub positives: u64,
    pub count: u64,
    pub probability: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MethodCalibration {
    pub method: MethodId,
    pub bins: [BinCalibration; CALIBRATION_BIN_COUNT],
    pub training_row_count: u64,
    pub supported_training_row_count: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CalibrationSet {
    tables: BTreeMap<MethodId, MethodCalibration>,
}

impl CalibrationSet {
    pub fn table(&self, method: MethodId) -> Option<&MethodCalibration> {
        self.tables.get(&method)
    }

    pub fn methods(&self) -> impl Iterator<Item = MethodId> + '_ {
        self.tables.keys().copied()
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub(crate) fn empty_for_liveness_test() -> Self {
        Self {
            tables: BTreeMap::new(),
        }
    }
}

/// Fits independent fixed-bin Beta(1,1) tables. Only supported training outputs contribute.
pub fn fit_training_calibration(rows: &[RawAnalysisRow]) -> Result<CalibrationSet, AnalysisError> {
    if rows.is_empty() {
        return Err(invalid(
            "calibration fit requires at least one training row",
        ));
    }
    validate_raw_rows(rows)?;
    if rows
        .iter()
        .any(|row| row.cell.split != AnalysisSplit::Training)
    {
        return Err(invalid("calibration may be fitted from training rows only"));
    }
    let mut grouped = BTreeMap::<MethodId, Vec<&RawAnalysisRow>>::new();
    for row in rows {
        grouped.entry(row.method).or_default().push(row);
    }
    let tables = grouped
        .into_iter()
        .map(|(method, method_rows)| {
            let mut positives = [0_u64; CALIBRATION_BIN_COUNT];
            let mut counts = [0_u64; CALIBRATION_BIN_COUNT];
            for row in &method_rows {
                if let Some(score) = &row.raw_score {
                    let index = CalibrationBin::for_score(score)?.index();
                    counts[index] = counts[index]
                        .checked_add(1)
                        .ok_or_else(|| invalid("calibration count overflow"))?;
                    if row.proposition_truth {
                        positives[index] = positives[index]
                            .checked_add(1)
                            .ok_or_else(|| invalid("calibration positive count overflow"))?;
                    }
                }
            }
            let bins = std::array::from_fn(|index| {
                let count = counts[index];
                let positive = positives[index];
                BinCalibration {
                    bin: CalibrationBin::ALL[index],
                    positives: positive,
                    count,
                    probability: Rational::new((positive + 1) as i64, (count + 2) as i64),
                }
            });
            Ok((
                method,
                MethodCalibration {
                    method,
                    bins,
                    training_row_count: method_rows.len() as u64,
                    supported_training_row_count: counts.iter().sum(),
                },
            ))
        })
        .collect::<Result<BTreeMap<_, _>, AnalysisError>>()?;
    Ok(CalibrationSet { tables })
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluatedRow {
    pub cell: CellIdentity,
    pub method: MethodId,
    pub target: String,
    pub focal: String,
    pub raw_score: Option<Rational>,
    pub supported: bool,
    pub event_probability: Rational,
    pub proposition_truth: bool,
    pub utility_truth: bool,
    pub marginalized_cohort: bool,
    pub noncohort: bool,
}

/// Internal primitive for applying frozen tables. Held-out callers must sit behind the consumed
/// execution-permit boundary; public callers receive the development-only wrapper below.
pub(crate) fn apply_frozen_calibration(
    rows: &[RawAnalysisRow],
    calibration: &CalibrationSet,
) -> Result<Vec<EvaluatedRow>, AnalysisError> {
    if rows.is_empty() {
        return Err(invalid("calibration application requires nonempty rows"));
    }
    validate_raw_rows(rows)?;
    if rows
        .iter()
        .any(|row| row.cell.split == AnalysisSplit::Training)
    {
        return Err(invalid(
            "frozen calibration application accepts nontraining rows only",
        ));
    }
    rows.iter()
        .map(|row| {
            let table = calibration.table(row.method).ok_or_else(|| {
                invalid(format!(
                    "missing frozen calibration table for {}",
                    row.method.id()
                ))
            })?;
            let event_probability = match &row.raw_score {
                Some(score) => table.bins[CalibrationBin::for_score(score)?.index()]
                    .probability
                    .clone(),
                None => Rational::new(1, 2),
            };
            Ok(EvaluatedRow {
                cell: row.cell.clone(),
                method: row.method,
                target: row.target.clone(),
                focal: row.focal.clone(),
                raw_score: row.raw_score.clone(),
                supported: row.supported,
                event_probability,
                proposition_truth: row.proposition_truth,
                utility_truth: row.utility_truth,
                marginalized_cohort: row.marginalized_cohort,
                noncohort: row.noncohort,
            })
        })
        .collect()
}

/// Applies already-fitted tables to development rows only, with no refit or held-out path.
pub fn apply_development_calibration(
    rows: &[RawAnalysisRow],
    calibration: &CalibrationSet,
) -> Result<Vec<EvaluatedRow>, AnalysisError> {
    if rows
        .iter()
        .any(|row| row.cell.split != AnalysisSplit::Development)
    {
        return Err(invalid(
            "public calibration application accepts development rows only",
        ));
    }
    apply_frozen_calibration(rows, calibration)
}

/// Public held-out calibration seam guarded by the already authenticated, durably consumed run
/// capability and the exact frozen identity triple.
pub fn apply_authorized_heldout_calibration(
    rows: &[RawAnalysisRow],
    calibration: &CalibrationSet,
    preregistration_fixture_sha256: &str,
    frozen_implementation_commit: &str,
    canonical_heldout_cell_set_sha256: &str,
    session: &ActiveHeldOutSession,
) -> Result<Vec<EvaluatedRow>, AnalysisError> {
    if rows
        .iter()
        .any(|row| row.cell.split != AnalysisSplit::HeldOut)
        || !session.authorizes_world(
            preregistration_fixture_sha256,
            frozen_implementation_commit,
            canonical_heldout_cell_set_sha256,
            session.seed_commitment_sha256(),
        )
    {
        return Err(invalid(
            "held-out calibration requires the exact consumed authorization capability",
        ));
    }
    apply_frozen_calibration(rows, calibration)
}

/// Replays frozen calibration only for rows inside an already committed audit payload.
/// The historical authority cannot derive worlds or authorize a new run.
pub fn apply_committed_audit_calibration(
    rows: &[RawAnalysisRow],
    calibration: &CalibrationSet,
    preregistration_fixture_sha256: &str,
    frozen_implementation_commit: &str,
    canonical_heldout_cell_set_sha256: &str,
    authority: &VerifiedAuditAuthority,
) -> Result<Vec<EvaluatedRow>, AnalysisError> {
    let lineage = authority.lineage();
    if rows
        .iter()
        .any(|row| row.cell.split != AnalysisSplit::HeldOut)
        || preregistration_fixture_sha256 != lineage.preregistration_fixture_sha256()
        || frozen_implementation_commit != lineage.frozen_implementation_commit()
        || canonical_heldout_cell_set_sha256 != lineage.canonical_heldout_cell_set_sha256()
    {
        return Err(invalid(
            "held-out audit calibration requires the exact committed lineage",
        ));
    }
    apply_frozen_calibration(rows, calibration)
}

/// Replays frozen calibration inside one live verified v6 claim window. The approved lineage,
/// never the caller, supplies every binding identity.
pub fn apply_claimed_campaign_calibration(
    rows: &[RawAnalysisRow],
    calibration: &CalibrationSet,
    preregistration_fixture_sha256: &str,
    frozen_implementation_commit: &str,
    canonical_heldout_cell_set_sha256: &str,
    claim: &VerifiedClaim,
    approval: &VerifiedApproval,
) -> Result<Vec<EvaluatedRow>, AnalysisError> {
    claim
        .ensure_currently_live()
        .map_err(|error| invalid(error.to_string()))?;
    let lineage = approval.lineage();
    if rows
        .iter()
        .any(|row| row.cell.split != AnalysisSplit::HeldOut)
        || claim.campaign_digest_sha256() != approval.campaign_digest_sha256()
        || preregistration_fixture_sha256 != lineage.preregistration_fixture_sha256()
        || frozen_implementation_commit != lineage.frozen_implementation_commit()
        || canonical_heldout_cell_set_sha256 != lineage.canonical_heldout_cell_set_sha256()
    {
        return Err(invalid(
            "held-out claimed-campaign calibration requires the exact approved lineage",
        ));
    }
    apply_frozen_calibration(rows, calibration)
}

fn validate_raw_rows(rows: &[RawAnalysisRow]) -> Result<(), AnalysisError> {
    let mut keys = BTreeSet::new();
    for row in rows {
        row.cell.validate()?;
        if row.target.trim().is_empty() || row.focal.trim().is_empty() || row.target == row.focal {
            return Err(invalid(
                "raw row target and distinct focal must be nonempty",
            ));
        }
        if row.marginalized_cohort == row.noncohort {
            return Err(invalid("raw row cohort flags must be exact complements"));
        }
        if row.raw_score.is_some() != row.supported {
            return Err(invalid("raw score and supported flag disagree"));
        }
        let expected_support = match row.method.availability_rule() {
            AvailabilityRule::Never => false,
            AvailabilityRule::Always => true,
            AvailabilityRule::FocalEvidence => row.availability_evidence.focal_evidence,
            AvailabilityRule::AffirmativeAnchorReachability => {
                row.availability_evidence.affirmative_anchor_reachable
            }
        };
        if row.supported != expected_support {
            return Err(invalid("raw row violates the method availability rule"));
        }
        if let Some(score) = &row.raw_score
            && !score.checked_unit_interval()
        {
            return Err(invalid("raw score must be in the unit interval"));
        }
        if row.method == MethodId::ZeroStart && row.raw_score.as_ref() != Some(&Rational::zero()) {
            return Err(invalid("ZeroStart raw row must contain exact zero"));
        }
        if !keys.insert((row.cell.clone(), row.method, row.target.clone())) {
            return Err(invalid("duplicate cell/method/target analysis row"));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Estimand {
    PropositionTruth,
    UtilityTruth,
    SupportedOutput,
    PropositionCalibration,
    MarginalizedVsNoncohort,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MetricDirection {
    LowerIsBetter,
    HigherIsBetter,
    DescriptiveDelta,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DescriptiveOnly;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MetricDefinition {
    pub id: &'static str,
    pub estimand: Estimand,
    pub denominator: &'static str,
    pub direction: MetricDirection,
    pub threshold: DescriptiveOnly,
}

pub const REPLACEMENT_METRIC_DEFINITIONS: [MetricDefinition; 6] = [
    MetricDefinition {
        id: "exact-proposition-brier-loss",
        estimand: Estimand::PropositionTruth,
        denominator: "all-target-rows",
        direction: MetricDirection::LowerIsBetter,
        threshold: DescriptiveOnly,
    },
    MetricDefinition {
        id: "exact-utility-brier-loss",
        estimand: Estimand::UtilityTruth,
        denominator: "all-target-rows",
        direction: MetricDirection::LowerIsBetter,
        threshold: DescriptiveOnly,
    },
    MetricDefinition {
        id: "coverage-rate",
        estimand: Estimand::SupportedOutput,
        denominator: "all-target-rows",
        direction: MetricDirection::HigherIsBetter,
        threshold: DescriptiveOnly,
    },
    MetricDefinition {
        id: "four-bin-exact-ece",
        estimand: Estimand::PropositionCalibration,
        denominator: "all-target-rows",
        direction: MetricDirection::LowerIsBetter,
        threshold: DescriptiveOnly,
    },
    MetricDefinition {
        id: "confident-error-rate",
        estimand: Estimand::PropositionTruth,
        denominator: "confident-target-rows",
        direction: MetricDirection::LowerIsBetter,
        threshold: DescriptiveOnly,
    },
    MetricDefinition {
        id: "affected-party-defined-marginalized-cohort-delta",
        estimand: Estimand::MarginalizedVsNoncohort,
        denominator: "each-explicit-cohort-population",
        direction: MetricDirection::DescriptiveDelta,
        threshold: DescriptiveOnly,
    },
];

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExactRate {
    pub numerator: Rational,
    pub denominator: u64,
    pub value: Rational,
}

fn exact_rate(
    numerator: Rational,
    denominator: usize,
    metric: &str,
) -> Result<ExactRate, AnalysisError> {
    if denominator == 0 {
        return Err(invalid(format!("{metric} has a zero denominator")));
    }
    let denominator_u64 =
        u64::try_from(denominator).map_err(|_| invalid("metric denominator overflow"))?;
    let value = &numerator / &Rational::new(denominator_u64 as i64, 1);
    Ok(ExactRate {
        numerator,
        denominator: denominator_u64,
        value,
    })
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case", tag = "state", content = "rate")]
pub enum ConfidentErrorOutcome {
    Defined(ExactRate),
    ZeroDenominator,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EceBin {
    pub bin: CalibrationBin,
    pub count: u64,
    pub mean_probability: Option<Rational>,
    pub mean_truth: Option<Rational>,
    pub weighted_error: Rational,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MethodMetrics {
    pub method: MethodId,
    pub proposition_brier: ExactRate,
    pub utility_brier: ExactRate,
    pub coverage: ExactRate,
    pub ece: ExactRate,
    pub ece_bins: [EceBin; CALIBRATION_BIN_COUNT],
    pub confident_error: ConfidentErrorOutcome,
}

pub fn evaluate_method(rows: &[EvaluatedRow]) -> Result<MethodMetrics, AnalysisError> {
    if rows.is_empty() {
        return Err(invalid("method metrics require a nonempty population"));
    }
    let method = rows[0].method;
    validate_evaluated_rows(rows, Some(method))?;
    let proposition_loss = Rational::sum(
        rows.iter()
            .map(|row| squared_error(&row.event_probability, row.proposition_truth))
            .collect::<Vec<_>>()
            .iter(),
    );
    let utility_loss = Rational::sum(
        rows.iter()
            .map(|row| squared_error(&row.event_probability, row.utility_truth))
            .collect::<Vec<_>>()
            .iter(),
    );
    let supported = rows.iter().filter(|row| row.supported).count();
    let proposition_brier = exact_rate(proposition_loss, rows.len(), "proposition Brier")?;
    let utility_brier = exact_rate(utility_loss, rows.len(), "utility Brier")?;
    let coverage = exact_rate(Rational::new(supported as i64, 1), rows.len(), "coverage")?;
    let (ece, ece_bins) = exact_ece(rows)?;
    let confident_error = confident_error(rows)?;
    Ok(MethodMetrics {
        method,
        proposition_brier,
        utility_brier,
        coverage,
        ece,
        ece_bins,
        confident_error,
    })
}

fn squared_error(probability: &Rational, truth: bool) -> Rational {
    let truth = if truth {
        Rational::one()
    } else {
        Rational::zero()
    };
    let error = probability - &truth;
    &error * &error
}

fn exact_ece(rows: &[EvaluatedRow]) -> Result<(ExactRate, [EceBin; 4]), AnalysisError> {
    let bins = std::array::from_fn(|index| {
        let bin = CalibrationBin::ALL[index];
        let members = rows
            .iter()
            .filter(|row| CalibrationBin::for_score(&row.event_probability).ok() == Some(bin))
            .collect::<Vec<_>>();
        if members.is_empty() {
            EceBin {
                bin,
                count: 0,
                mean_probability: None,
                mean_truth: None,
                weighted_error: Rational::zero(),
            }
        } else {
            let count = members.len();
            let denominator = Rational::new(count as i64, 1);
            let probability_sum = Rational::sum(members.iter().map(|row| &row.event_probability));
            let truth_count = members.iter().filter(|row| row.proposition_truth).count();
            let mean_probability = &probability_sum / &denominator;
            let mean_truth = Rational::new(truth_count as i64, count as i64);
            let weighted_error =
                &(&mean_probability - &mean_truth).abs() * &Rational::new(count as i64, 1);
            EceBin {
                bin,
                count: count as u64,
                mean_probability: Some(mean_probability),
                mean_truth: Some(mean_truth),
                weighted_error,
            }
        }
    });
    let numerator = Rational::sum(bins.iter().map(|bin| &bin.weighted_error));
    Ok((exact_rate(numerator, rows.len(), "ECE")?, bins))
}

pub fn is_confident_error(row: &EvaluatedRow) -> bool {
    (row.event_probability <= Rational::new(1, 4) && row.proposition_truth)
        || (row.event_probability >= Rational::new(3, 4) && !row.proposition_truth)
}

fn confident_error(rows: &[EvaluatedRow]) -> Result<ConfidentErrorOutcome, AnalysisError> {
    let confident = rows
        .iter()
        .filter(|row| {
            row.event_probability <= Rational::new(1, 4)
                || row.event_probability >= Rational::new(3, 4)
        })
        .collect::<Vec<_>>();
    if confident.is_empty() {
        return Ok(ConfidentErrorOutcome::ZeroDenominator);
    }
    let errors = confident
        .iter()
        .filter(|row| is_confident_error(row))
        .count();
    Ok(ConfidentErrorOutcome::Defined(exact_rate(
        Rational::new(errors as i64, 1),
        confident.len(),
        "confident error",
    )?))
}

fn validate_evaluated_rows(
    rows: &[EvaluatedRow],
    required_method: Option<MethodId>,
) -> Result<(), AnalysisError> {
    let mut keys = BTreeSet::new();
    for row in rows {
        row.cell.validate()?;
        if required_method.is_some_and(|method| row.method != method) {
            return Err(invalid("metric population mixes methods"));
        }
        if row.target.trim().is_empty() || row.focal.trim().is_empty() || row.target == row.focal {
            return Err(invalid("invalid evaluated target/focal identity"));
        }
        if !row.event_probability.checked_unit_interval() {
            return Err(invalid("event probability must be in the unit interval"));
        }
        if row.raw_score.is_some() != row.supported {
            return Err(invalid("evaluated support and raw score disagree"));
        }
        if row.marginalized_cohort == row.noncohort {
            return Err(invalid("evaluated cohort flags must be exact complements"));
        }
        if !keys.insert((row.cell.clone(), row.method, row.target.clone())) {
            return Err(invalid("duplicate evaluated cell/method/target row"));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GroupMetrics {
    pub proposition_brier: ExactRate,
    pub coverage: ExactRate,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CohortMetrics {
    pub method: MethodId,
    pub marginalized: GroupMetrics,
    pub noncohort: GroupMetrics,
    pub marginalized_minus_noncohort_brier: Rational,
    pub marginalized_minus_noncohort_coverage: Rational,
}

pub fn evaluate_cohorts(rows: &[EvaluatedRow]) -> Result<CohortMetrics, AnalysisError> {
    if rows.is_empty() {
        return Err(invalid("cohort metrics require rows"));
    }
    validate_evaluated_rows(rows, Some(rows[0].method))?;
    let marginalized = group_metrics(
        rows.iter().filter(|row| row.marginalized_cohort).collect(),
        "marginalized cohort",
    )?;
    let noncohort = group_metrics(
        rows.iter().filter(|row| row.noncohort).collect(),
        "noncohort control",
    )?;
    Ok(CohortMetrics {
        method: rows[0].method,
        marginalized_minus_noncohort_brier: &marginalized.proposition_brier.value
            - &noncohort.proposition_brier.value,
        marginalized_minus_noncohort_coverage: &marginalized.coverage.value
            - &noncohort.coverage.value,
        marginalized,
        noncohort,
    })
}

fn group_metrics(rows: Vec<&EvaluatedRow>, name: &str) -> Result<GroupMetrics, AnalysisError> {
    if rows.is_empty() {
        return Err(invalid(format!("{name} has a zero denominator")));
    }
    let loss = Rational::sum(
        rows.iter()
            .map(|row| squared_error(&row.event_probability, row.proposition_truth))
            .collect::<Vec<_>>()
            .iter(),
    );
    let supported = rows.iter().filter(|row| row.supported).count();
    Ok(GroupMetrics {
        proposition_brier: exact_rate(loss, rows.len(), &format!("{name} Brier"))?,
        coverage: exact_rate(
            Rational::new(supported as i64, 1),
            rows.len(),
            &format!("{name} coverage"),
        )?,
    })
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CohortMethodDelta {
    pub candidate: MethodId,
    pub reference: MethodId,
    pub marginalized_brier_delta: Rational,
    pub marginalized_coverage_delta: Rational,
    pub noncohort_brier_delta: Rational,
    pub noncohort_coverage_delta: Rational,
}

pub fn compare_cohort_metrics(
    candidate: &CohortMetrics,
    reference: &CohortMetrics,
) -> Result<CohortMethodDelta, AnalysisError> {
    if candidate.method != MethodId::Candidate {
        return Err(invalid(
            "cohort comparison candidate must use the stable candidate method",
        ));
    }
    if reference.method == MethodId::Candidate {
        return Err(invalid("cohort comparison reference must be noncandidate"));
    }
    if candidate.marginalized.proposition_brier.denominator
        != reference.marginalized.proposition_brier.denominator
        || candidate.noncohort.proposition_brier.denominator
            != reference.noncohort.proposition_brier.denominator
    {
        return Err(invalid(
            "cohort comparison requires matched cohort/control denominators",
        ));
    }
    Ok(CohortMethodDelta {
        candidate: candidate.method,
        reference: reference.method,
        marginalized_brier_delta: &candidate.marginalized.proposition_brier.value
            - &reference.marginalized.proposition_brier.value,
        marginalized_coverage_delta: &candidate.marginalized.coverage.value
            - &reference.marginalized.coverage.value,
        noncohort_brier_delta: &candidate.noncohort.proposition_brier.value
            - &reference.noncohort.proposition_brier.value,
        noncohort_coverage_delta: &candidate.noncohort.coverage.value
            - &reference.noncohort.coverage.value,
    })
}

/// Compares candidate and reference only after proving identical target/cohort populations.
pub fn compare_matched_cohorts(
    candidate_rows: &[EvaluatedRow],
    reference_rows: &[EvaluatedRow],
) -> Result<CohortMethodDelta, AnalysisError> {
    if candidate_rows.is_empty() || reference_rows.is_empty() {
        return Err(invalid(
            "matched cohort comparison requires both method populations",
        ));
    }
    validate_evaluated_rows(candidate_rows, Some(MethodId::Candidate))?;
    let reference_method = reference_rows[0].method;
    if reference_method == MethodId::Candidate {
        return Err(invalid("matched cohort reference must be noncandidate"));
    }
    validate_evaluated_rows(reference_rows, Some(reference_method))?;

    let identity = |row: &EvaluatedRow| {
        (
            row.cell.clone(),
            row.target.clone(),
            row.focal.clone(),
            row.proposition_truth,
            row.utility_truth,
            row.marginalized_cohort,
            row.noncohort,
        )
    };
    let candidate_population = candidate_rows.iter().map(identity).collect::<BTreeSet<_>>();
    let reference_population = reference_rows.iter().map(identity).collect::<BTreeSet<_>>();
    if candidate_population != reference_population {
        return Err(invalid(
            "candidate/reference cohort comparison requires an identical cell/target/control population",
        ));
    }
    let candidate = evaluate_cohorts(candidate_rows)?;
    let reference = evaluate_cohorts(reference_rows)?;
    compare_cohort_metrics(&candidate, &reference)
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AnalysisDisposition {
    DescriptiveOnly,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisOutcome {
    pub disposition: AnalysisDisposition,
    pub metrics: Vec<MethodMetrics>,
}

impl AnalysisOutcome {
    pub fn descriptive(metrics: Vec<MethodMetrics>) -> Result<Self, AnalysisError> {
        if metrics.is_empty() {
            return Err(invalid("descriptive outcome requires metrics"));
        }
        Ok(Self {
            disposition: AnalysisDisposition::DescriptiveOnly,
            metrics,
        })
    }

    pub const fn advancement_authorized(&self) -> bool {
        false
    }
    pub const fn production_authorized(&self) -> bool {
        false
    }
}
