#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
checker="$repo_dir/scripts/check_integration_protocol_repair.py"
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

expect_failure "human referent weakened" \
  'A canonical RataHQ `SubjectId` denotes exactly one actual human' \
  'A SubjectId denotes a convenient persona' \
  'architecture/identity-context-and-external-account-binding.md'
expect_failure "old plurality doctrine reintroduced" \
  'A `SubjectId` is not a public name' \
  'A person may retain multiple deliberately unlinked contexts. A `SubjectId` is not a public name' \
  'architecture/identity-context-and-external-account-binding.md'
expect_failure "OAuth and direct signup split" \
  'OAuth and direct signup both enter one explicit `create-or-bind-membership` ceremony' \
  'OAuth may silently create a separate person while direct signup binds' \
  'architecture/identity-context-and-external-account-binding.md'
expect_failure "application owns several tenants" \
  'Every `ApplicationId` resolves to exactly one owning `TenantId`' \
  'One application may have many tenant installations' \
  'architecture/multi-application-integration-protocol-decision.md'
expect_failure "installation authority restored" \
  'rejected independent `InstallationId` model' \
  'authoritative `InstallationId` model' \
  'architecture/multi-application-integration-protocol-decision.md'
expect_failure "second operation status restored" \
  '`accepted`, `blocked`, and `partially-complete` are not independent Operation states' \
  '`accepted`, `blocked`, and `partially-complete` are independent Operation states' \
  'architecture/operation-receipt-and-effect-lifecycle.md'
expect_failure "post-effect cancellation manufactured" \
  'There is no `cancelled-after-effect`' \
  'There is a `cancelled-after-effect`' \
  'architecture/operation-receipt-and-effect-lifecycle.md'
expect_failure "OAuth effect cut removed" \
  '6. **Protected effect:**' \
  '6. **Previously authorized effect:**' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "OIDC and OAuth roles conflated" \
  'OIDC relying-party and OAuth authorization-server separation' \
  'One interchangeable OIDC and OAuth role' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "internal event ID leaked" \
  'It is never placed in a public envelope' \
  'It is placed in every public envelope' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "event uniqueness globalized" \
  'CloudEvents uniqueness is the tuple **(`source`, `id`)**' \
  'CloudEvents id is globally unique by itself' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "delivery ID omitted from signing contract" \
  '`delivery_id`' \
  '`unbound_attempt`' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "redirect following enabled" \
  'redirects are never followed' \
  'redirects are followed automatically' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "control notices conflated with data" \
  'Independent lifecycle' \
  'Ordinary data replay is the lifecycle notice channel' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "compatibility history made indefinite" \
  'There is no indefinite per-operation, per-event, or per-person compatibility history' \
  'Every record-level schema coordinate is retained indefinitely' \
  'architecture/api-schema-evolution-and-retention.md'
expect_failure "reader provenance overclaimed" \
  'agent-reported full-text reads with synthesis-only provenance' \
  'independently reproducible full-text reads with complete page provenance' \
  'prior-art/api-event-and-versioning-research.md'
expect_failure "review artifact altered" \
  'Verdict: Not ready for further technology selection' \
  'Verdict: Ready for further technology selection' \
  'references/ratahq-okf-0.2-integration-protocol-cold-review-b9a542c.md'

echo INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK
