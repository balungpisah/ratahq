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

This repository decision does not by itself prove GitHub `release` environment reviewers or
a signing ceremony. Those are CLOSE-05 publication admission.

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

## Settings administrators must enforce

1. Register the GitHub Actions runner on `sabrang-ci-01` with labels that match verification
   YAML (`self-hosted`, `Linux`, `X64`, `sabrang-ci`). Do not give that runner a `release`
   or `ubuntu-24.04` identity. Apply the OpenTofu change that detaches CI from the private
   network if the live host still has `10.42.1.10`.
2. Create the `release` environment before enabling publication; a referenced missing environment
   can otherwise be created without protection. Require an accountable reviewer, prevent
   self-review, and restrict deployment branches and tags to protected `main` and the governed
   `v*` release pattern.
3. Protect `main` and release tags/rules so an unreviewed commit or mutable tag cannot become an
   admitted ref. Require the verification workflow, including `app-network-isolation`, before merge.
4. Limit who can dispatch workflows, create release tags, approve fork workflows, alter Actions
   permissions, manage environments, change repository secrets, and add self-hosted runners.
5. Keep the default workflow-token permission read-only and disallow Actions from creating or
   approving pull requests unless a separately reviewed workflow needs that capability.
6. Restrict allowed Actions to the pinned publishers used here (or an equivalent organization
   allowlist).
7. Keep private application services on the application host only. The CI host has ordinary
   outbound internet for GitHub; that is not a path to `10.42.1.20`.

Do not add a self-hosted fallback to `release-image.yml`.

## External evidence

Repository inspection can establish the trigger, runner selector, permissions, action pins,
OpenTofu network attachment, and the isolation check. It cannot establish that the live
`sabrang-ci-01` NIC was actually detached, environment reviewers, branch/tag rules,
administrator membership, or a successful signing ceremony.

Before treating **image publication** as operationally admitted (CLOSE-05, not T08):

- confirmation a verification workflow run on an admitted ref printed `APPLICATION_NETWORK_UNREACHABLE`;
- an export or authenticated read-only capture of the `release` environment protection rules and
  the `main`/`v*` rulesets;
- an authorized release run from an admitted ref on GitHub-hosted `ubuntu-24.04`, its image
  digest, attached SBOM/provenance, and independently verified signature identity;
- an authorized negative attempt showing manual release from a non-`main` ref is skipped/refused
  before registry login.

The 2026-09-05 hosted-runner cut (`runs-on: ubuntu-24.04` for verification) was an interim
isolation method. It is superseded for verification by this Hetzner-engine contract. Signing
remains GitHub-hosted on purpose.
