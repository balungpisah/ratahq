#![allow(clippy::unwrap_used)]

use super::*;
use crate::trust::number::Interval64;

#[test]
fn powers_are_exact_for_rationals_and_enclosing_for_intervals() {
    let base = Rational::new(9, 10);
    let mut expected = Rational::one();
    for exponent in 0..40_u64 {
        assert_eq!(power(&base, exponent).unwrap(), expected, "{exponent}");
        let interval = power(&Interval64::from_rational(&base).unwrap(), exponent).unwrap();
        assert!(interval.contains(&expected), "{exponent}");
        expected = &expected * &base;
    }
    // A large exponent underflows to an enclosure touching 0 rather than refusing.
    let tiny = power(&Interval64::from_rational(&base).unwrap(), 1 << 40).unwrap();
    assert_eq!(tiny.lower(), Rational::zero());
    assert!(tiny.upper() < Rational::new(1, 1_000_000));
}
