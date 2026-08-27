---
type: Decision Register
title: Inheritance register
description: The register classifies Grid and Raya ideas as inherited, reopened, deferred, or rejected while leaving architecture and implementation language unselected.
tags:
  - prior-art
  - decisions
  - open-questions
  - architecture
status: draft
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: reasoned
---

# Inheritance register

This register prevents two opposite errors: losing hard-won consumer lessons and treating an early implementation as the specification. An **inherit** decision adopts a property or law, not necessarily its old mechanism. **Reopen** retains the problem but requires a new decision. **Defer** records an implementation lesson for architecture or delivery work. **Reject** names a legacy conclusion RataHQ will not carry forward.

| Topic | Classification | Decision and boundary |
| --- | --- | --- |
| Signals and evidence kinds | **Inherit** the separation; **reopen** the exact taxonomy | Observations, testimony, app-witnessed activity, institution-issued achievement, reviewed outcomes, and interpretations must not collapse into one undifferentiated signal. Grid's old record kinds are prior art, not the final RataHQ schema. |
| Truthful public contract | **Inherit** contract authority; **defer** representation | A supported shape, constraint, authority combination, lifecycle rule, and refusal must be discoverable from the public contract rather than source code. OpenAPI, schemas, and generated clients remain mechanism choices. |
| One public vocabulary | **Inherit** semantic consistency | One public concept has one canonical name and meaning across documentation, interfaces, tools, and logs. Serialization style is deferred, but divergent aliases may not conceal divergent behavior. |
| Self-signals | **Reopen** the policy; **reject** automatic standing inflation | A self-declaration is useful for intent and context but cannot independently increase an evidence rating. Whether particular actor-equals-subject writes are refused or admitted as explicitly typed self-declarations remains open. |
| Standing | **Inherit** derivation; **reopen** the model | Consequential standing or ratings are derived from inspectable evidence at read or projection time, not directly self-awarded as mutable fact. Domains, rungs, weights, projections, and update rules remain open. |
| System-wide trust graph | **Inherit** the portability aim; **reopen** graph and computation | RataHQ needs one global substrate within the same system so trust can cross application and community boundaries. Global graph reach does not authorize one universal score; typed contextual projections remain mandatory. |
| Markov propagation | **Reopen** as a testable hypothesis | Restartable typed walks may derive network standing and recipient-relative trust, but seeds, transitions, attenuation, influence bounds, signed behavior, and validation remain unselected. |
| ESCO and domain packs | **Inherit** semantic containment; **reopen** pack governance | Grid's ESCO-first/ISCO-08 approach protects against surgeon-to-software-engineer leakage. RataHQ retains ESCO as an occupational vocabulary pack while requiring additional packs and versioned cross-vocabulary mappings. |
| Trust anchors | **Inherit** explicit roots; **reopen** constitutional governance | A propagation system needs pretrust or recipient roots. Allocation, diversity, domain scope, change, capture monitoring, and contest cannot remain hidden parameters. |
| Portable-to-direct transition | **Inherit** cold-start intent; **reopen** update policy | Borrowed community trust helps a relationship begin and should yield to sufficient relevant direct experience. The update function and evidence threshold require simulation and field validation. |
| Capture and interpretation split | **Inherit** the responsibility boundary; **reopen** placement | Sources capture the least interpretive human or system facts practical; RataHQ preserves them and computes attributable interpretations without making consumers pre-calculate standing. Service boundaries and read-time versus cached computation remain open. |
| Closed rung ladder | **Reject** as a universal rule; **reopen** bounded ladders | A single person-wide ladder, especially one where only the top rung matters, cannot represent the whole person. Purpose-specific, transparent ratings or ladders may still be evaluated. Ratings are permitted, but no whole-person or universal score is allowed, whether opaque or transparent. |
| Append-only history | **Inherit** provenance preservation; **reopen** storage | Accepted assertions and lifecycle events must remain auditable rather than being silently rewritten. This does not mean “sealed forever”: correction, supersession, contest, consent withdrawal, and authority change require explicit semantics. Event sourcing or an append-only database is not selected. |
| Identity, authority, and consent | **Inherit** explicit boundaries; **reopen** mechanisms | Actor, subject, claimant, source, authority scope, audience, purpose, and consent must remain distinguishable. Identity proofing, keys, app-user binding, delegation, recovery, revocation, and consent ceremonies remain unresolved. |
| Canonical signing | **Inherit** exact committed meaning; **defer** protocol | If a claim is signed, the signer and verifier must be able to determine the exact meaning authenticated and stored. Canonical byte encoding, challenge/nonce shape, signature suite, and whether two round trips are necessary belong to later architecture. |
| Idempotent retry | **Inherit** convergence; **reopen** mechanism | Repeating the same logical submission after an ambiguous outcome must not create a duplicate or contradictory result, and must recover the prior outcome where possible. Byte identity and durable receipt lookup are strong prior art, but idempotency keys, canonical requests, storage, and retention remain open. |
| Stable refusals | **Inherit** machine-readable stability; **reopen** taxonomy | Expected refusals must support honest consumer state machines and must not masquerade as internal failures. Shape errors should be actionable; policy opacity must be deliberate and documented; authorized diagnostics need the internal cause. Exact codes, batching, transport, and disclosure rules remain open. |
| Honesty and correlation gaps | **Inherit** inspectability across success and failure | Public behavior, prerequisites, request identity, credential state, and the true operator-visible failure cause must remain correlatable. Endpoint exposure, request-ID format, logs, and observability stack remain open. |
| Deterministic fixtures and stranger journey | **Defer** as a mandatory delivery property | Architecture must later provide reproducible fixtures, executable supported combinations, self-diagnosing credentials, and a short clean-environment path that does not depend on source-only knowledge. No fixture implementation is selected now. |
| Correction, projection, and rotation hinges | **Inherit** the need; **reopen** ceremonies | Durable evidence must declare correction and contest semantics; summaries need scoped projections; long-lived authority and operational state need rotation and activation paths. The concrete ceremonies are future design work. |
| Grid API, CLI, schema, ledger, and origin-inventory design | **Reject** as normative specification | Their behavior remains evidence and prior art. RataHQ is free to reuse a mechanism only after evaluating it against current laws and consumer needs. |

## Language and architecture status

No language is selected now. Rust is the strongest production candidate in this lineage because it can support explicit types, predictable performance, and robust service tooling. Clojure may express the conceptual model and its evolving rules more clearly. Using two languages would add boundary design, duplicated tooling, operational load, and contributor complexity; that cost must be justified by measured benefit rather than taste.

Concept and architecture come before the stack. The evidence semantics, lifecycle laws, privacy and consent boundaries, consumer contract, threat model, and correction duties must first be clear enough to evaluate an implementation. Therefore language choice is deferred, the Rust and Clojure observations are hypotheses to test, and neither is the RataHQ specification.

## Decision discipline

Reopened questions must be answered with the [founding laws](../vision/founding-laws.md), [authority and claims](../evidence/authority-and-claims.md), and actual consumer journeys in view. Deferred items remain required lessons: “deferred” means the implementation decision belongs later, not that the requirement may disappear.
