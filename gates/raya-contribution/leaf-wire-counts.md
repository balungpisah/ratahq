# Gates: raya wire and typed-claim authority

Scope: Close contribution-seam Gaps 1 and 2 in the production consumer API and authoritative service/store path.

- [x] W1: Four authenticated consumer route families exist for typed claim submit, lifecycle event submit, owner-presented passport projection read, and dispute-state read.
  CHECK: rg -n 'typed.claim|lifecycle.event|passport.projection|dispute.state' engine/ratahq-api engine/ratahq-service api/production-consumer-v1/openapi.json
  EXPECT: /typed.claim/
  EVIDENCE: `engine/ratahq-api/src/consumer.rs:196,198,202,206` and `api/production-consumer-v1/openapi.json:71,79,87,94` name all four authenticated route families.

- [x] W2: Both new commands require Idempotency-Key and expected epoch, and executable tests prove byte-identical retry plus mismatch/conflict refusal through the closed problem registry.
  CHECK: cargo test --locked --manifest-path engine/Cargo.toml -p ratahq-api --test raya_contribution_seam wire_ceremony -- --exact --nocapture
  EXPECT: /test result: ok/
  EVIDENCE: exact `raya_contribution_seam::wire_ceremony` result: ok; 1 passed, 0 failed; raw retry bytes, both epoch mismatches, both idempotency conflicts, projection binding, and dispute read asserted.

- [x] W3: Typed §2 claims are the only supported public contribution input; no request route, request schema, or request fixture accepts affirmative/adverse pair counts, and retained counts are output-only owner-bound derived views.
  CHECK: bash scripts/production-consumer/check-contribution-authority.sh
  EXPECT: /PRODUCTION_CONTRIBUTION_AUTHORITY_OK/
  EVIDENCE: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s | PRODUCTION_CONTRIBUTION_AUTHORITY_OK

- [x] W4: OpenAPI serves per-route success and failure examples and references only registered problem codes; schema/artifact checks pass after retiring the legacy count-submission surface.
  CHECK: bash scripts/test_production_docs.sh
  EXPECT: /ALL_PRODUCTION_DOCUMENTATION_GATES_OK/
  EVIDENCE: ALL_PRODUCTION_DOCUMENTATION_GATES_OK

- [x] W5: `knowledge/trust/trust-ledger.md` explains why pair counts were demoted to a derived view.
  CHECK: rg -n 'typed claims|derived view|affirmative|adverse|pair' knowledge/trust/trust-ledger.md
  EXPECT: /derived view/
  EVIDENCE: 63:For compatibility, a purpose-bound projection may compute a **derived view** from eligible typed | 67:“adverse” edge. The authoritative record is always the typed claim and its lifecycle events.

- [x] W6: DB-backed process scenarios use only the typed-claim, lifecycle-event, passport-projection, and dispute-state contribution surface while preserving process-level retry, conflict, isolation, restart, authentication, and durable-restore coverage.
  CHECK: bash scripts/production-consumer/check-contribution-process.sh
  EXPECT: /PRODUCTION_CONTRIBUTION_PROCESS_OK/
  EVIDENCE: Disposable PostgreSQL run completed all named process scenarios: `consumer_boundary_process` 5 passed and `production_consumer_process` 4 passed; emitted `PRODUCTION_CONSUMER_CONTRIBUTION_PROCESS_OK` and `PRODUCTION_CONTRIBUTION_PROCESS_OK`.

- [x] W7: Lifecycle event bodies contain only stable semantic event data; receipt time is service-owned, expected participation epoch is a required header, and replay stays byte-identical after clock advance, later lifecycle transitions, and restart.
  CHECK: bash scripts/production-consumer/check-contribution-lifecycle-wire.sh
  EXPECT: /PRODUCTION_CONTRIBUTION_LIFECYCLE_WIRE_OK/
  EVIDENCE: Exact service test proves receipt times eight days apart have the same fingerprint while epoch/event changes differ; exact API W2 proves event-only body, required epoch header, byte-identical retry after a later revocation, and missing-header refusal. Final disposable PostgreSQL run passed boundary 5/5 and production 4/4, including lifecycle replay after process restart.
