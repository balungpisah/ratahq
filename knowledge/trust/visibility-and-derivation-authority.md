---
type: Policy
title: Visibility and derivation authority
description: Admission, storage, computation, disclosure, and explanation are separate permissions so a global graph cannot leak hidden adverse material.
tags:
  - trust
  - authorization
  - privacy
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Visibility and derivation authority

A claim can be validly stored yet ineligible for a computation, eligible for a computation yet unavailable to one recipient, or disclosable for one purpose but not another. RataHQ therefore separates five permissions:

1. **admission authority** — may this material enter the ledger;
2. **retention authority** — may RataHQ continue to hold it;
3. **derivation authority** — may it affect this named graph view and output;
4. **disclosure authority** — may its content or a faithful summary reach this recipient; and
5. **explanation authority** — what basis and lineage may the recipient inspect.

No permission implies another. Authentication grants none automatically.

## Decision rights and precedence

> **2026-12-23.** Once a person agrees to share, the product that sent a fact cannot stop it from counting in the shared opinion. The product may still refuse to disclose the fact itself. Safety reports never travel. See [person control decisions](../passport/person-control-decisions-2026-12-23.md). Decided, not built.

For every material class, the projection manifest names the proposer, required authorizer, veto or refusal holder, accountable operator, independent reviewer, notice recipient, contest or appeal body, any emergency override, and the terminal refusal state. The following matrix fixes the privacy boundary without selecting an administrative or technical mechanism:

| Permission | Ordinary decision right | Conflict and terminal state |
| --- | --- | --- |
| **Admission** | A claimant or source proposes; RataHQ policy authority admits only within the claimant's scope. | Admission is refused when authority, attribution, purpose, or minimum safety is unsupported. Admission never authorizes another permission. |
| **Retention** | The accountable data controller identifies a continuing basis and review date. The subject authorizes ordinary retention of subject-controlled private material; independent material needs its own lawful and legitimate basis. | Erasure or restriction rights, source duties, law, and third-party safety are reconciled narrowly. If no continuing basis survives, erase or minimally tombstone. |
| **Derivation** | The named computation authority proposes a purpose and input universe. The subject authorizes private material; independently governed material requires an applicable public or other legitimate basis. | Any missing required authorization excludes the input. A conflict does not silently become a narrower score or confidence change. |
| **Disclosure** | The subject controls their private material. The independent claimant controls only what its own mandate permits, while law and affected-third-party rights may further restrict release. | The most restrictive applicable prohibition prevails. An input whose existence is not authorized for the observer is excluded with no outward effect. If an already visible input cannot support the disclosure needed for its consequential claim, refuse that claim rather than imply consent. |
| **Explanation** | The interpreting authority states the reasoning; affected-person and recipient due-process needs set the minimum useful depth, while source and third-party rights bound detail. | An unobservable protected input is excluded with no outward effect. If an input whose existence is already authorized cannot meet the minimum explanation, exclude it or refuse the dependent conclusion unless the Restricted process applies. |

Claim authority, data-control rights, public-law basis, interpreting authority, RataHQ policy authority, and recipient reliance authority remain distinct. A recipient decides whether to rely but cannot authorize RataHQ's use; a claimant can author its assertion but cannot grant unrelated derivation or disclosure; RataHQ can enforce its policy but cannot manufacture a source mandate. Unresolved conflicts terminate in exclusion, restriction, or refusal. No operator may infer permission from silence or use an emergency label outside the exception below.

## Material classes

### Subject-controlled private material

Private claims and evidence associated with a passport affect a recipient projection only when the person authorizes the relevant class, purpose, and recipient. They never affect Common standing. Undisclosed material must never lower, raise, qualify, or otherwise affect the delivered result in a way that reveals, counts, characterizes, or hints at its existence.

### Independently governed assertions

A community, institution, witness, or other claimant may have independent authority over its own assertion. The subject cannot rewrite it, but independence does not create unlimited computation or disclosure rights. Consequential use requires a declared legitimate basis, notice where safe and lawful, scope, proportionality, lifecycle, contest, and recipient-purpose compatibility. A secret adverse assertion cannot become a portable penalty merely because its source authenticated it.

### Recipient-private direct experience

A recipient may use its own relevant direct experience in its relative-trust projection under the declared purpose. That evidence remains recipient-scoped unless the recipient has separate authority to issue a portable assertion and the subject receives applicable due process. It does not silently enter Common standing.

### Public governance material

Vocabulary relations, mapping decisions, anchor policies, and method manifests are public by default because they define constitutional effects. Necessary safety redactions must preserve enough accountable rationale and review for the policy not to become secret power.

## Protected-input noninterference

**Observable equivalence** holds for two runs when every fact available to an affected person or recipient is the same and the runs differ only in a protected input that is not authorized for that observer's output. **Noninterference** requires the observable result to remain indistinguishable across those runs: value, band, confidence, eligibility, availability, comparison membership, explanation and exclusion language, error form, timing class, refresh behavior, and downstream action must not reveal whether the protected input exists or what it says.

An unauthorized protected input is excluded before ordinary computation. It cannot lower, raise, narrow, qualify, delay, or make unavailable a Common standing result or Purpose-relative projection. The system applies the same visible rule to the authorized input universe without consulting hidden material. “The algorithm used private evidence,” an aggregate exclusion reason, or a changed availability state is not adequate secrecy or explanation.

### Restricted process exception

A **Restricted process** may depart from ordinary noninterference only for a specific safety or legal act, never as a standing, rating, confidence, comparison, or source-independence input. Every invocation requires all of the following:

- a published consequence threshold involving credible risk of serious harm or a specific legal obligation, plus the minimum evidence threshold for invoking it;
- authorization by a named authority independent of the claimant, recipient, routine interpreter, and operator whose decision is constrained;
- scope limited to the named act, protected parties, recipient if any, and shortest necessary period;
- safe notice to the affected person and any constrained recipient as soon as it can be given without creating the protected harm, with representation when direct evidence access is unsafe;
- a durable, inspectable semantic audit record of invocation, accessed material, decision, disclosure, reviewer, duration, and downstream action, available to an authorized independent auditor without selecting a storage or protocol mechanism;
- automatic expiry and fresh authorization for any continuation;
- contest, appeal, correction, compensation or restoration where possible, and another stated remedy when the effect cannot be reversed; and
- aggregate public accountability that is tested against singling-out and differencing risk.

The process emits only its separately labeled procedural decision, such as a time-bounded safety hold required by the authorizing basis. It never changes or annotates the common published result, never enters a later trust path, and never becomes an adverse standing penalty by proxy. Where safe notice, independent authority, audit, expiry, or remedy cannot be constituted, restricted use is unavailable and the ordinary input remains excluded.

Negative and cautionary assertions follow the ordered nonnumeric roles in [negative and conflicting signals](negative-and-conflicting-signals.md). They never enter a positive-only Markov walk as arbitrary negative mass: authorized material may exclude an ineligible edge, block or narrow the matching output, change visible uncertainty, enter a separate nonpropagating channel, or trigger proportionate review according to a predeclared rule. A future signed propagation method remains unselected and would require separate justification and preregistration. When an assertion is not authorized for the affected output, it has no outward effect outside a Restricted process. Suspicion never becomes a hidden numerical penalty.

## Manifest and audit

Every projection manifest records material classes included, their authorization basis, public rule exclusions that apply without consulting protected inputs, and whether the output is reproducible for an authorized auditor. The recipient never receives an omission signal about subject-controlled hidden content. Restricted-process records live in their separate authority and audit context, not in the projection manifest or reason trace.

This policy reconciles [person-controlled disclosure](../passport/person-controlled-disclosure.md) with a [global typed graph](typed-trust-graph.md). It also prevents anchor or recipient power from bypassing [due process](../evidence/dispute-due-process.md).
