# CI runner isolation (T08)

Owner decision 2026-09-07: **Hetzner `sabrang-ci-01` is the RataHQ verification engine.**
Release signing does not run on that host.

`.github/workflows/verification.yml` selects `[self-hosted, Linux, X64, sabrang-ci]`.
`.github/workflows/release-image.yml` stays on GitHub-hosted `ubuntu-24.04` so a pull-request
job cannot retain files, Docker layers, or processes into a signing job and cannot inherit
`packages: write` / `id-token: write`. Labels are routing, not GitHub runner groups.

The same physical host is also observed as a separate repository-scoped runner for
`sabrang-mdp/rakan`, with the same generic `sabrang-ci` labels. This is a transitional
shared-capacity arrangement, not an organization runner-group boundary. It is limited to
private repositories; the public `sabrang-mdp/tulangpunggung` repository is not attached.
The target is an allowlisted disposable verification pool for pull requests, followed by
removal of the duplicate generic registrations only after concurrent two-repository cleanup
evidence.

`deploy/hetzner` must not attach `sabrang-ci-01` to the application private network
(`10.42.1.0/24`). Hetzner Cloud firewalls filter only the public interface; a runner on that
subnet can reach `sabrang-dev-01` at `10.42.1.20`. The verification workflow's
`app-network-isolation` job fails closed if the runner has a `10.42.1.` address or can connect
to that IP on 443/5432. Pull requests check out the isolation script from the base SHA, not
from the untrusted head.

This repository does not currently publish images. Unused `release-image.yml` is not an
open T08 or CLOSE-05 gate.

## Controls enforced by this repository

- Verification is triggered by `pull_request`, pushes to `main`, or manual verification only; feature-branch pushes rely on the pull-request run to avoid duplicate work. Jobs run on the `sabrang-ci` self-hosted runner with workflow permissions limited to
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

## Named residual: a job on this runner is root-equivalent

`sabrang-ci-01` is a long-lived self-hosted runner, and the account the runner executes under
is a member of both `sudo` and `docker`. Docker group membership is root-equivalent on its own:
a job can bind-mount the host filesystem into a privileged container regardless of any sudo
policy. Until 2026-09-08 the workflow also invoked `sudo apt-get` directly, which gave a job a
scripted path to root without needing that reasoning.

**This cannot be fully closed while Docker-based tests run on a self-hosted runner.** The
readiness, contextual-passport and production-consumer gates each stand up a disposable
PostgreSQL, so they genuinely require Docker, and Docker access is root access. Naming it is
the honest position; claiming isolation would not be.

### What bounds it today

The repository is **private with a single contributor**. Nobody without write access can open a
pull request, so no untrusted code can currently reach the runner. Verification carries
`contents: read` only, references no secrets, has no `pull_request_target`, and cannot reach
the release workflow or an OIDC signing identity, so even a compromised job cannot sign or
publish. What it could reach is the CI host itself.

**The exposure becomes real the moment either of two things changes: a second person gains
write access, or the repository becomes public.** Whoever makes either change owns this
residual in the same change.

### What was fixed on 2026-09-08

The four `sudo apt-get update && sudo apt-get install` steps are gone. `jq`, `perl`,
`python3-venv` and `ripgrep` are provisioned on the host, and each job now runs a fail-closed
`Verify gate runtime dependencies are provisioned` step that refuses with
`RUNNER_PROVISIONING_REFUSED` if any is absent. No executable `sudo` remains anywhere in
`verification.yml`. This removes the scripted path and the footgun; it does not remove Docker
group membership, and is not claimed to.

### What would actually close it

In rough order of cost: run each job in an ephemeral VM or a fresh cloud runner; move to
rootless Docker with a per-job daemon; run the runner as a dedicated account that is in
`docker` but not `sudo`, separate from the human administrator account; or stop running
Docker-dependent gates on self-hosted hardware and accept slower hosted runners for them.

Registering the runner with `--ephemeral` is a partial measure and carries its own cost: it
needs a registration token, and a long-lived PAT stored on the very host this residual is
about is arguably worse than the dirty workspace it fixes.

## The machine screams now (added 2026-09-08)

Verification was red from 2026-09-03 to 2026-09-07 and nobody was told, and a cancelled job
can leave the runner idling while work queues behind it. Two guards close that:

- **`.github/workflows/ci-alarm.yml`** sends Telegram messages when a Verification run ends in
  failure, cancellation or timeout, and every 30 minutes checks for runs queued longer than
  20 minutes. It runs on GitHub-hosted `ubuntu-24.04` **deliberately** — an alarm that needs
  the self-hosted runner cannot report that runner's death — and executes no repository code
  beyond its own file, so hosted execution does not weaken the T08 boundary. It needs two
  repository secrets, `TELEGRAM_BOT_TOKEN` and `TELEGRAM_CHAT_ID`; until they exist it logs
  `CI_ALARM_UNCONFIGURED` and exits 0.
- **`runner-idle-watchdog.timer`** on `sabrang-ci-01` (script at
  `/usr/local/sbin/runner-idle-watchdog.sh`) restarts the runner service every 15 minutes
  **only when it is demonstrably idle** — no `Runner.Worker` process and no job activity in
  the journal for 20 minutes — so it can never kill a running job, and it clears the
  post-cancel wedge without any credential on the host.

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

