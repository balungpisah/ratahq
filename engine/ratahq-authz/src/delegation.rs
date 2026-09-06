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
//!   everything re-delegated from it, and advances both the ledger's revocation epoch and its
//!   delegation-authority generation so that every cached decision taken before the mutation is
//!   detectably stale. Granting also advances the authority generation, so a cached denial
//!   cannot survive a later legitimate grant.
//!
//! The ledger does not verify that a delegator holds the permission it is delegating — it
//! cannot, because it does not hold the policy. That check lives in
//! [`crate::pdp::PolicyDecisionPoint::grant_delegation`], and it is re-run at every decision,
//! which is what makes a chain collapse when the underlying policy is retired.
//!
//! # One trusted construction path
//!
//! A grant confers authority: it is what lets an actor act on someone else's permission. So
//! neither [`DelegationGrant`] nor [`DelegationLedger`] derives `Deserialize`. If they did,
//! stored bytes would be a second construction path that reaches a live authority position
//! having run *none* of the admissibility checks a real grant runs — a hand-written ledger
//! could name any delegator and any scope, and the decision point would carry it.
//!
//! Stored bytes therefore decode into [`StoredDelegationLedger`], which is inert: it answers no
//! query, and the only thing that can be done with it is to hand it to
//! [`crate::pdp::PolicyDecisionPoint::restore`], which replays every grant through the *same*
//! admissibility derivation [`crate::pdp::PolicyDecisionPoint::grant_delegation`] uses — the
//! delegator's own current authority, non-widening scope and purpose, depth, the parent
//! requirement for a delegated-only delegator — and refuses the whole restore if any grant
//! would not be admitted today.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    domain::{
        ActionId, ActorId, ApplicationId, DelegationAuthorityGeneration, DelegationId,
        ObligationId, PurposeId, ResourceClass, RevocationEpoch,
    },
    error::AuthzError,
    policy::ResourceScope,
    wire,
};

/// The declared maximum number of grants in one chain. A root grant is depth 1.
pub const MAX_DELEGATION_DEPTH: usize = 3;

/// One delegation grant.
///
/// Not `Deserialize`; see this module's "one trusted construction path".
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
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
///
/// Not `Deserialize`; see this module's "one trusted construction path".
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct DelegationLedger {
    grants: BTreeMap<DelegationId, DelegationGrant>,
    revoked: BTreeSet<DelegationId>,
    revocation_epoch: RevocationEpoch,
    authority_generation: DelegationAuthorityGeneration,
}

/// The wire form of one grant. Every field is carried across, including the declared `depth`,
/// which restore re-derives from the parent and compares — a ledger cannot claim a shorter
/// chain than it has.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DelegationGrantWire {
    pub(crate) delegation: DelegationId,
    pub(crate) delegator: ActorId,
    pub(crate) delegate: ActorId,
    pub(crate) application: ApplicationId,
    pub(crate) resource_class: ResourceClass,
    pub(crate) resource_scope: ResourceScope,
    pub(crate) action: ActionId,
    pub(crate) purpose: PurposeId,
    pub(crate) parent: Option<DelegationId>,
    pub(crate) obligations: BTreeSet<ObligationId>,
    pub(crate) depth: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DelegationLedgerWire {
    #[serde(deserialize_with = "wire::entries")]
    grants: Vec<(DelegationId, DelegationGrantWire)>,
    revoked: BTreeSet<DelegationId>,
    revocation_epoch: RevocationEpoch,
    authority_generation: DelegationAuthorityGeneration,
}

/// A delegation ledger that has been decoded from storage but **not** proven admissible.
///
/// It deliberately exposes nothing: no lookup, no revocation check, no epoch. It is not a
/// ledger, it is a proposal. The only thing that accepts one is
/// [`crate::pdp::PolicyDecisionPoint::restore`], which re-derives every grant against the live
/// fact source and the live policy before any of it can carry a decision.
#[derive(Debug)]
pub struct StoredDelegationLedger {
    pub(crate) grants: Vec<DelegationGrantWire>,
    pub(crate) revoked: BTreeSet<DelegationId>,
    pub(crate) revocation_epoch: RevocationEpoch,
    pub(crate) authority_generation: DelegationAuthorityGeneration,
}

impl StoredDelegationLedger {
    /// Decode the canonical JSON bytes of a stored ledger. This is decoding only: it refuses a
    /// repeated or misfiled grant identifier, and nothing else. Admissibility is not decidable
    /// here, because a ledger does not hold the policy that would decide it.
    pub fn decode(stored: &str) -> Result<Self, AuthzError> {
        let wire: DelegationLedgerWire =
            serde_json::from_str(stored).map_err(|error| AuthzError::RestoreDecode {
                artifact: "delegation ledger",
                reason: error.to_string(),
            })?;
        let mut seen: BTreeSet<DelegationId> = BTreeSet::new();
        let mut grants = Vec::with_capacity(wire.grants.len());
        for (key, grant) in wire.grants {
            if key != grant.delegation {
                return Err(AuthzError::DelegationRestoreRefused {
                    delegation: grant.delegation.to_string(),
                    detail: format!("grant is filed under key {key}"),
                });
            }
            if !seen.insert(key.clone()) {
                return Err(AuthzError::DelegationRestoreRefused {
                    delegation: key.to_string(),
                    detail: "grant is declared more than once".to_owned(),
                });
            }
            grants.push(grant);
        }
        Ok(Self {
            grants,
            revoked: wire.revoked,
            revocation_epoch: wire.revocation_epoch,
            authority_generation: wire.authority_generation,
        })
    }
}

impl DelegationLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn revocation_epoch(&self) -> RevocationEpoch {
        self.revocation_epoch
    }

    pub fn authority_generation(&self) -> DelegationAuthorityGeneration {
        self.authority_generation
    }

    fn bump_authority_generation(&mut self) {
        self.authority_generation = self
            .authority_generation
            .checked_next()
            .unwrap_or(self.authority_generation);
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
    ///
    /// `pub(crate)` for exactly that reason: this method records a grant *without* the
    /// authority check, so it is not a door the crate can leave open. Outside the crate the
    /// only way to create a grant is [`crate::pdp::PolicyDecisionPoint::grant_delegation`],
    /// which runs the full derivation first.
    pub(crate) fn grant(
        &mut self,
        request: DelegationRequest,
    ) -> Result<DelegationGrant, AuthzError> {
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
        self.bump_authority_generation();
        Ok(grant)
    }

    /// Record a grant that the ledger being restored has **already revoked**, returning its
    /// derived chain depth.
    ///
    /// This is deliberately not an admission: the grant is inert history, and the caller
    /// ([`crate::pdp::PolicyDecisionPoint::restore`]) marks it revoked immediately afterwards
    /// through [`Self::restore_revocations`]. It exists so that a grant which was legitimate
    /// when issued, was then revoked, and whose policy was later retired does not make the whole
    /// snapshot unrestorable — while its structure (parent, non-widening, depth) is still
    /// derived rather than believed, because the revocation subtree is computed from exactly
    /// that structure.
    pub(crate) fn record_revoked_history(
        &mut self,
        request: DelegationRequest,
    ) -> Result<usize, AuthzError> {
        self.grant(request).map(|grant| grant.depth)
    }

    /// Adopt a stored ledger's revocation state, after every grant has already been replayed
    /// and admitted.
    ///
    /// Revocation state is authority-shaped in the negative direction, so it gets the same
    /// treatment: it is re-checked rather than trusted. Four invariants a live ledger cannot
    /// violate are enforced here.
    ///
    /// - Every revoked identifier names a grant the ledger actually holds. A revocation of
    ///   nothing is a claim that cannot be audited.
    /// - Revocation is subtree-closed: [`Self::revoke`] always takes the whole re-delegation
    ///   subtree, so a stored ledger that revokes a parent while leaving a child live is
    ///   describing a state this crate never produces — and that state is precisely the escape
    ///   the subtree rule exists to prevent.
    /// - A ledger recording revocations at revocation epoch 0 never advanced its epoch, and an
    ///   epoch that under-reports revocations is what lets a cache keep serving permits that a
    ///   revocation should have invalidated. (An *over*-stated epoch is not refused: it can only
    ///   cause recomputation, never a stale permit.)
    /// - A ledger holding grants at authority generation 0 never recorded a grant mutation, so a
    ///   cached denial could survive a grant that this snapshot claims happened.
    pub(crate) fn restore_revocations(
        &mut self,
        revoked: BTreeSet<DelegationId>,
        revocation_epoch: RevocationEpoch,
        authority_generation: DelegationAuthorityGeneration,
    ) -> Result<(), AuthzError> {
        let refuse = |detail: String| AuthzError::DelegationRevocationStateRefused { detail };
        for delegation in &revoked {
            if !self.grants.contains_key(delegation) {
                return Err(refuse(format!(
                    "revoked delegation {delegation} is not in the ledger"
                )));
            }
        }
        if !revoked.is_empty() && revocation_epoch.value() == 0 {
            return Err(refuse(
                "revocations are recorded at revocation epoch 0, which never advanced".to_owned(),
            ));
        }
        if !self.grants.is_empty() && authority_generation.value() == 0 {
            return Err(refuse(
                "grants are recorded at authority generation 0, which never advanced".to_owned(),
            ));
        }
        for grant in self.grants.values() {
            if let Some(parent) = &grant.parent
                && revoked.contains(parent)
                && !revoked.contains(&grant.delegation)
            {
                return Err(refuse(format!(
                    "delegation {} re-delegates revoked {parent} but is not itself revoked",
                    grant.delegation
                )));
            }
        }
        self.revoked = revoked;
        self.revocation_epoch = revocation_epoch;
        self.authority_generation = authority_generation;
        Ok(())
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
        self.bump_authority_generation();
        Ok(subtree.into_iter().collect())
    }
}
