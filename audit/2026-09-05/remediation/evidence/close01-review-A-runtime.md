Source review only: Cargo failed before compilation because the sandbox denied creating its temporary target directory. No tests executed in this review. Found all 45 listed regressions; locations match. Paths below are relative to engine/.

TICKET PERSIST-01: VERDICT = WEAK
  decisive assertion: ratahq-service/tests/consumer_service_journey.rs:2103 — Finality preserves excluded counts for all six inactive states; pre-fix behavior restores credit. Supersession (:2241), restart (:2315), and legacy-state recovery in ratahq-service/src/consumer.rs:2493 also distinguish the fix.
  matrix gaps:
  - Legacy tests call recovery/validation helpers, not persisted restart followed by public projection and replay; ratahq-service/src/consumer.rs:2486. The restart test contains only newly written records; ratahq-service/tests/consumer_service_journey.rs:2283.
  - Projection assertions inspect only affirmation counts; ratahq-service/tests/consumer_service_journey.rs:1965.
  alternate paths / concerns:
  - Legacy recovery changes interpreted claim state, while replay returns the historical event’s unmodified resulting_state; ratahq-service/src/consumer.rs:1969, :1345. No test establishes the intended distinction between a legacy Final receipt and current inactive disposition.
  - Active-finality preservation and the new-Final helper test are compatibility checks, not decisive evidence against resurrection; ratahq-service/tests/consumer_service_journey.rs:2158; ratahq-service/src/consumer.rs:2555. The legacy-active helper test checks representation normalization, not public counts; :2525.
  weakened/deleted tests: none found.
  version/migration/threat-model recording: Legacy interpretation and serde default are recorded and implemented; ratahq-service/src/consumer.rs:397, :1965. End-to-end migration/replay enforcement remains untested.
  required actions:
  1. Restore genuine legacy snapshots covering inactive Final records; assert public exclusion and terminality before/after replay, preserving historical receipt semantics explicitly.
  2. Check every affected count field through the existing projection entrypoint.

TICKET PERSIST-02: VERDICT = WEAK
  decisive assertion: ratahq-service/tests/consumer_restart_replay.rs:723 — Both fault tests require Poisoned and unchanged operation-store calls (:731). Without the new guard, stale credentials reach operation lookup. Fault flags are cleared before assertions, avoiding a backend-error confound; :1014.
  matrix gaps:
  - No embedded-router revocation-fault test without the shutdown monitor, despite the explicit requirement; audit/2026-09-05/persistence.md:38.
  - After commit-then-unobservable restart, the test checks surviving manager access, not refusal of the durably disabled consumer; ratahq-service/tests/consumer_restart_replay.rs:1034.
  - Cancellation blocks before store commit; no post-commit cancellation witness; :135.
  alternate paths / concerns:
  - The clean-restart test never attempts the poisoned operation read before restarting, so it passes with the original defect; ratahq-service/tests/consumer_restart_replay.rs:1096.
  - Projection/dispute poison assertions already passed pre-fix; the newly decisive boundary is get_consumer_operation; ratahq-service/src/persistence.rs:713, :740, :752.
  weakened/deleted tests: none found.
  version/migration/threat-model recording: Diagnostic access and shared poison flag are documented; ratahq-service/src/persistence.rs:239, :250. No persisted-format change.
  required actions:
  1. Exercise all business reads through an embedded router after ambiguous/cancelled revocation; assert 503 and zero store reads.
  2. Restart after a proven committed revocation and assert the revoked consumer remains denied while unaffected authority succeeds.

TICKET SEC-04: VERDICT = WEAK
  decisive assertion: ratahq-api/src/remediation.rs:117 — The queued onboarding write requires invalid-token after expiry; pre-lock sampling would authorize it. Token exchange (:90), dispute read (:140), and operation read (:162) distinguish expiry handling; the timeout assertion (:234) distinguishes bounded acquisition.
  matrix gaps:
  - The “reordered arrivals” test completes one queued request before sending the second. Both pre-fix timestamps remain monotonic, so both success assertions pass pre-fix; ratahq-api/src/remediation.rs:175, :192.
  - Write/deadline tests check response shape, not application state, durable revision, operation rows, or journal effects; :117, :234.
  - The read uses a management-only token and nonexistent claim; the operation test uses an uncreated operation ID. Neither establishes a previously accessible protected result; :126, :132, :154; ratahq-api/src/test_support.rs:262.
  alternate paths / concerns:
  - Contention uses a 200 ms sleep rather than confirming the handler reached the lock; a late-starting handler could sample after clock advancement even pre-fix; ratahq-api/src/remediation.rs:51.
  - Passport, typed-claim, lifecycle, and client-management handlers use the helper but lack endpoint-specific contention witnesses; ratahq-api/src/consumer.rs:344, :373, :392, :424.
  weakened/deleted tests: none found.
  version/migration/threat-model recording: Post-lock authorization time and separate receipt metadata are documented and implemented; ratahq-api/src/consumer.rs:166.
  required actions:
  1. Synchronize actual lock arrival and construct an inverted arrival/sample order that fails pre-fix.
  2. Use authorized, existing protected records and assert unchanged durable state after refused writes.

TICKET SEC-05: VERDICT = WEAK
  decisive assertion: none found against real healthy persistence contention. The lock tests hold unrelated Mutex<()> objects, disconnected from readiness; ratahq-api/src/main.rs:530, :578. The failure table supplies synthetic flags and tests only Boolean evaluation; :547.
  matrix gaps:
  - No probe during an actual pending PersistedService commit, or readiness transition following actual cancellation/failure; ratahq-api/src/main.rs:529, :577.
  alternate paths / concerns:
  - ORIGINAL FAILURE PERSISTS: every ordinary commit sets poison before persistence and clears it after success; ratahq-service/src/persistence.rs:539, :567. Readiness reads that same flag directly and therefore returns 503 during healthy writes; ratahq-api/src/main.rs:193, :458.
  - The production monitor comment explicitly recognizes transient poison, but readiness ignores that distinction; ratahq-api/src/main.rs:263.
  weakened/deleted tests: none found.
  version/migration/threat-model recording: The frozen lock-free interface is followed, but its transient-poison semantics violate the healthy-readiness contract; ratahq-api/src/main.rs:263.
  required actions:
  1. Distinguish pending healthy work from terminal poison, preserving cancellation-safe poisoning.
  2. Probe the real shared service during blocked successful persistence, after success, and after cancellation/error; assert 200, 200, and 503 respectively.

TICKET SEC-06: VERDICT = WEAK
  decisive assertion: ratahq-consumer-client/src/lib.rs:1731, :1783 — Captured timestamp/application/key tuples remain identical across later-second retries, including response loss; pre-fix onboard() changes the timestamp. File/recreated-client tests establish prepared-request persistence (:1848, :1910).
  matrix gaps:
  - No real server commits, restarts, and returns identical canonical result bytes; mock servers manufacture success responses; ratahq-consumer-client/src/lib.rs:1711, :1764, :1880.
  - The changed-semantic test manufactures its 409. It passes pre-fix and proves response forwarding, not service conflict enforcement; :1812, :1824.
  - CLI calls run_args twice without forcing a later second; body equality can coincide pre-fix. Sidecar existence is decisive only for file creation; ratahq-consumer-client/src/main.rs:610, :612, :631.
  alternate paths / concerns:
  - Restart authorization/revocation is untested by these mocks; real authorization precedes replay handling in ratahq-service/src/consumer.rs:806.
  - New public created_at_unix_seconds() and http_body_bytes() have only test callers; actual sending uses http_body(). These are test-exposure smells; ratahq-consumer-client/src/lib.rs:369, :384, :512.
  weakened/deleted tests: none found.
  version/migration/threat-model recording: Prepared-request alternative is explicitly documented; schema /1 is checked on load. Service timestamp fingerprint remains unchanged, as permitted; ratahq-consumer-client/src/lib.rs:246, :261, :293; ratahq-service/src/consumer.rs:807.
  required actions:
  1. Test SDK/CLI against real durable service: commit, lose response, restart both sides, advance time, compare canonical bytes.
  2. Use two genuinely approved applications for semantic conflict, and revoked authority for replay refusal.
  3. Remove unnecessary public test-only accessors or justify their supported production use.

TICKET SEC-07: VERDICT = WEAK
  decisive assertion: ratahq-consumer-client/src/main.rs:467 — An otherwise valid key-generation command with an inapplicable flag leaves no file; pre-fix dispatch writes it. The table’s flag-specific usage assertions also distinguish strict parsing; :438.
  matrix gaps:
  - Zero-network evidence is confounded by missing.json: pre-fix credential loading already prevents HTTP; ratahq-consumer-client/src/main.rs:481, :491. Usage assertions remain decisive, but the network assertion does not.
  - No duplicate-flag regression; the existing missing-value test checks generic usage only; :273. The new contract lacks successful dispatch coverage for several commands; :333.
  alternate paths / concerns:
  - Validation precedes dispatch effects through one contract, which is structurally correct; ratahq-consumer-client/src/main.rs:60, :207. The negative HTTP fixture does not prove this ordering with usable credentials.
  weakened/deleted tests: none found.
  version/migration/threat-model recording: n/a for this ticket.
  required actions:
  1. Supply valid credentials/input and a reachable mock endpoint; test typo/inapplicable flags with zero requests and zero sidecar/output creation.
  2. Add duplicate/missing-value diagnostic assertions and valid-command controls for the declared contracts.

TICKET SEC-08: VERDICT = WEAK
  decisive assertion: ratahq-consumer-client/src/lib.rs:2008 — A delayed generation-1 401 must cause a GET using generation 2, not a third exchange. This deterministically breaks unconditional invalidation. Cold-cache/quota tests also assert one exchange (:1956, :2154), although overlap is scheduling-dependent.
  matrix gaps:
  - Cold/quota mock handlers accept business requests without verifying their bearer; “all use the resulting token” is not asserted; ratahq-consumer-client/src/lib.rs:1929, :2127.
  - Failure/waiter recovery returns immediate 500s and passes with pre-fix independent exchanges; :2048. It does not test slow-refresh deadlines.
  - Quota one is simulated, not the service’s configured minimum; :2116.
  alternate paths / concerns:
  - Refresh lock acquisition is unbounded; the configured timeout covers HTTP requests, not waiting for this mutex. Consecutive failed refreshes can make callers wait multiple timeout periods; ratahq-consumer-client/src/lib.rs:473, :681.
  - Delayed-401 coverage exercises GET only; POST has its own retry branch; :780.
  weakened/deleted tests: none found.
  version/migration/threat-model recording: Generation semantics are documented in memory; no persisted migration; ratahq-consumer-client/src/lib.rs:438.
  required actions:
  1. Bound refresh waiting with a caller deadline and test delayed failures with multiple waiters.
  2. Synchronize cold-cache overlap, assert every bearer, and exercise POST invalidation plus the real minimum quota.

TICKET SEC-12: VERDICT = WEAK
  decisive assertion: ratahq-api/src/remediation.rs:312 — Missing/malformed/duplicate/encoding cases require problem media type, code, and matching request IDs; pre-fix Query rejections lack that envelope. Duplicate detail is additionally pinned at :331.
  matrix gaps:
  - “No service invocation” is inferred from error classification rather than measured; ratahq-api/src/remediation.rs:313.
  - The valid-query regression expects insufficient scope and passes pre-fix; :347. Existing successful projection coverage provides a compatibility control, counted once; ratahq-api/tests/raya_contribution_seam.rs:713.
  alternate paths / concerns:
  - Passport still uses ordinary Path<String> before ApiQuery. An invalid UTF-8 subject such as %FF takes the framework rejection path and bypasses the typed envelope; ratahq-api/src/consumer.rs:389. Middleware only processes existing problem JSON; ratahq-api/src/security.rs:119.
  - raya_contribution_seam.rs imports consumer_boundary_http.rs as support; imported tests are duplicate executions, not independent evidence; ratahq-api/tests/raya_contribution_seam.rs:3. No such inclusion found among the listed regression files.
  weakened/deleted tests: none found.
  version/migration/threat-model recording: Decoded duplicate-key refusal is documented and enforced; ratahq-api/src/extract.rs:254, :320.
  required actions:
  1. Map path extractor rejection through ApiError; test malformed encoded subjects.
  2. Add an invocation counter or held-service-lock witness establishing extraction refusal before service entry.

TICKET SEC-13: VERDICT = WEAK
  decisive assertion: ratahq-shell/src/app.rs:412 — Body/header equality plus exactly one matching observation log fails with independent ID minting. Error-class, middleware-refusal, and concurrent-request tests invoke this check (:449, :559, :581).
  matrix gaps:
  - No correlation assertions for body-limit rejection, invalid UTF-8 path extraction, transport failures, or upstream problem classes; ratahq-shell/src/app.rs:449. Existing upstream coverage checks status/code only; ratahq-shell/tests/integration.rs:365.
  alternate paths / concerns:
  - Bytes and Path extractors can reject before handlers construct problem bodies. Oversized bodies and %FF path parameters therefore lack a body request_id despite header/log IDs; ratahq-shell/src/app.rs:119; ratahq-shell/src/demo.rs:36, :115; ratahq-shell/src/operator.rs:78, :144.
  - problem_response echo and nested-secret tests pass pre-fix; their production behavior was unchanged; ratahq-shell/src/error.rs:288; ratahq-shell/src/telemetry.rs:90.
  - Request-ID helper tests do not prove middleware wiring, and successful header/log correlation already worked pre-fix; ratahq-shell/src/request_id.rs:90, :100, :109, :118; ratahq-shell/src/app.rs:612.
  weakened/deleted tests: none found.
  version/migration/threat-model recording: Caller IDs are explicitly ignored; outer middleware installs the minted ID. Test capture remains cfg(test); ratahq-shell/src/request_id.rs:5; ratahq-shell/src/app.rs:231; ratahq-shell/src/telemetry.rs:47.
  required actions:
  1. Normalize body/path extraction failures using the installed request ID.
  2. Assert body/header/log equality for 413, encoded-path rejection, upstream refusal, and transport failure, including secret markers.

Highest-risk residuals across all 9 tickets:
  - Healthy writes still make readiness fail through transient poison; ratahq-service/src/persistence.rs:539; ratahq-api/src/main.rs:458.
  - Refresh waiters have no bounded acquisition deadline; ratahq-consumer-client/src/lib.rs:681.
