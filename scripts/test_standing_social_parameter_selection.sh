#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
crate_dir="$repo_dir/experiments/standing-propagation-oracle"
test_root="$(mktemp -d "${TMPDIR:-/tmp}/ratahq-social-selection.XXXXXX")"
trap 'rm -rf "$test_root"' EXIT HUP INT TERM

cargo fmt --check --manifest-path "$crate_dir/Cargo.toml"
cargo clippy --locked --manifest-path "$crate_dir/Cargo.toml" --all-targets -- -D warnings
cargo test --release --locked --manifest-path "$crate_dir/Cargo.toml" \
  --test social_parameter_selection_contract
cargo run --quiet --release --locked --manifest-path "$crate_dir/Cargo.toml" \
  --bin standing-social-parameter-selection >"$test_root/report-a.json"
cargo run --quiet --release --locked --manifest-path "$crate_dir/Cargo.toml" \
  --bin standing-social-parameter-selection >"$test_root/report-b.json"
cmp "$test_root/report-a.json" "$test_root/report-b.json"

python3 - "$test_root/report-a.json" \
  "$crate_dir/fixtures/social-parameter-selection.expected.sha256" <<'PY'
import json
import pathlib
import sys

envelope = json.loads(pathlib.Path(sys.argv[1]).read_text())
expected = pathlib.Path(sys.argv[2]).read_text().strip()
report = envelope["report"]
assert envelope["report_sha256"] == expected
assert report["candidate_count"] == 64
assert report["training_cell_count"] == report["development_cell_count"] == 20
assert report["best_eligible_development_grid_parameter_set_id"] is None
assert all(not candidate["eligible_in_development_grid"] for candidate in report["candidates"])
assert all(
    len(candidate["safe_baseline_constraints"]) == 3
    and all(row["matched_cell_count"] == 20 for row in candidate["safe_baseline_constraints"])
    for candidate in report["candidates"]
)
hybrid = next(
    candidate for candidate in report["candidates"]
    if candidate["parameters"]["parameter_set_id"] == "social-r1of2-d1-l2-direct-trim2"
)
assert hybrid["graph_reachable_rate"] == "117/410"
assert hybrid["positive_credit_rate"] == "33/410"
assert report["social_usefulness_established"] is False
assert report["representative_social_validity_established"] is False
assert report["held_out_cell_count"] == report["prospective_threshold_count"] == 0
assert report["advancement_authorized"] is report["production_authorized"] is False
assert report["disposition"] == "no-eligible-development-grid-candidate-no-propagation-retained"
PY

git -C "$repo_dir" diff --check
echo ALL_STANDING_SOCIAL_PARAMETER_SELECTION_AUTOMATED_CHECKS_OK
