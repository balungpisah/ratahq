# Gates: CI and ops probes

Scope: T08, T10, T11. Own workflows, invariant probe, mutation-worktree tooling. Live runner probes require authorization.

- [ ] G1: T08 external runner isolation is implemented and verified.
  EVIDENCE: repo-owned YAML uses distinct label selectors (`sabrang-ci-pr`, `sabrang-ci-release`), SHA-pinned actions, and declares `environment: release`. Labels are not protected groups. Read-only GitHub inspection found one runner carrying only `sabrang-ci` and no `release` environment; group membership was not observable at repository scope. `operations/ci-runner-isolation.md` records the required controls.
  OPEN: actual protected-group access, ephemeral cleanup, application-network/credential denial, and legitimate signing probes remain unauthorized and unverified. No shared control was mutated.

- [x] G2: T10 invariant monitoring distinguishes 0/1/absent/stale.
  EVIDENCE: `deploy/observability/alerts.yaml` has Missing/Violation/Stale rules. `scripts/development/contextual-abstention-probe.sh` writes 1 for `propagation-not-authorized` fixtures and 0 otherwise without credential labels. `deploy/observability/alerts_test.yaml` added for promtool.

- [x] G3: T11 mutation verification uses a disposable copy, never the live worktree.
  EVIDENCE: `python3 scripts/falsify_guards.py --self-test-isolation` printed `FALSIFY_ISOLATION_OK` after mutating only the copy. Cargo uses a private `CARGO_TARGET_DIR`. `--in-place` is not offered.
