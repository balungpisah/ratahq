#!/usr/bin/env bash
# Disposable, synthetic old/current PostgreSQL compatibility rehearsal.
set -Eeuo pipefail
umask 077
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
# The base is the revision currently deployed; override it per roll.
revision=${RATAHQ_VERSION_BASE:-294c4724462ac0d54a7b25e5b5a1e112a37dc86b}
tag=$(od -An -N4 -tx1 /dev/urandom | tr -d ' \n')
tmp=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-version.XXXXXX")
tmp=$(cd "$tmp" && pwd -P)
old=$tmp/head net=ratahq-version-$tag pg=ratahq-version-pg-$tag
old_image=ratahq-version-old:$tag new_image=ratahq-version-new:$tag
old_fixture_volume=ratahq-version-fixture-old-$tag new_fixture_volume=ratahq-version-fixture-new-$tag
password=$(od -An -N18 -tx1 /dev/urandom | tr -d ' \n')
containers=() networks=() images=() volumes=() worktrees=() paths=("$tmp")
success_pending=false self_test_pending=false cleanup_running=false

refuse() { printf 'VERSION_COMPATIBILITY_REFUSED: %s\n' "$1" >&2; exit 1; }
inventory() {
    case $1 in
        container) docker container ls -a --format '{{.Names}}' ;;
        network) docker network ls --format '{{.Name}}' ;;
        volume) docker volume ls --format '{{.Name}}' ;;
        image) docker image ls --format '{{.Repository}}:{{.Tag}}' ;;
    esac
}
cleanup_docker_resource() {
    local kind=$1 name=$2 listing
    if ! listing=$(inventory "$kind"); then
        echo "CLEANUP residue=UNKNOWN:$kind:$name inventory-query-failed" >&2
        return 1
    fi
    if ! grep -Fx -- "$name" <<<"$listing" >/dev/null; then
        return 0
    fi
    case $kind in
        container) docker rm -f -v "$name" >/dev/null ;;
        network) docker network rm "$name" >/dev/null ;;
        volume) docker volume rm "$name" >/dev/null ;;
        image) docker image rm -f "$name" >/dev/null ;;
    esac || {
        echo "CLEANUP residue=$kind:$name removal-failed" >&2
        return 1
    }
    if ! listing=$(inventory "$kind"); then
        echo "CLEANUP residue=UNKNOWN:$kind:$name verification-query-failed" >&2
        return 1
    fi
    if grep -Fx -- "$name" <<<"$listing" >/dev/null; then
        echo "CLEANUP residue=$kind:$name still-present" >&2
        return 1
    fi
}
cleanup() {
    local status=$? failed=0 item registered
    $cleanup_running && return
    cleanup_running=true
    trap - EXIT
    for item in ${containers[@]+"${containers[@]}"}; do
        cleanup_docker_resource container "$item" || failed=1
    done
    for item in ${networks[@]+"${networks[@]}"}; do
        cleanup_docker_resource network "$item" || failed=1
    done
    for item in ${volumes[@]+"${volumes[@]}"}; do
        cleanup_docker_resource volume "$item" || failed=1
    done
    for item in ${images[@]+"${images[@]}"}; do
        cleanup_docker_resource image "$item" || failed=1
    done
    for item in ${worktrees[@]+"${worktrees[@]}"}; do
        if ! registered=$(git -C "$repo" worktree list --porcelain); then
            echo "CLEANUP residue=UNKNOWN:worktree:$item inventory-query-failed" >&2
            failed=1
        elif grep -Fx -- "worktree $item" <<<"$registered" >/dev/null; then
            git -C "$repo" worktree remove --force "$item" || { echo "CLEANUP residue=worktree:$item" >&2; failed=1; }
        fi
    done
    if [[ ${RATAHQ_TEST_INJECT_CLEANUP_FAILURE:-0} == 1 ]]; then
        echo 'CLEANUP residue=injected:controlled-cleanup-failure' >&2
        failed=1
    fi
    for item in "${paths[@]}"; do
        if [[ -e $item ]]; then rm -rf -- "$item" || { echo "CLEANUP residue=path:$item" >&2; failed=1; }; fi
        [[ ! -e $item ]] || failed=1
    done
    if ((failed)); then
        echo VERSION_COMPATIBILITY_CLEANUP_FAILED >&2
        exit 1
    fi
    if ((status != 0)); then exit "$status"; fi
    if $success_pending; then
        echo "VERSION_COMPATIBILITY_OK head=$revision old_to_new=refused new_to_old=refused backup_restore=ready cleanup=verified"
    elif $self_test_pending; then
        echo VERSION_COMPATIBILITY_SELF_TEST_OK
    fi
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

if [[ ${1:-} == --self-test ]]; then
    [[ -z ${RATAHQ_TEST_TRACK_CONTAINER:-} ]] || containers+=("$RATAHQ_TEST_TRACK_CONTAINER")
    self_test_pending=true
    exit 0
fi
for tool in docker git cargo python3; do command -v "$tool" >/dev/null || refuse "missing tool: $tool"; done
docker info >/dev/null 2>&1 || refuse "docker daemon unavailable"
docker image inspect postgres:18.6-bookworm >/dev/null 2>&1 || refuse "postgres:18.6-bookworm unavailable"

worktrees+=("$old")
git -C "$repo" worktree add --detach "$old" "$revision" >/dev/null

# Each source version writes its own synthetic runtime, genesis plan, custody and management
# bootstrap through its typed process-test constructors, so a binary always starts on files of its
# own format and every refusal below is attributable to the database. A base without the generator
# cannot be rehearsed: roll it as a fresh-ledger cutover (deploy/development/README.md).
generator=engine/ratahq-api/tests/production_consumer_process.rs
grep -q generate_synthetic_version_compatibility_fixture "$old/$generator" \
  || refuse "base $revision has no synthetic fixture generator; roll it as a fresh-ledger cutover"
# Read the format each source version persists in service_snapshots, independently of its
# persisted output. A tree that starts from authority rows (it has `verify_stored_head`, R8
# phase 5 onward) persists the signed authority head, AUTHORITY_HEAD_FORMAT_VERSION; an older
# tree, including the phase-4 dual write, persists the sealed composite,
# SEALED_SERVICE_STATE_FORMAT_VERSION. Any base carrying a different format — including the
# 10 to 11 row cutover — cannot be rehearsed in place: roll it as a fresh-ledger cutover
# (deploy/development/README.md).
source_sealed_format() {
    python3 -c '
import pathlib, re, sys
src = pathlib.Path(sys.argv[1]) / "engine/ratahq-service/src"
def read(name):
    path = src / name
    return path.read_text() if path.is_file() else ""
if re.search(r"\bfn verify_stored_head\s*\(", read("authority_rows.rs")):
    version = re.search(r"const AUTHORITY_HEAD_FORMAT_VERSION:\s*u32\s*=\s*(\d+)\s*;",
                        read("authority_integrity.rs"))
else:
    version = re.search(r"const SEALED_SERVICE_STATE_FORMAT_VERSION:\s*u32\s*=\s*(\d+)\s*;",
                        read("service.rs"))
assert version, "cannot derive source persisted service-state format"
print(version.group(1))
' "$1"
}
old_sealed_format=$(source_sealed_format "$old")
new_sealed_format=$(source_sealed_format "$repo")
[[ $old_sealed_format == "$new_sealed_format" ]] \
  || refuse "base $revision seals format $old_sealed_format but current seals $new_sealed_format; roll it as a fresh-ledger cutover (deploy/development/README.md)"
generate_fixture() {
    local tree=$1 source=$2
    mkdir -m 700 "$source"
    RATAHQ_SYNTHETIC_FIXTURE_DIR=$source cargo test --manifest-path "$tree/engine/Cargo.toml" \
      -p ratahq-api --test production_consumer_process generate_synthetic_version_compatibility_fixture -- --exact >/dev/null
    [[ $(find "$source" -type f | wc -l | tr -d ' ') == 4 ]] || refuse "synthetic generator in $tree did not produce four files"
    [[ $(python3 -c 'import os, stat, sys; print(oct(stat.S_IMODE(os.stat(sys.argv[1]).st_mode))[2:])' "$source") == 700 ]] \
      || refuse 'synthetic source directory is not private'
    find "$source" -type f -exec chmod 400 {} +
}
install_fixture() {
    local source=$1 volume=$2 initializer=ratahq-version-initialize-$tag-${#containers[@]}
    volumes+=("$volume")
    docker volume create "$volume" >/dev/null
    # Root initializes a private named volume, then grants only the runtime uid traversal/read access.
    containers+=("$initializer")
    docker run --rm --name "$initializer" --user 0 -v "$source:/source:ro" -v "$volume:/dest" postgres:18.6-bookworm \
      sh -ceu 'mkdir -p /dest/config/ratahq /dest/secrets/ratahq; cp /source/runtime.json /source/genesis-plan.json /dest/config/ratahq/; cp /source/custody.json /source/management-bootstrap.json /dest/secrets/ratahq/; chown -R 65532:65532 /dest; find /dest -type d -exec chmod 700 {} +; find /dest -type f -exec chmod 400 {} +; test "$(find /dest -type f -perm /077 -print -quit)" = ""'
}
generate_fixture "$old" "$tmp/synthetic-old"; install_fixture "$tmp/synthetic-old" "$old_fixture_volume"
generate_fixture "$repo" "$tmp/synthetic-new"; install_fixture "$tmp/synthetic-new" "$new_fixture_volume"

# A base whose image never builds the shell may also exclude that crate from its build context.
if ! grep -q -- '--bin ratahq-shell' "$old/Dockerfile"; then
    sed -i.bak '/"ratahq-shell",/d' "$old/engine/Cargo.toml"; rm "$old/engine/Cargo.toml.bak"
fi
# Do not share Cargo target artifacts between source versions: file mtimes can make an
# older-source artifact look fresh. Each build starts with an empty target directory.
sed '\|--mount=type=cache,target=/build/engine/target,|d' "$old/Dockerfile" >"$tmp/old.Dockerfile"
sed '\|--mount=type=cache,target=/build/engine/target,|d' "$repo/Dockerfile" >"$tmp/current.Dockerfile"
images+=("$old_image")
docker build -f "$tmp/old.Dockerfile" --target runtime -t "$old_image" "$old"
images+=("$new_image")
docker build -f "$tmp/current.Dockerfile" --target runtime -t "$new_image" "$repo"
old_hash_container=ratahq-version-old-hash-$tag
containers+=("$old_hash_container")
old_binary=$(docker run --rm --name "$old_hash_container" --entrypoint sha256sum "$old_image" /usr/local/bin/ratahq-api | awk '{print $1}')
new_hash_container=ratahq-version-new-hash-$tag
containers+=("$new_hash_container")
new_binary=$(docker run --rm --name "$new_hash_container" --entrypoint sha256sum "$new_image" /usr/local/bin/ratahq-api | awk '{print $1}')
[[ $old_binary != "$new_binary" ]] || refuse 'old and current images contain the same binary'
echo "VERSION_COMPATIBILITY_IMAGES head_binary_sha256=$old_binary current_binary_sha256=$new_binary"
networks+=("$net")
docker network create "$net" >/dev/null
containers+=("$pg")
docker run -d --name "$pg" --network "$net" -e POSTGRES_PASSWORD="$password" -e POSTGRES_USER=ratahq_migration -e POSTGRES_DB=postgres postgres:18.6-bookworm >/dev/null
for _ in $(seq 1 60); do docker exec "$pg" pg_isready -U ratahq_migration -d postgres >/dev/null 2>&1 && break; sleep 1; done
docker exec "$pg" pg_isready -U ratahq_migration -d postgres >/dev/null 2>&1 || refuse 'PostgreSQL not ready'
sql() { docker exec -i "$pg" psql -v ON_ERROR_STOP=1 -U ratahq_migration -d "$1" "${@:2}"; }
for db in old_state new_state recovered_old; do sql postgres -c "create database $db" >/dev/null; done
sql postgres -c "create role ratahq_runtime login password '$password'" >/dev/null
migrate() {
    local image=$1 db=$2 name=ratahq-version-migrate-$tag-$2-${#containers[@]} grants=$repo/deploy/sql/least-privilege.sql.example
    containers+=("$name")
    docker run --name "$name" --network "$net" -e RATAHQ_DATABASE_URL="postgresql://ratahq_migration:$password@$pg:5432/$db" "$image" --migrate-only >/dev/null
    [[ $image != "$old_image" ]] || grants=$old/deploy/sql/least-privilege.sql.example
    sql "$db" -v ratahq_schema=public -v ratahq_runtime_role=ratahq_runtime -v ratahq_migration_role=ratahq_migration -f - <"$grants" >/dev/null
}
start() {
    local image=$1 db=$2 name=$3 volume=$new_fixture_volume
    [[ $image != "$old_image" ]] || volume=$old_fixture_volume
    containers+=("$name")
    docker run -d --name "$name" --network "$net" --read-only --tmpfs /tmp --mount "source=$volume,target=/run,readonly" \
      -e RATAHQ_CONFIG_PATH=/run/config/ratahq/runtime.json -e RATAHQ_DATABASE_URL="postgresql://ratahq_runtime:$password@$pg:5432/$db" "$image" serve >/dev/null
}
ready() { for _ in $(seq 1 90); do docker exec "$1" curl -fsS http://127.0.0.1:8791/readyz >/dev/null 2>&1 && return; [[ $(docker inspect -f '{{.State.Running}}' "$1") == true ]] || return 1; sleep 1; done; return 1; }
refusal_diagnostic() {
    local name=$1 state exit_code configured_db connections port_probe custody_hash volume
    state=$(docker inspect -f '{{.State.Status}}' "$name" 2>/dev/null || echo unknown)
    exit_code=$(docker inspect -f '{{.State.ExitCode}}' "$name" 2>/dev/null || echo unknown)
    configured_db=$(docker inspect -f '{{range .Config.Env}}{{println .}}{{end}}' "$name" 2>/dev/null \
      | sed -n 's|^RATAHQ_DATABASE_URL=.*\/\([^/?]*\)$|\1|p')
    connections=$(sql postgres -Atc "select coalesce(string_agg(datname || ':' || usename || ':' || state, ',' order by datname,usename,state),'none') from pg_stat_activity where datname = '$configured_db'" 2>/dev/null || echo query-failed)
    if docker exec "$name" curl -fsS --max-time 2 http://127.0.0.1:8791/readyz >/dev/null 2>&1; then port_probe=ready; else port_probe=not-ready; fi
    local diagnostic=ratahq-version-diagnostic-$tag
    containers+=("$diagnostic")
    volume=$(docker inspect -f '{{range .Mounts}}{{if eq .Destination "/run"}}{{.Name}}{{end}}{{end}}' "$name" 2>/dev/null || true)
    custody_hash=$(docker run --rm --name "$diagnostic" --network none --mount "source=${volume:-$new_fixture_volume},target=/run,readonly" --entrypoint sha256sum postgres:18.6-bookworm /run/secrets/ratahq/custody.json 2>/dev/null | awk '{print $1}' || true)
    printf 'VERSION_COMPATIBILITY_DIAGNOSTIC container=%s state=%s exit_code=%s configured_database=%s database_sessions=%s port_8791=%s fixture_custody_sha256=%s\n' \
      "$name" "$state" "$exit_code" "${configured_db:-missing}" "$connections" "$port_probe" "${custody_hash:-unavailable}" >&2
    printf '%s\n' "--- $name logs ---" >&2
    docker logs "$name" >&2 2>&1 || true
    printf '%s\n' "--- end $name logs ---" >&2
}
refused() {
    local state exit_code
    for _ in $(seq 1 30); do
        state=$(docker inspect -f '{{.State.Status}}' "$1")
        [[ $state == exited ]] && break
        sleep 1
    done
    state=$(docker inspect -f '{{.State.Status}}' "$1")
    exit_code=$(docker inspect -f '{{.State.ExitCode}}' "$1")
    if [[ $state != exited || ! $exit_code =~ ^[0-9]+$ || $exit_code -eq 0 ]]; then
      refusal_diagnostic "$1"
      refuse "$1 did not exit with a nonzero refusal (state=$state exit_code=$exit_code)"
    fi
    docker logs "$1" 2>&1 | grep -Ei "$2" >/dev/null || { refusal_diagnostic "$1"; refuse "$1 lacked expected refusal"; }
}
snapshot() { sql "$1" -Atc "select operator_principal || ':' || snapshot_sha256 || ':' || revision || ':' || encode(sha256(snapshot_bytes), 'hex') from service_snapshots order by operator_principal"; }

assert_sealed_format() {
    sql "$1" -Atc "select encode(snapshot_bytes, 'hex') from service_snapshots" | python3 -c '
import json, sys
rows = sys.stdin.read().splitlines()
assert len(rows) == 1, "expected exactly one persisted service snapshot"
outer = json.loads(bytes.fromhex(rows[0]))
expected = int(sys.argv[1])
persisted = outer.get("format_version")
assert type(persisted) is int and persisted == expected, "persisted sealed format does not match image source"
print("VERSION_COMPATIBILITY_SEALED_FORMAT_OK", sys.argv[1])
' "$2"
}

migrate "$old_image" old_state; start "$old_image" old_state old-seed-$tag; ready old-seed-$tag || { refusal_diagnostic old-seed-$tag; refuse 'old seed not ready'; }
assert_sealed_format old_state "$old_sealed_format"
before=$(snapshot old_state); docker stop -t 20 old-seed-$tag >/dev/null; docker exec "$pg" pg_dump -Fc -U ratahq_migration old_state >"$tmp/pre-upgrade.dump"
# The development ledger is rebaselined, not migrated from the old migration history. SQLx refuses
# the foreign applied-version history before any state mutation; the process reports only the
# redacted reason, and the unchanged snapshot fingerprint proves nothing was written.
migration_refusal=ratahq-version-migrate-refused-$tag
containers+=("$migration_refusal")
if docker run --name "$migration_refusal" --network "$net" \
    -e RATAHQ_DATABASE_URL="postgresql://ratahq_migration:$password@$pg:5432/old_state" \
    "$new_image" --migrate-only >"$tmp/old-to-new-migration.log" 2>&1; then
    refuse 'new migrate-only unexpectedly accepted the old migration history'
fi
refused "$migration_refusal" 'database migration failed|migration.*(modified|missing|applied|checksum|version)'
[[ $(snapshot old_state) == "$before" ]] || refuse 'refused migrate-only changed the old snapshot'
start "$new_image" old_state new-on-old-$tag
refused new-on-old-$tag 'database migration failed|migration|checksum|version|schema|snapshot|signature|restore|decode'
[[ $(snapshot old_state) == "$before" ]] || refuse 'refused startup changed the old snapshot'
echo 'VERSION_COMPATIBILITY_PHASE_OK old_to_new'
migrate "$new_image" new_state; start "$new_image" new_state new-seed-$tag; ready new-seed-$tag || { refusal_diagnostic new-seed-$tag; refuse 'new seed not ready'; }
assert_sealed_format new_state "$new_sealed_format"
docker stop -t 20 new-seed-$tag >/dev/null; start "$old_image" new_state old-on-new-$tag; refused old-on-new-$tag 'snapshot|signature|restore|decode|migration|checksum|version|schema'; echo 'VERSION_COMPATIBILITY_PHASE_OK new_to_old'
docker exec -i "$pg" pg_restore -U ratahq_migration -d recovered_old --exit-on-error --single-transaction <"$tmp/pre-upgrade.dump"
sql recovered_old -v ratahq_schema=public -v ratahq_runtime_role=ratahq_runtime -v ratahq_migration_role=ratahq_migration -f - <"$old/deploy/sql/least-privilege.sql.example" >/dev/null
start "$old_image" recovered_old old-recovered-$tag; ready old-recovered-$tag || { refusal_diagnostic old-recovered-$tag; refuse 'old backup recovery not ready'; }; echo 'VERSION_COMPATIBILITY_PHASE_OK backup_restore'
success_pending=true
