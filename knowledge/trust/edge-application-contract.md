---
type: Contract
title: Edge application contract
description: Every application declares its reliance purpose, admissible outputs, contribution authority, recipient duties, and update behavior.
tags:
  - trust
  - applications
  - contracts
status: stable
---

# Edge application contract

An edge application may contribute ledger material, request projections, or do both. It cannot redefine the meaning of core concepts by changing labels in its interface.

Before integration, it declares:

- accountable application operator and receiving party;
- bounded reliance purpose and explicitly inadmissible uses;
- subjects, communities, and identity scopes involved;
- claim and trust-assertion types it can originate, with authority and observation boundaries;
- domains and vocabulary packs it uses, including app-local mappings;
- requested output types and the decisions they may inform;
- person authorization, disclosure, and identity-linkage flow;
- preservation of explanation, uncertainty, method version, and lifecycle notices;
- access, retention, onward-use, audit, contest, and remedy duties;
- how direct experience will update a portable prior; and
- failure behavior when evidence, mappings, anchors, or projections are unavailable.

An application may choose a simpler contract: contribute signed evidence without consuming standing, or consume an authorized evidence view without propagation. Optional mechanisms never become mandatory merely because the substrate supports them.

RataHQ rejects integrations that require universal ranking, undisclosed background search, complete-person certification, unexplained automated exclusion, semantic laundering, compelled identity linkage, purchased influence, or removal of the person's contest path. The [job-market card](../applications/job-market.md) specializes this contract without changing it.
