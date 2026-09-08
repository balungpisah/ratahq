//! Shared builders for `ratahq-service` integration tests.
//!
//! These helpers are intentionally parameterized: the per-file `quota()`
//! fixtures differ on purpose (different profile names and ceilings), so a
//! single `quota()` would silently unify semantics that tests mean to keep
//! distinct. Use [`quota_with`] when adding new fixtures.

#![allow(clippy::unwrap_used)]
// Each integration-test target compiles this module separately and uses a
// subset of the helpers; unused helpers in any one target are expected.
#![allow(dead_code)]

use ed25519_dalek::SigningKey;
use ratahq_tenancy::domain::{QuotaClass, QuotaProfileId};
use ratahq_tenancy::record::{QuotaProfile, QuotaProfileWire};

/// Deterministic signing key from a single repeated seed byte.
#[must_use]
pub fn signing_key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

/// Quota profile with every class set to `ceiling`.
///
/// # Panics
///
/// Panics only when the profile name is rejected by the domain constructor;
/// test fixtures pass literal valid names.
#[must_use]
pub fn quota_with(profile: &str, ceiling: u64) -> QuotaProfile {
    QuotaProfile::new(QuotaProfileWire {
        profile: QuotaProfileId::new(profile).unwrap(),
        ceilings: QuotaClass::ALL
            .into_iter()
            .map(|class| (class, ceiling))
            .collect(),
    })
    .unwrap()
}
