use std::{
    fmt,
    ops::{Add, Div, Mul, Sub},
    str::FromStr,
};

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Rational(BigRational);

impl Rational {
    pub fn zero() -> Self {
        Self(BigRational::zero())
    }

    pub fn one() -> Self {
        Self(BigRational::one())
    }

    pub fn new(numerator: i64, denominator: i64) -> Self {
        assert_ne!(denominator, 0, "rational denominator must be nonzero");
        Self(BigRational::new(numerator.into(), denominator.into()))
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
        let (numerator, denominator) = match value.split_once('/') {
            Some((numerator, denominator)) => (numerator, denominator),
            None => (value, "1"),
        };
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
    use super::Rational;

    #[test]
    fn canonicalizes_and_round_trips() {
        let value: Rational = "6/8".parse().unwrap();
        assert_eq!(value.to_string(), "3/4");
        assert_eq!(serde_json::to_string(&value).unwrap(), "\"3/4\"");
        assert_eq!(serde_json::from_str::<Rational>("\"3/4\"").unwrap(), value);
    }
}
