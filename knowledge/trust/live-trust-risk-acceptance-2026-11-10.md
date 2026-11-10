---
type: Decision Record
title: Live trust risk acceptance (2026-11-10)
description: The owner's written risk acceptance that reverses the 2026-08-30 no-propagation decision — live trust opinions computed by the evidence-flow model under governed releases, with what is and is not accepted, the residual risks, and the hardening that remains.
tags:
  - trust
  - standing
  - propagation
  - decision
  - risk-acceptance
status: draft
normative_stability: agreed
mechanism_maturity: not_applicable
evidence_level: reasoned
---

# Live trust risk acceptance (2026-11-10)

## The decision this replaces

On 2026-08-30 the operator decided the propagation rule: no propagation. The [first-party engine algorithm register](first-party-engine-algorithm-register.md) recorded it, said the decision "is reversible only by a new written risk-acceptance record", and said that until one exists "the engine ships no propagation rule". Two falsification campaigns had rejected the propagation candidate `ContextualTypedLipschiTrust-Exp-1`: [standing falsification pilot 1](standing-falsification-pilot-1.md) failed the captured-anchor zero tolerance with exact gain `1/16` in the pinned fixture, and the repaired-runner campaign recorded in [network standing](network-standing.md) failed frozen coverage, aggregate non-harm and worst-cell harm.

This card is that new written record. The source of every quotation below is the "Owner decisions for this pass (2026-11-10)" section and the evidence log of `docs/plans/2026-11-10-codebase-untangling-pass-2.md`.

## What the owner was told

The plan records that the lead told the owner three things: that the operator record of 2026-08-30 chose "no propagation"; that two falsification campaigns rejected the candidate (coverage, aggregate non-harm, worst-cell harm; captured-anchor gain exactly 1/16 in the pinned fixture); and that going live needs a written risk acceptance.

## The owner's decision

The owner answered:

> "it suppose to be 'live' right ? whats the uuse of offline calculation ? hence we choose rust to be able to calculate those chains or other algorithm quickly and correctly so we can serve more people"

and

> "we put algorithm to a good use, record and calculate network of people give trust to each other from small signals."

The plan records the acceptance in these terms: "the operator accepts bounded, exactly attributable anchor/insider influence in exchange for a live contextual orientation."

Decided the same day, also recorded in the plan:

- **Algorithm choice delegated** to the lead: "use markov chain, or any algorithm u see fit"; the vision is the one in the bundle's `vision/` and `trust/` cards.
- **Both views**: a personal view and a community view.
- **Unfavourable evidence counts**, at the last step only.
- **Foundation first, hardening after**: make the main engine foundation work and prove it, then harden, using published research on attack patterns ("w dont start from scratch"). The lead kept in the foundation the defences that are part of the shape of the math (seed-rooted chain, budgets, earned referral, copies count once, quorum), because adding them later would change every result.
- **Clean cut** authorized "on everything necessary": sealed formats, store schema, public contract and gate pins may change where the redesign needs it; no customers exist and the development host is re-initialised, not migrated.
- **Platforms may submit evidence** over a public route (assessments, outcomes, resolutions and the other kinds), so a platform can feed the calculation it can ask for.
- **Zero configuration by default**, later the same day: "the counting is Ratahq domain, the data feeding is platforms. so they can just directly use it without additional config." Recorded in `docs/plans/2026-11-10-platform-trust-api.md` §4 and §4a (`f84cda4`): built-in default parameters `ratahq-trust-defaults/1`, each application's reserved platform handle as default anchor and default verifier, a release as an optional override, and the abstention `no-platform-attestation` for a community view nothing seeds. This is pending: at HEAD an operator-signed release in the server configuration, admitted at a restart, is still required before any opinion is computed.

The lead then replaced the rejected candidate with a new design rather than shipping it: [evidence-flow trust](evidence-flow-trust.md), specified in `docs/plans/2026-11-10-trust-math-v2.md`, implemented in `engine/ratahq-engine/src/trust/` and `engine/ratahq-engine/src/beta.rs`, served at `POST /api/v1/passport/trust-opinion` since commit `6ba8f3c`.

## What is accepted

- **Live trust opinions**: for one member, in one area (one context of one application), from one view, the opinion computed by evidence-flow trust. At HEAD this happens only under a release that the tenant's continuity governor signed (`ratahq-trust-release/1`: parameters, anchors, effective window); without one the answer is the abstention `release-unavailable`. Under the pending zero-configuration design, RataHQ's built-in defaults and the platform's own handle take that place when no release is configured.
- **Bounded, attributable influence of anchors and insiders**, as the specification's attack bounds and known limits state it (quoted in [evidence-flow trust](evidence-flow-trust.md)). An anchor's own testimony counts in full; captured anchors give captured results; the quorum raises the cost of capture and does not detect it.

## What is not accepted

- **Not a universal score.** An opinion is per area and per view, carries its uncertainty, band and lineage, and is never one number for a person. It is never merged with the direct-evidence projection into one number.
- **Abstention is not a low value.** A withheld value is absent, never zero; a consumer must not render an abstention as distrust.
- **Not the rejected candidate.** `ContextualTypedLipschiTrust-Exp-1` did not go live; it remains an offline experiment in the quarantined oracle, still rejected, and no production door of the oracle is opened.
- **No decision for the member.** The numbers are a decision aid for the member who asks; they do not decide for that member.
- **No cross-platform trust yet.** Only the requesting application's own evidence enters a graph.

## Residual risks

The plan records that the owner was told the three facts above. The risks below are those of the method that actually went live; they are written here so this acceptance is read against them. The plan does not record that each one was put to the owner individually.

From the specification's attack bounds and known limits:

- An anchor's own testimony counts in full whatever the quorum, and a heavy anchor's vouch counts for more than a light one's inside a group.
- An attacker whom honest members genuinely trust can deliver up to about `1/(1 − (1−ρ)δB)` times what its one account could.
- A patient attacker who earns real first-hand trust and then misuses it is not stopped by structure; time decay and outcome-verified unfavourable evidence limit the damage.
- Colluding referees are bounded by budgets, the quorum and the chain, not eliminated; summing evidence assumes independence once shared dependencies are collapsed.
- One person, one budget holds only as far as the continuity roster is true; the roster is a governed input that the arithmetic does not verify.

From the independent reviews and the code at HEAD (`6741f80`):

- **Verification is governance, and a captured verifier is a captured result.** Since `6741f80` a resolution counts only when its actor is one of the release's verifiers (the anchors when it names none), outside the author's and subject's control groups. The independent review of the trust API had found that, before this rule, the assessed member or an account with no weight could refute an honest report and debit its author. Departed members' evidence is now excluded and `disputed_excluded` counts disputes about the answer's subject only.
- **Roster facts of one's own tenant are inferable** from answers (for example that two members share a control group). Accepted for one tenant by the amended design; nothing about another tenant can be inferred. Revisited before evidence from other platforms enters a graph.
- **A platform is the authority for the evidence in its own application.** RataHQ records what the platform declares under the platform's own key; the ledger's actor rules keep the platform's records consistent, they do not protect members from the platform.
- **Capacity is unbounded per tenant.** A cold ledger open and every change of the tenant's evidence journal head rebuild the tenant's whole authenticated cut from complete tenant reads (residual EVIDENCE-UNBOUNDED-LIST); the store's statement timeout fails closed. Graph construction measured 3.56 s and 1.53 GB peak at 200,000 members and 2,000,000 atoms (commit `2756523`).
- **Release governance is minimal.** A release is one governor signature and a window, admitted at start; under the pending design the default anchor and verifier is the platform itself, so a platform that misreports captures its own community view. The bundle's [method release and live tuning](../operations/method-release-and-live-tuning.md) contract (dual control, signed narrowing-only kill switch, canary) is not implemented; a release is withdrawn by its expiry or by removing it from the runtime catalog and restarting.
- **Lopsided evidence is slow to bound.** A certified lower bound within about `1e-3` of 0 or 1 is slow (0.58 s for Beta(1,50) in the wave-1 measurement).
- **No field evidence.** The arithmetic and attack bounds are tested on synthetic inputs and one end-to-end scenario; usefulness to people is reasoned only.

## Readiness ledger consequence

The [production-readiness checklist](../operations/production-readiness-checklist.md) row "Architecture / propagation and rating enablement" carries an operator-approved applicability exception whose expiry is "2027-08-30 or propagation/rating launch, whichever first" and whose compensating control is that "the engine ships no propagation rule". Propagation launched on 2026-11-10, so that exception has expired and its compensating control no longer holds. The row needs a new operator disposition; this card does not supply one.

## Hardening that remains

From the plan's wave table and the trust API design, none of it is in the code at HEAD (`6741f80`):

- zero configuration by default (§4, §4a): default parameters, the platform handle as default anchor and verifier, `no-platform-attestation`, the release as an optional override, and later a platform-facing route to set an override without an operator or restart;
- wave 3: one incremental authenticated tenant view advanced by journal deltas, keyset-paged store reads, and evidence integrity items (R4, R5) — this clears EVIDENCE-UNBOUNDED-LIST;
- graph build time and memory; a faster certified lower bound for lopsided evidence; caching by posterior shape;
- hearsay and judgement endorsements on the wire; evidence from other platforms, discounted, through owner-presented source grants; person-level continuity across platforms in the graph;
- parameter tuning, adversarial simulation at scale, and a literature review of Sybil defences;
- Rust client and Elixir SDK functions for trust opinions (today a client calls the route directly);
- wave 4 (reliability arithmetic on the engine's certified quantile), wave 7 (authority as rows: remaining phases), waves 8–10 (command skeleton and API, tests and docs sweep, full gate and independent review).
