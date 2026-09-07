# Closed-ticket coverage residuals

These are CLOSE-01 strength items, not new P1 findings. The mechanism tickets stay checked. Strengthening coverage later does not reopen them unless a new failing assertion appears.

| Ticket | Named remaining gap | Later coverage if strengthened |
| --- | --- | --- |
| PERSIST-01 | Non-affirmation count fields | `consumer_service_journey.rs` after inactive+finality: assert non-affirmation counters stay excluded |
| PERSIST-02 | Embedded-router poisoned reads; post-commit restart denial; post-commit cancellation | `consumer_restart_replay.rs` plus embedded HTTP router poison GET |
| SEC-04 | Reordered-arrival cannot reproduce rollback; refused writes lack durable-state assertions; contention by sleep | Injected clock + lock hold on read/write/token handlers with durable-state asserts |
| SEC-06 | No real durable service restart round trip; manufactured 409; test-only accessors | SDK retry against a restarted durable process |
| SEC-07 | Zero-network evidence confounded by missing credential; no duplicate-flag case | CLI unknown-flag with valid credentials; duplicate-flag case |
| SEC-08 | POST invalidation branch and bearer assertions in cold-cache mocks | Cold-cache mock POST invalidation + bearer assertions |
| SEC-12 | No-invocation witness is inferred | Witness that the service is not invoked on `%FF` path |
| SEC-01 | Isolated mutation of every security field; exact maximum-age boundary; ceremony restore with changed fact digest | Per-field mutation table; exact max-age; restore with changed digest |
| SEC-02 | Cuts still return the current epoch rather than a typed error; authority snapshots unversioned | Typed saturation error; versioned authority snapshots |
| SEC-11 | Issuance through actual key rotation and restart; bounded overlap expiry; replacement between recovery promotion and issuance | Route replace + restart issuance; overlap expiry; recovery-then-issue |
| MATH-01 | Malformed matrix not driven through both adapters' ingestion; CLI test checks only that a binary exists | Both store adapters ingest malformed artifacts; CLI asserts refusal |
| PERSIST-06 | Reviewer had no PostgreSQL; live adapter evidence exists separately | Independent reviewer replay with `RATAHQ_TEST_DATABASE_URL` |
| T01 | Operator-injected `--receipt-pubkey`, not production PKI | Production PKI or narrower admission claim |
| T06 | Full disposable-Postgres `--workspace` duration not run | One timed `--workspace` run recorded |
| T07 | Fixture not driven through the credential loader | Fixture through actual credential loader |
| IDTEN-01 | Restart equality after each refusal; separate compromise binding-epoch/revision exhaustion | Restart equality; compromise exhaustion split |
| IDTEN-02 | Restart equality after refusal; direct `transition_membership` calls | Restart equality; direct membership transition |
| IDTEN-03 | `binding_revision` / `rejoin_ordinal` round trips | Round-trip those fields |
| IDTEN-05 | Per-predicate chronology cases (nonexistent mint, wrong mint time) still folded | Separate nonexistent-mint and wrong-mint-time cases |
| RESEARCH-01 | 65-digit arithmetic-derived boundary case | Exact 65-digit derived boundary |
| RESEARCH-03 | Malformed copies keep stale digests | Extra-element cases with refreshed digests |
| CUSTODY-01 | Campaign/interpretation failure, parent-open and partial-write faults not covered | Fault those remaining filesystem phases |
