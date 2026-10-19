# Audit records

Dated evidence trees. Each stays frozen after its campaign closes — the booking below says what
each tree is and what it does **not** mean for current work. For what is open today, read the
newest record, not the oldest checklist.

| Tree | Campaign | Status |
| --- | --- | --- |
| [`2026-09-05/`](2026-09-05/) | Independent whole-codebase audit and its 72-ticket remediation handoff | Audit delivered; **remediation CLOSED 2026-09-08** — [`REMEDIATION-GATES.md`](2026-09-05/REMEDIATION-GATES.md) is a fully checked historical ledger |
| [`2026-09-07/`](2026-09-07/) | Dispatch that closed the leftover remediation tickets; deployment-drift incident record | Closed; `remaining-work/` child boxes were not re-booked after closure — the incident lesson behind the root README deploy checks stands |
| [`2026-09-08/`](2026-09-08/) | CLOSE-04 independent numerical review (Muse Code) and persist-07 measurements | Closed |
| [`2026-09-24/`](2026-09-24/) | Concurrency lane and option-A measurements; consumer-review remediation record | Closed measurements |
| [`2026-09-28/`](2026-09-28/) | Browser sweep, browser remediation (integration gates all checked) and system sweep | Closed campaigns |
| [`2026-09-29/`](2026-09-29/) | Development-host deployment of `53feb67`, the `28a3ad9` shell redeploy, and the live browser resweep | **Current open work**: [`browser-resweep/REPORT.md`](2026-09-29/browser-resweep/REPORT.md) — R01–R02 (P2) and R03–R06 (P3) are open findings |
| [`2026-09-30/codebase-sweep/`](2026-09-30/codebase-sweep/) | Codebase correctness sweep and repository remediation | **Closed S01 (P1) and S02 (P2)** — [`REMEDIATION.md`](2026-09-30/codebase-sweep/REMEDIATION.md); 1,500 Rust tests, real PostgreSQL/process checks, strict Clippy/formatting, Python, Elixir, and documentation gates passed |

Older readiness ledgers live in [`gates/`](../gates/) — the root `gates/*.md` files are
machine-marked `historical: true` and excluded from current readiness; the subdirectories are
dated phase ledgers. Release-boundary items that remain intentionally deferred are the open
boxes in `GATES.md` and the `gates/` phase trees (held-out execution, production ceremony, and
the restore drill under `gates/production-consumer-v1/`). Current production-admission claims
bind to [`operations/production-admission/evidence.json`](../operations/production-admission/evidence.json),
not to any file in this directory.
