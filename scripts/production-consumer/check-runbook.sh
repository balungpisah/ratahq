#!/usr/bin/env bash
set -Eeuo pipefail

REPO_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
RUNBOOK="$REPO_ROOT/operations/production-consumer-v1.md"

fail() {
    printf 'PRODUCTION_CONSUMER_RUNBOOK_REFUSED: %s\n' "$*" >&2
    exit 1
}

validate_runbook() {
    local file=$1
    [ -f "$file" ] || return 1
    local required
    for required in \
        '^## Runtime contract$' \
        '^## Database preparation and least privilege$' \
        '^## Genesis and first startup$' \
        '^## Steady-state operation$' \
        '^## Rotation and revocation$' \
        '^## Conflict, poison and incident response$' \
        '^## Backup, restore and restart rehearsal$' \
        '^## Rollback$' \
        'LocalGenesisApproval' \
        '/healthz' \
        '/readyz' \
        'SIGTERM' \
        'conflicting-replay refusal' \
        'commit ambiguity' \
        'quarantine' \
        '[Dd]irect database intervention' \
        'maintenance token' \
        '/api/v1/management/clients/\{client_id\}/lifecycle' \
        'previously valid assertion and token refuse' \
        'positive `max_operations`, `max_assertion_replays`, and `max_tokens`' \
        'Cleanup is part of the same atomic' \
        'Raw HTTP request inputs and submitted' \
        'pre-existing generic input, manifest, or' \
        'Never down-migrate'; do
        rg -q -- "$required" "$file" || return 1
    done
}

validate_runbook "$RUNBOOK" || fail 'required operational procedure is missing'

tmp_dir=$(mktemp -d)
trap 'rm -rf -- "$tmp_dir"' EXIT
sed '/^## Backup, restore and restart rehearsal$/d' "$RUNBOOK" >"$tmp_dir/no-restore.md"
! validate_runbook "$tmp_dir/no-restore.md" || fail 'missing restore section mutation was accepted'

printf 'PRODUCTION_CONSUMER_RUNBOOK_OK\n'
