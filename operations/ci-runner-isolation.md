# CI runner isolation (T08)

The repository no longer routes verification or image publication to self-hosted runners.
`.github/workflows/verification.yml` and `.github/workflows/release-image.yml` select
`ubuntu-24.04`, so pull-request code cannot be scheduled on the persistent runner host that shared
the application private network. GitHub creates a fresh hosted virtual machine for each job and
discards it afterward. This repository decision removes the former custom-label routing ambiguity;
it does not claim control of GitHub's hosted-runner service or prove settings held outside Git.

## Controls enforced by this repository

- Verification is triggered by `pull_request`, ordinary pushes, or manual verification only. Every
  verification job runs on `ubuntu-24.04` with workflow permissions limited to `contents: read`;
  `packages`, `id-token`, and every other unspecified permission are unavailable.
- Verification does not reference repository or environment secrets. Checkout is SHA-pinned and
  uses `persist-credentials: false`, so later repository scripts do not inherit even the read-only
  checkout credential through Git configuration.
- There is no `pull_request_target` trigger. Pull-request code therefore cannot enter the release
  workflow, request an OIDC signing identity, publish a package, or select a privileged runner.
- The release workflow is triggered only by a `v*` tag or manual dispatch. Its job is additionally
  limited to `v*` tag events or a manual run from `main`, uses the `release` environment, and
  refuses a tag whose commit is not an ancestor of `main`.
- Only the environment-bound release job grants `packages: write` and `id-token: write`. The
  workflow default remains `contents: read`; verification never receives those release scopes.
- Every third-party action is pinned to a reviewed 40-character commit SHA. Rust and Cargo inputs
  remain version/lockfile bound. The workflows install the command-line packages used by the
  repository gates instead of relying on packages left on a long-lived runner.

These controls are reviewable repository state. A future change from `ubuntu-24.04`, addition of
`pull_request_target`, permission expansion, secret reference, or action-pin replacement is a
security-boundary change and must be reviewed as such.

## Settings administrators must enforce

The following controls live in GitHub repository, organization, or environment settings and cannot
be created or verified by workflow YAML:

1. Create the `release` environment before enabling the workflow; a referenced missing environment
   can otherwise be created without protection. Require an accountable reviewer, prevent
   self-review, and restrict deployment branches and tags to protected `main` and the governed
   `v*` release pattern.
2. Protect `main` and release tags/rules so an unreviewed commit or mutable tag cannot become an
   admitted ref. Require the verification workflow before merge.
3. Limit who can dispatch workflows, create release tags, approve fork workflows, alter Actions
   permissions, manage environments, and change repository secrets.
4. Keep the default workflow-token permission read-only and disallow Actions from creating or
   approving pull requests unless a separately reviewed workflow needs that capability.
5. Restrict allowed Actions to the pinned publishers used here (or an equivalent organization
   allowlist), and review automated action-pin updates as untrusted pull requests.
6. Ensure private application services and management endpoints are not exposed to the public
   network. GitHub-hosted verification jobs have ordinary outbound internet access; absence of
   application credentials is not a substitute for application-side network and authentication
   policy.

No self-hosted runner group or custom runner label is part of the current workflow contract.
Administrators may retain legacy runners for unrelated work, but these workflows must not be given a
self-hosted fallback.

## External evidence

Repository inspection can establish the trigger, runner selector, permissions, action pins, and
ref checks above. It cannot establish environment reviewers, branch/tag rules, administrator
membership, GitHub-hosted runner destruction, network exposure, registry policy, or a successful
signing ceremony.

Before treating release signing as operationally admitted, retain:

- an export or authenticated read-only capture of the `release` environment protection rules and
  the `main`/`v*` rulesets;
- workflow-run links showing pull-request jobs used distinct GitHub-hosted job instances and had no
  package/OIDC authorization;
- an authorized release run from an admitted ref, its exact image digest, attached SBOM/provenance,
  vulnerability result, and independently verified signature identity;
- an authorized negative attempt showing manual release from a non-`main` ref is skipped/refused,
  plus confirmation that a release tag outside `main` is refused before registry login or build;
- independent evidence for application-network exposure and GitHub's hosted-runner service
  assurances where organizational policy requires it.

The 2026-09-05 read-only observation of one legacy `sabrang-ci` runner and no `release` environment
was historical evidence for the old self-hosted design. The current YAML no longer selects that
runner, but it still does not create the required environment or rulesets. Those external controls
and a legitimate signing run must not be fabricated from repository state.
