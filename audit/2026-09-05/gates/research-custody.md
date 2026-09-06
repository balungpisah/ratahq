# Gates: research custody and replay audit

Scope: Read-only review of research control/artifact/authorization/replay source; no protected or held-out execution.

- [x] G1: Complete assigned implementation coverage and precise test coverage are recorded.
  EVIDENCE: coverage-research-custody.txt records full reads of 25 implementation files/15,496 lines and 14 matching contract-test files/4,726 lines; 39 files/20,222 lines total. Read-only Node ledger check verified every recorded path and current line count (exit 0, 39 files/20222 lines). No research tests executed.
- [x] G2: State transitions, artifact verification, file transactions and research authorization boundaries are reviewed.
  EVIDENCE: research-custody.md covers durable consumption, claimed operation lifetime, commit recovery, bounded artifact loading, v6 descriptor publication, historical replay, v5 quarantine, and external signer/executor limitations.
- [x] G3: Findings are source-grounded, scoped to their actual exposure, and carry concrete remediation/regression criteria.
  EVIDENCE: research-custody.md CUSTODY-01 through CUSTODY-03 each provide source locations, trigger/impact, experimental exposure, minimal repair and test-only future regression criteria; no application edits or PoCs.
- [x] G4: Final adversarial report pass resolves duplicates and records remaining external evidence limits.
  EVIDENCE: research-custody.md final pass distinguishes OS crash from process restart, delayed valid commit from invalid terminal authority, expiry-start gaps from final-publication bypass; known two-capability replay and v5 failclosed quarantine are not relabeled new bugs. Computation-leaf rational/malformed-input findings not duplicated. External services, fixture contents, test pass status and durability remain explicitly unverified. Gate checker --status reports ALL MET (4 met); git diff --check for the three assigned artifacts exits 0.
