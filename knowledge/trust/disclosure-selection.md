---
type: Policy
title: Disclosure selection and representativeness
description: Every projection names how its disclosed evidence was selected so coverage language cannot turn a favorable subset into a representative record.
tags:
  - trust
  - disclosure
  - evidence
  - representativeness
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Disclosure selection and representativeness

Disclosure authority answers what may be released. A **selection regime** answers how the released set was chosen and therefore what may be inferred from it. Authorization, evidence sufficiency, and selection are independent: an authorized set can be strong evidence about its included items without representing a period, source population, or person.

Every purpose profile and delivered projection names one of the following regimes, the selection unit, declared frame if any, selection authority, rule and rule version, selection time, and known departures. A regime label describes the supplied view; it never hints that undisclosed material exists.

## Selection regimes and permitted conclusions

| Regime | Selection claim | Permitted conclusion | Claim limit |
| --- | --- | --- | --- |
| **Subject-curated examples** | The subject chose authorized items relevant to the purpose, potentially after seeing their content or outcome. | The supplied items support only item-specific claims and can show examples of demonstrated work. | No conclusion about frequency, typicality, absence, the rest of a period, or the subject as a whole. Meeting a numeric minimum does not make the set representative. |
| **Frame-complete set** | A named enumeration authority attests that every eligible item in a narrowly declared source, event, context, and time frame is included and authorized. | A conclusion may cover that declared frame, subject to evidence quality, independence, and sufficiency. | No conclusion beyond the frame. If enumeration cannot be established, the view cannot use a complete label and may fall back to another regime without implying that hidden items exist. |
| **Rule-bound sample** | Items were chosen from a declared sampling frame by a predeclared rule that is independent of their outcomes and was fixed before inspection or selection. | A qualified representative conclusion may be made only for the declared frame and only when sampling validity, exclusions, uncertainty, and evidence sufficiency support it. | Convenience, recipient discretion, voluntary response, post-outcome changes, or an unverifiable frame defeat representativeness; they do not become harmless because the sample is large. |
| **Illustrative evidence** | The interpreter selected items only to explain a conclusion already supported under another named regime. | The items may make reasoning legible and demonstrate what a cited claim means. | Illustrations add no coverage or representativeness and cannot rescue an otherwise insufficient conclusion. Their selection must not hide the governing regime. |

Issuer- or verifier-enumerated coverage fits **Frame-complete set** only when the issuer or verifier has declared authority and an observation boundary capable of enumerating the frame. The eligibility universe and existence of every enumerated item must themselves be authorized for that selection claim; a protected item outside that universe cannot change the regime, label, availability, or explanation. Recipient-predeclared selection fits **Rule-bound sample** only when the rule is outcome-independent and the recipient cannot revise it after learning results. Otherwise the set remains subject-curated or illustrative as applicable.

## Frame privacy and completeness authority

A frame-complete claim is not defined as “all items the subject happened to authorize.” Its source, time boundary, membership predicate, enumeration authority, and eligibility rule are fixed before outcomes are inspected and independently of item-by-item disclosure choices. Shrinking the frame after seeing results creates a subject-curated set, even if every item in the shrunken set is supplied.

Three authorities remain distinct: authority to enumerate frame membership, authority to disclose each item's content, and authority to disclose the bounded **completeness fact** that all eligible items in the fixed frame are included. A frame-complete projection is permitted only when membership is already common/public or every affected right-holder explicitly authorizes the necessary membership and completeness fact, every eligible item's content is authorized, and the enumeration authority attests the fixed frame. This explicit authority makes the bounded completeness fact observable; it does not authorize unrelated facts or item content.

Without that authority, RataHQ does not consult a protected universe to choose a recipient-visible label or availability state. The outward regime is subject-curated whether an otherwise identical protected in-frame item exists or not. A failed request for completeness is not disclosed to the recipient unless the subject separately authorized that boolean fact. The recipient may require a frame-complete view as a public input condition, but failure to receive one proves neither that hidden items exist nor that their content is adverse.

## Honest labeling

No label containing `complete`, `representative`, `typical`, `all`, or an ordinary-language equivalent is permitted unless a predeclared outcome-independent frame, selection rule, enumeration authority, item authority, and completeness-fact authority establish that exact property. **Profile-complete** is therefore not a valid general sufficiency label: meeting a purpose profile's evidence minimum establishes only that *the supplied set meets the minimum*. It says nothing about omitted items or representativeness.

Outcome-conditioned selection is allowed for subject-curated examples because people may present relevant achievements. It must remain visible as a property of the method and cannot support a claim that depends on typicality, prevalence, or absence. RataHQ does not inspect hidden private material to detect cherry-picking; it prevents deception by constraining the conclusion to the selection regime.

## Composition and failure

A projection may contain more than one regime only when the items and permitted conclusions remain separately labeled. A frame-complete set does not make attached curated examples complete; illustrative evidence does not lend representativeness to its source conclusion. If the regime, frame, or selection authority is unknown, the faithful state is **selection basis unknown**, and only item-specific conclusions remain available.

Selection claims follow the same provenance, lifecycle, contest, and explanation duties as other material claims. A false completeness attestation is contestable. Withdrawal of private material changes future authorized projections but must not reveal whether the withdrawn material was favorable or adverse.

This policy works with [evidence sufficiency](evidence-sufficiency.md), [person-controlled disclosure](../passport/person-controlled-disclosure.md), and [coverage and unobserved contribution](../passport/coverage-and-unobserved-contribution.md). It does not require disclosure of a whole passport or ledger.
