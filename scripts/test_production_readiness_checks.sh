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
SOURCE_TEXT='resolves to at most one `SubjectId`' REPLACEMENT_TEXT='may resolve to several `SubjectId` records' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "identity mutation source not found\n"' "$identity/architecture/identity-context-and-external-account-binding.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$identity" --check identity >"$TEST_ROOT/identity.out" 2>"$TEST_ROOT/identity.err"; then
    echo 'ambiguous external-principal binding was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'active-key uniqueness' "$TEST_ROOT/identity.err"

namespace=$(make_bundle identity-namespace-scope)
SOURCE_TEXT='callers cannot choose it' REPLACEMENT_TEXT='callers may choose it' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "namespace mutation source not found\n"' "$namespace/architecture/identity-context-and-external-account-binding.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$namespace" --check identity >"$TEST_ROOT/namespace.out" 2>"$TEST_ROOT/namespace.err"; then
    echo 'caller-selected external namespace scope was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'provider-controlled scope selection' "$TEST_ROOT/namespace.err"

tenant=$(make_bundle singleton-tenant)
SOURCE_TEXT='mandatory administrative and isolation namespace' REPLACEMENT_TEXT='optional administrative and isolation container' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "tenant mutation source not found\n"' "$tenant/architecture/tenant-and-application-registry.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$tenant" --check identity >"$TEST_ROOT/tenant.out" 2>"$TEST_ROOT/tenant.err"; then
    echo 'optional tenant representation was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'tenant registry lacks canonical tenant rule' "$TEST_ROOT/tenant.err"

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
grep -Fq 'readiness checklist has 39 populated rows; expected exactly 40' "$TEST_ROOT/rows.err"
grep -Fq 'readiness checklist lacks expected capability: Retirement / capability and system exit' "$TEST_ROOT/rows.err"

blank_owner=$(make_bundle blank-owner)
SOURCE_TEXT='| Identity owner plus independent identity adjudicator |' REPLACEMENT_TEXT='|  |' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "owner mutation source not found\n"' "$blank_owner/operations/production-readiness-checklist.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$blank_owner" --check checklist >"$TEST_ROOT/blank-owner.out" 2>"$TEST_ROOT/blank-owner.err"; then
    echo 'blank readiness owner was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'blank Accountable owner' "$TEST_ROOT/blank-owner.err"

blank_gate=$(make_bundle blank-gate)
SOURCE_TEXT='| Exact artifact passes each progressive stage and guardrail |' REPLACEMENT_TEXT='|  |' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "gate mutation source not found\n"' "$blank_gate/operations/production-readiness-checklist.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$blank_gate" --check checklist >"$TEST_ROOT/blank-gate.out" 2>"$TEST_ROOT/blank-gate.err"; then
    echo 'blank readiness gate was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'blank Gate' "$TEST_ROOT/blank-gate.err"

blank_failure=$(make_bundle blank-failure)
SOURCE_TEXT='| Deny login/session; revoke affected credentials |' REPLACEMENT_TEXT='|  |' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "failure mutation source not found\n"' "$blank_failure/operations/production-readiness-checklist.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$blank_failure" --check checklist >"$TEST_ROOT/blank-failure.out" 2>"$TEST_ROOT/blank-failure.err"; then
    echo 'blank readiness failure behavior was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'blank Release-blocking failure / rollback' "$TEST_ROOT/blank-failure.err"

blank_expiry=$(make_bundle blank-expiry)
SOURCE_TEXT='| Threat-model version |' REPLACEMENT_TEXT='|  |' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "expiry mutation source not found\n"' "$blank_expiry/operations/production-readiness-checklist.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$blank_expiry" --check checklist >"$TEST_ROOT/blank-expiry.out" 2>"$TEST_ROOT/blank-expiry.err"; then
    echo 'blank readiness expiry was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'blank Expiry' "$TEST_ROOT/blank-expiry.err"

blank_review=$(make_bundle blank-review)
SOURCE_TEXT='| Every release and charter change |' REPLACEMENT_TEXT='|  |' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "review mutation source not found\n"' "$blank_review/operations/production-readiness-checklist.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$blank_review" --check checklist >"$TEST_ROOT/blank-review.out" 2>"$TEST_ROOT/blank-review.err"; then
    echo 'blank readiness re-review trigger was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'blank Re-review' "$TEST_ROOT/blank-review.err"

duplicate=$(make_bundle duplicate-capability)
SOURCE_TEXT='Reliability / cost guardrails' REPLACEMENT_TEXT='Reliability / quota, rate-limit, and overload' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "duplicate mutation source not found\n"' "$duplicate/operations/production-readiness-checklist.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$duplicate" --check checklist >"$TEST_ROOT/duplicate.out" 2>"$TEST_ROOT/duplicate.err"; then
    echo 'duplicate readiness capability was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'readiness checklist duplicates capability' "$TEST_ROOT/duplicate.err"
grep -Fq 'readiness checklist lacks expected capability: Reliability / cost guardrails' "$TEST_ROOT/duplicate.err"

states=$(make_bundle unknown-row-state)
SOURCE_TEXT='| `documented` | None | On material change |' REPLACEMENT_TEXT='| `field-checked` | None | On material change |' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "state mutation source not found\n"' "$states/operations/production-readiness-checklist.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$states" --check checklist >"$TEST_ROOT/state.out" 2>"$TEST_ROOT/state.err"; then
    echo 'unknown readiness row state was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'has unknown state' "$TEST_ROOT/state.err"

anchor=$(make_bundle missing-evidence-anchor)
SOURCE_TEXT='Required production evidence' REPLACEMENT_TEXT='Useful notes' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/g or die "anchor mutation source not found\n"' "$anchor/operations/reliability-observability-and-capacity.md"
if python3 "$SCRIPT_DIR/check_production_readiness.py" "$anchor" --check domains >"$TEST_ROOT/anchor.out" 2>"$TEST_ROOT/anchor.err"; then
    echo 'documentation without production evidence was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'lacks readiness anchor: required production evidence' "$TEST_ROOT/anchor.err"

printf '%s\n' 'PRODUCTION_READINESS_CHECK_TESTS_OK'
