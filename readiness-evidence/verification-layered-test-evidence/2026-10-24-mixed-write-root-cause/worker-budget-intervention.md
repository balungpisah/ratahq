# Executor worker budget intervention — 2026-10-24

Status: prospective, after six complete independent native-probe trials and
before this configuration experiment.

The independent native SELECT 1 round trip also slowed during read cohorts:
mean 0.51–0.76 ms versus 0.27–0.29 ms afterward at mix/32; mix/8 was 0.62–0.75 ms
versus 0.26–0.31 ms. This is shared endpoint/host delay outside the API executor.
It explains part, not all, of the larger commit awaits. The API's thread run-queue
wait also rose during the read burst. Pool acquisition was already ruled out as
the major wait. A four-CPU quota covers API, PostgreSQL and the load generator
on this machine; it is not four cores reserved exclusively for the API.

Use the unchanged ordinary candidate 20511ed9 with the existing, supported
TOKIO_WORKER_THREADS configuration. Compare four versus two API executor workers,
with no extra worker, connection, query or runtime policy. Use balanced order
4,2,2,4 for each case: read/8, read/32, write/32, mix/8 and mix/32; 1,000 requests,
analyzed 256 seeds and fixed 64-row pages. Core checks and no-retry transport
remain unchanged. Trial metadata records worker count explicitly. This is a
same-binary configuration experiment; the single candidate SHA is intentional.
Do not mistake its configuration labels for separate source binaries.

Test whether lowering API parallelism reduces mixed-write tails while preserving
read throughput within 3% and read p99 within 5%. Retain all trials and losses.
A result here identifies sensitivity to a colocated CPU budget, not a universal
production worker setting; a deployment's database/load-generator placement and
CPU allocation differ. Do not hard-code a machine-specific cap in the runtime
based only on this experiment.
