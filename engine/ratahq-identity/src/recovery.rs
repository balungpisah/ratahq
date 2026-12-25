//! Pre-enrolled recovery codes and recovery attempts
//! (`docs/plans/end-person-authentication.md` §6, P4).
//!
//! A set holds [`RECOVERY_CODES_PER_SET`] codes, each `rc1_<lookup>_<secret>`: a 128-bit lookup
//! and a 128-bit secret from the caller's operating-system CSPRNG (this crate generates no
//! randomness), shown once. At rest the register keeps only `lookup -> keyed verifier`, an
//! HMAC-SHA-256 under the register's custody-held handle-derivation key in the
//! `recovery-code-verifier` domain, so a copy of the store yields no usable code and no offline
//! guess is checkable without that key. Using any code consumes the whole set; re-enrolling
//! replaces it.
//!
//! A recovery attempt records the quarantine a begun recovery must sit out, whether it was
//! contested, and which adjudicators are conflicted from completing it.

use std::collections::BTreeMap;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};

use crate::{
    domain::{ActorRef, HandleDerivationKey, MembershipId},
    person::ControlState,
};

/// Codes in one enrolled set.
pub const RECOVERY_CODES_PER_SET: usize = 10;
/// How long a begun recovery waits before an adjudicator may complete it (plan §6: 72 h,
/// configurable but never zero in production; not configurable in this build).
pub const RECOVERY_QUARANTINE_SECONDS: u64 = 72 * 60 * 60;
const CODE_PREFIX: &str = "rc1_";
const VERIFIER_DOMAIN: &str = "ratahq:identity:recovery-code-verifier:v1";
const ENCODED_PART: usize = 22;

/// A freshly generated set of recovery codes: 16 lookup bytes and 16 secret bytes per code.
/// Not `Clone`, not `Serialize`; redacted `Debug`.
pub struct RecoveryCodeMaterial(Vec<[u8; 32]>);

impl RecoveryCodeMaterial {
    /// Take [`RECOVERY_CODES_PER_SET`] × 32 bytes from the caller's CSPRNG. `None` when the
    /// count is wrong or two lookups collide.
    pub fn from_csprng_bytes(codes: Vec<[u8; 32]>) -> Option<Self> {
        if codes.len() != RECOVERY_CODES_PER_SET {
            return None;
        }
        let mut lookups: Vec<&[u8]> = codes.iter().map(|code| &code[..16]).collect();
        lookups.sort_unstable();
        lookups.dedup();
        (lookups.len() == RECOVERY_CODES_PER_SET).then_some(Self(codes))
    }

    /// The one-time display forms.
    pub fn expose_once(&self) -> Vec<String> {
        self.0
            .iter()
            .map(|code| {
                format!(
                    "{CODE_PREFIX}{}_{}",
                    URL_SAFE_NO_PAD.encode(&code[..16]),
                    URL_SAFE_NO_PAD.encode(&code[16..])
                )
            })
            .collect()
    }

    /// `lookup -> keyed verifier` for every code.
    pub(crate) fn verifiers(&self, key: &HandleDerivationKey) -> BTreeMap<String, String> {
        self.0
            .iter()
            .map(|code| {
                let lookup = URL_SAFE_NO_PAD.encode(&code[..16]);
                let verifier = keyed_verifier(key, &lookup, &code[16..]);
                (lookup, verifier)
            })
            .collect()
    }
}

impl std::fmt::Debug for RecoveryCodeMaterial {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("RecoveryCodeMaterial(<redacted>)")
    }
}

pub(crate) fn keyed_verifier(key: &HandleDerivationKey, lookup: &str, secret: &[u8]) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key.as_str().as_bytes());
    let mut message = Vec::with_capacity(VERIFIER_DOMAIN.len() + lookup.len() + secret.len() + 2);
    message.extend_from_slice(VERIFIER_DOMAIN.as_bytes());
    message.push(0);
    message.extend_from_slice(lookup.as_bytes());
    message.push(0);
    message.extend_from_slice(secret);
    hex::encode(ring::hmac::sign(&key, &message))
}

/// A presented code split into its lookup and secret, or `None` when it is not one this crate
/// issues.
pub(crate) fn parse_presented(presented: &str) -> Option<(String, [u8; 16])> {
    let rest = presented.strip_prefix(CODE_PREFIX)?;
    // Fixed positions: the base64url alphabet itself contains `_`, so the separator is found
    // by length, never by searching.
    if rest.len() != 2 * ENCODED_PART + 1 || rest.as_bytes()[ENCODED_PART] != b'_' {
        return None;
    }
    let (lookup, secret) = (&rest[..ENCODED_PART], &rest[ENCODED_PART + 1..]);
    let lookup_bytes: [u8; 16] = URL_SAFE_NO_PAD.decode(lookup).ok()?.try_into().ok()?;
    let secret: [u8; 16] = URL_SAFE_NO_PAD.decode(secret).ok()?.try_into().ok()?;
    // Canonical encoding only: the re-encoded lookup must be exactly the presented one.
    (URL_SAFE_NO_PAD.encode(lookup_bytes) == lookup).then(|| (lookup.to_owned(), secret))
}

/// The enrolled set of one membership: lookups and keyed verifiers only.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryCodeSet {
    pub membership: MembershipId,
    pub generation: u64,
    pub issued_at: u64,
    pub verifiers: BTreeMap<String, String>,
    /// The sign-in whose session enrolled the set. Absent on rows from before it was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) added_through: Option<crate::domain::BindingId>,
}

/// A begun recovery of one person: by a recovery code, or as a return of their account.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryAttempt {
    pub begun_at: u64,
    /// The control state the begin replaced; a contest restores it.
    pub prior_control: ControlState,
    /// Set on a recovery by code only: a stopped return leaves no attempt.
    pub contested_at: Option<u64>,
    /// The sign-in that contested it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) contested_through: Option<crate::domain::BindingId>,
    /// Adjudicators who may not complete this attempt: whoever recorded the compromise it
    /// answers (no investigate-and-approve).
    pub conflicted_adjudicators: Vec<ActorRef>,
    pub basis: RecoveryBasis,
}

/// What a recovery rests on, and so who can complete it: an adjudicator completes one begun by
/// a code, and nobody but the returning person completes a return.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "kebab-case")]
pub enum RecoveryBasis {
    Code {
        /// The membership whose code began it.
        membership: MembershipId,
        quarantine_until: u64,
        /// The sign-in the code set that began it was enrolled through, as that set recorded it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        added_through: Option<crate::domain::BindingId>,
    },
    Return(crate::account_return::OpenReturn),
}

impl RecoveryAttempt {
    /// The membership whose code began it and the end of its quarantine; `None` for a return.
    pub(crate) fn code(&self) -> Option<(&MembershipId, u64)> {
        match &self.basis {
            RecoveryBasis::Code {
                membership,
                quarantine_until,
                ..
            } => Some((membership, *quarantine_until)),
            RecoveryBasis::Return(_) => None,
        }
    }

    pub(crate) fn added_through(&self) -> Option<&crate::domain::BindingId> {
        match &self.basis {
            RecoveryBasis::Code { added_through, .. } => added_through.as_ref(),
            RecoveryBasis::Return(_) => None,
        }
    }
}

/// What a person's own session may learn about a pending attempt.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct RecoveryStatus {
    pub quarantine_until: u64,
    pub contested: bool,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn material(seed: u8) -> RecoveryCodeMaterial {
        RecoveryCodeMaterial::from_csprng_bytes(
            (0..RECOVERY_CODES_PER_SET)
                .map(|index| [seed.wrapping_add(index as u8); 32])
                .collect(),
        )
        .unwrap()
    }

    #[test]
    fn codes_round_trip_to_their_keyed_verifier_and_nothing_else_parses() {
        let key = HandleDerivationKey::new("operator-handle-key").unwrap();
        let other_key = HandleDerivationKey::new("another-handle-key").unwrap();
        let set = material(3);
        let shown = set.expose_once();
        let verifiers = set.verifiers(&key);
        assert_eq!(shown.len(), RECOVERY_CODES_PER_SET);
        for code in &shown {
            let (lookup, secret) = parse_presented(code).unwrap();
            assert_eq!(verifiers[&lookup], keyed_verifier(&key, &lookup, &secret));
            assert_ne!(
                verifiers[&lookup],
                keyed_verifier(&other_key, &lookup, &secret)
            );
            // The verifier is not the secret, nor derivable from it without the key.
            assert!(!verifiers[&lookup].contains(&code[27..]));
        }
        // Lookups and secrets containing `_` (part of the base64url alphabet) still parse.
        let underscored = RecoveryCodeMaterial::from_csprng_bytes(
            (0..RECOVERY_CODES_PER_SET)
                .map(|index| {
                    let mut code = [0xff_u8; 32];
                    code[0] = index as u8;
                    code
                })
                .collect(),
        )
        .unwrap();
        for code in underscored.expose_once() {
            assert!(code[4..].matches('_').count() > 1, "{code}");
            assert!(parse_presented(&code).is_some(), "{code}");
        }
        for bad in [
            "",
            "rc1_",
            "rc2_AAAA_BBBB",
            &shown[0][..shown[0].len() - 1],
            &format!("{}A", shown[0]),
        ] {
            assert_eq!(parse_presented(bad), None, "{bad}");
        }
        assert!(!format!("{set:?}").contains(&shown[0][4..]));
        // Wrong count or colliding lookups refuse.
        assert!(RecoveryCodeMaterial::from_csprng_bytes(vec![[1; 32]; 9]).is_none());
        assert!(RecoveryCodeMaterial::from_csprng_bytes(vec![[1; 32]; 10]).is_none());
    }
}
