//! Behavioral contract suite for the authorization and policy module.
//!
//! The organising claim under test is the card's release gate: *every protected action
//! reaches a current policy decision, and failure denies*. Each test below names one way that
//! could fail and pins the deny.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

use pretty_assertions::assert_eq;
use ratahq_authz::{
    ActionId, ActorId, ApplicationId, Authorization, AuthzError, ContextEpoch, ContextRegistry,
    Decision, DecisionRequest, DecisionTrace, DelegationId, DelegationRequest, DenyReason,
    IdentityCertainty, MAX_CACHED_DECISIONS, MAX_DELEGATION_DEPTH, MAX_EVENT_LOG_RECORDS,
    ObligationId, POLICY_VERSION_ACTIVATION_CEILING, POLICY_VERSION_HEADROOM,
    POLICY_VERSION_LAST_ORDINARY, PermitStaleness, PolicyDecisionPoint, PolicyRegistry, PolicyRule,
    PolicySet, PolicySetId, PolicyVersion, PurposeId, ResourceClass, ResourceInstance,
    ResourceScope, RuleEffect, RuleId, StoredDelegationLedger, TenantId,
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
    fixture_with_capacities(MAX_CACHED_DECISIONS, MAX_EVENT_LOG_RECORDS)
}

/// The same fixture, with the two bounded in-memory collections given small declared capacities
/// so their bounds can be reached in a test rather than only reasoned about.
fn fixture_with_capacities(
    cached_decisions: usize,
    event_log_records: usize,
) -> PolicyDecisionPoint {
    let mut pdp =
        PolicyDecisionPoint::with_declared_capacities(cached_decisions, event_log_records);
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

/// Round-trip a live ledger through its stored form. Restore only ever accepts a
/// `StoredDelegationLedger`, so this is how a test hands one decision point's grants to another
/// — through exactly the decode-then-replay path a real restore takes.
fn stored_ledger(pdp: &PolicyDecisionPoint) -> StoredDelegationLedger {
    StoredDelegationLedger::decode(&serde_json::to_string(pdp.delegations()).unwrap()).unwrap()
}

/// Round-trip a live policy registry through its stored form.
fn stored_policies(pdp: &PolicyDecisionPoint) -> PolicyRegistry {
    PolicyRegistry::restore(&serde_json::to_string(pdp.policies()).unwrap()).unwrap()
}

/// Compile-time probe for "does this type implement `DeserializeOwned`?", answered as a runtime
/// bool so a test can assert on it.
///
/// The inherent method on `Probe<T>` exists only when `T: DeserializeOwned`, and an inherent
/// method takes precedence over a trait method of the same name. So `Probe::<T>::is_deserializable()`
/// resolves to the inherent `true` when the impl exists and falls back to the blanket trait's
/// `false` when it does not. This is what makes the unforgeability assertions below non-vacuous:
/// adding a `Deserialize` derive to a gated type flips the answer and fails the test.
///
/// It has to be spelled at a concrete type — inside a generic function the compiler cannot see
/// the inherent impl and would always answer `false`, which is exactly the vacuous test being
/// repaired — so it is reached through a macro rather than a helper function.
mod deserializability {
    use std::marker::PhantomData;

    pub struct Probe<T>(PhantomData<T>);

    pub trait Fallback {
        fn is_deserializable() -> bool {
            false
        }
    }

    impl<T> Fallback for Probe<T> {}

    impl<T: serde::de::DeserializeOwned> Probe<T> {
        pub fn is_deserializable() -> bool {
            true
        }
    }
}

macro_rules! is_deserializable {
    ($type:ty) => {{
        #[allow(unused_imports)]
        use crate::deserializability::Fallback as _;
        crate::deserializability::Probe::<$type>::is_deserializable()
    }};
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
    // Restore accepts a corrupt content digest on purpose: integrity is re-checked at every
    // evaluation and every grant, where the mismatch becomes an auditable deny naming the
    // version that failed. The tests below pin that behaviour.
    PolicyRegistry::restore(&poisoned).unwrap()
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
        stored_ledger(&healthy),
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
        stored_ledger(&healthy),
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

    // Authority-carrying state is Serialize-only: it comes back through a validating restore,
    // never through a bare `from_str`. The round trip still has to be faithful — a restore that
    // quietly dropped or reshaped state would be as bad as one that trusted it.
    let decoded_policies = stored_policies(&pdp);
    assert_eq!(&decoded_policies, pdp.policies());

    let registry = ContextRegistry::restore(&serde_json::to_string(pdp.registry()).unwrap())
        .expect("the fixture registry restores");
    assert_eq!(&registry, pdp.registry());

    let restored = PolicyDecisionPoint::restore(registry, decoded_policies, stored_ledger(&pdp))
        .expect("the fixture restores");
    assert_eq!(restored.delegations(), pdp.delegations());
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
    let registry = ContextRegistry::restore(&saturated).expect("a saturated epoch is well formed");

    let mut pdp =
        PolicyDecisionPoint::restore(registry, base.policies().clone(), stored_ledger(&base))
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
    let ledger = StoredDelegationLedger::decode(&saturated).unwrap();

    let mut pdp =
        PolicyDecisionPoint::restore(base.registry().clone(), base.policies().clone(), ledger)
            .expect("grant-1 is genuinely admissible, so the replay admits it");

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

    // The refusal is now at the restore boundary itself: a forged placement never becomes a
    // `PolicyRegistry` at all, so there is no value for a decision point to be handed.
    assert!(matches!(
        PolicyRegistry::restore(&relocated),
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
    assert_eq!(
        permit.content_digest(),
        pdp.policies().active_digest(&application()).unwrap()
    );
    // The obligations are not on the permit: they are reachable only through the revalidating
    // admission below, which is what makes the check unskippable.
    let permit = outcome.into_permit().unwrap();
    let proof = pdp.admit(permit).expect("the state has not moved");
    assert_eq!(proof.obligations(), &obligations(&["log-access"]));
    drop(proof);

    let denied = pdp.authorize(&request_for(&pdp, OUTSIDER));
    let Authorization::Denied(report) = &denied else {
        panic!("the outsider is denied and gets no authoritative permit");
    };
    assert!(denied.permit().is_none());
    assert_denied(report, DenyReason::NoApplicableRule);
}

/// Test-quality repair. The test above asserts what a permit *contains*; it asserts nothing
/// about unforgeability, and would pass unchanged if every gate were removed. This one pins the
/// gate itself.
///
/// It holds the whole governing rule in place: no type that carries or confers authority may
/// round-trip through public `Deserialize` into a live authority position, so a serialized
/// permit — or policy set, or ledger, or registry, or cache entry — is a one-directional audit
/// artifact that can never be read back. `Decision` is asserted *deserializable* as a positive
/// control: without it, a probe that always answered "no" would make every other line vacuous,
/// which is the exact failure being repaired.
#[test]
fn no_authority_carrying_type_can_be_reconstructed_from_bytes() {
    // Positive control: the probe genuinely detects a `Deserialize` impl. These are reports and
    // inputs, freely constructible on purpose, because none of them grants anything.
    assert!(is_deserializable!(Decision), "probe is broken");
    assert!(is_deserializable!(DecisionRequest), "probe is broken");
    assert!(is_deserializable!(DecisionTrace), "probe is broken");
    assert!(is_deserializable!(DelegationRequest), "probe is broken");
    assert!(is_deserializable!(PolicyRule), "probe is broken");

    // The gate. Each of these carries or confers authority, and each must be reachable only
    // through its own validating constructor.
    assert!(!is_deserializable!(ratahq_authz::AuthoritativePermit));
    assert!(!is_deserializable!(Authorization));
    assert!(!is_deserializable!(PolicySet));
    assert!(!is_deserializable!(ratahq_authz::ActivatedPolicySet));
    assert!(!is_deserializable!(ratahq_authz::ApplicationPolicyHistory));
    assert!(!is_deserializable!(PolicyRegistry));
    assert!(!is_deserializable!(ratahq_authz::DelegationGrant));
    assert!(!is_deserializable!(ratahq_authz::DelegationLedger));
    assert!(!is_deserializable!(ContextRegistry));
    assert!(!is_deserializable!(ratahq_authz::ActorRecord));
    assert!(!is_deserializable!(ratahq_authz::CacheEntry));
    assert!(!is_deserializable!(ratahq_authz::DecisionCache));

    // And the behavioural half: a permit serializes for audit, and those exact bytes buy nothing.
    // The only mint is `authorize`, whose permit arm is unreachable for a denied request.
    let mut pdp = fixture();
    let outcome = pdp.authorize(&request_for(&pdp, OWNER));
    let permit = outcome.permit().expect("the owner is permitted");
    let encoded = serde_json::to_string(permit).unwrap();
    assert!(encoded.contains("sha256:"));

    // Those same bytes parse only as an inert report shape. Whatever a holder does with them,
    // there is no function in this crate that turns them back into an authoritative permit: the
    // permit's own field set is not even a `Decision`, and `Decision` grants nothing anyway.
    assert!(serde_json::from_str::<Decision>(&encoded).is_err());

    // A denied request yields no permit to serialize in the first place.
    let denied = pdp.authorize(&request_for(&pdp, OUTSIDER));
    assert!(denied.permit().is_none());
    assert!(denied.into_permit().is_none());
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

// ---------------------------------------------------------------------------------------
// 13. Second adversarial-review regressions: one trusted construction path.
//
// The first repair plugged the outer types and left the carriers open. These pin the carriers.
// ---------------------------------------------------------------------------------------

/// Second review, blocker 1. A policy set is stored as a JSON object keyed by rule identifier,
/// and JSON permits a repeated key. Decoding into a `BTreeMap` keeps the last one, so a
/// prohibition followed by a same-identifier permit becomes a *permit* before any validation
/// runs — the duplicate is gone before `PolicySet::new` could refuse it.
///
/// Hand-written bytes, not a re-encoded fixture: the collapse happens during decoding, so a
/// duplicate cannot be expressed by serializing anything.
#[test]
fn a_stored_policy_set_repeating_a_rule_id_is_refused_rather_than_collapsing_to_the_last_rule() {
    let prohibition =
        serde_json::to_string(&prohibit_rule("rule-collision", OWNER, RESOURCE_INSTANCE)).unwrap();
    let permit =
        serde_json::to_string(&permit_rule("rule-collision", OWNER, PURPOSE, &[])).unwrap();
    let stored = format!(
        r#"{{"applications":{{"{APPLICATION}":{{"versions":{{"1":{{"set":{{"policy_set":"ledger-policy","application":"{APPLICATION}","version":1,"rules":{{"rule-collision":{prohibition},"rule-collision":{permit}}}}},"content_digest":"sha256:0000000000000000000000000000000000000000000000000000000000000000"}}}},"active":1,"retired":[]}}}}}}"#
    );

    let restored = PolicyRegistry::restore(&stored);
    assert!(
        matches!(&restored, Err(AuthzError::DuplicateRuleId { rule }) if rule == "rule-collision"),
        "a repeated rule id must refuse the set, got {restored:?}"
    );
}

/// Second review, blocker 2. A hand-built ledger granting authority its delegator does not hold
/// must be refused at restore, and must not yield a permit by any other route.
///
/// This is the forged-root case: `actor-outsider` holds nothing under the active policy, yet the
/// stored ledger says it delegated `read` to `actor-delegate`. Trusting the ledger would let a
/// file conjure authority that no `grant_delegation` call ever created.
#[test]
fn a_stored_ledger_granting_authority_its_delegator_does_not_hold_is_refused_at_restore() {
    let base = fixture();
    let forged = format!(
        r#"{{"grants":{{"grant-forged":{{"delegation":"grant-forged","delegator":"{OUTSIDER}","delegate":"{DELEGATE}","application":"{APPLICATION}","resource_class":"{RESOURCE_CLASS}","resource_scope":{{"scope":"any-instance"}},"action":"{ACTION}","purpose":"{PURPOSE}","parent":null,"obligations":[],"depth":1}}}},"revoked":[],"revocation_epoch":0,"authority_generation":0}}"#
    );

    // Decoding is not admission: the bytes are well formed, and are still refused.
    let stored = StoredDelegationLedger::decode(&forged).expect("the forged ledger is well formed");
    let restored =
        PolicyDecisionPoint::restore(base.registry().clone(), base.policies().clone(), stored);
    assert!(
        matches!(
            &restored,
            Err(AuthzError::DelegationRestoreRefused { delegation, .. }) if delegation == "grant-forged"
        ),
        "a forged grant must refuse the whole restore, got {restored:?}"
    );

    // And the second half of the claim: no permit, by any route. With the ledger refused there is
    // no decision point holding it, and the delegate has no other path to the resource.
    let mut honest = PolicyDecisionPoint::restore(
        base.registry().clone(),
        base.policies().clone(),
        stored_ledger(&base),
    )
    .expect("the fixture's own empty ledger restores");
    let request = request_for(&honest, DELEGATE);
    assert_denied(&honest.decide(&request), DenyReason::NoApplicableRule);
    assert!(honest.authorize(&request).permit().is_none());
}

/// Second review, blocker 2, depth. A stored grant cannot claim a shorter chain than it has: the
/// depth is re-derived from the parent and compared, so a re-delegation forged as a root — which
/// would escape its parent's revocation subtree — is refused.
#[test]
fn an_orphaned_stored_re_delegation_is_refused_by_the_parent_requirement() {
    let mut base = fixture();
    base.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    base.grant_delegation(delegation(
        "grant-2",
        DELEGATE,
        SUBDELEGATE,
        Some("grant-1"),
    ))
    .unwrap();

    let encoded = serde_json::to_string(base.delegations()).unwrap();
    let flattened = encoded.replace(
        r#""parent":"grant-1","obligations":[],"depth":2"#,
        r#""parent":null,"obligations":[],"depth":1"#,
    );
    assert_ne!(flattened, encoded, "the child grant was not found");

    let stored = StoredDelegationLedger::decode(&flattened).unwrap();
    let restored =
        PolicyDecisionPoint::restore(base.registry().clone(), base.policies().clone(), stored);
    // Orphaned from its parent, the delegate holds the permission only through a delegation, so
    // the parent requirement refuses it — the same rule that stops a live parentless
    // re-delegation. This case changes both `parent` and `depth`; the declared-depth comparison
    // on its own is established by `remediation_close_01_gap7_declared_depth_alone_is_compared`.
    assert!(
        matches!(
            &restored,
            Err(AuthzError::DelegationRestoreRefused { delegation, .. }) if delegation == "grant-2"
        ),
        "a flattened re-delegation must be refused, got {restored:?}"
    );
}

/// Second review, blocker 2, revocation coherence. Revocation is subtree-closed in every live
/// ledger, so a stored one that revokes a parent while leaving its child live is describing a
/// state this crate never produces — and it is exactly the escape the subtree rule prevents.
#[test]
fn a_stored_ledger_whose_revocation_is_not_subtree_closed_is_refused() {
    let mut base = fixture();
    base.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    base.grant_delegation(delegation(
        "grant-2",
        DELEGATE,
        SUBDELEGATE,
        Some("grant-1"),
    ))
    .unwrap();

    let encoded = serde_json::to_string(base.delegations()).unwrap();
    let partial = encoded.replace(
        r#""revoked":[],"revocation_epoch":0"#,
        r#""revoked":["grant-1"],"revocation_epoch":1"#,
    );
    assert_ne!(partial, encoded, "the revocation state was not found");

    let stored = StoredDelegationLedger::decode(&partial).unwrap();
    let restored =
        PolicyDecisionPoint::restore(base.registry().clone(), base.policies().clone(), stored);
    assert!(
        matches!(
            &restored,
            Err(AuthzError::DelegationRevocationStateRefused { .. })
        ),
        "an unclosed revocation subtree must be refused, got {restored:?}"
    );
}

/// Second review, blocker 2, epoch coherence. A ledger recording revocations at revocation epoch
/// 0 never advanced its epoch, which is what would let a cache keep serving permits the
/// revocation should have invalidated.
#[test]
fn a_stored_ledger_recording_revocations_at_epoch_zero_is_refused() {
    let mut base = fixture();
    base.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();

    let encoded = serde_json::to_string(base.delegations()).unwrap();
    let understated = encoded.replace(
        r#""revoked":[],"revocation_epoch":0"#,
        r#""revoked":["grant-1"],"revocation_epoch":0"#,
    );
    assert_ne!(understated, encoded, "the revocation state was not found");

    let stored = StoredDelegationLedger::decode(&understated).unwrap();
    assert!(matches!(
        PolicyDecisionPoint::restore(base.registry().clone(), base.policies().clone(), stored),
        Err(AuthzError::DelegationRevocationStateRefused { .. })
    ));
}

/// Second review, crate-wide audit. The context registry confers authority too: an actor acts
/// only when this registry says it is canonical. A stored registry that files one actor's record
/// under another's key would make a lookup of the key answer with a record that is not its own.
#[test]
fn a_stored_context_registry_with_a_misfiled_actor_record_is_refused() {
    let base = fixture();
    let encoded = serde_json::to_string(base.registry()).unwrap();
    let misfiled = encoded.replace(
        &format!(r#""{PROVISIONAL}":{{"actor":"{PROVISIONAL}""#),
        &format!(r#""{PROVISIONAL}":{{"actor":"{OWNER}""#),
    );
    assert_ne!(misfiled, encoded, "the provisional record was not found");

    assert!(matches!(
        ContextRegistry::restore(&misfiled),
        Err(AuthzError::ContextRegistryRestoreRefused { .. })
    ));
}

/// Second review, major 3. Binding a permit to policy content says what it was decided under; it
/// says nothing about whether that state still holds. Every way the state can move must make a
/// held permit refuse revalidation, or the permit is replayable after the change that should
/// have ended it.
#[test]
fn a_permit_is_refused_by_revalidation_once_the_state_it_was_minted_under_moves() {
    // Freshly minted, against unchanged state.
    let mut pdp = fixture();
    let permit = pdp
        .authorize(&request_for(&pdp, OWNER))
        .into_permit()
        .expect("the owner is permitted");
    assert_eq!(pdp.revalidate(&permit), Ok(()));

    // Context epoch: the owner's certainty is downgraded after the permit was minted.
    let mut moved = fixture();
    let held = moved
        .authorize(&request_for(&moved, OWNER))
        .into_permit()
        .expect("the owner is permitted");
    moved
        .registry_mut()
        .set_certainty(&actor(OWNER), IdentityCertainty::Retired)
        .unwrap();
    assert_eq!(
        moved.revalidate(&held),
        Err(PermitStaleness::ContextEpochMoved)
    );

    // Retirement: the application has no active policy at all any more.
    let mut retired = fixture();
    let held = retired
        .authorize(&request_for(&retired, OWNER))
        .into_permit()
        .expect("the owner is permitted");
    retired
        .retire_policy(&application(), PolicyVersion(1))
        .unwrap();
    assert_eq!(
        retired.revalidate(&held),
        Err(PermitStaleness::PolicyAbsent)
    );

    // Activation: a successor version supersedes the one the permit names.
    let mut superseded = fixture();
    let held = superseded
        .authorize(&request_for(&superseded, OWNER))
        .into_permit()
        .expect("the owner is permitted");
    superseded
        .activate_policy(policy_set(
            2,
            vec![permit_rule(
                "rule-owner-read",
                OWNER,
                PURPOSE,
                &["log-access"],
            )],
        ))
        .unwrap();
    assert_eq!(
        superseded.revalidate(&held),
        Err(PermitStaleness::PolicyVersionMoved)
    );

    // Revocation: a delegated permit held across the revocation that carried it.
    let mut revoked = fixture();
    revoked
        .grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    let held = revoked
        .authorize(&request_for(&revoked, DELEGATE))
        .into_permit()
        .expect("the delegate is permitted");
    assert_eq!(revoked.revalidate(&held), Ok(()));
    revoked
        .revoke_delegation(&delegation_id("grant-1"))
        .unwrap();
    assert_eq!(
        revoked.revalidate(&held),
        Err(PermitStaleness::RevocationEpochMoved)
    );

    // Content: the same version number over different content is a different policy.
    let mut other = PolicyDecisionPoint::new();
    {
        let registry = other.registry_mut();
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
    other
        .activate_policy(policy_set(
            1,
            vec![
                permit_rule("rule-owner-read", OWNER, PURPOSE, &["log-access"]),
                permit_rule("rule-extra", OUTSIDER, PURPOSE, &[]),
            ],
        ))
        .unwrap();
    assert_eq!(
        other.revalidate(&permit),
        Err(PermitStaleness::PolicyContentChanged)
    );
}

/// Second review, major 4, plus third review, major 2. Activating at `u64::MAX` is an
/// unrecoverable self-inflicted denial of service: the cache treats a saturated axis as
/// never-fresh so every lookup evicts. The exclusive ceiling still refuses a premature jump
/// into that band. It does **not** mean that installing `ceiling - 1` leaves a later rotation;
/// that terminal case is [`remediation_rt_01_exhausted_policy_version_refuses_next_activation`].
#[test]
fn activating_a_policy_version_at_the_ceiling_is_refused_rather_than_disabling_the_crate() {
    let mut pdp = fixture();
    for proposed in [
        // The boundary itself: refused *at* the ceiling, not merely above it.
        POLICY_VERSION_ACTIVATION_CEILING.value(),
        u64::MAX,
        u64::MAX - 1,
        POLICY_VERSION_ACTIVATION_CEILING.value() + 1,
    ] {
        let refused = pdp.activate_policy(policy_set(
            proposed,
            vec![permit_rule("rule-owner-read", OWNER, PURPOSE, &[])],
        ));
        assert!(
            matches!(&refused, Err(AuthzError::PolicyVersionAtCeiling { proposed: p, .. }) if *p == proposed),
            "version {proposed} must be refused, got {refused:?}"
        );
    }

    // The refusals recorded nothing: version 1 is still active and still deciding. The last
    // ordinary version remains activatable as the terminal value of this u64 domain — not as
    // reserved room for a further rotation.
    assert_eq!(
        pdp.policies().active_version(&application()),
        Some(PolicyVersion(1))
    );
    assert!(pdp.decide(&request_for(&pdp, OWNER)).is_permit());
    let last_ordinary = POLICY_VERSION_LAST_ORDINARY.value();
    pdp.activate_policy(policy_set(
        last_ordinary,
        vec![permit_rule("rule-owner-read", OWNER, PURPOSE, &[])],
    ))
    .unwrap();

    // A stored registry cannot smuggle one at or past the ceiling either.
    let encoded = serde_json::to_string(pdp.policies()).unwrap();
    for smuggled in [POLICY_VERSION_ACTIVATION_CEILING.value(), u64::MAX] {
        let over = encoded.replace(&last_ordinary.to_string(), &smuggled.to_string());
        assert_ne!(over, encoded, "the activated version was not found");
        assert!(
            matches!(
                PolicyRegistry::restore(&over),
                Err(AuthzError::PolicyRegistryPlacementMismatch { .. })
            ),
            "a stored version {smuggled} must be refused"
        );
    }
}

// ---------------------------------------------------------------------------------------
// 14. Third adversarial-review regressions.
// ---------------------------------------------------------------------------------------

/// Third review, major 3. Restore replayed *every* stored grant through current admissibility
/// before adopting the stored revocations, so a grant that was legitimate when issued, was then
/// revoked, and whose policy was later retired made the whole snapshot unrestorable — an
/// authorization service that cannot restart after an entirely ordinary policy lifecycle, on
/// account of authority that had already been taken away.
///
/// The two halves are pinned together, because the repair must not weaken the live case: a
/// revoked historical grant restores and confers nothing, while a grant that is still live and
/// would not be admitted today still refuses the whole restore.
#[test]
fn a_revoked_historical_grant_restores_while_a_live_inadmissible_grant_still_refuses() {
    // Issued under version 1, revoked, and only then is version 1 retired. Every step is an
    // ordinary operation and the snapshot is coherent.
    let mut lifecycle = fixture();
    lifecycle
        .grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    lifecycle
        .revoke_delegation(&delegation_id("grant-1"))
        .unwrap();
    lifecycle
        .retire_policy(&application(), PolicyVersion(1))
        .unwrap();

    let mut restored = PolicyDecisionPoint::restore(
        lifecycle.registry().clone(),
        stored_policies(&lifecycle),
        stored_ledger(&lifecycle),
    )
    .expect("a correctly revoked historical grant must not block restore");

    // It came back as history, not as authority: still revoked, and conferring nothing.
    assert!(restored.delegations().is_revoked(&delegation_id("grant-1")));
    let request = request_for(&restored, DELEGATE);
    assert_denied(&restored.decide(&request), DenyReason::PolicyAbsent);
    assert!(restored.authorize(&request).permit().is_none());

    // The live half is unchanged. The same grant, never revoked, does not restore once the
    // policy that carried it is gone: a live grant must pass full current admissibility.
    let mut live = fixture();
    live.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    live.retire_policy(&application(), PolicyVersion(1))
        .unwrap();
    let refused = PolicyDecisionPoint::restore(
        live.registry().clone(),
        stored_policies(&live),
        stored_ledger(&live),
    );
    assert!(
        matches!(
            &refused,
            Err(AuthzError::DelegationRestoreRefused { delegation, .. }) if delegation == "grant-1"
        ),
        "a live grant that is no longer admissible must refuse the restore, got {refused:?}"
    );
}

/// Third review, major 4, decode bound. The duplicate-preserving map visitor pre-allocated from
/// the decoder's `size_hint` — a value taken from the same untrusted bytes as the data — and
/// applied no entry cap, so a stored artifact could demand an unbounded allocation. The
/// pre-allocation is now a small constant regardless of the hint, and any one keyed collection
/// beyond the declared maximum is refused rather than decoded.
#[test]
fn a_stored_collection_beyond_the_declared_entry_cap_is_refused_at_decode() {
    // One entry over the declared maximum, in the cheapest collection that goes through the
    // visitor. Every key is distinct, so this is a size refusal and not a duplicate refusal.
    let over = 65_537;
    let mut applications = String::new();
    for index in 0..over {
        if index > 0 {
            applications.push(',');
        }
        applications.push_str(&format!(r#""app-{index:06}":"{TENANT}""#));
    }
    let stored = format!(
        r#"{{"actors":{{}},"applications":{{{applications}}},"resources":{{}},"actions":[],"purposes":[],"context_epoch":1}}"#
    );

    let refused = ContextRegistry::restore(&stored);
    assert!(
        matches!(&refused, Err(AuthzError::RestoreDecode { reason, .. }) if reason.contains("declared maximum")),
        "an oversized stored collection must be refused, got {refused:?}"
    );

    // The same shape one entry under the cap is accepted, so the refusal is the cap and not the
    // collection being large at all.
    let under = applications
        .rsplit_once(',')
        .expect("more than one application")
        .0
        .to_owned();
    let accepted = format!(
        r#"{{"actors":{{}},"applications":{{{under}}},"resources":{{}},"actions":[],"purposes":[],"context_epoch":1}}"#
    );
    assert!(ContextRegistry::restore(&accepted).is_ok());
}

/// Third review, major 4, cache bound. Every dimension of a request is part of the cache key and
/// a caller chooses those dimensions, so an unbounded cache grows with request volume alone. The
/// cache now holds a declared capacity and evicts at it. Eviction is the safe direction: an
/// evicted decision is recomputed from live state, which is what this cache does whenever it
/// cannot prove an entry fresh.
#[test]
fn the_decision_cache_evicts_at_its_declared_capacity_rather_than_growing_unbounded() {
    let mut pdp = fixture_with_capacities(2, MAX_EVENT_LOG_RECORDS);

    // Four requests that differ only in dimensions the key covers, so each is a distinct entry.
    for (which_instance, which_purpose) in [
        (RESOURCE_INSTANCE, PURPOSE),
        (OTHER_INSTANCE, PURPOSE),
        (RESOURCE_INSTANCE, OTHER_PURPOSE),
        (OTHER_INSTANCE, OTHER_PURPOSE),
    ] {
        let mut request = request_for(&pdp, OWNER);
        request.resource_instance = instance(which_instance);
        request.purpose = purpose(which_purpose);
        pdp.decide(&request);
        assert!(
            pdp.cached_decision_count() <= 2,
            "the cache exceeded its declared capacity"
        );
    }
    assert_eq!(pdp.cached_decision_count(), 2);
    assert!(pdp.cache_statistics().evictions > 0);

    // Evicting is not weakening: the owner is still permitted, recomputed rather than served.
    assert!(pdp.decide(&request_for(&pdp, OWNER)).is_permit());
}

/// Third review, major 4, log bound. The decision event log appended to an unbounded `Vec`. It
/// now has a declared capacity and the failure mode at that capacity is fail-closed, not
/// drop-the-record: an administrative operation refuses *before* it mutates anything, and a
/// decision — which cannot refuse, because `decide` is total — denies.
#[test]
fn a_full_event_log_refuses_administration_and_denies_every_decision() {
    // Capacity 4; the fixture's own activation takes the first record.
    let mut pdp = fixture_with_capacities(MAX_CACHED_DECISIONS, 4);
    let request = request_for(&pdp, OWNER);
    for _ in 0..3 {
        assert!(pdp.decide(&request).is_permit());
    }
    assert!(pdp.event_log().is_full());

    // A decision can no longer be recorded, so it is no longer permitted.
    assert_denied(&pdp.decide(&request), DenyReason::EvaluationFailure);
    assert!(pdp.authorize(&request).permit().is_none());

    // And administration refuses rather than mutating state it could not record.
    assert!(matches!(
        pdp.activate_policy(policy_set(
            2,
            vec![permit_rule("rule-owner-read", OWNER, PURPOSE, &[])]
        )),
        Err(AuthzError::EventLogFull { .. })
    ));
    assert!(matches!(
        pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None)),
        Err(AuthzError::EventLogFull { .. })
    ));
    assert!(matches!(
        pdp.retire_policy(&application(), PolicyVersion(1)),
        Err(AuthzError::EventLogFull { .. })
    ));

    // The refusals recorded nothing and changed nothing: still version 1, still no grant.
    assert_eq!(
        pdp.policies().active_version(&application()),
        Some(PolicyVersion(1))
    );
    assert!(pdp.delegations().get(&delegation_id("grant-1")).is_none());
    assert_eq!(pdp.event_log().len(), 4);
}

/// Third review, blocker 2. `revalidate` was offered, never compelled: nothing forced an
/// enforcement point to call it, so a permit stayed trusted forever after a policy retirement, a
/// delegation revocation, or a certainty downgrade. Revalidation is now the step that *produces*
/// the capability rather than a check beside it — a bare permit names no obligations and confers
/// nothing, and the only source of a `PermitToAct` is `admit`, which consumes the permit and
/// revalidates it.
#[test]
fn a_permit_confers_nothing_until_admission_and_admission_refuses_once_the_state_moves() {
    // Retirement.
    let mut retired = fixture();
    let permit = retired
        .authorize(&request_for(&retired, OWNER))
        .into_permit()
        .expect("the owner is permitted");
    retired
        .retire_policy(&application(), PolicyVersion(1))
        .unwrap();
    // Refused, and the permit is consumed by the attempt: there is nothing left to hold, and no
    // second route to the obligations.
    assert_eq!(retired.admit(permit), Err(PermitStaleness::PolicyAbsent));

    // Delegation revocation.
    let mut revoked = fixture();
    revoked
        .grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    let permit = revoked
        .authorize(&request_for(&revoked, DELEGATE))
        .into_permit()
        .expect("the delegate is permitted");
    // Before the revocation the same permit admits, and names its obligations.
    let permit = revoked
        .admit(permit)
        .expect("the state has not moved yet")
        .release();
    revoked
        .revoke_delegation(&delegation_id("grant-1"))
        .unwrap();
    assert_eq!(
        revoked.admit(permit),
        Err(PermitStaleness::RevocationEpochMoved)
    );

    // Certainty downgrade.
    let mut downgraded = fixture();
    let permit = downgraded
        .authorize(&request_for(&downgraded, OWNER))
        .into_permit()
        .expect("the owner is permitted");
    downgraded
        .registry_mut()
        .set_certainty(&actor(OWNER), IdentityCertainty::Retired)
        .unwrap();
    assert_eq!(
        downgraded.admit(permit),
        Err(PermitStaleness::ContextEpochMoved)
    );
}

// ---------------------------------------------------------------------------------------
// 15. 2026-09-05 remediation: SEC-10, SEC-09, RT-01.
// ---------------------------------------------------------------------------------------

fn grant_with(
    pdp: &mut PolicyDecisionPoint,
    id: &str,
    from: &str,
    to: &str,
    parent: Option<&str>,
    duties: &[&str],
) {
    let mut request = delegation(id, from, to, parent);
    request.obligations = obligations(duties);
    pdp.grant_delegation(request).unwrap();
}

fn dual_root_policy(version: u64) -> PolicySet {
    policy_set(
        version,
        vec![
            permit_rule("rule-owner-read", OWNER, PURPOSE, &["log-access"]),
            permit_rule("rule-outsider-read", OUTSIDER, PURPOSE, &["log-outsider"]),
        ],
    )
}

fn owner_only_policy(version: u64) -> PolicySet {
    policy_set(
        version,
        vec![permit_rule(
            "rule-owner-read",
            OWNER,
            PURPOSE,
            &["log-access"],
        )],
    )
}

fn permit_obligations(decision: &Decision) -> BTreeSet<ObligationId> {
    match decision {
        Decision::Permit { obligations, .. } => obligations.clone(),
        Decision::Deny { .. } => panic!("expected a permit, got {decision:?}"),
    }
}

/// SEC-10: two live grants to one intermediate carry different obligations. Resolution must
/// follow the child's named parent, not the lexically first grant to that actor.
#[test]
fn remediation_sec_10_branching_obligations_follow_named_parent() {
    let mut pdp = fixture();
    grant_with(&mut pdp, "grant-aaa", OWNER, DELEGATE, None, &["duty-aaa"]);
    grant_with(&mut pdp, "grant-zzz", OWNER, DELEGATE, None, &["duty-zzz"]);
    grant_with(
        &mut pdp,
        "grant-bob",
        DELEGATE,
        SUBDELEGATE,
        Some("grant-zzz"),
        &["duty-bob"],
    );

    let duties = permit_obligations(&pdp.decide(&request_for(&pdp, SUBDELEGATE)));
    assert_eq!(
        duties,
        obligations(&["log-access", "duty-zzz", "duty-bob"]),
        "the child named grant-zzz; sibling grant-aaa obligations must not substitute"
    );
    assert_eq!(
        pdp.decide(&request_for(&pdp, SUBDELEGATE))
            .trace()
            .delegation_chain,
        vec![delegation_id("grant-bob"), delegation_id("grant-zzz"),]
    );
}

/// SEC-10: withdrawing the named parent (by collapsing its backing authority, leaving the
/// sibling grant live) must not let the child ride the unrelated sibling.
#[test]
fn remediation_sec_10_revoked_named_parent_is_not_bypassed_via_sibling() {
    let mut pdp = fixture();
    pdp.activate_policy(dual_root_policy(2)).unwrap();
    grant_with(&mut pdp, "grant-aaa", OWNER, DELEGATE, None, &["duty-aaa"]);
    grant_with(
        &mut pdp,
        "grant-zzz",
        OUTSIDER,
        DELEGATE,
        None,
        &["duty-zzz"],
    );
    grant_with(
        &mut pdp,
        "grant-bob",
        DELEGATE,
        SUBDELEGATE,
        Some("grant-zzz"),
        &["duty-bob"],
    );
    assert!(pdp.decide(&request_for(&pdp, SUBDELEGATE)).is_permit());

    pdp.revoke_delegation(&delegation_id("grant-zzz")).unwrap();
    assert_denied(
        &pdp.decide(&request_for(&pdp, SUBDELEGATE)),
        DenyReason::DelegationRevoked,
    );
    // The sibling grant still authorizes the intermediate; it must not resurrect the child.
    let alice = permit_obligations(&pdp.decide(&request_for(&pdp, DELEGATE)));
    assert_eq!(alice, obligations(&["log-access", "duty-aaa"]));

    // Collapse-without-revoke: child grant stays live, named parent path is dead, sibling lives.
    let mut collapsed = fixture();
    collapsed.activate_policy(dual_root_policy(2)).unwrap();
    grant_with(
        &mut collapsed,
        "grant-aaa",
        OWNER,
        DELEGATE,
        None,
        &["duty-aaa"],
    );
    grant_with(
        &mut collapsed,
        "grant-zzz",
        OUTSIDER,
        DELEGATE,
        None,
        &["duty-zzz"],
    );
    grant_with(
        &mut collapsed,
        "grant-bob",
        DELEGATE,
        SUBDELEGATE,
        Some("grant-zzz"),
        &["duty-bob"],
    );
    collapsed.activate_policy(owner_only_policy(3)).unwrap();
    assert_denied(
        &collapsed.decide(&request_for(&collapsed, SUBDELEGATE)),
        DenyReason::DelegationDelegatorLacksPermission,
    );
    assert!(
        collapsed
            .decide(&request_for(&collapsed, DELEGATE))
            .is_permit()
    );
    let named_dead = collapsed.grant_delegation(delegation(
        "grant-bob-2",
        DELEGATE,
        SUBDELEGATE,
        Some("grant-zzz"),
    ));
    assert!(
        matches!(named_dead, Err(AuthzError::DelegatorLacksPermission { .. })),
        "a new child must not name a dead parent while a sibling grant lives, got {named_dead:?}"
    );
}

/// SEC-10: an invalid first candidate (dead first grant to the actor) must not mask a later
/// valid complete path.
#[test]
fn remediation_sec_10_invalid_first_candidate_does_not_mask_valid_second() {
    let mut pdp = fixture();
    pdp.activate_policy(dual_root_policy(2)).unwrap();
    grant_with(
        &mut pdp,
        "grant-aaa",
        OUTSIDER,
        DELEGATE,
        None,
        &["duty-aaa"],
    );
    grant_with(&mut pdp, "grant-zzz", OWNER, DELEGATE, None, &["duty-zzz"]);

    pdp.activate_policy(owner_only_policy(3)).unwrap();
    let duties = permit_obligations(&pdp.decide(&request_for(&pdp, DELEGATE)));
    assert_eq!(duties, obligations(&["log-access", "duty-zzz"]));
    assert_eq!(
        pdp.decide(&request_for(&pdp, DELEGATE))
            .trace()
            .delegation_chain,
        vec![delegation_id("grant-zzz")]
    );
}

/// SEC-10: named-parent scope is the path that authorizes; depth remains a hard bound.
#[test]
fn remediation_sec_10_named_parent_scope_and_depth_still_bind() {
    let mut pdp = fixture();
    let mut wide = delegation("grant-aaa", OWNER, DELEGATE, None);
    wide.resource_scope = ResourceScope::AnyInstance;
    wide.obligations = obligations(&["duty-wide"]);
    pdp.grant_delegation(wide).unwrap();

    let mut narrow = delegation("grant-zzz", OWNER, DELEGATE, None);
    narrow.resource_scope = ResourceScope::Instance {
        instance: instance(RESOURCE_INSTANCE),
    };
    narrow.obligations = obligations(&["duty-narrow"]);
    pdp.grant_delegation(narrow).unwrap();

    let mut child = delegation("grant-bob", DELEGATE, SUBDELEGATE, Some("grant-zzz"));
    child.resource_scope = ResourceScope::Instance {
        instance: instance(RESOURCE_INSTANCE),
    };
    child.obligations = obligations(&["duty-child"]);
    pdp.grant_delegation(child).unwrap();

    let on_named = permit_obligations(&pdp.decide(&request_for(&pdp, SUBDELEGATE)));
    assert_eq!(
        on_named,
        obligations(&["log-access", "duty-narrow", "duty-child"])
    );

    let mut other_instance = request_for(&pdp, SUBDELEGATE);
    other_instance.resource_instance = instance(OTHER_INSTANCE);
    assert_denied(&pdp.decide(&other_instance), DenyReason::NoApplicableRule);

    let mut alice_other = request_for(&pdp, DELEGATE);
    alice_other.resource_instance = instance(OTHER_INSTANCE);
    assert_eq!(
        permit_obligations(&pdp.decide(&alice_other)),
        obligations(&["log-access", "duty-wide"])
    );

    pdp.registry_mut()
        .register_actor(actor("actor-fourth"), IdentityCertainty::Canonical)
        .unwrap();
    pdp.grant_delegation(delegation(
        "grant-deep",
        SUBDELEGATE,
        "actor-fourth",
        Some("grant-bob"),
    ))
    .unwrap();
    let mut fourth = request_for(&pdp, "actor-fourth");
    fourth.resource_instance = instance(RESOURCE_INSTANCE);
    assert!(pdp.decide(&fourth).is_permit());
    assert_eq!(MAX_DELEGATION_DEPTH, 3);
    pdp.registry_mut()
        .register_actor(actor("actor-fifth"), IdentityCertainty::Canonical)
        .unwrap();
    assert!(matches!(
        pdp.grant_delegation(delegation(
            "grant-too-deep",
            "actor-fourth",
            "actor-fifth",
            Some("grant-deep"),
        )),
        Err(AuthzError::DelegationDepthExceeded {
            depth: 4,
            limit: 3,
            ..
        })
    ));
}

/// SEC-10: a prohibition on the actor still outranks every complete path; a prohibition on
/// one intermediate invalidates that path only.
#[test]
fn remediation_sec_10_prohibition_outranks_complete_paths() {
    let mut pdp = fixture();
    pdp.activate_policy(dual_root_policy(2)).unwrap();
    grant_with(&mut pdp, "grant-aaa", OUTSIDER, DELEGATE, None, &[]);
    grant_with(&mut pdp, "grant-zzz", OWNER, DELEGATE, None, &[]);
    grant_with(
        &mut pdp,
        "grant-bob",
        DELEGATE,
        SUBDELEGATE,
        Some("grant-zzz"),
        &[],
    );

    pdp.activate_policy(
        PolicySet::new(
            PolicySetId::new("ledger-policy").unwrap(),
            application(),
            PolicyVersion(3),
            vec![
                permit_rule("rule-owner-read", OWNER, PURPOSE, &["log-access"]),
                permit_rule("rule-outsider-read", OUTSIDER, PURPOSE, &["log-outsider"]),
                prohibit_rule("rule-ban-sub", SUBDELEGATE, RESOURCE_INSTANCE),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    assert_denied(
        &pdp.decide(&request_for(&pdp, SUBDELEGATE)),
        DenyReason::ExplicitProhibition,
    );
    assert!(pdp.decide(&request_for(&pdp, DELEGATE)).is_permit());

    let mut path_ban = fixture();
    path_ban.activate_policy(dual_root_policy(2)).unwrap();
    grant_with(
        &mut path_ban,
        "grant-aaa",
        OUTSIDER,
        DELEGATE,
        None,
        &["duty-aaa"],
    );
    grant_with(
        &mut path_ban,
        "grant-zzz",
        OWNER,
        DELEGATE,
        None,
        &["duty-zzz"],
    );
    path_ban
        .activate_policy(
            PolicySet::new(
                PolicySetId::new("ledger-policy").unwrap(),
                application(),
                PolicyVersion(3),
                vec![
                    permit_rule("rule-owner-read", OWNER, PURPOSE, &["log-access"]),
                    permit_rule("rule-outsider-read", OUTSIDER, PURPOSE, &["log-outsider"]),
                    prohibit_rule("rule-ban-outsider", OUTSIDER, RESOURCE_INSTANCE),
                ],
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        permit_obligations(&path_ban.decide(&request_for(&path_ban, DELEGATE))),
        obligations(&["log-access", "duty-zzz"])
    );
}

/// SEC-09: a policy-backed cached denial must not survive a later legitimate grant.
#[test]
fn remediation_sec_09_deny_then_grant_permits_immediately() {
    let mut pdp = fixture();
    let request = request_for(&pdp, DELEGATE);
    assert_denied(&pdp.decide(&request), DenyReason::NoApplicableRule);
    assert_eq!(pdp.cached_decision_count(), 1);
    let hits_before_grant = pdp.cache_statistics().hits;
    let revocation_before = pdp.delegations().revocation_epoch();
    let context_before = pdp.registry().context_epoch();
    let version_before = pdp.policies().active_version(&application());

    grant_with(
        &mut pdp,
        "grant-1",
        OWNER,
        DELEGATE,
        None,
        &["notify-owner"],
    );

    assert_eq!(pdp.delegations().revocation_epoch(), revocation_before);
    assert_eq!(pdp.registry().context_epoch(), context_before);
    assert_eq!(
        pdp.policies().active_version(&application()),
        version_before
    );

    let permitted = pdp.decide(&request);
    assert_eq!(
        permit_obligations(&permitted),
        obligations(&["log-access", "notify-owner"])
    );
    assert_eq!(
        pdp.cache_statistics().hits,
        hits_before_grant,
        "the cached denial must not be served after the grant"
    );
    assert!(pdp.decide(&request_for(&pdp, OWNER)).is_permit());
}

/// SEC-09: revoke still denies, and a later restore of a granted snapshot does not resurrect
/// a stale denial.
#[test]
fn remediation_sec_09_revoke_denies_and_restore_does_not_resurrect_denial() {
    let mut pdp = fixture();
    let request = request_for(&pdp, DELEGATE);
    grant_with(
        &mut pdp,
        "grant-1",
        OWNER,
        DELEGATE,
        None,
        &["notify-owner"],
    );
    assert!(pdp.decide(&request).is_permit());

    pdp.revoke_delegation(&delegation_id("grant-1")).unwrap();
    assert_denied(&pdp.decide(&request), DenyReason::DelegationRevoked);

    let mut granted = fixture();
    assert_denied(
        &granted.decide(&request_for(&granted, DELEGATE)),
        DenyReason::NoApplicableRule,
    );
    grant_with(
        &mut granted,
        "grant-1",
        OWNER,
        DELEGATE,
        None,
        &["notify-owner"],
    );
    assert!(granted.decide(&request_for(&granted, DELEGATE)).is_permit());

    let signer = ratahq_authz::SnapshotSigner::from_custody_secret([0x21; 32]);
    let verifying =
        ratahq_authz::SnapshotVerifyingKey::from_configured_hex(&signer.verification_key_hex())
            .unwrap();
    let sealed = granted.seal(&signer).unwrap();
    let mut restored = PolicyDecisionPoint::restore_sealed(&sealed, &verifying).unwrap();
    assert_eq!(restored.cached_decision_count(), 0);
    assert_eq!(
        permit_obligations(&restored.decide(&request_for(&restored, DELEGATE))),
        obligations(&["log-access", "notify-owner"])
    );

    assert_denied(
        &restored.decide(&request_for(&restored, OUTSIDER)),
        DenyReason::NoApplicableRule,
    );
    grant_with(
        &mut restored,
        "grant-outsider",
        OWNER,
        OUTSIDER,
        None,
        &["notify-outsider"],
    );
    assert_eq!(
        permit_obligations(&restored.decide(&request_for(&restored, OUTSIDER))),
        obligations(&["log-access", "notify-outsider"])
    );
}

/// SEC-09: a cached denial that survives capacity pressure until a grant must still be
/// evicted by the authority-generation axis, and later capacity eviction must recompute
/// from live state rather than resurrect the denial.
#[test]
fn remediation_sec_09_capacity_eviction_does_not_resurrect_stale_denial() {
    let mut pdp = fixture_with_capacities(1, MAX_EVENT_LOG_RECORDS);
    let delegate_request = request_for(&pdp, DELEGATE);
    assert_denied(&pdp.decide(&delegate_request), DenyReason::NoApplicableRule);
    assert_eq!(pdp.cached_decision_count(), 1);
    let evictions_before_grant = pdp.cache_statistics().evictions;

    grant_with(
        &mut pdp,
        "grant-1",
        OWNER,
        DELEGATE,
        None,
        &["notify-owner"],
    );
    assert_eq!(
        permit_obligations(&pdp.decide(&delegate_request)),
        obligations(&["log-access", "notify-owner"])
    );
    assert!(
        pdp.cache_statistics().evictions > evictions_before_grant,
        "the grant must stale-evict the cached denial, not serve it"
    );

    assert!(pdp.decide(&request_for(&pdp, OWNER)).is_permit());
    assert_eq!(pdp.cached_decision_count(), 1);
    assert_eq!(
        permit_obligations(&pdp.decide(&delegate_request)),
        obligations(&["log-access", "notify-owner"])
    );
}

/// SEC-09: a stored ledger from before the authority-generation field is incomplete schema.
#[test]
fn remediation_sec_09_incomplete_ledger_schema_is_refused() {
    let incomplete = r#"{"grants":{},"revoked":[],"revocation_epoch":0}"#;
    assert!(
        matches!(
            StoredDelegationLedger::decode(incomplete),
            Err(AuthzError::RestoreDecode {
                artifact: "delegation ledger",
                ..
            })
        ),
        "a ledger omitting authority_generation must refuse restore"
    );
}

/// SEC-09: grants persisted at generation 0 never recorded a grant mutation.
#[test]
fn remediation_sec_09_zero_generation_with_grants_is_refused_at_restore() {
    let mut base = fixture();
    grant_with(&mut base, "grant-1", OWNER, DELEGATE, None, &[]);
    let encoded = serde_json::to_string(base.delegations()).unwrap();
    let zeroed = encoded.replace("\"authority_generation\":1", "\"authority_generation\":0");
    assert_ne!(zeroed, encoded, "authority_generation was not found");
    let stored = StoredDelegationLedger::decode(&zeroed).unwrap();
    assert!(
        matches!(
            PolicyDecisionPoint::restore(base.registry().clone(), base.policies().clone(), stored),
            Err(AuthzError::DelegationRevocationStateRefused { .. })
        ),
        "grants at authority generation 0 must refuse restore"
    );
}

/// RT-01: installing the last ordinary version exhausts this u64 domain. The next activation
/// is refused. The ceiling was not lowered to fake further headroom.
#[test]
fn remediation_rt_01_exhausted_policy_version_refuses_next_activation() {
    assert_eq!(POLICY_VERSION_HEADROOM, 1024);
    assert_eq!(
        POLICY_VERSION_ACTIVATION_CEILING.value(),
        u64::MAX - POLICY_VERSION_HEADROOM
    );
    assert_eq!(
        POLICY_VERSION_LAST_ORDINARY.value() + 1,
        POLICY_VERSION_ACTIVATION_CEILING.value()
    );

    let mut pdp = fixture();
    pdp.activate_policy(policy_set(
        POLICY_VERSION_LAST_ORDINARY.value(),
        vec![permit_rule("rule-owner-read", OWNER, PURPOSE, &[])],
    ))
    .unwrap();
    assert_eq!(
        pdp.policies().active_version(&application()),
        Some(POLICY_VERSION_LAST_ORDINARY)
    );
    assert!(pdp.decide(&request_for(&pdp, OWNER)).is_permit());

    let next = pdp.activate_policy(policy_set(
        POLICY_VERSION_ACTIVATION_CEILING.value(),
        vec![permit_rule("rule-owner-read", OWNER, PURPOSE, &[])],
    ));
    assert!(
        matches!(
            &next,
            Err(AuthzError::PolicyVersionDomainExhausted {
                highest,
                last_ordinary,
                ..
            }) if *highest == POLICY_VERSION_LAST_ORDINARY.value()
                && *last_ordinary == POLICY_VERSION_LAST_ORDINARY.value()
        ),
        "next activation after last ordinary must be domain exhaustion, got {next:?}"
    );
    assert_eq!(
        pdp.policies().active_version(&application()),
        Some(POLICY_VERSION_LAST_ORDINARY)
    );
}

/// RT-01: a restored terminal policy still refuses the next activation. Recovery is not
/// lowering this ceiling.
#[test]
fn remediation_rt_01_exhausted_state_restores_and_still_refuses() {
    let mut pdp = fixture();
    pdp.activate_policy(policy_set(
        POLICY_VERSION_LAST_ORDINARY.value(),
        vec![permit_rule("rule-owner-read", OWNER, PURPOSE, &[])],
    ))
    .unwrap();
    let signer = ratahq_authz::SnapshotSigner::from_custody_secret([0x21; 32]);
    let verifying =
        ratahq_authz::SnapshotVerifyingKey::from_configured_hex(&signer.verification_key_hex())
            .unwrap();
    let sealed = pdp.seal(&signer).unwrap();
    let mut restored = PolicyDecisionPoint::restore_sealed(&sealed, &verifying).unwrap();
    assert_eq!(
        restored.policies().active_version(&application()),
        Some(POLICY_VERSION_LAST_ORDINARY)
    );
    let next = restored.activate_policy(policy_set(
        POLICY_VERSION_LAST_ORDINARY.value().saturating_add(1),
        vec![permit_rule("rule-owner-read", OWNER, PURPOSE, &[])],
    ));
    assert!(
        matches!(&next, Err(AuthzError::PolicyVersionDomainExhausted { .. })),
        "restored exhaustion must still refuse, got {next:?}"
    );
    assert_eq!(POLICY_VERSION_HEADROOM, 1024);
}

/// CLOSE-01 gap 7: restore compares the declared chain depth against the depth the recorded
/// parent chain derives, independently of the parent requirement. Only `depth` changes here;
/// the parent stays recorded and alive, and the untouched ledger is the positive control.
#[test]
fn remediation_close_01_gap7_declared_depth_alone_is_compared() {
    let mut base = fixture();
    base.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    base.grant_delegation(delegation(
        "grant-2",
        DELEGATE,
        SUBDELEGATE,
        Some("grant-1"),
    ))
    .unwrap();
    let encoded = serde_json::to_string(base.delegations()).unwrap();

    let untouched = StoredDelegationLedger::decode(&encoded).unwrap();
    assert!(
        PolicyDecisionPoint::restore(base.registry().clone(), base.policies().clone(), untouched)
            .is_ok(),
        "the unmodified ledger must restore"
    );

    for (declared, expected_detail) in [
        (1, "declares chain depth 1, but its parent chain derives 2"),
        (3, "declares chain depth 3, but its parent chain derives 2"),
    ] {
        let understated = encoded.replace(
            r#""parent":"grant-1","obligations":[],"depth":2"#,
            &format!(r#""parent":"grant-1","obligations":[],"depth":{declared}"#),
        );
        assert_ne!(understated, encoded, "the child grant was not found");
        let stored = StoredDelegationLedger::decode(&understated).unwrap();
        let restored =
            PolicyDecisionPoint::restore(base.registry().clone(), base.policies().clone(), stored);
        match restored {
            Err(AuthzError::DelegationRestoreRefused { delegation, detail }) => {
                assert_eq!(delegation, "grant-2");
                assert_eq!(detail, expected_detail);
            }
            other => panic!("depth {declared} must be refused by the depth comparison: {other:?}"),
        }
    }
}

/// SEC-09 (independent review): a held permit is bound to the delegation-authority generation,
/// and a permit minted at a saturated freshness axis can never prove it is still current.
/// Pre-fix, `revalidate` compared only the two epochs, so a grant that left the revocation
/// epoch untouched, or a revocation at a saturated epoch, left a held permit admissible.
#[test]
fn remediation_sec_09_held_permits_bind_generation_and_refuse_saturated_axes() {
    // A new grant moves the authority generation but not the revocation epoch.
    let mut pdp = fixture();
    let permit = pdp
        .authorize(&request_for(&pdp, OWNER))
        .into_permit()
        .expect("the owner is permitted");
    assert_eq!(pdp.revalidate(&permit), Ok(()));
    let epoch_before = pdp.delegations().revocation_epoch();
    pdp.grant_delegation(delegation("grant-1", OWNER, DELEGATE, None))
        .unwrap();
    assert_eq!(pdp.delegations().revocation_epoch(), epoch_before);
    assert_eq!(
        pdp.revalidate(&permit),
        Err(PermitStaleness::DelegationAuthorityMoved)
    );
    assert!(pdp.admit(permit).is_err());

    // A revocation at a saturated revocation epoch cannot advance the epoch; the permit minted
    // there is refused even though every recorded position still "matches".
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
    let ledger = StoredDelegationLedger::decode(&saturated).unwrap();
    let mut pdp =
        PolicyDecisionPoint::restore(base.registry().clone(), base.policies().clone(), ledger)
            .unwrap();
    let held = pdp
        .authorize(&request_for(&pdp, DELEGATE))
        .into_permit()
        .expect("the delegate is permitted through grant-1");
    assert_eq!(
        pdp.revalidate(&held),
        Err(PermitStaleness::FreshnessAxisSaturated)
    );
    pdp.revoke_delegation(&delegation_id("grant-1")).unwrap();
    assert_eq!(
        pdp.delegations().revocation_epoch().value(),
        u64::MAX,
        "a saturated epoch stays where it is"
    );
    assert!(
        pdp.admit(held).is_err(),
        "authorize -> revoke -> admit must not accept authority the revocation ended"
    );
    assert_denied(
        &pdp.decide(&request_for(&pdp, DELEGATE)),
        DenyReason::DelegationRevoked,
    );
}
