# CI runner isolation (T08)

Owner decision 2026-10-16: RataHQ application verification and release jobs run on the shared
Symbolic pool with the exact runner labels `[self-hosted, Linux, X64, symbolic-shared]`. The
organization runner group is allowlisted for RataHQ alongside the other approved private
repositories. CI alarms run independently on GitHub-hosted `ubuntu-24.04` so a Symbolic outage
can still produce a signal.

Symbolic has two pool slots (`symbolic-01` and `symbolic-02`) on an 8-CPU, 30 GiB host. Every
application job gets a disposable Ubuntu 24.04 container bounded to 3 CPUs, 12 GiB memory and
8192 processes. The job starts its own nested Docker daemon after detaching the runner's default
host socket. Docker storage, networks, and PostgreSQL fixtures therefore belong to that job and
are removed with its container. The privileged container is a host security boundary: the runner
allowlist must stay limited to trusted private repositories, and pull-request code must be treated
as untrusted even though it runs in a private repository.

The preparation job builds or pulls the repository-owned content-addressed image
`ghcr.io/balungpisah/ratahq-ci` from `ops/ci/environment.Dockerfile`,
`ops/ci/start-isolated-docker`, and `ops/ci/rustup-trust-pins.json`. Downstream job containers
pull its exact digest with the workflow token. The image is independent of any package owned by
another repository.

## Controls enforced by this repository

- `.github/workflows/verification.yml` preserves the `pull_request`, `main` push, and manual
  triggers. The preparation and two-slot isolation jobs run first; every verification job then
  uses the selected Symbolic labels and the bounded job container. Its concurrency group starts
  with `ci-symbolic-verification-`, so older Ubicloud runs cannot occupy the new queue.
- `app-network-isolation` checks the script from the pull request's **base** SHA, not the
  untrusted head. It fails closed if the runner has a `10.42.1.` address or can connect to
  `10.42.1.20` on 443/5432.
- Each job uses `ops/ci/start-isolated-docker`, which detaches `/var/run/docker.sock`, delegates
  cgroup v2 controllers, and starts a FUSE-overlayfs daemon. `ops/ci/verify-isolated-docker`
  proves the 3-CPU, 12 GiB, 8192-process bounds, nested child limits, TCP-ready PostgreSQL, and
  owner-local Docker cgroup before application gates proceed.
- The workflow keeps checkout SHA pins, `persist-credentials: false`, read-only contents, and
  all existing matrices, checks, action pins, and timeouts. The extra `packages: write` scope is
  limited to the content-addressed environment preparation job; application verification pulls
  that package with `packages: read`.
- There is no `pull_request_target` trigger. Pull-request code cannot enter the release workflow,
  request an OIDC signing identity, or publish the release image.
- `.github/workflows/release-image.yml` remains limited to `v*` tags or a manual run from `main`,
  retains the `release` environment and reviewed-ref admission, and runs its signing job in the
  same bounded Symbolic container. Its concurrency group starts with `ci-symbolic-release-image-`.
  Only that environment-bound job grants `packages: write` and `id-token: write` for the release.
- `.github/workflows/ci-alarm.yml` uses GitHub-hosted `ubuntu-24.04`, reads only Actions state, and
  sends Telegram messages with `TELEGRAM_BOT_TOKEN` and `TELEGRAM_CHAT_ID`. It runs no repository
  code beyond the workflow file.
- Every third-party action remains pinned to a reviewed commit SHA. Rust, PostgreSQL, and image
  inputs remain version or digest bound.

Adding `pull_request_target`, widening permissions, unpinning actions, adding repositories to the
Symbolic runner group, removing the nested socket and cgroup checks, or attaching CI to
`10.42.1.0/24` is a security-boundary change. Do not run a global Docker prune: job-owned cleanup
must remain scoped to the nested daemon and its container.

## CI alarm

`.github/workflows/ci-alarm.yml` sends Telegram messages when a Verification run ends in failure,
cancellation or timeout, and every 30 minutes reports runs queued longer than 20 minutes or
running longer than 105 minutes. Its GitHub-hosted runner is independent of Symbolic, so a queued
or failed verification can still produce an alert. Until both Telegram secrets exist it logs
`CI_ALARM_UNCONFIGURED` and exits 0.

## Settings administrators must enforce

1. Keep RataHQ in the `balungpisah` Symbolic runner-group allowlist; keep public repositories
   disabled and do not grant the group to unrelated repositories.
2. Require the verification workflow, including `app-network-isolation`, before merge to `main`.
3. Keep the default workflow-token permission read-only and restrict who can change workflow
   permissions or runner-group membership.
4. Protect the `release` environment with required reviewers and a `main`-only deployment-branch
   rule, and restrict who can push `v*` tags.
5. Monitor the persistent Symbolic host and keep its runner services and image cache healthy;
   the workflows provide job-level isolation but do not make the host ephemeral.

## History

- 2026-09-05: interim cut of verification to GitHub-hosted `ubuntu-24.04`.
- 2026-09-07: verification on self-hosted Hetzner `sabrang-ci-01`, detached from the
  application private network (`audit/2026-09-05/REMEDIATION-GATES.md`, T08).
- 2026-09-16 to 2026-10-13: per-run disposable self-hosted runners on Contabo
  `ratahq-ci-contabo-01`, booted by an on-host controller
  (`readiness-evidence/ci-per-run-disposable-runners/`). Retired 2026-10-13: controller stopped
  and disabled, host credential deleted, and the runner tooling removed from `operations/ci/`.
- 2026-10-16: application verification and release moved to the shared Symbolic pool with
  bounded job containers and job-owned nested Docker; alarms moved to GitHub-hosted Ubuntu 24.04.
