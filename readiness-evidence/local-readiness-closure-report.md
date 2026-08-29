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
    cargo roots, versioned check-and-guide bootstrap, locked dependency graphs, stdlib-only
    Python verified across 28 scripts, versioned evidence object with ten recorded
    limitations); gate: `scripts/readiness/clean_environment_setup.sh`,
    negative-controlled (a stale lock and a hidden Python dependency each make it
    refuse).
  Both gates are wired into the aggregate runner `scripts/test_readiness_gates.sh`.
- **Remaining 38 rows stay `documented`, each with its blocking dependency named** in
  `readiness-evidence/row-dispositions-draft.md` (one section per row, checklist order,
  with partial-evidence pointers into the repository and a concrete first local step).
  Category counts: real deployment 14, implementation stage pending 13, external party 7,
  governance decision 4.
- **Disposition-closeable rows (4), pending operator approval:** rows for propagation and
  rating enablement, import/export, API and webhook health, and dependency/provider exit
  could each be closed by an owner-approved applicability disposition today, because their
  Exception fields already contemplate the current state (no propagation or rating offered,
  no import/export journey, no webhooks, no external service provider). Recording such an
  exception requires the accountable owner's approval with expiry and re-review trigger;
  this report does not self-approve any of them.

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
2. **Implementation stage pending (13 rows).** The platform modules these rows contract
   (tenant registry, identity lifecycle, the selected authentication stack, authorization
   engine, full ledger/graph/projection runtime, application API and event contract,
   developer sandbox, import/export, audit accountability, migrations, supply-chain
   pipeline) are documented contracts without implementations. Scheduling those builds is
   a program decision; the engine workspace implements the Level-A algorithm slice only.
3. **External party (7 rows).** Independent security review and penetration testing,
   qualified counsel, real key-custody separation, staffed operations and support, real
   community/issuer mandates, real audience for localization.
4. **Governance decision (4 rows).** Charter ratification and constituted bodies, the
   commercial model, and the propagation/rating enablement decision — the last is written
   into the engine itself: no propagation rule ships until an operator accepts bounded
   attributable insider injection in writing.

## Standing deviations worth naming

- The operator API's single static bearer token is a live deviation from the admin-access
  row's contract (standing shared privilege); it is documented in the crate as interim,
  localhost-only, and to be replaced by the selected authentication stack before any
  non-local deployment.
- The Postgres semantic suite is database-gated: without `RATAHQ_TEST_DATABASE_URL` it
  passes as skips, and the verification gate says so in its output. A real-database run
  (PostgreSQL 18.1 in a throwaway container, 7/7) was captured again on 2026-08-30 at this
  report's baseline and is recorded in `PLAN.md`; a machine without Docker re-verifies
  only the in-memory reference.

## Re-establishing this report

```
bash scripts/test_readiness_gates.sh      # row gates for the two advanced rows
python3 scripts/check_production_readiness.py knowledge --check checklist
bash scripts/test_all_gates.sh            # full historical aggregate
```
