# Governance and readiness

RataHQ's readiness claims are evidence-backed, not self-asserted. Three
layers, oldest to newest:

## Records (append-only, dated)

- [`gates/`](../gates/) — dated readiness ledgers: the root `gates/*.md`
  files are machine-marked `historical: true` and excluded from current
  readiness, while subdirectory phase ledgers record evidence and may keep
  deferred release-boundary boxes open.
- [`audit/`](../audit/README.md) — dated audits and operational records with
  their own PLAN/GATES/evidence files: [`2026-09-05`](../audit/2026-09-05/)
  independent audit and remediation (closed 2026-09-08),
  [`2026-09-07`](../audit/2026-09-07/) remaining-work dispatch and the
  deployment-drift incident, [`2026-09-08`](../audit/2026-09-08/) CLOSE-04
  independent review, [`2026-09-24`](../audit/2026-09-24/) concurrency
  measurements, [`2026-09-28`](../audit/2026-09-28/) browser and system
  sweeps, [`2026-09-29`](../audit/2026-09-29/) deployment and resweep —
  current open findings live in the newest records.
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
explicitly not claimed. Its evidence expired on 2026-12-22, so a release
(`--require-admitted`) is refused until it is renewed on the real host.
Development gates check the packet as of its own `updated_at` and only report
the lapse.

## The gate system

`GATES.md` defines the ledger format;
[`check_gate_wiring.py`](../scripts/check_gate_wiring.py) enforces
non-circular wiring; `scripts/test_all_gates.sh` runs the aggregate. Gates
answer "was this claimed property checked, when, by what" — not "is the code
good".

## Trust parameter governance and offline analysis

Live trust opinions serve RataHQ's built-in defaults (`ratahq-trust-defaults/1`) unless a tenant's
continuity governor signs an explicit per-context release override (`ratahq-trust-release/1`).
Before proposing or signing parameter changes, operators and governors can run offline analysis
with `ratahq-cli`:

- `ratahq-cli trust-health` — inspect trust-graph diagnostics, abstention rates, and structural health.
- `ratahq-cli trust-simulate` — evaluate candidate parameter sets offline against recorded evidence.
- `ratahq-cli trust-shadow-diff` — compare baseline and candidate trust opinions before release.

See [LLM parameter advisor](llm-parameter-advisor.md) for the offline analysis workflow and
scheduled LLM-assisted review discipline.

## Contributing and security policy

[`CONTRIBUTING.md`](../CONTRIBUTING.md) — external code contributions are not
accepted yet; bug reports and contract observations are welcome.
[`SECURITY.md`](../SECURITY.md) — private advisory reporting path and scope.
