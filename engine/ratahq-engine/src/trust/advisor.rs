//! PII-free health snapshots, parameter-tuning proposals, and deterministic shadow-diff evaluation.
//!
//! This module provides the offline analysis and governance-proposal boundary so a scheduled LLM
//! or automated analyst can evaluate fairness and attack resistance without ever observing raw
//! member identifiers or mutating live parameters.
//!
//! Every numeric computation uses exact [`Rational`] or certified [`Interval64`] arithmetic and
//! deterministic `BTreeMap`/`BTreeSet` ordering. No floating-point arithmetic is used anywhere.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    error::TrustError,
    rational::Rational,
    trust::{
        graph::{AreaGraph, Exclusions},
        number::{Interval64, Rounding, Scalar},
        opinion::{Abstention, Band, Decimal, TrustOpinion},
        parameters::{
            DECIMAL_PLACES, MAX_PAIR_CAP, MAX_QUANTILE_SERIES_TERMS, PRIOR_WEIGHT_FLOOR_BITS,
            TrustParameterSet, TrustParameters, parameter_digest,
        },
        request::AreaRequest,
        signal::{AreaId, Dependency, JudgementOutcome},
        simulate::{SimulationReport, run_adversarial_suite},
    },
};

/// Schema version for [`AreaHealthSnapshot`].
pub const HEALTH_SCHEMA_VERSION: &str = "ratahq-trust-health/1";

/// Schema version for [`TrustParameterProposal`].
pub const PROPOSAL_SCHEMA_VERSION: &str = "ratahq-trust-proposal/1";

/// Schema version for [`ShadowDiffReport`].
pub const SHADOW_DIFF_SCHEMA_VERSION: &str = "ratahq-trust-shadow-diff/1";

/// Governed release artifact schema required to activate any parameter change.
pub const GOVERNANCE_TARGET_ARTIFACT: &str = "ratahq-trust-release/1";

/// Alias for [`AreaRequest`] used by the advisor entry points.
pub type TrustRequest = AreaRequest;

/// Aggregate, PII-free graph counts for one evaluated area.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct GraphSummary {
    pub member_count: usize,
    pub active_source_count: usize,
    pub target_count: usize,
    pub atom_count: usize,
    pub edge_count: usize,
    pub exclusion_counts: Exclusions,
}

/// Final-step referral-chain mass and sink decomposition, exposing clipping saturation and anchor
/// dominance without naming any member.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ChainSinks {
    pub distance_sink: Decimal,
    pub row_sink: Decimal,
    pub clip_sink: Decimal,
    pub surviving_mass: Decimal,
    pub max_member_mass: Decimal,
}

/// Aggregate fairness and publication distributions across the requested targets.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct FairnessMetrics {
    pub band_distribution: BTreeMap<Band, usize>,
    pub abstention_counts: BTreeMap<Abstention, usize>,
    pub published_target_count: usize,
    pub abstained_target_count: usize,
    pub judge_corroborated_total: usize,
    pub judge_contradicted_total: usize,
}

/// Human- and LLM-readable summary of the hard safety bounds enforced by
/// [`TrustParameterSet::validate`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ParameterBoundsSummary {
    pub depth: String,
    pub restart: String,
    pub decay: String,
    pub prior_weight: String,
    pub base_rate: String,
    pub judge_prior: String,
    pub judge_prior_weight: String,
    pub class_weights: String,
    pub endorsement_weight: String,
    pub pair_cap: String,
    pub budgets: String,
    pub clip_cap: String,
    pub anchor_quorum: String,
    pub publication_floor: String,
    pub bands: String,
    pub lower_tail: String,
    pub decimal_places: String,
    pub quantile_series_terms: String,
}

impl ParameterBoundsSummary {
    /// Returns the canonical hard safety bounds of the trust engine.
    pub fn canonical() -> Self {
        Self {
            depth: format!("1..={}", crate::trust::chain::MAX_CHAIN_DEPTH),
            restart: format!("2^-{PRIOR_WEIGHT_FLOOR_BITS} <= restart < 1"),
            decay: "0 < decay <= 1".to_owned(),
            prior_weight: format!(">= 2^-{PRIOR_WEIGHT_FLOOR_BITS}"),
            base_rate: "0 < base_rate < 1".to_owned(),
            judge_prior: "0 < judge_prior < 1".to_owned(),
            judge_prior_weight: format!(">= 2^-{PRIOR_WEIGHT_FLOOR_BITS}"),
            class_weights: "each in [0, 1], non-increasing from outcome-verified to interaction"
                .to_owned(),
            endorsement_weight: "0 <= endorsement_weight <= 1".to_owned(),
            pair_cap: format!("0 < pair_cap <= {MAX_PAIR_CAP}"),
            budgets: "each in (0, 1]".to_owned(),
            clip_cap: "0 < clip_cap <= 1 and clip_cap >= restart * max_seed_share".to_owned(),
            anchor_quorum: ">= 1".to_owned(),
            publication_floor: ">= 0".to_owned(),
            bands: "0 < weak <= moderate <= strong".to_owned(),
            lower_tail: "1/20 or 1/10".to_owned(),
            decimal_places: format!("{}..={}", DECIMAL_PLACES.start(), DECIMAL_PLACES.end()),
            quantile_series_terms: format!("1..={MAX_QUANTILE_SERIES_TERMS}"),
        }
    }
}

/// PII-free aggregate health snapshot of one area under one parameter set.
///
/// Contains zero raw member identifiers; safe to share with a scheduled LLM analyst.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct AreaHealthSnapshot {
    pub schema_version: String,
    pub area_id: AreaId,
    pub parameter_digest: String,
    pub parameters: TrustParameterSet,
    pub graph_summary: GraphSummary,
    pub chain_sinks: ChainSinks,
    pub fairness_metrics: FairnessMetrics,
    pub adversarial_baseline: SimulationReport,
    pub parameter_bounds_summary: ParameterBoundsSummary,
}

/// Candidate parameter-tuning proposal emitted by an analyst (LLM or human) for shadow-diffing.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrustParameterProposal {
    pub schema_version: String,
    pub proposal_id: String,
    pub advisor_identity: String,
    pub created_at_unix_seconds: u64,
    pub base_parameter_digest: String,
    pub proposed_parameters: TrustParameterSet,
    pub observed_anomalies: Vec<String>,
    pub rationale: String,
    pub expected_fairness_impact: String,
    pub expected_security_impact: String,
    pub risk_notes: Vec<String>,
}

/// Aggregate target-level impact summary comparing base and proposed parameter sets.
///
/// Never exposes raw member identifiers.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SubjectImpactSummary {
    pub total_targets: usize,
    pub unchanged_band_count: usize,
    pub upgraded_band_count: usize,
    pub downgraded_band_count: usize,
    pub newly_published_count: usize,
    pub newly_abstained_count: usize,
    pub band_transitions: BTreeMap<String, usize>,
    pub max_expected_shift: Decimal,
    pub max_lower_bound_shift: Decimal,
}

/// Explicit governance reminder attached to every [`ShadowDiffReport`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct GovernanceGate {
    pub requires_governor_signature: bool,
    pub target_artifact: String,
    pub auto_apply_permitted: bool,
}

impl GovernanceGate {
    fn strict() -> Self {
        Self {
            requires_governor_signature: true,
            target_artifact: GOVERNANCE_TARGET_ARTIFACT.to_owned(),
            auto_apply_permitted: false,
        }
    }
}

/// Deterministic comparison between the current and proposed parameter sets on one area.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ShadowDiffReport {
    pub schema_version: String,
    pub proposal_id: String,
    pub base_parameter_digest: String,
    pub proposed_parameter_digest: String,
    pub base_health: AreaHealthSnapshot,
    pub proposed_health: AreaHealthSnapshot,
    pub subject_impact: SubjectImpactSummary,
    pub adversarial_regression_detected: bool,
    pub governance_gate: GovernanceGate,
}

fn refuse_input(reason: impl Into<String>) -> TrustError {
    TrustError::TrustInput {
        reason: reason.into(),
    }
}

fn band_label(band: Band) -> &'static str {
    match band {
        Band::None => "none",
        Band::Weak => "weak",
        Band::Moderate => "moderate",
        Band::Strong => "strong",
    }
}

fn tally_admitted_judgements(
    request: &TrustRequest,
    graph: &AreaGraph<Interval64>,
) -> (usize, usize) {
    let mut records: Vec<(usize, &Dependency, JudgementOutcome)> = Vec::new();
    for record in &request.evidence.judgements {
        let Some(assessor) = graph.member_index(&record.assessor) else {
            continue;
        };
        if record.area != request.area {
            continue;
        }
        records.push((assessor, &record.dependency, record.outcome));
    }
    records.sort_unstable();
    let mut corroborated = 0_usize;
    let mut contradicted = 0_usize;
    for group in records.chunk_by(|left, right| (left.0, left.1) == (right.0, right.1)) {
        let outcome = group[0].2;
        if group.iter().any(|record| record.2 != outcome) {
            continue;
        }
        match outcome {
            JudgementOutcome::Corroborated => corroborated += 1,
            JudgementOutcome::Contradicted => contradicted += 1,
        }
    }
    (corroborated, contradicted)
}

fn analyze_internal(
    request: &TrustRequest,
    parameters: &TrustParameters,
) -> Result<(AreaHealthSnapshot, Vec<TrustOpinion>), TrustError> {
    let digest = parameter_digest(parameters)?;
    let graph =
        AreaGraph::<Interval64>::build(&request.evidence, &request.area, request.now, parameters)?;
    let view = graph.view(&request.view)?;
    let opinions = request
        .targets
        .iter()
        .map(|target| view.opinion(target))
        .collect::<Result<Vec<_>, _>>()?;

    let mut active_sources: BTreeSet<usize> = BTreeSet::new();
    for member_index in 0..graph.members().len() {
        if !graph.chain().row(member_index).0.is_empty() {
            active_sources.insert(member_index);
        }
        for item in graph.evidence_about(member_index) {
            active_sources.insert(item.source);
        }
    }

    let graph_summary = GraphSummary {
        member_count: graph.members().len(),
        active_source_count: active_sources.len(),
        target_count: request.targets.len(),
        atom_count: request.evidence.atoms.len(),
        edge_count: graph.chain().edges(),
        exclusion_counts: graph.exclusions().clone(),
    };

    let places = parameters.set().decimal_places;
    let chain_run = view.chain();
    let last_step = chain_run.steps.last();
    let (distance_sink, row_sink, clip_sink, surviving_mass) = match last_step {
        Some(step) => (
            Decimal::of(&step.distance_sink, places, Rounding::Up),
            Decimal::of(&step.row_sink, places, Rounding::Up),
            Decimal::of(&step.clip_sink, places, Rounding::Up),
            Decimal::of(&step.mass, places, Rounding::Down),
        ),
        None => (
            Decimal::of(&Rational::zero(), places, Rounding::Up),
            Decimal::of(&Rational::zero(), places, Rounding::Up),
            Decimal::of(&Rational::zero(), places, Rounding::Up),
            Decimal::of(&Rational::zero(), places, Rounding::Down),
        ),
    };
    let mut max_mass = Interval64::zero();
    for (_, standing) in &chain_run.standing {
        max_mass = max_mass.maximum(standing);
    }
    let chain_sinks = ChainSinks {
        distance_sink,
        row_sink,
        clip_sink,
        surviving_mass,
        max_member_mass: Decimal::of(&max_mass, places, Rounding::Up),
    };

    let mut band_distribution: BTreeMap<Band, usize> = BTreeMap::new();
    let mut abstention_counts: BTreeMap<Abstention, usize> = BTreeMap::new();
    let mut published_target_count = 0_usize;
    let mut abstained_target_count = 0_usize;
    for opinion in &opinions {
        for abstention in &opinion.abstentions {
            *abstention_counts.entry(*abstention).or_insert(0) += 1;
        }
        match &opinion.values {
            Some(values) => {
                published_target_count += 1;
                *band_distribution.entry(values.band).or_insert(0) += 1;
            }
            None => {
                abstained_target_count += 1;
            }
        }
    }
    let (judge_corroborated_total, judge_contradicted_total) =
        tally_admitted_judgements(request, &graph);

    let fairness_metrics = FairnessMetrics {
        band_distribution,
        abstention_counts,
        published_target_count,
        abstained_target_count,
        judge_corroborated_total,
        judge_contradicted_total,
    };

    let adversarial_baseline = run_adversarial_suite(parameters)?;

    let snapshot = AreaHealthSnapshot {
        schema_version: HEALTH_SCHEMA_VERSION.to_owned(),
        area_id: request.area.clone(),
        parameter_digest: digest,
        parameters: parameters.set().clone(),
        graph_summary,
        chain_sinks,
        fairness_metrics,
        adversarial_baseline,
        parameter_bounds_summary: ParameterBoundsSummary::canonical(),
    };
    Ok((snapshot, opinions))
}

/// Computes a PII-free, deterministic [`AreaHealthSnapshot`] for `request`.
pub fn analyze_area_health(request: &TrustRequest) -> Result<AreaHealthSnapshot, TrustError> {
    let parameters = request.parameters.clone().validate()?;
    let (snapshot, _) = analyze_internal(request, &parameters)?;
    Ok(snapshot)
}

fn validate_proposal_envelope(proposal: &TrustParameterProposal) -> Result<(), TrustError> {
    if proposal.schema_version != PROPOSAL_SCHEMA_VERSION {
        return Err(refuse_input(format!(
            "proposal schema_version {:?} must be {PROPOSAL_SCHEMA_VERSION:?}",
            proposal.schema_version
        )));
    }
    if proposal.proposal_id.trim().is_empty() {
        return Err(refuse_input("proposal_id must not be empty"));
    }
    if proposal.advisor_identity.trim().is_empty() {
        return Err(refuse_input("advisor_identity must not be empty"));
    }
    Ok(())
}

fn compare_opinions(
    base_opinions: &[TrustOpinion],
    proposed_opinions: &[TrustOpinion],
    shift_places: u8,
) -> SubjectImpactSummary {
    let mut unchanged_band_count = 0_usize;
    let mut upgraded_band_count = 0_usize;
    let mut downgraded_band_count = 0_usize;
    let mut newly_published_count = 0_usize;
    let mut newly_abstained_count = 0_usize;
    let mut band_transitions: BTreeMap<String, usize> = BTreeMap::new();
    let mut max_expected_shift = Rational::zero();
    let mut max_lower_bound_shift = Rational::zero();

    for (base, proposed) in base_opinions.iter().zip(proposed_opinions.iter()) {
        match (&base.values, &proposed.values) {
            (None, None) => {
                unchanged_band_count += 1;
            }
            (None, Some(prop_val)) => {
                newly_published_count += 1;
                let key = format!("abstained->{}", band_label(prop_val.band));
                *band_transitions.entry(key).or_insert(0) += 1;
            }
            (Some(base_val), None) => {
                newly_abstained_count += 1;
                let key = format!("{}->abstained", band_label(base_val.band));
                *band_transitions.entry(key).or_insert(0) += 1;
            }
            (Some(base_val), Some(prop_val)) => {
                match base_val.band.cmp(&prop_val.band) {
                    std::cmp::Ordering::Equal => {
                        unchanged_band_count += 1;
                    }
                    std::cmp::Ordering::Less => {
                        upgraded_band_count += 1;
                        let key = format!(
                            "{}->{}",
                            band_label(base_val.band),
                            band_label(prop_val.band)
                        );
                        *band_transitions.entry(key).or_insert(0) += 1;
                    }
                    std::cmp::Ordering::Greater => {
                        downgraded_band_count += 1;
                        let key = format!(
                            "{}->{}",
                            band_label(base_val.band),
                            band_label(prop_val.band)
                        );
                        *band_transitions.entry(key).or_insert(0) += 1;
                    }
                }
                let expected_diff = (prop_val.expected.value() - base_val.expected.value()).abs();
                if expected_diff > max_expected_shift {
                    max_expected_shift = expected_diff;
                }
                if let (Some(base_lb), Some(prop_lb)) =
                    (&base_val.lower_bound, &prop_val.lower_bound)
                {
                    let lb_diff = (prop_lb.value() - base_lb.value()).abs();
                    if lb_diff > max_lower_bound_shift {
                        max_lower_bound_shift = lb_diff;
                    }
                }
            }
        }
    }

    SubjectImpactSummary {
        total_targets: base_opinions.len(),
        unchanged_band_count,
        upgraded_band_count,
        downgraded_band_count,
        newly_published_count,
        newly_abstained_count,
        band_transitions,
        max_expected_shift: Decimal::of(&max_expected_shift, shift_places, Rounding::Up),
        max_lower_bound_shift: Decimal::of(&max_lower_bound_shift, shift_places, Rounding::Up),
    }
}

fn detect_adversarial_regression(base: &SimulationReport, proposed: &SimulationReport) -> bool {
    let proposed_by_name: BTreeMap<&str, bool> = proposed
        .scenarios
        .iter()
        .map(|scenario| (scenario.name.as_str(), scenario.passed))
        .collect();
    base.scenarios.iter().any(|scenario| {
        scenario.passed
            && !proposed_by_name
                .get(scenario.name.as_str())
                .copied()
                .unwrap_or(false)
    })
}

/// Evaluates a candidate [`TrustParameterProposal`] against `request`, returning a deterministic
/// [`ShadowDiffReport`].
///
/// Refuses fail-closed if the proposal envelope is malformed, if `base_parameter_digest` does not
/// match `request.parameters`, or if `proposed_parameters` fails [`TrustParameterSet::validate`]
/// or seed-dependent chain bounds.
pub fn evaluate_parameter_proposal(
    request: &TrustRequest,
    proposal: &TrustParameterProposal,
) -> Result<ShadowDiffReport, TrustError> {
    validate_proposal_envelope(proposal)?;

    let base_parameters = request.parameters.clone().validate()?;
    let base_digest = parameter_digest(&base_parameters)?;
    if proposal.base_parameter_digest != base_digest {
        return Err(refuse_input(format!(
            "proposal base_parameter_digest {} does not match current parameter digest {base_digest}",
            proposal.base_parameter_digest
        )));
    }

    let proposed_parameters = proposal.proposed_parameters.clone().validate()?;
    let proposed_digest = parameter_digest(&proposed_parameters)?;

    let (base_health, base_opinions) = analyze_internal(request, &base_parameters)?;

    let mut proposed_request = request.clone();
    proposed_request.parameters = proposed_parameters.set().clone();
    let (proposed_health, proposed_opinions) =
        analyze_internal(&proposed_request, &proposed_parameters)?;

    let shift_places = base_parameters
        .set()
        .decimal_places
        .max(proposed_parameters.set().decimal_places);
    let subject_impact = compare_opinions(&base_opinions, &proposed_opinions, shift_places);
    let adversarial_regression_detected = detect_adversarial_regression(
        &base_health.adversarial_baseline,
        &proposed_health.adversarial_baseline,
    );

    Ok(ShadowDiffReport {
        schema_version: SHADOW_DIFF_SCHEMA_VERSION.to_owned(),
        proposal_id: proposal.proposal_id.clone(),
        base_parameter_digest: base_digest,
        proposed_parameter_digest: proposed_digest,
        base_health,
        proposed_health,
        subject_impact,
        adversarial_regression_detected,
        governance_gate: GovernanceGate::strict(),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::{
        domain::SubjectId,
        trust::{
            parameters::default_trust_parameter_set,
            signal::{
                Anchor, AreaEvidence, BudgetKey, EvidenceAtom, EvidenceClass, JudgementRecord,
                Member, MemberControl, Polarity, SeedGroupId, ViewSeeds,
            },
        },
    };

    fn sample_request() -> TrustRequest {
        let params = default_trust_parameter_set();
        let area = AreaId::new("area-advisor-test").unwrap();
        let members = vec![
            Member {
                id: SubjectId::new("secret-anchor-alice-001").unwrap(),
                budget_key: BudgetKey::new("bk-alice").unwrap(),
                budget_class: MemberControl::Independent,
            },
            Member {
                id: SubjectId::new("secret-referee-bob-002").unwrap(),
                budget_key: BudgetKey::new("bk-bob").unwrap(),
                budget_class: MemberControl::Independent,
            },
            Member {
                id: SubjectId::new("secret-newcomer-carol-003").unwrap(),
                budget_key: BudgetKey::new("bk-carol").unwrap(),
                budget_class: MemberControl::Provisional,
            },
            Member {
                id: SubjectId::new("secret-quiet-dave-004").unwrap(),
                budget_key: BudgetKey::new("bk-dave").unwrap(),
                budget_class: MemberControl::Provisional,
            },
        ];
        let atoms = vec![
            EvidenceAtom {
                source: SubjectId::new("secret-anchor-alice-001").unwrap(),
                target: SubjectId::new("secret-referee-bob-002").unwrap(),
                area: area.clone(),
                polarity: Polarity::Favourable,
                class: EvidenceClass::OutcomeVerified,
                dependency: Dependency::new("dep-alice-bob-1").unwrap(),
                observed_at: 9_900,
            },
            EvidenceAtom {
                source: SubjectId::new("secret-anchor-alice-001").unwrap(),
                target: SubjectId::new("secret-referee-bob-002").unwrap(),
                area: area.clone(),
                polarity: Polarity::Favourable,
                class: EvidenceClass::OutcomeVerified,
                dependency: Dependency::new("dep-alice-bob-2").unwrap(),
                observed_at: 9_900,
            },
            EvidenceAtom {
                source: SubjectId::new("secret-referee-bob-002").unwrap(),
                target: SubjectId::new("secret-newcomer-carol-003").unwrap(),
                area: area.clone(),
                polarity: Polarity::Favourable,
                class: EvidenceClass::OutcomeVerified,
                dependency: Dependency::new("dep-bob-carol-1").unwrap(),
                observed_at: 9_900,
            },
            EvidenceAtom {
                source: SubjectId::new("secret-referee-bob-002").unwrap(),
                target: SubjectId::new("secret-newcomer-carol-003").unwrap(),
                area: area.clone(),
                polarity: Polarity::Favourable,
                class: EvidenceClass::ActivityAttested,
                dependency: Dependency::new("dep-bob-carol-2").unwrap(),
                observed_at: 9_900,
            },
        ];
        let judgements = vec![
            JudgementRecord {
                assessor: SubjectId::new("secret-referee-bob-002").unwrap(),
                area: area.clone(),
                outcome: JudgementOutcome::Corroborated,
                dependency: Dependency::new("judge-1").unwrap(),
            },
            JudgementRecord {
                assessor: SubjectId::new("secret-referee-bob-002").unwrap(),
                area: area.clone(),
                outcome: JudgementOutcome::Contradicted,
                dependency: Dependency::new("judge-2").unwrap(),
            },
        ];
        TrustRequest {
            area,
            now: 10_000,
            parameters: params,
            evidence: AreaEvidence {
                members,
                atoms,
                endorsements: Vec::new(),
                judgements,
            },
            view: ViewSeeds::Community {
                anchors: vec![Anchor {
                    member: SubjectId::new("secret-anchor-alice-001").unwrap(),
                    group: SeedGroupId::new("platform").unwrap(),
                    raw_weight: Rational::one(),
                }],
            },
            targets: vec![
                SubjectId::new("secret-referee-bob-002").unwrap(),
                SubjectId::new("secret-newcomer-carol-003").unwrap(),
                SubjectId::new("secret-quiet-dave-004").unwrap(),
            ],
        }
    }

    fn proposal_for(
        request: &TrustRequest,
        proposed_parameters: TrustParameterSet,
    ) -> TrustParameterProposal {
        let base_params = request.parameters.clone().validate().unwrap();
        let base_digest = parameter_digest(&base_params).unwrap();
        TrustParameterProposal {
            schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
            proposal_id: "prop-test-001".to_owned(),
            advisor_identity: "llm-scheduled-analyst".to_owned(),
            created_at_unix_seconds: 1_796_562_000,
            base_parameter_digest: base_digest,
            proposed_parameters,
            observed_anomalies: vec!["moderate band threshold slightly strict".to_owned()],
            rationale: "Lower moderate band threshold from 3 to 1 for test transition".to_owned(),
            expected_fairness_impact: "Published referee upgrades from weak to moderate".to_owned(),
            expected_security_impact: "No adversarial bound weakened".to_owned(),
            risk_notes: vec!["Requires governor signature before rollout".to_owned()],
        }
    }

    #[test]
    fn health_snapshot_is_pii_free_and_deterministic() {
        let request = sample_request();
        let first = analyze_area_health(&request).unwrap();
        let second = analyze_area_health(&request).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.schema_version, HEALTH_SCHEMA_VERSION);
        assert_eq!(first.graph_summary.member_count, 4);
        assert_eq!(first.graph_summary.target_count, 3);
        assert_eq!(first.graph_summary.atom_count, 4);
        assert_eq!(first.fairness_metrics.judge_corroborated_total, 1);
        assert_eq!(first.fairness_metrics.judge_contradicted_total, 1);
        assert!(first.adversarial_baseline.all_bounds_held);

        let json = serde_json::to_string(&first).unwrap();
        for raw_member in [
            "secret-anchor-alice-001",
            "secret-referee-bob-002",
            "secret-newcomer-carol-003",
            "secret-quiet-dave-004",
        ] {
            assert!(
                !json.contains(raw_member),
                "PII leak: raw member id {raw_member} appeared in serialized AreaHealthSnapshot"
            );
        }
    }

    #[test]
    fn invalid_or_out_of_bounds_proposal_refuses_fail_closed() {
        let request = sample_request();
        let mut bad_params = request.parameters.clone();
        bad_params.depth = 99;
        let proposal = proposal_for(&request, bad_params);
        let err = evaluate_parameter_proposal(&request, &proposal).unwrap_err();
        assert!(matches!(err, TrustError::ParameterSet { .. }), "{err:?}");

        let mut bad_clip = request.parameters.clone();
        bad_clip.clip_cap = Rational::new(1, 100);
        let proposal = proposal_for(&request, bad_clip);
        let err = evaluate_parameter_proposal(&request, &proposal).unwrap_err();
        assert!(matches!(err, TrustError::ChainInput { .. }), "{err:?}");
    }

    #[test]
    fn mismatched_base_parameter_digest_refuses_fail_closed() {
        let request = sample_request();
        let mut proposal = proposal_for(&request, request.parameters.clone());
        proposal.base_parameter_digest =
            "sha256:0000000000000000000000000000000000000000000000000000000000000000".to_owned();
        let err = evaluate_parameter_proposal(&request, &proposal).unwrap_err();
        assert!(matches!(err, TrustError::TrustInput { .. }), "{err:?}");
        assert!(err.to_string().contains("base_parameter_digest"), "{err}");
    }

    #[test]
    fn valid_tuning_proposal_produces_deterministic_shadow_diff() {
        let request = sample_request();
        let mut tuned = request.parameters.clone();
        tuned.bands.moderate = Rational::from_integer(1);
        tuned.clip_cap = Rational::new(1, 2);
        let proposal = proposal_for(&request, tuned);

        let diff_a = evaluate_parameter_proposal(&request, &proposal).unwrap();
        let diff_b = evaluate_parameter_proposal(&request, &proposal).unwrap();
        assert_eq!(diff_a, diff_b);
        assert_eq!(diff_a.schema_version, SHADOW_DIFF_SCHEMA_VERSION);
        assert_eq!(diff_a.proposal_id, "prop-test-001");
        assert_ne!(
            diff_a.base_parameter_digest,
            diff_a.proposed_parameter_digest
        );
        assert_eq!(diff_a.subject_impact.total_targets, 3);
        assert!(diff_a.subject_impact.upgraded_band_count >= 1);
        assert!(
            diff_a
                .subject_impact
                .band_transitions
                .contains_key("weak->moderate")
        );
        assert!(!diff_a.adversarial_regression_detected);
        assert!(diff_a.governance_gate.requires_governor_signature);
        assert!(!diff_a.governance_gate.auto_apply_permitted);
        assert_eq!(
            diff_a.governance_gate.target_artifact,
            GOVERNANCE_TARGET_ARTIFACT
        );

        let json = serde_json::to_string(&diff_a).unwrap();
        assert!(!json.contains("secret-anchor-alice-001"));
        assert!(!json.contains("secret-referee-bob-002"));
    }
}
