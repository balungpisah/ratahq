---
type: Model
title: Trust ledger
description: The ledger is a durable history of scoped assertions and lifecycle events, not a blockchain requirement or a balance of reputation.
tags:
  - trust
  - ledger
  - provenance
status: stable
---

# Trust ledger

The **Trust ledger** records what authorized actors asserted, observed, issued, challenged, corrected, withdrew, or revoked. Its job is accountable memory and reproducible derivation. It does not decide the truth of a claim and does not store a person's standing as an authoritative balance.

## Ledger material

Material may include evidence claims, trust assertions, credentials, community decisions, identity-linkage attestations, consent and disclosure receipts, disputes, responses, corrections, supersession, revocation, expiry, vocabulary mappings, anchor-policy changes, and derivation manifests. Each entry uses the [claim envelope](../evidence/authority-and-claims.md#claim-envelope) or an equally explicit policy-event envelope.

A trust assertion minimally names:

- asserter and subject under declared identity scopes;
- relationship type and direction;
- domain or vocabulary concept and version;
- basis, observation boundary, and supporting evidence references;
- confidence or uncertainty if the asserter supplies it;
- creation time, represented period, and expiry or review need;
- audience, consent, use, and disclosure constraints;
- authority and conflicts of interest;
- lifecycle and contest state; and
- signature or integrity mechanism when one exists.

Negative or cautionary assertions require the same scoped authority and due process as favorable ones. Silence is not a negative edge. “Trust” cannot be granted without saying trust for what.

## Durable does not mean immortal or append-only at any cost

The conceptual requirement is reproducible, accountable history. It does not select blockchain, event sourcing, immutable storage, or public visibility. Privacy, safety, lawful erasure, key compromise, and source withdrawal can require deletion, tombstoning, access restriction, or cryptographic erasure. A derivation manifest can retain that an input became ineligible without retaining unnecessary personal content.

Historical entries do not remain derivation-effective forever. Active graph views apply lifecycle, authorization, purpose, and retention rules. A corrected or revoked assertion may remain visible to an authorized auditor while contributing no current trust weight.

## Admission

Syntactic validity and authenticated origin are insufficient for admission. The assertion also needs a legitimate purpose, scoped authority, minimal content, known vocabulary status, contest path, and an honest evidence class. RataHQ may quarantine unsupported or dangerous material without converting quarantine into a judgment about the subject.

The [typed trust graph](typed-trust-graph.md) is derived from eligible ledger material. This separation makes recalculation possible when evidence, mappings, anchors, or policy change.
