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

- [x] S3: `derivation-view-and-rebuild.md` defines immutable derivation manifests, eligibility snapshots, typed graph views, projections, dependency indexes, invalidation, full rebuild and optional incremental maintenance.
  CHECK: test -f knowledge/architecture/derivation-view-and-rebuild.md && rg -n 'Derivation manifest|Eligibility snapshot|Typed graph view|Dependency index|Invalidation|Full rebuild|Incremental maintenance' knowledge/architecture/derivation-view-and-rebuild.md
  EXPECT: Matching derivation anchors.
  EVIDENCE: `derivation-view-and-rebuild.md:23-117` defines the six-object derivation model, source/invalidation cuts, invalidation obligations, isolated full rebuild, and optional incremental maintenance.

- [x] S4: Full rebuild is the correctness oracle; incremental results require equivalence evidence and must never mutate authoritative data or hide stale/partial state.
  CHECK: rg -n 'correctness oracle|equivalence|must not mutate|stale|partial|watermark' knowledge/architecture/derivation-view-and-rebuild.md
  EXPECT: Matching rebuild/equivalence anchors.
  EVIDENCE: `derivation-view-and-rebuild.md:93-117` makes full rebuild the correctness oracle, makes it adjudicate divergence, and requires incremental semantic-equivalence evidence while prohibiting source mutation and hidden stale/partial state.

- [x] S5: `consistency-and-failure-model.md` declares aggregate ordering, cross-aggregate consistency, command/idempotency semantics, unknown commit, queues, watermarks, read contracts, cancellation, backpressure, recovery and restored-state validation.
  CHECK: test -f knowledge/architecture/consistency-and-failure-model.md && rg -n 'Aggregate ordering|Cross-aggregate|Idempotency|Unknown commit|Watermark|Cancellation|Backpressure|Restore' knowledge/architecture/consistency-and-failure-model.md
  EXPECT: Matching consistency/failure anchors.
  EVIDENCE: `consistency-and-failure-model.md:23-173` defines local revisions, cross-aggregate causal eventual consistency, exact retry versus semantic duplication, unknown commits, external exactly-once limits, scoped watermarks, typed reads, cancellation, backpressure, recovery order, restore validation, and failure dispositions.

- [x] S6: The three cards pass OKF validation and four-pass reread finds no exactly-once, always-current, silent fallback, graph-as-authority or placeholder claim.
  CHECK: python3 scripts/okf_lint.py knowledge && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this|guaranteed exactly.once|always.current' knowledge/architecture/authoritative-state-and-lifecycle.md knowledge/architecture/derivation-view-and-rebuild.md knowledge/architecture/consistency-and-failure-model.md; then exit 1; else echo STATE_MODEL_CLEAN; fi
  EXPECT: /OKF 0\.2 VALID/ and /STATE_MODEL_CLEAN/
  EVIDENCE: Four passes completed: full implementation; expert ownership/Common/rebuild reread; defect hunt for erasure, exit, unknown commit, gaps and external delivery; and cross-link/terminology polish. The exact check returned `OKF 0.2 VALID` and `STATE_MODEL_CLEAN`; a whitespace scan returned `NO_TRAILING_WHITESPACE`.
