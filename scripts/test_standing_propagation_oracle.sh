#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
crate_dir="$repo_dir/experiments/standing-propagation-oracle"
test_root="$(mktemp -d "${TMPDIR:-/tmp}/ratahq-standing-oracle.XXXXXX")"
trap 'rm -rf "$test_root"' EXIT HUP INT TERM

cd "$crate_dir"

cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked

cargo run --quiet --locked --bin standing-oracle -- \
  fixtures/one-hop.synthetic.json >"$test_root/one-hop-a.json"
cargo run --quiet --locked --bin standing-oracle -- \
  fixtures/one-hop.synthetic.json >"$test_root/one-hop-b.json"
cmp "$test_root/one-hop-a.json" "$test_root/one-hop-b.json"

cargo run --quiet --locked --bin standing-simulate >"$test_root/suite-a.json"
cargo run --quiet --locked --bin standing-simulate >"$test_root/suite-b.json"
cmp "$test_root/suite-a.json" "$test_root/suite-b.json"

python3 - "$crate_dir" "$test_root/one-hop-a.json" "$test_root/suite-a.json" <<'PY'
import json
import pathlib
import sys

crate = pathlib.Path(sys.argv[1])
one_hop = json.loads(pathlib.Path(sys.argv[2]).read_text())
suite = json.loads(pathlib.Path(sys.argv[3]).read_text())

expected_oracle = (crate / "fixtures/one-hop.expected.sha256").read_text().strip()
expected_suite = (crate / "fixtures/gameplay-suite.expected.sha256").read_text().strip()
assert one_hop["artifact_sha256"] == expected_oracle
assert suite["report_sha256"] == expected_suite

artifact = one_hop["artifact"]
assert artifact["publication_state"] == "quarantined-internal-experiment"
assert artifact["production_authorized"] is False
assert artifact["mode"] == "internal-experiment"
for iteration in artifact["iterations"]:
    assert iteration["conservation_left"] == iteration["conservation_right"]

report = suite["report"]
assert report["scenario_count"] == 22
assert report["synthetic_fixture_complete_count"] == 22
assert report["fixture_passed_count"] == 13
assert report["fixture_failed_count"] == 7
assert report["fixture_unavailable_count"] == 2
assert report["candidate_development_scenario_count"] == 22
assert report["candidate_execution_count"] == 45
assert report["candidate_matched_outcome_passed_count"] == 22
assert report["held_out_candidate_evidence_count"] == 0
assert report["prospective_threshold_count"] == 0
assert report["production_authorized"] is False
assert report["real_population_safety_established"] is False
assert all(scenario["remaining_external_evidence"] for scenario in report["scenarios"])
assert [scenario["scenario_id"] for scenario in report["scenarios"]] == [
    f"SP-{index:02d}" for index in range(1, 23)
]
PY

if rg -n 'axum|tokio|sqlx|postgres|http::|TcpListener|Router::' Cargo.toml src tests; then
  echo "production-serving dependency or surface found in isolated oracle" >&2
  exit 1
fi

cd "$repo_dir"
git diff --check

echo ALL_STANDING_PROPAGATION_ORACLE_GATES_OK
