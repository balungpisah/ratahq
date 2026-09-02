#!/bin/sh
# Independently reproducible gate for the readiness-ledger row
# "Verification / layered test evidence".
#
# It proves three things and nothing more:
#   1. the engine workspace suite passes from a clean invocation;
#   2. a representative, fast subset of the experiments contract suites passes;
#   3. every test-function name written in requirement-test-map.md still exists
#      in the source tree, so the map cannot silently rot away from the code.
#
# It does NOT re-run static analysis (cargo fmt / clippy / doc): those are owned
# by the existing scripts/check_v6_*_regressions.sh gates, and duplicating them
# here would let two gates disagree about the same evidence.
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
engine_manifest="$repository_root/engine/Cargo.toml"
experiment_manifest="$repository_root/experiments/standing-propagation-oracle/Cargo.toml"
map="$repository_root/readiness-evidence/verification-layered-test-evidence/requirement-test-map.md"

cd "$repository_root"

if [ ! -f "$map" ]; then
  echo "VERIFICATION_LAYERED_REFUSED: requirement-test map is missing at $map" >&2
  exit 1
fi

echo "--- toolchain identity ---"
rustc --version
cargo --version

# ---------------------------------------------------------------------------
# 1. Engine workspace: the whole thing, every crate, every target.
#
# PostgreSQL tests fail closed when RATAHQ_TEST_DATABASE_URL is unset. When no
# operator-supplied URL is present, the production-consumer workspace gate owns
# a disposable Docker PostgreSQL instance and runs the whole workspace against
# it. An explicit URL remains useful for an already isolated test database.
# ---------------------------------------------------------------------------
if [ -n "${RATAHQ_TEST_DATABASE_URL:-}" ]; then
  echo "--- engine workspace suite (PostgreSQL parity ENABLED) ---"
  postgres_note="postgres parity suite EXECUTED against RATAHQ_TEST_DATABASE_URL"
  cargo test --locked --manifest-path "$engine_manifest"
else
  echo "--- engine workspace suite (disposable PostgreSQL parity ENABLED) ---"
  "$repository_root/scripts/production-consumer/workspace-gate.sh"
  postgres_note="postgres parity suite EXECUTED against disposable Docker PostgreSQL"
fi

# ---------------------------------------------------------------------------
# 2. Representative subset of the experiments contract suites.
#
# Chosen because each completes in well under a second of test time and together
# they touch every load-bearing family: the oracle recurrence contract, world
# construction, the first-party control roster counterexample, receipt-based
# control-evidence admission, the end-to-end consumer pipeline, and the frozen
# v6 preregistration. Measured wall time for the six together: ~21 s including
# compilation, ~0.1 s of actual test execution.
#
# Deliberately EXCLUDED, with reasons:
#   --test successor_runner_contract : exceeds 10 minutes on this machine (it
#       walks nine methods across sixty targets). Covered by its own programme
#       gates, not by a fast readiness gate.
#   --lib                            : ~385 s (successor_v6_run's owning-path
#       tests publish real bundles and successor_v5_run opens seeds). Covered by
#       scripts/check_v6_capability_regressions.sh, which already runs
#       --lib successor_v6_audit and --lib successor_v6_publication.
# Excluding them means this gate does NOT evidence those suites. That is stated
# in the evidence object's limitations rather than papered over here.
# ---------------------------------------------------------------------------
echo "--- experiments contract suites (representative fast subset) ---"
cargo test --locked --manifest-path "$experiment_manifest" \
  --test oracle_contract \
  --test experiment_world_contract \
  --test first_party_control_roster_contract \
  --test control_evidence_admission_contract \
  --test consumer_pipeline_contract \
  --test successor_v6_preregistration_contract

# ---------------------------------------------------------------------------
# 3. Map integrity: every test-function name the map names must still exist.
#
# Convention enforced by the map: a test function is written as a backticked
# all-lowercase snake_case token. Anything else the map backticks (file paths,
# environment variables, shell fragments, single words) fails this shape and is
# not checked. Extract them, then require a matching `fn <name>(` in the tree.
#
# Only real source directories are searched, never target/, so a stale build
# artifact can never satisfy the check.
# ---------------------------------------------------------------------------
source_trees="engine/ratahq-engine/src engine/ratahq-store/src engine/ratahq-store-postgres/src engine/ratahq-store-postgres/tests engine/ratahq-api/src engine/ratahq-api/tests engine/ratahq-cli/src engine/ratahq-cli/tests experiments/standing-propagation-oracle/src experiments/standing-propagation-oracle/tests"
echo "--- requirement-test map integrity ---"
names=$(awk -F'`' '{ for (i = 2; i <= NF; i += 2) print $i }' "$map" \
  | grep -E '^[a-z][a-z0-9_]*_[a-z0-9_]*$' \
  | sort -u)

if [ -z "$names" ]; then
  echo "VERIFICATION_LAYERED_REFUSED: the map names no test functions at all" >&2
  exit 1
fi

named_count=$(printf '%s\n' "$names" | wc -l | tr -d ' ')

# A map that names only a handful of tests is not the artifact this row needs.
# The tree carries 320 test functions; refuse obvious truncation.
if [ "$named_count" -lt 200 ]; then
  echo "VERIFICATION_LAYERED_REFUSED: map names only $named_count test functions; expected the full set" >&2
  exit 1
fi

missing=0
for name in $names; do
  # shellcheck disable=SC2086
  if ! grep -rqE "fn ${name}\(" --include='*.rs' $source_trees; then
    echo "VERIFICATION_LAYERED_REFUSED: map names '$name' but no 'fn $name(' exists in the tree" >&2
    missing=$((missing + 1))
  fi
done

if [ "$missing" -ne 0 ]; then
  echo "VERIFICATION_LAYERED_REFUSED: $missing mapped test function(s) do not exist" >&2
  exit 1
fi

echo "map names $named_count test functions; all $named_count exist in the source tree"
echo "$postgres_note"
echo VERIFICATION_LAYERED_OK
