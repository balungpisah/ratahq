# Final backend review dispositions

The API owner independently reviewed final service/store code without editing those crates.
It found no residual defect in staged atomic publication, effective retention, affected-workload
scope, typed registration retry, archive handling or backfill idempotency. The parent also
re-ran native and real PostgreSQL/browser checks; source-pattern probes alone are not acceptance.

| Finding | Final disposition and verification |
|---|---|
| BR-RET-READ | List/detail enforce the current logical cutoff. `history-effective-retention.json` proves an expired physically present row is unreadable; native adapter tests cover the same boundary. |
| BR-SCOPE-001 | Acting client is separate from the affected workload. Filing uses the deterministic applicant coordinates; approval/onboarding/rotation/disable use the affected client. Tenant history includes authorized workload events. Cross-tenant approval is refused. |
| BR-ARCH-PARITY | Memory and PostgreSQL update the full archive decision and retention deadline. Native PostgreSQL JSON-null/late-failure rollback test passes. |
| BR-MEM-ATOMIC | Memory stages a cloned state and swaps it only after all publication/cleanup steps succeed. Late-failure tests assert no state-map publication. |
| BR-UPGRADE-001 | Startup enumerates surviving operation receipts in bounded pages and reconstructs supported committed actions with explicit provenance/coverage. Real pre-upgrade simulation recovered 73 operations. |
| BR-UPGRADE-002 | Existing archive/history conflicts compare immutable business identity, scope, actor, target, result and summary. Existing atomic row time/provenance/coverage are preserved when restart reconstructs the same business action. They are intentionally not overwritten by later backfill metadata. |
| Receipt key reuse after replay pruning | A live probe exposed a 409 followed by service poisoning. New operation IDs bind canonical meaning while retained receipts replay their stored IDs. A history-identity preflight keeps known duplicate identities outside the commit window. The live regression proves a new generation preserves older history, retained-key conflicts remain 409, and the next valid write succeeds. |
| History position reuse after full purge | Migration 0003 persists an operator high-water position without retaining event payloads. Native PostgreSQL purge/continuation test passes. |
| Deterministic-time oracle | `InMemoryStore::new_with_clock` supplies the test's time to both reference stores. Default construction still uses wall time. All 212 service tests pass, including byte-identical checkpoint staging. |
| API test adapter | The gated adapter forwards the new history-aware atomic method while retaining its concurrency barrier. All 75 API unit tests pass without weakening response/cancellation assertions. |
| Shell problem-code drift | BFF mirror now includes typed history/status codes. The exact equality guard remains in place; invalid public status proofs retain their 422 meaning. |

Durability evidence includes injected PostgreSQL history INSERT failure with full rollback,
concurrent nonce consumption, nonce and history cursor survival across restart, effective expiry,
original-file status after backup restoration, and authorization/cursor tamper refusals.

This review is repository/local integration evidence, not external production admission.
Native screen-reader validation and real deployment remain outside the executed checks.

Final read-only review of the generation-v2 fix found no unresolved issue in legacy replay, timestamp canonicalization, expiry generations, history uniqueness, or cancellation/ambiguity handling. Focused expiry and cancellation checks pass. The parent additionally replayed a real pre-upgrade lifecycle receipt and confirmed identical result/ID with no added event.
