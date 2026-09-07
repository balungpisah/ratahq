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

- [ ] G5: evidence_contracts claim no longer asserts a CAS the adapters lack
  EVIDENCE: pending

- [ ] G6: PERSIST-03 box checked, or ABANDON with retain-quarantine reason
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('PERSIST03_CLOSED' if '- [x] PERSIST-03:' in t else 'PERSIST03_OPEN')"
  EXPECT: PERSIST03_CLOSED
  EVIDENCE: pending

ABANDON: G1 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G2 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G3 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G4 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G5 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G6 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
