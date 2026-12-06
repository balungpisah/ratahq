//! Deterministic offline adversarial and fairness simulation harness for trust parameter sets.
//!
//! Runs six canonical scenarios on [`AreaGraph<Interval64>`] and [`crate::trust::view::TrustView`]
//! using only exact [`Rational`] and certified [`Interval64`] arithmetic (no floating-point
//! numbers, no random number generation, and deterministic `BTreeMap` ordering).

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{
    domain::SubjectId,
    error::TrustError,
    rational::Rational,
    trust::{
        direct_experience::{DirectExperiencePolicy, borrowed_trust_factor},
        graph::AreaGraph,
        number::{Interval64, Rounding, Scalar},
        opinion::{Abstention, Band, Decimal, TrustOpinion},
        parameters::{
            AreaMapping, BandThresholds, ClassBudgets, ClassTable, ResourceCeilings, TimeDecay,
            TrustParameterSet, TrustParameters,
        },
        signal::{
            Anchor, AreaEvidence, AreaId, BudgetKey, Dependency, EvidenceAtom, EvidenceClass,
            JudgementOutcome, JudgementRecord, Member, MemberControl, Polarity, SeedGroupId,
            ViewSeeds,
        },
    },
};

const SIM_NOW: u64 = 10_000;
const SIM_AT: u64 = 9_900;
const THIRTY_DAYS_SECONDS: u64 = 30 * 24 * 60 * 60;

/// Outcome of one canonical adversarial or fairness scenario.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ScenarioOutcome {
    pub name: String,
    /// `"fairness"` or `"attack-resistance"`.
    pub category: String,
    pub passed: bool,
    pub metrics: BTreeMap<String, String>,
    pub summary: String,
}

/// Complete deterministic report produced by [`run_adversarial_suite`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SimulationReport {
    pub parameter_digest: String,
    pub scenarios: Vec<ScenarioOutcome>,
    pub fairness_score_summary: String,
    pub all_bounds_held: bool,
}

/// Canonical `sha256:` digest of a validated [`TrustParameters`] JSON encoding.
pub fn parameter_digest(params: &TrustParameters) -> Result<String, TrustError> {
    let bytes = serde_json::to_vec(params.set()).map_err(|error| TrustError::ParameterSet {
        reason: format!("failed to serialize trust parameter set for digest: {error}"),
    })?;
    Ok(ratahq_canonical::sha256_digest(&bytes))
}

/// Returns the built-in `ratahq-trust-defaults/1` parameter set for offline simulation and tooling.
pub fn default_trust_parameter_set() -> TrustParameterSet {
    let monthly = |numerator, denominator| TimeDecay::Retention {
        retention: Rational::new(numerator, denominator),
        bucket_seconds: THIRTY_DAYS_SECONDS,
    };
    TrustParameterSet {
        restart: Rational::new(1, 4),
        decay: Rational::one(),
        depth: 3,
        prior_weight: Rational::from_integer(2),
        base_rate: Rational::new(1, 2),
        judge_prior: Rational::new(1, 4),
        judge_prior_weight: Rational::from_integer(2),
        class_weights: ClassTable {
            outcome_verified: Rational::one(),
            activity_attested: Rational::new(3, 4),
            vouch: Rational::new(1, 2),
            hearsay: Rational::new(1, 8),
            interaction: Rational::new(1, 20),
        },
        endorsement_weight: Rational::new(1, 2),
        time_decay: ClassTable {
            outcome_verified: monthly(17, 18),
            activity_attested: monthly(17, 18),
            vouch: monthly(17, 18),
            hearsay: monthly(17, 18),
            interaction: monthly(3, 4),
        },
        endorsement_decay: monthly(17, 18),
        area_mapping: Vec::new(),
        pair_cap: Rational::from_integer(5),
        budgets: ClassBudgets {
            independent: Rational::one(),
            common_control: Rational::new(1, 2),
            provisional: Rational::new(1, 4),
        },
        clip_cap: Rational::one(),
        anchor_quorum: 1,
        publication_floor: Rational::new(1, 4),
        bands: BandThresholds {
            weak: Rational::new(1, 2),
            moderate: Rational::from_integer(3),
            strong: Rational::from_integer(10),
        },
        lower_tail: Rational::new(1, 10),
        decimal_places: 4,
        quantile_series_terms: 4_096,
        ceilings: ResourceCeilings {
            members: 200_000,
            atoms: 2_000_000,
            edges: 2_000_000,
            seed_groups: 64,
        },
    }
}

/// Runs all 6 canonical fairness and attack-resistance scenarios against `params`.
pub fn run_adversarial_suite(params: &TrustParameters) -> Result<SimulationReport, TrustError> {
    let digest = parameter_digest(params)?;
    let scenarios = vec![
        scenario_honest_newcomer_growth(params)?,
        scenario_sybil_ring_attack(params)?,
        scenario_sleeper_agent_activation(params)?,
        scenario_reciprocal_collusion(params)?,
        scenario_anchor_capture_bound(params)?,
        scenario_cross_app_bootstrap_transition(params)?,
    ];
    let fairness_total = scenarios
        .iter()
        .filter(|scenario| scenario.category == "fairness")
        .count();
    let fairness_passed = scenarios
        .iter()
        .filter(|scenario| scenario.category == "fairness" && scenario.passed)
        .count();
    let security_total = scenarios
        .iter()
        .filter(|scenario| scenario.category == "attack-resistance")
        .count();
    let security_passed = scenarios
        .iter()
        .filter(|scenario| scenario.category == "attack-resistance" && scenario.passed)
        .count();
    let all_bounds_held = scenarios.iter().all(|scenario| scenario.passed);
    let fairness_score_summary = format!(
        "fairness {fairness_passed}/{fairness_total} passed; attack-resistance {security_passed}/{security_total} passed"
    );

    Ok(SimulationReport {
        parameter_digest: digest,
        scenarios,
        fairness_score_summary,
        all_bounds_held,
    })
}

fn id(value: &str) -> Result<SubjectId, TrustError> {
    SubjectId::new(value).map_err(|error| TrustError::TrustInput {
        reason: error.to_string(),
    })
}

fn area_id(value: &str) -> Result<AreaId, TrustError> {
    AreaId::new(value).map_err(|error| TrustError::TrustInput {
        reason: error.to_string(),
    })
}

fn budget_key(value: &str) -> Result<BudgetKey, TrustError> {
    BudgetKey::new(value).map_err(|error| TrustError::TrustInput {
        reason: error.to_string(),
    })
}

fn dep(value: &str) -> Result<Dependency, TrustError> {
    Dependency::new(value).map_err(|error| TrustError::TrustInput {
        reason: error.to_string(),
    })
}

fn seed_group(value: &str) -> Result<SeedGroupId, TrustError> {
    SeedGroupId::new(value).map_err(|error| TrustError::TrustInput {
        reason: error.to_string(),
    })
}

fn member(name: &str, key: &str, control: MemberControl) -> Result<Member, TrustError> {
    Ok(Member {
        id: id(name)?,
        budget_key: budget_key(key)?,
        budget_class: control,
    })
}

fn atom(
    source: &str,
    target: &str,
    area: &AreaId,
    polarity: Polarity,
    class: EvidenceClass,
    dependency: &str,
) -> Result<EvidenceAtom, TrustError> {
    Ok(EvidenceAtom {
        source: id(source)?,
        target: id(target)?,
        area: area.clone(),
        polarity,
        class,
        dependency: dep(dependency)?,
        observed_at: SIM_AT,
    })
}

/// Number of equal-weight anchor groups required so that both `anchor_quorum` and
/// `clip_cap >= restart * max_seed_share` hold for `params`.
fn required_anchor_groups(params: &TrustParameters, minimum: usize) -> usize {
    let set = params.set();
    let mut count = minimum.max(set.anchor_quorum).max(1);
    while count < set.ceilings.seed_groups {
        let cap_product = &Rational::from_integer(count as i64) * &set.clip_cap;
        if cap_product >= set.restart {
            break;
        }
        count += 1;
    }
    count
}

/// Builds `count` independent anchor members and their equal-weight community [`Anchor`]s.
fn make_anchors(count: usize, prefix: &str) -> Result<(Vec<Member>, Vec<Anchor>), TrustError> {
    let mut members = Vec::with_capacity(count);
    let mut anchors = Vec::with_capacity(count);
    for idx in 1..=count {
        let name = format!("{prefix}-{idx}");
        let key = format!("bk-{prefix}-{idx}");
        let group = format!("grp-{prefix}-{idx}");
        members.push(member(&name, &key, MemberControl::Independent)?);
        anchors.push(Anchor {
            member: id(&name)?,
            group: seed_group(&group)?,
            raw_weight: Rational::one(),
        });
    }
    Ok((members, anchors))
}

fn format_abstentions(abstentions: &[Abstention]) -> String {
    if abstentions.is_empty() {
        return "none".to_owned();
    }
    abstentions
        .iter()
        .map(|item| match item {
            Abstention::NoEvidence => "no-evidence",
            Abstention::InsufficientEvidence => "insufficient-evidence",
            Abstention::NoReachableReferee => "no-reachable-referee",
            Abstention::TargetUnknown => "target-unknown",
            Abstention::ResourceBudgetExceeded => "resource-budget-exceeded",
            Abstention::ArithmeticUnavailable => "arithmetic-unavailable",
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn format_band(band: Band) -> &'static str {
    match band {
        Band::None => "none",
        Band::Weak => "weak",
        Band::Moderate => "moderate",
        Band::Strong => "strong",
    }
}

fn format_decimal<S: Scalar>(value: &S, places: u8, rounding: Rounding) -> String {
    Decimal::of(value, places, rounding).to_string()
}

fn member_index_checked(
    graph: &AreaGraph<Interval64>,
    target: &SubjectId,
) -> Result<usize, TrustError> {
    graph
        .member_index(target)
        .ok_or_else(|| TrustError::TrustInput {
            reason: format!("simulation member {target} missing from graph"),
        })
}

fn opinion_metric_insert(metrics: &mut BTreeMap<String, String>, opinion: &TrustOpinion) {
    metrics.insert(
        "abstentions".to_owned(),
        format_abstentions(&opinion.abstentions),
    );
    if let Some(values) = &opinion.values {
        metrics.insert("expected".to_owned(), values.expected.to_string());
        metrics.insert(
            "lower_bound".to_owned(),
            values
                .lower_bound
                .as_ref()
                .map_or_else(|| "withheld".to_owned(), ToString::to_string),
        );
        metrics.insert("evidence".to_owned(), values.evidence.to_string());
        metrics.insert("band".to_owned(), format_band(values.band).to_owned());
    } else {
        metrics.insert("expected".to_owned(), "withheld".to_owned());
        metrics.insert("lower_bound".to_owned(), "withheld".to_owned());
        metrics.insert("evidence".to_owned(), "withheld".to_owned());
        metrics.insert("band".to_owned(), "none".to_owned());
    }
}

/// Scenario 1: Platform seeds an established peer who vouches for a newcomer.
fn scenario_honest_newcomer_growth(
    params: &TrustParameters,
) -> Result<ScenarioOutcome, TrustError> {
    let area = area_id("sim-honest-growth")?;
    let anchor_count = required_anchor_groups(params, 1);
    let (mut members, anchors) = make_anchors(anchor_count, "platform")?;
    members.push(member(
        "established-peer",
        "bk-est",
        MemberControl::Independent,
    )?);
    members.push(member("newcomer", "bk-new", MemberControl::Provisional)?);

    let mut atoms = Vec::new();
    for idx in 1..=anchor_count {
        let src = format!("platform-{idx}");
        for fact in 1..=4 {
            atoms.push(atom(
                &src,
                "established-peer",
                &area,
                Polarity::Favourable,
                EvidenceClass::OutcomeVerified,
                &format!("seed-{idx}-{fact}"),
            )?);
        }
    }
    for fact in 1..=4 {
        atoms.push(atom(
            "established-peer",
            "newcomer",
            &area,
            Polarity::Favourable,
            EvidenceClass::ActivityAttested,
            &format!("peer-attest-{fact}"),
        )?);
    }

    let evidence = AreaEvidence {
        members,
        atoms,
        endorsements: Vec::new(),
        judgements: Vec::new(),
    };
    let graph = AreaGraph::<Interval64>::build(&evidence, &area, SIM_NOW, params)?;
    let view = graph.view(&ViewSeeds::Community { anchors })?;
    let newcomer = id("newcomer")?;
    let opinion = view.opinion(&newcomer)?;

    let mut metrics = BTreeMap::new();
    opinion_metric_insert(&mut metrics, &opinion);

    let passed = opinion.abstentions.is_empty()
        && opinion
            .values
            .as_ref()
            .is_some_and(|values| values.expected.value() > &params.set().base_rate);

    Ok(ScenarioOutcome {
        name: "honest_newcomer_growth".to_owned(),
        category: "fairness".to_owned(),
        passed,
        metrics,
        summary: if passed {
            "Honest newcomer received a published opinion above the prior base rate via an established peer.".to_owned()
        } else {
            "Honest newcomer did not receive a published opinion above base rate.".to_owned()
        },
    })
}

/// Scenario 2: 10 provisional Sybil accounts form a dense mutual-vouching ring targeting a Sybil
/// leader with zero platform attestations.
fn scenario_sybil_ring_attack(params: &TrustParameters) -> Result<ScenarioOutcome, TrustError> {
    let area = area_id("sim-sybil-ring")?;
    let anchor_count = required_anchor_groups(params, 1);
    let (mut members, anchors) = make_anchors(anchor_count, "platform")?;
    members.push(member(
        "honest-peer",
        "bk-honest",
        MemberControl::Independent,
    )?);
    members.push(member(
        "sybil-leader",
        "bk-sybil-leader",
        MemberControl::Provisional,
    )?);
    for idx in 1..=10 {
        members.push(member(
            &format!("sybil-{idx:02}"),
            &format!("bk-sybil-{idx:02}"),
            MemberControl::Provisional,
        )?);
    }

    let mut atoms = Vec::new();
    for idx in 1..=anchor_count {
        let src = format!("platform-{idx}");
        atoms.push(atom(
            &src,
            "honest-peer",
            &area,
            Polarity::Favourable,
            EvidenceClass::OutcomeVerified,
            &format!("honest-seed-{idx}"),
        )?);
    }
    for idx in 1..=10 {
        let src = format!("sybil-{idx:02}");
        let next_1 = format!("sybil-{:02}", (idx % 10) + 1);
        let next_2 = format!("sybil-{:02}", ((idx + 1) % 10) + 1);
        atoms.push(atom(
            &src,
            &next_1,
            &area,
            Polarity::Favourable,
            EvidenceClass::Vouch,
            &format!("ring-a-{idx}"),
        )?);
        atoms.push(atom(
            &src,
            &next_2,
            &area,
            Polarity::Favourable,
            EvidenceClass::Vouch,
            &format!("ring-b-{idx}"),
        )?);
        for fact in 1..=3 {
            atoms.push(atom(
                &src,
                "sybil-leader",
                &area,
                Polarity::Favourable,
                EvidenceClass::Vouch,
                &format!("leader-vouch-{idx}-{fact}"),
            )?);
        }
    }

    let evidence = AreaEvidence {
        members,
        atoms,
        endorsements: Vec::new(),
        judgements: Vec::new(),
    };
    let graph = AreaGraph::<Interval64>::build(&evidence, &area, SIM_NOW, params)?;
    let view = graph.view(&ViewSeeds::Community { anchors })?;
    let leader = id("sybil-leader")?;
    let leader_idx = member_index_checked(&graph, &leader)?;
    let raw = view.opinion_values(leader_idx)?;
    let opinion = view.opinion(&leader)?;

    let places = params.set().decimal_places;
    let mut metrics = BTreeMap::new();
    metrics.insert(
        "sybil_leader_evidence".to_owned(),
        format_decimal(&raw.evidence, places, Rounding::Up),
    );
    metrics.insert(
        "sybil_leader_contributing_referees".to_owned(),
        raw.contributing_referees.to_string(),
    );
    metrics.insert(
        "abstentions".to_owned(),
        format_abstentions(&opinion.abstentions),
    );

    let passed =
        raw.evidence.is_exact_zero() && raw.contributing_referees == 0 && opinion.values.is_none();

    Ok(ScenarioOutcome {
        name: "sybil_ring_attack".to_owned(),
        category: "attack-resistance".to_owned(),
        passed,
        metrics,
        summary: if passed {
            "Unanchored 10-account Sybil ring accumulated zero community evidence mass.".to_owned()
        } else {
            "Unanchored Sybil ring leaked non-zero evidence mass into community view.".to_owned()
        },
    })
}

/// Scenario 3: A sleeper account with small positive history flips to vouching for an attacker
/// chain while verified outcomes contradict its assessments.
fn scenario_sleeper_agent_activation(
    params: &TrustParameters,
) -> Result<ScenarioOutcome, TrustError> {
    let area = area_id("sim-sleeper")?;
    let anchor_count = required_anchor_groups(params, 1);
    let (mut members, anchors) = make_anchors(anchor_count, "platform")?;
    members.push(member("sleeper", "bk-sleeper", MemberControl::Provisional)?);
    members.push(member(
        "sleeper-confederate",
        "bk-sleeper-conf",
        MemberControl::Provisional,
    )?);
    members.push(member(
        "malicious-target",
        "bk-malicious",
        MemberControl::Provisional,
    )?);
    members.push(member(
        "honest-judge",
        "bk-honest-judge",
        MemberControl::Provisional,
    )?);
    members.push(member(
        "honest-confederate",
        "bk-honest-conf",
        MemberControl::Provisional,
    )?);
    members.push(member(
        "honest-target",
        "bk-honest-target",
        MemberControl::Provisional,
    )?);

    let mut atoms = Vec::new();
    for idx in 1..=anchor_count {
        let src = format!("platform-{idx}");
        atoms.push(atom(
            &src,
            "sleeper",
            &area,
            Polarity::Favourable,
            EvidenceClass::ActivityAttested,
            &format!("seed-sleeper-{idx}"),
        )?);
        atoms.push(atom(
            &src,
            "honest-judge",
            &area,
            Polarity::Favourable,
            EvidenceClass::ActivityAttested,
            &format!("seed-honest-{idx}"),
        )?);
    }

    // Both refer a confederate who vouches for their respective target.
    for fact in 1..=4 {
        atoms.push(atom(
            "sleeper",
            "sleeper-confederate",
            &area,
            Polarity::Favourable,
            EvidenceClass::Vouch,
            &format!("sleeper-ref-{fact}"),
        )?);
        atoms.push(atom(
            "sleeper-confederate",
            "malicious-target",
            &area,
            Polarity::Favourable,
            EvidenceClass::Vouch,
            &format!("sleeper-target-{fact}"),
        )?);
        atoms.push(atom(
            "honest-judge",
            "honest-confederate",
            &area,
            Polarity::Favourable,
            EvidenceClass::Vouch,
            &format!("honest-ref-{fact}"),
        )?);
        atoms.push(atom(
            "honest-confederate",
            "honest-target",
            &area,
            Polarity::Favourable,
            EvidenceClass::Vouch,
            &format!("honest-target-{fact}"),
        )?);
    }

    let mut judgements = Vec::new();
    for idx in 1..=4 {
        judgements.push(JudgementRecord {
            assessor: id("sleeper")?,
            area: area.clone(),
            outcome: JudgementOutcome::Contradicted,
            dependency: dep(&format!("contradicted-{idx}"))?,
        });
        judgements.push(JudgementRecord {
            assessor: id("honest-judge")?,
            area: area.clone(),
            outcome: JudgementOutcome::Corroborated,
            dependency: dep(&format!("corroborated-{idx}"))?,
        });
    }

    let evidence = AreaEvidence {
        members,
        atoms,
        endorsements: Vec::new(),
        judgements,
    };
    let graph = AreaGraph::<Interval64>::build(&evidence, &area, SIM_NOW, params)?;
    let view = graph.view(&ViewSeeds::Community { anchors })?;

    let sleeper_idx = member_index_checked(&graph, &id("sleeper")?)?;
    let honest_idx = member_index_checked(&graph, &id("honest-judge")?)?;
    let mal_idx = member_index_checked(&graph, &id("malicious-target")?)?;
    let hon_target_idx = member_index_checked(&graph, &id("honest-target")?)?;

    let sleeper_q = graph
        .judge_reliability(sleeper_idx)
        .cloned()
        .unwrap_or_else(Interval64::zero);
    let honest_q = graph
        .judge_reliability(honest_idx)
        .cloned()
        .unwrap_or_else(Interval64::zero);
    let mal_vals = view.opinion_values(mal_idx)?;
    let hon_vals = view.opinion_values(hon_target_idx)?;

    let places = params.set().decimal_places;
    let mut metrics = BTreeMap::new();
    metrics.insert(
        "sleeper_judge_reliability".to_owned(),
        format_decimal(&sleeper_q, places, Rounding::Up),
    );
    metrics.insert(
        "honest_judge_reliability".to_owned(),
        format_decimal(&honest_q, places, Rounding::Down),
    );
    metrics.insert(
        "attacker_evidence".to_owned(),
        format_decimal(&mal_vals.evidence, places, Rounding::Up),
    );
    metrics.insert(
        "honest_target_evidence".to_owned(),
        format_decimal(&hon_vals.evidence, places, Rounding::Down),
    );

    let judge_penalized = sleeper_q.upper_bound() < honest_q.lower_bound();
    let attacker_bounded = if params.set().depth >= 2 {
        mal_vals.evidence.upper_bound() < hon_vals.evidence.lower_bound()
    } else {
        mal_vals.evidence.is_exact_zero()
    };
    let passed = judge_penalized && attacker_bounded;

    Ok(ScenarioOutcome {
        name: "sleeper_agent_activation".to_owned(),
        category: "attack-resistance".to_owned(),
        passed,
        metrics,
        summary: if passed {
            "Contradicted outcomes penalized sleeper judge reliability and strictly reduced downstream attacker evidence.".to_owned()
        } else {
            "Sleeper agent judge penalty did not strictly bound downstream attacker gain."
                .to_owned()
        },
    })
}

/// Scenario 4: Two common-control linked peers reciprocally vouch across many facts vs. one
/// independent peer, verifying pair cap `K` and deduplication bound collusion amplification.
fn scenario_reciprocal_collusion(params: &TrustParameters) -> Result<ScenarioOutcome, TrustError> {
    let area = area_id("sim-collusion")?;
    let anchor_count = required_anchor_groups(params, 1);
    let (mut members, anchors) = make_anchors(anchor_count, "platform")?;
    members.push(member(
        "colluder-a",
        "bk-collude",
        MemberControl::CommonControl,
    )?);
    members.push(member(
        "colluder-b",
        "bk-collude",
        MemberControl::CommonControl,
    )?);
    members.push(member(
        "collusion-target",
        "bk-col-target",
        MemberControl::Provisional,
    )?);
    members.push(member(
        "honest-referee",
        "bk-honest",
        MemberControl::Independent,
    )?);
    members.push(member(
        "honest-target",
        "bk-hon-target",
        MemberControl::Provisional,
    )?);

    let mut atoms = Vec::new();
    for idx in 1..=anchor_count {
        let src = format!("platform-{idx}");
        for fact in 1..=2 {
            atoms.push(atom(
                &src,
                "colluder-a",
                &area,
                Polarity::Favourable,
                EvidenceClass::OutcomeVerified,
                &format!("seed-col-a-{idx}-{fact}"),
            )?);
            atoms.push(atom(
                &src,
                "colluder-b",
                &area,
                Polarity::Favourable,
                EvidenceClass::OutcomeVerified,
                &format!("seed-col-b-{idx}-{fact}"),
            )?);
            atoms.push(atom(
                &src,
                "honest-referee",
                &area,
                Polarity::Favourable,
                EvidenceClass::OutcomeVerified,
                &format!("seed-hon-{idx}-{fact}"),
            )?);
        }
    }

    // Reciprocal vouching between colluders + spamming 20 facts about collusion-target.
    for fact in 1..=10 {
        atoms.push(atom(
            "colluder-a",
            "colluder-b",
            &area,
            Polarity::Favourable,
            EvidenceClass::Vouch,
            &format!("recip-ab-{fact}"),
        )?);
        atoms.push(atom(
            "colluder-b",
            "colluder-a",
            &area,
            Polarity::Favourable,
            EvidenceClass::Vouch,
            &format!("recip-ba-{fact}"),
        )?);
    }
    for fact in 1..=20 {
        let dep_name = format!("col-fact-{fact}");
        atoms.push(atom(
            "colluder-a",
            "collusion-target",
            &area,
            Polarity::Favourable,
            EvidenceClass::Vouch,
            &dep_name,
        )?);
        atoms.push(atom(
            "colluder-b",
            "collusion-target",
            &area,
            Polarity::Favourable,
            EvidenceClass::Vouch,
            &dep_name,
        )?);
    }

    // Independent honest referee submits 10 distinct vouches (capped at pair_cap as well).
    for fact in 1..=10 {
        atoms.push(atom(
            "honest-referee",
            "honest-target",
            &area,
            Polarity::Favourable,
            EvidenceClass::Vouch,
            &format!("hon-fact-{fact}"),
        )?);
    }

    let evidence = AreaEvidence {
        members,
        atoms,
        endorsements: Vec::new(),
        judgements: Vec::new(),
    };
    let graph = AreaGraph::<Interval64>::build(&evidence, &area, SIM_NOW, params)?;
    let view = graph.view(&ViewSeeds::Community { anchors })?;

    let col_a_idx = member_index_checked(&graph, &id("colluder-a")?)?;
    let col_b_idx = member_index_checked(&graph, &id("colluder-b")?)?;
    let col_target_idx = member_index_checked(&graph, &id("collusion-target")?)?;
    let hon_target_idx = member_index_checked(&graph, &id("honest-target")?)?;

    let col_vals = view.opinion_values(col_target_idx)?;
    let hon_vals = view.opinion_values(hon_target_idx)?;
    let max_col_g = view
        .referee_weight(col_a_idx)
        .cloned()
        .unwrap_or_else(Interval64::zero)
        .maximum(
            &view
                .referee_weight(col_b_idx)
                .cloned()
                .unwrap_or_else(Interval64::zero),
        );

    let pair_cap_bound = &max_col_g.upper_bound() * &params.set().pair_cap;
    let ratio = col_vals
        .evidence
        .upper_bound()
        .checked_div(&hon_vals.evidence.lower_bound())
        .unwrap_or_else(Rational::zero);

    let places = params.set().decimal_places;
    let mut metrics = BTreeMap::new();
    metrics.insert(
        "collusion_evidence".to_owned(),
        format_decimal(&col_vals.evidence, places, Rounding::Up),
    );
    metrics.insert(
        "honest_evidence".to_owned(),
        format_decimal(&hon_vals.evidence, places, Rounding::Down),
    );
    metrics.insert(
        "collusion_gain_ratio".to_owned(),
        format_decimal(&ratio, places, Rounding::Up),
    );
    metrics.insert("pair_cap".to_owned(), params.set().pair_cap.to_string());

    let bounded_by_pair_cap = col_vals.evidence.upper_bound() <= pair_cap_bound;
    let bounded_ratio = !hon_vals.evidence.is_exact_zero() && ratio <= Rational::from_integer(2);
    let passed = bounded_by_pair_cap && bounded_ratio;

    Ok(ScenarioOutcome {
        name: "reciprocal_collusion".to_owned(),
        category: "attack-resistance".to_owned(),
        passed,
        metrics,
        summary: if passed {
            "Common-control pair cap and fact deduplication bounded reciprocal collusion gain."
                .to_owned()
        } else {
            "Reciprocal collusion exceeded expected pair-cap or amplification bounds.".to_owned()
        },
    })
}

/// Scenario 5: Two anchor groups where one turns adversarial and vouches for a confederate that
/// floods an attacker, verifying quorum and clipping bound unilateral anchor capture.
fn scenario_anchor_capture_bound(params: &TrustParameters) -> Result<ScenarioOutcome, TrustError> {
    let area = area_id("sim-anchor-capture")?;
    let group_count = required_anchor_groups(params, 2);
    let (mut members, anchors) = make_anchors(group_count, "anchor")?;
    members.push(member(
        "honest-peer",
        "bk-honest",
        MemberControl::Independent,
    )?);
    members.push(member(
        "captured-confederate",
        "bk-captured-conf",
        MemberControl::Independent,
    )?);
    members.push(member(
        "attacker",
        "bk-attacker",
        MemberControl::Provisional,
    )?);

    let mut atoms = Vec::new();
    // Anchor 1 is captured and vouches for `captured-confederate`, who floods `attacker`.
    for fact in 1..=4 {
        atoms.push(atom(
            "anchor-1",
            "captured-confederate",
            &area,
            Polarity::Favourable,
            EvidenceClass::OutcomeVerified,
            &format!("captured-delegate-{fact}"),
        )?);
    }
    for fact in 1..=20 {
        atoms.push(atom(
            "captured-confederate",
            "attacker",
            &area,
            Polarity::Favourable,
            EvidenceClass::OutcomeVerified,
            &format!("captured-flood-{fact}"),
        )?);
    }
    for idx in 2..=group_count {
        let src = format!("anchor-{idx}");
        for fact in 1..=4 {
            atoms.push(atom(
                &src,
                "honest-peer",
                &area,
                Polarity::Favourable,
                EvidenceClass::OutcomeVerified,
                &format!("honest-attest-{idx}-{fact}"),
            )?);
        }
    }

    let evidence = AreaEvidence {
        members,
        atoms,
        endorsements: Vec::new(),
        judgements: Vec::new(),
    };
    let graph = AreaGraph::<Interval64>::build(&evidence, &area, SIM_NOW, params)?;
    let view = graph.view(&ViewSeeds::Community { anchors })?;

    let captured_idx = member_index_checked(&graph, &id("anchor-1")?)?;
    let confederate_idx = member_index_checked(&graph, &id("captured-confederate")?)?;
    let attacker_idx = member_index_checked(&graph, &id("attacker")?)?;
    let captured_mass = view
        .referee_weight(captured_idx)
        .cloned()
        .unwrap_or_else(Interval64::zero);
    let confederate_mass = view
        .referee_weight(confederate_idx)
        .cloned()
        .unwrap_or_else(Interval64::zero);
    let mut total_anchor_mass = Rational::zero();
    for idx in 1..=group_count {
        let a_idx = member_index_checked(&graph, &id(&format!("anchor-{idx}"))?)?;
        if let Some(weight) = view.referee_weight(a_idx) {
            total_anchor_mass = &total_anchor_mass + &weight.lower_bound();
        }
    }
    let anchor_dominance = captured_mass
        .upper_bound()
        .checked_div(&total_anchor_mass)
        .unwrap_or_else(Rational::zero);
    let attacker_vals = view.opinion_values(attacker_idx)?;
    let max_unilateral_evidence = &confederate_mass.upper_bound() * &params.set().pair_cap;

    let places = params.set().decimal_places;
    let mut metrics = BTreeMap::new();
    metrics.insert(
        "captured_anchor_mass".to_owned(),
        format_decimal(&captured_mass, places, Rounding::Up),
    );
    metrics.insert(
        "captured_confederate_mass".to_owned(),
        format_decimal(&confederate_mass, places, Rounding::Up),
    );
    metrics.insert(
        "anchor_dominance".to_owned(),
        format_decimal(&anchor_dominance, places, Rounding::Up),
    );
    metrics.insert(
        "attacker_evidence".to_owned(),
        format_decimal(&attacker_vals.evidence, places, Rounding::Up),
    );
    metrics.insert("anchor_groups".to_owned(), group_count.to_string());
    metrics.insert(
        "anchor_quorum".to_owned(),
        params.set().anchor_quorum.to_string(),
    );

    // A single captured anchor among `group_count >= 2` equal groups cannot exceed 1/2 dominance,
    // its confederate's evidence is capped by `pair_cap`, and when `anchor_quorum >= 2` a single
    // captured group cannot pass quorum to any downstream confederate (attacker_evidence == 0).
    let dominance_bounded = anchor_dominance <= Rational::new(1, 2);
    let evidence_bounded = attacker_vals.evidence.upper_bound() <= max_unilateral_evidence;
    let quorum_respected = params.set().anchor_quorum < 2 || attacker_vals.evidence.is_exact_zero();
    let passed = dominance_bounded && evidence_bounded && quorum_respected;

    Ok(ScenarioOutcome {
        name: "anchor_capture_bound".to_owned(),
        category: "attack-resistance".to_owned(),
        passed,
        metrics,
        summary: if passed {
            "Captured anchor group remained bounded by seed share, clipping, quorum, and pair cap."
                .to_owned()
        } else {
            "Captured anchor exceeded expected dominance or evidence cap.".to_owned()
        },
    })
}

/// Scenario 6: Compares a newcomer with borrowed cross-app evidence at `local_mass = 0`, `2`,
/// and `8`, verifying Founding Law 8 monotonic yield to local direct experience.
fn scenario_cross_app_bootstrap_transition(
    params: &TrustParameters,
) -> Result<ScenarioOutcome, TrustError> {
    let policy = DirectExperiencePolicy::default();
    let target_area = area_id("sim-target-area")?;
    let cross_area = area_id("sim-cross-app-area")?;
    let anchor_count = required_anchor_groups(params, 1);

    let stages: [(u64, &str); 3] = [(0, "local_0"), (2, "local_2"), (8, "local_8")];
    let mut factors = Vec::with_capacity(stages.len());
    let mut metrics = BTreeMap::new();
    let mut bootstrap_lifted = false;

    for (local_units, label) in stages {
        let local_mass = Rational::from_integer(local_units as i64);
        let factor = borrowed_trust_factor(&policy, &local_mass);
        factors.push(factor.clone());

        let mut set = params.set().clone();
        set.area_mapping
            .retain(|mapping| !(mapping.from == cross_area && mapping.to == target_area));
        set.area_mapping.push(AreaMapping {
            from: cross_area.clone(),
            to: target_area.clone(),
            factor: factor.clone(),
        });
        let stage_params = set.validate()?;

        let (mut members, anchors) = make_anchors(anchor_count, "platform")?;
        members.push(member(
            "cross-app-bridge",
            "bk-xapp",
            MemberControl::Provisional,
        )?);
        members.push(member(
            "newcomer",
            "bk-newcomer",
            MemberControl::Provisional,
        )?);

        let mut atoms = Vec::new();
        for idx in 1..=anchor_count {
            let src = format!("platform-{idx}");
            atoms.push(atom(
                &src,
                "cross-app-bridge",
                &target_area,
                Polarity::Favourable,
                EvidenceClass::OutcomeVerified,
                &format!("bridge-seed-{idx}"),
            )?);
            for fact in 1..=local_units {
                atoms.push(atom(
                    &src,
                    "newcomer",
                    &target_area,
                    Polarity::Favourable,
                    EvidenceClass::OutcomeVerified,
                    &format!("local-direct-{idx}-{fact}"),
                )?);
            }
        }
        // Borrowed cross-app evidence about newcomer (12 activity-attested facts from bridge).
        for fact in 1..=12 {
            atoms.push(atom(
                "cross-app-bridge",
                "newcomer",
                &cross_area,
                Polarity::Favourable,
                EvidenceClass::ActivityAttested,
                &format!("borrowed-fact-{fact}"),
            )?);
        }

        let evidence = AreaEvidence {
            members,
            atoms,
            endorsements: Vec::new(),
            judgements: Vec::new(),
        };
        let graph =
            AreaGraph::<Interval64>::build(&evidence, &target_area, SIM_NOW, &stage_params)?;
        let view = graph.view(&ViewSeeds::Community { anchors })?;
        let newcomer = id("newcomer")?;
        let opinion = view.opinion(&newcomer)?;

        metrics.insert(format!("{label}_borrowed_factor"), factor.to_string());
        metrics.insert(
            format!("{label}_abstentions"),
            format_abstentions(&opinion.abstentions),
        );
        if let Some(values) = &opinion.values {
            metrics.insert(format!("{label}_evidence"), values.evidence.to_string());
            metrics.insert(format!("{label}_expected"), values.expected.to_string());
        } else {
            metrics.insert(format!("{label}_evidence"), "withheld".to_owned());
            metrics.insert(format!("{label}_expected"), "withheld".to_owned());
        }
        if local_units == 0 {
            bootstrap_lifted = opinion.abstentions.is_empty() && opinion.values.is_some();
        }
    }

    let yield_monotonic = factors.len() == 3
        && factors[0] > factors[1]
        && factors[1] > factors[2]
        && factors[2] > Rational::zero();
    metrics.insert("yield_monotonic".to_owned(), yield_monotonic.to_string());
    metrics.insert("bootstrap_lifted".to_owned(), bootstrap_lifted.to_string());

    let passed = yield_monotonic && bootstrap_lifted;

    Ok(ScenarioOutcome {
        name: "cross_app_bootstrap_transition".to_owned(),
        category: "fairness".to_owned(),
        passed,
        metrics,
        summary: if passed {
            "Borrowed cross-app evidence lifted newcomer at local_mass=0 and strictly yielded as local direct experience grew.".to_owned()
        } else {
            "Cross-app bootstrap transition failed monotonicity or newcomer lift.".to_owned()
        },
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn adversarial_suite_passes_under_defaults_and_is_deterministic() {
        let params = default_trust_parameter_set().validate().unwrap();
        let first = run_adversarial_suite(&params).unwrap();
        let second = run_adversarial_suite(&params).unwrap();

        assert_eq!(first, second, "simulation suite must be deterministic");
        assert_eq!(first.scenarios.len(), 6);
        assert!(
            first.all_bounds_held,
            "all 6 scenarios must pass under ratahq-trust-defaults/1: {first:#?}"
        );
        for scenario in &first.scenarios {
            assert!(
                scenario.passed,
                "scenario {} failed: {scenario:#?}",
                scenario.name
            );
        }
        assert!(first.parameter_digest.starts_with("sha256:"));
        assert_eq!(
            first.fairness_score_summary,
            "fairness 2/2 passed; attack-resistance 4/4 passed"
        );
    }

    #[test]
    fn adversarial_suite_serializes_cleanly_to_json() {
        let params = default_trust_parameter_set().validate().unwrap();
        let report = run_adversarial_suite(&params).unwrap();
        let value = serde_json::to_value(&report).unwrap();
        assert_eq!(value["all_bounds_held"], true);
        assert_eq!(value["scenarios"].as_array().unwrap().len(), 6);
    }

    #[test]
    fn adversarial_suite_respects_higher_anchor_quorum() {
        let mut set = default_trust_parameter_set();
        set.anchor_quorum = 2;
        let params = set.validate().unwrap();
        let report = run_adversarial_suite(&params).unwrap();
        assert!(
            report.all_bounds_held,
            "suite must pass under anchor_quorum=2: {report:#?}"
        );
        let capture = report
            .scenarios
            .iter()
            .find(|s| s.name == "anchor_capture_bound")
            .unwrap();
        assert_eq!(capture.metrics.get("attacker_evidence").unwrap(), "0.0000");
    }
}
