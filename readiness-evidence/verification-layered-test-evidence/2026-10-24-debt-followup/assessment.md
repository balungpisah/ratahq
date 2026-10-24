---
type: Verification Evidence
title: Remaining delivery and performance debts — 2026-10-24
status: draft
normative_stability: proposed
mechanism_maturity: implemented
evidence_level: measured
---

# Readiness assessment — 2026-10-24

The profiler flag mismatch and concrete remote-CI failure causes are corrected locally. **The write-performance concern remains unresolved.** New controlled Linux campaigns retain both gains and regressions; they do not establish a cause for the original macOS outliers or performance equivalence. No new publication, successful remote verification, deployment admission or production-capacity claim is made.

## Reconciled source and changes

The initially attached checkout was clean at `b0ecc28`. After the user's clarification, fetching and fast-forwarding origin/main brought in `f2ebef51e5e60448e9e1cbffc7e1fc3b4a1f2b97` and portable-evidence commit `0f7d515eb409e4a2d9e65e7c8e0851e038261d6d`. Main was checked again before delivery and still named `0f7d515`. The portable archive checksum, all 264 payload checksums, all 13 baseline production-source checksums, historical raw-campaign hash and recorded binary identities matched. The extracted macOS baseline executable also matches its published hash. The old measured macOS candidate executable was not reused on Linux.

Local code commits on `fix/debt-performance-followup`:

- `59974e3` — clear `CARGO_ENCODED_RUSTFLAGS` in the CI profiler command, matching the local gate, and record the comparison protocol before timing. The command retains release/locked/library/no-run compilation.
- `33afae5fa89e2ec09e8abdc75f7889adb23f313a` — add Ubuntu's Node package and a build-time availability check to the CI environment; patch ctutils 0.4.2→0.4.4, rustls 0.23.45→0.23.46, rustls-webpki 0.103.15→0.103.16, webpki-roots 1.0.9→1.0.10 and Tokio 1.53.1→1.53.3. Cargo also resolves two existing Windows dependency edges; no package outside these five changes version.

These fixes respond to actual CI audit/browser-test failures and a compatible patched Tokio unsoundness advisory discovered in machine-readable validation. No audit suppression was added. See [the audit amendment](audit-protocol-amendment.md). Application source, contracts, SDK/console interfaces, storage formats, pool limits and authorization/replay/publication behavior are unchanged. No compatibility layer, alias, reset, provisioning mutation or Step 13b extraction was introduced. This evidence commit changes only evidence and its documentation index; its exact commit ID is reported in the delivery response.

## Checks actually executed

- Final engine formatting, Clippy (`--locked --workspace --all-targets --all-features -- -D warnings`), checking and Rustdoc with warnings denied: passed.
- Final whole workspace (`--locked --workspace --all-targets --all-features`, one test thread) with a gate-owned disposable PostgreSQL 18.6 instance: **1,342 passed, zero failed/ignored, across 40 executables**. This includes publication/coalescer cancellation/authorization regressions and PostgreSQL serving/writer isolation. [Full retained log](final-workspace-tests.log.gz).
- The earlier four-package workspace run also completed with 1,342 passes. It is retained separately and is not additional distinct requirement coverage.
- CI profiler compilation was exercised with an inherited encoded sentinel, then the produced executable's test list was checked for the real opt-in cfg module. Final release/locked/no-run compilation passed; its bounded runtime smoke (four filler tokens, four iterations) passed one test. These timing samples prove operability, not performance significance. [Proof](final-profiler-proof.log.gz).
- Both final lockfile audits passed using cargo-audit 0.22.2: **zero vulnerabilities and zero warnings**. The intermediate four-package scan's Tokio warning is retained; patching Tokio removed it. [Engine audit](engine-audit.json), [oracle audit](oracle-audit.json).
- All four Rust browser-signing tests passed using Node 18.19.1 from the exact pinned Ubuntu base/package path proposed for CI, via a container wrapper. The package/harness check also passed. This tests the packaged Node dependency, not just a preinstalled host Node. [Interop log](ubuntu-node-interop.log.gz). The complete privileged CI image and remote jobs have not been rerun for this branch.
- Workflow YAML, release/locked/no-run cfg invocation, changed shell syntax and harness self-tests passed. Compose boundaries and production-admission preparation passed as qualified in [deployment accounting](deployment-accounting.md). The old packet refused current-source release admission.
- Baseline, original candidate and delivery candidate release builds passed. Both runtime campaigns completed with no retries/exclusions or competing local builds/heavy checks. Binary hashes were rechecked after execution.

The first workspace/audit-install validation sessions lost execution handles and ended without completion; their processes were zombies and no OOM counter increment was observed. Partial logs are retained. The checks were re-executed using cached outputs; the staging oracle independently passed in 12.19 seconds under a 120-second bound. No benchmark campaign was interrupted or retried. The original checkout-mode Prometheus precheck failure is also retained; readable temporary tracked files solved that local validation prerequisite without loosening credential modes.

The full `scripts/verify.sh`, unchanged research-oracle tests and historical map-name integrity gate were not rerun merely to duplicate prior evidence. Affected engine/static/profiler checks and current lockfile audits were run directly. [Validation accounting](validation.json) records exact scope and retained attempts.

## Comparison conditions and identities

The [original-runtime protocol](protocol.md) was committed before measurement: eight repetitions per variant across read/write/mix at 8/32 workers and slow-body at 32 (112 trials). The [delivery protocol](delivery-validation-protocol.md), amended before final measurement for Tokio, uses four separate repetitions of all seven cases (56 trials). Both use 1,000 ordinary requests, 64 slow-body reads, 64 seed claims, 32 warmup reads, fresh PostgreSQL databases, shared after-binary offline fixtures, alternating AB/BA and the unchanged widened slow-body deadlines. HTTP is direct loopback without retries. All trials/samples are retained.

Both sides of each campaign were built with Rust/Cargo 1.97.1 on Linux x86_64, release/locked, `CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none`, without injected Rust flags. The managed cgroup allowed four CPUs and 16 GiB; PostgreSQL was 18.6 Alpine, image `sha256:57b23a0326ee442e83b3d3fa027c5a148be0a392d7c91d1ca4e1e70131ee859a` (repository digest recorded in provenance). Source/output directories were separate. The first comparison's lockfiles were byte-identical; the second deliberately measures the five dependency patches. [Build provenance](original-runtime-provenance.json) and [validation identities](validation.json) retain complete hashes/settings.

| Binary | Linux SHA256 |
| --- | --- |
| Reconstructed pre-13a baseline | `f074ef9e65c039276b9beb7bf6b106b5bf4563c2cc06c605f63ae6b56085fa7a` |
| Original `f2ebef5` candidate | `222b295e50a0f5580e48264f1f5897bcf631007f6c58878b5da636139d265b38` |
| Final `33afae5` delivery candidate | `04d94f5b467bcc533ed322988de4da0ea3bf3436a5ff4c7559fa2358c5cb68e3` |

The source subset qualifies the baseline's reconstructed production build graph, not a complete historical repository or baseline tests. Linux binaries differ from the original macOS executables as expected. The macOS campaign, first Linux campaign and delivery comparison are separate experiments; no cross-machine or cross-campaign timings are pooled. There is no direct final-versus-pre-13a paired campaign; the final runtime is compared against the independently rebuilt original candidate.

## Complete comparative results

All **168 new trials** completed and were healthy; **145,536/145,536 timed requests succeeded**. Every trial passed admission-count, byte-identical replay, divergent replay refusal and restart checks; every snapshot-preflight refusal counter was zero. Each of 24 slow-body trials had 520 headers-only POSTs, 32 pending writes and 488 expected 503 refusals, with all 64 timed reads successful. Those deliberate refusals are outside the timed-success count.

Tables contain medians of per-trial p99/goodput, **not pooled-request p99**. Lower latency and higher goodput are better. The linked result records give every paired ratio and full ranges; summary JSON also retains every paired absolute value. Raw archives retain every request and diagnostic.

### Pre-13a baseline → original f2ebef5, eight Linux repetitions

| Scenario/workers | Read p99 ms before → after | Write p99 ms before → after | Goodput before → after | Change |
| --- | ---: | ---: | ---: | ---: |
| read/8 | 41.456 → 15.512 | — | 394.905 → 868.711 | +119.98% |
| read/32 | 129.725 → 32.195 | — | 380.323 → 1334.485 | +250.88% |
| write/8 | — | 140.366 → 121.481 | 108.710 → 108.067 | -0.59% |
| write/32 | — | 330.021 → 337.148 | 115.818 → 112.166 | -3.15% |
| mix/8 | 149.126 → 68.816 | 66.062 → 67.134 | 107.113 → 188.258 | +75.76% |
| mix/32 | 483.792 → 30.791 | 253.826 → 310.773 | 109.362 → 222.907 | +103.82% |
| slow-body/32 | 167.131 → 32.665 | — | 275.505 → 1008.773 | +266.15% |

[Every pair and range](original-runtime-results.md) · [exact summary](original-runtime-summary.json) · [complete raw data](original-runtime-ab.json.gz).

### Original f2ebef5 → final 33afae5, four separate Linux repetitions

| Scenario/workers | Read p99 ms before → after | Write p99 ms before → after | Goodput before → after | Change |
| --- | ---: | ---: | ---: | ---: |
| read/8 | 14.500 → 14.737 | — | 883.444 → 882.663 | -0.09% |
| read/32 | 33.435 → 30.809 | — | 1372.047 → 1386.221 | +1.03% |
| write/8 | — | 88.873 → 89.858 | 116.742 → 117.547 | +0.69% |
| write/32 | — | 312.108 → 315.042 | 120.237 → 116.995 | -2.70% |
| mix/8 | 62.469 → 62.649 | 65.883 → 67.818 | 194.875 → 194.860 | -0.01% |
| mix/32 | 30.342 → 29.312 | 285.050 → 280.557 | 233.310 → 231.056 | -0.97% |
| slow-body/32 | 30.474 → 31.435 | — | 1127.882 → 1085.889 | -3.72% |

[Every pair and range](delivery-runtime-results.md) · [exact summary](delivery-runtime-summary.json) · [complete raw data](delivery-runtime-ab.json.gz).

The delivery comparison retains the write/32 goodput loss (−2.70%), slow-body goodput loss (−3.72%), read/8 goodput loss (−0.09%) and mixed goodput losses. Several p99 medians also increase, as shown. Read/32 and mixed/32 read p99 improve. These results support continued strong read service in this local fixture; four pairs do not establish equivalence or an all-workload no-regression claim.

## Write concern: reproduced direction, unresolved cause

The original macOS record remains unchanged: mixed/8 write p99 +6.34%, write/8 goodput −0.44%, write/32 goodput −2.15%. Its candidate write/8 repetition 2 p99 571.192 ms versus 186.012 ms, and mixed/8 repetition 4 write p99 188.862 ms versus 87.287 ms, remain in [historical results](historical-results.md) and the earlier portable bundle. Their unchanged raw campaign SHA256 is `3e27aa3f6f91886cd6c494294e0d5b42df7e2ea89671b3c124bee943a1303069`.

The Linux replication again has small write-only median goodput losses (−0.59% at 8, −3.15% at 32); mixed/8 write p99 rises about 1.62%. The predeclared investigation margins were 3% for write goodput and 5% for mixed/8 write p99. Each primary concern has mixed paired signs and exact two-sided sign-test p=0.7265625 against its margin: five versus three pairs for the write cases and three versus five for mixed/8. This is inconclusive, not a waiver of the observed losses or proof that they are harmless noise.

A new finding is mixed/32 write p99 +22.44% in the first Linux campaign, despite goodput +103.82% and much faster reads. Six of eight write-p99 pairs worsen; a descriptive post-hoc sign test is p=0.2890625, not a predeclared primary confirmation. Candidate extremes include read/8 repetition 4 p99 144.832 vs 38.479 ms, write/8 repetition 7 p99 275.516 vs 213.977 ms, write/32 repetition 5 p99 807.482 vs 324.627 ms, and mixed/32 repetition 5 write p99 1,173.591 vs 246.033 ms. None were discarded.

[Phase diagnostics](write-diagnostics.json) show that the worst mixed/32 candidate trial spent 13.920 s inside mutation windows versus 5.573 s for its paired baseline: 43 versus zero mutation windows exceeded 100 ms, and 133 versus zero service-lock waits exceeded 500 ms. In write/32 repetition 5, three candidate mutation windows exceeded 100 ms and 74 lock waits exceeded 500 ms; both paired baseline counts were zero. This identifies prolonged mutations and queue amplification, while median total mutation time across mixed/32 trials was lower for the candidate (4.452 vs 5.602 s). Aggregate lock instrumentation covers different read ownership paths, so counts are not a per-write equivalence comparison.

The evidence lacks per-database-operation traces, PostgreSQL/host I/O attribution and scheduling/throttling correlation during these spikes. Process CPU sampling is coarse on Linux. It cannot distinguish a code cost from database/host delay, explain the original macOS outliers, or justify a speculative persistence/authorization optimization. More independently instrumented trials on the relevant platform are needed to assign a cause. No performance-specific runtime fix is claimed. Step 13b remains conditional and untriggered.

The delivery comparison likewise retains extremes in both directions: write/32 paired goodput changes range approximately −14.13% to +16.74%; mixed/8 repetition 2 read p99 is 16.825→61.194 ms (an unusually fast original-candidate trial). All pairs remain in its result record. No material write-tail regression has been causally resolved by the security dependency updates.

## Remote CI, deployment and disposition

Actual main [verification run 40000412076](https://github.com/balungpisah/ratahq/actions/runs/40000412076) completed with seven successful jobs and three failures. Static/documentation failed seven advisories across four packages; readiness and contextual-Passport failed because Node was absent. The opt-in profiler compile step itself succeeded. `f2ebef5` verification run `39999780975` was cancelled. The prepared local patches address these concrete causes and the additional Tokio warning, but **remote CI success for the new branch remains unverified**. [Observed outcomes and excerpts](remote-ci.json) are evidence of those failures, not successful CI for this candidate.

[Deployment accounting](deployment-accounting.md) records executed non-destructive preparation and exact outstanding requirements. The retained historical admission packet fails current-source binding. The target/access/provisioning references, reviewed signed image, current operational controls and rollout authorization are still required. No deployed environment or production capacity was tested. Merging/release/deployment permissions remain separate from PR publication.

| Classification | Disposition |
| --- | --- |
| Closed locally | CI encoded-flag alignment, actual profiler cfg/runtime validation, Node CI dependency, five targeted audited package patches, current workspace correctness and preserved comparative evidence. |
| Unresolved finding | Write-only goodput and write-tail variability, including new mixed/32 tail loss; no established root cause or equivalence. |
| Permission-blocked delivery | Push scoped branch/open PR, then observe actual CI and resolve new failures. User approval is still required. |
| Deployment prerequisites/boundary | Select/bind target and access, signed current image and candidate-bound admission/operational evidence; separately authorize rollout and any destructive operation. |
| Unestablished evidence | Deployed-system verification and representative production capacity. |
| Conditional improvement | Step 13b is not justified by this evidence and is not a promised unfinished feature. |

Historical audit, gates, readiness and records were preserved. [Verification instructions and checksums](README.md) make all new results portable and auditable.
