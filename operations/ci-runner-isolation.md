# CI runner isolation (T08)

Owner-requested migration 2026-10-16: RataHQ application verification runs on the shared
Symbolic pool with the exact runner labels `[self-hosted, Linux, X64, symbolic-shared]`. Release
image signing preserves its existing fresh-host contract on GitHub-hosted `ubuntu-24.04`. CI
alarms also run on GitHub-hosted `ubuntu-24.04`, so a Symbolic outage can still produce a signal.

Symbolic has two pool slots (`symbolic-01` and `symbolic-02`) on an 8-CPU, 30 GiB host. Every
verification job gets a disposable Ubuntu 24.04 container bounded to 3 CPUs, 12 GiB memory and
8192 processes. The job starts its own nested Docker daemon after detaching the runner's default
host socket. Docker storage, networks, and PostgreSQL fixtures therefore belong to that job and
are removed with its container.

The verification container is privileged so it can detach the host socket, delegate cgroup v2
controllers, and run the nested daemon. Those controls bound job resources and clean up job-owned
state; they do not isolate hostile workflow code from the persistent host. The Symbolic runner
group must therefore remain limited to explicitly approved private repositories, and changes to
workflow files, the CI image, or isolation scripts require host-level security review. Release
signing remains on a fresh hosted runner and does not inherit this trust boundary.

The preparation job builds or pulls the repository-owned content-addressed image
`ghcr.io/balungpisah/ratahq-ci` from `ops/ci/environment.Dockerfile`,
`ops/ci/start-isolated-docker`, and `ops/ci/rustup-trust-pins.json`. Downstream verification job
containers pull its exact digest with the workflow token. The environment job intentionally has
the repository-wide `packages: write` permission needed to publish that CI image, so this private
repository and its allowlisted Symbolic workflows are the trusted CI publisher boundary. Release
deployment continues to consume verified signed image digests from the hosted release workflow.

## Controls enforced by this repository

- `.github/workflows/verification.yml` preserves the `pull_request`, `main` push, and manual
  triggers. Its environment job first checks the application-network isolation script from the
  admitted pull request base SHA on the **host**, before it executes the pull request's Dockerfile
  or environment bootstrap script. The host check fails closed if the runner has a `10.42.1.`
  address or can connect to `10.42.1.20` on 443/5432. The two-slot isolation jobs then prove the
  bounded container and nested Docker controls before application verification proceeds.
- The later `app-network-isolation` job repeats the admitted base-SHA check inside the job
  container as defense in depth. It does not replace the host check, because a job container may
  not expose the host's interface addresses.
- Every application verification job uses the selected Symbolic labels and bounded container.
  Its concurrency group starts with `ci-symbolic-verification-`, and `cancel-in-progress` is
  false so a newer revision cannot interrupt an active nested daemon or database job.
- Each application job uses `ops/ci/start-isolated-docker`, which detaches
  `/var/run/docker.sock`, delegates cgroup v2 controllers, and starts a FUSE-overlayfs daemon.
  `ops/ci/verify-isolated-docker` proves the 3-CPU, 12 GiB, 8192-process bounds, nested child
  limits, TCP-ready PostgreSQL, and owner-local Docker cgroup before application gates proceed.
- The workflow keeps checkout SHA pins, `persist-credentials: false`, read-only contents, and
  all existing matrices, checks, action pins, and timeouts. The environment job overrides the
  workflow-wide `packages: read` scope with repository-wide `packages: write` so it can publish
  the CI image; downstream verification jobs pull that package with `packages: read`. This
  private CI publisher is trusted by the Symbolic allowlist and does not receive `id-token: write`.
- There is no `pull_request_target` trigger. Release signing remains separately triggered and
  environment-gated on a fresh hosted runner; deployment consumes verified signed digests.
- `.github/workflows/release-image.yml` remains limited to `v*` tags or a manual run from `main`,
  retains the `release` environment and reviewed-ref admission, and runs `build-sign-scan` on a
  fresh GitHub-hosted `ubuntu-24.04` runner. Its original release checks, action pins, scopes,
  and 90-minute timeout remain in place. The environment-bound release job uniquely grants
  `id-token: write` and release-environment authority; the verification environment's
  `packages: write` permission is reserved for CI-image publication.
- `.github/workflows/ci-alarm.yml` uses GitHub-hosted `ubuntu-24.04`, reads only Actions state,
  and sends Telegram messages with `TELEGRAM_BOT_TOKEN` and `TELEGRAM_CHAT_ID`. It runs no
  repository code beyond the workflow file.
- Every third-party action remains pinned to a reviewed commit SHA. Rust, PostgreSQL, and image
  inputs remain version or digest bound.

Changing the admitted base-SHA host gate, adding `pull_request_target`, widening permissions,
unpinning actions, adding repositories to the Symbolic runner group, removing the nested socket
or cgroup checks, routing release signing to Symbolic, or attaching CI to `10.42.1.0/24` is a
security-boundary change. Do not run a global Docker prune: job-owned cleanup must remain scoped
to the nested daemon and its container.

## CI alarm

`.github/workflows/ci-alarm.yml` sends Telegram messages when a Verification run ends in failure,
cancellation or timeout, and every 30 minutes reports runs queued longer than 20 minutes or
running longer than 105 minutes. Its GitHub-hosted runner is independent of Symbolic, so a queued
or failed verification can still produce an alert. Until both Telegram secrets exist it logs
`CI_ALARM_UNCONFIGURED` and exits 0.

## Settings administrators must enforce

1. Keep RataHQ in the `balungpisah` Symbolic runner-group allowlist; keep public repositories
   disabled and do not grant the group to unrelated repositories.
2. Require the verification workflow, including the host and container network-isolation checks,
   before merge to `main`.
3. Keep the default workflow-token permission read-only and restrict who can change workflow
   permissions, runner-group membership, and the privileged CI image.
4. Protect the `release` environment with required reviewers and a `main`-only deployment-branch
   rule, and restrict who can push `v*` tags.
5. Keep release signing on GitHub-hosted `ubuntu-24.04`; do not route the release workflow to the
   privileged Symbolic pool.
6. Monitor the persistent Symbolic host and keep its runner services and image cache healthy;
   the workflows provide job-level resource and state cleanup but do not make the host ephemeral.

## History

- 2026-09-05: interim cut of verification to GitHub-hosted `ubuntu-24.04`.
- 2026-09-07: verification on self-hosted Hetzner `sabrang-ci-01`, detached from the
  application private network (`audit/2026-09-05/REMEDIATION-GATES.md`, T08).
- 2026-09-16 to 2026-10-13: per-run disposable self-hosted runners on Contabo
  `ratahq-ci-contabo-01`, booted by an on-host controller
  (`readiness-evidence/ci-per-run-disposable-runners/`). Retired 2026-10-13: controller stopped
  and disabled, host credential deleted, and the runner tooling removed from `operations/ci/`.
- 2026-10-16: application verification moved to the shared Symbolic pool with bounded job
  containers and job-owned nested Docker; release signing moved from Ubicloud to a fresh
  GitHub-hosted Ubuntu 24.04 runner to preserve its fresh-host contract, and alarms moved to
  GitHub-hosted Ubuntu 24.04.
