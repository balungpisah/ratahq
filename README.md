# RataHQ

[![Verification](https://github.com/balungpisah/ratahq/actions/workflows/verification.yml/badge.svg)](https://github.com/balungpisah/ratahq/actions/workflows/verification.yml)

RataHQ combines an [OKF 0.2 knowledge bundle](knowledge/index.md) with a Rust 2024 modular-monolith implementation in [`engine/`](engine/). Rust 1.97.1 is pinned in both Cargo roots and in the container build. PostgreSQL is the authoritative persistence implementation, and the supported consumer API is packaged by the root [`Dockerfile`](Dockerfile) with Kubernetes manifests under [`deploy/kubernetes/`](deploy/kubernetes/).

This is an integrated local release candidate, not a production-readiness claim. Production admission accepts owner-delegated AI review; external assurance is optional. Deployment, monitoring, operational ownership, and actual review evidence remain required.

The north star is: **trust earned somewhere should help a person begin somewhere new**. RataHQ explores a global trust substrate within one system—a durable ledger, derived typed graph, and contextual projections—without creating a universal score of human worth. A job-market passport is one edge application.

Key distinctions:

- the ledger records scoped assertions and lifecycle events, not reputation balances;
- Common standing, recipient-relative trust, evidence sufficiency, and bounded substantive assessment are separate outputs;
- ontology constrains where trust may travel, while propagation estimates how far;
- anchors and mappings are governed, versioned, and contestable; and
- portable trust helps a relationship begin, then yields to sufficient direct experience.

## How it works

1. **Enrol a member** — your backend calls `POST /api/v1/memberships` with an application-local `account_ref` and a fresh `Idempotency-Key` header, receiving a scoped `membership_handle` backed by an authority row and MAC-authenticated receipt.
2. **Submit signed evidence** — your workload signs canonical contribution records (`POST /api/v1/evidence/records`) and lifecycle transitions (`POST /api/v1/evidence/transitions`) with its registered Ed25519 key at its current key epoch.
3. **Read a live contextual trust opinion** — your backend calls `POST /api/v1/passport/trust-opinion` for a specific `(subject, context_id, view)` under an active presentation grant, reading `abstentions` before any number.

- **End-person control (`/me`)** — people claim their membership through a two-sided OIDC ceremony, inspect their record, and manage presentation grants, without exposing a universal score. Sharing records between applications is not published yet.

  If you lose your passkey device, use a saved recovery code on `/me` to start recovery.
  A code opens a read-only session. An adjudicator can complete recovery after the
  72-hour waiting period if nobody objects. Completion ends all your old passkeys.
  There is no time limit to add a replacement. Once you add it, the option
  to confirm a new passkey by signing in ends.
  Sign in to RataHQ again, choose **Sign in to add a new passkey**, then name and
  create it on your device. Use that passkey to add another on a second device.

- **Offline LLM-assisted parameter tuning** — operators and governors inspect graph health, simulate candidate parameters, and run shadow comparisons offline with `ratahq-cli` (`trust-health`, `trust-simulate`, `trust-shadow-diff`); see [`docs/llm-parameter-advisor.md`](docs/llm-parameter-advisor.md).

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
| [`sdk/`](sdk/) | First-party consumer client libraries: Elixir ([`sdk/elixir/`](sdk/elixir/)), TypeScript/Node.js ([`sdk/typescript/`](sdk/typescript/)), and Python ([`sdk/python/`](sdk/python/)); the Rust client and CLI live in [`engine/ratahq-consumer-client/`](engine/ratahq-consumer-client/) | You are writing a consumer integration |
| [`knowledge/`](knowledge/) | The OKF 0.2 knowledge bundle — the concepts, ontology and prior art the engine implements | You want to know *why* a rule exists |
| [`scripts/`](scripts/) | Every executable gate and check. The aggregates named above live here | You are running verification |
| [`deploy/`](deploy/) | Compose, Caddy, Kubernetes and OpenTofu for the development host | You are deploying or changing infrastructure |
| [`operations/`](operations/) | Runbooks and operating contracts: deployment, CI isolation, custody, admission | You are operating a live instance |
| [`audit/`](audit/README.md) | Dated independent audits, remediation ledgers and deployment records, indexed by status | You are checking what was reviewed and what remains open |
| [`gates/`](gates/) | Dated readiness ledgers. Root files are machine-marked `historical: true`; subdirectory phase ledgers record evidence and may keep intentionally deferred release-boundary boxes open | You are tracing how a decision was reached |
| [`readiness-evidence/`](readiness-evidence/) | Recorded outputs backing readiness claims | You are verifying an evidence citation |

Start with [`engine/`](engine/) and [`api/`](api/) for the software, [`knowledge/`](knowledge/)
for the ideas, and [`audit/README.md`](audit/README.md) for the dated audit index.
[`docs/`](docs/) is the navigation layer; dated phase records live under
[`docs/records/`](docs/records/). The loose root files (`GATES.md`, `PLAN.md`) belong to the
closed OKF 0.2 conceptual-foundation phase and stay at the root because checkers resolve them
by path — check each file's header for its status, and consult the audit index for dated records.

**AI agents:** [`AGENTS.md`](AGENTS.md) is the canonical entry point — persona-based
reading paths (integrate / operate / change) plus the hard rules an automated reader
must not violate (idempotency ceremony, `/api/v1`, provisioning source of truth).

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
sudo python3 scripts/development/check-firewall-posture.py --host   # on the deployed host
```

`--host` proves the live posture: by owner decision (2026-09-24) the development edge is
`open` to the internet, so the check confirms no `RATAHQ-EDGE` allowlist chain shadows it.
The legacy `--firewall <firewall-id>` mode (cloud firewall) applies only while the
`allowlist` policy is selected; see the [stack runbook](deploy/development/README.md).

`scripts/development/record-deployment.sh` then writes the host's `DEPLOYED-REVISION` and
`verify-deployment-record.sh` compares it with the repository.

They exist because on 2026-09-07 the deployed host was five days stale, served retired routes,
served none of the current contract, and answered on the public internet while four documents
said it could not. Every repository gate passed throughout.
[`audit/2026-09-07/deployment/DEPLOYMENT-DRIFT.md`](audit/2026-09-07/deployment/DEPLOYMENT-DRIFT.md)
records it.

## Status and license

This is an integrated release candidate, not a production-readiness claim: deployment, monitoring,
operational ownership, and candidate-bound admission evidence remain required before claiming
production readiness. The public repository runs its full verification suite on GitHub-hosted
`ubuntu-24.04` runners ([`verification.yml`](.github/workflows/verification.yml)) and ships
authority rows with MAC-authenticated receipts and history, keyset-paginated evidence queries,
the two-sided OIDC `/me` claim ceremony, four first-party consumer
SDKs (Rust, Elixir, TypeScript/Node.js, Python), and offline LLM-assisted parameter analysis
([`docs/llm-parameter-advisor.md`](docs/llm-parameter-advisor.md)). Dated historical audit and
remediation records are indexed at [`audit/README.md`](audit/README.md).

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

One command runs the static checks plus the knowledge/documentation aggregates (the local
subset of CI's `static-and-documentation` job — CI additionally runs `cargo audit`):

```sh
bash scripts/verify.sh
```

The executable aggregate gates are:

```sh
bash scripts/test_all_gates.sh
bash scripts/test_production_docs.sh
bash scripts/test_readiness_gates.sh
python3 scripts/falsify_guards.py
python3 scripts/check_contextual_passport.py --workspace
bash scripts/production-consumer/run-scoped-gates.sh all
bash scripts/production-admission/check-all.sh
```

The workspace and production-consumer aggregates create disposable PostgreSQL containers and fail if Docker is unavailable or a database test does not execute. Filtered release-ledger tests use `scripts/production-consumer/run-named-test.sh`, which refuses Cargo's otherwise-successful zero-test result. `test_production_docs.sh` (which runs `test_all_gates.sh`), `test_readiness_gates.sh`, `falsify_guards.py`, `check_contextual_passport.py --workspace` and `run-scoped-gates.sh all` also run in GitHub Actions ([`verification.yml`](.github/workflows/verification.yml)); `scripts/production-admission/check-all.sh` is the operator's local admission procedure and is not wired into CI.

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
clients: browser frontends never hold workload secrets, so every consumer keeps its RataHQ
private keys and bearer tokens in its own backend.

## Production admission

The repository includes an executable [engineering evidence procedure](operations/production-admission/engineering.md),
[operations agreement](operations/production-admission/operations.md), and
[governance contract](operations/production-admission/governance.md). Their machine-readable
[status ledger](operations/production-admission/evidence.json) reports `ADMITTED` for the exact
pinned candidate it records (source commit, image digest, environment) under the owner-delegated
AI policy — not independent external certification, and not a claim that the current HEAD is
admitted. Any changed source, image or environment requires refreshed candidate-bound evidence
before admission may be claimed again. That evidence expired on 2026-12-22: `--require-admitted`
refuses it until the owner renews it on the real host. Development gates check the stored packet
as of its own `updated_at` and report the lapse without failing.

The active [v2 policy](operations/production-admission/review-policy.json) allows disclosed AI
security, privacy, and production-admission approval. External reviews, approval signatures,
custodians, and witnesses are optional assurance. The verifier binds approval to the exact source,
image, environment, and evidence, with zero unresolved Blockers/Majors. Deployment uses
`check_evidence_packet.py --require-admitted` with the expected target values; see the
[release procedure](operations/production-admission/governance.md#4-ai-release-admission).
