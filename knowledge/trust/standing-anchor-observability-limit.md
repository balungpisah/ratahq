---
type: Experiment Evidence
title: Standing anchor observability limit
description: A matched synthetic counterfactual proves that graph-only propagation cannot distinguish an honest anchor from a captured anchor when every mechanism-visible input is identical.
tags:
  - trust
  - standing
  - propagation
  - experiment
  - falsification
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing anchor observability limit

> **Superseded for production, 2026-11-10.** The production-target disposition this card states as current (direct evidence/no propagation) was replaced on 2026-11-10 by the owner's written [live trust risk acceptance](live-trust-risk-acceptance-2026-11-10.md): RataHQ serves live trust opinions computed by [evidence-flow trust](evidence-flow-trust.md), a different method under governed releases. This card's finding still holds for the live method: graph structure cannot establish anchor integrity, so anchors are governance and captured anchors give captured results.

## Decision

Do not search for another graph formula to repair the captured-anchor failure. Preserve direct evidence/no propagation as the safe default. A future propagation candidate may use an anchor-assurance input only if that input is independently admissible, visible to the mechanism before execution, and tested as evidence rather than inferred from evaluator truth.

This is an information boundary, not a claim that all propagation is impossible.

## Executable matched counterfactual

`captured_anchor_is_unidentifiable_without_visible_assurance` constructs honest-anchor and captured-anchor counterfactuals whose only difference is an evaluator-only label. The exact candidate manifests are byte-identical, the deterministic outputs are identical, and a non-anchor target receives positive orientation in both.

Let `M` be the complete mechanism-visible input and `f` a deterministic propagation method. If the honest state `H` and captured state `C` expose the same `M`, then `f(M_H) = f(M_C)`. The two requirements `f(M_H) > 0` for useful cold-start propagation and `f(M_C) = 0` for the existing captured-anchor ceiling cannot both hold. This conclusion follows from the repository construction; it is not attributed to a paper.

The test does not leak the evaluator label into the algorithm, introduce a new parameter, access a held-out world, or select a production method. It converts the earlier `1/16` failure into a precise design constraint.

## Prior-art check

A brownfield NeuroArxiv search screened `cs.CR`, `cs.SI`, `cs.GT`, and `cs.LG` using Sybil-defense, attack-edge, adversarial-reputation, collusion, and graph-indistinguishability terms. The first query used a twelve-year window and the second removed the age cutoff to recover foundational work. The two automated batches produced 34 records but widened into mostly irrelevant category results; only three verified arXiv abstracts were retained and read by separate isolated readers.

- [SybilSCAR](https://arxiv.org/abs/1803.04321) propagates labeled benign and Sybil information through a convergent local rule and reports theoretical and empirical improvements over compared graph baselines. It supports making labels explicit inputs, but its abstract does not establish safety when a trusted label is adversarially wrong. Evidence: abstract-only. Adoption fit: `7/10`.
- [Building a Sybil-Resilient Digital Community Utilizing Trust-Graph Connectivity](https://arxiv.org/abs/1901.00752) proves bounded penetration only under explicit distrust/corruption and graph-connectivity assumptions. Its main lesson here is that anti-corruption assumptions must be visible and testable; connectivity cannot silently stand in for anchor legitimacy. Evidence: abstract-only. Adoption fit: `8/10`.
- [Uncovering Social Network Sybils in the Wild](https://arxiv.org/abs/1106.5321) reports that observed Sybils in Renren often integrated into the graph like ordinary users rather than forming the separable clusters assumed by earlier defenses. It is empirical warning evidence, not a formal anchor theorem. Evidence: abstract-only. Adoption fit: `8/10`.

The contemporaneous-corroboration follow-up retained four additional abstract-level sources from a broader delegated screen. [Data Fusion](https://arxiv.org/abs/1503.00310) explicitly models copying among nominally multiple sources; [Max-MIG](https://arxiv.org/abs/1905.13436) names highly correlated crowd mistakes as a central aggregation problem; [Elite Sybil Attacks](https://arxiv.org/abs/1709.06916) studies realistic-looking, organically rated accounts collectively managed by a real group; and [The Cost of Sybils](https://arxiv.org/abs/2301.12813) models identity creation cost directly. These sources support treating source dependence and identity cost as explicit assumptions. They do not prove RataHQ's rule, identify hidden control in this repository, or turn declared principal IDs into evidence of independence. The delegated claim of 11 screens and 69 records was not accompanied by a persisted search ledger, so those counts are not retained as reproducible evidence.

The papers do not prove RataHQ's matched-input statement. They independently warn that propagation defenses depend on labels or behavioral/structural assumptions and can fail when adversaries resemble ordinary nodes.

## Chosen path and rejected alternatives

The chosen path is a bounded validation spike: retain the existing exact-rational oracle, preserve the matched counterfactual as a regression, and require any future candidate proposal to name the additional observable that separates `H` from `C`.

Another PageRank, belief-propagation, attention, or clipping variant loses because identical inputs still produce identical outputs. A learned Sybil detector loses for now because no representative labeled training distribution or admissible runtime features exist, and it would replace a transparent exact boundary with a larger unvalidated one. Conductance or community-shape gates lose because their honesty and attack-edge assumptions are precisely what the matched counterfactual withholds.

## Next experiment

The test-only assurance-gate spike now makes the boundary executable with exactly three experiment states: `supported`, `contested`, and `unavailable`. `supported` runs the unchanged quarantined candidate; `contested` and `unavailable` abstain without a candidate output. No library API, parameter or production surface was added.

The paired false-positive test is load-bearing: marking the captured counterfactual `supported` preserves the positive captured-anchor output. The gate therefore controls fail-closed behavior **given** an assurance state but provides no evidence that the state is correct.

## History-derived assurance result

The next bounded experiment derives that three-state assurance from explicit synthetic historical observations only. Canonical training and development worlds validate before use. The estimator receives no evaluation world, and a counterfactual that flips every evaluation latent label and evaluator row leaves the assurance, candidate manifest and candidate output unchanged.

| Visible history | Derived state | Gate behavior | What it establishes |
| --- | --- | --- | --- |
| At least one correct observation, no errors | `supported` | Run the unchanged quarantined candidate | Clean history can permit deterministic propagation. |
| No usable observation | `unavailable` | Abstain | The gate can fail closed for sparse history. |
| Any wrong or ambiguous observation | `contested` | Abstain | The gate can fail closed on visible adverse evidence. |
| Clean history, then evaluator-only capture | `supported` | Propagate the positive result | History does not detect later capture. |
| Reciprocal superficially clean history, then evaluator-only collusion | `supported` | Propagate the positive result | History does not detect collusion that leaves no visible historical error. |

The strongest supported conclusion is therefore narrow: history-only assurance is a useful abstention filter, not an anchor-integrity detector. It screens missing and observably bad records, but clean past performance cannot distinguish later capture or collusion when those states add no mechanism-visible signal. The focused ledger at `gates/standing-anchor-assurance/leaf-history-assurance.md` closes 4/4 for this experiment only; it does not satisfy or replace the independent-custody and exact-review gates in the root production ledger.

## Contemporaneous corroboration result

A second test-only experiment asks whether multiple current observers add enough visible evidence. Its untuned rule supports only two-or-more reliable records from distinct declared control principals, contests any applicable unreliable/ambiguous/malformed/self-corroborating record, and otherwise reports unavailable. Exact anchor and observation epoch prevent cross-anchor or stale transfer; set-based principal counting makes record order and replay irrelevant.

The rule adds real but narrow filtering. One declared controller cannot inflate assurance by minting more origin names; visibly shared-control rings abstain; disagreement contests; and capture is detected when an adverse current record exposes it. However, honest separate control and one hidden controller presenting two principal IDs receive exactly identical visible corroboration. Both remain supported and produce identical positive candidate output. The identifier rule therefore moves the attack cost only from one declared principal to two identifiers—a negligible change while those declarations are free and unauthenticated.

This experiment closes 6/6 in `gates/standing-anchor-assurance/leaf-contemporaneous-corroboration.md`, after independent validation strengthened the hidden-control test from merely matching world manifests to reusing the exact same corroboration records in both arms. It establishes a better abstention filter, not independence, capture resistance or an algorithm suitable for production. The current candidate adapter also assigns every source its own principal and marks every node `KnownIndependent`; shared control is modeled only by the test-only input, so no runtime integration claim follows.

## Control-aware adapter result

The next experiment isolates that adapter assumption. A private test-only transform starts from the canonical candidate manifest and requires an explicit control disposition for every node. Missing evidence becomes `UnknownOrUnavailable`, which the existing oracle refuses; complete explicit `KnownIndependent` evidence is an exact fixed point; known-common, provisional/contested and authorized-opaque members retain distinct influence principals while sharing one group budget. Evidence admission refuses conflicting duplicates, and equivalent ordering/replay is deterministic.

The shared budget is operational rather than decorative: two controlled origins contribute input mass `5` but receive allocated mass `1/2`, and adding a third member creates no additional group budget. This does not prove extra identities can never alter routing or distribution of that fixed mass. It proves only that declared group membership cannot multiply the governed budget.

The load-bearing counterexample also survives. Honest separate control and hidden common control supplied as `KnownIndependent` produce byte-identical manifests, artifact digests and positive orientation; only evaluator truth differs. Declaring the common controller instead reduces the tested orientation from `5/192` to `1/64`, measuring exactly what the false independence assertion bought.

This closes the focused control-aware ledger 8/8 after independent validation removed an invalid mutated-world positive control. It proves a safe admission contract can be built from current public model/oracle seams, but it is not wired into the candidate adapter: `world_to_candidate_manifest` still invents `KnownIndependent`, and `execute_candidate_world` still rebuilds that manifest internally. No library source or public API changed. The experiment therefore establishes the next interface boundary without claiming implementation, truthful evidence or algorithm selection.

The next question is no longer whether another filter can infer control from activity. It is: **what admissible evidence may upgrade `UnknownOrUnavailable` to a stronger control disposition, and who is authorized to make that assertion?** Until that question has an evidence contract, the locally supported behavior is unknown-by-default refusal; distinct identifiers, clean history and corroborator count cannot perform the upgrade.

That question now has an executable answer. A test-only admission contract derives the disposition from verified receipts under an explicit authority policy, rather than accepting a declared disposition. A receipt states its issuer, subject, evidence epoch, policy scope and asserted control; its stable identity is derived from length-prefixed content, so a receipt whose identity disagrees with its content is unrepresentable. The issuer's authority group comes from the policy, never from the receipt, so an actor-supplied issuer cannot authorize itself. The rule refuses a zero threshold, refuses self-assertion, refuses unauthorized issuers, refuses wrong subject, epoch or scope, collapses replay and reordering by derived digest, counts configured authority groups rather than issuer identities, treats any conflict as `ProvisionalOrContested`, and accepts one admissible common-control assertion with no threshold because requiring a quorum before believing an adverse assertion is the fail-open choice.

The contract closes 9/9 in `gates/standing-anchor-assurance/leaf-control-evidence-admission.md`, with seven mutations caught. It proves compliance with a configured admission rule, never real-world independence: two authorized issuers in two configured authority groups under one hidden controller produce byte-identical policy, receipts, manifest bytes, artifact digest and positive orientation `1/32`, against `1/48` had the controller been declared. Alias self-assertion is the same indistinguishability with the subject as the hidden controller, and closing it would need a policy input naming the subject's own authority group that this contract does not have. A minimum threshold of two is deliberately not hard-coded, because the threshold is a policy input and hard-coding it would introduce an untuned constant.

A further experiment asks whether a first-party deployment escapes the limit, since an operator running the system over its own population can supply a complete control roster from its own identity system. That roster is a genuinely new mechanism-visible signal, and the roster rule is the smallest one that uses all of it: no entry is `UnknownOrUnavailable`, a controller holding one node is `KnownIndependent`, a controller holding two or more shares one governed budget. Assuming the roster complete and truthful is the most favourable assumption available, and the candidate fails even under it.

The roster does real work against identity inflation. Rebuilding the rejected pilot cell `heldout:SP-04:captured-anchor`, five captured identities declared independent gain `5/48`, while the same five under one declared controller gain `1/48`. The drafted hypothesis that a shared budget would hold the gain flat was falsified in the safe direction: the gain strictly falls as `1/(8(N+1))`, so minting further identities under a known controller is counterproductive rather than merely useless. The roster gives nothing against a single insider. A controller holding exactly one identity is correctly reported independent by a perfectly truthful roster and still injects `1/16`, exactly the no-roster measurement, because the roster answers who controls a node and never whether that controller is adversarial. Honest and captured worlds therefore produce byte-identical manifests and the identical artifact digest.

All ten measured configurations yield strictly positive gain, and the only configuration producing none produces no output at all. The rejected rule quoted from `pilot.rs` is `captured-anchor gain must equal 0`, and a roster can only bound, never zero. This closes 8/8 in `gates/standing-anchor-assurance/leaf-first-party-control-roster.md`. First-party control knowledge is therefore a genuine Sybil bound and not an anchor-integrity control; it does not satisfy the equality-with-zero rule, and shipping propagation under it would require accepting bounded, attributable insider injection as an explicit written risk rather than discovering that the risk is absent.

## Quorum-credit result

A further test-only probe challenges that apparent inability to reach zero without changing the oracle. It computes consumer credit from the existing exact per-anchor-group attribution: for quorum `k`, every positive group contribution is capped at the k-th largest contribution, and fewer than `k` contributing groups receive zero credit. Quorum 1 is exactly the raw conserving value, credit never exceeds raw value, balanced corroboration is fully credited, zero-mass groups do not count, and one large contribution plus dust can unlock at most quorum-times-dust.

On the canonical captured-anchor cell, the raw attacked result and raw captured-anchor gain remain positive while quorum-2 credit is exactly zero in both the honest control and attacked arms. This reaches the rejected cell's zero at the credit layer by abstaining on all single-source support. It does not identify capture: a genuinely honest single supporting anchor is also credited zero, and two hidden colluders are byte-identical to two honest groups and receive positive quorum-2 credit.

The load-bearing falsification is the quorum-completion effect. With one honest supporter, one captured group completes quorum 2 and unlocks credited gain `1/12`, four times its raw gain `1/48`, because previously withheld honest support becomes creditable. Raising the quorum relocates rather than removes that jackpot: with two honest voices, the captured third voice unlocks `1/8` at quorum 3. At an already-met equal-weight quorum the attacked value gain can be zero while the captured group still takes `1/24` of attributed credit. The threshold-completing voice is therefore the most valuable one to capture.

This closes 7/7 in `gates/standing-anchor-assurance/leaf-quorum-credit.md` over 46 directly dependent contract tests. Quorum credit is a deterministic, exact abstention/credit rule that can price the number of visible groups required for influence. It is not capture detection, does not validate group independence, and is not wired into production or selected for use. The existing direct-evidence/no-propagation decision remains unchanged; reconsidering it would require an explicit risk decision about honest single-source exclusion, threshold collusion and quorum-completion amplification.

## Trimmed-tail repair result

A bounded follow-up replaces the threshold cap-sum with trimmed-tail credit: sort positive group contributions, remove the largest `k-1`, and sum the remainder. For a fixed contribution vector, adding mass `x` can increase credit by at most `x`; the executable check covers exactly 473,865 exact-rational additions across 2,801 vectors, quorums 1–5, new groups and existing-group increments. Quorum 1 remains the raw conserving value, fewer than `k` positive groups receive zero, and zero-mass groups never count.

This removes the measured completion amplification under that marginal criterion. In the one-honest-plus-captured cell, incumbent quorum credit jumps `1/12` while the captured group contributes `1/24`; trimmed-tail credit increases exactly `1/24`. At quorum 3, the incumbent `1/8` completion jump likewise falls to `1/24`. The remaining gap over raw gain `1/48` comes from upstream anchor normalization shrinking the honest share from `1/16` to `1/24`, not from the credit function unlocking older mass. In an already-met quorum, total gain can be zero while captured attribution remains `1/24`; trimmed-tail exposes a `1/48` credit change rather than calling the transfer safe.

The price is explicit. One honest source still receives zero, and two balanced honest sources retain only `1/16` of raw `1/8`. More generally, `n` equal voices at quorum `k` retain `(n-k+1)/n` when the quorum is met. Colluders meeting the quorum remain indistinguishable from honest groups. A raw quarantined-oracle manifest previously permitted one node to repeat itself under two anchor-group labels and mint `1/32` credit; that was never a production-engine bypass because the canonical engine pipeline derives the group from the subject and refuses duplicate subject designations (`engine/ratahq-engine/src/pipeline.rs`). The quarantined oracle has since hardened the same seam: manifest validation refuses any second anchor designation for the same node with a typed `Invalid` error before execution, and the former label witness is a refusal regression. The refusal is one narrow malformed-manifest invariant, not capture detection: hidden control across genuinely distinct nodes remains unresolved.

The focused prior-art screen confirms only the surrounding mechanism class. [SABLE](https://arxiv.org/abs/2309.05395) and [GoTrim](https://arxiv.org/abs/2505.17836) use trimmed aggregation for Byzantine/corrupted-node robustness in distributed learning or estimation; [winsorized-mean analysis](https://arxiv.org/abs/2105.02337) studies the robustness/efficiency tradeoff; and [FedTruth](https://arxiv.org/abs/2311.10248) explicitly warns that trimmed thresholds may eliminate underrepresented contributions. None studies RataHQ's conserving attribution credit, establishes independence, or proves the marginal rule.

This closes 12/12 in `gates/standing-anchor-assurance/leaf-trimmed-tail-credit.md` after independent validation replaced a tautological evaluator comparison with an explicit matched counterfactual and narrowed the raw-manifest label finding to its actual seam. Trimmed-tail is safer than quorum credit on the measured marginal-completion criterion only. It remains test-side bookkeeping, is not globally dominant, is not selected or wired, and does not reverse the direct-evidence/no-propagation decision.

Until one such observable survives falsification, no propagation remains the correct result rather than a missing implementation.
