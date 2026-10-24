# Prepared review publication — 2026-10-24

Local branch: `fix/debt-performance-followup` → main. Proposed title: **Harden delivery verification and retain write-performance findings**. Proposed state: draft PR. No push or PR has been authorized or performed for these commits.

## Prepared PR description

The opt-in profiler CI compile could lose its required cfg when encoded Rust flags were inherited. Current main verification also fails because the CI image omits Node required by browser-signing tests and the engine lockfile has seven vulnerability advisories. Clear the overriding flags, install/check the Ubuntu Node package, and apply compatible patches to the four affected packages plus Tokio's separately reported I/O-safety advisory. Application Rust source and wire/storage interfaces are unchanged.

Final local validation passes: 1,342 workspace tests across 40 executables with real disposable PostgreSQL, four signing tests using Ubuntu's Node package, actual opt-in profiler release compilation/runtime smoke, engine static checks/Rustdoc and both lockfile audits with zero vulnerabilities/warnings. Deployment configuration/admission preparation passed; the historical admission packet correctly refused the new source.

Two separate controlled Linux comparisons retain 168 complete trials and 145,536 successful timed requests, every pair/outlier, replay/restart checks and zero snapshot-preflight refusals. The write-performance question remains unresolved: the original-runtime comparison has write/32 goodput −3.15% and mixed/32 write p99 +22.44%; the delivery-patch comparison has write/32 goodput −2.70% and slow-body goodput −3.72%. Results do not establish equivalence or a causal fix. Full methods, identities, raw samples, CI failures and deployment boundaries are in `readiness-evidence/verification-layered-test-evidence/2026-10-24-debt-followup/`.

The existing main verification run `40000412076` failed; remote confirmation of this branch is pending publication. Review the CI image change under the repository's host-security policy. This PR supplies no deployment admission or production-capacity claim.

## Permission and automation scope

The requested next approval is only to push this scoped feature branch and open its draft PR. Verification then runs and may publish the content-addressed CI environment image to GHCR; configured CI alarms may notify. Main branch-protection settings could not be inspected with this integration (403).

The branch/PR does not automatically deploy the application. Release-image publication requires a v* tag or manual main dispatch through the release environment. Merging, release publication, deployment and destructive/shared-environment operations remain separately governed and are not part of this proposed approval.
