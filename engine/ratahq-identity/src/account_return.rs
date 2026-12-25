//! The return of an account to a person who can no longer sign in: its records and the words
//! the commands of `register_return.rs` use.
//!
//! Two different adjudicators check the person outside this system and approve. A wait follows
//! in which every remaining sign-in of the person, and any one adjudicator, can stop it. Only a
//! fresh RataHQ-level login by the provider account the person named beforehand completes it.
//! An objection never gives access.

use std::collections::{BTreeMap, BTreeSet};

use ratahq_engine::SubjectId;
use serde::{Deserialize, Serialize};

use crate::{
    MembershipState,
    domain::{
        ActorRef, ApplicationId, BindingId, ExternalPrincipalRef, HandleDerivationKey,
        MembershipId, ReturnId,
    },
    membership::{BindingRecord, MembershipRecord},
    register::CancelledLeaves,
};

/// How long a return waits after its notice was recorded, the time in which it can be stopped.
pub const RETURN_WAIT_SECONDS: u64 = crate::recovery::RECOVERY_QUARANTINE_SECONDS;
/// How long after the wait the person can complete it.
pub const RETURN_USE_SECONDS: u64 = 30 * 24 * 60 * 60;
/// How long after an objection a new return must name the stopped one it overrules.
pub const RETURN_COOLDOWN_SECONDS: u64 = 30 * 24 * 60 * 60;
/// The reason class with which an adjudicator closes a return whose time to complete it passed.
/// It is no objection.
pub const RETURN_EXPIRED: &str = "return-expired";

const COMMITMENT_DOMAIN: &str = "ratahq:identity:return-request:v1";

/// Which provider account completes a return: a keyed digest of its issuer and subject. It is
/// no secret and gives no access, but it is not written to the journal.
#[derive(Clone, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct ReturnCommitment(String);

impl ReturnCommitment {
    /// The stored form, or `None` when `value` is not one.
    pub fn parse(value: &str) -> Option<Self> {
        (value.len() == 64
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
        .then(|| Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn of(key: &HandleDerivationKey, principal: &ExternalPrincipalRef) -> Self {
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key.as_str().as_bytes());
        let mut message = Vec::new();
        for part in [
            COMMITMENT_DOMAIN,
            principal.canonical_issuer().as_str(),
            principal.provider_subject().as_str(),
        ] {
            message.extend_from_slice(&(part.len() as u64).to_be_bytes());
            message.extend_from_slice(part.as_bytes());
        }
        Self(hex::encode(ring::hmac::sign(&key, &message)))
    }
}

impl std::fmt::Debug for ReturnCommitment {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ReturnCommitment(<redacted>)")
    }
}

impl<'de> Deserialize<'de> for ReturnCommitment {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(&String::deserialize(deserializer)?)
            .ok_or_else(|| serde::de::Error::custom("not a return commitment"))
    }
}

/// Where the adjudicators found a way to tell the person. The contact itself is never stored.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReturnContact {
    ApplicationRecord,
    AdjudicatorRecord,
    NoneOnRecord,
    /// There is one, and it may be in somebody else's hands.
    ContactDisputed,
}

impl ReturnContact {
    /// Whether nobody can be told. Then both adjudicators record how they checked the person,
    /// and the wait starts with the approval.
    pub fn is_missing(self) -> bool {
        matches!(self, Self::NoneOnRecord | Self::ContactDisputed)
    }
}

/// How one adjudicator checked the person outside this system.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PersonCheck {
    KnownInPerson,
    VideoWithDocument,
    DocumentAndAccountHistory,
    OtherRecordedOffline,
}

/// Why a person needs their account returned.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReturnGround {
    Compromised,
    /// The split of an erroneous merge separated the person again, without a sign-in.
    Split,
    /// The person has a RataHQ account and no RataHQ-level sign-in that works.
    NoCoreSignIn,
    /// The person signed in before, and no sign-in of theirs works any more.
    NoSignIn,
}

/// What keeps a membership from being used. An adjudicator or policy decided it, or the person
/// began to leave: a compromise by itself is none of these.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReturnHold {
    /// A leave that was begun and not finished.
    Leaving,
    Restricted,
    Suspended,
}

/// A membership of a returning person, as both adjudicators see it and as history records it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReturnedMembership {
    pub membership: MembershipId,
    pub holds: BTreeSet<ReturnHold>,
    /// The account names that a separate decision quarantined. No return restores them.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub names_held: BTreeSet<BindingId>,
    /// The holds the return ends. Every other one stays.
    pub lifted: BTreeSet<ReturnHold>,
}

/// What a returned person decides about a leave they find begun and not finished.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LeaveDecision {
    Finish,
    Cancel,
}

/// Who stopped a return.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReturnStopper {
    /// A sign-in of the person that still worked.
    SignIn,
    Adjudicator,
    /// A compromise was recorded while the return was open.
    Compromise,
}

/// Why a return command was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ReturnRefusal {
    #[error("this person's account cannot be returned")]
    NotEligible,
    #[error("a recovery or a return of this person is open")]
    AlreadyOpen,
    #[error("the two adjudicators did not get the same request from the person")]
    RequestMismatch,
    #[error("the person ever signed in with this provider account")]
    OldSignIn,
    #[error("both adjudicators must record how they checked the person")]
    CheckMissing,
    #[error("an approved membership is not one of this person's current ones")]
    MembershipNotEligible,
    #[error("a hold to lift is not there, or a return cannot lift it")]
    HoldNotThere,
    #[error("the approval does not name the open leave of the person's RataHQ account")]
    LeaveNotNamed,
    #[error("a sign-in of this person works")]
    SignInWorks,
    /// Taking it stays possible, but it may have been the one that would have objected. For the
    /// adjudicators only: they stop this return and approve one that names it.
    #[error("one person alone took a sign-in of this person away since the approval")]
    SignInTaken,
    #[error("this return id was used before")]
    IdUsed,
    #[error("somebody else uses the provider account that was named")]
    AccountInUse,
    #[error("there is no open leave the returned person can decide about")]
    NoLeaveToDecide,
    #[error("a return of this person was stopped less than 30 days ago")]
    Cooldown,
    #[error("the return to overrule is not the last one that was stopped")]
    OverrulesOther,
    #[error("no such return is open")]
    NotOpen,
    #[error("the notice of this return is already recorded")]
    NoticeRecorded,
    #[error("the notice of this return is not recorded yet")]
    NoticeDue,
    #[error("the wait of this return is not over")]
    Waiting,
    #[error("the time to complete this return is over")]
    Expired,
    #[error("the time to complete this return is not over")]
    NotExpired,
}

/// What two adjudicators decided. The capability of
/// [`crate::IdentityRegister::approve_return`] is the approver's.
#[derive(Clone, Copy, Debug)]
pub struct ReturnApproval<'a> {
    /// The owning service's proposal identifier.
    pub return_id: &'a ReturnId,
    pub subject: &'a SubjectId,
    /// What the person gave the proposer.
    pub request: &'a ReturnCommitment,
    /// What the person gave the approver, separately.
    pub confirmed_request: &'a ReturnCommitment,
    /// The memberships that come back besides the RataHQ account itself.
    pub memberships: &'a BTreeSet<MembershipId>,
    /// The holds that end with the return, each named: on the RataHQ account or on one of
    /// `memberships`. An open leave of the RataHQ account has to be among them.
    pub lifted: &'a BTreeSet<(MembershipId, ReturnHold)>,
    pub contact: ReturnContact,
    pub proposer: &'a ActorRef,
    pub proposer_reason_class: &'a str,
    pub proposer_check: Option<PersonCheck>,
    pub approver_check: Option<PersonCheck>,
    /// The stopped return this one goes on after.
    pub overrules: Option<&'a ReturnId>,
}

/// An approved membership, as it was then. What an adjudicator decides about it later wins, and
/// is seen by them.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovedMembership {
    pub membership_epoch: u64,
    /// The holds that end with the return.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub lifted: BTreeSet<ReturnHold>,
}

/// An approved return that is neither completed nor stopped.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OpenReturn {
    pub return_id: ReturnId,
    /// Proved again when the return is completed.
    pub ground: ReturnGround,
    pub request: ReturnCommitment,
    pub approved_by: ActorRef,
    pub memberships: BTreeMap<MembershipId, ApprovedMembership>,
    /// Both are absent until the notice is recorded.
    pub wait_until: Option<u64>,
    pub use_until: Option<u64>,
    pub overrules: Option<ReturnId>,
    /// One person alone took a sign-in of this person away since the approval. It cannot object
    /// any more, so this return is not completed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sign_in_taken: bool,
}

impl OpenReturn {
    pub fn state(&self, now: u64) -> ReturnState {
        match (self.wait_until, self.use_until) {
            (Some(wait_until), Some(_)) if now < wait_until => ReturnState::Waiting,
            (Some(_), Some(use_until)) if now < use_until => ReturnState::Ready,
            (Some(_), Some(_)) => ReturnState::Expired,
            _ => ReturnState::NoticeDue,
        }
    }
}

/// The last return of a person that was stopped.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoppedReturn {
    pub return_id: ReturnId,
    pub stopped_at: u64,
    /// Closed because nobody completed it in time, and every sign-in could object until then:
    /// nothing to overrule.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub expired: bool,
}

/// What the completed returns of a person closed for good. It stays with the person through
/// later merges and splits.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClosedAccess {
    /// The person epoch of the last completed return.
    pub(crate) at_epoch: u64,
    /// The sign-in each completed return gave.
    pub(crate) through: BTreeSet<BindingId>,
    /// Every provider sign-in from before the last one.
    pub(crate) sign_ins: BTreeSet<ReturnCommitment>,
    /// The leaves of the RataHQ account that returns cancelled.
    #[serde(default, skip_serializing_if = "CancelledLeaves::is_empty")]
    pub(crate) cancelled_leaves: CancelledLeaves,
}

impl ClosedAccess {
    /// The person epoch of the last completed return.
    pub fn at_epoch(&self) -> u64 {
        self.at_epoch
    }

    /// The leaves of the RataHQ account that returns cancelled. An older copy of the register
    /// still has them open.
    pub fn cancelled_leaves(&self) -> &CancelledLeaves {
        &self.cancelled_leaves
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReturnState {
    NoticeDue,
    Waiting,
    Ready,
    Expired,
    Stopped,
}

/// A person's open return, or else the last one that was stopped.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ReturnStatus {
    pub return_id: ReturnId,
    pub state: ReturnState,
    pub wait_until: Option<u64>,
    pub use_until: Option<u64>,
}

/// The new sign-in a completed return gave.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnCompletion {
    pub return_id: ReturnId,
    pub application: ApplicationId,
    pub membership: MembershipId,
    /// Not active where a hold on the RataHQ account stays, or came after the approval: the
    /// person can then only read, until an adjudicator decides.
    pub membership_state: MembershipState,
    pub binding: BindingId,
}

/// Whether nothing was decided about `membership` since it was approved.
pub(crate) fn unchanged(approved: &ApprovedMembership, membership: &MembershipRecord) -> bool {
    approved.membership_epoch == membership.membership_epoch
}

/// Whether `binding` is an application's own account name, not a sign-in at a provider.
pub(crate) fn is_account_name(binding: &BindingRecord) -> bool {
    matches!(
        binding.key,
        crate::domain::BindingKey::ApplicationAccount(_)
    )
}
