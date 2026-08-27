#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_dir"

python3 scripts/check_primary_language_decision.py knowledge --check all >/dev/null
bash scripts/test_primary_language_decision_checks.sh >/dev/null
python3 scripts/check_persistence_decision.py knowledge --check all >/dev/null
bash scripts/test_persistence_decision_checks.sh >/dev/null
python3 scripts/check_runtime_execution_decision.py knowledge --check all >/dev/null
bash scripts/test_runtime_execution_decision_checks.sh >/dev/null
python3 scripts/check_authentication_crypto_decision.py knowledge --check all >/dev/null
bash scripts/test_authentication_crypto_decision_checks.sh >/dev/null
python3 scripts/check_integration_protocol_decision.py knowledge --check all >/dev/null
bash scripts/test_integration_protocol_decision_checks.sh >/dev/null
python3 scripts/okf_lint.py knowledge --check-index-coverage >/dev/null
bash scripts/test_reference_architecture.sh >/dev/null
node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status \
  gates/technology-selection/leaf-primary-language.md >/dev/null
node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status \
  gates/technology-selection/leaf-authoritative-persistence.md >/dev/null
node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status \
  gates/technology-selection/leaf-runtime-execution.md >/dev/null
node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status \
  gates/technology-selection/leaf-authentication-crypto.md >/dev/null
node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status \
  gates/technology-selection/leaf-integration-protocol.md >/dev/null
if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' knowledge --glob '!**/references/**' >/dev/null; then
  echo "incomplete marker found" >&2
  exit 1
fi
git diff --check

echo ALL_TECHNOLOGY_SELECTION_GATES_OK
