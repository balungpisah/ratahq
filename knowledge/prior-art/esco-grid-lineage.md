---
type: Lineage
title: ESCO and domain-routing lineage from Grid
description: Grid's ESCO-first domain packs and ISCO-08 hierarchy are retained as semantic-containment prior art while exact RataHQ ontology decisions are reopened.
tags:
  - prior-art
  - grid
  - ESCO
status: stable
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: consumer_testimony
---

# ESCO and domain-routing lineage from Grid

Grid's concept notes chose a standard-first, ESCO-first direction, a curated initial subset, stable identifiers and versioning, app-local aliases mapped to canonical parents, and a proposal path for gaps. Its later Rust implementation embedded an ISCO-08 occupation hierarchy—the international classification under which ESCO groups occupations—and added separate Grid trust-context domains such as safety, security, mentorship, and research.

Grid also encoded the decisive containment rule: high global headline standing does not maximize domain endorsement; fame supports recognition, not unrelated expertise. Domain credibility comes from outcomes in that domain, and related-domain travel requires explicit policy. This is the lineage behind the surgeon-to-software-engineer example.

## Retained

- canonical, versioned concepts are preferable to app-local strings for cross-system travel;
- local aliases require explicit mappings before they affect ripple;
- occupation semantics need a public standard and stable identifiers;
- fame, presence, and domain competence remain distinct; and
- domain-pack stewardship and change authority must be explicit.

## Reopened

- ESCO versus ISCO detail and the contents of the first pack;
- how occupational and non-occupational packs coexist;
- mapping approval, expiry, and influence policy;
- whether hierarchy roll-up is valid for each inference;
- propagation formula, weights, and data architecture; and
- the identity and governance of RataHQ's vocabulary stewards.

RataHQ therefore treats ESCO as a [versioned vocabulary pack](../ontology/esco-vocabulary-pack.md), not as a universal ontology or an instruction to clone Grid's domain registry.
