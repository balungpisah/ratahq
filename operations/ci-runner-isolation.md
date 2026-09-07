# CI runner isolation (T08)

Owner decision 2026-09-07: **Hetzner `sabrang-ci-01` is the RataHQ verification engine.**
Release signing does not run on that host.

`.github/workflows/verification.yml` selects `[self-hosted, Linux, X64, sabrang-ci]`.
`.github/workflows/release-image.yml` stays on GitHub-hosted `ubuntu-24.04` so a pull-request
job cannot retain files, Docker layers, or processes into a signing job and cannot inherit
`packages: write` / `id-token: write`. Labels are routing, not GitHub runner groups.

`deploy/hetzner` must not attach `sabrang-ci-01` to the application private network
(`10.42.1.0/24`). Hetzner Cloud firewalls filter only the public interface; a runner on that
subnet can reach `sabrang-dev-01` at `10.42.1.20`. The verification workflow's
`app-network-isolation` job fails closed if the runner has a `10.42.1.` address or can connect
to that IP on 443/5432. Pull requests check out the isolation script from the base SHA, not
from the untrusted head.

This repository does not currently publish images. Unused `release-image.yml` is not an
open T08 or CLOSE-05 gate.

## Controls enforced by this repository

- Verification is triggered by `pull_request`, ordinary pushes, or manual verification only.
  Jobs run on the `sabrang-ci` self-hosted runner with workflow permissions limited to
  `contents: read`; `packages`, `id-token`, and every other unspecified permission are
  unavailable.
- Verification does not reference repository or environment secrets. Checkout is SHA-pinned and
  uses `persist-credentials: false` and `clean: true`.
- There is no `pull_request_target` trigger. Pull-request code therefore cannot enter the release
  workflow, request an OIDC signing identity, or publish a package.
- The release workflow is triggered only by a `v*` tag or manual dispatch. Its job is additionally
  limited to `v*` tag events or a manual run from `main`, uses the `release` environment, runs on
  ephemeral `ubuntu-24.04`, and refuses a tag whose commit is not an ancestor of `main`.
- Only the environment-bound release job grants `packages: write` and `id-token: write`.
- Every third-party action is pinned to a reviewed 40-character commit SHA. Rust and Cargo inputs
  remain version/lockfile bound.
- OpenTofu does not place the CI server on the application private network. The isolation job
  is the in-repo test of that invariant on the live runner.

These controls are reviewable repository state. Moving verification back to GitHub-hosted
runners, attaching CI to `10.42.1.0/24`, adding `pull_request_target`, putting release signing
on `sabrang-ci`, expanding permissions, or unpinning actions is a security-boundary change.

## Named residual: the runner is persistent

`sabrang-ci-01` is a long-lived self-hosted runner, not an ephemeral VM. Verification jobs
from successive untrusted pull requests share one filesystem and one toolchain. A pull
request could therefore leave state on disk that a later run reads, including the
interpreter that runs `check-ci-app-network-isolation.py` from the base SHA. Checking the
script out from the base SHA protects its *contents*, not the `python3` that executes it.

This is outside T08's stated scope, which is persistence into **signing** and reach into the
**application network**; both of those hold. It is recorded here so the residual is named
rather than implied. Recorded 2026-09-07 by the CLOSE-01 independent review
(`audit/2026-09-05/remediation/evidence/close01-independent-review-2026-09-07.md`).

What bounds it today: verification carries `contents: read` only, references no secrets, has
no `pull_request_target`, and cannot reach the release workflow or an OIDC signing identity.
The exposure is verification integrity, not credential or network escape.

If that exposure is later judged unacceptable, the options are ephemeral runners per job, a
container/VM sandbox per run, or requiring approval before verification runs on a fork pull
request. Choosing one of those is an owner decision, not an in-repo change.

## Settings administrators must enforce

These keep verification isolated. They are not a publish-to-GHCR checklist.

1. Keep the GitHub Actions runner on `sabrang-ci-01` labeled `self-hosted`, `Linux`, `X64`,
   `sabrang-ci`. Do not give that runner a `release` identity or a `release-image.yml` fallback.
2. Require the verification workflow, including `app-network-isolation`, before merge to `main`.
3. Limit who can add self-hosted runners and who can change workflow permissions.
4. Keep the default workflow-token permission read-only.
5. Keep private application services on the application host only. The CI host has ordinary
   outbound internet for GitHub; that is not a path to `10.42.1.20`.

If image publication is enabled later, that is a new decision: protect a `release` environment,
restrict `v*` tags, and run signing on GitHub-hosted `ubuntu-24.04` only. It is not a current gate.

## Isolation evidence

- 2026-09-07 targeted `tofu apply` destroyed `hcloud_server_network.ci`; live host `private_net []`.
- After reboot, guest had no `10.42.1.` address; on-host probe printed `APPLICATION_NETWORK_UNREACHABLE`.
- GitHub runner `sabrang-ci-01` online with matching labels.

The 2026-09-05 hosted-runner cut (`runs-on: ubuntu-24.04` for verification) was an interim
isolation method. It is superseded for verification by this Hetzner-engine contract.

