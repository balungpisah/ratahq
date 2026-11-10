//! The sparse-frontier evaluation against the dense iteration it replaced, and its cost on a
//! large graph.
#![allow(clippy::unwrap_used)]

use std::time::Instant;

use super::*;
use crate::trust::number::Interval64;

/// The dense iteration exactly as it stood before the sparse frontier (every member visited
/// every step), on already-valid input. Kept as an independent reference.
fn dense_reference<S: Scalar>(
    input: &ChainInput<u32, u32, S>,
    parameters: &ChainParameters,
) -> ChainOutput<u32, u32, S> {
    let mut members = input.members.clone();
    members.sort_unstable();
    let count = members.len();
    let at = |member: &u32| members.binary_search(member).unwrap();
    let mut groups: Vec<u32> = input.seeds.iter().map(|seed| seed.group).collect();
    groups.sort_unstable();
    groups.dedup();
    let total = Rational::sum(input.seeds.iter().map(|seed| &seed.raw_weight));
    let mut restart = vec![S::zero(); count];
    let mut is_seed = vec![false; count];
    let mut group_shares = vec![Rational::zero(); groups.len()];
    let mut group_restart: Vec<Vec<(usize, S)>> = vec![Vec::new(); groups.len()];
    for seed in &input.seeds {
        let member = at(&seed.member);
        let share = seed.raw_weight.checked_div(&total).unwrap();
        let mass = S::from_rational(&(&parameters.restart * &share)).unwrap();
        let group = groups.binary_search(&seed.group).unwrap();
        group_shares[group] = &group_shares[group] + &share;
        restart[member] = mass.clone();
        is_seed[member] = true;
        group_restart[group].push((member, mass));
    }
    let carried = &(&Rational::one() - &parameters.restart) * &parameters.decay;
    let transfer_factor = S::from_rational(&carried).unwrap();
    let mut rows: Vec<Vec<(usize, S)>> = vec![Vec::new(); count];
    let mut row_loss = vec![transfer_factor.clone(); count];
    for row in &input.rows {
        let source = at(&row.source);
        let mut sum = S::zero();
        let mut entries: Vec<(usize, S)> = row
            .entries
            .iter()
            .map(|(target, weight)| (at(target), weight.clone()))
            .collect();
        entries.sort_unstable_by_key(|(target, _)| *target);
        for (target, weight) in entries {
            sum = sum.add(&weight).unwrap();
            if !weight.is_exact_zero() {
                rows[source].push((target, transfer_factor.mul(&weight).unwrap()));
            }
        }
        row_loss[source] = transfer_factor.mul(&S::one().saturating_sub(&sum)).unwrap();
    }
    let propagate = |x: &[S], y: &mut [S]| {
        for (source, mass) in x.iter().enumerate() {
            if mass.is_exact_zero() {
                continue;
            }
            for (target, transfer) in &rows[source] {
                y[*target] = y[*target].add(&transfer.mul(mass).unwrap()).unwrap();
            }
        }
    };
    let sum = |values: &[S]| {
        values
            .iter()
            .fold(S::zero(), |total, value| total.add(value).unwrap())
    };
    let one = S::one();
    let cap = S::from_rational(&parameters.clip_cap).unwrap();
    let distance = S::from_rational(
        &(&(&Rational::one() - &parameters.restart) * &(&Rational::one() - &parameters.decay)),
    )
    .unwrap();
    let mut x = restart.clone();
    let mut steps = vec![StepAccount {
        mass: sum(&x),
        distance_sink: S::zero(),
        row_sink: S::zero(),
        clip_sink: S::zero(),
    }];
    let mut clip_factors = Vec::new();
    for _ in 0..parameters.depth {
        let mut y = restart.clone();
        propagate(&x, &mut y);
        let distance_sink = distance.mul(&steps[steps.len() - 1].mass).unwrap();
        let row_sink = row_loss
            .iter()
            .zip(&x)
            .fold(S::zero(), |total, (loss, mass)| {
                total.add(&loss.mul(mass).unwrap()).unwrap()
            });
        let mut clip_sink = S::zero();
        let mut factors = Vec::with_capacity(count);
        for value in &mut y {
            if value.certainly_at_most(&cap) {
                factors.push(one.clone());
            } else {
                factors.push(cap.checked_div(value).unwrap().minimum(&one));
                clip_sink = clip_sink.add(&value.saturating_sub(&cap)).unwrap();
                *value = value.minimum(&cap);
            }
        }
        x = y;
        steps.push(StepAccount {
            mass: sum(&x),
            distance_sink,
            row_sink,
            clip_sink,
        });
        clip_factors.push(factors);
    }
    let group_standing: Vec<Vec<S>> = group_restart
        .iter()
        .map(|seeds| {
            let mut seeded = vec![S::zero(); count];
            for (member, mass) in seeds {
                seeded[*member] = mass.clone();
            }
            let mut x = seeded.clone();
            for factors in &clip_factors {
                let mut y = seeded.clone();
                propagate(&x, &mut y);
                for (value, factor) in y.iter_mut().zip(factors) {
                    if !value.is_exact_zero() {
                        *value = factor.mul(value).unwrap();
                    }
                }
                x = y;
            }
            x
        })
        .collect();
    let anchor_relative: Vec<Vec<S>> = group_standing
        .iter()
        .zip(group_shares.iter().zip(&group_restart))
        .map(|(standing, (share, seeds_in_group))| {
            let inverse = Rational::from_integer(seeds_in_group.len())
                .checked_div(&(&parameters.restart * share))
                .unwrap();
            let inverse = S::from_rational(&inverse).unwrap();
            standing
                .iter()
                .map(|value| value.mul(&inverse).unwrap())
                .collect()
        })
        .collect();
    let quorum = parameters.quorum.min(groups.len());
    let referee_weight = (0..count)
        .map(|member| {
            if is_seed[member] {
                return one.clone();
            }
            let column: Vec<S> = anchor_relative
                .iter()
                .map(|group| group[member].clone())
                .collect();
            S::nth_largest(&column, quorum).unwrap().minimum(&one)
        })
        .collect();
    ChainOutput {
        members,
        groups,
        group_shares,
        standing: x,
        group_standing,
        anchor_relative,
        referee_weight,
        steps,
        clip_factors,
        effective_quorum: quorum,
    }
}

/// Deterministic SplitMix64 stream.
struct Generator(u64);

impl Generator {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }
}

/// A random graph whose rows sum to at most 1, with clip caps that bind.
fn generated(seed: u64, members: u32) -> (ChainInput<u32, u32, Rational>, ChainParameters) {
    let mut generator = Generator(seed);
    let mut rows = Vec::new();
    for source in 0..members {
        if generator.below(4) == 0 {
            continue;
        }
        let denominator = 2 + generator.below(10) as i64;
        let mut budget = denominator;
        let mut entries: Vec<(u32, Rational)> = Vec::new();
        for _ in 0..generator.below(6) {
            let target = generator.below(u64::from(members)) as u32;
            if target == source || entries.iter().any(|(existing, _)| *existing == target) {
                continue;
            }
            let numerator = generator.below(budget as u64 + 1) as i64;
            budget -= numerator;
            entries.push((target, Rational::new(numerator, denominator)));
        }
        rows.push(TransitionRow { source, entries });
    }
    let seeds: Vec<Seed<u32, u32>> = (0..1 + generator.below(4) as u32)
        .map(|position| Seed {
            member: (position * 5) % members,
            group: position % 3,
            raw_weight: Rational::from_integer(1 + generator.below(3)),
        })
        .collect();
    let mut unique = seeds.clone();
    unique.sort_by_key(|seed| seed.member);
    unique.dedup_by_key(|seed| seed.member);
    let restart = Rational::new(1, 2 + generator.below(4) as i64);
    let largest = unique
        .iter()
        .map(|seed| seed.raw_weight.clone())
        .max()
        .unwrap();
    let total = Rational::sum(unique.iter().map(|seed| &seed.raw_weight));
    let floor = &restart * &largest.checked_div(&total).unwrap();
    let clip_cap = if generator.below(2) == 0 {
        Rational::one()
    } else {
        floor
    };
    let parameters = ChainParameters {
        restart,
        decay: Rational::new(9, 10),
        depth: 1 + generator.below(u64::from(MAX_CHAIN_DEPTH)) as u32,
        clip_cap,
        quorum: 1 + generator.below(2) as usize,
    };
    let input = ChainInput {
        members: (0..members).collect(),
        rows,
        seeds: unique,
    };
    (input, parameters)
}

fn intervals(input: &ChainInput<u32, u32, Rational>) -> ChainInput<u32, u32, Interval64> {
    ChainInput {
        members: input.members.clone(),
        rows: input
            .rows
            .iter()
            .map(|row| TransitionRow {
                source: row.source,
                entries: row
                    .entries
                    .iter()
                    .map(|(target, weight)| (*target, Interval64::from_rational(weight).unwrap()))
                    .collect(),
            })
            .collect(),
        seeds: input.seeds.clone(),
    }
}

const LIMITS: ChainLimits = ChainLimits {
    max_members: 100_000,
    max_edges: 1_000_000,
    max_groups: 8,
};

/// The sparse frontier changes cost, never a value: in both number systems its output is
/// identical, field for field, to the dense iteration's.
#[test]
fn the_sparse_frontier_reproduces_the_dense_iteration_exactly() {
    let mut clipped = 0;
    for seed in 0..120 {
        // Small graphs accumulate by sorting, large ones densely: both paths are exercised.
        let members = if seed % 3 == 0 { 400 } else { 12 };
        let (input, parameters) = generated(seed, members);
        let exact = evaluate(&input, &parameters, &LIMITS).unwrap();
        assert_eq!(exact, dense_reference(&input, &parameters), "seed {seed}");
        let interval_input = intervals(&input);
        assert_eq!(
            evaluate(&interval_input, &parameters, &LIMITS).unwrap(),
            dense_reference(&interval_input, &parameters),
            "seed {seed} (Interval64)"
        );
        if exact.steps.iter().any(|step| !step.clip_sink.is_zero()) {
            clipped += 1;
        }
    }
    assert!(clipped >= 10, "only {clipped} generated graphs clip");
}

/// A personal view on 200,000 members with out-degree 10 and `D = 3` reads exactly the rows
/// of the members within two hops of the viewer (once for the total run, once for the group
/// replay) and reaches exactly the members within three hops.
#[test]
fn a_personal_view_touches_only_its_neighbourhood() {
    const MEMBERS: usize = 200_000;
    const DEGREE: usize = 10;
    let mut generator = Generator(77);
    let weights: Vec<Interval64> = (1..=9)
        .map(|k| Interval64::from_rational(&Rational::new(k, 100)).unwrap())
        .collect();
    let mut adjacency: Vec<Vec<usize>> = Vec::with_capacity(MEMBERS);
    let rows: Vec<TransitionRow<usize, Interval64>> = (0..MEMBERS)
        .map(|source| {
            let mut targets: Vec<usize> = Vec::with_capacity(DEGREE);
            while targets.len() < DEGREE {
                let target = generator.below(MEMBERS as u64) as usize;
                if target != source && !targets.contains(&target) {
                    targets.push(target);
                }
            }
            adjacency.push(targets.clone());
            TransitionRow {
                source,
                entries: targets
                    .into_iter()
                    .map(|target| (target, weights[generator.below(9) as usize]))
                    .collect(),
            }
        })
        .collect();
    let parameters = ChainParameters {
        restart: Rational::new(1, 5),
        decay: Rational::new(9, 10),
        depth: 3,
        clip_cap: Rational::one(),
        quorum: 1,
    };
    let limits = ChainLimits {
        max_members: MEMBERS,
        max_edges: MEMBERS * DEGREE,
        max_groups: 1,
    };
    let chain = PreparedChain::new(MEMBERS, &rows, &parameters, &limits).unwrap();
    let viewer = 12_345;

    // Independent breadth-first ball of radius k around the viewer.
    let mut balls: Vec<Vec<usize>> = vec![vec![viewer]];
    for _ in 0..3 {
        let mut next: Vec<usize> = balls[balls.len() - 1].clone();
        for member in &balls[balls.len() - 1] {
            next.extend(&adjacency[*member]);
        }
        next.sort_unstable();
        next.dedup();
        balls.push(next);
    }

    let started = Instant::now();
    let run = chain
        .run(&[Seed {
            member: viewer,
            group: 0_u32,
            raw_weight: Rational::one(),
        }])
        .unwrap();
    let elapsed = started.elapsed();
    let reached: Vec<usize> = run.standing.iter().map(|(member, _)| *member).collect();
    assert_eq!(reached, balls[3]);
    assert_eq!(run.members_reached(), balls[3].len());
    let frontier_rows: usize = balls[..3].iter().map(Vec::len).sum();
    assert_eq!(run.work.rows_read, 2 * frontier_rows);
    assert_eq!(run.work.edges_read, 2 * frontier_rows * DEGREE);
    assert!(balls[3].len() < 1_500, "the neighbourhood is small");
    assert!(run.work.edges_read < MEMBERS * DEGREE / 50);
    assert!(
        elapsed.as_secs() < 5,
        "a personal view took {elapsed:?} on an unoptimised build"
    );
}
