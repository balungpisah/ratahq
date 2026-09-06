# RataHQ

RataHQ combines an [OKF 0.2 knowledge bundle](knowledge/index.md) with a Rust 2024 modular-monolith implementation in [`engine/`](engine/). Rust 1.97.1 is pinned in both Cargo roots and in the container build. PostgreSQL is the authoritative persistence implementation, and the supported consumer API is packaged by the root [`Dockerfile`](Dockerfile) with Kubernetes manifests under [`deploy/kubernetes/`](deploy/kubernetes/).

This is an integrated local release candidate, not a production-readiness claim. The readiness ledger still records deployment, monitoring, operational ownership, and external review dependencies that cannot be established by local tests.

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
[status ledger](operations/production-admission/evidence.json) intentionally reports
`NOT_ADMITTED`: templates and locally passing mechanisms do not establish real-host evidence,
assigned operators, independent review, governed custody, or accountable signatures.
