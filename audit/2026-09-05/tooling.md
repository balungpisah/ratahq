# Tooling, deployment and assurance findings

These are current working-tree findings. No deployment was changed or contacted. Priorities: P1 blocks critical use of the affected path; P2 requires remediation before claiming the corresponding guarantee; P3 is bounded maintainability work. These are engineering priorities, not CVSS scores.

## T01 — P1 — Admission status can be manufactured from unverified evidence

Class: confirmed assurance defect. Exposure: release tooling, not a remote application authentication bypass. ISO dimensions: security, reliability.

Evidence: `scripts/production-admission/check_evidence_packet.py:61-96` checks digest syntax, nonempty strings and `expires_at > observed_at`, but never compares expiry with the current clock, resolves/hash-verifies an evidence artifact, verifies a receipt/signature, or binds evidence environment/candidate to the target. Mandatory controls are selected using each input row's mutable `release_required` boolean. `probe_admission.py` reproduces both all-expired fabricated evidence and demotion of all but one required control; both are accepted as ADMITTED. See `evidence/admission-counterexamples.log`.

Remediation: freeze the mandatory control set in the verifier, reject missing/nonboolean flags and unknown admission fields, and distinguish schema validation from admission verification. Keep ADMITTED unreachable until trusted verification receipts bind the exact source/image/environment and evidence-index digest. Validate observation/expiry against an injected clock. An externally governed receipt verifier is sufficient; do not invent a new PKI. If only schema checking is intended, remove its authority to print an admitted verdict.

Acceptance: both preserved counterexamples fail; expired, future-observed, wrong-environment, wrong-candidate, missing artifact, digest mismatch, bad signer, untrusted receipt and required-control demotion each fail independently; a real test-key-signed complete fixture succeeds. No test may use the same fabrication logic as its verifier oracle.

## T02 — P1 — Development proxy still exposes the retired trust API

Class: confirmed integration defect. Exposure: all consumers and the browser shell routed through the shipped development Caddy configuration. ISO: reliability, maintainability.

Evidence: `deploy/development/Caddyfile` forwards `/api/v1/trust/operations` and `/demo/trust/operations`; current `engine/ratahq-api/src/consumer.rs:173-202` exposes contribution and passport routes, and `engine/ratahq-shell/src/app.rs:127-134` exposes demo contribution routes. `engine/ratahq-consumer-client/src/lib.rs:324-352` also uses contribution. New valid requests hit Caddy's catch-all 404; old forwarded routes hit application 404. `scripts/development/check-edge-policy.sh` and `check-shell-edge-policy.sh` still assert the retired surface. Unit tests use direct or mocked upstreams and cannot detect this deployment mismatch.

Remediation: update the narrowly scoped proxy allowlist, methods, URI handling, edge checks and development guide to the current contract. Keep management routes behind the existing operator boundary. Add a disposable proxy-to-real-API-to-shell integration check that traverses both edges, including encoded claim and subject identifiers. Do not restore the retired count-based API to make obsolete probes green.

Acceptance: token exchange, claim submit, lifecycle submit, grant-bound projection, dispute query, shell submit and shell dispute query reach the real handlers through Caddy; unauthorized access returns the handler's typed refusal, not a proxy 404. Retired paths, management paths and metrics remain denied according to the explicit route policy.

## T03 — P2 — Backup row counts and dump describe different database snapshots

Class: confirmed backup/recovery correctness defect. ISO: reliability.

Evidence: `scripts/development/backup-postgres.sh:59-75` counts each table in separate `psql` calls before starting `pg_dump`; the application remains writable. `scripts/development/rehearse-restore.sh:137-139` requires exact equality with those earlier counts. A commit between count and dump produces a valid dump whose restore is rejected. Counts across tables can themselves describe no single database state.

Remediation: export one repeatable-read snapshot, keep the exporting transaction alive, and use it for all metadata queries and `pg_dump --snapshot`; alternatively compute verification metadata from the completed archive in an isolated restore. Define cutoff precisely. PostgreSQL documents synchronized snapshots and the dump snapshot option: https://www.postgresql.org/docs/17/functions-admin.html and https://www.postgresql.org/docs/18/app-pgdump.html.

Acceptance: a disposable test injects writes between metadata collection and dump execution and proves manifest counts match the restored snapshot exactly, without pausing the live application indefinitely. A deliberately corrupt archive still fails.

## T04 — P2 — Backup implementation writes persistent plaintext despite its stated guarantee

Class: confirmed security/operational contract mismatch. ISO: security, reliability.

Evidence: `scripts/development/backup-postgres.sh:51-54,75-83` directs the whole plaintext dump to `$backup_dir/*.dump`, then encrypts it and deletes it. EXIT cleanup cannot run after SIGKILL, host power loss or kernel failure; shredding is not proof of erasure on copy-on-write/storage snapshots. The introductory claim that no unencrypted backup can exist at rest is false. Backup IDs have second precision, so concurrent invocations can also collide on plaintext/ciphertext/manifest paths.

Remediation: stream dump output through encryption with pipefail, compute any plaintext digest through a bounded streaming pipeline, and atomically publish a uniquely named ciphertext/manifest pair only after complete success. Serialize scheduled runs or use collision-resistant exclusive creation. Keep incomplete ciphertext distinct from usable backups. Do not claim guaranteed physical erasure.

Acceptance: kill the producer/encryptor at several points and verify no plaintext dump remains and no partial pair is discoverable as a completed backup; run two backups started in the same second and prove noncollision or explicit locking refusal. A normal encrypted backup restores.

## T05 — P2 — Restore record claims cleanup before cleanup is attempted

Class: confirmed evidence defect. ISO: reliability, security.

Evidence: `scripts/development/rehearse-restore.sh:69-73` ignores failed container/network removal; its success record near the end unconditionally sets `target_destroyed: true` before the EXIT trap runs. A failed Docker cleanup leaves decrypted restored data and a running app while the record says it was destroyed. The manifest's runtime/genesis hashes are recorded by backup but never verified by rehearsal, so image equality alone is also weaker than the recorded compatibility envelope.

Remediation: make explicit cleanup a checked phase before recording successful destruction; inspect resource absence and preserve a failed-cleanup record with exact owned resource names. Use ownership labels to avoid cleaning unrelated resources. Validate the runtime/genesis compatibility fields before launch, or explicitly version and justify which configuration changes are permitted.

Acceptance: fault-injected Docker removal failure yields nonzero exit and `target_destroyed: false` with actionable residue; a normal run proves all owned resources absent. Changed runtime/genesis bytes are refused before process launch unless explicitly admitted by a tested compatibility rule.

## T06 — P2 — Phase 4/5 workspace gates accept real failures by test name

Class: confirmed false-positive verification. ISO: reliability, maintainability.

Evidence: `scripts/check_contextual_passport_v2_phase4.py:132-168` treats a nonzero workspace result as acceptable whenever failed test names equal `ALLOWED_WORKSPACE_FAILURES`, irrespective of why they failed. `probe_workspace_waiver.py` replaces execution output with real-regression messages and demonstrates acceptance. There are 18 names although output says 17. Phase 5 delegates to this path. The separate production workspace harness does execute real PostgreSQL tests; it does not make the Phase 4 claim truthful.

Remediation: route full workspace verification through the existing disposable-PostgreSQL harness and remove failure allowlisting. If a deliberately limited local check is retained, label its coverage as partial and keep it distinct from release verification. Run service tests once per aggregate and evaluate all required-name groups against that one result instead of recursively rerunning Phase 3/4/5 suites.

Acceptance: semantic failures in any database test fail the aggregate even with all expected names; missing database, missing tests, ignored tests and unexpected process failures fail closed. Counts are parsed from execution. A normal real-PostgreSQL run passes; a trace of aggregate command execution shows no redundant identical suite executions.

## T07 — P2 — Current admission configuration check fails on the shell credential mount

Class: reproduced integration regression in existing dirty deployment changes. ISO: reliability, maintainability.

Evidence: `scripts/production-admission/check-engineering.sh:33-38` supplies three dummy variables to `docker compose config --quiet`, but current `deploy/development/compose.yaml` also requires `RATAHQ_SHELL_CREDENTIAL`. Fresh `check-all.sh` exits 1 with `invalid spec: :/run/secrets/ratahq-shell/credential.json:ro: empty section between colons`; see `evidence/admission.log`.

Remediation: provide a disposable, nonsecret shell fixture path when validating the complete stack, or put the shell behind an explicitly validated optional profile. Declare required Compose variables with clear diagnostics and document/build the separate shell image consistently. Preserve the user's current deployment work.

Acceptance: fresh checkout config validation works without any real credential/environment files; the intended runtime profile still refuses missing actual required inputs. Exercise with environment variables cleared, not an operator's populated shell.

## T08 — P1 risk — Pull-request jobs and release signing share a persistent privileged runner class

Class: deployment trust-boundary risk; remote repository settings and actual runner lifetime were not inspected. ISO: security.

Evidence: `.github/workflows/verification.yml` runs pull-request code on `[self-hosted, Linux, X64, sabrang-ci]`; `release-image.yml` uses the same class with packages-write and OIDC token permissions. `deploy/hetzner/cloud-init-ci.yaml.tftpl` provisions a persistent host with Docker and an administrator with passwordless sudo; the documented host is also on the application's private network. Workflow/config files do not establish clean ephemeral isolation between untrusted changes and signing. This is not evidence of an actual compromise.

Remediation: run untrusted changes on ephemeral isolated workers with no application-network or signing access; use a separate protected release runner group and exact reviewed-ref admission. Pin third-party actions to reviewed commit SHAs and automate their updates. Document any externally enforced repository/runner controls and test their effect. GitHub's primary guidance: https://docs.github.com/en/actions/reference/security/secure-use and https://docs.github.com/en/actions/reference/runners/self-hosted-runners.

Acceptance: an untrusted-PR probe cannot retain files/processes into a release job, cannot reach the application network, cannot obtain release credentials, and cannot select the protected release group. Release signing works only for admitted refs; checks include external runner-group and branch/tag rules, not just YAML token searches.

## T09 — P2 — Clean-environment policy contradicts the actual Python dependencies

Class: confirmed verification/coherence gap. ISO: maintainability, reliability.

Evidence: `scripts/readiness/clean_environment_setup.sh:105-139` scans only `scripts/**/*.py` and requires stdlib-only imports. Current `scripts/check_raya_fixtures.py:13-14` imports jsonschema and referencing, so this readiness gate now fails even when both dependencies are installed. Fresh execution reports both imports as hidden dependencies; see `evidence/clean-environment.log`. `scripts/production-consumer/check-public-contract.sh:10-20` additionally embeds Python requiring `jsonschema >=4.26` and `referencing`, which the scan cannot see. CI installs jsonschema in one job, while bootstrap and README prerequisites omit it. Other readiness scripts retain comments saying authz is not wired despite current service integration.

Remediation: one versioned development dependency declaration and bootstrap check for the actual gate runtime; move substantial embedded Python into normal modules. Correct outdated architecture/readiness prose using current call paths. Do not add another checker that only searches for the desired words.

Acceptance: provision the documented tools in an empty environment and execute the advertised gates successfully; deleting the dependency yields an actionable bootstrap refusal. Requirement maps refer to current modules and tested enforcement paths.

## T10 — P2 — Contextual abstention alert detects missing probe, not violated invariant

Class: confirmed monitoring logic gap; current public contract is a separate migration concern under T02. ISO: reliability.

Evidence: `deploy/observability/alerts.yaml` has only `absent(ratahq_contextual_probe_abstained)` although its description tells the prober to emit 0 when abstention fails. An existing series with value 0 silences the missing-probe rule and triggers no violation rule. `check-observability.sh` intentionally exempts the external metric and only checks metric name presence; there is no shipped probe implementation.

Remediation: define the invariant applicable to the current public contract, ship its authenticated synthetic probe or explicitly retain it as an external unmet control, and alert on zero/invalid/stale as well as absent. Separate an application regression from a prober outage.

Acceptance: promtool rule tests cover absent, 0, 1 and stale series; an end-to-end local probe fixture returns 0 on a deliberately violating response and the violation alert fires. No credentials or subject values appear in metric labels.

## T11 — P2 — Mutation verification operates on the developer's live source tree

Class: confirmed tooling isolation risk, documented but unresolved. ISO: reliability, maintainability.

Evidence: `scripts/falsify_guards.py:763-822` overwrites real engine files and keeps backups only in memory. The script explicitly acknowledges SIGKILL/crash can leave mutations behind. Concurrent editing can also be overwritten by restore, and a concurrent build can compile deliberately weakened code. Signal handlers do not establish isolation. This audit did not run that mutation harness on the working tree.

Remediation: run every mutation in an owned disposable checkout/copy with a separate target directory, record the exact base revision plus dirty overlay if intentionally tested, and leave the source worktree untouched. Keep state-based probes and distinguish compilation failures from property failures; these are useful existing mechanisms.

Acceptance: hash the original source tree, run and interrupt a mutation session, and verify byte equality afterward; concurrent original-tree edits survive. The disposable copy can be discarded after a crash, and evidence identifies the exact tested snapshot.

## Positive observations and rejected hypotheses

The deployment distinguishes migration/runtime credentials; Kubernetes sets nonroot, read-only filesystem, dropped capabilities and no service-account token. The process test harness uses disposable owned databases and checks actual named execution. Closed API schemas, negative fixtures and problem vocabulary pass the fresh public-contract check. Historical review validators explicitly disclaim semantic truth and are not counted as proof of current source correctness. Development-only tags or unfilled production templates are not themselves reported as an active production vulnerability. Missing cargo-audit is not a defect: available cargo-deny is used for the fresh advisory scan.
