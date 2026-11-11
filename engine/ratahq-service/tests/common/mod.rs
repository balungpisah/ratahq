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

/// Serves a presented authority view through the paged start-up reads, in the view's own
/// order, as a store that returns exactly those rows would. A read with no cursor starts the
/// kind over; each later read continues where the previous one stopped, so a view whose rows
/// are out of order or repeated reaches the loader exactly as presented. Every page carries
/// the view's head revision.
#[derive(Debug, Default)]
pub struct PresentedPages {
    entities: usize,
    tokens: usize,
}

impl PresentedPages {
    pub fn entities(
        &mut self,
        view: &ratahq_store::AuthoritySnapshot,
        first: bool,
        limit: usize,
    ) -> ratahq_store::AuthorityEntityPage {
        if first {
            self.entities = 0;
        }
        let start = self.entities.min(view.entities.len());
        let end = start.saturating_add(limit).min(view.entities.len());
        self.entities = end;
        ratahq_store::AuthorityEntityPage {
            rows: view.entities[start..end].to_vec(),
            revision: view.head.as_ref().map(|head| head.revision),
        }
    }

    pub fn tokens(
        &mut self,
        view: &ratahq_store::AuthoritySnapshot,
        first: bool,
        limit: usize,
    ) -> ratahq_store::AuthorityTokenPage {
        if first {
            self.tokens = 0;
        }
        let start = self.tokens.min(view.tokens.len());
        let end = start.saturating_add(limit).min(view.tokens.len());
        self.tokens = end;
        ratahq_store::AuthorityTokenPage {
            rows: view.tokens[start..end].to_vec(),
            revision: view.head.as_ref().map(|head| head.revision),
        }
    }
}
