//! Why one target's opinion is what it is (`docs/plans/2026-11-10-trust-math-v2.md` §6,
//! "Explanation for one target").
//!
//! The contributing referees are ordered by `g_u·(r_ut + n_ut)` (published, rounded down) and
//! then by canonical member id, and cut at a caller-given count. Each carries `g_u`, its
//! evidence about the target by class and polarity, and its strongest path from a seed.
//!
//! The strongest path is the walk whose contribution to `π_u` is largest. A walk
//! `s = v_j → … → v_D = u` that leaves seed `s` at step `j` contributes
//! `ρ·a_s · f^j_s · Π_{i>j} T_{v_{i−1} v_i} · f^i_{v_i}` with `T = (1−ρ)δ·P` and the view's clip
//! factors `f` (`f^0 = 1`). A backward dynamic programme over the `D` layers keeps, per layer and
//! member, the best continuation to `u`: cost `O(D · in-edges within D hops of u)`, never a path
//! enumeration. A candidate replaces the kept one only when it is certainly larger, so ties
//! (and, for enclosures, overlaps) keep the earlier one: fewer hops first, then lower member
//! index, which is canonical id order.

use std::{cmp::Reverse, collections::BTreeMap};

use serde::Serialize;

use crate::{
    domain::SubjectId,
    error::TrustError,
    trust::{
        chain::sparse_get,
        graph::sum_by_polarity,
        number::{Rounding, Scalar},
        opinion::Decimal,
        signal::{EvidenceClass, Polarity},
        view::TrustView,
    },
};

/// Evidence of one class and polarity from one referee about the target, after §4.4.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ClassEvidence {
    pub class: EvidenceClass,
    pub polarity: Polarity,
    /// Favourable rounded down, unfavourable rounded up.
    pub amount: Decimal,
}

/// The walk that carries the most of a referee's standing from a seed.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct StrongestPath {
    /// From the seed to the referee; one member when the referee is a seed.
    pub members: Vec<SubjectId>,
    /// The walk's contribution to `π`, rounded down.
    pub mass: Decimal,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct RefereeExplanation {
    pub member: SubjectId,
    /// `g_u`, rounded down.
    pub referee_weight: Decimal,
    /// `g_u·(r_ut + n_ut)`, rounded down.
    pub weight: Decimal,
    pub evidence: Vec<ClassEvidence>,
    pub path: Option<StrongestPath>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Explanation {
    pub target: SubjectId,
    pub referees: Vec<RefereeExplanation>,
    /// Contributing referees beyond the requested count.
    pub omitted: usize,
}

/// Best continuation from a member at one layer: its value and the next member on the walk.
type Layer<S> = BTreeMap<usize, (S, Option<usize>)>;

impl<S: Scalar> TrustView<'_, S> {
    /// Explains the opinion about `target`, listing at most `max_referees` referees; `None`
    /// when the target is not a member.
    pub fn explain(
        &self,
        target: &SubjectId,
        max_referees: usize,
    ) -> Result<Option<Explanation>, TrustError> {
        let graph = self.graph();
        let Some(index) = graph.member_index(target) else {
            return Ok(None);
        };
        let places = graph.parameters().set().decimal_places;
        let mut ranked = Vec::new();
        for pair in graph
            .evidence_about(index)
            .chunk_by(|left, right| left.source == right.source)
        {
            let source = pair[0].source;
            let Some(weight) = self.referee_weight(source) else {
                continue;
            };
            let (r, n) = sum_by_polarity(pair)?;
            let contribution = weight.mul(&r.add(&n)?)?;
            ranked.push((
                Decimal::of(&contribution, places, Rounding::Down),
                source,
                weight,
                pair,
            ));
        }
        ranked.sort_by(|left, right| {
            (Reverse(left.0.value()), left.1).cmp(&(Reverse(right.0.value()), right.1))
        });
        let omitted = ranked.len().saturating_sub(max_referees);
        let mut referees = Vec::with_capacity(ranked.len().min(max_referees));
        for (contribution, source, weight, pair) in ranked.into_iter().take(max_referees) {
            let mut evidence = Vec::new();
            for group in pair.chunk_by(|left, right| {
                (left.polarity, left.class) == (right.polarity, right.class)
            }) {
                let (r, n) = sum_by_polarity(group)?;
                let (amount, rounding) = match group[0].polarity {
                    Polarity::Favourable => (r, Rounding::Down),
                    Polarity::Unfavourable => (n, Rounding::Up),
                };
                evidence.push(ClassEvidence {
                    class: group[0].class,
                    polarity: group[0].polarity,
                    amount: Decimal::of(&amount, places, rounding),
                });
            }
            referees.push(RefereeExplanation {
                member: graph.members()[source].id.clone(),
                referee_weight: Decimal::of(weight, places, Rounding::Down),
                weight: contribution,
                evidence,
                path: self.strongest_path(source)?,
            });
        }
        Ok(Some(Explanation {
            target: target.clone(),
            referees,
            omitted,
        }))
    }

    /// The backward dynamic programme of the module docs, ending at `referee`.
    pub fn strongest_path(&self, referee: usize) -> Result<Option<StrongestPath>, TrustError> {
        let graph = self.graph();
        let chain = graph.chain();
        let run = self.chain();
        let depth = chain.parameters().depth as usize;
        let incoming = graph.incoming();
        let one = S::one();
        let factor = |step: usize, member: usize| -> &S {
            match step
                .checked_sub(1)
                .and_then(|layer| run.clip_factors.get(layer))
            {
                Some(factors) => sparse_get(factors, member).unwrap_or(&one),
                None => &one,
            }
        };

        let mut layers: Vec<Layer<S>> = vec![Layer::new(); depth + 1];
        layers[depth].insert(referee, (S::one(), None));
        for step in (1..=depth).rev() {
            let mut previous: Layer<S> = Layer::new();
            for (member, (value, _)) in &layers[step] {
                let arriving = value.mul(factor(step, *member))?;
                for (source, position) in incoming.of(*member) {
                    let transfer = &chain.transfer_row(*source).1[*position];
                    let candidate = transfer.mul(&arriving)?;
                    match previous.get(source) {
                        Some((kept, _)) if !candidate.certainly_above(kept) => {}
                        _ => {
                            previous.insert(*source, (candidate, Some(*member)));
                        }
                    }
                }
            }
            layers[step - 1] = previous;
        }

        let mut best: Option<(S, usize, usize)> = None;
        for step in (0..=depth).rev() {
            for (seed, restart) in &run.restart {
                let Some((value, _)) = layers[step].get(seed) else {
                    continue;
                };
                let mass = restart.mul(factor(step, *seed))?.mul(value)?;
                if best
                    .as_ref()
                    .is_none_or(|(kept, _, _)| mass.certainly_above(kept))
                {
                    best = Some((mass, step, *seed));
                }
            }
        }
        let Some((mass, step, seed)) = best else {
            return Ok(None);
        };
        let mut members = vec![graph.members()[seed].id.clone()];
        let mut current = seed;
        for layer in &layers[step..depth] {
            let Some((_, Some(next))) = layer.get(&current) else {
                break;
            };
            members.push(graph.members()[*next].id.clone());
            current = *next;
        }
        Ok(Some(StrongestPath {
            members,
            mass: Decimal::of(
                &mass,
                graph.parameters().set().decimal_places,
                Rounding::Down,
            ),
        }))
    }
}
