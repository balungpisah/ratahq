//! Certified regularized incomplete Beta function and Beta quantile.
//!
//! Specification: `docs/plans/2026-11-10-trust-math-v2.md` §8. Every bracket returned here is a
//! pair of exact dyadic rationals that provably contains the true value; nothing is estimated.
//!
//! For `a, b > 0` and `0 < x < 1`, DLMF 8.17.8 and 8.17.4 give `I_x(a,b) = A / (A + C)` with
//! `A = F(a+b,1;a+1;x)/a` and `C = F(a+b,1;b+1;1−x)/b`, i.e. `I = b·F₁ / (b·F₁ + a·F₂)`; the
//! irrational factor `x^a (1−x)^b` cancels. Each series `F(s+o,1;s+1;z) = Σ t_n` has `t_0 = 1`
//! and `t_{n+1} = t_n · r_n` with `r_n = (s+o+n)·z/(s+1+n)`, so every term is a positive rational.
//!
//! Tail bound. `r_n = z·(1 + (o−1)/(s+1+n))`: for `o ≤ 1` the bracket is at most 1, so `r_m ≤ z`
//! for every `m`; for `o > 1` it decreases in `n`, so `r_m ≤ r_{N+1}` for `m ≥ N+1`. Either way
//! `r_m ≤ ρ* = max(z, r_{N+1})` for `m ≥ N+1`, hence `t_{N+1+j} ≤ t_{N+1}·ρ*^j` and
//! `Σ_{m>N} t_m ≤ t_{N+1} / (1 − ρ*)` whenever `ρ* < 1` (no bound is claimed before that). This is
//! §8's case split (`o` is `b` for the first series and `a` for the second).
//!
//! Arithmetic is binary fixed point with [`FRACTION_BITS`] fractional bits on big unsigned
//! integers. Lower values round down and upper values round up in every operation; the partial
//! sum is the lower bound and partial sum plus tail bound is the upper bound.

use num_bigint::BigUint;
use num_traits::{One, Zero};

use crate::{error::TrustError, rational::Rational};

/// Fractional bits of the fixed-point enclosure arithmetic.
pub const FRACTION_BITS: u64 = 256;
/// Default ceiling on the terms of each series per evaluation point. At a point `ε` from 0 or 1
/// one series converges roughly like `(1−ε)^n`: within this ceiling its relative error reaches
/// about `10^-57` at `ε = 10^-3` but only about `10^-6` at `ε = 10^-4`, so this ceiling, not the
/// fixed-point precision, limits how narrowly a quantile that close to an end can be bracketed.
pub const DEFAULT_MAX_SERIES_TERMS: u32 = 131_072;
/// Default ceiling on quantile bisection evaluations: a `2^-64` bracket when every point
/// decides, far below the finest published grid (`10^-9`). Late steps need proportionally more
/// series terms, so the cost grows with the square of this ceiling.
pub const DEFAULT_MAX_BISECTION_STEPS: u32 = 64;
/// A series counts as saturated once its enclosure is relatively narrower than `2^-224`: further
/// terms would only trade truncation for accumulated rounding.
const SATURATION_SHIFT: u64 = 224;
/// First checkpoint of the doubling term schedule.
const FIRST_CHECKPOINT_TERMS: u32 = 32;

/// Work ceilings for [`regularized_incomplete_beta_bounds`] and [`beta_quantile_bounds`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BetaLimits {
    /// Evaluation points the quantile search may test (each one is one step).
    pub max_bisection_steps: u32,
    /// Terms of each hypergeometric series per evaluation point.
    pub max_series_terms: u32,
}

impl BetaLimits {
    /// `max_bisection_steps` with [`DEFAULT_MAX_SERIES_TERMS`].
    pub const fn with_bisection_steps(max_bisection_steps: u32) -> Self {
        Self {
            max_bisection_steps,
            max_series_terms: DEFAULT_MAX_SERIES_TERMS,
        }
    }
}

impl Default for BetaLimits {
    fn default() -> Self {
        Self::with_bisection_steps(DEFAULT_MAX_BISECTION_STEPS)
    }
}

/// An enclosure `[lower, upper]` of `I_x(a,b)` for `a, b > 0` and `0 < x < 1`, as dyadic
/// rationals with denominator dividing `2^FRACTION_BITS`. Both series are extended until each
/// is saturated or has `limits.max_series_terms` terms; a ceiling reached early only widens
/// the enclosure (down to `[0, 1]` while a series has no tail bound yet).
pub fn regularized_incomplete_beta_bounds(
    a: &Rational,
    b: &Rational,
    x: &Rational,
    limits: &BetaLimits,
) -> Result<(Rational, Rational), TrustError> {
    let shapes = Shapes::new(a, b)?;
    let point = open_unit_point(x)?;
    let mut evaluation = Evaluation::new(&shapes, &point);
    evaluation.refine(limits.max_series_terms, |_| false);
    let enclosure = evaluation.enclosure();
    Ok((enclosure.lower.dyadic_down(), enclosure.upper.dyadic_up()))
}

/// A bracket `[lower, upper]` that contains the `p`-quantile of Beta(a, b), for `a, b > 0` and
/// `0 ≤ p ≤ 1` (`p = 0` gives `[0, 0]`, `p = 1` gives `[1, 1]`).
///
/// Bisection on dyadic points of `[0, 1]`: a point `m` is decided when the enclosure of `I_m`
/// excludes `p`. If the midpoint is undecided (the series hit the term ceiling or saturated with
/// `p` inside the enclosure, e.g. `I_m = p` exactly), the two quarter points of the current
/// bracket are tested instead; when neither decides, the search stops. The bracket is valid
/// after every step, and at most `limits.max_bisection_steps` points are evaluated.
pub fn beta_quantile_bounds(
    a: &Rational,
    b: &Rational,
    p: &Rational,
    limits: &BetaLimits,
) -> Result<(Rational, Rational), TrustError> {
    let _ = Shapes::new(a, b)?;
    if !p.checked_unit_interval() {
        return Err(TrustError::BetaArgument {
            reason: format!("probability {p} is outside [0, 1]"),
        });
    }
    if p.is_zero() {
        return Ok((Rational::zero(), Rational::zero()));
    }
    if p == &Rational::one() {
        return Ok((Rational::one(), Rational::one()));
    }
    // Complement symmetry I_x(a, b) = 1 - I_{1-x}(b, a) maps right-skewed posteriors
    // (a > b, or symmetric with p > 1/2) to the canonical a <= b form near 0.
    let half = Rational::new(1, 2);
    if a > b || (a == b && p > &half) {
        let one = Rational::one();
        let complement_p = &one - p;
        let (lower, upper) = beta_quantile_bounds_canonical(b, a, &complement_p, limits)?;
        return Ok((&one - &upper, &one - &lower));
    }
    beta_quantile_bounds_canonical(a, b, p, limits)
}

fn beta_quantile_bounds_canonical(
    a: &Rational,
    b: &Rational,
    p: &Rational,
    limits: &BetaLimits,
) -> Result<(Rational, Rational), TrustError> {
    let shapes = Shapes::new(a, b)?;
    let probability = parts(p);
    let upper = markov_dyadic_upper_bound(&shapes, &probability);
    let half = Rational::new(1, 2);
    let mut search = QuantileSearch {
        shapes,
        probability,
        max_series_terms: limits.max_series_terms,
        remaining_steps: limits.max_bisection_steps,
        lower: Rational::zero(),
        upper,
    };
    let mut last_undecided: Option<Rational> = None;
    while search.remaining_steps > 0 {
        let midpoint = &(&search.lower + &search.upper) * &half;
        if last_undecided.as_ref() != Some(&midpoint) {
            match search.test(&midpoint) {
                Some(_) => continue,
                None => last_undecided = Some(midpoint.clone()),
            }
        }
        let lower_quarter = &(&search.lower + &midpoint) * &half;
        let upper_quarter = &(&midpoint + &search.upper) * &half;
        let mut progressed = search.test(&lower_quarter).is_some();
        if upper_quarter < search.upper {
            progressed |= search.test(&upper_quarter).is_some();
        }
        if !progressed {
            break;
        }
    }
    Ok((search.lower, search.upper))
}

/// Certified initial upper bound `u = 2^-k <= 1` for the `p`-quantile of `Beta(a, b)` using
/// Markov's inequality: for `X ~ Beta(a, b)` with mean `mu = a / (a + b)`,
/// `1 - I_t(a, b) = P(X >= t) < mu / t`, so `t = mu / (1 - p) < 1` implies `Q(a, b, p) < t <= u`.
fn markov_dyadic_upper_bound(shapes: &Shapes, probability: &(BigUint, BigUint)) -> Rational {
    let (an, ad) = &shapes.a;
    let (bn, bd) = &shapes.b;
    let (pn, pd) = probability;
    let a_cross = an * bd;
    let b_cross = bn * ad;
    let num = &a_cross * pd;
    let den = (&a_cross + &b_cross) * (pd - pn);
    if num >= den {
        return Rational::one();
    }
    let diff = den.bits().saturating_sub(num.bits());
    let shift = if (&num << diff) <= den {
        diff
    } else {
        diff.saturating_sub(1)
    };
    Rational::dyadic(BigUint::one(), shift)
}

struct QuantileSearch {
    shapes: Shapes,
    probability: (BigUint, BigUint),
    max_series_terms: u32,
    remaining_steps: u32,
    lower: Rational,
    upper: Rational,
}

impl QuantileSearch {
    /// Evaluates `I` at `point` (strictly inside the current bracket) and narrows the bracket
    /// if the enclosure excludes `p`. `None` when undecided or out of steps.
    fn test(&mut self, point: &Rational) -> Option<Side> {
        if self.remaining_steps == 0 {
            return None;
        }
        self.remaining_steps -= 1;
        let evaluation_point = parts(point);
        let mut evaluation = Evaluation::new(&self.shapes, &evaluation_point);
        let probability = &self.probability;
        evaluation.refine(self.max_series_terms, |enclosure| {
            enclosure.side_of(probability).is_some()
        });
        let side = evaluation.enclosure().side_of(probability)?;
        match side {
            Side::Below => self.lower = point.clone(),
            Side::Above => self.upper = point.clone(),
        }
        Some(side)
    }
}

/// Where `I_m` lies relative to `p`, when provable.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Side {
    /// `I_m < p`: the quantile is above `m`.
    Below,
    /// `I_m > p`: the quantile is below `m`.
    Above,
}

/// Positive shapes as `(numerator, denominator)`.
struct Shapes {
    a: (BigUint, BigUint),
    b: (BigUint, BigUint),
}

impl Shapes {
    fn new(a: &Rational, b: &Rational) -> Result<Self, TrustError> {
        for (name, value) in [("a", a), ("b", b)] {
            if value.is_zero() || value.is_negative() {
                return Err(TrustError::BetaArgument {
                    reason: format!("shape {name} = {value} is not positive"),
                });
            }
        }
        Ok(Self {
            a: parts(a),
            b: parts(b),
        })
    }
}

fn open_unit_point(x: &Rational) -> Result<(BigUint, BigUint), TrustError> {
    if x.is_zero() || x.is_negative() || x >= &Rational::one() {
        return Err(TrustError::BetaArgument {
            reason: format!("evaluation point {x} is outside (0, 1)"),
        });
    }
    Ok(parts(x))
}

/// `(|numerator|, denominator)` of a value the caller has checked to be non-negative.
fn parts(value: &Rational) -> (BigUint, BigUint) {
    let big = value.as_big_rational();
    (
        big.numer().magnitude().clone(),
        big.denom().magnitude().clone(),
    )
}

/// Non-negative fixed point `raw / 2^FRACTION_BITS`.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Fixed(BigUint);

/// Exact non-negative ratio `num / den` with `den > 0`.
struct Ratio {
    num: BigUint,
    den: BigUint,
}

impl Fixed {
    fn one() -> Self {
        Self(BigUint::one() << FRACTION_BITS)
    }

    fn add(&self, other: &Self) -> Self {
        Self(&self.0 + &other.0)
    }

    fn scale_exact(&self, factor: &BigUint) -> Self {
        Self(&self.0 * factor)
    }

    /// `floor(self · ratio)`.
    fn mul_down(&self, ratio: &Ratio) -> Self {
        Self(floor_div(&self.0 * &ratio.num, &ratio.den))
    }

    /// `ceil(self · ratio)`.
    fn mul_up(&self, ratio: &Ratio) -> Self {
        Self(ceil_div(&self.0 * &ratio.num, &ratio.den))
    }

    /// `ceil(self / ratio)`; `ratio.num > 0`.
    fn div_up(&self, ratio: &Ratio) -> Self {
        Self(ceil_div(&self.0 * &ratio.den, &ratio.num))
    }
}

fn floor_div(numerator: BigUint, denominator: &BigUint) -> BigUint {
    numerator / denominator
}

fn ceil_div(numerator: BigUint, denominator: &BigUint) -> BigUint {
    let remainder = &numerator % denominator;
    let quotient = numerator / denominator;
    if remainder.is_zero() {
        quotient
    } else {
        quotient + 1_u32
    }
}

impl Ratio {
    fn exceeds(&self, probability: &(BigUint, BigUint)) -> bool {
        &self.num * &probability.1 > &probability.0 * &self.den
    }

    fn falls_short_of(&self, probability: &(BigUint, BigUint)) -> bool {
        &self.num * &probability.1 < &probability.0 * &self.den
    }

    /// Largest dyadic `k / 2^FRACTION_BITS` at most this ratio.
    fn dyadic_down(&self) -> Rational {
        Rational::dyadic(
            floor_div(&self.num << FRACTION_BITS, &self.den),
            FRACTION_BITS,
        )
    }

    /// Smallest dyadic `k / 2^FRACTION_BITS` at least this ratio.
    fn dyadic_up(&self) -> Rational {
        Rational::dyadic(
            ceil_div(&self.num << FRACTION_BITS, &self.den),
            FRACTION_BITS,
        )
    }
}

/// Enclosure `[lower, upper]` of `I_x(a,b)` as exact ratios of fixed-point sums.
struct Enclosure {
    lower: Ratio,
    upper: Ratio,
}

impl Enclosure {
    fn side_of(&self, probability: &(BigUint, BigUint)) -> Option<Side> {
        if self.upper.falls_short_of(probability) {
            Some(Side::Below)
        } else if self.lower.exceeds(probability) {
            Some(Side::Above)
        } else {
            None
        }
    }
}

/// Partial evaluation of `F(s+o, 1; s+1; z) = Σ t_n`.
///
/// Invariant after `terms` advances (`N = terms`): `sum_*` enclose `Σ_{n≤N} t_n`, `next_*`
/// enclose `t_{N+1}`, and `ratio = r_{N+1}` exactly.
struct Series {
    ratio: Ratio,
    step_num: BigUint,
    step_den: BigUint,
    z: Ratio,
    sum_lo: Fixed,
    sum_hi: Fixed,
    next_lo: Fixed,
    next_hi: Fixed,
    terms: u32,
}

impl Series {
    /// `s = sn/sd`, `o = on/od`, `z = zn/zd`, all positive. With these,
    /// `r_n = (sn·od + on·sd + n·sd·od)·zn / (od·(sn + (n+1)·sd)·zd)`.
    fn new(s: &(BigUint, BigUint), o: &(BigUint, BigUint), z: (BigUint, BigUint)) -> Self {
        let (sn, sd) = s;
        let (on, od) = o;
        let (zn, zd) = z;
        // When o == 1, r_n = (s + 1 + n)/(s + 1 + n) * z = z for every n, so
        // F(s + 1, 1; s + 1; z) = sum_{n>=0} z^n = 1 / (1 - z) = zd / (zd - zn) exactly.
        if on == od {
            let denom = &zd - &zn;
            let scaled = &zd << FRACTION_BITS;
            let sum_lo = Fixed(floor_div(scaled.clone(), &denom));
            let sum_hi = Fixed(ceil_div(scaled, &denom));
            let zero = Fixed(BigUint::zero());
            return Self {
                ratio: Ratio {
                    num: BigUint::zero(),
                    den: BigUint::one(),
                },
                step_num: BigUint::zero(),
                step_den: BigUint::zero(),
                z: Ratio { num: zn, den: zd },
                sum_lo,
                sum_hi,
                next_lo: zero.clone(),
                next_hi: zero,
                terms: 0,
            };
        }
        let step_num = sd * od * &zn;
        let step_den = od * sd * &zd;
        let first_num = (sn * od + on * sd) * &zn;
        let first_den = od * (sn + sd) * &zd;
        let first = Ratio {
            num: first_num.clone(),
            den: first_den.clone(),
        };
        let one = Fixed::one();
        Self {
            ratio: Ratio {
                num: first_num + &step_num,
                den: first_den + &step_den,
            },
            step_num,
            step_den,
            z: Ratio { num: zn, den: zd },
            next_lo: one.mul_down(&first),
            next_hi: one.mul_up(&first),
            sum_lo: one.clone(),
            sum_hi: one,
            terms: 0,
        }
    }

    fn advance(&mut self) {
        if self.next_hi.0.is_zero() {
            return;
        }
        self.sum_lo.0 += &self.next_lo.0;
        self.sum_hi.0 += &self.next_hi.0;
        self.next_lo = self.next_lo.mul_down(&self.ratio);
        self.next_hi = self.next_hi.mul_up(&self.ratio);
        self.ratio.num += &self.step_num;
        self.ratio.den += &self.step_den;
        self.terms += 1;
    }

    fn lower(&self) -> Fixed {
        self.sum_lo.add(&self.next_lo)
    }

    /// Partial sum plus `t_{N+1}/(1 − ρ*)`, or `None` while `ρ* = max(z, r_{N+1}) ≥ 1`.
    fn upper(&self) -> Option<Fixed> {
        if self.next_hi.0.is_zero() {
            return Some(self.sum_hi.clone());
        }
        let ratio_at_least_z = &self.ratio.num * &self.z.den >= &self.z.num * &self.ratio.den;
        let (rho_num, rho_den) = if ratio_at_least_z {
            (&self.ratio.num, &self.ratio.den)
        } else {
            (&self.z.num, &self.z.den)
        };
        if rho_num >= rho_den {
            return None;
        }
        let one_minus_rho = Ratio {
            num: rho_den - rho_num,
            den: rho_den.clone(),
        };
        Some(self.sum_hi.add(&self.next_hi.div_up(&one_minus_rho)))
    }

    fn saturated(&self) -> bool {
        match self.upper() {
            Some(upper) => {
                let lower = self.lower();
                upper.0 - &lower.0 <= lower.0 >> SATURATION_SHIFT
            }
            None => false,
        }
    }

    /// Saturation test amortised over 64 terms; the exact test also runs at checkpoints.
    fn saturated_cheaply(&self) -> bool {
        self.next_hi.0.is_zero() || (self.terms % 64 == 63 && self.saturated())
    }
}

/// Both series of `I_x(a,b) = wb·F₁ / (wb·F₁ + wa·F₂)` with `wb = bn·ad`, `wa = an·bd`.
struct Evaluation {
    first: Series,
    second: Series,
    weight_first: BigUint,
    weight_second: BigUint,
}

impl Evaluation {
    fn new(shapes: &Shapes, x: &(BigUint, BigUint)) -> Self {
        let (xn, xd) = x;
        let complement = (xd - xn, xd.clone());
        Self {
            first: Series::new(&shapes.a, &shapes.b, x.clone()),
            second: Series::new(&shapes.b, &shapes.a, complement),
            weight_first: &shapes.b.0 * &shapes.a.1,
            weight_second: &shapes.a.0 * &shapes.b.1,
        }
    }

    fn enclosure(&self) -> Enclosure {
        let first_lo = self.first.lower().scale_exact(&self.weight_first);
        let second_lo = self.second.lower().scale_exact(&self.weight_second);
        let lower = match self.second.upper() {
            Some(second_hi) => Ratio {
                den: first_lo.add(&second_hi.scale_exact(&self.weight_second)).0,
                num: first_lo.0,
            },
            None => Ratio {
                num: BigUint::zero(),
                den: BigUint::one(),
            },
        };
        let upper = match self.first.upper() {
            Some(first_hi) => {
                let first_hi = first_hi.scale_exact(&self.weight_first);
                Ratio {
                    den: first_hi.add(&second_lo).0,
                    num: first_hi.0,
                }
            }
            None => Ratio {
                num: BigUint::one(),
                den: BigUint::one(),
            },
        };
        Enclosure { lower, upper }
    }

    /// Extends both series on a doubling schedule until `done` accepts the enclosure, both
    /// series are saturated, or each has `max_terms` terms.
    fn refine(&mut self, max_terms: u32, mut done: impl FnMut(&Enclosure) -> bool) {
        let mut checkpoint = FIRST_CHECKPOINT_TERMS.min(max_terms);
        loop {
            for series in [&mut self.first, &mut self.second] {
                while series.terms < checkpoint && !series.saturated_cheaply() {
                    series.advance();
                }
            }
            if done(&self.enclosure())
                || (self.first.saturated() && self.second.saturated())
                || checkpoint >= max_terms
            {
                return;
            }
            checkpoint = checkpoint.saturating_mul(2).min(max_terms);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use num_bigint::BigInt;

    use super::*;

    fn r(numerator: i64, denominator: i64) -> Rational {
        Rational::new(numerator, denominator)
    }

    fn pow(base: &Rational, exponent: u32) -> Rational {
        (0..exponent).fold(Rational::one(), |acc, _| &acc * base)
    }

    fn binomial(n: u32, k: u32) -> Rational {
        let mut value = BigInt::from(1);
        for i in 0..k {
            value = value * BigInt::from(n - i) / BigInt::from(i + 1);
        }
        Rational::from_integer(value)
    }

    /// `I_x(a,b) = Σ_{j=a}^{a+b−1} C(a+b−1, j) x^j (1−x)^{a+b−1−j}` for integer shapes.
    fn binomial_reference(a: u32, b: u32, x: &Rational) -> Rational {
        let n = a + b - 1;
        let complement = &Rational::one() - x;
        (a..=n).fold(Rational::zero(), |acc, j| {
            &acc + &(&binomial(n, j) * &(&pow(x, j) * &pow(&complement, n - j)))
        })
    }

    fn enclosure(a: &Rational, b: &Rational, x: &Rational) -> (Rational, Rational) {
        regularized_incomplete_beta_bounds(a, b, x, &BetaLimits::default()).unwrap()
    }

    fn width(bounds: &(Rational, Rational)) -> Rational {
        &bounds.1 - &bounds.0
    }

    /// Within the default term ceiling a point `10^-3` from either end still converges to
    /// about `10^-58` (one series decays like `0.999^n`); interior points reach `2^-224`.
    fn tight() -> Rational {
        Rational::one()
            .checked_div(&Rational::from_integer(BigInt::from(10).pow(40)))
            .unwrap()
    }

    fn integer(value: u32) -> Rational {
        Rational::from_integer(value)
    }

    #[test]
    fn integer_shapes_are_enclosed_tightly_by_the_binomial_sum() {
        let shapes = [
            (1, 1),
            (2, 3),
            (5, 5),
            (1, 50),
            (50, 1),
            (30, 3),
            (3, 30),
            (12, 7),
        ];
        let points = [
            r(1, 1000),
            r(1, 20),
            r(1, 3),
            r(1, 2),
            r(2, 3),
            r(19, 20),
            r(999, 1000),
        ];
        for (a, b) in shapes {
            for x in &points {
                let exact = binomial_reference(a, b, x);
                let bounds = enclosure(&integer(a), &integer(b), x);
                assert!(
                    bounds.0 <= exact && exact <= bounds.1,
                    "I_{x}({a},{b}) = {exact} outside {bounds:?}"
                );
                assert!(width(&bounds) < tight(), "I_{x}({a},{b}) bracket too wide");
            }
        }
    }

    #[test]
    fn one_shape_closed_forms_hold_for_non_integer_points() {
        let points = [r(1, 7), r(3, 10), r(5, 8), r(41, 50)];
        for x in &points {
            let complement = &Rational::one() - x;
            for k in [2_u32, 3, 9, 17] {
                let one_a = &Rational::one() - &pow(&complement, k);
                let bounds = enclosure(&Rational::one(), &integer(k), x);
                assert!(bounds.0 <= one_a && one_a <= bounds.1, "I_x(1,{k})");
                assert!(width(&bounds) < tight());

                let one_b = pow(x, k);
                let bounds = enclosure(&integer(k), &Rational::one(), x);
                assert!(bounds.0 <= one_b && one_b <= bounds.1, "I_x({k},1)");
                assert!(width(&bounds) < tight());
            }
        }
    }

    #[test]
    fn symmetric_shapes_at_one_half_enclose_one_half_tightly() {
        let half = r(1, 2);
        for a in [r(1, 2), r(3, 2), r(7, 3), r(25, 2), r(1, 9)] {
            let bounds = enclosure(&a, &a, &half);
            assert!(bounds.0 <= half && half <= bounds.1, "I_1/2({a},{a})");
            assert!(width(&bounds) < tight(), "I_1/2({a},{a}) too wide");
        }
    }

    #[test]
    fn reflection_encloses_one_for_non_integer_shapes() {
        for (a, b) in [(r(1, 2), r(7, 3)), (r(5, 2), r(1, 3)), (r(31, 4), r(9, 2))] {
            for x in [r(1, 10), r(3, 7), r(9, 10)] {
                let left = enclosure(&a, &b, &x);
                let right = enclosure(&b, &a, &(&Rational::one() - &x));
                let lower = &left.0 + &right.0;
                let upper = &left.1 + &right.1;
                assert!(lower <= Rational::one() && Rational::one() <= upper);
                assert!(&upper - &lower < tight());
            }
        }
    }

    #[test]
    fn enclosures_are_monotone_in_the_point() {
        for (a, b) in [(r(1, 2), r(7, 3)), (r(30, 1), r(3, 1)), (r(5, 3), r(5, 3))] {
            let mut previous: Option<(Rational, Rational)> = None;
            for numerator in 1..20 {
                let bounds = enclosure(&a, &b, &r(numerator, 20));
                if let Some(previous) = previous {
                    assert!(previous.1 < bounds.0, "not increasing at {numerator}/20");
                }
                previous = Some(bounds);
            }
        }
    }

    #[test]
    fn a_term_ceiling_widens_the_enclosure_but_keeps_it_valid() {
        let x = r(97, 100);
        let exact = binomial_reference(30, 3, &x);
        let limits = BetaLimits {
            max_bisection_steps: 0,
            max_series_terms: 4,
        };
        let bounds =
            regularized_incomplete_beta_bounds(&integer(30), &integer(3), &x, &limits).unwrap();
        assert!(bounds.0 <= exact && exact <= bounds.1);
        assert!(width(&bounds) > r(1, 1000));
    }

    #[test]
    fn arguments_outside_the_domain_are_refused() {
        let limits = BetaLimits::default();
        let one = Rational::one();
        for (a, b, x) in [
            (Rational::zero(), one.clone(), r(1, 2)),
            (one.clone(), r(-1, 2), r(1, 2)),
            (one.clone(), one.clone(), Rational::zero()),
            (one.clone(), one.clone(), one.clone()),
        ] {
            assert!(matches!(
                regularized_incomplete_beta_bounds(&a, &b, &x, &limits),
                Err(TrustError::BetaArgument { .. })
            ));
        }
        assert!(beta_quantile_bounds(&one, &one, &r(3, 2), &limits).is_err());
        assert!(beta_quantile_bounds(&one, &Rational::zero(), &r(1, 2), &limits).is_err());
    }

    /// `I(lower) ≤ p ≤ I(upper)` with the exact binomial `I` (which is also exact at 0 and 1).
    fn assert_quantile_valid(a: u32, b: u32, p: &Rational, bounds: &(Rational, Rational)) {
        assert!(bounds.0 <= bounds.1);
        assert!(binomial_reference(a, b, &bounds.0) <= *p, "I(lower) > p");
        assert!(binomial_reference(a, b, &bounds.1) >= *p, "I(upper) < p");
    }

    #[test]
    fn quantile_brackets_contain_the_integer_shape_quantile_and_are_narrow() {
        let narrow = r(1, 1_000_000_000);
        for (a, b) in [(1, 1), (2, 3), (3, 2), (5, 5), (30, 3), (3, 30)] {
            for p in [r(1, 20), r(1, 10), r(1, 2), r(9, 10), r(19, 20)] {
                let bounds =
                    beta_quantile_bounds(&integer(a), &integer(b), &p, &BetaLimits::default())
                        .unwrap();
                assert_quantile_valid(a, b, &p, &bounds);
                assert!(
                    width(&bounds) < narrow,
                    "Beta({a},{b}) quantile {p} bracket {bounds:?}"
                );
            }
        }
    }

    #[test]
    fn lopsided_quantiles_near_the_edges_are_valid() {
        // Quantiles near 0.001 and 0.999: complement symmetry, Markov initial bracketing, and
        // the exact o == 1 geometric series keep these valid and at most 2^-24 wide.
        let limits = BetaLimits::with_bisection_steps(24);
        for (a, b) in [(1, 50), (50, 1)] {
            for p in [r(1, 20), r(1, 2), r(19, 20)] {
                let bounds = beta_quantile_bounds(&integer(a), &integer(b), &p, &limits).unwrap();
                assert_quantile_valid(a, b, &p, &bounds);
                assert!(width(&bounds) <= Rational::dyadic(BigUint::one(), 24));
            }
        }
    }

    #[test]
    fn quantile_endpoints_are_exact() {
        let limits = BetaLimits::default();
        let (a, b) = (r(3, 2), r(7, 3));
        assert_eq!(
            beta_quantile_bounds(&a, &b, &Rational::zero(), &limits).unwrap(),
            (Rational::zero(), Rational::zero())
        );
        assert_eq!(
            beta_quantile_bounds(&a, &b, &Rational::one(), &limits).unwrap(),
            (Rational::one(), Rational::one())
        );
    }

    #[test]
    fn an_exact_dyadic_quantile_is_still_bracketed_narrowly() {
        // Beta(1,1) at p = 1/2 and Beta(a,a) at p = 1/2: the first midpoint is the exact
        // quantile, so no enclosure of I there can ever exclude p.
        let half = r(1, 2);
        for a in [Rational::one(), r(7, 3)] {
            let bounds = beta_quantile_bounds(&a, &a, &half, &BetaLimits::default()).unwrap();
            assert!(bounds.0 < half && half < bounds.1);
            assert!(width(&bounds) < r(1, 1_000_000_000), "{bounds:?}");
        }
        let quarter = r(1, 4);
        let bounds = beta_quantile_bounds(
            &Rational::one(),
            &Rational::one(),
            &quarter,
            &BetaLimits::default(),
        )
        .unwrap();
        assert!(bounds.0 < quarter && quarter < bounds.1);
        assert!(width(&bounds) < r(1, 1_000_000_000));
    }

    #[test]
    fn a_term_ceiling_on_the_quantile_returns_a_wider_valid_bracket() {
        let p = r(1, 20);
        let limits = BetaLimits {
            max_bisection_steps: 64,
            max_series_terms: 3,
        };
        let bounds = beta_quantile_bounds(&integer(50), &integer(1), &p, &limits).unwrap();
        assert_quantile_valid(50, 1, &p, &bounds);
        let limits = BetaLimits {
            max_bisection_steps: 64,
            max_series_terms: 1,
        };
        let bounds = beta_quantile_bounds(&integer(30), &integer(3), &p, &limits).unwrap();
        assert_quantile_valid(30, 3, &p, &bounds);
    }

    #[test]
    fn quantile_bisection_steps_bound_the_bracket_width() {
        let p = r(1, 10);
        for steps in [0_u32, 1, 5, 20] {
            let limits = BetaLimits::with_bisection_steps(steps);
            let bounds = beta_quantile_bounds(&integer(3), &integer(30), &p, &limits).unwrap();
            assert_quantile_valid(3, 30, &p, &bounds);
            assert!(width(&bounds) <= Rational::dyadic(BigUint::one(), u64::from(steps)));
        }
    }

    #[test]
    fn quantile_and_enclosure_are_deterministic() {
        let (a, b, p) = (r(7, 2), r(11, 3), r(1, 20));
        let limits = BetaLimits::default();
        let first = beta_quantile_bounds(&a, &b, &p, &limits).unwrap();
        let second = beta_quantile_bounds(&a, &b, &p, &limits).unwrap();
        assert_eq!(first, second);
        let first = regularized_incomplete_beta_bounds(&a, &b, &r(2, 5), &limits).unwrap();
        let second = regularized_incomplete_beta_bounds(&a, &b, &r(2, 5), &limits).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn non_integer_quantiles_agree_with_the_enclosure_at_their_endpoints() {
        let p = r(1, 20);
        let (a, b) = (r(3, 2), r(7, 6));
        let limits = BetaLimits::default();
        let (lower, upper) = beta_quantile_bounds(&a, &b, &p, &limits).unwrap();
        assert!(&upper - &lower < r(1, 1_000_000_000));
        let at_lower = regularized_incomplete_beta_bounds(&a, &b, &lower, &limits).unwrap();
        let at_upper = regularized_incomplete_beta_bounds(&a, &b, &upper, &limits).unwrap();
        assert!(at_lower.0 <= p && p <= at_upper.1);
    }

    #[test]
    fn lopsided_beta_1_50_and_50_1_fast_path_is_sound_and_symmetric() {
        let limits = BetaLimits::default();
        let one = Rational::one();
        let narrow = r(1, 1_000_000_000);
        for p in [r(1, 40), r(1, 20), r(1, 2), r(19, 20), r(39, 40)] {
            let left = beta_quantile_bounds(&integer(1), &integer(50), &p, &limits).unwrap();
            assert!(width(&left) < narrow, "Beta(1,50) p={p} bracket {left:?}");
            // Exact algebraic enclosure for I_x(1, 50) = 1 - (1 - x)^50.
            let complement_p = &one - &p;
            assert!(pow(&(&one - &left.0), 50) >= complement_p);
            assert!(pow(&(&one - &left.1), 50) <= complement_p);

            // Complement symmetry: Q(50, 1, 1 - p) == 1 - Q(1, 50, p).
            let reflected =
                beta_quantile_bounds(&integer(50), &integer(1), &complement_p, &limits).unwrap();
            assert_eq!(reflected.0, &one - &left.1);
            assert_eq!(reflected.1, &one - &left.0);
            // Exact algebraic enclosure for I_x(50, 1) = x^50.
            assert!(pow(&reflected.0, 50) <= complement_p);
            assert!(pow(&reflected.1, 50) >= complement_p);
        }
    }
}
