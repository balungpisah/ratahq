---
type: Policy
title: Visibility and derivation authority
description: Admission, storage, computation, disclosure, and explanation are separate permissions so a global graph cannot leak hidden adverse material.
tags:
  - trust
  - authorization
  - privacy
status: stable
---

# Visibility and derivation authority

A claim can be validly stored yet ineligible for a computation, eligible for a computation yet unavailable to one recipient, or disclosable for one purpose but not another. RataHQ therefore separates five permissions:

1. **admission authority** — may this material enter the ledger;
2. **retention authority** — may RataHQ continue to hold it;
3. **derivation authority** — may it affect this named graph view and output;
4. **disclosure authority** — may its content or a faithful summary reach this recipient; and
5. **explanation authority** — what basis and lineage may the recipient inspect.

No permission implies another. Authentication grants none automatically.

## Material classes

### Subject-controlled private material

Private claims and evidence associated with a passport affect a recipient projection only when the person authorizes the relevant class, purpose, and recipient. Undisclosed material must never lower, raise, qualify, or otherwise affect the delivered result in a way that reveals, counts, characterizes, or hints at its existence.

### Independently governed assertions

A community, institution, witness, or other claimant may have independent authority over its own assertion. The subject cannot rewrite it, but independence does not create unlimited computation or disclosure rights. Consequential use requires a declared legitimate basis, notice where safe and lawful, scope, proportionality, lifecycle, contest, and recipient-purpose compatibility. A secret adverse assertion cannot become a portable penalty merely because its source authenticated it.

### Recipient-private direct experience

A recipient may use its own relevant direct experience in its relative-trust projection under the declared purpose. That evidence remains recipient-scoped unless the recipient has separate authority to issue a portable assertion and the subject receives applicable due process. It does not silently enter system-wide standing.

### Public governance material

Vocabulary relations, mapping decisions, anchor policies, and method manifests are public by default because they define constitutional effects. Necessary safety redactions must preserve enough accountable rationale and review for the policy not to become secret power.

## Protected-input rule

If a material input cannot be explained to the affected person or recipient at the depth required for consequential use, RataHQ must exclude it, narrow the output, or return unavailable unless a separately governed safety or legal process authorizes restricted use and remedy. “The algorithm used private evidence” is not adequate explanation.

Unresolved negative or cautionary assertions do not enter a positive-only Markov walk as arbitrary negative mass. Their propagation semantics remain unselected. They may constrain sufficiency, trigger proportionate review, or appear as scoped contested claims only when derivation and disclosure authority permit. Suspicion never becomes a hidden numerical penalty.

## Manifest and audit

Every projection manifest records material classes included, their authorization basis, exclusions by reason class, inaccessible proof, and whether the output is reproducible for an authorized auditor. The recipient learns only authorized aggregate exclusion reasons; it never receives an omission signal about subject-controlled hidden content.

This policy reconciles [person-controlled disclosure](../passport/person-controlled-disclosure.md) with a [global typed graph](typed-trust-graph.md). It also prevents anchor or recipient power from bypassing [due process](../evidence/dispute-due-process.md).
