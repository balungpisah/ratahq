# Consumer-boundary review remediation (2026-09-24)

Status: implementer record, not independent review. Base `57ff3b4`; findings came from independent
reviews of that head. Each fix has a regression test that was run against the pre-fix code and
failed there (noted per row), then passed with the fix.

| # | Finding | Disposition | Commit | Regression tests |
| --- | --- | --- | --- | --- |
| 1 | Dispute moved withdrawn/corrected/superseded/revoked/expired claims to the disclosed `disputed` state; Supersession checked only that the replacement existed | Fixed: Dispute only from `active`; replacement must be `active` (or finalized while active) for the same subject, which also refuses cycles; both `lifecycle-transition-invalid` | `902ea03` | `remediation_persist_01_dispute_cannot_resurrect_ineligible_claims`, `remediation_persist_01_repeat_dispute_is_refused`, `remediation_persist_01_supersession_requires_an_eligible_same_subject_replacement` (service `consumer_service_journey`; all failed pre-fix) |
| 2 | Unbounded per-claim lifecycle history (repeat Dispute accepted until the row cap) | Fixed: repeat Dispute refused; `MAX_LIFECYCLE_EVENTS_PER_CLAIM = 64`, then `input-bound-exceeded`; documented in `api/production-consumer-v1/README.md` | `902ea03` | `lifecycle_history_per_claim_is_bounded` (failed pre-fix) |
| 3 | Forged `/token` assertions sealed and reinstalled the whole service state under the global mutex | Fixed: read-only pre-verification under the lock before `commit` (same checks, no replay insert, same uniform error mapping); commit stays the authority. At most 16 concurrent exchanges, else 429 `access-token-capacity-exhausted` (the registered 429 for `/token`; no generic rate-limit code exists) | `7ae7f66` | `token_exchange_preverification_is_read_only_and_matches_commit_refusals`, `token_exchanges_beyond_the_admission_bound_are_refused_429` (new APIs; pre-fix does not compile). Measured, release build, in-process router: forged exchange 0.99-1.05 ms before vs 89-125 us after; lock-held refusal 1.17-1.33 ms (commit) vs 43-69 us (pre-check); bad bearer 15-37 us |
| 4 | Serde rejection text copied into problem details; a 100 KB unknown key became a 500 | Fixed: JSON/query/path rejection text and duplicate-query-key text truncated to 200 bytes on a char boundary | `9c9954e` | `huge_unknown_keys_are_bounded_malformed_requests` (pre-fix: 500 `serialization`), `rejection_detail_is_truncated_on_a_character_boundary` |
| 5 | Dispute-state and operation GETs held the service lock across PostgreSQL | Fixed: prepare (authorize under lock) / fetch (no lock) / finalize (re-lock, reauthorize with fresh time), as Passport reads; runbook updated | `3f03be0` | `dispute_state_http_read_releases_the_service_lock_during_fetch`, `operation_http_read_releases_the_service_lock_during_fetch` (pre-fix: lock not acquirable within 15 s) |
| 6 | Lifecycle identifiers accepted up to 2048 bytes (replacement unvalidated) but store keys cap at 1024 without control characters, so valid input returned 503 | Fixed: `event_id`, `target_claim_id`, `replacement_claim_id` use the 128-byte `claim_id` bound (422 `typed-claim-invalid`); `lifecycleEvent` schema and `SHA256SUMS` updated | `1a189c2` | `lifecycle_identifiers_share_the_claim_id_bound` (pre-fix: 129-byte `event_id` admitted) |
| 7 | Operation reads did not filter by operation kind (wrong route gave 503) | Fixed: `ConsumerOperationResult::OPERATION_KIND` per result type; reads filter on it, so the wrong route is 404 `operation-not-found` | `9853fb9` | `operation_read_through_another_kind_is_absent_not_unreadable` (pre-fix: decode error, 503) |
| 8 | Plain `axum::serve`: no header-read timeout, request timeout, or concurrency cap | Fixed: hyper HTTP/1 builder with `TokioTimer` and a 10 s header-read timeout (graceful shutdown kept); consumer requests bounded to 90 s and 512 in flight, else 503 `dependency-unavailable`. hyper/hyper-util were already in the lock graph; no new crates | `804f171` | `server_closes_connections_that_stall_the_request_head` (pre-fix server held the stalled connection 10 s), `requests_beyond_the_in_flight_bound_are_shed_503`, `stalled_requests_end_at_the_request_timeout`, `request_timeout_exceeds_the_slowest_healthy_path` |
| 9 | Sequential request ids exposed traffic volume | Fixed: random 64-bit id, same `rqh-{16 hex}` format | `153fe61` | `request_ids_are_random_not_a_traffic_counter` (pre-fix ids were 1..16) |
| 10 | Repeated replay/token map purges; double problem-body buffering | Not changed. Forged assertions now stop at the read-only pre-check (one replay lookup, no purge or scan). The remaining purges are O(bounded policy capacity) on valid exchanges; removing them changes refusal ordering or public standalone APIs for no measured gain. Problem bodies are now at most a few hundred bytes after finding 4 | - | - |

Residual risks:

- The 16-exchange and 512-request bounds are process-wide, so a flood can deny token issuance or
  shed other requests; they bound mutex queueing and buffered-body memory and do not replace an
  edge rate limiter.
- A request cut off by the 90 s bound during a durable commit poisons the service and the process
  exits for restart (fail-closed), as any cancellation at that point does.
- JSON Schema `maxLength: 128` counts characters; the runtime bound is 128 bytes, the same
  convention already used for `receipt`.
