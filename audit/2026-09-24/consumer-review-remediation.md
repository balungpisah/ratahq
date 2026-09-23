# Consumer-boundary review remediation (2026-09-24)

Status: implementer record, not independent review. The findings came from independent reviews
of `57ff3b4`; the fixes landed on `main` as `f36619e`..`8215404` on base `c440b1f`.

Fail-before evidence is the implementer's statement, not a recorded artifact: for each row noted
"failed pre-fix", the implementer restored only the pre-fix production code in a scratch copy,
ran the named test with `cargo test --locked -p <crate> ...`, observed the failure quoted in the
row, then restored the fix and observed the pass. The logs were not kept. The tests for finding
3 call new APIs, so there is no pre-fix run to compare against.

| # | Finding | Disposition | Commit | Regression tests |
| --- | --- | --- | --- | --- |
| 1 | Dispute moved withdrawn/corrected/superseded/revoked/expired claims to the disclosed `disputed` state; Supersession checked only that the replacement existed | Fixed: Dispute only from `active`; replacement must be `active` (or finalized while active) for the same subject, which also refuses cycles; both `lifecycle-transition-invalid` | `f36619e` | `remediation_persist_01_dispute_cannot_resurrect_ineligible_claims`, `remediation_persist_01_repeat_dispute_is_refused`, `remediation_persist_01_supersession_requires_an_eligible_same_subject_replacement` (service `consumer_service_journey`; all failed pre-fix) |
| 2 | Unbounded per-claim lifecycle history (repeat Dispute accepted until the row cap) | Fixed: repeat Dispute refused; `MAX_LIFECYCLE_EVENTS_PER_CLAIM = 64`, then `input-bound-exceeded`; documented in `api/production-consumer-v1/README.md` | `f36619e` | `lifecycle_history_per_claim_is_bounded` (failed pre-fix) |
| 3 | Forged `/token` assertions sealed and reinstalled the whole service state under the global mutex | Fixed: read-only pre-verification under the lock before `commit` (same checks, no replay insert, same uniform error mapping); commit stays the authority. At most 16 concurrent exchanges, else 429 `access-token-capacity-exhausted` (the registered 429 for `/token`; no generic rate-limit code exists) | `2f69912` | `token_exchange_preverification_is_read_only_and_matches_commit_refusals`, `token_exchanges_beyond_the_admission_bound_are_refused_429` (new APIs; no pre-fix run). Measured, release build, in-process router: forged exchange 0.99-1.05 ms before vs 89-125 us after; lock-held refusal 1.17-1.33 ms (commit) vs 43-69 us (pre-check); bad bearer 15-37 us |
| 4 | Serde rejection text copied into problem details; a 100 KB unknown key became a 500 | Fixed: JSON/query/path rejection text and duplicate-query-key text truncated to 200 bytes on a char boundary | `26ac497` | `huge_unknown_keys_are_bounded_malformed_requests` (pre-fix: 500 `serialization`), `rejection_detail_is_truncated_on_a_character_boundary` |
| 5 | Dispute-state and operation GETs held the service lock across PostgreSQL | Fixed: prepare (authorize under lock) / fetch (no lock) / finalize (re-lock, reauthorize with fresh time), as Passport reads; runbook updated | `4f4acc7` | `dispute_state_http_read_releases_the_service_lock_during_fetch`, `operation_http_read_releases_the_service_lock_during_fetch` (pre-fix: lock not acquirable within 15 s) |
| 6 | Lifecycle identifiers accepted up to 2048 bytes (replacement unvalidated) but store keys cap at 1024 without control characters, so valid input returned 503 | Fixed: `event_id`, `target_claim_id`, `replacement_claim_id` use the 128-byte `claim_id` bound (422 `typed-claim-invalid`); `lifecycleEvent` schema and `SHA256SUMS` updated | `977eb33` | `lifecycle_identifiers_share_the_claim_id_bound` (pre-fix: 129-byte `event_id` admitted) |
| 7 | Operation reads did not filter by operation kind (wrong route gave 503) | Fixed: `ConsumerOperationResult::OPERATION_KIND` per result type; reads filter on it, so the wrong route is 404 `operation-not-found` | `0bbc1a0` | `operation_read_through_another_kind_is_absent_not_unreadable` (pre-fix: decode error, 503) |
| 8 | Plain `axum::serve`: no header-read timeout, request timeout, or concurrency cap | Fixed: hyper HTTP/1 builder with `TokioTimer` and a 10 s header-read timeout (graceful shutdown kept); consumer requests bounded to 90 s and 512 in flight, else 503 `dependency-unavailable`. hyper/hyper-util were already in the lock graph; no new crates | `8215404` | `server_closes_connections_that_stall_the_request_head` (pre-fix server held the stalled connection 10 s), `requests_beyond_the_in_flight_bound_are_shed_503`, `stalled_requests_end_at_the_request_timeout`, `request_timeout_exceeds_the_slowest_healthy_path` |
| 9 | Sequential request ids exposed traffic volume | Fixed: random 64-bit id, same `rqh-{16 hex}` format | `d3323eb` | `request_ids_are_random_not_a_traffic_counter` (pre-fix ids were 1..16) |
| 10 | Repeated replay/token map purges; double problem-body buffering | Not changed. Forged assertions now stop at the read-only pre-check (one replay lookup, no purge or scan). The remaining purges are O(bounded policy capacity) on valid exchanges; removing them changes refusal ordering or public standalone APIs for no measured gain. Problem bodies are now at most a few hundred bytes after finding 4 | - | - |

Residual risks:

- The 16-exchange and 512-request bounds are process-wide, so a flood can deny token issuance or
  shed other requests; they bound mutex queueing and buffered-body memory and do not replace an
  edge rate limiter.
- A request cut off by the 90 s bound during a durable commit poisons the service and the process
  exits for restart (fail-closed), as any cancellation at that point does.
- JSON Schema `maxLength: 128` counts characters; the runtime bound is 128 bytes, the same
  convention already used for `receipt`.

Follow-up after independent review (CHANGES_REQUESTED on the commits above; logic approved):
d3559a7, 7cd6441, 9aa6ed0, 44d46f2, 7366bdd (parent 4cbad46), then a second review round (see
the end of this record).

- A request body must arrive within 15 s of admission, or it gets 503 `dependency-unavailable`
  (changed from 400 in the second round: too slow is not malformed) and its admission slot is
  released. Before this, 512 slow-body clients could hold every slot for
  the whole 90 s request timeout. Test: `slow_request_bodies_are_cut_off_at_the_body_read_deadline`.
- HTTP keep-alive is off on the API listener (`Connection: close`). hyper's header-read timer
  also closes idle kept-alive connections after 10 s, which would race a pooling proxy.
  Test: `server_closes_connections_that_stall_the_request_head` (pipelined requests get one
  response).
- If the OS RNG fails, request ids fall back to a SHA-256 hash of a counter and the clock,
  never the raw counter. Test: `request_id_fallback_without_the_rng_is_not_a_counter`.
- The runbook's read-path paragraph now limits the snapshot-revision check to Passport reads.

Store follow-up (same night, separate worker): 1663100 and b427db6 make runtime readiness refuse
EXECUTE on SECURITY DEFINER or non-migration functions, PostgreSQL 17 `MAINTAIN`, ownership of any
object or schema; add an end-to-end test of the serving-session bounds;
correct the superuser-access and timeout wording; and record OPERATIONS-RETENTION-UNBATCHED in
`operations/production-consumer-v1.md`.

Second review round (CHANGES_REQUESTED, production code approved): the slow-body refusal became
503; the new definer-function readiness test grants EXECUTE only to its own runtime role, so it
cannot refuse readiness in concurrently running tests; the runbook's readiness sentence was put
back in its paragraph and the restore steps now re-apply the least-privilege grants. PostgreSQL-
backed tests for the store follow-up were not run locally (Docker Desktop failed after the disk
filled); CI's postgres-backed jobs are the evidence for them.

Third round (CI run 35929800767): the `TEMPORARY` readiness refusal forced a `psql` revoke into
`production_consumer_process.rs`, which the process gate forbids (no direct SQL in the process
fixture). `TEMPORARY` grants no write over RataHQ data and every fresh database grants it to
PUBLIC, so readiness no longer refuses it; the deployment grants still revoke it.

Deployed 2026-09-24 to ratahq-dev-contabo-01 as a clean cut (0001 changed) at
fae8ad783bf4f57d38a24c273f2043e30e0aa9a3, after Verification run 35933030160 passed all seven
jobs. Before the cut: encrypted database backup ratahq-20260923T224637Z-bb38bfede0caeb61, full
tree copy /opt/sabrang/ratahq-pre-20260923T224636Z (with .env, runtime/, iptables-save), and a
Caddy volume archive. Caddy volumes were kept, so the edge root is unchanged and consumer pins
stay valid; the operator token was carried over. Evidence: all ten services healthy; Caddy runs
as uid 65533; DEPLOYED_CONTRACT_OK; Elixir LIVE_SMOKE_OK (demo client re-onboarded); host edge
firewall EDGE_FIREWALL_OK with an empty allowlist (the cloud firewall already admits only SSH),
EDGE_FIREWALL_POSTURE_OK on the host, EDGE_CLOSED_OK from an unlisted machine on IPv4 and IPv6;
DEPLOYMENT_RECORD_MATCHES; a 100 KB unknown JSON key now gets 400 malformed-request (was 500).
Every client id changed: any holder of an old credential must be re-onboarded.
