#!/usr/bin/env python3
"""Textual regression alarms for the Stage 11 standing-propagation decision.

The checker proves documentation shape, cross-card wiring, and exact bounded
accounting. It does not prove algorithmic correctness, empirical utility,
attack resistance, implementation, or production readiness.
"""

from __future__ import annotations

import argparse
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
    "vocabulary": "vision/vocabulary.md",
    "index": "index.md",
    "log": "log.md",
}

METHOD_ID = "ContextualTypedLipschiTrust-Exp-1"

PARAMETER_FAMILIES = {
    "standing_mode", "anchor_policy_ref", "recipient_root_policy_ref",
    "recipient_root_mix", "edge_type_attenuation", "source_class_row_budget",
    "dependency_discount", "time_decay_schedule", "restart_probability",
    "distance_decay", "max_contributing_depth", "node_clip_cap",
    "convergence_epsilon", "residual_acceptance_ceiling",
    "coverage_acceptance_profile_ref", "concentration_acceptance_profile_ref",
    "sensitivity_suite_ref", "empirical_uncertainty_ref",
    "residual_influence_tolerance_ref", "trace_resource_budget",
    "execution_resource_budget", "incremental_execution_mode",
}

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

INDEX_LINKS = tuple(FILES[key] for key in (
    "ledger", "research", "selection", "computation", "parameters", "release",
    "governance", "monitoring", "simulator", "scenarios",
))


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
        "Direct evidence/no propagation remains the serving default": "serving default",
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
    score_rows = re.findall(r"(?m)^\| [^\n]+ \| [^\n]+ \| (?:full-text|abstract) \| `\d / \d / \d / \d / \d` = \*\*\d+/50\*\* \|", research)
    if len(score_rows) != 7:
        errors.append(f"research evidence map must contain 7 five-dimension score rows; found {len(score_rows)}")

    require(selection, FILES["selection"], {
        f"selects exactly one propagation path for offline and shadow falsification: **`{METHOD_ID}`**": "single selected experiment",
        "Production: no propagation method is selected": "production nonselection",
        "Direct evidence/no propagation remains the serving behavior": "serving default",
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
        "I = (S, M, P, A, T, N)": "exact input tuple",
        "The snapshot, not a live ledger query, is the complete computation input": "snapshot-only boundary",
        "No current `ContextualTypedLipschiTrust-Exp-1` Common release exists": "disabled Common mode",
        "No current person-facing release exists": "disabled recipient mode",
        "This is the only enabled mode": "experiment-only mode",
        "nonnegative reduced rational numbers": "exact arithmetic",
        "Adding copies or routes cannot increase the dependency's total above `m`": "dependency budget",
        "P_uv = b(class(u)) × W_uv / max(1, Σ_j W_uj)": "row-substochastic formula",
        "Unused row budget": "sink semantics",
        "L = (1 - ρ) × δ × b_max": "contraction constant",
        "x^(k) = clip_C(y^(k))": "clipped restart iteration",
        "No final renormalization occurs": "no mass laundering",
        "exact conservation check": "mass conservation",
        "It never executes beyond `D`": "hard depth",
        "R_k = L × Δ_k / (1 - L)": "residual bound",
        "structured uncertainty envelope": "uncertainty dimensions",
        "None becomes an edge weight, negative seed, subtractive mass, clip input or normalization term": "positive-only boundary",
        "Tag sums must reconcile exactly": "trace reconciliation",
        "semantic equivalence tolerance is zero": "incremental/full rebuild equivalence",
        "Direct evidence/no propagation remains available": "nonpropagation fallback",
    }, errors)
    family_rows = set(re.findall(r"(?m)^\| `([a-z_]+)` \|", parameters))
    if family_rows != PARAMETER_FAMILIES:
        missing = sorted(PARAMETER_FAMILIES - family_rows)
        extra = sorted(family_rows - PARAMETER_FAMILIES)
        errors.append(f"parameter registry must contain exactly 22 families; missing={missing}, extra={extra}")
    require(parameters, FILES["parameters"], {
        "Every run binds one immutable signed `ParameterSetVersion` containing every applicable value": "complete immutable set",
        "Missing keys, wildcard defaults, environment values, library defaults, operator overrides": "default/override refusal",
        "strictest controls": "strictest residual effect",
        "Any failed check invalidates the whole set": "conjunctive compatibility",
        "Only four experimental starting choices exist here": "four starting-state boundary",
        "standing_mode=internal-experiment": "experiment start state",
        "time decay `disabled`": "time-decay start state",
        "convergence epsilon `disabled`": "epsilon start state",
        "incremental_execution_mode=full-rebuild-only": "full-rebuild start state",
        "Every other numeric or policy-bearing family is explicitly unset": "no imported calibration",
        "production direct evidence/no propagation": "production invariant",
    }, errors)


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
        "Ties, safer baseline performance, missing evidence or an unknown dimension select no propagation": "no-propagation victory",
    }, errors)
    ids = [int(value) for value in re.findall(r"(?m)^## SP-(\d{2}) —", scenarios)]
    if ids != list(range(1, 21)):
        errors.append(f"stress scenarios must be exactly SP-01 through SP-20; found {ids}")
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
        "Production remains direct evidence/no propagation": "production fallback",
        "may never automatically create an adverse person fact": "scenario nonclaim",
        "Structural scenario presence or a textual check is not behavioral proof": "textual-evidence limitation",
    }, errors)


def check_integration(bundle: Path, cards: dict[str, str], errors: list[str]) -> None:
    for relative, link in CONSUMER_LINKS.items():
        text = read(bundle, relative, errors)
        if link not in text:
            errors.append(f"named consumer {relative} lacks authoritative Stage 11 link {link}")
    markov = read(bundle, "trust/markov-propagation-hypothesis.md", errors)
    require(markov, "trust/markov-propagation-hypothesis.md", {
        "Historical candidate, superseded for current experimentation": "historical/superseded label",
        "Production remains direct evidence/no propagation": "production fallback",
        "Common and recipient-relative propagation remain disabled": "person-facing disablement",
    }, errors)

    vocabulary = cards["vocabulary"]
    for term in (
        "Standing propagation", "Standing method", "Method release",
        "Parameter set version", "Derivation run", "Experimental standing method",
        "Standing uncertainty envelope", "Propagation anomaly", "Standing-method governance",
    ):
        if not re.search(rf"(?m)^\| \*\*{re.escape(term)}\*\* \|", vocabulary):
            errors.append(f"canonical vocabulary lacks glossary row {term}")
    require(vocabulary, FILES["vocabulary"], {
        "not a production method": "experiment boundary",
        "never automatically an adverse fact": "anomaly nonclaim",
        "cannot tune constitutional invariants": "governance boundary",
    }, errors)

    index = cards["index"]
    for relative in INDEX_LINKS:
        if index.count(f"]({relative})") != 1:
            errors.append(f"knowledge index must link {relative} exactly once")
    require(cards["log"], FILES["log"], {
        "Standing propagation experimental disposition": "decision log",
        "31 arXiv-screen records plus six direct": "research accounting log",
        "22 immutable governed parameter families": "parameter accounting log",
        "Common and recipient propagation remain disabled": "person-facing boundary log",
        "exact-commit cold review": "pending review log",
        "not empirical, implementation or production evidence": "evidence boundary log",
    }, errors)


def check_boundary(bundle: Path, cards: dict[str, str], errors: list[str]) -> None:
    require(cards["selection"], FILES["selection"], {
        "not a service, dependency, schema, endpoint, deployment": "nonimplementation boundary",
        "Production: no propagation method is selected": "nonproduction boundary",
        "No mode is currently person-facing": "person-facing boundary",
    }, errors)
    require(cards["computation"], FILES["computation"], {
        "does not select production values, storage, graph engine, numerical library, service, schema, endpoint, dependency, deployment": "computation technology boundary",
        "does not select production values": "noncalibration boundary",
    }, errors)
    require(cards["release"], FILES["release"], {
        "conceptual release contract": "conceptual-only release",
        "not evidence that any method, parameter, service, signature system, or rollout has been implemented or empirically validated": "nonempirical boundary",
    }, errors)
    require(cards["simulator"], FILES["simulator"], {
        "do not authorize a person-facing output, production release, schema, service, dependency, threshold value": "simulator nonauthorization",
        "Production propagation remains unavailable": "production unavailable",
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
    print("PRODUCTION PROPAGATION: disabled; direct evidence/no propagation")
    print("STANDING PARAMETER FAMILIES: 22; experimental starting states: 4")
    print("STANDING PROPAGATION SCENARIOS: 20")
    print("IMPLEMENTATION STATUS: not authorized")
    print("EMPIRICAL STATUS: unvalidated")
    print("STANDING PROPAGATION DECISION: complete")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
