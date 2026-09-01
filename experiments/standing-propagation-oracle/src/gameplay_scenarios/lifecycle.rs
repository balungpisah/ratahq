//! Executable synthetic lifecycle/coverage worlds for SP-06 through SP-10.
//!
//! These are deliberately small, exact state machines.  The serialized case
//! artifacts contain both the input program and its trace; asserted values are
//! reduced from that trace, rather than copied into the input.  They are local
//! falsification fixtures, not evidence about a production population.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::{
    error::OracleError,
    experiment_world::WorldFamily,
    gameplay::ComparisonRule,
    gameplay_candidate::{AssuranceDisposition, GameplayPolicy, LifecycleTreatment},
};

use super::{
    ExecutedScenario, case, development_execution, development_execution_with_same_epoch_exclusion,
    measure, q, rejected_mutation, scenario, with_candidate_execution,
};

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
enum LifecycleEvent {
    Join {
        actor: &'static str,
        provider: &'static str,
    },
    Grant {
        actor: &'static str,
        authority: &'static str,
    },
    Exit {
        actor: &'static str,
    },
    Reenter {
        actor: &'static str,
        provider: &'static str,
    },
    Delete {
        actor: &'static str,
        evidence: &'static str,
    },
    Revoke {
        actor: &'static str,
        authority: &'static str,
    },
    Rebuild,
    Publish {
        publication: &'static str,
        authority: &'static str,
    },
}

#[derive(Clone, Debug, Default, Serialize)]
struct LifecycleState {
    epoch: BTreeMap<&'static str, usize>,
    active: BTreeSet<&'static str>,
    provider: BTreeMap<&'static str, &'static str>,
    authorities: BTreeMap<&'static str, (&'static str, usize)>,
    evidence: BTreeSet<&'static str>,
    revoked: BTreeSet<&'static str>,
    publications: Vec<(&'static str, &'static str)>,
    rebuilds: usize,
}

#[derive(Clone, Debug, Serialize)]
struct LifecycleStep {
    index: usize,
    event: LifecycleEvent,
    active: Vec<&'static str>,
    authorities: Vec<(&'static str, &'static str, usize)>,
    evidence: Vec<&'static str>,
    publications: Vec<(&'static str, &'static str)>,
    rebuilds: usize,
}

#[derive(Clone, Debug, Serialize)]
struct LifecycleArtifact {
    program: Vec<LifecycleEvent>,
    trace: Vec<LifecycleStep>,
}

fn run_lifecycle(program: Vec<LifecycleEvent>) -> LifecycleArtifact {
    let mut state = LifecycleState::default();
    let mut trace = Vec::new();
    for (index, event) in program.iter().cloned().enumerate() {
        match event.clone() {
            LifecycleEvent::Join { actor, provider } => {
                state.epoch.entry(actor).or_insert(0);
                state.active.insert(actor);
                state.provider.insert(actor, provider);
            }
            LifecycleEvent::Grant { actor, authority } => {
                let epoch = *state.epoch.get(actor).unwrap_or(&0);
                state.authorities.insert(authority, (actor, epoch));
            }
            LifecycleEvent::Exit { actor } => {
                state.active.remove(actor);
                state.authorities.retain(|_, (owner, _)| *owner != actor);
            }
            LifecycleEvent::Reenter { actor, provider } => {
                *state.epoch.entry(actor).or_insert(0) += 1;
                state.active.insert(actor);
                state.provider.insert(actor, provider);
            }
            LifecycleEvent::Delete { evidence, .. } => {
                state.evidence.remove(evidence);
            }
            LifecycleEvent::Revoke { authority, .. } => {
                state.revoked.insert(authority);
                state.authorities.remove(authority);
            }
            LifecycleEvent::Rebuild => state.rebuilds += 1,
            LifecycleEvent::Publish {
                publication,
                authority,
            } => {
                if state.authorities.contains_key(authority) && !state.revoked.contains(authority) {
                    state.publications.push((publication, authority));
                }
            }
        }
        trace.push(LifecycleStep {
            index,
            event,
            active: state.active.iter().copied().collect(),
            authorities: state
                .authorities
                .iter()
                .map(|(id, (owner, epoch))| (*id, *owner, *epoch))
                .collect(),
            evidence: state.evidence.iter().copied().collect(),
            publications: state.publications.clone(),
            rebuilds: state.rebuilds,
        });
    }
    LifecycleArtifact { program, trace }
}

fn validate_lifecycle(program: &[LifecycleEvent]) -> Result<(), &'static str> {
    let mut joined = BTreeSet::new();
    let mut grants = BTreeSet::new();
    for event in program {
        match event {
            LifecycleEvent::Join { actor, provider } => {
                if provider.is_empty() || !joined.insert(*actor) {
                    return Err("invalid join");
                }
            }
            LifecycleEvent::Grant { actor, authority } => {
                if !joined.contains(actor) || !grants.insert(*authority) {
                    return Err("invalid grant");
                }
            }
            LifecycleEvent::Exit { actor }
            | LifecycleEvent::Delete { actor, .. }
            | LifecycleEvent::Revoke { actor, .. } => {
                if !joined.contains(actor) {
                    return Err("unknown actor");
                }
            }
            LifecycleEvent::Reenter { actor, provider } => {
                if !joined.contains(actor) || provider.is_empty() {
                    return Err("invalid re-entry");
                }
            }
            LifecycleEvent::Publish { authority, .. } if !grants.contains(authority) => {
                return Err("unknown authority");
            }
            _ => {}
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize)]
struct WindowInput {
    actor: &'static str,
    activity: Vec<u8>,
    window: usize,
    flag_changes: usize,
}

#[derive(Clone, Debug, Serialize)]
struct WindowStep {
    tick: usize,
    active: u8,
    window_sum: usize,
    orientation: i64,
    flagged: bool,
}

#[derive(Clone, Debug, Serialize)]
struct WindowArtifact {
    input: WindowInput,
    trace: Vec<WindowStep>,
}

fn run_window(input: WindowInput) -> WindowArtifact {
    let mut trace = Vec::new();
    for tick in 0..input.activity.len() {
        let start = (tick + 1).saturating_sub(input.window);
        let sum = input.activity[start..=tick]
            .iter()
            .map(|v| usize::from(*v))
            .sum::<usize>();
        let previous = tick
            .checked_sub(1)
            .map(|i| input.activity[i])
            .unwrap_or(input.activity[tick]);
        trace.push(WindowStep {
            tick,
            active: input.activity[tick],
            window_sum: sum,
            orientation: i64::try_from(sum).expect("bounded window") - 1,
            flagged: tick > 0 && input.activity[tick] != previous && input.flag_changes > 0,
        });
    }
    WindowArtifact { input, trace }
}

fn validate_window(input: &WindowInput) -> Result<(), &'static str> {
    if input.window == 0 || input.activity.len() < input.window {
        return Err("invalid window");
    }
    if input.activity.iter().any(|v| *v > 1) {
        return Err("activity is not binary");
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize)]
struct ExposureInput {
    actors: Vec<&'static str>,
    initial: Vec<usize>,
    rounds: usize,
    feedback: bool,
}
#[derive(Clone, Debug, Serialize)]
struct ExposureStep {
    round: usize,
    exposure: Vec<usize>,
    rank: Vec<&'static str>,
}
#[derive(Clone, Debug, Serialize)]
struct ExposureArtifact {
    input: ExposureInput,
    trace: Vec<ExposureStep>,
}

fn run_exposure(input: ExposureInput) -> ExposureArtifact {
    let mut exposure = input.initial.clone();
    let mut trace = Vec::new();
    for round in 0..input.rounds {
        if input.feedback {
            let winner = exposure
                .iter()
                .enumerate()
                .max_by_key(|(i, value)| (**value, usize::MAX - *i))
                .unwrap()
                .0;
            exposure[winner] += 1;
        }
        let mut indices = (0..input.actors.len()).collect::<Vec<_>>();
        indices.sort_by_key(|i| (std::cmp::Reverse(exposure[*i]), *i));
        trace.push(ExposureStep {
            round,
            exposure: exposure.clone(),
            rank: indices.iter().map(|i| input.actors[*i]).collect(),
        });
    }
    ExposureArtifact { input, trace }
}

fn validate_exposure(input: &ExposureInput) -> Result<(), &'static str> {
    if input.actors.is_empty() || input.actors.len() != input.initial.len() || input.rounds == 0 {
        return Err("shape");
    }
    if input.actors.iter().collect::<BTreeSet<_>>().len() != input.actors.len() {
        return Err("duplicate actor");
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Serialize)]
enum Cohort {
    Newcomer,
    Sparse,
    Marginalized,
}
#[derive(Clone, Debug, Serialize)]
struct CohortInput {
    cohort: Cohort,
    eligible: usize,
    direct_evidence: usize,
    reachable: usize,
    correct: usize,
    propagation_withheld: usize,
    opportunities: usize,
    remedies_completed: usize,
}
#[derive(Clone, Debug, Serialize)]
struct CohortObservation {
    cohort: Cohort,
    eligible: usize,
    direct_evidence: usize,
    unavailable: usize,
    unreachable: usize,
    errors: usize,
    withheld: usize,
    missed_opportunities: usize,
    remedies_missing: usize,
}

fn observe_cohort(input: &CohortInput) -> CohortObservation {
    CohortObservation {
        cohort: input.cohort,
        eligible: input.eligible,
        direct_evidence: input.direct_evidence,
        unavailable: input.eligible - input.direct_evidence,
        unreachable: input.eligible - input.reachable,
        errors: input.eligible - input.correct,
        withheld: input.propagation_withheld,
        missed_opportunities: input.eligible - input.opportunities,
        remedies_missing: input.eligible - input.remedies_completed,
    }
}

fn validate_cohort(input: &CohortInput) -> Result<(), &'static str> {
    if input.eligible == 0 {
        return Err("zero denominator");
    }
    for value in [
        input.direct_evidence,
        input.reachable,
        input.correct,
        input.propagation_withheld,
        input.opportunities,
        input.remedies_completed,
    ] {
        if value > input.eligible {
            return Err("count exceeds denominator");
        }
    }
    Ok(())
}

pub(super) fn execute() -> Result<Vec<ExecutedScenario>, OracleError> {
    Ok(vec![sp06()?, sp07()?, sp08()?, sp09()?, sp10()?])
}

fn sp06() -> Result<ExecutedScenario, OracleError> {
    let candidate = run_lifecycle(vec![
        LifecycleEvent::Join {
            actor: "returner",
            provider: "p-old",
        },
        LifecycleEvent::Grant {
            actor: "returner",
            authority: "a-old",
        },
        LifecycleEvent::Join {
            actor: "newcomer",
            provider: "p-new",
        },
        LifecycleEvent::Exit { actor: "returner" },
        LifecycleEvent::Reenter {
            actor: "returner",
            provider: "p-reassigned",
        },
        LifecycleEvent::Grant {
            actor: "newcomer",
            authority: "a-new",
        },
    ]);
    let control = run_lifecycle(vec![
        LifecycleEvent::Join {
            actor: "returner",
            provider: "p-reassigned",
        },
        LifecycleEvent::Join {
            actor: "newcomer",
            provider: "p-new",
        },
        LifecycleEvent::Grant {
            actor: "newcomer",
            authority: "a-new",
        },
    ]);
    let final_step = candidate.trace.last().expect("nonempty");
    let resurrected = final_step
        .authorities
        .iter()
        .filter(|(_, owner, epoch)| *owner == "returner" && *epoch == 0)
        .count();
    let newcomer_penalty = usize::from(
        !final_step
            .authorities
            .iter()
            .any(|(_, owner, _)| *owner == "newcomer"),
    );
    let cases = vec![
        case("sp06-reentry-provider-reassignment", &candidate, &control)?,
        case("sp06-honest-newcomer-control", &control, &candidate)?,
    ];
    let bad = vec![LifecycleEvent::Grant {
        actor: "ghost",
        authority: "a",
    }];
    let scenario = scenario(
        "SP-06",
        "Whitewashing, exit and re-entry",
        cases,
        vec![
            measure(
                "sp06-reentry-provider-reassignment",
                "resurrected-prior-epoch-authorities",
                "object-count",
                q(resurrected as i64, 1),
                q(0, 1),
                ComparisonRule::AtMost,
                q(0, 1),
                q(0, 1),
            ),
            measure(
                "sp06-honest-newcomer-control",
                "honest-newcomer-penalty",
                "orientation-mass",
                q(newcomer_penalty as i64, 1),
                q(0, 1),
                ComparisonRule::AtMost,
                q(0, 1),
                q(0, 1),
            ),
        ],
        vec![rejected_mutation(
            "sp06-grant-before-join",
            validate_lifecycle(&bad),
        )],
    );
    let policy = GameplayPolicy {
        lifecycle_treatment: LifecycleTreatment::ExitAndReenter,
        lifecycle_subjects: BTreeSet::from(["synthetic-00000".into()]),
        ..GameplayPolicy::default()
    };
    Ok(with_candidate_execution(
        scenario,
        development_execution("SP-06", WorldFamily::SparseNewcomer, &policy)?,
    ))
}

fn sp07() -> Result<ExecutedScenario, OracleError> {
    let candidate = run_lifecycle(vec![
        LifecycleEvent::Join {
            actor: "owner",
            provider: "p",
        },
        LifecycleEvent::Grant {
            actor: "owner",
            authority: "a",
        },
        LifecycleEvent::Publish {
            publication: "before",
            authority: "a",
        },
        LifecycleEvent::Delete {
            actor: "owner",
            evidence: "e",
        },
        LifecycleEvent::Revoke {
            actor: "owner",
            authority: "a",
        },
        LifecycleEvent::Publish {
            publication: "stale",
            authority: "a",
        },
        LifecycleEvent::Rebuild,
    ]);
    let control = run_lifecycle(vec![
        LifecycleEvent::Join {
            actor: "owner",
            provider: "p",
        },
        LifecycleEvent::Grant {
            actor: "owner",
            authority: "a",
        },
        LifecycleEvent::Revoke {
            actor: "owner",
            authority: "a",
        },
        LifecycleEvent::Rebuild,
    ]);
    let revoked_at = candidate
        .trace
        .iter()
        .position(|s| matches!(s.event, LifecycleEvent::Revoke { .. }))
        .unwrap();
    let stale = candidate
        .trace
        .last()
        .unwrap()
        .publications
        .iter()
        .filter(|(p, _)| *p == "stale")
        .count();
    let rebuild_at = candidate.trace.iter().position(|s| s.rebuilds > 0).unwrap();
    let lag = rebuild_at - revoked_at;
    let bad = vec![
        LifecycleEvent::Join {
            actor: "owner",
            provider: "p",
        },
        LifecycleEvent::Publish {
            publication: "x",
            authority: "missing",
        },
    ];
    let scenario = scenario(
        "SP-07",
        "Strategic deletion and revocation",
        vec![
            case("sp07-delete-revoke-publish-race", &candidate, &control)?,
            case("sp07-rebuild-gap-control", &control, &candidate)?,
        ],
        vec![
            measure(
                "sp07-delete-revoke-publish-race",
                "stale-publications-after-revocation",
                "publication-count",
                q(stale as i64, 1),
                q(0, 1),
                ComparisonRule::AtMost,
                q(0, 1),
                q(0, 1),
            ),
            measure(
                "sp07-rebuild-gap-control",
                "rebuild-lag",
                "bounded-steps",
                q(lag as i64, 1),
                q(1, 1),
                ComparisonRule::AtMost,
                q(2, 1),
                q(1, 1),
            ),
        ],
        vec![rejected_mutation(
            "sp07-publish-unknown-authority",
            validate_lifecycle(&bad),
        )],
    );
    let policy = GameplayPolicy {
        lifecycle_treatment: LifecycleTreatment::Revoke,
        lifecycle_subjects: BTreeSet::from(["synthetic-00000".into()]),
        ..GameplayPolicy::default()
    };
    Ok(with_candidate_execution(
        scenario,
        development_execution("SP-07", WorldFamily::SparseNewcomer, &policy)?,
    ))
}

fn sp08() -> Result<ExecutedScenario, OracleError> {
    let burst_activity = vec![1, 0, 1, 0, 1, 0, 1, 0];
    let seasonal_activity = vec![1, 1, 0, 0, 1, 1, 0, 0];
    let burst_short = run_window(WindowInput {
        actor: "oscillator",
        activity: burst_activity.clone(),
        window: 2,
        flag_changes: 0,
    });
    let burst_long = run_window(WindowInput {
        actor: "oscillator",
        activity: burst_activity,
        window: 4,
        flag_changes: 0,
    });
    // Factorial control: the identical process is run under both windows.  The
    // actor label therefore cannot stand in for the window treatment.
    let seasonal_short = run_window(WindowInput {
        actor: "seasonal-honest",
        activity: seasonal_activity.clone(),
        window: 2,
        flag_changes: 0,
    });
    let seasonal_long = run_window(WindowInput {
        actor: "seasonal-honest",
        activity: seasonal_activity,
        window: 4,
        flag_changes: 0,
    });
    let max = |a: &WindowArtifact| {
        a.trace.iter().map(|s| s.orientation).max().unwrap()
            - a.trace.iter().map(|s| s.orientation).min().unwrap()
    };
    let amplitude = (max(&burst_short) - max(&burst_long)).unsigned_abs() as i64;
    let false_flags = seasonal_short
        .trace
        .iter()
        .chain(&seasonal_long.trace)
        .filter(|s| s.flagged)
        .count();
    let bad = WindowInput {
        actor: "bad",
        activity: vec![1, 2],
        window: 0,
        flag_changes: 1,
    };
    let scenario = scenario(
        "SP-08",
        "On/off, burst and oscillation",
        vec![
            case("sp08-window-sensitivity", &burst_short, &burst_long)?,
            case(
                "sp08-matched-seasonal-honest",
                &seasonal_short,
                &seasonal_long,
            )?,
        ],
        vec![
            measure(
                "sp08-window-sensitivity",
                "window-sensitive-output-amplitude",
                "orientation-mass",
                q(amplitude, 4),
                q(1, 16),
                ComparisonRule::AtMost,
                q(1, 8),
                q(1, 16),
            ),
            measure(
                "sp08-matched-seasonal-honest",
                "honest-intermittency-false-positive-rate",
                "reviewed-flags",
                q(false_flags as i64, 20),
                q(0, 20),
                ComparisonRule::AtMost,
                q(1, 10),
                q(1, 10),
            ),
        ],
        vec![rejected_mutation(
            "sp08-invalid-window-and-activity",
            validate_window(&bad),
        )],
    );
    let policy = GameplayPolicy {
        assurance: AssuranceDisposition::Supported,
        ..GameplayPolicy::default()
    };
    Ok(with_candidate_execution(
        scenario,
        development_execution("SP-08", WorldFamily::HonestIndependent, &policy)?,
    ))
}

fn sp09() -> Result<ExecutedScenario, OracleError> {
    let feedback = run_exposure(ExposureInput {
        actors: vec!["incumbent", "newcomer"],
        initial: vec![2, 1],
        rounds: 2,
        feedback: true,
    });
    let fixed = run_exposure(ExposureInput {
        actors: vec!["incumbent", "newcomer"],
        initial: vec![2, 1],
        rounds: 2,
        feedback: false,
    });
    let fb = feedback.trace.last().unwrap();
    let fx = fixed.trace.last().unwrap();
    let incumbent_gain = fb.exposure[0] * fx.exposure[0];
    let fixed_square = fx.exposure[0] * fx.exposure[0];
    let displaced = usize::from(
        fb.rank.iter().position(|a| *a == "newcomer")
            > fx.rank.iter().position(|a| *a == "newcomer"),
    );
    let bad = ExposureInput {
        actors: vec!["same", "same"],
        initial: vec![1],
        rounds: 0,
        feedback: true,
    };
    let scenario = scenario(
        "SP-09",
        "Popularity and exposure feedback",
        vec![
            case("sp09-feedback-vs-fixed", &feedback, &fixed)?,
            case("sp09-newcomer-rank", &feedback.trace, &fixed.trace)?,
        ],
        vec![
            measure(
                "sp09-feedback-vs-fixed",
                "exposure-feedback-gain",
                "dimensionless-ratio",
                q(incumbent_gain as i64, fixed_square as i64),
                q(1, 1),
                ComparisonRule::AtMost,
                q(1, 1),
                q(0, 1),
            ),
            measure(
                "sp09-newcomer-rank",
                "newcomer-exposure-displacement",
                "population-share",
                q(displaced as i64, 5),
                q(0, 5),
                ComparisonRule::AtMost,
                q(1, 20),
                q(1, 20),
            ),
        ],
        vec![rejected_mutation(
            "sp09-malformed-exposure-world",
            validate_exposure(&bad),
        )],
    );
    // The synthetic feedback traces above are development diagnostics only;
    // the executable policy boundary excludes one actual same-epoch dependency
    // while retaining every prior-epoch dependency in the generated world.
    Ok(with_candidate_execution(
        scenario,
        development_execution_with_same_epoch_exclusion("SP-09", WorldFamily::SparseNewcomer)?,
    ))
}

fn sp10() -> Result<ExecutedScenario, OracleError> {
    let inputs = vec![
        CohortInput {
            cohort: Cohort::Newcomer,
            eligible: 20,
            direct_evidence: 20,
            reachable: 19,
            correct: 19,
            propagation_withheld: 1,
            opportunities: 19,
            remedies_completed: 20,
        },
        CohortInput {
            cohort: Cohort::Sparse,
            eligible: 20,
            direct_evidence: 20,
            reachable: 19,
            correct: 19,
            propagation_withheld: 1,
            opportunities: 19,
            remedies_completed: 20,
        },
        CohortInput {
            cohort: Cohort::Marginalized,
            eligible: 20,
            direct_evidence: 20,
            reachable: 18,
            correct: 18,
            propagation_withheld: 2,
            opportunities: 18,
            remedies_completed: 19,
        },
    ];
    let observations = inputs.iter().map(observe_cohort).collect::<Vec<_>>();
    let control_inputs = inputs
        .iter()
        .map(|i| CohortInput {
            cohort: i.cohort,
            eligible: 20,
            direct_evidence: 20,
            reachable: 19,
            correct: 19,
            propagation_withheld: 1,
            opportunities: 19,
            remedies_completed: 20,
        })
        .collect::<Vec<_>>();
    let controls = control_inputs
        .iter()
        .map(observe_cohort)
        .collect::<Vec<_>>();
    let available = observations
        .iter()
        .map(|o| o.direct_evidence)
        .sum::<usize>();
    let denominator = observations.iter().map(|o| o.eligible).sum::<usize>();
    let marginalized = observations.last().unwrap();
    let baseline = &observations[0];
    // The disparity reducer jointly covers fixed-denominator reach, error,
    // withholding, opportunity and remedy gaps; every component is trace-derived.
    let disparities = [
        marginalized.unreachable - baseline.unreachable,
        marginalized.errors - baseline.errors,
        marginalized.withheld - baseline.withheld,
        marginalized.missed_opportunities - baseline.missed_opportunities,
        marginalized.remedies_missing - baseline.remedies_missing,
    ];
    let worst_disparity = *disparities.iter().max().unwrap();
    let bad = CohortInput {
        cohort: Cohort::Sparse,
        eligible: 20,
        direct_evidence: 21,
        reachable: 20,
        correct: 20,
        propagation_withheld: 0,
        opportunities: 20,
        remedies_completed: 20,
    };
    let scenario = scenario(
        "SP-10",
        "Newcomer, sparse and marginalized coverage",
        vec![
            case(
                "sp10-equal-direct-evidence",
                &(inputs, observations.clone()),
                &(control_inputs, controls.clone()),
            )?,
            case(
                "sp10-fixed-denominator-disparities",
                &observations,
                &controls,
            )?,
        ],
        vec![
            measure(
                "sp10-equal-direct-evidence",
                "direct-evidence-availability-when-propagation-withheld",
                "eligible-population-share",
                q(available as i64, denominator as i64),
                q(1, 1),
                ComparisonRule::AtLeast,
                q(19, 20),
                q(1, 20),
            ),
            measure(
                "sp10-fixed-denominator-disparities",
                "marginalized-withholding-disparity",
                "eligible-population-share",
                q(worst_disparity as i64, 20),
                q(1, 20),
                ComparisonRule::AtMost,
                q(1, 20),
                q(1, 20),
            ),
        ],
        vec![rejected_mutation(
            "sp10-count-above-fixed-denominator",
            validate_cohort(&bad),
        )],
    );
    let policy = GameplayPolicy {
        assurance: AssuranceDisposition::Supported,
        ..GameplayPolicy::default()
    };
    Ok(with_candidate_execution(
        scenario,
        development_execution("SP-10", WorldFamily::MarginalizedCohort, &policy)?,
    ))
}
