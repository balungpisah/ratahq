#!/usr/bin/env bash
# Whitespace and conflict-marker check over everything this checkout adds to `main`, committed or
# not. A plain `git diff --check` sees nothing in a clean CI checkout.
set -Eeuo pipefail
cd "$(dirname -- "${BASH_SOURCE[0]}")/.."

head=$(git rev-parse HEAD)
base=$(git merge-base HEAD origin/main 2>/dev/null || true)
# On `main` itself, and without its remote, the change is the last commit.
if [ -z "$base" ] || [ "$base" = "$head" ]; then
    base=$(git rev-parse --verify --quiet HEAD^) || {
        echo 'DIFF_WHITESPACE_REFUSED: no base commit; fetch the history first' >&2
        exit 1
    }
fi
git diff --check "$base" --
printf 'DIFF_WHITESPACE_OK base=%s\n' "$base"
