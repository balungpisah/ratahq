#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
BUNDLE=$(CDPATH= cd -- "$SCRIPT_DIR/../knowledge" && pwd)
TEST_ROOT=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-rebase-test.XXXXXX")
trap 'rm -rf -- "$TEST_ROOT"' EXIT HUP INT TERM

python3 "$SCRIPT_DIR/check_rebase.py" "$BUNDLE" >"$TEST_ROOT/rebase.out"
grep -Fq 'REBASE COVERAGE: complete (36/36)' "$TEST_ROOT/rebase.out"
grep -Fq 'CORE JOB-MARKET LEAKS: 0' "$TEST_ROOT/rebase.out"

python3 "$SCRIPT_DIR/check_scenarios.py" "$BUNDLE/trust/stress-scenarios.md" >"$TEST_ROOT/scenarios.out"
grep -Fq 'SCENARIOS: 30/30 present' "$TEST_ROOT/scenarios.out"
grep -Fq 'STRUCTURED FIELDS: complete' "$TEST_ROOT/scenarios.out"
grep -Fq 'REQUIRED THREATS: complete' "$TEST_ROOT/scenarios.out"
grep -Fq 'SEMANTIC CONTRACTS: 7/7 guarded' "$TEST_ROOT/scenarios.out"

cp -R "$BUNDLE" "$TEST_ROOT/broken"
printf '\nExternal job-market applications are the core.\n' >>"$TEST_ROOT/broken/vision/problem.md"
if python3 "$SCRIPT_DIR/check_rebase.py" "$TEST_ROOT/broken" >"$TEST_ROOT/leak.out" 2>"$TEST_ROOT/leak.err"; then
    echo 'job-first regression was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'core job-market leak' "$TEST_ROOT/leak.err"

sed -i.bak '/^## S30 /,$d' "$TEST_ROOT/broken/trust/stress-scenarios.md"
if python3 "$SCRIPT_DIR/check_scenarios.py" "$TEST_ROOT/broken/trust/stress-scenarios.md" >"$TEST_ROOT/scenario-bad.out" 2>"$TEST_ROOT/scenario-bad.err"; then
    echo 'missing scenario was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'missing scenario S30' "$TEST_ROOT/scenario-bad.err"

make_mutant() {
    name=$1
    source=$2
    replacement=$3
    expected_error=$4
    mutant="$TEST_ROOT/$name.md"
    cp "$BUNDLE/trust/stress-scenarios.md" "$mutant"
    SOURCE_TEXT=$source REPLACEMENT_TEXT=$replacement perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "mutation source not found\n"' "$mutant"
    if python3 "$SCRIPT_DIR/check_scenarios.py" "$mutant" >"$TEST_ROOT/$name.out" 2>"$TEST_ROOT/$name.err"; then
        echo "$name semantic regression was incorrectly accepted" >&2
        exit 1
    fi
    grep -Fq "$expected_error" "$TEST_ROOT/$name.err"
}

make_mutant \
    related-prior \
    'The path permits discovery only. B may inspect the surfaced diagnostic evidence; if that evidence is independently sufficient for the supervised-triage question, a new bounded substantive assessment may support the relationship without any prior traveling through the related edge.' \
    'The path carries an attenuated prior into supervised triage.' \
    "S02 'Expected state' violates declared semantic contract"

make_mutant \
    hidden-link \
    'class-wide cap. If the proposition requires stronger independence than either branch can establish, the entire proposition class is declared unavailable by public policy before any hidden-link query—not selectively because a secret link exists.' \
    'class-wide cap. If a hidden link is found, the linked subject alone is declared unavailable.' \
    "S07 'Expected state' violates declared semantic contract"

make_mutant \
    completeness-leak \
    'Without prior authorization of the fixed frame-membership and completeness fact, the supplied set is subject-curated in both counterfactuals—whether hidden in-frame items exist or not.' \
    'When a hidden in-frame item exists, the supplied set becomes unavailable even without authority to disclose that fact.' \
    "S16 'Expected state' violates declared semantic contract"

make_mutant \
    protected-penalty \
    'Without exception, observable output is equivalent before and after the input. With exception, the process returns only the predeclared restricted outcome and cannot covertly modify common standing.' \
    'Without exception, protected input covertly lowers standing.' \
    "S17 'Expected state' violates declared semantic contract"

make_mutant \
    exit-discovery \
    "A's claim may remain discoverable only inside its independently authorized source or claim context and is not relabeled participation." \
    "A public-claim product may restore person discovery after exit." \
    "S18 'Expected state' violates declared semantic contract"

printf '%s\n' 'REBASE_CHECK_TESTS_OK'
