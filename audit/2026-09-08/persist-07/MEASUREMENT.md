# PERSIST-07 — peak RSS and p95 write time on named hardware (2026-09-08)

PERSIST-07 asked for "representative peak RSS and p95 write time on named hardware". Until
2026-09-07 that could not be produced: the deployed image did not serve contribution writes,
so the CLOSE-05 attempt fell back to `POST /api/v1/token` and **6,169 of its 6,208 requests
were rate-limited 429s**. It measured the rate limiter, not the write path.

The host was rebuilt by clean cut on 2026-09-07 and now serves the contract, so this is the
first measurement of the thing the ticket actually names.

## Hardware and deployment

`sabrang-dev-01`, Hetzner `cx23`: **2 vCPU, 3.7 GiB RAM, no swap**, Ubuntu 24.04, x86_64.
Revision `98931a3`. Docker Compose project `sabrang-development` with PostgreSQL 17, Caddy
2.10 and the release runtime image. Load applied through the private edge with pinned TLS.

## Method

`scripts/development/stress-local-stack.py`, 8 workers, 4 subjects, 90 s write / 45 s read /
45 s mixed, 64-way replay. Each worker is its own consumer client exchanging the demo
credential for a bearer token, exactly as `ratahq-consumer` does. The shell BFF is bypassed
deliberately: its rate limiter is a feature, and rate-limiting the load was what invalidated
the earlier attempt. Container memory and CPU were sampled every few seconds throughout
(25 samples).

Two prerequisites had to be created on the host first: the `consumer` image stage was never
built there, and the demo application was pre-approved but never onboarded, so token exchange
returned `invalid-client`. Onboarding used the manager credential over the API container's
loopback, keeping management off the edge.

## Write path — the number the ticket wanted

| | |
| --- | --- |
| duration | 90.3 s |
| requests | 3,039 |
| status | **3,039 × 200** — no 429, no 5xx |
| throughput | 33.7 rps |
| p50 | 236.9 ms |
| **p95** | **283.4 ms** |
| p99 | 306.3 ms |
| max | 350.6 ms |

Read phase for comparison: 2,931 requests, all 200, p95 207.5 ms, 65.0 rps.

## Peak RSS

| Container | Peak RSS (MiB) | Peak CPU (%) |
| --- | --- | --- |
| **ratahq** | **10.8** | 88.25 |
| **postgres** | **177.3** | 78.82 |
| prometheus | 29.4 | 3.74 |
| caddy | 19.2 | 15.41 |
| alertmanager | 14.3 | 4.01 |
| shell | 1.1 | 6.10 |

Total peak across all six containers is about **252 MiB against 3.7 GiB**, roughly 7%. The
service itself holds 10.8 MiB under sustained write load; PostgreSQL dominates, as expected
for a durable ledger. Neither CPU saturated a full core pair, so this is not a memory-bound
deployment at this shape.

## Concurrency and durability held under load

All eleven verdicts passed, including the ones that matter for correctness rather than speed:

- `replay_one_effect` — 8 senders replaying identically produced **one** distinct success body,
  and a divergent replay was refused `409 idempotency-conflict`.
- `passport_accounts_for_every_admission` — the owner-presented Passport of every subject
  accounts for exactly the accepted admissions.
- `write_throughput_flat` — the last third of the write phase held up against the first third,
  so throughput did not decay as the ledger grew.
- `no_restarts` — 0 restarts across all six containers.
- `readiness_held` — 25 of 25 `/readyz` samples returned 200 during load.
- `no_server_errors` — no 5xx in any phase.

Final ledger state: 3,751 accepted admissions, 4,158 active signals, 22 Passport pages.

## What this does not establish

- One shape on one host. Not a capacity model, and not an SLO.
- 8 workers over 90 s on a 2 vCPU box. It does not locate the knee, the saturation point, or
  behaviour under memory pressure, and no multi-GiB state was allocated.
- PostgreSQL peaked at 177 MiB against a 3.7 GiB host with **no swap**. Headroom is ample here
  but untested near the limit; the aggregate-capacity modelling half of PERSIST-07 — nested
  collection and history expansion against backend limits — is still argument, not measurement.
- Sustained multi-hour behaviour, restart-under-load, and concurrent backup are unmeasured.

---

# Saturation ramp (2026-09-08, same host and revision)

The section above measured one load shape and named "does not locate the saturation knee" as a
residual. This ramp locates it. Same host, same method, write phase only varied by worker count.

| workers | rps | p50 | p95 | p99 | max | api CPU% | pg CPU% | pg MiB | status |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 8 | **33.3** | 238 ms | 284 ms | 307 ms | 370 ms | 74.9 | 64.0 | 190 | all 200 |
| 16 | 30.9 | 514 ms | 598 ms | 627 ms | 670 ms | 77.4 | 72.3 | 206 | all 200 |
| 32 | 27.1 | 1,179 ms | 1,311 ms | 1,381 ms | 1,426 ms | 87.1 | 67.7 | 235 | all 200 |
| 48 | 24.6 | 1,949 ms | 2,117 ms | 2,260 ms | 2,326 ms | 84.3 | 71.8 | 238 | all 200 |

## The knee is at or below 8 workers, about 33 rps

Throughput does not rise with concurrency — it **falls**, from 33.3 rps at 8 workers to 24.6 at
48. Latency meanwhile grows almost linearly with worker count: roughly 240 ms, 514 ms, 1,179 ms,
1,949 ms at p50. That is congestion past saturation, not headroom. Beyond 8 concurrent writers
this deployment is not doing more work; it is queueing, and paying about 40 ms of added p50 per
additional worker.

Anything above 8 concurrent writers on this hardware buys nothing and costs latency.

## It is CPU-bound, not memory-bound

Combined API and PostgreSQL CPU sits between 139% and 155% of the 200% two cores provide, with
the rest of the host taking the remainder. PostgreSQL memory moves only from 190 MiB to 238 MiB
across a six-fold increase in concurrency, against a 3.7 GiB host and a 1 GiB container limit.

**More RAM would change nothing here. More cores would.** The earlier residual worried about
memory pressure near a 3.7 GiB limit with no swap; this ramp shows that limit is nowhere near
the binding constraint at this shape.

## Degradation is graceful

Every request at every step returned **200**. No 5xx, no timeouts, no rate limiting, and zero
container restarts across the whole ramp. `/readyz` answered `ready` immediately afterwards, and
the API settled back to 27 MiB. Past its knee this deployment gets slower and stays correct,
which is the desired failure mode for a ledger.

## The neighbour was unaffected

`raya-rehearsal` shares this host. Sampled after every ramp step it stayed at 0.1–1.1% CPU and
60–98 MiB, unchanged from its idle baseline. Saturating RataHQ did not starve it.

## Still not established

- One host, one write shape, four points. Not a capacity model, and still not an SLO.
- The knee is bracketed at "8 or fewer" rather than located precisely; steps below 8 were not
  run, so the true optimum could be 4 or 6.
- Multi-hour sustained load, restart-under-load, concurrent backup, and behaviour with a ledger
  orders of magnitude larger remain unmeasured.
- Nested collection and history expansion against backend limits is still derived and fenced
  in-repo rather than measured at scale.
