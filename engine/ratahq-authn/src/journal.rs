//! The deterministic in-crate authentication event log.
//!
//! Every issue, verify, revoke, and recovery transition in this crate appends exactly one
//! entry here. That is enforced structurally rather than by discipline: [`AuthnJournal`]
//! has no public `append`, so the only code that can write an entry is a transition in this
//! crate, and the journal a transition writes to is not a parameter at all — it is a private
//! field of the [`SessionAuthority`](crate::session::SessionAuthority) taking the transition,
//! so a caller can neither skip it nor choose which log a transition is recorded in. A
//! refusal taken by one authority is therefore in that authority's journal and no other's.
//!
//! The log is append-only, sequence-numbered from zero, and chained: each entry's digest
//! covers the previous entry's digest, so a later journaling layer can commit one head
//! digest instead of re-reading the whole log, and an entry cannot be removed or reordered
//! without changing the head.
//!
//! # What never appears here
//!
//! Raw session identifiers, signing keys, recovery secrets, and provider payloads are not
//! representable in an entry: the append surface accepts a
//! [`SubjectBindingHandle`] (a digest), a session-id
//! *verifier* (a digest), and a `BTreeMap<String, String>` of detail written by this crate
//! only. There is no code path that puts a [`SessionId`](crate::session::SessionId) into an
//! entry, because `SessionId` is neither `Serialize` nor `Display`.
//!
//! # Limitation
//!
//! This journal is in-memory while an authority is live and is included in that authority's
//! sealed snapshot for restart. It does not coordinate ordering across concurrently live
//! processes or satisfy the audit-retention obligations of the operations contract.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::domain::{ApplicationId, SubjectBindingHandle, UnixSeconds, digest_of};

/// Domain separator for the chained journal-entry digest.
pub const AUTHN_JOURNAL_DIGEST_DOMAIN: &str = "ratahq:authn:journal-entry:v1";

/// The head digest of an empty journal.
pub const AUTHN_JOURNAL_GENESIS: &str = "genesis";

/// Maximum authentication events retained in the in-memory sealed journal.
pub const MAX_RETAINED_AUTHN_JOURNAL_ENTRIES: usize = 16_384;

/// The transitions this crate records. One variant per transition; a transition that does
/// not fit an existing variant gets a new one rather than being folded into a neighbour.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuthnEventKind {
    /// A session record was created and signed.
    SessionIssued,
    /// A session issue was refused. The reason class is in `outcome`; nothing was written to
    /// the store.
    SessionIssueRefused,
    /// A presented session verified against live revocation state.
    SessionVerified,
    /// A presented session did not verify. The reason class is in `outcome`.
    SessionVerificationRefused,
    /// One named session was revoked.
    SessionRevoked,
    /// A whole session family was revoked by advancing its epoch.
    SessionFamilyRevoked,
    /// A recovery attempt was opened.
    RecoveryOpened,
    /// Trusted-owner administration enrolled or refreshed a recovery passkey binding.
    RecoveryPasskeyEnrolled,
    /// A recovery attempt's policy-required independent factors were challenged and counted.
    RecoveryFactorsChallenged,
    /// A recovery attempt entered quarantine, and the subject's sessions were revoked.
    RecoveryQuarantined,
    /// Bounded control was restored by recovery.
    RecoveryControlRestored,
    /// A recovery transition was refused.
    RecoveryRefused,
    /// A compromise was recorded and the affected family revoked.
    CompromiseRecorded,
}

impl AuthnEventKind {
    fn tag(self) -> &'static str {
        match self {
            Self::SessionIssued => "session-issued",
            Self::SessionIssueRefused => "session-issue-refused",
            Self::SessionVerified => "session-verified",
            Self::SessionVerificationRefused => "session-verification-refused",
            Self::SessionRevoked => "session-revoked",
            Self::SessionFamilyRevoked => "session-family-revoked",
            Self::RecoveryOpened => "recovery-opened",
            Self::RecoveryPasskeyEnrolled => "recovery-passkey-enrolled",
            Self::RecoveryFactorsChallenged => "recovery-factors-challenged",
            Self::RecoveryQuarantined => "recovery-quarantined",
            Self::RecoveryControlRestored => "recovery-control-restored",
            Self::RecoveryRefused => "recovery-refused",
            Self::CompromiseRecorded => "compromise-recorded",
        }
    }
}

/// One appended transition.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuthnEvent {
    /// Gapless, zero-based position in this journal.
    pub sequence: u64,
    pub kind: AuthnEventKind,
    pub at: UnixSeconds,
    pub application: ApplicationId,
    /// Absent only for application-wide transitions that name no single subject.
    pub subject_binding: Option<SubjectBindingHandle>,
    /// `accepted`, or the stable reason class of the refusal.
    pub outcome: String,
    /// Ordered detail. `BTreeMap` so the serialization and the digest are deterministic.
    pub detail: BTreeMap<String, String>,
    /// Digest over the previous entry's digest and this entry's fields.
    pub entry_digest: String,
}

/// The append-only log, bounded to [`MAX_RETAINED_AUTHN_JOURNAL_ENTRIES`] retained entries.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct AuthnJournal {
    events: Vec<AuthnEvent>,
    #[serde(default)]
    next_sequence: u64,
}

impl AuthnJournal {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> &[AuthnEvent] {
        &self.events
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// The chained head digest. `AUTHN_JOURNAL_GENESIS` for an empty journal.
    pub fn head_digest(&self) -> &str {
        self.events
            .last()
            .map_or(AUTHN_JOURNAL_GENESIS, |event| event.entry_digest.as_str())
    }

    /// The kinds appended so far, in order. Convenient for asserting that a transition
    /// journaled what it claims to have journaled.
    pub fn kinds(&self) -> Vec<AuthnEventKind> {
        self.events.iter().map(|event| event.kind).collect()
    }

    pub(crate) fn append(
        &mut self,
        kind: AuthnEventKind,
        at: UnixSeconds,
        application: &ApplicationId,
        subject_binding: Option<&SubjectBindingHandle>,
        outcome: &str,
        detail: BTreeMap<String, String>,
    ) {
        let sequence = self.next_sequence.max(self.events.len() as u64);
        self.next_sequence = sequence.saturating_add(1);
        let sequence_text = sequence.to_string();
        let at_text = at.to_string();
        let mut fields: Vec<String> = vec![
            self.head_digest().to_owned(),
            sequence_text,
            kind.tag().to_owned(),
            at_text,
            application.to_string(),
            subject_binding.map_or_else(String::new, |handle| handle.as_str().to_owned()),
            outcome.to_owned(),
        ];
        for (key, value) in &detail {
            fields.push(key.clone());
            fields.push(value.clone());
        }
        let entry_digest = digest_of(
            AUTHN_JOURNAL_DIGEST_DOMAIN,
            fields.iter().map(String::as_str),
        );
        self.events.push(AuthnEvent {
            sequence,
            kind,
            at,
            application: application.clone(),
            subject_binding: subject_binding.cloned(),
            outcome: outcome.to_owned(),
            detail,
            entry_digest,
        });
        if self.events.len() > MAX_RETAINED_AUTHN_JOURNAL_ENTRIES {
            let overflow = self.events.len() - MAX_RETAINED_AUTHN_JOURNAL_ENTRIES;
            self.events.drain(0..overflow);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::*;

    fn application() -> ApplicationId {
        ApplicationId::new("app.one").unwrap()
    }

    fn journal_of(outcomes: &[&str]) -> AuthnJournal {
        let mut journal = AuthnJournal::new();
        for (index, outcome) in outcomes.iter().enumerate() {
            journal.append(
                AuthnEventKind::SessionIssued,
                UnixSeconds::new(index as u64),
                &application(),
                None,
                outcome,
                BTreeMap::from([("k".to_owned(), (*outcome).to_owned())]),
            );
        }
        journal
    }

    #[test]
    fn the_journal_is_gapless_chained_and_deterministic() {
        let journal = journal_of(&["accepted", "refused"]);
        assert_eq!(journal.len(), 2);
        assert_eq!(
            journal
                .events()
                .iter()
                .map(|e| e.sequence)
                .collect::<Vec<_>>(),
            vec![0, 1]
        );
        assert_eq!(journal.head_digest(), journal.events()[1].entry_digest);
        assert_eq!(
            journal.head_digest(),
            journal_of(&["accepted", "refused"]).head_digest(),
            "the same transitions must produce the same head"
        );
        assert_eq!(AuthnJournal::new().head_digest(), AUTHN_JOURNAL_GENESIS);
    }

    #[test]
    fn reordering_or_altering_an_entry_changes_the_head_digest() {
        let ordered = journal_of(&["accepted", "refused"]);
        let reordered = journal_of(&["refused", "accepted"]);
        let altered = journal_of(&["accepted", "refused-differently"]);
        assert_ne!(ordered.head_digest(), reordered.head_digest());
        assert_ne!(ordered.head_digest(), altered.head_digest());
        // A prefix's head is the earlier entry's digest, so truncation is detectable too.
        assert_eq!(
            journal_of(&["accepted"]).head_digest(),
            ordered.events()[0].entry_digest
        );
    }

    #[test]
    fn journal_entries_round_trip_through_serde() {
        let journal = journal_of(&["accepted"]);
        let encoded = serde_json::to_string(journal.events()).unwrap();
        let decoded: Vec<AuthnEvent> = serde_json::from_str(&encoded).unwrap();
        assert_eq!(journal.events(), decoded.as_slice());
        assert!(
            serde_json::from_str::<Vec<AuthnEvent>>(
                &encoded.replace("{\"sequence\"", "{\"extra\":1,\"sequence\"")
            )
            .is_err()
        );
    }
}
