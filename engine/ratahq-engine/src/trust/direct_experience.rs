//! Direct-experience transition for borrowed cross-application trust (Founding Law 8).
//!
//! *"Borrowed trust is a prior, not a verdict; relevant direct experience in the new setting
//! should increasingly replace it."*
//!
//! All arithmetic is exact [`Rational`]: no floating-point numbers, no silent clamping of
//! invalid policies, and deterministic evaluation across platforms.

use serde::{Deserialize, Serialize};

use crate::{error::TrustError, rational::Rational};

/// Policy controlling how borrowed cross-application trust yields as local direct experience
/// accumulates in the target area.
///
/// The effective cross-application mapping factor is:
///
/// `factor(m) = base_borrowed_factor * half_saturation_mass / (half_saturation_mass + m)`
///
/// where `m >= 0` is the subject's accumulated local direct evidence mass in the target area.
///
/// - At `m = 0`, `factor(0) = base_borrowed_factor` (default `1/2`).
/// - At `m = half_saturation_mass`, `factor(H) = base_borrowed_factor / 2` (default `1/4`).
/// - As `m -> infinity`, `factor(m)` strictly decreases toward `0` and never becomes negative.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DirectExperiencePolicy {
    /// Initial cross-application mapping factor when local direct evidence mass is zero.
    /// Must satisfy `0 < base_borrowed_factor <= 1`.
    pub base_borrowed_factor: Rational,
    /// Local direct evidence mass at which the borrowed factor falls to half of
    /// `base_borrowed_factor`. Must satisfy `half_saturation_mass > 0`.
    pub half_saturation_mass: Rational,
}

impl Default for DirectExperiencePolicy {
    fn default() -> Self {
        Self {
            base_borrowed_factor: Rational::new(1, 2),
            half_saturation_mass: Rational::from_integer(2),
        }
    }
}

impl DirectExperiencePolicy {
    /// Validates and constructs a [`DirectExperiencePolicy`].
    pub fn new(
        base_borrowed_factor: Rational,
        half_saturation_mass: Rational,
    ) -> Result<Self, TrustError> {
        let policy = Self {
            base_borrowed_factor,
            half_saturation_mass,
        };
        policy.validate()?;
        Ok(policy)
    }

    /// Verifies `0 < base_borrowed_factor <= 1` and `half_saturation_mass > 0`.
    pub fn validate(&self) -> Result<(), TrustError> {
        if self.base_borrowed_factor <= Rational::zero()
            || self.base_borrowed_factor > Rational::one()
        {
            return Err(TrustError::ParameterSet {
                reason: format!(
                    "base_borrowed_factor {} is outside (0, 1]",
                    self.base_borrowed_factor
                ),
            });
        }
        if self.half_saturation_mass <= Rational::zero() {
            return Err(TrustError::ParameterSet {
                reason: format!(
                    "half_saturation_mass {} must be positive",
                    self.half_saturation_mass
                ),
            });
        }
        Ok(())
    }
}

/// Computes the exact cross-application mapping factor for a subject with `local_direct_mass`
/// in the target area under `policy`.
///
/// Formula:
/// `base_borrowed_factor * half_saturation_mass / (half_saturation_mass + max(0, local_direct_mass))`
///
/// Properties for any valid [`DirectExperiencePolicy`]:
/// - `local_direct_mass == 0` yields `base_borrowed_factor`.
/// - `local_direct_mass == half_saturation_mass` yields `base_borrowed_factor / 2`.
/// - Strictly monotonically decreasing for `local_direct_mass >= 0`.
/// - Always in `[0, base_borrowed_factor]` and never negative.
pub fn borrowed_trust_factor(
    policy: &DirectExperiencePolicy,
    local_direct_mass: &Rational,
) -> Rational {
    if policy.base_borrowed_factor <= Rational::zero()
        || policy.half_saturation_mass <= Rational::zero()
    {
        return Rational::zero();
    }
    let base = policy.base_borrowed_factor.min_ref(&Rational::one());
    let mass = if local_direct_mass.is_negative() {
        Rational::zero()
    } else {
        local_direct_mass.clone()
    };
    let numerator = &base * &policy.half_saturation_mass;
    let denominator = &policy.half_saturation_mass + &mass;
    numerator
        .checked_div(&denominator)
        .unwrap_or_else(Rational::zero)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn default_policy_matches_founding_law_defaults_and_validates() {
        let policy = DirectExperiencePolicy::default();
        assert_eq!(policy.base_borrowed_factor, Rational::new(1, 2));
        assert_eq!(policy.half_saturation_mass, Rational::from_integer(2));
        assert!(policy.validate().is_ok());
    }

    #[test]
    fn validation_refuses_out_of_bounds_policies() {
        assert!(
            DirectExperiencePolicy::new(Rational::zero(), Rational::from_integer(2)).is_err(),
            "zero base_borrowed_factor must be refused"
        );
        assert!(
            DirectExperiencePolicy::new(Rational::new(-1, 4), Rational::from_integer(2)).is_err(),
            "negative base_borrowed_factor must be refused"
        );
        assert!(
            DirectExperiencePolicy::new(Rational::new(3, 2), Rational::from_integer(2)).is_err(),
            "base_borrowed_factor > 1 must be refused"
        );
        assert!(
            DirectExperiencePolicy::new(Rational::new(1, 2), Rational::zero()).is_err(),
            "zero half_saturation_mass must be refused"
        );
        assert!(
            DirectExperiencePolicy::new(Rational::new(1, 2), Rational::from_integer(-1)).is_err(),
            "negative half_saturation_mass must be refused"
        );
        assert!(
            DirectExperiencePolicy::new(Rational::one(), Rational::new(1, 4)).is_ok(),
            "boundary base_borrowed_factor = 1 with positive half_saturation_mass is valid"
        );
    }

    #[test]
    fn borrowed_trust_factor_exact_values_and_monotonic_decay() {
        let policy = DirectExperiencePolicy::default();
        let f0 = borrowed_trust_factor(&policy, &Rational::zero());
        let f1 = borrowed_trust_factor(&policy, &Rational::one());
        let f2 = borrowed_trust_factor(&policy, &Rational::from_integer(2));
        let f6 = borrowed_trust_factor(&policy, &Rational::from_integer(6));
        let f8 = borrowed_trust_factor(&policy, &Rational::from_integer(8));
        let f18 = borrowed_trust_factor(&policy, &Rational::from_integer(18));

        assert_eq!(f0, Rational::new(1, 2));
        assert_eq!(f1, Rational::new(1, 3));
        assert_eq!(f2, Rational::new(1, 4));
        assert_eq!(f6, Rational::new(1, 8));
        assert_eq!(f8, Rational::new(1, 10));
        assert_eq!(f18, Rational::new(1, 20));

        let curve = [f0, f1, f2, f6, f8, f18];
        for pair in curve.windows(2) {
            assert!(
                pair[0] > pair[1],
                "borrowed factor must strictly decrease: {} vs {}",
                pair[0],
                pair[1]
            );
            assert!(pair[1] > Rational::zero());
            assert!(pair[0] <= policy.base_borrowed_factor);
        }
    }

    #[test]
    fn negative_local_mass_clamps_to_zero_and_never_exceeds_base() {
        let policy = DirectExperiencePolicy::default();
        let neg = borrowed_trust_factor(&policy, &Rational::from_integer(-5));
        assert_eq!(neg, policy.base_borrowed_factor);
    }

    #[test]
    fn invalid_manual_policy_fails_safe_without_panicking() {
        let zero_half = DirectExperiencePolicy {
            base_borrowed_factor: Rational::new(1, 2),
            half_saturation_mass: Rational::zero(),
        };
        assert_eq!(
            borrowed_trust_factor(&zero_half, &Rational::zero()),
            Rational::zero()
        );
        let huge_base = DirectExperiencePolicy {
            base_borrowed_factor: Rational::from_integer(5),
            half_saturation_mass: Rational::from_integer(2),
        };
        assert_eq!(
            borrowed_trust_factor(&huge_base, &Rational::zero()),
            Rational::one()
        );
    }
}
