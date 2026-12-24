#!/usr/bin/env bash
# Keeps encrypted copies of the removals list, on this host and off it, apart from the database
# backups. The removals list says who left and what was erased; a restore from an older backup
# needs its newest copy (see "The removals list" in deploy/development/README.md).
#
# Runs on the deployment host from cron, far more often than the backup, as a user that may read
# the list. An unchanged list is not copied again. Existing copies are never overwritten. The
# decrypting identity must live off the host, as for the backups.
#
# The off-host store is described by `$COPY_DIR/offsite.env`, with the variables that
# `offsite-sync.sh` documents. Use another path there, and if possible another store, than the
# database backups have: losing both together is what this copy protects against.
#
# One copy directory belongs to one list: the number of lines orders the copies. After a new ledger
# started a new list, use a new copy directory and a new OFFSITE_PATH, and keep the old ones.
#
# A failed run raises the page RataHQRemovalsCopyFailed in Alertmanager and the next successful run
# resolves it. A run that never started raises nothing.
#
# Usage (on the host):
#   scripts/development/copy-removals.sh [--compose-dir DIR] [--list FILE] [--copy-dir DIR] [--local-only]
set -Eeuo pipefail
umask 077

tree=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
compose_dir=$tree/deploy/development
list=
copy_dir=$(dirname "$tree")/removals-copies
local_only=false
while [[ $# -gt 0 ]]; do
    case $1 in
        --compose-dir) compose_dir=$2; shift 2 ;;
        --list) list=$2; shift 2 ;;
        --copy-dir) copy_dir=$2; shift 2 ;;
        --local-only) local_only=true; shift ;;
        *) printf 'REMOVALS_COPY_REFUSED: unknown argument %s\n' "$1" >&2; exit 2 ;;
    esac
done

list=${list:-$compose_dir/runtime/removals/removals.jsonl}

refuse() {
    printf 'REMOVALS_COPY_REFUSED: %s\n' "$1" >&2
    exit 1
}

# The same way to page as backup-postgres.sh: Alertmanager's own amtool, inside its network.
signal_copy_alert() {
    docker compose --project-directory "$compose_dir" -f "$compose_dir/compose.yaml" \
        exec -T alertmanager amtool alert add --alertmanager.url=http://127.0.0.1:9093 \
        --start="$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
        --end="$(date -u -d "$1" +%Y-%m-%dT%H:%M:%SZ)" \
        --annotation=summary='The removals list could not be copied; see its log on the host' \
        --annotation=runbook='deploy/development/README.md#the-removals-list' \
        alertname=RataHQRemovalsCopyFailed severity=page instance=copy-removals </dev/null >/dev/null 2>&1 \
        || printf 'REMOVALS_COPY_ALERT_UNDELIVERED: Alertmanager did not accept the update\n' >&2
}
partial=
finish() {
    local status=$?
    trap '' HUP INT TERM
    trap - EXIT
    rm -f -- ${partial:+"$partial"}
    # An alert that has already ended resolves the one a failed run raised.
    if [[ $status -eq 0 ]]; then signal_copy_alert now; else signal_copy_alert '+7 days'; fi
    exit "$status"
}
# A signal must end the run with its own status: bash otherwise enters the EXIT trap with status 0.
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
trap finish EXIT
for tool in age sha256sum flock; do
    command -v "$tool" >/dev/null || refuse "missing tool: $tool"
done
[[ -d $copy_dir ]] || refuse "copy directory $copy_dir does not exist"
[[ -s $list && -r $list ]] || refuse "no readable removals list at $list"
recipient_file=$copy_dir/age-recipient.txt
[[ -s $recipient_file ]] || refuse "no age recipient at $recipient_file"
grep -Eq '^age1[0-9a-z]+$' "$recipient_file" || refuse "age-recipient.txt must hold exactly one age public key"

exec 9>"$copy_dir/.removals-copy.lock"
flock -n 9 || refuse "another copy is running in $copy_dir"

# The list only grows, so its length orders the copies: the highest number is the newest. A line
# still being written is left for the next run.
lines=$(wc -l <"$list")
[[ $lines -ge 1 ]] || refuse "the removals list has no complete line"
digest=$(head -n "$lines" "$list" | sha256sum | cut -d' ' -f1)
copy=$copy_dir/$(printf 'removals-%012d-%s.jsonl.age' "$lines" "${digest:0:16}")
if [[ ! -e $copy ]]; then
    partial=$copy.partial
    head -n "$lines" "$list" \
        | age --encrypt --recipient "$(cat "$recipient_file")" --output "$copy.partial" \
        || refuse "encryption failed"
    [[ -s $copy.partial ]] || refuse "encryption wrote nothing"
    mv -- "$copy.partial" "$copy"
fi
if [[ $local_only == true ]]; then
    printf 'REMOVALS_COPY_OK %s, on this host only\n' "$(basename "$copy")"
    exit 0
fi

for tool in rsync ssh; do
    command -v "$tool" >/dev/null || refuse "missing tool: $tool"
done
config=$copy_dir/offsite.env
[[ -s $config ]] || refuse "no off-host target configured at $config"
[[ $(stat -c %a "$config") == 600 ]] || refuse "$config must be mode 0600"
OFFSITE_TARGET= OFFSITE_PORT=22 OFFSITE_PATH= OFFSITE_IDENTITY=
# shellcheck disable=SC1090
. "$config"
[[ $OFFSITE_TARGET =~ ^[A-Za-z0-9._-]+@[A-Za-z0-9.-]+$ ]] || refuse "OFFSITE_TARGET must be user@host"
[[ $OFFSITE_PORT =~ ^[0-9]+$ ]] || refuse "OFFSITE_PORT must be numeric"
[[ -n $OFFSITE_PATH && $OFFSITE_PATH != /* && $OFFSITE_PATH != *..* ]] || refuse "OFFSITE_PATH must be a relative path without .."
[[ -f $OFFSITE_IDENTITY ]] || refuse "OFFSITE_IDENTITY $OFFSITE_IDENTITY is missing"

ssh_cmd="ssh -p $OFFSITE_PORT -i $OFFSITE_IDENTITY -o BatchMode=yes -o StrictHostKeyChecking=yes -o ConnectTimeout=20"
filters=(--include='removals-*.jsonl.age' --exclude='*')
$ssh_cmd "$OFFSITE_TARGET" mkdir -p "$OFFSITE_PATH" || refuse "could not reach the store or create $OFFSITE_PATH"
rsync --archive --ignore-existing --chmod=F600 "${filters[@]}" -e "$ssh_cmd" "$copy_dir/" "$OFFSITE_TARGET:$OFFSITE_PATH/" \
    || refuse "transfer failed"
pending=$(rsync --archive --checksum --dry-run --itemize-changes "${filters[@]}" -e "$ssh_cmd" "$copy_dir/" "$OFFSITE_TARGET:$OFFSITE_PATH/")
[[ -z $pending ]] || { printf '%s\n' "$pending" >&2; refuse "checksum verification found differences after transfer"; }
printf 'REMOVALS_COPY_OK %s, also at %s:%s\n' "$(basename "$copy")" "${OFFSITE_TARGET#*@}" "$OFFSITE_PATH"
