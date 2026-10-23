# Step 14 — cleanup and final integration

Execution authorized by the user's “proceed”. Preserve the existing uncommitted Step 13 fixes. No commits, branches, deployments, or deletion/rewrite of historical evidence or recovered baseline artifacts. Step 13b remains conditional, not part of cleanup.

## Scope and owners

| Outcome | Owner | Acceptance | Status |
|---|---|---|---|
| Reconcile live gate/source pins | GateCleanup scout; parent decides/edits | Distinguish obsolete implementation pins from contract/integrity/history checks | Complete |
| Reconcile current references and diagnostic scaffolds | ScaffoldCleanup scout; parent decides/edits | Remove only confirmed obsolete scaffolds; preserve maintained tooling | Complete |
| Bounded cleanup | Parent | No behavioral or format changes; affected consumers migrated | Complete |
| Final static/documentation verification | Parent | `bash scripts/verify.sh` succeeds after changes | Passed |
| Performance disposition | Parent | Explicit fresh-campaign decision, no historical results attributed to current binary | Recorded below |
| Closure report | Parent | Every finding disposition and exercised evidence recorded | Complete |

Native scout workers are read-only and share the checkout. Parent owns edits and all runtime verification; no merge transfer or child delegation. Investigations are independent; edits depend on verified findings, and final acceptance depends on affected gates. The initial targeted obsolete-symbol search returned no matches in scripts, CI, current architecture/operations documentation and service source.

Existing Step 13 evidence is in `read-path-closure.md`: full service tests, API library tests, PostgreSQL pool isolation, Clippy, formatting, rebuilt release and seven-case live PostgreSQL smoke passed. Do not rerun those solely to reproduce known success; rerun when cleanup affects the corresponding behavior. The full static/documentation entrypoint is now being exercised for final integration.

## Reconciled findings and decisions

- Corrected stale `authn, authz` crate-list references in `docs/index.md` and `AGENTS.md`; current workload authentication belongs to the service.
- Replaced the hand-maintained source-directory list in `scripts/readiness/verification_layered.sh` with discovery of existing `engine/*/src` and `engine/*/tests` trees plus the oracle. The old list omitted service, identity, tenancy, contract and consumer-client code, weakening retired-name enforcement. The parser and every map obligation remain unchanged.
- Rejected deletion of `gates/wave1-boundary-hardening/GATES.md`: although no longer executable against removed crates, it is preserved gate evidence. Git history is not permission to delete an append-only record.
- Preserved `readiness-evidence/verification-layered-test-evidence/requirement-test-map.md` as dated evidence. Its historical counts and paths are not rewritten into a claim about today's workspace; the live gate checks named-test integrity.
- Retained `write_path_profile`, its shared fixtures, the concurrency benchmark and the acceptance workflow. They have real profiling/reproduction/CI consumers; no removable Step 13 diagnostic scaffold was established.
- Performance decision: no fresh 56-trial campaign is required for this documentation/gate-only cleanup. Step 13's changed runtime has local correctness and live-smoke proof, not renewed comparative-performance acceptance. A fresh A/B campaign is required before claiming the old latency results apply to the new binary. Keep the workflow and baseline available for that purpose; do not silently treat historical CI success as new evidence.

The two read-only investigators were `GateCleanup` and `ScaffoldCleanup`. Parent verified mutation candidates directly and rejected recommendations conflicting with evidence-preservation rules. No runtime source was changed by Step 14.

## Final acceptance — 2026-10-23

Step 14 is complete within its authorized cleanup/integration scope. Changes remain uncommitted.

| Executed gate | Observed result |
|---|---|
| `bash scripts/verify.sh` | `ALL_PRODUCTION_DOCUMENTATION_GATES_OK`, `VERIFY_OK`; workspace/oracle formatting, Clippy, checking, Rustdoc and documentation gates passed |
| `CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none bash scripts/readiness/verification_layered.sh` | `PRODUCTION_CONSUMER_WORKSPACE_OK`, `VERIFICATION_LAYERED_OK`; engine workspace tests with real disposable PostgreSQL, six oracle contract suites and expanded map integrity passed |
| `sh -n scripts/readiness/verification_layered.sh` | Passed |

The map gate checked 315 named functions: 288 live, 13 retired, and remaining successor references. Every live/successor name exists; every retired name is absent across the expanded source trees. Layered gate output is preserved at `/Users/laptopdp/.omp/step13a-recovery-20261022/closure.iznall/step14-layered.log`.

Step 14 adds only three cleanup changes beyond its report: current crate names in `AGENTS.md` and `docs/index.md`, and complete source-tree coverage in the layered-readiness script. Step 13's runtime fixes and their recorded seven-case release smoke remain intact. No temporary runtime scaffold was proven obsolete, so none was deleted merely to make cleanup look larger.

Overall: Steps 1–12 and 13a are implemented; the latest 13a fixes and Step 14 are locally verified and ready for review/integration. Conditional 13b is not triggered. No commit, push, deployment, or renewed comparative-performance sign-off is implied.
