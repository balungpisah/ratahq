#!/usr/bin/env bash
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
GATE_REFUSAL_PREFIX=PRODUCTION_CONSUMER_CONTRACT_AUDIT_REFUSED
GATES="$REPO_ROOT/gates/production-consumer-v1"

"$REPO_ROOT/scripts/production-consumer/check-surface.sh" >/dev/null || \
    fail 'supported API surface check failed'
"$REPO_ROOT/scripts/production-consumer/check-public-contract.sh" >/dev/null || \
    fail 'authoritative public contract check failed'

python3 - "$REPO_ROOT" "$GATES" <<'PY' || exit 1
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
gates = pathlib.Path(sys.argv[2])
required_ledgers = {
    "leaf-api.md", "leaf-atomic-operation.md", "leaf-client-auth.md",
    "leaf-client-lifecycle.md", "leaf-consumer-service.md", "leaf-multitenant.md",
    "leaf-operations.md", "leaf-postgres.md", "leaf-process.md", "leaf-provenance.md",
    "leaf-public-contract.md", "leaf-review.md", "leaf-service-state.md",
    "node-authority.md", "node-consumer.md", "node-release.md", "root.md",
}
present = {path.name for path in gates.glob("*.md")}
if present != required_ledgers:
    raise SystemExit(
        "PRODUCTION_CONSUMER_CONTRACT_AUDIT_REFUSED: gate inventory drift: "
        f"missing={sorted(required_ledgers-present)} extra={sorted(present-required_ledgers)}"
    )

ledger = "\n".join((gates / name).read_text(encoding="utf-8") for name in sorted(present))
milestone_terms = {
    "startup/durable genesis": ("startup", "genesis", "durable"),
    "management onboarding": ("management", "onboard"),
    "client authentication/authorization": ("authentication", "authorization"),
    "tenant isolation": ("tenant", "isolation"),
    "bounded inputs": ("bounded", "snapshot", "control", "evidence"),
    "approved manifest/abstention": ("manifest", "propagation-not-authorized"),
    "complete provenance": ("provenance", "receipt"),
    "retry/conflict": ("retry", "conflict"),
    "restart/recovery": ("restart", "recovery"),
    "negative requests": ("malformed", "unauthorized", "stale", "forging"),
    "normal-path bypass refusal": ("maintenance", "direct SQL"),
}
def missing_milestones(text):
    lowered = text.lower()
    return {
        label: [term for term in terms if term.lower() not in lowered]
        for label, terms in milestone_terms.items()
        if any(term.lower() not in lowered for term in terms)
    }

missing = missing_milestones(ledger)
if missing:
    raise SystemExit(
        f"PRODUCTION_CONSUMER_CONTRACT_AUDIT_REFUSED: milestone gate coverage missing {missing}"
    )
# A destructive control proves that the inventory check is sensitive to a removed load-bearing
# claim rather than merely succeeding because the gate directory exists.
mutated = re.sub("propagation-not-authorized", "", ledger, flags=re.IGNORECASE)
if not missing_milestones(mutated):
    raise SystemExit(
        "PRODUCTION_CONSUMER_CONTRACT_AUDIT_REFUSED: milestone mutation control did not fail"
    )

checks = re.findall(r"^  CHECK: (.+)$", ledger, flags=re.MULTILINE)
if not checks:
    raise SystemExit("PRODUCTION_CONSUMER_CONTRACT_AUDIT_REFUSED: no executable CHECK commands")
for check in checks:
    if re.search(r"\bcargo test\b.*\s--\s+--exact(?:\s|$)", check):
        raise SystemExit(
            "PRODUCTION_CONSUMER_CONTRACT_AUDIT_REFUSED: direct filtered cargo test can pass "
            "without executing a test; use run-named-test.sh"
        )
    for script in re.findall(r"scripts/production-consumer/[A-Za-z0-9._/-]+\.sh", check):
        path = root / script
        if not path.is_file() or not (path.stat().st_mode & 0o111):
            raise SystemExit(
                f"PRODUCTION_CONSUMER_CONTRACT_AUDIT_REFUSED: missing executable {script}"
            )
    for match in re.finditer(
        r"run-named-test\.sh\s+([A-Za-z0-9_-]+)\s+(?:(test|bin)\s+([A-Za-z0-9_-]+)|(lib))\s+([A-Za-z0-9_:]+)",
        check,
    ):
        package, test_kind, target, _, test = match.groups()
        if test_kind == "test":
            candidates = list((root / "engine").glob(f"{package}/tests/{target}.rs"))
        elif test_kind == "bin":
            candidates = list((root / "engine" / package / "src").rglob("*.rs"))
        else:
            candidates = list((root / "engine" / package / "src").rglob("*.rs"))
        function_name = test.rsplit("::", 1)[-1]
        if not candidates or not any(
            re.search(rf"\bfn\s+{re.escape(function_name)}\b", path.read_text())
            for path in candidates
        ):
            target_label = target if test_kind else "lib"
            raise SystemExit(
                "PRODUCTION_CONSUMER_CONTRACT_AUDIT_REFUSED: CHECK names absent test "
                f"{package}::{target_label}::{test}"
            )
    legacy = re.search(r"--test ([A-Za-z0-9_-]+) ([A-Za-z0-9_:]+)", check)
    if legacy:
        target, test = legacy.groups()
        candidates = list((root / "engine").glob(f"*/tests/{target}.rs"))
        if not candidates or not any(re.search(rf"\bfn\s+{re.escape(test)}\b", p.read_text()) for p in candidates):
            raise SystemExit(
                f"PRODUCTION_CONSUMER_CONTRACT_AUDIT_REFUSED: CHECK names absent test {target}::{test}"
            )

plan = (root / "PLAN.md").read_text(encoding="utf-8")
runbook = (root / "operations/production-consumer-v1.md").read_text(encoding="utf-8")
for required in (
    "propagation-not-authorized", "hidden control", "collusion",
    "does not separately retain raw", "external release-integration dependencies",
):
    if required.lower() not in (plan + "\n" + runbook).lower():
        raise SystemExit(
            f"PRODUCTION_CONSUMER_CONTRACT_AUDIT_REFUSED: readiness truth missing {required!r}"
        )
PY

printf 'PRODUCTION_CONSUMER_CONTRACT_AUDIT_OK\n'
