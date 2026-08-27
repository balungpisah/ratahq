#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
BUNDLE=$(CDPATH= cd -- "$SCRIPT_DIR/../knowledge" && pwd)
TEST_ROOT=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-reference-architecture-test.XXXXXX")
trap 'rm -rf -- "$TEST_ROOT"' EXIT HUP INT TERM

python3 "$SCRIPT_DIR/check_reference_architecture.py" "$BUNDLE" --check all >"$TEST_ROOT/all.out"
grep -Fq 'REFERENCE ARCHITECTURE DOCUMENTATION: complete' "$TEST_ROOT/all.out"
grep -Fq 'SEMANTIC REVIEW: immutable human review required' "$TEST_ROOT/all.out"

make_bundle() {
    name=$1
    destination="$TEST_ROOT/$name"
    cp -R "$BUNDLE" "$destination"
    printf '%s\n' "$destination"
}

missing=$(make_bundle missing-card)
rm -- "$missing/architecture/module-interface-catalog.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$missing" --check modules >"$TEST_ROOT/missing.out" 2>"$TEST_ROOT/missing.err"; then
    echo 'missing architecture card was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'missing or unreadable reference-architecture card architecture/module-interface-catalog.md' "$TEST_ROOT/missing.err"

missing_bootstrap=$(make_bundle missing-bootstrap-card)
rm -- "$missing_bootstrap/architecture/control-metadata-bootstrap-and-recovery.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$missing_bootstrap" --check modules >"$TEST_ROOT/missing-bootstrap.out" 2>"$TEST_ROOT/missing-bootstrap.err"; then
    echo 'missing control bootstrap card was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'missing or unreadable reference-architecture card architecture/control-metadata-bootstrap-and-recovery.md' "$TEST_ROOT/missing-bootstrap.err"

module_field=$(make_bundle missing-module-field)
SOURCE_TEXT='- **Owned state:**' REPLACEMENT_TEXT='- **State omitted:**' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "module field mutation source not found\n"' "$module_field/architecture/module-interface-catalog.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$module_field" --check modules >"$TEST_ROOT/module-field.out" 2>"$TEST_ROOT/module-field.err"; then
    echo 'module without an owned-state field was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'module contract 1 lacks field: Owned state:' "$TEST_ROOT/module-field.err"

root_lifecycle=$(make_bundle missing-root-lifecycle)
SOURCE_TEXT='RootTransitionContext' REPLACEMENT_TEXT='Root context omitted' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/g or die "root lifecycle mutation source not found\n"' "$root_lifecycle/architecture/control-metadata-bootstrap-and-recovery.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$root_lifecycle" --check modules >"$TEST_ROOT/root-lifecycle.out" 2>"$TEST_ROOT/root-lifecycle.err"; then
    echo 'missing root lifecycle transition context was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'lacks root lifecycle transition context: roottransitioncontext' "$TEST_ROOT/root-lifecycle.err"

assurance_owner=$(make_bundle assurance-owner-laundering)
SOURCE_TEXT='Recipient assurance record' REPLACEMENT_TEXT='Unowned assurance artifact' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/g or die "assurance owner mutation source not found\n"' "$assurance_owner/architecture/recipient-assurance-evidence-and-lifecycle.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$assurance_owner" --check state >"$TEST_ROOT/assurance-owner.out" 2>"$TEST_ROOT/assurance-owner.err"; then
    echo 'recipient assurance without its authoritative record was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'lacks authoritative evidence record: recipient assurance record' "$TEST_ROOT/assurance-owner.err"

selection_phase=$(make_bundle missing-selection-authorization)
SOURCE_TEXT='EligibilitySelectionSpecification' REPLACEMENT_TEXT='Selection phase omitted' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/g or die "selection phase mutation source not found\n"' "$selection_phase/architecture/derivation-view-and-rebuild.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$selection_phase" --check state >"$TEST_ROOT/selection-phase.out" 2>"$TEST_ROOT/selection-phase.err"; then
    echo 'missing eligibility selection authorization was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'lacks immutable pre-selection specification: eligibilityselectionspecification' "$TEST_ROOT/selection-phase.err"

graph=$(make_bundle graph-authority)
printf '\nThe graph is the source of truth.\n' >>"$graph/architecture/derivation-view-and-rebuild.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$graph" --check state >"$TEST_ROOT/graph.out" 2>"$TEST_ROOT/graph.err"; then
    echo 'graph authority contradiction was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'prohibited outcome: graph is the source of truth' "$TEST_ROOT/graph.err"

incremental=$(make_bundle incremental-oracle)
printf '\nIncremental maintenance is the correctness oracle.\n' >>"$incremental/architecture/derivation-view-and-rebuild.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$incremental" --check state >"$TEST_ROOT/incremental.out" 2>"$TEST_ROOT/incremental.err"; then
    echo 'incremental-only correctness was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'prohibited outcome: incremental maintenance is the correctness oracle' "$TEST_ROOT/incremental.err"

credential=$(make_bundle credential-truth)
printf '\nCredential proves truth.\n' >>"$credential/architecture/projection-and-selective-disclosure.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$credential" --check privacy >"$TEST_ROOT/credential.out" 2>"$TEST_ROOT/credential.err"; then
    echo 'credential truth contradiction was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'prohibited outcome: credential proves truth' "$TEST_ROOT/credential.err"

paper=$(make_bundle missing-finalist)
SOURCE_TEXT='2207.09950v2' REPLACEMENT_TEXT='omitted-paper' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/g or die "paper mutation source not found\n"' "$paper/prior-art/reference-architecture-research.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$paper" --check research >"$TEST_ROOT/paper.out" 2>"$TEST_ROOT/paper.err"; then
    echo 'missing exact paper provenance was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'lacks exact finalist: 2207.09950v2' "$TEST_ROOT/paper.err"

field=$(make_bundle missing-scenario-field)
SOURCE_TEXT='Attack or failure:' REPLACEMENT_TEXT='Threat omitted:' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "scenario field mutation source not found\n"' "$field/trust/architecture-stress-scenarios.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$field" --check scenarios >"$TEST_ROOT/field.out" 2>"$TEST_ROOT/field.err"; then
    echo 'scenario without required field was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'lacks field: Attack or failure:' "$TEST_ROOT/field.err"

scenario_id=$(make_bundle missing-scenario-id)
SOURCE_TEXT='## AR-29:' REPLACEMENT_TEXT='## AX-29:' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "scenario ID mutation source not found\n"' "$scenario_id/trust/architecture-stress-scenarios.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$scenario_id" --check scenarios >"$TEST_ROOT/scenario-id.out" 2>"$TEST_ROOT/scenario-id.err"; then
    echo 'missing stable architecture scenario ID was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'lacks stable IDs: AR-29' "$TEST_ROOT/scenario-id.err"

late_scenario_id=$(make_bundle missing-late-scenario-id)
SOURCE_TEXT='## AR-38:' REPLACEMENT_TEXT='## AX-38:' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "late scenario ID mutation source not found\n"' "$late_scenario_id/trust/architecture-stress-scenarios.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$late_scenario_id" --check scenarios >"$TEST_ROOT/late-scenario-id.out" 2>"$TEST_ROOT/late-scenario-id.err"; then
    echo 'missing late architecture scenario ID was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'lacks stable IDs: AR-38' "$TEST_ROOT/late-scenario-id.err"

printf '%s\n' 'REFERENCE_ARCHITECTURE_CHECK_TESTS_OK'
