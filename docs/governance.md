# Governance and readiness

RataHQ's readiness claims are evidence-backed, not self-asserted. Three
layers, oldest to newest:

## Records (append-only, dated)

- [`gates/`](../gates/) — historical readiness ledgers, machine-marked.
  Frozen; excluded from current readiness.
- [`audit/`](../audit/) — dated audits ([`2026-09-05`](../audit/2026-09-05/)
  independent audit, [`2026-09-07`](../audit/2026-09-07/) remaining-work)
  with their own PLAN/GATES/evidence files.
- [`readiness-evidence/`](../readiness-evidence/) — recorded check outputs
  backing readiness claims.
- [`docs/records/`](records/index.md) — frozen project decision records: the
  contextual-passport v2 phase decisions, the internal social-release
  contract, consumer-boundary findings.
- Root [`PLAN.md`](../PLAN.md) and [`GATES.md`](../GATES.md) — the OKF 0.2
  conceptual-foundation plan and its gate ledger. Still wired into
  `scripts/` checkers; historical as product state.

## Current evidence

[`operations/production-admission/evidence.json`](../operations/production-admission/evidence.json)
binds 22 controls to artifact digests, candidate commit, image digest, and
environment. The validator
([`check_evidence_packet.py`](../scripts/production-admission/check_evidence_packet.py))
refuses schema-only or unsupported admissions; the v0.1.1 packet validates
as `ADMITTED` under the owner-delegated AI profile — external independence
explicitly not claimed.

## The gate system

`GATES.md` defines the ledger format;
[`check_gate_wiring.py`](../scripts/check_gate_wiring.py) enforces
non-circular wiring; `scripts/test_all_gates.sh` runs the aggregate. Gates
answer "was this claimed property checked, when, by what" — not "is the code
good".

## Contributing and security policy

[`CONTRIBUTING.md`](../CONTRIBUTING.md) — external code contributions are not
accepted yet; bug reports and contract observations are welcome.
[`SECURITY.md`](../SECURITY.md) — private advisory reporting path and scope.
