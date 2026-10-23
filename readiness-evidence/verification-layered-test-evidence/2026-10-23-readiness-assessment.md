---
type: Verification Evidence
title: Readiness assessment — 2026-10-23 read-path and debt closure
description: Current local verification coverage and comparative runtime evidence, separate from the historical requirement-test map.
tags:
  - assurance
  - verification
  - testing
  - readiness-evidence
status: draft
normative_stability: proposed
mechanism_maturity: implemented
evidence_level: measured
---

# Readiness assessment — 2026-10-23

This assessment covers the Step 13a terminal-result read coalescer, fresh caller-local projection probes, PostgreSQL writer/serving isolation regression and Step 14 gate/reference cleanup. Its integration base is `b0ecc28c5a12bbd62f74e0a4fc6c8bc1480b82f3`, with the scoped changes committed together after verification. It is not a production deployment approval or an exhaustive proof of readiness.

The [historical requirement-test map](requirement-test-map.md) remains a dated record of its own source snapshot. Its original crate/test counts are not current. This document supplements rather than rewrites that record or replaces its complete bidirectional requirement mapping.

## Executed correctness and static evidence

The engine currently has **11 workspace member crates**, measured using `cargo metadata --locked --no-deps --format-version 1`. Counts below sum actual `test result` rows in the preserved layered gate log; they are not source-function counts.

| Executed scope | Test executables | Passed | Failed | Ignored |
| --- | ---: | ---: | ---: | ---: |
| Engine workspace, including real PostgreSQL suites | 40 | 1,342 | 0 | 0 |
| Representative oracle contract subset in the layered gate | 6 | 57 | 0 | 0 |

- `bash scripts/verify.sh` passed before the profiler gate addition: `ALL_PRODUCTION_DOCUMENTATION_GATES_OK`, `VERIFY_OK`. This included workspace/oracle formatting, Clippy, checking, Rustdoc and documentation gates.
- `CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none bash scripts/readiness/verification_layered.sh` passed: `PRODUCTION_CONSUMER_WORKSPACE_OK`, `VERIFICATION_LAYERED_OK`. PostgreSQL parity suites executed against disposable Docker PostgreSQL; they were not silently skipped.
- Expanded map integrity checked 315 named references: 288 live, 13 retired, and 14 successor references. Every live/successor name existed and every retired name was absent across current engine and oracle source/test directories. Name integrity does not independently establish semantic coverage of every requirement.
- New production-path regressions cover terminal fetch-failure sharing without follower retries, leader cancellation and recovery, follower cancellation, per-waiter authorization after revocation, publication separation, and fresh multi-scope caller probes. See [API concurrency tests](../../engine/ratahq-api/src/passport_concurrency.rs) and [persistence tests](../../engine/ratahq-service/src/persistence.rs).
- The [PostgreSQL isolation regression](../../engine/ratahq-store-postgres/tests/postgres_semantics.rs), `writes_and_readback_proceed_while_every_serving_connection_is_held_by_reads`, ran successfully. It proves writer-routed probes and snapshot write/readback progress while serving connections are blocked, and actively verifies that an ordinary projection cannot borrow writer capacity.
- The current release binary passed all seven live PostgreSQL smoke scenarios, including replay/restart checks and zero preflight refusal counts.

Raw local evidence directory: `/Users/laptopdp/.omp/step13a-recovery-20261022/closure.iznall/`. Existing files are `step14-layered.log`, `verification.log`, and `candidate-smoke.json`. These are retained local artifacts, not public CI downloads.

## Routine opt-in profiler coverage

[CI verification](../../.github/workflows/verification.yml) and the [local static gate](../../scripts/verify.sh) now compile `ratahq-service` library tests with `--cfg ratahq_write_path_profile`, `--release`, `--locked`, and `--no-run`. The local gate clears `CARGO_ENCODED_RUSTFLAGS` for this command so it cannot silently override the required cfg. Expensive profiling is not added to routine test execution.

The release opt-in compilation passed. The resulting executable also ran `service::write_path_profile::write_path_profile` with four filler tokens and four iterations: **one passed**, exercising actual initialization, typed-claim writes, sealing/decoding and checkpoint staging. This bounded smoke establishes operability, not performance significance.

After adding this coverage, `CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none bash scripts/verify.sh` passed again with `ALL_PRODUCTION_DOCUMENTATION_GATES_OK` and `VERIFY_OK`, including the new profiler compilation. Both changed workflow files parsed as YAML, both changed shell gates passed `sh -n`, and the new assessment/plan relative links resolved. Remote CI was not run.

## Comparative runtime evidence

**Completed: 56/56 trials complete and healthy; `ok: true`.** All 48,512 timed requests succeeded. Every trial passed admission-count, identical-replay, divergent-replay refusal and restart checks; all snapshot-preflight refusal counters were zero. In each slow-body trial, 520 headers-only POST sockets produced 32 pending writes and 488 expected overload refusals; all 64 timed reads succeeded. Those deliberate overload refusals are not hidden in the timed-request success count.

Protocol: four repetitions per variant per scenario, alternating AB/BA; 1,000 requests for ordinary scenarios, 64 reads for slow-body; 64 seed claims and 32 warmup reads per fresh PostgreSQL database; shared after-binary offline fixture, no retries, no concurrent builds. PostgreSQL was `postgres:18.6-alpine`. This uses the current widened slow-body deadlines, not the original unchanged fixture.

Values below are **medians of the four per-trial p99 values or goodput values**, not pooled-request p99. Arrows are baseline → candidate. Lower latency and higher goodput are better.

| Scenario / workers | Read p99 ms | Write p99 ms | Successful requests/s | Goodput change |
| --- | ---: | ---: | ---: | ---: |
| Read / 8 | 32.989 → 21.307 | — | 477.536 → 692.203 | +44.95% |
| Read / 32 | 93.580 → 23.607 | — | 513.057 → 1,751.509 | +241.39% |
| Write / 8 | — | 195.036 → 192.479 | 62.828 → 62.553 | -0.44% |
| Write / 32 | — | 623.458 → 606.857 | 62.790 → 61.438 | -2.15% |
| Mixed / 8 | 168.265 → 17.539 | 91.253 → 97.035 | 105.266 → 123.687 | +17.50% |
| Mixed / 32 | 607.157 → 15.151 | 316.031 → 296.312 | 102.855 → 128.443 | +24.88% |
| Slow-body / 32 | 88.593 → 32.102 | — | 389.676 → 970.476 | +149.05% |

**Trade-offs, not blanket parity:** mixed/8 write p99 increased 6.34%, and write-only goodput decreased at both concurrency levels. Candidate write/8 repetition 2 had p99 571.192 ms versus its paired baseline's 186.012 ms; it remains in the raw data and the four-repetition aggregation. Candidate mixed/8 repetition 4 had write p99 188.862 ms versus baseline 87.287 ms. No samples were discarded or retried. Four repetitions on one host do not establish whether small differences are stable effects or noise; no causal explanation or statistical equivalence is claimed. The read-path gains are measured here, but an all-workload no-regression claim is not supported.

### Reproducible identities

- Baseline SHA256: `1cd329e487e57fbb3dbfc44c41dcdcd31bea4dbfd3616b6da0991de9b098e59e`. Reconstructed original pre-13a executable with exact hash identity; its reconstruction ledger qualifies the binary build graph, not a complete byte-exact historical repository snapshot.
- Candidate SHA256: `c0b254937f45920138c12539cb0629cd5635d2351bb6e4ab5e996ff62cbc29cc`.
- Both builds: Rust/Cargo 1.97.1, macOS arm64, release/locked, `CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none`, without injected Rust flags.
- Harness SHA256: `fcbf97fdcca7cb8c4d890426659c8f0cbabeb1c0ff34b9244e712f90fcc9169d`.
- PostgreSQL image ID: `sha256:77f585114c32fbca283dc835b0596f4e52b51b4c6662d7810b2f4084f60a1873`.
- Raw campaign: `debt-ab-acceptance.json` in the local evidence directory above; SHA256 `3e27aa3f6f91886cd6c494294e0d5b42df7e2ea89671b3c124bee943a1303069`. All per-request samples, per-trial metrics, correctness checks and diagnostics are retained there.

## Applicability and limits

Local macOS/arm64 host, synthetic fixtures, disposable PostgreSQL and direct loopback HTTP. No TLS/edge/deployment environment is measured. These checks do not establish production capacity, cross-host reproducibility, statistical equivalence or complete requirement coverage. The user authorized local integration only: no new remote CI run, push or deployment is included. Conditional Step 13b token/JTI extraction remains untriggered, not an unfinished promised feature.
