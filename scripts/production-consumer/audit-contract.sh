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

# The generated schemas and fixtures must be what their generators write today.
generated=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-contract.XXXXXX")
trap 'rm -rf -- "$generated"' EXIT
cp -R "$REPO_ROOT/api/production-consumer-v1" "$generated/contract"
for generator in evidence-schemas evidence-fixtures trust-opinion-contract; do
    python3 "$SCRIPT_DIR/generate-$generator.py" "$generated/contract" >/dev/null || \
        fail "contract generator failed: $generator"
done
diff -r "$REPO_ROOT/api/production-consumer-v1" "$generated/contract" >&2 || \
    fail 'a generated contract file was edited by hand or is stale; run its generator'

# The contribution and Passport shapes a consumer relies on: closed objects, exact command
# headers and routes bound to their published schemas.
python3 - "$REPO_ROOT/api/production-consumer-v1" <<'PY' || exit 1
import json
import pathlib
import sys

contract = pathlib.Path(sys.argv[1])
openapi = json.loads((contract / "openapi.json").read_text(encoding="utf-8"))
paths = openapi["paths"]


def schema(name):
    return json.loads((contract / "schemas" / name).read_text(encoding="utf-8"))


def require(condition, message):
    if not condition:
        raise SystemExit(f"PRODUCTION_CONSUMER_CONTRACT_AUDIT_REFUSED: {message}")


def closed(shape, fields):
    """Every field is declared and required, and nothing else is accepted."""
    return (
        shape.get("additionalProperties") is False
        and set(shape.get("required", [])) == set(shape.get("properties", {})) == fields
    )


def headers(operation):
    return {parameter.get("$ref") for parameter in operation["parameters"]}


typed = schema("typed-claim-request.schema.json")
required, properties = set(typed.get("required", [])), set(typed.get("properties", {}))
require({"signal_type", "category"} <= required, "typed claims do not require their signal type")
require(required <= properties, "a required typed-claim field is undeclared")
require({"value", "incentive_context"} <= properties, "typed claims lack signal context")
require(typed.get("additionalProperties") is False, "typed claims accept unknown fields")

projection = schema("passport-projection-response.schema.json")
shape = set(projection.get("properties", {}))
require({"signals", "counts_by_type", "next_cursor"} <= shape, "a Passport field is absent")
require(closed(projection, shape), "the Passport top-level shape is not closed")
counts = projection["properties"]["counts_by_type"].get("additionalProperties", {})
require(counts.get("$ref") == "#/$defs/signalTypeCounts", "counts_by_type is not schema-bound")
require(
    closed(projection["$defs"]["signalTypeCounts"], {"active", "disputed"}),
    "the signal-type count shape drifted",
)

lifecycle = schema("lifecycle-event-request.schema.json")
require(
    lifecycle.get("required") == ["event"] and set(lifecycle.get("properties", {})) == {"event"},
    "a lifecycle event body carries more than its event",
)

COMMAND = {
    "#/components/parameters/IdempotencyKey",
    "#/components/parameters/ExpectedParticipationEpoch",
}
typed_operation = paths["/contribution/typed-claims"]["post"]
lifecycle_operation = paths["/contribution/lifecycle-events"]["post"]
require(
    headers(typed_operation) == COMMAND | {"#/components/parameters/OwnerPresentationGrantId"},
    "typed-claim command headers drifted",
)
require(headers(lifecycle_operation) == COMMAND, "lifecycle command headers drifted")
grant = openapi["components"]["parameters"]["OwnerPresentationGrantId"]
require(
    (grant.get("name"), grant.get("in"), grant.get("required"))
    == ("Owner-Presentation-Grant-Id", "header", True),
    "the owner grant header is not a distinct required header",
)
require(
    typed_operation["requestBody"]["content"]["application/json"]["schema"].get("$ref")
    == "schemas/typed-claim-request.schema.json",
    "the typed-claim route is not schema-bound",
)
passport = paths["/passport/subjects/{subject}/projection"]["get"]["responses"]["200"]
require(
    passport["content"]["application/json"]["schema"].get("$ref")
    == "schemas/passport-projection-response.schema.json",
    "the Passport route is not schema-bound",
)
PY

python3 - "$REPO_ROOT" "$GATES" <<'PY' || exit 1
import pathlib
import re
import sys
from datetime import date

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
# The ledgers are dated records of what each gate checked, so these terms keep their wording.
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

def refuse(message):
    raise SystemExit("PRODUCTION_CONSUMER_CONTRACT_AUDIT_REFUSED: " + message)


ITEM_HEADER = re.compile(r"^- \[(?:x| )\] (\S+):")
CHECK_LINE = re.compile(r"^  CHECK: (.+)$")
RETIRED_HEADING = "## Retired checks"
H2_HEADING = re.compile(r"^##(?:\s|$)")
RETIRED_MARKER = re.compile(r"^- \S+:\s+RETIRED\b")
RETIRED_ENTRY = re.compile(r"^- (\S+): RETIRED (\d{4}-\d{2}-\d{2}) (\S.*)$")
SUCCESSOR_MARKER = "; SUCCESSOR:"
RUN_NAMED_TEST = re.compile(
    r"run-named-test\.sh\s+([A-Za-z0-9_-]+)\s+(?:(test|bin)\s+([A-Za-z0-9_-]+)|(lib))\s+([A-Za-z0-9_:]+)"
)
LEGACY_NAMED_TEST = re.compile(r"--test ([A-Za-z0-9_-]+) ([A-Za-z0-9_:]+)")


def parse_ledger(path):
    """Return ordered (item_id, checks) plus validated retirements from the final section."""
    name = path.name
    items = []
    header_counts = {}
    retired = {}
    current = None
    in_retired = False
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if in_retired:
            if H2_HEADING.match(line):
                if line == RETIRED_HEADING:
                    refuse(f"multiple Retired checks sections: {name}")
                refuse(f"Retired checks must be the last ## section: {name}")
            if not line.strip():
                continue
            entry = RETIRED_ENTRY.match(line)
            if not entry:
                refuse(
                    "invalid retired entry (expected ID, date and nonempty reason): "
                    f"{name}:{number}"
                )
            item_id, date_text, tail = entry.groups()
            try:
                date.fromisoformat(date_text)
            except ValueError:
                refuse(f"invalid retirement date: {name}:{number}: {date_text}")
            reason, marker, successor = tail.partition(SUCCESSOR_MARKER)
            if not reason.strip():
                refuse(f"empty retirement reason: {name}:{number}")
            if marker:
                successor = successor.strip()
                if not successor:
                    refuse(f"empty retirement successor: {name}:{number}")
            else:
                successor = None
            if item_id in retired:
                refuse(f"duplicate retired ID: {name}: {item_id}")
            retired[item_id] = (date_text, reason.strip(), successor)
            continue
        if line == RETIRED_HEADING:
            in_retired = True
            current = None
            continue
        if RETIRED_MARKER.match(line):
            refuse(f"RETIRED entry outside Retired checks section: {name}:{number}")
        header = ITEM_HEADER.match(line)
        if header:
            current = (header.group(1), [])
            items.append(current)
            header_counts[current[0]] = header_counts.get(current[0], 0) + 1
            continue
        check = CHECK_LINE.match(line)
        if check:
            if current is None:
                refuse(f"CHECK outside ledger item: {name}:{number}")
            current[1].append(check.group(1))
            continue
        if line.strip() and not line.startswith("  "):
            current = None
    for item_id in retired:
        count = header_counts.get(item_id, 0)
        if count == 0:
            refuse(f"retired ID has no matching item header: {name}: {item_id}")
        if count > 1:
            refuse(f"retired ID matches multiple item headers: {name}: {item_id}")
    return items, retired


def defines_function(candidates, function_name):
    pattern = rf"\bfn\s+{re.escape(function_name)}\b"
    return any(re.search(pattern, path.read_text(encoding="utf-8")) for path in candidates)


def resolve_named_tests(text):
    """Return (label, exists) for every named test reference; callers choose the policy."""
    resolved = []
    for match in RUN_NAMED_TEST.finditer(text):
        package, test_kind, target, _, test = match.groups()
        if test_kind == "test":
            candidates = list((root / "engine").glob(f"{package}/tests/{target}.rs"))
        else:
            candidates = list((root / "engine" / package / "src").rglob("*.rs"))
        target_label = target if test_kind else "lib"
        resolved.append((
            f"{package}::{target_label}::{test}",
            defines_function(candidates, test.rsplit("::", 1)[-1]),
        ))
    for match in LEGACY_NAMED_TEST.finditer(text):
        target, test = match.groups()
        candidates = list((root / "engine").glob(f"*/tests/{target}.rs"))
        resolved.append((f"{target}::{test}", defines_function(candidates, test)))
    return resolved


def reject_direct_filtered_cargo(text):
    if re.search(r"\bcargo test\b.*\s--\s+--exact(?:\s|$)", text):
        refuse("direct filtered cargo test can pass without executing a test; use run-named-test.sh")


parsed = [(name, *parse_ledger(gates / name)) for name in sorted(present)]
if not any(checks for _, items, _ in parsed for _, checks in items):
    refuse("no executable CHECK commands")
for name, items, retired in parsed:
    for item_id, item_checks in items:
        is_retired = item_id in retired
        for check in item_checks:
            reject_direct_filtered_cargo(check)
            for script in re.findall(r"scripts/production-consumer/[A-Za-z0-9._/-]+\.sh", check):
                path = root / script
                if not path.is_file() or not (path.stat().st_mode & 0o111):
                    refuse(f"missing executable {script}")
            for label, exists in resolve_named_tests(check):
                if is_retired and exists:
                    refuse(
                        f"retired check names a test that still exists: {label} ({name}:{item_id})"
                    )
                if not is_retired and not exists:
                    refuse(f"CHECK names absent test {label}")
    for item_id, (_, _, successor) in retired.items():
        if successor is None:
            continue
        reject_direct_filtered_cargo(successor)
        for label, exists in resolve_named_tests(successor):
            if not exists:
                refuse(f"SUCCESSOR names absent test {label} ({name}:{item_id})")

plan = (root / "PLAN.md").read_text(encoding="utf-8")
runbook = (root / "operations/production-consumer-v1.md").read_text(encoding="utf-8")
for required in (
    "/api/v1/passport/trust-opinion", "not a universal score", "hidden control", "collusion",
    "does not separately retain raw", "external release-integration dependencies",
):
    if required.lower() not in (plan + "\n" + runbook).lower():
        raise SystemExit(
            f"PRODUCTION_CONSUMER_CONTRACT_AUDIT_REFUSED: readiness truth missing {required!r}"
        )
PY

printf 'PRODUCTION_CONSUMER_CONTRACT_AUDIT_OK\n'
