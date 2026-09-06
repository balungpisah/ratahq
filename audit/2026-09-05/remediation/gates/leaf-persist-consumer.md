# Gates: persist-consumer

Scope: PERSIST-01 orthogonal finality; PERSIST-02 poisoned operation reads; expose `poison_flag()` as `Arc<AtomicBool>` for SEC-05. Own only `consumer.rs`, `persistence.rs`, and the two named consumer test files. Full matrices: `audit/2026-09-05/persistence.md` PERSIST-01/02 and PLAN.md contracts 1–2.

- [x] G1: PERSIST-01 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-01
  EXPECT: REGRESSION_PASSED: PERSIST-01:
  EVIDENCE: REGRESSION_PASSED: PERSIST-01: 7 executed (3 lib unit + 4 consumer_service_journey) at delivery. 2026-09-05 clean cut: the legacy `state=Final` recovery and its 3 unit tests were removed; `finalized` is required (no serde default) and `state=Final` without `finalized=true` fails `contribution_state_is_valid`. Replay after the cut: 4 `consumer_service_journey` journeys executed and passed; locked workspace run 1113 passed, 0 failed. Pre-cutover ledgers are refused at startup, not migrated.

- [x] G2: PERSIST-02 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-02
  EXPECT: REGRESSION_PASSED: PERSIST-02:
  EVIDENCE: REGRESSION_PASSED: PERSIST-02: 3 executed (consumer_restart_replay). Existing consumer_restart_replay 7/7 and consumer_service_journey 17/17 passed after the change.

- [x] G3: `PersistedService` exposes `poison_flag() -> Arc<AtomicBool>` updated on every poison path; `get_consumer_operation` refuses poison before token/store access.
  EVIDENCE: `persistence.rs` `pub fn poison_flag(&self) -> Arc<AtomicBool>` clones the same atomic `mark_poisoned`/`clear_poisoned` write on genesis seal failure, genesis/commit pre-await, and successful install. `get_consumer_operation` calls `ensure_not_poisoned()?` before `resolve_consumer_operation` / `store.get_operation`. Tests `remediation_persist_02_*` assert `ServiceError::Poisoned`, unchanged `get_operation_calls`, diagnostic `service().registry()` readable, and clean restart. No `lib.rs` pub use required (`PersistedService` already re-exported).
