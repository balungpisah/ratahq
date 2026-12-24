# Audit records

Dated evidence trees. Each stays frozen after its campaign closes — the booking below says what
each tree is and what it does **not** mean for current work. For what is open today, read the
newest record, not the oldest checklist.

The scripts in these trees show how the evidence was made on that date. They are not maintained,
and most need the code of that date. Five helpers of `2026-09-05/` are deleted.
`verify_audit.py`, `probe_t06_workspace_gates.py` and `probe_workspace_waiver.py` could no longer
run. `check_regression.py` and its test could still run engine tests, but not those of the research
workspace, which is gone. Commit `e2f0662` on `main` still has them.

| Tree | Campaign | Status |
| --- | --- | --- |
| [`2026-09-05/`](2026-09-05/) | Independent whole-codebase audit and its 72-ticket remediation handoff | Audit delivered; **remediation CLOSED 2026-09-08** — [`REMEDIATION-GATES.md`](2026-09-05/REMEDIATION-GATES.md) is a fully checked historical ledger |
| [`2026-09-07/`](2026-09-07/) | Dispatch that closed the leftover remediation tickets; deployment-drift incident record | Closed; `remaining-work/` child boxes were not re-booked after closure — the incident lesson behind the root README deploy checks stands |
| [`2026-09-08/`](2026-09-08/) | CLOSE-04 independent numerical review (Muse Code) and persist-07 measurements | Closed |
| [`2026-09-24/`](2026-09-24/) | Concurrency lane and option-A measurements; consumer-review remediation record | Closed measurements |
| [`2026-09-28/`](2026-09-28/) | Browser sweep, browser remediation (integration gates all checked) and system sweep | Closed campaigns |
| [`2026-09-29/`](2026-09-29/) | Development-host deployment of `53feb67`, the `28a3ad9` shell redeploy, and the live browser resweep | Superseded by [`2026-10-19-browser-sweep/FINDINGS.md`](2026-10-19-browser-sweep/FINDINGS.md): R02, R04, R05, and R06 were verified fixed in the 2026-10-19 sweep; remaining UX/discoverability items tracked under the newer sweep |
| [`2026-09-30/codebase-sweep/`](2026-09-30/codebase-sweep/) | Codebase correctness sweep and repository remediation | **Closed S01 (P1) and S02 (P2)** — [`REMEDIATION.md`](2026-09-30/codebase-sweep/REMEDIATION.md); 1,500 Rust tests, real PostgreSQL/process checks, strict Clippy/formatting, Python, Elixir, and documentation gates passed |
| [`2026-10-19-browser-sweep/`](2026-10-19-browser-sweep/) | End-to-end QA browser sweep across `/`, `/join`, `/consumer`, `/workbench`, and `/operator` | [`FINDINGS.md`](2026-10-19-browser-sweep/FINDINGS.md) — verified prior R02/R04/R05/R06 fixed; recorded F1–F3 (P2) and F4–F5 (P3) |
| [`2026-10-24-crypto-bigint-public-verification.md`](2026-10-24-crypto-bigint-public-verification.md) | `RUSTSEC-2026-0387` (`crypto-bigint` 0.5.5 via `openidconnect` 4.0.1) exposure review and pinned dependency graph | Narrowly scoped non-exploitability exception for public ECDSA ID-token signature verification only; guarded by `scripts/security/check_crypto_bigint_exposure.py` |

Older readiness ledgers live in [`gates/`](../gates/) — the root `gates/*.md` files are
machine-marked `historical: true` and excluded from current readiness; the subdirectories are
dated phase ledgers. Release-boundary items that remain intentionally deferred are the open
boxes in `GATES.md` and the `gates/` phase trees (held-out execution, production ceremony, and
the restore drill under `gates/production-consumer-v1/`). Current production-admission claims
bind to [`operations/production-admission/evidence.json`](../operations/production-admission/evidence.json),
not to any file in this directory.
