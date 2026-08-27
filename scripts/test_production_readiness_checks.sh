#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
BUNDLE=$(CDPATH= cd -- "$SCRIPT_DIR/../knowledge" && pwd)
TEST_ROOT=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-production-doc-test.XXXXXX")
trap 'rm -rf -- "$TEST_ROOT"' EXIT HUP INT TERM

python3 "$SCRIPT_DIR/check_production_readiness.py" "$BUNDLE" --check all >"$TEST_ROOT/all.out"
grep -Fq 'PRODUCTION READINESS DOCUMENTATION: complete' "$TEST_ROOT/all.out"

make_bundle() {
    name=$1
    destination="$TEST_ROOT/$name"
    cp -R "$BUNDLE" "$destination"
    printf '%s\n' "$destination"
}

missing=$(make_bundle missing-card)
rm -- "$missing/architecture/application-api-and-event-contract.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$missing" --check domains >"$TEST_ROOT/missing.out" 2>"$TEST_ROOT/missing.err"; then
    echo 'missing production card was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'missing or unreadable card architecture/application-api-and-event-contract.md' "$TEST_ROOT/missing.err"

identity=$(make_bundle identity-cardinality)
SOURCE_TEXT='at most one identity context' REPLACEMENT_TEXT='many identity contexts' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "identity mutation source not found\n"' "$identity/architecture/identity-context-and-external-account-binding.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$identity" --check identity >"$TEST_ROOT/identity.out" 2>"$TEST_ROOT/identity.err"; then
    echo 'ambiguous external-principal binding was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'active-key uniqueness' "$TEST_ROOT/identity.err"

authority=$(make_bundle oauth-authority)
printf '\nOAuth grants disclosure authority.\n' >>"$authority/architecture/authentication-session-and-recovery.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$authority" --check identity >"$TEST_ROOT/authority.out" 2>"$TEST_ROOT/authority.err"; then
    echo 'OAuth authority expansion was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'identity contract contains prohibited outcome: oauth grants disclosure authority' "$TEST_ROOT/authority.err"

rows=$(make_bundle missing-checklist-row)
SOURCE_TEXT='| Retirement / capability and system exit | [Operational ownership and support](operational-ownership-and-support.md); [retention, erasure, and exit](../passport/retention-erasure-and-exit.md) | Retirement owner | Deprecation notice, export/migration, credential/job/event shutdown, data disposition, dependency/cost and no-traffic verification | No live path, orphan state, unmet remedy, retention or vendor obligation remains | Keep lifecycle non-retired; reopen cleanup and support | `documented` | None | Retirement plan | Deprecation milestone, new dependency or residual traffic |' REPLACEMENT_TEXT='' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "checklist row mutation source not found\n"' "$rows/operations/production-readiness-checklist.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$rows" --check checklist >"$TEST_ROOT/rows.out" 2>"$TEST_ROOT/rows.err"; then
    echo 'missing readiness row was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'readiness checklist has only 39 populated rows; expected at least 40' "$TEST_ROOT/rows.err"

states=$(make_bundle missing-state)
SOURCE_TEXT='production-validated' REPLACEMENT_TEXT='field-checked' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/g or die "state mutation source not found\n"' "$states/operations/production-readiness-checklist.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$states" --check checklist >"$TEST_ROOT/state.out" 2>"$TEST_ROOT/state.err"; then
    echo 'missing readiness state was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'readiness checklist lacks state: production-validated' "$TEST_ROOT/state.err"

anchor=$(make_bundle missing-evidence-anchor)
SOURCE_TEXT='Required production evidence' REPLACEMENT_TEXT='Useful notes' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/g or die "anchor mutation source not found\n"' "$anchor/operations/reliability-observability-and-capacity.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$anchor" --check domains >"$TEST_ROOT/anchor.out" 2>"$TEST_ROOT/anchor.err"; then
    echo 'documentation without production evidence was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'lacks readiness anchor: required production evidence' "$TEST_ROOT/anchor.err"

printf '%s\n' 'PRODUCTION_READINESS_CHECK_TESTS_OK'
