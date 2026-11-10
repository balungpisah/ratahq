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
//!
//! [`PreparedChain`] holds a validated `P` so that many views can run over one graph; each run
//! reads only the rows of members that hold mass. Mass only reaches members within `D` hops of
//! a seed, so a run seeded at one member costs what its `D`-hop neighbourhood costs, not what
//! the graph costs. [`evaluate`] is the same computation with dense, member-indexed output.

use std::{collections::BTreeSet, fmt};

use crate::{error::TrustError, rational::Rational, trust::number::Scalar};

/// Largest admitted depth `D` (§3).
pub const MAX_CHAIN_DEPTH: u32 = 6;

/// A step accumulates densely once its contributions reach `1/DENSE_ACCUMULATION_RATIO` of the
/// member count; below that it sorts them. Both sum the same terms exactly (fixed-point and
/// rational addition are exact), so the choice changes cost, never a value.
const DENSE_ACCUMULATION_RATIO: usize = 8;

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
    /// `h_gu = π^(g)_u · n_g / (ρ·a_g)` as `[group][member]` (spec §5).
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

/// Member-indexed values in ascending member index. A member that is absent holds exactly the
/// vector's default (0 for masses and weights, 1 for clip factors).
pub type SparseVector<S> = Vec<(usize, S)>;

/// Work one run did, for cost accounting: a run reads only rows of members holding mass.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ChainWork {
    /// Rows propagated, summed over steps and group replays.
    pub rows_read: usize,
    /// Row entries propagated, summed over steps and group replays.
    pub edges_read: usize,
}

/// The sparse result of [`PreparedChain::run`]: the quantities of [`ChainOutput`] over member
/// indices `0..PreparedChain::members()`, with absent members at their default.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChainRun<G, S> {
    /// Seed groups in ascending order.
    pub groups: Vec<G>,
    /// Exact group shares `a_g`, summing to 1.
    pub group_shares: Vec<Rational>,
    /// `ρ·a_u` per seed member.
    pub restart: SparseVector<S>,
    /// `π_u`; also the set of members that held mass at any step (support only grows).
    pub standing: SparseVector<S>,
    /// `π^(g)_u` per group.
    pub group_standing: Vec<SparseVector<S>>,
    /// `h_gu = π^(g)_u · n_g / (ρ·a_g)` per group (spec §5).
    pub anchor_relative: Vec<SparseVector<S>>,
    /// Non-zero `g_u`, including 1 for every seed member.
    pub referee_weight: SparseVector<S>,
    /// Steps `0..=D`.
    pub steps: Vec<StepAccount<S>>,
    /// Per step `k = 1..=D` (index `k−1`), the factors of members whose clip may bind; every
    /// absent member has `f = 1`.
    pub clip_factors: Vec<SparseVector<S>>,
    /// `min(q, number of groups)`.
    pub effective_quorum: usize,
    pub work: ChainWork,
}

/// Value of `member` in a sparse vector, if present.
pub fn sparse_get<S>(vector: &SparseVector<S>, member: usize) -> Option<&S> {
    vector
        .binary_search_by_key(&member, |(index, _)| *index)
        .ok()
        .map(|position| &vector[position].1)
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
    within_ceiling("edges", limits.max_edges, edge_count(&input.rows))?;

    let mut members = input.members.clone();
    members.sort_unstable();
    if let Some(pair) = members.windows(2).find(|pair| pair[0] == pair[1]) {
        return Err(invalid(format!("member {:?} is listed twice", pair[0])));
    }
    let index = MemberIndex(&members);
    let plan = SeedPlan::new(
        &input.seeds,
        |member| index.of(member, "seed"),
        parameters,
        limits,
    )?;
    let chain = PreparedChain::build(
        members.len(),
        &input.rows,
        &|member: &M, role: &str| index.of(member, role),
        parameters,
        limits,
    )?;
    let run = chain.run_plan(plan)?;
    Ok(run.into_dense(members))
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

fn edge_count<M, S>(rows: &[TransitionRow<M, S>]) -> usize {
    rows.iter().fold(0_usize, |total, row| {
        total.saturating_add(row.entries.len())
    })
}

pub(crate) fn validate_parameters(parameters: &ChainParameters) -> Result<(), TrustError> {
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
}

/// Seeds normalised to exact shares and converted once.
struct SeedPlan<G, S> {
    groups: Vec<G>,
    group_shares: Vec<Rational>,
    /// `ρ·a_u` per seed member.
    restart: SparseVector<S>,
    /// Per group, `ρ·a_k` of its seeds.
    group_restart: Vec<SparseVector<S>>,
    /// `n_g / (ρ·a_g)` per group: the inverse of the restart mass of the group's mean seed.
    inverse_restart: Vec<S>,
    /// Seed members, ascending.
    seed_members: Vec<usize>,
}

impl<G: Ord + Clone + fmt::Debug, S: Scalar> SeedPlan<G, S> {
    fn new<M: fmt::Debug>(
        seeds: &[Seed<M, G>],
        resolve: impl Fn(&M) -> Result<usize, TrustError>,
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

        let mut plan = Self {
            group_shares: vec![Rational::zero(); groups.len()],
            restart: Vec::with_capacity(seeds.len()),
            group_restart: vec![Vec::new(); groups.len()],
            inverse_restart: Vec::with_capacity(groups.len()),
            seed_members: Vec::with_capacity(seeds.len()),
            groups,
        };
        let mut seeded = BTreeSet::new();
        for seed in seeds {
            let member = resolve(&seed.member)?;
            if !seeded.insert(member) {
                return Err(invalid(format!("member {:?} is seeded twice", seed.member)));
            }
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
            plan.restart.push((member, mass.clone()));
            plan.group_restart[group].push((member, mass));
        }
        plan.restart.sort_unstable_by_key(|(member, _)| *member);
        for group in &mut plan.group_restart {
            group.sort_unstable_by_key(|(member, _)| *member);
        }
        plan.seed_members = seeded.into_iter().collect();
        for (share, seeds_in_group) in plan.group_shares.iter().zip(&plan.group_restart) {
            let seed_count = Rational::from_integer(seeds_in_group.len());
            let inverse = seed_count
                .checked_div(&(&parameters.restart * share))
                .ok_or_else(|| invalid("seed group has zero share"))?;
            plan.inverse_restart.push(S::from_rational(&inverse)?);
        }
        Ok(plan)
    }
}

/// A validated transition matrix `P` over member indices `0..members`, in compressed rows, with
/// the chain parameters it runs under. Build once per graph; run once per view.
#[derive(Clone, Debug)]
pub struct PreparedChain<S> {
    members: usize,
    parameters: ChainParameters,
    limits: ChainLimits,
    row_start: Vec<usize>,
    targets: Vec<usize>,
    /// `P_uv`, non-zero entries only.
    weights: Vec<S>,
    /// `(1−ρ)δ·P_uv`.
    transfer: Vec<S>,
    /// `(1−ρ)δ·(1 − Σ_v P_uv)` per member.
    row_loss: Vec<S>,
}

impl<S: Scalar> PreparedChain<S> {
    /// Validates `rows` over member indices `0..members` with the refusals of [`evaluate`].
    pub fn new(
        members: usize,
        rows: &[TransitionRow<usize, S>],
        parameters: &ChainParameters,
        limits: &ChainLimits,
    ) -> Result<Self, TrustError> {
        validate_parameters(parameters)?;
        within_ceiling("members", limits.max_members, members)?;
        within_ceiling("edges", limits.max_edges, edge_count(rows))?;
        let resolve = |member: &usize, role: &str| {
            if *member < members {
                Ok(*member)
            } else {
                Err(invalid(format!("{role} {member:?} is not a member")))
            }
        };
        Self::build(members, rows, &resolve, parameters, limits)
    }

    fn build<M: fmt::Debug>(
        members: usize,
        rows: &[TransitionRow<M, S>],
        resolve: &impl Fn(&M, &str) -> Result<usize, TrustError>,
        parameters: &ChainParameters,
        limits: &ChainLimits,
    ) -> Result<Self, TrustError> {
        let mut row_of: Vec<Option<usize>> = vec![None; members];
        for (position, row) in rows.iter().enumerate() {
            let source = resolve(&row.source, "row source")?;
            if row_of[source].replace(position).is_some() {
                return Err(invalid(format!("two rows for source {:?}", row.source)));
            }
        }
        let one_minus_restart = &Rational::one() - &parameters.restart;
        let transfer_factor = S::from_rational(&(&one_minus_restart * &parameters.decay))?;
        let one = S::one();
        let zero = S::zero();

        let mut chain = Self {
            members,
            parameters: parameters.clone(),
            limits: *limits,
            row_start: Vec::with_capacity(members + 1),
            targets: Vec::new(),
            weights: Vec::new(),
            transfer: Vec::new(),
            row_loss: Vec::with_capacity(members),
        };
        let mut entries: Vec<(usize, &S)> = Vec::new();
        for (source, position) in row_of.iter().enumerate() {
            chain.row_start.push(chain.targets.len());
            let Some(position) = position else {
                chain.row_loss.push(transfer_factor.clone());
                continue;
            };
            let row = &rows[*position];
            entries.clear();
            for (target, weight) in &row.entries {
                entries.push((resolve(target, "row target")?, weight));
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
                    chain.targets.push(*target);
                    chain.weights.push((*weight).clone());
                    chain.transfer.push(transfer_factor.mul(weight)?);
                }
            }
            if sum.certainly_above(&one) {
                return Err(invalid(format!("row {:?} sums to more than 1", row.source)));
            }
            chain
                .row_loss
                .push(transfer_factor.mul(&one.saturating_sub(&sum))?);
        }
        chain.row_start.push(chain.targets.len());
        Ok(chain)
    }

    pub fn members(&self) -> usize {
        self.members
    }

    pub fn parameters(&self) -> &ChainParameters {
        &self.parameters
    }

    /// Non-zero entries stored, i.e. edges of `P`.
    pub fn edges(&self) -> usize {
        self.targets.len()
    }

    /// `(targets ascending, P_source,target)` of one row; empty for an index out of range.
    pub fn row(&self, source: usize) -> (&[usize], &[S]) {
        let range = self.row_range(source);
        (&self.targets[range.clone()], &self.weights[range])
    }

    /// `(targets ascending, (1−ρ)δ·P_source,target)` of one row.
    pub fn transfer_row(&self, source: usize) -> (&[usize], &[S]) {
        let range = self.row_range(source);
        (&self.targets[range.clone()], &self.transfer[range])
    }

    fn row_range(&self, source: usize) -> std::ops::Range<usize> {
        match (self.row_start.get(source), self.row_start.get(source + 1)) {
            (Some(start), Some(end)) => *start..*end,
            _ => 0..0,
        }
    }

    /// Runs the chain from `seeds` (member indices) with the refusals of [`evaluate`] for seeds.
    pub fn run<G: Ord + Clone + fmt::Debug>(
        &self,
        seeds: &[Seed<usize, G>],
    ) -> Result<ChainRun<G, S>, TrustError> {
        let plan = SeedPlan::new(
            seeds,
            |member| {
                if *member < self.members {
                    Ok(*member)
                } else {
                    Err(invalid(format!("seed {member:?} is not a member")))
                }
            },
            &self.parameters,
            &self.limits,
        )?;
        self.run_plan(plan)
    }

    fn run_plan<G>(&self, plan: SeedPlan<G, S>) -> Result<ChainRun<G, S>, TrustError> {
        let mut work = ChainWork::default();
        let total = self.run_total(&plan.restart, &mut work)?;
        let group_standing = plan
            .group_restart
            .iter()
            .map(|restart| self.replay_group(restart, &total.clip_factors, &mut work))
            .collect::<Result<Vec<_>, _>>()?;
        let anchor_relative = group_standing
            .iter()
            .zip(&plan.inverse_restart)
            .map(|(standing, inverse)| {
                standing
                    .iter()
                    .map(|(member, value)| Ok((*member, value.mul(inverse)?)))
                    .collect::<Result<SparseVector<S>, TrustError>>()
            })
            .collect::<Result<Vec<_>, _>>()?;
        let effective_quorum = self.parameters.quorum.min(plan.groups.len());
        let referee_weight =
            referee_weights(&anchor_relative, &plan.seed_members, effective_quorum)?;
        Ok(ChainRun {
            groups: plan.groups,
            group_shares: plan.group_shares,
            restart: plan.restart,
            standing: total.standing,
            group_standing,
            anchor_relative,
            referee_weight,
            steps: total.steps,
            clip_factors: total.clip_factors,
            effective_quorum,
            work,
        })
    }

    /// `restart + (1−ρ)δ·Pᵀ·x`, reading only the rows of members in `x`.
    fn propagate(
        &self,
        x: &SparseVector<S>,
        restart: &SparseVector<S>,
        work: &mut ChainWork,
    ) -> Result<SparseVector<S>, TrustError> {
        let reach = x.iter().fold(restart.len(), |total, (source, _)| {
            total.saturating_add(self.row_range(*source).len())
        });
        let mut sink = Accumulator::new(self.members, reach);
        for (member, mass) in restart {
            sink.add(*member, mass.clone())?;
        }
        for (source, mass) in x {
            let range = self.row_range(*source);
            work.rows_read += 1;
            work.edges_read += range.len();
            for (target, transfer) in self.targets[range.clone()]
                .iter()
                .zip(&self.transfer[range])
            {
                sink.add(*target, transfer.mul(mass)?)?;
            }
        }
        sink.finish()
    }

    fn run_total(
        &self,
        restart: &SparseVector<S>,
        work: &mut ChainWork,
    ) -> Result<TotalRun<S>, TrustError> {
        let one = S::one();
        let cap = S::from_rational(&self.parameters.clip_cap)?;
        let distance_factor = S::from_rational(
            &(&(&Rational::one() - &self.parameters.restart)
                * &(&Rational::one() - &self.parameters.decay)),
        )?;
        // x⁰ = clip(ρ·a) = ρ·a: `SeedPlan::new` refused any seed with ρ·a_k > C.
        let mut x = restart.clone();
        let mut steps = vec![StepAccount {
            mass: sum(&x)?,
            distance_sink: S::zero(),
            row_sink: S::zero(),
            clip_sink: S::zero(),
        }];
        let mut clip_factors = Vec::with_capacity(self.parameters.depth as usize);
        for _ in 0..self.parameters.depth {
            let mut y = self.propagate(&x, restart, work)?;
            let previous_mass = &steps[steps.len() - 1].mass;
            let distance_sink = distance_factor.mul(previous_mass)?;
            let row_sink = x.iter().try_fold(S::zero(), |total, (member, mass)| {
                total.add(&self.row_loss[*member].mul(mass)?)
            })?;
            let mut clip_sink = S::zero();
            let mut factors = Vec::new();
            for (member, value) in &mut y {
                // Both arms are enclosures of the same continuous f = min(1, C/y) and
                // x = min(C, y); the test only avoids dividing where no clip can bind.
                if value.certainly_at_most(&cap) {
                    continue;
                }
                factors.push((*member, cap.checked_div(value)?.minimum(&one)));
                clip_sink = clip_sink.add(&value.saturating_sub(&cap))?;
                *value = value.minimum(&cap);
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

    fn replay_group(
        &self,
        restart: &SparseVector<S>,
        clip_factors: &[SparseVector<S>],
        work: &mut ChainWork,
    ) -> Result<SparseVector<S>, TrustError> {
        let mut x = restart.clone();
        for factors in clip_factors {
            let mut y = self.propagate(&x, restart, work)?;
            let mut pending = factors.iter().peekable();
            for (member, value) in &mut y {
                while pending.next_if(|(clipped, _)| clipped < member).is_some() {}
                if let Some((_, factor)) = pending.next_if(|(clipped, _)| clipped == member) {
                    *value = factor.mul(value)?;
                }
            }
            x = y;
        }
        Ok(x)
    }
}

/// Sums contributions per member, densely or by sorting (see [`DENSE_ACCUMULATION_RATIO`]).
enum Accumulator<S> {
    Dense(Vec<Option<S>>),
    Sorted(Vec<(usize, S)>),
}

impl<S: Scalar> Accumulator<S> {
    fn new(members: usize, contributions: usize) -> Self {
        if contributions.saturating_mul(DENSE_ACCUMULATION_RATIO) >= members {
            Self::Dense(vec![None; members])
        } else {
            Self::Sorted(Vec::with_capacity(contributions))
        }
    }

    fn add(&mut self, member: usize, value: S) -> Result<(), TrustError> {
        match self {
            Self::Dense(slots) => {
                let slot = &mut slots[member];
                *slot = Some(match slot.take() {
                    Some(total) => total.add(&value)?,
                    None => value,
                });
            }
            Self::Sorted(contributions) => contributions.push((member, value)),
        }
        Ok(())
    }

    fn finish(self) -> Result<SparseVector<S>, TrustError> {
        let summed: SparseVector<S> = match self {
            Self::Dense(slots) => slots
                .into_iter()
                .enumerate()
                .filter_map(|(member, value)| value.map(|value| (member, value)))
                .collect(),
            Self::Sorted(mut contributions) => {
                contributions.sort_by_key(|(member, _)| *member);
                let mut summed: SparseVector<S> = Vec::with_capacity(contributions.len());
                for (member, value) in contributions {
                    match summed.last_mut() {
                        Some((last, total)) if *last == member => *total = total.add(&value)?,
                        _ => summed.push((member, value)),
                    }
                }
                summed
            }
        };
        Ok(summed
            .into_iter()
            .filter(|(_, value)| !value.is_exact_zero())
            .collect())
    }
}

struct TotalRun<S> {
    standing: SparseVector<S>,
    steps: Vec<StepAccount<S>>,
    clip_factors: Vec<SparseVector<S>>,
}

fn sum<S: Scalar>(values: &SparseVector<S>) -> Result<S, TrustError> {
    values
        .iter()
        .try_fold(S::zero(), |total, (_, value)| total.add(value))
}

fn referee_weights<S: Scalar>(
    anchor_relative: &[SparseVector<S>],
    seed_members: &[usize],
    quorum: usize,
) -> Result<SparseVector<S>, TrustError> {
    let one = S::one();
    let mut members: Vec<usize> = anchor_relative
        .iter()
        .flat_map(|group| group.iter().map(|(member, _)| *member))
        .chain(seed_members.iter().copied())
        .collect();
    members.sort_unstable();
    members.dedup();
    let mut cursors = vec![0_usize; anchor_relative.len()];
    let mut column = Vec::with_capacity(anchor_relative.len());
    let mut weights = Vec::with_capacity(members.len());
    for member in members {
        column.clear();
        for (group, cursor) in anchor_relative.iter().zip(&mut cursors) {
            match group.get(*cursor) {
                Some((holder, value)) if *holder == member => {
                    column.push(value.clone());
                    *cursor += 1;
                }
                _ => column.push(S::zero()),
            }
        }
        let weight = if seed_members.binary_search(&member).is_ok() {
            one.clone()
        } else {
            S::nth_largest(&column, quorum)
                .map(|value| value.minimum(&one))
                .ok_or_else(|| invalid("quorum exceeds the number of seed groups"))?
        };
        if !weight.is_exact_zero() {
            weights.push((member, weight));
        }
    }
    Ok(weights)
}

fn densify<S: Clone>(members: usize, sparse: &SparseVector<S>, default: &S) -> Vec<S> {
    let mut dense = vec![default.clone(); members];
    for (member, value) in sparse {
        dense[*member] = value.clone();
    }
    dense
}

impl<G, S: Scalar> ChainRun<G, S> {
    fn into_dense<M>(self, members: Vec<M>) -> ChainOutput<M, G, S> {
        let count = members.len();
        let (zero, one) = (S::zero(), S::one());
        let dense = |vector: &SparseVector<S>| densify(count, vector, &zero);
        ChainOutput {
            groups: self.groups,
            group_shares: self.group_shares,
            standing: dense(&self.standing),
            group_standing: self.group_standing.iter().map(dense).collect(),
            anchor_relative: self.anchor_relative.iter().map(dense).collect(),
            referee_weight: dense(&self.referee_weight),
            steps: self.steps,
            clip_factors: self
                .clip_factors
                .iter()
                .map(|factors| densify(count, factors, &one))
                .collect(),
            effective_quorum: self.effective_quorum,
            members,
        }
    }

    /// Members that held mass at any step.
    pub fn members_reached(&self) -> usize {
        self.standing.len()
    }
}

#[cfg(test)]
mod sparse_tests;
#[cfg(test)]
mod tests;
