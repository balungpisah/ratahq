#![allow(clippy::unwrap_used)]

use super::*;
use crate::trust::number::Interval64;

type Member = &'static str;
type Output<S> = ChainOutput<Member, Member, S>;

fn r(numerator: i64, denominator: i64) -> Rational {
    Rational::new(numerator, denominator)
}

fn row(source: Member, entries: &[(Member, Rational)]) -> TransitionRow<Member, Rational> {
    TransitionRow {
        source,
        entries: entries.to_vec(),
    }
}

fn seed(member: Member, group: Member, raw_weight: i64) -> Seed<Member, Member> {
    Seed {
        member,
        group,
        raw_weight: Rational::from_integer(raw_weight),
    }
}

fn input(
    members: &[Member],
    rows: Vec<TransitionRow<Member, Rational>>,
    seeds: Vec<Seed<Member, Member>>,
) -> ChainInput<Member, Member, Rational> {
    ChainInput {
        members: members.to_vec(),
        rows,
        seeds,
    }
}

fn parameters(
    restart: Rational,
    decay: Rational,
    depth: u32,
    clip_cap: Rational,
    quorum: usize,
) -> ChainParameters {
    ChainParameters {
        restart,
        decay,
        depth,
        clip_cap,
        quorum,
    }
}

const LIMITS: ChainLimits = ChainLimits {
    max_members: 1_000,
    max_edges: 10_000,
    max_groups: 64,
};

fn run(
    input: &ChainInput<Member, Member, Rational>,
    parameters: &ChainParameters,
) -> Output<Rational> {
    let output = evaluate(input, parameters, &LIMITS).unwrap();
    assert_reconciles(&output, &parameters.restart);
    output
}

fn standing<S>(output: &Output<S>, member: Member) -> &S {
    &output.standing[output.member_index(&member).unwrap()]
}

fn group_standing<S>(output: &Output<S>, group: Member, member: Member) -> &S {
    &output.group_standing[output.group_index(&group).unwrap()]
        [output.member_index(&member).unwrap()]
}

fn relative<S>(output: &Output<S>, group: Member, member: Member) -> &S {
    &output.anchor_relative[output.group_index(&group).unwrap()]
        [output.member_index(&member).unwrap()]
}

fn referee<S>(output: &Output<S>, member: Member) -> &S {
    &output.referee_weight[output.member_index(&member).unwrap()]
}

/// The §5 identities, exactly: every step's mass and sinks reconcile, and the group
/// decomposition sums to `π`.
fn assert_reconciles(output: &Output<Rational>, restart: &Rational) {
    let one_minus_restart = &Rational::one() - restart;
    assert_eq!(&output.steps[0].mass, restart);
    for pair in output.steps.windows(2) {
        let (previous, step) = (&pair[0], &pair[1]);
        let left = Rational::sum([
            &step.mass,
            &step.distance_sink,
            &step.row_sink,
            &step.clip_sink,
        ]);
        let right = restart + &(&one_minus_restart * &previous.mass);
        assert_eq!(left, right, "step does not reconcile");
    }
    for (member, value) in output.standing.iter().enumerate() {
        let decomposed = Rational::sum(output.group_standing.iter().map(|group| &group[member]));
        assert_eq!(&decomposed, value, "group decomposition of member {member}");
    }
    assert_eq!(
        Rational::sum(&output.standing),
        output.steps.last().unwrap().mass
    );
}

fn to_intervals(
    input: &ChainInput<Member, Member, Rational>,
) -> ChainInput<Member, Member, Interval64> {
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

fn assert_encloses(exact: &Output<Rational>, interval: &Output<Interval64>) {
    assert_eq!(exact.members, interval.members);
    assert_eq!(exact.groups, interval.groups);
    assert_eq!(exact.group_shares, interval.group_shares);
    assert_eq!(exact.effective_quorum, interval.effective_quorum);
    let pairs = |left: &[Rational], right: &[Interval64]| {
        assert_eq!(left.len(), right.len());
        for (value, enclosure) in left.iter().zip(right) {
            assert!(enclosure.contains(value), "{enclosure:?} misses {value}");
        }
    };
    pairs(&exact.standing, &interval.standing);
    pairs(&exact.referee_weight, &interval.referee_weight);
    for (left, right) in exact.group_standing.iter().zip(&interval.group_standing) {
        pairs(left, right);
    }
    for (left, right) in exact.anchor_relative.iter().zip(&interval.anchor_relative) {
        pairs(left, right);
    }
    for (left, right) in exact.clip_factors.iter().zip(&interval.clip_factors) {
        pairs(left, right);
    }
    assert_eq!(exact.steps.len(), interval.steps.len());
    for (left, right) in exact.steps.iter().zip(&interval.steps) {
        pairs(
            &[
                left.mass.clone(),
                left.distance_sink.clone(),
                left.row_sink.clone(),
                left.clip_sink.clone(),
            ],
            &[
                right.mass,
                right.distance_sink,
                right.row_sink,
                right.clip_sink,
            ],
        );
    }
}

/// Spec §9 restricted to the chain: `P_AR = ω_AR = 1/3`; `P_RT = ω_RT = b_RT·q_T = 1/2 · 1/2`
/// (no judgement records for T, so `q_T = q0`).
#[test]
fn worked_vector_of_the_specification() {
    let chain = input(
        &["A", "R", "T"],
        vec![row("A", &[("R", r(1, 3))]), row("R", &[("T", r(1, 4))])],
        vec![seed("A", "viewer", 1)],
    );
    let output = run(&chain, &parameters(r(1, 2), r(1, 1), 2, r(1, 1), 1));
    assert_eq!(standing(&output, "A"), &r(1, 2));
    assert_eq!(standing(&output, "R"), &r(1, 12));
    assert_eq!(standing(&output, "T"), &r(1, 96));
    assert_eq!(relative(&output, "viewer", "R"), &r(1, 6));
    assert_eq!(referee(&output, "R"), &r(1, 6));
    assert_eq!(referee(&output, "A"), &r(1, 1));
    assert_eq!(referee(&output, "T"), &r(1, 48));
    // Step 1 row sink: (1−ρ)δ · x⁰_A · (1 − 1/3) = 1/6.
    assert_eq!(output.steps[1].row_sink, r(1, 6));
    assert_eq!(output.steps[1].mass, r(7, 12));
}

/// Spec §5: `h` is relative to one mean seed of the group, so the size of an anchor group does
/// not dilute a member one of its anchors vouches for, and two anchors of one group add up.
#[test]
fn the_size_of_an_anchor_group_does_not_dilute_a_member_it_vouches_for() {
    let chain = parameters(r(1, 2), r(1, 1), 2, r(1, 1), 1);
    let alone = run(
        &input(
            &["anchor", "member"],
            vec![row("anchor", &[("member", r(1, 3))])],
            vec![seed("anchor", "council", 1)],
        ),
        &chain,
    );
    let among_five = run(
        &input(
            &["anchor", "b", "c", "d", "e", "member"],
            vec![row("anchor", &[("member", r(1, 3))])],
            vec![
                seed("anchor", "council", 1),
                seed("b", "council", 1),
                seed("c", "council", 1),
                seed("d", "council", 1),
                seed("e", "council", 1),
            ],
        ),
        &chain,
    );
    assert_eq!(relative(&alone, "council", "member"), &r(1, 6));
    assert_eq!(
        relative(&among_five, "council", "member"),
        relative(&alone, "council", "member")
    );

    let two_vouch = run(
        &input(
            &["anchor", "b", "member"],
            vec![
                row("anchor", &[("member", r(1, 3))]),
                row("b", &[("member", r(1, 3))]),
            ],
            vec![seed("anchor", "council", 1), seed("b", "council", 1)],
        ),
        &chain,
    );
    assert_eq!(relative(&two_vouch, "council", "member"), &r(1, 3));
}

fn two_anchor_chain() -> ChainInput<Member, Member, Rational> {
    input(
        &["S1", "S2", "M", "N"],
        vec![
            row("S1", &[("M", r(1, 2)), ("N", r(1, 2))]),
            row("S2", &[("M", r(1, 4))]),
        ],
        vec![seed("S1", "g1", 1), seed("S2", "g2", 1)],
    )
}

#[test]
fn quorum_takes_the_qth_largest_anchor_relative_weight() {
    let chain = two_anchor_chain();
    // ρ·a_g = 1/4. π^(g1)_M = (1/2)(1/2)(1/4) = 1/16, π^(g2)_M = (1/2)(1/4)(1/4) = 1/32.
    let one = run(&chain, &parameters(r(1, 2), r(1, 1), 1, r(1, 1), 1));
    assert_eq!(group_standing(&one, "g1", "M"), &r(1, 16));
    assert_eq!(group_standing(&one, "g2", "M"), &r(1, 32));
    assert_eq!(relative(&one, "g1", "M"), &r(1, 4));
    assert_eq!(relative(&one, "g2", "M"), &r(1, 8));
    assert_eq!(relative(&one, "g2", "N"), &r(0, 1));
    assert_eq!(referee(&one, "M"), &r(1, 4));
    assert_eq!(referee(&one, "N"), &r(1, 4));

    let two = run(&chain, &parameters(r(1, 2), r(1, 1), 1, r(1, 1), 2));
    assert_eq!(referee(&two, "M"), &r(1, 8));
    // One anchor alone gives no weight under quorum 2.
    assert_eq!(referee(&two, "N"), &r(0, 1));
    assert_eq!(referee(&two, "S1"), &r(1, 1));
    assert_eq!(referee(&two, "S2"), &r(1, 1));

    let capped = run(&chain, &parameters(r(1, 2), r(1, 1), 1, r(1, 1), 5));
    assert_eq!(capped.effective_quorum, 2);
    assert_eq!(capped.referee_weight, two.referee_weight);
}

#[test]
fn clipping_scales_every_group_by_one_factor_and_feeds_the_clip_sink() {
    // ρ = 1/3, a = 1/2 each, ρ·a = 1/6 = C. y_Z = (2/3)(1/6 + (3/4)(1/6)) = 7/36 > 1/6.
    let chain = input(
        &["A", "B", "Z", "W"],
        vec![
            row("A", &[("Z", r(1, 1))]),
            row("B", &[("Z", r(3, 4))]),
            row("Z", &[("W", r(1, 1))]),
        ],
        vec![seed("A", "g1", 1), seed("B", "g2", 1)],
    );
    let output = run(&chain, &parameters(r(1, 3), r(1, 1), 2, r(1, 6), 1));
    let z = output.member_index(&"Z").unwrap();
    for factors in &output.clip_factors {
        assert_eq!(factors[z], r(6, 7));
        for (member, factor) in factors.iter().enumerate() {
            if member != z {
                assert_eq!(factor, &r(1, 1));
            }
        }
    }
    assert_eq!(standing(&output, "Z"), &r(1, 6));
    assert_eq!(group_standing(&output, "g1", "Z"), &r(2, 21));
    assert_eq!(group_standing(&output, "g2", "Z"), &r(1, 14));
    // Downstream of the clip the decomposition keeps the clipped proportions.
    assert_eq!(group_standing(&output, "g1", "W"), &r(4, 63));
    assert_eq!(group_standing(&output, "g2", "W"), &r(1, 21));
    assert_eq!(output.steps[1].clip_sink, r(1, 36));
    assert_eq!(output.steps[2].clip_sink, r(1, 36));
    assert_eq!(relative(&output, "g1", "Z"), &r(4, 7));
}

#[test]
fn a_cycle_converges_monotonically_with_depth() {
    let chain = input(
        &["A", "B"],
        vec![row("A", &[("B", r(1, 2))]), row("B", &[("A", r(1, 2))])],
        vec![seed("A", "g", 1)],
    );
    // Fixed point: x_A = 1/2 + x_B/4, x_B = x_A/4, so x_A = 8/15, x_B = 2/15.
    let (fixed_a, fixed_b) = (r(8, 15), r(2, 15));
    let mut previous: Option<(Rational, Rational)> = None;
    for depth in 1..=MAX_CHAIN_DEPTH {
        let output = run(&chain, &parameters(r(1, 2), r(1, 1), depth, r(1, 1), 1));
        let (a, b) = (
            standing(&output, "A").clone(),
            standing(&output, "B").clone(),
        );
        assert!(a < fixed_a && b < fixed_b);
        if let Some((previous_a, previous_b)) = &previous {
            assert!(previous_a <= &a && previous_b <= &b);
            assert!((&fixed_a - &a) <= (&fixed_a - previous_a));
        }
        if depth == 2 {
            assert_eq!((&a, &b), (&r(17, 32), &r(1, 8)));
        }
        previous = Some((a, b));
    }
    let (a, _) = previous.unwrap();
    assert!(&fixed_a - &a < r(1, 1000));
}

#[test]
fn an_empty_or_zero_row_loses_everything_to_the_row_sink() {
    let chain = input(
        &["A", "B", "C"],
        vec![row("A", &[]), row("B", &[("C", r(0, 1))])],
        vec![seed("A", "g1", 1), seed("B", "g2", 1)],
    );
    let output = run(&chain, &parameters(r(1, 2), r(1, 1), 3, r(1, 1), 1));
    assert_eq!(standing(&output, "C"), &r(0, 1));
    assert_eq!(standing(&output, "A"), &r(1, 4));
    for step in &output.steps[1..] {
        // (1−ρ)δ · Σx = (1/2)(1/2).
        assert_eq!(step.row_sink, r(1, 4));
        assert_eq!(step.mass, r(1, 2));
    }
}

#[test]
fn distance_decay_feeds_the_distance_sink() {
    let chain = input(
        &["A", "B"],
        vec![row("A", &[("B", r(1, 1))])],
        vec![seed("A", "g", 1)],
    );
    let output = run(&chain, &parameters(r(1, 2), r(1, 2), 1, r(1, 1), 1));
    // (1−ρ)(1−δ)·Σx⁰ = (1/2)(1/2)(1/2); B receives (1/2)(1/2)(1)(1/2).
    assert_eq!(output.steps[1].distance_sink, r(1, 8));
    assert_eq!(standing(&output, "B"), &r(1, 8));
}

fn assert_refused(
    chain: &ChainInput<Member, Member, Rational>,
    parameters: &ChainParameters,
    needle: &str,
) {
    match evaluate(chain, parameters, &LIMITS) {
        Err(TrustError::ChainInput { reason }) => {
            assert!(reason.contains(needle), "{reason:?} lacks {needle:?}")
        }
        other => panic!("expected refusal containing {needle:?}, got {other:?}"),
    }
}

#[test]
fn invalid_rows_are_refused() {
    let good = parameters(r(1, 2), r(1, 1), 2, r(1, 1), 1);
    let seeds = || vec![seed("A", "g", 1)];
    let members = ["A", "B", "C"];
    for (rows, needle) in [
        (
            vec![row("A", &[("B", r(1, 2)), ("C", r(2, 3))])],
            "more than 1",
        ),
        (vec![row("A", &[("B", r(-1, 2))])], "negative"),
        (vec![row("A", &[("X", r(1, 2))])], "not a member"),
        (vec![row("X", &[("B", r(1, 2))])], "not a member"),
        (vec![row("A", &[("A", r(1, 2))])], "itself"),
        (vec![row("A", &[("B", r(1, 4)), ("B", r(1, 4))])], "twice"),
        (
            vec![row("A", &[("B", r(1, 4))]), row("A", &[("C", r(1, 4))])],
            "two rows",
        ),
    ] {
        assert_refused(&input(&members, rows, seeds()), &good, needle);
    }
    // A row summing to exactly 1 is admitted.
    let full = input(
        &members,
        vec![row("A", &[("B", r(1, 3)), ("C", r(2, 3))])],
        seeds(),
    );
    assert!(evaluate(&full, &good, &LIMITS).is_ok());
}

#[test]
fn invalid_parameters_and_seeds_are_refused() {
    let chain = two_anchor_chain();
    for (bad, needle) in [
        (parameters(r(0, 1), r(1, 1), 1, r(1, 1), 1), "restart"),
        (parameters(r(1, 1), r(1, 1), 1, r(1, 1), 1), "restart"),
        (parameters(r(1, 2), r(0, 1), 1, r(1, 1), 1), "decay"),
        (parameters(r(1, 2), r(3, 2), 1, r(1, 1), 1), "decay"),
        (parameters(r(1, 2), r(1, 1), 0, r(1, 1), 1), "depth"),
        (parameters(r(1, 2), r(1, 1), 7, r(1, 1), 1), "depth"),
        (parameters(r(1, 2), r(1, 1), 1, r(0, 1), 1), "clip cap"),
        (parameters(r(1, 2), r(1, 1), 1, r(3, 2), 1), "clip cap"),
        // ρ·a = 1/4 > C.
        (parameters(r(1, 2), r(1, 1), 1, r(1, 5), 1), "restart mass"),
        (parameters(r(1, 2), r(1, 1), 1, r(1, 1), 0), "quorum"),
    ] {
        assert_refused(&chain, &bad, needle);
    }
    let good = parameters(r(1, 2), r(1, 1), 1, r(1, 1), 1);
    let members = ["A", "B"];
    for (seeds, needle) in [
        (vec![], "at least one seed"),
        (vec![seed("A", "g", 0)], "non-positive"),
        (vec![seed("A", "g", -1)], "non-positive"),
        (vec![seed("A", "g", 1), seed("A", "h", 1)], "seeded twice"),
        (vec![seed("X", "g", 1)], "not a member"),
    ] {
        assert_refused(&input(&members, vec![], seeds), &good, needle);
    }
    assert_refused(
        &input(&["A", "A"], vec![], vec![seed("A", "g", 1)]),
        &good,
        "listed twice",
    );
}

#[test]
fn resource_ceilings_fail_closed() {
    let chain = two_anchor_chain();
    let good = parameters(r(1, 2), r(1, 1), 1, r(1, 1), 1);
    for (limits, resource) in [
        (
            ChainLimits {
                max_members: 3,
                ..LIMITS
            },
            "members",
        ),
        (
            ChainLimits {
                max_edges: 2,
                ..LIMITS
            },
            "edges",
        ),
        (
            ChainLimits {
                max_groups: 1,
                ..LIMITS
            },
            "seed groups",
        ),
    ] {
        match evaluate(&chain, &good, &limits) {
            Err(TrustError::ResourceCeiling { resource: got, .. }) => assert_eq!(got, resource),
            other => panic!("expected {resource} ceiling, got {other:?}"),
        }
    }
    let exact = ChainLimits {
        max_members: 4,
        max_edges: 3,
        max_groups: 2,
    };
    assert!(evaluate(&chain, &good, &exact).is_ok());
}

/// Deterministic SplitMix64 stream for generated graphs.
struct Generator(u64);

impl Generator {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: u64) -> usize {
        (self.next() % bound) as usize
    }

    fn pick<T: Clone>(&mut self, values: &[T]) -> T {
        values[self.below(values.len() as u64)].clone()
    }
}

const NAMES: [Member; 24] = [
    "m00", "m01", "m02", "m03", "m04", "m05", "m06", "m07", "m08", "m09", "m10", "m11", "m12",
    "m13", "m14", "m15", "m16", "m17", "m18", "m19", "m20", "m21", "m22", "m23",
];
const GROUPS: [Member; 4] = ["ga", "gb", "gc", "gd"];

fn generated(seed_value: u64) -> (ChainInput<Member, Member, Rational>, ChainParameters) {
    let mut generator = Generator(seed_value);
    let count = 4 + generator.below(20);
    let members = &NAMES[..count];
    let mut rows = Vec::new();
    for source in members {
        if generator.below(5) == 0 {
            continue;
        }
        let degree = generator.below(5);
        let denominator = 1 + generator.below(12) as i64;
        let mut budget = denominator;
        let mut entries: Vec<(Member, Rational)> = Vec::new();
        for _ in 0..degree {
            let target = generator.pick(members);
            if target == *source || entries.iter().any(|(existing, _)| *existing == target) {
                continue;
            }
            let numerator = generator.below(budget as u64 + 1) as i64;
            budget -= numerator;
            entries.push((target, r(numerator, denominator)));
        }
        rows.push(row(source, &entries));
    }
    let group_count = 1 + generator.below(4);
    let seed_count = 1 + generator.below(count.min(5) as u64);
    let mut seeds = Vec::new();
    for position in 0..seed_count {
        let member = members[(position * 7) % count];
        if seeds
            .iter()
            .any(|existing: &Seed<_, _>| existing.member == member)
        {
            continue;
        }
        let group = GROUPS[position % group_count];
        seeds.push(seed(member, group, 1 + generator.below(4) as i64));
    }
    let restart = generator.pick(&[r(1, 5), r(1, 3), r(1, 2), r(3, 4)]);
    let total = Rational::sum(seeds.iter().map(|seed| &seed.raw_weight));
    let largest = seeds
        .iter()
        .map(|seed| seed.raw_weight.clone())
        .max()
        .unwrap();
    let floor = &restart * &largest.checked_div(&total).unwrap();
    let clip_cap = generator.pick(&[r(1, 1), floor.clone(), &(&floor + &r(1, 1)) * &r(1, 2)]);
    let parameters = ChainParameters {
        restart,
        decay: generator.pick(&[r(1, 1), r(9, 10), r(1, 2)]),
        depth: 1 + generator.below(u64::from(MAX_CHAIN_DEPTH)) as u32,
        clip_cap,
        quorum: 1 + generator.below(3),
    };
    (input(members, rows, seeds), parameters)
}

#[test]
fn interval_results_enclose_exact_results_on_generated_graphs() {
    let mut clipped = 0;
    for seed_value in 0..150 {
        let (chain, parameters) = generated(seed_value);
        let exact = run(&chain, &parameters);
        let interval = evaluate(&to_intervals(&chain), &parameters, &LIMITS).unwrap();
        assert_encloses(&exact, &interval);
        if exact.steps.iter().any(|step| !step.clip_sink.is_zero()) {
            clipped += 1;
        }
    }
    // The generator must actually exercise clipping, not only the linear regime.
    assert!(clipped >= 10, "only {clipped} generated graphs clip");
}

#[test]
fn input_order_does_not_change_the_result() {
    for seed_value in 0..40 {
        let (chain, parameters) = generated(seed_value);
        let mut shuffled = chain.clone();
        shuffled.members.reverse();
        shuffled.rows.reverse();
        for row in &mut shuffled.rows {
            row.entries.reverse();
        }
        shuffled.seeds.reverse();
        let first = evaluate(&chain, &parameters, &LIMITS).unwrap();
        let second = evaluate(&shuffled, &parameters, &LIMITS).unwrap();
        assert_eq!(first, second);
        let intervals = to_intervals(&chain);
        assert_eq!(
            evaluate(&intervals, &parameters, &LIMITS).unwrap(),
            evaluate(&to_intervals(&shuffled), &parameters, &LIMITS).unwrap()
        );
    }
}

fn three_anchor_web() -> ChainInput<Member, Member, Rational> {
    input(
        &["A", "B", "C", "P", "Q", "R", "S"],
        vec![
            row("A", &[("P", r(1, 2)), ("Q", r(1, 4))]),
            row("B", &[("P", r(1, 3)), ("R", r(1, 3))]),
            row("C", &[("Q", r(1, 2)), ("S", r(1, 2))]),
            row("P", &[("Q", r(1, 2)), ("R", r(1, 4))]),
            row("Q", &[("S", r(1, 3)), ("A", r(1, 3))]),
            row("R", &[("P", r(1, 5))]),
        ],
        vec![seed("A", "ga", 1), seed("B", "gb", 2), seed("C", "gc", 1)],
    )
}

fn without_seed(
    chain: &ChainInput<Member, Member, Rational>,
    member: Member,
) -> ChainInput<Member, Member, Rational> {
    let mut revoked = chain.clone();
    revoked.seeds.retain(|seed| seed.member != member);
    revoked
}

/// Proves: when no clip binds in either world (C = 1 here, all masses below it), revoking an
/// anchor leaves `h_gu` of every surviving group unchanged at every member, exactly, while the
/// absolute `π^(g)` of the survivors changes (shares renormalise).
#[test]
fn revocation_keeps_surviving_anchor_relative_weights_when_no_clip_binds() {
    let chain = three_anchor_web();
    let parameters = parameters(r(1, 4), r(9, 10), 4, r(1, 1), 1);
    let before = run(&chain, &parameters);
    let after = run(&without_seed(&chain, "B"), &parameters);
    assert!(before.steps.iter().all(|step| step.clip_sink.is_zero()));
    assert!(after.steps.iter().all(|step| step.clip_sink.is_zero()));
    for group in ["ga", "gc"] {
        for member in &chain.members {
            assert_eq!(
                relative(&before, group, member),
                relative(&after, group, member),
                "h_{group},{member}"
            );
        }
        assert_ne!(
            group_standing(&before, group, "Q"),
            group_standing(&after, group, "Q")
        );
    }
}

/// Proves: a clip that binds only where the revoked group's mass goes (B1, B2, Z never receive
/// group `ga`'s mass) leaves `h` of the surviving group unchanged at every member, exactly.
#[test]
fn revocation_keeps_surviving_weights_when_clips_bind_only_outside_their_reach() {
    let chain = input(
        &["A", "Q", "B1", "B2", "Z"],
        vec![
            row("A", &[("Q", r(1, 1))]),
            row("B1", &[("Z", r(1, 1))]),
            row("B2", &[("Z", r(1, 1))]),
            row("Z", &[("B1", r(1, 2)), ("B2", r(1, 2))]),
        ],
        vec![seed("A", "ga", 1), seed("B1", "gb", 4), seed("B2", "gb", 4)],
    );
    let parameters = parameters(r(1, 10), r(1, 1), 3, r(1, 10), 1);
    let before = run(&chain, &parameters);
    let after = run(
        &without_seed(&without_seed(&chain, "B1"), "B2"),
        &parameters,
    );
    assert!(!before.steps[3].clip_sink.is_zero(), "the clip must bind");
    for member in &chain.members {
        assert_eq!(
            relative(&before, "ga", member),
            relative(&after, "ga", member)
        );
    }
    assert_eq!(relative(&before, "ga", "Q"), &r(9, 10));
}

/// Shows the limit: with one parameter set in both worlds, a clip that binds at a member the
/// surviving group shares with the revoked one changes the survivor's `h` there. Ten single-seed
/// groups, ρ = 1/4, C = 1/30 (≥ ρ·1/9, so valid after revoking S9). Before: y_Z = (3/4)(1/40 +
/// 1/40) = 3/80 > C, f = 8/9, π^(S0)_Z = 1/60, h = 2/3. After: y_Z = (3/4)(1/36) = 1/48 < C,
/// h = 3/4. Revocation stability is a property of the unclipped regime, not a general theorem.
#[test]
fn a_clip_shared_with_the_revoked_group_can_change_a_survivors_weight() {
    const SEEDS: [Member; 10] = ["S0", "S1", "S2", "S3", "S4", "S5", "S6", "S7", "S8", "S9"];
    let mut members = SEEDS.to_vec();
    members.push("Z");
    let chain = input(
        &members,
        vec![row("S0", &[("Z", r(1, 1))]), row("S9", &[("Z", r(1, 1))])],
        SEEDS.iter().map(|member| seed(member, member, 1)).collect(),
    );
    let parameters = parameters(r(1, 4), r(1, 1), 1, r(1, 30), 1);
    let before = run(&chain, &parameters);
    let after = run(&without_seed(&chain, "S9"), &parameters);
    let z = before.member_index(&"Z").unwrap();
    assert_eq!(before.clip_factors[0][z], r(8, 9));
    assert_eq!(after.clip_factors[0][z], r(1, 1));
    assert_eq!(relative(&before, "S0", "Z"), &r(2, 3));
    assert_eq!(relative(&after, "S0", "Z"), &r(3, 4));
}

#[test]
fn identical_inputs_give_identical_results() {
    let chain = three_anchor_web();
    let parameters = parameters(r(1, 4), r(9, 10), 4, r(1, 8), 2);
    assert_eq!(
        evaluate(&chain, &parameters, &LIMITS).unwrap(),
        evaluate(&chain, &parameters, &LIMITS).unwrap()
    );
    let intervals = to_intervals(&chain);
    assert_eq!(
        evaluate(&intervals, &parameters, &LIMITS).unwrap(),
        evaluate(&intervals, &parameters, &LIMITS).unwrap()
    );
}

fn overlaps(left: &Interval64, right: &Interval64) -> bool {
    left.lower() <= right.upper() && right.lower() <= left.upper()
}

/// A generated graph large enough to exercise the dense loops in `Interval64` mode: the
/// enclosures of the §5 identities must still overlap.
#[test]
fn interval_chain_scales_to_a_generated_graph() {
    let members: Vec<u32> = (0..20_000).collect();
    let mut generator = Generator(5);
    let weights: Vec<Interval64> = (1..=9)
        .map(|k| Interval64::from_rational(&r(k, 100)).unwrap())
        .collect();
    let rows: Vec<TransitionRow<u32, Interval64>> = members
        .iter()
        .map(|source| {
            let mut targets: Vec<u32> = Vec::with_capacity(10);
            while targets.len() < 10 {
                let target = generator.below(members.len() as u64) as u32;
                if target != *source && !targets.contains(&target) {
                    targets.push(target);
                }
            }
            TransitionRow {
                source: *source,
                entries: targets
                    .into_iter()
                    .map(|target| (target, generator.pick(&weights)))
                    .collect(),
            }
        })
        .collect();
    let seeds: Vec<Seed<u32, u32>> = (0..16)
        .map(|position| Seed {
            member: position * 1_249,
            group: position % 8,
            raw_weight: Rational::from_integer(1 + position % 3),
        })
        .collect();
    let chain = ChainInput {
        members,
        rows,
        seeds,
    };
    let restart = r(1, 5);
    // C = ρ · (largest share 3/31): seeds clip as soon as any inflow reaches them.
    let parameters = ChainParameters {
        restart: restart.clone(),
        decay: r(9, 10),
        depth: 4,
        clip_cap: r(3, 155),
        quorum: 2,
    };
    let limits = ChainLimits {
        max_members: 20_000,
        max_edges: 200_000,
        max_groups: 8,
    };
    let output = evaluate(&chain, &parameters, &limits).unwrap();
    let restart_interval = Interval64::from_rational(&restart).unwrap();
    let carry = Interval64::from_rational(&(&Rational::one() - &restart)).unwrap();
    for pair in output.steps.windows(2) {
        let (previous, step) = (&pair[0], &pair[1]);
        let left = step
            .mass
            .add(&step.distance_sink)
            .and_then(|sum| sum.add(&step.row_sink))
            .and_then(|sum| sum.add(&step.clip_sink))
            .unwrap();
        let right = carry
            .mul(&previous.mass)
            .and_then(|sum| sum.add(&restart_interval))
            .unwrap();
        assert!(overlaps(&left, &right));
    }
    assert!(
        output
            .steps
            .iter()
            .any(|step| step.clip_sink.upper() > Rational::zero())
    );
    for member in (0..20_000).step_by(97) {
        let decomposed = output
            .group_standing
            .iter()
            .try_fold(Interval64::zero(), |sum, group| sum.add(&group[member]))
            .unwrap();
        assert!(overlaps(&decomposed, &output.standing[member]));
        assert!(output.referee_weight[member].upper() <= Rational::one());
    }
}

/// One run whose expected values were computed by a second, independently written
/// implementation of the clipped-restart iteration (the retired research oracle, last
/// present at commit `e7e885c`), not by this module.
struct Vector {
    edges: &'static [(Member, Member, i64, i64)],
    seeds: &'static [(Member, Member, i64)],
    restart: (i64, i64),
    decay: (i64, i64),
    depth: u32,
    clip_cap: (i64, i64),
    /// Every member and its standing `π`.
    standing: &'static [(Member, &'static str)],
    /// Every nonzero group share `(group, member, value)`; all others must be zero.
    group_standing: &'static [(Member, Member, &'static str)],
    /// `mass, distance sink, row sink, clip sink` for each depth from 0.
    steps: &'static [[&'static str; 4]],
}

fn assert_vector(vector: &Vector) {
    let members: Vec<Member> = vector.standing.iter().map(|(member, _)| *member).collect();
    let mut rows = std::collections::BTreeMap::<Member, Vec<(Member, Rational)>>::new();
    for (source, target, numerator, denominator) in vector.edges {
        rows.entry(source)
            .or_default()
            .push((target, r(*numerator, *denominator)));
    }
    let output = run(
        &input(
            &members,
            rows.iter()
                .map(|(source, entries)| row(source, entries))
                .collect(),
            vector
                .seeds
                .iter()
                .map(|(member, group, weight)| seed(member, group, *weight))
                .collect(),
        ),
        &parameters(
            r(vector.restart.0, vector.restart.1),
            r(vector.decay.0, vector.decay.1),
            vector.depth,
            r(vector.clip_cap.0, vector.clip_cap.1),
            1,
        ),
    );
    let exact = |value: &str| value.parse::<Rational>().unwrap();
    for (member, expected) in vector.standing {
        assert_eq!(standing(&output, member), &exact(expected), "π_{member}");
    }
    for group in &output.groups {
        for member in &members {
            let expected = vector
                .group_standing
                .iter()
                .find(|(in_group, of, _)| in_group == group && of == member)
                .map_or_else(Rational::zero, |(_, _, value)| exact(value));
            assert_eq!(
                group_standing(&output, group, member),
                &expected,
                "π^({group})_{member}"
            );
        }
    }
    let steps: Vec<[Rational; 4]> = output
        .steps
        .iter()
        .map(|step| {
            [
                step.mass.clone(),
                step.distance_sink.clone(),
                step.row_sink.clone(),
                step.clip_sink.clone(),
            ]
        })
        .collect();
    let expected: Vec<[Rational; 4]> = vector.steps.iter().map(|step| step.map(exact)).collect();
    assert_eq!(steps, expected);
}

#[test]
fn independent_vector_for_a_chain() {
    assert_vector(&Vector {
        edges: &[("A", "B", 1, 2), ("B", "C", 2, 3), ("C", "D", 1, 3)],
        seeds: &[("A", "g", 1)],
        restart: (1, 3),
        decay: (9, 10),
        depth: 4,
        clip_cap: (1, 1),
        standing: &[("A", "1/3"), ("B", "1/10"), ("C", "1/25"), ("D", "1/125")],
        group_standing: &[
            ("g", "A", "1/3"),
            ("g", "B", "1/10"),
            ("g", "C", "1/25"),
            ("g", "D", "1/125"),
        ],
        steps: &[
            ["1/3", "0", "0", "0"],
            ["13/30", "1/45", "1/10", "0"],
            ["71/150", "13/450", "3/25", "0"],
            ["361/750", "71/2250", "17/125", "0"],
            ["361/750", "361/11250", "88/625", "0"],
        ],
    });
}

/// The clip binds at `Z` in every step: `ρ·a = 1/9 = C` and `y_Z = 1/6 > C`.
#[test]
fn independent_vector_for_fan_in_with_a_binding_clip() {
    assert_vector(&Vector {
        edges: &[
            ("S1", "Z", 1, 1),
            ("S2", "Z", 3, 4),
            ("S3", "Z", 1, 2),
            ("Z", "W", 1, 2),
        ],
        seeds: &[("S1", "g1", 1), ("S2", "g2", 1), ("S3", "g3", 1)],
        restart: (1, 3),
        decay: (1, 1),
        depth: 3,
        clip_cap: (1, 9),
        standing: &[
            ("S1", "1/9"),
            ("S2", "1/9"),
            ("S3", "1/9"),
            ("W", "1/27"),
            ("Z", "1/9"),
        ],
        group_standing: &[
            ("g1", "S1", "1/9"),
            ("g2", "S2", "1/9"),
            ("g3", "S3", "1/9"),
            ("g1", "W", "4/243"),
            ("g2", "W", "1/81"),
            ("g3", "W", "2/243"),
            ("g1", "Z", "4/81"),
            ("g2", "Z", "1/27"),
            ("g3", "Z", "2/81"),
        ],
        steps: &[
            ["1/3", "0", "0", "0"],
            ["4/9", "0", "1/18", "1/18"],
            ["13/27", "0", "5/54", "1/18"],
            ["13/27", "0", "19/162", "1/18"],
        ],
    });
}

#[test]
fn independent_vector_for_a_cycle() {
    assert_vector(&Vector {
        edges: &[("A", "B", 1, 2), ("B", "A", 1, 3), ("B", "C", 1, 3)],
        seeds: &[("A", "g", 1)],
        restart: (1, 4),
        decay: (1, 1),
        depth: 5,
        clip_cap: (1, 1),
        standing: &[("A", "1129/4096"), ("B", "3387/32768"), ("C", "105/4096")],
        group_standing: &[
            ("g", "A", "1129/4096"),
            ("g", "B", "3387/32768"),
            ("g", "C", "105/4096"),
        ],
        steps: &[
            ["1/4", "0", "0", "0"],
            ["11/32", "0", "3/32", "0"],
            ["25/64", "0", "15/128", "0"],
            ["409/1024", "0", "147/1024", "0"],
            ["827/2048", "0", "597/4096", "0"],
            ["13259/32768", "0", "4857/32768", "0"],
        ],
    });
}

/// Group `gb` holds two seeds and both groups reach `M` and `N`.
#[test]
fn independent_vector_for_two_groups_with_shared_reach() {
    assert_vector(&Vector {
        edges: &[
            ("A", "M", 1, 2),
            ("B", "M", 1, 2),
            ("B2", "N", 1, 1),
            ("M", "N", 1, 4),
            ("N", "M", 1, 4),
        ],
        seeds: &[("A", "ga", 2), ("B", "gb", 1), ("B2", "gb", 1)],
        restart: (1, 2),
        decay: (4, 5),
        depth: 4,
        clip_cap: (1, 4),
        standing: &[
            ("A", "1/4"),
            ("B", "1/8"),
            ("B2", "1/8"),
            ("M", "101/1250"),
            ("N", "2323/40000"),
        ],
        group_standing: &[
            ("ga", "A", "1/4"),
            ("gb", "B", "1/8"),
            ("gb", "B2", "1/8"),
            ("ga", "M", "101/2000"),
            ("gb", "M", "303/10000"),
            ("ga", "N", "101/20000"),
            ("gb", "N", "2121/40000"),
        ],
        steps: &[
            ["1/2", "0", "0", "0"],
            ["5/8", "1/20", "3/40", "0"],
            ["51/80", "1/16", "9/80", "0"],
            ["511/800", "51/800", "93/800", "0"],
            ["5111/8000", "511/8000", "933/8000", "0"],
        ],
    });
}
