#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
crate_dir="$repo_dir/experiments/standing-propagation-oracle"
test_root="$(mktemp -d "${TMPDIR:-/tmp}/ratahq-two-channel-passport.XXXXXX")"
trap 'rm -rf "$test_root"' EXIT HUP INT TERM

cargo fmt --check --manifest-path "$crate_dir/Cargo.toml"
cargo clippy --locked --manifest-path "$crate_dir/Cargo.toml" --all-targets -- -D warnings
cargo test --release --locked --manifest-path "$crate_dir/Cargo.toml" \
  --test two_channel_passport_contract
cargo run --quiet --release --locked --manifest-path "$crate_dir/Cargo.toml" \
  --bin standing-two-channel-passport >"$test_root/report-a.json"
cargo run --quiet --release --locked --manifest-path "$crate_dir/Cargo.toml" \
  --bin standing-two-channel-passport >"$test_root/report-b.json"
cmp "$test_root/report-a.json" "$test_root/report-b.json"

python3 - "$test_root/report-a.json" \
  "$crate_dir/fixtures/two-channel-passport.expected.sha256" <<'PY'
import json
import pathlib
import sys

envelope = json.loads(pathlib.Path(sys.argv[1]).read_text())
expected = pathlib.Path(sys.argv[2]).read_text().strip()
report = envelope["report"]
assert envelope["report_sha256"] == expected
assert report["parameter_count"] == 48
assert report["confidence_policy_count"] == 4
assert report["candidate_count"] == 192
assert report["direct_evidence_channel"]["preservation_verified"] is True
assert report["direct_evidence_channel"]["contextual_orientation_may_mutate_direct_evidence"] is False
assert report["best_eligible_development_grid_candidate_id"] == \
    "social-r1of2-d1-l4-trim2--confidence-n4-delta1of20"
selected = next(
    candidate for candidate in report["candidates"]
    if candidate["parameters"]["parameter_set_id"] + "--" +
       candidate["confidence_policy"]["policy_id"] ==
       report["best_eligible_development_grid_candidate_id"]
)
assert selected["published_orientation_count"] == 28
assert selected["abstained_orientation_count"] == 343
assert selected["development_metrics"]["coverage"]["value"] == "4/53"
assert selected["aggregate_and_cohort_non_harm_passed"] is True
assert selected["matched_cell_harm_ceiling_passed"] is True
assert selected["attack_constraints"]["lone_capture_fixture_zero"] is True
assert selected["attack_constraints"]["completion_fixture_gain_bounded_by_own_contribution"] is True
assert selected["attack_constraints"]["bounded_grid_marginal_gain_established"] is True
assert selected["attack_constraints"]["hidden_common_control_safety_established"] is False
assert report["held_out_cell_count"] == report["prospective_threshold_count"] == 0
assert report["representative_social_validity_established"] is False
assert report["advancement_authorized"] is report["production_authorized"] is False
assert report["disposition"] == \
    "development-grid-candidate-only-production-contextual-channel-still-abstains"
PY

cargo fmt --check --all --manifest-path "$repo_dir/engine/Cargo.toml"
cargo clippy --locked --manifest-path "$repo_dir/engine/Cargo.toml" \
  -p ratahq-service -p ratahq-api --all-targets -- -D warnings
cargo test --locked --manifest-path "$repo_dir/engine/Cargo.toml" \
  -p ratahq-service --test consumer_service_journey \
  computation_separates_direct_evidence_from_contextual_abstention
cargo test --locked --manifest-path "$repo_dir/engine/Cargo.toml" \
  -p ratahq-api --test consumer_api v1_routes_use_only_the_owning_service
# The process journey requires an operator-supplied PostgreSQL URL. Clippy above compiles that
# target; the environment-independent service and HTTP contracts execute here.

git -C "$repo_dir" diff --check
echo ALL_STANDING_TWO_CHANNEL_PASSPORT_CHECKS_OK
