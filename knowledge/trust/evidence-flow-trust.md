---
type: Computation Contract
title: Evidence-flow trust
description: The live trust calculation — a referral chain decides whose testimony counts, the last step weighs favourable and unfavourable evidence into a Beta posterior with a certified lower bound, and every answer is per area and per view or a typed abstention.
tags:
  - trust
  - standing
  - propagation
  - computation
  - live
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: simulated
---

# Evidence-flow trust

This card states the trust calculation RataHQ serves live since 2026-11-10 (method id `ratahq-evidence-flow-trust/1`). The precise specification is `docs/plans/2026-11-10-trust-math-v2.md`; where this card and that file differ, the file is authoritative and this card is wrong. The implementation is `engine/ratahq-engine/src/trust/` (signals, parameters, graph, chain, views, opinion, explanation, number systems) and `engine/ratahq-engine/src/beta.rs` (certified Beta quantile). The service maps ledger records to its inputs in `engine/ratahq-service/src/trust_evidence.rs`, admits governed releases in `engine/ratahq-service/src/trust_release.rs`, and serves `POST /api/v1/passport/trust-opinion` through `engine/ratahq-service/src/trust_opinion.rs`. The decision that made it live, and the risks accepted with it, are in the [live trust risk acceptance](live-trust-risk-acceptance-2026-11-10.md).

It replaces, for production, the standing-mass candidate `ContextualTypedLipschiTrust-Exp-1` of the [method selection](standing-propagation-method-selection.md) and [computation contract](standing-propagation-computation-contract.md). That candidate stays an offline experiment in the quarantined oracle and is not what went live.

## Maturity, stated honestly

The bundle's `mechanism_maturity` axis ends below implementation ([status and readiness](../vision/status-and-readiness.md)), so this card carries `conceptually_selected`. The mechanism is in fact implemented, served, and proven end to end in one scenario: `process_proves_live_trust_opinions_match_an_independent_engine_run` (`engine/ratahq-api/tests/production_consumer_process.rs`) runs the spawned binary against real PostgreSQL, submits evidence through the public route, reads a community and a personal opinion, and requires every number, abstention and explanation entry to equal a separate engine run on a hand-built input. It is not field-tested.

Evidence by claim:

- **Arithmetic** (the published numbers are the specification's numbers): `simulated`, plus an independent review that reproduced every published number with a separate exact implementation and found none wrong. The worked vector of the specification's §9 is pinned (`the_worked_vector_is_reproduced_exactly_from_atoms`); the production number system encloses the exact one on generated inputs (`interval_results_enclose_exact_results_on_generated_areas`); the chain equals the experiment oracle's on equivalent manifests (`experiments/standing-propagation-oracle/tests/engine_trust_chain_cross_check.rs`).
- **Attack bounds**: `simulated`. Each bound below is a test in `engine/ratahq-engine/src/trust/tests/attacks.rs` on synthetic worlds; the same review broke three bounds of the first design, and the corrected design passes them.
- **Usefulness to people**: `reasoned` only. No field evidence exists that these opinions help a member decide well.

## The question and the answer shape

The question, per the specification's §1: *for this area, from this point of view, what does the evidence say about member T, and how sure are we?*

The answer is never one number for a person. It is per area (one `context_id` of one application) and per view, and carries favourable evidence `R`, unfavourable evidence `N`, expected trust `E`, a careful lower bound `L`, uncertainty `U`, a strength band (`none` | `weak` | `moderate` | `strong`), the contributing referees, lineage (method id, release digest, parameter digest, evidence journal head), and — instead of a low value — typed abstentions. It is one part of the passport, separate from the direct-evidence projection, and is never merged with it into one number.

## Functional trust and referral trust

The calculation keeps two relations apart (§2):

- **functional trust** — evidence that T does the thing well in this area;
- **referral trust** — reason to rely on a member's judgement about other members in this area.

The chain carries referral only: it decides whose testimony counts and how much. The last step aggregates functional evidence, and unfavourable evidence enters there and nowhere else. "Unknown" is not "bad": weak evidence and strong evidence differ in the output, and no evidence is an abstention.

## Signal classes

Evidence atoms carry one of five classes, strongest first (`EvidenceClass` in `signal.rs`):

| Class | Meaning (§3) | May build referral |
| --- | --- | --- |
| `outcome-verified` | a real activity whose outcome is known | yes |
| `activity-attested` | first-hand, names an activity | yes |
| `vouch` | first-hand, no activity | yes |
| `hearsay` | relayed | no |
| `interaction` | passive contact | no |

Class weights are governed and ordered `w[outcome-verified] ≥ w[activity-attested] ≥ w[vouch] ≥ w[hearsay] ≥ w[interaction]`. Hearsay and interaction never create or strengthen a referral edge, because they are cheap to farm. Judgement endorsements ("I rely on this member's judgement") feed referral only. Judgement records (an earlier assessment that a real outcome later corroborated or contradicted) set a member's judge reliability.

What the service feeds today (`trust_evidence.rs`, the requesting application's own Active records in the requested context, from sources that are currently admitted members of the application): observation assessments are `activity-attested`, or `outcome-verified` directly when the application's platform handle is their actor; when the counting resolutions all corroborate, they are raised to `outcome-verified` (one corroborated judgement record for the assessor); when they all contradict, the atom is removed (one contradicted judgement record); when they disagree, the assessment stays `activity-attested` with no judgement record. Other assessments and portable claims are `vouch`; typed interaction events are `interaction`. Safety reports and boundary actions never enter; disputed records are counted against their subject and left out; corrected, withdrawn, revoked and erased records are left out; a departed member's records are left out and the member is never named in an explanation. A request may also name other applications of the same tenant in `sources`: their portable claims and assessments about the same person enter at a discount when each has the owner's grant. The mapper also turns `hearsay` and `judgement-endorsement` assessments into inputs, but the public assessment schema does not accept those two meanings, so no client can submit them yet. Members come from the governor-signed continuity roster: an established entry gives the control group as budget key; an admitted member the roster does not name has its own budget key and the `provisional` budget class; a member whose entry declares any other disposition has `unknown` control and may be a target but never a source or referee. The platform handle has its own budget key, the budget class of an independent principal, and is never a target.

## Construction

The specification's §4 is normative; in summary of its rules, not of its formulas: atoms with a future time, an unknown member, an unmapped area, a source of unknown control, or self-evidence (same budget key) are excluded and counted; copies of one `(source, target, polarity, dependency)` collapse to the maximum weight; members of one budget key are one source for the pair cap `K`; one fact counts once, decided at the last step; judge reliability is `q_u = (Wq·q0 + c_u) / (Wq + c_u + x_u)`; referral weight is built only from the source's own first-hand evidence, `b_su = (r¹_su + e_su) / (r¹_su + e_su + n¹_su + W)` and `ω_su = b_su · q_u`; the row budget scales by favourable first-hand evidence alone, `b̂_su = (r¹_su + e_su) / (r¹_su + e_su + W)`, `P_su = ω_su · min(1, B_b/Ĥ_b)`, so lowering one entry never raises another and nothing is renormalised upward. Read §4.1–§4.7 for the exact definitions of every symbol.

## The chain

Quoted from §5:

```
x⁰ = clip(ρ·a)
yᵏ = ρ·a + (1−ρ)·δ·Pᵀ·xᵏ⁻¹        k = 1..D
xᵏ = clip(yᵏ),   clip(y)_u = min(C, y_u)
π  = xᴰ
```

There is no final renormalisation; distance, row and clip sinks reconcile exactly. Because clipping scales everything at one node by one factor, the per-seed-group decomposition `Σ_g π^(g) = π` is exact at cost `O(D · edges · groups)`, with no path enumeration. The referee weight is `h_gu = π^(g)_u / (ρ · a_g / n_g)` and `g_u = min(1, q-th largest h_gu over groups)`; a seed has `g = 1`. With quorum `q`, `q − 1` captured anchor groups alone give a member no weight. The implementation evaluates a sparse frontier, so a personal view costs only the edges it reaches; it equals the dense iteration exactly.

## The last step, both polarities

Quoted from §6: for target `t`, each dependency and each polarity is one fact, counted once at the weight of its most trusted reporter:

`R_t = Σ_{d favourable} max_j (g_j · ŵ_jd)`,   `N_t = Σ_{d unfavourable} max_j (g_j · ŵ_jd)`

Posterior: `α = W·β0 + R_t`, `β = W·(1−β0) + N_t`. `E = α/(α+β)`; `M = R_t + N_t`; `U = W/(W+M)`; `L` = the `τ`-quantile of Beta(α, β). Copies of a fact by members with less weight — any number of members with weight zero included — change nothing. The explanation credits a fact to the reporter that attains the maximum.

`L` comes from the certified quantile of §8 (`beta.rs`): `I_x(a,b) = A / (A + C)` with `A = F(a+b,1;a+1;x)/a` and `C = F(a+b,1;b+1;1−x)/b`, evaluated as outward-rounded enclosures and bracketed by bisection; a bracket wider than one grid step withholds `L` as `arithmetic-unavailable`. Published decimals round in the direction that claims less trust: `R`, `E`, `L` down; `N`, `U` up.

## The opinion and its abstentions

An opinion is `R`, `N`, `M` (published as `evidence`), `E`, `L`, `U` and the band from `M`, or abstentions. The engine's abstentions (`Abstention` in `opinion.rs`) are `no-evidence`, `insufficient-evidence` (`M < M_min`), `no-reachable-referee` (evidence exists but every reporter has `g = 0`), `target-unknown`, `resource-budget-exceeded`, and `arithmetic-unavailable` (only `L` is withheld). The service adds `release-unavailable` (a release is configured for this application and context and cannot serve: outside its window, an anchor or verifier that is not an Active member with an established continuity entry, or one of these or the decay bucket changing during the read), `viewer-control-unknown` (the continuity roster declares a disposition other than established for a personal view's viewer, so whose budget the viewer's reports spend is unknown) and `no-platform-attestation` (a community view under the defaults that the platform has not seeded). With no release configured the built-in defaults apply; see *What is governance*.

**An abstention is not a low value.** Every value it withholds is absent from the answer, never zero, and the explanation's numbers are withheld with it so the values cannot be reconstructed.

## The two views

- **Community** — seeded at the application's platform handle alone under the defaults (one group, quorum 1), or at a configured release's governed anchors with their groups and raw weights, under its anchor quorum. The chain run depends only on the graph and the anchors, so the service runs it once per cached graph and each new target costs the last step.
- **Personal** — seeded at one viewer alone (one group, weight 1), an Active member of the calling application. Only members the viewer has first-hand evidence about, and the members they in turn speak for, carry weight. It runs per request on the same cached graph.

Both are authorized like the passport projection: the target must have presented an owner-presentation grant to this recipient for this purpose over a period containing the requested period and the serving time.

## Attack bounds, as the specification states them

The specification's §10 states seven bounds, each a test obligation. Quoted, without their test descriptions, for the *honest region* (members reachable from the seeds without passing a member the attacker controls) and an *attack edge* (a referral edge from an honest member to an attacker-controlled one):

1. "**Fake accounts cannot create weight, and cannot erase an honest report.** Fake members with no attack edge have `π = 0`, `g = 0`: their evidence counts zero, whatever their number and however they vouch for each other; and when they copy an honest member's report (same dependency) the honest report still counts in full (§6: the most trusted reporter decides). With attack edges of total weight `ε = Σ P_su·x_s` into the attacker's region, the total referee mass of the whole region satisfies `Σ_{u∈region} π_u ≤ c·ε / (1 − c)` with `c = (1−ρ)δ`, for 1, 10, 100 or 1,000 fake members alike. The evidence the region can deliver about one target does grow while the attacker spends unused row budget on more accounts, but it is bounded by a constant that does not depend on the number of accounts: with one attacker account `X` whose largest anchor-relative weight is `h_X` (§5; `g_X = min(1, h_X)`), every account behind `X` gets its weight through `X`'s row, whose sum is at most `B`, so `delivered ≤ K · h_X / (1 − c·B)`."
2. "**One person, one budget.** Splitting one controller into `k` accounts under one `budget_key` delivers at most the pair cap `K` to a target and at most `B` outgoing referral in total."
3. "**Praise rings are bounded by what enters them.** Mutual favourable evidence inside a ring lets mass recirculate, but only the mass that honest members send in: with inbound weight `ε` as in (1), the ring's total referee weight stays `≤ (1−ρ)δ·ε / (1 − (1−ρ)δ)` however much the ring praises itself, and it is 0 when `ε = 0`."
4. "**Copies and hearsay do not multiply or divide.** `n` relays of one dependency deliver exactly what its most trusted reporter delivers alone."
5. "**A captured anchor below quorum gives nothing.** With quorum `q`, members reached only by `q − 1` anchor groups have `g = 0`."
6. "**An unfavourable report raises nobody.** A report about `T` by `R` adds at most `g_R·K` to `N_T`. It lowers `P_RT` and no other entry of any row moves (§4.7), so no member's referee weight increases; where `R` was a path to `T`, `T`'s own weight as a referee falls and what `T` speaks to can only lose weight. It never creates unfavourable evidence about anyone but `T`."
7. "**New judges start small.** A member with no judgement record relays at most `q0` of the reliance placed in them; contradicted judgements lower it."

The tests are `bound_1a_…` through `bound_7_new_judges_start_small` and `zero_weight_copies_do_not_shrink_an_honest_report`.

### Known limits

Quoted from §11, unabridged:

- "An anchor's own testimony counts in full (`g = 1`) whatever the quorum; the quorum protects only members reached through anchors. Unequal seed weights inside a group let a heavy anchor's vouch count for more than a light one's. Anchors are governance."
- "Stability of `h` under revocation of an unrelated anchor holds while no clip is shared with the revoked group."
- "An attacker whom honest members genuinely trust can deliver up to about `1/(1 − (1−ρ)δB)` times what its one account could, by spending its own referral budget on further accounts (bound 1)."
- "A patient attacker who earns real first-hand trust from honest members, then misuses it, is not stopped by structure; time decay and outcome-verified unfavourable evidence limit the damage."
- "A new account starts at "not sure", not at its owner's old record, unless person continuity links the accounts. Person continuity is the identity layer's job, not this arithmetic's."
- "Summing evidence across referees assumes their observations are independent once shared dependencies are collapsed. Colluding referees are bounded by budgets, the quorum and the chain, not eliminated."
- "With no judgement records every judge has `q0`; referral then rests on favourable experience alone."
- "A platform's anchors and parameters are governance. Captured anchors give captured results; the quorum only raises the cost."
- "Area mapping factors are declared, not learned."
- "The numbers are a decision aid for the member who asks. They do not decide for that member."

## What is governance

The division of authority, as the owner put it on 2026-11-10: "the counting is Ratahq domain, the data feeding is platforms. so they can just directly use it without additional config." RataHQ owns the counting rules; the platform is the authority for the evidence in its own application; anchors, verifiers and parameters are governed inputs that can be set per (application, context). A captured input gives a captured result.

- **No configuration is needed.** With no release for the (tenant, application, context), the service uses RataHQ's built-in, versioned parameter set `ratahq-trust-defaults/1` (untuned first values). The lineage names the parameter digest and whether the parameters are the default or a release's.
- **The platform is its own default anchor and verifier.** Each application has a reserved platform handle derived from its tenant and application ids (`GET /api/v1/evidence/platform-handle`), which its workload may name as the actor of its own evidence. Under the defaults it is the only anchor (one group, quorum 1) and the only verifier. A community view that the platform has not seeded answers `no-platform-attestation`, never a uniform seed over all accounts. The personal view needs no anchor.
- **A release is an optional override** for one (tenant, application, context): a `ratahq-trust-release/1` that the tenant's continuity governor signed, with the complete parameter set, the anchor list (membership handle, anchor group, raw weight; at most 1,024), optionally a verifier list (at most 1,024; the anchors when absent), and an effective window. The operator checks and signs it offline (`ratahq-api trust-release sign`), installs it in the server's runtime catalog (`contextual_evidence.trust_releases`), and the service admits it when it starts; a malformed, digest-mismatched or unsigned release refuses start. A configured release that cannot serve answers `release-unavailable`; the defaults never replace it silently. It is withdrawn by removing it from the catalog and restarting, after which the defaults apply; no other kill switch exists.
- **Anchors** are the community view's seeds ([trust anchors and governance](trust-anchors-and-governance.md)). Their own testimony counts in full.
- **Parameters** are every symbol of §3 (`TrustParameterSet` in `parameters.rs`), validated at admission so that a set that passes never makes the production number system refuse. A release refuses area mapping factors, because the served area is exactly one context.
- **Verifiers** decide which resolutions count: a resolution counts only when its actor is one of the verifiers, is neither the assessment's author nor its subject and shares an established control group with neither, and the outcome it names is Active, in the same application and context, about the same subject, and names this assessment if it names one. Any other resolution, and every `inconclusive` one, has no effect on trust, so the assessed member or an account with no weight cannot refute an honest report.
- **Continuity roster.** Budget keys and control classes come from the governor-signed roster; the arithmetic does not decide who is one person ([identity and influence plurality](identity-and-influence-plurality.md)).

### Pending

Setting a release without an operator and a restart, through a platform-facing route, is designed as a follow-up (`docs/plans/2026-11-10-platform-trust-api.md` §4a) and not built.

