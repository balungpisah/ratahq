//! Single-use first-binding invitations (`docs/plans/end-person-authentication.md`,
//! decision 1, P2).
//!
//! Operator provisioning issues one invitation per provisioned membership; the application
//! delivers it to the person. Redeeming it together with a fresh verified IdP login links that
//! login's principal into exactly the invited membership. The secret is 256 bits from the
//! caller's CSPRNG (this crate generates no randomness), shown once as `inv1_<base64url>`, and
//! stored only as a domain-separated SHA-256 verifier. A 256-bit uniformly random secret makes
//! the verifier preimage-infeasible, so possession of the store yields no usable invitation.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::domain::{ApplicationId, MembershipId};

/// Invitation lifetime.
pub const INVITATION_TTL_SECONDS: u64 = 24 * 60 * 60;
/// Upper bound on outstanding invitations held by one register.
pub const MAX_OUTSTANDING_INVITATIONS: usize = 65_536;
const INVITATION_PREFIX: &str = "inv1_";
const INVITATION_VERIFIER_DOMAIN: &str = "ratahq:identity:invitation:v1";

/// A freshly generated invitation secret. Not `Clone`, not `Serialize`; redacted `Debug`.
pub struct InvitationSecret([u8; 32]);

impl InvitationSecret {
    /// Take 32 bytes from the caller's operating-system CSPRNG.
    pub fn from_csprng_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The one-time display form handed to the application.
    pub fn expose_once(&self) -> String {
        format!("{INVITATION_PREFIX}{}", URL_SAFE_NO_PAD.encode(self.0))
    }

    pub(crate) fn verifier(&self) -> String {
        verifier_of(&self.0)
    }
}

impl std::fmt::Debug for InvitationSecret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("InvitationSecret(<redacted>)")
    }
}

fn verifier_of(secret: &[u8; 32]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(INVITATION_VERIFIER_DOMAIN.as_bytes());
    hasher.update([0_u8]);
    hasher.update(secret);
    hex::encode(hasher.finalize())
}

/// The verifier of a presented invitation, or `None` when it is not one this crate issues.
pub fn presented_verifier(presented: &str) -> Option<String> {
    let encoded = presented.strip_prefix(INVITATION_PREFIX)?;
    if encoded.len() != 43 {
        return None;
    }
    let bytes: [u8; 32] = URL_SAFE_NO_PAD.decode(encoded).ok()?.try_into().ok()?;
    Some(verifier_of(&bytes))
}

/// One outstanding invitation, filed under its verifier.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InvitationRecord {
    pub membership: MembershipId,
    pub application: ApplicationId,
    pub issued_at: u64,
    pub expires_at: u64,
}

/// What a redemption bound.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct InvitationRedemption {
    pub membership: MembershipId,
    pub application: ApplicationId,
    pub binding: crate::domain::BindingId,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_display_form_round_trips_to_the_same_verifier_and_nothing_else_parses() {
        let secret = InvitationSecret::from_csprng_bytes([7_u8; 32]);
        let shown = secret.expose_once();
        assert!(shown.starts_with("inv1_"));
        assert_eq!(presented_verifier(&shown), Some(secret.verifier()));
        assert_ne!(
            presented_verifier(&InvitationSecret::from_csprng_bytes([8_u8; 32]).expose_once()),
            Some(secret.verifier())
        );
        for bad in [
            "",
            "inv1_",
            "inv2_AAAA",
            &shown[..shown.len() - 1],
            &format!("{shown}A"),
        ] {
            assert_eq!(presented_verifier(bad), None, "{bad}");
        }
        assert!(!format!("{secret:?}").contains(&shown[5..]));
    }
}
