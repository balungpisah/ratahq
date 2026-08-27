# Gates: authoritative state, derivation, consistency, and rebuild

Scope: Define causal authoritative lifecycle and the complete derived-view correctness model, including replay, invalidation, restore, and safe partial failure.

- [x] S1: `authoritative-state-and-lifecycle.md` inventories authoritative aggregates, commands, invariants, causal records and lifecycle behavior without promising immortal payloads.
  CHECK: test -f knowledge/architecture/authoritative-state-and-lifecycle.md && rg -n 'Authoritative aggregate inventory|Command contract|Causal record|erasure|tombstone|must not be immortal' knowledge/architecture/authoritative-state-and-lifecycle.md
  EXPECT: Matching authoritative-state anchors.
  EVIDENCE: `authoritative-state-and-lifecycle.md:23-69` names nine owner-scoped aggregate families, the command and concurrency contracts, and retention-bounded causal records whose protected payloads "must not be immortal".

- [x] S2: Corrections, disputes, revocations, source loss, erasure, merge/split, unlink, policy change and exit declare affected dependencies and observable terminal/safe states.
  CHECK: rg -n 'Correction|Dispute|Revocation|Source loss|Erasure|Merge and split|Unlink|Policy change|Exit' knowledge/architecture/authoritative-state-and-lifecycle.md
  EXPECT: Matching lifecycle transition headings.
  EVIDENCE: `authoritative-state-and-lifecycle.md:77-147` gives all nine required transitions an affected-dependencies, required-behavior, and observable-safe-state triplet.

- [x] S3: `derivation-view-and-rebuild.md` separates immutable pre-run specifications/run authorizations from immutable linked post-run records/result manifests and defines eligibility snapshots, typed graph views, dependency indexes, invalidation, full rebuild and optional incremental maintenance.
  CHECK: test -f knowledge/architecture/derivation-view-and-rebuild.md && rg -n 'Derivation specification|Run authorization|Derivation run record|Result manifest|Eligibility snapshot|Typed graph view|Dependency index|Invalidation|Full rebuild|Incremental maintenance' knowledge/architecture/derivation-view-and-rebuild.md
  EXPECT: Matching derivation anchors.
  EVIDENCE: The exact anchors and state checker pass. Derive/rebuild consume only the pre-run object, replay consumes the linked historical pair, and a post-run result cannot retroactively authorize or mutate execution.

- [x] S4: Full rebuild is the correctness oracle; incremental results require equivalence evidence and must never mutate authoritative data or hide stale/partial state.
  CHECK: rg -n 'correctness oracle|equivalence|must not mutate|stale|partial|watermark' knowledge/architecture/derivation-view-and-rebuild.md
  EXPECT: Matching rebuild/equivalence anchors.
  EVIDENCE: `derivation-view-and-rebuild.md:93-117` makes full rebuild the correctness oracle, makes it adjudicate divergence, and requires incremental semantic-equivalence evidence while prohibiting source mutation and hidden stale/partial state.

- [x] S5: `consistency-and-failure-model.md` declares aggregate ordering, cross-aggregate consistency, command/idempotency semantics, unknown commit, queues, watermarks, read contracts, cancellation, backpressure, recovery and restored-state validation.
  CHECK: test -f knowledge/architecture/consistency-and-failure-model.md && rg -n 'Aggregate ordering|Cross-aggregate|Idempotency|Unknown commit|Watermark|Cancellation|Backpressure|Restore' knowledge/architecture/consistency-and-failure-model.md
  EXPECT: Matching consistency/failure anchors.
  EVIDENCE: `consistency-and-failure-model.md:23-173` defines local revisions, cross-aggregate causal eventual consistency, exact retry versus semantic duplication, unknown commits, external exactly-once limits, scoped watermarks, typed reads, cancellation, backpressure, recovery order, restore validation, and failure dispositions.

- [x] S6: `recipient-assurance-evidence-and-lifecycle.md` gives recipient and processor control evidence, assessment, dispute, breach, repair, expiry, revocation, retirement and watermarks one authoritative owner distinct from requirements, decisions and receipts.
  CHECK: test -f knowledge/architecture/recipient-assurance-evidence-and-lifecycle.md && rg -n 'Assurance requirement|Recipient assurance record|Recipient assurance decision|Projection and delivery receipt|SubmittedUnassessed|assurance watermark|invalidation watermark|self-approval|independent' knowledge/architecture/recipient-assurance-evidence-and-lifecycle.md
  EXPECT: Matching assurance ownership, lifecycle, independence, and watermark anchors.
  EVIDENCE: The exact anchor search and state checker pass. The three-way ownership split is propagated through module/state maps, derivation, projection, invalidation and restore; material/high recipient self-approval is explicitly refused.

- [x] S7: The four cards pass OKF validation and integrated reread finds no exactly-once, always-current, silent fallback, graph-as-authority, assurance-receipt laundering or placeholder claim.
  CHECK: python3 scripts/okf_lint.py knowledge && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this|guaranteed exactly.once|always.current|receipt proves compliance' knowledge/architecture/authoritative-state-and-lifecycle.md knowledge/architecture/derivation-view-and-rebuild.md knowledge/architecture/consistency-and-failure-model.md knowledge/architecture/recipient-assurance-evidence-and-lifecycle.md; then exit 1; else echo STATE_MODEL_CLEAN; fi
  EXPECT: /OKF 0\.2 VALID/ and /STATE_MODEL_CLEAN/
  EVIDENCE: OKF/index validation, state checker, negative assurance-owner mutation, and exact forbidden-language scan pass. Integrated reread preserves separate authoritative/derived owners, source plus invalidation/assurance watermarks, non-resurrecting restore, and typed partial/unavailable states.
