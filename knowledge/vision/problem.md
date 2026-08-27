---
type: Problem
title: The trust cold-start problem
description: Community-earned trust is locally legible but becomes inaccessible or misleading when a person enters a new social context.
tags:
  - vision
  - problem
  - trust
status: stable
normative_stability: agreed
mechanism_maturity: unspecified
evidence_level: reasoned
---

# The trust cold-start problem

Trust normally grows from repeated, situated experience. At a social boundary, the receiving party lacks that history. The person may be genuinely well known elsewhere, yet the new setting sees a stranger. This is the **trust cold-start** problem.

Existing substitutes each discard something important:

- starting everyone at zero wastes relevant social knowledge and disadvantages outsiders;
- importing status, titles, popularity, or institutional prestige mistakes proxies for relevant trust;
- asking for an exhaustive dossier increases exposure and reading burden without guaranteeing meaning;
- accepting unstructured referrals makes authority, independence, conflicts, and context hard to inspect;
- using a single reputation score launders local judgments into a universal ranking; and
- keeping trust local prevents legitimate portability and makes every boundary repeat the same costly discovery.

The difficult problem is not merely collecting more signal. It is deciding **which trust may travel, how far, for which entrusted act, for whose benefit and risk, through what semantics, with what uncertainty, and under whose governance**. A global substrate is useful because it can see connected evidence and trust relationships across the same system. That substrate remains safe only if every delivered result is authorized for a bounded proposition, contextual, and explainable.

Application-local accounts make the boundary worse when the same human appears as unrelated users in many systems. RataHQ therefore needs one governed human continuity beneath many OAuth- or direct-signup memberships, without turning that continuity into a public cross-application identifier. The hard identity problem is to preserve that intended one-human-one-canonical-ID invariant while admitting that current technology can miss duplicates or falsely suggest a match. Honest provisional and contested states are part of the trust problem, not an implementation afterthought.

RataHQ must therefore support two truths at once:

1. community-earned trust can provide a meaningful system-wide prior; and
2. trust remains relational, typed, time-sensitive, contestable, and never equivalent to human worth.

The bridge succeeds when a recipient can begin with a better justified prior than “unknown,” inspect why it applies, and update it with direct experience. It fails when it creates a portable caste, rewards graph position without relevant evidence, suppresses unknown communities, or allows one context to define the person everywhere.

The [product boundary](product-boundary.md) defines the infrastructure response. [Semantic routing](../ontology/semantic-routing.md) governs where trust may travel; [propagation research](../prior-art/trust-propagation-research.md) constrains hypotheses about how far it may travel.
