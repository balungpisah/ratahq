# Backend API acceptance gates

- [x] backend-api-1: History/detail/client inventory and public applicant challenge/status routes invoke authorized service methods with typed validated requests
  EVIDENCE: `cargo test -p ratahq-api --lib` (75 passed, including cross-second retention advancement, restart-stable cursor MAC, and the history-aware concurrency-store forwarding); focused public status route tests; service-backed status methods use the dedicated proof audience/type and never token exchange.

- [x] backend-api-2: Typed client supports bridge contract, one supplied assertion exchange per consumer action and dedicated public proof domain
  EVIDENCE: `cargo test -p ratahq-consumer-client --lib` (41 passed), including history/detail, operator inventory/history, retry metadata, and `public_status_methods_never_exchange_a_workload_token`.

- [x] backend-api-3: API schemas/OpenAPI/route contracts and relevant API/client regression tests pass
  EVIDENCE: `cargo clippy -p ratahq-api --all-targets -- -D warnings`; `cargo test -p ratahq-api --lib` (75 passed); `cargo test -p ratahq-api --test consumer_api` (10 passed); `cargo test -p ratahq-api --test consumer_boundary_http` (15 passed); `cargo check -p ratahq-api -p ratahq-consumer-client`; `scripts/check_public_contract.py`; `check-public-contract.sh`; `check-surface.sh`; `check_raya_fixtures.py --contract`; `check-edge-route-contract.py`; SHA256 manifest; `git diff --check`.
