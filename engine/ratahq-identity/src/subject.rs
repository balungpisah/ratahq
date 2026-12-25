//! Subject-bound capability: the only authority for person-mediated identity commands.
//!
//! `docs/plans/end-person-authentication.md` §1. A [`SubjectCapability`] names exactly one
//! canonical subject and, for relation commands, exactly one membership and binding, with the
//! epochs current when it was minted. It has no public constructor, no `Deserialize` and no
//! `Clone`. The register mints it only from an [`crate::domain::AuthenticatedPrincipal`] that
//! a verified provider login produced ([`crate::register::IdentityRegister::login_session_capability`]);
//! the subject is resolved by the register from the principal's reserved binding, never named
//! by the caller. Every subject command refuses with
//! [`crate::error::IdentityError::SubjectMismatch`] when its arguments name another person,
//! membership or binding, or when an epoch has moved since minting.
//!
//! Step-up (plan §4, P3): leave, close-departure, link and unlink additionally need a
//! step-up proof for exactly that action, minted only from a `purpose=step-up` login whose
//! `auth_time` is present, no earlier than the step-up transaction's start, and no older than
//! [`STEP_UP_MAX_AGE_SECONDS`] at use. A plain session refresh never carries one.

use ratahq_engine::SubjectId;
use serde::{Deserialize, Serialize};

use crate::{
    capability::RoleCapability,
    domain::{ApplicationId, BindingId, MembershipId},
    provider_route::SignInRoute,
};

/// How long a step-up stays usable after the provider authenticated the holder.
pub const STEP_UP_MAX_AGE_SECONDS: u64 = 300;

/// The one action a step-up was performed for. Close-departure is the second half of leave
/// and is covered by a `Leave` step-up.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StepUpAction {
    Leave,
    /// Link another sign-in method to the session's membership.
    Link,
    /// Link one application's account to the person. The step-up names the account.
    LinkAccount,
    /// Unlink one application's account from the person. The step-up names the account.
    UnlinkAccount,
    /// See the record of one linked account. The step-up names the account.
    OpenAccount,
    Unlink,
    /// Enrol (or replace) the membership's recovery codes (plan §6).
    RecoveryCodes,
    /// Add a passkey to the RataHQ account.
    AddPasskey,
    /// Ask for a passkey to be removed.
    RemovePasskey,
    /// Cancel a removal that has not taken effect.
    CancelPasskeyRemoval,
    /// Create one presentation grant on the session's membership.
    CreateGrant,
}

impl StepUpAction {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Leave => "leave",
            Self::Link => "link",
            Self::LinkAccount => "link-account",
            Self::UnlinkAccount => "unlink-account",
            Self::OpenAccount => "open-account",
            Self::Unlink => "unlink",
            Self::RecoveryCodes => "recovery-codes",
            Self::AddPasskey => "add-passkey",
            Self::RemovePasskey => "remove-passkey",
            Self::CancelPasskeyRemoval => "cancel-passkey-removal",
            Self::CreateGrant => "create-grant",
        }
    }

    pub fn from_token(token: &str) -> Option<Self> {
        match token {
            "leave" => Some(Self::Leave),
            "link" => Some(Self::Link),
            "link-account" => Some(Self::LinkAccount),
            "unlink-account" => Some(Self::UnlinkAccount),
            "open-account" => Some(Self::OpenAccount),
            "unlink" => Some(Self::Unlink),
            "recovery-codes" => Some(Self::RecoveryCodes),
            "add-passkey" => Some(Self::AddPasskey),
            "remove-passkey" => Some(Self::RemovePasskey),
            "cancel-passkey-removal" => Some(Self::CancelPasskeyRemoval),
            "create-grant" => Some(Self::CreateGrant),
            _ => None,
        }
    }
}

/// A completed step-up recorded in a session anchor: the action, and when and with what the
/// person confirmed it.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StepUp {
    pub action: StepUpAction,
    /// The provider's `auth_time`, or when the passkey was used.
    pub authenticated_at: u64,
    /// The number of the passkey used; absent for a provider sign-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passkey: Option<u64>,
    /// The number of the account that the step-up concerns, where that is not the account the
    /// session signed in to. It confirms nothing for any other one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<u64>,
}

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
    /// The binding the session resolved through; `None` only for a recovery-code session,
    /// which began without any provider account.
    pub binding: Option<BindingId>,
    pub person_epoch: u64,
    pub membership_epoch: u64,
    pub binding_epoch: u64,
    pub class: SubjectSessionClass,
    pub authenticated_at: u64,
    /// The last completed step-up of this session, if any. Covered by `tag`.
    #[serde(default)]
    pub step_up: Option<StepUp>,
    /// The session began from a recovery code (plan P4), not a provider login.
    #[serde(default)]
    pub recovery_code: bool,
    /// The provider route the session's login was verified by. Covered by `tag`. Absent for a
    /// recovery-code session and for a session stored before routes were recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in_route: Option<SignInRoute>,
    pub tag: String,
}

impl SubjectSessionAnchor {
    /// The exact bytes the tag covers.
    pub(crate) fn signing_message(&self) -> Vec<u8> {
        let (step_up_action, step_up_at) = match self.step_up {
            Some(step_up) => (
                step_up.action.as_token(),
                step_up.authenticated_at.to_string(),
            ),
            None => ("-", "-".to_owned()),
        };
        let fields = [
            "ratahq:identity:subject-session-anchor:v2",
            self.subject.as_str(),
            self.application.as_str(),
            self.membership.as_str(),
            self.binding.as_ref().map_or("-", BindingId::as_str),
            &self.person_epoch.to_string(),
            &self.membership_epoch.to_string(),
            &self.binding_epoch.to_string(),
            self.class.as_token(),
            &self.authenticated_at.to_string(),
            step_up_action,
            &step_up_at,
        ];
        let mut message = Vec::new();
        // A recovery-code origin, a recorded route, and the passkey behind a step-up and the
        // account it names are covered too, each behind its own label; an anchor with none of them keeps its v2 bytes.
        let mut fields = fields.to_vec();
        if self.recovery_code {
            fields.push("recovery-code");
        }
        if let Some(used) = &self.sign_in_route {
            fields.extend(["sign-in-route", used.route.as_str(), used.scope.as_token()]);
        }
        let passkey = self
            .step_up
            .and_then(|step_up| step_up.passkey)
            .map(|ordinal| ordinal.to_string());
        if let Some(ordinal) = &passkey {
            fields.extend(["passkey", ordinal]);
        }
        let account = self
            .step_up
            .and_then(|step_up| step_up.account)
            .map(|ordinal| ordinal.to_string());
        if let Some(ordinal) = &account {
            fields.extend(["account", ordinal]);
        }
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
    /// Read-only rights class (plan §5): the login resolved through an active binding, but the
    /// membership is suspended, or person control is recovery-held, or an uncertainty case is
    /// open (never compromised control: that reaches this class only from a recovery code). It reads the person's own record and logs out; it performs
    /// no step-up action. A recovery-code origin (plan P4) is the other mint, and only that
    /// origin may begin recovery.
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

/// Where a capability's authentication came from. Only a recovery-code origin (plan P4),
/// minted by [`crate::register::IdentityRegister::begin_recovery_with_code`], may begin
/// recovery.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SubjectOrigin {
    ProviderLogin,
    /// A verified recovery code of the person's own membership (plan §6).
    RecoveryCode,
    #[cfg(any(test, feature = "test-support"))]
    TestSupport,
}

/// The step-up a capability carries, checked fresh at mint against `now`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StepUpProof {
    None,
    Fresh(StepUp),
    /// The single-use first-binding invitation redemption (owner decision 1): the redeemed
    /// invitation plus its fresh login is the consent ceremony for exactly that one link.
    InvitationRedemption,
    /// Test-support capabilities satisfy every step-up so pre-P3 command tests keep
    /// exercising the commands themselves.
    #[cfg(any(test, feature = "test-support"))]
    TestSupport,
}

impl StepUpProof {
    pub(crate) fn permits(self, action: StepUpAction) -> bool {
        match self {
            Self::None => false,
            Self::Fresh(step_up) => step_up.action == action,
            Self::InvitationRedemption => action == StepUpAction::Link,
            #[cfg(any(test, feature = "test-support"))]
            Self::TestSupport => true,
        }
    }

    /// The number of the passkey the step-up was made with.
    pub(crate) fn passkey(self) -> Option<u64> {
        self.recorded().and_then(|step_up| step_up.passkey)
    }

    pub(crate) fn recorded(self) -> Option<StepUp> {
        match self {
            Self::Fresh(step_up) => Some(step_up),
            _ => None,
        }
    }
}

/// The one relation a capability was minted through.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct SubjectRelation {
    pub(crate) application: ApplicationId,
    pub(crate) membership: MembershipId,
    /// The binding the login resolved through. A departure capability keeps the binding its
    /// leave revoked, so a departure session can still name the account that left. `None`
    /// only for test-support capabilities of a relation with no active binding.
    pub(crate) binding: Option<BindingId>,
    /// The provider route the session's login was verified by. `None` for a recovery-code
    /// session and for a session stored before routes were recorded.
    pub(crate) sign_in_route: Option<SignInRoute>,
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
    pub(crate) step_up: StepUpProof,
    pub(crate) origin: SubjectOrigin,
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

    /// The binding the capability's session resolved through, if any.
    pub fn binding(&self) -> Option<&BindingId> {
        self.relation
            .as_ref()
            .and_then(|relation| relation.binding.as_ref())
    }

    /// Whether the capability carries a fresh step-up for `action`.
    pub fn stepped_up_for(&self, action: StepUpAction) -> bool {
        self.step_up.permits(action)
    }
}
