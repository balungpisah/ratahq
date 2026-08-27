---
type: Model
title: Three clocks of passport information
description: Passport information evolves on foundational, accumulating, and living clocks while intent and availability remain a separate fastest-changing state.
tags:
  - passport
  - information-lifecycle
  - intent
  - availability
status: draft
normative_stability: mixed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Three clocks of passport information

The [living passport](living-passport.md) holds information with meaningfully different rates of change. The three clocks are cadence lenses, not an exhaustive partition of passport content. A claim can interact with more than one clock, while absence, identity linkage, validity, sensitivity, and lifecycle state use their own concepts.

## Foundational clock

Foundational information is usually stable and changes rarely. Examples within the product boundary may include a chosen name, a durable presentation-alias label, or a long-lived authorization when legitimately needed for a stated purpose. The canonical `SubjectId` itself is infrastructure continuity, not passport content. Stability is only update cadence: it does not imply admission, relevance, authorization, trust, or disclosure. [Passport admission and minimization](passport-admission.md) excludes sensitive identity facts that lack a legitimate portability or reliance purpose.

## Accumulating clock

Accumulating information grows as a person's history develops. It includes achievements, awards, school and university history, roles, and titles held. It may also be corrected, revoked, expire, or change status; “accumulating” does not mean monotonically valid. Validity windows and status changes belong to [claim lifecycle](../evidence/claim-lifecycle.md), not to the clocks.

## Living clock

Living information changes rapidly as participation unfolds. Community activity—such as contribution, collaboration, support, and other current involvement—belongs here. Recency can make this information useful, but recent activity is not automatically important, representative, or ready to share.

## Intent and availability are a separate state

Person intent and availability are not a fourth category of historical passport information. They are the fastest-changing operational state: what relationships or roles the person wants now, which requests they would consider, and whether they are currently available. They can change without rewriting foundational facts, accumulated history, or the record of community activity.

Keeping this state separate prevents yesterday's availability from being mistaken for today's consent. A recipient should rely on the person's current statement of intent and availability together with [purpose-bound authorization](person-controlled-disclosure.md), not infer either from older passport information.

## The clocks do not rank importance

The clocks describe update behavior, not evidentiary strength, disclosure priority, standing, or human worth. Missing periods belong to [coverage and absence](coverage-and-unobserved-contribution.md), name changes and pseudonyms to [identity plurality](identity-plurality.md), and expiring credentials to claim lifecycle. Selection happens in an authorized purpose, not because one clock is more stable or recent.

This model remains draft until representative passport journeys show whether three cadence lenses are sufficient or a different vocabulary explains change more clearly.
