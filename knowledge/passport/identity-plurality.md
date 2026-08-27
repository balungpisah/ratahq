---
type: Policy
title: Alias plurality and protected linkage
description: One canonical human identity may support many legitimately separated names, pseudonyms, memberships, and presentation surfaces whose linkage remains sensitive.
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

# Alias plurality and protected linkage

“The person” denotes the actual human subject of rights and control. One canonical RataHQ `SubjectId` denotes that human, but it does not require one globally visible name, account, membership, or passport surface. The person may maintain legitimate pseudonyms, aliases, roles, and application-local profiles for safety, culture, role separation, or professional context.

Evidence attaches to the canonical person while retaining the exact application membership, alias, role, community, and activity context in which it arose. A linkage claim says that two aliases, accounts, or membership surfaces belong to the same canonical person. That linkage is sensitive information with its own authority, audience, purpose, and lifecycle. The fact that RataHQ protects one human continuity does not make the linkage available to an application or recipient.

The person may authorize a projection spanning selected memberships or aliases, disclose only one presentation surface, or keep the other surfaces hidden from a recipient. RataHQ must not use an undisclosed alias or membership to warn, alter a recipient-relative result, change availability, or imply hidden activity in a way that reveals the connection. Canonical continuity may prevent the same human from multiplying influence inside an authorized computation, but the delivered result and explanation expose only the allowed assurance or bound—not the hidden alias map.

The [identity and influence plurality policy](../trust/identity-and-influence-plurality.md) governs common control, source independence, probing resistance, influence limits, explicit unavailability, and accepted residual Sybil risk. The logical graph intends one canonical human node, while `provisional` or `suspected-duplicate` records are not presumed independent. Because technology can miss duplicates and create false matches, every materially decision-relevant effect still needs an attacker budget, matched baseline, measure/unit, graph/population/time scope, uncertainty, upper confidence ceiling and like-unit tolerance or a reviewed immaterial disposition. Unbounded or over-tolerance risk makes the class unavailable; suspicion does not become an adverse conclusion.

Name changes and aliases are lifecycle events beneath the canonical person rather than proof of a new human. Direct signup and OAuth create or bind application memberships; they do not create legitimate duplicate people. After exit, the [re-entry contract](../trust/re-entry-after-exit.md) must use the same canonical person when continuity is available and treat an apparent new signup as provisional or suspected-duplicate when it is not. Recovery authority never silently becomes graph, merge, split, or disclosure authority. The [human identity and binding contract](../architecture/identity-context-and-external-account-binding.md) owns the concrete states and repair duties.
