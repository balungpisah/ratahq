# Debt publication addendum — 2026-10-24

This record supplements the [local assessment](../2026-10-24-debt-followup/assessment.md) and its [publication proposal](../2026-10-24-debt-followup/publication-proposal.md). Those earlier records accurately describe the boundary before the user's subsequent authorization; they remain unchanged.

The user subsequently stated: “u have full authorization on this codebase, even for clean cut when neeed”. The scoped feature branch was pushed and [draft PR #11](https://github.com/balungpisah/ratahq/pull/11) opened against `main`, initially at `61923bb6945a8cb974326ed3a1115aef8f2bdc4a`. Main was fetched again and remained `0f7d515eb409e4a2d9e65e7c8e0851e038261d6d`. The branch contains code commits `59974e3436ec8d7839d7ae95296770d317f9cd77` and `33afae5fa89e2ec09e8abdc75f7889adb23f313a`, plus evidence commit `61923bb6945a8cb974326ed3a1115aef8f2bdc4a`.

Initial pull-request [verification run 40027472311](https://github.com/balungpisah/ratahq/actions/runs/40027472311) was observed queued, with environment job `120667163640` unassigned, on 2026-10-23 at 21:33 UTC (2026-10-24 in Asia/Jakarta). **This is publication evidence, not a successful remote CI result.** The documentation-only commit containing this addendum will trigger a new PR verification run; the workflow's existing concurrency policy may supersede the earlier run. The PR's checks and subsequent delivery response report actual later outcomes. A cancelled predecessor must not be counted as a passing run.

## CI host-security review

The final diff against fetched main changes one profiler invocation and adds Ubuntu's `nodejs` package plus a `node --version` build check. Clearing `CARGO_ENCODED_RUSTFLAGS` permits the already-declared `--cfg ratahq_write_path_profile` to take effect. Release, locked, library-only, no-run compilation remains enabled. The new package uses the existing Ubuntu package trust path and digest-pinned Ubuntu base; it adds a JavaScript executable to a trusted CI environment, which is necessary for the existing browser-signing interoperability tests. The four tests passed locally with Node from that base/package path.

The diff does not widen workflow permissions, runner labels, container privileges, mounts, network access, checkout/action pins or credential scopes. The admitted base-SHA host-network gate, nested Docker/cgroup checks and exact-digest downstream image selection remain intact. The CI environment's three-input content key is `5157aff57501e88a1c5c74c091b33b48526fd7a20243262767096f86f5c7f956`. The preparation job may publish this content-addressed CI image to GHCR under its existing package permission; it does not publish an application release. No isolation script changed. This is the implementing agent's review, not a claim that an independent host administrator has approved the PR or repository settings.

The privileged persistent-host trust boundary documented in [CI runner isolation](../../../operations/ci-runner-isolation.md) still applies. No global Docker prune, runner reconfiguration, security-gate removal or deployment automation change was performed. GitHub's integration refused branch-protection inspection with 403, so this record does not attest administrator settings. The PR remains in the normal review path.

## Remaining boundaries

Publication authorization is no longer a blocker. Remote verification must be observed for the final PR head, with any concrete failures diagnosed. No successful CI claim follows merely from the configured workflow, a queued job, local tests, or a CI alarm result.

The [write-performance finding](../2026-10-24-debt-followup/assessment.md#write-concern-reproduced-direction-unresolved-cause) remains unresolved. Publication and security patches do not assign a cause to the retained latency outliers or establish performance equivalence. No additional timing campaign was run for this documentation-only addendum.

The user has granted broad codebase authorization, but no deployment target/access or candidate-bound operational evidence appeared with that grant. The [deployment accounting](../2026-10-24-debt-followup/deployment-accounting.md) still identifies required signed image, target/provisioning bindings, admission packet, operational controls and environment/capacity verification. No application release, provisioning mutation, data reset or deployment was performed. Authority to change code does not supply missing environment facts.

## Verify

From this directory, run `sha256sum -c SHA256SUMS` (or `shasum -a 256 -c SHA256SUMS` on macOS). Earlier evidence manifests and payloads remain unchanged.
