#!/bin/sh
# Aggregate runner for the production-readiness row gates under scripts/readiness/.
# Each row gate is independently runnable; this runner executes every gate and fails
# closed on the first failure. A row's state in the readiness checklist may only rely
# on a gate wired here.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
cd "$REPO"

ran=0
for gate in scripts/readiness/*.sh; do
    [ -e "$gate" ] || continue
    echo "== $gate"
    sh "$gate"
    ran=$((ran + 1))
done

if [ "$ran" -eq 0 ]; then
    echo "READINESS_GATES_FAILED: no row gates found" >&2
    exit 1
fi

echo "ALL_READINESS_GATES_OK ($ran gates)"
