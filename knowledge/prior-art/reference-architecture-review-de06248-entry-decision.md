---
type: PriorArt
title: Reference architecture review de06248 technology-selection entry decision
description: The passing immutable de06248 review admits technology-selection planning after two bounded repairs while keeping implementation and validation gates open.
tags:
  - prior-art
  - architecture
  - review
  - technology-selection
status: stable
normative_stability: agreed
mechanism_maturity: not_applicable
evidence_level: reasoned
---

# Reference architecture review de06248 technology-selection entry decision

The third independent cold adversarial review inspected exact clean commit `de0624890078575a28219bfa054b4ccfa01780cd` and reports **Ready for technology-selection planning with bounded nonblocking research/validation gates** with **0 Blocker, 0 Major, 2 Minor, and 3 Note**. There are no unresolved Major IDs. The complete temporary Markdown was preserved [verbatim](../references/ratahq-okf-0.2-reference-architecture-third-cold-review-de06248.md): 231 lines, SHA-256 `a0099c8e38792d7f70c3f1148fc4bb0319d946d797bb5bd95eb9f3938bb72eb7`.

This is favorable evidence that the technology-neutral reference architecture is coherent enough to compare concrete mechanisms. It is not evidence that an implementation exists, that a stack has been selected, that propagation or rating works, or that RataHQ is production-ready.

## Prior-finding audit accepted by the review

The reviewer confirmed both Majors from the `4f25c22…` re-review are structurally closed:

- `RA-MAJ-03` is closed by one Authority-owned deployment-scoped `RootRelease` history, separated semantic approval/custody/activation/operation roles, a bounded pre-`RequestContext` transition seam, exact one-use genesis cut, atomic visibility, irreversible handoff, rollback refusal, and quarantined restore.
- `RA-MAJ-04` is closed by four acyclic immutable phases: selection specification/authorization before candidate observation, realized eligibility record, derivation specification/run authorization before execution, and the resulting run record/manifest.

The reviewer also accepted the earlier steady-state bootstrap, recipient-assurance ownership, derivation record separation, audit naming, research-boundary, scenario, and evidence-tooling repairs. No rejected report is reinterpreted: both earlier `Not ready` verdicts remain historical evidence of the defects they found.

## Current finding dispositions

| Finding | Disposition | Repair or retained boundary |
| --- | --- | --- |
| `RA-MIN-07` — review evidence ignores alternative finding headings and contradictory verdict declarations | Repaired | The immutable-review checker now rejects Setext, standalone HTML, seven-or-more-hash, wrong-depth, malformed, duplicate, and unledgered `RA-` finding headings while not mistaking inline examples for headings. It requires exactly one literal finding-count line, one final verdict equal to evidence, and exactly `Unresolved Major IDs: none`. Twenty-three positive and adversarial semantic tests pass. This is a fail-closed evidence-integrity alarm, not a semantic reviewer. |
| `RA-MIN-08` — root-transition effects on established sessions are contradictory and under-bound | Repaired | Sessions and `AuthenticationFact` now carry root issuance/revalidation epochs and an exact `RootSessionCompatibilityDecision` when required. A compatible higher epoch requires recorded revalidation before use; changed route or assurance semantics require challenge or revocation; withdrawal, emergency fence, or expiry without a valid active successor revokes affected families; genesis handoff revalidates only the exact first management session and destroys every other genesis credential/session. Authentication, authorization, cache keys, restore, module ownership, AR-37, release blockers, and executable evidence obligations share this rule and one measured propagation bound. Unchanged acceptance is forbidden. |
| `RA-NOTE-09` — root/genesis and four-phase repairs close both prior Majors | Retained non-finding | The repaired ownership and phase contracts remain the selected conceptual architecture. Executable atomicity, noninterference, restore, and rebuild evidence remain later gates. |
| `RA-NOTE-10` — technology neutrality and stage semantics remain honest | Retained boundary | Thirteen logical modules do not imply thirteen services or multiple languages. One primary language remains the default; storage, queues, policy engines, identity providers, topology, and cryptography remain unselected. |
| `RA-NOTE-11` — runtime, institutional, and field evidence remains correctly open | Retained boundary | Security, privacy, performance, operational recovery, governance legitimacy, recipient enforcement, accessibility, legal sufficiency, and real edge utility require implementation, institutional, adversarial, and field evidence. |

## Entry decision

RataHQ may enter **technology-selection planning** against this reference architecture. That phase may compare candidate language/runtime, persistence, messaging, identity, policy, cryptographic, deployment, and observability mechanisms; write decision packets; and design representative thin slices and verification plans. Every choice must preserve the existing module ownership, tenant/application identity, root/genesis, four-phase derivation, policy/flow, rebuild, disclosure, and safe-refusal contracts.

This decision does not authorize implementation to begin automatically. It does not close any production-readiness checklist row, enable propagation, select a compact rating, permit consequential use, or establish real-world trust portability. A technology candidate that cannot satisfy an architecture invariant is rejected; the invariant is not silently weakened to fit the tool.

## Review recurrence

No fourth conceptual review is required for the two exact bounded repairs recorded here because they implement the reviewer’s smallest coherent corrections without moving authority, changing the four trust outputs, widening Common, selecting technology, or relaxing refusal. A new immutable review is required after any later material conceptual change to identity cardinality, authority, eligibility, derivation, disclosure, Common, propagation, rating, root/session semantics, or readiness meaning.
