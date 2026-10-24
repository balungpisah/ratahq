# Buffered profiler remeasurement — 2026-10-24

History interaction 9b14db6 failed the declared instrumented gate: mutation
mean during reads -16.2033% / -7.9968% at mixed8/32, requiring -10% at both.
All twelve trials remain failed evidence; no ordinary acceptance ran. Its
new production changes were reverted. A candidate mixed32 mutation lasted
113.98 ms, including 105.51 ms in the projection/journal call. Recorded SQL
execution maxima were below 6 ms; that interval had 1.33% host steal, with
zero cgroup throttling, reclaim, major-fault or memory-limit-event deltas.
Its lower-level cause is NOT established as host steal or a database lock.

Inspection found a separate measurement defect: opt-in profile emitters pass
serde_json::Value directly to eprintln, streaming tokens to unbuffered stderr
while holding its lock. A fixed-payload 1000-event Rust probe under strace
recorded 78000 write calls; formatting the same events to String first made
2000. This syscall-count control is not application timing evidence, and does
not prove the cause of that specific 114 ms pause. Ordinary HTTP telemetry
already formats its JSON line first and is unaffected by this emitter defect.

Correct all three opt-in emitter modules (API has two emitters) to format each
complete JSON line before eprintln. Keep fields, clocks, event counts, sink,
collector, trace matching and filtering unchanged. No asynchronous/drop-on-full
logger. Rebuild BOTH the writer-reuse 3f37e25 control and history-batch 9b14db6
candidate with exactly this cfg-only correction, matched compiler/flags and
retained source manifests. Restore 9b14db6 production bytes only as the
candidate for this new measurement design; the earlier diagnostic remains a
failure. Ordinary candidate runtime bytes and acceptance criteria do not change.

Run affected profiler tests/compile checks and verify emitted events are still
complete/parseable in the fixture. Four fresh AB/BA pairs each write8/mix8/mix32,
24 trials, 1000 requests, analyzed256seed/fixed64 pages, nativefullbody, unchanged
4CPU quota/default4workers/cadence61/compute2/writer3. Same full stall observer.
Require >=10% lower median per-trial mean mutation during the read cohort at
both mixed levels. Report total and per-phase time, syscw deltas and all outliers.
Do not combine these timings with earlier instrumented campaigns.

If that diagnostic passes, use the ordinary 9b14db6 candidate for the unchanged
four-pair current c864 screen, eight-pair original f074 mixed comparison and
eight-pair fresh all-seven-case current confirmation. Current requires >=10%
lower mixed-write p99, goodput>=-3%,read p99<=+5%; original requires write p99
<=+5%,goodput>=-3%,read p99<=+5%. Every trial remains; no retries/exclusions or
builds/heavy checks during timing. Earlier ordinary failures remain failures.
If this new design fails, stop its acceptance pipeline and revert the unaccepted
production changes. This is a single prospective measurement correction,
not repeated reruns until the prior diagnostic passes.
