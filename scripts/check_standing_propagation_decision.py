#!/usr/bin/env python3
"""Textual regression alarms for the Stage 11 standing-propagation decision.

The checker proves documentation shape, cross-card wiring, and exact bounded
accounting. It does not prove algorithmic correctness, empirical utility,
attack resistance, implementation, or production readiness.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path


FILES = {
    "ledger": "references/standing-propagation-arxiv-search-ledger-2026-08-28.md",
    "research": "prior-art/standing-propagation-selection-research.md",
    "selection": "trust/standing-propagation-method-selection.md",
    "computation": "trust/standing-propagation-computation-contract.md",
    "parameters": "trust/standing-parameter-registry.md",
    "release": "operations/method-release-and-live-tuning.md",
    "governance": "governance/standing-method-governance.md",
    "monitoring": "operations/propagation-observability-and-attack-monitoring.md",
    "simulator": "trust/standing-simulator-and-falsification.md",
    "scenarios": "trust/standing-propagation-stress-scenarios.md",
    "review": "references/ratahq-okf-0.2-standing-propagation-cold-review-7b7c1bc.md",
    "reconciliation": "prior-art/standing-propagation-cold-review-reconciliation.md",
    "renewed_review": "references/ratahq-okf-0.2-standing-propagation-renewed-cold-review-46eaabb.md",
    "renewed_reconciliation": "prior-art/standing-propagation-renewed-cold-review-reconciliation.md",
    "final_review": "references/ratahq-okf-0.2-standing-propagation-final-cold-review-33adfd9.md",
    "final_reconciliation": "prior-art/standing-propagation-final-cold-review-reconciliation.md",
    "vocabulary": "vision/vocabulary.md",
    "index": "index.md",
    "log": "log.md",
}

METHOD_ID = "ContextualTypedLipschiTrust-Exp-1"

PARAMETER_FAMILIES = {
    "anchor_policy_ref", "recipient_root_policy_ref", "recipient_root_mix",
    "direct_experience_transition_policy_ref", "edge_type_attenuation",
    "canonical_principal_budget",
    "dependency_discount", "time_decay_schedule", "restart_probability",
    "distance_decay", "max_contributing_depth", "node_clip_cap",
    "convergence_epsilon", "residual_acceptance_ceiling",
    "coverage_acceptance_profile_ref", "concentration_acceptance_profile_ref",
    "sensitivity_suite_ref", "empirical_uncertainty_ref",
    "residual_influence_tolerance_ref", "trace_resource_budget",
    "execution_resource_budget", "incremental_execution_mode",
}

REVIEW_COMMIT = "7b7c1bcc97241b4909a5d5c8d85aa6f562a2dc39"
REVIEW_SHA256 = "2b96bdadab75f20be4a545e03fdd2035846eb74571cd1f4086f86fcef4cd4097"
REVIEW_FINDINGS = (
    ("SP-MAJ-01", "Canonical-principal influence accounting is asserted but has no executable rule", "Accepted — repaired."),
    ("SP-MAJ-02", "Mandatory source/control concentration cannot be derived from the declared trace", "Accepted — repaired."),
    ("SP-MAJ-03", "Recipient direct-experience displacement is required but absent from parameter completeness", "Accepted — repaired."),
    ("SP-MIN-01", "`standing_mode` is modeled both as an external invariant and as a governed parameter", "Accepted — repaired."),
    ("SP-MIN-02", "The root research gate overstates what the bounded search established", "Accepted — repaired."),
    ("SP-MIN-03", "“Serving behavior” implies a production system that the stage says does not exist", "Accepted — repaired."),
    ("SP-NOTE-01", "The clipped-restart recurrence is internally coherent within its declared boundary", "Retained — bounded finding."),
    ("SP-NOTE-02", "Release, activation, rollback, kill, and Common-independence rules otherwise fail closed", "Retained — bounded finding."),
    ("SP-NOTE-03", "Monitoring and simulation are broad, privacy-bounded, and non-accusatory except for SP-MAJ-02", "Retained — bounded finding."),
    ("SP-NOTE-04", "Direct evidence/no propagation can win and empirical claims remain bounded", "Retained — bounded finding."),
)

RENEWED_REVIEW_COMMIT = "46eaabbd4ff862b78f527d0d7ee0e85e852b4bc2"
RENEWED_REVIEW_SHA256 = "a95aa5dcc666fefea0175711b9511ad0a8d14a1ee6ee3e2c07c45d2010f7302c"
RENEWED_REVIEW_FINDINGS = (
    ("SP-MAJ-01", "Principal-coordinate collapse invents typed paths that are absent from the sealed graph", "Accepted — repaired."),
    ("SP-MAJ-02", "Restart mass has contradictory mandatory concentration denominators", "Accepted — repaired."),
    ("SP-MIN-01", "Four registry rows double-wrap their governed state type", "Accepted — repaired."),
    ("SP-NOTE-01", "The clipped-restart recurrence remains numerically coherent within its corrected semantic boundary", "Retained — bounded finding."),
    ("SP-NOTE-02", "Release, rollback, emergency control, and Common-independence remain fail closed", "Retained — bounded finding."),
    ("SP-NOTE-03", "Monitoring and simulation remain broad, privacy-bounded, and nonaccusatory outside the denominator defect", "Retained — bounded finding."),
    ("SP-NOTE-04", "Direct evidence and no propagation remain legitimate winners; empirical claims remain bounded", "Retained — bounded finding."),
)

FINAL_REVIEW_COMMIT = "33adfd913478701384a2f7e3e9d29e81c93679de"
FINAL_REVIEW_SHA256 = "2ca52faa7d72aabfbcbbb4c410947154ebc25b8b98f5edff242ceb1a51004ad1"
FINAL_REVIEW_VERDICT = "Ready for Stage 11 conceptual completion with four bounded nonblocking evidence notes"
FINAL_RECONCILIATION_COMMIT = "0d3eec196986faea0d2bae83502830df1bf56e49"
FINAL_REVIEW_FINDINGS = (
    ("SP-NOTE-01", "The research packet is bounded candidate-generation evidence, not a complete literature review"),
    ("SP-NOTE-02", "The exact computation and fixtures are conceptual oracles, not implementation evidence"),
    ("SP-NOTE-03", "Monitoring, attacks, fairness, privacy, and remedy are specified but not behaviorally validated"),
    ("SP-NOTE-04", "Direct evidence and no propagation remain the required production boundary"),
)

CONSUMER_LINKS = {
    "trust/markov-propagation-hypothesis.md": "standing-propagation-method-selection.md",
    "trust/network-standing.md": "standing-propagation-method-selection.md",
    "trust/trust-model.md": "standing-propagation-method-selection.md",
    "trust/trust-outputs.md": "standing-propagation-method-selection.md",
    "trust/typed-trust-graph.md": "standing-propagation-computation-contract.md",
    "trust/propagation-falsification-protocol.md": "standing-simulator-and-falsification.md",
    "trust/residual-influence-contract.md": "standing-parameter-registry.md",
    "trust/common-independence-and-design-lineage.md": "standing-propagation-computation-contract.md",
    "trust/direct-experience-transition.md": "standing-simulator-and-falsification.md",
    "trust/negative-and-conflicting-signals.md": "standing-propagation-computation-contract.md",
    "ontology/semantic-path-composition.md": "standing-propagation-computation-contract.md",
    "prior-art/trust-propagation-research.md": "standing-propagation-selection-research.md",
    "architecture/derivation-view-and-rebuild.md": "standing-propagation-computation-contract.md",
    "architecture/ledger-graph-and-projection-runtime.md": "standing-propagation-method-selection.md",
    "operations/reliability-observability-and-capacity.md": "propagation-observability-and-attack-monitoring.md",
    "operations/deployment-configuration-and-change.md": "method-release-and-live-tuning.md",
    "operations/abuse-safety-and-incident-response.md": "propagation-observability-and-attack-monitoring.md",
}

RECONCILIATION_LINKS = {
    relative: (
        "standing-propagation-cold-review-reconciliation.md"
        if relative.startswith("prior-art/")
        else "../prior-art/standing-propagation-cold-review-reconciliation.md"
    )
    for relative in CONSUMER_LINKS
}

RENEWED_RECONCILIATION_LINKS = {
    relative: (
        "standing-propagation-renewed-cold-review-reconciliation.md"
        if relative.startswith("prior-art/")
        else "../prior-art/standing-propagation-renewed-cold-review-reconciliation.md"
    )
    for relative in CONSUMER_LINKS
}

CONSUMER_REPAIR_PHRASES = {
    "trust/markov-propagation-hypothesis.md": "typed semantic state to remain separate from principal/control budgeting",
    "trust/network-standing.md": "separate anchor-origin/full/depth-positive ledger totals",
    "trust/trust-model.md": "all 22 families one global governed-state wrapper",
    "trust/trust-outputs.md": "F_L=A_L+D_L",
    "trust/typed-trust-graph.md": "RepresentationalEquivalenceCertificate",
    "trust/propagation-falsification-protocol.md": "SP-01 through SP-22",
    "trust/residual-influence-contract.md": "successor `ParticipationEpochId`",
    "trust/common-independence-and-design-lineage.md": "External `ModeScope`",
    "trust/direct-experience-transition.md": "global one-layer governed-state schema",
    "trust/negative-and-conflicting-signals.md": "anchor-origin posting",
    "ontology/semantic-path-composition.md": "principal/control equality cannot splice",
    "prior-art/trust-propagation-research.md": "complete accounting of its bounded fetched inventory",
    "architecture/derivation-view-and-rebuild.md": "representational-equivalence-certificate",
    "architecture/ledger-graph-and-projection-runtime.md": "F_L=A_L+D_L",
    "operations/reliability-observability-and-capacity.md": "anchor concentration uses `A_L`",
    "operations/deployment-configuration-and-change.md": "exactly one global `GovernedState<PayloadFor<Family>>` wrapper",
    "operations/abuse-safety-and-incident-response.md": "never receives an invented source, principal, controller or dependency",
}

INDEX_LINKS = tuple(FILES[key] for key in (
    "ledger", "research", "selection", "computation", "parameters", "release",
    "governance", "monitoring", "simulator", "scenarios",
))
REVIEW_INDEX_LINKS = (
    FILES["review"], FILES["reconciliation"],
    FILES["renewed_review"], FILES["renewed_reconciliation"],
    FILES["final_review"], FILES["final_reconciliation"],
)


def normalize(text: str) -> str:
    return re.sub(r"\s+", " ", re.sub(r"[`*_]", "", text)).strip().casefold()


def read(bundle: Path, relative: str, errors: list[str]) -> str:
    path = bundle / relative
    try:
        return path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as exc:
        errors.append(f"missing or unreadable card {relative}: {exc}")
        return ""


def require(text: str, relative: str, phrases: dict[str, str], errors: list[str]) -> None:
    haystack = normalize(text)
    for phrase, label in phrases.items():
        if normalize(phrase) not in haystack:
            errors.append(f"{relative} lacks {label}: {phrase}")


def check_research(bundle: Path, cards: dict[str, str], errors: list[str]) -> None:
    ledger = cards["ledger"]
    research = cards["research"]
    selection = cards["selection"]
    require(ledger, FILES["ledger"], {
        "Unique deterministic-client records after within- and cross-screen deduplication: 31": "31-record screen accounting",
        "with them the verified source inventory is 37 unique records": "31 plus 6 equals 37 accounting",
        "Every unique record below has exactly one disposition": "one-disposition rule",
        "Search relevance was thin": "bounded literature-completeness limitation",
        "completely accounts for the bounded fetched inventory and the separately identified direct-source additions": "bounded-inventory claim",
        "neither claims complete literature coverage": "no literature-completeness claim",
    }, errors)
    candidate_ids = re.findall(r"(?m)^### (\d{4}\.\d{4,5})v\d+ —", ledger)
    if len(candidate_ids) != 31 or len(set(candidate_ids)) != 31:
        errors.append("search ledger must contain exactly 31 unique arXiv candidate headings")
    direct_rows = re.findall(
        r"(?m)^\| (?:arXiv|WWW 2003|Stanford|USENIX 1998)[^\n]* \| [^\n]* \| [^\n]* \| [^\n]* \|$",
        ledger,
    )
    if len(direct_rows) != 6:
        errors.append(f"search ledger must contain exactly 6 direct-source rows; found {len(direct_rows)}")

    require(research, FILES["research"], {
        "31 unique records after unversioned-ID deduplication": "screen count",
        "Six direct foundational/primary records": "direct-source count",
        "37 unique verified records": "total source count",
        "Seven finalists received one isolated reader each": "isolated-read count",
        "Two reads reached full text and five remained abstract-only": "read-level split",
        "Source fact": "source-fact label",
        "Repository fact": "repository-fact label",
        "Synthesis": "synthesis label",
        "Untested intuition": "intuition label",
        "complete reproducible record of the bounded fetched inventory and the separately identified direct-source additions": "bounded-inventory research claim",
        "It does not claim complete literature coverage": "literature-coverage limitation",
        "only authorized production-target disposition is direct evidence/no propagation": "production-target default",
        "target-state constraint, not a claim that a production surface exists": "no implemented-surface claim",
    }, errors)
    json_blocks = re.findall(r"```json\n(\{.*?\})\n```", research, re.DOTALL)
    reads: list[dict[str, object]] = []
    for index, payload in enumerate(json_blocks):
        try:
            value = json.loads(payload)
        except json.JSONDecodeError as exc:
            errors.append(f"isolated JSON read {index + 1} is invalid: {exc}")
            continue
        if set(value) != {"mechanism", "borrow", "limitation", "evidence", "fit", "compatibility"}:
            errors.append(f"isolated JSON read {index + 1} lacks the exact six-field contract")
        reads.append(value)
    if len(reads) != 7:
        errors.append(f"selection research must retain exactly 7 isolated JSON reads; found {len(reads)}")
    full_text = sum(str(item.get("evidence", "")).casefold().startswith("full-text") for item in reads)
    abstract_only = sum(str(item.get("evidence", "")).casefold().startswith("abstract") for item in reads)
    if (full_text, abstract_only) != (2, 5):
        errors.append(f"isolated reads must split 2 full-text/5 abstract; found {full_text}/{abstract_only}")

    families = {
        "Typed restartable Markov propagation", "Personalized PageRank / EigenTrust-like",
        "Solidago / explicitly bounded influence", "Path- or flow-based trust",
        "Sybil-resistant ranking / community detection",
        "Direct-evidence / Bayesian / non-propagating", "Bounded-depth propagation",
        "No propagation",
    }
    for family in families:
        if f"| {family} |" not in research:
            errors.append(f"selection research lacks disposition row for {family}")
    require(research, FILES["research"], {
        "Plain PPR/EigenTrust lost": "PPR runner-up disposition",
        "MeritRank lost": "MeritRank runner-up disposition",
        "Evidence-Based Subjective Logic lost": "uncertainty-flow runner-up disposition",
        "Pure path/max-flow lost": "path/flow runner-up disposition",
        "SybilSCAR/community detection lost": "Sybil classifier disposition",
        "Direct/Bayesian/no propagation did not lose the empirical decision": "direct/no-propagation disposition",
    }, errors)
    algorithm_section = research.split("### Algorithm-candidate ranking", 1)[-1].split(
        "### Threat and monitoring evidence", 1
    )[0]
    algorithm_rows = re.findall(r"(?m)^\| [^\n]+ \| [^\n]+ \| (?:full-text|abstract) \| `\d / \d / \d / \d / \d` = \*\*\d+/50\*\* \|", algorithm_section)
    if len(algorithm_rows) != 6:
        errors.append(f"research algorithm ranking must contain exactly 6 candidate rows; found {len(algorithm_rows)}")
    threat_section = research.split("### Threat and monitoring evidence — not algorithm-ranked", 1)[-1].split(
        "## Architectural family comparison", 1
    )[0]
    threat_rows = re.findall(r"(?m)^\| [^\n]+ \| [^\n]+ \| (?:full-text|abstract) \| `\d / \d / \d / \d / \d` = \*\*\d+/50\*\* \|", threat_section)
    if len(threat_rows) != 1:
        errors.append(f"research threat/monitoring evidence must contain exactly 1 separately ranked row; found {len(threat_rows)}")
    require(research, FILES["research"], {
        "not placed in that algorithm ranking": "threat/algorithm ranking separation",
        "not comparable evidence that a propagation algorithm should rank above or below an algorithm candidate": "score noncomparability",
    }, errors)

    require(selection, FILES["selection"], {
        f"selects exactly one propagation path for offline and shadow falsification: **`{METHOD_ID}`**": "single selected experiment",
        "Production target: no propagation method is selected": "production nonselection",
        "only authorized production-target disposition is direct evidence/no propagation": "production-target disposition",
        "target-state constraint, not a claim that a production surface exists": "no implemented-surface claim",
        "Internal experiment is the only active mode": "only active mode",
        "first authorized action is a preregistered offline experiment": "first step",
        "Promotion requires all of the following conjunctively": "conjunctive promotion",
        "Load-bearing risk": "load-bearing risk",
        "Avoid:": "avoid list",
        "Open thread": "open empirical thread",
    }, errors)


def check_computation(bundle: Path, cards: dict[str, str], errors: list[str]) -> None:
    computation = cards["computation"]
    parameters = cards["parameters"]
    require(computation, FILES["computation"], {
        "I = (Q, S, M, P, A, T, N)": "exact input tuple with external scope",
        "immutable external `ModeScope` discriminator": "external mode scope",
        "ModeScope is not a parameter": "mode nonparameter boundary",
        "cross-mode set or successor is schema-invalid before graph construction": "cross-mode refusal",
        "The snapshot, not a live ledger query, is the complete computation input": "snapshot-only boundary",
        "No current `ContextualTypedLipschiTrust-Exp-1` Common release exists": "disabled Common mode",
        "No current person-facing release exists": "disabled recipient mode",
        "This is the only enabled mode": "experiment-only mode",
        "nonnegative reduced rational numbers": "exact arithmetic",
        "non-tunable pre-`W` transform": "principal-accounting transform",
        "influence-key resolution, dependency collapse, dependency-class discount, canonical-budget allocation, and only then `W`/transition construction": "pre-W composition order",
        "The transform keeps three namespaces disjoint": "state/principal/presentation separation",
        "RawSemanticStateCoordinate = (semantic_node_class, node_id, node_version, participation_epoch_or_not_applicable, source_person_provenance_epoch_or_not_applicable, lifecycle_epoch, proposition_domain_scope_digest, semantic_authority_digest)": "raw semantic state coordinate",
        "CanonicalInfluencePrincipalKey": "canonical principal key",
        "own accountable outgoing influence allocation only": "principal budget-only role",
        "PresentationAlias = (presentation_alias_id, underlying_semantic_coordinate, presentation_scope_digest)": "presentation alias namespace",
        "It creates no graph node, edge, seed, eligible source, influence principal, incoming coordinate, outgoing row or budget": "presentation non-node boundary",
        "The default `ComputationalStateCoordinate` is exactly the raw semantic state coordinate": "no default semantic collapse",
        "The only permitted collapse is an explicit `RepresentationalEquivalenceCertificate`": "certified representation collapse",
        "In the absence of this exact proof, no collapse occurs": "equivalence fail-closed rule",
        "merely shared issuer/principal/control": "shared-principal non-equivalence",
        "Principal equality does not alter source/target coordinates": "principal/state separation",
        "human(SubjectId, person_invalidation_epoch)": "permanent-human principal key",
        "Successive `ParticipationEpochId` values and historical source-person epochs never create new influence principals or budgets": "successor-epoch principal invariance",
        "same permanent `SubjectId` must be joined to the one snapshot-current canonical-person invalidation coordinate": "snapshot-current human equality",
        "Using a source's historical person epoch as the principal-key epoch is a conflict and makes the snapshot unusable": "historical-epoch split refusal",
        "ControlDisposition": "control disposition",
        "`unknown-or-unavailable(reason_class)`." : "unknown primary grouping refusal",
        "canonical_principal_budget(class)": "single class budget",
        "Adding copies, aliases, memberships, source nodes or routes cannot increase the dependency total above `m_d`": "dependency budget",
        "Σ_{i:q} p_i ≤ B_q ≤ 1": "principal total budget",
        "principal_budget_sink_q": "principal budget sink",
        "P_kl = W_kl": "principal-bounded transition",
        "sum of all principal rows under one known control budget key": "control-key row bound",
        "direct_experience_transition_policy_ref": "recipient transition policy",
        "β(s)": "monotone borrowed-prior retention",
        "removed mass goes to a named `direct-experience-transition` sink and is never redistributed": "recipient transition sink",
        "L = (1 - ρ) × δ × B_max": "contraction constant",
        "x^(k) = clip_C(y^(k))": "clipped restart iteration",
        "No final renormalization occurs": "no mass laundering",
        "exact conservation check": "mass conservation",
        "It never executes beyond `D`": "hard depth",
        "R_k = L × Δ_k / (1 - L)": "residual bound",
        "structured uncertainty envelope": "uncertainty dimensions",
        "None becomes an edge weight, negative seed, subtractive mass, clip input or normalization term": "positive-only boundary",
        "TraceTag = (anchor_group, ordered_source_hops, depth)": "atomic trace schema",
        "source_node_id, target_node_id, computational_source_key, computational_target_key, influence_principal_key": "source/principal trace lineage",
        "control_dimensions": "control-dimension trace lineage",
        "Each positive `y_l` clip scales all positive atomic tags at that coordinate by the same exact factor": "clipping attribution",
        "Mandatory additive concentration uses only this sealed trace and one fixed attribution convention": "sealed trace concentration",
        "each of its `d` ordered source hops receives exactly `m/d`": "fixed equal-hop attribution",
        "This equal-hop additive convention is bookkeeping, not a causal influence claim": "additive/causal separation",
        "Canonical-principal acceptance fixtures": "principal fixture suite",
        "principal-distinct-object-no-splice": "distinct-object no-splice fixture",
        "every depth has `x_t=0`": "no-splice exact-zero oracle",
        "separate `claim1`/`claim2` coordinates and rows": "distinct semantic rows",
        "principal-successor-participation-epochs": "successor-epoch principal fixture",
        "all eligible outgoing atomics copy the fixture's one snapshot-current canonical-person invalidation coordinate": "successor-epoch single-principal oracle",
        "split one `SubjectId`'s human principal or budget by `ParticipationEpochId` or a stale artifact-local person epoch": "successor-epoch destructive rule",
        "principal-alias-membership-fanout-N": "alias/membership invariance fixture",
        "known-and-unresolved-control": "known/unresolved control fixture",
        "semantic equivalence tolerance is zero": "incremental/full rebuild equivalence",
        "only authorized production-target disposition is direct evidence/no propagation": "production-target fallback",
        "no implemented production surface is claimed": "no implemented-surface claim",
    }, errors)
    if not re.search(r"(?m)^`P_kl = W_kl`$", computation):
        errors.append("computation contract lacks the exact repaired transition equation `P_kl = W_kl`")
    family_rows = set(re.findall(r"(?m)^\| `([a-z_]+)` \|", parameters))
    if family_rows != PARAMETER_FAMILIES:
        missing = sorted(PARAMETER_FAMILIES - family_rows)
        extra = sorted(family_rows - PARAMETER_FAMILIES)
        errors.append(f"parameter registry must contain exactly 22 families; missing={missing}, extra={extra}")
    require(parameters, FILES["parameters"], {
        "Every run binds one immutable signed `ParameterSetVersion` containing every applicable value": "complete immutable set",
        "family_values: ExhaustiveMap<ParameterFamily, GovernedState<PayloadFor<ParameterFamily>>>": "single global governed-state schema",
        "Each serialized family cell contains exactly one governed-state discriminator": "one wrapper per family",
        "No selected-payload cell in either table may itself name `GovernedState`": "payload-table wrapper exclusion",
        "The schema AST rejects `GovernedState` as any `PayloadFor` result": "nested wrapper rejection",
        "produce `GovernedState<GovernedState<T>>`": "double-wrapper mutation rejection",
        "for each of all 22 families, one valid `selected(T)` record": "all-family schema fixture",
        "Missing keys, wildcard defaults, environment values, library defaults, operator overrides": "default/override refusal",
        "strictest controls": "strictest residual effect",
        "Any failed check invalidates the whole set": "conjunctive compatibility",
        "Standing mode is not one of the governed families below": "external mode nonfamily",
        "fixed external `ModeScope`": "mode equality compatibility",
        "no mode value appears in the family map": "mode map exclusion",
        "Only three experimental starting choices exist here": "three starting-state boundary",
        "ModeScope=internal-experiment": "experiment scope binding",
        "time decay `disabled`": "time-decay start state",
        "convergence epsilon `disabled`": "epsilon start state",
        "incremental_execution_mode=full-rebuild-only": "full-rebuild start state",
        "direct_experience_transition_policy_ref": "transition-policy family",
        "DirectExperienceTransitionPolicy": "transition-policy schema",
        "Portable propagated mass and `β` must never increase": "transition monotonicity fixture",
        "canonical_principal_budget": "principal-budget family",
        "byte-pinned alias/membership/control and direct-experience-transition fixtures pass": "repaired fixture compatibility",
        "Every other numeric or policy-bearing family is explicitly unset": "no imported calibration",
        "direct-evidence/no-propagation production target": "production invariant",
    }, errors)
    governed_payload_rows = re.findall(
        r"(?m)^\| `([a-z_]+)` \| `[^`]*GovernedState[^`]*`;", parameters
    )
    if governed_payload_rows:
        errors.append(
            "parameter table payload cells must not contain GovernedState; "
            f"double-wrapped families={governed_payload_rows}"
        )


def check_release_governance(bundle: Path, cards: dict[str, str], errors: list[str]) -> None:
    release = cards["release"]
    governance = cards["governance"]
    require(release, FILES["release"], {
        "Every derivation run binds one exact immutable, signed `MethodRelease`": "immutable method release",
        "one compatible immutable, signed `ParameterSetVersion`": "immutable parameter release",
        "draft → validation-candidate → independently-reviewed → approved → scheduled → active → suspended or superseded → retired": "append-only lifecycle",
        "There are no reverse transitions": "no reactivation",
        "activation can affect only a new run boundary": "run-boundary activation",
        "An admitted run never changes pair mid-run": "no mid-run change",
        "Instance disagreement": "stale-instance failure",
        "method-unavailable": "fail-closed stale state",
        "Simulation → isolated shadow → canary → bounded cohort → broader activation": "progressive stages",
        "may not target or exclude a person, alias, community, tenant, application": "nondiscriminatory cohorts",
        "Rollback is forward history": "successor rollback",
        "A prior ID is never reactivated": "rollback nonreactivation",
        "Narrowing-only kill switch": "kill switch",
        "cannot add evidence or edges": "kill cannot widen evidence",
        "cannot relabel an old value current": "cache invalidation",
        "does not select a registry": "technology boundary",
    }, errors)
    require(governance, FILES["governance"], {
        "invariants, not parameter families": "constitutional non-tunability",
        "Method proposer": "proposal role",
        "Validation authority/evaluator": "validation role",
        "Independent model-risk and impact reviewer": "review role",
        "Standing-method approval authority": "approval role",
        "Release activator": "activation role",
        "Safety/reliability suspender": "suspension role",
        "Retirement authority": "retirement role",
        "No role may compress these steps into one": "separation of duties",
        "Independent review renewal": "renewal triggers",
        "public method-manifest entry": "public manifest",
        "dual control": "dual control",
        "There is no administrator path to write a score": "no secret boost path",
        "person, alias, community, tenant, application": "anti-targeting scope",
        "does not approve a propagation method": "nonapproval boundary",
    }, errors)


def check_monitoring_simulation(bundle: Path, cards: dict[str, str], errors: list[str]) -> None:
    monitoring = cards["monitoring"]
    simulator = cards["simulator"]
    scenarios = cards["scenarios"]
    require(monitoring, FILES["monitoring"], {
        "Sealed additive attribution contract": "sealed attribution contract",
        "computed only by grouping the complete protected additive contribution trace bound to the run": "trace-only metrics",
        "anchor-origin-depth-zero(anchor_group, depth=0, target_or_sink, loss_reason)": "anchor-origin trace variant",
        "depth-positive-source-hops(anchor_group, depth>0, ordered_source_hops, target_or_sink, loss_reason)": "depth-positive trace variant",
        "atomic source node, canonical influence principal, primary budget/control dispositions and keys, every required control dimension, dependency identity/class, edge type and semantic path": "atomic source/principal/control dimensions",
        "has no `SourceHop` and therefore no source-node, canonical-principal, controller, application, tenant, issuer, funding, appointment or dependency attribution": "no invented anchor attribution",
        "known-public(group_id)": "public group state",
        "known-protected(opaque_snapshot_group_ref)": "protected group state",
        "unknown(reason_class)": "unknown group state",
        "not-applicable(reviewed_disposition_id)": "reviewed nonapplicability",
        "any applicable depth-positive `unknown` makes that metric `unknown`": "unknown release block",
        "Dependency collapse preserves depth-positive postings rather than erasing their atomic source/principal/control tags": "collapse lineage preservation",
        "every positive incoming tagged posting—whether anchor-origin or depth-positive—is scaled by the exact common clip factor": "clip lineage preservation",
        "F_L = sum_{r in R_L} mass(r)": "full terminal total",
        "A_L = sum_{r in R_L, origin(r)=anchor-origin-depth-zero} mass(r)": "anchor-origin total",
        "D_L = sum_{r in R_L, origin(r)=depth-positive-source-hops} mass(r)": "depth-positive total",
        "F_L = A_L + D_L": "terminal ledger partition",
        "The origin classes are disjoint and exhaustive, so every ledger must satisfy the exact identity": "disjoint exhaustive terminal ledgers",
        "C_x(L)=sum allocated_mass(x)": "exact depth-positive contribution algebra",
        "must sum exactly to `D_L`": "depth-positive group-by reconciliation",
        "Anchor grouping uses `A_L`; source/principal/control/dependency and path/edge concentration use `D_L`; full output/sink distribution and conservation use `F_L`": "typed denominator discipline",
        "does not acquire an anchor-as-source principal or controller": "anchor-only noninvention",
        "one denominator kind from `full-terminal(F_L)`, `anchor-origin-depth-zero(A_L)`, or `depth-positive-attributed(D_L)`": "declared denominator kinds",
        "additive accounting attribution, not causation": "additive/causal distinction",
        "separately sealed counterfactual perturbation specification": "sealed causal ablation",
        "Output distribution": "distribution monitoring",
        "Influence concentration": "influence concentration",
        "Anchor sensitivity": "anchor sensitivity",
        "Edge contribution": "edge contribution",
        "Depth and path concentration": "depth/path concentration",
        "Newcomer and marginalized coverage": "newcomer/marginalized coverage",
        "Representation and influence balance": "balance monitoring",
        "Popularity dependence": "popularity feedback monitoring",
        "1, 10, 100, and 1,000": "identity budgets",
        "Reciprocal rings": "reciprocal-ring monitor",
        "Dense clusters and coalition bridges": "dense-cluster monitor",
        "Source/control concentration": "source/control monitor",
        "Captured anchors": "captured-anchor monitor",
        "Patient infiltration": "patient-infiltration monitor",
        "Whitewashing/re-entry": "whitewash monitor",
        "Deletion and on/off behavior": "deletion/on-off monitor",
        "Burst/churn/whitewash operations": "burst/churn monitor",
        "False-positive monitoring": "false-positive monitor",
        "Dispute, correction, appeal and harm monitoring": "remedy monitoring",
        "complete parameter delta": "parameter-change delta",
        "Drift monitoring": "drift monitor",
        "never automatically a fact about a person": "anomaly nonclaim",
        "Shadow passing": "shadow limit",
        "never authorizes canary, person-facing use or production": "nonproduction limit",
        "only authorized production-target disposition is direct evidence/no propagation": "production-target disposition",
        "claims no implemented production surface": "no implemented-surface claim",
    }, errors)
    require(simulator, FILES["simulator"], {
        "sole propagation candidate": "single candidate",
        "Lawful replay mode is optional": "lawful replay boundary",
        "Sparse honest / cold start": "honest sparse family",
        "Dense legitimate teams": "honest dense family",
        "Core–periphery and multi-community": "core-periphery family",
        "Heterogeneous typed domains": "typed-domain family",
        "Dependency-rich evidence": "dependency family",
        "Temporal honest lifecycle": "temporal family",
        "Coverage and access diversity": "access-diversity family",
        "Outcome/exposure regimes": "outcome/exposure family",
        "Sybil/control budgets": "Sybil generator",
        "1, 10, 100 and 1,000": "four budgets",
        "Public-manifest adaptation": "adaptive attack",
        "atomic contribution-trace schema/version": "trace manifest binding",
        "depth-zero restart posting retains anchor group": "anchor-origin trace coverage",
        "depth-positive posting retains its complete ordered source hops": "source/principal trace coverage",
        "source node, canonical influence principal, every preregistered lawfully known common-control/application/tenant/issuer/funding/appointment grouping": "complete depth-positive dimensions",
        "anchor grouping over `A_L` and equal-hop `C_x`, deterministic top-`k` and HHI over `D_L`": "typed simulator denominators",
        "assign the anchor an undeclared source principal/controller": "no invented simulator anchor principal",
        "F_L=A_L+D_L": "simulator terminal partition",
        "origin classes must be disjoint and exhaustive": "simulator origin partition",
        "one ledger's denominator cannot be reused by another query": "per-ledger denominator isolation",
        "causal sensitivity is obtained solely by the separately sealed complete counterfactual rerun": "causal rerun separation",
        "NoPropagation": "no-propagation comparator",
        "BayesianDirect": "Bayesian comparator",
        "PlainPPR-EigenTrust": "PPR comparator",
        "BoundedDepthPath": "bounded comparator",
        "The strongest safe baseline wins each scoped comparison": "strongest-safe-baseline rule",
        "LCB(Delta_u) >= T_min-benefit": "prospective utility rule",
        "UCB(Delta H_j) <= T_j": "prospective harm rule",
        "Four-pass experiment procedure": "four passes",
        "Pass A — integrity": "integrity pass",
        "Pass B — honest worlds": "honest pass",
        "Pass C — attacks and perturbations": "attack pass",
        "Pass D — adversarial audit": "audit pass",
        "Ties, safer baseline performance, missing evidence, `unknown`, `not-measurable` or an unbounded dimension select no propagation": "no-propagation victory",
    }, errors)
    ids = [int(value) for value in re.findall(r"(?m)^## SP-(\d{2}) —", scenarios)]
    if ids != list(range(1, 23)):
        errors.append(f"stress scenarios must be exactly SP-01 through SP-22; found {ids}")
    required_attacks = (
        "Collusion", "Sybils", "Reciprocal rings", "Captured anchors",
        "Patient infiltration", "Whitewashing", "Strategic edge deletion",
        "Popularity feedback", "Newcomer and marginalized disadvantage",
        "Calibration", "Distribution drift", "Adversarial adaptation",
    )
    joined = normalize("\n".join((cards["research"], cards["selection"], monitoring, simulator, scenarios)))
    for attack in required_attacks:
        if normalize(attack) not in joined:
            errors.append(f"stage cards lack named attack/issue coverage: {attack}")
    require(scenarios, FILES["scenarios"], {
        "only authorized production-target disposition is direct evidence/no propagation": "production fallback",
        "may never automatically create an adverse person fact": "scenario nonclaim",
        "Atomic attribution through dependency collapse and clipping": "atomic attribution scenario",
        "the evaluator derives exact `C_x`, deterministic top-`k` share and HHI": "trace-derived scenario measures",
        "makes the mandatory controller concentration result `unknown` and blocks advancement": "unknown control safe state",
        "Anchor-origin and depth-positive denominator partition": "denominator partition scenario",
        "F_L=A_L+D_L": "scenario terminal partition",
        "use `A_L`": "scenario anchor denominator",
        "use `D_L`": "scenario depth-positive denominator",
        "Source-node, canonical-principal, dependency and every mandatory control/application/tenant/issuer/funding/appointment `C_x`, top-`k` and HHI group only equal-hop depth-positive attribution and use `D_L`": "SP-22 non-anchor denominator",
        "never synthesizes a source principal or controller": "scenario anchor noninvention",
        "substitute `F_L` for `D_L`": "scenario denominator-substitution mutation",
        "attach the anchor node or any invented principal/controller/dependency to a depth-zero atom": "scenario anchor-invention mutation",
        "reuse the output-node HHI denominator for the clip-sink query": "scenario per-ledger mutation",
        "Structural scenario presence or a textual check is not behavioral proof": "textual-evidence limitation",
    }, errors)


def check_integration(bundle: Path, cards: dict[str, str], errors: list[str]) -> None:
    for relative, link in CONSUMER_LINKS.items():
        text = read(bundle, relative, errors)
        if link not in text:
            errors.append(f"named consumer {relative} lacks authoritative Stage 11 link {link}")
        reconciliation_link = RECONCILIATION_LINKS[relative]
        if reconciliation_link not in text:
            errors.append(
                f"named consumer {relative} lacks first-review reconciliation link {reconciliation_link}"
            )
        renewed_reconciliation_link = RENEWED_RECONCILIATION_LINKS[relative]
        if renewed_reconciliation_link not in text:
            errors.append(
                f"named consumer {relative} lacks renewed-review reconciliation link "
                f"{renewed_reconciliation_link}"
            )
        repair_phrase = CONSUMER_REPAIR_PHRASES[relative]
        if normalize(repair_phrase) not in normalize(text):
            errors.append(f"named consumer {relative} lacks repaired semantic boundary: {repair_phrase}")
    markov = read(bundle, "trust/markov-propagation-hypothesis.md", errors)
    require(markov, "trust/markov-propagation-hypothesis.md", {
        "Historical candidate, superseded for current experimentation": "historical/superseded label",
        "only authorized production-target disposition is direct evidence/no propagation": "production fallback",
        "no implemented production surface is claimed": "no implemented-surface boundary",
        "Common and recipient-relative propagation remain disabled": "person-facing disablement",
    }, errors)

    vocabulary = cards["vocabulary"]
    for term in (
        "Standing propagation", "Standing method", "Method release",
        "Parameter set version", "Derivation run", "Experimental standing method",
        "Conceptual completion", "Bounded nonblocking evidence note",
        "Standing uncertainty envelope", "Propagation anomaly", "Standing-method governance",
        "Mode scope", "Canonical influence principal", "Canonical budget key",
        "Raw semantic state coordinate", "Computational node key",
        "Representational equivalence certificate", "Governed parameter state",
        "Additive contribution trace", "Terminal contribution ledger",
        "Direct-experience transition policy", "Direct-experience transition sink",
        "Production-target disposition",
    ):
        if not re.search(rf"(?m)^\| \*\*{re.escape(term)}\*\* \|", vocabulary):
            errors.append(f"canonical vocabulary lacks glossary row {term}")
    require(vocabulary, FILES["vocabulary"], {
        "not a production method": "experiment boundary",
        "not one of the 22 parameter families": "external mode boundary",
        "graph node count and successor participation epochs never create another principal": "principal identity boundary",
        "successor participation epochs never create another principal for one permanent human `SubjectId`": "successor-epoch principal boundary",
        "Unknown primary grouping refuses": "control-group refusal",
        "defaults exactly to the raw semantic state coordinate": "default typed state coordinate",
        "without the certificate no collapse occurs": "representation noncollapse boundary",
        "nested, missing, duplicated or row-specific wrappers are schema-invalid": "single governed-state wrapper",
        "F_L=A_L+D_L": "terminal ledger partition",
        "anchor concentration uses `A_L`": "anchor denominator",
        "uses `D_L`": "depth-positive denominator",
        "anchor mass never receives an invented source, principal, controller or dependency": "anchor noninvention",
        "not causal responsibility": "additive/causal boundary",
        "Time or interaction count alone cannot establish sufficiency": "transition sufficiency boundary",
        "distinct from evidence that such a surface exists or is serving": "production-target claim boundary",
        "It is not implementation, integration, empirical validation, calibrated safety, behavioral validation, person-facing authorization, production readiness or deployment": "conceptual completion boundary",
        "It remains an explicit downstream gate": "bounded evidence-note boundary",
        "never automatically an adverse fact": "anomaly nonclaim",
        "cannot tune constitutional invariants": "governance boundary",
    }, errors)

    index = cards["index"]
    for relative in INDEX_LINKS + REVIEW_INDEX_LINKS:
        if index.count(f"]({relative})") != 1:
            errors.append(f"knowledge index must link {relative} exactly once")
    require(cards["log"], FILES["log"], {
        "Standing propagation experimental disposition": "decision log",
        "complete accounting covers the bounded inventory of 31 arXiv-screen records plus six direct": "research accounting log",
        "external non-tunable `ModeScope`": "mode-scope repair log",
        "distinct `RawSemanticStateCoordinate`/`ComputationalStateCoordinate`": "semantic-state separation log",
        "RepresentationalEquivalenceCertificate": "representation-certificate log",
        "successor participation epochs": "successor-epoch budget log",
        "recipient-transition policy/sink": "recipient transition repair log",
        "Exactly 22 families each carry one global governed-state wrapper and only three experimental starting choices exist": "parameter accounting log",
        "Monitoring and 22 scenarios": "scenario accounting log",
        "every terminal ledger satisfies `F_L=A_L+D_L`": "trace partition log",
        "anchor HHI uses `A_L`": "anchor denominator log",
        "uses `D_L`": "depth-positive denominator log",
        "no anchor principal is invented": "anchor noninvention log",
        "Common and recipient propagation remain disabled": "person-facing boundary log",
        REVIEW_COMMIT: "reviewed commit log",
        REVIEW_SHA256: "review digest log",
        "0 Blockers, 3 Majors, 3 Minors and 4 Notes": "review counts log",
        RENEWED_REVIEW_COMMIT: "renewed reviewed commit log",
        RENEWED_REVIEW_SHA256: "renewed review digest log",
        "0 Blockers, 2 Majors, 1 Minor and 4 Notes": "renewed review counts log",
        "Both renewed Majors and the renewed Minor are accepted and repaired": "renewed repair disposition log",
        "all four renewed Notes remain explicit ordered regression boundaries": "renewed retained notes log",
        FINAL_REVIEW_COMMIT: "final reviewed commit log",
        FINAL_REVIEW_SHA256: "final review digest log",
        "0 Blockers, 0 Majors, 0 Minors and 4 Notes": "final review counts log",
        FINAL_REVIEW_VERDICT: "final ready verdict log",
        "all four are nonblocking only for Stage 11 conceptual completion": "final note boundary log",
        "remain hard downstream gates": "final downstream gates log",
        "I7 and G80 are closed by tracked exact review evidence": "tracked final evidence log",
        "not empirical, implementation or production evidence": "evidence boundary log",
    }, errors)

    review = cards["review"]
    if len(review.splitlines()) != 240:
        errors.append(f"first cold review must remain exactly 240 lines; found {len(review.splitlines())}")
    if hashlib.sha256(review.encode("utf-8")).hexdigest() != REVIEW_SHA256:
        errors.append("first cold review does not match its immutable SHA-256")
    require(review, FILES["review"], {
        f"Reviewed commit: `{REVIEW_COMMIT}`": "exact reviewed commit",
        "Finding counts: **0 Blocker, 3 Major, 3 Minor, 4 Note**.": "exact review counts",
        "Unresolved Major IDs: SP-MAJ-01, SP-MAJ-02, SP-MAJ-03": "original unresolved majors",
        "Final verdict: **Not ready for Stage 11 completion; three load-bearing conceptual gaps remain.**": "original rejected verdict",
    }, errors)
    review_headings = re.findall(r"(?m)^#### (SP-(?:MAJ|MIN|NOTE)-\d{2}) — (.+)$", review)
    expected_headings = [(finding_id, title) for finding_id, title, _ in REVIEW_FINDINGS]
    if review_headings != expected_headings:
        errors.append("first cold review finding headings/order changed")

    reconciliation = cards["reconciliation"]
    require(reconciliation, FILES["reconciliation"], {
        REVIEW_COMMIT: "reviewed commit binding",
        REVIEW_SHA256: "review digest binding",
        "verbatim 240-line report": "line-count/verbatim binding",
        "0 Blocker, 3 Major, 3 Minor, 4 Note": "review count binding",
        "do not rewrite the report, make it passing, or close the renewed-review gate": "rejected-review preservation",
        "no implementation, empirical validation or production surface is claimed": "conceptual repair boundary",
        "new exact-commit cold review": "renewed review requirement",
    }, errors)
    reconciliation_rows = re.findall(
        r"(?m)^\| \*\*(SP-(?:MAJ|MIN|NOTE)-\d{2}) — (.+?)\*\* \| \*\*(Accepted — repaired\.|Retained — bounded finding\.)\*\* \|",
        reconciliation,
    )
    expected_rows = [(finding_id, title, disposition) for finding_id, title, disposition in REVIEW_FINDINGS]
    if reconciliation_rows != expected_rows:
        errors.append("first-review reconciliation must preserve all 10 findings in exact order/title/disposition")

    renewed_review = cards["renewed_review"]
    if len(renewed_review.splitlines()) != 245:
        errors.append(
            "renewed cold review must remain exactly 245 lines; "
            f"found {len(renewed_review.splitlines())}"
        )
    if hashlib.sha256(renewed_review.encode("utf-8")).hexdigest() != RENEWED_REVIEW_SHA256:
        errors.append("renewed cold review does not match its immutable SHA-256")
    require(renewed_review, FILES["renewed_review"], {
        f"Reviewed commit: `{RENEWED_REVIEW_COMMIT}`": "exact renewed reviewed commit",
        "Review workspace: `/tmp/ratahq-stage11-cold-review-2pJVMSbs/repo`": "unique renewed review workspace",
        "Finding counts: **0 Blocker, 2 Major, 1 Minor, 4 Note**.": "exact renewed review counts",
        "Unresolved Major IDs: SP-MAJ-01, SP-MAJ-02": "renewed unresolved majors",
        "Final verdict: **Not ready for Stage 11 completion; two load-bearing semantic contradictions remain.**": "renewed rejected verdict",
    }, errors)
    renewed_review_headings = re.findall(
        r"(?m)^#### (SP-(?:MAJ|MIN|NOTE)-\d{2}) — (.+)$", renewed_review
    )
    expected_renewed_headings = [
        (finding_id, title) for finding_id, title, _ in RENEWED_REVIEW_FINDINGS
    ]
    if renewed_review_headings != expected_renewed_headings:
        errors.append("renewed cold review finding headings/order changed")

    renewed_reconciliation = cards["renewed_reconciliation"]
    require(renewed_reconciliation, FILES["renewed_reconciliation"], {
        RENEWED_REVIEW_COMMIT: "renewed reviewed commit binding",
        RENEWED_REVIEW_SHA256: "renewed review digest binding",
        "verbatim 245-line renewed report": "renewed line-count/verbatim binding",
        "0 Blocker, 2 Major, 1 Minor, 4 Note": "renewed review count binding",
        "do not rewrite either report, make either report passing, or close the final-review gate": "rejected renewed-review preservation",
        "no implementation, empirical validation or production surface is claimed": "renewed conceptual repair boundary",
        "final exact-commit cold review": "final review requirement",
        "RawSemanticStateCoordinate": "semantic-state repair",
        "RepresentationalEquivalenceCertificate": "representation-certificate repair",
        "x_t=0": "no-splice exact-zero repair",
        "F_L=A_L+D_L": "terminal denominator repair",
        "exactly one global `GovernedState<PayloadFor<Family>>` wrapper": "one-wrapper repair",
        "successor participation epoch remains semantic provenance/invalidation and never creates another permanent human principal budget": "successor-epoch budget repair",
    }, errors)
    renewed_reconciliation_rows = re.findall(
        r"(?m)^\| \*\*(SP-(?:MAJ|MIN|NOTE)-\d{2}) — (.+?)\*\* \| \*\*(Accepted — repaired\.|Retained — bounded finding\.)\*\* \|",
        renewed_reconciliation,
    )
    expected_renewed_rows = [
        (finding_id, title, disposition)
        for finding_id, title, disposition in RENEWED_REVIEW_FINDINGS
    ]
    if renewed_reconciliation_rows != expected_renewed_rows:
        errors.append(
            "renewed-review reconciliation must preserve all 7 findings in exact order/title/disposition"
        )

    final_review = cards["final_review"]
    if len(final_review.splitlines()) != 362:
        errors.append(
            "final cold review must remain exactly 362 lines; "
            f"found {len(final_review.splitlines())}"
        )
    if hashlib.sha256(final_review.encode("utf-8")).hexdigest() != FINAL_REVIEW_SHA256:
        errors.append("final cold review does not match its immutable SHA-256")
    require(final_review, FILES["final_review"], {
        f"Reviewed commit: `{FINAL_REVIEW_COMMIT}`": "exact final reviewed commit",
        "Finding counts: **0 Blocker, 0 Major, 0 Minor, 4 Note**.": "exact final review counts",
        "Unresolved Blocker IDs: none": "zero unresolved final blockers",
        "Unresolved Major IDs: none": "zero unresolved final majors",
        f"Final verdict: **{FINAL_REVIEW_VERDICT}**": "exact final ready verdict",
    }, errors)
    final_review_headings = re.findall(
        r"(?m)^#### (SP-NOTE-\d{2}) — (.+)$", final_review
    )
    if final_review_headings != list(FINAL_REVIEW_FINDINGS):
        errors.append("final cold review finding headings/order changed")

    final_reconciliation = cards["final_reconciliation"]
    require(final_reconciliation, FILES["final_reconciliation"], {
        FINAL_REVIEW_COMMIT: "final reviewed commit binding",
        FINAL_REVIEW_SHA256: "final review digest binding",
        "/private/tmp/ratahq-stage11-coldreview-E7BQEa/ratahq-stage11-final-cold-review-33adfd9.md": "external final report path",
        "362 lines": "final line-count binding",
        FINAL_REVIEW_VERDICT: "final verdict binding",
        "0 Blocker, 0 Major, 0 Minor, 4 Note": "final count binding",
        "zero unresolved Blockers and zero unresolved Majors": "final zero-unresolved binding",
        "All four are nonblocking only for Stage 11 conceptual completion and remain downstream gates": "bounded conceptual-completion boundary",
        "not implementation, integration, empirical usefulness, calibrated attack resistance, production monitoring, fairness, privacy, remedy effectiveness, person-facing propagation or deployment": "final downstream evidence boundary",
        "I7 and G80 close only after tracked evidence names the final full reconciliation commit": "tracked I7/G80 boundary",
        "That verification is now tracked and passing": "final verification disposition",
        "direct evidence/no propagation remains the only authorized production-target disposition": "final production boundary",
    }, errors)
    reconciliation_commit = re.findall(
        r"(?m)^Reconciliation commit: `([0-9a-f]{40})`$",
        final_reconciliation,
    )
    if len(reconciliation_commit) != 1:
        errors.append(
            "final reconciliation must contain exactly one full reconciliation commit field"
        )
    elif reconciliation_commit[0] != FINAL_RECONCILIATION_COMMIT:
        errors.append("final reconciliation commit does not match the tracked evidence anchor")
    final_reconciliation_rows = re.findall(
        r"(?m)^\| (SP-NOTE-\d{2}) \| (.+?) \| \*\*(Retained — bounded nonblocking evidence note\.)\*\* \|",
        final_reconciliation,
    )
    expected_final_rows = [
        (finding_id, title, "Retained — bounded nonblocking evidence note.")
        for finding_id, title in FINAL_REVIEW_FINDINGS
    ]
    if final_reconciliation_rows != expected_final_rows:
        errors.append(
            "final-review reconciliation must preserve all 4 Notes in exact report order/title/disposition"
        )

    status_texts = [
        cards[key] for key in FILES
        if key not in {
            "review", "reconciliation", "renewed_review", "renewed_reconciliation",
            "final_review", "final_reconciliation",
            "vocabulary", "index", "log",
        }
    ]
    status_texts.extend(read(bundle, relative, errors) for relative in CONSUMER_LINKS)
    forbidden_status = re.compile(
        r"(?i)(production continues to serve|production continues to use|"
        r"remains (?:the )?serving behavior|production remains direct(?: evidence|/no)?[^.\n]*propagation)"
    )
    for text in status_texts:
        match = forbidden_status.search(text)
        if match:
            errors.append(f"present-tense implemented-service claim remains: {match.group(0)}")
            break


def check_boundary(bundle: Path, cards: dict[str, str], errors: list[str]) -> None:
    require(cards["selection"], FILES["selection"], {
        "not a service, dependency, schema, endpoint, deployment": "nonimplementation boundary",
        "Production target: no propagation method is selected": "nonproduction boundary",
        "target-state constraint, not a claim that a production surface exists": "no deployed-surface claim",
        "No mode is currently person-facing": "person-facing boundary",
    }, errors)
    require(cards["computation"], FILES["computation"], {
        "does not select production values, storage, graph engine, numerical library, service, schema, endpoint, dependency, deployment": "computation technology boundary",
        "does not select production values": "noncalibration boundary",
        "no implemented production surface is claimed": "no implementation-status overclaim",
    }, errors)
    require(cards["release"], FILES["release"], {
        "conceptual release contract": "conceptual-only release",
        "not evidence that any method, parameter, service, signature system, or rollout has been implemented or empirically validated": "nonempirical boundary",
    }, errors)
    require(cards["simulator"], FILES["simulator"], {
        "do not authorize a person-facing output, production release, schema, service, dependency, threshold value": "simulator nonauthorization",
        "No production propagation is authorized": "production unavailable",
    }, errors)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle", type=Path)
    parser.add_argument(
        "--check",
        choices=("research", "computation", "release", "monitoring", "integration", "boundary", "all"),
        default="all",
    )
    args = parser.parse_args()
    errors: list[str] = []
    cards = {name: read(args.bundle, relative, errors) for name, relative in FILES.items()}

    if args.check in {"research", "all"}:
        check_research(args.bundle, cards, errors)
    if args.check in {"computation", "all"}:
        check_computation(args.bundle, cards, errors)
    if args.check in {"release", "all"}:
        check_release_governance(args.bundle, cards, errors)
    if args.check in {"monitoring", "all"}:
        check_monitoring_simulation(args.bundle, cards, errors)
    if args.check in {"integration", "all"}:
        check_integration(args.bundle, cards, errors)
    if args.check in {"boundary", "all"}:
        check_boundary(args.bundle, cards, errors)

    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1

    print("STANDING PROPAGATION RESEARCH: 31 + 6 = 37; isolated reads 2 full-text + 5 abstract")
    print(f"STANDING PROPAGATION EXPERIMENT: {METHOD_ID}")
    print("PRODUCTION TARGET: direct evidence/no propagation; no implemented surface claimed")
    print("STANDING PARAMETER FAMILIES: 22; external ModeScope; experimental starting states: 3")
    print("STANDING PROPAGATION SCENARIOS: 22")
    print("FIRST COLD REVIEW: 0 Blocker, 3 Major, 3 Minor, 4 Note; 10 dispositions reconciled")
    print("RENEWED COLD REVIEW: 0 Blocker, 2 Major, 1 Minor, 4 Note; 7 dispositions reconciled")
    print("FINAL COLD REVIEW: 0 Blocker, 0 Major, 0 Minor, 4 Note; ready for Stage 11 conceptual completion; 4 dispositions reconciled")
    print("FINAL REVIEW EVIDENCE: verified against tracked report and reconciliation")
    print("IMPLEMENTATION STATUS: not authorized")
    print("EMPIRICAL STATUS: unvalidated")
    print("STANDING PROPAGATION DECISION: complete")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
