#!/usr/bin/env python3
import argparse
import hashlib
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from _gate_common import repo_root

import check_evidence_packet as admission

ROOT = repo_root()


def require_text(path: Path, needles: list[str]) -> None:
    text = path.read_text(encoding="utf-8")
    missing = [needle for needle in needles if needle not in text]
    if missing:
        raise SystemExit(f"{path.relative_to(ROOT)} missing required contract text: {missing}")


def load_json(path: Path) -> dict:
    with path.open(encoding="utf-8") as source:
        value = json.load(source)
    if not isinstance(value, dict):
        raise SystemExit(f"{path.relative_to(ROOT)} must contain one JSON object")
    return value


def check_operations() -> None:
    document = ROOT / "operations/production-admission/operations.md"
    roster_path = ROOT / "operations/production-admission/role-roster.json.example"
    require_text(document, [
        "NOT production-admission evidence", "UNASSIGNED", "## 2. On-call rota, escalation, and handoff",
        "SEV-1 Critical", "Page acknowledgement", "public status channel", "forced handoff",
        "## 4. Access inventory and review", "monthly", "quarterly", "## 5. Secret inventory",
        "dual approval", "## 6. Break-glass procedure", "reconcile", "## 7. Bootstrap and manager-key transfer ceremony",
        "Transfer under dual control", "Abort/rollback", "## 8. Drills, evidence, retention, and expiry",
    ])
    roster = load_json(roster_path)
    if roster.get("document_status") != "TEMPLATE_NOT_ADMISSION_EVIDENCE" or roster.get("admission_status") != "NOT_ADMITTED":
        raise SystemExit("operations roster must be an explicitly non-admitting template")
    roles = roster.get("accountable_roles", {})
    required_roles = {"operations_owner", "on_call", "incident_commander", "technical_lead", "communications_lead", "scribe", "access_owner", "secret_custodian_a", "secret_custodian_b", "security_privacy_lead", "release_approver"}
    if set(roles) != required_roles:
        raise SystemExit("operations roster role inventory is incomplete or widened")
    if any(role.get("primary") != "UNASSIGNED" or role.get("alternate") != "UNASSIGNED" for role in roles.values()):
        raise SystemExit("repository roster must not name real role holders")
    if "UNASSIGNED" not in json.dumps(roster) or "do not satisfy production admission" not in roster.get("admission_rule", ""):
        raise SystemExit("operations roster does not fail closed on unassigned fields")
    print("PRODUCTION_OPERATIONS_DOCUMENTS_OK")


def check_governance() -> None:
    document = ROOT / "operations/production-admission/governance.md"
    require_text(document, [
        "cannot prove reviewer independence", "## 2. AI security and privacy reviews", "Security minimum scope",
        "Privacy minimum scope", "stable finding ledger", "Residual-risk acceptance", "Re-review is immediate",
        "## 3. Bootstrap, manager, and custody-key ceremony", "Approver:", "Custodian:", "Executor:", "Witness:",
        "generation:", "transfer:", "backup/recovery:", "activation:", "revocation:", "destruction:", "abort:",
        "## 4. AI release admission", "optional assurance", "--require-admitted", "fail-closed",
        "zero unresolved Blockers and Majors", "owner-controlled", "governance-external-v1.md",
    ])
    if hashlib.sha256(admission.read_bounded(admission.POLICY, 16 * 1024)).hexdigest() != admission.AI_POLICY_SHA256:
        raise SystemExit("production AI policy digest mismatch")
    for scope, topics in admission.AI_SCOPES.values():
        name = "admission-decision" if scope == "admission" else scope + "-review"
        report = load_json(ROOT / f"operations/production-admission/{name}.json.example")
        if report.get("schema_version") != "ratahq.production-ai-review.v2" or report.get("scope") != scope or report.get("policy_sha256") != admission.AI_POLICY_SHA256:
            raise SystemExit("AI review template policy binding is wrong")
        if report.get("verdict") != "REFUSE" or report.get("unresolved_blockers") is not None or report.get("unresolved_majors") is not None:
            raise SystemExit("AI templates must refuse with unknown findings counts")
        if report.get("candidate") != {"source_commit": None, "image_digest": None, "environment": None} or report.get("checks") != []:
            raise SystemExit("AI templates must not invent a candidate or check results")
        if report.get("reviewer", {}).get("identity") != "UNASSIGNED" or report["reviewer"].get("organizational_independence") != "not-claimed" or report["reviewer"].get("exclusive_key_custody") != "not-claimed":
            raise SystemExit("AI template identity or independence overclaim")
        if set(report.get("coverage", {})) != topics or any(item != {"status": "not-examined", "rationale": "UNASSIGNED", "check_ids": []} for item in report["coverage"].values()):
            raise SystemExit("AI template coverage must be complete and unexamined")
    check_external_template()
    print("PRODUCTION_GOVERNANCE_DOCUMENTS_OK")


def check_external_template() -> None:
    decision_path = ROOT / "operations/production-admission/admission-decision.external-v1.json.example"
    decision = load_json(decision_path)
    if decision.get("admitted") is not False or decision.get("status") != "draft-not-admitted" or decision.get("decision") != "reject":
        raise SystemExit("repository decision template must reject admission")
    if decision.get("candidate_binding", {}).get("source_commit") != "UNASSIGNED":
        raise SystemExit("repository decision template must not bind a purported candidate")
    ceremonies = decision.get("custody_ceremonies", [])
    if {item.get("key_class") for item in ceremonies} != {"bootstrap-authority", "manager-authority", "service-custody-keys"}:
        raise SystemExit("custody ceremony inventory is incomplete")
    required_roles = {"approver", "custodian", "executor", "witness"}
    if any(set(item.get("roles", {})) != required_roles or item.get("outcome") != "not-run" for item in ceremonies):
        raise SystemExit("custody templates must have separated roles and a not-run outcome")
    if any(value is not False for value in decision.get("prerequisites", {}).values()):
        raise SystemExit("repository decision prerequisites must remain false")
    signatures = decision.get("accountable_signatures", {})
    if set(signatures) != {"security_owner", "privacy_owner", "operations_custody_owner", "release_authority"}:
        raise SystemExit("admission signature inventory is incomplete")
    if any(item.get("identity") != "UNASSIGNED" or item.get("signature") != "UNASSIGNED" for item in signatures.values()):
        raise SystemExit("repository decision must not contain purported identities or signatures")


parser = argparse.ArgumentParser()
group = parser.add_mutually_exclusive_group(required=True)
group.add_argument("--operations", action="store_true")
group.add_argument("--governance", action="store_true")
args = parser.parse_args()
check_operations() if args.operations else check_governance()
