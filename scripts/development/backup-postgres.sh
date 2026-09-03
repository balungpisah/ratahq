#!/usr/bin/env bash
# Takes one encrypted logical backup of the development PostgreSQL database.
#
# Runs on the deployment host next to the Compose stack. The dump is a custom-format `pg_dump`
# taken while the stack keeps serving, encrypted with age to the recipient in
# `$BACKUP_DIR/age-recipient.txt`, and described by a sibling manifest. The plaintext dump never
# outlives this script, and the script refuses to run without a recipient so that no unencrypted
# backup can exist at rest. The decrypting identity must live off the host; a backup that can be
# read from the host it protects is not a backup against losing that host.
#
# Usage (on the host):
#   scripts/development/backup-postgres.sh [--compose-dir DIR] [--backup-dir DIR] [--retention-days N]
set -Eeuo pipefail
umask 077

compose_dir=/opt/sabrang/ratahq/deploy/development
backup_dir=/opt/sabrang/backups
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

for tool in docker age jq sha256sum; do
    command -v "$tool" >/dev/null || refuse "missing tool: $tool"
done
[[ -f $compose_dir/compose.yaml ]] || refuse "no compose.yaml in $compose_dir"
[[ -d $backup_dir ]] || refuse "backup directory $backup_dir does not exist"
recipient_file=$backup_dir/age-recipient.txt
[[ -s $recipient_file ]] || refuse "no age recipient at $recipient_file; refusing to write plaintext"
grep -Eq '^age1[0-9a-z]+$' "$recipient_file" || refuse "age-recipient.txt must hold exactly one age public key"
[[ $retention_days =~ ^[0-9]+$ && $retention_days -ge 1 ]] || refuse "retention days must be a positive integer"

compose() { docker compose --project-directory "$compose_dir" "$@"; }
psql_source() { compose exec -T postgres psql -U ratahq_migration -d ratahq --no-align --tuples-only -c "$1"; }

started_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)
backup_id=ratahq-$(date -u +%Y%m%dT%H%M%SZ)
plain=$backup_dir/$backup_id.dump
cipher=$backup_dir/$backup_id.dump.age
manifest=$backup_dir/$backup_id.manifest.json
trap 'if [[ -f $plain ]]; then shred -u -- "$plain" 2>/dev/null || rm -f -- "$plain"; fi' EXIT

compose ps --status running --format '{{.Service}}' | grep -qx postgres || refuse "postgres service is not running"

# Row counts recorded before the dump; the restore rehearsal compares against these, so the
# statistics-based estimate is not good enough and exact counts are taken.
tables=$(psql_source "select relname from pg_stat_user_tables where schemaname = 'public' order by relname")
[[ -n $tables ]] || refuse "no user tables found"
row_counts=$(jq -n '{}')
for table in $tables; do
    count=$(psql_source "select count(*) from public.\"$table\"")
    row_counts=$(jq --arg t "$table" --argjson c "$count" '. + {($t): $c}' <<<"$row_counts")
done
migrations=$(psql_source "select count(*) from public._sqlx_migrations")
server_version=$(psql_source "show server_version")
pg_dump_version=$(compose exec -T postgres pg_dump --version | sed -E 's/^pg_dump \(PostgreSQL\) //')

cutoff_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)
compose exec -T postgres pg_dump -U ratahq_migration -d ratahq --format=custom --compress=6 >"$plain"
[[ -s $plain ]] || refuse "pg_dump produced an empty file"
plain_sha=$(sha256sum "$plain" | cut -d' ' -f1)
plain_bytes=$(stat -c %s "$plain")

age --encrypt --recipients-file "$recipient_file" --output "$cipher" "$plain"
shred -u -- "$plain" 2>/dev/null || rm -f -- "$plain"
cipher_sha=$(sha256sum "$cipher" | cut -d' ' -f1)
cipher_bytes=$(stat -c %s "$cipher")

image_digest=$(docker image inspect ratahq:development --format '{{.Id}}')
runtime_digest=$(sha256sum "$compose_dir/runtime/runtime.json" | cut -d' ' -f1)
genesis_digest=$(sha256sum "$compose_dir/runtime/genesis-plan.json" | cut -d' ' -f1)
finished_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)

jq -n \
    --arg id "$backup_id" \
    --arg started_at "$started_at" --arg cutoff_at "$cutoff_at" --arg finished_at "$finished_at" \
    --arg database ratahq --arg format pg_dump-custom \
    --arg server_version "$server_version" --arg pg_dump_version "$pg_dump_version" \
    --argjson migrations "$migrations" --argjson row_counts "$row_counts" \
    --arg plain_sha "$plain_sha" --argjson plain_bytes "$plain_bytes" \
    --arg cipher_sha "$cipher_sha" --argjson cipher_bytes "$cipher_bytes" \
    --arg cipher_file "$(basename "$cipher")" \
    --arg recipient "$(cat "$recipient_file")" \
    --arg image_digest "$image_digest" --arg runtime_digest "$runtime_digest" --arg genesis_digest "$genesis_digest" \
    '{
        schema_version: 1,
        backup_id: $id,
        started_at: $started_at,
        data_cutoff_at: $cutoff_at,
        finished_at: $finished_at,
        source: {database: $database, format: $format, server_version: $server_version, pg_dump_version: $pg_dump_version, migrations_applied: $migrations, row_counts: $row_counts},
        plaintext: {sha256: $plain_sha, bytes: $plain_bytes},
        ciphertext: {file: $cipher_file, sha256: $cipher_sha, bytes: $cipher_bytes, scheme: "age-x25519", recipient: $recipient},
        compatible_with: {image_id: $image_digest, runtime_json_sha256: $runtime_digest, genesis_plan_sha256: $genesis_digest}
    }' >"$manifest"

# Retention: prune ciphertext and manifest pairs older than the window. Never touch anything else.
find "$backup_dir" -maxdepth 1 -type f \( -name 'ratahq-*.dump.age' -o -name 'ratahq-*.manifest.json' \) \
    -mtime "+$retention_days" -delete

printf 'DEVELOPMENT_BACKUP_OK %s %s %s\n' "$backup_id" "$cipher_sha" "$manifest"
