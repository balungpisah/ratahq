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
  'a workload request has no fake/null `SubjectId`, participation epoch or membership' \
  'a workload request has no fake/null `SubjectId`, participation epoch or membership. Workload grants use a nullable `SubjectId`' \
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
  'Five reconciliation registers contain one disposition table row per IP/FIP/RIR/CR37/635 finding and retained note.' \
  'IP/FIP/RIR/CR37/635 findings and retained notes each appear exactly once across the complete repository.' \
  'repo:gates/integration-protocol-repair/leaf-review-evidence.md'

# RIR-M01: one singular ApplicationMembership owner across the expanded inventory.
expect_failure "RIR-M01 rival Registry membership owner added" \
  'it owns no human `ApplicationMembership` or membership mutation' \
  'it owns no human `ApplicationMembership` or membership mutation. Registry is a second writer for `ApplicationMembership`' \
  'architecture/authority-state-and-computation-planes.md'
expect_failure "RIR-M01 Identity membership owner removed" \
  'identity owns the `PersonContinuityRoot` keyed by `SubjectId`, one `PersonControlRisk` and its `ControllerGrant` lineage, separately keyed `IdentityResolutionCase` aggregates, field/object `PersonDataDisposition`, the `ParticipationEpoch` aggregate keyed by `ParticipationEpochId` with one current reservation per human, the `ApplicationMembership` aggregate keyed by `MembershipId`' \
  'identity owns the `PersonContinuityRoot` but consumes Registry-owned participation and membership records' \
  'architecture/authority-state-and-computation-planes.md'

# RIR-M02: complete membership lifecycle, disjoint create/reactivate and terminal fencing.
expect_failure "RIR-M02 normative lifecycle removed" \
  '## Normative ApplicationMembership lifecycle' \
  '## Membership implementation suggestions' \
  'architecture/identity-context-and-external-account-binding.md'
expect_failure "RIR-M02 create and reactivate conflated" \
  '**Create** is disjoint' \
  '**Create and reactivate are the same operation**' \
  'architecture/identity-context-and-external-account-binding.md'
expect_failure "RIR-M02 terminal handle reuse added" \
  'A `leaving`, `terminated`, `superseded`, or `tombstoned` membership cannot reactivate' \
  'A terminal membership handle may be reused. A `leaving`, `terminated`, `superseded`, or `tombstoned` membership cannot reactivate' \
  'architecture/identity-context-and-external-account-binding.md'
expect_failure "RIR-M02 restore resurrection added" \
  'lower an epoch, select two reserving participation epochs, turn a terminal state current' \
  'lower an epoch, except restore may select two participation epochs or resurrect a terminated membership and turn a terminal state current' \
  'architecture/identity-context-and-external-account-binding.md'
expect_failure "RIR-M02 membership epoch rule removed" \
  'Every accepted material transition advances `membership_epoch`' \
  'Some accepted material transitions may retain `membership_epoch`' \
  'architecture/identity-context-and-external-account-binding.md'
expect_failure "RIR-M02 pair-reserving state inventory removed" \
  'The complete membership state set is:' \
  'An illustrative membership state set is:' \
  'architecture/identity-context-and-external-account-binding.md'

# RIR-M03: consent-only human authority and completed/no-second-code terminal semantics.
expect_failure "RIR-M03 undefined human mandate added" \
  "that human's explicit \`ConsentDecision\`" \
  'human delegation uses consent/mandate' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "RIR-M03 completed terminal removed" \
  '`completed` means the one authorization code was redeemed' \
  '`approved` means the authorization code might later be redeemed' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "RIR-M03 lifetime one-code invariant removed" \
  'A transaction can produce at most one code over its whole retained lifetime' \
  'A transaction may produce another code after restore' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "RIR-M03 system completion consumer removed" \
  'terminates the human authorization transaction as `completed`' \
  'leaves the human authorization transaction in `code-issued`' \
  'architecture/system-context-and-module-map.md'

# RIR-M04: independent, signed and recipient-bound control-notice delivery.
expect_failure "RIR-M04 notice routed through subscription" \
  'A control notice never uses the ordinary `ratahq-subscription-id` header' \
  'A control notice is routed through the ordinary subscription and uses the ordinary `ratahq-subscription-id` header' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "RIR-M04 unsigned notice added" \
  'The signature label is exactly `ratahq-control-notice`' \
  'Control notices may be unsigned. The signature label is exactly `ratahq-control-notice`' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "RIR-M04 notice inbox identity removed" \
  'Notice-level durable inbox deduplication is (`source`, `notice_channel_id`, `notice_id`)' \
  'Notice-level durable inbox deduplication uses a receiver-local timestamp' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "RIR-M04 immutable channel binding removed" \
  'binds it immutably to exactly one `ApplicationId`, one environment, and one internal `FormerRecipientBindingId`' \
  'binds it to a mutable endpoint selected on every attempt' \
  'architecture/event-delivery-security-and-control-notices.md'
expect_failure "RIR-M04 restore revives retired channel" \
  'never revives a retired channel or ordinary authority' \
  'restore may revive a retired notice channel or ordinary data authority' \
  'architecture/event-delivery-security-and-control-notices.md'

# RIR minor findings and reviewed-consumer discovery limits.
expect_failure "RIR-m01 universal application shell restored" \
  'Every application-mediated durable record carries the immutable application/tenant/environment coordinates' \
  'Every request and durable record carries application, tenant, environment, client and grant. Every application-mediated durable record carries the immutable application/tenant/environment coordinates' \
  'architecture/multi-application-integration-protocol-decision.md'
expect_failure "RIR-m02 stale restore plurality restored" \
  'one-human canonical intent with explicit provisional/suspected-duplicate/merge/split dispositions' \
  'SubjectId plurality/non-correlation' \
  'architecture/consistency-and-failure-model.md'
expect_failure "RIR-m03 membership consumer omitted from inventory" \
  'The RataHQ passport is a person-centered interface over authorized material' \
  'ApplicationMembership is authoritative here. The RataHQ passport is a person-centered interface over authorized material' \
  'passport/living-passport.md'
expect_failure "RIR-m03 consumer coverage overclaimed" \
  'Inventories cover the reviewed current consumers for each topic' \
  'Inventories cover every current consumer for each topic' \
  'prior-art/final-identity-integration-review-7f2351b-reconciliation.md'

# CR37-M1: singular ParticipationEpoch authority, lifecycle, atomicity and restore.
expect_failure "CR37-M1 epoch owner removed" \
  'Identity is the sole storage and transition owner of the `ParticipationEpoch` aggregate' \
  'The operational steward and applications jointly own the `ParticipationEpoch` aggregate' \
  'architecture/participation-epoch-lifecycle.md'
expect_failure "CR37-M1 multiple current epochs added" \
  'At most one epoch is `active`' \
  'Multiple epochs may be `active` for one SubjectId' \
  'architecture/participation-epoch-lifecycle.md'
expect_failure "CR37-M1 terminal epoch reactivation added" \
  'There is no transition from a terminal state' \
  'A terminal participation epoch may reactivate' \
  'architecture/participation-epoch-lifecycle.md'
expect_failure "CR37-M1 first-membership atomicity removed" \
  'first membership and its bindings become current in the same commit as activation or neither becomes current' \
  'first membership may become current before participation activation commits' \
  'architecture/participation-epoch-lifecycle.md'
expect_failure "CR37-M1 person tombstone resurrection added" \
  'A root remains canonical through exit and return; its minimized or erased payload is not reactivated' \
  'Return reconstructs and reactivates the tombstoned person payload' \
  'architecture/participation-epoch-lifecycle.md'
expect_failure "CR37-M1 downstream epoch binding removed" \
  'Every current human authentication session, selected human OAuth transaction and its decision/grant/code/token/refresh-family descendants' \
  'Only the membership record needs a ParticipationEpochId' \
  'architecture/participation-epoch-lifecycle.md'
expect_failure "CR37-M1 restore chooses two epochs" \
  'If more than one reserving/current epoch appears' \
  'If more than one reserving/current epoch appears, restore selects the newest timestamp as active' \
  'architecture/participation-epoch-lifecycle.md'

# CR37-M2: immutable human OAuth origin through every descendant.
expect_failure "CR37-M2 origin tuple removed" \
  '`HumanAuthorityOrigin` is the immutable internal tuple' \
  'Human OAuth artifacts bind only SubjectId and ApplicationId' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "CR37-M2 membership fields removed" \
  'MembershipId, membership_epoch, binding_epoch' \
  'membership state is resolved later without an originating membership identifier' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "CR37-M2 origin bound after consent" \
  'At human selection, before rendering or consent' \
  'After consent and code issuance' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "CR37-M2 origin propagation removed" \
  'Every `ConsentDecision`, human `AuthorizationGrant`, `AuthorizationCode`, human `AccessTokenRecord`, and `RefreshTokenFamily` copies that same immutable origin tuple' \
  'Only the AuthorizationTransaction retains the origin tuple' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "CR37-M2 successor membership substitution added" \
  'A successor `ParticipationEpochId` or `MembershipId` is a mismatch' \
  'A successor membership may satisfy an old human grant when SubjectId and ApplicationId match' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "CR37-M2 refresh origin mutation added" \
  'Refresh rotates atomically, preserves the immutable origin' \
  'Refresh rotation may change HumanAuthorityOrigin' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'
expect_failure "CR37-M2 restore origin rebinding added" \
  'A restored artifact naming an older enabled-control cut' \
  'Restore may rebind an old grant to the current membership. A restored artifact naming an older enabled-control cut' \
  'architecture/oauth-delegation-and-grant-lifecycle.md'

# CR37 minors: claim provenance, one handle, claim-object survival and phase truth.
expect_failure "CR37-m1 claim origin field removed" \
  '| Protected origin attribution |' \
  '| Optional account note |' \
  'evidence/authority-and-claims.md'
expect_failure "CR37-m1 alternative attribution basis removed" \
  'genuinely membership-independent claim marks this field inapplicable and names its alternative attribution basis' \
  'membership-independent claims omit attribution without explanation' \
  'evidence/authority-and-claims.md'
expect_failure "CR37-m1 successor provenance rebind added" \
  'terminal membership plus successor without provenance rebinding' \
  'terminal membership plus successor with automatic provenance rebinding' \
  'architecture/module-interface-catalog.md'
expect_failure "CR37-m2 competing SubjectHandle row added" \
  '| `ApplicationMembershipHandle` | the sole application-visible human/member address' \
  '| `SubjectHandle` | stable application-visible human identity across memberships |\n| `ApplicationMembershipHandle` | the sole application-visible human/member address' \
  'architecture/multi-application-integration-protocol-decision.md'
expect_failure "CR37-m2 stable cross-membership handle added" \
  'not a cross-application or stable cross-membership join key' \
  'is a stable cross-membership join key' \
  'vision/vocabulary.md'
expect_failure "CR37-m3 claim-object deletion shorthand restored" \
  'Same-account recovery does not reconstruct erased material or restore old consent, claim eligibility' \
  'Same-account recovery does not restore erased material, consent, standing, claims, recipients' \
  'passport/retention-erasure-and-exit.md'
expect_failure "CR37-m3 surviving claim authority restored" \
  'its prior eligibility, presentation, standing, consent, recipient relationship, and membership authority do not resume' \
  'its prior eligibility, presentation, standing, consent, recipient relationship, and membership authority automatically resume' \
  'evidence/claim-lifecycle.md'
expect_failure "CR37-m4 stale phase restored" \
  'knowledge foundation, conceptual model, conceptual architecture, reference-architecture principles, and technology-selection decisions' \
  'knowledge foundation and conceptual model. Conceptual architecture is the next phase' \
  'vision/status-and-readiness.md'

# 635-M1: orthogonal canonical-person facts and one exact current-effect predicate.
expect_failure "635-M1 combined person enum restored" \
  'There is no combined person-status enum' \
  'There is one combined person-status enum for continuity, control, cases, participation, and erasure' \
  'architecture/identity-context-and-external-account-binding.md'
expect_failure "635-M1 whole-person tombstone restored" \
  'There is therefore no whole-person `tombstoned` state' \
  'The whole person enters terminal `tombstoned` state after exit or payload erasure' \
  'architecture/canonical-person-continuity-control-and-data-disposition.md'
expect_failure "635-M1 control recovery transition removed" \
  'recovery-held -> enabled | restricted | suspended | uncontrolled' \
  'recovery-held is terminal and has no defined outcome' \
  'architecture/canonical-person-continuity-control-and-data-disposition.md'
expect_failure "635-M1 terminal controller grant reactivated" \
  '`revoked`, `superseded`, and `tombstoned` are terminal' \
  'Revoked, superseded, and tombstoned controller grants may reactivate during recovery' \
  'architecture/canonical-person-continuity-control-and-data-disposition.md'
expect_failure "635-M1 identity case application state removed" \
  'applying -> applied | repair-held' \
  'authorized cases directly rewrite every person and membership without an application state' \
  'architecture/canonical-person-continuity-control-and-data-disposition.md'
expect_failure "635-M1 erased data rehydrated" \
  '`erased` is terminal for that object/version' \
  'Erased person data may be rehydrated when participation resumes' \
  'architecture/canonical-person-continuity-control-and-data-disposition.md'
expect_failure "635-M1 current-effect predicate removed" \
  '## Exact current-effect predicate' \
  '## Optional implementation suggestion' \
  'architecture/canonical-person-continuity-control-and-data-disposition.md'
expect_failure "635-M1 minimized payload blocks return" \
  'canonical root + enabled control + active epoch + minimized/erased optional payload' \
  'any minimized or erased person payload permanently blocks a successor epoch' \
  'architecture/canonical-person-continuity-control-and-data-disposition.md'
expect_failure "635-M1 suspended control bypassed" \
  'canonical root + suspended/recovery-held/uncontrolled control + active epoch' \
  'active participation bypasses suspended person control' \
  'architecture/canonical-person-continuity-control-and-data-disposition.md'
expect_failure "635-M1 session predicate bypassed" \
  'Ordinary session issue first applies the exact [canonical-person current-effect predicate]' \
  'Ordinary session issue relies only on an active participation epoch' \
  'architecture/authentication-session-and-recovery.md'
expect_failure "635-M1 derivation person lineage removed" \
  '`PersonContinuityRoot`/`PersonControlRisk`/required `ControllerGrant`/applicable `IdentityResolutionCase` revisions' \
  'only SubjectId is recorded for person-level derivation' \
  'architecture/derivation-view-and-rebuild.md'
expect_failure "635-M1 restore older control accepted" \
  'Higher invalidation or more restrictive/terminal object state wins over an older positive snapshot' \
  'Restore selects the newest timestamp and may accept older enabled control or retained payload' \
  'architecture/canonical-person-continuity-control-and-data-disposition.md'

# 635 minors: unbound PAR, provisional epoch, and fresh same-principal binding lineage.
expect_failure "635-m1 PAR prematurely bound" \
  'A human-delegation PAR is explicitly human/epoch-unbound until the one compare-and-set human-selection transition' \
  'Every PAR is bound to a caller-selected human and active epoch at acceptance' \
  'architecture/participation-epoch-lifecycle.md'
expect_failure "635-m1 post-selection origin propagation removed" \
  'from selection onward the transaction and every descendant carry the same immutable `HumanAuthorityOrigin`' \
  'descendants resolve the current membership later without preserving the selected origin' \
  'architecture/participation-epoch-lifecycle.md'
expect_failure "635-m2 every membership forced to active epoch" \
  'a provisional first membership may bind the one reserving proposed/review epoch' \
  'every membership binds an active epoch, including a provisional first membership' \
  'architecture/multi-application-integration-protocol-decision.md'
expect_failure "635-m3 binding identity removed" \
  'immutable non-reassigned `BindingId`' \
  'binding identity is only the mutable provider principal key' \
  'architecture/identity-context-and-external-account-binding.md'
expect_failure "635-m3 predecessor binding reparented" \
  'old binding never changes parent or becomes active again' \
  'the old binding changes parent to the successor membership and becomes active' \
  'architecture/identity-context-and-external-account-binding.md'
expect_failure "635-m3 same-principal reservation race" \
  'serializably verifies the predecessor binding is terminal, reacquires the one-active-key reservation' \
  'creates the successor binding before checking predecessor terminal state or reacquiring uniqueness' \
  'architecture/identity-context-and-external-account-binding.md'
expect_failure "635-m3 provider recycling treated as return" \
  'Provider-subject recycling is different' \
  'Provider-subject recycling is treated as proof that the former human returned' \
  'architecture/identity-context-and-external-account-binding.md'

# E79-m1/m2: current review chronology and protected post-exit continuity.
expect_failure "E79-m1 stale readiness blocker restored" \
  'The independent review of exact commit `e79bd4da65a3dfb950bf1e779e2a253b11296cae` reports **Ready with bounded nonblocking corrections**' \
  'The 37b8017 review still requires authoritative participation-epoch repairs' \
  'vision/status-and-readiness.md'
expect_failure "E79-m2 all identity resolution ended on exit" \
  'application-facing or person-level product identity resolution' \
  'all identity resolution by RataHQ' \
  'passport/retention-erasure-and-exit.md'

# All five rejected artifacts, their exact counts/SHA/commits, and every reconciliation row.
expect_failure "old rejected report altered" \
  'The packet is not coherent enough to serve as the stable base' \
  'The packet is coherent enough to serve as the stable base' \
  'references/ratahq-okf-0.2-integration-protocol-cold-review-b9a542c.md'
expect_failure "FIP rejected report altered" \
  '**Not ready to proceed to the next architecture phase.**' \
  '**Ready to proceed to the next architecture phase.**' \
  'references/ratahq-okf-0.2-identity-integration-cold-review-3a7db4e.md'
expect_failure "RIR rejected report altered" \
  '**Not ready for the next conceptual-architecture phase.**' \
  '**Ready for the next conceptual-architecture phase.**' \
  'references/ratahq-okf-0.2-final-identity-integration-cold-review-7f2351b.md'
expect_failure "CR37 rejected report altered" \
  '**Exact verdict: `Not ready`.**' \
  '**Exact verdict: `Ready with bounded nonblocking gates`.**' \
  'references/ratahq-okf-0.2-cold-adversarial-review-37b8017.md'
expect_failure "635 rejected report altered" \
  '**Exact verdict: `Not ready`.**' \
  '**Exact verdict: `Ready with bounded nonblocking gates`.**' \
  'references/ratahq-okf-0.2-cold-adversarial-review-635630f.md'
expect_failure "old reconciliation finding row removed" \
  '| IP-M04 |' \
  '| IP-MXX |' \
  'prior-art/integration-protocol-review-b9a542c-reconciliation.md'
expect_failure "FIP reconciliation finding row removed" \
  '| FIP-M04 |' \
  '| FIP-MXX |' \
  'prior-art/identity-integration-review-3a7db4e-reconciliation.md'
expect_failure "RIR reconciliation finding row removed" \
  '| RIR-M04 |' \
  '| RIR-MXX |' \
  'prior-art/final-identity-integration-review-7f2351b-reconciliation.md'
expect_failure "CR37 reconciliation finding row removed" \
  '| CR37-M2 |' \
  '| CR37-MX |' \
  'prior-art/cold-review-37b8017-reconciliation.md'
expect_failure "635 reconciliation finding row removed" \
  '| 635-M1 |' \
  '| 635-MX |' \
  'prior-art/cold-review-635630f-reconciliation.md'
expect_failure "old reconciliation SHA altered" \
  '55d2493b7366f82fbd4548efd4ecf3b3f3438e481a96d2bb3edd2b4ffd947103' \
  '05d2493b7366f82fbd4548efd4ecf3b3f3438e481a96d2bb3edd2b4ffd947103' \
  'prior-art/integration-protocol-review-b9a542c-reconciliation.md'
expect_failure "FIP reconciliation SHA altered" \
  '102dfae0ba246db0523005905c6831d00a94f5fdf7cf10ea9f06a9ed3279525f' \
  '002dfae0ba246db0523005905c6831d00a94f5fdf7cf10ea9f06a9ed3279525f' \
  'prior-art/identity-integration-review-3a7db4e-reconciliation.md'
expect_failure "RIR reconciliation SHA altered" \
  '3d3fdb40d9b62db6357a92632f7f6507d0815c202d5faad663ea724b0b3c4a04' \
  '0d3fdb40d9b62db6357a92632f7f6507d0815c202d5faad663ea724b0b3c4a04' \
  'prior-art/final-identity-integration-review-7f2351b-reconciliation.md'
expect_failure "CR37 reconciliation SHA altered" \
  '99c3ac2d66843efc1753ddf5891d522621b5438254ecb03012562bbe8a9fa81e' \
  '09c3ac2d66843efc1753ddf5891d522621b5438254ecb03012562bbe8a9fa81e' \
  'prior-art/cold-review-37b8017-reconciliation.md'
expect_failure "635 reconciliation SHA altered" \
  'ab6f4cb5e699f02862d3d670dfca108525f77087429f0f55dfb569078c0c6904' \
  '0b6f4cb5e699f02862d3d670dfca108525f77087429f0f55dfb569078c0c6904' \
  'prior-art/cold-review-635630f-reconciliation.md'
expect_failure "reader provenance overclaimed" \
  'agent-reported full-text reads with synthesis-only provenance' \
  'independently reproducible full-text reads with complete page provenance' \
  'prior-art/api-event-and-versioning-research.md'
expect_failure "38-record accounting weakened" \
  '38/38 unique arXiv IDs accounted for' \
  'most arXiv IDs accounted for' \
  'references/integration-protocol-arxiv-search-ledger-2026-08-28.md'

echo "INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK mutations=$mutation_count"
