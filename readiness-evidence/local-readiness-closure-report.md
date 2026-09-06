# Local readiness closure report

Date: 2026-08-30. Baseline: `main` at the commit this report is committed in.

This report closes the local readiness gap for the 40-row production-readiness ledger
(`knowledge/operations/production-readiness-checklist.md`) under the goal: bring every row
to the highest lifecycle state that local evidence can honestly support, and leave no row
unexplained. It is a closure of the LOCAL gap only. **RataHQ is not production-ready**, and
`production-validated` is out of scope by definition: nothing is deployed.

## Outcome summary

- **Advanced to `implemented` (2 rows):**
  - *Verification / layered test evidence* — evidence:
    `readiness-evidence/verification-layered-test-evidence/` (a 21-section
    requirement→threat→test map naming 301 unique test functions across 320 test
    instances, every name verified to exist in the source tree, plus a versioned evidence
    object declaring the absent layers — property-based, deployed-system E2E, systematic
    mutation testing — explicitly); gate: `scripts/readiness/verification_layered.sh`,
    negative-controlled (a fabricated test name makes it refuse).
  - *Delivery / clean-environment developer setup* — evidence:
    `readiness-evidence/clean-environment-developer-setup/` (Rust 1.97.1 pinned at both
    cargo roots, versioned check-and-guide bootstrap, locked dependency graphs, declared Python
    packages in scripts/requirements.txt verified across gate scripts, versioned evidence object with ten recorded
    limitations); gate: `scripts/readiness/clean_environment_setup.sh`,
    negative-controlled (a stale lock and a hidden Python dependency each make it
    refuse).
  Both gates are wired into the aggregate runner `scripts/test_readiness_gates.sh`.
- **Remaining 38 rows stay `documented`, each with its blocking dependency named** in
  `readiness-evidence/row-dispositions-draft.md` (one section per row, checklist order,
  with partial-evidence pointers into the repository and a concrete first local step).
  Category counts after the 2026-08-30 approvals and the same-date reclassification of rows
  9, 10 and 11: excepted 4, real deployment 12, implementation stage pending 9, external
  party 10, governance decision 3 (the propagation decision is made; charter and commercial
  model remain).
- **Excepted (4 rows, operator-approved 2026-08-30, expiry 2027-08-30 or capability
  launch):** propagation and rating enablement, import/export, API and webhook health, and
  dependency/provider exit each carry an owner-approved applicability exception recorded in
  the checklist's Exception column. The propagation exception rests on the operator's
  decision of the same date to retain direct evidence/no propagation, now recorded in the
  algorithm register.

## What "advanced" means here

Per the ledger's completion semantics, `implemented` claims only that the row's contract
exists in code or reviewed configuration with local verification bound to exact artifacts.
Neither advanced row claims `integrated` beyond what its evidence object states, and both
evidence objects record `reviewer: pending independent review` — author and owner are the
same person, which the ledger's separation rules make a boundary for any higher state.

## What still blocks everything else

The four blocker categories, with the full row-by-row detail in the dispositions file:

1. **Real deployment (14 rows).** SLOs, canaries, quotas, cost guardrails, backup and
   regional rehearsal, incident response, access recertification, retirement: their
   required evidence is production or staged infrastructure observation that does not
   exist and cannot be simulated honestly.
2. **Implementation stage pending (10 rows).** The platform modules these rows contract
   (tenant registry, full ledger/graph/projection runtime, application API and event
   contract, developer sandbox, import/export, audit accountability, migrations,
   supply-chain pipeline) are documented contracts without implementations. Scheduling
   those builds is a program decision.
   Three rows left this category on 2026-08-30: identity lifecycle (row 9), authentication
   and sessions (row 10) and authorization and policy (row 11). Their modules are built —
   `engine/ratahq-identity`, `engine/ratahq-authn`, `engine/ratahq-authz` — and
   `engine/ratahq-service`, the owning service, now holds the single authoritative state,
   the constitutional bootstrap and every signing key, which is what those three crates
   documented that a library could not hold for itself. **None of the three rows advanced.**
   They remain `documented`: what blocks them moved from code to independent review, a real
   identity provider, and a second accountable person.
3. **External party (10 rows).** Independent security review and penetration testing,
   qualified counsel, real key-custody separation, staffed operations and support, real
   community/issuer mandates, real audience for localization, plus the three rows
   reclassified above: an independent identity adjudicator, a real identity provider to
   verify a provider protocol against, and independent review of the authorization engine.
4. **Governance decision (4 rows).** Charter ratification and constituted bodies, the
   commercial model, and the propagation/rating enablement decision — the last is written
   into the engine itself: no propagation rule ships until an operator accepts bounded
   attributable insider injection in writing.

## Standing deviations worth naming

- The operator API's single static bearer token is a live deviation from the admin-access
  row's contract (standing shared privilege); it is documented in the crate as interim,
  localhost-only, and to be replaced by the selected authentication stack before any
  non-local deployment.
- The owning service holds real ed25519 signing keys in its own process memory. There is no
  hardware security module, no key management service, no rotation ceremony, and no
  separation between the party that runs the service and the party that holds the keys. This
  is a deliberate, documented floor (`engine/ratahq-service/src/lib.rs`), not an oversight,
  and it is why row 17 (cryptographic custody) is unaffected by the service's existence.
- The historical Postgres semantic capture skipped without `RATAHQ_TEST_DATABASE_URL` and
  remains non-evidence. The current suite fails closed when the URL is absent; the verification
  gate now provisions disposable Docker PostgreSQL and executes the whole workspace. A machine
  without Docker therefore fails this row gate rather than reporting partial verification as
  green.

## Re-establishing this report

```
bash scripts/test_readiness_gates.sh      # row gates for the two advanced rows
python3 scripts/check_production_readiness.py knowledge --check checklist
bash scripts/test_all_gates.sh            # full historical aggregate
```
