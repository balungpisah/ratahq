#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
checker="$repo_dir/scripts/check_integration_protocol_decision.py"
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

expect_failure "contract authority weakened" \
  'OpenAPI 3.1.2 with JSON Schema 2020-12' \
  'informal JSON examples' \
  "architecture/multi-application-integration-protocol-decision.md"
expect_failure "tenant request shell weakened" \
  'every external application-API request resolves one exact registered application' \
  'some external application-API requests may omit registration' \
  "architecture/multi-application-integration-protocol-decision.md"
expect_failure "tenant record shell weakened" \
  'Every application-mediated durable record carries the immutable' \
  'An application-mediated durable record may omit the' \
  "architecture/multi-application-integration-protocol-decision.md"
expect_failure "global identity leaked" \
  "applications receive only the current relation's \`ApplicationMembershipHandle\`" \
  'canonical global subject identifiers' \
  "architecture/multi-application-integration-protocol-decision.md"
expect_failure "OAuth broadened to identity provider" \
  'does not operate a general identity provider or OpenID Provider' \
  'operates a general OpenID Provider' \
  "architecture/multi-application-integration-protocol-decision.md"
expect_failure "PAR removed" \
  'mandatory pushed authorization requests' \
  'optional browser query authorization requests' \
  "architecture/multi-application-integration-protocol-decision.md"
expect_failure "unknown commit turned into rollback" \
  'Timeout or disconnect never implies rollback' \
  'timeout always means rollback' \
  "architecture/multi-application-integration-protocol-decision.md"
expect_failure "exactly-once claimed" \
  'no exactly-once or global-order promise' \
  'exactly-once globally ordered delivery' \
  "architecture/multi-application-integration-protocol-decision.md"
expect_failure "event became ledger replica" \
  'The canonical internal event ID is never disclosed' \
  'Events replicate the complete trust ledger' \
  "architecture/multi-application-integration-protocol-decision.md"
expect_failure "SDK became authority" \
  'Generated SDKs are thin transport adapters' \
  'Generated SDKs own authorization semantics' \
  "architecture/multi-application-integration-protocol-decision.md"
expect_failure "deprecation lifecycle removed" \
  'Every deprecation names a replacement' \
  'Deprecations may be silent' \
  "architecture/multi-application-integration-protocol-decision.md"
expect_failure "research accounting changed" \
  '38 unique verified arXiv records' \
  'many verified records' \
  "prior-art/api-event-and-versioning-research.md"
expect_failure "candidate removed" \
  '`2604.15465`' \
  '`missing-candidate`' \
  "references/integration-protocol-arxiv-search-ledger-2026-08-28.md"
expect_failure "authorization-server implementation guessed" \
  'No Rust authorization-server framework is selected' \
  'A generic framework is automatically selected' \
  "references/rust-api-event-ecosystem-snapshot-2026-08-28.md"
expect_failure "original contract link removed" \
  'later [multi-application integration protocol decision]' \
  'possible future transport decision' \
  "architecture/application-api-and-event-contract.md"
expect_failure "technology policy integration removed" \
  'The fifth selects' \
  'A possible later stage lists' \
  "architecture/technology-selection-and-polyglot-policy.md"

echo INTEGRATION_PROTOCOL_CHECK_TESTS_OK
