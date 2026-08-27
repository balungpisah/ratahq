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

module_field=$(make_bundle missing-module-field)
SOURCE_TEXT='- **Owned state:**' REPLACEMENT_TEXT='- **State omitted:**' perl -0pi -e 's/\Q$ENV{SOURCE_TEXT}\E/$ENV{REPLACEMENT_TEXT}/ or die "module field mutation source not found\n"' "$module_field/architecture/module-interface-catalog.md"
if python3 "$SCRIPT_DIR/check_reference_architecture.py" "$module_field" --check modules >"$TEST_ROOT/module-field.out" 2>"$TEST_ROOT/module-field.err"; then
    echo 'module without an owned-state field was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'module contract 1 lacks field: Owned state:' "$TEST_ROOT/module-field.err"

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

printf '%s\n' 'REFERENCE_ARCHITECTURE_CHECK_TESTS_OK'
