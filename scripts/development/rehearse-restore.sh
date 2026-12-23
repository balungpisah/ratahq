#!/usr/bin/env bash
# Rehearses recovery from one encrypted backup produced by `backup-postgres.sh`.
#
# Runs on any machine holding the ciphertext, its manifest, the age identity, the exact RataHQ
# image and the runtime configuration directory; it needs nothing from the source host, which is
# the situation a backup exists for. It builds a disposable PostgreSQL on a private Docker network,
# verifies both checksums, restores the dump, re-applies the least-privilege grants, compares every
# table's row count with the manifest, starts the real image against the restored database, waits
# for readiness, checks the exported readiness gauges, proves the consumer API refuses an
# unauthenticated read with a typed problem, stops the process gracefully, restarts it, re-reads
# the row counts, and destroys everything it created. The plaintext dump lives only in a private
# temporary directory that is shredded on exit.
#
# A runtime.json with `removals_file` needs `--removals`: the newest decrypted copy of the removals
# list. The rehearsal works on its own copy of it, and applies every departure and erasure that the
# backup is too old to know.
#
# Usage:
#   scripts/development/rehearse-restore.sh --backup X.dump.age --manifest X.manifest.json \
#       --identity <backup-identity> --runtime-dir deploy/development/runtime \
#       [--removals removals.jsonl] [--image ratahq:development] [--postgres-image postgres:18.6-bookworm] [--record out.json]
set -Eeuo pipefail
umask 077

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
image=ratahq:development
postgres_image=postgres:18.6-bookworm
least_privilege=$script_dir/../../deploy/sql/least-privilege.sql.example
record=
backup= manifest= identity= runtime_dir= removals=
while [[ $# -gt 0 ]]; do
    case $1 in
        --backup) backup=$2; shift 2 ;;
        --manifest) manifest=$2; shift 2 ;;
        --identity) identity=$2; shift 2 ;;
        --runtime-dir) runtime_dir=$2; shift 2 ;;
        --removals) removals=$2; shift 2 ;;
        --image) image=$2; shift 2 ;;
        --postgres-image) postgres_image=$2; shift 2 ;;
        --least-privilege) least_privilege=$2; shift 2 ;;
        --record) record=$2; shift 2 ;;
        *) printf 'RESTORE_REHEARSAL_REFUSED: unknown argument %s\n' "$1" >&2; exit 2 ;;
    esac
done

refuse() {
    printf 'RESTORE_REHEARSAL_REFUSED: %s\n' "$1" >&2
    exit 1
}
sha256() {
    if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi
}
now() { date -u +%Y-%m-%dT%H:%M:%SZ; }
epoch() { date +%s; }

for tool in docker age jq; do
    command -v "$tool" >/dev/null || refuse "missing tool: $tool"
done
[[ -s $backup && -s $manifest && -s $identity ]] || refuse "--backup, --manifest and --identity must name readable files"
[[ -d $runtime_dir ]] || refuse "--runtime-dir must name a directory"
for file in runtime.json genesis-plan.json custody.json management-bootstrap.json; do
    [[ -f $runtime_dir/$file ]] || refuse "runtime directory lacks $file"
done
removals_file=$(jq -r '.removals_file // empty' "$runtime_dir/runtime.json")
if [[ -n $removals_file ]]; then
    [[ -s $removals ]] || refuse "runtime.json names a removals list; --removals must name its newest copy"
elif [[ -n $removals ]]; then
    refuse "runtime.json names no removals_file, so --removals would not be used"
fi
[[ -f $least_privilege ]] || refuse "least-privilege SQL not found at $least_privilege"
docker image inspect "$image" >/dev/null 2>&1 || refuse "image $image is not present locally"
runtime_dir=$(cd "$runtime_dir" && pwd)

suffix=$(od -An -N4 -tx1 /dev/urandom | tr -d ' \n')
net=ratahq-rehearsal-$suffix
pg=ratahq-rehearsal-pg-$suffix
app=ratahq-rehearsal-app-$suffix
tmp=$(mktemp -d)
steps='[]'
owned_destroyed=false
residue=()
destroy_owned() {
    residue=()
    if [[ ${RATAHQ_RESTORE_INJECT_CLEANUP_FAILURE:-} == 1 ]]; then
        residue+=("injected:$app")
        return 1
    fi
    if docker inspect "$app" >/dev/null 2>&1; then
        if ! docker rm -f -v "$app" >/dev/null 2>&1; then
            residue+=("container:$app")
        fi
    fi
    if docker inspect "$pg" >/dev/null 2>&1; then
        if ! docker rm -f -v "$pg" >/dev/null 2>&1; then
            residue+=("container:$pg")
        fi
    fi
    if docker network inspect "$net" >/dev/null 2>&1; then
        if ! docker network rm "$net" >/dev/null 2>&1; then
            residue+=("network:$net")
        fi
    fi
    if [[ ${#residue[@]} -eq 0 ]]; then
        owned_destroyed=true
        return 0
    fi
    owned_destroyed=false
    return 1
}
cleanup() {
    if [[ $owned_destroyed != true ]]; then
        destroy_owned || true
    fi
    if [[ -f $tmp/plain.dump ]]; then shred -u -- "$tmp/plain.dump" 2>/dev/null || rm -P -f -- "$tmp/plain.dump" 2>/dev/null || rm -f -- "$tmp/plain.dump"; fi
    rm -rf -- "$tmp"
}
trap cleanup EXIT
step() { steps=$(jq --arg n "$1" --arg o "$2" --arg t "$(now)" '. + [{step: $n, outcome: $o, at: $t}]' <<<"$steps"); }
fail_step() { step "$1" "refused: $2"; refuse "$1: $2"; }

pg_exec() { docker exec -i "$pg" "$@"; }
psql_target() { pg_exec psql -U ratahq_migration -d ratahq --no-align --tuples-only --set=ON_ERROR_STOP=1 -c "$1"; }
app_curl() { docker exec "$app" curl --silent --show-error --max-time 5 "$@"; }
row_counts() {
    local counts='{}' table count
    for table in $(psql_target "select relname from pg_stat_user_tables where schemaname = 'public' order by relname"); do
        count=$(psql_target "select count(*) from public.\"$table\"")
        counts=$(jq --arg t "$table" --argjson c "$count" '. + {($t): $c}' <<<"$counts")
    done
    printf '%s' "$counts"
}

started_at=$(now)
started_epoch=$(epoch)
backup_id=$(jq -r .backup_id "$manifest")
expected_cipher=$(jq -r .ciphertext.sha256 "$manifest")
expected_plain=$(jq -r .plaintext.sha256 "$manifest")
expected_counts=$(jq -c .source.row_counts "$manifest")
expected_image=$(jq -r .compatible_with.image_id "$manifest")
expected_runtime=$(jq -r .compatible_with.runtime_json_sha256 "$manifest")
expected_genesis=$(jq -r .compatible_with.genesis_plan_sha256 "$manifest")
actual_image=$(docker image inspect "$image" --format '{{.Id}}')
[[ $actual_image == "$expected_image" ]] || fail_step image-compatibility "image $actual_image is not the manifest's $expected_image"
actual_runtime=$(sha256 "$runtime_dir/runtime.json")
actual_genesis=$(sha256 "$runtime_dir/genesis-plan.json")
[[ $actual_runtime == "$expected_runtime" ]] || fail_step runtime-compatibility "runtime.json $actual_runtime is not the manifest's $expected_runtime"
[[ $actual_genesis == "$expected_genesis" ]] || fail_step genesis-compatibility "genesis-plan.json $actual_genesis is not the manifest's $expected_genesis"
step image-compatibility "identical image id, runtime.json and genesis-plan.json"

[[ $(sha256 "$backup") == "$expected_cipher" ]] || fail_step ciphertext-checksum "ciphertext does not match manifest"
step ciphertext-checksum "match"
age --decrypt --identity "$identity" --output "$tmp/plain.dump" "$backup" || fail_step decrypt "age refused the identity or ciphertext"
[[ $(sha256 "$tmp/plain.dump") == "$expected_plain" ]] || fail_step plaintext-checksum "decrypted dump does not match manifest"
step decrypt "plaintext checksum match"

# Rehearsal-only credentials for a database that exists for minutes on a private network.
migration_password=$(od -An -N24 -tx1 /dev/urandom | tr -d ' \n')
runtime_password=$(od -An -N24 -tx1 /dev/urandom | tr -d ' \n')
docker network create --internal "$net" >/dev/null
docker run --detach --name "$pg" --network "$net" \
    --env POSTGRES_DB=ratahq --env POSTGRES_USER=ratahq_migration --env POSTGRES_PASSWORD="$migration_password" \
    "$postgres_image" >/dev/null
for _ in $(seq 1 60); do
    if pg_exec pg_isready -U ratahq_migration -d ratahq >/dev/null 2>&1; then break; fi
    sleep 1
done
pg_exec pg_isready -U ratahq_migration -d ratahq >/dev/null 2>&1 || fail_step isolated-database "postgres did not become ready"
psql_target "create role ratahq_runtime login nosuperuser nocreatedb nocreaterole noinherit noreplication nobypassrls password '$runtime_password'" >/dev/null
step isolated-database "created on private network $net"

restore_started=$(epoch)
pg_exec pg_restore -U ratahq_migration -d ratahq --exit-on-error --single-transaction <"$tmp/plain.dump" || fail_step pg-restore "pg_restore failed"
pg_exec psql -U ratahq_migration -d ratahq --set=ON_ERROR_STOP=1 \
    --set=ratahq_schema=public --set=ratahq_runtime_role=ratahq_runtime --set=ratahq_migration_role=ratahq_migration \
    --file=- <"$least_privilege" >/dev/null || fail_step least-privilege "grant script failed"
step pg-restore "restored in $(( $(epoch) - restore_started ))s with least-privilege grants re-applied"

restored_counts=$(row_counts)
[[ $(jq -cS . <<<"$restored_counts") == $(jq -cS . <<<"$expected_counts") ]] || fail_step row-counts "restored $restored_counts, manifest $expected_counts"
step row-counts "every table equals the manifest"

verify_schema_integrity() {
    local table relkind journal_total part_total col_count bad_macs
    for table in authority_entities authority_tokens operations business_history journal; do
        relkind=$(psql_target "select c.relkind from pg_class c join pg_namespace n on n.oid = c.relnamespace where n.nspname = 'public' and c.relname = '$table'")
        [[ $relkind == r || $relkind == p ]] || fail_step schema-integrity "missing required table public.$table"
    done
    for table in authority_entities authority_tokens; do
        jq -e --arg t "$table" 'has($t)' <<<"$restored_counts" >/dev/null \
            || fail_step schema-integrity "manifest row_counts lacks $table"
    done

    # Partitioned `journal` (relkind = 'p') is excluded from pg_stat_user_tables, which reports
    # only leaf partitions; verify the parent total matches its attached partitions when partitioned.
    relkind=$(psql_target "select c.relkind from pg_class c join pg_namespace n on n.oid = c.relnamespace where n.nspname = 'public' and c.relname = 'journal'")
    journal_total=$(psql_target "select count(*) from public.journal")
    if [[ $relkind == p ]]; then
        part_total=0
        for part in $(psql_target "select c.relname from pg_inherits i join pg_class p on p.oid = i.inhparent join pg_namespace pn on pn.oid = p.relnamespace join pg_class c on c.oid = i.inhrelid where pn.nspname = 'public' and p.relname = 'journal' order by c.relname"); do
            part_count=$(psql_target "select count(*) from public.\"$part\"")
            part_total=$(( part_total + part_count ))
        done
        [[ $journal_total -eq $part_total ]] || fail_step schema-integrity "partitioned journal count $journal_total != partition sum $part_total"
    fi

    # Verify integrity MAC columns on operations (receipt_mac) and business_history (history_mac).
    col_count=$(psql_target "select count(*) from information_schema.columns where table_schema = 'public' and ((table_name = 'operations' and column_name = 'receipt_mac') or (table_name = 'business_history' and column_name = 'history_mac'))")
    [[ $col_count == 2 ]] || fail_step schema-integrity "expected receipt_mac and history_mac columns, found $col_count"
    bad_macs=$(psql_target "select (select count(*) from public.operations where receipt_mac is not null and octet_length(receipt_mac) <> 32) + (select count(*) from public.business_history where history_mac is not null and octet_length(history_mac) <> 32)")
    [[ $bad_macs == 0 ]] || fail_step schema-integrity "found $bad_macs rows with invalid receipt_mac/history_mac length"
}

verify_schema_integrity
step schema-integrity "authority_entities, authority_tokens, receipt_mac/history_mac and journal verified"

# The process runs under its own uid and appends to the list, so it gets a copy it may write.
removals_volume=()
if [[ -n $removals_file ]]; then
    mkdir -m 0777 "$tmp/removals"
    cp -- "$removals" "$tmp/removals/$(basename "$removals_file")"
    chmod 0666 "$tmp/removals/$(basename "$removals_file")"
    chmod 0711 "$tmp"
    removals_volume=(--volume "$tmp/removals:$(dirname "$removals_file")")
fi
start_app() {
    docker run --detach --name "$app" --network "$net" --read-only \
        --tmpfs /tmp:rw,nosuid,nodev,size=16m \
        --env RATAHQ_CONFIG_PATH=/run/config/ratahq/runtime.json \
        --env RATAHQ_DATABASE_URL="postgresql://ratahq_runtime:$runtime_password@$pg:5432/ratahq" \
        --volume "$runtime_dir/runtime.json:/run/config/ratahq/runtime.json:ro" \
        --volume "$runtime_dir/genesis-plan.json:/run/config/ratahq/genesis-plan.json:ro" \
        --volume "$runtime_dir/custody.json:/run/secrets/ratahq/custody.json:ro" \
        --volume "$runtime_dir/management-bootstrap.json:/run/secrets/ratahq/management-bootstrap.json:ro" \
        ${removals_volume[@]+"${removals_volume[@]}"} \
        "$image" >/dev/null
}
wait_ready() {
    for _ in $(seq 1 90); do
        if app_curl --fail --output /dev/null http://127.0.0.1:8791/readyz 2>/dev/null; then return 0; fi
        if [[ $(docker inspect "$app" --format '{{.State.Running}}') != true ]]; then
            docker logs "$app" >&2 || true
            return 1
        fi
        sleep 1
    done
    docker logs "$app" >&2 || true
    return 1
}

start_app
wait_ready || fail_step readiness "process did not admit readiness against the restored database"
ready_epoch=$(epoch)
step readiness "ready $(( ready_epoch - started_epoch ))s after rehearsal start"

if [[ -n $removals_file ]]; then
    settled=$(docker logs "$app" 2>&1 | grep -F '"event":"startup-removals-settled"' | tail -n 1) \
        || fail_step removals "the process did not report the removals list"
    step removals "$(jq -c '{listed, departures_applied, erasures_applied, not_present, appended}' <<<"$settled")"
    # Applying removals writes to the database; the restart below must then change nothing more.
    expected_counts=$(row_counts)
fi

metrics=$(app_curl http://127.0.0.1:8791/metrics)
for component in accepting database service clock; do
    grep -Fq "ratahq_readiness{component=\"$component\"} 1" <<<"$metrics" || fail_step readiness-gauges "component $component is not 1"
done
step readiness-gauges "accepting, database, service and clock all 1"

# curl runs inside the container, so the body comes back over stdout with the status appended.
response=$(app_curl --write-out $'\n%{http_code}' \
    "http://127.0.0.1:8791/api/v1/contribution/claims/$(printf '0%.0s' $(seq 1 32))/dispute-state")
status=${response##*$'\n'}
printf '%s' "${response%$'\n'*}" >"$tmp/problem.json"
[[ $status == 401 ]] || fail_step unauthenticated-read "expected 401, got $status"
jq -e '.code | type == "string"' "$tmp/problem.json" >/dev/null || fail_step unauthenticated-read "refusal is not a typed problem"
step unauthenticated-read "401 with typed problem $(jq -r .code "$tmp/problem.json")"

docker stop --time 30 "$app" >/dev/null
exit_code=$(docker inspect "$app" --format '{{.State.ExitCode}}')
[[ $exit_code == 0 ]] || fail_step graceful-stop "process exited $exit_code"
docker logs "$app" 2>&1 | grep -Fq '"event":"shutdown-complete"' || fail_step graceful-stop "no shutdown-complete event"
step graceful-stop "exit 0 with shutdown-complete"

docker start "$app" >/dev/null
wait_ready || fail_step restart "process did not admit readiness after restart"
# Start-up only reads: it writes no head, row, receipt or journal row. Every table must be
# exactly as it was.
restarted_counts=$(row_counts)
count_drift=$(jq -n --argjson a "$expected_counts" --argjson b "$restarted_counts" \
    '[$a | keys[] | select($a[.] != $b[.]) | {table: ., before: $a[.], after: $b[.]}]')
jq -e 'length == 0' <<<"$count_drift" >/dev/null \
    || fail_step restart "unexpected row-count drift: $(jq -c . <<<"$count_drift")"
step restart "ready again; every durable table unchanged"

finished_at=$(now)
write_record() {
    local outcome=$1 destroyed=$2
    local residue_json
    if [[ ${#residue[@]} -eq 0 ]]; then
        residue_json='[]'
    else
        residue_json=$(printf '%s\n' "${residue[@]}" | jq -R . | jq -s .)
    fi
    result=$(jq -n \
        --arg backup_id "$backup_id" --arg started_at "$started_at" --arg finished_at "$finished_at" \
        --arg cipher "$expected_cipher" --arg plain "$expected_plain" --arg image "$actual_image" \
        --arg postgres_image "$postgres_image" --arg data_cutoff_at "$(jq -r .data_cutoff_at "$manifest")" \
        --arg outcome "$outcome" \
        --argjson rto_seconds "$(( ready_epoch - started_epoch ))" \
        --argjson row_counts "$restored_counts" --argjson steps "$steps" \
        --argjson destroyed "$destroyed" \
        --argjson residue "$residue_json" \
        '{
            schema_version: 1, outcome: $outcome, backup_id: $backup_id,
            started_at: $started_at, finished_at: $finished_at, data_cutoff_at: $data_cutoff_at,
            recovery_time_seconds: $rto_seconds,
            ciphertext_sha256: $cipher, plaintext_sha256: $plain,
            image_id: $image, postgres_image: $postgres_image,
            restored_row_counts: $row_counts, steps: $steps,
            target_destroyed: $destroyed,
            residue: $residue
        }')
    if [[ -n $record ]]; then printf '%s\n' "$result" >"$record"; fi
}

if destroy_owned; then
    step destroy-target "owned containers and network absent"
    write_record RESTORE_REHEARSAL_OK true
    printf 'RESTORE_REHEARSAL_OK %s rto=%ss\n' "$backup_id" "$(( ready_epoch - started_epoch ))"
else
    step destroy-target "owned resources remain: ${residue[*]}"
    write_record RESTORE_REHEARSAL_CLEANUP_FAILED false
    printf 'RESTORE_REHEARSAL_REFUSED: destroy-target: owned resources remain: %s\n' "${residue[*]}" >&2
    exit 1
fi
