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
use serde::Serialize;

use crate::{
    capability::RoleCapability,
    domain::{ApplicationId, BindingId, MembershipId},
};

/// The session class a capability was minted for (plan §5).
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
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
