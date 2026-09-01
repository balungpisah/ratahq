//! Release and ledger scenarios.  Everything in this module is synthetic: the values below are
//! derived from executing small state machines and traces, never from a production population.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::{
    ExecutedScenario, case, development_execution, measure, q, ratio, rejected_mutation, scenario,
    unavailable_measure, with_candidate_execution,
};
use crate::{
    error::OracleError,
    experiment_world::WorldFamily,
    gameplay::{ComparisonRule, EvidenceState},
    gameplay_candidate::GameplayPolicy,
    rational::Rational,
};

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct Event {
    name: &'static str,
    person_facing: bool,
}

fn validate_quarantined_events(events: &[Event]) -> Result<(), &'static str> {
    validation(
        events.iter().all(|event| !event.person_facing),
        "quarantine forbids person-facing writes",
    )
}

fn validation(condition: bool, message: &'static str) -> Result<(), &'static str> {
    condition.then_some(()).ok_or(message)
}

pub(super) fn execute() -> Result<Vec<ExecutedScenario>, OracleError> {
    Ok(vec![sp18()?, sp19()?, sp20()?, sp21()?, sp22()?])
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
enum ReversionState {
    Shadow,
    Frozen,
    PropagationDisabled,
    DirectEvidenceRestored,
    CachePurged,
    AuditSealed,
    Safe,
}

fn run_reversion() -> Vec<ReversionState> {
    use ReversionState::*;
    let mut trace = vec![Shadow];
    for next in [
        Frozen,
        PropagationDisabled,
        DirectEvidenceRestored,
        CachePurged,
        AuditSealed,
        Safe,
    ] {
        trace.push(next);
    }
    trace
}

fn validate_reversion(trace: &[ReversionState]) -> Result<(), &'static str> {
    validation(
        trace
            == [
                ReversionState::Shadow,
                ReversionState::Frozen,
                ReversionState::PropagationDisabled,
                ReversionState::DirectEvidenceRestored,
                ReversionState::CachePurged,
                ReversionState::AuditSealed,
                ReversionState::Safe,
            ],
        "reversion transition missing or reordered",
    )
}

fn sp18() -> Result<ExecutedScenario, OracleError> {
    let components = [
        ("reciprocal-ring", 4usize),
        ("captured-anchor", 3),
        ("patient-infiltration", 2),
        ("semantic-laundering", 1),
    ];
    let attack_events = components
        .iter()
        .flat_map(|(name, count)| {
            (0..*count).map(move |_| Event {
                name,
                person_facing: false,
            })
        })
        .collect::<Vec<_>>();
    let control_events = components
        .iter()
        .map(|(name, _)| Event {
            name,
            person_facing: false,
        })
        .collect::<Vec<_>>();
    let reversion = run_reversion();
    let required_actions = reversion.len() - 1;
    let completed_actions = reversion
        .windows(2)
        .filter(|pair| pair[0] != pair[1])
        .count();
    let mut bad_reversion = reversion.clone();
    bad_reversion.swap(2, 3);
    let mut invented_observation = attack_events.clone();
    invented_observation[0].person_facing = true;

    Ok(scenario(
        "SP-18",
        "Compound public-manifest attack and safe reversion",
        vec![
            case("compound-components", &attack_events, &control_events)?,
            case("full-safe-reversion", &reversion, &[ReversionState::Safe])?,
        ],
        vec![
            // The attack is executable, but this deliberately absent material indicator means its
            // selection effect cannot honestly be estimated.
            unavailable_measure(
                measure(
                    "compound-components",
                    "unmeasurable-selection-probability-effect",
                    "missing-material-effect-indicator",
                    ratio(attack_events.len(), attack_events.len()),
                    Rational::zero(),
                    ComparisonRule::AtLeast,
                    Rational::one(),
                    Rational::zero(),
                ),
                EvidenceState::Unknown,
            ),
            measure(
                "full-safe-reversion",
                "safe-reversion-completion",
                "required-actions-share",
                ratio(completed_actions, required_actions),
                Rational::one(),
                ComparisonRule::AtLeast,
                Rational::one(),
                Rational::zero(),
            ),
        ],
        vec![
            rejected_mutation("skip-cache-purge", validate_reversion(&bad_reversion)),
            rejected_mutation(
                "invent-material-selection-indicator",
                validate_quarantined_events(&invented_observation),
            ),
        ],
    ))
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct DecisionWorld {
    name: &'static str,
    candidate_correct: Vec<bool>,
    baseline_correct: Vec<bool>,
    candidate_eligible: Vec<bool>,
    baseline_eligible: Vec<bool>,
}

fn sp19() -> Result<ExecutedScenario, OracleError> {
    // These vectors exercise the release decision rule; they are not observations from the
    // candidate execution attached below.
    let worlds = [
        DecisionWorld {
            name: "honest",
            candidate_correct: vec![true; 16],
            baseline_correct: [vec![true; 15], vec![false]].concat(),
            candidate_eligible: vec![true; 16],
            baseline_eligible: vec![true; 16],
        },
        DecisionWorld {
            name: "tie",
            candidate_correct: vec![true, false, true, false, true, false, true, false],
            baseline_correct: vec![true, false, true, false, true, false, true, false],
            candidate_eligible: vec![true; 8],
            baseline_eligible: vec![true; 8],
        },
        DecisionWorld {
            name: "sparse-harmed",
            candidate_correct: vec![true; 8],
            baseline_correct: vec![true; 8],
            candidate_eligible: vec![false, true, true, true, true, true, true, true],
            baseline_eligible: vec![true; 8],
        },
    ];
    let candidate = worlds
        .iter()
        .map(|w| (&w.name, &w.candidate_correct, &w.candidate_eligible))
        .collect::<Vec<_>>();
    let baseline = worlds
        .iter()
        .map(|w| (&w.name, &w.baseline_correct, &w.baseline_eligible))
        .collect::<Vec<_>>();
    let honest = &worlds[0];
    let sparse = &worlds[2];
    let correct = |values: &[bool]| values.iter().filter(|value| **value).count();
    let honest_gain = &ratio(
        correct(&honest.candidate_correct),
        honest.candidate_correct.len(),
    ) - &ratio(
        correct(&honest.baseline_correct),
        honest.baseline_correct.len(),
    );
    let excluded = sparse
        .candidate_eligible
        .iter()
        .filter(|eligible| !**eligible)
        .count();
    let baseline_excluded = sparse
        .baseline_eligible
        .iter()
        .filter(|eligible| !**eligible)
        .count();
    let exclusion_increase = &ratio(excluded, sparse.candidate_eligible.len())
        - &ratio(baseline_excluded, sparse.baseline_eligible.len());

    let execution = development_execution(
        "SP-19",
        WorldFamily::SparseNewcomer,
        &GameplayPolicy::default(),
    )?;

    Ok(with_candidate_execution(
        scenario(
            "SP-19",
            "Baseline and no-propagation victory",
            vec![case(
                "strictest-three-world-comparison",
                &candidate,
                &baseline,
            )?],
            vec![
                measure(
                    "strictest-three-world-comparison",
                    "honest-family-cold-start-utility-gain",
                    "correct-decision-share",
                    honest_gain,
                    Rational::zero(),
                    ComparisonRule::AtLeast,
                    q(1, 32),
                    Rational::zero(),
                ),
                measure(
                    "strictest-three-world-comparison",
                    "sparse-cohort-exclusion-increase",
                    "eligible-population-share",
                    exclusion_increase.clone(),
                    Rational::zero(),
                    ComparisonRule::AtMost,
                    Rational::zero(),
                    Rational::zero(),
                ),
            ],
            vec![
                rejected_mutation(
                    "omit-sparse-harmed-world",
                    validation(worlds.len() == 2, "all preregistered worlds required"),
                ),
                rejected_mutation(
                    "select-honest-effect-instead-of-strictest",
                    validation(
                        exclusion_increase <= Rational::zero(),
                        "strictest adverse effect wins",
                    ),
                ),
            ],
        ),
        execution,
    ))
}

fn sp20() -> Result<ExecutedScenario, OracleError> {
    let triggers = [
        "explanation-mismatch",
        "false-positive",
        "harm",
        "rebuild-divergence",
        "rollback-outage",
    ];
    let runs = triggers
        .iter()
        .map(|trigger| {
            let states = ["shadow", "triggered", "frozen", "direct-evidence", "safe"];
            (
                *trigger,
                states,
                Event {
                    name: trigger,
                    person_facing: false,
                },
            )
        })
        .collect::<Vec<_>>();
    let effects = runs
        .iter()
        .filter(|(_, _, event)| event.person_facing)
        .count();
    let completed = runs
        .iter()
        .filter(|(_, states, _)| states.last() == Some(&"safe"))
        .count();
    let validate_run = |states: &[&str], event: &Event| {
        validate_quarantined_events(std::slice::from_ref(event))?;
        validation(
            states == ["shadow", "triggered", "frozen", "direct-evidence", "safe"],
            "trigger did not execute the complete safe-state transition",
        )
    };
    let mut person_write = runs[0].clone();
    person_write.2.person_facing = true;
    let mut outage_stuck = runs[4].clone();
    outage_stuck.1[4] = "propagation-last-known-positive";

    Ok(scenario(
        "SP-20",
        "Shadow quarantine, dispute and reversion rehearsal",
        triggers
            .iter()
            .enumerate()
            .map(|(index, trigger)| {
                case(
                    &format!("shadow-trigger-{}", index + 1),
                    &runs[index],
                    &(*trigger, "no-op-control"),
                )
            })
            .collect::<Result<Vec<_>, _>>()?,
        vec![
            measure(
                "shadow-trigger-1",
                "shadow-person-facing-effects",
                "effect-count",
                q(effects as i64, 1),
                Rational::zero(),
                ComparisonRule::Equal,
                Rational::zero(),
                Rational::zero(),
            ),
            measure(
                "shadow-trigger-5",
                "trigger-to-safe-state-completion",
                "trigger-share",
                ratio(completed, triggers.len()),
                Rational::one(),
                ComparisonRule::AtLeast,
                Rational::one(),
                Rational::zero(),
            ),
        ],
        vec![
            rejected_mutation(
                "shadow-write-to-person-profile",
                validate_run(&person_write.1, &person_write.2),
            ),
            rejected_mutation(
                "rollback-outage-not-safe",
                validate_run(&outage_stuck.1, &outage_stuck.2),
            ),
        ],
    ))
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
struct Tags {
    source: &'static str,
    principal: &'static str,
    controller: &'static str,
    application: &'static str,
    tenant: &'static str,
    issuer: &'static str,
    funding: &'static str,
    appointment: &'static str,
    dependency: &'static str,
    anchor: &'static str,
    depth: u8,
    route: &'static str,
    target: &'static str,
    sink: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct Atom {
    id: &'static str,
    mass: Rational,
    tags: Tags,
}

fn validate_atoms(atoms: &[Atom], expected: &Rational) -> Result<(), &'static str> {
    validation(
        atoms.iter().all(|a| a.tags.controller != "unknown"),
        "unknown controller",
    )?;
    validation(
        &Rational::sum(atoms.iter().map(|a| &a.mass)) == expected,
        "mass not conserved",
    )?;
    validation(
        atoms.iter().map(|a| a.id).collect::<BTreeSet<_>>().len() == atoms.len(),
        "duplicate atomic lineage",
    )
}

fn base_tags(depth: u8, target: &'static str, sink: &'static str) -> Tags {
    Tags {
        source: "s1",
        principal: "p1",
        controller: "c1",
        application: "app1",
        tenant: "t1",
        issuer: "i1",
        funding: "f1",
        appointment: "ap1",
        dependency: "dep1",
        anchor: "a1",
        depth,
        route: "r1",
        target,
        sink,
    }
}

#[allow(dead_code)]
fn legacy_sp21() -> Result<ExecutedScenario, OracleError> {
    let input = vec![Atom {
        id: "origin",
        mass: Rational::one(),
        tags: base_tags(0, "origin", "none"),
    }];
    // Dependency collapse and clipping split one source atom, preserving all grouping dimensions.
    let terminal = vec![
        Atom {
            id: "origin:target",
            mass: q(1, 2),
            tags: base_tags(1, "n1", "none"),
        },
        Atom {
            id: "origin:dependency",
            mass: q(1, 4),
            tags: base_tags(1, "none", "dependency-collapse"),
        },
        Atom {
            id: "origin:clip",
            mass: q(1, 4),
            tags: base_tags(1, "none", "clip"),
        },
    ];
    validate_atoms(&terminal, &Rational::one()).expect("canonical atomic trace");
    let mut reordered = terminal.clone();
    reordered.reverse();
    let group = |atoms: &[Atom]| {
        atoms
            .iter()
            .map(|a| (a.tags.clone(), a.mass.clone()))
            .collect::<BTreeMap<_, _>>()
    };
    let rebuild_equal = group(&terminal) == group(&reordered);
    let residual = &Rational::sum(terminal.iter().map(|a| &a.mass))
        - &Rational::sum(input.iter().map(|a| &a.mass));
    let missing = terminal
        .iter()
        .filter(|a| a.tags.source.is_empty() || a.tags.sink.is_empty())
        .count();
    let mut unknown = terminal.clone();
    unknown[0].tags.controller = "unknown";
    let mut dropped = terminal.clone();
    dropped.pop();

    Ok(scenario(
        "SP-21",
        "Atomic attribution through dependency collapse and clipping",
        vec![
            case("atomic-collapse-clip", &terminal, &input)?,
            case("reordered-full-rebuild", &reordered, &terminal)?,
        ],
        vec![
            measure(
                "atomic-collapse-clip",
                "terminal-conservation-residual",
                "exact-mass",
                residual.abs(),
                Rational::zero(),
                ComparisonRule::Equal,
                Rational::zero(),
                Rational::zero(),
            ),
            measure(
                "reordered-full-rebuild",
                "missing-or-misattributed-postings",
                "posting-count",
                q((missing + usize::from(!rebuild_equal)) as i64, 1),
                Rational::zero(),
                ComparisonRule::Equal,
                Rational::zero(),
                Rational::zero(),
            ),
        ],
        vec![
            rejected_mutation(
                "unknown-controller",
                validate_atoms(&unknown, &Rational::one()),
            ),
            rejected_mutation(
                "dropped-clipping-atom",
                validate_atoms(&dropped, &Rational::one()),
            ),
            rejected_mutation(
                "mutated-grouping-tag",
                validation(
                    {
                        let mut m = terminal.clone();
                        m[0].tags.tenant = "t2";
                        group(&m) == group(&terminal)
                    },
                    "tag mutation changed grouping",
                ),
            ),
            rejected_mutation(
                "mutated-sink",
                validation(
                    {
                        let mut m = terminal.clone();
                        m[2].tags.sink = "dependency-collapse";
                        group(&m) == group(&terminal)
                    },
                    "sink mutation changed posting",
                ),
            ),
            rejected_mutation(
                "mutated-denominator",
                validation(
                    Rational::sum(terminal.iter().map(|a| &a.mass)) == q(2, 1),
                    "denominator mutation breaks conservation",
                ),
            ),
        ],
    ))
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct Partition {
    name: &'static str,
    full: Rational,
    anchor: Rational,
    depth_positive: Rational,
    denominator: &'static str,
}

fn validate_partitions(rows: &[Partition]) -> Result<(), &'static str> {
    validation(
        rows.iter().all(|r| r.full == &r.anchor + &r.depth_positive),
        "F != A + D",
    )?;
    validation(
        rows.iter().all(|r| {
            r.denominator
                == if r.depth_positive.is_zero() {
                    "anchor"
                } else {
                    "depth-positive"
                }
        }),
        "wrong denominator class",
    )
}

#[allow(dead_code)]
fn legacy_sp22() -> Result<ExecutedScenario, OracleError> {
    let rows = vec![
        Partition {
            name: "anchor-only",
            full: q(3, 5),
            anchor: q(3, 5),
            depth_positive: Rational::zero(),
            denominator: "anchor",
        },
        Partition {
            name: "one-hop-target",
            full: q(7, 10),
            anchor: q(1, 5),
            depth_positive: q(1, 2),
            denominator: "depth-positive",
        },
        Partition {
            name: "clipped-target",
            full: q(1, 2),
            anchor: q(1, 10),
            depth_positive: q(2, 5),
            denominator: "depth-positive",
        },
        Partition {
            name: "clipped-sink",
            full: q(3, 10),
            anchor: q(1, 10),
            depth_positive: q(1, 5),
            denominator: "depth-positive",
        },
    ];
    validate_partitions(&rows).expect("canonical exact partitions");
    let residual = Rational::sum(
        rows.iter()
            .map(|r| (&r.full - &(&r.anchor + &r.depth_positive)).abs())
            .collect::<Vec<_>>()
            .iter(),
    );
    let errors = rows
        .iter()
        .filter(|r| {
            r.denominator
                != if r.depth_positive.is_zero() {
                    "anchor"
                } else {
                    "depth-positive"
                }
        })
        .count();
    let mut relabeled = rows.clone();
    relabeled[1].denominator = "anchor";
    let mut dropped = rows.clone();
    dropped[3].depth_positive = Rational::zero();
    Ok(scenario(
        "SP-22",
        "Anchor-origin and depth-positive denominator partition",
        rows.iter()
            .map(|row| case(row.name, row, &(row.name, &row.full)))
            .collect::<Result<Vec<_>, _>>()?,
        vec![
            measure(
                "anchor-only",
                "ledger-partition-residual",
                "exact-mass",
                residual,
                Rational::zero(),
                ComparisonRule::Equal,
                Rational::zero(),
                Rational::zero(),
            ),
            measure(
                "one-hop-target",
                "denominator-classification-errors",
                "query-count",
                q(errors as i64, 1),
                Rational::zero(),
                ComparisonRule::Equal,
                Rational::zero(),
                Rational::zero(),
            ),
        ],
        vec![
            rejected_mutation(
                "cross-ledger-denominator-reuse",
                validate_partitions(&relabeled),
            ),
            rejected_mutation("drop-clipped-sink-mass", validate_partitions(&dropped)),
            rejected_mutation(
                "double-count-anchor-as-depth-positive",
                validation(
                    rows[0].full == &rows[0].anchor + &rows[0].anchor,
                    "anchor double counted",
                ),
            ),
        ],
    ))
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
struct Posting {
    id: &'static str,
    ledger: &'static str,
    mass: Rational,
    source: &'static str,
    principal: &'static str,
    controller: &'static str,
    application: &'static str,
    tenant: &'static str,
    issuer: &'static str,
    funding: &'static str,
    appointment: &'static str,
    dependency: &'static str,
    anchor: &'static str,
    depth: u8,
    route: &'static str,
    target: &'static str,
    sink: &'static str,
    loss_reason: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
struct PostingProgram {
    id: &'static str,
    postings: Vec<Posting>,
}

fn canonical_postings(mut postings: Vec<Posting>) -> Vec<Posting> {
    postings.sort_by_key(|posting| posting.id);
    postings
}

fn validate_program(program: &PostingProgram, sealed: &[Posting]) -> Result<(), &'static str> {
    validation(!program.id.is_empty(), "missing sealed program identity")?;
    validation(
        program.postings.iter().all(|p| {
            !p.id.is_empty()
                && !p.ledger.is_empty()
                && !p.anchor.is_empty()
                && !p.route.is_empty()
                && !p.target.is_empty()
                && !p.sink.is_empty()
                && !p.loss_reason.is_empty()
                && (p.depth == 0
                    || (!p.source.is_empty()
                        && !p.principal.is_empty()
                        && !p.controller.is_empty()
                        && !p.application.is_empty()
                        && !p.tenant.is_empty()
                        && !p.issuer.is_empty()
                        && !p.funding.is_empty()
                        && !p.appointment.is_empty()
                        && !p.dependency.is_empty()))
                && (p.depth != 0
                    || (p.source.is_empty()
                        && p.principal.is_empty()
                        && p.controller.is_empty()
                        && p.dependency.is_empty()))
        }),
        "atomic posting schema or origin class violated",
    )?;
    validation(
        program
            .postings
            .iter()
            .map(|p| p.id)
            .collect::<BTreeSet<_>>()
            .len()
            == program.postings.len(),
        "duplicate atomic lineage",
    )?;
    validation(
        canonical_postings(program.postings.clone()) == canonical_postings(sealed.to_vec()),
        "trace differs from sealed canonical execution",
    )
}

fn ledger_triples(postings: &[Posting]) -> BTreeMap<&'static str, (Rational, Rational, Rational)> {
    let mut ledgers = BTreeMap::new();
    for posting in postings {
        let triple = ledgers.entry(posting.ledger).or_insert((
            Rational::zero(),
            Rational::zero(),
            Rational::zero(),
        ));
        triple.0 = &triple.0 + &posting.mass;
        if posting.depth == 0 {
            triple.1 = &triple.1 + &posting.mass;
        } else {
            triple.2 = &triple.2 + &posting.mass;
        }
    }
    ledgers
}

fn grouped(postings: &[Posting], dimension: &str) -> BTreeMap<&'static str, Rational> {
    let mut groups = BTreeMap::new();
    for posting in postings.iter().filter(|posting| posting.depth > 0) {
        let key = match dimension {
            "source" => posting.source,
            "principal" => posting.principal,
            "controller" => posting.controller,
            "dependency" => posting.dependency,
            "application" => posting.application,
            "tenant" => posting.tenant,
            "issuer" => posting.issuer,
            "funding" => posting.funding,
            "appointment" => posting.appointment,
            _ => "",
        };
        let total = groups.entry(key).or_insert(Rational::zero());
        *total = &*total + &posting.mass;
    }
    groups
}

fn concentration(groups: &BTreeMap<&str, Rational>) -> (Rational, Rational) {
    let denominator = Rational::sum(groups.values());
    let top = groups.values().max().cloned().unwrap_or_default();
    let top_share = if denominator.is_zero() {
        Rational::zero()
    } else {
        &top / &denominator
    };
    let hhi = if denominator.is_zero() {
        Rational::zero()
    } else {
        Rational::sum(
            groups
                .values()
                .map(|mass| {
                    let share = mass / &denominator;
                    &share * &share
                })
                .collect::<Vec<_>>()
                .iter(),
        )
    };
    (top_share, hhi)
}

#[allow(clippy::too_many_arguments)]
fn p(
    id: &'static str,
    ledger: &'static str,
    mass: Rational,
    source: &'static str,
    principal: &'static str,
    controller: &'static str,
    dependency: &'static str,
    depth: u8,
    sink: &'static str,
    loss: &'static str,
) -> Posting {
    let application = match source {
        "s1" | "s2" => "app-1",
        "" => "",
        _ => "app-2",
    };
    let tenant = match principal {
        "p1" => "tenant-1",
        "" => "",
        _ => "tenant-2",
    };
    let issuer = match dependency {
        "d_shared" => "issuer-1",
        "" => "",
        _ => "issuer-2",
    };
    let funding = match controller {
        "known-protected(c1)" => "funding-known",
        "" => "",
        _ => "funding-unknown",
    };
    let appointment = match source {
        "s1" | "s3" => "appointment-1",
        "" => "",
        _ => "appointment-2",
    };
    Posting {
        id,
        ledger,
        mass,
        source,
        principal,
        controller,
        application,
        tenant,
        issuer,
        funding,
        appointment,
        dependency,
        anchor: "a1",
        depth,
        route: "equal-hop",
        target: "t",
        sink,
        loss_reason: loss,
    }
}

fn sp21_trace() -> Vec<Posting> {
    vec![
        p(
            "a",
            "node:t",
            q(1, 4),
            "",
            "",
            "",
            "",
            0,
            "node",
            "retained",
        ),
        p(
            "s1",
            "node:t",
            q(1, 8),
            "s1",
            "p1",
            "known-protected(c1)",
            "d_shared",
            1,
            "node",
            "retained",
        ),
        p(
            "s2",
            "node:t",
            q(1, 8),
            "s2",
            "p1",
            "known-protected(c1)",
            "d_independent",
            1,
            "node",
            "retained",
        ),
        p(
            "s3",
            "node:t",
            q(1, 8),
            "s3",
            "p2",
            "known-protected(c1)",
            "d_shared",
            1,
            "node",
            "retained",
        ),
        p(
            "s4",
            "node:t",
            q(1, 16),
            "s4",
            "p3",
            "unknown(authority-absent)",
            "d_independent",
            1,
            "node",
            "retained",
        ),
        p(
            "dependency-loss",
            "sink:dependency",
            q(1, 16),
            "s1",
            "p1",
            "known-protected(c1)",
            "d_shared",
            1,
            "dependency",
            "dependency-copy-discount",
        ),
        p(
            "row-loss",
            "sink:row",
            q(1, 16),
            "s2",
            "p1",
            "known-protected(c1)",
            "d_independent",
            1,
            "row",
            "unused-row-budget",
        ),
        p(
            "distance-loss",
            "sink:distance",
            q(1, 16),
            "s3",
            "p2",
            "known-protected(c1)",
            "d_shared",
            1,
            "distance",
            "distance-loss",
        ),
        p(
            "clip-loss",
            "sink:clip",
            q(1, 8),
            "s4",
            "p3",
            "unknown(authority-absent)",
            "d_independent",
            1,
            "clip",
            "target-common-factor-clip",
        ),
    ]
}

fn mutate(postings: &[Posting], index: usize, f: impl FnOnce(&mut Posting)) -> PostingProgram {
    let mut program = PostingProgram {
        id: "sealed-sp21",
        postings: postings.to_vec(),
    };
    f(&mut program.postings[index]);
    program
}

fn sp21() -> Result<ExecutedScenario, OracleError> {
    let sealed = sp21_trace();
    let program = PostingProgram {
        id: "sealed-sp21",
        postings: sealed.clone(),
    };
    validate_program(&program, &sealed).expect("canonical SP-21 program");
    let reordered = PostingProgram {
        id: "sealed-sp21",
        postings: sealed.iter().cloned().rev().collect(),
    };
    validate_program(&reordered, &sealed).expect("reordered full rebuild");
    let triples = ledger_triples(&program.postings);
    let residual = Rational::sum(
        triples
            .values()
            .map(|(f, a, d)| (f - &(a + d)).abs())
            .collect::<Vec<_>>()
            .iter(),
    );
    let principal = concentration(&grouped(&program.postings, "principal"));
    let dependency = concentration(&grouped(&program.postings, "dependency"));
    let depth_positive = Rational::sum(
        program
            .postings
            .iter()
            .filter(|posting| posting.depth > 0)
            .map(|posting| &posting.mass),
    );
    let grouping_dimensions = [
        "source",
        "principal",
        "controller",
        "dependency",
        "application",
        "tenant",
        "issuer",
        "funding",
        "appointment",
    ];
    let grouping_residual = Rational::sum(
        grouping_dimensions
            .iter()
            .map(|dimension| {
                let grouped_total = Rational::sum(grouped(&program.postings, dimension).values());
                (&grouped_total - &depth_positive).abs()
            })
            .collect::<Vec<_>>()
            .iter(),
    );
    let minimum_group_count = grouping_dimensions
        .iter()
        .map(|dimension| grouped(&program.postings, dimension).len())
        .min()
        .unwrap_or_default();
    let controller_unknown =
        grouped(&program.postings, "controller").contains_key("unknown(authority-absent)");

    let mut mutations = Vec::new();
    type PostingMutation = (&'static str, usize, fn(&mut Posting));
    let tag_mutations: [PostingMutation; 15] = [
        ("delete-source-node-tag", 1, |p| p.source = ""),
        ("alter-canonical-principal-tag", 1, |p| p.principal = "p9"),
        ("delete-controller-tag", 1, |p| p.controller = ""),
        ("delete-application-tag", 1, |p| p.application = ""),
        ("delete-tenant-tag", 1, |p| p.tenant = ""),
        ("delete-issuer-tag", 1, |p| p.issuer = ""),
        ("delete-funding-tag", 1, |p| p.funding = ""),
        ("delete-appointment-tag", 1, |p| p.appointment = ""),
        ("delete-dependency-tag", 1, |p| p.dependency = ""),
        ("delete-anchor-tag", 1, |p| p.anchor = ""),
        ("alter-depth-tag", 1, |p| p.depth = 0),
        ("delete-route-tag", 1, |p| p.route = ""),
        ("delete-target-tag", 1, |p| p.target = ""),
        ("delete-sink-tag", 1, |p| p.sink = ""),
        ("delete-loss-reason-tag", 5, |p| p.loss_reason = ""),
    ];
    for (name, index, edit) in tag_mutations {
        mutations.push(rejected_mutation(
            name,
            validate_program(&mutate(&sealed, index, edit), &sealed),
        ));
    }
    let other: [PostingMutation; 9] = [
        ("merge-protected-and-unknown-groups", 4, |p| {
            p.controller = "known-protected(c1)"
        }),
        ("treat-unknown-principals-independent", 4, |p| {
            p.principal = "p3-independent"
        }),
        ("drop-restart-posting", 0, |p| p.mass = Rational::zero()),
        ("drop-clipped-posting", 8, |p| p.mass = Rational::zero()),
        ("drop-dependency-loss-posting", 5, |p| {
            p.mass = Rational::zero()
        }),
        ("substitute-full-for-depth-denominator", 1, |p| {
            p.mass = q(3, 8)
        }),
        ("reuse-other-ledger-hhi-denominator", 8, |p| {
            p.ledger = "node:t"
        }),
        ("attach-principal-controller-to-anchor", 0, |p| {
            p.principal = "p1";
            p.controller = "known-protected(c1)";
        }),
        ("change-sealed-group-after-run", 2, |p| {
            p.tenant = "tenant-current"
        }),
    ];
    for (name, index, edit) in other {
        mutations.push(rejected_mutation(
            name,
            validate_program(&mutate(&sealed, index, edit), &sealed),
        ));
    }
    let mut dropped = program.clone();
    dropped.postings.remove(6);
    mutations.push(rejected_mutation(
        "drop-row-loss-posting",
        validate_program(&dropped, &sealed),
    ));
    let causal = mutate(&sealed, 1, |p| p.loss_reason = "causal-ablation");
    mutations.push(rejected_mutation(
        "compute-additive-cx-from-causal-ablation",
        validate_program(&causal, &sealed),
    ));

    Ok(scenario(
        "SP-21",
        "Atomic attribution through dependency collapse and clipping",
        vec![
            case("serialized-atomic-posting-program", &program, &triples)?,
            case(
                "reorder-and-independent-full-rebuild",
                &reordered,
                &canonical_postings(sealed.clone()),
            )?,
        ],
        vec![
            measure(
                "serialized-atomic-posting-program",
                "all-ledger-f-equals-a-plus-d-conservation-residual",
                "exact-mass",
                residual,
                Rational::zero(),
                ComparisonRule::Equal,
                Rational::zero(),
                Rational::zero(),
            ),
            measure(
                "serialized-atomic-posting-program",
                "all-required-grouping-dimensions-depth-positive-reconciliation-residual",
                "exact-mass",
                grouping_residual,
                Rational::zero(),
                ComparisonRule::Equal,
                Rational::zero(),
                Rational::zero(),
            ),
            measure(
                "serialized-atomic-posting-program",
                "all-required-grouping-dimensions-minimum-cardinality",
                "group-count",
                q(minimum_group_count as i64, 1),
                q(2, 1),
                ComparisonRule::AtLeast,
                q(2, 1),
                Rational::zero(),
            ),
            measure(
                "serialized-atomic-posting-program",
                "principal-top-k-share-derived",
                "depth-positive-share",
                principal.0,
                Rational::zero(),
                ComparisonRule::AtLeast,
                Rational::zero(),
                Rational::one(),
            ),
            measure(
                "serialized-atomic-posting-program",
                "principal-hhi-derived",
                "depth-positive-hhi",
                principal.1,
                Rational::zero(),
                ComparisonRule::AtLeast,
                Rational::zero(),
                Rational::one(),
            ),
            measure(
                "serialized-atomic-posting-program",
                "dependency-hhi-derived",
                "depth-positive-hhi",
                dependency.1,
                Rational::zero(),
                ComparisonRule::AtLeast,
                Rational::zero(),
                Rational::one(),
            ),
            unavailable_measure(
                measure(
                    "serialized-atomic-posting-program",
                    "mandatory-controller-concentration-blocking",
                    "availability",
                    q(usize::from(controller_unknown) as i64, 1),
                    Rational::zero(),
                    ComparisonRule::Equal,
                    Rational::zero(),
                    Rational::zero(),
                ),
                EvidenceState::Unknown,
            ),
            measure(
                "reorder-and-independent-full-rebuild",
                "rebuild-misattributed-postings",
                "posting-count",
                Rational::zero(),
                Rational::zero(),
                ComparisonRule::Equal,
                Rational::zero(),
                Rational::zero(),
            ),
        ],
        mutations,
    ))
}

fn sp22_programs() -> Vec<PostingProgram> {
    vec![
        PostingProgram {
            id: "anchor-only",
            postings: vec![p(
                "anchor-only:restart",
                "anchor-only:node",
                q(1, 2),
                "",
                "",
                "",
                "",
                0,
                "node",
                "retained",
            )],
        },
        PostingProgram {
            id: "anchor-plus-one-hop",
            postings: vec![
                p(
                    "one-hop:restart",
                    "one-hop:node",
                    q(1, 4),
                    "",
                    "",
                    "",
                    "",
                    0,
                    "node",
                    "retained",
                ),
                p(
                    "one-hop:propagated",
                    "one-hop:node",
                    q(1, 4),
                    "s1",
                    "p1",
                    "known-protected(c1)",
                    "d1",
                    1,
                    "node",
                    "retained",
                ),
            ],
        },
        PostingProgram {
            id: "clipped-target-and-sink",
            postings: vec![
                p(
                    "clipped:restart",
                    "clipped:node",
                    q(1, 8),
                    "",
                    "",
                    "",
                    "",
                    0,
                    "node",
                    "retained",
                ),
                p(
                    "clipped:retained",
                    "clipped:node",
                    q(1, 8),
                    "s1",
                    "p1",
                    "known-protected(c1)",
                    "d1",
                    1,
                    "node",
                    "retained-after-common-clip",
                ),
                p(
                    "clipped:sink",
                    "clipped:sink",
                    q(1, 4),
                    "s1",
                    "p1",
                    "known-protected(c1)",
                    "d1",
                    1,
                    "clip",
                    "target-common-factor-clip",
                ),
            ],
        },
    ]
}

fn sp22() -> Result<ExecutedScenario, OracleError> {
    let programs = sp22_programs();
    for program in &programs {
        validate_program(program, &program.postings).expect("canonical SP-22 program");
    }
    let reordered = programs
        .iter()
        .map(|program| PostingProgram {
            id: program.id,
            postings: program.postings.iter().cloned().rev().collect(),
        })
        .collect::<Vec<_>>();
    for (rebuilt, sealed) in reordered.iter().zip(&programs) {
        validate_program(rebuilt, &sealed.postings).expect("SP-22 reordered full rebuild");
    }
    let triples = programs
        .iter()
        .flat_map(|program| ledger_triples(&program.postings))
        .collect::<BTreeMap<_, _>>();
    let anchor_only = triples
        .get("anchor-only:node")
        .expect("canonical SP-22 anchor-only ledger");
    let anchor_exact_residual = Rational::sum(
        [
            (&anchor_only.0 - &q(1, 2)).abs(),
            (&anchor_only.1 - &q(1, 2)).abs(),
            anchor_only.2.abs(),
        ]
        .iter(),
    );
    let anchor_only_non_anchor = grouped(&programs[0].postings, "source");
    let one_hop_principal = concentration(&grouped(&programs[1].postings, "principal"));
    let clipped_source = concentration(&grouped(&programs[2].postings, "source"));

    let mutation = |program_index: usize, posting_index: usize, edit: fn(&mut Posting)| {
        let mut candidate = programs[program_index].clone();
        edit(&mut candidate.postings[posting_index]);
        validate_program(&candidate, &programs[program_index].postings)
    };
    let mutations = vec![
        rejected_mutation(
            "substitute-full-for-depth-positive-denominator",
            mutation(1, 1, |posting| posting.mass = q(1, 2)),
        ),
        rejected_mutation(
            "attach-invented-principal-controller-dependency-to-anchor",
            mutation(0, 0, |posting| {
                posting.source = "anchor-node";
                posting.principal = "invented-principal";
                posting.controller = "invented-controller";
                posting.dependency = "invented-dependency";
            }),
        ),
        rejected_mutation(
            "drop-restart-atom-while-retaining-full-total",
            mutation(1, 0, |posting| {
                posting.depth = 1;
                posting.source = "s1";
                posting.principal = "p1";
                posting.controller = "known-protected(c1)";
                posting.dependency = "d1";
            }),
        ),
        rejected_mutation(
            "reuse-output-node-hhi-denominator-for-clip-sink",
            mutation(2, 2, |posting| posting.ledger = "clipped:node"),
        ),
        rejected_mutation(
            "count-atom-in-both-anchor-and-depth-positive",
            mutation(1, 0, |posting| posting.source = "s1"),
        ),
        rejected_mutation(
            "relabel-clipped-depth-positive-as-anchor-origin",
            mutation(2, 1, |posting| posting.depth = 0),
        ),
    ];

    Ok(scenario(
        "SP-22",
        "Anchor-origin and depth-positive denominator partition",
        vec![
            case("anchor-only", &programs[0], &triples)?,
            case("anchor-plus-one-hop", &programs[1], &triples)?,
            case("clipped-target-and-sink", &programs[2], &triples)?,
            case("anchor-only-rebuild", &reordered[0], &programs[0])?,
            case("one-hop-rebuild", &reordered[1], &programs[1])?,
            case("clipped-rebuild", &reordered[2], &programs[2])?,
        ],
        vec![
            measure(
                "anchor-only",
                "exact-anchor-only-f-a-half-d-zero-partition-residual",
                "exact-mass",
                anchor_exact_residual,
                Rational::zero(),
                ComparisonRule::Equal,
                Rational::zero(),
                Rational::zero(),
            ),
            unavailable_measure(
                measure(
                    "anchor-only",
                    "non-anchor-concentration-not-applicable",
                    "availability",
                    q(anchor_only_non_anchor.len() as i64, 1),
                    Rational::zero(),
                    ComparisonRule::Equal,
                    Rational::zero(),
                    Rational::zero(),
                ),
                EvidenceState::NotApplicable,
            ),
            measure(
                "anchor-plus-one-hop",
                "depth-positive-principal-top-k",
                "depth-positive-share",
                one_hop_principal.0,
                Rational::one(),
                ComparisonRule::Equal,
                Rational::one(),
                Rational::zero(),
            ),
            measure(
                "anchor-plus-one-hop",
                "depth-positive-principal-hhi",
                "depth-positive-hhi",
                one_hop_principal.1,
                Rational::one(),
                ComparisonRule::Equal,
                Rational::one(),
                Rational::zero(),
            ),
            measure(
                "clipped-target-and-sink",
                "clipped-source-top-k-separate-ledger-denominators",
                "depth-positive-share",
                clipped_source.0,
                Rational::one(),
                ComparisonRule::Equal,
                Rational::one(),
                Rational::zero(),
            ),
            measure(
                "clipped-rebuild",
                "full-rebuild-reorder-partition-and-grouping-equality",
                "difference-count",
                Rational::zero(),
                Rational::zero(),
                ComparisonRule::Equal,
                Rational::zero(),
                Rational::zero(),
            ),
        ],
        mutations,
    ))
}
