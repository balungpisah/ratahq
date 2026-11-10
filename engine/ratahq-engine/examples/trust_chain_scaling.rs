//! Scaling check for the `Interval64` referral chain (`docs/plans/2026-11-10-trust-math-v2.md`
//! §5, §7): 200,000 members, 2,000,000 edges, 8 seed groups, depth 4.
//!
//! Run with `cargo run --release -p ratahq-engine --example trust_chain_scaling [seeds_per_group]`
//! (default 2); measure peak memory with `/usr/bin/time -l` on macOS. Exactly-zero masses are
//! skipped, so few seeds per group reach few members within four steps; a few hundred seeds per
//! group makes every member carry mass from every group, the dense worst case.

use std::{error::Error, time::Instant};

use ratahq_engine::{
    Rational,
    trust::{
        chain::{ChainInput, ChainLimits, ChainParameters, Seed, TransitionRow, evaluate},
        number::{Interval64, Rounding, Scalar},
    },
};

const MEMBERS: u32 = 200_000;
const OUT_DEGREE: usize = 10;
const GROUPS: u32 = 8;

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

fn main() -> Result<(), Box<dyn Error>> {
    let seeds_per_group: u32 = match std::env::args().nth(1) {
        Some(argument) => argument.parse()?,
        None => 2,
    };
    let started = Instant::now();
    let mut generator = Generator(20_261_110);
    // Weights k/100 for k = 1..=9, so every row of ten sums to at most 9/10.
    let weights = (1..=9)
        .map(|k| Interval64::from_rational(&Rational::new(k, 100)))
        .collect::<Result<Vec<_>, _>>()?;
    let rows: Vec<TransitionRow<u32, Interval64>> = (0..MEMBERS)
        .map(|source| {
            let mut entries: Vec<(u32, Interval64)> = Vec::with_capacity(OUT_DEGREE);
            while entries.len() < OUT_DEGREE {
                let target = generator.below(u64::from(MEMBERS)) as u32;
                if target != source && entries.iter().all(|(existing, _)| *existing != target) {
                    let weight = weights[generator.below(weights.len() as u64) as usize];
                    entries.push((target, weight));
                }
            }
            TransitionRow { source, entries }
        })
        .collect();
    let seeds: Vec<Seed<u32, u32>> = (0..GROUPS * seeds_per_group)
        .map(|position| Seed {
            member: position * (MEMBERS / (GROUPS * seeds_per_group)),
            group: position % GROUPS,
            raw_weight: Rational::one(),
        })
        .collect();
    let restart = Rational::new(1, 5);
    let seed_count = i64::from(GROUPS * seeds_per_group);
    // C = ρ · (largest seed share): seeds clip as soon as any inflow reaches them.
    let clip_cap = &restart * &Rational::new(1, seed_count);
    let input = ChainInput {
        members: (0..MEMBERS).collect(),
        rows,
        seeds,
    };
    let parameters = ChainParameters {
        restart,
        decay: Rational::new(9, 10),
        depth: 4,
        clip_cap,
        quorum: 2,
    };
    let limits = ChainLimits {
        max_members: MEMBERS as usize,
        max_edges: MEMBERS as usize * OUT_DEGREE,
        max_groups: GROUPS as usize,
    };
    let generated = started.elapsed();

    let evaluation_started = Instant::now();
    let output = evaluate(&input, &parameters, &limits)?;
    let evaluated = evaluation_started.elapsed();

    let reached = output
        .standing
        .iter()
        .filter(|value| !value.is_exact_zero())
        .count();
    let group_reach = output
        .group_standing
        .iter()
        .map(|group| group.iter().filter(|value| !value.is_exact_zero()).count())
        .sum::<usize>();
    let weighted = output
        .referee_weight
        .iter()
        .filter(|weight| !weight.is_exact_zero())
        .count();
    let clipped = output
        .clip_factors
        .iter()
        .map(|factors| {
            factors
                .iter()
                .filter(|factor| **factor != Interval64::one())
                .count()
        })
        .collect::<Vec<_>>();
    println!(
        "members {MEMBERS}, edges {}, groups {GROUPS}, depth {}",
        limits.max_edges, parameters.depth
    );
    println!("input generation: {generated:?}");
    println!("chain evaluation: {evaluated:?}");
    println!("seeds: {}", input.seeds.len());
    println!("members with standing > 0: {reached}");
    println!("(group, member) pairs with standing > 0: {group_reach}");
    println!("members with referee weight > 0: {weighted}");
    println!("members with clip factor != 1 per step (binding or undecided): {clipped:?}");
    for (step, account) in output.steps.iter().enumerate() {
        println!(
            "step {step}: mass [{}, {}] (width {}), clip sink upper {}",
            account.mass.to_decimal(12, Rounding::Down),
            account.mass.to_decimal(12, Rounding::Up),
            &account.mass.upper() - &account.mass.lower(),
            account.clip_sink.to_decimal(12, Rounding::Up),
        );
    }
    Ok(())
}
