#!/usr/bin/env bash
set -Eeuo pipefail

REPO_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$REPO_ROOT"

fail() {
    printf 'PRODUCTION_CONSUMER_DIFF_HYGIENE_REFUSED: %s\n' "$*" >&2
    exit 1
}

git diff --check -- \
    ':(exclude).qoder/**' \
    ':(exclude).commandcode/**' || fail 'tracked diff has whitespace errors'

git diff --cached --quiet -- \
    ':(exclude).qoder/**' \
    ':(exclude).commandcode/**' || fail 'worktree changes were staged without authorization'

status=$(git status --short --untracked-files=all -- \
    ':(exclude).qoder/**' \
    ':(exclude).commandcode/**')
[ -n "$status" ] || fail 'expected authoritative dirty worktree unexpectedly appears clean'

if printf '%s\n' "$status" | rg -q '(^|[[:space:]])(\.qoder|\.commandcode)/'; then
    fail 'forbidden tool-owned path appears in scoped status'
fi

if rg -n --hidden --glob '!*.example' --glob '!*.md' \
    --glob '!postgres-gate.sh' --glob '!process-journey.sh' \
    '(postgres(ql)?://[^[:space:]]+:[^[:space:]@]+@|BEGIN (RSA|OPENSSH|PRIVATE) KEY|"private_key"[[:space:]]*:)' \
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
