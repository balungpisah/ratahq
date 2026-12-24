#!/usr/bin/env bash
# Disposable live drill for the T03/T04/T05 backup and restore contracts.
#
# It stands up a throwaway Compose stack (PostgreSQL + the local ratahq:development image) under
# a private project name, then exercises `backup-postgres.sh` and `rehearse-restore.sh` the way
# the audit acceptance criteria demand:
#
#   T03  a concurrent writer commits rows while the backup runs; the manifest's row counts must
#        equal the restored counts exactly; a byte-flipped archive must still be refused.
#   T04  the encryptor is SIGKILLed mid-stream at several points and the whole backup script is
#        SIGKILLed once; no plaintext dump and no completed manifest may exist for those runs;
#        two backups launched in the same second must not share files; a normal backup restores.
#   T05  a normal rehearsal leaves no owned container or network behind; an injected cleanup
#        failure exits nonzero with `target_destroyed: false` and exact residue; changed
#        runtime/genesis bytes are refused before any container is created.
#
# `backup-postgres.sh` is a Linux host script (flock, GNU stat), so it runs inside a small Linux
# tool container that talks to the host Docker daemon over the socket. `rehearse-restore.sh` runs
# on this host. Nothing here touches a real backup directory, a real identity, or a real stack.
# Runtime material (custody key, genesis plan, management bootstrap) is minted fresh by
# `ratahq-api init` for this run only, as local-stack.sh does; deploy/development/runtime/ is never
# read. The scratch tree is private to this user (directories 0700, secrets 0600 owned by the
# service uid), and cleanup removes only the containers and networks this run created.
#
# Usage:
#   scripts/development/drill-backup-restore.sh [--evidence-dir DIR] [--keep]
set -Eeuo pipefail
umask 077

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
evidence_dir=
keep=0
while [[ $# -gt 0 ]]; do
    case $1 in
        --evidence-dir) evidence_dir=$2; shift 2 ;;
        --keep) keep=1; shift ;;
        *) printf 'BACKUP_RESTORE_DRILL_REFUSED: unknown argument %s\n' "$1" >&2; exit 2 ;;
    esac
done

refuse() {
    printf 'BACKUP_RESTORE_DRILL_REFUSED: %s\n' "$1" >&2
    exit 1
}
note() { printf 'drill: %s\n' "$1"; }

for tool in docker age age-keygen jq python3; do
    command -v "$tool" >/dev/null || refuse "missing tool: $tool"
done
docker info >/dev/null 2>&1 || refuse "docker daemon is unavailable"
docker image inspect ratahq:development >/dev/null 2>&1 || refuse "ratahq:development image is not present"

suffix=$(od -An -N4 -tx1 /dev/urandom | tr -d ' \n')
project=ratahq-drill-$suffix
# The scratch tree must live on a path the Docker daemon can bind-mount from this host.
scratch=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-drill.XXXXXX")
scratch=$(cd "$scratch" && pwd -P)
compose_dir=$scratch/compose
backup_dir=$scratch/backups
tools=ratahq-drill-tools-$suffix
migration_password=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
runtime_password=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
results='{}'
record() { results=$(jq --arg k "$1" --argjson v "$2" '. + {($k): $v}' <<<"$results"); }
record_text() { record "$1" "$(jq -n --arg v "$2" '$v')"; }

compose() { docker compose --project-directory "$compose_dir" "$@"; }
pg() { docker exec -i "$(compose ps -q postgres)" psql -U ratahq_migration -d ratahq --no-align --tuples-only --set=ON_ERROR_STOP=1 -c "$1"; }
tool() { docker exec "$tools" "$@"; }

cleanup() {
    local status=$?
    if [[ $keep -eq 1 ]]; then
        note "keeping $scratch and project $project (--keep)"
        exit "$status"
    fi
    docker rm -f "$tools" "$project-helper" >/dev/null 2>&1 || true
    if [[ -f $compose_dir/compose.yaml ]]; then
        compose down -v --remove-orphans >/dev/null 2>&1 || true
    fi
    # Only what this run's injected-cleanup-failure rehearsal deliberately left behind, by the
    # exact names its record reports. Other rehearsals on this daemon are not ours to remove.
    if [[ -s $inject_record ]]; then
        remove_rehearsal_residue "$(jq -r '.residue[]? // empty' "$inject_record" 2>/dev/null | head -1)"
    fi
    # init may have failed with the bootstrap directory still owned by the service uid.
    if [[ -d $scratch/bootstrap ]]; then
        docker run --rm --network none --user 0:0 --entrypoint /bin/sh -v "$scratch/bootstrap:/bootstrap" \
            ratahq:development -ec 'chown -R "$1:$2" /bootstrap' sh "$(id -u)" "$(id -g)" >/dev/null 2>&1 || true
    fi
    rm -rf -- "$scratch"
    exit "$status"
}
# `injected:ratahq-rehearsal-app-<suffix>` names one rehearsal; remove its app, database and network.
remove_rehearsal_residue() {
    local app=${1#injected:} suffix
    [[ $app == ratahq-rehearsal-app-* ]] || return 0
    suffix=${app#ratahq-rehearsal-app-}
    [[ $suffix =~ ^[0-9a-f]{8}$ ]] || return 0
    docker rm -f -v "ratahq-rehearsal-app-$suffix" "ratahq-rehearsal-pg-$suffix" >/dev/null 2>&1 || true
    docker network rm "ratahq-rehearsal-$suffix" >/dev/null 2>&1 || true
}
inject_record=$scratch/restore-inject.json
trap cleanup EXIT

# ---------------------------------------------------------------------------------------------
# Disposable stack: the development compose contract minus edge/observability services.
# ---------------------------------------------------------------------------------------------
mkdir -p "$compose_dir/sql" "$backup_dir" "$scratch/bootstrap"
cp "$repo/deploy/development/create-runtime-role.sh" "$compose_dir/create-runtime-role.sh"
cp "$repo/deploy/sql/least-privilege.sql.example" "$compose_dir/sql/least-privilege.sql.example"
# Every directory is private to this user. Containers reach files through single-file bind mounts,
# which do not traverse these directories, so only the files themselves need to be readable by the
# container uid: the tracked, nonsecret role script (executed by the postgres uid) and grant SQL.
chmod 700 "$scratch" "$compose_dir" "$compose_dir/sql" "$backup_dir"
chmod 755 "$compose_dir/create-runtime-role.sh"
chmod 644 "$compose_dir/sql/least-privilege.sql.example"

# Throwaway runtime material for this run, minted as local-stack.sh does. init refuses an existing
# output directory, so it writes into a fresh child of a service-owned parent.
helper() { docker run --rm --name "$project-helper" --network none "$@"; }
helper --user 0:0 --entrypoint /bin/sh -v "$scratch/bootstrap:/bootstrap" ratahq:development \
    -ec 'chown 65532:65532 /bootstrap; chmod 700 /bootstrap' >/dev/null
helper --user 65532:65532 -v "$scratch/bootstrap:/bootstrap" ratahq:development \
    init --directory /bootstrap/runtime --public-origin https://ratahq-drill.invalid --listen 0.0.0.0:8791 >/dev/null \
    || refuse "ratahq-api init failed; is ratahq:development current?"
# Keep only what the stack mounts. The custody key and management bootstrap stay 0600 and owned by
# the service uid; runtime.json and genesis-plan.json are nonsecret and must be hashed by this user
# (backup manifest, rehearsal compatibility). The drill never onboards, so the credentials init
# also wrote are deleted rather than left in /tmp.
helper --user 0:0 --entrypoint /bin/sh -v "$scratch/bootstrap:/bootstrap" ratahq:development -ec '
    cd /bootstrap/runtime
    rm -f manager-credential.json demo-credential.json bootstrap-summary.json
    chown 65532:65532 custody.json management-bootstrap.json
    chmod 0600 custody.json management-bootstrap.json
    chown "$1:$2" /bootstrap /bootstrap/runtime runtime.json genesis-plan.json
    chmod 0700 /bootstrap /bootstrap/runtime
    chmod 0644 runtime.json genesis-plan.json
    # The service writes its removals list here, inside a tree only this user can enter.
    chmod 0777 removals
' sh "$(id -u)" "$(id -g)" >/dev/null
mv "$scratch/bootstrap/runtime" "$compose_dir/runtime"
rmdir "$scratch/bootstrap"
# init embeds absolute paths. Relocate the references and the removals list, never a pinned digest.
python3 - "$compose_dir/runtime/runtime.json" <<'PY'
import json, pathlib, sys
path = pathlib.Path(sys.argv[1])
config = json.loads(path.read_text())
for field, target in {
    "custody_bundle": "/run/secrets/ratahq/custody.json",
    "genesis_plan": "/run/config/ratahq/genesis-plan.json",
    "management_bootstrap": "/run/secrets/ratahq/management-bootstrap.json",
}.items():
    config[field]["path"] = target
config["removals_file"] = "/var/lib/ratahq/removals/removals.jsonl"
path.write_text(json.dumps(config, indent=2) + "\n")
PY
# The scratch tree must stay private: refuse to continue if any directory is wider than 0700, the
# secrets are wider than 0600, or init left a credential behind.
python3 - "$scratch" "$compose_dir" <<'PY' || refuse "scratch tree is not private"
import os, stat, sys
scratch, compose = sys.argv[1:]
for directory in (scratch, compose, f"{compose}/runtime", f"{compose}/sql", f"{scratch}/backups"):
    mode = stat.S_IMODE(os.stat(directory).st_mode)
    if mode & 0o077:
        sys.exit(f"{directory} is {mode:04o}")
for secret in ("custody.json", "management-bootstrap.json"):
    mode = stat.S_IMODE(os.lstat(f"{compose}/runtime/{secret}").st_mode)
    if mode & 0o077:
        sys.exit(f"{secret} is {mode:04o}")
leftover = {"manager-credential.json", "demo-credential.json", "bootstrap-summary.json"} & set(os.listdir(f"{compose}/runtime"))
if leftover:
    sys.exit(f"credentials left in the scratch runtime: {sorted(leftover)}")
PY
cat >"$compose_dir/compose.yaml" <<EOF
name: $project
services:
  postgres:
    image: postgres:18.6-bookworm
    environment:
      POSTGRES_DB: ratahq
      POSTGRES_USER: ratahq_migration
      POSTGRES_PASSWORD: $migration_password
      RATAHQ_RUNTIME_PASSWORD: $runtime_password
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -h 127.0.0.1 -U ratahq_migration -d ratahq"]
      interval: 2s
      timeout: 3s
      retries: 30
    volumes:
      - postgres-data:/var/lib/postgresql
      - ./create-runtime-role.sh:/docker-entrypoint-initdb.d/10-create-runtime-role.sh:ro
    networks: [backend]
  migrate:
    image: ratahq:development
    command: ["--migrate-only"]
    environment:
      RATAHQ_DATABASE_URL: postgresql://ratahq_migration:$migration_password@postgres:5432/ratahq
    depends_on:
      postgres:
        condition: service_healthy
    networks: [backend]
    restart: "no"
  grant-runtime:
    image: postgres:18.6-bookworm
    command:
      - sh
      - -ec
      - >-
        psql "postgresql://ratahq_migration:\$\${RATAHQ_MIGRATION_PASSWORD}@postgres:5432/ratahq"
        --set=ratahq_schema=public
        --set=ratahq_runtime_role=ratahq_runtime
        --set=ratahq_migration_role=ratahq_migration
        --file=/deployment/least-privilege.sql.example
    environment:
      RATAHQ_MIGRATION_PASSWORD: $migration_password
    volumes:
      - ./sql/least-privilege.sql.example:/deployment/least-privilege.sql.example:ro
    depends_on:
      migrate:
        condition: service_completed_successfully
    networks: [backend]
    restart: "no"
  ratahq:
    image: ratahq:development
    read_only: true
    tmpfs:
      - /tmp:rw,nosuid,nodev,size=16m
    environment:
      RATAHQ_CONFIG_PATH: /run/config/ratahq/runtime.json
      RATAHQ_DATABASE_URL: postgresql://ratahq_runtime:$runtime_password@postgres:5432/ratahq
    volumes:
      - ./runtime/runtime.json:/run/config/ratahq/runtime.json:ro
      - ./runtime/genesis-plan.json:/run/config/ratahq/genesis-plan.json:ro
      - ./runtime/custody.json:/run/secrets/ratahq/custody.json:ro
      - ./runtime/management-bootstrap.json:/run/secrets/ratahq/management-bootstrap.json:ro
      - ./runtime/removals:/var/lib/ratahq/removals
    depends_on:
      grant-runtime:
        condition: service_completed_successfully
    healthcheck:
      test: ["CMD", "curl", "--fail", "--silent", "--show-error", "http://127.0.0.1:8791/readyz"]
      interval: 2s
      timeout: 3s
      retries: 30
      start_period: 5s
    networks: [backend]
networks:
  backend:
    internal: true
volumes:
  postgres-data:
EOF

note "starting disposable stack $project"
compose up -d --wait ratahq >/dev/null 2>&1 || { compose logs --no-color | tail -40 >&2; refuse "disposable stack did not become healthy"; }

# Drill tables: one the concurrent writer fills, one bulk table so the dump takes long enough to
# be interrupted. Both are ordinary public tables and therefore part of every count comparison.
pg "create table public.drill_writes (id bigserial primary key, payload text not null)" >/dev/null
pg "create table public.drill_bulk (id bigint primary key, payload text not null)" >/dev/null
pg "insert into public.drill_bulk select g, md5(g::text) || md5((g*7)::text) from generate_series(1, 700000) g" >/dev/null

age-keygen -o "$scratch/identity.agekey" 2>/dev/null
age-keygen -y "$scratch/identity.agekey" >"$backup_dir/age-recipient.txt"

note "starting Linux tool container $tools"
docker run -d --name "$tools" \
    -v /var/run/docker.sock:/var/run/docker.sock \
    -v "$scratch:$scratch" \
    -v "$repo:$repo:ro" \
    -w "$repo" \
    docker:cli sleep 7200 >/dev/null
tool sh -c 'apk add --no-cache age jq bash coreutils util-linux-misc procps >/dev/null 2>&1' \
    || refuse "tool container could not install age/jq/bash/coreutils/flock"
tool sh -c 'command -v flock && command -v age && command -v jq && command -v bash && command -v pgrep' >/dev/null \
    || refuse "tool container lacks a required command"

backup_cmd="bash $repo/scripts/development/backup-postgres.sh --compose-dir $compose_dir --backup-dir $backup_dir"

# ---------------------------------------------------------------------------------------------
# T03: concurrent writer during the backup; manifest counts must match the restored snapshot.
# ---------------------------------------------------------------------------------------------
note "T03: backup under a concurrent writer"
docker exec -d "$(compose ps -q postgres)" bash -c \
    "for i in \$(seq 1 3000); do psql -U ratahq_migration -d ratahq -q -c \"insert into public.drill_writes(payload) values ('w-'||\$i)\" >/dev/null || exit 1; sleep 0.01; done"
sleep 1
count_before=$(pg "select count(*) from public.drill_writes")
t03_output=$(tool $backup_cmd 2>&1) || { printf '%s\n' "$t03_output" >&2; refuse "T03 backup failed"; }
count_after=$(pg "select count(*) from public.drill_writes")
t03_id=$(awk '/^DEVELOPMENT_BACKUP_OK/ {print $2}' <<<"$t03_output")
[[ -n $t03_id ]] || refuse "T03 backup printed no backup id"
# Only the tools container can read the private backup files. The host rehearsal
# needs both, so stream them into private copies owned by the drill user.
t03_manifest=$scratch/$t03_id.manifest.json
t03_cipher=$scratch/$t03_id.dump.age
(
    umask 077
    tool cat "$backup_dir/$t03_id.manifest.json" >"$t03_manifest"
    tool cat "$backup_dir/$t03_id.dump.age" >"$t03_cipher"
)
manifest_count=$(jq -r '.source.row_counts.drill_writes' "$t03_manifest")
[[ $manifest_count =~ ^[0-9]+$ ]] || refuse "manifest lacks drill_writes count"
(( count_before <= manifest_count && manifest_count < count_after )) \
    || refuse "writer did not commit across the backup window: before=$count_before manifest=$manifest_count after=$count_after"
[[ $(jq -r '.plaintext.at_rest' "$t03_manifest") == false ]] || refuse "manifest claims plaintext at rest"
ls "$backup_dir"/*.dump >/dev/null 2>&1 && refuse "a plaintext dump exists after a successful backup"
record t03 "$(jq -n --argjson b "$count_before" --argjson m "$manifest_count" --argjson a "$count_after" --arg id "$t03_id" \
    '{backup_id: $id, drill_writes_before_backup: $b, drill_writes_in_manifest: $m, drill_writes_after_backup: $a}')"

# Wait for the writer to finish so later phases do not see a moving target.
for _ in $(seq 1 120); do
    running=$(pg "select count(*) from pg_stat_activity where query ilike 'insert into public.drill_writes%'" || echo 1)
    [[ $running == 0 ]] && break
    sleep 1
done

# The newest copy of the removals list, readable by this user, as an operator would decrypt it.
removals_copy=$scratch/removals.jsonl
helper --user 0:0 --entrypoint /bin/sh -v "$compose_dir/runtime/removals:/list:ro" -v "$scratch:/copy" \
    ratahq:development -ec 'cp /list/removals.jsonl /copy/removals.jsonl; chown "$1:$2" /copy/removals.jsonl' \
    sh "$(id -u)" "$(id -g)" >/dev/null || refuse "the stack wrote no removals list"

note "T03/T04: normal encrypted backup restores"
restore_record=$scratch/restore-normal.json
"$repo/scripts/development/rehearse-restore.sh" \
    --backup "$t03_cipher" --manifest "$t03_manifest" --identity "$scratch/identity.agekey" \
    --runtime-dir "$compose_dir/runtime" --removals "$removals_copy" --record "$restore_record" >"$scratch/restore-normal.log" 2>&1 \
    || { cat "$scratch/restore-normal.log" >&2; refuse "normal restore rehearsal failed"; }
grep -q '^RESTORE_REHEARSAL_OK' "$scratch/restore-normal.log" || refuse "normal rehearsal did not print RESTORE_REHEARSAL_OK"
[[ $(jq -r '.outcome' "$restore_record") == RESTORE_REHEARSAL_OK ]] || refuse "restore record outcome is not OK"
# The console reports the outcome and recovery time. Step results are in the record.
jq -e 'any(.steps[]; .step == "removals" and (.outcome | fromjson | (.listed | type == "number") and .splits_pending == 0))' \
    "$restore_record" >/dev/null || refuse "normal rehearsal did not settle the removals list"
[[ $(jq -r '.target_destroyed' "$restore_record") == true ]] || refuse "normal rehearsal did not record destruction"
[[ $(jq -r '.restored_row_counts.drill_writes' "$restore_record") == "$manifest_count" ]] \
    || refuse "restored drill_writes count differs from the manifest"
[[ -z $(docker ps -aq --filter "name=ratahq-rehearsal-") ]] || refuse "rehearsal containers remain after a normal run"
[[ -z $(docker network ls -q --filter "name=ratahq-rehearsal-") ]] || refuse "rehearsal networks remain after a normal run"
record t05_normal "$(jq '{outcome, target_destroyed, residue, recovery_time_seconds}' "$restore_record")"

note "T03: byte-flipped archive is refused"
cp "$t03_cipher" "$scratch/corrupt.dump.age"
python3 - "$scratch/corrupt.dump.age" <<'PY'
import sys
path = sys.argv[1]
data = bytearray(open(path, "rb").read())
index = len(data) // 2
data[index] ^= 0x5A
open(path, "wb").write(data)
PY
set +e
"$repo/scripts/development/rehearse-restore.sh" \
    --backup "$scratch/corrupt.dump.age" --manifest "$t03_manifest" --identity "$scratch/identity.agekey" \
    --runtime-dir "$compose_dir/runtime" --removals "$removals_copy" >"$scratch/restore-corrupt.log" 2>&1
corrupt_status=$?
set -e
[[ $corrupt_status -ne 0 ]] || refuse "corrupt archive was accepted"
grep -q 'RESTORE_REHEARSAL_REFUSED: ciphertext-checksum' "$scratch/restore-corrupt.log" \
    || { cat "$scratch/restore-corrupt.log" >&2; refuse "corrupt archive was not refused at the checksum step"; }
[[ -z $(docker ps -aq --filter "name=ratahq-rehearsal-") ]] || refuse "corrupt rehearsal left containers"
record_text t03_corrupt_archive "refused at ciphertext-checksum, exit $corrupt_status, no containers created"

# ---------------------------------------------------------------------------------------------
# T04: kill the encryptor mid-stream at several points; kill the whole script once.
# ---------------------------------------------------------------------------------------------
# One in-container poll: returns 0 as soon as an age process exists, 2 if the backup script
# exited first, 1 on timeout. Polling through separate `docker exec` calls is too slow to catch
# a short encryption window.
wait_for_age() {
    tool sh -c 'for _ in $(seq 1 2400); do
        pgrep -x age >/dev/null 2>&1 && exit 0
        kill -0 "$(cat /tmp/backup-kill.pid)" 2>/dev/null || exit 2
        sleep 0.025
    done; exit 1'
}
list_backup_files() { (cd "$backup_dir" && ls -1 | grep -v '^age-recipient.txt$' | grep -v '^\.' || true); }
before_kills=$(list_backup_files)
kill_results='[]'
for delay in 0 0.4 1.2; do
    note "T04: SIGKILL age ${delay}s after it starts"
    tool sh -c "rm -f /tmp/backup-kill.log; $backup_cmd >/tmp/backup-kill.log 2>&1 & echo \$! >/tmp/backup-kill.pid"
    wait_for_age || { tool cat /tmp/backup-kill.log >&2 || true; refuse "age never started for delay $delay; increase drill_bulk"; }
    sleep "$delay"
    killed=$(tool sh -c 'pgrep -x age | while read -r pid; do kill -9 "$pid" && echo "$pid"; done' || true)
    for _ in $(seq 1 600); do
        if ! tool sh -c 'kill -0 $(cat /tmp/backup-kill.pid)' >/dev/null 2>&1; then break; fi
        sleep 0.05
    done
    tool sh -c 'wait $(cat /tmp/backup-kill.pid) 2>/dev/null; true' >/dev/null 2>&1 || true
    output=$(tool cat /tmp/backup-kill.log || true)
    if [[ -z $killed ]]; then
        kill_results=$(jq --arg d "$delay" '. + [{delay: $d, outcome: "age finished before the kill; run completed"}]' <<<"$kill_results")
        continue
    fi
    grep -q '^DEVELOPMENT_BACKUP_OK' <<<"$output" && refuse "backup reported success after its encryptor was killed"
    ls "$backup_dir"/*.dump >/dev/null 2>&1 && refuse "plaintext dump exists after killing the encryptor"
    ls "$backup_dir"/*.partial >/dev/null 2>&1 && refuse "partial ciphertext survived the script's own cleanup"
    after=$(list_backup_files)
    [[ $after == "$before_kills" ]] || refuse "killed encryptor run published files: $(diff <(echo "$before_kills") <(echo "$after") || true)"
    kill_results=$(jq --arg d "$delay" --arg pids "$killed" '. + [{delay: $d, killed_age_pids: $pids, outcome: "refused; no plaintext, no partial, no new files"}]' <<<"$kill_results")
done
record t04_kill_encryptor "$kill_results"

note "T04: SIGKILL the whole backup script"
tool sh -c "rm -f /tmp/backup-kill.log; $backup_cmd >/tmp/backup-kill.log 2>&1 & echo \$! >/tmp/backup-kill.pid"
wait_for_age || { tool cat /tmp/backup-kill.log >&2 || true; refuse "age never started for the script-kill case"; }
tool sh -c 'kill -9 $(cat /tmp/backup-kill.pid)'
# Orphaned pipeline children finish or die on their own; give them a moment, then kill leftovers.
sleep 3
tool sh -c 'pkill -9 -x age; pkill -9 -f "pg_dump"; true' >/dev/null 2>&1 || true
sleep 1
ls "$backup_dir"/*.dump >/dev/null 2>&1 && refuse "plaintext dump exists after killing the script"
partials=$(cd "$backup_dir" && ls -1 *.partial 2>/dev/null || true)
manifests_now=$(cd "$backup_dir" && ls -1 *.manifest.json 2>/dev/null || true)
[[ $manifests_now == "$t03_id.manifest.json" ]] || refuse "an unexpected manifest exists after the script kill: $manifests_now"
# The snapshot-holding session inside PostgreSQL is bounded (pg_sleep 1800) but not cancelled by
# a SIGKILLed client; terminate it so the drill leaves nothing behind and record the residual.
holders=$(pg "select count(*) from pg_stat_activity where query like '%pg_sleep(1800)%' and state = 'active'" || echo 0)
pg "select pg_terminate_backend(pid) from pg_stat_activity where query like '%pg_sleep(1800)%' and pid <> pg_backend_pid()" >/dev/null || true
record t04_kill_script "$(jq -n --arg p "$partials" --argjson h "${holders:-0}" \
    '{partial_files_left: ($p | split("\n") | map(select(length > 0))), completed_manifests_added: 0, plaintext_dumps: 0, snapshot_holder_sessions_left_until_terminated: $h}')"
rm -f "$backup_dir"/*.partial

note "T04: two backups launched in the same second"
tool sh -c "($backup_cmd >/tmp/concurrent-a.log 2>&1; echo \$? >/tmp/concurrent-a.status) & ($backup_cmd >/tmp/concurrent-b.log 2>&1; echo \$? >/tmp/concurrent-b.status) & wait"
status_a=$(tool cat /tmp/concurrent-a.status); status_b=$(tool cat /tmp/concurrent-b.status)
log_a=$(tool cat /tmp/concurrent-a.log); log_b=$(tool cat /tmp/concurrent-b.log)
ok_count=$(grep -c '^DEVELOPMENT_BACKUP_OK' <<<"$log_a$'\n'$log_b" || true)
refused_count=$(grep -c 'another backup is running' <<<"$log_a$'\n'$log_b" || true)
if [[ $ok_count -eq 2 ]]; then
    id_a=$(awk '/^DEVELOPMENT_BACKUP_OK/ {print $2}' <<<"$log_a"); id_b=$(awk '/^DEVELOPMENT_BACKUP_OK/ {print $2}' <<<"$log_b")
    [[ $id_a != "$id_b" ]] || refuse "two concurrent backups produced one id"
    outcome="both completed with distinct ids $id_a and $id_b"
elif [[ $ok_count -eq 1 && $refused_count -eq 1 ]]; then
    outcome="one completed, one refused by the exclusive lock (exit $status_a / $status_b)"
else
    printf '%s\n%s\n' "$log_a" "$log_b" >&2
    refuse "unexpected concurrent outcome: ok=$ok_count refused=$refused_count"
fi
ls "$backup_dir"/*.dump >/dev/null 2>&1 && refuse "plaintext dump exists after concurrent backups"
ls "$backup_dir"/*.partial >/dev/null 2>&1 && refuse "partial ciphertext remains after concurrent backups"
record_text t04_same_second "$outcome"

# ---------------------------------------------------------------------------------------------
# T05: injected cleanup failure and changed configuration bytes.
# ---------------------------------------------------------------------------------------------
note "T05: injected cleanup failure"
set +e
RATAHQ_RESTORE_INJECT_CLEANUP_FAILURE=1 "$repo/scripts/development/rehearse-restore.sh" \
    --backup "$t03_cipher" --manifest "$t03_manifest" --identity "$scratch/identity.agekey" \
    --runtime-dir "$compose_dir/runtime" --removals "$removals_copy" --record "$inject_record" >"$scratch/restore-inject.log" 2>&1
inject_status=$?
set -e
[[ $inject_status -ne 0 ]] || refuse "injected cleanup failure exited zero"
[[ -s $inject_record ]] || { cat "$scratch/restore-inject.log" >&2; refuse "injected cleanup failure wrote no record (exit $inject_status)"; }
[[ $(jq -r '.outcome' "$inject_record") == RESTORE_REHEARSAL_CLEANUP_FAILED ]] || { cat "$scratch/restore-inject.log" >&2; refuse "injected failure outcome is wrong"; }
[[ $(jq -r '.target_destroyed' "$inject_record") == false ]] || refuse "injected failure claimed destruction"
residue=$(jq -r '.residue[]' "$inject_record")
[[ $residue == injected:ratahq-rehearsal-app-* ]] || refuse "injected failure residue is not exact: $residue"
leftover_app=${residue#injected:}
docker inspect "$leftover_app" >/dev/null 2>&1 || refuse "residue names a container that does not exist"
record t05_injected "$(jq '{outcome, target_destroyed, residue, exit: '"$inject_status"'}' "$inject_record")"
# Remove what the injected failure deliberately left, using the recorded residue name.
remove_rehearsal_residue "$residue"

note "T05: changed runtime bytes are refused before launch"
# The changed copies need only the two hashed files. The secrets are symlinked, not copied: they
# are service-owned 0600, and a compatibility refusal happens before anything would read them.
stage_changed_runtime() {
    mkdir -p "$scratch/runtime-changed"
    cp "$compose_dir/runtime/runtime.json" "$compose_dir/runtime/genesis-plan.json" "$scratch/runtime-changed/"
    for secret in custody.json management-bootstrap.json; do
        ln -sfn "$compose_dir/runtime/$secret" "$scratch/runtime-changed/$secret"
    done
}
stage_changed_runtime
printf '\n' >>"$scratch/runtime-changed/runtime.json"
containers_before=$(docker ps -aq | sort)
set +e
"$repo/scripts/development/rehearse-restore.sh" \
    --backup "$t03_cipher" --manifest "$t03_manifest" --identity "$scratch/identity.agekey" \
    --runtime-dir "$scratch/runtime-changed" --removals "$removals_copy" >"$scratch/restore-changed.log" 2>&1
changed_status=$?
set -e
[[ $changed_status -ne 0 ]] || refuse "changed runtime.json was accepted"
grep -q 'RESTORE_REHEARSAL_REFUSED: runtime-compatibility' "$scratch/restore-changed.log" \
    || { cat "$scratch/restore-changed.log" >&2; refuse "changed runtime.json was not refused at compatibility"; }
[[ $(docker ps -aq | sort) == "$containers_before" ]] || refuse "changed-config rehearsal created a container"
stage_changed_runtime
printf '\n' >>"$scratch/runtime-changed/genesis-plan.json"
set +e
"$repo/scripts/development/rehearse-restore.sh" \
    --backup "$t03_cipher" --manifest "$t03_manifest" --identity "$scratch/identity.agekey" \
    --runtime-dir "$scratch/runtime-changed" --removals "$removals_copy" >"$scratch/restore-changed-genesis.log" 2>&1
genesis_status=$?
set -e
[[ $genesis_status -ne 0 ]] || refuse "changed genesis-plan.json was accepted"
grep -q 'RESTORE_REHEARSAL_REFUSED: genesis-compatibility' "$scratch/restore-changed-genesis.log" \
    || refuse "changed genesis-plan.json was not refused at compatibility"
[[ $(docker ps -aq | sort) == "$containers_before" ]] || refuse "changed-genesis rehearsal created a container"
record_text t05_changed_config "runtime.json refused at runtime-compatibility (exit $changed_status); genesis-plan.json refused at genesis-compatibility (exit $genesis_status); no containers created"

# ---------------------------------------------------------------------------------------------
# Evidence.
# ---------------------------------------------------------------------------------------------
summary=$(jq -n --argjson r "$results" \
    --arg host "$(uname -srm)" --arg docker "$(docker version --format '{{.Server.Version}}' 2>/dev/null || echo unknown)" \
    --arg at "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --arg revision "$(git -C "$repo" rev-parse HEAD)" \
    '{drill: "backup-restore", at: $at, base_revision: $revision, host: $host, docker_server: $docker, results: $r,
      residual: ["a SIGKILLed backup client leaves its REPEATABLE READ snapshot session alive inside PostgreSQL until pg_sleep(1800) ends unless terminated",
                 "this drill runs on a developer host; the production host, its storage snapshots, and real credentials were not exercised"]}')
if [[ -n $evidence_dir ]]; then
    mkdir -p "$evidence_dir"
    printf '%s\n' "$summary" >"$evidence_dir/backup-restore-drill.json"
    cp "$scratch/restore-normal.log" "$evidence_dir/restore-normal.log"
    cp "$restore_record" "$evidence_dir/restore-normal.json"
    cp "$inject_record" "$evidence_dir/restore-injected-cleanup-failure.json"
    jq 'del(.ciphertext.recipient)' "$t03_manifest" >"$evidence_dir/backup-manifest.json"
fi
printf '%s\n' "$summary"
printf 'BACKUP_RESTORE_DRILL_OK\n'
