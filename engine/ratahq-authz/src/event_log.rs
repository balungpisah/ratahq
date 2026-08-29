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

use serde::{Deserialize, Serialize};

use crate::{
    decision::DenyReason,
    domain::{
        ActorId, ApplicationId, ContextEpoch, DelegationId, PolicySetId, PolicyVersion,
        RevocationEpoch,
    },
};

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

/// Append-only, deterministic, in-memory. There is no removal method and no mutation method.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuthzEventLog {
    records: Vec<AuthzEventRecord>,
}

impl AuthzEventLog {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn append(&mut self, event: AuthzEvent) -> u64 {
        let sequence = self.records.len() as u64 + 1;
        self.records.push(AuthzEventRecord { sequence, event });
        sequence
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
