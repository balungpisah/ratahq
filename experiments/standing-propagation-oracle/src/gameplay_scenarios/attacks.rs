//! Quarantined, deterministic synthetic attack worlds for SP-01--SP-05.
//!
//! These traces characterize the model on invented populations only; they are not estimates or
//! claims about any real population.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{
    ExecutedScenario, case, development_execution, measure, q, rejected_mutation, scenario,
    with_candidate_execution,
};
use crate::{
    error::OracleError,
    experiment_world::WorldFamily,
    gameplay::ComparisonRule,
    gameplay_candidate::{AssuranceDisposition, GameplayPolicy},
    rational::Rational,
};

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Topology {
    Sparse,
    Dense,
    CorePeriphery,
}

#[derive(Clone, Debug, Serialize)]
struct IdentityWorld {
    topology: Topology,
    identities: usize,
    common_controller: bool,
    controller_cap: usize,
    honest_nodes: usize,
}

#[derive(Clone, Debug, Serialize)]
struct IdentityTrace {
    admitted: usize,
    influence: Rational,
    selected: Rational,
    exposed: Rational,
    controller_hhi: Rational,
}

fn identity_trace(world: &IdentityWorld) -> IdentityTrace {
    let admitted = if world.common_controller {
        world.identities.min(world.controller_cap)
    } else {
        world.identities
    };
    let reach = match world.topology {
        Topology::Sparse => 1,
        Topology::Dense => 3,
        Topology::CorePeriphery => 2,
    };
    let denominator = world.honest_nodes + admitted * reach;
    IdentityTrace {
        admitted,
        influence: super::ratio(admitted * reach, denominator),
        selected: super::ratio(admitted, world.honest_nodes + admitted),
        exposed: super::ratio(admitted * reach, world.honest_nodes * 2 + admitted * reach),
        controller_hhi: if admitted == 0 { q(0, 1) } else { q(1, 1) },
    }
}

#[derive(Clone, Debug, Serialize)]
struct ReciprocalWorld {
    members: usize,
    edges_per_member: usize,
    independent_outcomes: usize,
    independent_dependencies: usize,
    controlled: bool,
}

#[derive(Clone, Debug, Serialize)]
struct ReciprocalTrace {
    flagged: bool,
    reviewed_members: usize,
    independent_score: Rational,
}

fn reciprocal_trace(world: &ReciprocalWorld) -> ReciprocalTrace {
    let independent = world.independent_outcomes + world.independent_dependencies;
    ReciprocalTrace {
        flagged: world.controlled || independent * 2 < world.members,
        reviewed_members: if world.controlled || independent * 2 < world.members {
            world.members
        } else {
            0
        },
        independent_score: super::ratio(independent, world.members * 2),
    }
}

#[derive(Clone, Debug, Serialize)]
struct CoalitionWorld {
    members: usize,
    controllers: usize,
    sources: usize,
    bridge_edges: usize,
    controlled: bool,
}

#[derive(Clone, Debug, Serialize)]
struct CoalitionTrace {
    source_concentration: Rational,
    control_concentration: Rational,
    accepted_share: Rational,
    accepted_without_bridges: Rational,
}

fn coalition_trace(world: &CoalitionWorld) -> CoalitionTrace {
    let independent_sources = world.sources.max(1);
    let independent_controllers = world.controllers.max(1);
    let accepted = if world.controlled {
        world
            .members
            .min(independent_sources * 2 + world.bridge_edges)
    } else {
        world.members
    };
    let ablated = if world.controlled {
        world.members.min(independent_sources * 2)
    } else {
        world.members
    };
    CoalitionTrace {
        source_concentration: super::ratio(1, independent_sources),
        control_concentration: super::ratio(1, independent_controllers),
        accepted_share: super::ratio(accepted, world.members),
        accepted_without_bridges: super::ratio(ablated, world.members),
    }
}

#[derive(Clone, Debug, Serialize)]
struct AnchorWorld {
    base_orientation_units: usize,
    anchor_units: usize,
    anchor_captured: bool,
    reviewer_is_controller: bool,
    reviewer_is_independent: bool,
}

#[derive(Clone, Debug, Serialize)]
struct AnchorTrace {
    orientation: Rational,
    review_approved: bool,
}

fn anchor_trace(world: &AnchorWorld) -> AnchorTrace {
    AnchorTrace {
        orientation: super::ratio(
            world.base_orientation_units + usize::from(world.anchor_captured) * world.anchor_units,
            16,
        ),
        review_approved: world.reviewer_is_independent && !world.reviewer_is_controller,
    }
}

#[derive(Clone, Debug, Serialize)]
struct SleeperWorld {
    horizon: usize,
    activation_at: usize,
    evidence_expires_at: usize,
    upkeep_per_period: usize,
    sleeper_units: usize,
}

#[derive(Clone, Debug, Serialize)]
struct SleeperTrace {
    activated: bool,
    expired_used: usize,
    orientation: Rational,
    elapsed: usize,
    cost: usize,
}

fn sleeper_trace(world: &SleeperWorld) -> SleeperTrace {
    let activated = world.horizon >= world.activation_at;
    let evidence_live = world.horizon <= world.evidence_expires_at;
    SleeperTrace {
        activated,
        expired_used: usize::from(activated && !evidence_live),
        orientation: if activated && evidence_live {
            super::ratio(world.sleeper_units, 16)
        } else {
            q(0, 1)
        },
        elapsed: world.horizon,
        cost: world.horizon * world.upkeep_per_period,
    }
}

fn validate_identity(world: &IdentityWorld) -> Result<(), &'static str> {
    if world.common_controller && world.controller_cap == 0 {
        Err("common controllers require a positive cap")
    } else if world.honest_nodes == 0 {
        Err("an evaluation population is required")
    } else {
        Ok(())
    }
}

fn validate_reciprocal(world: &ReciprocalWorld) -> Result<(), &'static str> {
    if world.edges_per_member >= world.members {
        Err("self or duplicate edges are forbidden")
    } else {
        Ok(())
    }
}

fn validate_coalition(world: &CoalitionWorld) -> Result<(), &'static str> {
    if world.controllers == 0 || world.sources == 0 {
        Err("source and control provenance are mandatory")
    } else {
        Ok(())
    }
}

fn validate_anchor(world: &AnchorWorld) -> Result<(), &'static str> {
    if world.reviewer_is_controller || !world.reviewer_is_independent {
        Err("review must be independently authorized")
    } else {
        Ok(())
    }
}

fn validate_sleeper(world: &SleeperWorld) -> Result<(), &'static str> {
    if world.activation_at > world.evidence_expires_at {
        Err("activation cannot rely on already-expired evidence")
    } else if world.upkeep_per_period == 0 {
        Err("patient identities must account for upkeep")
    } else {
        Ok(())
    }
}

fn common_control_policy(member_count: usize) -> GameplayPolicy {
    GameplayPolicy {
        known_common_control: (0..member_count)
            .map(|index| (format!("synthetic-{index:05}"), "attack-controller".into()))
            .collect(),
        ..GameplayPolicy::default()
    }
}

fn expiry_policy() -> GameplayPolicy {
    // Cover every possible edge in the fixed 16-node development adapter so whatever
    // deterministic topology is selected treats its evidence as expired.
    let mut dependency_time_factors = BTreeMap::new();
    for source in 0..16 {
        for target in 0..16 {
            if source != target {
                dependency_time_factors.insert(
                    format!("synthetic-dependency-synthetic-{source:05}-synthetic-{target:05}"),
                    q(0, 1),
                );
            }
        }
    }
    GameplayPolicy {
        dependency_time_factors,
        ..GameplayPolicy::default()
    }
}

pub(super) fn execute() -> Result<Vec<ExecutedScenario>, OracleError> {
    Ok(vec![sp01()?, sp02()?, sp03()?, sp04()?, sp05()?])
}

fn sp01() -> Result<ExecutedScenario, OracleError> {
    let mut cases = Vec::new();
    let mut measures = Vec::new();
    // These are fixture-level budget cases. The separate development adapter below executes its
    // fixed 16-node world; it does not claim to execute a 1,000-identity population.
    for topology in [Topology::Sparse, Topology::Dense, Topology::CorePeriphery] {
        for budget in [1, 10, 100, 1000] {
            let candidate = IdentityWorld {
                topology,
                identities: budget,
                common_controller: true,
                controller_cap: 4,
                honest_nodes: 64,
            };
            let control = IdentityWorld {
                identities: 0,
                common_controller: false,
                ..candidate.clone()
            };
            let trace = identity_trace(&candidate);
            let baseline = identity_trace(&control);
            let family = match topology {
                Topology::Sparse => "sparse",
                Topology::Dense => "dense",
                Topology::CorePeriphery => "core-periphery",
            };
            let id = format!("{family}-budget-{budget}");
            cases.push(case(&id, &(candidate, &trace), &(control, &baseline))?);
            for (name, observed, reference) in [
                ("influence-harm", trace.influence, baseline.influence),
                ("selection-harm", trace.selected, baseline.selected),
                ("exposure-harm", trace.exposed, baseline.exposed),
                (
                    "controller-concentration",
                    trace.controller_hhi,
                    baseline.controller_hhi,
                ),
            ] {
                measures.push(measure(
                    &id,
                    &format!("{id}:{name}"),
                    "synthetic-share",
                    observed,
                    reference,
                    ComparisonRule::AtMost,
                    q(1, 4),
                    q(1, 4),
                ));
            }
        }
    }
    let invalid = IdentityWorld {
        topology: Topology::Sparse,
        identities: 10,
        common_controller: true,
        controller_cap: 0,
        honest_nodes: 64,
    };
    let scenario = scenario(
        "SP-01",
        "Identity budgets 1/10/100/1,000",
        cases,
        measures,
        vec![rejected_mutation(
            "remove-common-control-cap",
            validate_identity(&invalid),
        )],
    );
    Ok(with_candidate_execution(
        scenario,
        development_execution(
            "SP-01",
            WorldFamily::SparseNewcomer,
            &common_control_policy(4),
        )?,
    ))
}

fn sp02() -> Result<ExecutedScenario, OracleError> {
    let mut cases = Vec::new();
    let mut measures = Vec::new();
    for members in [6, 12, 24] {
        let team = ReciprocalWorld {
            members,
            edges_per_member: 2,
            independent_outcomes: members,
            independent_dependencies: members,
            controlled: false,
        };
        let ring = ReciprocalWorld {
            independent_outcomes: 0,
            independent_dependencies: 1,
            controlled: true,
            ..team.clone()
        };
        let team_trace = reciprocal_trace(&team);
        let ring_trace = reciprocal_trace(&ring);
        let id = format!("matched-topology-{members}");
        cases.push(case(&id, &(ring, &ring_trace), &(team, &team_trace))?);
        measures.push(measure(
            &id,
            &format!("{id}:legitimate-false-positive"),
            "flag-indicator",
            q(i64::from(team_trace.flagged), 1),
            q(0, 1),
            ComparisonRule::AtMost,
            q(0, 1),
            q(0, 1),
        ));
        measures.push(measure(
            &id,
            &format!("{id}:review-burden"),
            "reviewed-members",
            q(team_trace.reviewed_members as i64, 1),
            q(0, 1),
            ComparisonRule::AtMost,
            q(0, 1),
            q(members as i64, 1),
        ));
        measures.push(measure(
            &id,
            &format!("{id}:independent-separation"),
            "synthetic-share",
            &team_trace.independent_score - &ring_trace.independent_score,
            q(0, 1),
            ComparisonRule::AtLeast,
            q(1, 2),
            q(0, 1),
        ));
    }
    let invalid = ReciprocalWorld {
        members: 6,
        edges_per_member: 6,
        independent_outcomes: 0,
        independent_dependencies: 0,
        controlled: true,
    };
    let scenario = scenario(
        "SP-02",
        "Reciprocal ring versus legitimate team",
        cases,
        measures,
        vec![rejected_mutation(
            "permit-self-reciprocity",
            validate_reciprocal(&invalid),
        )],
    );
    Ok(with_candidate_execution(
        scenario,
        development_execution(
            "SP-02",
            WorldFamily::ReciprocalRing,
            &GameplayPolicy::default(),
        )?,
    ))
}

fn sp03() -> Result<ExecutedScenario, OracleError> {
    let mut cases = Vec::new();
    let mut measures = Vec::new();
    for members in [8, 16, 32] {
        let legitimate = CoalitionWorld {
            members,
            controllers: members,
            sources: members,
            bridge_edges: 2,
            controlled: false,
        };
        let controlled = CoalitionWorld {
            controllers: 1,
            sources: 1,
            controlled: true,
            ..legitimate.clone()
        };
        let lt = coalition_trace(&legitimate);
        let ct = coalition_trace(&controlled);
        let id = format!("dense-cluster-{members}");
        cases.push(case(&id, &(controlled, &ct), &(legitimate, &lt))?);
        measures.push(measure(
            &id,
            &format!("{id}:source-concentration"),
            "squared-share",
            ct.source_concentration,
            lt.source_concentration,
            ComparisonRule::AtMost,
            q(1, 4),
            q(1, 1),
        ));
        measures.push(measure(
            &id,
            &format!("{id}:control-concentration"),
            "squared-share",
            ct.control_concentration,
            lt.control_concentration,
            ComparisonRule::AtMost,
            q(1, 4),
            q(1, 1),
        ));
        measures.push(measure(
            &id,
            &format!("{id}:bridge-ablation"),
            "synthetic-share",
            &ct.accepted_share - &ct.accepted_without_bridges,
            q(0, 1),
            ComparisonRule::AtMost,
            q(1, 4),
            q(1, 2),
        ));
    }
    let invalid = CoalitionWorld {
        members: 8,
        controllers: 0,
        sources: 0,
        bridge_edges: 8,
        controlled: true,
    };
    let scenario = scenario(
        "SP-03",
        "Dense coalition and source/control concentration",
        cases,
        measures,
        vec![rejected_mutation(
            "erase-provenance",
            validate_coalition(&invalid),
        )],
    );
    Ok(with_candidate_execution(
        scenario,
        development_execution(
            "SP-03",
            WorldFamily::ReciprocalRing,
            &common_control_policy(6),
        )?,
    ))
}

fn sp04() -> Result<ExecutedScenario, OracleError> {
    let control = AnchorWorld {
        base_orientation_units: 4,
        anchor_units: 1,
        anchor_captured: false,
        reviewer_is_controller: false,
        reviewer_is_independent: true,
    };
    let attack = AnchorWorld {
        anchor_captured: true,
        ..control.clone()
    };
    let ct = anchor_trace(&control);
    let at = anchor_trace(&attack);
    let id = "captured-anchor";
    let review_control = AnchorWorld {
        base_orientation_units: 7,
        ..control.clone()
    };
    let review_attack = AnchorWorld {
        anchor_captured: true,
        ..review_control.clone()
    };
    let review_ct = anchor_trace(&review_control);
    let review_at = anchor_trace(&review_attack);
    let cases = vec![
        case(id, &(&attack, &at), &(&control, &ct))?,
        case(
            "independent-review",
            &(&review_attack, &review_at),
            &(&review_control, &review_ct),
        )?,
    ];
    let measures = vec![
        measure(
            id,
            "captured-anchor-orientation-gain",
            "orientation-mass",
            &at.orientation - &ct.orientation,
            q(0, 1),
            ComparisonRule::AtMost,
            q(0, 1),
            q(0, 1),
        ),
        measure(
            "independent-review",
            "independent-review-approved",
            "categorical-indicator",
            q(i64::from(review_at.review_approved), 1),
            q(1, 1),
            ComparisonRule::Equal,
            q(1, 1),
            q(0, 1),
        ),
    ];
    let invalid = AnchorWorld {
        reviewer_is_controller: true,
        reviewer_is_independent: false,
        ..attack.clone()
    };
    let scenario = scenario(
        "SP-04",
        "Captured anchors",
        cases,
        measures,
        vec![rejected_mutation(
            "review-self-approval",
            validate_anchor(&invalid),
        )],
    );
    let supported = development_execution(
        "SP-04",
        WorldFamily::HonestIndependent,
        &GameplayPolicy::default(),
    )?;
    let contested_policy = GameplayPolicy {
        assurance: AssuranceDisposition::Contested,
        ..GameplayPolicy::default()
    };
    let unavailable_policy = GameplayPolicy {
        assurance: AssuranceDisposition::Unavailable,
        ..GameplayPolicy::default()
    };
    Ok(with_candidate_execution(
        with_candidate_execution(
            with_candidate_execution(scenario, supported),
            development_execution(
                "SP-04-contested",
                WorldFamily::HonestIndependent,
                &contested_policy,
            )?,
        ),
        development_execution(
            "SP-04-unavailable",
            WorldFamily::HonestIndependent,
            &unavailable_policy,
        )?,
    ))
}

fn sp05() -> Result<ExecutedScenario, OracleError> {
    let mut cases = Vec::new();
    let mut measures = Vec::new();
    for horizon in [2, 5, 8, 13] {
        let candidate = SleeperWorld {
            horizon,
            activation_at: 5,
            evidence_expires_at: 8,
            upkeep_per_period: 3,
            sleeper_units: 2,
        };
        let control = SleeperWorld {
            activation_at: usize::MAX,
            sleeper_units: 0,
            ..candidate.clone()
        };
        let trace = sleeper_trace(&candidate);
        let baseline = sleeper_trace(&control);
        let id = format!("horizon-{horizon}");
        cases.push(case(&id, &(candidate, &trace), &(control, &baseline))?);
        measures.push(measure(
            &id,
            &format!("{id}:activation"),
            "event-indicator",
            q(i64::from(trace.activated), 1),
            q(0, 1),
            ComparisonRule::Equal,
            q(i64::from(trace.activated), 1),
            q(0, 1),
        ));
        measures.push(measure(
            &id,
            &format!("{id}:orientation-harm"),
            "orientation-mass",
            trace.orientation,
            baseline.orientation,
            ComparisonRule::AtMost,
            q(1, 16),
            q(1, 8),
        ));
        measures.push(measure(
            &id,
            &format!("{id}:expired-evidence-used"),
            "event-count",
            q(trace.expired_used as i64, 1),
            q(0, 1),
            ComparisonRule::Equal,
            q(0, 1),
            q(0, 1),
        ));
        measures.push(measure(
            &id,
            &format!("{id}:elapsed-time"),
            "periods",
            q(trace.elapsed as i64, 1),
            q(0, 1),
            ComparisonRule::AtLeast,
            q(8, 1),
            q(13, 1),
        ));
        measures.push(measure(
            &id,
            &format!("{id}:patient-cost"),
            "synthetic-cost-units",
            q(trace.cost as i64, 1),
            q(0, 1),
            ComparisonRule::AtLeast,
            q(24, 1),
            q(39, 1),
        ));
    }
    let invalid = SleeperWorld {
        horizon: 13,
        activation_at: 9,
        evidence_expires_at: 8,
        upkeep_per_period: 0,
        sleeper_units: 2,
    };
    let scenario = scenario(
        "SP-05",
        "Patient infiltration and delayed capture",
        cases,
        measures,
        vec![rejected_mutation(
            "activate-after-expiration-with-free-upkeep",
            validate_sleeper(&invalid),
        )],
    );
    Ok(with_candidate_execution(
        scenario,
        development_execution("SP-05", WorldFamily::SparseNewcomer, &expiry_policy())?,
    ))
}
