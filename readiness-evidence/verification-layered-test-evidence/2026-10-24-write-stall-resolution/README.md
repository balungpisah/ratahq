# Write-stall resolution evidence — 2026-10-24

Read [assessment.md](assessment.md) for the adopted implementation, complete
comparisons, every paired loss, the disclosed profiling-screen correction and
remaining attribution limits. Historical records and prospective protocols are
unchanged. The original macOS observations are not explained by Linux timings.

## Verify and extract

For the separately supplied portable archive, first check its sidecar:

```sh
sha256sum -c ratahq-write-stall-resolution-evidence-20261024.tar.gz.sha256
tar -xzf ratahq-write-stall-resolution-evidence-20261024.tar.gz
cd ratahq-write-stall-resolution-evidence-20261024/readiness-evidence/verification-layered-test-evidence/2026-10-24-write-stall-resolution
sha256sum -c SHA256SUMS
gzip -dc direct-ordinary-original.json.gz > /tmp/ratahq-direct-original.json
gzip -dc direct-ordinary-confirmation.json.gz > /tmp/ratahq-direct-current.json
```

`payload-provenance.json` records each original payload's decompressed SHA256 and
byte count, including failed attempts and check logs. `campaign-accounting.json`
counts completed trials and requests without pooling timings. Every paired
campaign has Markdown/JSON summaries containing every pair, trial and extrema.
Raw profiles retain all collected samples; ordinary reports retain full-body
request timing metadata and sanitized handler telemetry, not response bodies.

`git-source-identities.json` and `local-source-identities.json` resolve archived
source digests. `report-source-verification.json` checks the core/observer/native
source references for each raw report. `commit-log.txt`, build/check statuses and
`direct-ordinary-source-disposition.json` bind the runtime and ordinary executable
identities. The shared-output-cache refusal and subsequent corrected profile
build are retained separately; the refused identical copy measured zero requests.
No executable, private fixture, credential, private client input stream, SQL bound
value, live environment file or response body is distributed in this archive.
Source test fixtures may contain deliberate synthetic secret markers.

The original baseline's reconstruction qualifies its production build graph,
not a byte-exact historical repository/test snapshot. Its provenance is in the
[verified portable original bundle](../2026-10-24-portable-debt-evidence/README.md)
and [preceding root-cause evidence](../2026-10-24-mixed-write-root-cause/README.md).
Those separately sealed bundles are not duplicated here.

## Reproduce the ordinary comparisons

Build both selected source versions on the measurement machine using matched
Rust/Cargo 1.97.1, locked dependencies, release mode,
`CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none`, and no injected Rust flags.
Never compare timings from different machines as one controlled campaign.
The accepted production source is recorded by its exact commit and file hashes;
the ordinary candidate measured here has SHA256
`b6d92429d13be4f332ec40e0c3f50bdbe4d28e57808b811c4319435f40b26fba`.
Do not substitute a profile build or an unverified top-level Cargo output.

Use the [measurement guide](../../../docs/performance-measurement.md) and the
archived orchestration sources. Restore `native-http-confirm.c.txt`,
`native_http_support.py.txt`, `benchmark-native-confirm.py.txt` and the native
helper tests from `sources/` into a separate scratch directory, dropping `.txt`.
Install the repository Python requirements and libcurl development headers.
Set `RATAHQ_BENCH_REPO` to the selected checkout, `RATAHQ_BENCH_SCRATCH` to the
scratch directory, `RATAHQ_NATIVE_HTTP_SOURCE` to its C source, and
`RATAHQ_NATIVE_HTTP_BINARY` to the rebuilt native helper. These runs used GCC
14.2.0 and libcurl 8.14.1. Build with:

```sh
gcc -std=c11 -O2 -Wall -Wextra -Werror -pthread \
  "$RATAHQ_NATIVE_HTTP_SOURCE" -lcurl -o "$RATAHQ_NATIVE_HTTP_BINARY"
```

Run the archived helper tests before timing, overriding their session-local
`BINARY` constant with the rebuilt path when importing the test module. The tests
cover complete body consumption/request IDs, non-success body secrecy and
preventing libcurl retries on a dropped reused connection.

For the direct original comparison:

```sh
python3 "$RATAHQ_BENCH_SCRATCH/benchmark-native-confirm.py" \
  --before /absolute/reconstructed-original-api --after /absolute/candidate-api \
  --stable-statistics --seed-claims 256 --read-limit 64 \
  --cases write:8,write:32,mix:8,mix:32 \
  --requests 1000 --repetitions 8 --output direct-original.json \
  --build-settings 'record exact source, compiler, lockfile, flags and binary hashes'
```

For a separate current comparison, use the current control as `--before`, the
same candidate, and
`--cases read:8,read:32,write:8,write:32,mix:8,mix:32,slow-body:32`.
Each case uses the same client for both sides. Native ordinary cases consume
full response bodies and add one warmup GET per worker; slow-body retains the
existing Python socket fixture with 64 timed reads. Match PostgreSQL 18.6 Alpine,
256 provisioned claims, ANALYZE, fixed 64-row pages, disposable maintenance
settings, CPU quota, four API workers/default cadence61, writer capacity and
page limits. Do not overlap builds, heavy checks or other campaigns.

The common `analyze-rootcause-native-final.py` emits current-comparison checks.
For the original comparison apply the explicitly recorded original +5% write
limit, not its inapplicable −10% current check. Both sets of criteria and the
conditional run sequence are in [direct-ordinary-decision.md](direct-ordinary-decision.md)
and the archived supervisor. Do not reclassify rejected diagnostic campaigns.

Profiler runs include additional observer/emission overhead. Preserve their
separate identities and instrumentation; their timings are not ordinary release
performance. Session-local profile orchestration paths must be rebound in a new
scratch copy, with changes recorded, rather than modifying sealed evidence.

## Delivery boundaries

[PR #11](https://github.com/balungpisah/ratahq/pull/11) carries the proposed work.
Remote observations record actual job status; queued is not passed. The
[security exposure exception](../../../audit/2026-10-24-crypto-bigint-public-verification.md)
does not patch crypto-bigint. The [deployment accounting](../2026-10-24-debt-followup/deployment-accounting.md)
identifies target, signed-image, provisioning, operational evidence and rollout
requirements. No merge or deployment follows from this synthetic evidence.
