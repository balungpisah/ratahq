#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_dir"

python3 scripts/check_integration_protocol_repair.py knowledge --check all >/dev/null
bash scripts/test_integration_protocol_repair_checks.sh >/dev/null
python3 scripts/check_integration_protocol_repair_review.py \
  integration-protocol-repair-review-evidence.json >/dev/null
bash scripts/test_technology_selection.sh >/dev/null
bash scripts/test_production_docs.sh >/dev/null
python3 scripts/okf_lint.py knowledge --check-index-coverage >/dev/null
node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status \
  gates/integration-protocol-repair/leaf-human-identity.md >/dev/null
node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status \
  gates/integration-protocol-repair/leaf-operation-oauth.md >/dev/null
node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status \
  gates/integration-protocol-repair/leaf-event-evolution.md >/dev/null
node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status \
  gates/integration-protocol-repair/leaf-review-evidence.md >/dev/null
if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' knowledge --glob '!**/references/**' >/dev/null; then
  echo "incomplete marker found" >&2
  exit 1
fi
git diff --check

echo ALL_INTEGRATION_PROTOCOL_REPAIR_GATES_OK
