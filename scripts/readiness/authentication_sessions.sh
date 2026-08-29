#!/bin/sh
# Independently reproducible gate for the readiness-ledger row
# "Architecture / authentication and sessions".
#
# It proves exactly three things and claims nothing else:
#   1. the ratahq-authn suite passes from a clean --locked invocation;
#   2. the end-to-end journey suite exists and names the journeys this row's
#      gate condition depends on — login-proves-only-facts, revocation
#      propagation, and recovery that revokes without upgrading assurance;
#   3. the load-bearing refusals of the selected stack are present in the
#      source as executable tests, not only as prose.
#
# It does NOT re-run fmt/clippy: those are owned by the workspace-wide
# checks, and duplicating them here would let two gates disagree about the
# same evidence. It does NOT evidence any provider adapter, any deployment,
# or the operator API, none of which this wave touches.
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
engine_manifest="$repository_root/engine/Cargo.toml"
crate_src="$repository_root/engine/ratahq-authn/src"
journey="$repository_root/engine/ratahq-authn/tests/authentication_session_journey.rs"

cd "$repository_root"

echo "--- toolchain identity ---"
rustc --version
cargo --version

# ---------------------------------------------------------------------------
# 1. The crate's own suite, locked.
# ---------------------------------------------------------------------------
echo "--- ratahq-authn suite ---"
cargo test -p ratahq-authn --locked --manifest-path "$engine_manifest"

# ---------------------------------------------------------------------------
# 2. The journey suite must exist and name its journeys.
#
# A passing suite that no longer contains the journeys is a green gate over
# nothing, so the names are asserted separately from the run.
# ---------------------------------------------------------------------------
if [ ! -f "$journey" ]; then
  echo "AUTHENTICATION_SESSIONS_REFUSED: journey suite is missing at $journey" >&2
  exit 1
fi

echo "--- journey coverage ---"
for name in \
  the_login_journey_turns_a_verified_assertion_into_declared_control_facts_and_a_session \
  the_revocation_journey_propagates_to_one_session_and_to_a_whole_family \
  the_recovery_journey_revokes_existing_sessions_and_refuses_an_assurance_upgrade \
  the_compromise_journey_revokes_the_named_session_and_the_subjects_whole_family \
  a_recovered_session_still_faces_every_step_up_boundary_it_did_not_earn \
  the_whole_journey_is_deterministic_and_leaks_no_session_identifier
do
  if ! grep -qE "fn ${name}\(" "$journey"; then
    echo "AUTHENTICATION_SESSIONS_REFUSED: journey '$name' is not in $journey" >&2
    exit 1
  fi
  echo "journey present: $name"
done

# ---------------------------------------------------------------------------
# 3. The load-bearing refusals must exist as tests in the crate source.
#
# Each name below corresponds to one release-blocking failure of the
# authentication contract or one avoid-list item of the stack decision.
# ---------------------------------------------------------------------------
echo "--- refusal coverage ---"
for name in \
  a_fact_declares_account_control_and_nothing_else \
  an_unknown_assurance_profile_refuses_rather_than_defaulting \
  a_revoked_session_never_verifies_again \
  advancing_a_binding_epoch_displaces_every_session_of_that_subject \
  advancing_an_application_epoch_displaces_the_whole_application_family \
  both_expiry_bounds_refuse_and_use_slides_only_the_idle_bound \
  a_token_signed_by_the_wrong_key_refuses \
  a_signature_over_the_wrong_domain_refuses \
  every_mutated_claim_field_invalidates_the_signature \
  recovery_revokes_every_existing_session_of_the_subject \
  recovery_cannot_upgrade_assurance_and_says_so_rather_than_clamping \
  verifier_comparison_is_constant_time_and_still_exactly_equality \
  session_identifiers_and_verifiers_keep_secrets_out_of_every_serialized_form \
  an_assertion_that_is_not_externally_verified_is_refused_by_name \
  subject_binding_handles_do_not_correlate_across_applications
do
  if ! grep -rqE "fn ${name}\(" --include='*.rs' "$crate_src"; then
    echo "AUTHENTICATION_SESSIONS_REFUSED: refusal test '$name' is not in $crate_src" >&2
    exit 1
  fi
  echo "refusal present: $name"
done

# ---------------------------------------------------------------------------
# 4. The refusals the stack decision makes by ABSENCE must stay absent.
#
# A generic JWT/JOSE dependency, or a self-contained-token verification path
# that does not take live revocation state, would silently reverse the row's
# gate condition without failing any test above.
# ---------------------------------------------------------------------------
echo "--- absence checks ---"
if grep -rqiE '\b(jsonwebtoken|jose|josekit|jwt_simple|biscuit)\b' \
    "$repository_root/engine/ratahq-authn/Cargo.toml"; then
  echo "AUTHENTICATION_SESSIONS_REFUSED: a generic JWT/JOSE dependency was admitted" >&2
  exit 1
fi
if ! grep -qE 'revocations: &RevocationState' "$crate_src/session.rs"; then
  echo "AUTHENTICATION_SESSIONS_REFUSED: verify no longer requires live revocation state" >&2
  exit 1
fi
echo "no generic JWT/JOSE dependency; verification still requires live revocation state"

echo AUTHENTICATION_SESSIONS_OK
