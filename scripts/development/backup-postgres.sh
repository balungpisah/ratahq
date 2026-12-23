#!/usr/bin/env bash
# Takes one encrypted logical backup of the development PostgreSQL database.
#
# Runs on the deployment host next to the Compose stack. A REPEATABLE READ snapshot is held
# open so row-count metadata and `pg_dump --snapshot` describe one database state. Dump bytes
# are streamed through age; no plaintext dump file is published. Incomplete ciphertext uses a
# `.partial` suffix and is not a usable backup. The decrypting identity must live off the host.
#
# A failed run raises the RataHQBackupFailed page in the stack's Alertmanager; the next successful
# run resolves it. A run that never starts, or is killed with SIGKILL, raises nothing.
#
# Usage (on the host):
#   scripts/development/backup-postgres.sh [--compose-dir DIR] [--backup-dir DIR] [--retention-days N]
set -Eeuo pipefail
umask 077

# Defaults follow this script's checkout: its own Compose directory, and `backups` beside the tree.
tree=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
compose_dir=$tree/deploy/development
backup_dir=$(dirname "$tree")/backups
retention_days=14
while [[ $# -gt 0 ]]; do
    case $1 in
        --compose-dir) compose_dir=$2; shift 2 ;;
        --backup-dir) backup_dir=$2; shift 2 ;;
        --retention-days) retention_days=$2; shift 2 ;;
        *) printf 'DEVELOPMENT_BACKUP_REFUSED: unknown argument %s\n' "$1" >&2; exit 2 ;;
    esac
done

refuse() {
    printf 'DEVELOPMENT_BACKUP_REFUSED: %s\n' "$1" >&2
    exit 1
}

# `9>&-` keeps the exclusive backup lock (fd 9) out of every child; a lingering Compose or psql
# child must not hold the lock after this script has exited.
compose() { docker compose --project-directory "$compose_dir" "$@" 9>&-; }

# Alertmanager's API is reachable only on its internal network, so its own amtool sends the alert.
# Prometheus cannot watch this script: it scrapes only the RataHQ process.
signal_backup_alert() {
    compose exec -T alertmanager amtool alert add --alertmanager.url=http://127.0.0.1:9093 \
        --start="$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
        --end="$(date -u -d "$1" +%Y-%m-%dT%H:%M:%SZ)" \
        --annotation=summary='The PostgreSQL backup failed; see backup.log on the host' \
        --annotation=runbook='deploy/development/README.md#backup-and-restore' \
        alertname=RataHQBackupFailed severity=page instance=backup-postgres </dev/null >/dev/null 2>&1 \
        || printf 'DEVELOPMENT_BACKUP_ALERT_UNDELIVERED: Alertmanager did not accept the update\n' >&2
}
report_outcome() {
    # An alert that has already ended resolves the one a failed run raised.
    if [[ $1 -eq 0 ]]; then signal_backup_alert now; else signal_backup_alert '+7 days'; fi
}
# A signal must end the run with its own status: bash otherwise enters the EXIT trap with status 0.
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'status=$?; trap "" HUP INT TERM; trap - EXIT; report_outcome "$status"; exit "$status"' EXIT

for tool in docker age jq sha256sum flock; do
    command -v "$tool" >/dev/null || refuse "missing tool: $tool"
done
[[ -f $compose_dir/compose.yaml ]] || refuse "no compose.yaml in $compose_dir"
[[ -d $backup_dir ]] || refuse "backup directory $backup_dir does not exist"
recipient_file=$backup_dir/age-recipient.txt
[[ -s $recipient_file ]] || refuse "no age recipient at $recipient_file; refusing to write plaintext"
grep -Eq '^age1[0-9a-z]+$' "$recipient_file" || refuse "age-recipient.txt must hold exactly one age public key"
[[ $retention_days =~ ^[0-9]+$ && $retention_days -ge 1 ]] || refuse "retention days must be a positive integer"

psql_on_snapshot() {
    # --quiet suppresses BEGIN/SET/COMMIT command tags so only the query's tuples reach stdout.
    compose exec -T postgres psql -U ratahq_migration -d ratahq --quiet --no-align --tuples-only --set=ON_ERROR_STOP=1 -c "$1"
}

exec 9>"$backup_dir/.ratahq-backup.lock"
flock -n 9 || refuse "another backup is running in $backup_dir"

tmp=$(mktemp -d)
hold_pid=
cipher_partial=
manifest_partial=
cleanup() {
    local status=$?
    # A second signal must not end the run before its alert is sent.
    trap '' HUP INT TERM
    if declare -F release_holder >/dev/null; then release_holder; fi
    compose exec -T postgres rm -f /tmp/ratahq-pg-snapshot /tmp/ratahq-pg-snapshot.ready >/dev/null 2>&1 || true
    rm -f -- ${cipher_partial:+"$cipher_partial"} ${manifest_partial:+"$manifest_partial"}
    rm -rf -- "$tmp"
    trap - EXIT
    report_outcome "$status"
    exit "$status"
}
trap cleanup EXIT

compose ps --status running --format '{{.Service}}' | grep -qx postgres || refuse "postgres service is not running"

# Everything the manifest needs from outside the database is read before the dump, so a missing
# input refuses the run instead of leaving a ciphertext without its manifest. The image is the one
# the ratahq container runs, which RATAHQ_IMAGE may have set to something other than the local tag.
# `ps --all` also lists containers left by `docker compose run`; only the service's own one counts.
image_digest=
app_containers=$(compose ps --all --quiet ratahq)
if [[ -n $app_containers ]]; then
    # shellcheck disable=SC2086 # one container id per word
    image_digest=$(docker inspect --format \
        '{{if eq (index .Config.Labels "com.docker.compose.oneoff") "False"}}{{.Image}}{{end}}' \
        $app_containers | sed '/^$/d') || refuse "cannot inspect the ratahq container"
fi
if [[ -z $image_digest ]]; then
    image_reference=$(compose config --format json | jq -er '.services.ratahq.image') || refuse "compose resolves no ratahq image"
    image_digest=$(docker image inspect "$image_reference" --format '{{.Id}}') || refuse "ratahq image $image_reference is not present"
fi
[[ $image_digest =~ ^sha256:[0-9a-f]{64}$ ]] || refuse "ratahq image id is malformed: $image_digest"
runtime_digest=$(sha256sum "$compose_dir/runtime/runtime.json" | cut -d' ' -f1) || refuse "cannot read runtime.json"
genesis_digest=$(sha256sum "$compose_dir/runtime/genesis-plan.json" | cut -d' ' -f1) || refuse "cannot read genesis-plan.json"

unique=$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')
backup_id=ratahq-$(date -u +%Y%m%dT%H%M%SZ)-$unique
cipher=$backup_dir/$backup_id.dump.age
manifest=$backup_dir/$backup_id.manifest.json
cipher_partial=$cipher.partial
manifest_partial=$manifest.partial
set -C
: >"$cipher_partial" || refuse "refused to clobber $cipher_partial"
: >"$manifest_partial" || refuse "refused to clobber $manifest_partial"
set +C
# Recreate as empty exclusive targets for age/jq.
rm -f -- "$cipher_partial" "$manifest_partial"
set -C
: >"$cipher_partial" || refuse "refused to clobber $cipher_partial"
set +C

compose exec -T postgres bash -c 'rm -f /tmp/ratahq-pg-snapshot /tmp/ratahq-pg-snapshot.ready'
holder_name=ratahq-backup-snapshot-holder-$unique
compose exec -T postgres bash -c "psql -U ratahq_migration -d ratahq -v ON_ERROR_STOP=1 --quiet --no-align --tuples-only <<EOF
SET application_name = '$holder_name';
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
\\o /tmp/ratahq-pg-snapshot
SELECT pg_export_snapshot();
\\o
\\! touch /tmp/ratahq-pg-snapshot.ready
SELECT pg_sleep(1800);
COMMIT;
EOF" >/dev/null 2>"$tmp/holder.stderr" &
hold_pid=$!
# The holder is always ended by pg_terminate_backend, so its "server closed the connection"
# stderr is expected noise; it is shown only when the holder dies before exporting.
# Ends the snapshot-holding session server-side (the client is a Compose child that a signal
# does not reliably reach), then reaps the client.
release_holder() {
    compose exec -T postgres psql -U ratahq_migration -d ratahq --quiet --no-align --tuples-only -c \
        "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE application_name = '$holder_name' AND pid <> pg_backend_pid()" \
        >/dev/null 2>&1 || true
    if [[ -n ${hold_pid:-} ]]; then
        kill "$hold_pid" 2>/dev/null || true
        wait "$hold_pid" 2>/dev/null || true
        hold_pid=
    fi
}

snapshot_id=
for _ in $(seq 1 100); do
    if compose exec -T postgres test -f /tmp/ratahq-pg-snapshot.ready >/dev/null 2>&1; then
        snapshot_id=$(compose exec -T postgres cat /tmp/ratahq-pg-snapshot | tr -d '[:space:]')
        break
    fi
    if ! kill -0 "$hold_pid" 2>/dev/null; then
        cat -- "$tmp/holder.stderr" >&2 2>/dev/null || true
        refuse "snapshot holder exited before exporting a snapshot"
    fi
    sleep 0.1
done
[[ $snapshot_id =~ ^[0-9A-Fa-f]{8}-[0-9A-Fa-f]{8}-[0-9]+$ ]] || refuse "exported snapshot identifier is malformed: $snapshot_id"

tables=$(psql_on_snapshot "
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
SET TRANSACTION SNAPSHOT '$snapshot_id';
SELECT relname FROM pg_stat_user_tables WHERE schemaname = 'public' ORDER BY relname;
COMMIT;
")
[[ -n $tables ]] || refuse "no user tables found"

row_counts=$(jq -n '{}')
for table in $tables; do
    [[ $table =~ ^[a-zA-Z0-9_]+$ ]] || refuse "refusing to quote unexpected table name $table"
    count=$(psql_on_snapshot "
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
SET TRANSACTION SNAPSHOT '$snapshot_id';
SELECT count(*) FROM public.\"$table\";
COMMIT;
")
    [[ $count =~ ^[0-9]+$ ]] || refuse "non-integer count for $table"
    row_counts=$(jq --arg t "$table" --argjson c "$count" '. + {($t): $c}' <<<"$row_counts")
done

migrations=$(psql_on_snapshot "
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
SET TRANSACTION SNAPSHOT '$snapshot_id';
SELECT count(*) FROM public._sqlx_migrations;
COMMIT;
")
server_version=$(psql_on_snapshot "show server_version")
pg_dump_version=$(compose exec -T postgres pg_dump --version | sed -E 's/^pg_dump \(PostgreSQL\) //')

started_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)
cutoff_at=$started_at

set -o pipefail
compose exec -T postgres pg_dump -U ratahq_migration -d ratahq --format=custom --compress=6 \
    --snapshot="$snapshot_id" \
    | tee >(sha256sum | awk '{print $1}' >"$tmp/plain.sha") >(wc -c >"$tmp/plain.bytes") \
    | age --encrypt --recipients-file "$recipient_file" --output "$cipher_partial" 9>&-
set +o pipefail

release_holder
compose exec -T postgres rm -f /tmp/ratahq-pg-snapshot /tmp/ratahq-pg-snapshot.ready >/dev/null 2>&1 || true

[[ -s $cipher_partial ]] || refuse "age produced an empty ciphertext"
# The digest and byte-count taps are process substitutions; bash does not wait for them, so give
# them a bounded moment to flush before reading their single-line outputs.
for _ in $(seq 1 100); do
    [[ -s $tmp/plain.sha && -s $tmp/plain.bytes ]] && break
    sleep 0.1
done
plain_sha=$(tr -d '[:space:]' <"$tmp/plain.sha")
plain_bytes=$(tr -d '[:space:]' <"$tmp/plain.bytes")
[[ $plain_sha =~ ^[0-9a-f]{64}$ ]] || refuse "plaintext stream hash missing"
[[ $plain_bytes =~ ^[0-9]+$ && $plain_bytes -ge 1 ]] || refuse "plaintext stream was empty"

cipher_sha=$(sha256sum "$cipher_partial" | cut -d' ' -f1)
cipher_bytes=$(stat -c %s "$cipher_partial")
finished_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)

jq -n \
    --arg id "$backup_id" \
    --arg started_at "$started_at" --arg cutoff_at "$cutoff_at" --arg finished_at "$finished_at" \
    --arg snapshot_id "$snapshot_id" \
    --arg database ratahq --arg format pg_dump-custom \
    --arg server_version "$server_version" --arg pg_dump_version "$pg_dump_version" \
    --argjson migrations "$migrations" --argjson row_counts "$row_counts" \
    --arg plain_sha "$plain_sha" --argjson plain_bytes "$plain_bytes" \
    --arg cipher_sha "$cipher_sha" --argjson cipher_bytes "$cipher_bytes" \
    --arg cipher_file "$(basename "$cipher")" \
    --arg recipient "$(cat "$recipient_file")" \
    --arg image_digest "$image_digest" --arg runtime_digest "$runtime_digest" --arg genesis_digest "$genesis_digest" \
    '{
        schema_version: 2,
        backup_id: $id,
        started_at: $started_at,
        data_cutoff_at: $cutoff_at,
        finished_at: $finished_at,
        snapshot: {postgresql_snapshot_id: $snapshot_id},
        source: {database: $database, format: $format, server_version: $server_version, pg_dump_version: $pg_dump_version, migrations_applied: $migrations, row_counts: $row_counts},
        plaintext: {sha256: $plain_sha, bytes: $plain_bytes, at_rest: false},
        ciphertext: {file: $cipher_file, sha256: $cipher_sha, bytes: $cipher_bytes, scheme: "age-x25519", recipient: $recipient},
        compatible_with: {image_id: $image_digest, runtime_json_sha256: $runtime_digest, genesis_plan_sha256: $genesis_digest}
    }' >"$manifest_partial"
mv -f "$cipher_partial" "$cipher"
cipher_partial=
mv -f "$manifest_partial" "$manifest"
manifest_partial=

find "$backup_dir" -maxdepth 1 -type f \( -name 'ratahq-*.dump.age' -o -name 'ratahq-*.manifest.json' \) \
    -mtime "+$retention_days" -delete
find "$backup_dir" -maxdepth 1 -type f -name 'ratahq-*.partial' -mmin +60 -delete || true

printf 'DEVELOPMENT_BACKUP_OK %s %s %s\n' "$backup_id" "$cipher_sha" "$manifest"
