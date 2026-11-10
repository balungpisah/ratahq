//! Exact rationals with one bounded canonical encoding.
//!
//! The encoding is `<numerator>` or `<numerator>/<denominator>` in lowest terms, each component
//! at most [`MAX_RATIONAL_INTEGER_DIGITS`] decimal digits. Parsing enforces the bound before any
//! big integer is allocated, and serialization refuses a value outside it, so every document
//! this crate writes is one it can read back. Arithmetic itself is unbounded; values summed from
//! untrusted input go through [`Rational::checked_sum`], the one place the running-size bound
//! [`MAX_RUNNING_SUM_BITS`] is applied.

use std::{
    fmt,
    ops::{Add, Mul, Sub},
    str::FromStr,
    sync::LazyLock,
};

use num_bigint::{BigInt, BigUint};
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser};

/// Maximum decimal digits accepted in either integer component of an encoded rational.
pub const MAX_RATIONAL_INTEGER_DIGITS: usize = 64;
/// Maximum bytes accepted by [`Rational::from_str`]: `-`, 64 numerator digits, `/`, and 64
/// positive-denominator digits.
pub const MAX_RATIONAL_ENCODED_LEN: usize = 2 * MAX_RATIONAL_INTEGER_DIGITS + 2;
/// Bit-length bound on the numerator magnitude and the denominator of every running total
/// [`Rational::checked_sum`] forms. Each encodable component is below 2^213, so the bound
/// leaves room for the lowest common denominator of about nineteen pairwise-coprime encodable
/// denominators; a running total that outgrows it is refused instead of growing without limit.
/// Every partial sum's denominator divides the least common multiple of all the summed
/// denominators, so a set whose common denominator fits never trips the bound, in any order.
pub const MAX_RUNNING_SUM_BITS: u64 = 4096;

/// `10^MAX_RATIONAL_INTEGER_DIGITS`: a magnitude has at most that many digits iff it is below.
static ENCODABLE_MAGNITUDE_LIMIT: LazyLock<BigUint> =
    LazyLock::new(|| BigUint::from(10_u8).pow(MAX_RATIONAL_INTEGER_DIGITS as u32));

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Rational(BigRational);

impl Rational {
    pub fn zero() -> Self {
        Self(BigRational::zero())
    }

    pub fn one() -> Self {
        Self(BigRational::one())
    }

    /// Construct from small integer components known at compile time; panics on a zero
    /// denominator. Runtime values use [`Rational::from_integer`] and
    /// [`Rational::checked_ratio`].
    pub fn new(numerator: i64, denominator: i64) -> Self {
        assert_ne!(denominator, 0, "rational denominator must be nonzero");
        Self(BigRational::new(numerator.into(), denominator.into()))
    }

    pub fn from_integer(value: impl Into<BigInt>) -> Self {
        Self(BigRational::from_integer(value.into()))
    }

    /// `numerator / denominator` in lowest terms, or `None` for a zero denominator.
    pub fn checked_ratio(
        numerator: impl Into<BigInt>,
        denominator: impl Into<BigInt>,
    ) -> Option<Self> {
        let denominator = denominator.into();
        (!denominator.is_zero()).then(|| Self(BigRational::new(numerator.into(), denominator)))
    }

    pub fn checked_div(&self, divisor: &Self) -> Option<Self> {
        (!divisor.is_zero()).then(|| Self(&self.0 / &divisor.0))
    }

    /// Whether this value fits the canonical encoding: at most
    /// [`MAX_RATIONAL_INTEGER_DIGITS`] decimal digits in the numerator magnitude and in the
    /// denominator. Serialization refuses a value for which this is false.
    pub fn is_encodable(&self) -> bool {
        let limit = &*ENCODABLE_MAGNITUDE_LIMIT;
        self.0.numer().magnitude() < limit && self.0.denom().magnitude() < limit
    }

    pub fn is_zero(&self) -> bool {
        self.0.is_zero()
    }

    pub fn is_negative(&self) -> bool {
        self.0.is_negative()
    }

    pub fn abs(&self) -> Self {
        Self(self.0.abs())
    }

    pub fn min_ref(&self, other: &Self) -> Self {
        if self <= other {
            self.clone()
        } else {
            other.clone()
        }
    }

    pub fn checked_unit_interval(&self) -> bool {
        !self.is_negative() && self <= &Self::one()
    }

    /// The value as a big rational in lowest terms with a positive denominator.
    pub(crate) fn as_big_rational(&self) -> &BigRational {
        &self.0
    }

    /// `numerator / denominator` for a denominator the caller has made positive.
    pub(crate) fn from_big_ratio(numerator: BigInt, denominator: BigInt) -> Self {
        Self(BigRational::new(numerator, denominator))
    }

    /// `numerator / 2^exponent` in lowest terms.
    pub(crate) fn dyadic(numerator: BigUint, exponent: u64) -> Self {
        Self(BigRational::new(
            BigInt::from(numerator),
            BigInt::from(BigUint::one() << exponent),
        ))
    }

    /// Unbounded sum, for values whose count and size the caller controls.
    pub fn sum<'a>(values: impl IntoIterator<Item = &'a Rational>) -> Self {
        values
            .into_iter()
            .fold(Self::zero(), |total, value| &total + value)
    }

    /// Sum of values from untrusted input, `None` as soon as a running total's numerator
    /// magnitude or denominator exceeds [`MAX_RUNNING_SUM_BITS`] bits.
    pub fn checked_sum<'a>(values: impl IntoIterator<Item = &'a Rational>) -> Option<Self> {
        let mut total = Self::zero();
        for value in values {
            total = &total + value;
            if total.0.numer().bits() > MAX_RUNNING_SUM_BITS
                || total.0.denom().bits() > MAX_RUNNING_SUM_BITS
            {
                return None;
            }
        }
        Some(total)
    }
}

/// [`Rational::checked_sum`] with the engine's refusal: every engine sum over artifact- or
/// manifest-supplied rationals goes through here.
pub(crate) fn bounded_sum<'a>(
    values: impl IntoIterator<Item = &'a Rational>,
    what: &str,
) -> Result<Rational, crate::error::EngineError> {
    Rational::checked_sum(values).ok_or_else(|| {
        crate::error::EngineError::DerivedValueUnencodable {
            context: format!("running sum of {what} exceeds {MAX_RUNNING_SUM_BITS} bits"),
        }
    })
}

impl Default for Rational {
    fn default() -> Self {
        Self::zero()
    }
}

impl fmt::Display for Rational {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.denom() == &BigInt::one() {
            write!(formatter, "{}", self.0.numer())
        } else {
            write!(formatter, "{}/{}", self.0.numer(), self.0.denom())
        }
    }
}

impl FromStr for Rational {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.len() > MAX_RATIONAL_ENCODED_LEN {
            return Err(format!(
                "encoded rational exceeds {MAX_RATIONAL_ENCODED_LEN}-byte limit"
            ));
        }
        let (numerator, denominator) = match value.split_once('/') {
            Some((numerator, denominator)) => (numerator, denominator),
            None => (value, "1"),
        };
        if denominator.contains('/') {
            return Err("encoded rational contains trailing data".into());
        }
        validate_integer_syntax(numerator, true, "numerator")?;
        validate_integer_syntax(denominator, false, "denominator")?;
        let numerator = numerator
            .parse::<BigInt>()
            .map_err(|error| format!("invalid rational numerator: {error}"))?;
        let denominator = denominator
            .parse::<BigInt>()
            .map_err(|error| format!("invalid rational denominator: {error}"))?;
        if denominator.is_zero() {
            return Err("rational denominator must be nonzero".into());
        }
        Ok(Self(BigRational::new(numerator, denominator)))
    }
}

/// Validates the complete ASCII decimal grammar and digit bound before `BigInt::parse_bytes`
/// can allocate storage proportional to an attacker-controlled integer.
fn validate_integer_syntax(value: &str, allow_negative: bool, label: &str) -> Result<(), String> {
    let digits = if allow_negative {
        value.strip_prefix('-').unwrap_or(value)
    } else {
        value
    };
    if value.starts_with('+') || (!allow_negative && value.starts_with('-')) {
        return Err(format!("rational {label} has a noncanonical sign"));
    }
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("invalid rational {label}"));
    }
    if digits.len() > MAX_RATIONAL_INTEGER_DIGITS {
        return Err(format!(
            "rational {label} exceeds {MAX_RATIONAL_INTEGER_DIGITS}-digit limit"
        ));
    }
    if digits.len() > 1 && digits.starts_with('0') {
        return Err(format!("rational {label} has a leading zero"));
    }
    if value == "-0" {
        return Err(format!("rational {label} has a noncanonical sign"));
    }
    if !allow_negative && digits == "0" {
        return Err("rational denominator must be positive".into());
    }
    Ok(())
}

impl Serialize for Rational {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if !self.is_encodable() {
            return Err(ser::Error::custom(format!(
                "rational exceeds the {MAX_RATIONAL_INTEGER_DIGITS}-digit canonical encoding bound"
            )));
        }
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Rational {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(de::Error::custom)
    }
}

impl Add<&Rational> for &Rational {
    type Output = Rational;

    fn add(self, rhs: &Rational) -> Self::Output {
        Rational(&self.0 + &rhs.0)
    }
}

impl Sub<&Rational> for &Rational {
    type Output = Rational;

    fn sub(self, rhs: &Rational) -> Self::Output {
        Rational(&self.0 - &rhs.0)
    }
}

impl Mul<&Rational> for &Rational {
    type Output = Rational;

    fn mul(self, rhs: &Rational) -> Self::Output {
        Rational(&self.0 * &rhs.0)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{
        MAX_RATIONAL_ENCODED_LEN, MAX_RATIONAL_INTEGER_DIGITS, MAX_RUNNING_SUM_BITS, Rational,
    };

    #[test]
    fn canonicalizes_and_round_trips() {
        let value: Rational = "6/8".parse().unwrap();
        assert_eq!(value.to_string(), "3/4");
        assert_eq!(serde_json::to_string(&value).unwrap(), "\"3/4\"");
        assert_eq!(serde_json::from_str::<Rational>("\"3/4\"").unwrap(), value);
    }

    #[test]
    fn bounded_canonical_grammar_is_checked_before_big_integer_parsing() {
        let numerator = format!("-1{}", "0".repeat(MAX_RATIONAL_INTEGER_DIGITS - 1));
        let denominator = format!("1{}", "0".repeat(MAX_RATIONAL_INTEGER_DIGITS - 1));
        let exact_cap = format!("{numerator}/{denominator}");
        assert_eq!(exact_cap.len(), MAX_RATIONAL_ENCODED_LEN);
        assert!(exact_cap.parse::<Rational>().is_ok());

        let cap_plus_one = format!("-1{}/{}", "0".repeat(64), denominator);
        assert_eq!(cap_plus_one.len(), MAX_RATIONAL_ENCODED_LEN + 1);
        assert!(cap_plus_one.parse::<Rational>().is_err());

        for invalid in [
            "01", "-01", "+1", "-0", "1/0", "1/-2", "1/+2", "1/02", "1/2/3", "1/2 ",
        ] {
            assert!(
                invalid.parse::<Rational>().is_err(),
                "unexpectedly accepted {invalid:?}"
            );
        }
    }

    fn ten_to_the_digit_bound() -> Rational {
        let ten_to_63: Rational = format!("1{}", "0".repeat(MAX_RATIONAL_INTEGER_DIGITS - 1))
            .parse()
            .unwrap();
        &ten_to_63 * &Rational::from_integer(10)
    }

    #[test]
    fn encodability_flips_exactly_at_the_digit_bound() {
        let largest: Rational = "9".repeat(MAX_RATIONAL_INTEGER_DIGITS).parse().unwrap();
        let limit = ten_to_the_digit_bound();
        assert_eq!(limit.to_string().len(), MAX_RATIONAL_INTEGER_DIGITS + 1);
        assert!(largest.is_encodable());
        assert!(!limit.is_encodable());
        assert!(largest.abs().is_encodable());
        assert!((&Rational::zero() - &largest).is_encodable());
        assert!(!(&Rational::zero() - &limit).is_encodable());

        let tiny = Rational::one().checked_div(&largest).unwrap();
        let tinier = Rational::one().checked_div(&limit).unwrap();
        assert!(tiny.is_encodable());
        assert!(!tinier.is_encodable());
        assert!(Rational::zero().is_encodable());
    }

    #[test]
    fn an_unencodable_value_cannot_be_serialized() {
        let largest: Rational = "9".repeat(MAX_RATIONAL_INTEGER_DIGITS).parse().unwrap();
        assert!(serde_json::to_string(&largest).is_ok());
        let derived = &largest + &Rational::one();
        assert!(!derived.is_encodable());
        let error = serde_json::to_string(&derived).unwrap_err();
        assert!(error.to_string().contains("64-digit"), "{error}");
        // Inside a document the refusal propagates instead of writing an unreadable value.
        assert!(serde_json::to_vec(&vec![Rational::one(), derived]).is_err());
    }

    #[test]
    fn checked_constructors_refuse_a_zero_denominator() {
        assert_eq!(
            Rational::checked_ratio(6_u64, 8_u64).unwrap(),
            Rational::new(3, 4)
        );
        assert_eq!(Rational::checked_ratio(1_u64, 0_u64), None);
        assert_eq!(
            Rational::checked_ratio(-3_i64, 6_usize).unwrap(),
            Rational::new(-1, 2)
        );
        assert_eq!(
            Rational::from_integer(u64::MAX).to_string(),
            u64::MAX.to_string()
        );
        assert_eq!(Rational::one().checked_div(&Rational::zero()), None);
    }

    #[test]
    fn checked_sums_refuse_a_running_total_past_the_bit_bound() {
        let values = [
            Rational::new(1, 2),
            Rational::new(1, 3),
            Rational::new(1, 6),
        ];
        assert_eq!(Rational::checked_sum(&values), Some(Rational::one()));
        assert_eq!(Rational::checked_sum([]), Some(Rational::zero()));

        // Unit fractions over distinct encodable primes-ish denominators: the common
        // denominator grows by about 213 bits per term until the bound refuses it.
        let largest: Rational = "9".repeat(MAX_RATIONAL_INTEGER_DIGITS).parse().unwrap();
        let mut terms = Vec::new();
        let mut denominator = largest.clone();
        for _ in 0..40 {
            terms.push(Rational::one().checked_div(&denominator).unwrap());
            denominator = &denominator - &Rational::from_integer(2);
        }
        assert_eq!(Rational::checked_sum(&terms), None);
        // The bound is on bits, so the same count of equal-denominator terms passes.
        let equal = vec![Rational::one().checked_div(&largest).unwrap(); 40];
        let summed = Rational::checked_sum(&equal).unwrap();
        assert!(summed.0.denom().bits() <= MAX_RUNNING_SUM_BITS);
    }
}
