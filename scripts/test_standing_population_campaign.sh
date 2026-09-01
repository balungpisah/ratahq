#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
crate_dir="$repo_dir/experiments/standing-propagation-oracle"
test_root="$(mktemp -d "${TMPDIR:-/tmp}/ratahq-standing-population.XXXXXX")"
trap 'rm -rf "$test_root"' EXIT HUP INT TERM

cargo fmt --check --manifest-path "$crate_dir/Cargo.toml"
cargo clippy --locked --manifest-path "$crate_dir/Cargo.toml" --all-targets -- -D warnings
cargo test --locked --manifest-path "$crate_dir/Cargo.toml" --test population_campaign_contract
cargo run --quiet --locked --manifest-path "$crate_dir/Cargo.toml" \
  --bin standing-population-campaign >"$test_root/report-a.json"
cargo run --quiet --locked --manifest-path "$crate_dir/Cargo.toml" \
  --bin standing-population-campaign >"$test_root/report-b.json"
cmp "$test_root/report-a.json" "$test_root/report-b.json"

python3 - "$test_root/report-a.json" "$crate_dir/fixtures/population-campaign.expected.sha256" <<'PY'
import json
import pathlib
import sys

envelope = json.loads(pathlib.Path(sys.argv[1]).read_text())
expected = pathlib.Path(sys.argv[2]).read_text().strip()
report = envelope["report"]
assert envelope["report_sha256"] == expected
assert report["training_cell_count"] == report["development_cell_count"] == 20
assert report["anchor_count_sweep"] == [2, 4, 6]
assert report["non_anchor_target_count_per_family"] == 82
assert report["training_method_row_count"] == report["development_method_row_count"] == 3690
assert report["development_outcome"] == "failed-safe-baseline-conjunction"
assert report["candidate_beats_or_ties_all_safe_baselines"] is False
comparisons = {row["overall"]["reference"]: row["overall"] for row in report["safe_baseline_comparisons"]}
assert comparisons["DirectEvidenceOnly"]["utility_brier_delta"] == "13255549/5516231840"
assert comparisons["BayesianDirect"]["utility_brier_delta"] == "13255549/5516231840"
assert report["held_out_cell_count"] == report["prospective_threshold_count"] == 0
assert report["representative_population_safety_established"] is False
assert report["advancement_authorized"] is report["production_authorized"] is False
PY

git -C "$repo_dir" diff --check
echo ALL_STANDING_POPULATION_CAMPAIGN_GATES_OK
