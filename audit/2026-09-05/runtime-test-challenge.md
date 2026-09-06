# Runtime test challenge

Status: complete bounded source review. One new internal policy-rotation contract/exhaustion-policy risk, corrections to prior coverage claims, and bounded test gaps. No application files, tests, or exploit programs were created or changed. This leaf executed no tests; parent integration owns fresh workspace and PostgreSQL execution evidence.

## Acceptance gates

- [x] RT-G1 Read all eight assigned test files from line 1 through EOF and record exact ranges.
  EVIDENCE: coverage-runtime-tests.txt records 8 FULL ranges, 10,319 physical lines; chunked numbered reads reached EOF in every file.
- [x] RT-G2 Challenge SEC/PERSIST claims against assertions and distinguish coverage gaps from defects.
  EVIDENCE: The claim challenge and bounded gaps below name concrete assertions; RT-01 is separately supported by policy.rs activation guards.
- [x] RT-G3 Complete an adversarial second pass and verify report counts and references.
  EVIDENCE: Rechecked header-negative positive controls, F7 fixture execution, revocation chronology, policy ceiling guards and the actual process outage/restart sequence; wc and rg reconfirmed 8 files, 10,319 lines and 125 source test declarations. gate-check.mjs --status reports ALL MET (3 met); git diff --check passed.

## Scope

Read-only challenge of API external tests plus the authentication session journey and authorization contract tests. Only this report and `coverage-runtime-tests.txt` are written. Test execution and PostgreSQL results remain owned by parent integration.

The assigned files contain 125 physical test declarations. That number is not a count of independent invariants or a new execution claim: `raya_contribution_seam.rs:3–4` includes `consumer_boundary_http.rs` as a module, compiling its 12 tests again in that integration target. In addition, the first seven boundary HTTP tests repeat the consumer API tests with copied fixtures. Repetition does not invalidate the parent's executed-test total, but must not be sold as independent corroboration. No ignored-test attribute or environment-dependent success/early-return skip was found in these files. Process fixtures require their database variables with `expect`; missing infrastructure fails their setup.

## RT-01 — P3: claimed rotation headroom does not prevent an exhausted policy version

Exposure: internal authorization policy administration, requiring a caller-selected near-ceiling version; no public policy-administration HTTP route or ordinary-volume exhaustion is established.

Evidence: `engine/ratahq-authz/src/policy.rs:47–68` claims the reserved range permits future rotation. Activation rejects `version >= POLICY_VERSION_ACTIVATION_CEILING` at `:433–438` and rejects `version <= highest` at `:447–454`. The contract test `engine/ratahq-authz/tests/authorization_contract.rs:1945–1958` explicitly accepts `ceiling - 1` and describes the reserve as leaving room to rotate.

Mechanism: let C be the ceiling and install C−1, as the passing test requires. A successor v must satisfy both v > C−1 and v < C; no integer does. An authorized version jump can therefore leave the current policy permanently unmodifiable through normal activation. Retiring it then leaves the application without an activatable policy. The existing policy can continue deciding before retirement. Finite counters alone are not a correctness defect; the finding is the concrete contradiction between accepted exhaustion and the promised rotation safeguard. Protection from a saturated cache axis remains useful and is not refuted by this arithmetic.

Verification: source-level arithmetic and the existing positive activation assertion; no new dynamic witness. This is distinct from SEC-09 cache invalidation and SEC-10 delegation lineage.

Minimal remediation: define explicit exhausted-state behavior and a version-domain/generation migration or other governed recovery path if continued rotation is required. Correct the comments and contract test to match that policy. Moving the fixed ceiling down by one again merely moves the same terminal value; it cannot establish indefinite successors in a finite strictly ordered domain.

Acceptance: activate the highest ordinary version, attempt the next activation, and verify the exact declared exhaustion disposition. Restore that terminal state and repeat the check. Test the supported recovery/migration path if continued rotation is promised; otherwise explicitly document exhaustion without claiming headroom prevents it. A premature large version jump must follow the declared exhaustion policy. Preserve monotonicity and stale-permit invalidation across any new generation.

## Challenge of existing findings

| Finding | What the assigned tests actually establish | Remaining dimension / correction |
| --- | --- | --- |
| SEC-01, SEC-11 | Authn journey signs assertions and registers one route (`authentication_session_journey.rs:112–175,198–224`). | No post-signing time/presence mutation or replace-and-check-old-fingerprint case. Public workload JWT tests exercise a different verifier; their success does not refute these internal findings. |
| SEC-02 | The revocation journey tests individual logout, binding-family revocation, then application-family revocation (`:309–355`). | Correct the broad phrase “same-family tests”: both families are used in one journey, but the application cut is asserted only on another subject whose binding counter was not advanced. No session is issued between the two family cuts. Thus the test never challenges max-masking on a session issued at the higher family generation. |
| SEC-03 | Recovery refuses UV-required restoration from recovery-code/manual-review factors, asserts no UV fact and permits the weaker profile (`:474–615`). | This is meaningful regression coverage. Its passkey helper always uses a route requiring UV (`:121`) and assertions with UV true (`:147`), so it never challenges a presence-only passkey being upgraded by its label. |
| SEC-04, SEC-05 | Process tests establish startup readiness, readiness loss after actual database shutdown, recovery and eventual poison exit (`production_consumer_process.rs:233–357,934–961`). Parallel replay sends twenty requests (`consumer_boundary_process.rs:1349–1386`). | No clock injection or controlled service-lock hold; no expiry while queued, arrival reordering, or healthy readiness probe concurrent with the protected lock. Idle/database-outage readiness checks do not refute healthy-load failures. |
| SEC-06, SEC-08 | Process onboarding helpers reuse `fixture.now`; raw parallel replay reuses one bearer and one body (`production_consumer_process.rs:604–638`; `consumer_boundary_process.rs:1349–1386`). | Stable manually prepared request replay is supported. These tests do not call the SDK to reconstruct onboarding later or exercise shared-client cold-token refresh. They cannot refute changing SDK timestamps or redundant refresh. |
| SEC-09 | Cache tests cover repeated permits, revocation, policy activation/retirement and context changes (`authorization_contract.rs:816–999`). | The policy-absent denial followed by activation at `:862–884` is not a cached policy-backed denial followed by a delegation grant. No identical deny → grant → immediate permit sequence is present. |
| SEC-10 | Tests prove single-chain trace/obligation union, depth limits, parent scope, parent requirement, subtree revocation and restore (`:603–810,1585–1617,1687–1781`). | No intermediate actor has two alternative parent grants with different obligations. These strong single-lineage tests do not prove resolution follows the child's recorded parent in a branching graph. |
| SEC-12 | Body extractor error shape, valid projection and a semantically refused owner grant are tested (`consumer_api.rs:570–643`; `raya_contribution_seam.rs:692–708`). | No malformed/missing typed passport query reaches an asserted problem envelope. The semantic owner-grant refusal is inside the handler, unlike a query extractor rejection. |
| SEC-13 | `operator_shell.rs` tests the older API operator router (`AppState`, `router`) and its `{kind,error}` problem contract (`:17,147–150,221–230`). | It is not the separate `ratahq-shell` app and does not assert body/header/log request-ID equality. Do not count it as shell correlation coverage. |
| PERSIST-01 | Raya F4 finality and F6 dispute/revocation deliberately run on different fresh apps (`raya_contribution_seam.rs:362–394,436–471`); revoked state is asserted again in `wire_ceremony` (`:645–676`). | No inactive → Finality → projection-count sequence. Separate correct branches and immutable old receipts do not refute eligibility resurrection. |
| PERSIST-02 | Database outage submission refuses or has a transport error, then the process must exit unsuccessfully before restart (`production_consumer_process.rs:943–967`). | No operation GET while poisoned, no revocation with ambiguous commit, and no embedded-router poison case. The broad “non-200 or transport error” is legitimate availability evidence but not proof of a typed 503 or universal read denial. |
| PERSIST-03–09 | The process suite exercises the current complete consumer snapshot service with PostgreSQL, restart and isolated dump/restore (`:1114–1329`). | It does not exercise the candidate DurableEvidenceLedger, its erasure/manifest/tenant contracts or capacity maximum. Current public tenant-claim isolation must not be generalized to candidate evidence storage. |

SEC-07's CLI argument contract is outside these test targets. No correction to its production-source finding is inferred from this bounded review.

## Bounded assertion and coverage gaps

These are test-assurance gaps, not additional functional-bug tickets. They identify what green assertions do not prove and what a useful future regression should vary.

1. **F7 proves empty-store absence, not upstream refusal propagation.** `raya_contribution_seam.rs:473–485` asserts metadata says zero submissions, creates a fresh authenticated app, and queries an absent receipt. It never drives an upstream Raya action or observes its outgoing calls. The comment that this proves the upstream-refused receipt was never visible is stronger than the execution. Preserve this as an absence-contract fixture; verify the upstream property by driving the actual upstream refusal and asserting zero sink calls against the integration seam.

2. **Several header negatives are confounded, with important sibling controls.** In `consumer_api.rs:646–730` and its copy `consumer_boundary_http.rs:695–779`, missing/duplicate/oversized idempotency tests also contain a forbidden body key, and duplicate header values are individually too short. They alone would still reject if the intended header guard vanished. However `consumer_boundary_process.rs:1243–1323` supplies a valid body and valid-length duplicate headers, closing that concern across the assigned suite. By contrast, duplicate Authorization at `consumer_api.rs:534–546` / `consumer_boundary_http.rs:583–595` uses two invalid tokens, so 401 does not isolate multiplicity rejection. Use a valid otherwise-authorized first bearer plus a duplicate and assert refusal; retain the single-bearer success control.

3. **Typed-claim missing-epoch test also omits other required headers.** `raya_contribution_seam.rs:710–718` omits idempotency and owner-grant headers along with the epoch; `production_consumer_process.rs:1073–1084` similarly sends no command headers. A 400 does not demonstrate the typed-claim epoch guard independently. The lifecycle missing-epoch check at `raya_contribution_seam.rs:720–732` does supply valid idempotency, and the missing-owner-grant check at `:734–748` supplies the other two headers. Add a typed-claim case removing only the epoch from a complete valid request, with no durable effect.

4. **“Exactly once” concurrency assertions stop at response identity.** `consumer_boundary_http.rs:1191–1223` and `consumer_boundary_process.rs:1349–1386` assert successful responses with one operation ID; they do not inspect durable revision/journal count or projection count after the parallel batch. One stable ID is necessary but does not alone exclude repeated hidden effects. Add a state/journal comparison or relevant projection count, including after restart, when strengthening the exactly-once claim. Existing store/service tests may separately establish stronger invariants; this is bounded to these targets.

5. **Journal cap assertion does not reach the cap.** `operator_shell.rs:618–621` asks for a huge limit with only four records and receives four. The assertion would also pass if the cap were removed. Keep its “large request is accepted” meaning; test a parameterized small cap with more records than that cap to establish truncation. This is the older internal operator router, not public consumer pagination.

6. **Malformed path test permits unrelated refusal classes.** `consumer_boundary_http.rs:1379–1402` uses an invalid token and accepts any 400/401/404. It establishes refusal/redaction but cannot establish path grammar, namespace privacy or stable error classification. The process suite has stronger live-token cross-tenant/not-found checks (`consumer_boundary_process.rs:1493–1549`), which should retain ownership of those narrower claims. Add malformed path/query cases with valid credentials and exact expected shape only where the protocol specifies it.

7. **Near-boundary and restart claims need precise names.** The authz restore test named “understates its chain depth” changes both `parent` and `depth` (`authorization_contract.rs:1691–1722`), and rightly says parentlessness causes refusal; it does not independently establish declared-depth comparison. The following restore and capacity tests otherwise have real changed-input and positive controls. Likewise successful dump/restore with matching custody digests is strong supported-path evidence, not fault-corruption, all-state-combinations, or failover proof.

## Rejected false-success hypotheses and limits

- Process setup does not silently skip when PostgreSQL is absent. Both fixtures require URLs; the production test also requires and checks the disposable container endpoint/volume for restart. This review ran no database commands.
- `assert_fixture_response` normalizes operation IDs only after checking lowercase-hex shape and length, then compares the rest of the complete expected JSON (`raya_contribution_seam.rs:250–270`). Separate byte-identical retry assertions remain (`:526–560,599–677`). This is deliberate nondeterministic-field normalization, not a blanket success bypass.
- The authz deserializability macro resolves at concrete types and includes positive controls (`authorization_contract.rs:201–239,1492–1515`); it does not exhibit the generic always-false probe described in its historical comment.
- Recovery retained-fact regression independently checks an unspent pre-compromise fact and an unchanged empty store (`authentication_session_journey.rs:661–686`). It is not wholly masked by the already-spent-fact guard, though it still lacks the skewed-family composition of SEC-02.
- The backup test runs `pg_restore --exit-on-error`, checks command status, compares restored business state/retries/replay behavior and verifies the source remains readable. It is not merely a dump-size check. No whole-database corruption or rollback resistance is thereby established.
- Complete test-source reading is not full mutation testing, formal verification, production behavior observation or ISO certification. Missing coverage here may exist in crate unit tests outside this assignment; this report does not assert global absence.

Final ledger: 3 of 3 review gates met; all remediation and proposed regression work remains open.
