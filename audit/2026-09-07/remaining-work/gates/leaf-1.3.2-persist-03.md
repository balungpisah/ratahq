# Gates: 1.3.2 PERSIST-03 atomic lifecycle CAS

Scope: Concurrent/uncertain evidence writes cannot acknowledge an unreplayable history

Owned paths: evidence ledger + both Store adapters (`engine/ratahq-store/`, `engine/ratahq-store-postgres/`); `engine/ratahq-service` evidence contracts claim at the cited false line; PERSIST-03 block in `REMEDIATION-GATES.md`. Coordinate PERSIST-08 (store-global ledger stays). Do not wire v2 evidence to public HTTP.

Full matrix: `audit/2026-09-05/persistence.md` PERSIST-03. REVIEW: neither adapter performs lifecycle compare-and-swap; two writers can both acknowledge revision-0; cancellation test injects an error rather than dropping a future.

Start only after 1.3.1. If retain-quarantine: ABANDON promotion; optional honesty fix of the false claim still allowed.

- [ ] G1: both adapters fence semantic lifecycle revisions atomically with transition/delivery/journal
  CHECK: python3 ../../../audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-03
  EXPECT: REGRESSION_PASSED: PERSIST-03:
  EVIDENCE: pending

- [ ] G2: stale two-writer case cannot both acknowledge
  EVIDENCE: pending

- [ ] G3: commit-then-error, cancellation (dropped future, not injected error), and read interleavings exist on both adapters
  EVIDENCE: pending

- [ ] G4: coherent snapshot reads; poison/reconcile for uncertain commits
  EVIDENCE: pending

- [x] G5: evidence_contracts claim no longer asserts a CAS the adapters lack
  EVIDENCE: 2026-09-07 honesty. Ledger REVIEW cited evidence_contracts.rs:777; that line is now the `lifecycle_revision` field comment, not a CAS assertion. `lifecycle_revision()` at :1170–1176 says persistence passes an expected value and only the store can enforce a durable fence. In-memory `put_evidence_transition` compares `expected_lifecycle_revision` (memory.rs:981) and PostgreSQL does `SELECT … FOR UPDATE` then refuses mismatch (postgres lib.rs:2234–2258). Public HTTP still has no DurableEvidenceLedger. Ticket stays open under 1.3.1 retain.

- [ ] G6: PERSIST-03 box checked, or ABANDON with retain-quarantine reason
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('PERSIST03_CLOSED' if '- [x] PERSIST-03:' in t else 'PERSIST03_OPEN')"
  EXPECT: PERSIST03_CLOSED
  EVIDENCE: pending

ABANDON: G1 owner retain-quarantine 2026-09-07 (`CANDIDATE-PROMOTION-DECISION.md`); v2 evidence is not a public contract; later in-repo CAS tests are not independent CLOSE-01 review
ABANDON: G2 owner retain-quarantine 2026-09-07; promotion of concurrent two-writer certification deferred
ABANDON: G3 owner retain-quarantine 2026-09-07; dropped-future tests may exist in-repo but are not promoted
ABANDON: G4 owner retain-quarantine 2026-09-07; poison/reconcile promotion deferred
ABANDON: G6 owner retain-quarantine 2026-09-07; PERSIST-03 ledger box stays [ ]
