#!/usr/bin/env bash
# The built /me page creates a grant against the real service and sign-in rules. Needs node, npm
# and the npm registry; without them the gate fails.
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
GATE_REFUSAL_PREFIX=ACCOUNT_PAGE_REFUSED

command -v node >/dev/null && command -v npm >/dev/null || fail 'node and npm are required'
output=$(mktemp "${TMPDIR:-/tmp}/ratahq-account-page.XXXXXX")
trap 'rm -f -- "$output"' EXIT HUP INT TERM

cd "$REPO_ROOT/web"
npm ci --no-audit --no-fund || fail 'the web dependencies do not install'
npm run check:grants | tee "$output" || fail 'the page and the service disagree'
grep -Fxq 'Grant check: 2 grants confirmed and created on /me.' "$output" || \
    fail 'the grant check did not finish'
echo ACCOUNT_PAGE_OK
