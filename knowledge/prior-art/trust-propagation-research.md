---
type: Research Synthesis
title: Trust propagation research
description: Four verified papers constrain transitivity, scoped credentials, formal attack reasoning, pretrust, and bounded influence without selecting a production algorithm.
tags:
  - prior-art
  - trust
  - propagation
status: draft
---

# Trust propagation research

This synthesis records a NeuroArxiv brownfield search performed before the trust-ledger rebase. Thirty-two candidate records were screened and four full texts were used as finalists. Paper evidence below is separated from RataHQ synthesis so the project does not turn a cited mechanism into an inherited decision.

## 1012.1358v3 — Trust transitivity in social networks

**Paper evidence:** the work models trust propagation through paths and examines how attenuation and network topology affect inferred pairwise trust. It also shows that a global propagation model needs some nonzero absolute-trust source rather than deriving trust from nothing. Its scalar trust model and proposed PGP-style weights are simplifying assumptions, not validated RataHQ parameters.

**RataHQ synthesis:** preserve recipient-relative paths, attenuation, and explicit anchors. Do not infer that one scalar transitivity law works across edge types or domains.

## 2308.01539v1 — Verifiable credential trust propagation

**Paper evidence:** VCTP demonstrates scoped propagation using verifiable credentials for personal issuers, authorities, proxies, and approval relationships. The proof of concept shows that credential-carried scope can constrain delegation. Its blockchain hierarchy and limited revocation, collusion, and deployment evidence do not establish a complete trust substrate.

**RataHQ synthesis:** credentials can represent typed authority and delegation edges, but credential validity is not truth and a blockchain is not implied.

## 1607.02232v1 — A formal framework for trust systems

**Paper evidence:** the framework uses trust-labeled transition systems and model checking to reason about system behavior. The threat vocabulary includes bad-mouthing, ballot stuffing, collusion, on-off behavior, Sybils, and whitewashing.

**RataHQ synthesis:** model important policy and lifecycle transitions as explicit states and use adversarial scenarios as acceptance tests. Formal verification can later test a selected mechanism but does not choose the mechanism.

## 2211.01179v3 — Solidago

**Paper evidence:** Solidago combines pretrust and vouches in a modular scoring approach, emphasizes bounded influence through Lipschitz-style resilience, and reports deployment experience through Tournesol. Its global-score setting and chosen pretrust policy are specific to that system.

**RataHQ synthesis:** modularity, visible pretrust, and bounded influence are desirable. RataHQ still needs contextual outputs, anchor governance, semantic routing, and a no-universal-rank law.

## Combined constraints

The papers jointly support an evidence-grounded path: a global typed substrate with contextual projections, explicit anchors, attenuated propagation, bounded influence, lifecycle-aware edges, and adversarial testing. They do not prove that PageRank, EigenTrust, one Markov formula, blockchain credentials, or a global human score is correct for RataHQ.

The first implementation experiment should compare zero-start, direct-only, simple community aggregate, and typed restartable-walk baselines on the [stress scenarios](../trust/stress-scenarios.md). Verification should measure cold-start utility against later direct experience, seed sensitivity, attack gain, semantic leakage, explanation fidelity, and disparate impact.
