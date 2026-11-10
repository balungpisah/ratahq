//! The last step: one target's evidence under one view (`docs/plans/2026-11-10-trust-math-v2.md`
//! §6, §7).
//!
//! Each `(dependency, polarity)` about `t` is one fact and counts once, at its most trusted
//! reporter: `R_t = Σ_{d favourable} max_j g_j·ŵ_jd`, `N_t = Σ_{d unfavourable} max_j g_j·ŵ_jd`,
//! so copies by members of less weight, including any number with weight zero, change nothing.
//! Posterior Beta(α, β) with `α = W·β0 + R_t`, `β = W·(1−β0) + N_t`; `E = α/(α+β)`,
//! `M = R_t + N_t`, `U = W/(W+M)` and `L` the `τ`-quantile of the posterior, certified by
//! [`crate::beta`]. The cost is one referee-weight lookup and one product per report about `t`.
//!
//! Published decimals use the grid `10^-d` and round in the direction that claims less trust:
//! `R`, `M`, `E`, `L` down; `N`, `U` up. Bands and abstentions are decided from the published
//! decimals, so both number systems decide them the same way except within one grid step.
//! An abstention never prints a value: only `arithmetic-unavailable` keeps the other values
//! and withholds `L` alone.

use std::fmt;

use num_bigint::BigInt;
use num_traits::Signed;
use serde::{Serialize, Serializer};

use crate::{
    beta::{BetaLimits, beta_quantile_bounds},
    domain::SubjectId,
    error::TrustError,
    rational::Rational,
    trust::{
        graph::EvidenceItem,
        number::{Rounding, Scalar},
        parameters::{BandThresholds, TrustParameterSet, TrustParameters},
        signal::Polarity,
        view::TrustView,
    },
};

/// A value on the grid `10^-places`, written with exactly `places` fractional digits.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Decimal {
    value: Rational,
    places: u8,
}

impl Decimal {
    /// `value` rounded onto the grid in `rounding`'s direction.
    pub fn of<S: Scalar>(value: &S, places: u8, rounding: Rounding) -> Self {
        Self {
            value: value.to_decimal(places, rounding),
            places,
        }
    }

    pub fn value(&self) -> &Rational {
        &self.value
    }

    pub fn places(&self) -> u8 {
        self.places
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let big = self.value.as_big_rational();
        let scale = BigInt::from(10_u8).pow(u32::from(self.places));
        // On the grid, so the scaled value is an integer.
        let scaled = big.numer() * &scale / big.denom();
        let sign = if scaled.is_negative() { "-" } else { "" };
        let magnitude = scaled.abs();
        let integer = &magnitude / &scale;
        let fraction = &magnitude % &scale;
        if self.places == 0 {
            return write!(formatter, "{sign}{integer}");
        }
        write!(
            formatter,
            "{sign}{integer}.{fraction:0>width$}",
            fraction = fraction.to_string(),
            width = usize::from(self.places)
        )
    }
}

impl Serialize for Decimal {
    fn serialize<Z: Serializer>(&self, serializer: Z) -> Result<Z::Ok, Z::Error> {
        serializer.collect_str(self)
    }
}

/// Strength band of the published evidence mass `M` (§6).
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Band {
    None,
    Weak,
    Moderate,
    Strong,
}

impl Band {
    /// none `< M_weak ≤` weak `< M_moderate ≤` moderate `< M_strong ≤` strong.
    pub fn of(evidence: &Rational, thresholds: &BandThresholds) -> Self {
        if evidence >= &thresholds.strong {
            Self::Strong
        } else if evidence >= &thresholds.moderate {
            Self::Moderate
        } else if evidence >= &thresholds.weak {
            Self::Weak
        } else {
            Self::None
        }
    }
}

/// Why an opinion is not (fully) given (§6). Reported in this order.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Abstention {
    /// No member reported anything about the target in this area (after §4.1 exclusions).
    NoEvidence,
    /// Published `M < M_min`.
    InsufficientEvidence,
    /// Evidence about the target exists, but every reporter has `g = 0`.
    NoReachableReferee,
    /// The target is not a member of the area.
    TargetUnknown,
    /// The area's input exceeds a resource ceiling, so nothing was computed.
    ResourceBudgetExceeded,
    /// The certified quantile bracket is wider than one grid step: `L` is withheld.
    ArithmeticUnavailable,
}

/// The last step's quantities in the view's number system, before publication.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpinionValues<S> {
    /// `R_t`.
    pub favourable: S,
    /// `N_t`.
    pub unfavourable: S,
    /// `M = R_t + N_t`.
    pub evidence: S,
    /// `α = W·β0 + R_t`.
    pub alpha: S,
    /// `β = W·(1−β0) + N_t`.
    pub beta: S,
    /// `E = α/(α+β)`.
    pub expected: S,
    /// `U = W/(W+M)`.
    pub uncertainty: S,
    /// Sources with evidence about the target, of any weight.
    pub reporters: usize,
    /// Sources with evidence about the target and `g > 0`.
    pub contributing_referees: usize,
    /// Distinct dependencies across the contributing referees' evidence.
    pub distinct_dependencies: usize,
}

impl<S: Scalar> OpinionValues<S> {
    /// The abstentions that withhold every value (§6), in report order. `arithmetic-unavailable`
    /// is not among them: it is decided later and withholds `L` alone.
    pub fn withholding_abstentions(&self, set: &TrustParameterSet) -> Vec<Abstention> {
        let mut abstentions = Vec::new();
        if self.reporters == 0 {
            abstentions.push(Abstention::NoEvidence);
        }
        let evidence = Decimal::of(&self.evidence, set.decimal_places, Rounding::Down);
        if evidence.value() < &set.publication_floor {
            abstentions.push(Abstention::InsufficientEvidence);
        }
        if self.reporters > 0 && self.contributing_referees == 0 {
            abstentions.push(Abstention::NoReachableReferee);
        }
        abstentions
    }
}

/// `max_j g_j·ŵ_jd` over the reporters of one fact with `g > 0`, `None` when none has weight.
pub(crate) fn strongest_report<S: Scalar>(
    view: &TrustView<'_, S>,
    fact: &[EvidenceItem<S>],
) -> Result<Option<S>, TrustError> {
    let mut strongest: Option<S> = None;
    for report in fact {
        let Some(weight) = view.referee_weight(report.source) else {
            continue;
        };
        let value = weight.mul(&report.amount)?;
        strongest = Some(match strongest {
            Some(kept) => kept.maximum(&value),
            None => value,
        });
    }
    Ok(strongest)
}

/// The reports about one target grouped into facts `(dependency, polarity)`.
pub(crate) fn facts<S>(reports: &[EvidenceItem<S>]) -> impl Iterator<Item = &[EvidenceItem<S>]> {
    reports.chunk_by(|left, right| {
        (left.dependency, left.polarity) == (right.dependency, right.polarity)
    })
}

/// The published values of an opinion that does not abstain.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PublishedValues {
    pub favourable: Decimal,
    pub unfavourable: Decimal,
    pub evidence: Decimal,
    pub expected: Decimal,
    /// Withheld under `arithmetic-unavailable`.
    pub lower_bound: Option<Decimal>,
    pub uncertainty: Decimal,
    pub band: Band,
}

/// What the evidence says about one target, from one view, in one area (§1, §6).
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TrustOpinion {
    pub target: SubjectId,
    pub abstentions: Vec<Abstention>,
    pub contributing_referees: usize,
    pub distinct_dependencies: usize,
    /// `None` whenever an abstention other than `arithmetic-unavailable` applies.
    pub values: Option<PublishedValues>,
}

impl TrustOpinion {
    /// An opinion that only abstains, for `reason`, with no values.
    pub fn abstaining(target: SubjectId, reason: Abstention) -> Self {
        Self {
            target,
            abstentions: vec![reason],
            contributing_referees: 0,
            distinct_dependencies: 0,
            values: None,
        }
    }
}

/// A bracket containing the `τ`-quantile of Beta(α, β) for every (α, β) the enclosures may
/// stand for, from [`crate::beta::beta_quantile_bounds`] with `ceil(d·log₂10) + 4` bisection
/// steps and the parameter set's series-term ceiling. `None` when α's lower end is 0.
///
/// The quantile rises with α and falls with β, so for an enclosure (spec §7) the smallest
/// quantile is at (smallest α, largest β): the bracket is computed there, and its lower end is
/// a lower bound of the true `L`. For [`Rational`] both ends are the exact shapes.
pub fn lower_bound_bracket<S: Scalar>(
    values: &OpinionValues<S>,
    parameters: &TrustParameters,
) -> Result<Option<(Rational, Rational)>, TrustError> {
    let alpha = values.alpha.lower_bound();
    let beta = values.beta.upper_bound();
    if alpha.is_zero() {
        return Ok(None);
    }
    let limits = BetaLimits {
        max_bisection_steps: parameters.quantile_bisection_steps(),
        max_series_terms: parameters.set().quantile_series_terms,
    };
    beta_quantile_bounds(&alpha, &beta, &parameters.set().lower_tail, &limits).map(Some)
}

impl<S: Scalar> TrustView<'_, S> {
    /// The last step for the member at index `target` (§6): one referee-weight lookup and one
    /// product per report about the target, linear in the evidence about it.
    pub fn opinion_values(&self, target: usize) -> Result<OpinionValues<S>, TrustError> {
        let graph = self.graph();
        let set = graph.parameters().set();
        let mut favourable = S::zero();
        let mut unfavourable = S::zero();
        let mut distinct_dependencies = 0;
        let mut last_dependency = None;
        for fact in facts(graph.evidence_about(target)) {
            let Some(strongest) = strongest_report(self, fact)? else {
                continue;
            };
            match fact[0].polarity {
                Polarity::Favourable => favourable = favourable.add(&strongest)?,
                Polarity::Unfavourable => unfavourable = unfavourable.add(&strongest)?,
            }
            // Facts are sorted by dependency, so its two polarities are adjacent.
            if last_dependency != Some(fact[0].dependency) {
                distinct_dependencies += 1;
                last_dependency = Some(fact[0].dependency);
            }
        }
        let reporters = graph.reporters_about(target);
        let contributing_referees = reporters
            .iter()
            .filter(|source| self.referee_weight(**source).is_some())
            .count();

        let prior_weight = S::from_rational(&set.prior_weight)?;
        let prior_favourable = S::from_rational(&(&set.prior_weight * &set.base_rate))?;
        let prior_unfavourable =
            S::from_rational(&(&set.prior_weight * &(&Rational::one() - &set.base_rate)))?;
        let alpha = prior_favourable.add(&favourable)?;
        let beta = prior_unfavourable.add(&unfavourable)?;
        let evidence = favourable.add(&unfavourable)?;
        Ok(OpinionValues {
            expected: alpha.checked_div(&alpha.add(&beta)?)?,
            uncertainty: prior_weight.checked_div(&prior_weight.add(&evidence)?)?,
            favourable,
            unfavourable,
            evidence,
            alpha,
            beta,
            reporters: reporters.len(),
            contributing_referees,
            distinct_dependencies,
        })
    }

    /// The published opinion about `target` (§6, §7).
    pub fn opinion(&self, target: &SubjectId) -> Result<TrustOpinion, TrustError> {
        let graph = self.graph();
        let Some(index) = graph.member_index(target) else {
            return Ok(TrustOpinion::abstaining(
                target.clone(),
                Abstention::TargetUnknown,
            ));
        };
        let parameters = graph.parameters();
        let set = parameters.set();
        let places = set.decimal_places;
        let values = self.opinion_values(index)?;
        let evidence = Decimal::of(&values.evidence, places, Rounding::Down);
        let mut opinion = TrustOpinion {
            target: target.clone(),
            abstentions: values.withholding_abstentions(set),
            contributing_referees: values.contributing_referees,
            distinct_dependencies: values.distinct_dependencies,
            values: None,
        };
        if !opinion.abstentions.is_empty() {
            return Ok(opinion);
        }
        let grid = Rational::from_big_ratio(
            BigInt::from(1_u8),
            BigInt::from(10_u8).pow(u32::from(places)),
        );
        let lower_bound = match lower_bound_bracket(&values, parameters)? {
            Some((lower, upper)) if &upper - &lower <= grid => {
                Some(Decimal::of(&lower, places, Rounding::Down))
            }
            _ => {
                opinion.abstentions.push(Abstention::ArithmeticUnavailable);
                None
            }
        };
        opinion.values = Some(PublishedValues {
            favourable: Decimal::of(&values.favourable, places, Rounding::Down),
            unfavourable: Decimal::of(&values.unfavourable, places, Rounding::Up),
            band: Band::of(evidence.value(), &set.bands),
            evidence,
            expected: Decimal::of(&values.expected, places, Rounding::Down),
            lower_bound,
            uncertainty: Decimal::of(&values.uncertainty, places, Rounding::Up),
        });
        Ok(opinion)
    }
}
