---
type: Policy
title: Transition from borrowed trust to direct experience
description: Portable trust may inform a cold start, while recipient-local updating and independent validation follow distinct exposure, observation, confounding, and contest contracts.
tags:
  - trust
  - cold-start
  - lifecycle
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Transition from borrowed trust to direct experience

Borrowed community trust is valuable precisely where the recipient lacks experience. It must not harden into a permanent prior that new evidence can never overcome. Yet an outcome observed after a prior is shown is partly shaped by who received exposure, which opportunity they received, what support was supplied, and how the recipient treated them. RataHQ therefore separates a legitimate **local update** from **independent validation** of the portable model.

## Update principle

A recipient may update its own relationship prior from relevant direct experience when the projection separates:

- portable prior from Common standing and source communities;
- recipient-rooted prior from the recipient's existing trusted relationships;
- relevant direct experience with the subject; and
- current evidence sufficiency for the named question.

As relevant direct experience becomes sufficient, its role should increase and borrowed priors should ordinarily attenuate. The exact curve is not selected. Time or interaction count alone is not enough: many interactions may still be irrelevant, weakly observed, coerced, censored, or all controlled by one party.

Positive and negative direct evidence receive the same provenance, scope, dependency identity, lifecycle, and contest discipline. One powerful recipient cannot create a portable negative verdict merely by calling its own adverse decision “direct experience.” Retaliation, discrimination, and abusive observation are part of the threat model.

## Direct-experience contract

Every consequential local update records:

- the behavior or outcome relevant to the bounded reliance question;
- who controlled **exposure** to that behavior and why the subject received, was denied, or left the opportunity;
- whether the duration, task difficulty, information access, resources, authority, and support created an adequate **observation opportunity**;
- the observer's vantage point, attribution boundary, relationship, conflicts, and accountable operator;
- prior-informed treatment such as task assignment, surveillance, coaching, exclusion, or differential support as explicit **treatment confounding**;
- coercion, retaliation, duress, discriminatory conditions, and the subject's ability to refuse or contest;
- interruptions, departure, missing follow-up, selection, and other **censoring** that prevent an outcome from being observed;
- contradictory observations, material domain, role, or condition changes, and represented time; and
- the local update, uncertainty, review point, and whether any portable assertion is separately authorized.

Insufficient exposure or observation opportunity yields `not observed` or an unchanged prior, not a negative result. A recipient may make a proportionate operational choice under uncertainty, but must not describe withheld opportunity as observed inability. A local update remains recipient-private unless a separately authorized claimant issues a new portable Claim with applicable due process.

## Independent validation contract

A local update is not automatically an independent validation label. Validation of a portable prior requires a preregistered outcome and an **external assessor** or other assessor independent of the recipient's prior-setting, treatment, and local decision, with authority to inspect the relevant conditions. Where full independence is impossible, the label records the dependency and cannot be presented as independent validation.

Validation records exposure assignment or selection, observation opportunity, support and task conditions, whether the assessor was blinded to the prior where feasible, treatment confounding, coercion allegations, censoring and loss to follow-up, lifecycle, and contest. Comparisons stratify or otherwise preserve these conditions rather than treating every later success or failure as caused by the subject or predicted by the prior. The portable output itself, recipient satisfaction, interaction volume, and the recipient's own update cannot validate the model that influenced them.

## Expected states

1. **Cold start:** no relevant direct experience; a contextual portable prior may orient the first interaction.
2. **Exposure insufficient:** opportunity was absent, withheld, too narrow, or censored; no ability conclusion follows.
3. **Mixed knowledge:** some relevant observation exists; the local projection shows prior, direct evidence, confounding, and uncertainty separately.
4. **Locally grounded:** sufficient relevant direct experience exists; portable prior is secondary or no longer needed for that relationship.
5. **Contested conditions:** coercion, retaliation, attribution, treatment, or observation adequacy is challenged; the affected update narrows or pauses pending review.
6. **Material change:** later evidence, long absence, domain change, revocation, or a new purpose can reopen uncertainty without erasing history.

The transition is asymmetric by domain. Direct experience of reliability in one activity does not automatically replace a portable prior about an unrelated capability. A recipient may also remain unable to answer a question even after many interactions if those interactions never observed the relevant behavior.

Evaluation follows the [propagation falsification protocol](propagation-falsification-protocol.md): it compares preregistered independent outcomes against zero-start, no-propagation, direct-only, and simple baselines across exposure and treatment conditions. **No propagation** may win. Local usefulness and independent model validity are reported separately, and no formula, update speed, threshold, assessor protocol, or implementation language is selected here.

Stage 11 selects no production transition curve and no person-facing propagation. Its [single experimental candidate](standing-propagation-method-selection.md) must be compared by the [simulator](standing-simulator-and-falsification.md) with `DirectEvidenceOnly`, `BayesianDirect`, `NoPropagation`, `ZeroStart` and the other frozen baselines. A future recipient-relative parameter set is categorically incomplete without the registry's digest-bound `direct_experience_transition_policy_ref`: its lawful sufficiency state must make borrowed retention `β(s)` monotone nonincreasing, send removed portable mass to the named transition sink, keep adverse evidence out of walk mass and refuse on missing/count-only/nonmonotone policy. The [first cold-review reconciliation](../prior-art/standing-propagation-cold-review-reconciliation.md) records this accepted repair; the [renewed reconciliation](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md) retains it while requiring the global one-layer governed-state schema and per-ledger anchor/depth-positive partition. The only authorized production-target disposition is direct evidence/no propagation, no implemented production surface is claimed, and this local-update contract remains authoritative regardless of whether the experiment is rejected.
