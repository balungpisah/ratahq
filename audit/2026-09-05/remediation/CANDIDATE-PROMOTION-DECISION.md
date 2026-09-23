# Candidate promotion decision (leaf 1.3.1)

Date: 2026-09-07.

Accountable owner role: operator of this RataHQ repository (Hetzner project
`sabrang-infrastructure`, this sitting).

Instruction recorded: 2026-09-07 owner direction to close remaining ledger opens
honestly, and not to promote quarantined MATH / PERSIST-03 / Phase 4/5 / v2
evidence to a public contract without this written file. RataHQ owns the
consumer contract; other platforms map into it.

Tested revision at decision: `ce3b9d9579a5d4b087d2f7f5de0c6d45585cb8e9`
(`ce3b9d9` — platform-agnostic public examples). Later honesty notes in this
sitting do not change the disposition.

This file is the 1.3.1 retain-or-promote decision. It is **not** RESEARCH-08
model certification, **not** CLOSE-04 independent numerical review, and **not**
the CLOSE-07 owner release signature.

## Disposition

**RETAIN quarantine** for each named surface. Do not promote.

| Surface | Disposition | Enforcement that remains |
| --- | --- | --- |
| Phase 4/5 reliability derivation | retain | Public consumer path emits `ContextualAbstentionReason::PropagationNotAuthorized`. Phase 5 `scripts/check_contextual_passport_v2_phase5.py` `check_production_invariants` still requires that branch. |
| DurableEvidenceLedger (v2 evidence) | retain | Not wired to public HTTP (`ratahq-api` consumer has no `DurableEvidenceLedger`). Store-global by PERSIST-08. PERSIST-03 ledger box stays open. |
| Room-moderation stewardship | retain | Numeric bonus stays zero while quarantined. MATH-09 box stays open. No production HTTP stewardship scores. |

## What this does not do

- Does not check MATH-02/03/04/05/06/09/10 or PERSIST-03 as production-safe.
- Does not treat green `REGRESSION_PASSED` lines as independent review.
- Does not authorize a schema/version/migration to expose these surfaces.
- Does not certify RESEARCH-08 model validity. That file remains a retain-quarantine
  decision, not empirical certification.
- Does not close CLOSE-01 or CLOSE-07. Those require an independent reviewer and
  the owner's ledger checkbox.

## In-quarantine honesty allowed after this file

- Keep `PropagationNotAuthorized` on the public path.
- Record uncertified candidate status on CLOSE-04.
- Correct stale claims (for example an evidence-contracts comment that asserted a
  store CAS the adapters lacked) without promoting the candidate.
- Leave PERSIST-07 open for named host/architecture residuals.

Promotion of any row in the table requires a new dated decision that replaces
this one, plus the schema/migration/refusal note leaf 1.3.1 G4 asked for before
implementation starts.

## Named residuals that block promotion

Recorded 2026-09-24 from an independent review of `57ff3b4`. Not fixed; tracked here so a
future promotion decision must clear them first.

- **EVIDENCE-UNBOUNDED-LIST** (DurableEvidenceLedger row). The PostgreSQL adapter's
  `list_evidence_records` and `list_evidence_transitions`
  (`engine/ratahq-store-postgres/src/lib.rs`) `fetch_all` the whole `evidence_records` /
  `evidence_transitions` tables, each row carrying up to 1 MiB of bytes, and
  `ratahq-service` (`evidence_persistence.rs`, `evidence_continuity.rs`) rebuilds from those
  complete lists. Memory and latency therefore grow with the entire store-global evidence
  history. It is candidate-only code with no public HTTP path today (see
  `audit/2026-09-05/runtime-test-challenge.md`, PERSIST-03–09). The serving pool's
  `statement_timeout` bounds each such read, so an oversized ledger fails closed rather than
  hanging, but that is a refusal, not a fix. Promotion needs paged or streamed reads with a
  stated capacity bound and a measurement at that bound.
