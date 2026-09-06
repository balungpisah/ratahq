# Security and boundary-quality audit

Status: **findings handoff; supplementary implementation coverage completed**. The first-wave coverage record below is retained; see `identity-tenancy.md` and `runtime-test-challenge.md` for completed source ranges and the still-targeted test remainder. This is a defensive source review of the working tree on 2026-09-05, not penetration testing, certification, or a claim that every defect has been found. No exploit/proof-of-concept program was constructed or executed. No application source was changed. Workspace test execution belongs to the parent report; this leaf does not claim those results as its own.

The evidence below confirms implementation behavior by source tracing. Regression criteria are work to perform, not tests already passing. P1 means resolve before relying on the affected security boundary; P2 means meaningful correctness/reliability remediation; P3 means contract/diagnostic quality. Internal library findings are not presented as remotely exploitable API findings.

## Coverage gate and handoff

`coverage-security.txt` inventories every assigned file and distinguishes complete file reads, production-only reads, targeted reads, and inventory-only review. API, client, shell, offline CLI, workload authentication and custody production implementations were read. Authn/authz production implementations were read, with focused rather than exhaustive test review. Most identity production modules were read; `engine/ratahq-identity/src/register.rs` was read through line 1120 only. Its remaining production range 1121–3347 and tests 3348–EOF require a follow-up. Tenancy production and tests require a follow-up from line 1 to EOF in every source/test file listed in coverage. External integration tests and embedded test tails not designated FULL require completion. Manifests were read, but dependency vulnerability/advisory verification is owned by parent integration.

Parent integration subsequently completed identity/tenancy implementation and the eight API/authn/authz external test files. The earlier remaining-range statements above describe the first wave, not the final combined coverage. Other inline/external test remainders remain explicit; final G1 certifies recorded dispositions and completed implementation review, not exhaustive test-body reading.

## Confirmed findings and remediation packets

### SEC-01 — P1: provider assertion signature omits the validity window

Scope: internal human-authentication provider adapter boundary, **not** the public workload `private_key_jwt` verifier.

Evidence: `engine/ratahq-authn/src/provider.rs:137` constructs eleven identity fields; `:158` and `:163` digest/sign only those fields. `authenticated_at`, `assertion_expiry` and `user_presence` are absent. `ProviderRoute::accept` verifies that message at `:357`, then trusts the unsigned time fields for validity, age and skew at `:362–396`.

Trigger/impact: an otherwise valid, not-yet-spent provider assertion arrives with changed time fields. Signature validation does not bind those values, so admission can accept a ceremony outside its actual signed lifetime. This violates the stated fresh-adapter-report boundary. The ceremony-consumption ledger still prevents reuse of a ceremony already spent; this is not a claim of unlimited session replay.

Minimal remediation: introduce a versioned canonical signing schema covering every interpreted security field, including the validity window and presence facts. Reject the old incomplete schema when the corrected contract becomes mandatory; update adapters together. Decide explicitly whether the outcome enum is informational or authoritative rather than implying it is verified.

Acceptance: individually changing each security field invalidates the original signature; correctly signed boundary values respect exclusive expiry and maximum age; malformed/overflow windows fail closed; a spent ceremony remains spent across restore. The existing test `a_valid_signature_admits_regardless_of_outcome_enum` intentionally ignores that enum, so changing outcome semantics requires an explicit contract decision, not an accidental test rewrite.

### SEC-02 — P1: independent revocation counters combined with maximum miss revocations

Scope: internal session issuance/verification and recovery revocation families.

Evidence: `engine/ratahq-authn/src/session.rs:473–488` computes `max(application_epoch, binding_epoch)`. `:501–523` increments each family from its own prior value. Session checks compare a single recorded epoch with that maximum at `:1180–1189` and `:1345–1349`; family/compromise changes call those increment methods at `:1418`, `:1446`, `:1480`.

Trigger/impact: one family is ahead of the other. Advancing the lower family need not increase the maximum, so a successful binding-wide logout/compromise cut can leave sessions valid; the symmetric application-wide case also exists. This is a mathematical counter-composition defect, not a cryptographic weakness. Comments claiming that advancing either family necessarily displaces a session are incorrect.

Minimal remediation: bind a session/fact to a pair of family generations and validate both, or use a rigorously defined monotonic generation scheme in which every relevant cut changes the observed generation. Version persisted claims and snapshots. Fail closed on generation exhaustion rather than saturating while reporting a successful cut.

Acceptance: alternating application/binding cuts, repeated cuts of one family followed by the other, multiple bindings, compromise, recovery quarantine, issuance between cuts and restart all revoke exactly the intended earlier sessions/facts. Include near-maximum generation tests. Existing journey tests do exercise both families, but do not issue a new session after one family's advance and then challenge it with the lagging family's cut; they do not establish this composition.

### SEC-03 — P1: recovery infers user verification from the factor label

Scope: internal recovery library; no public consumer service call to `RecoveryCeremony::challenge_verified` was found in this review.

Evidence: `engine/ratahq-authn/src/recovery.rs:128` treats every `AdditionalPasskey` as user-verifying. `:414–457` checks passkey factor class and application/audience, but not the admitted assertion's `user_verification` fact. The challenged marker retains only factor variants. `:580–604` then derives user verification from that label and uses it to satisfy a profile requiring user verification.

Trigger/impact: a valid passkey assertion admitted by a route that permits presence-only authentication is used as the additional passkey in recovery. The recovery fact can assert user verification that the ceremony did not establish. The marker also does not retain its attempted subject/attempt binding; integration must not mistake application equality for proof of the recovering account.

Minimal remediation: retain the verified ceremony facts and their recovery-attempt/subject/context binding in the private challenged marker; require actual user verification for a profile that needs it. Verify the independently enrolled credential's binding through the identity owner. Preserve freshness and single-use guarantees through the final effect.

Acceptance: a presence-only admitted passkey never satisfies a UV-required recovery profile; a UV-proven independent passkey may; proof for another subject/application/attempt is refused; expired/withdrawn/reused proof cannot be promoted at restore-control. Do not replace these with tests that merely name `AdditionalPasskey`.

### SEC-04 — P1: request time is sampled before waiting for the service lock

Scope: supported public consumer HTTP routes, including token exchange and authenticated reads/writes.

Evidence: `engine/ratahq-api/src/consumer.rs:234,242`, `:271,274`, `:290,304`, `:319,326`, `:340–346`, `:357–360`, `:372,375` and `:426–429` capture `unix_now()` before `service.lock().await`, then use the captured time for authorization/commit. `engine/ratahq-service/src/client_auth.rs:1127–1146` uses the supplied time for rollback and token-expiry checks.

Trigger/impact: a request waits behind a slow persistence operation until its credential expires. It is subsequently authorized using its pre-wait timestamp. Delayed ordering of time samples can also cause a spurious rollback refusal after another request has advanced the high-water mark. Exposure depends on queueing delay, not on defeating token signatures.

Minimal remediation: sample the trusted authorization clock after obtaining serialization authority, immediately before the protected operation. Keep receipt time as separate domain metadata where needed. Bound queueing/operation deadlines and preserve atomic authorization-to-effect semantics.

Acceptance: with an injectable clock and controlled lock contention, a token/assertion that expires while queued is refused with no protected result/effect; legitimate reordered arrivals do not create false clock-rollback alarms. Recheck read, write, token and operation-result handlers, not only one endpoint.

### SEC-05 — P2: a busy healthy service fails readiness

Scope: production HTTP process readiness/load-balancer behavior.

Evidence: `engine/ratahq-api/src/main.rs:440–457` uses `service.try_lock().is_ok_and(|service| !service.is_poisoned())`; lock contention is indistinguishable from unhealthy state.

Trigger/impact: readiness probes overlap ordinary serialized service work. The process returns 503 despite healthy database, clock and non-poisoned service, potentially removing healthy replicas under load. This is not evidence of poison and is not an intentional bounded-admission response on a work endpoint.

Minimal remediation: expose poison/acceptance health independently from the long-running work mutex, with lifecycle updates that cannot leave a stale healthy flag. Keep saturation/admission metrics separate from readiness policy.

Acceptance: holding the work lock during a healthy request does not fail readiness; actual poison, clock failure, database failure and shutdown still do. Verify the probe path does not block behind slow persistence.

### SEC-06 — P2: onboarding SDK retries alter the idempotent request

Scope: supported consumer client/CLI onboarding after a lost response or explicit retry.

Evidence: `engine/ratahq-consumer-client/src/lib.rs:303–309` creates a fresh `created_at_unix_seconds` every call, even with a supplied idempotency key. `engine/ratahq-service/src/consumer.rs:794–821` fingerprints the full onboarding command and rejects a mismatched replay; `:2084` hashes its serialization. The persistence reviewer independently traced the same contract.

Trigger/impact: onboarding commits but the response is lost; a caller retries the same application/key in a later second. The request fingerprint changes and the legitimate retry conflicts rather than returning the recorded result. This finding is limited to onboarding; current typed-claim and lifecycle fingerprints intentionally exclude receipt time.

Minimal remediation: give callers a durable prepared onboarding request carrying a stable timestamp/key, or explicitly remove service-receipt metadata from semantic idempotency after reviewing retention semantics. Document retry behavior across process restarts.

Acceptance: committed onboarding followed by a lost response and a later-second retry returns the identical canonical operation/result; a genuinely changed semantic request still conflicts; the guarantee survives client and server restart and does not bypass authorization.

### SEC-07 — P2: consumer CLI silently accepts unrecognized flags

Scope: local consumer mutation tooling; not the separate offline `ratahq-cli` parser.

Evidence: `engine/ratahq-consumer-client/src/main.rs:149–164` accepts every `--name value`. Dispatch at `:60–127` consumes selected names without rejecting leftovers. `:75,98,106` read the optional idempotency key; `engine/ratahq-consumer-client/src/lib.rs:503–508` generates a random key when it is absent.

Trigger/impact: a typo in an optional safety flag, especially `--idempotency-key`, is ignored and the command performs its mutation with different retry behavior. Duplicate known names are already rejected; the issue is unknown or command-inapplicable names.

Minimal remediation: declare per-command accepted flags and validate all arguments before credential writes or HTTP calls. Reuse a small parser abstraction or maintained CLI parser, not multiple divergent permissive maps.

Acceptance: unknown, misspelled and command-inapplicable flags return usage/nonzero and cause zero network requests and zero key-file creation. Valid commands and duplicate/missing-value diagnostics remain supported.

### SEC-08 — P2: concurrent client refresh is not single-flight

Scope: shared consumer client, including shell concurrent requests. Capacity impact depends on configured token limits.

Evidence: `engine/ratahq-consumer-client/src/lib.rs:436–484` releases the cache mutex before token exchange and locks again only to store its result. Concurrent misses independently exchange. `:416–422` and `:486–490` unconditionally clear the cache after a 401, even if another request has already installed a newer token. Service token retention is bounded (`engine/ratahq-service/src/client_auth.rs:1064–1078`; its capacity test begins at `:2034`).

Trigger/impact: parallel cold/expired-cache requests create redundant tokens/assertions, impose serialized persistence work, and may exhaust a small legitimate per-client token capacity. A delayed 401 can discard a newer valid cache entry. Mutex protection prevents a data race but not this logical race.

Minimal remediation: use bounded per-client single-flight refresh and generation-aware invalidation. In the blocking client, a dedicated acquisition lock can be simpler than a new asynchronous framework. Preserve request timeouts and failure propagation.

Acceptance: concurrent cold-cache requests cause exactly one successful exchange; all use the resulting token; a delayed 401 for an older generation cannot erase a newer token; a failed refresh releases waiters and allows subsequent recovery. Validate under the smallest supported token quota.

### SEC-09 — P2: new delegation grants do not invalidate cached denials

Scope: internal authorization PDP and callers using it; no direct public policy-administration endpoint is asserted.

Evidence: `engine/ratahq-authz/src/pdp.rs:462–477` adds/logs a grant without changing a cache authority axis. `:666–687` keys cache validity on active policy version, revocation epoch and context epoch. `engine/ratahq-authz/src/delegation.rs:289–318` stores a grant without advancing the revocation epoch. Denials reached after policy resolution are cacheable.

Trigger/impact: a request is denied and cached, then an authorized grant makes the actor eligible. Repeating that request can continue returning the stale denial until an unrelated epoch change, eviction or restart. Grant-time live authority checking does not invalidate the existing request cache.

Minimal remediation: version all delegation-authority mutations, not just revocations, and incorporate that version in decision validity; alternatively explicitly invalidate affected cached decisions while preserving safe permit revalidation.

Acceptance: deny → legitimate grant → immediate identical request permits with the expected obligations, without restart or policy churn; revoke → deny remains correct; persistence restore and cache capacity do not resurrect stale decisions.

### SEC-10 — P1: delegation resolution substitutes actor paths for the recorded parent chain

Scope: internal authorization PDP, especially multi-grant delegation graphs.

Evidence: `engine/ratahq-authz/src/delegation.rs:226–279` validates a declared parent/delegate/scope/depth relationship. In contrast, `engine/ratahq-authz/src/pdp.rs:905–984` resolves by choosing the first live grant to the current actor, collecting its obligations, then repeating for that grant's delegator. It never follows `grant.parent`. `:484–539` checks delegator authority but does not copy the full named parent's obligations into the child.

Trigger/impact: an intermediate actor has multiple valid grants with different obligation sets. A child names one parent but authorization can traverse a different lexically earlier grant, omitting obligations carried by the declared parent. A dead-end first candidate can also mask a later valid path. Existing single-chain/depth/subtree checks do not establish correctness for branching graphs.

Minimal remediation: resolve each candidate through its explicit parent lineage, checking authority and accumulating obligations along that lineage; define deterministic behavior across complete alternative candidate paths. Do not silently synthesize a new chain from actor equality. Preserve hard depth bounds and prohibition precedence.

Acceptance: two grants to one intermediate actor with different obligations produce the exact obligations of the child's named parent; named-parent withdrawal/revocation cannot be bypassed via an unrelated grant; an invalid candidate does not mask a separately valid complete path when multiple paths are allowed. Test narrow/wide scopes and direct-authority termination explicitly.

### SEC-11 — P2: route replacement documentation contradicts additive registration

Scope: internal provider-route configuration API; no live public route-update endpoint was found.

Evidence: `engine/ratahq-authn/src/provider.rs:491–497` claims edited registration stops the previous configuration being registered, but inserts the new fingerprint into a map without removing the old entry. `engine/ratahq-authn/src/session.rs:829–834` repeats the replacement claim.

Trigger/impact: an integrator follows the documented replacement behavior when rotating a provider key or tightening route policy. The earlier fingerprint remains admitted for facts until explicitly withdrawn. This is a concrete contract/coherence defect, not a naming preference.

Minimal remediation: define separate additive-registration and atomic replacement operations with an explicit stable route identity, or document the mandatory withdraw-and-register workflow and enforce it at the owning configuration boundary. Define treatment of in-flight facts.

Acceptance: the documented rotation procedure makes the old fingerprint unusable for issuance while preserving intended new-route behavior; intentional overlap requires explicit configuration and expiry. A test must check old fingerprint membership after rotation, not only new membership.

### SEC-12 — P3: passport query errors bypass the API problem envelope

Scope: public passport projection route and SDK error classification.

Evidence: `engine/ratahq-api/src/consumer.rs:334–339` uses Axum's ordinary `Query<PassportProjectionQuery>` extractor, while body routes use the custom strict extractor and `ApiError`. Extraction failure occurs before the handler's mapped errors. Error-normalization middleware only enriches existing problem JSON, not arbitrary extractor responses.

Trigger/impact: malformed/missing typed query parameters produce the framework rejection rather than the declared application problem contract. Clients lose stable machine-readable classification. This does not bypass authorization or execute the handler.

Minimal remediation: map query/path extraction rejections through a small typed problem adapter consistent with the API's error contract. Avoid broad response rewriting that hides unexpected server errors.

Acceptance: missing, malformed, duplicate and invalidly encoded query fields produce the documented status, media type, code and request ID without invoking the service; valid query behavior is unchanged. Pin duplicate-field semantics explicitly.

### SEC-13 — P3: shell problem body and response/log request IDs differ

Scope: shell diagnostics and incident correlation.

Evidence: `engine/ratahq-shell/src/app.rs:247–266` generates an observation request ID and `:303–304` installs it in the response header. Handlers independently generate IDs for problem bodies, e.g. `engine/ratahq-shell/src/demo.rs:32–38` and `engine/ratahq-shell/src/operator.rs:74–80`.

Trigger/impact: an error response carries one ID in its problem body and another in its header/observation log, defeating the stated correlation use. Security decisions themselves are unchanged.

Minimal remediation: mint one request ID in outer middleware, put it in request extensions, and use it throughout handlers, response headers and logs. Validate caller-supplied IDs if ever accepted.

Acceptance: every shell error class, including fallback and middleware refusal, has identical body/header/log request IDs; concurrent requests remain distinct; secrets are not logged.

## Design risks requiring an explicit decision

**RISK-01 — subject-handle privacy assumption.** `engine/ratahq-authn/src/domain.rs:291–299` hashes subject/application without a secret. Claims at `:14–17` and `:235–239` that handles cannot be reversed/correlated are stronger than this construction establishes: known/guessable subject IDs permit offline candidate matching. This is not a collision attack. No service use of this internal constructor was found; public identity membership handles use a different keyed construction. Choose keyed derivation with managed versioned custody or document/enforce a high-entropy non-enumerable input threat model. Acceptance must include dictionary-resistance assumptions, not merely unequal hashes across applications.

**RISK-02 — handle-derivation key is an ordinary serializable identifier.** `engine/ratahq-identity/src/domain.rs:70` derives Debug/Serialize for the identifier macro used by `HandleDerivationKey` at `:198`; `engine/ratahq-identity/src/register.rs:272–275` derives Debug/Serialize for a register containing it, and `:351` seals serialized register state. Signing gives integrity, not confidentiality. The register's own custody comment acknowledges sensitive state, so this is a custody-hardening risk, not proof of remote leakage. Use a redacted dedicated secret type, strong entropy validation, explicit custody transport and at-rest encryption/access control; regression must show Debug/log outputs contain no key and that restore/rotation follow documented custody. Parent persistence owns restore/config-identity matching and backup exposure; do not duplicate those tickets.

**RISK-03 — inconsistent security primitive ownership.** `engine/ratahq-authn/Cargo.toml` expressly uses `subtle` to avoid homemade constant-time comparison, while API extraction and shell configuration contain their own comparison helpers. Service JWT parsing and API/client encodings also restate some wire grammar. No timing exploit or parser bypass is established here. Prefer maintained primitives and narrowly owned shared protocol definitions with cross-surface fixtures. Do not merge independently meaningful bounded contexts into a generic utility crate solely to reduce line count.

## Challenged and rejected overclaims

- Public workload JWT authentication is a distinct verifier from SEC-01. Its key/algorithm/issuer-subject/audience/time/replay checks, opaque-token lookup, retained authority epochs and strict bounds were traced in `client_auth.rs`; no signature bypass is claimed for it.
- Token revocation is not automatically defeated by the SDK cache: every protected service call checks live token/grant/client authority. SEC-08 concerns redundant refresh and availability, not cached authorization replacing live authority.
- Public client/shell routes are migrated to contribution/passport paths. Parent owns obsolete development Caddy/check-script routing; this report does not claim the current client still targets the removed trust API.
- Shell demo routes intentionally use server-side workload credentials without end-user authentication and the README prohibits public exposure. That deployment restriction is important, but the intended local demo is not labeled an accidental authentication bypass.
- No generic insecure-deserialization claim is made: signed snapshots and restore validation exist. Their exact residual invariants need the supplementary identity/tenancy review and persistence leaf.
- No finding is based solely on file length, test `unwrap`, bounded use of saturating arithmetic, lint suppression, or a preferred framework. Historical “Finding N” comments are not proof of present correctness. SEC-01/02/03/11 are concrete examples where reassuring prose overstates the implementation.

## Remediation execution gates

For each accepted SEC ticket, the implementing agent must (1) confirm the current source/contract and exposure, (2) add focused regression coverage matching the criteria above, (3) implement the smallest coherent fix, (4) run the affected crate tests plus integration/restore tests for changed persisted or signed formats, and (5) record exact commands, results, migration decisions and residual limits. Do not mark tickets closed from code edits or green unrelated historical gates alone.

Prioritize SEC-04 on the current HTTP boundary; fix SEC-01/02/03/10 before enabling or relying on their internal human-auth/recovery/delegation guarantees. Follow with public reliability SEC-05/06/07/08, internal cache/config SEC-09/11, then envelope/observability SEC-12/13. Signed/persisted schema changes require explicit compatibility decisions; they are not safe blind mechanical rewrites.

Final report-quality pass: rechecked source anchors and cross-boundary distinctions, challenged the delegation findings against grant validation/cache behavior, limited idempotency to onboarding, separated documented demo behavior and custody risks from confirmed defects, and recorded every unexecuted verification and coverage remainder. The first-wave inventory contains 91 files and 54,939 physical lines. G1 initially remained open; parent subsequently integrated the supplementary implementation/test coverage and corrected SEC-02's test description. Four review gates are now met under the explicit final coverage scope. Remediation remains open; no exhaustive test review, certification or safety clearance is claimed.
