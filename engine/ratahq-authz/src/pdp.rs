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

use std::collections::BTreeSet;

use crate::{
    cache::{CacheStatistics, DecisionCache},
    decision::{
        AuthoritativePermit, Authorization, Decision, DecisionRequest, DecisionTrace, DenyReason,
    },
    delegation::{DelegationGrant, DelegationLedger, DelegationRequest, MAX_DELEGATION_DEPTH},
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

    /// Rebuild a decision point from stored state.
    ///
    /// The cache and the event log deliberately start empty: a cached decision from another
    /// process was taken against freshness positions this process cannot vouch for, and an
    /// event log is an append-only record of what *this* decision point did. Restoring either
    /// would be claiming history that was not observed here.
    ///
    /// Restored state is not trusted. Every activated policy set is re-verified against its
    /// own content digest on every evaluation, so a set that arrives corrupt denies rather
    /// than being evaluated. The policy registry's *placement* — that each set is filed under
    /// the version it declares and that the active and retired pointers name versions the
    /// registry actually holds — is deserialized structure that no per-evaluation check covers,
    /// so it is re-verified here and a mismatch refuses the whole restore rather than being
    /// evaluated under a forged version pointer.
    pub fn restore(
        registry: ContextRegistry,
        policies: PolicyRegistry,
        delegations: DelegationLedger,
    ) -> Result<Self, AuthzError> {
        policies.verify_placement()?;
        Ok(Self {
            registry,
            policies,
            delegations,
            cache: DecisionCache::new(),
            log: AuthzEventLog::new(),
        })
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
        });
        Ok(version)
    }

    /// Retire the application's active version, leaving it with no policy at all.
    pub fn retire_policy(
        &mut self,
        application: &ApplicationId,
        version: PolicyVersion,
    ) -> Result<(), AuthzError> {
        self.policies.retire(application, version)?;
        self.log.append(AuthzEvent::PolicyRetired {
            application: application.clone(),
            version,
        });
        Ok(())
    }

    /// Grant a delegation.
    ///
    /// Two checks beyond the ledger's structural ones: both parties must be registered, and
    /// the delegator must *currently* hold exactly the permission it is passing on, under the
    /// application's active policy. Delegation moves authority; it never creates it.
    pub fn grant_delegation(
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
        let grant = self.delegations.grant(request)?;
        self.log.append(AuthzEvent::DelegationGranted {
            delegation: grant.delegation.clone(),
            delegator: grant.delegator.clone(),
            delegate: grant.delegate.clone(),
            depth: grant.depth,
            parent: grant.parent.clone(),
        });
        Ok(grant)
    }

    /// Revoke a grant and its subtree. The revocation epoch advances, which makes every
    /// cached decision taken before this point unservable.
    pub fn revoke_delegation(
        &mut self,
        delegation: &DelegationId,
    ) -> Result<Vec<DelegationId>, AuthzError> {
        let subtree = self.delegations.revoke(delegation)?;
        self.log.append(AuthzEvent::DelegationRevoked {
            delegation: delegation.clone(),
            subtree: subtree.clone(),
            revocation_epoch: self.delegations.revocation_epoch(),
        });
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
        match self.policies.active_digest(&request.application) {
            Some(content_digest) => Authorization::Permit(AuthoritativePermit::seal(
                policy_version,
                content_digest.to_owned(),
                obligations,
                trace,
            )),
            // A permit implies an active set existed at evaluation and still does here, so this
            // arm cannot be reached; if it somehow were, refusing is fail-closed, where issuing
            // a permit not bound to any content would not be.
            None => Authorization::Denied(decision),
        }
    }

    /// Decide one protected action. Total: there is no error arm and no permit-on-failure.
    pub fn decide(&mut self, request: &DecisionRequest) -> Decision {
        let revocation_epoch = self.delegations.revocation_epoch();
        let context_epoch = self.registry.context_epoch();
        let active_version = self.policies.active_version(&request.application);

        let (decision, from_cache) =
            match self
                .cache
                .get(request, active_version, revocation_epoch, context_epoch)
            {
                Ok(cached) => (cached, true),
                Err(_) => {
                    let fresh = self.evaluate(request, revocation_epoch, context_epoch);
                    self.cache
                        .insert(request, &fresh, revocation_epoch, context_epoch);
                    (fresh, false)
                }
            };

        let trace = decision.trace();
        self.log.append(AuthzEvent::DecisionRendered {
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
        decision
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
    /// Prohibitions are checked first and are not overridable. Then a direct rule. Then the
    /// delegation chain, walked delegate-to-delegator under a hard depth bound, requiring
    /// every intermediate delegator to be a live canonical actor with no prohibition against
    /// it, and terminating only at an actor holding the target directly.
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

        let mut chain: Vec<DelegationId> = Vec::new();
        let mut obligations: BTreeSet<ObligationId> = BTreeSet::new();
        let mut current = actor.clone();
        loop {
            // Redundant with the grant-time bound, and deliberately kept: it is the only
            // thing standing between a ledger that somehow disagrees with its own depth
            // fields and an unbounded walk.
            if chain.len() >= MAX_DELEGATION_DEPTH {
                return Resolution::DepthExceeded;
            }
            let candidates: Vec<&DelegationGrant> = self
                .delegations
                .grants_to(&current)
                .filter(|grant| grant_covers(grant, target))
                .collect();
            let live = candidates
                .iter()
                .copied()
                .find(|grant| !self.delegations.is_revoked(&grant.delegation));
            let Some(grant) = live else {
                if !candidates.is_empty() {
                    return Resolution::Revoked;
                }
                return if chain.is_empty() {
                    Resolution::Nothing
                } else {
                    Resolution::DelegatorLacksPermission
                };
            };

            chain.push(grant.delegation.clone());
            obligations.extend(grant.obligations.iter().cloned());
            current = grant.delegator.clone();

            // A delegator whose own identity has become uncertain cannot keep carrying a
            // chain: the authority was granted to a specific canonical person.
            if self.registry.actor_certainty(&current) != Some(IdentityCertainty::Canonical) {
                return Resolution::DelegatorLacksPermission;
            }
            if self.prohibition_for(set, &current, target).is_some() {
                return Resolution::DelegatorLacksPermission;
            }
            if let Some(rule) = self.permit_for(set, &current, target) {
                obligations.extend(rule.obligations.iter().cloned());
                return Resolution::Delegated {
                    chain,
                    rule: rule.rule.clone(),
                    obligations,
                };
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
