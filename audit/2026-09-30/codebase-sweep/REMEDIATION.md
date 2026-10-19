# Codebase sweep remediation — 2026-09-30

**S01 (P1) and S02 (P2) are closed** against base
`927dd36477508b2c7dc5a0082af5058f807a56aa`. All required validation passed.
This record covers repository
changes and synthetic local verification. The original [sweep report](REPORT.md),
counterexample probes, and their evidence remain unchanged.

## S01 — registration tenant isolation

Registration management derives each live request's tenant from its filing
client's service-owned registration. Lists include only that tenant's requests;
detail reads, approvals, refusals, and convergent decisions return the existing
`registration-request-not-found` problem for a foreign target. Authentication and
ownership checks precede durable receipt replay.

Decided requests can leave the bounded live queue while their operation receipts
remain valid. A new operator/request archive lookup supplies ownership for that
replay path. Both store adapters validate archive metadata and lookup identity;
PostgreSQL additionally checks serialized tenant scope against the indexed column.
Missing, unscoped, foreign, malformed, or unavailable archive data fails closed.
An archive cannot authorize a new decision without a live request. The default
store implementation reports unsupported lookup as an error.

Authorized retries preserve exact original response bytes, including retries with
a refreshed transport timestamp. The change requires no migration or sealed-state
format change. Approved startup package onboarding retains its existing behavior;
historical decisions and receipts are not rewritten.

Permanent coverage:

- `registration_management_is_scoped_before_decisions_and_receipt_replay` verifies
  two tenants, both decision outcomes, all list statuses, denied detail reads and
  decisions, unchanged snapshots/receipts/archives/history, valid owner retries,
  denied foreign convergence, and matching historical foreign receipts after restart.
- `pruned_registration_receipt_replay_requires_valid_archive_ownership` produces
  201 decisions, verifies pruning and exact replay before/after restart, refuses
  fresh decisions for pruned requests, and injects missing, unscoped, foreign,
  mismatched, malformed, and unavailable archive reads before receipt lookup.
- `foreign_registration_management_returns_uniform_not_found_over_http` verifies
  the public 404 problem response for foreign and unknown detail/decision targets
  and tenant-filtered lists.
- Existing memory and PostgreSQL archive transition tests now cover scoped point
  lookup, missing requests, operator isolation, invalid lookup keys, and corruption.

Implementation: [service guard](../../../engine/ratahq-service/src/consumer.rs),
[replay boundary](../../../engine/ratahq-service/src/persistence.rs),
[store contract](../../../engine/ratahq-store/src/lib.rs),
[memory adapter](../../../engine/ratahq-store/src/memory.rs), and
[PostgreSQL adapter](../../../engine/ratahq-store-postgres/src/lib.rs).

## S02 — literal history identifier search

PostgreSQL binds the identifier directly and uses `strpos` across event IDs,
primary target IDs, secondary target IDs, and idempotency keys. Matching is a
case-sensitive literal substring, consistent with the reference store. Underscores,
percent signs, backslashes, and Unicode no longer acquire SQL pattern semantics.

`business_history_identifier_search_is_literal_across_adapters_and_pages` compares
both adapters against explicit matching/decoy fixtures for every searchable field.
It covers special characters, mixed Unicode, case sensitivity, empty and missing
identifiers, null optional fields, one-row pagination, cursor ordering, revision
bounds, kind/state/time/retention filters, and workload/tenant/operator isolation.
The focused adapter run used disposable PostgreSQL **18.6**.

## Verification

| Check | Result | Evidence |
| --- | --- | --- |
| `bash scripts/production-consumer/workspace-gate.sh` | Exit 0; **1,500 passed** across **46 targets**, zero failed/ignored/filtered; real PostgreSQL, process/restart/restore checks, strict Clippy and formatting; `PRODUCTION_CONSUMER_WORKSPACE_OK` | [Full log](evidence/remediation-workspace.log), [target results](evidence/remediation-workspace-results.txt) |
| `python3 -m pytest scripts -q` | Exit 0; **65 passed, 82 subtests passed** | [Log](evidence/remediation-python.log) |
| `mix test` in `sdk/elixir` | Exit 0; **36 passed** | [Log](evidence/remediation-elixir.log) |
| `bash scripts/test_production_docs.sh` | Exit 0; `ALL_PRODUCTION_DOCUMENTATION_GATES_OK` | [Log](evidence/remediation-docs.log) |

The focused service, restart/pruning, HTTP, literal-history, PostgreSQL archive,
and memory archive runs also exited 0. Their six logs are included in the
[validation manifest](evidence/remediation-validation.json). Four permanent tests
were added; existing archive regressions were extended. The shared HTTP regression
executes in two integration targets. Full runs execute these tests without filtering
or skipped database paths.

The [tested source patch](evidence/remediation-source.patch) covers the nine changed
Rust source/test files. Its SHA-256 is
`727b7514e0316f30cc3a21c4fcc1a5c825bf41e8d533c060fe5501f8d8f76e04`.
The validation manifest binds this patch and the saved logs to the results above.

No deployed service or production data was changed. Existing unrelated audit
findings and deferred release gates retain their prior status.
