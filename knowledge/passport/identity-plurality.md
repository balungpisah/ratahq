---
type: Policy
title: Identity plurality and linkage
description: A person may maintain legitimately separate identities, and linkage between them is itself sensitive, purpose-bound information.
tags:
  - passport
  - identity
  - pseudonymity
  - safety
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Identity plurality and linkage

“The person” denotes the human subject of rights and control; it does not require one globally visible name, account, or passport surface. A person may maintain separate legitimate identities or pseudonyms for safety, culture, role separation, or professional context.

Evidence attaches first to the identity context under which the activity was performed. A linkage claim says that two identity contexts relate to the same person. That linkage is sensitive evidence with its own claimant, authority, consent, audience, purpose, and lifecycle. It is not inferred merely because accounts look similar and is not disclosed merely because both identities are known to RataHQ.

The person may authorize a combined trust projection, disclose only one identity context, or keep contexts unlinked to a recipient. RataHQ must not use a hidden linkage to deduplicate, propagate, score, warn, change availability, or imply undisclosed activity in a way that reveals the connection. Separate identities must not be used for fraudulent double-counting within one authorized projection; when a combined view is requested, source lineage handles overlap without publishing unrelated identity links.

The [identity and influence plurality policy](../trust/identity-and-influence-plurality.md) governs common control, source independence, probing resistance, influence limits, explicit unavailability, and accepted residual Sybil risk. It does not require one-human-one-node. Established deliberately authorized common control counts once; unresolved control follows one uniform public rule with a disclosed tested attacker budget and residual amplification bound, which may be greater than one. Where the proposition needs a stronger bound, the entire class becomes unavailable rather than using secret deduplication or treating non-linkage as suspicious.

Name changes and aliases are lifecycle events within an identity context rather than proof of a new person. After exit, the [re-entry contract](../trust/re-entry-after-exit.md) separates same-context recovery, new-context return, voluntary linkage, and disputed linkage and forbids recovery authority from silently becoming graph authority. The concrete identity-proofing, authentication, recovery, and private-linkage mechanisms remain architecture questions; support for legitimate plurality and the effects of each branch are product decisions.
