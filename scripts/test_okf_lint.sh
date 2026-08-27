#!/bin/sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
LINTER="$SCRIPT_DIR/okf_lint.py"
TEST_ROOT=$(mktemp -d "${TMPDIR:-/tmp}/okf-lint-test.XXXXXX")
trap 'rm -rf -- "$TEST_ROOT"' EXIT HUP INT TERM

MINIMAL_BUNDLE="$TEST_ROOT/minimal"
mkdir -p "$MINIMAL_BUNDLE"
cat >"$MINIMAL_BUNDLE/example.md" <<'EOF'
---
type: Anything At All
---

# Minimal concept
EOF

minimal_output=$(python3 "$LINTER" "$MINIMAL_BUNDLE")
printf '%s\n' "$minimal_output" | grep -Fqx 'OKF 0.2 VALID'

VALID_BUNDLE="$TEST_ROOT/valid"
mkdir -p "$VALID_BUNDLE/concepts" "$VALID_BUNDLE/references"

cat >"$VALID_BUNDLE/index.md" <<'EOF'
---
okf_version: "0.2"
---

# Concepts

* [Example](concepts/example.md) - Minimal conformant concept.
* [Preserved review](references/review.md) - Verbatim source, not a concept card.
EOF

cat >"$VALID_BUNDLE/log.md" <<'EOF'
# Directory Update Log

## 2026-08-27

* **Creation**: Added the [example concept](concepts/example.md).
EOF

cat >"$VALID_BUNDLE/concepts/example.md" <<'EOF'
---
type: Unregistered House Type
status: stable
producer_extension:
  arbitrary: true
---

# Example

Unknown types and metadata are valid. Return to the [index](../index.md).
EOF

cat >"$VALID_BUNDLE/references/review.md" <<'EOF'
# Verbatim source

Preserved Markdown sources below references intentionally have no concept frontmatter.
EOF

valid_output=$(python3 "$LINTER" --check-index-coverage "$VALID_BUNDLE")
printf '%s\n' "$valid_output" | grep -Fqx 'INDEX COVERAGE: complete'
printf '%s\n' "$valid_output" | grep -Fqx 'OKF 0.2 VALID'

MISSING_TYPE_BUNDLE="$TEST_ROOT/missing-type"
mkdir -p "$MISSING_TYPE_BUNDLE"
cat >"$MISSING_TYPE_BUNDLE/concept.md" <<'EOF'
---
title: Missing type
---

# Missing type
EOF

if python3 "$LINTER" "$MISSING_TYPE_BUNDLE" >"$TEST_ROOT/missing-type.stdout" 2>"$TEST_ROOT/missing-type.stderr"; then
    echo 'missing-type concept was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'concept requires a non-empty string type' "$TEST_ROOT/missing-type.stderr"

POLICY_BUNDLE="$TEST_ROOT/writer-policy"
mkdir -p "$POLICY_BUNDLE"
cat >"$POLICY_BUNDLE/bad.md" <<'EOF'
---
type: Still Unknown And Allowed
status: retired
timestamp: 2026-08-27T00:00:00Z
okf_version: "0.2"
---

# Bad writer policy

This [target](missing.md) does not exist.
EOF

if python3 "$LINTER" "$POLICY_BUNDLE" >"$TEST_ROOT/policy.stdout" 2>"$TEST_ROOT/policy.stderr"; then
    echo 'writer-policy violations were incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'legacy timestamp is forbidden by writer policy' "$TEST_ROOT/policy.stderr"
grep -Fq 'status must be one of' "$TEST_ROOT/policy.stderr"
grep -Fq 'only the bundle-root index.md may declare okf_version' "$TEST_ROOT/policy.stderr"
grep -Fq 'dangling internal link' "$TEST_ROOT/policy.stderr"

DUPLICATE_INDEX_BUNDLE="$TEST_ROOT/duplicate-index"
mkdir -p "$DUPLICATE_INDEX_BUNDLE"
cat >"$DUPLICATE_INDEX_BUNDLE/example.md" <<'EOF'
---
type: concept
---

# Example
EOF
cat >"$DUPLICATE_INDEX_BUNDLE/index.md" <<'EOF'
# Concepts

* [Example once](example.md)
* [Example twice](example.md#example)
EOF

if python3 "$LINTER" --check-index-coverage "$DUPLICATE_INDEX_BUNDLE" >"$TEST_ROOT/coverage.stdout" 2>"$TEST_ROOT/coverage.stderr"; then
    echo 'duplicate root-index coverage was incorrectly accepted' >&2
    exit 1
fi
grep -Fq 'concept is listed 2 times' "$TEST_ROOT/coverage.stderr"

printf '%s\n' 'OKF_LINTER_TESTS_OK'
