# Write attribution evidence — 2026-10-24

Read [assessment.md](assessment.md) for the findings, full conditions and limits. All historical
records remain unchanged. The committed protocol files record each experiment
before measurement, including prospective changes in fixture/statistics controls.

The final ordinary comparison uses an analyzed 256-claim ledger, fixed 64-row
pages, eight AB/BA pairs and matched Linux builds. Saturation and 80-request/s
paced results are separate campaigns. Diagnostics, rejected hypotheses and
interrupted attempts remain separate as well; no timings are pooled across
machines, fixtures or instrumented/ordinary builds.

## Verify and inspect

The portable archive preserves repository-relative paths and includes the guide
and current benchmark sources pinned in portable-layout.json. From the directory
containing the archive and its SHA256 sidecar:

```sh
sha256sum -c ratahq-write-attribution-evidence-20261024.tar.gz.sha256
tar -xzf ratahq-write-attribution-evidence-20261024.tar.gz
cd ratahq-write-attribution-evidence-20261024/readiness-evidence/verification-layered-test-evidence/2026-10-24-write-attribution
```

From this extracted evidence directory:

```sh
sha256sum -c SHA256SUMS
gzip -dc write-warm-saturation.json.gz > /tmp/write-warm-saturation.json
gzip -dc write-warm-paced.json.gz > /tmp/write-warm-paced.json
```

raw-provenance.json pins the original decompressed SHA256 and byte length of
every raw report, including failed/incomplete reports. log-provenance.json does
the same for retained logs. Summary JSON/Markdown includes every completed pair,
trial, extrema and correctness results, not pooled-request percentiles.

source-identities.json maps recorded harness/observer digests to exact archived
Git source snapshots. The initial external-only observer was developed before
its own launch-hash field existed; this limitation is explicit in the assessment.
All subsequent observer source digests are resolved to archived source.
The profile baseline source manifest, modified source files and preparation/build
scripts qualify the profiling reconstruction. The original baseline build-graph
qualification is inherited from the checked portable source bundle in the earlier
2026-10-24 portable-debt-evidence directory; it is not a full historical tree.

No executable, live configuration, credential fixture, SQL parameter, response
body or raw plan condition is included. sources/ contains repository source code
and local orchestration code. Some source tests intentionally contain synthetic
secret markers; those are test code, not captured runtime credentials.

See the repository [measurement guide](../../../docs/performance-measurement.md) for commands and interpretation.
The benchmark always owns its disposable database and does not accept a live
database URL. Build both sides on the measurement platform with matched settings;
do not compare elapsed timings from different machines as one controlled campaign.

The final ordinary campaigns completed 176 trials / 161,024 timed requests. Saturated mixed-write p99 remains worse (+39.01%/+88.31%); this evidence does not claim it fixed. See the assessment for margins, every rejected experiment, the interrupted run and exact CI scope.

## Prospective protocols

- [paced-protocol.md](paced-protocol.md)
- [pool-intervention-protocol.md](pool-intervention-protocol.md)
- [protocol.md](protocol.md)
- [read-yield-placement.md](read-yield-placement.md)
- [read-yield-protocol.md](read-yield-protocol.md)
- [receipt-plan-inspection.md](receipt-plan-inspection.md)
- [response-size-and-rate-protocol.md](response-size-and-rate-protocol.md)
- [stable-statistics-protocol.md](stable-statistics-protocol.md)
- [statistics-intervention-protocol.md](statistics-intervention-protocol.md)
- [subphase-protocol.md](subphase-protocol.md)
- [warm-ledger-protocol.md](warm-ledger-protocol.md)
- [writer-planning-protocol.md](writer-planning-protocol.md)
