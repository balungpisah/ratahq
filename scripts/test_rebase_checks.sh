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
grep -Fq 'SCENARIOS: 33/33 present' "$TEST_ROOT/scenarios.out"
grep -Fq 'STRUCTURED FIELDS: complete' "$TEST_ROOT/scenarios.out"
grep -Fq 'REQUIRED THREATS: complete' "$TEST_ROOT/scenarios.out"
grep -Fq 'SEMANTIC CONTRACTS: 10/10 guarded' "$TEST_ROOT/scenarios.out"

cp -R "$BUNDLE" "$TEST_ROOT/broken"
printf '\nExternal job-market applications are the core.\n' >>"$TEST_ROOT/broken/vision/problem.md"
if python3 "$SCRIPT_DIR/check_rebase.py" "$TEST_ROOT/broken" >"$TEST_ROOT/leak.out" 2>"$TEST_ROOT/leak.err"; then
    echo 'job-first regression was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'core job-market leak' "$TEST_ROOT/leak.err"

sed -i.bak '/^## S33 /,$d' "$TEST_ROOT/broken/trust/stress-scenarios.md"
if python3 "$SCRIPT_DIR/check_scenarios.py" "$TEST_ROOT/broken/trust/stress-scenarios.md" >"$TEST_ROOT/scenario-bad.out" 2>"$TEST_ROOT/scenario-bad.err"; then
    echo 'missing scenario was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'missing scenario S33' "$TEST_ROOT/scenario-bad.err"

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
    'If the proposition requires stronger independence or less amplification than either branch can establish, the entire proposition class is declared unavailable by public policy before any hidden-link query—not selectively because a secret link exists.' \
    'If a hidden link is found, only the linked subject is declared unavailable.' \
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

make_mutant \
    discovery-laundering \
    'Strictest-factor and anti-splitting rules classify the full shortlisting surface `high-consequence`; Common standing is unavailable before computation. A must create the appropriate named recipient proposition and Consequential assurance before any person-level filter, including the decision not to inspect someone, or receive no RataHQ ordering.' \
    'Calling the first step discovery makes Common standing limited-reversible, so A may shortlist before creating propositions.' \
    "S31 'Expected state' violates declared semantic contract"

make_mutant \
    perfect-sybil-promise \
    "Established deliberately authorized common control would count once, but this unresolved branch makes no zero-gain claim. It publishes the finite supported amplification bound at each tested budget, which may exceed one identity's influence and makes no claim beyond the largest tested capabilities and budget. If no finite bound exists for R's threat model, evaluation is stale or breached, or R tolerates less than the supported bound, the entire proposition class is unavailable before any hidden-link query." \
    'Every unresolved controller is guaranteed to gain no additional influence, without using identity linkage or measuring an amplification bound.' \
    "S32 'Expected state' violates declared semantic contract"

make_mutant \
    reentry-resurrection \
    "Same-context return creates a new epoch without restoring old material, consent, standing, recipients, or claims; A's claim needs fresh derivation eligibility." \
    'Same-context sign-in restores the old passport, standing, consents, recipients, and every surviving claim automatically.' \
    "S33 'Expected state' violates declared semantic contract"

make_policy_mutant() {
    name=$1
    relative=$2
    source=$3
    replacement=$4
    check=$5
    expected_error=$6
    mutant_bundle="$TEST_ROOT/$name-bundle"
    cp -R "$BUNDLE" "$mutant_bundle"
    SOURCE_TEXT=$source REPLACEMENT_TEXT=$replacement perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "policy mutation source not found\n"' "$mutant_bundle/$relative"
    if python3 "$SCRIPT_DIR/check_review_rectification.py" "$mutant_bundle" --check "$check" >"$TEST_ROOT/$name.out" 2>"$TEST_ROOT/$name.err"; then
        echo "$name policy regression was incorrectly accepted" >&2
        exit 1
    fi
    grep -Fq "$expected_error" "$TEST_ROOT/$name.err"
}

make_policy_mutant \
    common-assurance-exemption \
    trust/reliance-proposition.md \
    'Common standing has no exception from consequence classification, anti-splitting, or recipient assurance.' \
    'Common standing is always limited-reversible and exempt from recipient assurance.' \
    reliance \
    'trust/reliance-proposition.md lacks contract phrase: no exception from consequence classification'

make_policy_mutant \
    zero-gain-overclaim \
    trust/identity-and-influence-plurality.md \
    'RataHQ does not promise zero multiplicative gain' \
    'RataHQ guarantees zero multiplicative gain' \
    lifecycle \
    'trust/identity-and-influence-plurality.md lacks contract phrase: does not promise zero multiplicative gain'

make_policy_mutant \
    recovery-graph-authority \
    trust/re-entry-after-exit.md \
    '## Recovery is not graph authority' \
    '## Recovery restores graph authority' \
    lifecycle \
    'trust/re-entry-after-exit.md lacks contract phrase: recovery is not graph authority'

printf '%s\n' 'REBASE_CHECK_TESTS_OK'
