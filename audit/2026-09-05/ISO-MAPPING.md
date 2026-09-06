# Qualitative ISO/IEC 5055 factor mapping

S = security; R = reliability; P = performance efficiency; M = maintainability.
This is an engineering classification of every audit packet, not a conforming rule-set scan or numbered weakness assessment.
Research-model assurance extends beyond what structural source measures alone establish.

CLOSE-06 (2026-09-05, pass 2): dispositions below are traceable to the ledger's per-ticket REVIEW lines, which record the independent reviewer's verdict (OpenAI Codex, reviews A–D under `remediation/evidence/`), what this pass repaired, and what stays open. This remains an engineering mapping: no ISO/IEC 5055 rule-set assessment was executed and no score is inferred. Maintainability claims specifically reviewed: PERSIST-10 (VERIFIED), SEC-RISK-03 (ownership check added), MATH-10 (reopened: inert option), T06/T09/T11 (repaired).

| Packet | Factors | Finding / risk / assurance requirement | Disposition after remediation pass 2 (2026-09-05) |
| --- | --- | --- | --- |
| [PERSIST-01](persistence.md) | R | P1 — Finality never restores invalidated contribution credit. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [PERSIST-02](persistence.md) | S,R | P1 — Poisoned service refuses every business read before stale authorization or store access. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [SEC-04](security.md) | S,R | P1 — Queued requests authorize using effect-time authority and a current trusted clock. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [SEC-05](security.md) | R,P | P2 — Ordinary lock contention does not make a healthy service unready. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [SEC-06](security.md) | R | P2 — Onboarding retries preserve semantic idempotency across seconds and restarts. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [SEC-07](security.md) | R,M | P2 — CLI rejects unknown and command-inapplicable flags before any effect. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [SEC-08](security.md) | R,P | P2 — Token acquisition is single-flight and invalidation generation-aware. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [SEC-12](security.md) | R,M | P3 — Invalid query extraction obeys the public typed problem contract. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [SEC-13](security.md) | R,M | P3 — Shell problem body, header and observation log share one request ID. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [SEC-01](security.md) | S,R | P1 — Provider signature binds all interpreted security facts and validity fields. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [SEC-02](security.md) | S,R | P1 — Every relevant revocation cut invalidates earlier sessions/facts. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [SEC-03](security.md) | S,R | P1 — Recovery requires actual UV and subject/attempt-bound independent proof. | OPEN — reopened after independent review; see ledger REVIEW line |
| [SEC-10](security.md) | S,R | P1 — Delegation resolution follows declared parent lineage and preserves all obligations. | CLOSED — independent review VERIFIED |
| [SEC-09](security.md) | S,R | P2 — Every delegation-authority mutation invalidates stale decision cache entries. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [SEC-11](security.md) | S,M | P2 — Provider-route rotation actually enforces its documented replacement policy. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [SEC-RISK-01](security.md) | S | P2 risk — Subject-handle privacy claims match the input-entropy and attacker model. | CLOSED — independent review VERIFIED |
| [SEC-RISK-02](security.md) | S | P2 risk — Handle derivation secrets have deliberate types, entropy and custody. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [SEC-RISK-03](security.md) | S,M | P3 quality — Security primitives and wire grammar have coherent ownership. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [RT-01](runtime-test-challenge.md) | R,M | P3 risk — Policy-version exhaustion and rotation headroom have an accurate explicit contract. | CLOSED — independent review VERIFIED |
| [MATH-01](math.md) | S,R | P1 — Artifact binding proves the claimed normalized graph and transport trace. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [MATH-02](math.md) | R | P1 candidate — Prospective reliability declarations can exist before outcomes are known. | OPEN — reopened after independent review; see ledger REVIEW line |
| [MATH-03](math.md) | S,R | P1 candidate — Effective samples respect control/dependency independence and reciprocal caps. | OPEN — reopened after independent review; see ledger REVIEW line |
| [MATH-04](math.md) | R | P2 candidate — Coverage uses the same deduplicated eligible population in numerator and denominator. | OPEN — reopened after independent review; see ledger REVIEW line |
| [MATH-05](math.md) | R | P2 candidate — Claimed numerical interval enclosures have an actual error guarantee. | OPEN — reopened after independent review; see ledger REVIEW line |
| [MATH-06](math.md) | R,M | P1 candidate — Every emitted rational can be parsed and replayed under its declared schema. | OPEN — reopened after independent review; see ledger REVIEW line |
| [MATH-07](math.md) | S,R | P1 candidate — Context reuse cannot outlive an underlying mapping's validity. | CLOSED — independent review VERIFIED |
| [MATH-08](math.md) | R | P2 candidate — Context relation grouping preserves pack/version-qualified endpoint identity. | CLOSED — independent review VERIFIED |
| [MATH-09](math.md) | R,M | P2 candidate — Stewardship summary proves the claimed lineage, context and cutoff. | OPEN — reopened after independent review; see ledger REVIEW line |
| [MATH-10](math.md) | R,M | P2 quality — Accepted method/configuration fields correspond to implemented, honestly named behavior. | OPEN — reopened after independent review; see ledger REVIEW line |
| [MATH-11](math.md) | S,R | P2 library — Raw evidence identity cannot reset terminal lifecycle through another delivery identity. | CLOSED — independent review VERIFIED |
| [PERSIST-03](persistence.md) | R | P1 candidate — Concurrent/uncertain evidence writes cannot acknowledge an unreplayable history. | OPEN — reopened after independent review; see ledger REVIEW line |
| [PERSIST-04](persistence.md) | S,R | P1 candidate — Effective erasure denies access immediately; retries finish or honestly report cleanup. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [PERSIST-05](persistence.md) | S,R | P2 candidate — Exact-state manifests bind the state they claim, including tombstones. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [PERSIST-06](persistence.md) | R,M | P3 — Continuity signature representation has identical validation in both adapters. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [PERSIST-07](persistence.md) | P,R | P2 risk — Aggregate capacity and resource budgets are derived and measured for the real encoding/backend. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [PERSIST-08](persistence.md) | S,R | P2 risk — Tenant-labelled evidence handles have an explicit enforced global-or-isolated contract. | CLOSED — independent review VERIFIED |
| [PERSIST-09](persistence.md) | S,R | P2 gap — Integrity claims include all admitted metadata and exact journal witnesses, or clearly exclude that threat model. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [PERSIST-10](persistence.md) | M,S,R | P3 quality — Shared high-consequence invariant mechanisms replace copied authorization/restore logic. | CLOSED — independent review VERIFIED |
| [T01](tooling.md) | S,R | P1 — ADMITTED cannot be produced from fabricated, stale, demoted or unbound evidence. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [T02](tooling.md) | R,M | P1 — Development proxy, API, shell and edge tests implement the same current route contract. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [T03](tooling.md) | R | P2 — Backup metadata and archive use one coherent database snapshot. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [T04](tooling.md) | S,R | P2 — Backup creation leaves no persistent plaintext dump and publishes only complete unique artifacts. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [T05](tooling.md) | S,R | P2 — Restore evidence verifies compatibility and reports actual checked cleanup. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [T06](tooling.md) | R,M | P2 — Aggregate workspace gates cannot waive semantic failures by test name. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [T07](tooling.md) | R,M | P2 — Admission Compose validation succeeds in an empty environment with nonsecret fixtures. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [T08](tooling.md) | S | P1 risk — Untrusted PR execution cannot persist into signing or access the application network. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [T09](tooling.md) | R,M | P2 — Documented clean setup installs declared gate dependencies and agrees with current architecture. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [T10](tooling.md) | R | P2 — Contextual invariant monitoring detects violation, absence and staleness separately. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [T11](tooling.md) | R,M | P2 — Mutation verification never mutates the developer's live worktree. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [IDTEN-01](identity-tenancy.md) | R | P2 — Failed identity composite commands leave no partially installed aggregate. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [IDTEN-02](identity-tenancy.md) | S,R | P2 — Departure cannot acquire or leave behind live binding reservations. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [IDTEN-03](identity-tenancy.md) | R | P2 — Every successful identity counter-boundary command remains sealable and restorable. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [IDTEN-04](identity-tenancy.md) | R,M | P3 — Standalone lifecycle history refuses foreign-application transitions without mutation. | CLOSED — independent review VERIFIED |
| [IDTEN-05](identity-tenancy.md) | S,R | P2 gap — Signed restore re-establishes the claimed cross-record identity/tenancy invariants. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [RESEARCH-01](research.md) | R,M | P2 — Exact research outputs obey their own rational decoding limits. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [RESEARCH-02](research.md) | S,R | P2 — One declared control group cannot split its budget across supplied keys. | CLOSED — independent review VERIFIED |
| [RESEARCH-03](research.md) | R | P2 — Malformed gameplay execution cardinalities return typed errors, never panic. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [RESEARCH-04](research.md) | R | P2 — Fallible world boundaries handle overflowing observations and empty anchors. | CLOSED — independent review VERIFIED |
| [RESEARCH-05](research.md) | P,R | P3 risk — Legacy research resource bounds cannot be raised by their own input or checked only after expensive allocation. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [RESEARCH-06](research.md) | R,M | P3 risk — Advertised matched dense-family pairs share the actual intended generation inputs. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [RESEARCH-07](research.md) | P,M | P3 quality — Gameplay does not execute and discard preliminary candidate runs. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [RESEARCH-08](research.md) | S,R | P2 gap — Promotion claims do not substitute synthetic fixtures for empirical system evidence. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [CUSTODY-01](research-custody.md) | R | P2 — Consumption becomes directory-durable before any outcome access. | CLOSED with recorded test-coverage gaps (independent review WEAK) |
| [CUSTODY-02](research-custody.md) | R | P2 — Late valid commit responses and post-dispatch failures preserve recoverable prepared payloads. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
| [CUSTODY-03](research-custody.md) | S,R | P2 — Each claimed work boundary rechecks liveness before sensitive work starts. | CLOSED — mechanism repaired/verified in pass 2 (independent review + drill/regression) |
