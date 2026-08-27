---
type: Model
title: Semantic routing
description: Versioned vocabulary relations constrain which trust paths are eligible before any propagation method determines their reach.
tags:
  - ontology
  - trust
  - semantics
status: draft
---

# Semantic routing

Trust can travel safely only when the relationship between its source meaning and requested meaning is explicit. RataHQ therefore treats semantic routing as an eligibility layer before propagation: **ontology determines where trust is allowed to travel; propagation determines how far it travels.**

## Routing inputs

A routing decision considers:

- source and target concept identifiers with vocabulary-pack versions;
- edge or assertion type, not only its domain label;
- relation type such as exact match, narrower, broader, prerequisite, related, or expressly incompatible;
- direction, since semantic relations are not always symmetric;
- mapping provenance, steward, evidence, confidence, and effective dates;
- reliance purpose, requested inference, and authority; and
- whether the path crosses a vocabulary, community, application, or identity boundary.

Hierarchy alone is insufficient. A broader occupation group does not prove every narrower competence. A skill related to an occupation does not make the occupation holder proficient without supporting evidence. A community role may share language with an occupation while carrying different authority and conditions.

## Routing outcomes

An edge may be eligible without attenuation, eligible with declared attenuation or extra evidence, eligible only for discovery but not a consequential conclusion, or ineligible. “Unmapped” means no route has been justified; it does not mean irrelevant, false, or low quality.

Semantic paths are included in the reason trace. A recipient can see whether a result relies on exact concepts, hierarchy roll-up, cross-vocabulary mapping, or an app-local temporary term. A mapping update produces a new derivation version and can make earlier projections stale.

## Domain packs, not one total ontology

RataHQ expects multiple governed vocabulary packs: occupational, community roles, public service, mutual aid, creative practice, safety, and other domains may require different stewards and relations. A thin common envelope allows them to coexist without forcing all social meaning into one tree. [ESCO](esco-vocabulary-pack.md) is the principal occupational starting point, not the universal ontology.

The exact representation language, mapping algorithm, and attenuation schedule remain open. Learned mappings may propose candidates but cannot silently become consequential routes.
