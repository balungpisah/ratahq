# Independent native HTTP client — 2026-10-24

Status: prospective, after the complete 40-trial shared-response experiment.

The shared-response version failed the read/32 tail gate (+28.32%), despite
mixed-write p99 improvements of 10.51%/21.90%. Write-only controls also varied
substantially in that campaign (retain every trial; do not attribute the apparent
13.90% write-only gain to unchanged write code). Neither sharing version has
passed ordinary acceptance. No full confirmation campaign is authorized by its
gate outcome; current20511 is restored as the normal binary while investigating.

Separate server handler latency from client-through-full-body latency. Retain
all sanitized HTTP telemetry durations, not just the existing bounded event ring.
Server telemetry ends after response construction, not after body consumption.

Build a small native libcurl/pthread load generator, independent of Python's GIL.
It must consume each complete response body, use the same per-worker request
sequence and real provisioned bearer/claim bindings, and preserve every index,
status, duration and response-byte count. Prepare private request input before
timing and pass it only through stdin; never write it to evidence. One warmup GET
per native worker establishes keep-alive connections, in addition to the core
fixture's32 warmups; record that difference. A barrier starts the native workers
after all warmups. No timing is pooled with earlier Python-client campaigns.

Block internal libcurl retries at its pre-request callback and count actual
outgoing header attempts. Only exactly one attempt can be healthy. Test this
against a server that drops a reused connection, test non-200 reporting without
body retention, and test full-body byte accounting. Disable proxies/redirects.
Only numeric metadata and fixed classifications are retained. Native request
buffers contain ephemeral credentials and remain private in process memory.

First compare current20511 and the frozen shared-response ordinary binary in
two AB/BA pairs of read/32, mix/8 and mix/32, 1,000 requests, analyzed256 seeds,
fixed64 rows. All core replay/admission/restart/preflight checks remain mandatory.
Record client/server latency distributions separately and native-client CPU;
this is a new, explicitly different controlled campaign. Use it to test client
measurement limits and locate response/queue delay, not to erase the earlier
failed acceptance results or declare a production fix from two pairs.
