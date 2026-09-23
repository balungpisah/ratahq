#!/bin/sh
# Independently reproducible gate for the readiness-ledger row
# "Architecture / authorization and policy".
#
# It proves four things and nothing more:
#   1. the ratahq-authz suite passes from a clean --locked invocation;
#   2. the journey tests this row's evidence object names still exist in the
#      source tree, so the evidence cannot silently rot away from the code;
#   3. the crate's own fail-closed lints are still declared in its manifest;
#   4. the owning-service mediation tests still exist: RataHqService holds the
#      sole PolicyDecisionPoint and routes privileged commands through
#      admit → pdp.authorize → pdp.admit.
#
# It does NOT prove that every HTTP, worker, cache, or direct-storage path is
# mediated. Policy/session/registry administration still uses a MaintenanceToken
# bypass. Those residuals are stated in the evidence object rather than papered
# over here.
#
# It does NOT re-run cargo fmt / clippy: those are owned by the existing
# scripts/check_v6_*_regressions.sh gates, and duplicating them here would let
# two gates disagree about the same evidence.
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
engine_manifest="$repository_root/engine/Cargo.toml"
crate_manifest="$repository_root/engine/ratahq-authz/Cargo.toml"
journey_tests="$repository_root/engine/ratahq-authz/tests/authorization_contract.rs"

cd "$repository_root"

if [ ! -f "$journey_tests" ]; then
  echo "AUTHORIZATION_POLICY_REFUSED: journey test file is missing at $journey_tests" >&2
  exit 1
fi

echo "--- toolchain identity ---"
rustc --version
cargo --version

# ---------------------------------------------------------------------------
# 1. The crate's whole suite: unit tests plus the journey suite.
#
# There are no environment-gated tests in this crate, so a green run here is a
# run, never a skip.
# ---------------------------------------------------------------------------
echo "--- ratahq-authz suite ---"
cargo test -p ratahq-authz --locked --manifest-path "$engine_manifest"

# ---------------------------------------------------------------------------
# 2. Journey-test existence.
#
# One name per load-bearing claim of the contract card. If a claim's test is
# renamed or deleted, this gate refuses rather than reporting green on a suite
# that no longer covers it.
# ---------------------------------------------------------------------------
echo "--- journey-test existence ---"
required_tests="
an_empty_decision_point_denies_a_well_formed_request
an_unknown_actor_denies
an_unknown_application_denies
a_tenant_that_does_not_own_the_application_denies
an_unknown_resource_class_or_instance_denies
an_unknown_action_or_purpose_denies
an_actor_with_no_rule_denies_with_the_default_reason
an_application_with_no_active_policy_denies
a_request_naming_a_stale_context_epoch_denies
the_permit_path_names_its_exact_policy_version_and_obligations
a_version_pin_that_matches_the_active_version_permits_and_one_that_does_not_denies
a_permit_for_one_purpose_does_not_carry_to_another
a_purpose_mismatch_is_distinguished_from_no_rule_at_all
an_actor_whose_identity_is_uncertain_cannot_reach_a_protected_action
every_non_canonical_identity_state_denies
a_request_asserting_the_wrong_identity_certainty_denies
activation_is_forward_only_and_a_version_is_immutable_once_activated
an_empty_policy_set_cannot_be_built
retiring_the_active_version_leaves_the_application_denying_everything
activating_a_successor_retires_the_predecessor_and_a_pin_to_it_denies
a_prohibition_outranks_a_permission_on_the_same_instance
a_delegate_holding_a_live_grant_is_permitted_and_the_chain_is_traced
a_delegated_permit_carries_the_union_of_chain_and_root_obligations
a_delegator_that_does_not_hold_the_permission_cannot_grant_it
a_delegation_cannot_widen_its_parents_scope_or_purpose
a_delegation_chain_cannot_exceed_the_declared_depth_limit
revocation_denies_the_delegate_on_every_later_decision
revoking_a_grant_revokes_its_whole_redelegation_subtree
revoking_a_grant_that_does_not_exist_is_refused_rather_than_silently_accepted
a_chain_collapses_when_the_root_delegators_own_permission_is_retired
a_chain_collapses_when_the_root_delegators_identity_becomes_uncertain
an_identical_repeat_request_is_served_from_the_cache
a_revocation_invalidates_the_cached_permit_on_the_revocation_axis
an_activation_invalidates_the_cached_permit_on_the_policy_version_axis
retiring_the_policy_invalidates_cached_permits_and_stops_caching_entirely
a_context_epoch_change_invalidates_the_cached_permit_on_the_context_axis
a_certainty_change_denies_an_actor_that_was_previously_permitted
cache_keys_separate_requests_that_differ_on_any_dimension
a_policy_set_whose_content_no_longer_matches_its_digest_fails_its_own_integrity_check
a_poisoned_active_policy_set_makes_every_decision_deny
a_rule_smuggled_into_an_activated_set_fails_its_integrity_check
a_poisoned_policy_set_cannot_be_used_to_grant_a_delegation_either
every_decision_carries_a_complete_trace
a_trace_discloses_nothing_about_the_request_beyond_its_digest
a_deny_reason_is_a_fixed_class_and_never_carries_caller_text
every_activation_grant_revocation_and_decision_appends_exactly_one_event
a_decision_event_carries_a_digest_and_not_the_request
a_cache_served_decision_is_still_logged_and_marked_as_cached
two_identically_built_decision_points_produce_identical_decisions_and_logs
a_policy_set_digest_is_stable_across_rule_insertion_order
the_decision_types_round_trip_through_serde_and_reject_unknown_fields
the_policy_and_event_types_round_trip_through_serde
a_noncanonical_identifier_is_rejected_at_the_deserialization_boundary
"

missing=0
required_count=0
for name in $required_tests; do
  required_count=$((required_count + 1))
  if ! grep -qE "^fn ${name}\(" "$journey_tests"; then
    echo "AUTHORIZATION_POLICY_REFUSED: required journey test '$name' does not exist" >&2
    missing=$((missing + 1))
  fi
done

if [ "$missing" -ne 0 ]; then
  echo "AUTHORIZATION_POLICY_REFUSED: $missing required journey test(s) are absent" >&2
  exit 1
fi

# The two in-module unit tests carry the identifier-boundary and
# identity-certainty vocabulary claims and live in src/, not tests/.
for name in authorization_identifiers_validate_at_the_boundary only_canonical_identity_may_act; do
  required_count=$((required_count + 1))
  if ! grep -qrE "fn ${name}\(" "$repository_root/engine/ratahq-authz/src"; then
    echo "AUTHORIZATION_POLICY_REFUSED: required unit test '$name' does not exist" >&2
    exit 1
  fi
done

echo "--- owning-service mediation ---"
owning_journey="$repository_root/engine/ratahq-service/tests/owning_service_journey.rs"
if [ ! -f "$owning_journey" ]; then
  echo "AUTHORIZATION_POLICY_REFUSED: owning-service journey is missing at $owning_journey" >&2
  exit 1
fi
for name in \
  a_permit_for_one_action_cannot_be_spent_on_another \
  a_permit_for_one_target_cannot_be_spent_on_another \
  a_permit_for_one_application_cannot_register_another
do
  required_count=$((required_count + 1))
  if ! grep -qE "^fn ${name}\(" "$owning_journey"; then
    echo "AUTHORIZATION_POLICY_REFUSED: owning-service mediation test '$name' does not exist" >&2
    exit 1
  fi
done

echo "all $required_count required test functions exist"

# ---------------------------------------------------------------------------
# 3. The crate's fail-closed lints are still declared.
#
# `unwrap_used` and `expect_used` denied outside tests is what keeps a panic
# from becoming this module's failure mode. A manifest that quietly drops them
# would leave the suite green while the guarantee is gone.
# ---------------------------------------------------------------------------
echo "--- fail-closed lint declarations ---"
# The crate either declares each lint itself or inherits the workspace
# policy (`[lints]` + `workspace = true`) from a root manifest that does.
workspace_manifest="$repository_root/engine/Cargo.toml"
inherits_workspace_lints=0
if awk '/^\[lints\]$/ { in_lints = 1; next } /^\[/ { in_lints = 0 }
        in_lints && /^workspace[[:space:]]*=[[:space:]]*true$/ { found = 1 }
        END { exit !found }' "$crate_manifest"; then
  inherits_workspace_lints=1
fi
for lint in 'unsafe_code = "forbid"' 'unwrap_used = "deny"' 'expect_used = "deny"'; do
  if grep -qF "$lint" "$crate_manifest"; then
    continue
  fi
  if [ "$inherits_workspace_lints" = 1 ] && grep -qF "$lint" "$workspace_manifest"; then
    continue
  fi
  echo "AUTHORIZATION_POLICY_REFUSED: $crate_manifest no longer declares or inherits $lint" >&2
  exit 1
done
echo "unsafe_code forbidden; unwrap_used and expect_used denied"

echo "NOTE: RataHqService mediates privileged commands through ratahq-authz;"
echo "NOTE: maintenance-token administration and unmediated alternate paths remain residual."
echo AUTHORIZATION_POLICY_OK
