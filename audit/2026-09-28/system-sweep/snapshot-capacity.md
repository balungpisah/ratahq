# Authority snapshot runtime envelope — 2026-09-28

The old store ceiling (512 MiB) matched the whole Kubernetes process limit. It was
checked only after staging clones and complete serialization. The regression in
`snapshot-capacity-before.txt` shows an 8 MiB authority payload was accepted for
encoding before the repair.

## Enforced limits

- Ordinary canonical authority payloads: 4,194,304 bytes across all six components.
- Recovery canonical payloads: 6,288,381 bytes, with 8,388,608 encoded bytes maximum.
- HTTP admission: 64 total slots, 32 reads and 32 writes; Passport remains 16 pages.
- Management token issuance and authenticated client lifecycle operations may use
  the reserve. Ordinary registration/consumer issuance cannot. Trusted local
  recovery uses `commit_recovery`; it cannot bypass the hard ceiling.

Borrowed counting serialization short-circuits before staging copies and before
candidate JSON/signing allocations. Oversized growth restores the live checkpoint
without publishing or poisoning. The store rejects oversized writes, PostgreSQL
reads use one MVCC `CASE` expression to avoid transferring oversized historical
rows, and service decoding checks input length before JSON parsing. Existing
version-8 encoding and signatures are preserved; no history is dropped.

## Measurement method

The opt-in `snapshot_capacity_profile` drives the real `PersistedService` staging,
publication, rollback, and startup revalidation with `InMemoryStore`. Each fixture
adds application registry records/credentials, identity application facts/events,
PDP contexts and policies, and up to 400 tokens/assertion replays (below the
configured management client's retention share). Every accepted state is restarted
five times and checked. Twenty full-state commits share a mutex with four readers;
read latency includes mutex wait. These reads measure lock contention, not Passport
query work. Each process holds and touches 256 MiB of background memory to reserve
space for bodies, decoded commands and Passport pages during the authority ramp.

The runtime container has a 512 MiB memory/swap ceiling, one CPU quota, and no
network. Compilation happens in a separate unrestricted build container. The host is an Apple M1 Pro with 16 GiB RAM. Its
Docker daemon is Linux aarch64 with 8 virtual CPUs and 8,319,770,624 bytes available.
Numbers from this local shared host are fixture measurements, not production SLOs.
They do not prove all possible authority shapes, startup configuration footprints,
or PostgreSQL/HTTP latency; the deployed CLOSE-05 gate remains necessary.

```sh
docker build -f audit/2026-09-28/system-sweep/snapshot-capacity.Dockerfile \
  -t ratahq-capacity-sweep:20260928 .
docker run --rm --network none --cpus 1 --memory 512m --memory-swap 512m \
  -e RATAHQ_CAPACITY_COUNT=1700 ratahq-capacity-sweep:20260928
```

Run each count in a fresh container, sequentially, so peak RSS belongs to that
fixture. `VmHWM` comes from the Linux kernel; p95 is the sorted observed sample
percentile. No large fixture is allocated directly in the host process.

## Results

All eight final containers exited 0 without OOM. The 2,300-application fixture
reached 98.1% of the hard raw budget and 98.1% of the encoded budget, at 359.8 MiB
peak RSS **including** the 256 MiB background reservation. The 2,500-application
proposal was refused before publication; its post-refusal state remained the
small initial checkpoint. Its write/restart timing is therefore omitted below.

| Added applications | Raw payload MiB | Encoded MiB | Budget class | Peak RSS MiB | Write p95 ms | Read p95 ms | Restart p95 ms |
|---:|---:|---:|---|---:|---:|---:|---:|
| 0 | 0.010 | 0.014 | ordinary | 264.3 | 15.6 | 6.6 | 4.7 |
| 500 | 1.468 | 1.958 | ordinary | 285.6 | 280.7 | 167.8 | 225.4 |
| 1,000 | 2.694 | 3.593 | ordinary | 306.8 | 426.3 | 353.0 | 587.0 |
| 1,500 | 3.920 | 5.228 | ordinary | 321.0 | 734.5 | 561.6 | 392.1 |
| 1,700 | 4.411 | 5.882 | recovery reserve | 329.8 | 504.3 | 429.3 | 521.9 |
| 2,000 | 5.146 | 6.863 | recovery reserve | 356.7 | 425.8 | 403.0 | 934.1 |
| 2,300 | 5.882 | 7.844 | recovery reserve | 359.8 | 353.6 | 344.7 | 833.4 |
| 2,500 | 0.010 | 0.014 | refused | 286.8 | — | — | — |

All profile publications use the recovery path to exercise the hard envelope;
“ordinary” above means the fixture also fits the normal 4 MiB admission budget.
Read samples are contending authority reads, not HTTP/Passport throughput. Each
percentile selects sorted index `floor(0.95 * n)` capped at `n-1`: with 20 writes
and five restarts this is the observed maximum. Small sample counts and competing
host work explain the non-monotonic latency; these are not universal SLOs.

Before replacing the per-byte `format!` hex allocations, the same 1,500-application
fixture measured 2,098.0 ms write p95 and 2,470.7 ms restart p95; afterward it measured
734.5 ms and 392.1 ms. Raw and encoded byte counts are identical across all matching
before/after fixtures. See `capacity-before-hex-*.txt` and `capacity-*.txt` for the
full observations. The optimization preserves the signing transcript and uses
`hex 0.4.3`, already present in the Rust lockfile; no Rust dependency version changed.

Final build image identifier:
`sha256:9fe5cbc1eb526858cd13ea8b2016abd696687a6fe03f1504b06869ae5ae18918`.
The exact runtime commands and exit codes are in `capacity-runs.json`.

The chosen bounds leave measured headroom in this fixture rather than claiming a
mathematical worst-case allocator bound. Large populations that need more state or
higher throughput require incremental persistence and a fresh admission decision.
