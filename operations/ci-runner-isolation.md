# CI runner isolation (T08)

Owner decision 2026-10-13: **every RataHQ workflow runs on Ubicloud managed runners**
(`ubicloud-standard-2-ubuntu-2404`: 2 vCPU, 8 GB), the same runner class `balungpisah/rakan`
uses. The repository moved from `sabrang-mdp` to the `balungpisah` organization the same day;
GitHub-hosted runners are not available to the organization (jobs are refused for billing), and
the self-hosted Contabo pool was retired.

Each Ubicloud job gets a fresh VM that is destroyed after the job. No file, Docker layer,
process, cache, or root-level change survives into another job, so pull-request code cannot
persist into a later verification run or into the release job. No GitHub credential is stored on
any CI machine, and there is no RataHQ-operated runner infrastructure left to patch or monitor.

## Controls enforced by this repository

- `.github/workflows/verification.yml` runs every job on `ubicloud-standard-2-ubuntu-2404`.
  It is triggered by `pull_request`, pushes to `main`, or manual dispatch; feature-branch pushes
  rely on the pull-request run. Workflow permissions are `contents: read`; `packages`,
  `id-token`, and every other unspecified permission are unavailable.
- Verification references no repository or environment secrets. Checkout is SHA-pinned and
  uses `persist-credentials: false` and `clean: true`. Gate tools (`jq`, `perl`, `ripgrep`,
  `python3-venv`) are installed per job with `apt-get`, which is safe because the VM is
  discarded afterwards.
- The `app-network-isolation` job runs `scripts/development/check-ci-app-network-isolation.py`
  checked out from the pull request's **base** SHA, not the untrusted head. It fails closed if
  the runner has a `10.42.1.` address or can connect to `10.42.1.20` on 443/5432.
- There is no `pull_request_target` trigger. Pull-request code cannot enter the release
  workflow, request an OIDC signing identity, or publish a package.
- `.github/workflows/release-image.yml` is triggered only by a `v*` tag or manual dispatch. Its
  job is additionally limited to `v*` tag events or a manual run from `main`, uses the
  `release` environment, runs on its own fresh Ubicloud VM, and refuses a tag whose commit is
  not an ancestor of `main`. Only that environment-bound job grants `packages: write` and
  `id-token: write`.
- Every third-party action is pinned to a reviewed 40-character commit SHA. Rust and Cargo inputs
  remain version/lockfile bound.

Adding `pull_request_target`, expanding permissions, unpinning actions, adding a self-hosted or
otherwise persistent runner, or attaching CI to `10.42.1.0/24` is a security-boundary change.

## CI alarm

`.github/workflows/ci-alarm.yml` sends Telegram messages when a Verification run ends in
failure, cancellation or timeout, and every 30 minutes reports runs queued longer than 20
minutes or running longer than 105 minutes. It runs on Ubicloud and executes no repository code
beyond its own file. It needs the repository secrets `TELEGRAM_BOT_TOKEN` and
`TELEGRAM_CHAT_ID`; until they exist it logs `CI_ALARM_UNCONFIGURED` and exits 0.

Named residual: the alarm shares its runner provider with Verification. If Ubicloud is down,
both stop together and nothing is sent. A Verification run stuck in `queued` with no alarm is
the signal to check Ubicloud status.

## Settings administrators must enforce

1. Keep the Ubicloud GitHub App installed for the `balungpisah` organization with access to
   `ratahq`; without it every job queues forever.
2. Require the verification workflow, including `app-network-isolation`, before merge to `main`.
3. Do not register self-hosted runners for this repository, and limit who can change workflow
   permissions.
4. Keep the default workflow-token permission read-only.
5. If image publication is used: protect the `release` environment with required reviewers and a
   `main`-only deployment-branch rule, and restrict who can push `v*` tags.

## History

- 2026-09-05: interim cut of verification to GitHub-hosted `ubuntu-24.04`.
- 2026-09-07: verification on self-hosted Hetzner `sabrang-ci-01`, detached from the
  application private network (`audit/2026-09-05/REMEDIATION-GATES.md`, T08).
- 2026-09-16 to 2026-10-13: per-run disposable self-hosted runners on Contabo
  `ratahq-ci-contabo-01`, booted by an on-host controller
  (`readiness-evidence/ci-per-run-disposable-runners/`). Retired 2026-10-13: controller stopped
  and disabled, host credential deleted, and the runner tooling removed from `operations/ci/`.
