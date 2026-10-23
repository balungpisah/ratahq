#!/bin/sh
# Independently reproducible gate for the readiness-ledger row
# "Verification / layered test evidence".
#
# It proves three things and nothing more:
#   1. the engine workspace suite passes from a clean invocation;
#   2. a representative, fast subset of the experiments contract suites passes;
#   3. every test-function name written in requirement-test-map.md still exists
#      in the source tree, so the map cannot silently rot away from the code.
#      Names in the map's `## Retired test names` section must instead be
#      absent, and every successor they name must exist.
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
# 3. Map integrity: every live test-function name the map names must still
#    exist, and every retired name must still be absent.
#
# Convention enforced by the map: a test function is written as a backticked
# all-lowercase snake_case token. Anything else the map backticks (file paths,
# environment variables, shell fragments, single words) fails this shape and is
# not checked.
#
# The optional terminal section `## Retired test names` records names deleted
# from the tree. Every nonblank line after that heading must be one entry:
#
#   - `<name>`: RETIRED <YYYY-MM-DD> <nonempty reason>[; SUCCESSORS: <list|none>]
#
# A strict parser rejects duplicated headings, entries outside the section,
# malformed dates, empty reasons, names retired without any other reference in
# the map, retired names that still exist in the tree, and successors that do
# not. There is no other way to keep a dead name in the map: no allowlist, no
# silent skip.
#
# Only real source directories are searched, never target/, so a stale build
# artifact can never satisfy the check.
# ---------------------------------------------------------------------------
source_trees="engine/ratahq-engine/src engine/ratahq-store/src engine/ratahq-store-postgres/src engine/ratahq-store-postgres/tests engine/ratahq-api/src engine/ratahq-api/tests engine/ratahq-cli/src engine/ratahq-cli/tests engine/ratahq-shell/src engine/ratahq-shell/tests experiments/standing-propagation-oracle/src experiments/standing-propagation-oracle/tests"
echo "--- requirement-test map integrity ---"

map_dir=$(mktemp -d)
trap 'rm -rf "$map_dir"' EXIT

awk -v output="$map_dir/names" '
  function refuse(message) {
    printf "VERIFICATION_LAYERED_REFUSED: %s\n", message > "/dev/stderr"
    failed = 1
    exit 1
  }
  function days_in_month(year, month) {
    if (month == 2) {
      return ((year % 4 == 0 && year % 100 != 0) || year % 400 == 0) ? 29 : 28
    }
    return (month == 4 || month == 6 || month == 9 || month == 11) ? 30 : 31
  }
  BEGIN {
    snake = "^[a-z][a-z0-9_]*_[a-z0-9_]*$"
    marker = "; SUCCESSORS:"
    retired_heading = 0
    failed = 0
  }
  {
    if ($0 ~ /^## [0-9]+\. Retired test names$/) {
      if (retired_heading) {
        refuse("map has multiple Retired test names sections")
      }
      retired_heading = 1
      next
    }
    if (retired_heading) {
      if (/^#/) {
        refuse("map has a heading after the Retired test names section")
      }
      if ($0 == "") {
        next
      }
      if (!/^- `[a-z][a-z0-9_]*_[a-z0-9_]*`: RETIRED [0-9]{4}-[0-9]{2}-[0-9]{2} ./) {
        refuse("map line " NR " is not a valid retired entry (expected `- <name>`: RETIRED <YYYY-MM-DD> <reason>[; SUCCESSORS: <list|none>])")
      }
      name = substr($0, 4, index($0, "`: RETIRED ") - 4)
      date = substr($0, index($0, "`: RETIRED ") + 11, 10)
      tail = substr($0, index($0, "`: RETIRED ") + 21)
      year = date + 0
      month = substr(date, 6, 2) + 0
      day = substr(date, 9, 2) + 0
      if (month < 1 || month > 12 || day < 1 || day > days_in_month(year, month)) {
        refuse("map line " NR " has invalid retirement date " date)
      }
      cut = index(tail, marker)
      if (cut > 0 && index(substr(tail, cut + length(marker)), marker) > 0) {
        refuse("map line " NR " repeats the SUCCESSORS marker")
      }
      if (cut > 0) {
        reason = substr(tail, 1, cut - 1)
        successors = substr(tail, cut + length(marker))
        sub(/^[ \t]+/, "", successors)
        sub(/[ \t]+$/, "", successors)
      } else {
        reason = tail
        successors = ""
      }
      if (reason ~ /^[ \t]*$/) {
        refuse("map line " NR " has an empty retirement reason")
      }
      if (cut > 0 && successors ~ /^[ \t]*$/) {
        refuse("map line " NR " has an empty SUCCESSORS list")
      }
      if (name in retired) {
        refuse("map retires `" name "` more than once")
      }
      retired[name] = 1
      print "R\t" name >> output
      if (cut > 0 && successors != "none") {
        count = split(successors, tokens, ", ")
        for (i = 1; i <= count; i++) {
          token = tokens[i]
          if (substr(token, 1, 1) != "`" || length(token) < 3 || substr(token, length(token), 1) != "`") {
            refuse("map line " NR " has a non-backticked successor " token)
          }
          target = substr(token, 2, length(token) - 2)
          if (target !~ snake) {
            refuse("map line " NR " names successor `" target "` that is not a snake_case test name")
          }
          print "S\t" name "\t" target >> output
        }
      }
      next
    }
    if (/^- `[^`]*`: RETIRED /) {
      refuse("map line " NR " is a retired entry outside the Retired test names section")
    }
    if (/^#/) {
      next
    }
    for (i = 2; i <= split($0, fields, "`"); i += 2) {
      token = fields[i]
      if (token ~ snake) {
        active[token] = 1
      }
    }
  }
  END {
    if (failed) {
      exit 1
    }
    for (token in active) {
      print "A\t" token >> output
    }
    for (name in retired) {
      if (!(name in active)) {
        refuse("map retires `" name "` which is not referenced anywhere else in the map")
      }
    }
  }
' "$map" || exit 1

touch "$map_dir/names"

body_names=$(grep '^A' "$map_dir/names" | cut -f2 | sort -u || true)
retired_names=$(grep '^R' "$map_dir/names" | cut -f2 | sort -u || true)
successor_names=$(grep '^S' "$map_dir/names" | cut -f3 | sort -u || true)

live_names=$(printf '%s\n' "$body_names" | grep -vxF "$retired_names" || true)

if [ -z "$live_names" ] && [ -z "$retired_names" ]; then
  echo "VERIFICATION_LAYERED_REFUSED: the map names no test functions at all" >&2
  exit 1
fi

all_names=$(printf '%s\n' "$live_names" "$retired_names" "$successor_names" | grep . | sort -u)
named_count=$(printf '%s\n' "$all_names" | wc -l | tr -d ' ')

# A map that names only a handful of tests is not the artifact this row needs.
# The map carries roughly 300 names across live and retired entries; refuse
# obvious truncation.
if [ "$named_count" -lt 200 ]; then
  echo "VERIFICATION_LAYERED_REFUSED: map names only $named_count test functions; expected the full set" >&2
  exit 1
fi

missing=0
for name in $live_names; do
  # shellcheck disable=SC2086
  if ! grep -rqE "fn ${name}\(" --include='*.rs' $source_trees; then
    echo "VERIFICATION_LAYERED_REFUSED: map names '$name' but no 'fn $name(' exists in the tree" >&2
    missing=$((missing + 1))
  fi
done

for name in $retired_names; do
  # shellcheck disable=SC2086
  if grep -rqE "fn ${name}\(" --include='*.rs' $source_trees; then
    echo "VERIFICATION_LAYERED_REFUSED: map retires '$name' but 'fn $name(' still exists in the tree" >&2
    missing=$((missing + 1))
  fi
done

for name in $successor_names; do
  # shellcheck disable=SC2086
  if ! grep -rqE "fn ${name}\(" --include='*.rs' $source_trees; then
    echo "VERIFICATION_LAYERED_REFUSED: retired entry names successor '$name' but no 'fn $name(' exists in the tree" >&2
    missing=$((missing + 1))
  fi
  if printf '%s\n' "$retired_names" | grep -qxF "$name"; then
    echo "VERIFICATION_LAYERED_REFUSED: retired entry names retired test '$name' as a successor" >&2
    missing=$((missing + 1))
  fi
done

if [ "$missing" -ne 0 ]; then
  echo "VERIFICATION_LAYERED_REFUSED: $missing mapped test function reference(s) failed existence checks" >&2
  exit 1
fi
live_count=$(printf '%s\n' "$live_names" | grep -c . || true)
retired_count=$(printf '%s\n' "$retired_names" | grep -c . || true)
echo "map names $named_count test functions ($live_count live, $retired_count retired, remainder successors); every live and successor name exists, every retired name is absent"
echo "$postgres_note"
echo VERIFICATION_LAYERED_OK
