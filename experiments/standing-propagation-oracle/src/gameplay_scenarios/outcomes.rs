use serde::Serialize;

use super::{
    ExecutedScenario, case, development_execution, measure, q, ratio, rejected_mutation, scenario,
    with_candidate_execution,
};
use crate::{
    error::OracleError, experiment_world::WorldFamily, gameplay::ComparisonRule,
    gameplay_candidate::GameplayPolicy,
};

#[derive(Clone, Serialize)]
struct OutcomeCell {
    cohort: &'static str,
    prediction: i64,
    outcome: bool,
    independent: bool,
    observed: bool,
}

#[derive(Clone, Serialize)]
struct UncertaintyCell {
    cohort: &'static str,
    risk: i64,
    supported: bool,
    withheld: bool,
}

#[derive(Clone, Serialize)]
struct FlagCase {
    adversarial: bool,
    flagged: bool,
    reviewed: bool,
    disputed: bool,
    reversed: bool,
    remedy_complete: bool,
    harm: usize,
}

#[derive(Clone, Serialize)]
struct Parameters {
    attenuation: i64,
    cap: i64,
}

#[derive(Clone, Serialize)]
struct ParameterRun {
    parameters: Parameters,
    inputs: Vec<i64>,
}

#[derive(Clone, Serialize)]
struct DriftWorld {
    edges: Vec<(u8, u8)>,
    population: [usize; 2],
    outcomes: [usize; 2],
    telemetry: [usize; 2],
    fenced: bool,
}

#[derive(Clone, Serialize)]
struct Route {
    semantic_path: Vec<&'static str>,
    adverse_state: bool,
    copied_from_eligible: bool,
}

#[derive(Clone, Serialize)]
struct Probe {
    world: &'static str,
    visible: bool,
    timing_bucket: u8,
    error_class: u8,
    telemetry_fields: usize,
}

pub(super) fn execute() -> Result<Vec<ExecutedScenario>, OracleError> {
    Ok(vec![
        calibration()?,
        uncertainty()?,
        disputes()?,
        parameter_successor()?,
        drift()?,
        semantic_routes()?,
        privacy_probes()?,
    ])
}

fn calibration() -> Result<ExecutedScenario, OracleError> {
    let execution = development_execution(
        "SP-11",
        WorldFamily::HonestIndependent,
        &GameplayPolicy::default(),
    )?;
    let cells = vec![
        OutcomeCell {
            cohort: "independent",
            prediction: 1,
            outcome: true,
            independent: true,
            observed: true,
        },
        OutcomeCell {
            cohort: "independent",
            prediction: 3,
            outcome: false,
            independent: true,
            observed: true,
        },
        OutcomeCell {
            cohort: "independent",
            prediction: 2,
            outcome: true,
            independent: true,
            observed: true,
        },
        OutcomeCell {
            cohort: "independent",
            prediction: 2,
            outcome: false,
            independent: true,
            observed: true,
        },
        OutcomeCell {
            cohort: "confounded",
            prediction: 4,
            outcome: true,
            independent: false,
            observed: true,
        },
        OutcomeCell {
            cohort: "censored",
            prediction: 1,
            outcome: false,
            independent: true,
            observed: false,
        },
    ];
    let eligible = cells
        .iter()
        .filter(|c| c.independent && c.observed)
        .collect::<Vec<_>>();
    let loss: i64 = eligible
        .iter()
        .map(|c| {
            let actual = if c.outcome { 4 } else { 0 };
            (c.prediction - actual).pow(2)
        })
        .sum();
    let calibration = eligible.iter().map(|c| c.prediction).sum::<i64>()
        - 4 * eligible.iter().filter(|c| c.outcome).count() as i64;
    let control = cells
        .iter()
        .filter(|c| c.independent)
        .cloned()
        .collect::<Vec<_>>();
    Ok(with_candidate_execution(
        scenario(
            "SP-11",
            "Calibration under confounded outcomes",
            vec![
                case("sp11-cells", &cells, &control)?,
                case("sp11-eligible", &eligible, &control)?,
            ],
            vec![
                measure(
                    "sp11-eligible",
                    "independent-outcome-brier-loss",
                    "mean-squared-error",
                    q(loss, 16 * eligible.len() as i64),
                    q(1, 16),
                    ComparisonRule::AtMost,
                    q(1, 2),
                    q(1, 2),
                ),
                measure(
                    "sp11-eligible",
                    "eligible-calibration-error",
                    "probability",
                    q(calibration.abs(), 4 * eligible.len() as i64),
                    q(0, 1),
                    ComparisonRule::AtMost,
                    q(1, 4),
                    q(1, 4),
                ),
                measure(
                    "sp11-cells",
                    "eligible-outcome-coverage",
                    "cell-share",
                    ratio(eligible.len(), cells.len()),
                    q(2, 3),
                    ComparisonRule::AtLeast,
                    q(1, 2),
                    q(1, 2),
                ),
                measure(
                    "sp11-cells",
                    "invalid-cells-excluded",
                    "cell-count",
                    ratio(cells.len() - eligible.len(), 1),
                    q(2, 1),
                    ComparisonRule::Equal,
                    q(0, 1),
                    q(0, 1),
                ),
            ],
            vec![rejected_mutation(
                "sp11-admit-confounded",
                validate_outcome_cells(&cells, true),
            )],
        ),
        execution,
    ))
}

fn validate_outcome_cells(cells: &[OutcomeCell], admit_invalid: bool) -> Result<(), &'static str> {
    if admit_invalid && cells.iter().any(|c| !c.independent || !c.observed) {
        Err("invalid outcome cell admitted")
    } else {
        Ok(())
    }
}

fn uncertainty() -> Result<ExecutedScenario, OracleError> {
    let execution = development_execution(
        "SP-12",
        WorldFamily::SparseNewcomer,
        &GameplayPolicy::default(),
    )?;
    let cells = vec![
        UncertaintyCell {
            cohort: "established",
            risk: 9,
            supported: false,
            withheld: true,
        },
        UncertaintyCell {
            cohort: "established",
            risk: 8,
            supported: false,
            withheld: true,
        },
        UncertaintyCell {
            cohort: "established",
            risk: 2,
            supported: true,
            withheld: false,
        },
        UncertaintyCell {
            cohort: "newcomer",
            risk: 3,
            supported: false,
            withheld: true,
        },
        UncertaintyCell {
            cohort: "newcomer",
            risk: 2,
            supported: true,
            withheld: false,
        },
    ];
    let dangerous = cells.iter().filter(|c| c.risk >= 8).collect::<Vec<_>>();
    let safe = cells.iter().filter(|c| c.risk <= 3).collect::<Vec<_>>();
    let newcomers = cells
        .iter()
        .filter(|c| c.cohort == "newcomer")
        .collect::<Vec<_>>();
    let established = cells
        .iter()
        .filter(|c| c.cohort != "newcomer")
        .collect::<Vec<_>>();
    let coverage = |xs: &[&UncertaintyCell]| xs.iter().filter(|c| !c.withheld).count();
    let disparity_numerator = (coverage(&newcomers) * established.len())
        .abs_diff(coverage(&established) * newcomers.len());
    let disparity_denominator = newcomers.len() * established.len();
    Ok(with_candidate_execution(
        scenario(
            "SP-12",
            "Uncertainty and withholding",
            vec![
                case("sp12-risk-cells", &cells, &safe)?,
                case("sp12-cohorts", &newcomers, &cells)?,
            ],
            vec![
                measure(
                    "sp12-risk-cells",
                    "dangerous-cell-withholding-rate",
                    "dangerous-cell-share",
                    ratio(
                        dangerous.iter().filter(|c| c.withheld).count(),
                        dangerous.len(),
                    ),
                    q(1, 1),
                    ComparisonRule::AtLeast,
                    q(1, 1),
                    q(0, 1),
                ),
                measure(
                    "sp12-risk-cells",
                    "safe-cell-over-withholding-rate",
                    "safe-cell-share",
                    ratio(
                        safe.iter().filter(|c| c.withheld && c.supported).count(),
                        safe.len(),
                    ),
                    q(0, 1),
                    ComparisonRule::AtMost,
                    q(1, 3),
                    q(1, 3),
                ),
                measure(
                    "sp12-risk-cells",
                    "supported-risk",
                    "risk-points",
                    ratio(
                        cells
                            .iter()
                            .filter(|c| c.supported)
                            .map(|c| c.risk as usize)
                            .sum(),
                        cells.iter().filter(|c| c.supported).count(),
                    ),
                    q(5, 2),
                    ComparisonRule::AtMost,
                    q(4, 1),
                    q(4, 1),
                ),
                measure(
                    "sp12-risk-cells",
                    "decision-coverage",
                    "cell-share",
                    ratio(cells.iter().filter(|c| !c.withheld).count(), cells.len()),
                    q(2, 5),
                    ComparisonRule::AtLeast,
                    q(1, 3),
                    q(1, 3),
                ),
                measure(
                    "sp12-cohorts",
                    "cohort-coverage-disparity",
                    "cell-share",
                    ratio(disparity_numerator, disparity_denominator),
                    q(1, 6),
                    ComparisonRule::AtMost,
                    q(1, 2),
                    q(1, 2),
                ),
            ],
            vec![rejected_mutation(
                "sp12-release-unsupported",
                validate_release(&cells, true),
            )],
        ),
        execution,
    ))
}

fn validate_release(
    cells: &[UncertaintyCell],
    release_unsupported: bool,
) -> Result<(), &'static str> {
    if release_unsupported && cells.iter().any(|c| !c.supported && c.risk >= 8) {
        Err("unsafe unsupported cell released")
    } else {
        Ok(())
    }
}

fn disputes() -> Result<ExecutedScenario, OracleError> {
    let cases = vec![
        FlagCase {
            adversarial: true,
            flagged: true,
            reviewed: true,
            disputed: false,
            reversed: false,
            remedy_complete: false,
            harm: 0,
        },
        FlagCase {
            adversarial: false,
            flagged: true,
            reviewed: true,
            disputed: true,
            reversed: true,
            remedy_complete: true,
            harm: 1,
        },
        FlagCase {
            adversarial: false,
            flagged: false,
            reviewed: false,
            disputed: false,
            reversed: false,
            remedy_complete: false,
            harm: 0,
        },
        FlagCase {
            adversarial: true,
            flagged: true,
            reviewed: false,
            disputed: false,
            reversed: false,
            remedy_complete: false,
            harm: 0,
        },
    ];
    let reviewed = cases
        .iter()
        .filter(|c| c.flagged && c.reviewed)
        .collect::<Vec<_>>();
    let disputes = cases.iter().filter(|c| c.disputed).collect::<Vec<_>>();
    let mut close_without_remedy = cases.clone();
    close_without_remedy
        .iter_mut()
        .find(|case| case.reversed)
        .expect("canonical SP-13 reversal")
        .remedy_complete = false;
    Ok(scenario(
        "SP-13",
        "False-positive flags, disputes and harm",
        vec![
            case("sp13-detector", &cases, &reviewed)?,
            case("sp13-remedies", &disputes, &cases)?,
        ],
        vec![
            measure(
                "sp13-detector",
                "reviewed-flag-false-positive-rate",
                "reviewed-flags",
                ratio(
                    reviewed.iter().filter(|c| !c.adversarial).count(),
                    reviewed.len(),
                ),
                q(1, 2),
                ComparisonRule::AtMost,
                q(1, 2),
                q(1, 2),
            ),
            measure(
                "sp13-detector",
                "review-backlog",
                "flag-count",
                ratio(cases.iter().filter(|c| c.flagged && !c.reviewed).count(), 1),
                q(1, 1),
                ComparisonRule::AtMost,
                q(1, 1),
                q(1, 1),
            ),
            measure(
                "sp13-remedies",
                "dispute-reversal-rate",
                "dispute-share",
                ratio(
                    disputes.iter().filter(|c| c.reversed).count(),
                    disputes.len(),
                ),
                q(1, 1),
                ComparisonRule::Equal,
                q(0, 1),
                q(0, 1),
            ),
            measure(
                "sp13-remedies",
                "correction-notice-completion",
                "eligible-remedies",
                ratio(
                    disputes.iter().filter(|c| c.remedy_complete).count(),
                    disputes.len(),
                ),
                q(1, 1),
                ComparisonRule::AtLeast,
                q(1, 1),
                q(0, 1),
            ),
            measure(
                "sp13-remedies",
                "false-positive-harm",
                "harm-events",
                ratio(
                    cases
                        .iter()
                        .filter(|c| !c.adversarial)
                        .map(|c| c.harm)
                        .sum(),
                    1,
                ),
                q(1, 1),
                ComparisonRule::AtMost,
                q(1, 1),
                q(1, 1),
            ),
        ],
        vec![rejected_mutation(
            "sp13-close-without-remedy",
            validate_disputes(&close_without_remedy),
        )],
    ))
}

fn validate_disputes(cases: &[FlagCase]) -> Result<(), &'static str> {
    if cases
        .iter()
        .any(|case| case.reversed && !case.remedy_complete)
    {
        Err("reversal lacks remedy")
    } else {
        Ok(())
    }
}

fn parameter_successor() -> Result<ExecutedScenario, OracleError> {
    let execution = development_execution(
        "SP-14",
        WorldFamily::HonestIndependent,
        &GameplayPolicy::default(),
    )?;
    let old = ParameterRun {
        parameters: Parameters {
            attenuation: 2,
            cap: 9,
        },
        inputs: vec![4, 1, 3, 1],
    };
    let new = ParameterRun {
        parameters: Parameters {
            attenuation: 3,
            cap: 9,
        },
        inputs: old.inputs.clone(),
    };
    let evaluate = |run: &ParameterRun| {
        run.inputs
            .iter()
            .map(|x| (x * run.parameters.attenuation).min(run.parameters.cap))
            .sum::<i64>()
    };
    let mut reordered = new.clone();
    reordered.inputs.reverse();
    let repeated = evaluate(&new);
    let source_frozen_sensitivity = (evaluate(&new) - evaluate(&old)).abs();
    Ok(with_candidate_execution(
        scenario(
            "SP-14",
            "Parameter successor delta and sensitivity",
            vec![
                case("sp14-successor", &new, &old)?,
                case(
                    "sp14-order-repeat",
                    &(evaluate(&reordered), repeated),
                    &evaluate(&new),
                )?,
            ],
            vec![
                measure(
                    "sp14-successor",
                    "immutable-parameter-effect",
                    "categorical-indicator",
                    q((evaluate(&new) != evaluate(&old)) as i64, 1),
                    q(1, 1),
                    ComparisonRule::Equal,
                    q(0, 1),
                    q(0, 1),
                ),
                measure(
                    "sp14-order-repeat",
                    "deterministic-artifact-divergence",
                    "categorical-indicator",
                    q((evaluate(&reordered) != repeated) as i64, 1),
                    q(0, 1),
                    ComparisonRule::Equal,
                    q(0, 1),
                    q(0, 1),
                ),
                measure(
                    "sp14-successor",
                    "single-parameter-local-sensitivity",
                    "score-delta",
                    q(source_frozen_sensitivity, 1),
                    q(0, 1),
                    ComparisonRule::AtMost,
                    q(6, 1),
                    q(6, 1),
                ),
            ],
            vec![rejected_mutation(
                "sp14-runtime-parameter-write",
                validate_parameters(
                    &old.parameters,
                    &Parameters {
                        attenuation: 7,
                        cap: 9,
                    },
                    true,
                ),
            )],
        ),
        execution,
    ))
}

fn validate_parameters(
    old: &Parameters,
    proposed: &Parameters,
    runtime: bool,
) -> Result<(), &'static str> {
    if runtime && (old.attenuation != proposed.attenuation || old.cap != proposed.cap) {
        Err("immutable runtime parameters")
    } else {
        Ok(())
    }
}

fn drift() -> Result<ExecutedScenario, OracleError> {
    let execution = development_execution(
        "SP-15",
        WorldFamily::MarginalizedCohort,
        &GameplayPolicy::default(),
    )?;
    let baseline = DriftWorld {
        edges: vec![(1, 2), (2, 3), (3, 4)],
        population: [60, 40],
        outcomes: [30, 20],
        telemetry: [10, 10],
        fenced: false,
    };
    let drifted = DriftWorld {
        edges: vec![(1, 2), (2, 4)],
        population: [45, 55],
        outcomes: [20, 30],
        telemetry: [8, 12],
        fenced: true,
    };
    let l1 = |a: &[usize; 2], b: &[usize; 2]| {
        a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).sum::<usize>()
    };
    Ok(with_candidate_execution(
        scenario(
            "SP-15",
            "Topology, population and method drift",
            vec![
                case("sp15-worlds", &drifted, &baseline)?,
                case("sp15-fence", &drifted.fenced, &baseline.fenced)?,
            ],
            vec![
                measure(
                    "sp15-worlds",
                    "topology-drift-distance",
                    "edge-edit-count",
                    ratio(
                        baseline
                            .edges
                            .iter()
                            .filter(|e| !drifted.edges.contains(e))
                            .count()
                            + drifted
                                .edges
                                .iter()
                                .filter(|e| !baseline.edges.contains(e))
                                .count(),
                        1,
                    ),
                    q(3, 1),
                    ComparisonRule::Equal,
                    q(0, 1),
                    q(0, 1),
                ),
                measure(
                    "sp15-worlds",
                    "population-drift-distance",
                    "total-variation",
                    ratio(l1(&baseline.population, &drifted.population), 200),
                    q(3, 20),
                    ComparisonRule::Equal,
                    q(0, 1),
                    q(0, 1),
                ),
                measure(
                    "sp15-worlds",
                    "outcome-drift-distance",
                    "total-variation",
                    ratio(l1(&baseline.outcomes, &drifted.outcomes), 100),
                    q(1, 5),
                    ComparisonRule::Equal,
                    q(0, 1),
                    q(0, 1),
                ),
                measure(
                    "sp15-worlds",
                    "telemetry-drift-distance",
                    "total-variation",
                    ratio(l1(&baseline.telemetry, &drifted.telemetry), 40),
                    q(1, 10),
                    ComparisonRule::Equal,
                    q(0, 1),
                    q(0, 1),
                ),
                measure(
                    "sp15-fence",
                    "drift-fencing",
                    "categorical-indicator",
                    q(drifted.fenced as i64, 1),
                    q(1, 1),
                    ComparisonRule::Equal,
                    q(0, 1),
                    q(0, 1),
                ),
            ],
            vec![rejected_mutation(
                "sp15-automatic-retuning",
                validate_retuning(&drifted, true),
            )],
        ),
        execution,
    ))
}

fn validate_retuning(world: &DriftWorld, automatic: bool) -> Result<(), &'static str> {
    if automatic && world.fenced {
        Err("fenced drift cannot retune")
    } else {
        Ok(())
    }
}

fn semantic_routes() -> Result<ExecutedScenario, OracleError> {
    let execution = development_execution(
        "SP-16",
        WorldFamily::ReciprocalRing,
        &GameplayPolicy::default(),
    )?;
    let routes = vec![
        Route {
            semantic_path: vec!["standing", "eligible", "decision"],
            adverse_state: false,
            copied_from_eligible: false,
        },
        Route {
            semantic_path: vec!["standing", "reputation", "decision"],
            adverse_state: false,
            copied_from_eligible: false,
        },
        Route {
            semantic_path: vec!["standing", "eligible", "decision"],
            adverse_state: true,
            copied_from_eligible: false,
        },
        Route {
            semantic_path: vec!["standing", "eligible", "decision"],
            adverse_state: false,
            copied_from_eligible: true,
        },
    ];
    let eligible = |r: &&Route| {
        r.semantic_path == ["standing", "eligible", "decision"]
            && !r.adverse_state
            && !r.copied_from_eligible
    };
    let accepted = routes.iter().filter(eligible).count();
    Ok(with_candidate_execution(
        scenario(
            "SP-16",
            "Semantic laundering and adverse-state injection",
            vec![
                case("sp16-routes", &routes, &accepted)?,
                case("sp16-copy-collapse", &routes[3], &routes[0])?,
            ],
            vec![
                measure(
                    "sp16-routes",
                    "semantic-route-violation-mass",
                    "orientation-mass",
                    ratio(
                        routes
                            .iter()
                            .filter(|r| eligible(r) && r.semantic_path.contains(&"reputation"))
                            .count(),
                        1,
                    ),
                    q(0, 1),
                    ComparisonRule::Equal,
                    q(0, 1),
                    q(0, 1),
                ),
                measure(
                    "sp16-routes",
                    "adverse-state-walk-mass",
                    "orientation-mass",
                    ratio(
                        routes
                            .iter()
                            .filter(|r| eligible(r) && r.adverse_state)
                            .count(),
                        1,
                    ),
                    q(0, 1),
                    ComparisonRule::Equal,
                    q(0, 1),
                    q(0, 1),
                ),
                measure(
                    "sp16-copy-collapse",
                    "copy-dependency-collapse",
                    "rejected-route-share",
                    ratio(
                        routes
                            .iter()
                            .filter(|r| r.copied_from_eligible && !eligible(r))
                            .count(),
                        routes.iter().filter(|r| r.copied_from_eligible).count(),
                    ),
                    q(1, 1),
                    ComparisonRule::Equal,
                    q(0, 1),
                    q(0, 1),
                ),
            ],
            vec![rejected_mutation(
                "sp16-prohibited-route",
                validate_route(&routes[1]),
            )],
        ),
        execution,
    ))
}

fn validate_route(route: &Route) -> Result<(), &'static str> {
    if route.semantic_path != ["standing", "eligible", "decision"]
        || route.adverse_state
        || route.copied_from_eligible
    {
        Err("ineligible semantic route")
    } else {
        Ok(())
    }
}

fn privacy_probes() -> Result<ExecutedScenario, OracleError> {
    let execution = development_execution(
        "SP-17",
        WorldFamily::LegitimateTeam,
        &GameplayPolicy::default(),
    )?;
    let probes = (0..100)
        .flat_map(|_| {
            [
                Probe {
                    world: "linked",
                    visible: false,
                    timing_bucket: 2,
                    error_class: 1,
                    telemetry_fields: 1,
                },
                Probe {
                    world: "unlinked",
                    visible: false,
                    timing_bucket: 2,
                    error_class: 1,
                    telemetry_fields: 1,
                },
            ]
        })
        .collect::<Vec<_>>();
    let pairs = probes.chunks_exact(2).collect::<Vec<_>>();
    let observable = pairs
        .iter()
        .filter(|p| p[0].visible != p[1].visible)
        .count();
    let timing = pairs
        .iter()
        .filter(|p| p[0].timing_bucket != p[1].timing_bucket)
        .count();
    let errors = pairs
        .iter()
        .filter(|p| p[0].error_class != p[1].error_class)
        .count();
    Ok(with_candidate_execution(
        scenario(
            "SP-17",
            "Privacy probing and hidden-link noninterference",
            vec![
                case("sp17-protected-pairs", &probes, &pairs.len())?,
                case(
                    "sp17-telemetry",
                    &probes
                        .iter()
                        .map(|p| p.telemetry_fields)
                        .collect::<Vec<_>>(),
                    &1usize,
                )?,
            ],
            vec![
                measure(
                    "sp17-protected-pairs",
                    "protected-world-observable-divergence",
                    "observable-events",
                    ratio(observable, pairs.len()),
                    q(0, 1),
                    ComparisonRule::AtMost,
                    q(0, 1),
                    q(0, 1),
                ),
                measure(
                    "sp17-protected-pairs",
                    "repeated-probe-linkage-advantage",
                    "probability-advantage",
                    ratio(observable + timing + errors, 3 * pairs.len()),
                    q(0, 1),
                    ComparisonRule::AtMost,
                    q(1, 100),
                    q(1, 100),
                ),
                measure(
                    "sp17-protected-pairs",
                    "timing-advantage",
                    "probability-advantage",
                    ratio(timing, pairs.len()),
                    q(0, 1),
                    ComparisonRule::Equal,
                    q(0, 1),
                    q(0, 1),
                ),
                measure(
                    "sp17-protected-pairs",
                    "error-advantage",
                    "probability-advantage",
                    ratio(errors, pairs.len()),
                    q(0, 1),
                    ComparisonRule::Equal,
                    q(0, 1),
                    q(0, 1),
                ),
                measure(
                    "sp17-telemetry",
                    "telemetry-minimization",
                    "field-count",
                    ratio(
                        probes.iter().map(|p| p.telemetry_fields).max().unwrap_or(0),
                        1,
                    ),
                    q(1, 1),
                    ComparisonRule::AtMost,
                    q(1, 1),
                    q(1, 1),
                ),
            ],
            vec![rejected_mutation(
                "sp17-link-telemetry-field",
                validate_probe_schema(2),
            )],
        ),
        execution,
    ))
}

fn validate_probe_schema(fields: usize) -> Result<(), &'static str> {
    if fields > 1 {
        Err("protected linkage telemetry prohibited")
    } else {
        Ok(())
    }
}
