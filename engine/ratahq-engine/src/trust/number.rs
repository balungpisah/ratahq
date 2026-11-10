//! The two number systems of the trust computation (`docs/plans/2026-11-10-trust-math-v2.md` §7).
//!
//! The algorithm is written once against [`Scalar`] and instantiated with [`Rational`] (exact
//! reference) and [`Interval64`] (production: an enclosure `[lo, hi]` in unsigned binary fixed
//! point, integer arithmetic only, `lo` rounded down and `hi` rounded up in every operation).
//! Every operation is monotone on non-negative arguments, so applying it to the endpoints
//! encloses the exact result.

use std::fmt;

use num_bigint::{BigInt, BigUint};
use num_traits::{Signed, ToPrimitive, Zero};

use crate::{error::TrustError, rational::Rational};

/// Direction in which a published decimal is rounded.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Rounding {
    /// The largest grid value that is provably at most the true value.
    Down,
    /// The smallest grid value that is provably at least the true value.
    Up,
}

/// Arithmetic the trust algorithm needs, with the same meaning in every number system: each
/// result is the exact value (for [`Rational`]) or an enclosure of it (for [`Interval64`]).
pub trait Scalar: Clone + fmt::Debug + PartialEq {
    fn zero() -> Self;

    fn one() -> Self;

    /// Exact for [`Rational`]; the narrowest outward-rounded enclosure for [`Interval64`].
    fn from_rational(value: &Rational) -> Result<Self, TrustError>;

    fn add(&self, other: &Self) -> Result<Self, TrustError>;

    fn mul(&self, other: &Self) -> Result<Self, TrustError>;

    /// `self / divisor`; refused unless the divisor is provably strictly positive.
    fn checked_div(&self, divisor: &Self) -> Result<Self, TrustError>;

    fn minimum(&self, other: &Self) -> Self;

    /// `max(0, self − other)`.
    fn saturating_sub(&self, other: &Self) -> Self;

    /// Whether the value is exactly zero (for an enclosure: both endpoints are zero).
    fn is_exact_zero(&self) -> bool;

    /// Whether `self ≤ bound` holds for every value the two operands may stand for.
    fn certainly_at_most(&self, bound: &Self) -> bool;

    /// Whether `self > bound` holds for every value the two operands may stand for.
    fn certainly_above(&self, bound: &Self) -> bool;

    /// The `rank`-th largest of `values` (`rank` 1-based), `None` if `rank` is 0 or exceeds the
    /// count.
    fn nth_largest(values: &[Self], rank: usize) -> Option<Self>;

    /// The value on the grid `10^-places`, rounded in `rounding`'s direction.
    fn to_decimal(&self, places: u8, rounding: Rounding) -> Rational;

    fn maximum(&self, other: &Self) -> Self;

    /// `min(1, self / divisor)` for non-negative operands, with the value 1 at a zero divisor
    /// (the limit for a positive numerator). Spec §4.3, §4.4 and §4.7 write their caps in this
    /// form so that no branch depends on a value; it never refuses.
    fn ratio_capped_at_one(&self, divisor: &Self) -> Self;

    /// The smallest value this may stand for, exactly (the value itself for [`Rational`]).
    fn lower_bound(&self) -> Rational;

    /// The largest value this may stand for, exactly (the value itself for [`Rational`]).
    fn upper_bound(&self) -> Rational;
}

impl Scalar for Rational {
    fn zero() -> Self {
        Rational::zero()
    }

    fn one() -> Self {
        Rational::one()
    }

    fn from_rational(value: &Rational) -> Result<Self, TrustError> {
        Ok(value.clone())
    }

    fn add(&self, other: &Self) -> Result<Self, TrustError> {
        Ok(self + other)
    }

    fn mul(&self, other: &Self) -> Result<Self, TrustError> {
        Ok(self * other)
    }

    fn checked_div(&self, divisor: &Self) -> Result<Self, TrustError> {
        if divisor.is_negative() {
            return Err(not_positive(divisor));
        }
        Rational::checked_div(self, divisor).ok_or_else(|| not_positive(divisor))
    }

    fn minimum(&self, other: &Self) -> Self {
        self.min_ref(other)
    }

    fn saturating_sub(&self, other: &Self) -> Self {
        if self > other {
            self - other
        } else {
            Rational::zero()
        }
    }

    fn is_exact_zero(&self) -> bool {
        self.is_zero()
    }

    fn certainly_at_most(&self, bound: &Self) -> bool {
        self <= bound
    }

    fn certainly_above(&self, bound: &Self) -> bool {
        self > bound
    }

    fn nth_largest(values: &[Self], rank: usize) -> Option<Self> {
        let mut sorted = values.to_vec();
        sorted.sort_unstable_by(|left, right| right.cmp(left));
        rank.checked_sub(1)
            .and_then(|index| sorted.get(index))
            .cloned()
    }

    fn to_decimal(&self, places: u8, rounding: Rounding) -> Rational {
        let big = self.as_big_rational();
        let scale = BigInt::from(10_u8).pow(u32::from(places));
        let grid = rounded_quotient(&(big.numer() * &scale), big.denom(), rounding);
        Rational::from_big_ratio(grid, scale)
    }

    fn maximum(&self, other: &Self) -> Self {
        if self >= other {
            self.clone()
        } else {
            other.clone()
        }
    }

    fn ratio_capped_at_one(&self, divisor: &Self) -> Self {
        match Rational::checked_div(self, divisor) {
            Some(ratio) if divisor > &Rational::zero() => ratio.min_ref(&Rational::one()),
            _ => Rational::one(),
        }
    }

    fn lower_bound(&self) -> Rational {
        self.clone()
    }

    fn upper_bound(&self) -> Rational {
        self.clone()
    }
}

fn not_positive(divisor: &impl fmt::Debug) -> TrustError {
    TrustError::DivisorNotProvablyPositive {
        context: format!("{divisor:?}"),
    }
}

/// `floor` or `ceil` of `numerator / denominator` for a positive denominator.
fn rounded_quotient(numerator: &BigInt, denominator: &BigInt, rounding: Rounding) -> BigInt {
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    if remainder.is_zero() {
        return quotient;
    }
    match (rounding, remainder.is_negative()) {
        (Rounding::Down, true) => quotient - 1,
        (Rounding::Up, false) => quotient + 1,
        _ => quotient,
    }
}

/// Fractional bits of [`Interval64`] endpoints.
pub const INTERVAL64_FRACTION_BITS: u32 = 64;
/// Integer bits of [`Interval64`] endpoints: every endpoint is below `2^63`.
///
/// Assumed bound: inside the chain every value is a mass or factor at most 1 (or a referee
/// weight `h ≤ n_g/(ρ·a_g)`), and the last step's evidence sums are at most `K` per pair times
/// the number of contributing members, far below `2^63` for any admitted parameter set. An
/// operation whose result would reach `2^63` is refused with [`TrustError::NumericRange`].
pub const INTERVAL64_INTEGER_BITS: u32 = 63;

const ONE_RAW: u128 = 1 << INTERVAL64_FRACTION_BITS;
const LOW_MASK: u128 = (1 << INTERVAL64_FRACTION_BITS) - 1;
/// Largest endpoint: `2^(63+64) − 1`, so doubling a remainder below it never overflows `u128`.
const MAX_RAW: u128 = (1 << (INTERVAL64_INTEGER_BITS + INTERVAL64_FRACTION_BITS)) - 1;

/// A non-negative enclosure `[lo, hi]`, each endpoint `raw / 2^64` with `raw < 2^127`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Interval64 {
    lo: u128,
    hi: u128,
}

impl Interval64 {
    /// The lower endpoint as an exact rational.
    pub fn lower(&self) -> Rational {
        raw_to_rational(self.lo)
    }

    /// The upper endpoint as an exact rational.
    pub fn upper(&self) -> Rational {
        raw_to_rational(self.hi)
    }

    /// Whether `value` lies in `[lower, upper]`.
    pub fn contains(&self, value: &Rational) -> bool {
        &self.lower() <= value && value <= &self.upper()
    }
}

fn raw_to_rational(raw: u128) -> Rational {
    Rational::dyadic(BigUint::from(raw), u64::from(INTERVAL64_FRACTION_BITS))
}

fn out_of_range(operation: &str) -> TrustError {
    TrustError::NumericRange {
        context: format!("Interval64 {operation} reaches 2^{INTERVAL64_INTEGER_BITS}"),
    }
}

fn within_range(raw: u128, operation: &str) -> Result<u128, TrustError> {
    if raw <= MAX_RAW {
        Ok(raw)
    } else {
        Err(out_of_range(operation))
    }
}

/// `floor(a·b / 2^64)` for endpoints `a, b ≤ MAX_RAW`, `None` past `MAX_RAW`.
fn mul_down(a: u128, b: u128) -> Option<u128> {
    mul_shifted(a, b).map(|(product, _)| product)
}

/// `ceil(a·b / 2^64)` for endpoints `a, b ≤ MAX_RAW`, `None` past `MAX_RAW`.
fn mul_up(a: u128, b: u128) -> Option<u128> {
    let (product, inexact) = mul_shifted(a, b)?;
    let product = if inexact {
        product.checked_add(1)?
    } else {
        product
    };
    (product <= MAX_RAW).then_some(product)
}

/// `(floor(a·b / 2^64), whether bits were discarded)` via 64-bit limbs:
/// `a·b = a₁b₁·2^128 + (a₁b₀ + a₀b₁)·2^64 + a₀b₀`.
fn mul_shifted(a: u128, b: u128) -> Option<(u128, bool)> {
    let (a1, a0) = (a >> INTERVAL64_FRACTION_BITS, a & LOW_MASK);
    let (b1, b0) = (b >> INTERVAL64_FRACTION_BITS, b & LOW_MASK);
    let low = a0 * b0;
    let product = (a1 * b1)
        .checked_mul(ONE_RAW)?
        .checked_add(a1 * b0)?
        .checked_add(a0 * b1)?
        .checked_add(low >> INTERVAL64_FRACTION_BITS)?;
    (product <= MAX_RAW).then_some((product, low & LOW_MASK != 0))
}

/// `floor(n·2^64 / d)` for `0 < d ≤ MAX_RAW`, `None` past `MAX_RAW`.
fn div_down(n: u128, d: u128) -> Option<u128> {
    div_shifted(n, d).map(|(quotient, _)| quotient)
}

/// `ceil(n·2^64 / d)` for `0 < d ≤ MAX_RAW`, `None` past `MAX_RAW`.
fn div_up(n: u128, d: u128) -> Option<u128> {
    let (quotient, inexact) = div_shifted(n, d)?;
    let quotient = if inexact {
        quotient.checked_add(1)?
    } else {
        quotient
    };
    (quotient <= MAX_RAW).then_some(quotient)
}

/// `(floor(n·2^64 / d), whether a remainder was left)`: integer part by `u128` division, then
/// 64 fraction bits by restoring long division. The remainder stays below `d ≤ MAX_RAW < 2^127`,
/// so doubling it cannot overflow.
fn div_shifted(n: u128, d: u128) -> Option<(u128, bool)> {
    if d == 0 {
        return None;
    }
    let mut remainder = n % d;
    let mut fraction: u128 = 0;
    if d <= LOW_MASK {
        let widened = remainder << INTERVAL64_FRACTION_BITS;
        fraction = widened / d;
        remainder = widened % d;
    } else {
        for _ in 0..INTERVAL64_FRACTION_BITS {
            remainder <<= 1;
            fraction <<= 1;
            if remainder >= d {
                remainder -= d;
                fraction |= 1;
            }
        }
    }
    let quotient = (n / d).checked_mul(ONE_RAW)?.checked_add(fraction)?;
    (quotient <= MAX_RAW).then_some((quotient, remainder != 0))
}

fn big_to_raw(value: BigUint, operation: &str) -> Result<u128, TrustError> {
    value
        .to_u128()
        .filter(|raw| *raw <= MAX_RAW)
        .ok_or_else(|| out_of_range(operation))
}

impl Scalar for Interval64 {
    fn zero() -> Self {
        Self { lo: 0, hi: 0 }
    }

    fn one() -> Self {
        Self {
            lo: ONE_RAW,
            hi: ONE_RAW,
        }
    }

    fn from_rational(value: &Rational) -> Result<Self, TrustError> {
        if value.is_negative() {
            return Err(TrustError::NumericRange {
                context: format!("Interval64 cannot hold negative {value}"),
            });
        }
        let big = value.as_big_rational();
        let numerator = big.numer().magnitude() << INTERVAL64_FRACTION_BITS;
        let denominator = big.denom().magnitude();
        let remainder = &numerator % denominator;
        let floor = numerator / denominator;
        let ceil = if remainder.is_zero() {
            floor.clone()
        } else {
            &floor + 1_u32
        };
        Ok(Self {
            lo: big_to_raw(floor, "conversion")?,
            hi: big_to_raw(ceil, "conversion")?,
        })
    }

    fn add(&self, other: &Self) -> Result<Self, TrustError> {
        Ok(Self {
            lo: within_range(self.lo + other.lo, "sum")?,
            hi: within_range(self.hi + other.hi, "sum")?,
        })
    }

    fn mul(&self, other: &Self) -> Result<Self, TrustError> {
        Ok(Self {
            lo: mul_down(self.lo, other.lo).ok_or_else(|| out_of_range("product"))?,
            hi: mul_up(self.hi, other.hi).ok_or_else(|| out_of_range("product"))?,
        })
    }

    fn checked_div(&self, divisor: &Self) -> Result<Self, TrustError> {
        if divisor.lo == 0 {
            return Err(not_positive(divisor));
        }
        Ok(Self {
            lo: div_down(self.lo, divisor.hi).ok_or_else(|| out_of_range("quotient"))?,
            hi: div_up(self.hi, divisor.lo).ok_or_else(|| out_of_range("quotient"))?,
        })
    }

    fn minimum(&self, other: &Self) -> Self {
        Self {
            lo: self.lo.min(other.lo),
            hi: self.hi.min(other.hi),
        }
    }

    fn saturating_sub(&self, other: &Self) -> Self {
        Self {
            lo: self.lo.saturating_sub(other.hi),
            hi: self.hi.saturating_sub(other.lo),
        }
    }

    fn is_exact_zero(&self) -> bool {
        self.hi == 0
    }

    fn certainly_at_most(&self, bound: &Self) -> bool {
        self.hi <= bound.lo
    }

    fn certainly_above(&self, bound: &Self) -> bool {
        self.lo > bound.hi
    }

    /// The pair (`rank`-th largest `lo`, `rank`-th largest `hi`). This encloses the
    /// `rank`-th largest true value: the order statistic `max over rank-subsets of the
    /// subset's minimum` is non-decreasing in every argument, and each true value lies between
    /// its `lo` and `hi`.
    fn nth_largest(values: &[Self], rank: usize) -> Option<Self> {
        let index = rank.checked_sub(1)?;
        let mut lows: Vec<u128> = values.iter().map(|value| value.lo).collect();
        let mut highs: Vec<u128> = values.iter().map(|value| value.hi).collect();
        lows.sort_unstable_by(|left, right| right.cmp(left));
        highs.sort_unstable_by(|left, right| right.cmp(left));
        Some(Self {
            lo: *lows.get(index)?,
            hi: *highs.get(index)?,
        })
    }

    fn to_decimal(&self, places: u8, rounding: Rounding) -> Rational {
        let scale = BigInt::from(10_u8).pow(u32::from(places));
        let raw = match rounding {
            Rounding::Down => self.lo,
            Rounding::Up => self.hi,
        };
        let grid = rounded_quotient(
            &(BigInt::from(raw) * &scale),
            &BigInt::from(ONE_RAW),
            rounding,
        );
        Rational::from_big_ratio(grid, scale)
    }

    fn maximum(&self, other: &Self) -> Self {
        Self {
            lo: self.lo.max(other.lo),
            hi: self.hi.max(other.hi),
        }
    }

    /// `min(1, a/b)` rises with `a` and falls with `b` (reaching 1 at `b = 0`), so the lower
    /// end uses `(a_lo, b_hi)` and the upper end `(a_hi, b_lo)`. A quotient past the integer
    /// range is above 1 and so capped.
    fn ratio_capped_at_one(&self, divisor: &Self) -> Self {
        let capped = |quotient: Option<u128>| quotient.map_or(ONE_RAW, |raw| raw.min(ONE_RAW));
        let lo = if divisor.hi == 0 {
            ONE_RAW
        } else {
            capped(div_down(self.lo, divisor.hi))
        };
        let hi = if divisor.lo == 0 {
            ONE_RAW
        } else {
            capped(div_up(self.hi, divisor.lo))
        };
        Self { lo, hi }
    }

    fn lower_bound(&self) -> Rational {
        self.lower()
    }

    fn upper_bound(&self) -> Rational {
        self.upper()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// Deterministic SplitMix64 stream for generated inputs.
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

        /// A non-negative rational with a mix of tiny, unit-scale and large magnitudes.
        fn rational(&mut self) -> Rational {
            let denominator = 1 + self.below(1_000_003);
            let numerator = match self.below(4) {
                0 => self.below(10),
                1 => self.below(denominator + 1),
                2 => self.below(1 << 40),
                _ => self.below(u64::MAX >> 30),
            };
            Rational::checked_ratio(numerator, denominator).unwrap()
        }
    }

    fn enclose(value: &Rational) -> Interval64 {
        Interval64::from_rational(value).unwrap()
    }

    #[test]
    fn every_operation_encloses_the_exact_result() {
        let mut generator = Generator(7);
        for _ in 0..4_000 {
            let (a, b) = (generator.rational(), generator.rational());
            let (ia, ib) = (enclose(&a), enclose(&b));
            assert!(ia.contains(&a) && ib.contains(&b));
            assert!(ia.add(&ib).unwrap().contains(&(&a + &b)));
            if let Ok(product) = ia.mul(&ib) {
                assert!(product.contains(&(&a * &b)));
            }
            if let Ok(quotient) = ia.checked_div(&ib) {
                assert!(quotient.contains(&Scalar::checked_div(&a, &b).unwrap()));
            }
            assert!(ia.minimum(&ib).contains(&a.min_ref(&b)));
            assert!(
                ia.saturating_sub(&ib)
                    .contains(&Scalar::saturating_sub(&a, &b))
            );
            let chained = ia
                .mul(&ib)
                .and_then(|p| p.add(&ia))
                .and_then(|s| s.mul(&ia));
            if let Ok(chained) = chained {
                assert!(chained.contains(&(&(&(&a * &b) + &a) * &a)));
            }
        }
    }

    #[test]
    fn conversion_rounds_outward_by_one_unit_at_most() {
        let third = enclose(&Rational::new(1, 3));
        assert!(third.lower() < Rational::new(1, 3) && Rational::new(1, 3) < third.upper());
        assert_eq!(third.hi - third.lo, 1);
        let half = enclose(&Rational::new(1, 2));
        assert_eq!((half.lo, half.hi), (ONE_RAW / 2, ONE_RAW / 2));
        assert_eq!(enclose(&Rational::one()), Interval64::one());
        assert_eq!(enclose(&Rational::zero()), Interval64::zero());
        assert!(Interval64::zero().is_exact_zero());
        assert!(!third.is_exact_zero());
    }

    #[test]
    fn products_and_quotients_round_down_below_and_up_above() {
        let third = enclose(&Rational::new(1, 3));
        let exact = Rational::new(1, 9);
        let product = third.mul(&third).unwrap();
        assert!(product.lower() < exact && exact < product.upper());
        let seventh = enclose(&Rational::new(1, 7)).checked_div(&enclose(&Rational::new(3, 1)));
        let seventh = seventh.unwrap();
        assert!(seventh.lower() < Rational::new(1, 21) && Rational::new(1, 21) < seventh.upper());
        // Exact dyadic operands give exact results.
        let quarter = enclose(&Rational::new(1, 4));
        let half = enclose(&Rational::new(1, 2));
        assert_eq!(half.mul(&half).unwrap(), quarter);
        assert_eq!(quarter.checked_div(&half).unwrap(), half);
        // A divisor above 2^64 raw exercises the long-division path.
        let big = enclose(&Rational::new(3, 1));
        let ratio = enclose(&Rational::new(1, 1)).checked_div(&big).unwrap();
        assert!(ratio.contains(&Rational::new(1, 3)));
        assert_eq!(ratio.hi - ratio.lo, 1);
    }

    #[test]
    fn values_beyond_the_integer_range_are_refused_not_wrapped() {
        let limit = Rational::from_integer(1_u64 << 63);
        let below = &limit - &Rational::new(1, 2);
        assert!(Interval64::from_rational(&below).is_ok());
        assert!(matches!(
            Interval64::from_rational(&limit),
            Err(TrustError::NumericRange { .. })
        ));
        assert!(matches!(
            Interval64::from_rational(&Rational::new(-1, 2)),
            Err(TrustError::NumericRange { .. })
        ));
        let large = enclose(&Rational::from_integer(1_u64 << 32));
        assert!(matches!(
            large.mul(&large),
            Err(TrustError::NumericRange { .. })
        ));
        let near = enclose(&Rational::from_integer(1_u64 << 62));
        assert!(near.add(&near).is_err());
        let tiny = enclose(&Rational::new(1, 4));
        assert!(near.checked_div(&tiny).is_err());
    }

    #[test]
    fn division_needs_a_provably_positive_divisor() {
        let straddling = Interval64 { lo: 0, hi: 5 };
        assert!(matches!(
            Interval64::one().checked_div(&straddling),
            Err(TrustError::DivisorNotProvablyPositive { .. })
        ));
        assert!(matches!(
            Scalar::checked_div(&Rational::one(), &Rational::zero()),
            Err(TrustError::DivisorNotProvablyPositive { .. })
        ));
        assert!(Scalar::checked_div(&Rational::one(), &Rational::new(-1, 2)).is_err());
    }

    #[test]
    fn decimals_round_in_the_requested_direction() {
        let value = Rational::new(2, 3);
        assert_eq!(value.to_decimal(2, Rounding::Down), Rational::new(66, 100));
        assert_eq!(value.to_decimal(2, Rounding::Up), Rational::new(67, 100));
        let negative = Rational::new(-2, 3);
        assert_eq!(
            negative.to_decimal(2, Rounding::Down),
            Rational::new(-67, 100)
        );
        assert_eq!(
            negative.to_decimal(2, Rounding::Up),
            Rational::new(-66, 100)
        );
        let grid = Rational::new(1, 4);
        assert_eq!(grid.to_decimal(2, Rounding::Down), grid);
        assert_eq!(grid.to_decimal(2, Rounding::Up), grid);

        let mut generator = Generator(11);
        for _ in 0..2_000 {
            let exact = generator.rational();
            let interval = enclose(&exact);
            for places in [2_u8, 6, 9] {
                let down = interval.to_decimal(places, Rounding::Down);
                let up = interval.to_decimal(places, Rounding::Up);
                assert!(down <= exact && exact <= up);
                assert!(down <= exact.to_decimal(places, Rounding::Down));
                assert!(up >= exact.to_decimal(places, Rounding::Up));
            }
        }
    }

    #[test]
    fn order_statistics_enclose_the_true_order_statistic() {
        let mut generator = Generator(23);
        for _ in 0..500 {
            let count = 1 + generator.below(6) as usize;
            let exact: Vec<Rational> = (0..count).map(|_| generator.rational()).collect();
            let intervals: Vec<Interval64> = exact.iter().map(enclose).collect();
            for rank in 1..=count {
                let true_value = Rational::nth_largest(&exact, rank).unwrap();
                assert!(
                    Interval64::nth_largest(&intervals, rank)
                        .unwrap()
                        .contains(&true_value)
                );
            }
            assert_eq!(Rational::nth_largest(&exact, 0), None);
            assert_eq!(Interval64::nth_largest(&intervals, count + 1), None);
        }
        let values = [
            Rational::new(1, 2),
            Rational::new(3, 4),
            Rational::new(1, 8),
        ];
        assert_eq!(Rational::nth_largest(&values, 2), Some(Rational::new(1, 2)));
    }

    #[test]
    fn comparisons_are_certain_only_when_the_enclosures_separate() {
        let overlapping = Interval64 { lo: 10, hi: 20 };
        let other = Interval64 { lo: 15, hi: 30 };
        assert!(!overlapping.certainly_at_most(&other));
        assert!(!other.certainly_above(&overlapping));
        let above = Interval64 { lo: 31, hi: 40 };
        assert!(above.certainly_above(&other));
        assert!(other.certainly_at_most(&Interval64 { lo: 30, hi: 31 }));
    }

    #[test]
    fn maxima_and_capped_ratios_enclose_the_exact_result() {
        let mut generator = Generator(41);
        for _ in 0..3_000 {
            let (a, b) = (generator.rational(), generator.rational());
            let (ia, ib) = (enclose(&a), enclose(&b));
            assert!(ia.maximum(&ib).contains(&a.maximum(&b)));
            let exact = a.ratio_capped_at_one(&b);
            assert!(exact <= Rational::one());
            assert!(ia.ratio_capped_at_one(&ib).contains(&exact), "{a} / {b}");
            assert_eq!(ia.lower_bound(), ia.lower());
            assert_eq!(ia.upper_bound(), ia.upper());
            assert_eq!(a.lower_bound(), a);
        }
        let two = Rational::from_integer(2);
        assert_eq!(
            Rational::one().ratio_capped_at_one(&two),
            Rational::new(1, 2)
        );
        assert_eq!(two.ratio_capped_at_one(&Rational::one()), Rational::one());
        // A zero divisor gives the limit 1, never a refusal.
        assert_eq!(
            Rational::zero().ratio_capped_at_one(&Rational::zero()),
            Rational::one()
        );
        assert_eq!(
            Interval64::zero().ratio_capped_at_one(&Interval64::zero()),
            Interval64::one()
        );
        // A divisor enclosure touching 0 widens the result up to 1 but keeps the lower end.
        let straddling = Interval64 { lo: 0, hi: ONE_RAW };
        let half = enclose(&Rational::new(1, 2));
        let ratio = half.ratio_capped_at_one(&straddling);
        assert_eq!((ratio.lo, ratio.hi), (ONE_RAW / 2, ONE_RAW));
    }

    #[test]
    fn arithmetic_is_deterministic() {
        let run = || {
            let mut generator = Generator(99);
            (0..200)
                .map(|_| {
                    let a = enclose(&generator.rational());
                    let b = enclose(&generator.rational());
                    (a.mul(&b).ok(), a.checked_div(&b).ok(), a.add(&b).ok())
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }
}
