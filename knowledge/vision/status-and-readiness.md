---
type: Governance
title: Status and readiness
description: Normative agreement, mechanism maturity, and evidence level are independent so stable laws cannot masquerade as architecture-ready mechanisms.
tags:
  - vision
  - status
  - readiness
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Status and readiness

The OKF `status` field remains document lifecycle metadata: `draft`, `stable`, or `deprecated`. It cannot carry all meanings of readiness. Every concept therefore declares three additional axes.

## Normative stability

- **proposed:** a value, boundary, or policy is offered for review;
- **mixed:** the card contains agreed invariants and unresolved normative choices that are labeled in its body;
- **agreed:** the stated normative contract is accepted for this foundation;
- **historical:** the card preserves source or lineage rather than current authority; and
- **superseded:** a later concept replaces its normative role while history remains addressable.

## Mechanism maturity

- **not_applicable:** no mechanism is proposed because the card is source, lineage, or purely descriptive;
- **unspecified:** the outcome is known but no mechanism class is yet bounded;
- **candidate:** one or more mechanisms are hypotheses under evaluation;
- **conceptually_selected:** responsibilities and failure behavior are selected without choosing implementation architecture; and
- **architecture_ready:** conceptual policy, interfaces, failure states, and required evidence are complete enough for architecture.

No card is marked `architecture_ready` before the final cold-review entry gate. Agreement with a law never promotes its mechanism automatically.

## Evidence level

- **reasoned:** supported by conceptual argument and internal consistency only;
- **prior_art_supported:** relevant external work supports bounded parts, with limitations;
- **consumer_testimony:** reported experience exists but is not independent replication;
- **simulated:** declared scenarios or models have been executed;
- **field_tested:** representative real use has supplied outcome evidence; and
- **independently_replicated:** an independent party reproduced the claimed behavior.

The weakest material claim controls the card-level label unless the body labels claims individually. A paper citation does not upgrade RataHQ synthesis to `prior_art_supported`.

## Phase boundary

This repository currently contains a **knowledge foundation** and **conceptual model**. Conceptual architecture is the next phase: it may decide module responsibilities, durable interfaces, state ownership, and technology-neutral system decomposition only after all architecture-entry gates pass. Production architecture, implementation technology, formula selection, deployment, and empirical validation remain later phases.
