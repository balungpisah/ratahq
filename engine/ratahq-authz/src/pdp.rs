//! The policy decision point.
//!
//! [`PolicyDecisionPoint::decide`] is total: it returns a [`Decision`] for every possible
//! input and has no error arm. That is the deny-by-default spine expressed in the type
//! system — there is no `Result` a caller could `unwrap_or(permit)`, no early return that
//! skips evaluation, and no path from an internal failure to [`Decision::Permit`]. Every
//! `Permit` in this module is constructed at exactly two places: a direct rule match and a
//! fully resolved delegation chain, both of which name the exact rule that produced them.
//!
//! Evaluation order is fixed and each step can only deny:
//!
//! 1. the actor must exist, its asserted certainty must match the registry's, and that
//!    certainty must be `canonical`;
//! 2. the application must exist and belong to the named tenant;
//! 3. the resource class, the instance in it, the action, and the purpose must all be known;
//! 4. the request must name the current context epoch;
//! 5. the application must have an active policy version, and any version pin must match it;
//! 6. that version must pass its own integrity check;
//! 7. a prohibition rule wins if one matches;
//! 8. a permit rule, or a live delegation chain terminating in one, is required.
//!
//! Anything left over is [`DenyReason::NoApplicableRule`].
//!
//! # What an enforcement point must do
//!
//! [`PolicyDecisionPoint::decide`] answers the question; it does not authorize anything. An
//! enforcement point calls [`PolicyDecisionPoint::authorize`], takes the
//! [`AuthoritativePermit`] out of the returned [`Authorization`], and then — immediately before
//! the effect — hands that permit **by value** to [`PolicyDecisionPoint::admit`]. That call
//! revalidates all five bindings and returns a [`PermitToAct`], which names the obligations to
//! discharge and borrows this decision point for its whole life, so no activation, retirement,
//! grant, revocation, or further decision can slip in between the check and the effect.
//!
//! There is no step to forget: a permit that has not been admitted exposes no obligations and
//! carries no capability, and [`PermitToAct`] cannot be constructed any other way.

use std::collections::BTreeSet;

use crate::{
    cache::{CacheStatistics, DecisionCache},
    decision::{
        AuthoritativePermit, Authorization, Decision, DecisionRequest, DecisionTrace, DenyReason,
        PermitStaleness, PermitToAct,
    },
    delegation::{
        DelegationGrant, DelegationLedger, DelegationRequest, MAX_DELEGATION_DEPTH,
        StoredDelegationLedger,
    },
    digest::digest_of_value,
    domain::{
        ActionId, ActorId, ApplicationId, ContextEpoch, DelegationId, IdentityCertainty,
        ObligationId, PolicySetId, PolicyVersion, PurposeId, ResourceClass, ResourceInstance,
        RevocationEpoch, RuleId,
    },
    error::AuthzError,
    event_log::{AuthzEvent, AuthzEventLog, DecisionOutcome},
    policy::{
        ActivatedPolicySet, PolicyRegistry, PolicyRule, PolicySet, ResourceScope, RuleEffect,
    },
    registry::ContextRegistry,
    snapshot::{SealedPdpSnapshot, SnapshotSigner, SnapshotVerifyingKey, encode_pdp_snapshot},
};

/// The permission being asked about, independent of who is asking.
///
/// A decision asks about one exact instance; a delegation grant asks about a whole scope. The
/// same resolution code answers both, which is why a grant can never be checked more loosely
/// than the decision it will later carry.
#[derive(Clone, Debug, Eq, PartialEq)]
struct PermissionTarget {
    application: ApplicationId,
    resource_class: ResourceClass,
    resource_scope: ResourceScope,
    action: ActionId,
    purpose: PurposeId,
}

impl PermissionTarget {
    fn for_instance(
        application: &ApplicationId,
        resource_class: &ResourceClass,
        instance: &ResourceInstance,
        action: &ActionId,
        purpose: &PurposeId,
    ) -> Self {
        Self {
            application: application.clone(),
            resource_class: resource_class.clone(),
            resource_scope: ResourceScope::Instance {
                instance: instance.clone(),
            },
            action: action.clone(),
            purpose: purpose.clone(),
        }
    }
}

/// What resolution found. Every arm except the two permitting ones becomes a deny.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Resolution {
    DirectPermit {
        rule: RuleId,
        obligations: BTreeSet<ObligationId>,
    },
    Delegated {
        chain: Vec<DelegationId>,
        rule: RuleId,
        obligations: BTreeSet<ObligationId>,
    },
    Prohibited {
        rule: RuleId,
    },
    Revoked,
    DepthExceeded,
    DelegatorLacksPermission,
    Nothing,
}

/// Do two resource scopes have any instance in common?
fn scopes_overlap(left: &ResourceScope, right: &ResourceScope) -> bool {
    match (left, right) {
        (ResourceScope::AnyInstance, _) | (_, ResourceScope::AnyInstance) => true,
        (ResourceScope::Instance { instance: a }, ResourceScope::Instance { instance: b }) => {
            a == b
        }
    }
}

/// Does this rule reach the whole target for this actor?
fn rule_covers(rule: &PolicyRule, actor: &ActorId, target: &PermissionTarget) -> bool {
    &rule.actor == actor
        && rule.application == target.application
        && rule.resource_class == target.resource_class
        && target.resource_scope.is_within(&rule.resource_scope)
        && rule.action == target.action
        && rule.purpose == target.purpose
}

/// Does this rule reach the target on every dimension except purpose?
fn rule_covers_except_purpose(
    rule: &PolicyRule,
    actor: &ActorId,
    target: &PermissionTarget,
) -> bool {
    &rule.actor == actor
        && rule.application == target.application
        && rule.resource_class == target.resource_class
        && target.resource_scope.is_within(&rule.resource_scope)
        && rule.action == target.action
}

fn grant_covers(grant: &DelegationGrant, target: &PermissionTarget) -> bool {
    grant.application == target.application
        && grant.resource_class == target.resource_class
        && target.resource_scope.is_within(&grant.resource_scope)
        && grant.action == target.action
        && grant.purpose == target.purpose
}

fn grant_covers_except_purpose(grant: &DelegationGrant, target: &PermissionTarget) -> bool {
    grant.application == target.application
        && grant.resource_class == target.resource_class
        && target.resource_scope.is_within(&grant.resource_scope)
        && grant.action == target.action
}

/// The digest used when a request cannot be canonically encoded. It is a literal, not a hash,
/// so it can never collide with a real digest and can never be mistaken for one.
const REQUEST_DIGEST_UNAVAILABLE: &str = "request-digest-unavailable";

/// The four components of the contract's decision architecture, wired together: the policy
/// information point ([`ContextRegistry`]), the policy administration point
/// ([`PolicyRegistry`]), the delegation ledger, and the decision cache, plus the event log.
///
/// This is *not* the policy enforcement point. It decides; it does not mediate the operation,
/// discharge obligations, or prevent bypass through another API. See the crate documentation.
#[derive(Clone, Debug)]
pub struct PolicyDecisionPoint {
    registry: ContextRegistry,
    policies: PolicyRegistry,
    delegations: DelegationLedger,
    cache: DecisionCache,
    log: AuthzEventLog,
}

impl Default for PolicyDecisionPoint {
    fn default() -> Self {
        Self::new()
    }
}

impl PolicyDecisionPoint {
    pub fn new() -> Self {
        Self {
            registry: ContextRegistry::new(),
            policies: PolicyRegistry::new(),
            delegations: DelegationLedger::new(),
            cache: DecisionCache::new(),
            log: AuthzEventLog::new(),
        }
    }

    /// A decision point whose two bounded in-memory collections are given explicitly declared
    /// capacities rather than the crate defaults ([`crate::cache::MAX_CACHED_DECISIONS`] and
    /// [`crate::event_log::MAX_EVENT_LOG_RECORDS`]).
    ///
    /// Both bounds exist because both collections grow with caller-driven volume. They fail in
    /// opposite directions on purpose: the cache **evicts**, because a recomputed decision is
    /// exactly as correct as a cached one, while the log **refuses**, because a decision whose
    /// audit record could not be kept must not become a permit. Declaring a capacity is
    /// therefore an operational choice about memory, never about strictness.
    pub fn with_declared_capacities(cached_decisions: usize, event_log_records: usize) -> Self {
        Self {
            registry: ContextRegistry::new(),
            policies: PolicyRegistry::new(),
            delegations: DelegationLedger::new(),
            cache: DecisionCache::with_capacity(cached_decisions),
            log: AuthzEventLog::with_capacity(event_log_records),
        }
    }

    /// Rebuild a decision point from stored state.
    ///
    /// Production callers should use [`Self::restore_sealed`] instead, which verifies a
    /// custody-separated ed25519 signature before this path runs. This constructor accepts
    /// already-decoded components and revalidates structure and admissibility, but an unsigned
    /// yet coherent snapshot can still roll back policy retirement or other administrative
    /// history.
    ///
    /// The cache and the event log deliberately start empty: a cached decision from another
    /// process was taken against freshness positions this process cannot vouch for, and an
    /// event log is an append-only record of what *this* decision point did. Restoring either
    /// would be claiming history that was not observed here.
    ///
    /// Restored state is not trusted, and the delegation ledger is the sharpest case.
    ///
    /// A [`ContextRegistry`] and a [`PolicyRegistry`] can only exist at all by having passed
    /// their own validating constructors — neither derives `Deserialize` — so by the time they
    /// arrive here their internal invariants already hold. Placement is re-verified anyway,
    /// because it costs nothing and this is the last point before they answer decisions.
    ///
    /// The ledger is different: whether a grant is admissible is not a property of the ledger,
    /// it is a property of the ledger *together with* the fact source and the active policy,
    /// which only this type holds. So a stored ledger arrives as an inert
    /// [`StoredDelegationLedger`] and is **replayed** here. Every grant is re-derived through
    /// exactly the admissibility path [`Self::grant_delegation`] runs — both parties registered,
    /// the delegator canonical, the active policy present and integral, the delegator actually
    /// holding the permission it passes on, no widening, depth within the limit, and a parent
    /// named when the delegator's own authority is delegated rather than direct — and the
    /// derived depth must equal the depth the stored grant declares. Grants are replayed
    /// parent-before-child, so a child whose parent has not yet been admitted is refused rather
    /// than admitted on trust.
    ///
    /// Any **live** grant that would not be admitted today refuses the whole restore. That is
    /// deliberate and it is strict: a ledger holding a live grant whose underlying policy has
    /// since been retired will not restore, because admitting it and letting the decision path
    /// collapse it is exactly the trust-what-is-written-down posture this design removes.
    ///
    /// # Grants the stored ledger already revoked
    ///
    /// A grant the stored ledger records as **revoked** is not replayed through current
    /// admissibility, and that is a correctness requirement rather than a relaxation. Revocation
    /// is permanent and a revoked grant confers nothing, ever; but a grant issued legitimately
    /// under policy version 3, revoked, and then followed by the retirement of version 3 could
    /// not be re-derived today — so replaying it would make an authorization service unable to
    /// restart after an entirely ordinary policy lifecycle, on account of authority that has
    /// already been taken away. Refusing there is not fail-closed, it is fail-stuck.
    ///
    /// Such a grant is still not trusted. It goes through the ledger's full *structural*
    /// derivation — a parent that exists, no widening on any dimension, depth within the limit,
    /// and its declared depth equal to the depth its parent chain derives — because those are
    /// what make the revocation subtree meaningful. What it skips is only the part that asks
    /// whether the grant could be *issued now*: the delegator's current authority under the
    /// active policy. It is then marked revoked by
    /// `DelegationLedger::restore_revocations`, which additionally refuses a revocation set
    /// that is not subtree-closed — so no live grant can descend from one of these.
    ///
    /// The cache and the event log deliberately start empty (see above), and revocation state is
    /// adopted only after every grant is admitted.
    pub fn restore(
        registry: ContextRegistry,
        policies: PolicyRegistry,
        delegations: StoredDelegationLedger,
    ) -> Result<Self, AuthzError> {
        policies.verify_placement()?;
        let mut restored = Self {
            registry,
            policies,
            delegations: DelegationLedger::new(),
            cache: DecisionCache::new(),
            log: AuthzEventLog::new(),
        };

        // Parent-before-child. A grant declaring a depth lower than its true one sorts ahead of
        // its parent and is refused for naming an unknown parent; one declaring a depth higher
        // than its true one is refused by the depth comparison below. Neither can be admitted by
        // choosing a convenient position in the file.
        let mut pending = delegations.grants;
        pending.sort_by(|left, right| {
            left.depth
                .cmp(&right.depth)
                .then_with(|| left.delegation.cmp(&right.delegation))
        });

        for stored in pending {
            let delegation = stored.delegation.clone();
            let declared_depth = stored.depth;
            // Decided before replay, from the stored revocation set, precisely so that the
            // ordering defect this avoids cannot come back: a grant the ledger already revoked
            // must not be asked to prove it could be issued under today's policy.
            let already_revoked = delegations.revoked.contains(&delegation);
            let request = DelegationRequest {
                delegation: stored.delegation,
                delegator: stored.delegator,
                delegate: stored.delegate,
                application: stored.application,
                resource_class: stored.resource_class,
                resource_scope: stored.resource_scope,
                action: stored.action,
                purpose: stored.purpose,
                parent: stored.parent,
                obligations: stored.obligations,
            };
            let derived_depth = if already_revoked {
                // Structural derivation only: parent exists, nothing widens, depth is within the
                // limit. The grant is inert — `restore_revocations` marks it revoked below, and
                // refuses the whole restore if the revocation set is not subtree-closed.
                restored.delegations.record_revoked_history(request)
            } else {
                restored.admit_delegation(request).map(|grant| grant.depth)
            }
            .map_err(|source| AuthzError::DelegationRestoreRefused {
                delegation: delegation.to_string(),
                detail: source.to_string(),
            })?;
            if derived_depth != declared_depth {
                return Err(AuthzError::DelegationRestoreRefused {
                    delegation: delegation.to_string(),
                    detail: format!(
                        "declares chain depth {declared_depth}, but its parent chain derives \
                         {derived_depth}"
                    ),
                });
            }
        }

        restored.delegations.restore_revocations(
            delegations.revoked,
            delegations.revocation_epoch,
            delegations.authority_generation,
        )?;
        Ok(restored)
    }

    /// Write the canonical snapshot without allocating nested JSON strings or signing it.
    pub fn write_snapshot(&self, writer: impl std::io::Write) -> serde_json::Result<()> {
        crate::snapshot::write_pdp_snapshot(
            writer,
            &self.registry,
            &self.policies,
            &self.delegations,
        )
    }

    /// Seal the durable authority state for persistence under a custody-held signing key.
    ///
    /// The snapshot covers the context registry, policy registry, and delegation ledger
    /// (including revocations) — the same components [`Self::restore`] accepts. The decision
    /// cache and event log are intentionally omitted: they are process-local and start empty on
    /// restore.
    pub fn seal(&self, signer: &SnapshotSigner) -> Result<SealedPdpSnapshot, AuthzError> {
        let snapshot = encode_pdp_snapshot(&self.registry, &self.policies, &self.delegations)?;
        let signature_hex = signer.sign_snapshot(&snapshot);
        Ok(SealedPdpSnapshot {
            snapshot,
            signature_hex,
        })
    }

    /// Rehydrate a decision point from a signed snapshot.
    ///
    /// Verifies the domain-separated ed25519 signature, then runs the same structural
    /// revalidation as [`Self::restore`]. Public callers must use this path; unsealed restore is
    /// for tests and internal callers that already hold validated components.
    pub fn restore_sealed(
        sealed: &SealedPdpSnapshot,
        verifying_key: &SnapshotVerifyingKey,
    ) -> Result<Self, AuthzError> {
        if sealed.signature_hex.is_empty() {
            return Err(AuthzError::SnapshotSignatureInvalid {
                detail: "signature is missing".to_owned(),
            });
        }
        verifying_key.verify_snapshot(&sealed.snapshot, &sealed.signature_hex)?;
        let (registry, policies, delegations) =
            crate::snapshot::decode_pdp_snapshot(&sealed.snapshot)?;
        Self::restore(registry, policies, delegations)
    }

    pub fn registry(&self) -> &ContextRegistry {
        &self.registry
    }

    /// Mutable access to the fact source. Certainty changes and epoch advances made through
    /// it are picked up by the very next decision, and invalidate the cache by moving the
    /// context epoch.
    pub fn registry_mut(&mut self) -> &mut ContextRegistry {
        &mut self.registry
    }

    pub fn policies(&self) -> &PolicyRegistry {
        &self.policies
    }

    pub fn delegations(&self) -> &DelegationLedger {
        &self.delegations
    }

    pub fn event_log(&self) -> &AuthzEventLog {
        &self.log
    }

    pub fn cache_statistics(&self) -> CacheStatistics {
        self.cache.statistics()
    }

    pub fn cached_decision_count(&self) -> usize {
        self.cache.len()
    }

    /// Activate a policy set and append the activation event.
    pub fn activate_policy(&mut self, set: PolicySet) -> Result<PolicyVersion, AuthzError> {
        // Before the state changes, not after: an activation that could not be recorded must not
        // have happened at all.
        self.log.ensure_capacity()?;
        let application = set.application.clone();
        let policy_set = set.policy_set.clone();
        let superseded = self.policies.active_version(&application);
        let version = self.policies.activate(set)?;
        let content_digest = self
            .policies
            .active_digest(&application)
            .unwrap_or_default()
            .to_owned();
        self.log.append(AuthzEvent::PolicyActivated {
            application,
            policy_set,
            version,
            content_digest,
            superseded,
        })?;
        Ok(version)
    }

    /// Retire the application's active version, leaving it with no policy at all.
    pub fn retire_policy(
        &mut self,
        application: &ApplicationId,
        version: PolicyVersion,
    ) -> Result<(), AuthzError> {
        self.log.ensure_capacity()?;
        self.policies.retire(application, version)?;
        self.log.append(AuthzEvent::PolicyRetired {
            application: application.clone(),
            version,
        })?;
        Ok(())
    }

    /// Grant a delegation.
    ///
    /// Two checks beyond the ledger's structural ones: both parties must be registered, and
    /// the delegator must *currently* hold exactly the permission it is passing on, under the
    /// application's active policy. Delegation moves authority; it never creates it. The
    /// ledger's authority generation advances, so a cached denial of this actor cannot survive.
    pub fn grant_delegation(
        &mut self,
        request: DelegationRequest,
    ) -> Result<DelegationGrant, AuthzError> {
        self.log.ensure_capacity()?;
        let grant = self.admit_delegation(request)?;
        self.log.append(AuthzEvent::DelegationGranted {
            delegation: grant.delegation.clone(),
            delegator: grant.delegator.clone(),
            delegate: grant.delegate.clone(),
            depth: grant.depth,
            parent: grant.parent.clone(),
        })?;
        Ok(grant)
    }

    /// The complete admissibility derivation for one grant, with no event appended.
    ///
    /// This is the single definition of "may this grant exist", shared by
    /// [`Self::grant_delegation`] and by [`Self::restore`]'s replay. Keeping it in one place is
    /// the point: a restore path with its own, weaker copy of these checks is exactly the defect
    /// this factoring removes, and a check added here is a check restore inherits.
    fn admit_delegation(
        &mut self,
        request: DelegationRequest,
    ) -> Result<DelegationGrant, AuthzError> {
        // Structural shape first: a widening or over-deep re-delegation is reported as what
        // it is, rather than as the missing permission that is only its consequence.
        self.delegations.validate_grant(&request)?;
        for actor in [&request.delegator, &request.delegate] {
            if self.registry.actor_certainty(actor).is_none() {
                return Err(AuthzError::UnknownActor {
                    actor: actor.to_string(),
                });
            }
        }
        if self.registry.actor_certainty(&request.delegator) != Some(IdentityCertainty::Canonical) {
            return Err(AuthzError::DelegatorLacksPermission {
                delegation: request.delegation.to_string(),
                delegator: request.delegator.to_string(),
            });
        }
        let Some(set) = self.policies.active(&request.application) else {
            return Err(AuthzError::NoActivePolicy {
                application: request.application.to_string(),
            });
        };
        set.verify_integrity()?;
        let target = PermissionTarget {
            application: request.application.clone(),
            resource_class: request.resource_class.clone(),
            resource_scope: request.resource_scope.clone(),
            action: request.action.clone(),
            purpose: request.purpose.clone(),
        };
        let resolution = self.resolve(set, &request.delegator, &target);
        let holds_directly = matches!(resolution, Resolution::DirectPermit { .. });
        let holds = holds_directly || matches!(resolution, Resolution::Delegated { .. });
        if !holds {
            return Err(AuthzError::DelegatorLacksPermission {
                delegation: request.delegation.to_string(),
                delegator: request.delegator.to_string(),
            });
        }
        // A delegator that holds the permission only through a delegation (not directly) is
        // passing on borrowed authority. If it re-delegated with no parent, the new grant would
        // be recorded as a root and would escape subtree revocation of the grant it actually
        // depends on. Such a re-delegation must name a parent so that revoking the delegator's
        // own grant reaches it. `validate_grant` has already checked that the named parent's
        // delegate is this delegator and that the child does not widen it.
        if !holds_directly && request.parent.is_none() {
            return Err(AuthzError::DelegatedAuthorityRequiresParent {
                delegation: request.delegation.to_string(),
                delegator: request.delegator.to_string(),
            });
        }
        // A named parent is the path this grant will walk. If that lineage is dead, refuse
        // rather than letting a sibling grant to the same delegator stand in for it.
        if let Some(parent_id) = &request.parent {
            let Some(parent) = self.delegations.get(parent_id) else {
                return Err(AuthzError::UnknownParentDelegation {
                    delegation: request.delegation.to_string(),
                    parent: parent_id.to_string(),
                });
            };
            if !matches!(
                self.walk_declared_parent_lineage(set, parent, &target),
                Resolution::Delegated { .. }
            ) {
                return Err(AuthzError::DelegatorLacksPermission {
                    delegation: request.delegation.to_string(),
                    delegator: request.delegator.to_string(),
                });
            }
        }
        self.delegations.grant(request)
    }

    /// Revoke a grant and its subtree. The revocation epoch and the delegation-authority
    /// generation both advance, which makes every cached decision taken before this point
    /// unservable.
    pub fn revoke_delegation(
        &mut self,
        delegation: &DelegationId,
    ) -> Result<Vec<DelegationId>, AuthzError> {
        self.log.ensure_capacity()?;
        let subtree = self.delegations.revoke(delegation)?;
        self.log.append(AuthzEvent::DelegationRevoked {
            delegation: delegation.clone(),
            subtree: subtree.clone(),
            revocation_epoch: self.delegations.revocation_epoch(),
        })?;
        Ok(subtree)
    }

    /// Decide one protected action and, on a permit, return an *authoritative* permit.
    ///
    /// [`Self::decide`] returns a [`Decision`], which is a serializable **report**: it
    /// round-trips through serde and can be rebuilt by anyone, so a `Decision::Permit` is
    /// evidence of what was decided, not authority to act. An enforcement point must instead
    /// require an [`AuthoritativePermit`], which has no public constructor and no `Deserialize`
    /// and can only be minted here, bound to the exact content digest of the active policy set.
    ///
    /// [`Authorization::Permit`] is that permit. [`Authorization::Denied`] carries the report for
    /// anything that is not an authoritative permit: an ordinary deny, and — defensively — the
    /// impossible case of a permit whose active policy digest could not be read, which is
    /// refused rather than issued unbound.
    ///
    /// A permit is bound but not eternal, and on its own it confers nothing at all: it names no
    /// obligations and has no "act" operation. To act, the enforcement side must hand it to
    /// [`Self::admit`], which revalidates it and returns the short-lived
    /// [`PermitToAct`]. See [`AuthoritativePermit`].
    pub fn authorize(&mut self, request: &DecisionRequest) -> Authorization {
        let decision = self.decide(request);
        let (policy_version, obligations, trace) = match &decision {
            Decision::Permit {
                policy_version,
                obligations,
                trace,
            } => (*policy_version, obligations.clone(), trace.clone()),
            Decision::Deny { .. } => return Authorization::Denied(decision),
        };
        let revocation_epoch = self.delegations.revocation_epoch();
        let context_epoch = self.registry.context_epoch();
        let authority_generation = self.delegations.authority_generation();
        match self.policies.active_digest(&request.application) {
            Some(content_digest) => Authorization::Permit(AuthoritativePermit::seal(
                request.application.clone(),
                policy_version,
                content_digest.to_owned(),
                revocation_epoch,
                context_epoch,
                authority_generation,
                obligations,
                trace,
            )),
            // A permit implies an active set existed at evaluation and still does here, so this
            // arm cannot be reached; if it somehow were, refusing is fail-closed, where issuing
            // a permit not bound to any content would not be.
            None => Authorization::Denied(decision),
        }
    }

    /// Consume a minted permit, revalidate it against the state that holds *now*, and return the
    /// short-lived proof that is the only thing in this crate conferring the right to act.
    ///
    /// This is the operative call, and it is not optional: an [`AuthoritativePermit`] on its own
    /// names no obligations and authorizes nothing, and [`PermitToAct`] has no other
    /// constructor. Revalidation therefore cannot be forgotten — it is the step that produces
    /// the capability, not a check placed beside it.
    ///
    /// The proof borrows `self`, so for as long as it is held nothing can activate, retire,
    /// grant, revoke, or even decide (all of which take `&mut self`). The window between the
    /// check and the effect is closed by the borrow checker rather than by convention.
    ///
    /// The permit is taken by value, and a refused admission **destroys** it: the state it was
    /// minted under has moved, so there is nothing left to retry, and returning it would only
    /// hand back a value whose single use has been spent. A caller that admits successfully but
    /// then decides not to act can get the permit back with [`PermitToAct::release`] and admit it
    /// again later, which revalidates again.
    pub fn admit(&self, permit: AuthoritativePermit) -> Result<PermitToAct<'_>, PermitStaleness> {
        self.revalidate(&permit)?;
        Ok(PermitToAct::hold(permit))
    }

    /// Check a previously minted permit against the state that holds *now*, without consuming
    /// it. This is the inspection form — an operator asking "would this still be admitted?".
    /// Acting requires [`Self::admit`], which performs this same check and is the only source of
    /// the capability.
    ///
    /// Minting a permit proves the decision point permitted a request at one instant. It cannot
    /// prove anything about a later instant, and the gap between the two is where a replay
    /// lives: a permit held across a policy retirement, a re-activation, a delegation
    /// revocation, or an identity-certainty change still looks exactly as valid as the moment it
    /// was issued. The permit records every position it was minted at precisely so this
    /// comparison is possible, and this method is the operation the enforcement side must call
    /// before acting on one.
    ///
    /// All four bindings are compared, and the order is deliberate: the policy identity first
    /// (absent, then version, then content — so a retirement is reported as a retirement rather
    /// than as a content change), then the two freshness epochs.
    pub fn revalidate(&self, permit: &AuthoritativePermit) -> Result<(), PermitStaleness> {
        let Some(active) = self.policies.active(permit.application()) else {
            return Err(PermitStaleness::PolicyAbsent);
        };
        if active.version() != permit.policy_version() {
            return Err(PermitStaleness::PolicyVersionMoved);
        }
        if active.content_digest != permit.content_digest() {
            return Err(PermitStaleness::PolicyContentChanged);
        }
        if self.delegations.revocation_epoch() != permit.revocation_epoch() {
            return Err(PermitStaleness::RevocationEpochMoved);
        }
        if self.registry.context_epoch() != permit.context_epoch() {
            return Err(PermitStaleness::ContextEpochMoved);
        }
        if self.delegations.authority_generation() != permit.authority_generation() {
            return Err(PermitStaleness::DelegationAuthorityMoved);
        }
        // A saturated axis cannot advance, so equality no longer proves that nothing moved: a
        // revocation at a saturated revocation epoch leaves the epoch where it was. The cache
        // already treats such an axis as never fresh; a held permit gets the same disposition.
        if permit.revocation_epoch().is_saturated()
            || permit.context_epoch().is_saturated()
            || permit.authority_generation().is_saturated()
        {
            return Err(PermitStaleness::FreshnessAxisSaturated);
        }
        Ok(())
    }

    /// Decide one protected action. Total: there is no error arm and no permit-on-failure.
    ///
    /// A decision that cannot be recorded is not rendered. When the event log has reached its
    /// declared capacity every decision denies with [`DenyReason::EvaluationFailure`], because
    /// the alternative — permitting an effect whose audit record was silently dropped — is the
    /// one outcome an authorization component must never produce.
    pub fn decide(&mut self, request: &DecisionRequest) -> Decision {
        let revocation_epoch = self.delegations.revocation_epoch();
        let context_epoch = self.registry.context_epoch();
        let active_version = self.policies.active_version(&request.application);
        let authority_generation = self.delegations.authority_generation();

        if self.log.is_full() {
            return self.unrecordable(request, revocation_epoch, context_epoch);
        }

        let (decision, from_cache) = match self.cache.get(
            request,
            active_version,
            revocation_epoch,
            context_epoch,
            authority_generation,
        ) {
            Ok(cached) => (cached, true),
            Err(_) => {
                let fresh = self.evaluate(request, revocation_epoch, context_epoch);
                self.cache.insert(
                    request,
                    &fresh,
                    revocation_epoch,
                    context_epoch,
                    authority_generation,
                );
                (fresh, false)
            }
        };

        let trace = decision.trace();
        let recorded = self.log.append(AuthzEvent::DecisionRendered {
            request_digest: trace.request_digest.clone(),
            outcome: if decision.is_permit() {
                DecisionOutcome::Permit
            } else {
                DecisionOutcome::Deny
            },
            deny_reason: decision.deny_reason(),
            policy_version: trace.policy_version,
            revocation_epoch,
            context_epoch,
            from_cache,
        });
        // Capacity was checked above and exactly one record is appended, so this cannot fail;
        // if it ever did, the decision is still not allowed to escape unrecorded.
        if recorded.is_err() {
            return self.unrecordable(request, revocation_epoch, context_epoch);
        }
        decision
    }

    /// The deny returned when a decision cannot be written to the event log.
    fn unrecordable(
        &self,
        request: &DecisionRequest,
        revocation_epoch: RevocationEpoch,
        context_epoch: ContextEpoch,
    ) -> Decision {
        let request_digest =
            digest_of_value(request).unwrap_or_else(|_| REQUEST_DIGEST_UNAVAILABLE.to_owned());
        deny(
            DenyReason::EvaluationFailure,
            Trace {
                request_digest,
                revocation_epoch,
                context_epoch,
                ..Trace::default()
            },
        )
    }

    fn evaluate(
        &self,
        request: &DecisionRequest,
        revocation_epoch: RevocationEpoch,
        context_epoch: ContextEpoch,
    ) -> Decision {
        // A request that cannot be canonically encoded has no cache key and no audit
        // identity. It denies rather than being decided under a placeholder identity.
        let Ok(request_digest) = digest_of_value(request) else {
            return deny(
                DenyReason::EvaluationFailure,
                Trace {
                    request_digest: REQUEST_DIGEST_UNAVAILABLE.to_owned(),
                    revocation_epoch,
                    context_epoch,
                    ..Trace::default()
                },
            );
        };
        let base = Trace {
            request_digest,
            revocation_epoch,
            context_epoch,
            ..Trace::default()
        };

        // 1. actor
        let Some(certainty) = self.registry.actor_certainty(&request.actor) else {
            return deny(DenyReason::UnknownActor, base);
        };
        if certainty != request.actor_certainty {
            return deny(DenyReason::ActorCertaintyDisagreement, base);
        }
        if !certainty.may_act() {
            return deny(DenyReason::ActorIdentityUncertain, base);
        }

        // 2. tenant and application
        let Some(tenant) = self.registry.tenant_of(&request.application) else {
            return deny(DenyReason::UnknownApplication, base);
        };
        if tenant != &request.tenant {
            return deny(DenyReason::TenantApplicationMismatch, base);
        }

        // 3. resource, action, purpose
        if !self.registry.knows_resource_class(&request.resource_class) {
            return deny(DenyReason::UnknownResourceClass, base);
        }
        if !self
            .registry
            .knows_resource_instance(&request.resource_class, &request.resource_instance)
        {
            return deny(DenyReason::UnknownResourceInstance, base);
        }
        if !self.registry.knows_action(&request.action) {
            return deny(DenyReason::UnknownAction, base);
        }
        if !self.registry.knows_purpose(&request.purpose) {
            return deny(DenyReason::UnknownPurpose, base);
        }

        // 4. freshness of the surrounding context
        if request.context_epoch != context_epoch {
            return deny(DenyReason::StaleContextEpoch, base);
        }

        // 5. a current policy version
        let Some(set) = self.policies.active(&request.application) else {
            let reason = match request.expected_policy_version {
                None => DenyReason::PolicyAbsent,
                Some(pinned) => {
                    if self.policies.is_known_version(&request.application, pinned) {
                        DenyReason::PolicyVersionRetired
                    } else {
                        DenyReason::PolicyVersionUnknown
                    }
                }
            };
            return deny(reason, base);
        };
        let named = Trace {
            policy_set: Some(set.policy_set().clone()),
            policy_version: Some(set.version()),
            ..base.clone()
        };

        // 6. the version must still be what it says it is
        if set.verify_integrity().is_err() {
            return deny(DenyReason::EvaluationFailure, named);
        }

        if let Some(pinned) = request.expected_policy_version
            && pinned != set.version()
        {
            let reason = if self.policies.is_known_version(&request.application, pinned) {
                DenyReason::PolicyVersionRetired
            } else {
                DenyReason::PolicyVersionUnknown
            };
            return deny(reason, named);
        }

        // 7 and 8. prohibition, then permission, then delegation
        let target = PermissionTarget::for_instance(
            &request.application,
            &request.resource_class,
            &request.resource_instance,
            &request.action,
            &request.purpose,
        );
        match self.resolve(set, &request.actor, &target) {
            Resolution::Prohibited { rule } => deny(
                DenyReason::ExplicitProhibition,
                Trace {
                    matched_rule: Some(rule),
                    ..named
                },
            ),
            Resolution::DirectPermit { rule, obligations } => Decision::Permit {
                policy_version: set.version(),
                obligations,
                trace: Trace {
                    matched_rule: Some(rule),
                    ..named
                }
                .finish(None),
            },
            Resolution::Delegated {
                chain,
                rule,
                obligations,
            } => Decision::Permit {
                policy_version: set.version(),
                obligations,
                trace: Trace {
                    matched_rule: Some(rule),
                    delegation_chain: chain,
                    ..named
                }
                .finish(None),
            },
            Resolution::Revoked => deny(DenyReason::DelegationRevoked, named),
            Resolution::DepthExceeded => deny(DenyReason::DelegationDepthExceeded, named),
            Resolution::DelegatorLacksPermission => {
                deny(DenyReason::DelegationDelegatorLacksPermission, named)
            }
            Resolution::Nothing => {
                // Distinguish "you asked for the wrong purpose" from "nothing was ever said".
                // Both deny; only one tells the operator to look at the purpose.
                let purpose_only = set.set.rules.values().any(|rule| {
                    rule.effect == RuleEffect::Permit
                        && rule_covers_except_purpose(rule, &request.actor, &target)
                        && rule.purpose != target.purpose
                }) || self.delegations.grants_to(&request.actor).any(|grant| {
                    !self.delegations.is_revoked(&grant.delegation)
                        && grant_covers_except_purpose(grant, &target)
                        && grant.purpose != target.purpose
                });
                if purpose_only {
                    deny(DenyReason::PurposeMismatch, named)
                } else {
                    deny(DenyReason::NoApplicableRule, named)
                }
            }
        }
    }

    /// Resolve whether `actor` holds `target` under `set`.
    ///
    /// Prohibitions are checked first and are not overridable. Then a direct rule. Then each
    /// live covering grant to the actor is tried as a candidate: that candidate's **declared
    /// `parent` lineage** is walked, accumulating that path's obligations, without substituting
    /// a sibling grant to the same actor. An invalid first candidate does not mask a later
    /// valid complete path. Prohibitions on the actor and [`MAX_DELEGATION_DEPTH`] still win.
    fn resolve(
        &self,
        set: &ActivatedPolicySet,
        actor: &ActorId,
        target: &PermissionTarget,
    ) -> Resolution {
        if let Some(rule) = self.prohibition_for(set, actor, target) {
            return Resolution::Prohibited { rule };
        }
        if let Some(rule) = self.permit_for(set, actor, target) {
            return Resolution::DirectPermit {
                obligations: rule.obligations.clone(),
                rule: rule.rule.clone(),
            };
        }

        let covering: Vec<DelegationId> = self
            .delegations
            .grants_to(actor)
            .filter(|grant| grant_covers(grant, target))
            .map(|grant| grant.delegation.clone())
            .collect();
        let live: Vec<DelegationId> = covering
            .iter()
            .filter(|id| !self.delegations.is_revoked(id))
            .cloned()
            .collect();
        if live.is_empty() {
            return if covering.is_empty() {
                Resolution::Nothing
            } else {
                Resolution::Revoked
            };
        }

        let mut saw_depth = false;
        let mut saw_revoked = false;
        for candidate_id in live {
            let Some(grant) = self.delegations.get(&candidate_id) else {
                continue;
            };
            match self.walk_declared_parent_lineage(set, grant, target) {
                Resolution::Delegated {
                    chain,
                    rule,
                    obligations,
                } => {
                    return Resolution::Delegated {
                        chain,
                        rule,
                        obligations,
                    };
                }
                Resolution::DepthExceeded => saw_depth = true,
                Resolution::Revoked => saw_revoked = true,
                Resolution::DelegatorLacksPermission
                | Resolution::Nothing
                | Resolution::DirectPermit { .. }
                | Resolution::Prohibited { .. } => {}
            }
        }

        if saw_depth {
            Resolution::DepthExceeded
        } else if saw_revoked {
            Resolution::Revoked
        } else {
            Resolution::DelegatorLacksPermission
        }
    }

    /// Walk `start` through each declared `parent`, accumulating that path's obligations.
    ///
    /// This does not look up "the first live grant to the current actor". A root (no parent)
    /// terminates only if its delegator holds a direct permit.
    fn walk_declared_parent_lineage(
        &self,
        set: &ActivatedPolicySet,
        start: &DelegationGrant,
        target: &PermissionTarget,
    ) -> Resolution {
        let mut chain: Vec<DelegationId> = Vec::new();
        let mut obligations: BTreeSet<ObligationId> = BTreeSet::new();
        let mut current_id = start.delegation.clone();
        loop {
            if chain.len() >= MAX_DELEGATION_DEPTH {
                return Resolution::DepthExceeded;
            }
            let Some(grant) = self.delegations.get(&current_id) else {
                return Resolution::DelegatorLacksPermission;
            };
            if self.delegations.is_revoked(&grant.delegation) {
                return Resolution::Revoked;
            }
            if !grant_covers(grant, target) {
                return Resolution::DelegatorLacksPermission;
            }

            chain.push(grant.delegation.clone());
            obligations.extend(grant.obligations.iter().cloned());

            let delegator = grant.delegator.clone();
            let parent = grant.parent.clone();
            if self.registry.actor_certainty(&delegator) != Some(IdentityCertainty::Canonical) {
                return Resolution::DelegatorLacksPermission;
            }
            if self.prohibition_for(set, &delegator, target).is_some() {
                return Resolution::DelegatorLacksPermission;
            }
            match parent {
                Some(parent_id) => current_id = parent_id,
                None => {
                    if let Some(rule) = self.permit_for(set, &delegator, target) {
                        obligations.extend(rule.obligations.iter().cloned());
                        return Resolution::Delegated {
                            chain,
                            rule: rule.rule.clone(),
                            obligations,
                        };
                    }
                    return Resolution::DelegatorLacksPermission;
                }
            }
        }
    }

    fn prohibition_for(
        &self,
        set: &ActivatedPolicySet,
        actor: &ActorId,
        target: &PermissionTarget,
    ) -> Option<RuleId> {
        set.set
            .rules
            .values()
            .find(|rule| {
                rule.effect == RuleEffect::Prohibit
                    && &rule.actor == actor
                    && rule.application == target.application
                    && rule.resource_class == target.resource_class
                    && rule.action == target.action
                    && rule.purpose == target.purpose
                    && scopes_overlap(&rule.resource_scope, &target.resource_scope)
            })
            .map(|rule| rule.rule.clone())
    }

    fn permit_for<'a>(
        &self,
        set: &'a ActivatedPolicySet,
        actor: &ActorId,
        target: &PermissionTarget,
    ) -> Option<&'a PolicyRule> {
        set.set
            .rules
            .values()
            .find(|rule| rule.effect == RuleEffect::Permit && rule_covers(rule, actor, target))
    }
}

/// Trace under construction. Kept private so a trace can only be produced by an evaluation.
#[derive(Clone, Debug, Default)]
struct Trace {
    request_digest: String,
    policy_set: Option<PolicySetId>,
    policy_version: Option<PolicyVersion>,
    matched_rule: Option<RuleId>,
    delegation_chain: Vec<DelegationId>,
    revocation_epoch: RevocationEpoch,
    context_epoch: ContextEpoch,
}

impl Trace {
    fn finish(self, deny_reason: Option<DenyReason>) -> DecisionTrace {
        DecisionTrace {
            request_digest: self.request_digest,
            policy_set: self.policy_set,
            policy_version: self.policy_version,
            matched_rule: self.matched_rule,
            delegation_chain: self.delegation_chain,
            revocation_epoch: self.revocation_epoch,
            context_epoch: self.context_epoch,
            deny_reason,
        }
    }
}

fn deny(reason: DenyReason, trace: Trace) -> Decision {
    Decision::Deny {
        reason,
        trace: trace.finish(Some(reason)),
    }
}

#[cfg(test)]
mod sealed_snapshot_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::{
        domain::{ApplicationId, PolicySetId, PolicyVersion, TenantId},
        snapshot::{PdpSnapshotWire, SnapshotSigner, SnapshotVerifyingKey},
    };

    fn test_snapshot_authority() -> (SnapshotSigner, SnapshotVerifyingKey) {
        let secret = [0x44_u8; 32];
        let signer = SnapshotSigner::from_custody_secret(secret);
        let verifying =
            SnapshotVerifyingKey::from_configured_hex(&signer.verification_key_hex()).unwrap();
        (signer, verifying)
    }

    fn minimal_pdp() -> PolicyDecisionPoint {
        let mut pdp = PolicyDecisionPoint::new();
        {
            let registry = pdp.registry_mut();
            registry
                .register_actor(
                    ActorId::new("actor-owner").unwrap(),
                    IdentityCertainty::Canonical,
                )
                .unwrap();
            registry
                .register_application(
                    ApplicationId::new("app-evidence").unwrap(),
                    TenantId::new("tenant-north").unwrap(),
                )
                .unwrap();
            registry.register_action(ActionId::new("read").unwrap());
            registry.register_purpose(PurposeId::new("audit").unwrap());
        }
        let set = PolicySet::new(
            PolicySetId::new("policy-owner").unwrap(),
            ApplicationId::new("app-evidence").unwrap(),
            PolicyVersion(1),
            vec![PolicyRule {
                rule: RuleId::new("rule-owner-read").unwrap(),
                effect: RuleEffect::Permit,
                actor: ActorId::new("actor-owner").unwrap(),
                application: ApplicationId::new("app-evidence").unwrap(),
                resource_class: ResourceClass::new("evidence-receipt").unwrap(),
                resource_scope: ResourceScope::AnyInstance,
                action: ActionId::new("read").unwrap(),
                purpose: PurposeId::new("audit").unwrap(),
                obligations: BTreeSet::new(),
            }],
        )
        .unwrap();
        pdp.activate_policy(set).unwrap();
        pdp
    }

    #[test]
    fn sealed_restore_round_trips_a_signed_pdp_snapshot() {
        let pdp = minimal_pdp();

        let (signer, verifying) = test_snapshot_authority();
        let sealed = pdp.seal(&signer).unwrap();
        let restored = PolicyDecisionPoint::restore_sealed(&sealed, &verifying).unwrap();

        assert_eq!(restored.registry(), pdp.registry());
        assert_eq!(restored.policies(), pdp.policies());
        assert_eq!(restored.delegations(), pdp.delegations());
    }

    #[test]
    fn sealed_restore_refuses_a_structurally_coherent_snapshot_with_a_bad_signature() {
        let pdp = minimal_pdp();
        let (signer, verifying) = test_snapshot_authority();
        let mut sealed = pdp.seal(&signer).unwrap();
        sealed.signature_hex = "0".repeat(128);
        assert!(matches!(
            PolicyDecisionPoint::restore_sealed(&sealed, &verifying).unwrap_err(),
            AuthzError::SnapshotSignatureInvalid { .. }
        ));
    }

    #[test]
    fn sealed_restore_refuses_a_structurally_coherent_snapshot_with_a_missing_signature() {
        let pdp = minimal_pdp();
        let (signer, verifying) = test_snapshot_authority();
        let mut sealed = pdp.seal(&signer).unwrap();
        sealed.signature_hex.clear();
        assert!(matches!(
            PolicyDecisionPoint::restore_sealed(&sealed, &verifying).unwrap_err(),
            AuthzError::SnapshotSignatureInvalid { .. }
        ));
    }

    #[test]
    fn sealed_restore_refuses_a_valid_signature_from_the_wrong_key() {
        let pdp = minimal_pdp();
        let (signer, _verifying) = test_snapshot_authority();
        let sealed = pdp.seal(&signer).unwrap();
        let wrong = SnapshotVerifyingKey::from_configured_hex(&{
            let other = SnapshotSigner::from_custody_secret([0x55_u8; 32]);
            other.verification_key_hex()
        })
        .unwrap();
        assert!(matches!(
            PolicyDecisionPoint::restore_sealed(&sealed, &wrong).unwrap_err(),
            AuthzError::SnapshotSignatureInvalid { .. }
        ));
    }

    #[test]
    fn sealed_restore_refuses_an_unsigned_policy_rollback() {
        let mut pdp = minimal_pdp();
        let pre_retirement_policies = serde_json::to_string(pdp.policies()).unwrap();
        pdp.retire_policy(
            &ApplicationId::new("app-evidence").unwrap(),
            PolicyVersion(1),
        )
        .unwrap();

        let (signer, verifying) = test_snapshot_authority();
        let sealed = pdp.seal(&signer).unwrap();

        // An unsigned restore can still roll back retirement by grafting pre-retirement policies.
        let registry = pdp.registry().clone();
        let policies = PolicyRegistry::restore(&pre_retirement_policies).unwrap();
        let delegations =
            StoredDelegationLedger::decode(&serde_json::to_string(pdp.delegations()).unwrap())
                .unwrap();
        let rolled_back = PolicyDecisionPoint::restore(registry, policies, delegations).unwrap();
        assert!(
            rolled_back
                .policies()
                .active(&ApplicationId::new("app-evidence").unwrap())
                .is_some()
        );

        // The sealed path refuses the same rollback without a fresh signature.
        let mut wire: PdpSnapshotWire = serde_json::from_slice(&sealed.snapshot).unwrap();
        wire.policies = pre_retirement_policies;
        let tampered = SealedPdpSnapshot {
            snapshot: serde_json::to_vec(&wire).unwrap(),
            signature_hex: sealed.signature_hex,
        };
        assert!(matches!(
            PolicyDecisionPoint::restore_sealed(&tampered, &verifying).unwrap_err(),
            AuthzError::SnapshotSignatureInvalid { .. }
        ));
    }
}
