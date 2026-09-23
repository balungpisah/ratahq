# RataHQ

RataHQ combines an [OKF 0.2 knowledge bundle](knowledge/index.md) with a Rust 2024 modular-monolith implementation in [`engine/`](engine/). Rust 1.97.1 is pinned in both Cargo roots and in the container build. PostgreSQL is the authoritative persistence implementation, and the supported consumer API is packaged by the root [`Dockerfile`](Dockerfile) with Kubernetes manifests under [`deploy/kubernetes/`](deploy/kubernetes/).

This is an integrated local release candidate, not a production-readiness claim. Production admission accepts owner-delegated AI review; external assurance is optional. Deployment, monitoring, operational ownership, and actual review evidence remain required.

The north star is: **trust earned somewhere should help a person begin somewhere new**. RataHQ explores a global trust substrate within one system—a durable ledger, derived typed graph, and contextual projections—without creating a universal score of human worth. A job-market passport is one edge application.

Key distinctions:

- the ledger records scoped assertions and lifecycle events, not reputation balances;
- Common standing, recipient-relative trust, evidence sufficiency, and bounded substantive assessment are separate outputs;
- ontology constrains where trust may travel, while propagation estimates how far;
- anchors and mappings are governed, versioned, and contestable; and
- portable trust helps a relationship begin, then yields to sufficient direct experience.

Validate the bundle with:

```sh
python3 scripts/okf_lint.py knowledge --check-index-coverage
bash scripts/test_okf_lint.sh
python3 scripts/check_rebase.py knowledge
python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md
python3 scripts/check_review_rectification.py knowledge --check all
bash scripts/test_rebase_checks.sh
```

## Repository map

RataHQ carries an unusually large evidence trail beside its code. This is what each top-level
directory is, so you can skip what you do not need.

| Path | What it is | Read it when |
| --- | --- | --- |
| [`docs/`](docs/index.md) | The documentation wiki — curated reading paths for operators, integrators, and reviewers | You want the map before the territory |
| [`engine/`](engine/) | The Rust 2024 modular monolith. All runtime behaviour lives here. | You are changing how RataHQ works |
| [`api/`](api/) | The versioned public consumer contract: OpenAPI plus request/response fixtures | You are integrating against RataHQ |
| [`sdk/`](sdk/) | Consumer client libraries (`elixir/` for Wala; the Rust client lives in `engine/ratahq-consumer-client`) | You are writing a consumer integration |
| [`knowledge/`](knowledge/) | The OKF 0.2 knowledge bundle — the concepts, ontology and prior art the engine implements | You want to know *why* a rule exists |
| [`scripts/`](scripts/) | Every executable gate and check. The aggregates named above live here | You are running verification |
| [`deploy/`](deploy/) | Compose, Caddy, Kubernetes and OpenTofu for the development host | You are deploying or changing infrastructure |
| [`operations/`](operations/) | Runbooks and operating contracts: deployment, CI isolation, custody, admission | You are operating a live instance |
| [`audit/`](audit/) | Dated independent audits and their remediation ledgers | You are checking what was reviewed and what remains open |
| [`gates/`](gates/) | Historical readiness ledgers, machine-marked and excluded from current readiness | You are tracing how a past decision was reached |
| [`experiments/`](experiments/) | Research oracles and falsification pilots. Not shipped | You are working on trust propagation research |
| [`readiness-evidence/`](readiness-evidence/) | Recorded outputs backing readiness claims | You are verifying an evidence citation |

Start with [`engine/`](engine/) and [`api/`](api/) for the software, [`knowledge/`](knowledge/)
for the ideas, and [`audit/2026-09-05/REMEDIATION-GATES.md`](audit/2026-09-05/REMEDIATION-GATES.md)
for the current open-work ledger. The loose `*.md` files at the repository root
(`GATES.md`, `PLAN.md`, `CONTEXTUAL-PASSPORT-V2-*.md`, `CONSUMER-BOUNDARY-FINDINGS.md`,
`INTERNAL-SOCIAL-RELEASE-PLAN.md`) are phase records, not the current ledger: check each
file's header for its status, and treat the audit ledger above as authoritative for open work.

## Deploying

A version change is a clean cut, not a migration: RataHQ has no customers and no data anyone
depends on, so the operator procedure is to destroy and re-initialise rather than to migrate.
[`operations/clean-cut-deployment.md`](operations/clean-cut-deployment.md) is the runbook, and
it carries the trigger that re-arms the full backup-and-restore procedure once real data
exists.

Two checks look at a running host rather than at this repository, which is what the rest of
the ledger does. Run both after every deployment:

```sh
scripts/development/check-deployed-contract.sh https://<origin>
python3 scripts/development/check-firewall-posture.py --firewall <firewall>   # Hetzner cloud firewall
sudo python3 scripts/development/check-firewall-posture.py --host             # on a host with the edge allowlist
```

`scripts/development/record-deployment.sh` then writes the host's `DEPLOYED-REVISION` and
`verify-deployment-record.sh` compares it with the repository.

They exist because on 2026-09-07 the deployed host was five days stale, served retired routes,
served none of the current contract, and answered on the public internet while four documents
said it could not. Every repository gate passed throughout.
[`audit/2026-09-07/deployment/DEPLOYMENT-DRIFT.md`](audit/2026-09-07/deployment/DEPLOYMENT-DRIFT.md)
records it.

## Status and license

This is a local release candidate, not a production-readiness claim. The open work is tracked
in [`audit/2026-09-05/REMEDIATION-GATES.md`](audit/2026-09-05/REMEDIATION-GATES.md).

Licensed under the Apache License 2.0 — see [`LICENSE`](LICENSE). Apache-2.0 permits use,
modification and redistribution, including commercially, provided the license and any notices
are preserved; it also grants a patent licence from contributors and withdraws it from anyone
who brings a patent claim over the work.

## Build and verification

Prerequisites are Git, Python 3, Rustup, Docker, Bash, `curl`, `jq`, `perl`, and `rg`. Python gate scripts declare third-party packages in [`scripts/requirements.txt`](scripts/requirements.txt) (`jsonschema` 4.26 or newer, plus `referencing`). Check the pinned toolchain, locked Rust graphs, and declared Python packages with:

```sh
python3 -m pip install -r scripts/requirements.txt
bash scripts/bootstrap-dev.sh
```

Run the engine's static checks from the repository root:

```sh
cargo fmt --manifest-path engine/Cargo.toml --all -- --check
cargo clippy --manifest-path engine/Cargo.toml --workspace --all-targets --all-features -- -D warnings
cargo check --manifest-path engine/Cargo.toml --workspace --all-targets
```

A bare `cargo test --workspace` is not the intended full-suite entry point: the
process-boundary tests in `ratahq-api` require `RATAHQ_PROCESS_DATABASE_URL` and fail
closed when it is absent. The aggregate gates below provision disposable PostgreSQL
containers and run the complete suite.

One command runs the static checks plus the two documentation aggregates above
(same steps as CI's `static-and-documentation` job):

```sh
bash scripts/verify.sh
```

The executable aggregate gates are:

```sh
bash scripts/test_all_gates.sh
bash scripts/test_production_docs.sh
bash scripts/test_readiness_gates.sh
python3 scripts/check_contextual_passport_v2_phase5.py --all
bash scripts/production-consumer/run-scoped-gates.sh all
bash scripts/production-admission/check-all.sh
```

The readiness and production-consumer aggregates create disposable PostgreSQL containers and fail if Docker is unavailable or a database test does not execute. Filtered release-ledger tests use `scripts/production-consumer/run-named-test.sh`, which refuses Cargo's otherwise-successful zero-test result. These same aggregates run in GitHub Actions.

The current knowledge-gate runner is deliberately non-circular: it verifies immutable independent-review artifacts, substantive root-gate state, current leaf ledgers, mutation alarms, and structural checks separately. Automated checks establish inventory and declared anchors, not semantic consistency; immutable human review owns that judgment. Historical `gates/*.md` files are machine-marked and excluded from current readiness. Draft cards record real open questions, not implementation authorization.

## Consumer integration

The `ratahq-consumer` binary generates workload-held Ed25519 credentials, exchanges
`private_key_jwt` assertions, activates operator-preapproved applications, and submits or retrieves
trust operations. Build it with:

```sh
cargo build --manifest-path engine/Cargo.toml --locked -p ratahq-consumer-client
engine/target/debug/ratahq-consumer --help
```

The [development deployment guide](deploy/development/README.md) documents the public route policy,
SSH-tunneled management workflow, and key-custody boundary. Browser frontends are not trusted
clients: Raya and Rakan must keep RataHQ private keys and bearer tokens in their backends.

## Production admission

The repository includes an executable [engineering evidence procedure](operations/production-admission/engineering.md),
[operations agreement](operations/production-admission/operations.md), and
[governance contract](operations/production-admission/governance.md). Their machine-readable
[status ledger](operations/production-admission/evidence.json) reports `ADMITTED` for the exact
pinned candidate it records (source commit, image digest, environment) under the owner-delegated
AI policy — not independent external certification, and not a claim that the current HEAD is
admitted. Any changed source, image or environment requires refreshed candidate-bound evidence
before admission may be claimed again.

The active [v2 policy](operations/production-admission/review-policy.json) allows disclosed AI
security, privacy, and production-admission approval. External reviews, approval signatures,
custodians, and witnesses are optional assurance. The verifier binds approval to the exact source,
image, environment, and evidence, with zero unresolved Blockers/Majors. Deployment uses
`check_evidence_packet.py --require-admitted` with the expected target values; see the
[release procedure](operations/production-admission/governance.md#4-ai-release-admission).
