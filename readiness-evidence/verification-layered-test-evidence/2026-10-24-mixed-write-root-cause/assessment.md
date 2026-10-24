# Mixed-write root-cause investigation — 2026-10-24

The saturated finite-burst write regression is real. A supported cohort-associated mechanism is concentrated read pressure slowing sequential transaction steps, amplified by the serialized writer queue. This does not explain every outlier: two later prototype trials also slowed after their timed read cohort ended. The exact PostgreSQL/kernel/network/executor split and those intermittent pauses remain unresolved. The original individual macOS pauses remain unattributed.

The shared decode/HTTP ownership candidate failed the predefined confirmation margins and was reverted. Its improvements, regressions, source snapshots and all trial data are retained. No production runtime fix is claimed.

## Direct attribution

- Under matched opt-in API instrumentation, the same 500-read, 256-seed, fixed-64-row mixed/32 cohort took about 4.86–4.89 s on the reconstructed original and 0.39–0.42 s on current. Reads concentrate roughly twelvefold in time; these are finite cohorts, not equal-arrival-rate comparisons.
- Current mutation execution averaged 27.8–32.3 ms during that cohort versus 7.4–7.6 ms afterward. Inactive pending time was 24.5–29.2 versus 6.2–6.4 ms; measured first-wake-to-poll delay during the cohort was only about 0.88–0.98 ms. Pending includes reactor/network/database time, not solely SQL execution. No candidate CPU throttling was observed in those diagnostic trials.
- Transaction-boundary diagnostics put connection acquisition below about 0.5 ms. Transaction work rose from roughly 5.6 ms after reads to 18.7–22.6 ms during the read burst. History and journal phases both slowed. A long mutation holds the serialized writer, accumulating queue delay for subsequent callers; a roughly 425 ms handler included roughly 418 ms of writer-lock waiting.
- A separate current-thread Rust/SQLx SELECT 1 probe also slowed: mixed/32 mean round-trip 0.51–0.76 ms during reads versus 0.27–0.29 ms afterward. This demonstrates a shared endpoint/host component outside the API executor. It adds a process/connection and does not partition database execution, OS scheduling or network/reactor delay.
- The native HTTP cross-check joins complete-response client timings with sanitized server handler timings. Its initial mixed-write p99 medians were 72.574→63.224 ms (8) and 310.220→235.309 ms (32); handler medians were 72.5→63 and 310→234 ms. The server-side write effect is real. Different read-tail outcomes across Python and native campaigns do not alone prove that Python is the bottleneck.

```mermaid
flowchart LR
  A[Faster finite read cohort] --> B[Concentrated read pressure]
  B --> C[Longer transaction round trips]
  C --> D[Serialized writer queue grows]
  D --> E[Higher mixed write tail]
```

See [queue/wake windows](rootcause-analysis.json), [transaction windows](rootcause-transaction-analysis.json), [independent SQL probe](rootcause-native-probe-analysis.json), and the complete raw reports. Phase means and cumulative SQL times are not an additive wall-time partition. An enclosing future can poll a child without a child wake; those cases are explicitly retained.

## Controlled interventions and rejected findings

| Intervention | Complete trials / timed requests | Result |
| --- | ---: | --- |
| event_interval=1, profile only | 12 / 12,000 | Mixed/32 inactive pending −34.16% and write p99 −12.77%, but mixed/8 write p99 +22.83%. Rejected; no ordinary acceptance run. |
| Two API workers versus four, same ordinary binary | 20 / 20,000 | Read goodput −6.41%/−13.72%; mixed-write p99 +14.52%/+20.73% at 8/32. Rejected. |
| Share pure decode within one flight (V1), ordinary Python client | 40 / 40,000 | Mixed-write p99 −6.88%/−10.99%, but read/32 p99 +7.04% and mixed/32 read p99 +25.52%. Failed. |
| Profile rejected V1 | 12 / 12,000 | Fetch poll wall fell about 0.85–1.0→0.11–0.34 ms; finalization rose about 0.02→0.12–0.15 ms because owned release still copied the result. Diagnostic attribution, not acceptance. |
| Keep shared result through HTTP serialization (V2), ordinary Python client | 40 / 40,000 | Mixed-write p99 −10.51%/−21.90%; read/32 p99 +28.32%. Failed. Write-only controls were unusually variable; their apparent goodput gain is not attributed to unchanged write code. |
| Native stderr drain to discard, same current binary | 8 / 8,000 | Mixed-write p99 +4.92%/−1.05%. No support for major collector backpressure; discard mode deliberately loses stderr and is not adopted. |
| Initial independent native HTTP client | 12 / 12,000 | Mixed-write p99 −12.88%/−24.15%; read/32 p99 22.298→19.510 ms, with a retained losing candidate trial (24.283 vs 21.649 ms). Cross-check, not pooled with Python. |

The prospective protocols remain unchanged. The first Python failures did not become passes: the later [native cross-check protocol](native-http-client-protocol.md) and [fresh confirmation protocol](native-confirmation-protocol.md) explicitly declared a different client campaign to resolve measurement ambiguity. That distinction is material to the final disposition.

## Fresh ordinary native confirmation

Eight alternating AB/BA pairs of all seven original cases compare ordinary current 20511ed9 with frozen V2 e2300b09. The six ordinary cases use libcurl HTTP/1.1 and full body consumption; slow-body uses the original Python socket fixture for both variants. There are 112 complete trials and 97,024 successful timed requests. All replay, admission, divergent replay, restart and snapshot-preflight checks passed. Each slow-body trial separately held 32 writes and observed the expected 488 overload refusals; these are outside the timed-read success count.

The prospectively declared median margins require mixed-write p99 at least 10% lower at both levels, ordinary read/write goodput no more than 3% lower and read p99 no more than 5% higher. Every paired loss remains. These descriptive margins and eight pairs do not establish workload equivalence.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 1403.930 → 1681.865 (+19.80%) | 9.633 → 7.406 (-23.12%) | — |
| read/32 | 2048.329 → 2819.534 (+37.65%) | 21.588 → 15.415 (-28.60%) | — |
| write/8 | 139.968 → 142.353 (+1.70%) | — | 69.429 → 64.917 (-6.50%) |
| write/32 | 138.107 → 138.830 (+0.52%) | — | 249.710 → 266.282 (+6.64%) |
| mix/8 | 257.724 → 257.728 (+0.00%) | 9.814 → 8.632 (-12.05%) | 70.182 → 64.350 (-8.31%) |
| mix/32 | 262.841 → 266.836 (+1.52%) | 15.856 → 11.664 (-26.44%) | 311.254 → 236.851 (-23.90%) |
| slow-body/32 | 1244.945 → 1292.896 (+3.85%) | 24.846 → 21.510 (-13.43%) | — |

**Median-margin outcome: FAIL.** Failed checks: mix/8: mixed_write_p99_at_least_10_percent_lower

Material retained losses: mixed/8 repetitions 3 and 4 had candidate write p99 169.209 and 132.013 ms versus paired current 79.794 and 64.798 ms (+112.06%/+103.73%). Their candidate handler p99 was 168/131 ms versus 79/64 ms, so these are server-side delays. A post hoc [start-window analysis](rootcause-native-confirmation-windows-analysis.json) places the largest write delays after the final timed read finished: candidate post-cohort write p99 169.314/142.675 ms versus current 34.348/35.242 ms. Thus the read-burst explanation is incomplete for these intermittent pauses; ordinary trials lack subphase/OS instrumentation to identify their cause. No pause was removed or assigned the old macOS cause.

Other losses also remain: write/32 median p99 increased 6.64%; read/8 repetition 8 read p99 increased 24.12%; mixed/32 repetition 6 write p99 increased 1.82% and read p99 9.45%; slow-body repetition 8 read p99 increased 20.71%. Mixed/8 paired goodput reached −23.82%. The full paired ranges and every per-trial extrema are retained; favorable medians do not waive them.

[Every confirmation pair/trial](rootcause-native-confirmation-summary.md) · [raw data](rootcause-native-confirmation.json.gz) · [all margins and matched client/handler trials](rootcause-native-confirmation-final-analysis.json)

## Independent original-baseline comparison

This separate eight-pair campaign compares reconstructed original f074ef9e with the same frozen V2 e2300b09, using the same native setup. All 32 trials / 32,000 timed requests completed successfully with all correctness checks. Its measurements are not pooled with the current-versus-V2 campaign.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| mix/8 | 219.639 → 258.764 (+17.81%) | 77.548 → 8.775 (-88.68%) | 45.753 → 62.863 (+37.40%) |
| mix/32 | 219.742 → 269.060 (+22.44%) | 291.990 → 12.034 (-95.88%) | 165.007 → 233.699 (+41.63%) |

Original-baseline mixed-write p99 remained 37.40%/41.63% worse at 8/32. All eight pairs at each level exceeded the +5% investigation margin; paired increases were +29.25% to +52.30% at 8 and +32.01% to +51.17% at 32. This retains the original saturated regression even before considering rejection of the prototype.

[Every original comparison pair/trial](rootcause-native-original-comparison-summary.md) · [raw data](rootcause-native-original-comparison.json.gz) · [matched handler/client details and paired ranges](rootcause-native-original-comparison-final-analysis.json)

An improvement against current does not close the original regression. Inspect the original write-tail changes above independently; a candidate that fails its current-versus-candidate acceptance gate is not adopted even if some original comparisons improve.

## Conditions, correctness and disposition

All ordinary sides were rebuilt on this Linux x86_64 machine with Rust/Cargo 1.97.1, release/locked, build-override strip=none and no injected Rust flags. Each disposable PostgreSQL 18.6 Alpine database had 256 genuinely provisioned claims, ANALYZE, a fixed 64-row page, disabled disposable automatic maintenance and 32 core warmup reads. Native ordinary cases add one warmup GET per worker. The cgroup allows four CPUs/16 GiB; default cadence 61, four API workers, three writer connections and 16 snapshot page slots stay fixed. No competing build or heavy check overlapped timing. No performance timings are compared across machines as a controlled campaign.

V1 shares raw data and pure validated decode only within the same publication, exact query, rendered subject and prepared decode eligibility. V2 retains immutable Arc ownership through synchronous HTTP serialization. Each caller still has independent membership/consent witnesses, a fresh caller-local probe when required, generation catch-up and final authorization/time checks. No completed-flight cache, retry, resource increase or new await after final authorization is introduced by those prototypes.

Both prototypes passed 101 API and 242 service tests (343 total), including cancellation, commit publication, revocation, authorization, malformed lookahead and byte-oracle coverage. Affected all-targets Clippy, formatting and locked ordinary/profile release builds passed. The opt-in API timing tests (2), collector tests (8) and native helper tests (3) passed. Earlier failed compiler/lint attempts are retained and were fixed before measurement. Final production disposition and affected rechecks are recorded in [rootcause-prototype-disposition.json](rootcause-prototype-disposition.json).

Opt-in profiling and observer improvements remain useful independently of the runtime prototype. The profiling transaction path explicitly acquires a pooled connection and uses borrowed BEGIN to expose the boundary; ordinary builds retain their original pool-owned transaction path. Diagnostic and ordinary timings remain separate. The reverted source passed 341 API/service tests, both opt-in release profiling tests, affected Clippy and formatting.

The actual ordinary final rebuild has SHA256 c864982f1acbdb4aa680cd69c631e9d2d88dbaf33a35eae55fb6e574961b8205. It is not byte-identical to the old 20511ed9 comparison control, and no byte-restoration or timing-equivalence claim is made. Retained Rust additions are cfg-gated diagnostics; both production prototypes were reverted. No API-profile/PG-timing module symbols occur in the ordinary executable. A separate single-candidate smoke on this exact rebuilt binary passed mixed/8 and slow-body/32: 128/128 requests, admission/replay/divergent refusal/restart/preflight and expected overload checks. No write-profile events were emitted. [Rebuild identity and qualification](rootcause-rebuild-identity-observation.json) · [actual-binary smoke](rootcause-final-binary-smoke.json.gz) · [final affected checks](rootcause-final-checks-status.json). All comparative timings continue to name their original frozen executable hashes.

Final-check infrastructure attempts are retained: one supervisor exited before recording completion (cause not established, OOM counters zero), and its restart hit OS error 28 on the full 32 GiB overlay. Only this checkout's rebuildable Cargo debug incremental cache (about 4.7 GiB) was removed; source, measured binaries and evidence were retained. Checks restarted with incremental compilation disabled. All timing campaigns had already ended before this cleanup. See the interrupted/ENOSPC status and logs, [supervisor failure record](rootcause-final-supervisor-failure.json) and [disk recovery observation](rootcause-disk-recovery-observation.json).

## Complete campaign accounting

| Raw report | Complete trials | Successful timed requests |
| --- | ---: | ---: |
| [rootcause-diagnostic.json.gz](rootcause-diagnostic.json.gz) | 12 | 12,000 |
| [rootcause-event1-profile.json.gz](rootcause-event1-profile.json.gz) | 12 | 12,000 |
| [rootcause-transaction.json.gz](rootcause-transaction.json.gz) | 6 | 6,000 |
| [rootcause-native.json.gz](rootcause-native.json.gz) | 6 | 6,000 |
| [rootcause-worker-budget.json.gz](rootcause-worker-budget.json.gz) | 20 | 20,000 |
| [rootcause-shared-decode-exploratory.json.gz](rootcause-shared-decode-exploratory.json.gz) | 40 | 40,000 |
| [rootcause-shared-profile-comparison.json.gz](rootcause-shared-profile-comparison.json.gz) | 12 | 12,000 |
| [rootcause-shared-response-exploratory.json.gz](rootcause-shared-response-exploratory.json.gz) | 40 | 40,000 |
| [rootcause-log-drain.json.gz](rootcause-log-drain.json.gz) | 8 | 8,000 |
| [rootcause-native-http.json.gz](rootcause-native-http.json.gz) | 12 | 12,000 |
| [rootcause-native-confirmation.json.gz](rootcause-native-confirmation.json.gz) | 112 | 97,024 |
| [rootcause-native-original-comparison.json.gz](rootcause-native-original-comparison.json.gz) | 32 | 32,000 |
| [rootcause-final-binary-smoke.json.gz](rootcause-final-binary-smoke.json.gz) | 2 | 128 |

The root-cause experiments comprise 312 trials / 297,024 successful timed requests. A separate correctness-only final-binary smoke adds two trials / 128 successful requests, for total accounting of 314 trials / 297,152 requests. It uses single-candidate mode for mixed/8 and slow-body/32; it is not a performance comparison. An initial attempt incorrectly named the identical executable as both sides and was refused by the harness before any timing; its command/status and log are retained. Counts are aggregated for accounting only; timings are never pooled. All failed performance gates and outliers remain. [Raw checksums and byte counts](raw-provenance.json) · [logs and failed attempts](log-provenance.json) · [exact source commits](commit-log.txt).

## Remote CI and remaining delivery debt

Remote diagnostic head 962a57a passed all ten jobs in run 40054854195. That older success does not verify later heads. Candidate d353238 run [40057833345](https://github.com/balungpisah/ratahq/actions/runs/40057833345) completed with nine jobs successful and static-and-documentation failed at the Rust dependency vulnerability audit. Formatting/lint/check and profiler compilation had passed before the audit stopped later documentation steps.

The concrete blocker is [RUSTSEC-2026-0387](https://github.com/RustSec/advisory-db/blob/main/crates/crypto-bigint/RUSTSEC-2026-0387.md): crypto-bigint 0.5.5; patched versions >=0.7.6. The chain is ratahq-shell → openidconnect 4.0.1 → p256/p384 → elliptic-curve 0.13.8 → crypto-bigint. This is independent of the measured API production graph. The available openidconnect release and inspected upstream manifest still require the old EC family, so a direct compatible crypto-bigint lockfile bump is unavailable. No audit suppression, custom cryptography fork or silent OIDC capability removal was adopted. A safe upstream/dependency migration remains required.

The later V2 source head 69e0455, run [40061856331](https://github.com/balungpisah/ratahq/actions/runs/40061856331), also failed the same audit at 04:29:36 UTC. Its production-consumer, coverage, SDK and isolation jobs passed at observation time; contextual-passport and readiness were still running. See [the earlier normalized failure](rootcause-ci-audit-failure.json) and [V2 CI observation](rootcause-ci-v2-observation.json) for exact job/step identifiers and times. No unfinished or subsequently pushed head is described as successful remote CI. PR #11 remains open for review; no merge or deployment was performed.

The exact original macOS pauses and the lower-level host/database/scheduling partition remain unresolved. The finite saturation finding does not replace the earlier equal-arrival-rate evidence. Deployment still requires the intended environment, operator-provisioned identities/configuration, TLS/edge and persistence/restart/admission verification described in the [delivery assessment](../2026-10-24-debt-followup/assessment.md). Synthetic loopback PostgreSQL-on-tmpfs trials do not establish production capacity or blanket readiness.
