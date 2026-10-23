# Local verification and gate-parser closure — 2026-10-24

The user requested completion on this machine without administering the Symbolic pool. Local application verification is complete, including the previously unexecuted full static/documentation and coverage gates. **Remote application CI, deployment admission and production capacity remain separate, unestablished results. The write-performance finding remains unresolved.**

This supplements the [comparative assessment](../2026-10-24-debt-followup/assessment.md) and [publication record](../2026-10-24-debt-publication/README.md); those historical records remain unchanged. All earlier timing samples, outliers and campaign boundaries remain intact. No new performance campaign was run during these checks.

## Source and executed checks

Full static, SDK, readiness, Contextual Passport and coverage checks ran at `f9239fdd0ac14831a9cc24ad9c627352d24dcbda` in a clean local clone, using Rust/Cargo 1.97.1 on Linux x86_64. The subsequent gate fix is `4d5188bf6451b8ca23dcf17796d60d222c9cd7b5`; its real named-test callers and regression suite were then exercised. Production Rust source and lockfile inputs have not changed since `33afae5fa89e2ec09e8abdc75f7889adb23f313a`. The commit containing this record adds evidence and its index only.

| Check | Actual result |
| --- | --- |
| `scripts/verify.sh` | Passed, including engine/oracle static checks, release/locked/no-run profiler compilation, Rustdoc and the full research-oracle release suite/documentation aggregate. |
| Both lockfile vulnerability audits | Passed with no vulnerabilities or warnings emitted; 1,351 advisories loaded. |
| Elixir SDK | Format and warnings-denied compilation passed; 51 tests passed. Expected negative TLS cases remain in the log. |
| Python dependency/benchmark/preflight helper regressions | Passed. |
| Readiness | All three row gates passed, including live recovery, layered tests, PostgreSQL parity and requirement-map integrity. |
| Contextual Passport | Aggregate passed; one service suite and one disposable-PostgreSQL workspace run. Workspace: 1,342 passed, zero failed/ignored. This overlaps prior workspace coverage and is not 1,342 new distinct requirements. |
| Engine library coverage | Passed the unchanged 80% threshold: LCOV has 61,223/73,958 lines hit, 82.7808%. |
| Production-consumer | All 13 required leaves have passing executions across the retained attempts; see the precise accounting below. |
| Named-test parser | Seven regression tests passed after the old parser failed the uncaptured-output case. All four real caller scripts (process, observability, contribution authority and contribution lifecycle) passed. |
| Local CI environment | Complete image built with the documented session-CA adaptation; image ID `sha256:cc6729c38543f071740dc104fcf419d30c556a567cfe399a05e0a3463a7d2465`. |
| Local isolation | Disposable job container passed 4-CPU/13-GiB/8192-process bounds, constrained nested-child limits, PostgreSQL TCP/database checks and nested cgroup ownership. |
| Admitted network checks | Base-SHA script bytes matched current source; both the workspace and local CI-image container reported `APPLICATION_NETWORK_UNREACHABLE`. |

The local isolation probe ran in one owned disposable container. No host Docker socket was mounted into it, so its host-socket-detachment branch was not exercised locally. This does not attest two concurrent Symbolic slots or that host's configuration. The real remote first-slot isolation result is recorded separately below.

Exact commands, settings, source IDs, elapsed times and exit statuses are in [initial results](initial-results.json), [corrected environment results](rerun-results.json) and [post-fix results](post-fix-results.json). [The summary](verification-summary.json) retains their scope and limitations. Wrapper/runner text and both temporary Dockerfiles are evidence of the actual local setup, not repository entry points to install or production deployment inputs.

## Retained failures and demonstrated fixes

The initial full CI-image build could not resolve the configured proxy hostname inside its build container. Mapping that hostname to the session proxy's resolved address fixed DNS. The next attempt reached TLS verification and refused the absent session CA. The completed local CI-image build adds only the configured public session CA/store update in a temporary context. Its original failed attempts and final successful build are retained in `debt-full-ci-image-build*.log.gz`.

The local isolation attempt started its nested daemon but its pull failed because sudo did not preserve proxy variables. A sudo environment rule confined to the disposable container fixed that prerequisite; the corrected probe passed. No repository isolation script changed. The original and corrected logs remain in `debt-local-isolation*.log.gz`.

The first production aggregate passed postgres, contract, public-contract, surface and config, then stopped at packaging because Cargo in the application builder lacked the session CA. A temporary Dockerfile mounts the host trust bundle read-only and sets `CARGO_HTTP_CAINFO` for that build. TLS verification remains enabled. The repository Dockerfile, source build graph and runtime-image CA contents are unchanged. Runtime, shell and consumer packaging checks subsequently passed.

The first readiness/Contextual Passport attempts also failed because the shared Cargo target directory lacked the checkout-local path expected by the process gates. An ignored local `engine/target` symlink made that cache reachable at the expected path; the corrected aggregates passed. This is a local cache-layout adjustment, not a shipped compatibility interface.

The corrected production continuation passed packaging, runbook, readiness, reviews and diff-hygiene, then exposed a genuine verification bug: the first process test exited successfully with exactly one pass, but uncaptured child HTTP logs separated `test NAME ...` from its final `ok`. Both the named-test helper and process wrapper still required same-line success, although the workspace gate already handled split output.

Commit `4d5188b` admits an exact test-name start only together with Cargo success and the unchanged one-pass/zero-failed/zero-ignored summary. The parent requires the helper's success sentinel. Zero tests, missing/wrong/prefixed names, ignored/failed/multiple-test summaries and nonzero Cargo exit still refuse. Explicit serial harness execution keeps the observed output shape exercised by routine CI. The seven black-box regression tests are wired into the existing production-consumer job. This adds no permissions, runner privileges, network grants or release triggers. Real process, contract-audit and observability gates then passed, followed by both other named-test caller scripts.

There was **no single uninterrupted successful `all` aggregate**: the five original leaves, five corrected continuation leaves and three post-fix leaves together cover all 13. [Per-leaf source/log accounting](production-consumer-leaves.json) and the failed aggregate exit statuses remain available. No failed attempt was reclassified as passing. Unaffected completed checks were not rerun just to erase those failures.

Only owned Cargo caches and explicitly identified task-created BuildKit cache records were cleaned. Before cleaning their build trees, the measured Linux baseline and original candidate executables were copied and rehashed; both still match their recorded identities. The final measured delivery executable also retains its original hash. No global Docker prune, data reset, provisioning mutation or Step 13b extraction occurred.

## Remote and deployment boundaries

[PR #11](https://github.com/balungpisah/ratahq/pull/11) is the review path. At the retained [prepublication snapshot](remote-prepublication.json), its `f9239fd` [run 40027785509](https://github.com/balungpisah/ratahq/actions/runs/40027785509) had passed environment preparation and `Isolated Docker (1)`, while `(2)` remained queued. The dependent application jobs had not started. This is not a passing remote workflow. Publishing the gate fix and this evidence can supersede that predecessor under the existing concurrency policy; use the PR's final-head checks for the later state.

The actual environment job installed Node 18.19.1 and Rust/Cargo 1.97.1 and published `ghcr.io/balungpisah/ratahq-ci@sha256:f8cf7c746e6315dfa6a545ad75acb937fec864a274115236770dd22c281a69ee`. [Targeted proof](debt-remote-environment-proof.json) and its complete decoded log (`debt-remote-environment-job-120668212354.log.gz`) are retained. The local CA-adapted image has a different identity and is not claimed to be byte-identical to that remote image. Neither image is an application release.

The [deployment accounting](../2026-10-24-debt-followup/deployment-accounting.md) still identifies missing target/access/provisioning bindings, a reviewed signed current application image, candidate-bound admission/operational evidence and deployed/capacity verification. Broad codebase authorization does not supply those environment facts. No deployment or production-readiness claim follows from these local gates.

## Verify and inspect

Run `sha256sum -c SHA256SUMS` from this directory (`shasum -a 256 -c SHA256SUMS` on macOS). Logs are exact gzip-compressed transcripts; `completed-log-provenance.json` supplies their decompressed sizes and SHA256 values. `gzip -dc FILE.log.gz` inspects a transcript. The remote full-log decompressed SHA256 is `3ae7318e04c8a629015c4a774e5f12e1b1ac5d3e37af529072d1a16cc09c249a` (191,404 bytes). `coverage.lcov.gz` retains the complete coverage report. Public session CA material and generated credentials are not included.

The comparative data remain in the [earlier dated bundle](../2026-10-24-debt-followup/README.md): all 168 Linux trials, every regression/outlier and 145,536 successful timed requests, plus unchanged historical macOS evidence. Those campaigns are separate and are never pooled with one another or with these functional checks.
