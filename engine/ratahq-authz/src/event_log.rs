//! The in-crate authorization event log.
//!
//! Every activation, every retirement, every delegation grant and revocation, and every
//! decision appends exactly one record, in order, with a gapless sequence starting at 1. The
//! log is the material a later journaling seam will carry; this wave keeps it in memory and
//! does not persist, sign, or replicate it (see the crate documentation's limitations).
//!
//! ## Privacy bound
//!
//! A [`AuthzEvent::DecisionRendered`] record carries the *digest* of the decision request,
//! never its content. The actor, resource instance, and purpose of a decision are therefore
//! not recoverable from the log; what is recoverable is that some request with that exact
//! digest was decided a certain way, under a named policy version, at a named revocation and
//! context position. A holder of the original request can confirm its own decision by
//! recomputing the digest; a holder of only the log cannot learn what was asked.
//!
//! Administrative events are different on purpose: activation, retirement, and delegation
//! records name their artifacts in the clear, because policy sets, rules, and grants are
//! operator-authored control state rather than protected subject data, and an audit that
//! could not say which policy was activated would not be an audit.
//!
//! ## The log is bounded, and running out of room denies
//!
//! Every decision appends a record and nothing removes one, so an in-memory log grows with
//! request volume without limit. [`MAX_EVENT_LOG_RECORDS`] is a declared capacity, and the
//! chosen failure mode at capacity is **fail-closed**: the log is never truncated, never
//! rotated, and never allowed to drop a record silently.
//!
//! - An administrative operation (activation, retirement, grant, revocation) checks capacity
//!   *before* it mutates anything and refuses with [`crate::error::AuthzError::EventLogFull`],
//!   so the state change and its record are all-or-nothing.
//! - A decision cannot refuse — [`crate::pdp::PolicyDecisionPoint::decide`] is total — so a full
//!   log makes every subsequent decision deny with
//!   [`crate::decision::DenyReason::EvaluationFailure`]. No permit is issued that could not be
//!   recorded.
//!
//! Dropping records instead would mean an authorization whose audit trail is knowably
//! incomplete, and an audit that silently stops is worse than one that stops loudly. The
//! capacity is a in-memory-wave limit; a persisted, rotating journal is the later seam, and is
//! recorded as a limitation.

use serde::{Deserialize, Serialize};

use crate::{
    decision::DenyReason,
    domain::{
        ActorId, ApplicationId, ContextEpoch, DelegationId, PolicySetId, PolicyVersion,
        RevocationEpoch,
    },
    error::AuthzError,
};

/// The declared maximum number of records the in-memory log holds. Reaching it refuses
/// administrative operations and denies every decision; see this module's "the log is bounded".
pub const MAX_EVENT_LOG_RECORDS: usize = 262_144;

/// One appended fact.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "event", rename_all = "kebab-case")]
pub enum AuthzEvent {
    PolicyActivated {
        application: ApplicationId,
        policy_set: PolicySetId,
        version: PolicyVersion,
        content_digest: String,
        /// The version this activation retired, if any.
        superseded: Option<PolicyVersion>,
    },
    PolicyRetired {
        application: ApplicationId,
        version: PolicyVersion,
    },
    DelegationGranted {
        delegation: DelegationId,
        delegator: ActorId,
        delegate: ActorId,
        depth: usize,
        parent: Option<DelegationId>,
    },
    DelegationRevoked {
        delegation: DelegationId,
        /// The whole revoked subtree, including the named grant.
        subtree: Vec<DelegationId>,
        revocation_epoch: RevocationEpoch,
    },
    DecisionRendered {
        /// Digest of the request, not the request.
        request_digest: String,
        outcome: DecisionOutcome,
        deny_reason: Option<DenyReason>,
        policy_version: Option<PolicyVersion>,
        revocation_epoch: RevocationEpoch,
        context_epoch: ContextEpoch,
        /// Whether the decision was served from the cache. A cached decision is still a
        /// decision and is still logged; hiding cache hits would make the log understate how
        /// often an effect was authorized.
        from_cache: bool,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DecisionOutcome {
    Permit,
    Deny,
}

/// A record with its gapless sequence position.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuthzEventRecord {
    pub sequence: u64,
    pub event: AuthzEvent,
}

fn default_capacity() -> usize {
    MAX_EVENT_LOG_RECORDS
}

/// Append-only, deterministic, in-memory. There is no removal method and no mutation method.
///
/// The declared capacity is not serialized: it is a property of the running decision point, not
/// of the history it recorded, and a stored log that could name its own capacity would be
/// choosing how much a restoring process may still record.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuthzEventLog {
    records: Vec<AuthzEventRecord>,
    #[serde(skip, default = "default_capacity")]
    capacity: usize,
}

impl Default for AuthzEventLog {
    fn default() -> Self {
        Self::new()
    }
}

impl AuthzEventLog {
    pub fn new() -> Self {
        Self::with_capacity(MAX_EVENT_LOG_RECORDS)
    }

    /// A log with an explicitly declared capacity. Declaring one is an operator decision, so it
    /// is made once, at construction, and never changes for a live log.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            records: Vec::new(),
            capacity,
        }
    }

    /// The declared maximum number of records this log will hold.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Whether the log has reached its declared capacity and can accept nothing further.
    pub fn is_full(&self) -> bool {
        self.records.len() >= self.capacity
    }

    /// Refuse *before* a caller mutates authority state it would then be unable to record.
    pub(crate) fn ensure_capacity(&self) -> Result<(), AuthzError> {
        if self.is_full() {
            return Err(AuthzError::EventLogFull {
                capacity: self.capacity,
            });
        }
        Ok(())
    }

    /// Append one record, or refuse. There is no truncating, rotating, or dropping arm: a
    /// record that cannot be kept means the operation that would have produced it must not
    /// happen.
    pub(crate) fn append(&mut self, event: AuthzEvent) -> Result<u64, AuthzError> {
        self.ensure_capacity()?;
        let sequence = self.records.len() as u64 + 1;
        self.records.push(AuthzEventRecord { sequence, event });
        Ok(sequence)
    }

    pub fn records(&self) -> &[AuthzEventRecord] {
        &self.records
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}
