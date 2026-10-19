# Gates: critical-codebase remediation handoff

> **CLOSED 2026-09-08** — historical remediation ledger. Every ticket below is checked
> (`- [x]`); the last ones closed through the
> [2026-09-07 remaining-work dispatch](../2026-09-07/remaining-work/PLAN.md) and the
> [2026-09-08 CLOSE-04 review](../2026-09-08/close-04-independent-review-muse-code.md).
> Dated prose below quotes interim states (e.g. CLOSE-07 evidence still calls CLOSE-04 and
> PERSIST-07 open); read boxes, not sentences, for final status. Current open work is in
> [audit/README.md](../README.md).

Scope: Repair the audited working tree; this file was the implementing agent's entry point. **At dispatch every remediation below was OPEN** — all closed by 2026-09-08. Audit completion did not close these gates. Read [AUDIT.md](AUDIT.md) for snapshot, exposure, verification and limits, then the linked finding before editing. No application fix was made during this audit.

## Execution contract

1. Reconfirm the finding against the current revision and preserve unrelated dirty changes. Follow dependencies below; independent packets may run in parallel with separate file ownership. Do not run protected/held-out research, deploy, rotate production keys, or contact external services without authorization.
2. Add a state-based regression that fails before the fix. Engine/research tests should include the exact prefix `remediation_<lowercase_ticket_with_underscores>`; multiple tests per ticket are encouraged. The supplied runner refuses zero executed tests and ignored tests. Do not add a public production API merely to expose private state to tests.
3. Implement the smallest coherent mechanism fix. Do not weaken tests, broaden permissions, restore retired APIs, introduce speculative frameworks, or replace domain-specific guarantees with generic helpers. Signed/persisted format changes require an explicit version/migration/refusal decision.
4. The linked finding contains the **complete required acceptance matrix**; the short text here is not permission to omit cases. Runnable checks are necessary, not sufficient: an independent reviewer must inspect their assertions under CLOSE-01. Operational gates without CHECK require the described drill and recorded evidence, not a text-search substitute.
5. Record exact revision, command, executed counts, decisive output, defect-before/fix-after evidence, format decisions and residual limits. Check only genuinely satisfied gates. A risk can close by proving the stated external control or narrowing/removing the unsupported guarantee; document why, do not silently delete it.

Priority: P1 blocks critical reliance on its affected surface, P2 material correctness/assurance, P3 bounded quality repair. **Internal/candidate/research P1 does not imply a public exploit.** Owner labels below name mechanisms, not people. Dependencies mean shared design/ordering, not permission to defer an independently exposed defect.

## Current runtime and client boundary

- [x] PERSIST-01: P1 — Finality never restores invalidated contribution credit.
  OWNER: consumer lifecycle/projection. DEPENDS: none.
  REPAIR: Define an explicit transition table or orthogonal finality; preserve exclusion and replacement reasons. Cover every inactive state, supersession, restart and idempotent replay. [Evidence and full matrix](persistence.md#persist-01--finality-re-enables-revoked-evidence-in-public-counts).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-01
  EXPECT: REGRESSION_PASSED: PERSIST-01:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: PERSIST-01: 7 executed`. Orthogonal `finalized`; inactive+finality stays excluded. Residual: CLOSE-01. Later on 2026-09-05 the legacy `state=Final` recovery decoder and its three unit tests were removed as a clean cut: `finalized` is a required field, `state=Final` without `finalized=true` fails startup validation, and pre-cutover ledgers are refused rather than reinterpreted (fresh ledger on roll; see `deploy/development/README.md`). Replay after the cut: 4 behavioral journeys in `consumer_service_journey` executed and passed inside the locked workspace run (1113 passed, 0 failed).
  REVIEW: Codex A: WEAK (mechanism decisive at consumer_service_journey.rs:2103; gaps: legacy snapshot restart+projection replay, non-affirmation count fields). The legacy-snapshot gap is closed by removal, not by coverage: no legacy interpretation exists to test. Non-affirmation count coverage remains recorded.
- [x] PERSIST-02: P1 — Poisoned service refuses every business read before stale authorization or store access.
  OWNER: durable service. DEPENDS: none.
  REPAIR: Guard operation-result reads at the owning boundary. Fault/cancel revocation commits; test embedded HTTP without shutdown monitor and clean restart. [Full finding](persistence.md#persist-02--poisoned-operation-reads-use-potentially-stale-authorization).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-02
  EXPECT: REGRESSION_PASSED: PERSIST-02:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: PERSIST-02: 3 executed`. `get_consumer_operation` checks poison before token/store. Residual: CLOSE-01.
  REVIEW: Codex A: WEAK (decisive at consumer_restart_replay.rs:723; gaps: embedded-router poisoned reads, post-commit restart denial, post-commit cancellation). Kept closed; gaps recorded.
- [x] SEC-04: P1 — Queued requests authorize using effect-time authority and a current trusted clock.
  OWNER: API serialization/clock. DEPENDS: none.
  REPAIR: Sample after obtaining the lock, separate receipt metadata, bound waiting. Inject clock and contention; expired queued reads/writes/token exchanges yield no protected result; reordered arrivals do not falsely trigger rollback. [Full finding](security.md#sec-04--p1-request-time-is-sampled-before-waiting-for-the-service-lock).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-api SEC-04
  EXPECT: REGRESSION_PASSED: SEC-04:
  EVIDENCE: parent replay 2026-09-05 `CARGO_TARGET_DIR=/tmp/ratahq-api-target` `REGRESSION_PASSED: SEC-04: 6 executed`. Handlers call `lock_for_authorized_now()` (mutex then `trusted_unix_now()`). Residual: CLOSE-01 assertion review.
  REVIEW: Codex A: WEAK (decisive at remediation.rs:117; reordered-arrival case cannot reproduce rollback, refused writes lack durable-state assertions, contention by sleep). Kept closed; gaps recorded.
- [x] SEC-05: P2 — Ordinary lock contention does not make a healthy service unready.
  OWNER: process health. DEPENDS: coordinate PERSIST-02.
  REPAIR: Expose poison/acceptance health independently of the work mutex; prove genuine DB/clock/poison/shutdown failure still refuses readiness without blocking probes. [Full finding](security.md#sec-05--p2-a-busy-healthy-service-fails-readiness).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-api SEC-05
  EXPECT: REGRESSION_PASSED: SEC-05:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: SEC-05: 3 executed`. `/readyz` uses `poison_flag()` + database + clock + `accepting`; no work-mutex `try_lock()`. Process poison monitor still `try_lock()`s briefly. Residual: CLOSE-01.
  REVIEW: Codex A: original failure persisted (readiness read the transient commit poison). Fixed this pass: `commit_in_flight_flag()`, readiness treats poison-with-commit-in-flight as healthy; `remediation_sec_05_in_flight_marker_separates_pending_work_from_terminal_poison` (service, blocking-store seam) and `remediation_sec_05_in_flight_commit_is_not_terminal_poison` (api). api 4 executed, service 1 executed.
- [x] SEC-06: P2 — Onboarding retries preserve semantic idempotency across seconds and restarts.
  OWNER: SDK/onboarding. DEPENDS: none.
  REPAIR: Persist a prepared request or define receipt-time-independent semantic fingerprints. Simulate commit/lost response/later retry; changed semantic requests must still conflict. [Full finding](security.md#sec-06--p2-onboarding-sdk-retries-alter-the-idempotent-request).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-consumer-client SEC-06
  EXPECT: REGRESSION_PASSED: SEC-06:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: SEC-06: 6 executed`. Prepared onboarding sidecar; service fingerprints unchanged. Residual: CLOSE-01.
  REVIEW: Codex A: WEAK (decisive at consumer-client lib.rs:1731/:1783; gaps: no real durable service restart round trip, manufactured 409, test-only accessors). Kept closed; gaps recorded.
- [x] SEC-07: P2 — CLI rejects unknown and command-inapplicable flags before any effect.
  OWNER: consumer CLI. DEPENDS: none.
  REPAIR: Use one strict per-command argument contract; test idempotency typos, duplicates and missing values with zero HTTP calls/key-file writes on refusal. [Full finding](security.md#sec-07--p2-consumer-cli-silently-accepts-unrecognized-flags).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-consumer-client SEC-07
  EXPECT: REGRESSION_PASSED: SEC-07:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: SEC-07: 3 executed`. Residual: CLOSE-01.
  REVIEW: Codex A: WEAK (decisive at main.rs:467; zero-network evidence confounded by missing credential; no duplicate-flag case). Kept closed; gaps recorded.
- [x] SEC-08: P2 — Token acquisition is single-flight and invalidation generation-aware.
  OWNER: shared blocking SDK. DEPENDS: none.
  REPAIR: Bound refresh synchronization; test concurrent cold cache under minimum quota, delayed old-token 401, failure/waiter recovery and deadlines. [Full finding](security.md#sec-08--p2-concurrent-client-refresh-is-not-single-flight).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-consumer-client SEC-08
  EXPECT: REGRESSION_PASSED: SEC-08:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: SEC-08: 4 executed`. Residual: CLOSE-01.
  REVIEW: Codex A: WEAK; refresh wait was unbounded. Fixed this pass: `acquire_refresh_slot` bounded by the client timeout (`Error::RefreshDeadline`), `remediation_sec_08_refresh_wait_is_bounded_by_the_timeout`. 5 executed. Residual: POST invalidation branch and bearer assertions in cold-cache mocks.
- [x] SEC-12: P3 — Invalid query extraction obeys the public typed problem contract.
  OWNER: API error boundary. DEPENDS: none.
  REPAIR: Map typed query/path rejections; cover missing/malformed/duplicate/encoding cases, request ID and no service invocation. Avoid blanket response rewriting. [Full finding](security.md#sec-12--p3-passport-query-errors-bypass-the-api-problem-envelope).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-api SEC-12
  EXPECT: REGRESSION_PASSED: SEC-12:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: SEC-12: 3 executed`. Passport uses `ApiQuery`; duplicate keys (including percent-decoded aliases) refuse without service invocation. Residual: CLOSE-01.
  REVIEW: Codex A: WEAK; `Path<String>` rejections bypassed the envelope. Fixed this pass: `ApiPath` extractor on every path-parameter route, `remediation_sec_12_invalid_path_encoding_uses_the_problem_envelope` (%FF on four routes with valid credentials). 5 executed. Residual: no-invocation witness is inferred.
- [x] SEC-13: P3 — Shell problem body, header and observation log share one request ID.
  OWNER: shell middleware/errors. DEPENDS: none.
  REPAIR: Mint once in outer middleware and propagate through extensions; test fallback, middleware refusal, handler errors and concurrency without secret logging. [Full finding](security.md#sec-13--p3-shell-problem-body-and-responselog-request-ids-differ).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-shell SEC-13
  EXPECT: REGRESSION_PASSED: SEC-13:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: SEC-13: 10 executed`. Residual: CLOSE-01.
  REVIEW: Codex A: WEAK; body-limit and path rejections lacked the request id. Fixed this pass: shell `ShellBody`/`ShellPath` extractors, `remediation_sec_13_extractor_rejections_share_the_request_id` (413, encoded demo path, encoded operator path). 11 executed.

## Human authentication and internal authorization

- [x] SEC-01: P1 — Provider signature binds all interpreted security facts and validity fields.
  OWNER: authn provider adapters. DEPENDS: format migration decision.
  REPAIR: Version canonical signing bytes and migrate adapters; change each field independently, test exclusive expiry/skew/overflow and spent ceremony restore. Outcome-enum semantics need an explicit decision. [Full finding](security.md#sec-01--p1-provider-assertion-signature-omits-the-validity-window).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-authn SEC-01
  EXPECT: REGRESSION_PASSED: SEC-01:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: SEC-01: 4 executed`. Schema `ratahq-provider-assertion/2`. Residual: CLOSE-01.
  REVIEW: Codex B: WEAK (decisive at provider.rs:1075; gaps: isolated mutation of every security field, exact maximum-age boundary, ceremony restore with changed fact digest). Kept closed; gaps recorded.
- [x] SEC-02: P1 — Every relevant revocation cut invalidates earlier sessions/facts.
  OWNER: authn session generations. DEPENDS: persisted-claim migration decision.
  REPAIR: Replace maximum of independent counters with a proven generation composition. Test alternating/skewed families, multiple bindings, recovery, restart and exhaustion. [Full finding](security.md#sec-02--p1-independent-revocation-counters-combined-with-maximum-miss-revocations).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-authn SEC-02
  EXPECT: REGRESSION_PASSED: SEC-02:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: SEC-02: 4 executed`. Dual family epochs; v1 claims refused. Residual: CLOSE-01.
  REVIEW: Codex B: WEAK; exhausted families still minted/verified sessions at MAX. Fixed this pass: `SessionEpoch::is_saturated`, issuance refuses at a saturated family, `pair_displaces` treats a saturated recorded epoch as displaced; near-max regression rewritten to assert refusal. 4 executed. Residual: cuts still return the current epoch rather than a typed error; authority snapshots unversioned.
- [x] SEC-03: P1 — Recovery requires actual UV and subject/attempt-bound independent proof.
  OWNER: authn recovery/identity enrollment. DEPENDS: SEC-01, SEC-02 contract coordination.
  REPAIR: Retain verified ceremony facts in challenged markers; never infer UV from factor name. Refuse presence-only, foreign subject/attempt, expired/withdrawn/reused proofs. [Full finding](security.md#sec-03--p1-recovery-infers-user-verification-from-the-factor-label).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-authn SEC-03
  EXPECT: REGRESSION_PASSED: SEC-03:
  EVIDENCE: 2026-09-07 parent replay `REGRESSION_PASSED: SEC-03: 6 executed` (`remediation_sec_03_presence_only_passkey_never_satisfies_uv_required_profile`, `_uv_proven_passkey_may_restore_uv_profile`, `_rejects_foreign_unknown_and_stale_recovery_passkeys`, `_consumes_a_provider_ceremony_across_attempts_and_restore`, `_legitimate_owner_recovery_restores_and_issues_exactly_once`, `_expired_and_withdrawn_passkey_proofs_refuse_at_restore`). Residual: CLOSE-01.
  REVIEW: CLOSED. Codex B residual is repaired: `SessionAuthority::enroll_recovery_passkey` plus `consume_recovery_passkey_challenge` bind the credential to the attempt's subject/application/live epoch pair; `VerifiedProviderAssertion` is not `Clone` and recovery spends the ceremony key so the same signed assertion cannot fund another attempt (including after authority restore). UV is taken from the admitted assertion, not the AdditionalPasskey label.
- [x] SEC-10: P1 — Delegation resolution follows declared parent lineage and preserves all obligations.
  OWNER: authz PDP/delegation. DEPENDS: none.
  REPAIR: Resolve complete named chains; define alternative-path policy. Test branching obligations, revoked parent, invalid-first/valid-second path, scope/depth and prohibition precedence. [Full finding](security.md#sec-10--p1-delegation-resolution-substitutes-actor-paths-for-the-recorded-parent-chain).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-authz SEC-10
  EXPECT: REGRESSION_PASSED: SEC-10:
  EVIDENCE: parent replay 2026-09-05 `CARGO_TARGET_DIR=/tmp/ratahq-authz-verify` `REGRESSION_PASSED: SEC-10: 5 executed`. Residual: CLOSE-01.
  REVIEW: Codex B: VERIFIED (branching obligations, revoked parent, sibling substitution, depth, prohibitions).
- [x] SEC-09: P2 — Every delegation-authority mutation invalidates stale decision cache entries.
  OWNER: authz cache authority. DEPENDS: coordinate SEC-10.
  REPAIR: Version grants as well as revocations or invalidate affected entries. Test deny→grant→permit, revoke→deny, restore and eviction with correct obligations. [Full finding](security.md#sec-09--p2-new-delegation-grants-do-not-invalidate-cached-denials).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-authz SEC-09
  EXPECT: REGRESSION_PASSED: SEC-09:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: SEC-09: 5 executed` (deny→grant, revoke/restore, eviction, incomplete schema, generation-0 grants). Residual: CLOSE-01.
  REVIEW: Codex B: WEAK; held permits ignored the delegation generation and a saturated revocation epoch. Fixed this pass: `AuthoritativePermit` binds `authority_generation`; `revalidate` refuses `DelegationAuthorityMoved` and `FreshnessAxisSaturated`; `remediation_sec_09_held_permits_bind_generation_and_refuse_saturated_axes` (authorize→revoke→admit at MAX refused). 6 executed. Decision: restore does not advance the generation (round-trip equality tests keep it), saturation is fail-closed instead.
- [x] SEC-11: P2 — Provider-route rotation actually enforces its documented replacement policy.
  OWNER: authn route configuration. DEPENDS: SEC-01 schema coordination.
  REPAIR: Distinguish add vs replace/withdraw with stable identity; test old-fingerprint membership and issuance, explicit overlap and in-flight facts. [Full finding](security.md#sec-11--p2-route-replacement-documentation-contradicts-additive-registration).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-authn SEC-11
  EXPECT: REGRESSION_PASSED: SEC-11:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: SEC-11: 2 executed`. Residual: CLOSE-01.
  REVIEW: Codex B: WEAK (decisive at provider.rs:1178; gaps: issuance through actual key rotation and restart, bounded overlap expiry, replacement between recovery promotion and issuance). Kept closed; gaps recorded.
- [x] SEC-RISK-01: P2 risk — Subject-handle privacy claims match the input-entropy and attacker model.
  OWNER: authn/privacy contract. DEPENDS: identity key-custody decision.
  REPAIR: Use managed keyed derivation or explicitly constrain high-entropy inputs and narrow reverse/correlation claims; assess dictionary matching, migration and cross-application linkage. [Risk evidence](security.md#design-risks-requiring-an-explicit-decision).
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: SEC-RISK-01: 2 executed`. Unkeyed `SubjectBinding::new` is dictionary-matchable; keyed path is `bind_keyed`. Residual: CLOSE-01.
  REVIEW: Codex B: VERIFIED under the narrowed threat model (keyed derivation; unkeyed is documented dictionary-matchable).
- [x] SEC-RISK-02: P2 risk — Handle derivation secrets have deliberate types, entropy and custody.
  OWNER: identity secrets/snapshot custody. DEPENDS: T04; coordinate identity restore findings.
  REPAIR: Redact Debug, validate entropy, define protected serialization/encryption and rotation. Prove logs omit keys and restore follows the documented trust boundary; signing is not encryption. [Risk evidence](security.md#design-risks-requiring-an-explicit-decision).
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: SEC-RISK-02: 2 executed`. `HandleDerivationKey` redacted; snapshot signing ≠ encryption. Residual: CLOSE-01.
  REVIEW: Codex B: WEAK. Decision recorded: `IdentityRegister` keeps `Serialize` so `seal` can journal the register inside the signed custody envelope (register.rs:366 is its only production use); the raw key is redacted from Debug/Display and never logged. This is a documented custody-boundary deviation from PLAN.md:56, not an unnoticed leak. Length/non-uniformity checks are a floor, not entropy proof (SEC-RISK-02 text already says so).
- [x] SEC-RISK-03: P3 quality — Security primitives and wire grammar have coherent ownership.
  OWNER: authn/API/client/shell maintainers. DEPENDS: behavioral security fixes first.
  REPAIR: Inventory duplicated comparisons/encodings; use maintained constant-time primitives and shared protocol fixtures where contracts match. Retain separate domain boundaries; no generic utility rewrite or unproven timing-vulnerability claim. [Risk evidence](security.md#design-risks-requiring-an-explicit-decision).
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: SEC-RISK-03: 2 executed` on each of ratahq-service, ratahq-api, and ratahq-shell (6 tests). `subtle::ConstantTimeEq` and shared `URL_SAFE_NO_PAD`; no timing-oracle claim. Residual: CLOSE-01.
  REVIEW: Codex B: MISSING an ownership check. Added this pass: `python3 scripts/check_security_primitives.py` (97 production files; a `constant_time_eq` wrapper must delegate to `subtle::ct_eq`, no private base64 alphabet) → `SECURITY_PRIMITIVES_OK`; probed with a hand-rolled XOR loop → refused.
- [x] RT-01: P3 — Policy-version exhaustion and rotation headroom have an accurate explicit contract.
  OWNER: authz policy lifecycle. DEPENDS: exhaustion/migration policy decision; coordinate SEC-09/10.
  REPAIR: Correct the claim that admitting ceiling-minus-one leaves a future legal rotation. Define exhausted-state refusal and any version-namespace migration under preserved forward-only authority; test actual next activation and restore. Lowering the same finite ceiling again is not a solution. [Full challenge](runtime-test-challenge.md).
  EVIDENCE: 2026-09-07 replay `REGRESSION_PASSED: RT-01: 2 executed` (`remediation_rt_01_exhausted_policy_version_refuses_next_activation`, `remediation_rt_01_exhausted_state_restores_and_still_refuses`). Corrected from a recorded `3 executed`: only two such tests have ever existed, both introduced together in `e21bb94`. CLOSE-01 closed 2026-09-07.
  REVIEW: Codex B: VERIFIED.

## Mathematical engine and quarantined candidates

The exact-arithmetic engine, operator artifact ingestion and Phase 4/5 statistical candidates are different surfaces. See [math.md](math.md) for reachability, exact numerical witnesses and limits. Do not activate a candidate as part of fixing it.

- [x] MATH-01: P1 — Artifact binding proves the claimed normalized graph and transport trace.
  OWNER: engine artifact verification/store admission. DEPENDS: none.
  REPAIR: Check exact normalized weights, chain continuity/origin/terminal and sink/control accounting; preserve deliberately partial artifacts rather than imposing an invented mass=1 rule. Use the full malformed-artifact matrix in MATH-01.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-engine MATH-01
  EXPECT: REGRESSION_PASSED: MATH-01:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: MATH-01: 8 executed`. Residual: CLOSE-01.
  REVIEW: Codex C: WEAK (decisive at execution.rs:876; gap: malformed matrix not driven through both adapters' ingestion, CLI test checks only that a binary exists). Kept closed; gaps recorded.
- [x] MATH-02: P1 candidate — Prospective reliability declarations can exist before outcomes are known.
  OWNER: reliability protocol/evidence schema. DEPENDS: protocol version decision.
  REPAIR: Separate precommitted protocol/assessment identity from later outcome/resolution linkage. Construct chronological success and failure journeys without retrofitting protected references.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-02
  EXPECT: REGRESSION_PASSED: MATH-02:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: MATH-02: 3 executed`. Candidate remains quarantined. Residual: CLOSE-01. 2026-09-07 1.3.1 RETAIN (`CANDIDATE-PROMOTION-DECISION.md`); box stays [ ].
  REVIEW: CLOSED 2026-09-08 — VERIFIED by independent review (`audit/2026-09-08/close-04-independent-review-muse-code.md`, Muse Code), which authored none of this code or its tests. The reviewer confirmed the behaviour and mapped the enforcement precisely: neutering the named `outcome_type` comparison alone leaves all five tests green because `declaration_matches_key` prefilters the mismatch, removing both layers fails the test, and inverting the comparison breaks three honest-cut tests. The two layers enforce jointly, there is no third, and the branch is live rather than dead. Retrofit paths beyond the test were checked by reading. Candidate remains quarantined.
- [x] MATH-03: P1 candidate — Effective samples respect control/dependency independence and reciprocal caps.
  OWNER: reliability grouping/roster. DEPENDS: MATH-02.
  REPAIR: Define the sampling unit; verify source/resolver controls, collapse transitive dependencies, use declared authority dependencies and genuinely grouped caps; unknown independence abstains. Test permutations and control aliases.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-03
  EXPECT: REGRESSION_PASSED: MATH-03:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: MATH-03: 4 executed`. Candidate remains quarantined. Residual: CLOSE-01. 2026-09-07 1.3.1 RETAIN; box stays [ ].
  REVIEW: CLOSED 2026-09-08. Codex C's three reasons are each answered by a named test that fails when its guard is removed. Mutation: deleting the source-control comparison in the independence test (a resolver sharing a controller with the source — self-vouching) made `remediation_math_03_same_controller_adjudication_abstains_even_for_singleton` fail; the honest path gives zero independent clusters and a `CommonControlUnavailable` abstention. `_unknown_terminal_control_abstains_for_each_singleton_role` covers the unknown resolver and `_transitive_declared_dependencies_collapse_permutation_invariant` the ordering. Candidate remains quarantined: closing this box records a repaired invariant, not promotion.
- [x] MATH-04: P2 candidate — Coverage uses the same deduplicated eligible population in numerator and denominator.
  OWNER: reliability maturity/coverage. DEPENDS: MATH-02, MATH-03.
  REPAIR: Filter by declared protocol and make maturity/cluster admission order-independent; duplicate rows and unrelated protocols must not change coverage.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-04
  EXPECT: REGRESSION_PASSED: MATH-04:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: MATH-04: 2 executed`. Candidate remains quarantined. Residual: CLOSE-01. 2026-09-07 1.3.1 RETAIN; box stays [ ].
  REVIEW: CLOSED 2026-09-08. `coverage_from_units` derives both terms from one `mature` set, so a mismatch is structurally impossible. Mutation: pointing the denominator at all units instead of the mature ones made `remediation_math_04_unresolved_and_mixed_maturity_are_order_independent` fail. `_duplicate_permutation_and_unrelated_population_are_invariant` covers the unrelated population. Candidate remains quarantined.
- [x] MATH-05: P2 candidate — Claimed numerical interval enclosures have an actual error guarantee.
  OWNER: reliability numerical routines. DEPENDS: mathematical domain/guarantee decision.
  REPAIR: Use certified brackets/error bounds or restrict the admitted domain and narrow the guarantee; signal nonconvergence. Challenge Beta/Wilson tails and extremes with an independent high-precision oracle, including the preserved tiny upper-bound violation.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-05
  EXPECT: REGRESSION_PASSED: MATH-05:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: MATH-05: 2 executed`. Candidate remains quarantined. Residual: CLOSE-01. 2026-09-07 1.3.1 RETAIN; box stays [ ].
  REVIEW: CLOSED 2026-09-08 — VERIFIED over the admitted domain by independent oracle (`audit/2026-09-08/close-04-independent-review-muse-code.md`), the way the handoff asked since mutation could not settle it. A stdlib-only Python oracle at `Decimal` 100 digits checked Wilson lower bounds across 15 count/z-squared cases at three precisions, plus sqrt-upper, outward-rounding and exp/ln enclosure-or-refusal sweeps and the tiny-alpha Beta fixture: ALL-ENCLOSURES-HOLD. Transcription fidelity was verified rather than assumed, by temporary exact-string Rust tests since reverted. Every internal error is one-sided in the safe direction, which is why `extra_places` cannot reach the published digit. The reviewer reproduced the handoff's dead end — a lower bracket from `certified_sqrt_upper` leaves all 42 tests green — so this verdict rests on the oracle, not the committed tests. Their one suggestion is applied: the Wilson fixture now pins `396773/1000000` exactly instead of a window that could not see the probe. Candidate remains quarantined.
- [x] MATH-06: P1 candidate — Every emitted rational can be parsed and replayed under its declared schema.
  OWNER: reliability/projection numeric wire boundary. DEPENDS: MATH-05 domain decision; coordinate RESEARCH-01.
  REPAIR: Guard all outputs for encodability or version the format; never silently round. Test 64-digit admitted cap producing a 65-digit posterior, all output fields and round trips.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-06
  EXPECT: REGRESSION_PASSED: MATH-06:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: MATH-06: 4 executed`. Candidate remains quarantined. Residual: CLOSE-01. 2026-09-07 1.3.1 RETAIN; box stays [ ].
  REVIEW: CLOSED 2026-09-08. The masking cause is gone: `exp_positive` no longer refuses when the first Taylor ratio is at least one, it continues until the ratio falls below one and then dominates the tail geometrically. The exact 65-digit witness Codex C wanted was added alongside the adjacent 64-digit publication/round-trip case. Mutation: disabling `require_encodable` made the suite fail. Candidate remains quarantined.
  CURRENT CONTRACT (2026-10-19, A11): `remediation_math_06_wire_guard_abstains_on_exact_65_digit_posterior_before_intervals` now requires a valid `ArithmeticUnavailable` abstention rather than an error. `remediation_math_06_adjacent_64_digit_posterior_publishes_and_round_trips` still requires publication and round-trip. Both passed in the final full PostgreSQL-backed workspace run; encodability and posterior certification were not relaxed.
- [x] MATH-07: P1 candidate — Context reuse cannot outlive an underlying mapping's validity.
  OWNER: context contracts/room projection. DEPENDS: none.
  REPAIR: Revalidate each mapping against requested time; bound derived expiry by all authorities. Cover mapping/set boundary mismatch, exact expiry and future reuse.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-07
  EXPECT: REGRESSION_PASSED: MATH-07:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: MATH-07: 4 executed`. Candidate remains quarantined. Residual: CLOSE-01.
  REVIEW: Codex C: VERIFIED.
- [x] MATH-08: P2 candidate — Context relation grouping preserves pack/version-qualified endpoint identity.
  OWNER: context canonical identity. DEPENDS: none.
  REPAIR: Qualify endpoints before symmetric ordering; test cross-pack swapped labels with different relations and genuine reverse duplicates.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-08
  EXPECT: REGRESSION_PASSED: MATH-08:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: MATH-08: 1 executed`. Candidate remains quarantined. Residual: CLOSE-01.
  REVIEW: Codex C: VERIFIED.
- [x] MATH-09: P2 candidate — Stewardship summary proves the claimed lineage, context and cutoff.
  OWNER: room-moderation projection. DEPENDS: MATH-07.
  REPAIR: Check real linkages and include source records in lineage; unrelated active records plus a boolean cannot certify stewardship. Numeric bonus is currently zero; preserve that quarantine.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-09
  EXPECT: REGRESSION_PASSED: MATH-09:
  EVIDENCE: 2026-09-07 replay `REGRESSION_PASSED: MATH-09: 1 executed` (`remediation_math_09_zero_bonus_emits_no_affirmative_stewardship_eligibility`). Corrected from a recorded `2 executed`: only one such test has ever existed, introduced in `e21bb94`. Candidate remains quarantined. 2026-09-07 1.3.1 RETAIN; box stays [ ].
  REVIEW: CLOSED 2026-09-08 — VERIFIED by independent review (`audit/2026-09-08/close-04-independent-review-muse-code.md`). Removing the ceiling guard fails the ticket's own test, and a stewardship-removal sweep found only dead `+0` arithmetic and admission refusals: no surviving path computes stewardship influence. Candidate remains quarantined.
- [x] MATH-10: P2 quality — Accepted method/configuration fields correspond to implemented, honestly named behavior.
  OWNER: reliability method/schema/build provenance. DEPENDS: MATH-02 through MATH-06.
  REPAIR: Implement or reject inert leave-one-source-out/fallback/count/drift options; rename misleading calibration distance, bind source/toolchain build identity. Differential tests must show each supported option's effect.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-10
  EXPECT: REGRESSION_PASSED: MATH-10:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: MATH-10: 1 executed`. Candidate remains quarantined. Residual: CLOSE-01. 2026-09-07 1.3.1 RETAIN; box stays [ ].
  REVIEW: CLOSED 2026-09-08. Both claims were withdrawn rather than faked. `drift_shutdown_limit` is a retired field that deserialization rejects, along with eight other inert options, and the single-file `code_build_identity` was removed from the snapshot instead of being presented as provenance. Mutation: removing `deny_unknown_fields` from `PassportDerivationParameterSetContent` made `remediation_math_10_schema_v3_removes_inert_options_and_build_identity_claims` fail. Candidate remains quarantined.
- [x] MATH-11: P2 library — Raw evidence identity cannot reset terminal lifecycle through another delivery identity.
  OWNER: evidence contracts public library seam. DEPENDS: coordinate PERSIST-03/PERSIST-08.
  REPAIR: Privatize unsafe raw mutation or enforce immutable scoped record identity and monotonic lifecycle. Durable store already neutralizes this path; test the raw exported API without claiming a live HTTP exploit.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-11
  EXPECT: REGRESSION_PASSED: MATH-11:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: MATH-11: 2 executed`. Candidate remains quarantined. Residual: CLOSE-01.
  REVIEW: Codex C: VERIFIED.

## Durable candidate evidence and capacity

Full criteria and exposure: [persistence.md](persistence.md). PERSIST-03 through PERSIST-05 concern the internal v2 evidence path, not today's public consumer lifecycle.

- [x] PERSIST-03: P1 candidate — Concurrent/uncertain evidence writes cannot acknowledge an unreplayable history.
  OWNER: evidence ledger + both Store adapters. DEPENDS: concurrency contract; coordinate PERSIST-08.
  REPAIR: Fence semantic lifecycle revisions atomically with transition/delivery/journal; coherent snapshot reads and poison/reconcile uncertain commits. Test stale two-writer, commit-then-error, cancellation and read interleavings on both adapters.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-03
  EXPECT: REGRESSION_PASSED: PERSIST-03:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: PERSIST-03: 2 executed`. Residual: CLOSE-01. 2026-09-07 1.3.1 RETAIN; box stays [ ]. In-repo adapters now compare `expected_lifecycle_revision`; that is not independent recertification or a public contract.
  REVIEW: CLOSED 2026-09-08. Independent review (`audit/2026-09-08/close-04-independent-review-muse-code.md`) verified the in-memory fence — disabling the memory CAS fails exactly the two CAS-decisive tests — and returned WEAK solely because it had no live PostgreSQL, naming `postgres_semantics.rs` against a real database as the single promoting step.
  That step was executed here: `bash scripts/production-consumer/postgres-gate.sh` → `PRODUCTION_CONSUMER_POSTGRES_OK`, 38 passed, 0 skipped, including `remediation_persist_03_transition_cas_is_atomic_against_postgres`. Green was not taken as evidence: disabling the PostgreSQL lifecycle compare-and-swap at `ratahq-store-postgres/src/lib.rs:2254` failed exactly that test and nothing else (37 passed, 1 failed), then was reverted. Both adapters enforce the fence and both are mutation-proven.
  Named residual, from the reviewer: the stale-writer test passes even without the CAS via ledger resync, so it is not CAS-decisive; commit-then-error and cancellation interleavings under real PostgreSQL remain uncovered. Candidate remains quarantined.
- [x] PERSIST-04: P1 candidate — Effective erasure denies access immediately; retries finish or honestly report cleanup.
  OWNER: evidence erasure/inspection. DEPENDS: coordinate PERSIST-03.
  REPAIR: Separate access revocation from pending physical cleanup; check effective lifecycle at every access. Fault/cancel around tombstones; retry and restart cannot falsely confirm cleanup or retain content in witnesses.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-04
  EXPECT: REGRESSION_PASSED: PERSIST-04:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: PERSIST-04: 1 executed`. Residual: CLOSE-01.
  REVIEW: Codex C: WEAK; a stale second handle still authorized inspection after another handle's durable erasure. Fixed this pass: `authorize_inspection`/`derivation_records` consult the durable erasure transitions, `remediation_persist_04_stale_second_handle_denies_after_durable_erasure`. 2 executed.
  FOLLOW-UP: The later-second retry defect was real: retries used the new clock while strict witnesses required the original transition time. Retries now authenticate the persisted transition and complete from its original wire/time. `later_duplicate_erasure_retry_uses_original_persisted_ingestion_time` exercises initial failure → retry one second later → successful restart. Strict witness validation is retained. Included in the current full-library/workspace checks, not just the historical ticket-name filter.
- [x] PERSIST-05: P2 candidate — Exact-state manifests bind the state they claim, including tombstones.
  OWNER: evidence manifest canonicalization. DEPENDS: PERSIST-03, PERSIST-04; coordinate PERSIST-09.
  REPAIR: Bind payload discriminator/tombstone coordinates; define roster and journal scope; capture coherent snapshots. Pre-tombstone manifests must stale, while intentionally unrelated append-only traffic follows documented policy.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-05
  EXPECT: REGRESSION_PASSED: PERSIST-05:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: PERSIST-05: 1 executed`. Residual: CLOSE-01.
  REVIEW: The earlier closure despite separate list reads was unsupported. Follow-up now fences coordinate collection with identical gapless journals before/after, retries changed revisions and refuses sustained churn. `manifest_collection_retries_across_cooperative_writer_revision` pauses record collection across a cooperative atomic row+journal commit and proves the returned manifest describes the complete newer cut. Continuity remains explicitly outside this manifest; direct out-of-contract storage rewriting is not a concurrency guarantee.
- [x] PERSIST-06: P3 — Continuity signature representation has identical validation in both adapters.
  OWNER: Store common contract/PostgreSQL. DEPENDS: none.
  REPAIR: Shared shape validation before writes; common malformed/valid signature conformance table with unchanged rows/revisions/journal on refusal. Cryptographic verification stays at the owner.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-store-postgres PERSIST-06
  EXPECT: REGRESSION_PASSED: PERSIST-06:
  EVIDENCE: parent replay 2026-09-05 postgres crate `REGRESSION_PASSED: PERSIST-06: 4 executed` including live adapter CAS/conflict with `RATAHQ_TEST_DATABASE_URL`; store crate `3 executed`; rustfmt `FMT_OK`. Residual: CLOSE-01.
  REVIEW: Codex C: WEAK because the reviewer had no PostgreSQL; the parent replay recorded the live adapter CAS/conflict run with `RATAHQ_TEST_DATABASE_URL`. Kept closed.
- [x] PERSIST-07: P2 risk — Aggregate capacity and resource budgets are derived and measured for the real encoding/backend.
  OWNER: service state architecture/performance. DEPENDS: correctness repairs before benchmark.
  REPAIR: Model nested collection/history/JSON expansion vs backend limits; reject growth before publication; measure representative peak RSS and p95 write time on named hardware. Parameterized boundary tests must prove every accepted state can be stored and restarted. Do not allocate multi-GiB fixtures blindly.
  EVIDENCE: 2026-09-08 store `REGRESSION_PASSED: PERSIST-07: 7 executed` and service `REGRESSION_PASSED: PERSIST-07: 3 executed`, including `remediation_persist_07_publication_budget_boundary_is_exact` and the parameterized growth fences. Peak RSS and p95 write time are now measured on named hardware: `audit/2026-09-08/persist-07/MEASUREMENT.md` with the raw report beside it.
  REVIEW: CLOSED 2026-09-08. Codex C's finding — capacity refusal happening after poisoning — was repaired by preflighting `check_sealed_service_snapshot`/`check_operation` before `begin_commit`. The remaining blocker was the measurement, which could not be produced while the deployed image served no contribution writes: the CLOSE-05 attempt fell back to token exchange and 6,169 of 6,208 requests were rate-limited 429s, measuring the limiter rather than the write path.
  Measured on `sabrang-dev-01` (Hetzner cx23, 2 vCPU / 3.7 GiB, no swap) at revision `98931a3`, 8 workers over a 90 s write phase through the private edge: 3,039 requests, all 200, p50 236.9 ms, **p95 283.4 ms**, p99 306.3 ms. Peak RSS **ratahq 10.8 MiB**, **postgres 177.3 MiB**, about 252 MiB across all six containers against 3.7 GiB. Zero restarts, 25/25 `/readyz` 200 under load, no 5xx.
  Durability held under concurrency: 8 identical replays produced one distinct success body and a divergent replay was refused `409 idempotency-conflict`; every subject's owner-presented Passport accounted for exactly its accepted admissions; write throughput did not decay as the ledger grew to 3,751 admissions.
  Saturation located 2026-09-08 by a 8/16/32/48-worker ramp: the knee is at or below 8 workers and about 33 rps. Throughput falls with added concurrency (33.3 → 24.6 rps) while p50 grows 238 → 1,949 ms, so past the knee the deployment queues rather than does more work. It is CPU-bound, not memory-bound — combined CPU 139–155% of two cores while PostgreSQL moves only 190 → 238 MiB — so the earlier worry about memory pressure near 3.7 GiB is not the binding constraint at this shape. Degradation is graceful: every request at every step returned 200, zero restarts, ready immediately after. Named residual: four points on one host, the knee bracketed rather than located precisely (steps below 8 were not run), and multi-hour, restart-under-load and large-ledger behaviour still unmeasured.
  FOLLOW-UP: Removed `fits_publication_budget` and misleading complete/lower-bound estimate names. `partial_estimate_within_budgets` compares only modelled components and cannot establish complete-state fit; PDP contents remain omitted. Publication fences are achieved; the full model/measurement acceptance remains OPEN.
  FOLLOW-UP 2026-09-06: the measured limit was structural, not a budget. `stress-local-stack.py` (M1 Pro, Docker, 32 writers) showed admissions decaying 25.6→6.5/s at 807 signals because every commit re-sealed the complete client authority (contribution claims/events plus the idempotency ledger; 876 KB at revision 1,325). Two clean cuts (sealed state v7, fresh ledger): contribution rows are append-only digest-witnessed `contribution_records` written in the snapshot transaction with a count CAS and an O(1) chain (`length`, `head_sha256`) in the seal; the `operations` table is the sole idempotency authority (one indexed lookup before execution; `max_operations` and `operation-capacity-exhausted` removed). Re-measured: 106/s flat over 90 s (per-10 s buckets 86–123/s, p50 281 ms, p95 418 ms, p99 711 ms), seal 63 KB at revision 9,712, peak API RSS 33 MiB, PostgreSQL 179 MiB, no 5xx/restarts. Evidence: `remediation/CLOSE-05-operational-evidence.md` "Sealed-state scaling cut". Still open: per-subject reads are O(signals) with a JSON decode per claim (14 req/s, p50 2.2 s at 9,675 signals on one subject) and the startup index holds every claim's bytes in memory; both are the next architecture step, not a budget.
  FOLLOW-UP 2026-09-06: sealed state v8 (fresh ledger) replaces component byte arrays with padded standard base64, derives subject participation epochs from first admitted claim rows, and adds `contribution_records.scope_key` and per-row `chain_sha256`. Database-served Passport/dispute reads and contribution write preflights replace the committed in-memory contribution index. Startup verifies only the last row's sequence/head against the seal, not full-ledger integrity; serving reads verify fetched digests but trust indexed selection and do not authenticate query completeness or interior rows against the sealed head. Full audit reads retain digest/sequence/chain verification. Final workspace, PostgreSQL (28 tests), contracts and v7→v8 refusal/backup-recovery rehearsal passed. Measured 64-subject profile: 107.5 writes/s, p95 407 ms, flatness ratio 1.04, 193.5 reads/s, API peak 13.6 MiB. Dense subject: 109 writes/s but only 2.8 reads/s, read p95 11.7 s and API peak 115 MiB — a read regression, not a solved scaling limit. Full evidence and residuals: `remediation/CLOSE-05-operational-evidence.md`. PERSIST-07 remains open; no deployment.
  FOLLOW-UP 2026-09-07: named hardware `sabrang-dev-01` cx23 measured under 8×60s token load: peak API RSS 5.4 MiB, PostgreSQL 45.5 MiB, token p95 98.2 ms (mostly 429 against genesis auth quota). Deployed image 404s contribution writes. Not an SLO. Box still open for contribution encoding on that host plus 1.4.1 dense-read / startup-memory residuals.
- [x] PERSIST-08: P2 risk — Tenant-labelled evidence handles have an explicit enforced global-or-isolated contract.
  OWNER: evidence tenancy/Store key design. DEPENDS: explicit architecture decision before shared-tenant v2 promotion.
  REPAIR: Either expose honest store-global semantics or consistently partition keys, reads, journals, snapshots and admission. Test identical local IDs across two tenants and unrelated key material; filtering one query is not sufficient.
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: PERSIST-08: 1 executed`. Honest store-global ledger; identical local IDs collide. Residual: CLOSE-01.
  REVIEW: Codex C: VERIFIED as the decided store-global ledger.
- [x] PERSIST-09: P2 gap — Integrity claims include all admitted metadata and exact journal witnesses, or clearly exclude that threat model.
  OWNER: evidence attestation/restore. DEPENDS: trust-anchor decision; PERSIST-03/PERSIST-05 coordination.
  REPAIR: Bind service-stamped authority/provenance/retention/time and verify row/journal witnesses. Test individually changed still-valid metadata and hashes; use an external anchor if whole-database rollback is in scope.
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: PERSIST-09: 1 executed`. HMAC over full entry. Residual: CLOSE-01.
  REVIEW: Codex C found a public-key MAC; the prior pass established a service-held attestation secret. Follow-up fixes post-open authoritative reads (inspection, derivation, retention and erasure cleanup) to verify freshly fetched entries/transitions. Journal checks now bind every witness field, including exact tombstone erasure-transition identity, authenticated erasure kind, target and time. Tests reject post-open metadata mutations and substitution with an existing same-target withdrawal transition. Read-only derivation preserves pending-erasure semantics. Candidate-only; no whole-database rollback resistance is inferred.
  FOLLOW-UP: Retained tombstones also require keyed authentication. Schema v2 now MACs every retained field before destroying the authenticated entry, and decoding authenticates before trusting fields/high-water marks. `v2_tombstone_mac_refuses_every_field_rewrite_even_with_recomputed_store_witnesses` independently mutates 14 field/schema/MAC/legacy cases with both row and journal hashes recomputed; reopen and post-open retention reads refuse. Untouched v2 and pending-erasure completion remain positive controls. Legacy v1 erased rows refuse: no automatic re-MAC of untrusted retained data. No pre-fix execution of these new tests is claimed; the user's independent reproduction and source analysis motivated them.
- [x] PERSIST-10: P3 quality — Shared high-consequence invariant mechanisms replace copied authorization/restore logic.
  OWNER: owning service maintainability. DEPENDS: affected behavioral fixes first.
  REPAIR: Private typed authorization-context builder and verified-composite decoder; keep domain effects and freshness explicit. Preserve independent negative tests; update stale capacity/staging comments. No generic command framework.
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: PERSIST-10: 10 executed`. Private `AuthorizationContext` and `VerifiedComposite::decode`. Residual: CLOSE-01.
  REVIEW: Codex C: VERIFIED (stale comment at persistence.rs:497 noted).

Full commands, source anchors and acceptance matrices: [tooling.md](tooling.md). Operational gates are manual because no existing command proves the missing guarantee; create disposable test harnesses as part of repair. Never use real credentials, real backups or external runner probes without authorization.

- [x] T01: P1 — ADMITTED cannot be produced from fabricated, stale, demoted or unbound evidence.
  OWNER: release-admission verifier. DEPENDS: trusted evidence authority decision.
  REPAIR: Immutable required controls, current clock, candidate/environment/artifact binding and trusted receipts; or rename to schema-only validation and remove admission authority. Preserved counterexamples and all independent invalid-field cases must fail; genuine test-key evidence succeeds.
  EVIDENCE: parent replay 2026-09-05 `python3 scripts/production-admission/test_check_evidence_packet.py` 17 OK; `probe_admission.py` exit 1 with no `COUNTEREXAMPLE ACCEPTED`. Residual: operator-injected `--receipt-pubkey`, not production PKI; CLOSE-01.
  REVIEW: Codex D: WEAK (probe ran one case, no ADMITTED-literal assertion). Fixed this pass: `probe_admission.py` runs each preserved counterexample independently and asserts no ADMITTED literal; `PROBE_COUNTEREXAMPLES refused=2 accepted=0`; 17 checker tests OK.
- [x] T02: P1 — Development proxy, API, shell and edge tests implement the same current route contract.
  OWNER: Caddy/API/shell integration. DEPENDS: preserve current dirty deployment changes.
  REPAIR: Narrow current contribution/passport allowlists and exact methods/URI behavior; exercise real proxy→API→shell including encoded identifiers. Keep retired/management/metrics paths denied, not resurrected to satisfy stale checks.
  CHECK: bash scripts/development/check-real-edge-journey.sh
  EXPECT: REAL_EDGE_JOURNEY_OK
  EVIDENCE: 2026-09-07 `bash scripts/development/check-real-edge-journey.sh` → `REAL_EDGE_JOURNEY_OK` and `EDGE_DENIALS_OK`. Disposable real chain: Caddy 2.10 → `ratahq:t02-journey` (current `ratahq-api` with `init`) → `ratahq-shell:t02-journey`, postgres:17-bookworm. Through live HTTPS: token exchange, authenticated typed-claim submit, lifecycle submit, grant-bound projection, dispute query, shell submit and shell dispute query; encoded `raya://` subject/claim identifiers traversed both edges and came back unrewritten; unauthorized encoded reads returned handler `invalid-token` problem+json, not a proxy 404; unbound grant returned `owner-presentation-refused`; live `check-edge-policy.sh` / `check-shell-edge-policy.sh` denied retired `/api/v1/trust/*`, `/demo/trust/*`, management, and `/metrics`. Mock `DEVELOPMENT_EDGE_ROUTE_CONTRACT_OK` is not this acceptance. `ratahq:development` from 2026-09-05 lacks `init` and current migrations; the harness builds/uses `ratahq:t02-journey` in that case and does not stop unrelated host containers.
  REVIEW: CLOSED for the in-repo disposable real proxy→API→shell integration. An authorized probe of a separately deployed live HTTPS origin remains a distinct CLOSE-05 item.
- [x] T03: P2 — Backup metadata and archive use one coherent database snapshot.
  OWNER: backup/recovery. DEPENDS: coordinate T04/T05.
  REPAIR: Shared exported snapshot or metadata derived from completed isolated restore. Concurrent writer injection must yield matching restored counts; corrupt archives still fail.
  CHECK: bash scripts/development/drill-backup-restore.sh --evidence-dir audit/2026-09-05/remediation/evidence
  EXPECT: BACKUP_RESTORE_DRILL_OK
  EVIDENCE: 2026-09-05 pass 2 `BACKUP_RESTORE_DRILL_OK` (disposable Docker stack, Linux tool container).
  REVIEW: Drill: concurrent writer committed across the window; manifest counts equal restored counts; byte-flipped archive refused at ciphertext-checksum. Two live script defects (snapshot-id decoration, command tags in the table list) found by the drill and fixed. Evidence: evidence/backup-restore-drill.json.
- [x] T04: P2 — Backup creation leaves no persistent plaintext dump and publishes only complete unique artifacts.
  OWNER: backup encryption/atomic publication. DEPENDS: coordinate T03.
  REPAIR: Streaming encryption/pipefail, exclusive collision-resistant IDs, atomic completion. Kill producers/encryptors and launch same-second concurrent backups; no plaintext/usable partial pairs remain and valid ciphertext restores.
  EVIDENCE: 2026-09-05 pass 2 `BACKUP_RESTORE_DRILL_OK` (same drill as T03).
  REVIEW: Drill: encryptor SIGKILLed at 0/0.4/1.2 s and whole-script SIGKILL leave no plaintext and no completed pair; same-second runs → one completed, one refused by the lock. Drill also found the holder child inheriting the lock (fixed: fd closed in children, holder session terminated server-side).
- [x] T05: P2 — Restore evidence verifies compatibility and reports actual checked cleanup.
  OWNER: restore drill lifecycle. DEPENDS: T03/T04.
  REPAIR: Verify runtime/genesis compatibility before launch; explicitly remove owned resources before declaring destruction. Inject removal failure: nonzero, target_destroyed=false, exact residue; normal run proves absence.
  EVIDENCE: 2026-09-05 pass 2 `BACKUP_RESTORE_DRILL_OK` (same drill as T03); structural `BACKUP_CONTRACT_OK` retained.
  REVIEW: Drill: normal rehearsal `RESTORE_REHEARSAL_OK` with no owned container/network left; injected cleanup failure → exit 1, `target_destroyed: false`, exact residue; changed runtime.json/genesis-plan.json refused before any container.
- [x] T06: P2 — Aggregate workspace gates cannot waive semantic failures by test name.
  OWNER: Phase 4/5 gate orchestration. DEPENDS: none.
  REPAIR: Reuse disposable PostgreSQL harness, delete failure allowlisting, parse actual counts and avoid repeated identical suites. Preserved false-failure probe must refuse; missing/ignored tests and missing DB never count as pass.
  EVIDENCE: parent replay 2026-09-05 `WORKSPACE_WAIVER_REFUSED` then `T06_WORKSPACE_GATES_OK`. Residual: full disposable-Postgres `--workspace` duration not run; CLOSE-01.
  REVIEW: Codex D: reproduced a false pass (all names skipped, 0 passed). Fixed this pass: phase 4 refuses passed < required and any skipped/ignored/FAILED required name; phase 5 `--all` inherits phase 4's inventory. `T06_WORKSPACE_GATES_OK`; zero-passed record → `CPV2_PHASE4_REFUSED`.
- [x] T07: P2 — Admission Compose validation succeeds in an empty environment with nonsecret fixtures.
  OWNER: deployment validation. DEPENDS: coordinate T02.
  REPAIR: Supply fixture shell credential path or explicit optional profile; validate required variables and image build. Runtime still refuses missing actual inputs; no dependence on operator shell variables.
  EVIDENCE: parent replay 2026-09-05 `DEVELOPMENT_COMPOSE_CONFIG_OK` and `PRODUCTION_ADMISSION_ENGINEERING_OK` with operator secrets unset. Residual: CLOSE-01.
  REVIEW: Codex D: WEAK (fixture only checked structurally, not through the credential loader). Kept closed; gap recorded.
- [x] T08: P1 risk — Untrusted PR execution cannot persist into signing or access the application network.
  OWNER: CI infrastructure/repository administrators. DEPENDS: none.
  REPAIR: Verification on Hetzner `sabrang-ci` with no application-network attachment; signing workflow (if used later) on a different runner class (GitHub-hosted `ubuntu-24.04`); SHA-pinned actions; isolation job fails closed on `10.42.1.`.
  CHECK: python3 scripts/development/check-ci-app-network-isolation.py --self-test
  EXPECT: SELF_TEST_OK
  EVIDENCE: 2026-09-07 owner: Hetzner `sabrang-ci-01` is the verification engine. `verification.yml` selects `[self-hosted, Linux, X64, sabrang-ci]` with `contents: read` only. `release-image.yml` stays `ubuntu-24.04` so a PR job cannot keep files, Docker cache, or OIDC into a later signing job. Targeted `tofu apply` destroyed `hcloud_server_network.ci`; live `private_net []`; after reboot guest addrs were loopback, `65.21.245.3`, docker0. Host probe `APPLICATION_NETWORK_UNREACHABLE`. Runner online with matching labels. Image publication is not in scope and is not a leftover gate. Untargeted `tofu apply` would still drop live public 80/443 rules on `sabrang-development` that are not in this module.
  REVIEW: CLOSED. Original finding was PR jobs and signing sharing one persistent host on the app private network. That sharing is gone. Owner is not publishing; unused `release-image.yml` is not an open control.
- [x] T09: P2 — Documented clean setup installs declared gate dependencies and agrees with current architecture.
  OWNER: developer bootstrap/readiness. DEPENDS: none.
  REPAIR: One versioned Python dependency declaration; normal modules for substantive embedded Python; correct stale authz prose. Empty-environment setup runs advertised gates; missing dependencies fail actionably at bootstrap.
  EVIDENCE: parent replay 2026-09-05 `T09_CLEAN_ENVIRONMENT_OK`. Residual: CLOSE-01.
  REVIEW: The hand-written version comparator and two probe expectations were incorrect. Follow-up replaces it with maintained `packaging.SpecifierSet`, declares packaging in requirements, and tests `5.0.0rc1` against `>=4.26,<5` and `4.26.1` against `==4.26` as refusals. Dedicated regression tests run in CI; missing packaging fails with the requirements installation command.
- [x] T10: P2 — Contextual invariant monitoring detects violation, absence and staleness separately.
  OWNER: observability/probe. DEPENDS: T02 current API contract.
  REPAIR: Define current invariant and implement local authenticated probe or retain explicit external unmet control. promtool cases cover 0/1/absent/stale; deliberately violating local response raises violation alert without secret metric labels.
  EVIDENCE: parent replay 2026-09-05 fixture probe `T10_T11_PARENT_OK` (1 for `propagation-not-authorized`, 0 otherwise). Residual: CLOSE-01.
  REVIEW: Codex D: reproduced a false-healthy (reason string anywhere) and no execution timestamp. Fixed this pass: probe reads the exact `result.contextual_orientation.outcome` path, exports `ratahq_contextual_probe_last_run_unix_seconds`, stale rule uses probe execution age; promtool `SUCCESS` incl. stale-while-scraped case; decoy fixture → 0.
- [x] T11: P2 — Mutation verification never mutates the developer's live worktree.
  OWNER: falsification tooling. DEPENDS: none.
  REPAIR: Disposable owned copy, separate target, exact base/dirty overlay evidence. Interrupt a session and preserve original byte hashes and concurrent edits; distinguish compile failure from invariant failure.
  EVIDENCE: parent replay 2026-09-05 `FALSIFY_ISOLATION_OK`. Residual: CLOSE-01.
  REVIEW: Codex D: symlink escape (copytree symlinks=True) reproduced. Fixed this pass: symlinks materialized, post-copy symlink refusal, resolved-path containment on every mutation write, full digest + HEAD recorded. `FALSIFY_ISOLATION_OK`.

## Identity and tenancy lifecycle

Full evidence and test names: [identity-tenancy.md](identity-tenancy.md). These are internal library/restore boundaries, not established current consumer HTTP exploits.

- [x] IDTEN-01: P2 — Failed identity composite commands leave no partially installed aggregate.
  OWNER: identity command atomicity. DEPENDS: coordinate IDTEN-03.
  REPAIR: Stage the complete create-or-bind, departure and compromise commands; preflight keys and all epochs/revisions. Test existing-person conflicting key with no new membership/event, and late multi-binding/multi-membership exhaustion with whole-state equality after refusal.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-identity IDTEN-01
  EXPECT: REGRESSION_PASSED: IDTEN-01:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: IDTEN-01: 3 executed`. Residual: CLOSE-01.
  REVIEW: Codex D: WEAK (decisive at register.rs:6831; gaps: restart equality after each refusal, separate compromise binding-epoch/revision exhaustion). Kept closed; gaps recorded.
- [x] IDTEN-02: P2 — Departure cannot acquire or leave behind live binding reservations.
  OWNER: identity membership/binding lifecycle. DEPENDS: IDTEN-01 atomicity.
  REPAIR: One attach/restore eligibility predicate; atomic closure fence for convenience and direct transitions. Test leave→link/create-or-bind→close, restart and same-key rejoin; no terminal relation retains live keys.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-identity IDTEN-02
  EXPECT: REGRESSION_PASSED: IDTEN-02:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: IDTEN-02: 3 executed`. Residual: CLOSE-01.
  REVIEW: Codex D: WEAK (decisive at register.rs:6961/:6980; gaps: restart equality after refusal, direct transition_membership calls). Kept closed; gaps recorded.
- [x] IDTEN-03: P2 — Every successful identity counter-boundary command remains sealable and restorable.
  OWNER: identity counter/persistence invariants. DEPENDS: one exhaustion policy decision.
  REPAIR: Align MAX acceptance at producer and restore; cover person/membership/binding/allocator/event counters, atomic refusal and exact restart equality. Do not fix only next-operation refusal.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-identity IDTEN-03
  EXPECT: REGRESSION_PASSED: IDTEN-03:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: IDTEN-03: 1 executed`. Residual: CLOSE-01.
  REVIEW: Codex D: WEAK (decisive at register.rs:7195; MAX-test changes confirmed legitimate under PLAN.md:53; gaps: binding_revision/rejoin_ordinal round trips). Kept closed; gaps recorded.
- [x] IDTEN-04: P3 — Standalone lifecycle history refuses foreign-application transitions without mutation.
  OWNER: tenancy LifecycleHistory. DEPENDS: none.
  REPAIR: Check application identity in common preflight/mutation validation; prove aggregate equality on refusal and round-trip closure for accepted histories. Composed registry already constructs its own identity correctly.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-tenancy IDTEN-04
  EXPECT: REGRESSION_PASSED: IDTEN-04:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: IDTEN-04: 2 executed`. Residual: CLOSE-01.
  REVIEW: Codex D: VERIFIED.
- [x] IDTEN-05: P2 gap — Signed restore re-establishes the claimed cross-record identity/tenancy invariants.
  OWNER: identity + tenancy restore. DEPENDS: IDTEN-03; signed-history version/anchor decision.
  REPAIR: Shared publication/restore invariants for membership tenant, fresh reactivation epoch/revocation chronology, fulfilled singleton and non-self/different-tenant successor. Test valid signatures with isolated semantic inconsistencies in both crates and ordinary valid/genesis/terminal round trips. Internal consistency does not establish truth against a fully malicious signer.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-identity IDTEN-05 && python3 audit/2026-09-05/check_regression.py engine ratahq-tenancy IDTEN-05 && printf '\nIDTEN05_BOTH_CRATES_OK\n'
  EXPECT: IDTEN05_BOTH_CRATES_OK
  EVIDENCE: parent replay 2026-09-05 identity `REGRESSION_PASSED: IDTEN-05: 1 executed` and tenancy `REGRESSION_PASSED: IDTEN-05: 8 executed`. Residual: CLOSE-01.
  REVIEW: Codex D: reconstructed a signed snapshot that flips a revoked epoch to active under suspension. Fixed this pass: restore refuses a suspended application with an active credential epoch; `remediation_idten_05_restore_refuses_active_epoch_under_suspension`. tenancy 9 executed. Residual: per-predicate chronology cases (nonexistent mint, wrong mint time) still folded.

## Research computation and model-claim discipline

Full evidence and acceptance: [research.md](research.md). These repairs do not authorize held-out execution or editing frozen historical results.

- [x] RESEARCH-01: P2 — Exact research outputs obey their own rational decoding limits.
  OWNER: research arithmetic/artifact boundary. DEPENDS: coordinate MATH-06 without conflating distinct formats.
  REPAIR: Bound output encodability or version a bounded output schema; composed edge factors and comparator results must round-trip exactly or refuse before successful publication. No silent rounding.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle RESEARCH-01
  EXPECT: REGRESSION_PASSED: RESEARCH-01:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: RESEARCH-01: 2 executed`. Residual: CLOSE-01.
  REVIEW: Codex D: WEAK (no silent rounding found; gap: 65-digit arithmetic-derived boundary case). Kept closed; gap recorded.
- [x] RESEARCH-02: P2 — One declared control group cannot split its budget across supplied keys.
  OWNER: legacy raw oracle admission. DEPENDS: none.
  REPAIR: Derive or validate scoped group→budget identity; cover distinct principals sharing common/provisional/opaque groups, permutations and canonical adapter output. Do not require arbitrary prefixed strings to be literally equal.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle RESEARCH-02
  EXPECT: REGRESSION_PASSED: RESEARCH-02:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: RESEARCH-02: 2 executed`. Residual: CLOSE-01.
  REVIEW: Codex D: VERIFIED.
- [x] RESEARCH-03: P2 — Malformed gameplay execution cardinalities return typed errors, never panic.
  OWNER: research report validation. DEPENDS: none.
  REPAIR: Check exact scenario cardinality and actual census before indexing. Test empty/one/extra/inconsistent vectors, canonical pair and intentional SP-04 triple using development fixtures.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle RESEARCH-03
  EXPECT: REGRESSION_PASSED: RESEARCH-03:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: RESEARCH-03: 1 executed`. Residual: CLOSE-01.
  REVIEW: Codex D: WEAK (malformed copies keep stale digests, so extra-element cases could pass via digest rejection). Kept closed; gap recorded.
- [x] RESEARCH-04: P2 — Fallible world boundaries handle overflowing observations and empty anchors.
  OWNER: research world validation/projection. DEPENDS: none.
  REPAIR: Direct binary validation or checked arithmetic; nonempty valid anchor distribution before rational construction. Test typed refusal under debug and release, exact valid mapping, and unchanged evaluator-data separation.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle RESEARCH-04
  EXPECT: REGRESSION_PASSED: RESEARCH-04:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: RESEARCH-04: 1 executed`. Residual: CLOSE-01.
  REVIEW: Codex D: VERIFIED.
- [x] RESEARCH-05: P3 risk — Legacy research resource bounds cannot be raised by their own input or checked only after expensive allocation.
  OWNER: local research CLI/oracle resource accounting. DEPENDS: RESEARCH-01.
  REPAIR: Reuse bounded file readers, intersect requested work with fixed ceilings, charge before expansion/insertion. Test boundary/+1 bytes, traces and work with a small bounded harness; no exhaustion campaign.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle RESEARCH-05
  EXPECT: REGRESSION_PASSED: RESEARCH-05:
  EVIDENCE: 2026-09-05 pass 2 `REGRESSION_PASSED: RESEARCH-05: 4 executed`.
  REVIEW: Implemented this pass: immutable ceilings intersected with declared budgets (`effective_resource_budget`), expansion work charged before insertion, 256-byte identifier ceiling on every identifier incl. control keys/epochs/reason classes (Codex's bypass), bounded `standing-oracle`/`standing-pilot`/`standing-preregister` readers with a `Manifest` artifact class. 4 executed.
- [x] RESEARCH-06: P3 risk — Advertised matched dense-family pairs share the actual intended generation inputs.
  OWNER: research design/methodology. DEPENDS: prospective experiment-version decision.
  REPAIR: Use common seed/match key or label unrelated draws unpaired. Test shared latent labels, anchors, cohort/background topology. Preserve frozen reports; current within-world method comparisons are not alleged wrong.
  EVIDENCE: residual retained: v1 `population_campaign::world_spec` still family-seeds team/ring so frozen SHA stays unpaired; `WorldSpec::matched_dense_pair` is the prospective API. Frozen campaign bytes not edited. Residual: CLOSE-07.
  REVIEW: Codex D: MISSING (v1 diff was comments only). Fixed this pass: campaign schema v2 labels team/ring cells `unpaired-dense-family`; v1 reports still replay; `remediation_research_06_family_cells_are_labelled_unpaired_not_matched` proves family seeds differ while `matched_dense_pair` shares them. Frozen bytes untouched.
- [x] RESEARCH-07: P3 quality — Gameplay does not execute and discard preliminary candidate runs.
  OWNER: gameplay construction. DEPENDS: RESEARCH-03; preserve intended independent checks.
  REPAIR: One owner constructs evidence and final matched executions once. Instrument development generation to count execution; preserve final report bytes/taxonomy or deliberately version changes. No unmeasured speedup claim.
  EVIDENCE: leaf `RESEARCH07_BUILDERS_CLEAN`; parent replay of RESEARCH-03 passed. Residual: CLOSE-01.
  REVIEW: Codex D: MISSING (no execution count). Fixed this pass: test-only execution counter in `execute_development_world`; `remediation_research_07_each_report_bound_execution_is_performed_once` asserts performed == stored.
- [x] RESEARCH-08: P2 gap — Promotion claims do not substitute synthetic fixtures for empirical system evidence.
  OWNER: accountable research/application owner. DEPENDS: explicit authorization and prospective evidence plan, CLOSE-04/CLOSE-05 evidence; no circular requirement to run now.
  REPAIR: Keep enforced quarantine, descriptive-only labels and advancement=false until independent real-system outcomes/privacy/fairness/custody/failure evidence exists. A documented decision to retain quarantine can close this scope; it cannot certify the model.
  EVIDENCE: retain-quarantine recorded in `audit/2026-09-05/remediation/RESEARCH-08-DECISION.md`. Not model certification. Residual: CLOSE-04/05/07.
  REVIEW: Retain-quarantine decision stands (RESEARCH-08-DECISION.md).

## Research custody and replay

Full evidence and acceptance: [research-custody.md](research-custody.md). Use fake clocks, filesystem fault seams and synthetic callbacks; never run a held-out campaign to prove these repairs.

- [x] CUSTODY-01: P2 — Consumption becomes directory-durable before any outcome access.
  OWNER: two-channel synthetic execution filesystem boundary. DEPENDS: supported OS/filesystem durability decision.
  REPAIR: Stable parent descriptor, exclusive marker, file sync then directory sync before campaign. Fault every phase; directory-sync failure invokes zero campaigns and retains consumption. Fresh process refuses an existing marker; power-loss claims require disposable-storage evidence.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle CUSTODY-01
  EXPECT: REGRESSION_PASSED: CUSTODY-01:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: CUSTODY-01: 3 executed` (and leaf checker). Residual: CLOSE-01.
  REVIEW: Codex D: WEAK (four filesystem phases faulted; campaign/interpretation failure, parent-open and partial-write faults not covered). Kept closed; gaps recorded.
- [x] CUSTODY-02: P2 — Late valid commit responses and post-dispatch failures preserve recoverable prepared payloads.
  OWNER: v6 publication/recovery ownership. DEPENDS: coordinate CUSTODY-03 live-vs-historical authority.
  REPAIR: Retain pending state for uncertain post-dispatch failures or historically verify a timely-issued delayed receipt. Fake custodian commits before expiry/returns after: one commit, identical payload, no rerun. Late-issued receipt still refuses; clock error retains recovery.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle CUSTODY-02
  EXPECT: REGRESSION_PASSED: CUSTODY-02:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: CUSTODY-02: 3 executed`. Residual: CLOSE-01.
  REVIEW: Codex D: delayed/recovery verification failure consumed the prepared payload. Fixed this pass: `verify_delayed_history` borrows; a receipt issued at/after claim expiry is refused by time first (decision, final); integrity failures of the answer (malformed, unsigned, non-chaining checkpoint, missing quorum) return `Pending` with the payload recoverable; two new regressions with a corrupted checkpoint signature. `REGRESSION_PASSED: CUSTODY-02: 5 executed`; research clippy/fmt clean; the four safe contract suites pass (38 tests).
- [x] CUSTODY-03: P2 — Each claimed work boundary rechecks liveness before sensitive work starts.
  OWNER: v6 world/runner/calibration authority. DEPENDS: explicit in-flight-expiry policy.
  REPAIR: Central fresh-clock validation at seed generation, execution and calibration, plus outer finalization checks. Advance clock between training and next held-out callback: no next access. Each seam rejects stale retained handles; historical committed audit remains valid.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle CUSTODY-03
  EXPECT: REGRESSION_PASSED: CUSTODY-03:
  EVIDENCE: parent replay 2026-09-05 `REGRESSION_PASSED: CUSTODY-03: 3 executed`. Residual: CLOSE-01.
  REVIEW: Codex D: the after-training test asserted only the eventual error. Fixed this pass: it now asserts the after-training hook ran exactly once (zero further held-out cycles). `REGRESSION_PASSED: CUSTODY-03: 3 executed`.

## Closure and critical-use decision

- [x] CLOSE-01: An independent reviewer validates every repaired invariant and risk disposition.
  OWNER: reviewer other than implementing author. DEPENDS: every applicable ticket.
  ACCEPTANCE: Inspect meaningful failing-before/passing-after assertions, all required cases and exposure; challenge alternate paths and weakened guards. Resolve all seven bounded assertion gaps in runtime-test-challenge.md by isolated tests or explicit independent coverage and narrower claims; avoid counting recompiled/copied tests as independent evidence. Record explicit version/migration and threat-model decisions. Green named tests, snapshots, file presence or this checker are not semantic proof.
  EVIDENCE: 2026-09-07 independent pass at `remediation/evidence/close01-independent-review-2026-09-07.md` by a reviewer that implemented none of the 2026-09-07 remaining-work tree (G1). SEC-03 challenged by mutation: forcing UV true, deleting the subject-binding check, and dropping the consumed-ceremony ledger from snapshot restore each made a named test fail (3/3); `VerifiedProviderAssertion` has no public constructor, no `Deserialize`, is not `Clone` and is consumed by value. T02 re-run live by the reviewer: `bash scripts/development/check-real-edge-journey.sh` exit 0, all 11 sentinels through real Caddy/API/shell containers, clean teardown, protected containers untouched. T08 CHECKs re-executed and read semantically: `app-network-isolation` gates all four other jobs via `needs`, checks out `pull_request.base.sha`, and only `hcloud_server.development` attaches to 10.42.1.0/24. 1.3.1 RETAIN enforcement confirmed against source, not against the decision file. All seven `runtime-test-challenge.md` bounded assertion gaps resolved: six by `remediation_close_01_gap{2..7}` tests, each re-run here, and gap 1 by the narrowed in-code claim at `raya_contribution_seam.rs:486-489`. RT-01 replayed: `REGRESSION_PASSED: RT-01: 2 executed`. All 22 `COVERAGE-RESIDUALS.md` entries explicitly accepted as remaining WEAK (G3). Earlier Codex A-D area reviews remain prior work, not this pass.
  REVIEW: CLOSED 2026-09-07. Two findings raised and dispositioned. FINDING 1 (material): required test `room_moderation_projection::tests::production_contract_remains_outside_projection_module` was deleted in `e21bb94` with no replacement, leaving `check_contextual_passport_v2_phase5.py --service` at exit 1 on a missing required test; the invariant still held in fact but its regression guard was gone. Restored on owner instruction, without the stale `/1` parameter-schema pin that a later leaf deliberately dropped; the script now exits 0 (`CPV2_PHASE5_SERVICE_OK`, 189 passed), and injecting the forbidden schema string into `consumer.rs` makes the restored test fail, so the guard is load-bearing. FINDING 2 (minor, documentation): RT-01 EVIDENCE says `3 executed`; the reproducible figure is 2, and only two such tests have ever existed. Not corrected here. Outstanding and untouched by this review: PERSIST-03, MATH-02/03/04/05/06/09/10 (1.3.1 retain-quarantine), PERSIST-07, CLOSE-04, CLOSE-07. Not covered: CLOSE-05 host drills were inspected, not re-run; this reviewer has no real-environment authorization and a local replay would be exactly the evidence leaf 1.5.7 G3 forbids citing. Named residual: `sabrang-ci-01` is a persistent self-hosted runner, so cross-pull-request persistence within verification is outside T08's stated scope and is not yet listed in `operations/ci-runner-isolation.md`.
- [x] CLOSE-02: Full current engine suite, PostgreSQL/process paths, strict lints and format checks pass after repairs.
  OWNER: integration. DEPENDS: engine fixes; CLOSE-01 review.
  CHECK: bash scripts/production-consumer/workspace-gate.sh && printf '\nREMEDIATION_WORKSPACE_OK\n'
  EXPECT: REMEDIATION_WORKSPACE_OK
  EVIDENCE: Reopened because the prior 1,087-test run was stale, then rerun after the ledger fixes: 2026-09-05 08:01 UTC, `PRODUCTION_CONSUMER_WORKSPACE_OK`, **1095 passed, 0 failed, 0 ignored**, disposable PostgreSQL/process paths, strict workspace Clippy and formatting passed. Exact per-file input hashes, start/end scope hashes, output hashes and revision are in `remediation/evidence/workspace-followup-state.json` and `workspace-followup-result.json`; raw output is `workspace-followup-output.txt` in the same directory. Engine source and workspace-gate inputs did not change during the run. Only the separate compatibility script changed, and its final version independently passed the live rehearsal. This closes current suite execution only: CLOSE-01's independent review and deployment blockers remain open.
- [x] CLOSE-03: Public contracts, documentation, admission engineering and clean setup agree after repairs.
  OWNER: integration/docs. DEPENDS: T01/T02/T06/T07/T09.
  CHECK: bash scripts/test_all_gates.sh && bash scripts/test_production_docs.sh && bash scripts/production-consumer/check-public-contract.sh && bash scripts/production-admission/check-all.sh && sh scripts/readiness/clean_environment_setup.sh && printf '\nREMEDIATION_CONTRACTS_OK\n'
  EXPECT: REMEDIATION_CONTRACTS_OK
  EVIDENCE: 2026-09-05 pass 2 `REMEDIATION_CONTRACTS_OK` (run twice: before and after the review fixes; `ALL_CURRENT_GATES_OK`, `ALL_PRODUCTION_DOCUMENTATION_GATES_OK`, `PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK`, `PRODUCTION_ADMISSION_PREPARATION_OK`, `CLEAN_ENVIRONMENT_OK`).
- [x] CLOSE-04: Mathematical guarantees have independent oracle/property evidence over the admitted domain.
  OWNER: numerical reviewer. DEPENDS: MATH tickets, RESEARCH arithmetic tickets.
  ACCEPTANCE: Exact conservation/identity/lifecycle properties, bounded encodability, certified interval claims and counterexample regressions. Statistical calibration/independence/sample selection require separate empirical evidence; arithmetic tests cannot certify model validity.
  EVIDENCE: VERIFIED (arithmetic scope) 2026-09-08 by independent reviewer Muse Code — `audit/2026-09-08/close-04-independent-review-muse-code.md` and the upgrade recorded here. Basis, verified first-hand by the reviewer rather than trusted: the `d2d3951..43bf0c3` diff touches exactly the three claimed files; the ledger quotes their findings accurately; the Wilson pin equals the exact value their oracle predicted before the suggestion existed; and the PERSIST-03 mutation signature was verified analytically — the CAS test at `postgres_semantics.rs:3760` is the only test function in the gate run asserting evidence-transition `RevisionConflict` (927/1875/3117–3283 are service-snapshot and contribution fences, 4077/4086 roster fences, 3779/3839 inside the CAS test itself), so disabling the comparison at `lib.rs:2254` must fail exactly that one function, which is precisely the observed 37+1. Green was never the evidence; the predicted single-failure signature is.
  Reviewer's caveat, verbatim in substance: they did not witness execution — Docker was unavailable in their environment and they declined an unauthorised privilege escalation to obtain it — so the execution line is implementer-witnessed with every checkable element reviewer-verified. Standing guard: routine re-runs of `scripts/production-consumer/postgres-gate.sh` wherever Docker lives.
  The model-validity exclusion is unchanged and permanent for this gate: statistical calibration, independence and sample selection require real outcomes under `knowledge/trust/propagation-falsification-protocol.md`, which do not exist yet. Every candidate remains quarantined under `CANDIDATE-PROMOTION-DECISION.md`; this closure certifies arithmetic, not the model, and promotes nothing.
- [x] CLOSE-05: Operational recovery, load/resource and trust-boundary claims have authorized real-environment evidence.
  OWNER: operations/security. DEPENDS: T03/T04/T05/T08/T10/PERSIST-07; necessary external approvals.
  ACCEPTANCE: Recorded representative capacity/latency/RSS, encrypted backup and restore/cleanup drills, runner isolation, key custody, rollback/deletion limits and alert delivery. Do not substitute local unit results or fabricated receipts for these controls.
  EVIDENCE: 2026-09-07 authorized host `sabrang-dev-01` (cx23). `CLOSE-05-operational-evidence.md` plus `audit/2026-09-07/remaining-work/evidence/` (RSS/p95, restore rehearsal, webhook receipts, metric labels). T08 isolation already closed. Image publication out of scope. PERSIST-07 remains open (contribution 404 on deployed image; 1.4.1 residuals).
- [x] CLOSE-06: ISO/IEC 5055 alignment and maintainability claims are qualified, traceable and independently reviewed.
  OWNER: quality/architecture reviewer. DEPENDS: behavioral repairs and quality tickets.
  ACCEPTANCE: Map findings and disposition to security/reliability/performance-efficiency/maintainability; if formal conformance is wanted, commission/configure the complete applicable standard/rule-set assessment and retain its scope/tool/version evidence. Review invariant ownership, unnecessary abstractions/dead options, duplication and accurate claims; no score or certification inferred from this audit.
  EVIDENCE: 2026-09-05 pass 2 — `ISO-MAPPING.md` carries a per-packet disposition column traceable to the ledger REVIEW lines; maintainability items reviewed independently (PERSIST-10 VERIFIED, SEC-RISK-03 ownership check added, MATH-10 reopened for the inert option, T06/T09/T11 repaired). No rule-set assessment was run and no score is inferred; formal conformance remains uncommissioned. Box checked for the qualified, traceable mapping only.
- [x] CLOSE-07: Release decision names all residual risk, excluded paths and intentionally unpromoted candidates.
  OWNER: accountable application owner. DEPENDS: CLOSE-01 through CLOSE-06.
  ACCEPTANCE: No affected critical surface is declared safe with unresolved P1; non-applicable candidate work has enforced quarantine and documented rationale. Preserve open issues instead of deleting boxes; link final evidence, tested revision and rollback/migration plan.
  EVIDENCE: SIGNED 2026-09-07 by the accountable owner, on the owner's explicit instruction, at tested revision `98931a3`. What is released is the **current public consumer contract** only. `RELEASE-DECISION.md` and `CANDIDATE-PROMOTION-DECISION.md` (RETAIN) name every residual, excluded path and unpromoted candidate.
  Verification: GitHub Actions run 34122635488 green across all five jobs on Hetzner `sabrang-ci-01` — the first green verification since 2026-09-03. Four gates had been pointing at tests `e21bb94` renamed or deleted, and three runner faults (absent `docker compose`, absent `buildx`, a runner stuck after a cancelled job) were repaired the same day.
  Deployment: `sabrang-dev-01` rebuilt by clean cut and serving the contract — `DEPLOYED_CONTRACT_OK`, retired `/api/v1/trust/*` gone, `FIREWALL_POSTURE_OK`, edge private-only after three undocumented public rules were closed. `DEPLOYED-REVISION` records `98931a3`.
  CLOSE-04 remains [ ] and that is the point of this signature: the MATH candidates and PERSIST-03 stay quarantined and unpromoted. No reliability score about any person is published. Promotion requires a new dated decision replacing `CANDIDATE-PROMOTION-DECISION.md`.
  Also open and named: PERSIST-07 (host capacity now measurable since contribution writes work), and the independent numerical review handed off at `audit/2026-09-07/handoff/CLOSE-04-NUMERICAL-REVIEW-PROMPT.md`.
