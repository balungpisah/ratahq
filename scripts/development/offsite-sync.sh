#!/usr/bin/env bash
# Copies encrypted backups and their manifests to an off-host store over SSH.
#
# Runs on the deployment host after `backup-postgres.sh`. The target is any
# rsync-over-SSH endpoint described by `$BACKUP_DIR/offsite.env`:
#
#   OFFSITE_TARGET=<user>@<store-host>
#   OFFSITE_PORT=22
#   OFFSITE_PATH=ratahq-backups
#   OFFSITE_IDENTITY=/path/to/private-key
#
# Only ciphertext and manifests leave the host; the age recipient file, logs and this
# configuration stay. After the transfer a checksum-mode dry run must report nothing to change,
# which proves every byte on the store equals the local copy. Deletions are never propagated, so
# the store's retention is governed by the store, not by this host.
set -Eeuo pipefail

# The same default as backup-postgres.sh: `backups` beside this script's checkout.
tree=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
backup_dir=$(dirname "$tree")/backups
while [[ $# -gt 0 ]]; do
    case $1 in
        --backup-dir) backup_dir=$2; shift 2 ;;
        *) printf 'OFFSITE_SYNC_REFUSED: unknown argument %s\n' "$1" >&2; exit 2 ;;
    esac
done

refuse() {
    printf 'OFFSITE_SYNC_REFUSED: %s\n' "$1" >&2
    exit 1
}
for tool in rsync ssh; do
    command -v "$tool" >/dev/null || refuse "missing tool: $tool"
done
config=$backup_dir/offsite.env
[[ -s $config ]] || refuse "no off-site target configured at $config"
[[ $(stat -c %a "$config") == 600 ]] || refuse "$config must be mode 0600"
OFFSITE_TARGET= OFFSITE_PORT=22 OFFSITE_PATH= OFFSITE_IDENTITY=
# shellcheck disable=SC1090
. "$config"
[[ $OFFSITE_TARGET =~ ^[A-Za-z0-9._-]+@[A-Za-z0-9.-]+$ ]] || refuse "OFFSITE_TARGET must be user@host"
[[ $OFFSITE_PORT =~ ^[0-9]+$ ]] || refuse "OFFSITE_PORT must be numeric"
[[ -n $OFFSITE_PATH && $OFFSITE_PATH != /* && $OFFSITE_PATH != *..* ]] || refuse "OFFSITE_PATH must be a relative path without .."
[[ -f $OFFSITE_IDENTITY ]] || refuse "OFFSITE_IDENTITY $OFFSITE_IDENTITY is missing"

ssh_cmd="ssh -p $OFFSITE_PORT -i $OFFSITE_IDENTITY -o BatchMode=yes -o StrictHostKeyChecking=yes -o ConnectTimeout=20"
filters=(--include='ratahq-*.dump.age' --include='ratahq-*.manifest.json' --exclude='*')

count=$(find "$backup_dir" -maxdepth 1 -type f -name 'ratahq-*.dump.age' | wc -l)
[[ $count -gt 0 ]] || refuse "no encrypted backups to sync"

$ssh_cmd "$OFFSITE_TARGET" mkdir -p "$OFFSITE_PATH" || refuse "could not reach the store or create $OFFSITE_PATH"
rsync --archive --chmod=F600 "${filters[@]}" -e "$ssh_cmd" "$backup_dir/" "$OFFSITE_TARGET:$OFFSITE_PATH/" \
    || refuse "transfer failed"
pending=$(rsync --archive --checksum --dry-run --itemize-changes "${filters[@]}" -e "$ssh_cmd" "$backup_dir/" "$OFFSITE_TARGET:$OFFSITE_PATH/")
[[ -z $pending ]] || { printf '%s\n' "$pending" >&2; refuse "checksum verification found differences after transfer"; }

printf 'OFFSITE_SYNC_OK %s files verified by checksum at %s:%s\n' "$((count * 2))" "${OFFSITE_TARGET#*@}" "$OFFSITE_PATH"
