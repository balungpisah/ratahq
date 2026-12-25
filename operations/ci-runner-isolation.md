# CI runners and settings

Every workflow runs on fresh GitHub-hosted `ubuntu-24.04` runners that are destroyed after the
job. The repository is public, so any pull request can run code in Verification; the controls below
are what keep that harmless.

- `.github/workflows/verification.yml` runs on pull requests, on pushes to `main` and by hand. It
  reads contents only, holds no repository secret and has no `pull_request_target` trigger. A newer
  push to a pull request cancels the older run; runs on `main` finish.
- `.github/workflows/release-image.yml` runs only for `v*` tags on `main` or by hand from `main`,
  and only when Verification passed on `main` for that exact commit. It is the only workflow with
  `packages: write` and `id-token: write`.
- `.github/workflows/ci-alarm.yml` reads Actions state and sends a message when Verification or
  Release image fails or times out, or stays queued longer than 20 minutes or running longer than
  105 minutes (runs waiting for approval of the `release` environment are not treated as overdue).
  A cancelled Verification run on `main`, or a cancelled Release image run on `main` or a tag, also
  sends a message unless a newer run or attempt for that same workflow and ref exists. Messages for
  fork runs omit both title and branch name. The only script it runs is
  `scripts/ci_alarm_decision.py`, from `main`. Until its two secrets exist it logs
  `CI_ALARM_UNCONFIGURED` and exits 0.
- Third-party actions are pinned to a commit SHA.

## Settings a workflow file cannot enforce

1. `main` requires the Verification checks before merge.
2. The default workflow token is read-only.
3. The `release` environment has required reviewers and admits only `main` and `v*` tags.
4. Only release owners may push `v*` tags.

Check these in the repository settings; this page does not prove that they are set.
