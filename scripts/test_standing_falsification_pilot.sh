#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
crate_dir="$repo_dir/experiments/standing-propagation-oracle"
prereg_rel="experiments/standing-propagation-oracle/fixtures/falsification-pilot-v1.preregistration.json"
report_rel="experiments/standing-propagation-oracle/fixtures/falsification-pilot-v1.report.json"
frozen_commit="1abcf18328d352ade6d94e62a4ed211da25aee0e"
expected_prereg_sha="80ed06a5d274648100d24ce66eb4ed6bcfd4b38f9b02a298cf822cc139d26021"
expected_report_sha="416341e5c6c1edac337e1f80ce077cd92eeb3e784ca8849cfccfd5c7cce33adf"
test_root="$(mktemp -d "${TMPDIR:-/tmp}/ratahq-standing-pilot.XXXXXX")"
trap 'rm -rf "$test_root"' EXIT HUP INT TERM

cd "$repo_dir"

git show "$frozen_commit:$prereg_rel" >"$test_root/frozen-preregistration.json"
cmp "$test_root/frozen-preregistration.json" "$prereg_rel"

actual_prereg_sha="$(cargo run --quiet --locked --manifest-path "$crate_dir/Cargo.toml" \
  --bin standing-preregister -- "$prereg_rel")"
test "$actual_prereg_sha" = "$expected_prereg_sha"

cargo run --quiet --locked --manifest-path "$crate_dir/Cargo.toml" \
  --bin standing-pilot -- "$prereg_rel" "$frozen_commit" "$frozen_commit" \
  >"$test_root/report-a.json"
cargo run --quiet --locked --manifest-path "$crate_dir/Cargo.toml" \
  --bin standing-pilot -- "$prereg_rel" "$frozen_commit" "$frozen_commit" \
  >"$test_root/report-b.json"
cmp "$test_root/report-a.json" "$test_root/report-b.json"
cmp "$test_root/report-a.json" "$report_rel"

python3 - "$report_rel" "$expected_report_sha" <<'PY'
import json
import pathlib
import sys

envelope = json.loads(pathlib.Path(sys.argv[1]).read_text())
assert envelope["report_sha256"] == sys.argv[2]
report = envelope["report"]
assert report["passed_metrics"] == 7
assert report["failed_metrics"] == 1
assert report["behaviorally_complete_scenarios"] == 0
assert report["advancement_disposition"] == "rejected-no-propagation-retained"
assert report["retained_production_target"] == "direct-evidence/no-propagation"
assert report["production_authorized"] is False
assert report["independent_review_status"] == "pending"
assert len(report["unavailable_required_comparators"]) == 7
failures = [metric for metric in report["metric_results"] if metric["status"] == "fail"]
assert len(failures) == 1
assert failures[0]["scenario_id"] == "SP-04"
assert failures[0]["observed"] == "1/16"
PY

bash scripts/test_standing_propagation_oracle.sh >"$test_root/oracle-gates.out"
grep -Fq 'ALL_STANDING_PROPAGATION_ORACLE_GATES_OK' "$test_root/oracle-gates.out"
git diff --check

echo ALL_STANDING_FALSIFICATION_PILOT_GATES_OK
