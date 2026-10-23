# Gates: atomic service state, operation outcome and bounded retention

Scope: Commit one consumer transition and its exact result in one store transaction, with a sealed retention and mutation-time rollback policy.

- [x] AO1: Result bodies are absent from sealed client authority; one atomic Store call publishes the service snapshot and immutable scoped operation, while exact replay returns the original without advancing revision.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-service test consumer_restart_replay overlapping_operation_retry_preserves_its_live_checkpoint && echo PCV1_AO1_OK
  EXPECT: PCV1_AO1_OK
  EVIDENCE: PASS — one commit plus a stale concurrent exact replay returned identical bytes at revision 4, installed the concurrent state, and admitted a follow-up commit; `PCV1_AO1_OK`. 2026-09-07: the named test was `concurrent_identical_operation_rehydrates_before_followup_command`, which `e21bb94` renamed to `overlapping_operation_retry_preserves_its_live_checkpoint` without updating this CHECK, so the contract audit refused on an absent test. Same fixture, same invariant; re-pointed and re-run.

- [x] AO2: Failure before transaction, rollback inside transaction, lost acknowledgement after commit and restart never expose split state/result or a false retry outcome.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-service test consumer_restart_replay complete_service_state_is_atomic_and_durable && echo PCV1_AO2_OK
  EXPECT: PCV1_AO2_OK
  EVIDENCE: PASS — injected lost atomic acknowledgement reconciled exact snapshot+operation and restart preserved the one outcome; adapter AO4 rejects invalid/conflicting candidates without state movement; `PCV1_AO2_OK`.

- [x] AO3: Creation time, future skew, maximum age, mutation-time high-water mark, stale tombstones and bounded capacity are sealed and fail closed; old operation replay never executes anew. Read-only time trust remains deployment-supplied.
  CHECK: cd engine && cargo test --locked -p ratahq-service retention_tests && cd .. && scripts/production-consumer/run-named-test.sh ratahq-service test consumer_service_journey retry_conflict_stale_and_isolation_outcomes_are_typed && echo PCV1_AO3_OK
  EXPECT: PCV1_AO3_OK
  EVIDENCE: PASS — 4 retention/restore/budget tests and the typed stale/future/rollback/replay journey passed; `PCV1_AO3_OK`.

- [x] AO4: In-memory and real PostgreSQL adapters pass the same atomic insert/replay/conflict/rollback semantics without a silent skip.
  CHECK: cd engine && cargo test --locked -p ratahq-store atomic_operations_are_operator_partitioned_and_pruned_locally && cd .. && test -n "$RATAHQ_TEST_DATABASE_URL" && scripts/production-consumer/run-named-test.sh ratahq-store-postgres test postgres_semantics atomic_service_operation_is_concurrent_partitioned_and_restart_durable && echo PCV1_AO4_OK
  EXPECT: PCV1_AO4_OK
  EVIDENCE: PASS — in-memory exact atomic regression 1/1 and real PostgreSQL exact regression 1/1 with no skip marker; full real PostgreSQL suite 18/18.

- [x] AO5: Strict service/store/PostgreSQL tests, lint, format and scoped diff hygiene pass.
  CHECK: cd engine && test -n "$RATAHQ_TEST_DATABASE_URL" && cargo test --locked -p ratahq-service -p ratahq-store -p ratahq-store-postgres && cargo clippy --locked -p ratahq-service -p ratahq-store -p ratahq-store-postgres --all-targets --all-features -- -D warnings && cargo fmt --all -- --check && echo PCV1_AO5_OK
  EXPECT: PCV1_AO5_OK
  EVIDENCE: PASS — service/store/PostgreSQL scoped suites passed (including real PG 18/18), strict all-target/all-feature clippy and formatting passed; `PCV1_AO5_OK`.

## Retired checks

- AO3: RETIRED 2026-10-22 trust-input channel removed (remediation F-04, Step 11a); generic time-window, expired typed-claim receipt and bounded authority-capacity coverage remain; retention_tests coverage retained via cargo test --locked -p ratahq-service retention_tests; no successor for trust-input caller timestamp validation, time-window/high-water and capacity-limit persistence assertions across restart, or replay after physical operation-row pruning; SUCCESSOR: scripts/production-consumer/run-named-test.sh ratahq-service lib client_auth::retention_tests::operation_window_preserves_time_boundaries_without_retaining_receipts && scripts/production-consumer/run-named-test.sh ratahq-service test consumer_service_journey expired_operation_rows_are_absent_before_the_purge_reaches_them && scripts/production-consumer/run-named-test.sh ratahq-service test consumer_service_journey per_client_retention_shares_survive_restart_and_isolate_noisy_neighbors
