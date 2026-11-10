//! Why one target's opinion is what it is (`docs/plans/2026-11-10-trust-math-v2.md` §6,
//! "Explanation for one target").
//!
//! Each fact `(dependency, polarity)` about the target is credited to the one reporter that
//! attains `max_j g_j·ŵ_jd`; ties go to the canonical member id. For an enclosure the reporter
//! with the largest lower endpoint is credited, ties again by canonical id, so the choice is
//! deterministic in both number systems (and exact for [`crate::rational::Rational`]). A
//! referee's `r_ut`, `n_ut` are the capped weights of the facts credited to it; a referee
//! credited with no fact contributes nothing and is not listed.
//!
//! The referees are ordered by `g_u·(r_ut + n_ut)` (published, rounded down) and then by
//! canonical member id, and cut at a caller-given count. Each carries `g_u`, its credited
//! evidence about the target by class and polarity, and its strongest path from a seed.
//!
//! When an abstention withholds the opinion's values, the explanation carries those abstentions
//! and no number at all, so the withheld values cannot be reconstructed from it.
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
    rational::Rational,
    trust::{
        chain::sparse_get,
        graph::EvidenceItem,
        number::{Rounding, Scalar},
        opinion::{Abstention, Decimal, facts},
        signal::{EvidenceClass, Polarity},
        view::TrustView,
    },
};

/// The credited evidence of one class and polarity from one referee about the target: the sum
/// of its capped weights `ŵ` (§4.3).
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
    /// The abstentions that withhold the opinion's values. When any applies, `referees` is
    /// empty and `omitted` is 0: the explanation then carries no number.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub withheld_because: Vec<Abstention>,
    pub referees: Vec<RefereeExplanation>,
    /// Credited referees beyond the requested count.
    pub omitted: usize,
}

/// Best continuation from a member at one layer: its value and the next member on the walk.
type Layer<S> = BTreeMap<usize, (S, Option<usize>)>;

/// One fact credited to its most trusted reporter: the report and `g_j·ŵ_jd`.
struct Credit<'a, S> {
    report: &'a EvidenceItem<S>,
    value: S,
}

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
        let set = graph.parameters().set();
        let withheld_because = self.opinion_values(index)?.withholding_abstentions(set);
        if !withheld_because.is_empty() {
            return Ok(Some(Explanation {
                target: target.clone(),
                withheld_because,
                referees: Vec::new(),
                omitted: 0,
            }));
        }
        let places = set.decimal_places;
        let mut credits: Vec<Credit<'_, S>> = Vec::new();
        for fact in facts(graph.evidence_about(index)) {
            if let Some(credit) = self.most_trusted_reporter(fact)? {
                credits.push(credit);
            }
        }
        credits.sort_by_key(|credit| {
            let report = credit.report;
            (
                report.source,
                report.polarity,
                report.class,
                report.dependency,
            )
        });

        let mut ranked = Vec::new();
        for referee in credits.chunk_by(|left, right| left.report.source == right.report.source) {
            let source = referee[0].report.source;
            let Some(weight) = self.referee_weight(source) else {
                continue;
            };
            let contribution = referee
                .iter()
                .try_fold(S::zero(), |total, credit| total.add(&credit.value))?;
            ranked.push((
                Decimal::of(&contribution, places, Rounding::Down),
                source,
                weight,
                referee,
            ));
        }
        ranked.sort_by(|left, right| {
            (Reverse(left.0.value()), left.1).cmp(&(Reverse(right.0.value()), right.1))
        });
        let omitted = ranked.len().saturating_sub(max_referees);
        let mut referees = Vec::with_capacity(ranked.len().min(max_referees));
        for (contribution, source, weight, credited) in ranked.into_iter().take(max_referees) {
            let mut evidence = Vec::new();
            for group in credited.chunk_by(|left, right| {
                (left.report.polarity, left.report.class)
                    == (right.report.polarity, right.report.class)
            }) {
                let amount = group
                    .iter()
                    .try_fold(S::zero(), |total, credit| total.add(&credit.report.amount))?;
                let polarity = group[0].report.polarity;
                let rounding = match polarity {
                    Polarity::Favourable => Rounding::Down,
                    Polarity::Unfavourable => Rounding::Up,
                };
                evidence.push(ClassEvidence {
                    class: group[0].report.class,
                    polarity,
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
            withheld_because,
            referees,
            omitted,
        }))
    }

    /// The reporter of `fact` credited with it (module docs): the largest lower endpoint of
    /// `g_j·ŵ_jd`, ties to the smallest member index. Reports are in member order, so a later
    /// report replaces the kept one only when strictly larger.
    fn most_trusted_reporter<'a>(
        &self,
        fact: &'a [EvidenceItem<S>],
    ) -> Result<Option<Credit<'a, S>>, TrustError> {
        let mut best: Option<(Rational, Credit<'a, S>)> = None;
        for report in fact {
            let Some(weight) = self.referee_weight(report.source) else {
                continue;
            };
            let value = weight.mul(&report.amount)?;
            let lower = value.lower_bound();
            if best.as_ref().is_none_or(|(kept, _)| &lower > kept) {
                best = Some((lower, Credit { report, value }));
            }
        }
        Ok(best.map(|(_, credit)| credit))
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
