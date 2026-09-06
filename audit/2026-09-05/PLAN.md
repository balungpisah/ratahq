# Audit contract

Date: 2026-09-05. Mode: unlazy orchestrated, independent review leaves plus parent integration.

Deliver an audit, not fixes. All source is read-only. Write only audit artifacts under this directory; the parent adds a pointer to root GATES.md. Preserve all existing dirty files. Never run production deployment, real credentials, concealed/held-out research experiments, messaging, or historical release ceremonies. Disposable local test databases are permitted.

Each reviewer must inventory every assigned code/config/test file, read implementation fully (chunk large files), and record exact coverage and exclusions. Trace boundary crossings and test assumptions. Separate confirmed defects, design risks, assurance gaps and rejected hypotheses. Each finding requires file:line, trigger, impact, evidence, minimal remediation, and meaningful regression acceptance criteria. Do not equate size, unwraps in tests, lint suppression or missing preferred frameworks with bugs. Do not claim ISO certification or empirical model validity from tests.

## Ownership and tree

- Math leaf: `engine/ratahq-engine/**`, `engine/ratahq-service/src/{reliability_derivation,room_moderation_projection,context_contracts,evidence_contracts}.rs`; owns `math.md`, `coverage-math.txt`, `gates/math.md`.
- Security leaf: `engine/ratahq-{api,authn,authz,identity,tenancy,consumer-client,shell,cli}/**`, service `client_auth.rs`, `custody.rs`; owns `security.md`, `coverage-security.txt`, `gates/security.md`.
- Persistence leaf: `engine/ratahq-store*/**`, remaining service files and service integration tests; owns `persistence.md`, `coverage-persistence.txt`, `gates/persistence.md`.
- Parent integration: all `experiments/**`, scripts, deployment, CI, API fixtures/schema, manifests, architecture and operational docs, fresh checks, ISO framework, cross-leaf verification, final report and remediation gates.

Supplementary leaves use fresh contexts after the first wave. Research owns `research.md`, `coverage-research.txt`, `gates/research.md`; it covers all experiments source and tests, with source-only inspection of protected execution and no held-out runs. Identity/tenancy completion owns `identity-tenancy.md`, `coverage-identity-tenancy.txt`, `gates/identity-tenancy.md` and completes source ranges handed off by security. These reviews are read-only and do not duplicate finding ownership.

Research is further split at its natural boundary: computation leaf covers experiment source except `successor*`, `replacement*`, `two_channel*`, `bounded_artifact.rs`, and `bin/standing-two-channel-heldout.rs`; a fresh research-custody leaf covers those excluded files and owns `research-custody.md`, `coverage-research-custody.txt`, `gates/research-custody.md`. Both record targeted versus full test coverage explicitly; complete implementation coverage does not imply every fixture is a semantic proof. Tooling review similarly distinguishes structural inventory and targeted semantic review from executed checks.

Read sibling APIs where necessary, but write only assigned artifacts. Test invocation must report actual executed counts and skips. Findings identify current exposure (public runtime/internal candidate/research/tooling). Existing gates are historical claims requiring current verification.

## Status log

- Audit opened; root historical ledgers retained. Existing dirty deployment files are part of the inspected working-tree snapshot.
- Fresh checks: documentation and public schemas pass; admission Compose validation and clean-environment gate fail. Both Rust dependency advisory scans pass. Independent lifecycle regression witnesses run only in a disposable copy. Research/identity supplementary leaves added to close large-source coverage without claiming a sampled review is exhaustive.
