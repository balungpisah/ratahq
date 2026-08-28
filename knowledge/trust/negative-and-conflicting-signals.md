---
type: Policy
title: Negative and conflicting signals
description: Adverse, cautionary, contradictory, disputed, missing, and resolved material have explicit nonnumeric roles without becoming hidden negative trust mass.
tags:
  - trust
  - conflict
  - lifecycle
  - due-process
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Negative and conflicting signals

RataHQ does not force every signal into one positive-versus-negative number. Signal state, substantive meaning, lifecycle state, and permitted derivation role remain separate. A negative assertion requires scoped authority and due process; a missing observation is not negative; and an unresolved dispute is not a finding.

## Determinate roles

| Signal state | Meaning | Permitted nonnumeric roles | Forbidden treatment |
| --- | --- | --- | --- |
| **Negative** | An authorized claim or assessment reaches an adverse bounded conclusion. | **Exclude** a relationship whose required condition is shown absent; **block** an output where the consequence profile makes the adverse finding dispositive; **narrow** the question; use a **separate channel** for direct inspection; change visible **uncertainty**; require proportionate **review**. | Automatic whole-person distrust, unrelated-domain transfer, or hidden negative mass in a positive walk. |
| **Cautionary** | A source identifies a scoped risk, limit, or need for care without reaching a final adverse finding. | Narrow eligibility, create a nonpropagating separate channel, raise uncertainty, or trigger review under a predeclared policy. | Treating caution as guilt, contradiction, or a portable penalty. |
| **Contradicted** | Two or more materially relevant claims cannot all be accepted under the same scope and time. | Keep dependencies distinct, suspend the contested relationship where necessary, narrow or block the dependent output, expose uncertainty, and seek review. | Averaging conflict into consensus or choosing the more popular source by volume. |
| **Disputed** | A party with standing has opened a contest process; no terminal resolution is implied. | Apply the declared interim rule, potentially narrow or suspend a consequential output, show the dispute where authorized, and route to review. | Treating the filing itself as negative evidence or suppressing it without process. |
| **Missing** | Relevant activity was not observed, integrated, authorized, mapped, accessible, or produced. | State the exact missing dimension, narrow the question, increase uncertainty, or return not answerable. | Creating an adverse edge, implying concealment, or treating absence as proof of failure. |
| **Resolved-unfavorable** | An accountable process reached an adverse outcome within its mandate after contest opportunities. | Exclude ineligible edges, block or narrow the matching output, present the finding in a separate inspectable channel, and require scheduled review or expiry where appropriate. | Universalizing the outcome, hiding its scope, or letting it travel beyond authorized semantic paths. |

These roles are selected by a public purpose and consequence policy before inspecting whether the signal is favorable. The same signal may exclude one edge, narrow one assessment, and be irrelevant to another because the questions and authority differ. When more than one role applies, the most restrictive authorized role governs the affected path; none authorizes broader disclosure.

## Ordered routing rule

The interpreter applies these tests in order, so the role is not chosen opportunistically after seeing a desired result:

1. **Authority and authorization:** inauthentic, out-of-mandate, out-of-purpose, or undisclosable material is excluded from that derivation. Its existence cannot become an omission signal.
2. **Required-condition test:** a final scoped Negative or Resolved-unfavorable finding that establishes a required eligibility condition is absent excludes the matching edge. If the predeclared consequence policy makes that condition necessary to answer at all, the affected output is blocked; otherwise the question is narrowed to the unaffected scope.
3. **Material-conflict test:** a Contradicted or Disputed input material to the conclusion blocks the conclusion while the public interim policy requires suspension. When the uncontested remainder answers a strictly narrower question, narrowing wins; otherwise the claims remain in a separate channel with uncertainty and review.
4. **Caution test:** Cautionary material cannot create a final exclusion by itself. It narrows use only where a predeclared risk condition is triggered; otherwise it changes uncertainty, enters a separate nonpropagating channel, or requires review.
5. **Missing-required-evidence test:** Missing evidence required by the sufficiency profile blocks substantive assessment as `not answerable`. Missing optional coverage changes uncertainty or narrows the represented scope. It never produces an unfavorable conclusion.
6. **Residual review:** a material signal not resolved by the prior tests is kept in a separate channel and routed to accountable review; it is not forced into a positive path or silently ignored.

Irrelevant material has no derivation role. Review cannot expand the signal's purpose, authority, or disclosure scope, and it must produce a new Assessment or lifecycle event rather than editing the source claim.

## Propagation boundary

A relationship that asserts prohibition, incompatibility, unresolved safety risk, contested eligibility, or resolved-unfavorable status must never be represented as ordinary positive random-walk mass. Positive-only propagation may use only affirmative relationships independently eligible for that exact purpose. Adverse material remains in a separate nonpropagating channel unless a future signed method is separately justified, preregistered, and shown safer than nonnumeric handling.

Contradiction does not create two weights to cancel. It creates a dependency and review state. Multiple copied cautions sharing one upstream observation remain one dependency for independence analysis. Several independent adverse observations may strengthen the basis for a bounded review, but quantity never expands their domain or authority.

## Output and privacy behavior

An output manifest records the applicable role by reason class: excluded, blocked, narrowed, separate-channel, uncertainty-changed, or review-required. The recipient receives only the explanation authorized for that material. Subject-controlled undisclosed material cannot affect an output through a secret role; independently governed restricted material follows its separate safety or legal process rather than becoming an invisible penalty.

Lifecycle changes re-evaluate the role. A corrected contradiction may restore eligibility; an expired caution may cease to constrain new outputs; a resolved dispute may become favorable, unfavorable, mixed, or still irrelevant. Historical state remains distinct from current derivation effect under the [semantic object model](semantic-object-and-dependency-model.md).

This policy selects no signed score, penalty, confidence arithmetic, or propagation formula.

The Stage 11 [standing computation](standing-propagation-computation-contract.md) specializes this boundary as positive-only propagation: Negative, Cautionary, Contradicted, Disputed, Missing and Resolved-unfavorable material cannot become an edge weight, seed, subtractive mass, clip input or normalization term. Its recipient transition policy also keeps adverse direct experience outside the positive channel while permitting only narrowing, withholding, uncertainty or review. The [monitoring contract](../operations/propagation-observability-and-attack-monitoring.md) likewise keeps an anomaly, flag, investigation or containment action out of person evidence and standing. The [first cold-review reconciliation](../prior-art/standing-propagation-cold-review-reconciliation.md) preserves this positive/adverse separation as part of SP-MAJ-03; the [renewed reconciliation](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md) retains the nonclaim findings and forbids using an anchor-origin posting to invent a source/principal/control identity. These are experimental safety constraints, not proof of correctness.
