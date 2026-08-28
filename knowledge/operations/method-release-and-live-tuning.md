---
type: Operations Model
title: Method release and live tuning
description: Immutable signed method and parameter releases, run-boundary activation, progressive exposure, fail-closed suspension, and successor rollback govern every live standing computation.
tags:
  - operations
  - standing
  - release
  - tuning
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Method release and live tuning

A standing method or parameter change is a consequential production change even when no code is deployed. RataHQ therefore never edits a live value, silently changes an instance, or relabels an old result. Every derivation run binds one exact immutable, signed `MethodRelease` and one compatible immutable, signed `ParameterSetVersion`; activation can affect only a new run boundary. This is a conceptual release contract, not evidence that any method, parameter, service, signature system, or rollout has been implemented or empirically validated.

The release plane selects computation only. It cannot admit evidence, create graph semantics, infer identity, change authority, widen purpose or audience, lower recipient assurance, choose consequence, authorize disclosure, or turn standing into a substantive assessment. Those decisions remain with their authoritative policy and lifecycle owners. The four-phase [derivation and rebuild contract](../architecture/derivation-view-and-rebuild.md) remains controlling: a release is a dependency of a `DerivationSpecification`, not a substitute for its `EligibilitySelectionSpecification`, `EligibilitySnapshotRecord`, authorization, or flow decision.

## Immutable release records

### `MethodRelease`

Each `MethodRelease` is a content-addressed or equivalently immutable signed record. It contains at least:

- a globally unambiguous release ID, canonical content digest, signature and signer/custody identity, signature scheme version, creation time, predecessor lineage, and any supersession or rollback-successor intent;
- the exact method specification and code/build artifact digests; deterministic traversal, ordering and reduction rules; numerical environment and declared tolerance; randomness contract; graph/output/explanation schema compatibility; and required producer/adapter versions;
- permitted standing mode, proposition, domain, output and consequence classes; compatible `ParameterSetVersion` schema/range; prohibited uses; safe default; expiry; and the explicit no-propagation or unavailable behavior;
- exact required validation-protocol version and artifact schema for preregistration, baseline comparison, simulation, attack envelopes, privacy/leakage, fairness/exclusion, explanation fidelity, rebuild/replay, shadow and any production stage; later `ValidationDecision` records bind the completed artifact identities/digests without editing this release;
- proposer identity/signature, intended validator, independent-review, approval and activation role constraints, and the proposer's conflicts/common-control disclosure; later role decisions each bind this exact digest, scope, time, expiry, reasons, signer and current conflict disclosure; and
- a public-manifest digest and disclosure-safe summary. Protected evaluation data may remain access-controlled, but its identity, scope, result, limitations, reviewer and expiration cannot be hidden.

### `ParameterSetVersion`

Each `ParameterSetVersion` is a separately immutable signed record. It contains its ID, content digest, signature/custody, predecessor, compatible `MethodRelease` and parameter-schema versions, and every governed value—not only values changed from a default. For each value it records the canonical parameter name, type, unit, scope, source, allowed bound, selected value or explicit unset/refusal state, interaction constraints, safe default, sensitivity expectation, and rationale. It also binds the exact anchor/seed-policy reference, uncertainty and tolerance references, environment-independent serialization, required validation-artifact schema, proposer identity/signature, intended role constraints, expiry, and public-manifest digest. Completed validation, review and approval artifacts remain separate immutable signed decisions over this exact parameter-set digest.

An omitted, unknown, duplicated, out-of-range, incompatible, ambiguously scoped, unserializable, unsigned, or signature-invalid value invalidates the whole set. There is no environment-variable, database, console, feature-flag, tenant override, administrator override, or library default outside the record that may affect a standing value. Operational resource limits may stop a run; they may not silently change mathematical meaning or return a partial value as complete. The governed parameter families and their types belong to `knowledge/trust/standing-parameter-registry.md`; this card governs release, not the values themselves.

A parameter scope names an authorized public proposition/domain/mode class, never a sparse subject, alias, community, tenant, application, customer, payer or operator list. Two classes may use different pairs only because their disclosed semantic and reliance contracts differ, with independent review of the separation; an actor identity, expected output or commercial relationship cannot be the hidden reason for a different value.

### Append-only lifecycle

Neither record has a mutable status field. Its effective lifecycle is derived from separately immutable signed lifecycle decisions referencing the exact content digest. A `ValidationDecision` lists every expected artifact and its exact identity/digest, environment, result, gaps and expiry; an `IndependentReviewDecision` references that complete validation decision; and every later decision references the whole predecessor decision chain:

`draft → validation-candidate → independently-reviewed → approved → scheduled → active → suspended or superseded → retired`.

A draft is still immutable: any edit creates a new draft ID and invalidates decisions tied to the predecessor digest. `validation-candidate` freezes the protocol, artifacts expected and preregistration before result inspection. `independently-reviewed` means only that the named review completed with its recorded disposition; it is not approval. `approved` authorizes only the stated scope and expiry. `scheduled` binds an activation plan and rollback successor. `active` follows a successful activation decision. `suspended` forbids new ordinary use and may require quarantine or invalidation. `superseded` preserves history while another signed pair becomes current. `retired` permanently forbids new ordinary activation; retirement is not deletion and does not erase retained historical lineage. Rejection, withdrawal, cancelled scheduling and expiry are separately signed terminal or suspending decisions with reasons; they cannot be skipped, interpreted as approval or silently removed from candidate accounting.

There are no reverse transitions. Correction, renewal, rollback, reapproval, or return to an earlier algorithm always creates new record and decision identities with predecessor/supersession links. A retired or suspended ID cannot be made active again.

## Pairing and activation at a run boundary

One immutable signed `ActivationDecision` maps an exact deployment scope and activation epoch to exactly one compatible `MethodRelease`/`ParameterSetVersion` pair. It records the approved scope, expected predecessor epoch/pair, effective run-boundary rule, rollout cell, activation and expiry times, instance-compatibility floor, required validation/review decisions, public-manifest digest, kill behavior, prevalidated rollback successor, and authorizing/attesting identities. Atomic compare-and-set or an equivalently demonstrated singular transition prevents two current pairs for one scope. This contract does not assume a global transaction across unrelated scopes.

At admission of a new Phase-3 derivation, the runtime resolves and verifies the current activation epoch once, then seals the pair IDs and digests into the new `DerivationSpecification`. The run record repeats the requested and actually loaded pair, activation epoch, instance/build identity, and verification result. An admitted run never changes pair mid-run, even if a later activation, rollback, suspension, or kill action occurs. A queued item that lacks a sealed pair is not a run and resolves the then-current pair at admission; a queued item with an expired, suspended, incompatible, or superseded pair is refused or reauthorized through an entirely new four-phase chain.

An ordinary supersession may let an already executing predecessor run finish only when the activation decision predeclares a bounded drain and publication compatibility. A safety suspension immediately fences new admission and publication; in-flight work is cancelled where safe or recorded and quarantined, never switched to the successor mid-run. Publication still revalidates current source, policy, assurance, invalidation, release and kill state. Completion alone creates no publication right. A signed activation lease or equivalent expiry makes loss of the release plane fail closed: an instance that cannot establish current epoch and bounded clock validity cannot admit or publish work.

### Multiple instances and stale configuration

Before accepting a run, every instance proves that it loaded and signature-verified the exact current activation epoch, method artifact, complete parameter set and compatibility contract. Requests and durable work carry the expected epoch and pair digests. Instance disagreement, unknown epoch, stale watcher, missing artifact, expired signature/custody, incompatible binary, partial parameter load, unreachable release plane, or inability to attest the exact pair returns `method-unavailable` and prevents publication. It never falls back to a local default, last-known positive value, mixed-version quorum, or whichever instance answers first.

A rollout cell advances only after all instances eligible to serve it attest the same pair or are removed from admission. Cross-instance comparisons and run records expose mismatches without person-level output. If exact consistency cannot be established, the affected cell is disabled or no-propagation. Historical caches cannot cure stale configuration.

## Progressive exposure without discriminatory experimentation

Promotion follows `offline simulation → isolated shadow → canary → bounded cohort → broader activation`. Every stage binds one exact pair, protocol, time or sample-sufficiency rule, maximum exposure, observability coverage, success ceilings, halt rules and decision owner. Passing a stage permits consideration of the next stage; silence, missing telemetry, or completion of a schedule is not a pass.

- **Simulation** uses only separately authorized historical/synthetic/scenario data, produces no person-level external effect, and compares the no-propagation/direct-only baselines under the [propagation falsification protocol](../trust/propagation-falsification-protocol.md).
- **Shadow** runs the candidate against an independently authorized immutable snapshot, keeps outputs quarantined from users and recipient decisions, prevents candidate values from changing selection or treatment, and compares semantic, attack, privacy, fairness, explanation and rebuild behavior.
- **Canary** exposes only the minimum approved live surface and preserves a simultaneously available no-propagation/refusal path. A canary cannot be the first place authorization, invariant, leakage, explanation, rollback or telemetry behavior is tested.
- **Cohort rollout** uses a precommitted, auditable, purpose-relevant and statistically defensible assignment. It may use infrastructure failure domains or unbiased random assignment within an already authorized class. It may not target or exclude a person, alias, community, tenant, application, protected class, graph position, expected score, favorable outcome, complaint, payment, or relationship to an operator. Cohort assignment is accountability metadata and cannot enter computation.

Internal experimentation never changes a person's eligibility, standing, ranking, evidence, recipient treatment, opportunity, explanation or remedy. If a bounded production comparison could materially change treatment, it requires the full decision and consequence authority for every affected arm; absent that authority, only shadow comparison is permitted. Common standing must remain system-common for every authorized viewer and cannot be A/B personalized.

## Suspension, automatic safe action, and rollback successors

Every activation predeclares automatic and manual triggers for: signature/artifact/configuration mismatch; constitutional or policy invariant failure; stale or missing selection, assurance or invalidation state; unexplained incremental/rebuild or cross-instance divergence; required telemetry loss; privacy/leakage, fairness, attack-envelope, residual-influence, explanation or calibration breach; unsafe availability behavior; incident declaration; or expiry of validation, approval or independent review. Each trigger maps to one conservative action: quarantine publication, stop new runs, narrow to an already approved subset, activate a prevalidated no-propagation pair, or return unavailable. No automatic action may search for a more favorable parameter.

A fail-closed action applies at two boundaries: it immediately fences admission and publication, and it aborts or quarantines any in-flight result at its next safe checkpoint. It does not mutate an in-flight run. If the control plane or trigger evaluation is unavailable, consequential propagation is disabled.

Rollback is forward history, not restoration of mutable state. A rollback creates a new signed `MethodRelease`, `ParameterSetVersion`, lifecycle decisions and `ActivationDecision` linked to the failed pair and to the exact earlier artifacts chosen as its basis. The successor receives new approvals and current validation; a prepared rollback successor may be approved before rollout. Its ex-ante dual approval includes the exact automatic trigger mapping and scope, so an automatic rollback controller may execute only that preauthorized successor and emit a new signed activation receipt; it has no discretion to select or tune another pair. If no current prevalidated successor exists, emergency authority disables propagation first and ordinary validation governs the later successor. A prior ID is never reactivated, and a rollback cannot resurrect expired authority, erased evidence, revoked grants, obsolete mappings, unsafe outputs or a superseded participation epoch.

## Narrowing-only kill switch

The kill switch is a separately signed, durable, dual-controlled `EmergencyRestriction` over an activation scope. It may stop admission/publication, disable propagation, force no-propagation or unavailable, remove output/mode/domain classes, reduce an already authorized audience, or shorten expiry. It may target a compromised infrastructure/application/tenant surface only to contain evidenced harm, with a safe noninferential reason, expiry, notice where safe, appeal and independent retrospective review.

It cannot add evidence or edges; change graph semantics; add anchors or seeds; raise influence; lower uncertainty or safety ceilings; enable a mode, purpose, recipient, audience, domain, proposition, comparison or consequence class; disclose more; restore an expired/revoked authority; create a favorable exception; or treat a restriction as adverse evidence. When a proposed numerical change is not proven monotone-narrowing under the approved semantics, the only kill action is disable/no-propagation/unavailable. Emergency initiation may fence immediately, but future work receives a new run-boundary activation/restriction epoch and no running computation changes version in place.

## Caches, projections, replay, and explanations

Every cache, index, graph generation, result, projection and explanation key includes the exact pair and activation epoch in addition to the existing four-phase dependency identities. Activation, suspension, kill, supersession, retirement or withdrawal creates an invalidation obligation. Serving layers must expose `stale`, `invalidated`, `quarantined`, `rebuilding` or `unavailable`; they cannot relabel an old value current, combine results across pairs, or let cache survival defeat a kill action.

A successor release creates a new four-phase chain and new derived generation. Old results and projections retain their original pair, state and audit lineage. Current-facing projections are invalidated or refreshed according to dependency and notice policy; a harmful or authorization-relevant change also triggers minimized recipient correction, stop-use or invalidation notices. Full rebuild remains the correctness oracle.

Historical replay uses the exact historical selection/snapshot/specification, method, parameters, environment and retained artifacts. It reproduces history or returns `unavailable-source`/`unavailable-artifact`; it does not reactivate the release, assert current eligibility, bypass a kill switch for publication, or substitute a newer parameter set. Safety-sensitive replay stays isolated and nonpublishable unless separately authorized.

Every explanation names the standing mode, exact method/parameter IDs and public-manifest version, run/snapshot time, activation or restriction state, applicable rollout cell, limitations, uncertainty and permitted use. The same system-common run has the same method explanation for all authorized viewers. If the minimum faithful explanation cannot be produced, the dependent conclusion is unavailable; an operator may not hide a targeted override behind generic method prose.

## Required evidence and release blockers

Conceptual release readiness requires complete signed-record fixtures, lifecycle and role decisions, compatibility tests, deterministic serialization, cross-instance stale-config tests, run-boundary and in-flight suspension tests, progressive-stage protocols, kill/rollback rehearsals, cache/projection invalidation and notice tests, historical replay fixtures, public manifests, and evidence that no hidden override path affects standing. Production validation would additionally require observations on the released architecture at representative scale and failure conditions. No such production evidence is claimed here.

Release is blocked by a mutable or unsigned record; incomplete parameters; missing exact validation artifact; a mid-run change; mixed or stale instance state; fail-open control-plane loss; person/tenant/application-targeted favorable treatment; Common personalization; a production experiment with unauthorized person-level effects; an unbounded cohort; missing rollback successor or safe disable; a rollback that reactivates an old ID or rewrites history; a kill action capable of widening authority; a cache/projection that survives invalidation as current; replay presented as current; an unexplained output; expired review; or any secret result-affecting administrator action.

## Technology-selection boundary

This contract selects immutable record, lifecycle, activation, isolation, rollback, invalidation and safe-failure semantics. It does not select a registry, signer, deployment controller, feature-flag service, consensus protocol, database, queue, cache, simulator, telemetry vendor, numerical values, or production topology.
