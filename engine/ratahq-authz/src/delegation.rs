//! Explicit, bounded, revocable delegation.
//!
//! A delegation is a named grant from one actor to another, bounded on every dimension a
//! decision has. Three properties are structural rather than advisory:
//!
//! - **It cannot widen.** A re-delegation is checked against its parent on application,
//!   action, purpose, resource class, and resource scope; anything broader is refused at
//!   grant time, so a widening chain is not representable in the ledger.
//! - **It is bounded in depth.** [`MAX_DELEGATION_DEPTH`] is a declared limit, enforced at
//!   grant time and re-enforced as a loop bound when a chain is walked at decision time.
//! - **It is revocable, and revocation takes the subtree.** Revoking a grant revokes
//!   everything re-delegated from it, and advances the ledger's revocation epoch so that
//!   every cached decision taken before the revocation is detectably stale.
//!
//! The ledger does not verify that a delegator holds the permission it is delegating — it
//! cannot, because it does not hold the policy. That check lives in
//! [`crate::pdp::PolicyDecisionPoint::grant_delegation`], and it is re-run at every decision,
//! which is what makes a chain collapse when the underlying policy is retired.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    domain::{
        ActionId, ActorId, ApplicationId, DelegationId, ObligationId, PurposeId, ResourceClass,
        RevocationEpoch,
    },
    error::AuthzError,
    policy::ResourceScope,
};

/// The declared maximum number of grants in one chain. A root grant is depth 1.
pub const MAX_DELEGATION_DEPTH: usize = 3;

/// One delegation grant.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DelegationGrant {
    pub delegation: DelegationId,
    pub delegator: ActorId,
    pub delegate: ActorId,
    pub application: ApplicationId,
    pub resource_class: ResourceClass,
    pub resource_scope: ResourceScope,
    pub action: ActionId,
    pub purpose: PurposeId,
    /// The grant this one re-delegates, if any. `None` is a root grant at depth 1.
    pub parent: Option<DelegationId>,
    /// Obligations this link adds. A delegator may impose duties on its delegate; it may
    /// never remove one, so a delegated permit carries the union along the chain.
    pub obligations: BTreeSet<ObligationId>,
    /// Position in the chain, 1 for a root grant. Derived at grant time, never caller-set —
    /// it is recomputed from the parent, so a ledger cannot claim a shorter chain than it has.
    pub depth: usize,
}

/// What a caller asks for when granting a delegation. `depth` is absent because it is derived.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DelegationRequest {
    pub delegation: DelegationId,
    pub delegator: ActorId,
    pub delegate: ActorId,
    pub application: ApplicationId,
    pub resource_class: ResourceClass,
    pub resource_scope: ResourceScope,
    pub action: ActionId,
    pub purpose: PurposeId,
    pub parent: Option<DelegationId>,
    pub obligations: BTreeSet<ObligationId>,
}

/// Every grant ever made, which of them are revoked, and the revocation position.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DelegationLedger {
    grants: BTreeMap<DelegationId, DelegationGrant>,
    revoked: BTreeSet<DelegationId>,
    revocation_epoch: RevocationEpoch,
}

impl DelegationLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn revocation_epoch(&self) -> RevocationEpoch {
        self.revocation_epoch
    }

    pub fn get(&self, delegation: &DelegationId) -> Option<&DelegationGrant> {
        self.grants.get(delegation)
    }

    pub fn is_revoked(&self, delegation: &DelegationId) -> bool {
        self.revoked.contains(delegation)
    }

    /// Every grant naming `delegate`, in deterministic identifier order.
    pub(crate) fn grants_to(&self, delegate: &ActorId) -> impl Iterator<Item = &DelegationGrant> {
        self.grants
            .values()
            .filter(move |grant| &grant.delegate == delegate)
    }

    /// Structural validation of a proposed grant, returning the derived chain depth.
    ///
    /// Separate from [`Self::grant`] so the decision point can run it *before* checking the
    /// delegator's own authority: a widening re-delegation should be reported as widening,
    /// which is the actionable fact, rather than as a missing permission, which is only its
    /// consequence.
    pub fn validate_grant(&self, request: &DelegationRequest) -> Result<usize, AuthzError> {
        if self.grants.contains_key(&request.delegation) {
            return Err(AuthzError::DuplicateDelegation {
                delegation: request.delegation.to_string(),
            });
        }
        if request.delegator == request.delegate {
            return Err(AuthzError::SelfDelegation {
                delegation: request.delegation.to_string(),
                actor: request.delegator.to_string(),
            });
        }

        let depth = match &request.parent {
            None => 1,
            Some(parent_id) => {
                let parent = self.grants.get(parent_id).ok_or_else(|| {
                    AuthzError::UnknownParentDelegation {
                        delegation: request.delegation.to_string(),
                        parent: parent_id.to_string(),
                    }
                })?;
                if parent.delegate != request.delegator {
                    return Err(AuthzError::DelegationParentDelegateMismatch {
                        delegation: request.delegation.to_string(),
                        parent: parent_id.to_string(),
                        parent_delegate: parent.delegate.to_string(),
                    });
                }
                let widened = |dimension: &'static str| {
                    Err(AuthzError::DelegationWidensScope {
                        delegation: request.delegation.to_string(),
                        parent: parent_id.to_string(),
                        dimension,
                    })
                };
                if request.application != parent.application {
                    return widened("application");
                }
                if request.action != parent.action {
                    return widened("action");
                }
                if request.purpose != parent.purpose {
                    return widened("purpose");
                }
                if request.resource_class != parent.resource_class {
                    return widened("resource_class");
                }
                if !request.resource_scope.is_within(&parent.resource_scope) {
                    return widened("resource_scope");
                }
                parent.depth + 1
            }
        };

        if depth > MAX_DELEGATION_DEPTH {
            return Err(AuthzError::DelegationDepthExceeded {
                delegation: request.delegation.to_string(),
                depth,
                limit: MAX_DELEGATION_DEPTH,
            });
        }

        // A grant re-delegated from an already revoked parent would be born dead; refusing it
        // is clearer than recording a grant that can never carry a decision.
        if let Some(parent_id) = &request.parent
            && self.revoked.contains(parent_id)
        {
            return Err(AuthzError::UnknownParentDelegation {
                delegation: request.delegation.to_string(),
                parent: parent_id.to_string(),
            });
        }

        Ok(depth)
    }

    /// Record a grant. Structural checks only; the delegator's own authority is checked by
    /// the decision point, which is the only component that holds policy.
    pub fn grant(&mut self, request: DelegationRequest) -> Result<DelegationGrant, AuthzError> {
        let depth = self.validate_grant(&request)?;
        let grant = DelegationGrant {
            delegation: request.delegation,
            delegator: request.delegator,
            delegate: request.delegate,
            application: request.application,
            resource_class: request.resource_class,
            resource_scope: request.resource_scope,
            action: request.action,
            purpose: request.purpose,
            parent: request.parent,
            obligations: request.obligations,
            depth,
        };
        self.grants.insert(grant.delegation.clone(), grant.clone());
        Ok(grant)
    }

    /// Revoke a grant and its whole re-delegation subtree, and advance the revocation epoch.
    ///
    /// Returns the revoked identifiers in deterministic order. Revoking an already revoked
    /// grant still advances the epoch and still returns the subtree: the caller asked for a
    /// state, and reporting "nothing happened" would be a worse answer than reporting the
    /// state that now holds.
    pub fn revoke(&mut self, delegation: &DelegationId) -> Result<Vec<DelegationId>, AuthzError> {
        if !self.grants.contains_key(delegation) {
            return Err(AuthzError::UnknownDelegation {
                delegation: delegation.to_string(),
            });
        }
        let mut subtree = BTreeSet::new();
        subtree.insert(delegation.clone());
        // Fixed-point over a finite ledger: each pass can only add, and there are finitely
        // many grants, so it terminates.
        loop {
            let mut added = false;
            for grant in self.grants.values() {
                if let Some(parent) = &grant.parent
                    && subtree.contains(parent)
                    && subtree.insert(grant.delegation.clone())
                {
                    added = true;
                }
            }
            if !added {
                break;
            }
        }
        for id in &subtree {
            self.revoked.insert(id.clone());
        }
        // The revocation itself always takes effect: the subtree is marked revoked above, and
        // a decision re-checks `is_revoked` regardless of the epoch. Advancing the epoch is how
        // a cache learns of the revocation; when it is saturated and cannot advance, it stays
        // at its last position, and the cache treats a saturated axis as never-fresh, so a
        // permit cached before this revocation is recomputed rather than served.
        self.revocation_epoch = self
            .revocation_epoch
            .checked_next()
            .unwrap_or(self.revocation_epoch);
        Ok(subtree.into_iter().collect())
    }
}
