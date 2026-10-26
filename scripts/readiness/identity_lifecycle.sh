#!/bin/sh
# Independently reproducible gate for the readiness-ledger row
# "Identity and access / canonical human, membership, and conflict lifecycle".
#
# It proves exactly two things:
#   1. the ratahq-identity crate's own suite passes from a clean --locked
#      invocation, with the workspace lockfile authoritative;
#   2. every journey the ledger row names is covered by a test function that
#      actually exists in the crate, by name.
#
# It does NOT prove OAuth or provider round-trips against a real identity
# provider, cross-application correlation resistance against a deployed system,
# uniqueness under real concurrency, restore, or migration. Those layers are
# absent from this wave and are recorded as limitations in
# readiness-evidence/identity-lifecycle/evidence.json rather than papered over
# here. A gate that cannot fail on them must not imply it checked them.
#
# It also does NOT re-run cargo fmt or cargo clippy: static analysis for this
# workspace is owned by its own gates, and duplicating it here would let two
# gates disagree about the same evidence.
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
engine_manifest="$repository_root/engine/Cargo.toml"
crate_source="$repository_root/engine/ratahq-identity/src"

cd "$repository_root"

if [ ! -d "$crate_source" ]; then
  echo "IDENTITY_LIFECYCLE_REFUSED: crate source is missing at $crate_source" >&2
  exit 1
fi

echo "--- toolchain identity ---"
rustc --version
cargo --version

# ---------------------------------------------------------------------------
# 1. The crate's own suite, locked.
# ---------------------------------------------------------------------------
echo "--- ratahq-identity suite ---"
cargo test --locked --manifest-path "$engine_manifest" -p ratahq-identity

# ---------------------------------------------------------------------------
# 2. Journey coverage by name.
#
# Each name below is the test that carries one journey the ledger row names.
# If a test is renamed or deleted, the journey silently loses its evidence, so
# this gate refuses rather than reporting a green suite that no longer covers
# what the row requires.
# ---------------------------------------------------------------------------
echo "--- named journey coverage ---"

# create-or-bind, both routes
required_tests="direct_signup_creates_one_provisional_person_and_one_provisional_membership
oauth_create_or_bind_binds_the_adapter_minted_principal_to_one_canonical_subject
a_ceremony_may_reject_or_defer_without_creating_anything
binding_an_existing_person_in_a_second_application_creates_a_second_membership"

# cardinality invariants
required_tests="$required_tests
one_pair_holds_at_most_one_pair_reserving_membership
create_returns_the_existing_membership_status_and_never_reactivates
one_exact_external_key_is_reserved_to_at_most_one_subject
one_subject_identifier_can_never_be_created_twice
an_application_has_exactly_one_immutable_owning_tenant"

# provisional / suspected-duplicate / contested entry and exit
required_tests="$required_tests
provisional_entry_and_exit_are_explicit_and_never_silent
suspected_duplicate_entry_and_exit_are_explicit
contested_entry_and_exit_are_explicit"

# The portable-influence eligibility gate was retired on 2026-10-26: no trust-side caller
# existed, so its tests were removed with it.

# link / unlink / leave / rejoin
required_tests="$required_tests
link_adds_a_binding_and_unlink_revokes_only_that_principal
a_link_refuses_a_key_already_reserved_elsewhere
leave_fences_every_binding_and_closes_as_terminated
rejoin_after_termination_creates_a_successor_with_a_fresh_id_and_handle"

# merge and erroneous-merge split repair
required_tests="$required_tests
merge_supersedes_the_duplicate_relation_without_copying_authority
merge_creates_a_provisional_successor_where_the_continuing_person_had_no_relation
merge_refuses_without_the_duplicates_open_resolution_case_or_the_adjudicator_role
an_erroneous_merge_splits_back_to_the_humans_it_joined
a_split_refuses_to_launder_a_relation_onto_another_human
a_split_refuses_an_incomplete_or_foreign_assignment
an_ambiguous_split_assignment_suspends_the_relation_until_the_claimant_is_known"

# recovery and compromise revocation
required_tests="$required_tests
compromise_suspends_every_membership_and_quarantines_every_binding
recovery_restores_control_without_reactivating_or_creating_anything
recovery_cannot_be_completed_without_having_been_begun"

# invalid-transition refusals and the explicit state machines
required_tests="$required_tests
the_membership_table_contains_exactly_the_cards_legal_edges
the_binding_table_contains_exactly_the_cards_legal_edges
no_transition_leaves_a_terminal_membership_state_alive
activate_unrestrict_and_reactivate_are_each_one_edge_only
pair_reservation_covers_five_states_and_no_terminal_one
invalid_membership_transitions_refuse_with_a_typed_error
invalid_binding_transitions_refuse_with_a_typed_error
activation_requires_the_exact_current_and_active_participation_epoch
application_operators_tenant_admins_and_support_cannot_mutate_identity_state
an_authenticated_principal_cannot_be_replayed_into_another_application"

# cross-application non-correlation, determinism, serde round trips
required_tests="$required_tests
two_applications_cannot_correlate_one_human_from_what_they_receive
resolution_never_returns_a_canonical_or_internal_identifier
the_event_log_is_gapless_monotonic_and_deterministic
the_register_round_trips_through_serde_and_refuses_unknown_fields
person_records_round_trip_through_serde_with_unknown_fields_refused
an_event_round_trips_and_carries_no_credential_material
the_adapter_selects_the_namespace_tag_and_the_caller_cannot
a_pairwise_adapter_without_a_sector_fails_closed
handles_are_per_application_and_unpredictable_without_the_key
an_authenticated_principal_carries_bounded_control_only"

# provider-adapter registry facts are journalled, and an open case is visible by its id
required_tests="$required_tests
registering_a_provider_adapter_journals_its_declaration
advancing_a_provider_namespace_version_journals_before_and_after
an_opened_case_is_visible_through_the_person_resolution_and_closes_by_its_id
a_second_compromise_of_a_compromised_person_is_refused_without_effect
a_dual_control_approval_is_journalled_and_refuses_self_approval"

# End-person authentication P1 (docs/plans/end-person-authentication.md, approved
# 2026-10-26): person-mediated commands are bound to one verified subject, the bootstrap
# cannot mint the subject-controller role, provisioning is its own narrow role, and provider
# logins verify offline against tenant-pinned route keys. Added so these journeys cannot
# silently lose their evidence.
required_tests="$required_tests
bootstrap_cannot_mint_the_subject_controller_role
a_subject_capability_refuses_every_subject_command_on_another_person
a_subject_capability_is_refused_once_its_epochs_move
only_a_verified_login_mints_a_subject_capability_and_never_a_privileged_class
provisioning_is_limited_to_creating_a_provisional_person_and_refusals
a_tenant_administrator_registers_routes_only_for_its_own_applications
a_login_verified_before_rotation_or_withdrawal_no_longer_authenticates
issuer_audience_and_authorized_party_confusion_is_refused
algorithm_and_key_confusion_is_refused
expiry_issued_at_and_nonce_are_enforced
max_age_requires_a_fresh_auth_time
the_strict_profile_refuses_duplicates_and_processing_headers
no_capability_binds_a_principal_into_another_applications_membership
a_verified_login_goes_stale_with_its_route_and_with_age
not_before_future_auth_time_and_short_nonces_are_refused
any_provider_subject_is_accepted_as_an_exact_digest_and_a_withdrawn_route_refuses
login_entries_refuse_a_stale_withdrawn_or_rotated_login"

# End-person authentication P2: first-binding invitations and durable session anchors.
required_tests="$required_tests
an_invitation_links_a_fresh_login_into_exactly_its_membership_once
an_invitation_refuses_when_expired_replaced_foreign_or_stale_without_effect
an_invitation_cannot_bind_a_principal_already_bound_elsewhere
invitations_survive_sealed_restore_and_a_dangling_one_is_refused
a_session_anchor_rederives_its_capability_until_anything_it_binds_moves
a_session_anchor_is_refused_after_compromise_or_unlink"

missing=0
required_count=0
for name in $required_tests; do
  required_count=$((required_count + 1))
  if ! grep -rqE "fn ${name}\(" --include='*.rs' "$crate_source"; then
    echo "IDENTITY_LIFECYCLE_REFUSED: required journey test '$name' does not exist" >&2
    missing=$((missing + 1))
  fi
done

if [ "$missing" -ne 0 ]; then
  echo "IDENTITY_LIFECYCLE_REFUSED: $missing required journey test(s) are missing" >&2
  exit 1
fi

# The crate must not silently shrink below the density the row expects.
declared_tests=$(grep -rhoE '#\[test\]' --include='*.rs' "$crate_source" | wc -l | tr -d ' ')
if [ "$declared_tests" -lt 40 ]; then
  echo "IDENTITY_LIFECYCLE_REFUSED: only $declared_tests test functions exist; expected at least 40" >&2
  exit 1
fi

echo "all $required_count required journey tests exist; $declared_tests test functions in the crate"
echo "NOT EVIDENCED BY THIS GATE: OAuth/provider round-trips against a real provider,"
echo "cross-application correlation attacks against a deployed system, uniqueness under"
echo "real concurrency, crash/retry, restore, and migration. See the evidence object."
echo IDENTITY_LIFECYCLE_OK
