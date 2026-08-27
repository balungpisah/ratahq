---
type: Contract
title: Edge application contract
description: Every application binds evidence, graph eligibility, output, recipient assurance, remedy, and validation to one bounded reliance proposition.
tags:
  - trust
  - applications
  - contracts
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Edge application contract

An edge application may contribute ledger material, request projections, or do both. It cannot redefine the meaning of core concepts by changing labels in its interface.

Before any evidence selection and before any graph computation, the application proposes one canonical [reliance proposition](reliance-proposition.md). The approved proposition governs evidence, graph eligibility, output, recipient duties, remedy, and validation. Changing the relying party, entrusted act, expected behavior, protected resource, beneficiary, harmed party, conditions, time horizon, reversibility, residual-influence tolerance set, consequence class, or decision informed creates a new proposition rather than a quiet extension of the old one.

Before integration, it declares:

- accountable application operator and receiving party;
- the reliance proposition, its consequence class, complete residual-influence tolerance set or justified whole-set `not applicable`, and explicitly inadmissible uses;
- subjects, communities, and identity scopes involved;
- claim and trust-assertion types it can originate, with authority and observation boundaries;
- domains and vocabulary packs it uses, including app-local mappings;
- requested output types and the exact decision they may inform;
- person authorization, disclosure, and identity-linkage flow;
- applicable [decision rights](../governance/decision-rights.md), constitutional policy authorities, conflicts, notice, appeal, emergency suspension, and terminal refusal;
- preservation of explanation, uncertainty, method version, and lifecycle notices;
- recipient and downstream access, retention, transformation, onward-use, audit, contest, and remedy duties;
- the consequence class, governed [minimum assurance package and disposition](recipient-assurance-and-remedy.md), and evidence that the recipient and every processor satisfies its duties;
- how direct experience will update a portable prior; and
- validation against the proposition's expected behavior, decision quality, beneficiary outcome, harmed-party risk, false reliance, false refusal, correction, and misuse;
- failure behavior when evidence, mappings, anchors, recipient assurance, or projections are unavailable.

## Recipient assurance governance

The contract names technical, contractual, audit, and legal or institutional controls honestly rather than treating stated duties as enforcement. The canonical [recipient assurance and remedy policy](recipient-assurance-and-remedy.md) defines Advisory, Controlled, and Consequential packages; `assurance-insufficient` and `categorically prohibited` refusal dispositions; downstream privity; breach evidence; sanctions; and remedy.

The chartered risk policy classifies the proposition and maps it to the minimum package using strictest-factor precedence. If the necessary downstream privity, auditability, notice, control evidence, or meaningful remedy cannot be established, the disposition is `assurance-insufficient` and RataHQ refuses delivery rather than calling the recipient boundary resolved.

The accountable relying party remains responsible for delegates and processors. Transformation, onward delivery, or use by a processor does not create a new authorization or erase the original recipient's duties. A new relying party, decision, audience, or purpose requires a new proposition and contract.

An application may choose a simpler contract: contribute signed evidence without consuming standing, or consume an authorized evidence view without propagation. Optional mechanisms never become mandatory merely because the substrate supports them.

RataHQ rejects integrations that require universal ranking, undisclosed background search, complete-person certification, unexplained automated exclusion, semantic laundering, compelled identity linkage, purchased influence, insufficient assurance for the declared consequence class, or removal of an affected party's contest path. The [job-market card](../applications/job-market.md) specializes this contract without changing it.

An application cannot use Common standing to decide which people receive a recipient-specific proposition. If an orientation surface can systematically shortlist, suppress, or allocate a material or essential opportunity, the application declares that complete effect up front and Common standing is unavailable. Every person-level filter then belongs to the appropriately classified recipient proposition, including the decision not to inspect someone. Common-view access is permitted only through a subject-presented per-target grant, never directory lookup, enumeration, reverse search, account-gated publication, or bulk operator access, and only for a genuinely `limited-reversible` surface under the [common-view assurance contract](recipient-assurance-and-remedy.md#common-view-access-is-not-an-assurance-exemption).

A material-controlled or high-consequence application must establish [Common independence and design-selection lineage](common-independence-and-design-lineage.md). Public source objects and general governance/vocabulary rules may be evaluated independently under the new proposition, but the Common class, cohort/order, anchors, tuned method, thresholds, cached paths, result, band, rank, or evaluation artifacts cannot influence runtime or design choice. The application records both counterfactuals: deleting all Common results and class-derived artifacts leaves eligibility, configuration, and output unchanged, and the precommitted selection procedure would remain materially unchanged had relevant Common information been unavailable from candidate generation through approval. Runtime-only lineage, Common-exposed selection, or uncertain development provenance makes the application unavailable.

This contract defines conceptual responsibilities. It selects no implementation language, formula, protocol, storage system, enforcement technology, or application design.
