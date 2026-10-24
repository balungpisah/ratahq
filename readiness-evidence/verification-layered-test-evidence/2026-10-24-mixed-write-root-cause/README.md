# Mixed-write root-cause evidence — 2026-10-24

Read [assessment.md](assessment.md) for the decision, complete comparison tables,
retained losses and limits. The ten prospective protocol records in this directory
are unchanged. Earlier dated evidence remains unchanged as well.

## Verify the payload

For the separately supplied portable archive, verify its sidecar before extraction:

```sh
sha256sum -c ratahq-mixed-write-root-cause-evidence-20261024.tar.gz.sha256
tar -xzf ratahq-mixed-write-root-cause-evidence-20261024.tar.gz
cd ratahq-mixed-write-root-cause-evidence-20261024/readiness-evidence/verification-layered-test-evidence/2026-10-24-mixed-write-root-cause
```

From this evidence directory:

```sh
sha256sum -c SHA256SUMS
gzip -dc rootcause-native-confirmation.json.gz > /tmp/native-confirmation.json
gzip -dc rootcause-native-original-comparison.json.gz > /tmp/native-original.json
```

`raw-provenance.json` records the decompressed SHA256 and byte count of each raw
report. `log-provenance.json` does the same for retained logs, including failed
builds and rejected experiments. Summary Markdown/JSON retains every trial and
pair; it never pools request percentiles across trials. `duplicate-checkpoints.json`
proves exact reconstruction of complete native checkpoints from their parent
reports, including all samples. There were no incomplete timed campaigns in this
root-cause investigation. Earlier interrupted campaigns remain in the linked
write-attribution evidence.

`git-source-identities.json` resolves every recorded core/observer source digest
to an archived exact source snapshot. `local-source-identities.json` pins local
orchestration, analysis, native-client and test sources. Modified baseline API
sources and their preparation manifest are retained. The original baseline's
production-build-graph qualification comes from the previously verified
[portable source bundle](../2026-10-24-portable-debt-evidence/README.md), rather
than a complete byte-exact historical repository/test tree.

No executable, credential fixture, private input stream, live environment file,
SQL binding, response body or raw plan condition is included. Archived sources
can contain deliberate synthetic secret markers in tests. Those are source code,
not captured runtime credentials.

## Reproduce ordinary comparisons

Use the [measurement guide](../../../docs/performance-measurement.md) to build
both API binaries on the measurement platform with matched Rust/Cargo, lockfile,
release profile and flags. Do not compare timings across machines as one campaign.
Use `commit-log.txt`, build-status records and source-identity manifests to select
the exact variant. Do not substitute a profiling binary for an ordinary one.

The optional native client needs a C compiler, pthreads and libcurl development
headers/libraries. These measurements used GCC 14.2.0 and libcurl 8.14.1. Restore
`native-http-confirm.c.txt`, `native_http_support.py.txt` and
`benchmark-native-confirm.py.txt` from `sources/` to a scratch directory with the
`.txt` suffix removed. Do not edit the sealed evidence files. For example:

```sh
gcc -std=c11 -O2 -Wall -Wextra -Werror -pthread \
  "$RATAHQ_BENCH_SCRATCH/native-http-confirm.c" -lcurl \
  -o "$RATAHQ_NATIVE_HTTP_BINARY"
python3 "$RATAHQ_BENCH_SCRATCH/benchmark-native-confirm.py" \
  --before /absolute/current-ratahq-api --after /absolute/candidate-ratahq-api \
  --stable-statistics --seed-claims 256 --read-limit 64 \
  --cases read:8,read:32,write:8,write:32,mix:8,mix:32,slow-body:32 \
  --requests 1000 --repetitions 8 --output native-confirmation.json \
  --build-settings 'record exact compiler, source, lockfile, flags and both binary hashes'
```

Set `RATAHQ_BENCH_REPO` to the checked-out repository,
`RATAHQ_BENCH_SCRATCH` to that scratch directory,
`RATAHQ_NATIVE_HTTP_SOURCE` to its C source, and
`RATAHQ_NATIVE_HTTP_BINARY` to the newly compiled helper. Install the checked-in
Python requirements. Restore the exact benchmark core from its digest mapping
if reproducing from archived snapshots. The wrapper imports that core from the
repository and always owns its disposable database; it accepts no live DB URL.

Run the archived three-test helper suite before timing. Its `BINARY` module
constant identifies this session's original scratch path; import the test module
and set `BINARY` to the rebuilt helper before running its unittest suite on another
machine. Tests cover full body consumption/request IDs, non-success body secrecy,
and prevention of libcurl's retry on a dropped reused connection.

The six ordinary cases use native libcurl HTTP/1.1 with full body consumption;
the slow-body fixture deliberately uses the existing Python socket driver. Each
variant uses the same client within each case. Native requests have one outgoing
header attempt and one prerequisite callback; failures are retained. Each timed
successful native request is joined to sanitized server telemetry by a validated
request ID. Handler time is rounded to milliseconds and ends before full network
body consumption, so it is not interchangeable with client time or an additive
percentile decomposition.

Each database has 256 genuinely provisioned seed claims, ANALYZE, a fixed 64-row
read limit and 32 core warmup reads. Native ordinary cases additionally warm one
GET per worker to establish connections. Keep PostgreSQL 18.6 Alpine, disposable
maintenance controls, quota, worker count, pool sizes and runtime cadence matched.
Builds and heavy checks must finish before timing starts. These synthetic loopback
and tmpfs measurements do not establish deployment capacity.

For the original-baseline comparison, run a separate campaign with the original
reconstructed binary as `--before` and `--cases mix:8,mix:32`. Keep its measurements
separate from the current-versus-candidate campaign and from Python-driven runs.

## Retained context

- [Earlier write-attribution findings and full saturation/paced comparisons](../2026-10-24-write-attribution/assessment.md)
- [Initial delivery assessment and deployment/admission requirements](../2026-10-24-debt-followup/assessment.md)
- [PR #11](https://github.com/balungpisah/ratahq/pull/11)
- [Observed dependency-audit failure](rootcause-ci-audit-failure.json) and [V2 CI observation](rootcause-ci-v2-observation.json)

No merge, deployment, production-capacity claim or attribution of the individual
macOS pauses follows from this evidence. The CI observations distinguish the
earlier diagnostic success, candidate audit failures and unfinished jobs.
No subsequent head is assumed successful.
