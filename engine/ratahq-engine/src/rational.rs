use std::{
    fmt,
    ops::{Add, Div, Mul, Sub},
    str::FromStr,
};

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

/// Maximum decimal digits accepted in either integer component of an encoded rational.
pub const MAX_RATIONAL_INTEGER_DIGITS: usize = 64;
/// Maximum bytes accepted by [`Rational::from_str`]: `-`, 64 numerator digits, `/`, and 64
/// positive-denominator digits.
pub const MAX_RATIONAL_ENCODED_LEN: usize = 2 * MAX_RATIONAL_INTEGER_DIGITS + 2;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Rational(BigRational);

impl Rational {
    pub fn zero() -> Self {
        Self(BigRational::zero())
    }

    pub fn one() -> Self {
        Self(BigRational::one())
    }

    /// Construct from small integer components. Intended for compile-time-known values;
    /// panics on a zero denominator. Runtime-derived denominators must use
    /// [`Rational::checked_new`].
    pub fn new(numerator: i64, denominator: i64) -> Self {
        assert_ne!(denominator, 0, "rational denominator must be nonzero");
        Self(BigRational::new(numerator.into(), denominator.into()))
    }

    /// Fail-closed construction: a zero denominator is `None`, never a panic.
    pub fn checked_new(numerator: i64, denominator: i64) -> Option<Self> {
        (denominator != 0).then(|| Self(BigRational::new(numerator.into(), denominator.into())))
    }

    /// Fail-closed division: a zero divisor is `None`, never a panic.
    pub fn checked_div(&self, divisor: &Self) -> Option<Self> {
        (!divisor.is_zero()).then(|| Self(&self.0 / &divisor.0))
    }

    /// Whether this value fits the crate's own canonical encoding: at most
    /// [`MAX_RATIONAL_INTEGER_DIGITS`] decimal digits in the numerator magnitude and in the
    /// denominator. Serialization is only closed under arithmetic when this holds, so any
    /// engine-DERIVED value must be checked before it is emitted; a value that fails would
    /// serialize into a document the crate's own parser refuses.
    pub fn is_encodable(&self) -> bool {
        let numerator_digits = self.0.numer().magnitude().to_string().len();
        let denominator_digits = self.0.denom().magnitude().to_string().len();
        numerator_digits <= MAX_RATIONAL_INTEGER_DIGITS
            && denominator_digits <= MAX_RATIONAL_INTEGER_DIGITS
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

    pub fn sum<'a>(values: impl IntoIterator<Item = &'a Rational>) -> Self {
        values
            .into_iter()
            .fold(Self::zero(), |total, value| &total + value)
    }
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

impl Div<&Rational> for &Rational {
    type Output = Rational;

    fn div(self, rhs: &Rational) -> Self::Output {
        Rational(&self.0 / &rhs.0)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{MAX_RATIONAL_ENCODED_LEN, MAX_RATIONAL_INTEGER_DIGITS, Rational};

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
}
