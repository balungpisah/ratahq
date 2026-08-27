#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
checker="$repo_dir/scripts/check_persistence_decision.py"
source_bundle="$repo_dir/knowledge"

expect_failure() {
  local label="$1"
  local pattern="$2"
  local replacement="$3"
  local relative="$4"
  local fixture
  fixture="$(mktemp -d)"
  cp -R "$source_bundle" "$fixture/knowledge"
  perl -0pi -e "s/\Q$pattern\E/$replacement/g" "$fixture/knowledge/$relative"
  if python3 "$checker" "$fixture/knowledge" --check all >/dev/null 2>&1; then
    echo "mutation unexpectedly passed: $label" >&2
    rm -rf "$fixture"
    exit 1
  fi
  rm -rf "$fixture"
}

python3 "$checker" "$source_bundle" --check all >/dev/null

expect_failure "database swap" \
  "PostgreSQL as the initial authoritative database" \
  "CockroachDB as the initial authoritative database" \
  "architecture/authoritative-persistence-and-transaction-decision.md"
expect_failure "event sourcing substitution" \
  "not full event sourcing" \
  "implemented through full event sourcing" \
  "architecture/authoritative-persistence-and-transaction-decision.md"
expect_failure "serializable default removed" \
  'default evaluation profile for authoritative mutations is `SERIALIZABLE`' \
  'default evaluation profile for authoritative mutations is read committed' \
  "architecture/authoritative-persistence-and-transaction-decision.md"
expect_failure "unknown commit removed" \
  'outcome is `UnknownCommit`' \
  'outcome is rollback' \
  "architecture/authoritative-persistence-and-transaction-decision.md"
expect_failure "protected payload separation removed" \
  "3. **Protected payload**" \
  "3. **Embedded permanent payload**" \
  "architecture/authoritative-persistence-and-transaction-decision.md"
expect_failure "SQLx disposition removed" \
  "Preferred disposable-spike client" \
  "Automatically accepted production client" \
  "architecture/authoritative-persistence-and-transaction-decision.md"
expect_failure "generic outbox admitted" \
  "Reference only; do not admit yet" \
  "Accepted production dependency" \
  "architecture/authoritative-persistence-and-transaction-decision.md"
expect_failure "research count changed" \
  "62 unique verified arXiv records" \
  "many verified arXiv records" \
  "prior-art/persistence-and-transaction-research.md"
expect_failure "candidate ledger truncated" \
  '`1903.09106`' \
  '`missing-final-candidate`' \
  "references/persistence-arxiv-search-ledger-2026-08-27.md"
expect_failure "policy selection removed" \
  "selects PostgreSQL as the initial authoritative database" \
  "mentions PostgreSQL as one possible database" \
  "architecture/technology-selection-and-polyglot-policy.md"

echo PERSISTENCE_DECISION_CHECK_TESTS_OK
