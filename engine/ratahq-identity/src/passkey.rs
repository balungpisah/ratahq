//! The passkeys of a person's RataHQ account, as the register stores them.
//!
//! A passkey belongs to the person, not to one application's membership, and only a session
//! signed in to RataHQ itself manages it. The register stores public keys, never a secret.

use std::collections::BTreeMap;

use ratahq_passkey::StoredPasskey;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// How long a requested removal waits before it takes effect. Until then it can be cancelled.
pub const PASSKEY_REMOVAL_WAIT_SECONDS: u64 = 72 * 60 * 60;
/// How long a new passkey waits before it may remove a passkey or cancel a removal.
pub const NEW_PASSKEY_WAIT_SECONDS: u64 = 72 * 60 * 60;
/// Passkeys one person may hold when adding new passkeys.
pub const MAX_PASSKEYS: usize = 10;
/// Expired-removal records each group (the unmerged keys or one innermost standing merge) may
/// keep; when exceeded, that group's own oldest record is dropped permanently (never refusing
/// additions and never dropping records of another group).
pub const MAX_KEPT_REMOVED_PASSKEYS: usize = 10;
/// Maximum stored passkeys (usable plus kept expired-removal records) one person may hold given
/// `standing_merges` standing merges in their merge component: `MAX_PASSKEYS` plus up to
/// `MAX_KEPT_REMOVED_PASSKEYS` per group (`standing_merges + 1`).
pub const fn max_stored_passkeys(standing_merges: usize) -> usize {
    MAX_PASSKEYS.saturating_add(
        standing_merges
            .saturating_add(1)
            .saturating_mul(MAX_KEPT_REMOVED_PASSKEYS),
    )
}
/// Characters in the name a person gives a passkey.
pub const MAX_PASSKEY_NAME_CHARS: usize = 64;

/// Why a passkey command was refused.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum PasskeyRefusal {
    #[error("no such passkey in this account")]
    NotFound,
    #[error("a passkey name is 1 to 64 printable characters")]
    Name,
    #[error("this passkey is already added")]
    AlreadyAdded,
    #[error("this account has as many passkeys as it may hold")]
    Limit,
    #[error("the first passkey is added when the account is created")]
    FirstPasskey,
    #[error("confirm this with a passkey you already have")]
    ConfirmWithPasskey,
    #[error("a new passkey cannot do this in its first 72 hours")]
    New,
    #[error("the last passkey cannot be removed")]
    Last,
    #[error("this passkey is already being removed")]
    RemovalPending,
    #[error("this passkey is not being removed")]
    NoRemoval,
    #[error("a removal is cancelled with another sign-in method than the passkey being removed")]
    SamePasskey,
}

/// What a sign-in last asked for on a passkey's removal.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PasskeyRemovalActKind {
    Request,
    Cancel,
}

/// The latest removal act (request or cancel) made through one sign-in, with its time and a
/// per-passkey causal sequence number so acts in the same second still have an exact order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PasskeyRemovalAct {
    pub kind: PasskeyRemovalActKind,
    pub at: u64,
    pub order: u64,
}

/// Notice on the passkeys page when a split changed this key's removal state.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PasskeySplitNotice {
    /// This passkey works again after an account merge was undone.
    Restored,
    /// A waiting or held-back removal on this passkey was dropped after an account merge was
    /// undone (the passkey never stopped working).
    RemovalDropped,
    /// Removal of this passkey waits again for 72 hours after an account merge was undone.
    RemovalReinstated,
}

/// A requested removal.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PasskeyRemoval {
    pub requested_at: u64,
    pub effective_at: u64,
    /// Per-passkey act order at which this running removal started without a break.
    pub started_order: u64,
}

/// One passkey of a person.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PasskeyRecord {
    /// The provider binding of the session that registered this credential.
    pub added_through: crate::domain::BindingId,
    /// This key was the replacement after recovery or descends from it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replaces_after_recovery: bool,
    pub key: StoredPasskey,
    pub credential_id: String,
    /// The person's own name for it.
    pub name: String,
    pub added_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removal: Option<PasskeyRemoval>,
    /// True while this key's removal is held back because following every removal would leave no
    /// usable passkey. Acts stay intact so a later split, addition, or cancellation can decide
    /// again and run the removal with a full 72 hours.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removal_held_back: bool,
    /// For each sign-in that has ever requested or cancelled removal of this key, its latest act.
    /// Bounded by the person's sign-ins.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub removal_acts: BTreeMap<crate::domain::BindingId, PasskeyRemovalAct>,
    /// Set by a split when this key starts working again or its removal waits again; cleared by
    /// the next removal act on this key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split_notice: Option<PasskeySplitNotice>,
}

impl PasskeyRecord {
    /// Whether the passkey can be used: a removal has not taken effect.
    pub fn is_live(&self, now: u64) -> bool {
        self.removal
            .is_none_or(|removal| now < removal.effective_at)
    }

    pub(crate) fn is_new(&self, now: u64) -> bool {
        now < self.added_at.saturating_add(NEW_PASSKEY_WAIT_SECONDS)
    }

    /// Whether `binding` already has an active request for this passkey's current waiting removal
    /// (`None` when no removal is pending).
    pub fn removal_requested_by(&self, binding: Option<&crate::domain::BindingId>) -> Option<bool> {
        let running = self.removal?;
        Some(binding.is_some_and(|id| {
            self.removal_acts.get(id).is_some_and(|act| {
                act.kind == PasskeyRemovalActKind::Request && act.order >= running.started_order
            })
        }))
    }

    /// The latest removal act recorded on this key across all sign-ins, by causal order.
    pub(crate) fn latest_removal_act(
        &self,
    ) -> Option<(&crate::domain::BindingId, PasskeyRemovalAct)> {
        self.removal_acts
            .iter()
            .max_by_key(|(_, act)| act.order)
            .map(|(binding, act)| (binding, *act))
    }

    /// Next strictly increasing per-passkey act order.
    pub(crate) fn next_act_order(&self) -> Result<u64, crate::IdentityError> {
        let max_order = self
            .removal_acts
            .values()
            .map(|act| act.order)
            .chain(self.removal.map(|r| r.started_order))
            .max()
            .unwrap_or(0);
        max_order
            .checked_add(1)
            .filter(|&next| next < u64::MAX)
            .ok_or(crate::IdentityError::OrdinalCeilingReached {
                counter: "passkey-removal-act",
            })
    }
}

/// Every passkey of one person. `replacement_due` allows a fresh RataHQ sign-in to confirm one
/// replacement after completed recovery (or a split ending that replacement). That permission has
/// no time limit and ends when a live passkey exists again.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PasskeySet {
    /// The person's random handle on their devices, 32 hexadecimal characters.
    pub user_handle: String,
    pub next_ordinal: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replacement_due: bool,
    pub passkeys: BTreeMap<u64, PasskeyRecord>,
}

impl PasskeySet {
    pub(crate) fn live(&self, now: u64) -> impl Iterator<Item = (u64, &PasskeyRecord)> {
        self.passkeys
            .iter()
            .filter(move |(_, passkey)| passkey.is_live(now))
            .map(|(ordinal, passkey)| (*ordinal, passkey))
    }

    pub(crate) fn has_live(&self, now: u64) -> bool {
        self.live(now).next().is_some()
    }
}

/// What a person needs to start adding a passkey.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PasskeyAddition {
    /// The person's handle; `None` before their first passkey.
    pub user_handle: Option<[u8; 16]>,
    pub existing: Vec<StoredPasskey>,
}

pub(crate) fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.chars().count() <= MAX_PASSKEY_NAME_CHARS
        && !name.chars().any(char::is_control)
}
