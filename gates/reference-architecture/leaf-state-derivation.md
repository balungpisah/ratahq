# Gates: authoritative state, derivation, consistency, and rebuild

Scope: Define causal authoritative lifecycle and the complete derived-view correctness model, including replay, invalidation, restore, and safe partial failure.

- [x] S1: `authoritative-state-and-lifecycle.md` inventories root/genesis, selection/derivation and ordinary authoritative aggregates, commands, invariants, causal records and lifecycle behavior without promising immortal payloads.
  CHECK: test -f knowledge/architecture/authoritative-state-and-lifecycle.md && rg -n 'Authoritative aggregate inventory|Root release and genesis transition|EligibilitySelectionSpecification|EligibilitySnapshotRecord|Command contract|Causal record|erasure|tombstone|must not be immortal' knowledge/architecture/authoritative-state-and-lifecycle.md
  EXPECT: Matching authoritative-state anchors.
  EVIDENCE: The inventory now names singular root/genesis transition ownership and the four phase-artifact records alongside ordinary owner-scoped aggregates. It distinguishes semantic decision rights, record ownership and derived membership while preserving retention-bounded causal history.

- [x] S2: Corrections, disputes, revocations, source loss, erasure, merge/split, unlink, policy change and exit declare affected dependencies and observable terminal/safe states.
  CHECK: rg -n 'Correction|Dispute|Revocation|Source loss|Erasure|Merge and split|Unlink|Policy change|Exit' knowledge/architecture/authoritative-state-and-lifecycle.md
  EXPECT: Matching lifecycle transition headings.
  EVIDENCE: `authoritative-state-and-lifecycle.md:77-147` gives all nine required transitions an affected-dependencies, required-behavior, and observable-safe-state triplet.

- [x] S3: `derivation-view-and-rebuild.md` defines an acyclic four-phase chain—pre-selection authorization, realized eligibility record, pre-execution authorization and post-execution run record—plus typed graph views, dependency indexes, invalidation, full rebuild and optional incremental maintenance.
  CHECK: test -f knowledge/architecture/derivation-view-and-rebuild.md && rg -n 'EligibilitySelectionSpecification|SelectionAuthorization|EligibilitySnapshotRecord|DerivationSpecification|RunAuthorization|DerivationRunRecord|ResultManifest|Typed graph view|Dependency index|Invalidation|Full rebuild|Incremental maintenance' knowledge/architecture/derivation-view-and-rebuild.md
  EXPECT: Matching derivation anchors.
  EVIDENCE: Exact anchors and state checker pass. Selection authority is sealed before candidate reads; the realized snapshot follows selection; execution authority is sealed before graph/output work; and the run record follows execution. No later phase can authorize, change or repair an earlier phase.

- [x] S4: Full rebuild is the correctness oracle; incremental results require equivalence evidence and must never mutate authoritative data or hide stale/partial state.
  CHECK: rg -n 'correctness oracle|equivalence|must not mutate|stale|partial|watermark' knowledge/architecture/derivation-view-and-rebuild.md
  EXPECT: Matching rebuild/equivalence anchors.
  EVIDENCE: Full rebuild now replays the same four-phase protocol as the correctness oracle; incremental equivalence covers eligible/excluded/gap dependency identity and all four outputs, and neither path may mutate source state or hide stale/partial phases.

- [x] S5: `consistency-and-failure-model.md` declares aggregate ordering, cross-aggregate consistency, command/idempotency semantics, unknown commit, queues, watermarks, read contracts, cancellation, backpressure, recovery and restored-state validation.
  CHECK: test -f knowledge/architecture/consistency-and-failure-model.md && rg -n 'Aggregate ordering|Cross-aggregate|Idempotency|Unknown commit|Watermark|Cancellation|Backpressure|Restore' knowledge/architecture/consistency-and-failure-model.md
  EXPECT: Matching consistency/failure anchors.
  EVIDENCE: The consistency model additionally serializes root transitions/genesis visibility/handoff and treats every selection/derivation phase as immutable causal state. Restore verifies the root chain and genesis tombstone before a new four-phase rebuild; all earlier ordering, unknown-outcome, capacity and external-effect limits remain.

- [x] S6: `recipient-assurance-evidence-and-lifecycle.md` gives recipient and processor control evidence, assessment, dispute, breach, repair, expiry, revocation, retirement and watermarks one authoritative owner distinct from requirements, decisions and receipts.
  CHECK: test -f knowledge/architecture/recipient-assurance-evidence-and-lifecycle.md && rg -n 'Assurance requirement|Recipient assurance record|Recipient assurance decision|Projection and delivery receipt|SubmittedUnassessed|assurance watermark|invalidation watermark|self-approval|independent' knowledge/architecture/recipient-assurance-evidence-and-lifecycle.md
  EXPECT: Matching assurance ownership, lifecycle, independence, and watermark anchors.
  EVIDENCE: The exact anchor search and state checker pass. The three-way ownership split is propagated through module/state maps, derivation, projection, invalidation and restore; material/high recipient self-approval is explicitly refused.

- [x] S7: The four cards pass OKF validation and integrated reread finds no exactly-once, always-current, silent fallback, graph-as-authority, assurance-receipt laundering or placeholder claim.
  CHECK: python3 scripts/okf_lint.py knowledge && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this|guaranteed exactly.once|always.current|receipt proves compliance' knowledge/architecture/authoritative-state-and-lifecycle.md knowledge/architecture/derivation-view-and-rebuild.md knowledge/architecture/consistency-and-failure-model.md knowledge/architecture/recipient-assurance-evidence-and-lifecycle.md; then exit 1; else echo STATE_MODEL_CLEAN; fi
  EXPECT: /OKF 0\.2 VALID/ and /STATE_MODEL_CLEAN/
  EVIDENCE: OKF/index validation, state checker, root-lifecycle, selection-phase and assurance-owner mutations, and forbidden-language scan pass. Integrated reread preserves singular root/ordinary owners, four acyclic derived phases, source/invalidation/assurance/root watermarks, non-resurrecting restore, and typed partial/unavailable states.
