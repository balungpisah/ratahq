# Debt follow-up comparison protocol — 2026-10-24

Recorded before examining new timing measurements. Historical evidence remains unchanged.

## Sources and conditions

- Repository integration base: `0f7d515eb409e4a2d9e65e7c8e0851e038261d6d`; runtime candidate: `f2ebef51e5e60448e9e1cbffc7e1fc3b4a1f2b97`.
- Baseline: portable bundle's reconstructed production build graph, after external archive, all 264 payload and all 13 production-source checksum checks. Its qualification is binary provenance on the original host, not a complete historical tree or test suite.
- Original raw campaign SHA256: `3e27aa3f6f91886cd6c494294e0d5b42df7e2ea89671b3c124bee943a1303069`. Its before/after identities must match the published assessment.
- New baseline and candidate: separate source/output directories; Rust/Cargo 1.97.1, Linux x86_64, release, locked, `CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none`, no injected Rust flags. Record destination binary hashes; macOS executables are not runnable here.
- Use the candidate's unchanged benchmark harness and shared after-binary offline fixture. PostgreSQL 18.6 Alpine, fresh database per trial, 64 seed claims, 32 warmup reads; loopback HTTP without retries.
- Eight repetitions per variant for read/write/mix at 8 and 32 workers and slow-body at 32: 112 trials. Ordinary trials have 1,000 timed requests; slow-body trials have 64 timed reads and the existing widened deadlines. Alternating AB/BA within each scenario, as implemented by the harness.
- Finish builds and heavy checks before timing; run no competing builds, tests or application workloads during measurement. Retain failed/incomplete attempts and report their cause. Do not retry individual trials, remove outliers, or combine host timings into one campaign.

## Acceptance and interpretation

1. Correctness is mandatory: every trial complete/healthy; every ordinary timed request HTTP 200; exact admission counts, byte-identical replay, divergent replay refusal and restart checks; zero snapshot-preflight refusals. Slow-body expected overload refusals are reported separately.
2. Report every scenario's median per-trial p99 and goodput, every paired repetition and maximum p99. These are not pooled-request percentiles. Report regressions even when below the practical thresholds below.
3. Practical investigation thresholds: write-only goodput more than 3% lower, mixed/8 write p99 more than 5% higher. A threshold is an investigation trigger, not a correctness waiver or statistical equivalence claim.
4. Assess repeatability using per-pair ratios and a two-sided exact sign test against the threshold (trial pairs are the sampling unit). Require p < 0.05 for a repeatable directional threshold breach; report all signs/p-values for the three primary concerns, without post-hoc scenario selection. Eight consistently worsening pairs can establish repeatability; fewer may remain inconclusive. Shared-host dependence still limits inference.
5. Read-path gains must remain visible: report read and mixed read p99 and goodput; investigate any median loss against baseline. No runtime optimization is accepted solely on compilation or by weakening authorization, replay, publication, persistence, or pool isolation.
6. A demonstrated regression requires causal investigation before a runtime change. Retain behavioral regression coverage for any discovered bug; rerun the changed runtime under these conditions if it is modified.
7. If the original outliers do not reproduce here, say so only for this Linux campaign. A changed platform cannot identify their original cause or prove macOS equivalence. No claim that the original write concern is fixed without causal evidence.

## Delivery boundaries

Local commits are authorized. Publication requires separate permission for pushing the scoped branch and opening a PR; merging and deployment require separate permission. Inspect actual remote runs, their jobs and failures. A queued/cancelled run or a successful CI alarm is not successful verification.

Readiness accounting separates local correctness, remote CI, deployed-environment verification and production capacity. Validate available deployment configuration non-destructively; do not run clean-cut resets, invent provisioning values, access live hosts or mutate shared environments. Record missing target, credentials, signed image and candidate-bound admission evidence explicitly.
