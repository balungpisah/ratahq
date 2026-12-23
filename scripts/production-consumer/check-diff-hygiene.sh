#!/usr/bin/env bash
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
GATE_REFUSAL_PREFIX=PRODUCTION_CONSUMER_DIFF_HYGIENE_REFUSED
cd "$REPO_ROOT"

"$REPO_ROOT/scripts/check_diff_whitespace.sh" || fail 'the change has whitespace errors'

[ -z "$(git ls-files -- .qoder .commandcode)" ] || fail 'a tool-owned path is tracked'

if rg -n --hidden --glob '!*.example' --glob '!*.md' \
    --glob '!postgres-gate.sh' --glob '!process-journey.sh' \
    '(postgres(ql)?://[^[:space:]]+:[^$[:space:]@][^[:space:]@]*@|BEGIN (RSA|OPENSSH|PRIVATE) KEY|"private_key"[[:space:]]*:)' \
    Dockerfile .dockerignore deploy api/production-consumer-v1 scripts/production-consumer; then
    fail 'apparent protected material appears in release artifacts'
fi

# The two disposable PostgreSQL harnesses construct URLs from runtime-generated shell variables.
# A literal credential in either is still forbidden; `${...}` is deliberately not classified as
# key material.
if rg -n 'postgres(ql)?://[^[:space:]]+:[A-Za-z0-9][^[:space:]@]*@' \
    scripts/production-consumer/postgres-gate.sh \
    scripts/production-consumer/process-journey.sh; then
    fail 'literal PostgreSQL credential appears in a disposable gate'
fi

printf 'PRODUCTION_CONSUMER_DIFF_HYGIENE_OK\n'
