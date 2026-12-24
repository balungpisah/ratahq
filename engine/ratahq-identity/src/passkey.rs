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
/// Passkeys one person may hold.
pub const MAX_PASSKEYS: usize = 10;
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

/// A requested removal.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PasskeyRemoval {
    pub requested_at: u64,
    pub effective_at: u64,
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
}

/// Every passkey of one person. An empty set allows a fresh RataHQ sign-in
/// to confirm one replacement after recovery. That permission has no time
/// limit and ends when the first new passkey is added.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PasskeySet {
    /// The person's random handle on their devices, 32 hexadecimal characters.
    pub user_handle: String,
    pub next_ordinal: u64,
    pub passkeys: BTreeMap<u64, PasskeyRecord>,
}

impl PasskeySet {
    pub(crate) fn live(&self, now: u64) -> impl Iterator<Item = (u64, &PasskeyRecord)> {
        self.passkeys
            .iter()
            .filter(move |(_, passkey)| passkey.is_live(now))
            .map(|(ordinal, passkey)| (*ordinal, passkey))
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
