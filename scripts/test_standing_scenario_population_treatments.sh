#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
crate_dir="$repo_dir/experiments/standing-propagation-oracle"
test_root="$(mktemp -d "${TMPDIR:-/tmp}/ratahq-standing-treatments.XXXXXX")"
trap 'rm -rf "$test_root"' EXIT HUP INT TERM

cargo fmt --check --manifest-path "$crate_dir/Cargo.toml"
cargo clippy --locked --manifest-path "$crate_dir/Cargo.toml" --all-targets -- -D warnings
cargo test --locked --manifest-path "$crate_dir/Cargo.toml" \
  --test scenario_population_treatments_contract
cargo run --quiet --release --locked --manifest-path "$crate_dir/Cargo.toml" \
  --bin standing-scenario-population-treatments >"$test_root/report-a.json"
cargo run --quiet --release --locked --manifest-path "$crate_dir/Cargo.toml" \
  --bin standing-scenario-population-treatments >"$test_root/report-b.json"
cmp "$test_root/report-a.json" "$test_root/report-b.json"

python3 - "$test_root/report-a.json" \
  "$crate_dir/fixtures/scenario-population-treatments.expected.sha256" <<'PY'
import json
import pathlib
import sys

envelope = json.loads(pathlib.Path(sys.argv[1]).read_text())
expected = pathlib.Path(sys.argv[2]).read_text().strip()
report = envelope["report"]
assert envelope["report_sha256"] == expected
assert report["treatment_scenario_ids"] == ["SP-01", "SP-03"]
assert report["identity_budget_cells"] == report["dense_coalition_cells"] == 4
assert len(report["cells"]) == 8
assert all(len(cell["methods"]) == 9 for cell in report["cells"])
assert all(
    cell["active_controlled_source_count"] <= cell["controlled_identity_count"]
    and cell["anchor_reachable_controlled_source_count"] <= cell["active_controlled_source_count"]
    for cell in report["cells"]
)
assert any(
    next(row for row in cell["methods"] if row["method"] == "ContextualTypedLipschiTrust-Exp-1")
    ["raw_orientation_brier_delta"] not in (None, "0")
    for cell in report["cells"]
)
assert report["held_out_cell_count"] == 0
assert report["prospective_threshold_count"] == 0
assert report["behaviorally_complete_scenario_count"] == 0
assert report["representative_population_safety_established"] is False
assert report["advancement_authorized"] is report["production_authorized"] is False
PY

git -C "$repo_dir" diff --check
echo ALL_STANDING_SCENARIO_POPULATION_AUTOMATED_CHECKS_OK
