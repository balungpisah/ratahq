#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
checker="$repo_dir/scripts/check_integration_protocol_repair.py"
source_bundle="$repo_dir/knowledge"
mutation_count=0

expect_failure() {
  local label="$1"
  local pattern="$2"
  local replacement="$3"
  local relative="$4"
  local fixture target before_digest after_digest
  fixture="$(mktemp -d)"
  cp -R "$source_bundle" "$fixture/knowledge"
  cp "$repo_dir/PLAN.md" "$fixture/PLAN.md"
  mkdir -p "$fixture/gates/integration-protocol-repair"
  cp "$repo_dir/gates/integration-protocol-repair/leaf-review-evidence.md" \
    "$fixture/gates/integration-protocol-repair/leaf-review-evidence.md"
  if [[ "$relative" == repo:* ]]; then
    target="$fixture/${relative#repo:}"
  else
    target="$fixture/knowledge/$relative"
  fi
  if ! grep -Fq -- "$pattern" "$target"; then
    echo "mutation pattern absent: $label" >&2
    rm -rf "$fixture"
    exit 1
  fi
  before_digest="$(shasum -a 256 "$target" | awk '{print $1}')"
  MUT_PATTERN="$pattern" MUT_REPLACEMENT="$replacement" perl -0pi -e '
    BEGIN { $p = $ENV{"MUT_PATTERN"}; $r = $ENV{"MUT_REPLACEMENT"}; }
    s/\Q$p\E/$r/g;
  ' "$target"
  after_digest="$(shasum -a 256 "$target" | awk '{print $1}')"
  if [[ "$before_digest" == "$after_digest" ]]; then
    echo "mutation made no change: $label" >&2
    rm -rf "$fixture"
    exit 1
  fi
  if python3 "$checker" "$fixture/knowledge" --check all >/dev/null 2>&1; then
    echo "mutation unexpectedly passed: $label" >&2
    rm -rf "$fixture"
    exit 1
  fi
  rm -rf "$fixture"
  mutation_count=$((mutation_count + 1))
}

python3 "$checker" "$source_bundle" --check all >/dev/null

# Human and application-shell regression alarms retained from the first repair.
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

# FIP-B01: additive contradictions in owner, API, decision, scenario and another consumer.
expect_failure "FIP-B01 rival phase enum added to decision" \
  'This decision does not restate an Operation enum or transition table.' \
  'This decision does not restate an Operation enum or transition table. The authoritative Operation phases are `admission`, `reserved`, `committing`, `commit-unknown`, `committed`, `post-commit-processing`, `awaiting-external-effect`, `external-effect-unknown`, and `terminal`.' \
  'architecture/multi-application-integration-protocol-decision.md'
expect_failure "FIP-B01 rival API status enum added" \
  'Long-running ingestion, export, graph, projection, deletion, backfill and reconciliation return the canonical' \
  'Operation states are `accepted`, `running`, `blocked`, `partially-complete`, `succeeded`, `failed`, `cancelled`, and `expired`. Long-running ingestion, export, graph, projection, deletion, backfill and reconciliation return the canonical' \
  'architecture/application-api-and-event-contract.md'
expect_failure "FIP-B01 cancellation pseudo-state added" \
  'The Operation retains committed effect knowledge' \
  'The canonical status `cancellation-requested-after-effect` is recorded. The Operation retains committed effect knowledge' \
  'trust/architecture-stress-scenarios.md'
expect_failure "FIP-M04 cross-card rival added to persistence" \
  'The logical model is **normalized relational current state plus append-addressable lifecycle history**' \
  'The authoritative phases are `admission`, `reserved`, `committing`, `commit-unknown`, `committed`, `post-commit-processing`, `awaiting-external-effect`, `external-effect-unknown`, and `terminal`. The logical model is **normalized relational current state plus append-addressable lifecycle history**' \
  'architecture/authoritative-persistence-and-transaction-decision.md'
expect_failure "FIP-B01 operation singular owner removed" \
  'exactly one canonical **`Operation` aggregate**' \
  'several compatible operation records' \
  'architecture/operation-receipt-and-effect-lifecycle.md'

# FIP-M01: exact workload aggregates, owners, cuts and role-confusion prohibitions.
expect_failure "FIP-M01 workload grant aggregate removed" \
  '`WorkloadAuthorizationGrant` | Authority, policy, and grants' \
  '`UnspecifiedWorkloadGrant` | Adapter-owned' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "FIP-M01 workload aggregate owner removed" \
  'The **Authority, policy, and grants module** owns every authorization transaction' \
  'The transport adapter owns every authorization transaction' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "FIP-M01 client authentication self-authorizes" \
  'Successful mTLS or `private_key_jwt` authenticates the client but grants no authority by itself' \
  'Successful mTLS or `private_key_jwt` authenticates the client but grants no authority by itself. Client authentication alone creates a workload permit' \
  'architecture/authentication-and-cryptographic-stack-decision.md'
expect_failure "FIP-M01 fake nullable SubjectId added" \
  'a workload request has no fake/null `SubjectId` or membership' \
  'a workload request has no fake/null `SubjectId` or membership. Workload grants use a nullable `SubjectId`' \
  'architecture/application-api-and-event-contract.md'
expect_failure "FIP-M01 workload refresh added" \
  'Workload tokens are short-lived and never receive refresh tokens' \
  'Workload tokens are short-lived and never receive refresh tokens. Workload access tokens may receive refresh tokens' \
  'architecture/multi-application-integration-protocol-decision.md'
expect_failure "FIP-M01 principal conversion added" \
  'Neither grant or token variant can convert or exchange into the other' \
  'Neither grant or token variant can convert or exchange into the other. Workload grants may convert into human grants' \
  'architecture/multi-application-integration-protocol-decision.md'
expect_failure "FIP-M01 workload effect cut removed" \
  '4. **Workload protected read/effect:**' \
  '4. **Unchecked workload execution:**' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "FIP-M01 token principal union removed" \
  '`workload-authority(WorkloadAuthorizationGrantId, WorkloadPrincipalId)`' \
  '`unspecified-principal`' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'

# FIP-M02: wildcard enrollment is categorical and frozen.
expect_failure "FIP-M02 safe wildcard exception added" \
  'A later-defined type is never enrolled automatically' \
  'A later-defined type is never enrolled automatically unless the contract already declared a safe wildcard class' \
  'architecture/multi-application-integration-protocol-decision.md'
expect_failure "FIP-M02 live wildcard added to event owner" \
  'A type defined later is never added automatically' \
  'A type defined later is never added automatically. A wildcard denotes a live event category' \
  'architecture/event-delivery-security-and-control-notices.md'

# FIP-M03: every observable ordering, gap, catch-up and authorization coordinate.
expect_failure "FIP-M03 public resource revision removed" \
  'public resource revision | Optional positive integer emitted as `ratahqrevision`' \
  'resource freshness hint | Optional opaque text' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "FIP-M03 stream sequence contract removed" \
  'Opaque random `ratahqstream` plus positive integer `ratahqsequence`, which must appear together' \
  'An optional unordered stream label may appear alone' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "FIP-M03 global order added" \
  'there is no global order' \
  'there is no global order. Event sequence provides a global order' \
  'architecture/application-api-and-event-contract.md'
expect_failure "FIP-M03 cursor binding removed" \
  'Bound to application, subscription revision, approved event-set digest' \
  'Bound only to environment' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "FIP-M03 cross-subscription coordinates added" \
  'none may equal or encode the corresponding internal or other-recipient coordinate' \
  'none may equal or encode the corresponding internal or other-recipient coordinate. Resource and stream coordinates are shared across subscriptions' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "FIP-M03 contiguous watermark removed" \
  'per-stream `contiguous_watermark`' \
  'one approximate progress marker' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "FIP-M03 no-advance invariant removed" \
  'neither server nor receiver advances that watermark over a missing, quarantined or unresolved position' \
  'the server may skip unresolved positions' \
  'architecture/multi-application-integration-protocol-decision.md'
expect_failure "FIP-M03 additive cursor advance in persistence" \
  'a sequence gap blocks contiguous watermark advancement' \
  'a sequence gap blocks contiguous watermark advancement. The cursor may advance across an unresolved gap' \
  'architecture/authoritative-persistence-and-transaction-decision.md'
expect_failure "FIP-M03 bounded catch-up removed" \
  'returns a bounded page' \
  'returns every retained item without a bound' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "FIP-M03 terminal closure set removed" \
  '`current-state`, minimized `tombstone`, or non-enumerating `unavailable`' \
  'a best-effort fallback item' \
  'architecture/application-api-and-event-contract.md'
expect_failure "FIP-M03 current authorization removed" \
  'retained catch-up is bounded and checked under current authorization' \
  'retained catch-up uses its historical grant' \
  'architecture/api-schema-evolution-and-retention.md'
expect_failure "FIP-M03 erased reconstruction added" \
  'An erased payload is never reconstructed for replay' \
  'An erased payload is never reconstructed for replay. Erased payload may be reconstructed for catch-up' \
  'architecture/event-delivery-security-and-control-notices.md'

# FIP minor findings.
expect_failure "FIP-m01 ApplicationMembershipId alias added" \
  '| **Membership ID** |' \
  '| **ApplicationMembershipId** | A second canonical membership identifier. |\n| **Membership ID** |' \
  'vision/vocabulary.md'
expect_failure "FIP-m02 mutable tenant owner added" \
  'An application identifier is never moved to a different tenant' \
  'An application identifier is never moved to a different tenant. The same `ApplicationId` moves to the new tenant' \
  'architecture/tenant-and-application-registry.md'
expect_failure "FIP-m02 predecessor authority added" \
  'old identifiers, grants, tokens, handles, subscriptions and idempotency coordinates never become valid for the successor' \
  'old identifiers, grants, tokens, handles, subscriptions and idempotency coordinates never become valid for the successor. Predecessor credentials remain valid for the successor' \
  'architecture/tenant-and-application-registry.md'
expect_failure "FIP-m03 historical installation wording restored" \
  '## Human identity and integration-protocol semantic repair' \
  '## Human identity and integration-protocol semantic repair\n\nHistorical application/tenant/install/client resolution remains current.' \
  'repo:PLAN.md'
expect_failure "FIP-m03 note count overclaimed" \
  'one disposition table row per IP-N01 through IP-N04' \
  'IP-N01 through IP-N04 each appear exactly once' \
  'repo:gates/integration-protocol-repair/leaf-review-evidence.md'

# Both rejected artifacts, their exact counts/SHA/commits, and every reconciliation row.
expect_failure "old rejected report altered" \
  'The packet is not coherent enough to serve as the stable base' \
  'The packet is coherent enough to serve as the stable base' \
  'references/ratahq-okf-0.2-integration-protocol-cold-review-b9a542c.md'
expect_failure "FIP rejected report altered" \
  '**Not ready to proceed to the next architecture phase.**' \
  '**Ready to proceed to the next architecture phase.**' \
  'references/ratahq-okf-0.2-identity-integration-cold-review-3a7db4e.md'
expect_failure "old reconciliation finding row removed" \
  '| IP-M04 |' \
  '| IP-MXX |' \
  'prior-art/integration-protocol-review-b9a542c-reconciliation.md'
expect_failure "FIP reconciliation finding row removed" \
  '| FIP-M04 |' \
  '| FIP-MXX |' \
  'prior-art/identity-integration-review-3a7db4e-reconciliation.md'
expect_failure "old reconciliation SHA altered" \
  '55d2493b7366f82fbd4548efd4ecf3b3f3438e481a96d2bb3edd2b4ffd947103' \
  '05d2493b7366f82fbd4548efd4ecf3b3f3438e481a96d2bb3edd2b4ffd947103' \
  'prior-art/integration-protocol-review-b9a542c-reconciliation.md'
expect_failure "FIP reconciliation SHA altered" \
  '102dfae0ba246db0523005905c6831d00a94f5fdf7cf10ea9f06a9ed3279525f' \
  '002dfae0ba246db0523005905c6831d00a94f5fdf7cf10ea9f06a9ed3279525f' \
  'prior-art/identity-integration-review-3a7db4e-reconciliation.md'
expect_failure "reader provenance overclaimed" \
  'agent-reported full-text reads with synthesis-only provenance' \
  'independently reproducible full-text reads with complete page provenance' \
  'prior-art/api-event-and-versioning-research.md'
expect_failure "38-record accounting weakened" \
  '38/38 unique arXiv IDs accounted for' \
  'most arXiv IDs accounted for' \
  'references/integration-protocol-arxiv-search-ledger-2026-08-28.md'

echo "INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK mutations=$mutation_count"
