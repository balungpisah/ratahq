---
type: Research Synthesis
title: Trust propagation research
description: Four verified papers constrain transitivity, scoped credentials, formal attack reasoning, pretrust, and bounded influence without selecting a production algorithm.
tags:
  - prior-art
  - trust
  - propagation
status: draft
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: prior_art_supported
---

# Trust propagation research

> **Historical constraint study, superseded for current selection.** This 32-record/four-finalist study remains the lineage for early constraints but did not select a method. The newer [37-source Stage 11 research](standing-propagation-selection-research.md) is authoritative for the current experiment-only disposition and preserves 31 arXiv-screen records, six direct sources and seven isolated reads. Neither study is empirical RataHQ validation.

This synthesis records a NeuroArxiv brownfield search performed before the trust-ledger rebase. Thirty-two candidate records were screened and four full texts were used as finalists. Every statement below carries one evidence label so a cited mechanism cannot silently become an inherited product decision:

- **Source-supported:** the named paper directly supports the statement within the paper's own model, data, and scope.
- **RataHQ synthesis:** the project derives a design constraint by combining source findings with RataHQ's conceptual commitments; the papers did not test the RataHQ system.
- **Untested intuition:** a proposed product benefit or mechanism remains unsupported until preregistered evaluation.

## 1012.1358v3 — Trust transitivity in social networks

**Source-supported:** the work models directed pairwise trust propagation through paths and examines how attenuation and topology affect inferred trust. It emphasizes the trust placed in the source of a path and criticizes global stochastic-normalization and loop-counting behaviors in alternative models. Its scalar model and PGP-style weights are assumptions inside that proposal, not validated RataHQ parameters.

**RataHQ synthesis:** preserve recipient-relative paths, attenuation, and explicit anchors. Do not infer that one scalar transitivity law works across edge types or domains.

**Untested intuition:** a typed or restartable graph will improve RataHQ cold starts. The paper does not establish typed, contextual, signed, global-standing, Sybil-resistant, or calibrated human-reliance behavior.

## 2308.01539v1 — Verifiable credential trust propagation

**Source-supported:** VCTP demonstrates scoped credential and delegation relations among personal issuers, authorities, proxies, and approval relationships in a specific SSI/blockchain hierarchy. Its proof of concept shows one way credential-carried scope can constrain that delegation.

**RataHQ synthesis:** credentials can represent typed authority and delegation edges, but credential validity is not truth and a blockchain is not implied.

**Untested intuition:** those credential relations can safely participate in a general social trust substrate. The paper does not establish claim truth, general community trust, cross-domain meaning, mature revocation, collusion resistance, or recipient-relative quantitative scoring.

## 1607.02232v1 — A formal framework for trust systems

**Source-supported:** the framework defines trust-labeled transition systems and shows how formal specification and model checking can be used to reason about trust-system behavior. Its threat vocabulary includes bad-mouthing, ballot stuffing, collusion, on-off behavior, Sybils, and whitewashing.

**RataHQ synthesis:** model important policy and lifecycle transitions as explicit states and use adversarial scenarios as acceptance tests. Formal analysis could later test a selected mechanism but does not choose one.

**Untested intuition:** a formal model will validate RataHQ's policies or real-world safety. The paper reports no completed verification, deployment evidence, ledger semantics, or empirical safety result for this project.

## 2211.01179v3 — Solidago

**Source-supported:** Solidago combines explicit pretrust and vouches in a modular scalar scoring approach, describes Lipschitz-style bounded-influence properties for particular modules, and reports deployment experience through Tournesol. Its global-score setting and pretrust policy are specific to that system.

**RataHQ synthesis:** modularity, visible pretrust, and explicit influence bounds are useful constraints to test. RataHQ still needs contextual outputs, anchor governance, semantic routing, and a no-universal-rank law.

**Untested intuition:** module-level bounds will yield end-to-end coalition resistance or fair RataHQ reliance. The paper does not establish contextual interpersonal trust, governed domain anchors, semantic routing, direct-experience calibration, or full-system attack resistance.

## Evidence-bounded conclusion

**Source-supported:** the papers provide separate prior art for directed pairwise paths and attenuation, scoped credential/delegation relations, formal state-and-threat reasoning, modular pretrust, and particular bounded-influence properties.

**RataHQ synthesis:** any candidate should preserve typed object and dependency roles, explicit anchors, semantic eligibility before reach, lifecycle re-derivation, bounded influence, and adversarial evaluation. This is a conservative design synthesis, not a joint empirical result from the papers.

**Untested intuition:** a global typed substrate, contextual projection, Markov walk, or any propagation method will produce useful and legitimate cold-start trust. The literature does not prove that PageRank, EigenTrust, blockchain credentials, one Markov formula, or a global human score is correct for RataHQ.

Testing must follow the [propagation falsification protocol](../trust/propagation-falsification-protocol.md): preregister independent outcomes, baselines including **no propagation**, graph families, attacker budgets, minimum useful benefit, rejection thresholds, fairness and exclusion, semantic leakage, and explanation fidelity. Recipient-local direct experience is not automatically an independent validation label.

The resulting decision selects only [`ContextualTypedLipschiTrust-Exp-1`](../trust/standing-propagation-method-selection.md) for offline and non-person-affecting shadow falsification. The newer research is complete accounting of its bounded fetched inventory and direct-source additions, not complete literature coverage; threat/monitoring evidence is not ranked as an algorithm candidate. The [first cold-review reconciliation](standing-propagation-cold-review-reconciliation.md) preserves that correction. The [renewed reconciliation](standing-propagation-renewed-cold-review-reconciliation.md) retains the research disposition while recording that lawful semantic coordinates, contribution denominators and one-layer governed state are RataHQ synthesis obligations, not claims established by prior art. It does not select production propagation: the only authorized production-target disposition is direct evidence/no propagation, no implemented production surface is claimed, and the direct/no-propagation baseline may win the experiment.
