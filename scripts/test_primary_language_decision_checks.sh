#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
checker="$repo_dir/scripts/check_primary_language_decision.py"
source_bundle="$repo_dir/knowledge"

expect_failure() {
  local label="$1"
  local pattern="$2"
  local replacement="$3"
  local relative="$4"
  local fixture
  fixture="$(mktemp -d)"
  cp -R "$source_bundle" "$fixture/knowledge"
  perl -0pi -e "s/\Q$pattern\E/$replacement/" "$fixture/knowledge/$relative"
  if python3 "$checker" "$fixture/knowledge" --check all >/dev/null 2>&1; then
    echo "mutation unexpectedly passed: $label" >&2
    rm -rf "$fixture"
    exit 1
  fi
  rm -rf "$fixture"
}

python3 "$checker" "$source_bundle" --check all >/dev/null

expect_failure "language swap" \
  "Rust is RataHQ's one primary production language" \
  "Gleam is RataHQ's one primary production language" \
  "architecture/primary-language-decision.md"
expect_failure "unsafe baseline removed" \
  'unsafe_code = "forbid"' \
  'unsafe code may be used freely' \
  "architecture/primary-language-decision.md"
expect_failure "implementation boundary removed" \
  "does not authorize implementation" \
  "authorizes implementation" \
  "architecture/primary-language-decision.md"
expect_failure "Gleam disposition removed" \
  "Why not Gleam" \
  "Gleam notes" \
  "architecture/primary-language-decision.md"
expect_failure "search count changed" \
  "26 unique verified records" \
  "many verified records" \
  "prior-art/primary-language-research.md"
expect_failure "policy selection removed" \
  "selects Rust over Gleam and Clojure" \
  "lists Rust, Gleam and Clojure" \
  "architecture/technology-selection-and-polyglot-policy.md"
expect_failure "candidate ledger truncated" \
  '`1806.02693`' \
  '`missing-final-candidate`' \
  "references/primary-language-arxiv-search-ledger-2026-08-27.md"

echo PRIMARY_LANGUAGE_CHECK_TESTS_OK
