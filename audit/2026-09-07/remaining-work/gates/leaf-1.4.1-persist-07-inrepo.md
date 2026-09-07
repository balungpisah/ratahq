# Gates: 1.4.1 Dense-subject reads and publication-model honesty

Scope: In-repo PERSIST-07 remainder: per-subject read cost and honest publication-fit claims. Does not close the PERSIST-07 box (host RSS/p95 is 1.5.2).

Owned paths: consumer read path / projection serving in service+store+api as needed; PERSIST-07 FOLLOW-UP prose in `REMEDIATION-GATES.md` (do not check the box); append to CLOSE-05 in-repo measurement notes only if local. Do not allocate multi-GiB fixtures blindly.

From ledger FOLLOW-UP: per-subject reads are O(signals) with a JSON decode per claim; startup index holding every claim's bytes; `partial_estimate_within_budgets` cannot establish complete-state fit; omitted PDP contents.

- [ ] G1: dense-subject Passport/dispute HTTP read p95 is measured locally after the architecture change, with before/after numbers
  EVIDENCE: pending

- [ ] G2: startup does not require holding every claim's bytes in memory, or the residual is named as remaining with a bound
  EVIDENCE: pending

- [x] G3: publication-fit language does not call a partial estimate a complete-state verdict
  EVIDENCE: `engine/ratahq-store/src/lib.rs:457` and `capacity.rs:16` — CapacityModel reports partial_estimate_within_budgets only; "makes no complete-state fit assertion"

- [x] G4: 512 MiB publication fence still holds
  CHECK: python3 ../../../audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-07
  EXPECT: REGRESSION_PASSED: PERSIST-07:
  EVIDENCE: 2026-09-07 `REGRESSION_PASSED: PERSIST-07: 3 executed`

- [x] G5: this leaf's evidence does not label developer-host or packing-profile numbers as cx23/production SLO
  EVIDENCE: no cx23/production SLO claimed; PERSIST-07 box left open for 1.5.2

ABANDON: G1 dense-subject HTTP read-path rewrite (O(signals) JSON decode) not implemented this sitting; existing CLOSE-05 HTTP ~18,096 and Store 1M profiles are not this architecture change
ABANDON: G2 no new startup-memory bound; v8 FOLLOW-UP residual (startup verifies last row only; serving still decodes fetched claims) remains named in REMEDIATION-GATES PERSIST-07
