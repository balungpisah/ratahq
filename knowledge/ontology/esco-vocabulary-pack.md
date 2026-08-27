---
type: Prior Art
title: ESCO occupational vocabulary pack
description: ESCO offers occupational semantic containment and portability but cannot serve as RataHQ's universal ontology of people, trust, or community activity.
tags:
  - ontology
  - ESCO
  - occupations
status: draft
normative_stability: mixed
mechanism_maturity: candidate
evidence_level: prior_art_supported
---

# ESCO occupational vocabulary pack

Grid's surgeon-to-software-engineer safeguard was not merely “use a domain string.” Grid adopted an ESCO-first direction, later embedding an ISCO-08 occupation hierarchy that ESCO uses for occupational grouping, plus Grid-specific trust contexts. This is valuable prior art: a standard vocabulary can keep standing in one occupation from automatically leaking into another, while RataHQ's [path-composition policy](semantic-path-composition.md) supplies the complementary useful-transfer case.

For RataHQ, **ESCO is a versioned occupational vocabulary pack**. It can provide stable identifiers, labels, occupation and skill concepts, hierarchy, multilingual portability, and relations useful for occupational semantic containment. RataHQ may curate an initial subset while retaining source identifiers, source version, selection criteria, licensing/provenance, and a migration path.

ESCO is **not RataHQ's universal ontology**. It does not fully model community governance, interpersonal trust relationships, mutual aid, informal care, local cultural roles, contribution conditions, identity assurance, claim authority, or every non-occupational activity. Its occupation-skill relations also do not prove that a particular person possesses a skill.

## Pack obligations

An ESCO-derived pack declares:

- exact upstream ESCO and related classification version;
- included concepts and relations, exclusions, and curation rationale;
- stable source identifiers and any RataHQ aliases;
- steward, review process, release and deprecation policy;
- allowed semantic-routing relations and prohibited inferences;
- app-local mapping process and temporary-tag behavior;
- compatibility and migration across versions; and
- how prior derivations remain explainable after a pack change.

“ESCO-aligned” is not enough for an output contract. The exact pack and mapping version must travel with the derivation. RataHQ should validate the vocabulary against paired cross-community cases that require both refusal and bounded discovery, not assume occupational comprehensiveness makes it socially complete. The surgeon example permits separately reviewed incident-documentation evidence to travel for discovery while refusing any inference of software competence.

The [Grid lineage](../prior-art/grid-lineage.md) records what was actually implemented; [cross-vocabulary mappings](cross-vocabulary-mappings.md) handle concepts outside ESCO.
