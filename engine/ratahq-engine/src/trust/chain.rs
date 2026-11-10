//! The clipped-restart referral chain (`docs/plans/2026-11-10-trust-math-v2.md` §5).
//!
//! ```text
//! x⁰ = clip(ρ·a)
//! yᵏ = ρ·a + (1−ρ)·δ·Pᵀ·xᵏ⁻¹      k = 1..D
//! xᵏ = clip(yᵏ),  clip(y)_u = min(C, y_u)
//! π  = xᴰ
//! ```
//!
//! Clipping at member `u` in step `k` scales everything arriving there by one factor
//! `f = x_u / y_u = min(1, C / y_u)`, so the iteration is linear per seed group once the factors
//! are known: replaying it per group with the stored factors gives `π^(g)` with
//! `Σ_g π^(g) = π`, at cost `O(D · edges · groups)` and without enumerating paths.
//!
//! Every step's mass reconciles with three sinks:
//! `Σxᵏ + distanceᵏ + rowᵏ + clipᵏ = ρ + (1−ρ)·Σxᵏ⁻¹`, exactly in [`Rational`] mode.

use std::fmt;

use crate::{error::TrustError, rational::Rational, trust::number::Scalar};

/// Largest admitted depth `D` (§3).
pub const MAX_CHAIN_DEPTH: u32 = 6;

/// One row of the transition matrix `P`: the referral weights from `source`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransitionRow<M, S> {
    pub source: M,
    /// `(target, P_source,target)`; weights are non-negative and sum to at most 1.
    pub entries: Vec<(M, S)>,
}

/// One governed seed: community anchors carry their group; the personal view is one seed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Seed<M, G> {
    pub member: M,
    pub group: G,
    /// Strictly positive; shares are `raw_weight / Σ raw_weight` over all seeds.
    pub raw_weight: Rational,
}

/// Everything the chain reads. Rows absent for a member mean the member refers to nobody.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChainInput<M, G, S> {
    pub members: Vec<M>,
    pub rows: Vec<TransitionRow<M, S>>,
    pub seeds: Vec<Seed<M, G>>,
}

/// Governed chain parameters (§3), validated before any computation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChainParameters {
    /// Restart `ρ`, `0 < ρ < 1`.
    pub restart: Rational,
    /// Decay `δ`, `0 < δ ≤ 1`.
    pub decay: Rational,
    /// Depth `D`, `1..=MAX_CHAIN_DEPTH`.
    pub depth: u32,
    /// Clip cap `C`, `0 < C ≤ 1` and `C ≥ ρ·a_k` for every seed share `a_k`.
    pub clip_cap: Rational,
    /// Anchor quorum `q ≥ 1`; capped at the number of seed groups.
    pub quorum: usize,
}

/// Resource ceilings; an input above any of them is refused before allocation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChainLimits {
    pub max_members: usize,
    /// Counted over all row entries, zero weights included.
    pub max_edges: usize,
    pub max_groups: usize,
}

/// Mass and sinks of one step. Step 0 carries only the restart mass `ρ`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StepAccount<S> {
    /// `Σ_u xᵏ_u`.
    pub mass: S,
    /// `(1−ρ)(1−δ)·Σxᵏ⁻¹`.
    pub distance_sink: S,
    /// `(1−ρ)δ·Σ_u xᵏ⁻¹_u (1 − Σ_v P_uv)`.
    pub row_sink: S,
    /// `Σ_u (yᵏ_u − xᵏ_u)`.
    pub clip_sink: S,
}

/// The chain's result. Every per-member vector is indexed like [`ChainOutput::members`]; every
/// per-group vector like [`ChainOutput::groups`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChainOutput<M, G, S> {
    /// Members in ascending order.
    pub members: Vec<M>,
    /// Seed groups in ascending order.
    pub groups: Vec<G>,
    /// Exact group shares `a_g`, summing to 1.
    pub group_shares: Vec<Rational>,
    /// `π_u`.
    pub standing: Vec<S>,
    /// `π^(g)_u` as `[group][member]`.
    pub group_standing: Vec<Vec<S>>,
    /// `h_gu = π^(g)_u / (ρ·a_g)` as `[group][member]`.
    pub anchor_relative: Vec<Vec<S>>,
    /// `g_u = min(1, q-th largest h_gu)`, and 1 for every seed member.
    pub referee_weight: Vec<S>,
    /// Steps `0..=D`.
    pub steps: Vec<StepAccount<S>>,
    /// Clip factors `f = min(1, C/y_u)` as `[k−1][member]` for steps `k = 1..=D`.
    pub clip_factors: Vec<Vec<S>>,
    /// `min(q, number of groups)`.
    pub effective_quorum: usize,
}

impl<M: Ord, G: Ord, S> ChainOutput<M, G, S> {
    pub fn member_index(&self, member: &M) -> Option<usize> {
        self.members.binary_search(member).ok()
    }

    pub fn group_index(&self, group: &G) -> Option<usize> {
        self.groups.binary_search(group).ok()
    }
}

/// Runs the chain of §5 over `input`.
///
/// Refuses (never defaults) on: parameters out of range; a resource ceiling exceeded; duplicate
/// or unknown members; no seeds, a non-positive seed weight, a member seeded twice, or a seed
/// whose restart mass `ρ·a_k` exceeds `C`; two rows for one source, a repeated target in a row,
/// a self-transition, a negative weight, or a row whose sum provably exceeds 1. In
/// [`crate::trust::number::Interval64`] mode "provably" means the enclosure of the row sum lies
/// above 1; a row whose enclosure straddles 1 cannot be told from an exactly saturated row and
/// is accepted, its row sink enclosed by `max(0, 1 − Σ)`.
pub fn evaluate<M, G, S>(
    input: &ChainInput<M, G, S>,
    parameters: &ChainParameters,
    limits: &ChainLimits,
) -> Result<ChainOutput<M, G, S>, TrustError>
where
    M: Ord + Clone + fmt::Debug,
    G: Ord + Clone + fmt::Debug,
    S: Scalar,
{
    validate_parameters(parameters)?;
    within_ceiling("members", limits.max_members, input.members.len())?;
    let edge_count = input.rows.iter().fold(0_usize, |total, row| {
        total.saturating_add(row.entries.len())
    });
    within_ceiling("edges", limits.max_edges, edge_count)?;

    let mut members = input.members.clone();
    members.sort_unstable();
    if let Some(pair) = members.windows(2).find(|pair| pair[0] == pair[1]) {
        return Err(invalid(format!("member {:?} is listed twice", pair[0])));
    }
    let index = MemberIndex(&members);
    let seeds = SeedPlan::new(&input.seeds, &index, parameters, limits)?;
    let graph = Graph::new(&input.rows, &index, parameters)?;

    let total = run_total(&graph, &seeds, parameters)?;
    let group_standing = seeds
        .group_restart
        .iter()
        .map(|restart| replay_group(&graph, restart, &total.clip_factors))
        .collect::<Result<Vec<_>, _>>()?;
    let anchor_relative = group_standing
        .iter()
        .zip(&seeds.inverse_restart)
        .map(|(standing, inverse)| {
            standing
                .iter()
                .map(|value| value.mul(inverse))
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>()?;
    let effective_quorum = parameters.quorum.min(seeds.groups.len());
    let referee_weight = referee_weights(&anchor_relative, &seeds.is_seed, effective_quorum)?;

    Ok(ChainOutput {
        members,
        groups: seeds.groups,
        group_shares: seeds.group_shares,
        standing: total.standing,
        group_standing,
        anchor_relative,
        referee_weight,
        steps: total.steps,
        clip_factors: total.clip_factors,
        effective_quorum,
    })
}

fn invalid(reason: impl Into<String>) -> TrustError {
    TrustError::ChainInput {
        reason: reason.into(),
    }
}

fn within_ceiling(
    resource: &'static str,
    limit: usize,
    requested: usize,
) -> Result<(), TrustError> {
    if requested > limit {
        return Err(TrustError::ResourceCeiling {
            resource,
            limit,
            requested,
        });
    }
    Ok(())
}

fn validate_parameters(parameters: &ChainParameters) -> Result<(), TrustError> {
    let zero = Rational::zero();
    let one = Rational::one();
    let ChainParameters {
        restart,
        decay,
        depth,
        clip_cap,
        quorum,
    } = parameters;
    if restart <= &zero || restart >= &one {
        return Err(invalid(format!("restart {restart} is outside (0, 1)")));
    }
    if decay <= &zero || decay > &one {
        return Err(invalid(format!("decay {decay} is outside (0, 1]")));
    }
    if !(1..=MAX_CHAIN_DEPTH).contains(depth) {
        return Err(invalid(format!(
            "depth {depth} is outside 1..={MAX_CHAIN_DEPTH}"
        )));
    }
    if clip_cap <= &zero || clip_cap > &one {
        return Err(invalid(format!("clip cap {clip_cap} is outside (0, 1]")));
    }
    if *quorum == 0 {
        return Err(invalid("quorum must be at least 1"));
    }
    Ok(())
}

struct MemberIndex<'a, M>(&'a [M]);

impl<M: Ord + fmt::Debug> MemberIndex<'_, M> {
    fn of(&self, member: &M, role: &str) -> Result<usize, TrustError> {
        self.0
            .binary_search(member)
            .map_err(|_| invalid(format!("{role} {member:?} is not a member")))
    }

    fn len(&self) -> usize {
        self.0.len()
    }
}

/// Seeds normalised to exact shares and converted once.
struct SeedPlan<G, S> {
    groups: Vec<G>,
    group_shares: Vec<Rational>,
    /// `ρ·a_u` per member (zero for non-seeds).
    restart: Vec<S>,
    /// Per group, the `(member, ρ·a_k)` of its seeds.
    group_restart: Vec<Vec<(usize, S)>>,
    /// `1 / (ρ·a_g)` per group.
    inverse_restart: Vec<S>,
    is_seed: Vec<bool>,
}

impl<G: Ord + Clone + fmt::Debug, S: Scalar> SeedPlan<G, S> {
    fn new<M: Ord + fmt::Debug>(
        seeds: &[Seed<M, G>],
        index: &MemberIndex<'_, M>,
        parameters: &ChainParameters,
        limits: &ChainLimits,
    ) -> Result<Self, TrustError> {
        if seeds.is_empty() {
            return Err(invalid("at least one seed is required"));
        }
        let mut groups: Vec<G> = seeds.iter().map(|seed| seed.group.clone()).collect();
        groups.sort_unstable();
        groups.dedup();
        within_ceiling("seed groups", limits.max_groups, groups.len())?;
        for seed in seeds {
            if seed.raw_weight.is_zero() || seed.raw_weight.is_negative() {
                return Err(invalid(format!(
                    "seed {:?} has non-positive weight {}",
                    seed.member, seed.raw_weight
                )));
            }
        }
        let total = Rational::checked_sum(seeds.iter().map(|seed| &seed.raw_weight))
            .ok_or_else(|| invalid("seed weights sum past the running-size bound"))?;

        let members = index.len();
        let mut plan = Self {
            group_shares: vec![Rational::zero(); groups.len()],
            restart: vec![S::zero(); members],
            group_restart: vec![Vec::new(); groups.len()],
            inverse_restart: Vec::with_capacity(groups.len()),
            is_seed: vec![false; members],
            groups,
        };
        for seed in seeds {
            let member = index.of(&seed.member, "seed")?;
            if plan.is_seed[member] {
                return Err(invalid(format!("member {:?} is seeded twice", seed.member)));
            }
            plan.is_seed[member] = true;
            let share = seed
                .raw_weight
                .checked_div(&total)
                .ok_or_else(|| invalid("seed weights sum to zero"))?;
            let restart_mass = &parameters.restart * &share;
            if restart_mass > parameters.clip_cap {
                return Err(invalid(format!(
                    "clip cap {} is below seed {:?}'s restart mass {restart_mass}",
                    parameters.clip_cap, seed.member
                )));
            }
            let group = plan
                .groups
                .binary_search(&seed.group)
                .map_err(|_| invalid("seed group missing from its own group list"))?;
            plan.group_shares[group] = &plan.group_shares[group] + &share;
            let mass = S::from_rational(&restart_mass)?;
            plan.restart[member] = mass.clone();
            plan.group_restart[group].push((member, mass));
        }
        for share in &plan.group_shares {
            let inverse = Rational::one()
                .checked_div(&(&parameters.restart * share))
                .ok_or_else(|| invalid("seed group has zero share"))?;
            plan.inverse_restart.push(S::from_rational(&inverse)?);
        }
        Ok(plan)
    }
}

/// `P` in compressed rows, pre-multiplied by `(1−ρ)δ`.
struct Graph<S> {
    row_start: Vec<usize>,
    targets: Vec<usize>,
    transfer: Vec<S>,
    /// `(1−ρ)δ·(1 − Σ_v P_uv)` per member.
    row_loss: Vec<S>,
    restart: Rational,
    decay: Rational,
}

impl<S: Scalar> Graph<S> {
    fn new<M: Ord + fmt::Debug>(
        rows: &[TransitionRow<M, S>],
        index: &MemberIndex<'_, M>,
        parameters: &ChainParameters,
    ) -> Result<Self, TrustError> {
        let members = index.len();
        let mut row_of: Vec<Option<usize>> = vec![None; members];
        for (position, row) in rows.iter().enumerate() {
            let source = index.of(&row.source, "row source")?;
            if row_of[source].replace(position).is_some() {
                return Err(invalid(format!("two rows for source {:?}", row.source)));
            }
        }
        let one_minus_restart = &Rational::one() - &parameters.restart;
        let transfer_factor = S::from_rational(&(&one_minus_restart * &parameters.decay))?;
        let one = S::one();
        let zero = S::zero();

        let mut graph = Self {
            row_start: Vec::with_capacity(members + 1),
            targets: Vec::new(),
            transfer: Vec::new(),
            row_loss: Vec::with_capacity(members),
            restart: parameters.restart.clone(),
            decay: parameters.decay.clone(),
        };
        let mut entries: Vec<(usize, &S)> = Vec::new();
        for (source, position) in row_of.iter().enumerate() {
            graph.row_start.push(graph.targets.len());
            let Some(position) = position else {
                graph.row_loss.push(transfer_factor.clone());
                continue;
            };
            let row = &rows[*position];
            entries.clear();
            for (target, weight) in &row.entries {
                entries.push((index.of(target, "row target")?, weight));
            }
            entries.sort_unstable_by_key(|(target, _)| *target);
            if entries.windows(2).any(|pair| pair[0].0 == pair[1].0) {
                return Err(invalid(format!(
                    "row {:?} names one target twice",
                    row.source
                )));
            }
            let mut sum = S::zero();
            for (target, weight) in &entries {
                if *target == source {
                    return Err(invalid(format!("row {:?} transfers to itself", row.source)));
                }
                if zero.certainly_above(weight) {
                    return Err(invalid(format!(
                        "row {:?} has a negative weight",
                        row.source
                    )));
                }
                sum = sum.add(weight)?;
                if !weight.is_exact_zero() {
                    graph.targets.push(*target);
                    graph.transfer.push(transfer_factor.mul(weight)?);
                }
            }
            if sum.certainly_above(&one) {
                return Err(invalid(format!("row {:?} sums to more than 1", row.source)));
            }
            graph
                .row_loss
                .push(transfer_factor.mul(&one.saturating_sub(&sum))?);
        }
        graph.row_start.push(graph.targets.len());
        Ok(graph)
    }

    /// `y += (1−ρ)δ·Pᵀ·x`, sources in index order, targets ascending within a row.
    fn propagate(&self, x: &[S], y: &mut [S]) -> Result<(), TrustError> {
        for (source, mass) in x.iter().enumerate() {
            if mass.is_exact_zero() {
                continue;
            }
            let range = self.row_start[source]..self.row_start[source + 1];
            for (target, transfer) in self.targets[range.clone()]
                .iter()
                .zip(&self.transfer[range])
            {
                y[*target] = y[*target].add(&transfer.mul(mass)?)?;
            }
        }
        Ok(())
    }
}

struct TotalRun<S> {
    standing: Vec<S>,
    steps: Vec<StepAccount<S>>,
    clip_factors: Vec<Vec<S>>,
}

fn sum<S: Scalar>(values: &[S]) -> Result<S, TrustError> {
    values
        .iter()
        .try_fold(S::zero(), |total, value| total.add(value))
}

fn run_total<G, S: Scalar>(
    graph: &Graph<S>,
    seeds: &SeedPlan<G, S>,
    parameters: &ChainParameters,
) -> Result<TotalRun<S>, TrustError> {
    let one = S::one();
    let cap = S::from_rational(&parameters.clip_cap)?;
    let distance_factor = S::from_rational(
        &(&(&Rational::one() - &graph.restart) * &(&Rational::one() - &graph.decay)),
    )?;
    // x⁰ = clip(ρ·a) = ρ·a: `SeedPlan::new` refused any seed with ρ·a_k > C.
    let mut x = seeds.restart.clone();
    let mut steps = vec![StepAccount {
        mass: sum(&x)?,
        distance_sink: S::zero(),
        row_sink: S::zero(),
        clip_sink: S::zero(),
    }];
    let mut clip_factors = Vec::with_capacity(parameters.depth as usize);
    for _ in 0..parameters.depth {
        let mut y = seeds.restart.clone();
        graph.propagate(&x, &mut y)?;
        let previous_mass = &steps[steps.len() - 1].mass;
        let distance_sink = distance_factor.mul(previous_mass)?;
        let row_sink = graph
            .row_loss
            .iter()
            .zip(&x)
            .try_fold(S::zero(), |total, (loss, mass)| total.add(&loss.mul(mass)?))?;
        let mut clip_sink = S::zero();
        let mut factors = Vec::with_capacity(y.len());
        for value in &mut y {
            // Both arms are enclosures of the same continuous f = min(1, C/y) and x = min(C, y);
            // the test only avoids dividing where no clip can bind.
            if value.certainly_at_most(&cap) {
                factors.push(one.clone());
            } else {
                factors.push(cap.checked_div(value)?.minimum(&one));
                clip_sink = clip_sink.add(&value.saturating_sub(&cap))?;
                *value = value.minimum(&cap);
            }
        }
        x = y;
        steps.push(StepAccount {
            mass: sum(&x)?,
            distance_sink,
            row_sink,
            clip_sink,
        });
        clip_factors.push(factors);
    }
    Ok(TotalRun {
        standing: x,
        steps,
        clip_factors,
    })
}

fn replay_group<S: Scalar>(
    graph: &Graph<S>,
    restart: &[(usize, S)],
    clip_factors: &[Vec<S>],
) -> Result<Vec<S>, TrustError> {
    let members = graph.row_loss.len();
    let mut seeded = vec![S::zero(); members];
    for (member, mass) in restart {
        seeded[*member] = mass.clone();
    }
    let mut x = seeded.clone();
    for factors in clip_factors {
        let mut y = seeded.clone();
        graph.propagate(&x, &mut y)?;
        for (value, factor) in y.iter_mut().zip(factors) {
            if !value.is_exact_zero() {
                *value = factor.mul(value)?;
            }
        }
        x = y;
    }
    Ok(x)
}

fn referee_weights<S: Scalar>(
    anchor_relative: &[Vec<S>],
    is_seed: &[bool],
    quorum: usize,
) -> Result<Vec<S>, TrustError> {
    let one = S::one();
    let mut column = Vec::with_capacity(anchor_relative.len());
    is_seed
        .iter()
        .enumerate()
        .map(|(member, seed)| {
            if *seed {
                return Ok(one.clone());
            }
            column.clear();
            column.extend(anchor_relative.iter().map(|group| group[member].clone()));
            S::nth_largest(&column, quorum)
                .map(|value| value.minimum(&one))
                .ok_or_else(|| invalid("quorum exceeds the number of seed groups"))
        })
        .collect()
}

#[cfg(test)]
mod tests;
