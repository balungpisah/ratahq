# Write-stall resolution and remaining limits — 2026-10-24

The frozen history-batch candidate passed both prospectively declared ordinary
campaigns. Its exact tested production source is adopted. The reproduced Linux
mixed-write regression is reduced to the declared original-baseline tolerance,
and the full current-version comparison passes its write, read and goodput
margins. This is a bounded synthetic performance result, not proof of zero
regression, elimination of intermittent stalls or production capacity. Original
mixed/8 still has a positive median write-tail difference; see the complete table.

## Mechanism and implementation

The [preceding root-cause investigation](../2026-10-24-mixed-write-root-cause/assessment.md)
demonstrated that the faster finite read cohort concentrates work, slows sequential
transaction round trips and amplifies the serialized writer queue. Pending time
dominates; a separate SQL probe also slows during reads, so the effect is not
solely one API executor's scheduling. The new controlled interventions reduce
the amount of read computation and sequential database work exposed to that
pressure. Their combined ordinary result, rather than an additive attribution
to each individual change, supports adoption.

- Identical in-flight projections share pure validation/decode and immutable
  encoded bytes. Bounded blocking computation retains its compute/page permits
  through cancellation. Every waiter still has independent authorization,
  generation settlement, fresh caller-local probes and final trusted-time checks.
- Atomic commits combine disposition and bounded retention operations while
  preserving exact replay precedence, revision/chain fences and serializable
  rollback. No schema, pool-size, worker-count, quota or durability change is used.
- Recently returned writer connections reuse SQLx's mandatory return validation;
  idle writer connections receive an explicit checkout ping after one second.
  SQLx's return ping, pending-result/rollback drain and fail-closed error handling
  remain. Serving and migration pools retain their validation defaults.
- A single new claim in an existing exact authorization partition writes its
  current projection, eligible 17-level membership/count nodes and journal in one statement.
  Missing partitions and existing claims use the required general update case.
  The fresh-case probe makes no changes when it cannot apply.
- All history append callers use one range-reserving, ordered batch statement.
  It reports the first conflicting input event and rolls back the whole range and
  all inserted rows. Bounded history retention runs in the following projection/
  journal statement, which sees newly inserted expired rows. This replaces the
  former per-row helper; no parallel legacy history implementation remains.

Numeric conversion is validated before submitting the history batch, rather
than row by row after reserving positions. Valid contract behavior is covered by
parity tests; invalid conversions still refuse without durable mutation. No API,
SDK, provisioning format or persisted schema changed.

## Ordinary original-baseline comparison

Eight alternating AB/BA pairs per case: 64 complete trials / 64,000 successful
timed requests. Before is reconstructed original `f074ef9e`; after is ordinary
candidate `b6d92429`. Criteria set before measurement: median goodput >=−3%,
write p99 <=+5%, and mixed read p99 <=+5%, independently for each case.
**All those original-comparison margins pass.**

| Case | Goodput requests/s before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| write/8 | 140.808 → 183.723 (+30.48%) | — | 71.029 → 50.052 (-29.53%) |
| write/32 | 141.173 → 181.077 (+28.27%) | — | 266.896 → 192.158 (-28.00%) |
| mix/8 | 222.324 → 335.065 (+50.71%) | 77.638 → 8.315 (-89.29%) | 42.194 → 43.978 (+4.23%) |
| mix/32 | 225.323 → 349.036 (+54.91%) | 290.312 → 10.289 (-96.46%) | 163.525 → 160.245 (-2.01%) |

These are medians of eight per-trial measurements, never pooled-request p99.
The common analysis tool also emits a current-comparison −10% mixed-write check;
that field is inapplicable to this original comparison. The supervisor and
[explicit original acceptance record](direct-ordinary-original-acceptance.json)
evaluate its predefined +5% limit. This distinction does not change either limit.

| Case | Goodput paired change range | Read p99 paired change range | Write p99 paired change range |
| --- | ---: | ---: | ---: |
| write/8 | +17.69% to +37.58% | — | -49.23% to +22.35% |
| write/32 | -19.31% to +44.26% | — | -54.91% to +69.83% |
| mix/8 | +44.54% to +59.95% | -91.36% to -85.87% | -23.33% to +21.37% |
| mix/32 | +3.50% to +100.84% | -98.35% to -91.27% | -60.90% to +134.01% |

Every losing pair (a pair can lose one metric and improve another):

- write/8 pair 1: write p99 66.767→81.692 ms (+22.35%).
- write/32 pair 8: goodput 135.503→109.341 (-19.31%); write p99 283.092→480.787 ms (+69.83%).
- mix/8 pair 1: write p99 46.543→54.441 ms (+16.97%).
- mix/8 pair 3: write p99 35.971→43.659 ms (+21.37%).
- mix/8 pair 4: write p99 39.111→46.214 ms (+18.16%).
- mix/8 pair 6: write p99 39.132→39.581 ms (+1.15%).
- mix/8 pair 8: write p99 38.712→38.878 ms (+0.43%).
- mix/32 pair 1: write p99 189.050→442.397 ms (+134.01%).
- mix/32 pair 3: write p99 156.751→162.585 ms (+3.72%).
- mix/32 pair 4: write p99 156.632→157.782 ms (+0.73%).
- mix/32 pair 5: write p99 163.175→173.535 ms (+6.35%).
- mix/32 pair 8: write p99 163.876→168.222 ms (+2.65%).

[Every original pair/trial and extrema](direct-ordinary-original-summary.md) ·
[raw requests](direct-ordinary-original.json.gz) ·
[matched handler timings](direct-ordinary-original-final-analysis.json).

## Independent fresh current-version confirmation

Eight new AB/BA pairs of all seven cases: 112 complete trials / 97,024 successful
timed requests. Before is current ordinary `c864982f`; after is the same frozen
candidate `b6d92429`. Criteria: mixed-write p99 at least 10% lower at both levels,
goodput >=−3% in every case, and read p99 <=+5% where present. Write-only tails
remain reported even though not a separate current-comparison margin.
**All current-comparison margins pass.**

| Case | Goodput requests/s before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 1421.927 → 1903.013 (+33.83%) | 9.355 → 5.804 (-37.96%) | — |
| read/32 | 2065.475 → 3452.320 (+67.14%) | 21.599 → 11.923 (-44.80%) | — |
| write/8 | 146.867 → 182.456 (+24.23%) | — | 63.239 → 51.309 (-18.87%) |
| write/32 | 145.486 → 181.794 (+24.96%) | — | 232.126 → 185.237 (-20.20%) |
| mix/8 | 266.545 → 337.054 (+26.45%) | 9.871 → 7.976 (-19.20%) | 69.472 → 41.821 (-39.80%) |
| mix/32 | 271.825 → 350.552 (+28.96%) | 14.668 → 9.076 (-38.12%) | 295.068 → 159.322 (-46.00%) |
| slow-body/32 | 1238.875 → 1460.810 (+17.91%) | 26.638 → 20.177 (-24.25%) | — |

| Case | Goodput paired change range | Read p99 paired change range | Write p99 paired change range |
| --- | ---: | ---: | ---: |
| read/8 | +29.19% to +35.83% | -41.59% to +4.19% | — |
| read/32 | +57.49% to +83.85% | -54.96% to -32.63% | — |
| write/8 | +21.38% to +26.15% | — | -25.48% to -10.80% |
| write/32 | +23.92% to +26.93% | — | -21.59% to -18.05% |
| mix/8 | -30.93% to +28.78% | -29.92% to +26.29% | -45.10% to +18.82% |
| mix/32 | +14.83% to +30.73% | -44.77% to -22.72% | -50.50% to -43.54% |
| slow-body/32 | -4.64% to +53.05% | -60.48% to +19.16% | — |

Every losing pair (a pair can lose one metric and improve another):

- read/8 pair 3: read p99 9.212→9.598 ms (+4.19%).
- mix/8 pair 7: goodput 269.829→186.369 (-30.93%); read p99 10.006→12.637 ms (+26.29%); write p99 60.963→72.437 ms (+18.82%).
- slow-body/32 pair 5: goodput 1225.819→1168.952 (-4.64%); read p99 23.875→28.450 ms (+19.16%).

[Every current pair/trial and extrema](direct-ordinary-confirmation-summary.md) ·
[raw requests](direct-ordinary-confirmation.json.gz) ·
[all current margins and handler joins](direct-ordinary-confirmation-final-analysis.json).

Every trial passed health, admission count, identical replay, divergent replay
refusal, restart and snapshot-preflight checks. Each slow-body trial held 32
pending writes and observed 488 expected overload refusals; its 64 timed reads
succeeded. Overload refusals are separate from timed-request success accounting.

## Rejected experiments and the screening correction

Earlier failed gates remain failures. No trial or outlier was dropped, and no
timing is pooled across these different candidate, instrumentation or client
campaigns. Paired reports have complete paired/per-trial summaries; single-variant
diagnostics retain each raw trial and their decision records.

| Intervention | Complete trials / timed requests | Disposition |
| --- | ---: | --- |
| Stall observer | 16 / 16,000 | Some new pauses overlap high host steal; does not explain all pauses. |
| Initial history round-trip reduction | 52 / 52,000 | Current mixed-write margins failed; reverted. |
| Shared encoded read result | 84 / 84,000 | Current passed; original mixed-write p99 +26.45%/+25.09%; failed. |
| Bounded read computation | 72 / 72,000 | Current passed; original +29.92%/+28.17%; failed. |
| Runtime I/O cadence 1 | 8 / 8,000 | Profile mutation screen failed; no policy adopted. |
| Client CPU affinity | 8 / 8,000 | Profile screen failed; ordinary affinity unchanged. |
| Atomic batching with shared reads | 84 / 84,000 | Current passed; original +12.23%/+11.55%; failed. |
| Two-worker interaction | 8 / 8,000 | Profile screen failed; default four workers retained. |
| Writer connection reuse | 84 / 84,000 | Current passed; original +18.47%/+7.82%; failed. |
| Fresh projection interaction | 12 / 12,000 | Mutation screen failed; no ordinary campaign. |
| History batch, streamed profiler | 12 / 12,000 | Mutation screen −16.20%/−8.00%; failed the 10%-at-both rule. |
| History batch, matched buffered profiler | 24 / 24,000 | Mutation screen −8.32%/−22.97%; failed the same rule. |
| Direct ordinary original comparison | 64 / 64,000 | Passed unchanged original margins. |
| Fresh ordinary current confirmation | 112 / 97,024 | Passed unchanged current margins. |

The 10% internal per-phase profiling screen had prevented any ordinary test of
the history candidate. Before seeing its ordinary results, commit `b9cdf22`
[explicitly changed that screening decision](direct-ordinary-decision.md): test
the already frozen, correctness-checked candidate directly against the original
and then current ordinary binaries. The end-to-end margins were unchanged.
Production store changes stayed reverted during those measurements and were
restored only after both passed. This is a disclosed decision correction, not
retroactive acceptance of failed profiles or a claim that their pauses are solved.

The profiling emitter itself had an avoidable measurement cost: displaying a
JSON Value directly through unbuffered stderr made 78,000 writes for 1,000 probe
events, versus 2,000 after buffering each line. Both sides of the corrected
profile comparison use the same fix. Ordinary telemetry already buffers lines,
and rebuilding that correction left the ordinary executable byte-identical.
The syscall probe is not an application performance measurement or proof of the
cause of a specific pause.

The first buffered candidate copy was accidentally the control executable because
two source checkouts shared a Cargo output path. SHA verification refused it
before any timed request. The failed status/log/copy identity remain; selective
scratch package cleanup and a forced candidate rebuild produced distinct,
source-verified binaries. No identical-binary trial is counted as measurement.

## Outliers and limits of attribution

The stall observer links two new roughly 231/155 ms pauses with approximately
59.5%/46.2% host steal in their intervals, without observed memory reclaim or
cgroup CPU throttling. That is evidence about those intervals, not a blanket
environmental explanation for the reproduced regression.

The streamed history profile retained a 113.976 ms mutation, mostly pending,
including 105.512 ms in the projection/journal phase while maximum recorded SQL
execution was below 6 ms. Its sampled host steal was only 1.33%, with no observed
throttle/reclaim/major-fault delta and a 142.685 ms sampling gap. Its lower-level
cause remains unestablished; neither host steal nor database locks are asserted.
See [that stall analysis](history-batch-diagnostic-stall-analysis.json.gz).

All losing ordinary pairs above remain material. Finite eight-pair median margins
do not establish equivalence or eliminate tail risk. Ordinary campaigns lack
subphase/OS instrumentation for attributing their individual pauses. The original
macOS 571.192 ms write/8 and 188.862 ms mixed/8 observations remain in their
original bundle and remain unattributed. Linux results are not retroactive
explanations of those specific events.

## Conditions and correctness

Both ordinary sides were built on this Linux x86_64 machine with Rust/Cargo
1.97.1, release/locked, build-override strip=none and no injected flags. Each fresh
disposable PostgreSQL 18.6 Alpine database used 256 genuinely provisioned seed
claims, ANALYZE, a fixed 64-row page, 32 core warmup reads and disabled disposable
automatic maintenance. Native ordinary cases add one warmup GET per worker and
consume full response bodies. Slow-body uses the established socket fixture on
both sides. Four CPU quota, default four API workers/cadence61, two bounded compute
slots for the candidate, three writer connections and existing page limits are
unchanged. No build, heavy check or competing campaign overlaps these timings.
Native requests have exactly one outgoing attempt and are joined to sanitized
server telemetry by request ID. Rounded handler time excludes final network body
consumption and is not an additive percentile decomposition.

The accepted production bytes passed 494 affected Rust tests: 344 API/service
unit tests, 83 service integration tests and 67 real PostgreSQL semantic tests.
Unchanged suites were not repeated merely to inflate counts. New coverage checks
killed recent/idle writer sessions; cancellation retaining pool capacity through
return validation; fresh projection parity across 36 purpose/state/confidential/
timestamp cases; general-update fallback and whole-transaction rollback; retained
history visibility in every projection path; exact duplicate refusal, ordered
positions and reservation rollback. Existing overflow, concurrent initialization,
replay precedence, authorization, revocation, cancellation and publication tests
remain applicable. Affected all-targets Clippy, formatting and ordinary/profile
release builds passed. The buffered profiler's two release timing tests also pass.
Failed intermediate compiler, SQL-cast, lint and build-cache attempts are retained.

Exact source and rebuilt binary identity are recorded in
[the adoption record](direct-ordinary-source-disposition.json); this does not
substitute compile success for the actual frozen-binary runtime campaigns.

## Security, CI and deployment

The concrete remote audit finding was reviewed separately from API performance.
The [dated crypto-bigint exposure review](../../../audit/2026-10-24-crypto-bigint-public-verification.md)
documents a narrow exception for public OIDC ECDSA signature verification. The
underlying crypto-bigint 0.5.5 is **not patched**. Its exact eight-package reverse
dependency closure, checksums and edges are guarded before both local and CI
audits, with nine negative/positive tests. New consumers or graph changes fail
closed; future secret arithmetic requires renewed review. A compatible fixed
upstream dependency remains preferable. This is not a blanket clean-audit claim.

The profiler CI command clears CARGO_ENCODED_RUSTFLAGS before release/locked
compilation, matching the local gate. Actual remote CI observations are in
`direct-ordinary-remote-ci-observation.json`; queued jobs are not success evidence.
The PR body and final delivery identify the latest reviewed source and run.
No merge, signed application release or deployment was performed.

Earlier non-destructive deployment preparation remains documented in the
[delivery accounting](../2026-10-24-debt-followup/deployment-accounting.md).
Remaining requirements are a selected target/access route, current source-bound
successful verification and reviewed signed image, genuine operator-provisioned
configuration and credentials, TLS/edge and least-privilege checks, backup/restore,
restart/admission and operational evidence, and rollout authorization. Historical
admission packets do not admit this new source. Synthetic loopback PostgreSQL on
tmpfs does not establish production capacity; representative deployed load and
recovery objectives still need measurement.

## Complete accounting and portable evidence

This continuation retains **640 complete trials / 625,024 successful timed requests**, accounting only; their timings are not pooled. The earlier sealed root-cause dossier's 314 trials / 297,152 requests are separate. Preflight refusals with no timed requests and intermediate failed checks remain in the logs.

| Raw report | Complete trials | Successful timed requests |
| --- | ---: | ---: |
| [atomic-batch-diagnostic.json.gz](atomic-batch-diagnostic.json.gz) | 12 | 12,000 |
| [atomic-batch-exploratory.json.gz](atomic-batch-exploratory.json.gz) | 40 | 40,000 |
| [atomic-batch-original-comparison.json.gz](atomic-batch-original-comparison.json.gz) | 32 | 32,000 |
| [buffered-profiler-v2-diagnostic.json.gz](buffered-profiler-v2-diagnostic.json.gz) | 24 | 24,000 |
| [client-affinity-mix32-rep1-overlap.json.gz](client-affinity-mix32-rep1-overlap.json.gz) | 1 | 1,000 |
| [client-affinity-mix32-rep1-separate.json.gz](client-affinity-mix32-rep1-separate.json.gz) | 1 | 1,000 |
| [client-affinity-mix32-rep2-overlap.json.gz](client-affinity-mix32-rep2-overlap.json.gz) | 1 | 1,000 |
| [client-affinity-mix32-rep2-separate.json.gz](client-affinity-mix32-rep2-separate.json.gz) | 1 | 1,000 |
| [client-affinity-mix8-rep1-overlap.json.gz](client-affinity-mix8-rep1-overlap.json.gz) | 1 | 1,000 |
| [client-affinity-mix8-rep1-separate.json.gz](client-affinity-mix8-rep1-separate.json.gz) | 1 | 1,000 |
| [client-affinity-mix8-rep2-overlap.json.gz](client-affinity-mix8-rep2-overlap.json.gz) | 1 | 1,000 |
| [client-affinity-mix8-rep2-separate.json.gz](client-affinity-mix8-rep2-separate.json.gz) | 1 | 1,000 |
| [compute-worker-mix32-rep1-async2.json.gz](compute-worker-mix32-rep1-async2.json.gz) | 1 | 1,000 |
| [compute-worker-mix32-rep1-async4.json.gz](compute-worker-mix32-rep1-async4.json.gz) | 1 | 1,000 |
| [compute-worker-mix32-rep2-async2.json.gz](compute-worker-mix32-rep2-async2.json.gz) | 1 | 1,000 |
| [compute-worker-mix32-rep2-async4.json.gz](compute-worker-mix32-rep2-async4.json.gz) | 1 | 1,000 |
| [compute-worker-mix8-rep1-async2.json.gz](compute-worker-mix8-rep1-async2.json.gz) | 1 | 1,000 |
| [compute-worker-mix8-rep1-async4.json.gz](compute-worker-mix8-rep1-async4.json.gz) | 1 | 1,000 |
| [compute-worker-mix8-rep2-async2.json.gz](compute-worker-mix8-rep2-async2.json.gz) | 1 | 1,000 |
| [compute-worker-mix8-rep2-async4.json.gz](compute-worker-mix8-rep2-async4.json.gz) | 1 | 1,000 |
| [direct-ordinary-confirmation.json.gz](direct-ordinary-confirmation.json.gz) | 112 | 97,024 |
| [direct-ordinary-original.json.gz](direct-ordinary-original.json.gz) | 64 | 64,000 |
| [fresh-projection-diagnostic.json.gz](fresh-projection-diagnostic.json.gz) | 12 | 12,000 |
| [history-batch-diagnostic.json.gz](history-batch-diagnostic.json.gz) | 12 | 12,000 |
| [io-poll-diagnostic.json.gz](io-poll-diagnostic.json.gz) | 8 | 8,000 |
| [read-cpu-exploratory.json.gz](read-cpu-exploratory.json.gz) | 40 | 40,000 |
| [read-cpu-original-comparison.json.gz](read-cpu-original-comparison.json.gz) | 32 | 32,000 |
| [roundtrip-exploratory.json.gz](roundtrip-exploratory.json.gz) | 40 | 40,000 |
| [roundtrip-profile-comparison.json.gz](roundtrip-profile-comparison.json.gz) | 12 | 12,000 |
| [shared-json-exploratory.json.gz](shared-json-exploratory.json.gz) | 40 | 40,000 |
| [shared-json-original-comparison.json.gz](shared-json-original-comparison.json.gz) | 32 | 32,000 |
| [shared-json-profile-comparison.json.gz](shared-json-profile-comparison.json.gz) | 12 | 12,000 |
| [write-stall-observation.json.gz](write-stall-observation.json.gz) | 16 | 16,000 |
| [writer-reuse-diagnostic.json.gz](writer-reuse-diagnostic.json.gz) | 12 | 12,000 |
| [writer-reuse-exploratory.json.gz](writer-reuse-exploratory.json.gz) | 40 | 40,000 |
| [writer-reuse-original-comparison.json.gz](writer-reuse-original-comparison.json.gz) | 32 | 32,000 |

[Evidence verification and reproduction](README.md) · [payload provenance](payload-provenance.json) · [source identities](git-source-identities.json) · [campaign accounting](campaign-accounting.json). Historical records and prospective protocols remain byte-for-byte unchanged.
