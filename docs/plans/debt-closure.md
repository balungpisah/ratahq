# Residual debt closure

User authorized paying the four named debts and selected **Commit locally**. Scope: reviewed Step 13/14 changes plus fresh comparative measurements, routine profiler compile coverage and a new dated readiness assessment. No push, new branch, deployment or rewrite of historical evidence. Step 13b remains conditional.

## Execution and acceptance

1. Add the opt-in profiler's release test compilation to both CI and the local static gate. Compile it locally before starting measurement; do not run builds during the benchmark.
2. Run the existing 56-trial A/B protocol (1,000 requests, 4 repetitions, read/write/mix at 8/32 workers, slow-body at32, AB/BA order) using the preserved original baseline and current rebuilt candidate. Retain raw results and hashes. Report actual latency/goodput differences, including regressions; correctness success is not performance parity. The widened slow-body deadlines are part of the current protocol.
3. Publish a new dated readiness assessment alongside, not over, the historical requirement-test map. Describe measured coverage and limitations; do not copy historical counts as current.
4. Verify changed gates/docs, inspect the integration diff for unexpected changes and secrets, and commit only the scoped files locally. Record the commit and any remaining limitations in the final response.

The parent owns edits, runtime resources and integration. Prior focused reviewers already accepted the Step 13 runtime fixes and corrected pool-isolation test. Current changes beyond that reviewed baseline are gate/documentation changes. Candidate SHA256 before campaign: `c0b254937f45920138c12539cb0629cd5635d2351bb6e4ab5e996ff62cbc29cc`; preserved baseline SHA256: `1cd329e487e57fbb3dbfc44c41dcdcd31bea4dbfd3616b6da0991de9b098e59e`.

## Status

All execution acceptance gates passed. Local integration is represented by the commit containing this report; its exact identity is supplied in the delivery response. The earlier phase reports record their then-uncommitted state, not the integration status after this closure.

| Named debt | Acceptance evidence |
| --- | --- |
| Outstanding integration | Reviewed Step 13/14 runtime, regression, workflow and reference changes included in the scoped local commit; no push or deployment |
| Fresh performance evidence | 56 complete, healthy A/B trials; all 48,512 timed requests succeeded; replay/restart and snapshot-preflight checks passed |
| Profiler configuration drift | CI and local gate compile the real opt-in release tests; compilation passed; bounded profiler smoke passed |
| Dated readiness evidence | [New assessment](../../readiness-evidence/verification-layered-test-evidence/2026-10-23-readiness-assessment.md) records current counts, exact binary/evidence identities, measured trade-offs and limits without rewriting the historical map |

Final combined `scripts/verify.sh` passed after the profiler addition, including static checks, Rustdoc, documentation gates and the full oracle release suite. Workflow YAML, shell syntax and relative documentation links were also checked. Prior full layered execution remains valid: 1,342 engine tests and 57 representative oracle tests passed with real PostgreSQL.

The campaign supports strong read-path improvement, not blanket performance parity. Mixed/8 write p99 rose 6.34%; write-only goodput fell 0.44% at 8 workers and 2.15% at 32. The assessment retains outliers and all samples; no retries or exclusions were used. These are disclosed measurement results, not silently waived no-regression requirements. No global debt-free, remote-CI, deployment-readiness or production-capacity claim is made.
