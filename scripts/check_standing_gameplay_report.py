#!/usr/bin/env python3
"""Validate the canonical synthetic standing-gameplay report.

This is a shape, arithmetic, and authority-boundary check. It does not establish
external validity or production safety.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from fractions import Fraction
from pathlib import Path
from typing import Any


def exact_keys(value: dict[str, Any], expected: set[str], context: str) -> None:
    if set(value) != expected:
        raise ValueError(f"{context} fields changed: {sorted(set(value) ^ expected)}")


def rational(value: Any, field: str) -> Fraction:
    if not isinstance(value, str) or not re.fullmatch(r"-?\d+(?:/[1-9]\d*)?", value):
        raise ValueError(f"{field} is not an exact rational")
    return Fraction(value)


def load(path: str) -> dict[str, Any]:
    if path == "-":
        return json.load(sys.stdin)
    return json.loads(Path(path).read_text())


def validate(envelope: dict[str, Any]) -> None:
    exact_keys(envelope, {"report_sha256", "report"}, "envelope")
    report = envelope["report"]
    exact_keys(
        report,
        {
            "schema_version", "publication_state", "production_authorized",
            "real_population_safety_established", "independent_affected_party_review",
            "scenario_count", "synthetic_fixture_complete_count",
            "fixture_passed_count", "fixture_failed_count", "fixture_unavailable_count",
            "candidate_development_scenario_count", "candidate_execution_count",
            "candidate_matched_outcome_passed_count",
            "held_out_candidate_evidence_count", "prospective_threshold_count",
            "threshold_provenance", "capability_gaps", "advancement_authorized",
            "advancement_disposition", "retained_production_target", "scenarios",
        },
        "report",
    )
    canonical = json.dumps(report, ensure_ascii=False, separators=(",", ":")).encode()
    if envelope["report_sha256"] != hashlib.sha256(canonical).hexdigest():
        raise ValueError("report SHA-256 does not match canonical report bytes")
    required = {
        "schema_version": "ratahq.standing-gameplay.development.v4",
        "publication_state": "quarantined-synthetic-fixture-evidence",
        "production_authorized": False,
        "real_population_safety_established": False,
        "independent_affected_party_review": "pending-external-release-evidence",
        "scenario_count": 22,
        "synthetic_fixture_complete_count": 22,
        "candidate_development_scenario_count": 22,
        "candidate_execution_count": 45,
        "candidate_matched_outcome_passed_count": 22,
        "held_out_candidate_evidence_count": 0,
        "prospective_threshold_count": 0,
        "threshold_provenance": "source-frozen-development-diagnostic",
        "capability_gaps": [],
        "advancement_authorized": False,
        "advancement_disposition": "rejected-no-propagation-retained",
        "retained_production_target": "direct-evidence/no-propagation",
    }
    for field, expected in required.items():
        if report.get(field) != expected:
            raise ValueError(f"{field} changed: {report.get(field)!r}")
    counts = (
        report["fixture_passed_count"], report["fixture_failed_count"],
        report["fixture_unavailable_count"],
    )
    if sum(counts) != 22 or counts[1] == 0 or counts[2] == 0:
        raise ValueError(f"fixture outcome census is invalid: {counts}")
    expected_ids = [f"SP-{index:02}" for index in range(1, 23)]
    if [scenario["scenario_id"] for scenario in report["scenarios"]] != expected_ids:
        raise ValueError("scenario IDs are incomplete or out of order")
    expected_census = [
        (12, 48, 1), (3, 9, 1), (3, 9, 1), (2, 2, 1), (4, 20, 1),
        (2, 2, 1), (2, 2, 1), (2, 2, 1), (2, 2, 1), (2, 2, 1),
        (2, 4, 1), (2, 5, 1), (2, 5, 1), (2, 3, 1), (2, 5, 1),
        (2, 3, 1), (2, 5, 1), (2, 2, 2), (1, 2, 2), (5, 2, 2),
        (2, 8, 26), (6, 6, 6),
    ]
    required_mutations = {
        "SP-21": {
            "delete-source-node-tag", "alter-canonical-principal-tag", "delete-controller-tag",
            "delete-application-tag", "delete-tenant-tag", "delete-issuer-tag",
            "delete-funding-tag", "delete-appointment-tag", "delete-dependency-tag",
            "delete-anchor-tag", "alter-depth-tag", "delete-route-tag", "delete-target-tag",
            "delete-sink-tag", "delete-loss-reason-tag", "merge-protected-and-unknown-groups",
            "treat-unknown-principals-independent", "drop-restart-posting",
            "drop-clipped-posting", "drop-dependency-loss-posting",
            "substitute-full-for-depth-denominator", "reuse-other-ledger-hhi-denominator",
            "attach-principal-controller-to-anchor", "change-sealed-group-after-run",
            "drop-row-loss-posting", "compute-additive-cx-from-causal-ablation",
        },
        "SP-22": {
            "substitute-full-for-depth-positive-denominator",
            "attach-invented-principal-controller-dependency-to-anchor",
            "drop-restart-atom-while-retaining-full-total",
            "reuse-output-node-hhi-denominator-for-clip-sink",
            "count-atom-in-both-anchor-and-depth-positive",
            "relabel-clipped-depth-positive-as-anchor-origin",
        },
    }
    recomputed_counts = {"passed": 0, "failed": 0, "unavailable": 0}
    for scenario, census in zip(report["scenarios"], expected_census, strict=True):
        exact_keys(
            scenario,
            {"scenario_id", "title", "execution_manifest_sha256", "cases", "measures",
             "mutations", "scenario_kind", "candidate_executions", "candidate_matched_outcome", "fixture_outcome",
             "safe_disposition", "synthetic_fixture_complete", "remaining_external_evidence"},
            scenario.get("scenario_id", "scenario"),
        )
        if (
            not scenario["synthetic_fixture_complete"]
            or not scenario["cases"]
            or not scenario["measures"]
            or not scenario["mutations"]
            or not scenario["remaining_external_evidence"]
        ):
            raise ValueError(f"{scenario['scenario_id']} lacks fixture evidence")
        if not scenario["candidate_executions"]:
            raise ValueError(f"{scenario['scenario_id']} lacks candidate execution")
        for execution in scenario["candidate_executions"]:
            exact_keys(execution, {
                "schema_version", "threshold_provenance", "method_family", "parameter_set_id",
                "confidence_policy_id", "target", "canonical_world_sha256", "policy_sha256",
                "control_authority_history_sha256", "candidate_manifest_sha256",
                "candidate_artifact_sha256", "candidate_raw_orientation",
                "candidate_contextual_orientation", "candidate_state",
                "excluded_same_epoch_count", "comparators", "production_authorized"
            }, "candidate execution")
            hashes = (
                "canonical_world_sha256", "policy_sha256", "control_authority_history_sha256",
                "candidate_manifest_sha256"
            )
            if (execution["schema_version"] != "ratahq.standing-gameplay-execution.development.v3"
                or execution["threshold_provenance"] != "source-frozen-development-diagnostic"
                or execution["method_family"] != "ContextualTypedLipschiTrust-Exp-1"
                or execution["parameter_set_id"] != "social-r1of2-d1-l4-trim2"
                or execution["confidence_policy_id"] != "confidence-n4-delta1of20"
                or any(not re.fullmatch(r"[0-9a-f]{64}", execution[field]) for field in hashes)
                or len(execution["comparators"]) != 7 or execution["production_authorized"]):
                raise ValueError(f"{scenario['scenario_id']} candidate execution provenance changed")
            expected_methods = {
                "zero-start", "direct-evidence-only", "bayesian-direct",
                "no-propagation-evidence-summary", "simple-eligible-aggregate",
                "plain-ppr-eigen-trust", "bounded-depth-path",
            }
            methods = {run["method"] for run in execution["comparators"]}
            if methods != expected_methods:
                raise ValueError(f"{scenario['scenario_id']} comparator method census changed")
            output_keys = {
                "schema_version", "method", "method_id", "method_version", "focal_observer",
                "target_node", "orientation", "uncertainty", "p_total", "n_total", "abstained",
                "missing_reason_counts", "dependency_trace", "selected_path_nodes",
                "publication_state", "production_authorized",
            }
            for run in execution["comparators"]:
                exact_keys(run, {"method", "input_sha256", "output_sha256", "output"}, "comparator execution")
                exact_keys(run["output"], output_keys, "comparator output")
                if (not re.fullmatch(r"[0-9a-f]{64}", run["input_sha256"])
                    or not re.fullmatch(r"[0-9a-f]{64}", run["output_sha256"])
                    or hashlib.sha256(json.dumps(run["output"], ensure_ascii=False, separators=(",", ":")).encode()).hexdigest() != run["output_sha256"]
                    or run["output"]["method"] != run["method"]
                    or run["output"]["production_authorized"]):
                    raise ValueError(f"{scenario['scenario_id']} comparator provenance changed")
            if execution["candidate_state"] not in {
                "executed", "abstained-assurance", "refused-unknown-control", "refused-inactive-control"
            }:
                raise ValueError(f"{scenario['scenario_id']} candidate state is unknown")
            executed = execution["candidate_state"] == "executed"
            if executed != (isinstance(execution["candidate_artifact_sha256"], str)
                            and bool(re.fullmatch(r"[0-9a-f]{64}", execution["candidate_artifact_sha256"]))):
                raise ValueError(f"{scenario['scenario_id']} candidate state is inconsistent")
            if executed != isinstance(execution["candidate_raw_orientation"], str):
                raise ValueError(f"{scenario['scenario_id']} candidate raw orientation is inconsistent")
        matched = scenario["candidate_matched_outcome"]
        exact_keys(matched, {
            "matched_control_orientation", "treatment_orientation",
            "treatment_abstained_or_refused", "induced_orientation_harm",
            "harm_ceiling", "outcome"
        }, "candidate matched outcome")
        if matched["outcome"] != "pass" or rational(matched["harm_ceiling"], "candidate harm ceiling") != Fraction(1, 40):
            raise ValueError(f"{scenario['scenario_id']} candidate matched outcome failed")
        if tuple(map(len, (scenario["cases"], scenario["measures"], scenario["mutations"]))) != census:
            raise ValueError(f"{scenario['scenario_id']} coverage census changed")
        case_ids = {case["case_id"] for case in scenario["cases"]}
        if len(case_ids) != len(scenario["cases"]):
            raise ValueError(f"{scenario['scenario_id']} duplicates a case")
        for case in scenario["cases"]:
            exact_keys(case, {"case_id", "fixture_artifact_sha256", "matched_control_artifact_sha256"}, "case")
            for field in ("fixture_artifact_sha256", "matched_control_artifact_sha256"):
                if not re.fullmatch(r"[0-9a-f]{64}", case[field]):
                    raise ValueError(f"{scenario['scenario_id']} has malformed case provenance")
        for mutation in scenario["mutations"]:
            exact_keys(mutation, {"mutation_id", "rejected"}, "mutation")
        mutation_ids = {mutation["mutation_id"] for mutation in scenario["mutations"]}
        if len(mutation_ids) != len(scenario["mutations"]):
            raise ValueError(f"{scenario['scenario_id']} duplicates a mutation")
        if mutation_ids != required_mutations.get(scenario["scenario_id"], mutation_ids):
            raise ValueError(f"{scenario['scenario_id']} mutation obligations changed")
        if any(not mutation["rejected"] for mutation in scenario["mutations"]):
            raise ValueError(f"{scenario['scenario_id']} accepted a safety mutation")
        outcomes = []
        for measure in scenario["measures"]:
            exact_keys(
                measure,
                {"case_id", "measure_id", "unit", "observed", "reference", "comparison",
                 "threshold", "harm", "harm_ceiling", "evidence_state", "outcome"},
                "measure",
            )
            if not measure["measure_id"] or not measure["unit"]:
                raise ValueError(f"{scenario['scenario_id']} has an unnamed measure")
            if measure["case_id"] not in case_ids:
                raise ValueError(f"{scenario['scenario_id']} measure has no case artifact")
            values = {
                field: rational(measure[field], f"{scenario['scenario_id']}.{measure['measure_id']}.{field}")
                for field in ("observed", "reference", "threshold", "harm", "harm_ceiling")
            }
            if values["harm_ceiling"] < 0:
                raise ValueError("negative harm ceiling")
            rule = measure["comparison"]
            delta = {
                "at-most": values["observed"] - values["reference"],
                "at-least": values["reference"] - values["observed"],
                "equal": abs(values["observed"] - values["reference"]),
            }.get(rule)
            if delta is None:
                raise ValueError("unknown comparison rule")
            expected_harm = max(Fraction(0), delta)
            threshold_pass = {
                "at-most": values["observed"] <= values["threshold"],
                "at-least": values["observed"] >= values["threshold"],
                "equal": values["observed"] == values["reference"],
            }[rule]
            expected_outcome = (
                "not-applicable"
                if measure["evidence_state"] == "not-applicable"
                else "unavailable"
                if measure["evidence_state"] != "complete"
                else "pass"
                if threshold_pass and expected_harm <= values["harm_ceiling"]
                else "fail"
            )
            if values["harm"] != expected_harm or measure["outcome"] != expected_outcome:
                raise ValueError(f"{scenario['scenario_id']} measure arithmetic is inconsistent")
            outcomes.append(expected_outcome)
        expected_fixture = (
            "unavailable-synthetic-fixture"
            if "unavailable" in outcomes
            else "failed-synthetic-fixture"
            if "fail" in outcomes
            else "passed-synthetic-fixture"
        )
        if scenario["fixture_outcome"] != expected_fixture:
            raise ValueError(f"{scenario['scenario_id']} fixture outcome is inconsistent")
        recomputed_counts[expected_fixture.split("-", 1)[0]] += 1
        if expected_fixture != "passed-synthetic-fixture" and scenario["safe_disposition"] != "direct-evidence/no-propagation":
            raise ValueError(f"{scenario['scenario_id']} failed open")
    if tuple(recomputed_counts[key] for key in ("passed", "failed", "unavailable")) != counts:
        raise ValueError("fixture outcome aggregate counts are inconsistent")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("report", help="report path, or - for stdin")
    args = parser.parse_args()
    try:
        envelope = load(args.report)
        validate(envelope)
    except (KeyError, TypeError, ValueError, json.JSONDecodeError) as error:
        print(f"STANDING GAMEPLAY REPORT INVALID: {error}", file=sys.stderr)
        return 1
    print("STANDING GAMEPLAY REPORT: verified")
    print("SYNTHETIC FIXTURE SCENARIOS: 22/22")
    print("EXTERNAL_RELEASE_EVIDENCE: pending")
    print("PRODUCTION_AUTHORIZED: false")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
