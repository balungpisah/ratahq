//! Behavioral contract suite for the authorization and policy module.
//!
//! The organising claim under test is the card's release gate: *every protected action
//! reaches a current policy decision, and failure denies*. Each test below names one way that
//! could fail and pins the deny.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

use pretty_assertions::assert_eq;
use ratahq_authz::{
    ActionId, ActorId, ApplicationId, Authorization, AuthzError, ContextEpoch, Decision,
    DecisionRequest, DecisionTrace, DelegationId, DelegationLedger, DelegationRequest, DenyReason,
    IdentityCertainty, MAX_DELEGATION_DEPTH, ObligationId, PolicyDecisionPoint, PolicyRegistry,
    PolicyRule, PolicySet, PolicySetId, PolicyVersion, PurposeId, ResourceClass, ResourceInstance,
    ResourceScope, RuleEffect, RuleId, TenantId,
    event_log::{AuthzEvent, DecisionOutcome},
};

// ---------------------------------------------------------------------------------------
// Fixture. One tenant, one application, one resource, two purposes, four actors.
// ---------------------------------------------------------------------------------------

const TENANT: &str = "tenant-north";
const APPLICATION: &str = "app-ledger";
const RESOURCE_CLASS: &str = "evidence-receipt";
const RESOURCE_INSTANCE: &str = "receipt-0001";
const OTHER_INSTANCE: &str = "receipt-0002";
const ACTION: &str = "read";
const PURPOSE: &str = "trust-review";
const OTHER_PURPOSE: &str = "marketing-export";
const OWNER: &str = "actor-owner";
const DELEGATE: &str = "actor-delegate";
const SUBDELEGATE: &str = "actor-subdelegate";
const OUTSIDER: &str = "actor-outsider";
const PROVISIONAL: &str = "actor-provisional";

fn actor(value: &str) -> ActorId {
    ActorId::new(value).unwrap()
}
fn tenant() -> TenantId {
    TenantId::new(TENANT).unwrap()
}
fn application() -> ApplicationId {
    ApplicationId::new(APPLICATION).unwrap()
}
fn resource_class() -> ResourceClass {
    ResourceClass::new(RESOURCE_CLASS).unwrap()
}
fn instance(value: &str) -> ResourceInstance {
    ResourceInstance::new(value).unwrap()
}
fn action() -> ActionId {
    ActionId::new(ACTION).unwrap()
}
fn purpose(value: &str) -> PurposeId {
    PurposeId::new(value).unwrap()
}
fn rule_id(value: &str) -> RuleId {
    RuleId::new(value).unwrap()
}
fn delegation_id(value: &str) -> DelegationId {
    DelegationId::new(value).unwrap()
}
fn obligation(value: &str) -> ObligationId {
    ObligationId::new(value).unwrap()
}

fn obligations(values: &[&str]) -> BTreeSet<ObligationId> {
    values.iter().map(|value| obligation(value)).collect()
}

/// A permit rule for `who`, over every instance of the class, for the primary purpose.
fn permit_rule(id: &str, who: &str, for_purpose: &str, duties: &[&str]) -> PolicyRule {
    PolicyRule {
        rule: rule_id(id),
        effect: RuleEffect::Permit,
        actor: actor(who),
        application: application(),
        resource_class: resource_class(),
        resource_scope: ResourceScope::AnyInstance,
        action: action(),
        purpose: purpose(for_purpose),
        obligations: obligations(duties),
    }
}

fn prohibit_rule(id: &str, who: &str, on_instance: &str) -> PolicyRule {
    PolicyRule {
        rule: rule_id(id),
        effect: RuleEffect::Prohibit,
        actor: actor(who),
        application: application(),
        resource_class: resource_class(),
        resource_scope: ResourceScope::Instance {
            instance: instance(on_instance),
        },
        action: action(),
        purpose: purpose(PURPOSE),
        obligations: BTreeSet::new(),
    }
}

fn policy_set(version: u64, rules: Vec<PolicyRule>) -> PolicySet {
    PolicySet::new(
        PolicySetId::new("ledger-policy").unwrap(),
        application(),
        PolicyVersion(version),
        rules,
    )
    .unwrap()
}

/// A decision point with the whole fixture registered and version 1 active, granting OWNER
/// `read` on any instance for `trust-review` with one obligation.
fn fixture() -> PolicyDecisionPoint {
    let mut pdp = PolicyDecisionPoint::new();
    {
        let registry = pdp.registry_mut();
        registry
            .register_actor(actor(OWNER), IdentityCertainty::Canonical)
            .unwrap();
        registry
            .register_actor(actor(DELEGATE), IdentityCertainty::Canonical)
            .unwrap();
        registry
            .register_actor(actor(SUBDELEGATE), IdentityCertainty::Canonical)
            .unwrap();
        registry
            .register_actor(actor(OUTSIDER), IdentityCertainty::Canonical)
            .unwrap();
        registry
            .register_actor(actor(PROVISIONAL), IdentityCertainty::Provisional)
            .unwrap();
        registry
            .register_application(application(), tenant())
            .unwrap();
        registry
            .register_resource(resource_class(), instance(RESOURCE_INSTANCE))
            .unwrap();
        registry
            .register_resource(resource_class(), instance(OTHER_INSTANCE))
            .unwrap();
        registry.register_action(action());
        registry.register_purpose(purpose(PURPOSE));
        registry.register_purpose(purpose(OTHER_PURPOSE));
    }
    pdp.activate_policy(policy_set(
        1,
        vec![permit_rule(
            "rule-owner-read",
            OWNER,
            PURPOSE,
            &["log-access"],
        )],
    ))
    .unwrap();
    pdp
}

/// A well-formed request from `who`, for the primary purpose, at the current context epoch.
fn request_for(pdp: &PolicyDecisionPoint, who: &str) -> DecisionRequest {
    DecisionRequest {
        actor: actor(who),
        actor_certainty: pdp.registry().actor_certainty(&actor(who)).unwrap(),
        tenant: tenant(),
        application: application(),
        resource_class: resource_class(),
        resource_instance: instance(RESOURCE_INSTANCE),
        action: action(),
        purpose: purpose(PURPOSE),
        context_epoch: pdp.registry().context_epoch(),
        expected_policy_version: None,
    }
}

fn assert_denied(decision: &Decision, expected: DenyReason) {
    assert_eq!(
        decision.deny_reason(),
        Some(expected),
        "expected {:?}, decision was {decision:?}",
        expected
    );
    assert!(!decision.is_permit());
}

// ---------------------------------------------------------------------------------------
// 1. Deny by default on every missing dimension.
// ---------------------------------------------------------------------------------------

#[test]
fn an_empty_decision_point_denies_a_well_formed_request() {
    // Nothing registered, nothing activated. The floor of the whole crate.
    let mut empty = PolicyDecisionPoint::new();
    let template = fixture();
    let request = request_for(&template, OWNER);
    assert_denied(&empty.decide(&request), DenyReason::UnknownActor);
}

#[test]
fn an_unknown_actor_denies() {
    let mut pdp = fixture();
    let mut request = request_for(&pdp, OWNER);
    request.actor = actor("actor-never-registered");
    assert_denied(&pdp.decide(&request), DenyReason::UnknownActor);
}

#[test]
fn an_unknown_application_denies() {
    let mut pdp = fixture();
    let mut request = request_for(&pdp, OWNER);
    request.application = ApplicationId::new("app-never-registered").unwrap();
    assert_denied(&pdp.decide(&request), DenyReason::UnknownApplication);
}

#[test]
fn a_tenant_that_does_not_own_the_application_denies() {
    let mut pdp = fixture();
    let mut request = request_for(&pdp, OWNER);
    request.tenant = TenantId::new("tenant-south").unwrap();
    assert_denied(&pdp.decide(&request), DenyReason::TenantApplicationMismatch);
}

#[test]
fn an_unknown_resource_class_or_instance_denies() {
    let mut pdp = fixture();
    let mut unknown_class = request_for(&pdp, OWNER);
    unknown_class.resource_class = ResourceClass::new("snapshot").unwrap();
    assert_denied(
        &pdp.decide(&unknown_class),
        DenyReason::UnknownResourceClass,
    );

    let mut unknown_instance = request_for(&pdp, OWNER);
    unknown_instance.resource_instance = instance("receipt-9999");
    assert_denied(
        &pdp.decide(&unknown_instance),
        DenyReason::UnknownResourceInstance,
    );
}

#[test]
fn an_unknown_action_or_purpose_denies() {
    let mut pdp = fixture();
    let mut unknown_action = request_for(&pdp, OWNER);
    unknown_action.action = ActionId::new("delete").unwrap();
    assert_denied(&pdp.decide(&unknown_action), DenyReason::UnknownAction);

    // Free text is not a purpose: an unregistered purpose identifier denies even though it
    // is a perfectly well-formed identifier.
    let mut unknown_purpose = request_for(&pdp, OWNER);
    unknown_purpose.purpose = purpose("because-i-said-so");
    assert_denied(&pdp.decide(&unknown_purpose), DenyReason::UnknownPurpose);
}

#[test]
fn an_actor_with_no_rule_denies_with_the_default_reason() {
    let mut pdp = fixture();
    let request = request_for(&pdp, OUTSIDER);
    assert_denied(&pdp.decide(&request), DenyReason::NoApplicableRule);
}

#[test]
fn an_application_with_no_active_policy_denies() {
    let mut pdp = PolicyDecisionPoint::new();
    {
        let registry = pdp.registry_mut();
        registry
            .register_actor(actor(OWNER), IdentityCertainty::Canonical)
            .unwrap();
        registry
            .register_application(application(), tenant())
            .unwrap();
        registry
            .register_resource(resource_class(), instance(RESOURCE_INSTANCE))
            .unwrap();
        registry.register_action(action());
        registry.register_purpose(purpose(PURPOSE));
    }
    let request = request_for(&pdp, OWNER);
    assert_denied(&pdp.decide(&request), DenyReason::PolicyAbsent);
}

#[test]
fn a_request_naming_a_stale_context_epoch_denies() {
    let mut pdp = fixture();
    let request = request_for(&pdp, OWNER);
    assert!(pdp.decide(&request).is_permit());

    // Session, root, or lifecycle facts moved. The same request is now deciding against
    // facts the fact source no longer vouches for.
    pdp.registry_mut().advance_context_epoch();
    assert_denied(&pdp.decide(&request), DenyReason::StaleContextEpoch);
}

// ---------------------------------------------------------------------------------------
// 2. Permit happy path, with the version pinned into the decision.
// ---------------------------------------------------------------------------------------

#[test]
fn the_permit_path_names_its_exact_policy_version_and_obligations() {
    let mut pdp = fixture();
    let request = request_for(&pdp, OWNER);
    let decision = pdp.decide(&request);
    let Decision::Permit {
        policy_version,
        obligations: duties,
        trace,
    } = decision
    else {
        panic!("expected a permit, got {decision:?}");
    };
    assert_eq!(policy_version, PolicyVersion(1));
    assert_eq!(duties, obligations(&["log-access"]));
    assert_eq!(trace.policy_version, Some(PolicyVersion(1)));
    assert_eq!(trace.matched_rule, Some(rule_id("rule-owner-read")));
    assert!(trace.delegation_chain.is_empty());
    assert_eq!(trace.deny_reason, None);
}

#[test]
fn a_version_pin_that_matches_the_active_version_permits_and_one_that_does_not_denies() {
    let mut pdp = fixture();
    let mut request = request_for(&pdp, OWNER);
    request.expected_policy_version = Some(PolicyVersion(1));
    assert!(pdp.decide(&request).is_permit());

    // A version this application never activated is unknown, not merely retired.
    let mut never = request_for(&pdp, OWNER);
    never.expected_policy_version = Some(PolicyVersion(99));
    assert_denied(&pdp.decide(&never), DenyReason::PolicyVersionUnknown);
}

// ---------------------------------------------------------------------------------------
// 3. Purpose binding.
// ---------------------------------------------------------------------------------------

#[test]
fn a_permit_for_one_purpose_does_not_carry_to_another() {
    let mut pdp = fixture();
    let mut request = request_for(&pdp, OWNER);
    request.purpose = purpose(OTHER_PURPOSE);
    // OWNER holds read-any-instance — but for trust-review, not for marketing-export.
    assert_denied(&pdp.decide(&request), DenyReason::PurposeMismatch);
}

#[test]
fn a_purpose_mismatch_is_distinguished_from_no_rule_at_all() {
    let mut pdp = fixture();
    let mut mismatched = request_for(&pdp, OWNER);
    mismatched.purpose = purpose(OTHER_PURPOSE);
    let mut absent = request_for(&pdp, OUTSIDER);
    absent.purpose = purpose(OTHER_PURPOSE);
    assert_denied(&pdp.decide(&mismatched), DenyReason::PurposeMismatch);
    assert_denied(&pdp.decide(&absent), DenyReason::NoApplicableRule);
}

// ---------------------------------------------------------------------------------------
// 4. Identity certainty.
// ---------------------------------------------------------------------------------------

#[test]
fn an_actor_whose_identity_is_uncertain_cannot_reach_a_protected_action() {
    // The provisional actor is given exactly the same rule the owner holds. The only
    // difference is the identity-certainty state, and that alone must deny.
    let mut pdp = fixture();
    pdp.activate_policy(policy_set(
        2,
        vec![
            permit_rule("rule-owner-read", OWNER, PURPOSE, &["log-access"]),
            permit_rule("rule-provisional-read", PROVISIONAL, PURPOSE, &[]),
        ],
    ))
    .unwrap();
    let request = request_for(&pdp, PROVISIONAL);
    assert_denied(&pdp.decide(&request), DenyReason::ActorIdentityUncertain);
}

#[test]
fn every_non_canonical_identity_state_denies() {
    let mut pdp = fixture();
    pdp.activate_policy(policy_set(
        2,
        vec![
            permit_rule("rule-owner-read", OWNER, PURPOSE, &["log-access"]),
            permit_rule("rule-provisional-read", PROVISIONAL, PURPOSE, &[]),
        ],
    ))
    .unwrap();
    for state in [
        IdentityCertainty::Provisional,
        IdentityCertainty::SuspectedDuplicate,
        IdentityCertainty::Contested,
        IdentityCertainty::Superseded,
        IdentityCertainty::Refused,
        IdentityCertainty::Retired,
    ] {
        pdp.registry_mut()
            .set_certainty(&actor(PROVISIONAL), state)
            .unwrap();
        let request = request_for(&pdp, PROVISIONAL);
        assert_denied(&pdp.decide(&request), DenyReason::ActorIdentityUncertain);
    }
}

#[test]
fn a_request_asserting_the_wrong_identity_certainty_denies() {
    // The caller claims the provisional actor is canonical. The registry is authoritative and
    // the disagreement itself denies — the crate never reconciles a caller's identity claim.
    let mut pdp = fixture();
    let mut request = request_for(&pdp, PROVISIONAL);
    request.actor_certainty = IdentityCertainty::Canonical;
    assert_denied(
        &pdp.decide(&request),
        DenyReason::ActorCertaintyDisagreement,
    );
}

// ---------------------------------------------------------------------------------------
// 5. Policy activation, immutability, retirement.
// ---------------------------------------------------------------------------------------

#[test]
fn activation_is_forward_only_and_a_version_is_immutable_once_activated() {
    let mut pdp = fixture();
    assert_eq!(
        pdp.activate_policy(policy_set(
            1,
            vec![permit_rule("rule-x", OWNER, PURPOSE, &[])]
        ))
        .unwrap_err(),
        AuthzError::PolicyVersionAlreadyActivated {
            application: APPLICATION.to_owned(),
            version: 1,
        }
    );
    let backwards = pdp.activate_policy(policy_set(
        0,
        vec![permit_rule("rule-x", OWNER, PURPOSE, &[])],
    ));
    assert!(matches!(
        backwards,
        Err(AuthzError::PolicyVersionNotIncreasing { .. })
    ));
}

#[test]
fn an_empty_policy_set_cannot_be_built() {
    let empty = PolicySet::new(
        PolicySetId::new("ledger-policy").unwrap(),
        application(),
        PolicyVersion(1),
        Vec::new(),
    );
    assert!(matches!(empty, Err(AuthzError::EmptyPolicySet { .. })));
}

#[test]
fn retiring_the_active_version_leaves_the_application_denying_everything() {
    let mut pdp = fixture();
    let request = request_for(&pdp, OWNER);
    assert!(pdp.decide(&request).is_permit());

    pdp.retire_policy(&application(), PolicyVersion(1)).unwrap();
    assert_denied(&pdp.decide(&request), DenyReason::PolicyAbsent);

    // And a request that pins the now-retired version says so specifically.
    let mut pinned = request_for(&pdp, OWNER);
    pinned.expected_policy_version = Some(PolicyVersion(1));
    assert_denied(&pdp.decide(&pinned), DenyReason::PolicyVersionRetired);
}

#[test]
fn activating_a_successor_retires_the_predecessor_and_a_pin_to_it_denies() {
    let mut pdp = fixture();
    pdp.activate_policy(policy_set(
        2,
        vec![permit_rule(
            "rule-owner-read",
            OWNER,
            PURPOSE,
            &["log-access"],
        )],
    ))
    .unwrap();
    let mut pinned = request_for(&pdp, OWNER);
    pinned.expected_policy_version = Some(PolicyVersion(1));
    assert_denied(&pdp.decide(&pinned), DenyReason::PolicyVersionRetired);

    let mut current = request_for(&pdp, OWNER);
    current.expected_policy_version = Some(PolicyVersion(2));
    assert_eq!(
        pdp.decide(&current).policy_version(),
        Some(PolicyVersion(2))
    );
}

#[test]
fn a_prohibition_outranks_a_permission_on_the_same_instance() {
    let mut pdp = fixture();
    pdp.activate_policy(policy_set(
        2,
        vec![
            permit_rule("rule-owner-read", OWNER, PURPOSE, &["log-access"]),
            prohibit_rule("rule-owner-sealed", OWNER, RESOURCE_INSTANCE),
        ],
    ))
    .unwrap();
    let prohibited = request_for(&pdp, OWNER);
    assert_denied(&pdp.decide(&prohibited), DenyReason::ExplicitProhibition);

    // The prohibition is instance-scoped and narrows nothing else.
    let mut other = request_for(&pdp, OWNER);
    other.resource_instance = instance(OTHER_INSTANCE);
    assert!(pdp.decide(&other).is_permit());
}

// ---------------------------------------------------------------------------------------
// 6. Delegation.
// ---------------------------------------------------------------------------------------

fn delegation(id: &str, from: &str, to: &str, parent: Option<&str>) -> DelegationRequest {
    DelegationRequest {
        delegation: delegation_id(id),
        delegator: actor(from),
        delegate: actor(to),
        application: application(),
        resource_class: resource_class(),
        resource_scope: ResourceScope::Instance {
            instance: instance(RESOURCE_INSTANCE),
        },
        action: action(),
        purpose: purpose(PURPOSE),
        parent: parent.map(delegation_id),
        obligations: BTreeSet::new(),
    }
}

#[test]
fn a_delegate_holding_a_live_grant_is_permitted_and_the_chain_is_traced() {
    let mut pdp = fixture();
    pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    let request = request_for(&pdp, DELEGATE);
    let decision = pdp.decide(&request);
    assert!(decision.is_permit(), "{decision:?}");
    let trace = decision.trace();
    assert_eq!(trace.delegation_chain, vec![delegation_id("grant-1")]);
    // The permit still names the root rule that actually holds the authority.
    assert_eq!(trace.matched_rule, Some(rule_id("rule-owner-read")));
}

#[test]
fn a_delegated_permit_carries_the_union_of_chain_and_root_obligations() {
    let mut pdp = fixture();
    let mut request = delegation("grant-1", OWNER, DELEGATE, None);
    request.obligations = obligations(&["notify-owner"]);
    pdp.grant_delegation(request).unwrap();
    let decision = pdp.decide(&request_for(&pdp, DELEGATE));
    let Decision::Permit {
        obligations: duties,
        ..
    } = decision
    else {
        panic!("expected a permit");
    };
    assert_eq!(duties, obligations(&["log-access", "notify-owner"]));
}

#[test]
fn a_delegator_that_does_not_hold_the_permission_cannot_grant_it() {
    let mut pdp = fixture();
    let refused = pdp.grant_delegation(delegation("grant-1", OUTSIDER, DELEGATE, None));
    assert!(matches!(
        refused,
        Err(AuthzError::DelegatorLacksPermission { .. })
    ));
    // And nothing was recorded: the delegate is still denied by the default floor.
    assert_denied(
        &pdp.decide(&request_for(&pdp, DELEGATE)),
        DenyReason::NoApplicableRule,
    );
}

#[test]
fn a_delegation_cannot_widen_its_parents_scope_or_purpose() {
    let mut pdp = fixture();
    pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();

    // Widening from one instance to the whole class.
    let mut wider = delegation("grant-wide", DELEGATE, SUBDELEGATE, Some("grant-1"));
    wider.resource_scope = ResourceScope::AnyInstance;
    assert!(matches!(
        pdp.grant_delegation(wider),
        Err(AuthzError::DelegationWidensScope {
            dimension: "resource_scope",
            ..
        })
    ));

    // Changing the purpose. A different purpose is a different question, never a narrowing.
    let mut repurposed = delegation("grant-repurposed", DELEGATE, SUBDELEGATE, Some("grant-1"));
    repurposed.purpose = purpose(OTHER_PURPOSE);
    assert!(matches!(
        pdp.grant_delegation(repurposed),
        Err(AuthzError::DelegationWidensScope {
            dimension: "purpose",
            ..
        })
    ));
}

#[test]
fn a_delegation_chain_cannot_exceed_the_declared_depth_limit() {
    let mut pdp = fixture();
    pdp.registry_mut()
        .register_actor(actor("actor-fourth"), IdentityCertainty::Canonical)
        .unwrap();
    pdp.registry_mut()
        .register_actor(actor("actor-fifth"), IdentityCertainty::Canonical)
        .unwrap();
    pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    pdp.grant_delegation(delegation(
        "grant-2",
        DELEGATE,
        SUBDELEGATE,
        Some("grant-1"),
    ))
    .unwrap();
    pdp.grant_delegation(delegation(
        "grant-3",
        SUBDELEGATE,
        "actor-fourth",
        Some("grant-2"),
    ))
    .unwrap();
    assert_eq!(MAX_DELEGATION_DEPTH, 3);
    let too_deep = pdp.grant_delegation(delegation(
        "grant-4",
        "actor-fourth",
        "actor-fifth",
        Some("grant-3"),
    ));
    assert!(matches!(
        too_deep,
        Err(AuthzError::DelegationDepthExceeded {
            depth: 4,
            limit: 3,
            ..
        })
    ));
    // The third-hop delegate is still permitted; the limit refused the fourth hop only.
    let mut request = request_for(&pdp, "actor-fourth");
    request.resource_instance = instance(RESOURCE_INSTANCE);
    assert!(pdp.decide(&request).is_permit());
}

#[test]
fn revocation_denies_the_delegate_on_every_later_decision() {
    let mut pdp = fixture();
    pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    assert!(pdp.decide(&request_for(&pdp, DELEGATE)).is_permit());

    pdp.revoke_delegation(&delegation_id("grant-1")).unwrap();
    assert_denied(
        &pdp.decide(&request_for(&pdp, DELEGATE)),
        DenyReason::DelegationRevoked,
    );
    // The owner's own authority is untouched.
    assert!(pdp.decide(&request_for(&pdp, OWNER)).is_permit());
}

#[test]
fn revoking_a_grant_revokes_its_whole_redelegation_subtree() {
    let mut pdp = fixture();
    pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    pdp.grant_delegation(delegation(
        "grant-2",
        DELEGATE,
        SUBDELEGATE,
        Some("grant-1"),
    ))
    .unwrap();
    assert!(pdp.decide(&request_for(&pdp, SUBDELEGATE)).is_permit());

    let subtree = pdp.revoke_delegation(&delegation_id("grant-1")).unwrap();
    assert_eq!(
        subtree,
        vec![delegation_id("grant-1"), delegation_id("grant-2")]
    );
    assert_denied(
        &pdp.decide(&request_for(&pdp, SUBDELEGATE)),
        DenyReason::DelegationRevoked,
    );
}

#[test]
fn revoking_a_grant_that_does_not_exist_is_refused_rather_than_silently_accepted() {
    let mut pdp = fixture();
    assert_eq!(
        pdp.revoke_delegation(&delegation_id("grant-never")),
        Err(AuthzError::UnknownDelegation {
            delegation: "grant-never".to_owned(),
        })
    );
}

#[test]
fn a_chain_collapses_when_the_root_delegators_own_permission_is_retired() {
    let mut pdp = fixture();
    pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    assert!(pdp.decide(&request_for(&pdp, DELEGATE)).is_permit());

    // A new version drops the owner's rule and grants the outsider instead. The delegation
    // is untouched and unrevoked — it simply no longer has anything behind it.
    pdp.activate_policy(policy_set(
        2,
        vec![permit_rule("rule-outsider-read", OUTSIDER, PURPOSE, &[])],
    ))
    .unwrap();
    assert_denied(
        &pdp.decide(&request_for(&pdp, DELEGATE)),
        DenyReason::DelegationDelegatorLacksPermission,
    );
}

#[test]
fn a_chain_collapses_when_the_root_delegators_identity_becomes_uncertain() {
    let mut pdp = fixture();
    pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    assert!(pdp.decide(&request_for(&pdp, DELEGATE)).is_permit());

    pdp.registry_mut()
        .set_certainty(&actor(OWNER), IdentityCertainty::Contested)
        .unwrap();
    assert_denied(
        &pdp.decide(&request_for(&pdp, DELEGATE)),
        DenyReason::DelegationDelegatorLacksPermission,
    );
}

// ---------------------------------------------------------------------------------------
// 7. Cache correctness on both axes.
// ---------------------------------------------------------------------------------------

#[test]
fn an_identical_repeat_request_is_served_from_the_cache() {
    let mut pdp = fixture();
    let request = request_for(&pdp, OWNER);
    let first = pdp.decide(&request);
    let second = pdp.decide(&request);
    assert_eq!(first, second);
    assert_eq!(pdp.cache_statistics().hits, 1);
    assert_eq!(pdp.cache_statistics().misses, 1);
}

#[test]
fn a_revocation_invalidates_the_cached_permit_on_the_revocation_axis() {
    let mut pdp = fixture();
    pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    let request = request_for(&pdp, DELEGATE);
    assert!(pdp.decide(&request).is_permit());
    assert_eq!(pdp.cached_decision_count(), 1);

    pdp.revoke_delegation(&delegation_id("grant-1")).unwrap();
    // The cached permit is not served: it was taken at an earlier revocation epoch.
    assert_denied(&pdp.decide(&request), DenyReason::DelegationRevoked);
    assert_eq!(pdp.cache_statistics().evictions, 1);
}

#[test]
fn an_activation_invalidates_the_cached_permit_on_the_policy_version_axis() {
    let mut pdp = fixture();
    let request = request_for(&pdp, OWNER);
    assert_eq!(
        pdp.decide(&request).policy_version(),
        Some(PolicyVersion(1))
    );

    pdp.activate_policy(policy_set(
        7,
        vec![permit_rule("rule-outsider-read", OUTSIDER, PURPOSE, &[])],
    ))
    .unwrap();
    // Same request, same actor, same everything — the cached permit is stale and the fresh
    // evaluation under version 7 denies.
    assert_denied(&pdp.decide(&request), DenyReason::NoApplicableRule);
    assert_eq!(pdp.cache_statistics().evictions, 1);
}

#[test]
fn retiring_the_policy_invalidates_cached_permits_and_stops_caching_entirely() {
    let mut pdp = fixture();
    let request = request_for(&pdp, OWNER);
    assert!(pdp.decide(&request).is_permit());

    pdp.retire_policy(&application(), PolicyVersion(1)).unwrap();
    assert_denied(&pdp.decide(&request), DenyReason::PolicyAbsent);
    // A deny that never reached a policy version is not cacheable, so a later activation
    // takes effect immediately rather than after a negative entry drains.
    assert_eq!(pdp.cached_decision_count(), 0);
    pdp.activate_policy(policy_set(
        2,
        vec![permit_rule(
            "rule-owner-read",
            OWNER,
            PURPOSE,
            &["log-access"],
        )],
    ))
    .unwrap();
    assert!(pdp.decide(&request).is_permit());
}

#[test]
fn a_context_epoch_change_invalidates_the_cached_permit_on_the_context_axis() {
    let mut pdp = fixture();
    let request = request_for(&pdp, OWNER);
    assert!(pdp.decide(&request).is_permit());
    assert_eq!(pdp.cached_decision_count(), 1);

    // Session, root, or lifecycle facts moved. The cached permit is keyed to the epoch it
    // was taken at, so the identical request finds it, sees it is stale, and evicts it
    // rather than serving a permit decided against facts that have since moved.
    pdp.registry_mut().advance_context_epoch();
    assert_denied(&pdp.decide(&request), DenyReason::StaleContextEpoch);
    assert_eq!(pdp.cache_statistics().evictions, 1);
    assert_eq!(pdp.cached_decision_count(), 0);
}

#[test]
fn a_certainty_change_denies_an_actor_that_was_previously_permitted() {
    let mut pdp = fixture();
    let request = request_for(&pdp, OWNER);
    assert!(pdp.decide(&request).is_permit());

    pdp.registry_mut()
        .set_certainty(&actor(OWNER), IdentityCertainty::Retired)
        .unwrap();
    // The original request still asserts `canonical`; the registry is authoritative and the
    // disagreement denies before anything else is looked at.
    assert_denied(
        &pdp.decide(&request),
        DenyReason::ActorCertaintyDisagreement,
    );
    // Re-asked honestly at the current epoch, it is an identity-certainty denial.
    let refreshed = request_for(&pdp, OWNER);
    assert_denied(&pdp.decide(&refreshed), DenyReason::ActorIdentityUncertain);
}

#[test]
fn cache_keys_separate_requests_that_differ_on_any_dimension() {
    // Every dimension of a request — and the deny it would produce — must be part of the cache
    // key. If any one were dropped, a variant differing only on that dimension would collide
    // with the base entry and be served the base's cached permit instead of its own decision.
    // So the base permit is cached once, and each variant below (differing on exactly one
    // dimension) must reach its own correct decision without ever being a cache hit.
    let mut pdp = fixture();
    let base = request_for(&pdp, OWNER);
    assert!(pdp.decide(&base).is_permit());

    // Certainty. The registry holds `canonical`; a request asserting anything else is a
    // different question and must not be served the canonical permit.
    let mut wrong_certainty = base.clone();
    wrong_certainty.actor_certainty = IdentityCertainty::Provisional;
    assert_denied(
        &pdp.decide(&wrong_certainty),
        DenyReason::ActorCertaintyDisagreement,
    );

    // Actor.
    let mut other_actor = base.clone();
    other_actor.actor = actor(OUTSIDER);
    assert_denied(&pdp.decide(&other_actor), DenyReason::NoApplicableRule);

    // Tenant.
    let mut other_tenant = base.clone();
    other_tenant.tenant = TenantId::new("tenant-south").unwrap();
    assert_denied(
        &pdp.decide(&other_tenant),
        DenyReason::TenantApplicationMismatch,
    );

    // Application.
    let mut other_application = base.clone();
    other_application.application = ApplicationId::new("app-never-registered").unwrap();
    assert_denied(
        &pdp.decide(&other_application),
        DenyReason::UnknownApplication,
    );

    // Resource class.
    let mut other_class = base.clone();
    other_class.resource_class = ResourceClass::new("snapshot").unwrap();
    assert_denied(&pdp.decide(&other_class), DenyReason::UnknownResourceClass);

    // Action.
    let mut other_action = base.clone();
    other_action.action = ActionId::new("delete").unwrap();
    assert_denied(&pdp.decide(&other_action), DenyReason::UnknownAction);

    // Purpose.
    let mut other_purpose = base.clone();
    other_purpose.purpose = purpose(OTHER_PURPOSE);
    assert_denied(&pdp.decide(&other_purpose), DenyReason::PurposeMismatch);

    // Context epoch.
    let mut stale_epoch = base.clone();
    stale_epoch.context_epoch = ContextEpoch(pdp.registry().context_epoch().value() + 1);
    assert_denied(&pdp.decide(&stale_epoch), DenyReason::StaleContextEpoch);

    // Expected policy version pin.
    let mut wrong_pin = base.clone();
    wrong_pin.expected_policy_version = Some(PolicyVersion(99));
    assert_denied(&pdp.decide(&wrong_pin), DenyReason::PolicyVersionUnknown);

    // Resource instance. This one is a permit on a different instance; a dropped
    // resource-instance key would have served the base permit as a hit instead.
    let mut other_instance = base.clone();
    other_instance.resource_instance = instance(OTHER_INSTANCE);
    assert!(pdp.decide(&other_instance).is_permit());

    // Not one of the eleven distinct questions was ever served another's cached entry.
    assert_eq!(pdp.cache_statistics().hits, 0);
    // The five questions that reach a policy version are cached distinctly (base permit,
    // no-applicable-rule, purpose-mismatch, version-unknown, other-instance permit); the six
    // denies that never reach a version are not cacheable and leave no entry.
    assert_eq!(pdp.cached_decision_count(), 5);
}

// ---------------------------------------------------------------------------------------
// 8. Evaluation failure denies.
// ---------------------------------------------------------------------------------------

/// Round-trip a policy registry through JSON, corrupting the active set's declared digest on
/// the way — exactly the shape of a policy set read back from a store, a queue, or a replica
/// in a tampered or damaged state.
fn poison_stored_digest(policies: &PolicyRegistry) -> PolicyRegistry {
    let encoded = serde_json::to_string(policies).unwrap();
    let poisoned = encoded.replace(
        &format!(
            "\"content_digest\":\"{}\"",
            policies.active_digest(&application()).unwrap()
        ),
        "\"content_digest\":\"sha256:0000000000000000000000000000000000000000000000000000000000000000\"",
    );
    assert_ne!(poisoned, encoded, "the fixture digest was not found");
    serde_json::from_str(&poisoned).unwrap()
}

#[test]
fn a_policy_set_whose_content_no_longer_matches_its_digest_fails_its_own_integrity_check() {
    let pdp = fixture();
    let poisoned = poison_stored_digest(pdp.policies());
    let stored = poisoned.active(&application()).unwrap();
    assert!(matches!(
        stored.verify_integrity(),
        Err(AuthzError::PolicyIntegrityMismatch { .. })
    ));
}

#[test]
fn a_poisoned_active_policy_set_makes_every_decision_deny() {
    // The permit path is proved first, so the only difference between permit and deny below
    // is the corrupted digest.
    let mut healthy = fixture();
    let request = request_for(&healthy, OWNER);
    assert!(healthy.decide(&request).is_permit());

    let mut poisoned = PolicyDecisionPoint::restore(
        healthy.registry().clone(),
        poison_stored_digest(healthy.policies()),
        healthy.delegations().clone(),
    )
    .expect("a poisoned content digest is valid placement; integrity is caught at evaluation");
    let decision = poisoned.decide(&request);
    assert_denied(&decision, DenyReason::EvaluationFailure);
    // The deny still names the version it could not evaluate, so the audit record points at
    // the artifact that failed rather than at nothing.
    assert_eq!(decision.trace().policy_version, Some(PolicyVersion(1)));
    // And it is not a one-off: an evaluation failure denies on every repeat.
    assert_denied(&poisoned.decide(&request), DenyReason::EvaluationFailure);
    assert_denied(
        &poisoned.decide(&request_for(&poisoned, DELEGATE)),
        DenyReason::EvaluationFailure,
    );
}

#[test]
fn a_rule_smuggled_into_an_activated_set_fails_its_integrity_check() {
    let pdp = fixture();
    let active = pdp
        .policies()
        .history(&application())
        .unwrap()
        .versions
        .get(&PolicyVersion(1))
        .unwrap();
    assert_eq!(
        active.content_digest,
        ratahq_authz::digest_of_value(&active.set).unwrap()
    );

    let mut edited = active.clone();
    edited.set.rules.insert(
        rule_id("rule-smuggled"),
        permit_rule("rule-smuggled", OUTSIDER, PURPOSE, &[]),
    );
    assert!(matches!(
        edited.verify_integrity(),
        Err(AuthzError::PolicyIntegrityMismatch { .. })
    ));
}

#[test]
fn a_poisoned_policy_set_cannot_be_used_to_grant_a_delegation_either() {
    let healthy = fixture();
    let mut poisoned = PolicyDecisionPoint::restore(
        healthy.registry().clone(),
        poison_stored_digest(healthy.policies()),
        healthy.delegations().clone(),
    )
    .expect("a poisoned content digest is valid placement; integrity is caught at grant time");
    assert!(matches!(
        poisoned.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None)),
        Err(AuthzError::PolicyIntegrityMismatch { .. })
    ));
}

// ---------------------------------------------------------------------------------------
// 9. Explanation completeness and disclosure bound.
// ---------------------------------------------------------------------------------------

#[test]
fn every_decision_carries_a_complete_trace() {
    let mut pdp = fixture();
    pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    let permit = pdp.decide(&request_for(&pdp, OWNER));
    let delegated = pdp.decide(&request_for(&pdp, DELEGATE));
    let denied = pdp.decide(&request_for(&pdp, OUTSIDER));

    for decision in [&permit, &delegated, &denied] {
        let trace = decision.trace();
        assert!(trace.request_digest.starts_with("sha256:"));
        assert!(trace.policy_set.is_some());
        assert_eq!(trace.policy_version, Some(PolicyVersion(1)));
        assert_eq!(trace.deny_reason, decision.deny_reason());
    }
    assert_eq!(
        permit.trace().matched_rule,
        Some(rule_id("rule-owner-read"))
    );
    assert_eq!(
        delegated.trace().delegation_chain,
        vec![delegation_id("grant-1")]
    );
    assert_eq!(denied.trace().matched_rule, None);
    assert_eq!(
        denied.trace().deny_reason,
        Some(DenyReason::NoApplicableRule)
    );
}

#[test]
fn a_trace_discloses_nothing_about_the_request_beyond_its_digest() {
    let mut pdp = fixture();
    let decision = pdp.decide(&request_for(&pdp, OWNER));
    let encoded = serde_json::to_string(decision.trace()).unwrap();
    // The protected dimensions of the request. Rule, policy-set, and delegation identifiers
    // are deliberately in the clear: they are operator-authored names for operator-authored
    // control artifacts, and an audit that could not say which rule fired is not an audit.
    for secret in [OWNER, TENANT, RESOURCE_INSTANCE, PURPOSE, APPLICATION] {
        assert!(
            !encoded.contains(secret),
            "trace leaked {secret:?}: {encoded}"
        );
    }
}

#[test]
fn a_deny_reason_is_a_fixed_class_and_never_carries_caller_text() {
    let mut pdp = fixture();
    let mut request = request_for(&pdp, OWNER);
    request.purpose = purpose("attacker.controlled-purpose");
    let decision = pdp.decide(&request);
    assert_denied(&decision, DenyReason::UnknownPurpose);
    let encoded = serde_json::to_string(&decision).unwrap();
    assert!(!encoded.contains("attacker"), "{encoded}");
    assert_eq!(DenyReason::UnknownPurpose.class(), "unknown-purpose");
}

// ---------------------------------------------------------------------------------------
// 10. Event log.
// ---------------------------------------------------------------------------------------

#[test]
fn every_activation_grant_revocation_and_decision_appends_exactly_one_event() {
    let mut pdp = fixture(); // 1 activation
    pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap(); // + 1 grant
    pdp.decide(&request_for(&pdp, DELEGATE)); // + 1 decision
    pdp.revoke_delegation(&delegation_id("grant-1")).unwrap(); // + 1 revocation
    pdp.decide(&request_for(&pdp, DELEGATE)); // + 1 decision
    pdp.retire_policy(&application(), PolicyVersion(1)).unwrap(); // + 1 retirement

    let records = pdp.event_log().records();
    assert_eq!(records.len(), 6);
    // Gapless, starting at one, in append order.
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.sequence, index as u64 + 1);
    }
    assert!(matches!(
        records[0].event,
        AuthzEvent::PolicyActivated { .. }
    ));
    assert!(matches!(
        records[1].event,
        AuthzEvent::DelegationGranted { .. }
    ));
    assert!(matches!(records[5].event, AuthzEvent::PolicyRetired { .. }));
}

#[test]
fn a_decision_event_carries_a_digest_and_not_the_request() {
    let mut pdp = fixture();
    let request = request_for(&pdp, OWNER);
    let decision = pdp.decide(&request);
    let record = pdp.event_log().records().last().unwrap();
    let AuthzEvent::DecisionRendered {
        request_digest,
        outcome,
        deny_reason,
        policy_version,
        from_cache,
        ..
    } = &record.event
    else {
        panic!("expected a decision event");
    };
    assert_eq!(request_digest, &decision.trace().request_digest);
    assert_eq!(*outcome, DecisionOutcome::Permit);
    assert_eq!(*deny_reason, None);
    assert_eq!(*policy_version, Some(PolicyVersion(1)));
    assert!(!from_cache);

    let encoded = serde_json::to_string(&record.event).unwrap();
    assert!(!encoded.contains(OWNER), "{encoded}");
    assert!(!encoded.contains(RESOURCE_INSTANCE), "{encoded}");
}

#[test]
fn a_cache_served_decision_is_still_logged_and_marked_as_cached() {
    let mut pdp = fixture();
    let request = request_for(&pdp, OWNER);
    pdp.decide(&request);
    pdp.decide(&request);
    let records = pdp.event_log().records();
    let flags: Vec<bool> = records
        .iter()
        .filter_map(|record| match &record.event {
            AuthzEvent::DecisionRendered { from_cache, .. } => Some(*from_cache),
            _ => None,
        })
        .collect();
    assert_eq!(flags, vec![false, true]);
}

// ---------------------------------------------------------------------------------------
// 11. Determinism and serde round trips.
// ---------------------------------------------------------------------------------------

#[test]
fn two_identically_built_decision_points_produce_identical_decisions_and_logs() {
    let mut left = fixture();
    let mut right = fixture();
    for pdp in [&mut left, &mut right] {
        pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
            .unwrap();
        pdp.decide(&request_for(pdp, OWNER));
        pdp.decide(&request_for(pdp, DELEGATE));
        pdp.decide(&request_for(pdp, OUTSIDER));
    }
    assert_eq!(
        serde_json::to_string(left.event_log()).unwrap(),
        serde_json::to_string(right.event_log()).unwrap()
    );
}

#[test]
fn a_policy_set_digest_is_stable_across_rule_insertion_order() {
    let one = policy_set(
        1,
        vec![
            permit_rule("rule-a", OWNER, PURPOSE, &["log-access"]),
            permit_rule("rule-b", DELEGATE, PURPOSE, &[]),
        ],
    );
    let other = policy_set(
        1,
        vec![
            permit_rule("rule-b", DELEGATE, PURPOSE, &[]),
            permit_rule("rule-a", OWNER, PURPOSE, &["log-access"]),
        ],
    );
    assert_eq!(
        ratahq_authz::digest_of_value(&one).unwrap(),
        ratahq_authz::digest_of_value(&other).unwrap()
    );
}

#[test]
fn the_decision_types_round_trip_through_serde_and_reject_unknown_fields() {
    let mut pdp = fixture();
    let request = request_for(&pdp, OWNER);
    let decision = pdp.decide(&request);

    let encoded_request = serde_json::to_string(&request).unwrap();
    let decoded_request: DecisionRequest = serde_json::from_str(&encoded_request).unwrap();
    assert_eq!(decoded_request, request);

    let encoded_decision = serde_json::to_string(&decision).unwrap();
    let decoded_decision: Decision = serde_json::from_str(&encoded_decision).unwrap();
    assert_eq!(decoded_decision, decision);

    let smuggled = encoded_request.replace('{', "{\"bypass\":true,");
    assert!(serde_json::from_str::<DecisionRequest>(&smuggled).is_err());

    let trace_with_extra = serde_json::to_string(decision.trace())
        .unwrap()
        .replace('{', "{\"override\":\"permit\",");
    assert!(serde_json::from_str::<DecisionTrace>(&trace_with_extra).is_err());
}

#[test]
fn the_policy_and_event_types_round_trip_through_serde() {
    let mut pdp = fixture();
    pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    pdp.decide(&request_for(&pdp, DELEGATE));

    let encoded_log = serde_json::to_string(pdp.event_log()).unwrap();
    let decoded_log: ratahq_authz::AuthzEventLog = serde_json::from_str(&encoded_log).unwrap();
    assert_eq!(&decoded_log, pdp.event_log());

    let encoded_policies = serde_json::to_string(pdp.policies()).unwrap();
    let decoded_policies: ratahq_authz::PolicyRegistry =
        serde_json::from_str(&encoded_policies).unwrap();
    assert_eq!(&decoded_policies, pdp.policies());

    let encoded_ledger = serde_json::to_string(pdp.delegations()).unwrap();
    let decoded_ledger: ratahq_authz::DelegationLedger =
        serde_json::from_str(&encoded_ledger).unwrap();
    assert_eq!(&decoded_ledger, pdp.delegations());
}

#[test]
fn a_noncanonical_identifier_is_rejected_at_the_deserialization_boundary() {
    assert!(serde_json::from_str::<PurposeId>("\"trust review\"").is_err());
    assert!(serde_json::from_str::<ActorId>("\"\"").is_err());
    assert!(ActorId::new("actor/../admin").is_err());
}

// ---------------------------------------------------------------------------------------
// 12. Adversarial-review regressions.
//
// Each test below fails against the crate as it stood before the adversarial review and
// passes after the repair. They are grouped here so the review's findings stay legible.
// ---------------------------------------------------------------------------------------

/// Blocker 1a. A saturated context epoch cannot advance, so a certainty change cannot move the
/// freshness axis the cache keys on. The cache must refuse to serve an entry taken at a
/// saturated axis rather than treat the frozen epoch as still-fresh and return a stale permit.
#[test]
fn a_saturated_context_epoch_still_invalidates_a_cached_permit_on_a_certainty_change() {
    let base = fixture();
    let encoded = serde_json::to_string(base.registry()).unwrap();
    let saturated = encoded.replace(
        "\"context_epoch\":1",
        "\"context_epoch\":18446744073709551615",
    );
    assert_ne!(
        saturated, encoded,
        "the fixture context epoch was not found"
    );
    let registry: ratahq_authz::ContextRegistry = serde_json::from_str(&saturated).unwrap();

    let mut pdp = PolicyDecisionPoint::restore(
        registry,
        base.policies().clone(),
        base.delegations().clone(),
    )
    .expect("the fixture placement is valid");

    let request = request_for(&pdp, OWNER);
    assert_eq!(request.context_epoch, ContextEpoch(u64::MAX));
    assert!(pdp.decide(&request).is_permit());
    assert_eq!(pdp.cached_decision_count(), 1);

    // The owner is downgraded. The epoch is already at its last position and cannot advance, but
    // the change must still invalidate the cached permit: the same request (still asserting
    // canonical) is now denied rather than served the stale permit.
    pdp.registry_mut()
        .set_certainty(&actor(OWNER), IdentityCertainty::Retired)
        .unwrap();
    assert_denied(
        &pdp.decide(&request),
        DenyReason::ActorCertaintyDisagreement,
    );
}

/// Blocker 1b. The same failure on the revocation axis: a saturated revocation epoch cannot
/// advance, so a revocation cannot move it, and a permit cached before the revocation must not
/// be served.
#[test]
fn a_saturated_revocation_epoch_still_invalidates_a_cached_delegated_permit() {
    let mut base = fixture();
    base.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();

    let encoded = serde_json::to_string(base.delegations()).unwrap();
    let saturated = encoded.replace(
        "\"revocation_epoch\":0",
        "\"revocation_epoch\":18446744073709551615",
    );
    assert_ne!(
        saturated, encoded,
        "the fixture revocation epoch was not found"
    );
    let ledger: DelegationLedger = serde_json::from_str(&saturated).unwrap();

    let mut pdp =
        PolicyDecisionPoint::restore(base.registry().clone(), base.policies().clone(), ledger)
            .expect("the fixture placement is valid");

    let request = request_for(&pdp, DELEGATE);
    assert!(pdp.decide(&request).is_permit());
    assert_eq!(pdp.cached_decision_count(), 1);

    pdp.revoke_delegation(&delegation_id("grant-1")).unwrap();
    assert_denied(&pdp.decide(&request), DenyReason::DelegationRevoked);
}

/// Blocker 2. A duplicate rule identifier must refuse the whole set rather than let the last
/// rule silently replace the first — here a permit erasing a prohibition.
#[test]
fn a_duplicate_rule_id_is_refused_rather_than_silently_replacing_a_rule() {
    let prohibition = prohibit_rule("rule-collision", OWNER, RESOURCE_INSTANCE);
    let permit = permit_rule("rule-collision", OWNER, PURPOSE, &[]);
    let built = PolicySet::new(
        PolicySetId::new("ledger-policy").unwrap(),
        application(),
        PolicyVersion(1),
        vec![prohibition, permit],
    );
    assert!(matches!(built, Err(AuthzError::DuplicateRuleId { .. })));
}

/// Blocker 3. A restored registry that files a set under a version that is not its own, and
/// points `active` at that forged placement, must be refused rather than evaluated.
#[test]
fn restoring_a_policy_registry_with_mismatched_version_placement_is_refused() {
    let base = fixture();
    let encoded = serde_json::to_string(base.policies()).unwrap();
    let relocated = encoded
        .replacen("\"versions\":{\"1\":", "\"versions\":{\"2\":", 1)
        .replace("\"active\":1", "\"active\":2");
    assert_ne!(relocated, encoded, "the fixture placement was not found");
    let policies: PolicyRegistry = serde_json::from_str(&relocated).unwrap();

    let restored = PolicyDecisionPoint::restore(
        base.registry().clone(),
        policies,
        base.delegations().clone(),
    );
    assert!(matches!(
        restored,
        Err(AuthzError::PolicyRegistryPlacementMismatch { .. })
    ));
}

/// Blocker 4. An authoritative permit is minted only by `authorize`, is bound to the active
/// policy set's content digest, and a deny yields no permit at all.
#[test]
fn an_authoritative_permit_is_bound_to_policy_content_and_a_deny_yields_no_permit() {
    let mut pdp = fixture();
    let outcome = pdp.authorize(&request_for(&pdp, OWNER));
    let Authorization::Permit(permit) = &outcome else {
        panic!("the owner is permitted, got {outcome:?}");
    };
    assert_eq!(permit.policy_version(), PolicyVersion(1));
    assert_eq!(permit.obligations(), &obligations(&["log-access"]));
    assert_eq!(
        permit.content_digest(),
        pdp.policies().active_digest(&application()).unwrap()
    );

    let denied = pdp.authorize(&request_for(&pdp, OUTSIDER));
    let Authorization::Denied(report) = &denied else {
        panic!("the outsider is denied and gets no authoritative permit");
    };
    assert!(denied.permit().is_none());
    assert_denied(report, DenyReason::NoApplicableRule);
}

/// Blocker 4, content binding. Two deployments whose version-1 policies differ produce permits
/// that differ, because a permit binds the content digest and not merely the version integer.
#[test]
fn two_deployments_version_one_permits_differ_because_they_bind_policy_content() {
    let mut left = fixture();

    let mut right = PolicyDecisionPoint::new();
    {
        let registry = right.registry_mut();
        registry
            .register_actor(actor(OWNER), IdentityCertainty::Canonical)
            .unwrap();
        registry
            .register_application(application(), tenant())
            .unwrap();
        registry
            .register_resource(resource_class(), instance(RESOURCE_INSTANCE))
            .unwrap();
        registry.register_action(action());
        registry.register_purpose(purpose(PURPOSE));
    }
    // Version 1, but a different rule set from the fixture's, so the content digest differs while
    // the version integer is identical.
    right
        .activate_policy(policy_set(
            1,
            vec![
                permit_rule("rule-owner-read", OWNER, PURPOSE, &["log-access"]),
                permit_rule("rule-extra", OUTSIDER, PURPOSE, &[]),
            ],
        ))
        .unwrap();

    let left_outcome = left.authorize(&request_for(&left, OWNER));
    let right_outcome = right.authorize(&request_for(&right, OWNER));
    let left_permit = left_outcome
        .permit()
        .expect("permitted on the left deployment");
    let right_permit = right_outcome
        .permit()
        .expect("permitted on the right deployment");
    assert_eq!(left_permit.policy_version(), right_permit.policy_version());
    assert_ne!(left_permit.content_digest(), right_permit.content_digest());
}

/// Major 5. A delegator that holds the permission only through a delegation must name a parent
/// when re-delegating, so the child stays inside the revocation subtree. A parentless
/// re-delegation from such a delegator is refused; a properly parented one is reached by
/// revocation.
#[test]
fn a_parentless_redelegation_from_a_delegated_only_delegator_is_refused_and_revocation_reaches_the_child()
 {
    let mut pdp = fixture();
    pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();

    // DELEGATE holds only through grant-1. A parentless re-delegation would escape revocation.
    let escape = pdp.grant_delegation(delegation("grant-escape", DELEGATE, SUBDELEGATE, None));
    assert!(matches!(
        escape,
        Err(AuthzError::DelegatedAuthorityRequiresParent { .. })
    ));

    // Named with its true parent it is accepted, and revoking grant-1 reaches it.
    pdp.grant_delegation(delegation(
        "grant-2",
        DELEGATE,
        SUBDELEGATE,
        Some("grant-1"),
    ))
    .unwrap();
    assert!(pdp.decide(&request_for(&pdp, SUBDELEGATE)).is_permit());
    let subtree = pdp.revoke_delegation(&delegation_id("grant-1")).unwrap();
    assert_eq!(
        subtree,
        vec![delegation_id("grant-1"), delegation_id("grant-2")]
    );
    assert_denied(
        &pdp.decide(&request_for(&pdp, SUBDELEGATE)),
        DenyReason::DelegationRevoked,
    );
}
