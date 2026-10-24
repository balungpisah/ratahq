# Remaining-debt evidence — 2026-10-24

Start with [the assessment](assessment.md). It distinguishes local fixes, unresolved performance findings, actual remote CI failures and deployment prerequisites. The code candidate is `33afae5fa89e2ec09e8abdc75f7889adb23f313a`; the evidence commit changes no runtime source.

- [Premeasurement protocol](protocol.md): eight repetitions of the reconstructed baseline versus the original `f2ebef5` candidate on Linux.
- [Delivery protocol](delivery-validation-protocol.md) and [audit amendment](audit-protocol-amendment.md): four separate repetitions of `f2ebef5` versus the final dependency-patched candidate.
- [Original-runtime results](original-runtime-results.md) and [delivery-runtime results](delivery-runtime-results.md): every paired ratio, all scenario medians and complete per-trial ranges. Their corresponding summary JSON files retain exact paired absolute values.
- `original-runtime-ab.json.gz` and `delivery-runtime-ab.json.gz`: complete, unmodified harness JSON, including every request sample, outlier, diagnostic, replay/restart check and resource sample. Compression changes no JSON bytes. Raw JSON digests appear in the summaries and provenance/validation records; compressed-file digests appear in `SHA256SUMS`.
- [Write diagnostics](write-diagnostics.json): phase counters for every write/mixed Linux pair, plus the two named historical macOS outlier pairs. Aggregate mutation and service-lock timings locate waits but do not identify PostgreSQL, host-I/O or scheduling causes. Lock instrumentation covers different read ownership paths in the two implementations; aggregate lock counts are not per-write equivalence evidence.
- [Remote CI](remote-ci.json) and `remote-job-*-failure.txt.gz`: observed job/step outcomes and targeted failure excerpts for actual main verification run `40000412076`.
- [Deployment accounting](deployment-accounting.md): executed preparation, the current-source admission refusal and exact remaining target/authorization/evidence requirements.
- [Validation](validation.json), audit JSON and compressed logs: actual checks, identities, successful final test counts and preserved interrupted validation attempts. Interrupted checks were rerun; no benchmark trial or campaign was retried or excluded.

The [earlier portable bundle](../2026-10-24-portable-debt-evidence/README.md) remains unchanged. It contains the original macOS raw campaign, reconstructed baseline source and exact original baseline executable. Both new Linux builds used Rust/Cargo 1.97.1, release/locked, no injected Rust flags and `CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none`. The baseline source qualifies its original production binary graph, not a byte-exact historical repository or a baseline test suite. The new campaigns use separate source/output paths and executable hashes; they are never pooled with macOS results or with each other.

## Verify and inspect

From this directory:

```sh
sha256sum -c SHA256SUMS
debt_inspect_dir=$(mktemp -d)
gzip -dc original-runtime-ab.json.gz > "$debt_inspect_dir/original.json"
gzip -dc delivery-runtime-ab.json.gz > "$debt_inspect_dir/delivery.json"
python3 analyze.py "$debt_inspect_dir/original.json" "$debt_inspect_dir/original-summary.json" "$debt_inspect_dir/original-results.md"
python3 analyze.py "$debt_inspect_dir/delivery.json" "$debt_inspect_dir/delivery-summary.json" "$debt_inspect_dir/delivery-results.md"
```

`shasum -a 256 -c SHA256SUMS` is an alternative on macOS. The analyzer validates every timed status, admission/replay/restart check, zero preflight refusals, all 520/32/488 slow-body fixtures and the exact expected trial count before computing medians. It never pools request p99 values or drops outliers. See each JSON summary for raw-source SHA256; the decompressed bytes must match it.

Local `--smoke`/profiler checks, full workspace tests, remote verification, deployed-system checks and production capacity are distinct evidence. No new push, PR, release or deployment is included in this record.
