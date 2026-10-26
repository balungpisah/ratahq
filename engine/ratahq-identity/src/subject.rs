//! Subject-bound capability: the only authority for person-mediated identity commands.
//!
//! `docs/plans/end-person-authentication.md` §1. A [`SubjectCapability`] names exactly one
//! canonical subject and, for relation commands, exactly one membership and binding, with the
//! epochs current when it was minted. It has no public constructor, no `Deserialize` and no
//! `Clone`. The register mints it only from an [`crate::domain::AuthenticatedPrincipal`] that
//! a verified provider login produced ([`crate::register::IdentityRegister::subject_capability`]);
//! the subject is resolved by the register from the principal's reserved binding, never named
//! by the caller. Every subject command refuses with
//! [`crate::error::IdentityError::SubjectMismatch`] when its arguments name another person,
//! membership or binding, or when an epoch has moved since minting.
//!
//! What this does not establish: freshness for step-up. The capability records
//! `authenticated_at`; enforcing a step-up bound per action is P3 of the plan.

use ratahq_engine::SubjectId;
use serde::{Deserialize, Serialize};

use crate::{
    capability::RoleCapability,
    domain::{ApplicationId, BindingId, MembershipId},
};

/// What a durable subject session stores to re-derive its capability at every use
/// (`docs/plans/end-person-authentication.md` §3, P2).
///
/// The fields are readable and it round-trips through serde so a session store can persist
/// it, but it is tamper-evident: `tag` is an HMAC-SHA-256 under the register's custody-held
/// handle-derivation key over every other field. Only
/// [`crate::register::IdentityRegister::session_anchor`] produces one, and
/// [`crate::register::IdentityRegister::capability_from_anchor`] refuses a tag that does not
/// verify, so a store row edited or forged without that key mints nothing. Every use also
/// revalidates the binding, membership and person against current state; any epoch change
/// refuses.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectSessionAnchor {
    pub subject: SubjectId,
    pub application: ApplicationId,
    pub membership: MembershipId,
    pub binding: BindingId,
    pub person_epoch: u64,
    pub membership_epoch: u64,
    pub binding_epoch: u64,
    pub class: SubjectSessionClass,
    pub authenticated_at: u64,
    pub tag: String,
}

impl SubjectSessionAnchor {
    /// The exact bytes the tag covers.
    pub(crate) fn signing_message(&self) -> Vec<u8> {
        let fields = [
            "ratahq:identity:subject-session-anchor:v1",
            self.subject.as_str(),
            self.application.as_str(),
            self.membership.as_str(),
            self.binding.as_str(),
            &self.person_epoch.to_string(),
            &self.membership_epoch.to_string(),
            &self.binding_epoch.to_string(),
            self.class.as_token(),
            &self.authenticated_at.to_string(),
        ];
        let mut message = Vec::new();
        for field in fields {
            message.extend_from_slice(&(field.len() as u64).to_be_bytes());
            message.extend_from_slice(field.as_bytes());
        }
        message
    }
}

/// The session class a capability was minted for (plan §5).
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SubjectSessionClass {
    /// Person control current and the membership `active`, `provisional` or `restricted`.
    Ordinary,
    /// The membership is `leaving` after the holder's own leave; permits only closing it.
    Departure,
    /// Suspended, compromised or recovery-held control. Mintable only from a recovery-code
    /// origin (plan P4); no production mint exists yet.
    RightsRecovery,
}

impl SubjectSessionClass {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Ordinary => "ordinary",
            Self::Departure => "departure",
            Self::RightsRecovery => "rights-recovery",
        }
    }
}

/// The one relation a capability was minted through.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct SubjectRelation {
    pub(crate) application: ApplicationId,
    pub(crate) membership: MembershipId,
    /// The binding the login resolved through. `None` only for a departure capability, whose
    /// bindings the leave itself revoked.
    pub(crate) binding: Option<BindingId>,
    pub(crate) membership_epoch: u64,
}

/// Proof that the holder authenticated as one exact subject.
///
/// Not `Clone`, not `Deserialize`, no public constructor. The inner role capability is
/// private, so the subject-controller role it carries cannot be extracted and presented to a
/// role-gated command for a different subject.
#[derive(Debug)]
pub struct SubjectCapability {
    pub(crate) role: RoleCapability,
    pub(crate) subject: SubjectId,
    pub(crate) person_epoch: u64,
    pub(crate) relation: Option<SubjectRelation>,
    pub(crate) class: SubjectSessionClass,
    pub(crate) authenticated_at: u64,
}

impl SubjectCapability {
    /// The canonical subject. Internal to the owning service; never sent to an application.
    pub fn subject(&self) -> &SubjectId {
        &self.subject
    }

    pub fn class(&self) -> SubjectSessionClass {
        self.class
    }

    /// When the provider authenticated the holder (`auth_time`, or `iat` when absent).
    pub fn authenticated_at(&self) -> u64 {
        self.authenticated_at
    }

    pub fn application(&self) -> Option<&ApplicationId> {
        self.relation.as_ref().map(|relation| &relation.application)
    }

    pub fn membership(&self) -> Option<&MembershipId> {
        self.relation.as_ref().map(|relation| &relation.membership)
    }
}
