---
type: Prior Art Review
title: Standing comparator execution research
description: Brownfield evidence and exact contract for seven synthetic-only standing comparators and independent honest worlds.
tags:
  - trust
  - standing
  - simulation
  - research
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing comparator execution research

> **Historical, 2026-12-24.** The code, fixtures, commands and evidence files this card names were removed from the repository together with the rejected candidate. They remain in git history up to commit `e7e885c`. No command below can be run from a current checkout.

## Mode and decision packet

**Brownfield decision:** add narrow comparator and world modules behind one shared typed evidence interface in the existing Rust oracle; do not rewrite the oracle or modify pilot 1. Success means seven exact deterministic baselines, independently generated synthetic truth/outcomes, explicit missingness and uncertainty, and ordered quarantined artifacts. Non-goals are learned thresholds, field validation, real-person ranking, service/persistence work, production selection or authorization, and held-out execution before a successor preregistration is frozen.

Repository facts constrain the seam: `experiments/standing-propagation-oracle/src/rational.rs` already supplies arbitrary-precision `Rational`; `src/model.rs` carries canonical dependency IDs and ordered map types; the oracle emits `production_authorized=false`; and `fixtures/falsification-pilot-v1.*` plus `tests/pilot_report_contract.rs` preserve the rejected pilot. Compatibility therefore requires additive modules, no schema reinterpretation of pilot artifacts, canonical serialization, and a rollback that removes only successor comparator/world registrations.

## Search and isolated evidence map

The [search ledger](../references/standing-comparator-arxiv-search-ledger-2026-08-28.md) records three exact no-widen API searches across `cs.SI`, `cs.CR`, `cs.AI`, and `cs.DC`, all years, with counts `5/5/5`, `1/0`, and `1`. It is a bounded, non-exhaustive inventory. Three separate readers inspected one finalist each at full-text level.

Scores are `relevance / practicality / inspected evidence / constraint fit / brownfield fit`, each 0–10.

| Approach and source | Isolated reading | Score | Strength | Source-specific trap |
| --- | --- | --- | --- | --- |
| Evidence and uncertainty — [Skoric, de Hoogh, Zannone, `1402.3319v2`](https://arxiv.org/abs/1402.3319v2) | Maps positive/negative evidence to `(b,d,u)=(p,n,2)/(p+n+2)` and a fixed atomicity expectation; consensus is valid only for independent evidence. Borrow the exact `BayesianDirect` prior and uncertainty, not the full network flow. | `9 / 9 / 8 / 10 / 9` = **45/50** | Exact evidence semantics expose uncertainty and make dependency double counting visible. | Shared ancestry invalidates naive consensus; treating copied evidence as independent manufactures confidence. |
| Bounded paths — [Pal, Banerjee, Jenamani, `1809.03758v1`](https://arxiv.org/abs/1809.03758v1) | Uses directed weights in `[0,1]`, enumerates simple paths through `Lmax`, scores candidates and chooses the best path. Its influence thresholds reduce work and recover about 70% of paths on two datasets while preserving reported recommendation accuracy. Borrow bounded enumeration; reject thresholds. | `9 / 9 / 7 / 9 / 10` = **44/50** | Directly supplies a transparent hard-depth best-path baseline. | Path search grows exponentially with depth; influence-threshold pruning introduces a tuned cutoff not allowed here. |
| Topology-sensitive transitivity — [Richters, Peixoto, `1012.1358v3`](https://arxiv.org/abs/1012.1358v3) | Max-product best paths are transparent but optimistically select one route; averaging all paths can collapse values, while EigenTrust-style normalization loses absolute information and can count loops. Anchor/community topology changes who benefits. Borrow a reversible max-product baseline and topology-varied worlds. | `8 / 8 / 8 / 9 / 9` = **42/50** | Identifies concrete path and normalization failure modes that the comparison must expose. | Topology is part of the result: authority- and community-centered structures can favor different populations, so one synthetic graph cannot validate a method. |

These scores select a synthesis, not a paper winner: exact typed evidence from the first source, bounded path enumeration from the second, and topology-sensitive counter-worlds from the third.

## Frozen shared evidence and output contract

All methods consume one canonical, schema-versioned `ComparatorInput`: ordered synthetic node/anchor IDs; eligible affirmative direct observations only; each observation's exact `p`, `n`, optional missing reason, source/target, and canonical `dependency_id`; and only parameters declared for that method. Duplicate identical dependency records collapse before every comparator; conflicting payloads for one dependency are invalid and quarantined. Ineligible, adverse, unknown or missing observations never become positive edge weight or zero-valued evidence.

Every method emits the same ordered record: `orientation: Option<Rational>`, exact `uncertainty`, canonical contributing `p_total` and `n_total`, `abstained`, explicit missing-reason counts, method/schema version, ordered dependency trace, `publication_state=quarantined-synthetic-experiment`, and `production_authorized=false`. Values are exact; there is no float conversion, learned coefficient, post-result cutoff or implicit default. Unless a formula below states otherwise, `u=1/(p_total+n_total+1)` over the canonical evidence actually admitted by that method; abstention with no admitted evidence has `u=1`.

### Exact comparator formulas

Let `E_f` be canonical eligible direct observations about focal node `f`; `p=sum p_e`, `n=sum n_e`; and `q_e=p_e/(p_e+n_e)` only when `p_e+n_e>0`.

| Comparator | Frozen semantics and uncertainty | Status |
| --- | --- | --- |
| `ZeroStart` | `orientation=None`, `p=n=0`, `u=1`, `abstained=true`, irrespective of graph input. | Project control; no source formula claimed. |
| `DirectEvidenceOnly` | For focal direct empirical evidence, return `p/(p+n)` when `p+n>0`; otherwise abstain. Set `u=1/(p+n+1)`. No graph read. | Project derivation. |
| `BayesianDirect` | Fixed `Beta(1,1)`: orientation `(p+1)/(p+n+2)`; `u=2/(p+n+2)`; atomicity/base rate `1/2`; no graph read. With `p=n=0`, abstain and report `u=1` rather than presenting the prior as evidence. | Borrowed narrowly from EBSL's evidence/opinion mapping. |
| `NoPropagationEvidenceSummary` | Always `orientation=None` and `abstained=true`; report only canonical authorized `p`, `n`, missing-reason totals and `u=1/(p+n+1)`. | Project audit control. |
| `SimpleEligibleAggregate` | Deduplicate dependencies, select eligible direct community observations of `f`, and return the exact arithmetic mean `(sum q_e)/|E_f|`; abstain when empty. It does not traverse an observation made about an intermediary. | Project transparent aggregate; no transitivity. |
| `PlainPPR-EigenTrust` | After dependency canonicalization, set positive eligible edge weight `w_ij=q_e`; normalize each nonempty source row `M_ij=w_ij/sum_j w_ij`; replace a dangling row with the exact anchor distribution `a`. With preregistered restart `alpha` and fixed iteration count `K`, use `v_0=a`, `v_{t+1}=alpha*a+(1-alpha)*v_t*M`; return `v_K[f]`. No candidate clip, hard depth, dependency-class discount or convergence threshold. | Reversible project baseline representing the normalization family criticized in `1012.1358v3`. |
| `BoundedDepthPath` | Enumerate node-simple, dependency-simple eligible affirmative paths from an anchor `s` to `f` with `1 <= length <= D`; score `a_s * product_e q_e`; return the maximum score. `D` is a hard preregistered integer, never tuned; no dependency may repeat; equal scores select the lexicographically smallest ordered `(node IDs, dependency IDs)` path. Abstain if no path exists. | Bounded synthesis from `1809.03758v1`, with dependency safety imposed by the repository. |

For `SimpleEligibleAggregate`, uncertainty uses its admitted canonical observation totals. For `PlainPPR-EigenTrust`, it uses all canonical evidence admitted to the normalized matrix. For `BoundedDepthPath`, it uses only canonical evidence on the selected path. Orientation is a comparator output for synthetic evaluation, never a production probability or authorization.

## Honest-world construction contract

Construction order is one-way:

1. Generate latent proposition truth and utility outcome labels from the world seed.
2. Generate topology, anchors and cohort/domain labels from separate domain-separated seed labels; these generators cannot read latent truth.
3. Only the observation channel may read truth, adding preregistered exact noise and missingness to produce `p/n` evidence and dependency identities.
4. Only after immutable world and evidence artifacts exist may the evaluator read both and compare outputs.

Cohort membership is evaluation metadata, never an input feature. Every world has a matched seed/spec partner and covers: independent honest observations; sparse/cold-start newcomers; an affected-party-defined marginalized cohort with differing access/missingness but no truth read by topology; dense legitimate teams; and reciprocal rings paired with a legitimate dense team so reciprocity is not equated with wrongdoing. Missing observations remain missing.

This construction directly tests the papers' traps: shared-evidence double counting, exponential depth pressure without introducing a threshold, max-path optimism, all-path collapse, normalization's loss of absolute magnitude/loop sensitivity, and topology-dependent benefit.

## Selected brownfield path

Add three narrow modules in sequence: (1) the canonical typed comparator input/output contract and validation; (2) the seven comparator implementations behind that interface; (3) the one-way synthetic world/observation/evaluator seam. Reuse `Rational`, canonical ordering and existing quarantine fields. Do not rewrite `oracle.rs`, change pilot fixture bytes, add a service/database/network dependency, or let successor schemas deserialize as pilot schemas.

The first step is characterization: hash and replay the pilot fixtures, then add contract tests for dependency deduplication, missingness, exact formulas and ordered output before registering a comparator. Next implement nonpropagating methods, the simple aggregate, fixed-iteration PPR, then bounded path; add worlds only after comparator validation is stable.

Verification requires exact formula examples; invalid/conflicting dependency rejection; input-permutation byte equality; zero evidence/disconnected/ineligible cases; duplicate dependency and repeated-path defenses; fixed-iteration and hard-depth checks; no topology/truth/cohort leakage; matched world reproduction; `production_authorized=false`; warning-free locked Rust tests; and byte-identical pilot report replay.

Rollback is deletion/disablement of only the successor comparator/world registrations and their new modules. The unchanged pilot executable, fixtures and direct/no-propagation safe state remain authoritative; no data migration or reinterpretation is permitted.

## Rejected alternates and avoid list

- Full EBSL flow loses because independence cannot be assumed merely from graph shape; only its direct Bayesian evidence mapping is borrowed.
- The paper's influence-threshold heuristics lose because the experiment forbids learned or tuned thresholds.
- Unrestricted depth and all-path aggregation lose because work is unbounded and repeated/weak paths can distort the result.
- Floating-point, convergence-tolerance and learned baselines lose because they prevent exact deterministic comparison and invite post-result tuning.
- A broad oracle rewrite loses because the existing exact/quarantine/pilot boundary is compatible and rollback should remain local.

**Load-bearing risk:** even dependency-simple max-product can be optimistically biased by selecting one favorable path, while PPR can obscure absolute support through normalization. Both are deliberately comparators, not proposed production mechanisms.

**Open evidence question:** under the frozen independent and topology-varied worlds, does any graph comparator improve proper loss and coverage over direct evidence without worsening newcomer/marginalized-cohort error or confident-error rates? The papers do not answer this for the repository's exact contract; only a preregistered successor experiment can.
