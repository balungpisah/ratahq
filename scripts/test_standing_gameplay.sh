#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
crate_dir="$repo_dir/experiments/standing-propagation-oracle"
test_root="$(mktemp -d "${TMPDIR:-/tmp}/ratahq-standing-gameplay.XXXXXX")"
trap 'rm -rf "$test_root"' EXIT HUP INT TERM

cd "$crate_dir"
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --test gameplay_contract
cargo test --locked --test gameplay_candidate_contract
cargo run --quiet --locked --bin standing-simulate >"$test_root/report-a.json"
cargo run --quiet --locked --bin standing-simulate >"$test_root/report-b.json"
cmp "$test_root/report-a.json" "$test_root/report-b.json"

cd "$repo_dir"
python3 scripts/check_standing_gameplay_report.py "$test_root/report-a.json"
python3 - "$test_root/report-a.json" "$test_root/forged-sp21-mutations.json" "$test_root/forged-sp22-mutations.json" "$test_root/forged-authority.json" "$test_root/forged-execution-removal.json" "$test_root/forged-comparator-output.json" "$test_root/forged-candidate-state.json" <<'PY'
import hashlib
import json
import sys

source, forged_sp21, forged_sp22, forged_authority, forged_execution, forged_comparator, forged_state = sys.argv[1:]
envelope = json.load(open(source))
for index, mutation in enumerate(envelope["report"]["scenarios"][20]["mutations"]):
    mutation["mutation_id"] = f"fake-{index}"
canonical = json.dumps(envelope["report"], ensure_ascii=False, separators=(",", ":")).encode()
envelope["report_sha256"] = hashlib.sha256(canonical).hexdigest()
json.dump(envelope, open(forged_sp21, "w"), separators=(",", ":"))

envelope = json.load(open(source))
for index, mutation in enumerate(envelope["report"]["scenarios"][21]["mutations"]):
    mutation["mutation_id"] = f"fake-{index}"
canonical = json.dumps(envelope["report"], ensure_ascii=False, separators=(",", ":")).encode()
envelope["report_sha256"] = hashlib.sha256(canonical).hexdigest()
json.dump(envelope, open(forged_sp22, "w"), separators=(",", ":"))

envelope = json.load(open(source))
envelope["report"]["production_ready"] = True
canonical = json.dumps(envelope["report"], ensure_ascii=False, separators=(",", ":")).encode()
envelope["report_sha256"] = hashlib.sha256(canonical).hexdigest()
json.dump(envelope, open(forged_authority, "w"), separators=(",", ":"))

envelope = json.load(open(source))
envelope["report"]["scenarios"][0]["candidate_executions"] = []
canonical = json.dumps(envelope["report"], ensure_ascii=False, separators=(",", ":")).encode()
envelope["report_sha256"] = hashlib.sha256(canonical).hexdigest()
json.dump(envelope, open(forged_execution, "w"), separators=(",", ":"))

envelope = json.load(open(source))
envelope["report"]["scenarios"][0]["candidate_executions"][0]["comparators"][0]["output"]["uncertainty"] = "99"
canonical = json.dumps(envelope["report"], ensure_ascii=False, separators=(",", ":")).encode()
envelope["report_sha256"] = hashlib.sha256(canonical).hexdigest()
json.dump(envelope, open(forged_comparator, "w"), separators=(",", ":"))

envelope = json.load(open(source))
execution = envelope["report"]["scenarios"][0]["candidate_executions"][0]
execution["candidate_state"] = "invented-state"
execution["candidate_artifact_sha256"] = None
canonical = json.dumps(envelope["report"], ensure_ascii=False, separators=(",", ":")).encode()
envelope["report_sha256"] = hashlib.sha256(canonical).hexdigest()
json.dump(envelope, open(forged_state, "w"), separators=(",", ":"))
PY
if python3 scripts/check_standing_gameplay_report.py "$test_root/forged-sp21-mutations.json" >/dev/null 2>&1; then
  echo "gameplay checker accepted stripped SP-21 mutation obligations" >&2
  exit 1
fi
if python3 scripts/check_standing_gameplay_report.py "$test_root/forged-sp22-mutations.json" >/dev/null 2>&1; then
  echo "gameplay checker accepted stripped SP-22 mutation obligations" >&2
  exit 1
fi
if python3 scripts/check_standing_gameplay_report.py "$test_root/forged-authority.json" >/dev/null 2>&1; then
  echo "gameplay checker accepted contradictory authority field" >&2
  exit 1
fi
if python3 scripts/check_standing_gameplay_report.py "$test_root/forged-execution-removal.json" >/dev/null 2>&1; then
  echo "gameplay checker accepted removed candidate execution" >&2
  exit 1
fi
if python3 scripts/check_standing_gameplay_report.py "$test_root/forged-comparator-output.json" >/dev/null 2>&1; then
  echo "gameplay checker accepted comparator output/hash mismatch" >&2
  exit 1
fi
if python3 scripts/check_standing_gameplay_report.py "$test_root/forged-candidate-state.json" >/dev/null 2>&1; then
  echo "gameplay checker accepted unknown candidate state" >&2
  exit 1
fi
expected="$(cat experiments/standing-propagation-oracle/fixtures/gameplay-suite.expected.sha256)"
actual="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["report_sha256"])' "$test_root/report-a.json")"
test "$actual" = "$expected"

if rg -n 'axum|tokio|sqlx|postgres|http::|TcpListener|Router::' \
  experiments/standing-propagation-oracle/Cargo.toml \
  experiments/standing-propagation-oracle/src/gameplay.rs \
  experiments/standing-propagation-oracle/tests/gameplay_contract.rs; then
  echo "production-serving dependency or surface found in gameplay suite" >&2
  exit 1
fi

git diff --check
echo ALL_STANDING_GAMEPLAY_GATES_OK
