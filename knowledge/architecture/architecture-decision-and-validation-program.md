---
type: Decision Record
title: Architecture decision and validation program
description: Architecture choices advance through bounded packets, competing candidates, falsifiable thin slices, reversible commitments, expiry, and explicit acceptance or rejection.
tags:
  - architecture
  - decision-making
  - validation
  - reversibility
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Architecture decision and validation program

RataHQ conceptually selects the provenance-first, policy-enforced, rebuildable-derived-views path recorded in [reference architecture research](../prior-art/reference-architecture-research.md). This card defines how a later architecture choice can earn, lose, or outlive that status. It **does not authorize implementation** now, does not select a technology, and does not convert conceptual evidence into production readiness.

## Decision classes

Every proposed architecture change is classified before evaluation:

| Class | Example | Minimum evidence posture |
| --- | --- | --- |
| Constitutional or semantic | Change to authority, cardinality, permission, Common, reliance, lifecycle, or safe-refusal meaning | Existing legitimate decision authority, affected-party analysis, contradiction review, and no implementation until the normative change is separately accepted. Architecture cannot decide this class by benchmark. |
| Logical architecture | Module ownership, authoritative/derived boundary, interface, failure behavior, transaction or consistency contract | Decision packet, at least two candidates including status quo/no-change, invariant model, stress scenarios, reversibility plan, and concept acceptance. |
| Mechanism | Rebuild algorithm, information-flow enforcement method, projection scheme, explanation method | Candidate comparison, model or thin-slice prototype, adversarial tests, limitation ledger, replacement seam, and bounded acceptance. |
| Physical topology or technology | Language, store, graph engine, queue, cloud, process boundary, cryptographic suite | Representative workload, whole-path benchmark/fault/security/operations evidence, lifecycle cost, migration and rollback. Deferred until workload and team facts exist. |
| Experimental trust method | Propagation, influence bound, scoring or rating form | Disabled by default; requires the existing falsification protocol, no-propagation baseline, independent outcomes, privacy/exclusion/manipulation gates, and explicit separate activation authority. |

A proposal cannot lower its evidence obligation by calling a semantic change an implementation detail. A mechanism cannot amend authority, create a fifth trust output, weaken cardinality, or turn a safe refusal into a score.

## Decision packet

Each evaluation begins with one immutable, reviewable **Decision packet** supplied unchanged to every candidate evaluator. It records:

1. **Question and owner:** one mechanism-level question, accountable proposer, constituted decision authority, independent reviewer, affected parties, and conflicts.
2. **Existing contract:** exact authoritative owners, identity cardinality, tenant/application scope, five permission classes, bounded reliance proposition, Common restrictions, four trust outputs, lifecycle transitions, recipient duties, and typed refusal behavior that cannot be changed by the proposal.
3. **Success and rejection:** measurable correctness, privacy, security, utility, latency, throughput, recovery, operability, accessibility, and consequence bounds; mandatory failures; and the no-change baseline.
4. **Workload and environment:** data shapes, sizes, update patterns, tenant/app counts, concurrency, freshness, regions, dependencies, deployment assumptions, team/operations capability, horizon, and cost ceiling. Unknowns remain explicitly unknown.
5. **Threat and failure model:** authority bypass, cross-tenant leakage, hidden-link inference, malicious inputs, declassification abuse, stale/partial views, rebuild divergence, restore, recipient misuse, correlation, compromise, outage, and unknown versions.
6. **Evidence plan:** model, property test, thin slice, benchmark corpus, fault injection, usability study, security/privacy review, provenance of measurements, and who can reproduce them.
7. **Reversibility budget:** data/protocol commitments, replacement seam, migration, coexistence, rollback, irreversible exposure, decommission cost, and latest safe exit point.
8. **Decision horizon:** start, evidence freeze, review date, **Expiry**, reopening triggers, and conditions under which missing evidence yields `unavailable` rather than deadline-driven approval.

No candidate may secretly receive richer requirements, datasets, Common-derived labels, or stopping information. A material/high-consequence derivation also satisfies [Common independence and design-selection lineage](../trust/common-independence-and-design-lineage.md) from before candidate generation through approval.

## Candidate comparison

The **Candidate comparison** includes at least the selected path, a materially different plausible path, and no change/no feature. Each candidate receives the same packet and is scored with raw evidence rather than preference-adjusted totals.

| Dimension | Required comparison |
| --- | --- |
| Contract fit | Which authoritative owner, semantic identifier, cardinality, permission, lifecycle, reliance, Common, and refusal invariants it preserves or cannot preserve. |
| Correctness | Deterministic model, authoritative source/revision, transaction and consistency behavior, replay, full rebuild, incremental equivalence if offered, and unknown-version handling. |
| Security and privacy | Least privilege, tenant/application isolation, protected-input noninterference, declassification/endorsement, correlation, recipient duties, audit minimization, restore, and human-disclosure limit. |
| Utility and explanation | Exact supported proposition/output, uncertainty, no-feature baseline, representative-user comprehension, and safe inability to answer. |
| Reliability and operations | Partial failure, backpressure, cancellation, timeout, retries, duplicate/reordered events, dependency outage, backup/restore, observability, incident response, and recovery ownership. |
| Performance and cost | Equivalent environment, corpus, concurrency, percentiles, resource use, correctness checks, variance, growth model, lifecycle cost, and capacity cliffs. |
| Reversibility | Data gravity, protocol coupling, key/profile retirement, dual-read/write risk, migration validation, rollback, decommission, and irreversible disclosed information. |
| Evidence strength | Source text, model, synthetic test, prototype, representative test, production observation, independent replication, limitations, and date/version. |

Scores cannot compensate for a violated hard invariant. A faster candidate that permits cross-tenant leakage, inference write-back, unauthorized disclosure, non-rebuildable truth, or universal rank is rejected rather than averaged into acceptance. Familiarity, novelty, citation count, vendor claims, benchmark headlines, or available budget are contextual evidence, not automatic winners.

## Thin-slice model and prototype evidence

A **Thin-slice** is the smallest reversible model or prototype that crosses the decision's load-bearing seam and can be discarded. It is an experiment, not an embryonic production deployment. Use a state model before executable code when the uncertainty is semantic or temporal.

For this selected path, the first candidate thin slices are:

1. **Authority-before-computation model:** enumerate states in which actor, tenant/application, subject, purpose, recipient, proposition, consequence, permission class, source/lifecycle revisions, and assurance are known or unknown. Prove preliminary reads remain inside the fixed control-metadata bootstrap and every incomplete or conflicting ordinary state ends in a typed refusal before substantive/product protected reads.
2. **Authoritative/derived dependency model:** represent singular owners, accepted claim/lifecycle transitions, manifests, graph/projection versions, invalidations, and forbidden reverse writes. Exercise correction, dispute, revocation, erasure, source loss, exit, policy change, and method withdrawal.
3. **Rebuild oracle prototype:** from one frozen synthetic authorized source watermark and pinned artifacts, perform two independent full rebuilds and compare canonical semantic output; then compare an incremental result. Inject missing, duplicated, reordered, stale, and unknown-commit inputs and require quarantine or unavailability.
4. **Information-flow counterfactual harness:** run paired executions differing only in an unauthorized protected claim, hidden identity link, another tenant, Restricted-process record, or recipient-private root. Compare value, eligibility, availability, explanation, error, timing class, refresh, count, and downstream action.
5. **Projection/disclosure adapter comparison:** render one authorized package through the non-specialized baseline and a candidate selective-disclosure adapter. Verify identical authorization/minimization/lifecycle semantics, bounded proof claims, correlation inventory, unknown-profile refusal, and adapter replacement.
6. **Contextual explanation study artifact:** for representative subject, recipient, operator, and reviewer roles, trace every statement to authorized lineage and test objective comprehension, limitations, uncertainty, protected-detail noninterference, contest, and safe refusal.

Propagation, rating, a graph database, microservices, blockchain, or a second production language is not part of these first slices. Their existence would test a different decision and requires a separate packet.

## Evidence record

Every run preserves packet version; candidate and implementation artifact; exact source, schema, policy, method, mapping, anchor, code, parameter, randomness, and environment versions; dataset provenance; fixtures; command or procedure; raw results; failed runs; exclusions; reviewer; conflicts; limitations; and integrity digest where appropriate. A summary cannot replace raw reproducible evidence.

Synthetic evidence proves only the property exercised under the synthetic model. A passing model does not prove implementation, a prototype does not prove operations, a benchmark does not prove security, a usability study does not prove policy legitimacy, and source authenticity does not prove claim truth. Unknown or erased prerequisites remain visible rather than reconstructed from audit digests.

## Reversibility

**Reversibility** is an acceptance dimension and an operating obligation:

- Authoritative identifiers and owners stay stable while graph, index, projection, explanation, cryptographic, and method implementations remain replaceable.
- A candidate declares every durable schema, protocol, key, identifier, external dependency, disclosure, and operational skill it would introduce; “behind an interface” is insufficient when state or recipients are already coupled.
- Migration has a source of truth, dual-operation bound, comparison oracle, failure disposition, rollback point, and decommission test. Dual write never creates two authorities.
- Rollback restores a previously accepted authoritative path and rebuilds surviving derivatives from current governed state; it never resurrects revoked, erased, expired, exited, or forbidden state.
- Already delivered intelligible information is irreversible. Reversibility therefore includes minimization, notice, restriction, recipient controls, remedy, and honest residual exposure rather than a claim of technical recall.
- The easiest safe first commitment wins when evidence is otherwise equivalent. An irreversible choice needs proportionally stronger evidence and authority.

## Acceptance

**Acceptance** requires all applicable conditions, not an aggregate score:

1. The Decision packet is complete enough that material unknowns are bounded or explicitly make the candidate unavailable.
2. The candidate preserves every fixed RataHQ invariant and one singular authoritative owner per governed state class.
3. Required architecture stress scenarios pass with the stated observable outcomes and no forbidden shortcut.
4. Thin-slice evidence meets preregistered correctness, privacy, security, utility, recovery, explanation, and performance thresholds for the packet's scope.
5. Full deterministic rebuild is reproducible and is the correctness oracle; incremental behavior, if present, agrees or is quarantined.
6. Failure, unknown, partial, stale, conflict, and unsupported states return faithful typed outcomes without hidden-input leakage or stigma.
7. An independent reviewer can reproduce material evidence and finds no unrecorded Common exposure, candidate asymmetry, metric invention, paper laundering, or unresolved conflict.
8. Reversibility, migration, rollback, decommission, ownership, expiry, and review triggers are credible for the accepted scope.

Acceptance is versioned and narrow: it names exact question, candidate, environment, workload envelope, consequence classes, dependencies, evidence, limitations, authority, date, and expiry. “Conceptually selected” accepts a logical contract only. It does not authorize implementation, deployment, data migration, production use, propagation, rating, or consequential reliance.

## Rejection, deferral, and unavailability

**Rejection** is mandatory when a candidate violates a fixed invariant; makes a graph/projection/credential/audit record authoritative; computes before purpose and recipient; widens authority; fuses trust outputs; depends on protected inputs without permission; cannot rebuild; hides stale or partial state; enables universal rank; silently changes lifecycle meaning; cannot provide required remedy; or invents evidence.

**Deferral** applies when candidates remain plausible but the workload, team, jurisdiction, representative users, mechanism, or measurement is too uncertain to distinguish them. Deferral keeps the current contract and does not create provisional production authority.

**Unavailable** is the run outcome when a required authority, source, policy, lifecycle revision, dataset provenance, environment, independence lineage, reviewer, safety bound, or comparison cannot be established. Missing evidence is not negative evidence about a subject and is never repaired by a favorable default.

A rejected candidate may return only under a new versioned packet that identifies the changed evidence or contract. Repeatedly tuning thresholds after observed failures without preregistration is not a new candidate; it invalidates the comparison.

## Expiry and review

Every accepted decision has an **Expiry** date or bounded review interval. It expires earlier on:

- a change to the governing semantic, authority, identity, tenant/application, lifecycle, reliance, Common, disclosure, explanation, or recipient contract;
- workload or data-shape movement outside the tested envelope;
- new consequence class, tenant model, region, recipient type, application boundary, or protected-data class;
- source, policy, schema, mapping, anchor, method, crypto profile, runtime, or dependency retirement or incompatibility;
- rebuild divergence, tenant-isolation failure, hidden-input leak, unauthorized flow, restore failure, material incident, recipient breach, or unresolved audit gap;
- evidence that candidate selection, tuning, validation, or approval was Common-exposed or otherwise conflicted;
- inability to reproduce evidence, loss of owner/reviewer capacity, material lifecycle-cost change, or credible contradicting field evidence; or
- new prior art or official security guidance that changes the threat or feasibility boundary.

Expiry changes the decision to `review-required`, `suspended`, or `unavailable` for the affected scope. It does not erase the historical record. Continued use requires fresh authority and evidence; sunk cost, past acceptance, or current availability is not renewal.

## Four review passes

Before conceptual acceptance, four independent passes read the complete packet and evidence from different failure angles:

1. **Semantic and authority pass:** cardinality, owners, permission classes, purpose/recipient/reliance ordering, Common, four outputs, lifecycle, refusal, and forbidden reverse flow.
2. **Privacy and adversarial pass:** tenant/application noninterference, hidden links, correlation, declassification, malicious methods, recipient misuse, audit minimization, and uncontrolled human disclosure.
3. **State, recovery, and operations pass:** consistency claims, stale/partial state, event order, full rebuild, restore, erasure, unknown commits/versions, dependency outage, observability, rollback, and decommission.
4. **Evidence and language pass:** exact source/read level, no invented metric or production claim, source-supported versus synthesis versus intuition, reproducibility, representative limits, acceptance scope, expiry, and absence of incomplete-marker language.

Any pass may reopen a decision. Passing all four means the documented conceptual choice is coherent enough to enter the next separately authorized phase; it is not proof that a future implementation works.

## Architecture placement

The current path is elaborated by [architecture principles](architecture-principles.md), [authority, state, and computation planes](authority-state-and-computation-planes.md), the [module interface catalog](module-interface-catalog.md), [information-flow enforcement](information-flow-and-disclosure-enforcement.md), [projection and selective disclosure](projection-and-selective-disclosure.md), and the [contextual explanation contract](contextual-explanation-contract.md). The [architecture stress scenarios](../trust/architecture-stress-scenarios.md) are the shared conceptual attack suite. None of these logical seams implies a microservice, database, cloud, blockchain, language, repository, team, or deployment boundary.
