# CI runner isolation (T08)

Owner decision 2026-09-07: **Hetzner `sabrang-ci-01` is the legacy RataHQ verification engine.**
It remains a private transitional fallback; active verification is routed to one-job disposable
VMs. Release signing does not run on either verification path.

2026-09-16: the disposable pool moved Hetzner → Contabo (ephemeral installs on
`vmi2852974`, same pattern as the 2026-09-13 runs). `sabrang-ci-01` was deleted
with the whole Hetzner stack and its registration removed; `deploy/hetzner` is gone,
so a future apply cannot recreate it.

Contabo pool operations: six fixed directories (`/opt/actions-runner-ratahq`,
`/opt/ephemeral-2` … `/opt/ephemeral-6`, user `ci-runner`) are reused, which caps
disk use. Provision with a fresh registration token, `./config.sh --ephemeral`,
then launch via `nohup /opt/run-ephemeral.sh <dir>` — the wrapper wipes `_work`
after the job but keeps `_diag` logs for debugging. A Sunday cron prunes unused
Docker objects older than 7 days and worker/run logs older than 14 days.

`.github/workflows/verification.yml` selects `[self-hosted, Linux, X64, sabrang-ci-ephemeral]`.
The release workflow stays on GitHub-hosted `ubuntu-24.04` so a pull-request job cannot retain
files, Docker layers, or processes into a signing job and cannot inherit `packages: write` /
`id-token: write`. Labels are routing, not GitHub runner groups.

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

- Verification is triggered by `pull_request`, pushes to `main`, or manual verification only; feature-branch pushes rely on the pull-request run to avoid duplicate work. Jobs run on repository-scoped disposable runners carrying `sabrang-ci-ephemeral`, with workflow permissions limited to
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

These controls are reviewable repository state. Moving verification back to a shared persistent
runner, attaching CI to `10.42.1.0/24`, adding `pull_request_target`, putting release signing
on any verification label, expanding permissions, or unpinning actions is a security-boundary
change.

## Named residual: legacy shared host remains root-equivalent

`sabrang-ci-01` remains a long-lived self-hosted runner, and the account the runner executes under
is a member of both `sudo` and `docker`. Docker group membership is root-equivalent on its own:
a job can bind-mount the host filesystem into a privileged container regardless of any sudo
policy. The active workflow no longer selects this generic runner, but its duplicate repository
registrations remain until concurrent disposable-pool acceptance is complete.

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

### What would actually close the residual

The active private verification path now uses one-job `--ephemeral` runners on fresh VMs. The
external controller must destroy each VM after its runner deregisters and retain evidence that
no job containers, volumes, processes, or private-network attachment survived. The persistent
`sabrang-ci-01` registrations can then be removed.

Rootless Docker with a per-job daemon or GitHub-hosted Docker-dependent gates remain alternatives
if VM capacity is not available. Registration tokens are short-lived and are never stored in
repository artifacts. Since 2026-09-24 the CI host does hold one long-lived GitHub credential,
for the runner controller (see "Operating the pool").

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

1. Keep the legacy `sabrang-ci-01` registration private-only with generic `sabrang-ci` labels,
   and do not route active verification or release signing to it. Disposable runners carry
   `self-hosted`, `Linux`, `X64`, `sabrang-ci-ephemeral`.
2. Require the verification workflow, including `app-network-isolation`, before merge to `main`.
3. Limit who can add self-hosted runners and who can change workflow permissions.
4. Keep the default workflow-token permission read-only.
5. Keep private application services on the application host only. A disposable CI VM has
   ordinary outbound internet for GitHub but no application private-network attachment.

If image publication is enabled later, that is a new decision: protect a `release` environment,
restrict `v*` tags, and run signing on GitHub-hosted `ubuntu-24.04` only. It is not a current gate.

## Isolation evidence

- 2026-09-07 targeted `tofu apply` destroyed `hcloud_server_network.ci`; live host `private_net []`.
- After reboot, guest had no `10.42.1.` address; on-host probe printed `APPLICATION_NETWORK_UNREACHABLE`.
- GitHub runner `sabrang-ci-01` online with matching labels.

The 2026-09-05 hosted-runner cut (`runs-on: ubuntu-24.04` for verification) was an interim
isolation method. It is superseded for verification by this Hetzner-engine contract.


## Hot tool cache on the shared host (added 2026-09-18)

Expensive immutable tool inputs survive between disposable runs as root-owned,
read-only snapshots under `/var/cache/sabrang-ci/ratahq/`. RataHQ owns every
piece: the cache program (`operations/ci/tool_cache.py`, installed on the host
as `/usr/local/sbin/ratahq-ci-tool-cache`; forked 2026-09-24 from the former
shared copy so RataHQ CI depends on no other repository, and restricted to the
`ratahq` namespace), its pins
(`operations/ci/hot-cache-pins.json`: runner 2.337.0 and the five Rust 1.97.1
component archives whose digests come from the signed `channel-rust-1.97.1.toml`)
and its consumer `operations/ci/seed-runner-hot-cache.sh`. The consumer verifies
every pin fail-closed (owner, mode, symlinks, manifest, digest, owning repository)
and copies into a fresh runner dir and a fresh `RUSTUP_HOME`; it refuses other
tenants' runner paths and the cache itself as destinations.
`scripts/test_ci_hot_cache_contract.sh` is the contract test and runs against the
repository copy of the program; the 2026-09-18 host dry run (network namespace with
no routes) seeded a runner dir and all five components in 10.4 s.

Cache operations (root on the CI host):

```sh
ratahq-ci-tool-cache list --repo ratahq --deep      # verify every entry
ratahq-ci-tool-cache prune --repo ratahq --max-age-days 180 --max-bytes 3000000000
```

## Per-run disposable runners (added 2026-09-18)

Each run now gets one throwaway user (`ratahq-ci-<stamp>`, `--system`, docker
group, never sudo) with a private home, one runner dir
(`/opt/actions-runner-ratahq-<stamp>`) seeded from the hot cache by
`operations/ci/seed-runner-hot-cache.sh --strict`, one private `RUSTUP_HOME`
seeded from the cache, rustup installed `--default-toolchain none` from the
pinned rustup-init 1.29.1, one `--ephemeral` registration carrying
`sabrang-ci-ephemeral`, a svc unit with a hardening drop-in, and full cleanup
after the job. Lifecycle scripts:
`operations/ci/bootstrap-ratahq-ephemeral-runner.sh` (`DRYRUN=1` stops before
`config.sh` and removes everything it created) and
`operations/ci/cleanup-ratahq-ephemeral-runner.sh`. Both refuse other tenants'
runner paths, the old pool paths, and the cache itself as targets. A protected
root that has been retired from the host is recorded as `absent` and must still
be absent afterwards.

### Operating the pool

Owner decision 2026-09-24: the CI host runs the pool by itself. The rule that no GitHub
credential lives on the CI host is withdrawn for this one purpose.

`ratahq-ci-runner-controller.timer` runs `operations/ci/runner-controller.sh` (installed as
`/usr/local/sbin/ratahq-ci-runner-controller`) 30 seconds after each tick ends. A tick reaps
finished per-run runners, counts this repository's jobs waiting for a `sabrang-ci-ephemeral`
runner, and boots the missing runners, never more than `RATAHQ_CI_MAX_RUNNERS` (default 8) live
at once (`/etc/ratahq-ci/controller.env`). It logs one `RATAHQ_CI_CONTROLLER_TICK` line to the
journal and stays idle (`RATAHQ_CI_CONTROLLER_IDLE`) while no token is installed.

The credential is `/etc/ratahq-ci/github-token`, root-owned 0600 in a 0700 directory. Use a
fine-grained personal access token scoped to `sabrang-mdp/ratahq` only, with repository
permissions **Administration: read and write** (needed to mint runner registration tokens) and
**Actions: read**, and an expiry. The controller passes it to curl through a config on stdin and
the registration token to the bootstrap through its environment, never on a command line.

**Named residual.** Every job runs with Docker, which is root-equivalent on the host, so a job can
read this token. A stolen token can register or remove runners and change this repository's
settings; it cannot read or push to other repositories when scoped as above. It becomes a real
exposure under the same two triggers as the Docker residual: a second person with write access,
or a public repository. Whoever makes either change must move the controller off the CI host
(or to a GitHub App with a shorter-lived credential) in the same change.

From a checkout, with `gh` admin access and root SSH to the CI host:

```sh
operations/ci/pool.sh sync             # install scripts, tool cache program, controller + timer
operations/ci/pool.sh install-token    # paste the fine-grained token on stdin (never an argument)
operations/ci/pool.sh status           # runners, per-run units, the controller's last tick
operations/ci/pool.sh up 7             # manual boot (fallback when the controller is idle)
operations/ci/pool.sh reap             # manual cleanup of finished per-run runners
```

Rotate the token by running `install-token` again; revoke it in GitHub to stop the controller.
Registration tokens travel over SSH stdin, never in a command line.
`scripts/test_ci_ephemeral_runner_contract.sh` pins the model (protected-path
refusal, wrong-`RUNNER_URL` refusal, strict cache resolution, no Rakan paths)
and runs in the `static-and-documentation` job next to the hot-cache contract.

Proof (2026-09-18, host `ratahq-ci-contabo-01`): Verification run
35259329715, dispatched on `main` at `b23b6fc`, went green with all six jobs
success, each on its own throwaway runner, each runner self-deregistering
after its one job (`total_count` 0 in every gap and at the end), each cleanup
printing `RATAHQ_EPHEMERAL_CLEANUP_OK` with unchanged cache identity. The
network-free dry run (`unshare --net`) showed 3/3 hot hits, zero routes, an
unreachable probe, and complete cleanup. Evidence:
`readiness-evidence/ci-per-run-disposable-runners/` (job timings for the
proof run and the 2026-09-16 old-pool baseline, dry-run transcript, contract
transcripts, host after-state, SHA256SUMS).

The persistent-`ci-runner` residual above is closed for the new path: a job
on a per-run runner shares no writable home, cargo/rustup/npm caches, or
Docker state with any other run. (systemd journal lines from the per-run
units remain on the host; the runner masks tokens.)

Pending removal by owner decision — the old pool stays in place untouched:
`/opt/actions-runner-ratahq`, `/opt/ephemeral-2` … `/opt/ephemeral-6`,
`/opt/run-ephemeral.sh`, user `ci-runner`, the weekly cron line tagged
`ratahq-ci-weekly-prune`, and the dead unit file
`actions.runner.sabrang-mdp-ratahq.sabrang-ci-ephemeral-ratahq-v98.service`.
