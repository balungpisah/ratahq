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
# Usage (on the host):
#   scripts/development/copy-removals.sh [--list FILE] [--copy-dir DIR] [--local-only]
set -Eeuo pipefail
umask 077

tree=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
list=$tree/deploy/development/runtime/removals/removals.jsonl
copy_dir=$(dirname "$tree")/removals-copies
local_only=false
while [[ $# -gt 0 ]]; do
    case $1 in
        --list) list=$2; shift 2 ;;
        --copy-dir) copy_dir=$2; shift 2 ;;
        --local-only) local_only=true; shift ;;
        *) printf 'REMOVALS_COPY_REFUSED: unknown argument %s\n' "$1" >&2; exit 2 ;;
    esac
done

refuse() {
    printf 'REMOVALS_COPY_REFUSED: %s\n' "$1" >&2
    exit 1
}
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
    trap 'rm -f -- "$copy.partial"' EXIT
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
