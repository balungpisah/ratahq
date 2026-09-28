#!/usr/bin/env bash
# Spawned-binary Production Consumer Path v1 gate against disposable real PostgreSQL.
set -Eeuo pipefail

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPOSITORY_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/../.." && pwd)
ENGINE_ROOT="$REPOSITORY_ROOT/engine"
POSTGRES_IMAGE=${RATAHQ_GATE_POSTGRES_IMAGE:-postgres:18.6-alpine}
RUN_STAMP=$(date -u +%Y%m%d%H%M%S)
CONTAINER_NAME="ratahq-pcv1-process-${RUN_STAMP}-$$"
CONTAINER_LABEL="ratahq.production-consumer.process=${RUN_STAMP}-$$"
VOLUME_NAME="ratahq-pcv1-process-data-${RUN_STAMP}-$$"
VOLUME_LABEL="ratahq.production-consumer.process-volume=${RUN_STAMP}-$$"
DATABASE_USER=ratahq_process
DATABASE_NAME=ratahq_process
DATABASE_PASSWORD=ratahq_process_fixture_only
RUNTIME_DATABASE_USER=ratahq_runtime
RUNTIME_DATABASE_PASSWORD=ratahq_runtime_fixture_only
WORK_DIR=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-pcv1-process.XXXXXX")

refuse() {
    printf 'PRODUCTION_CONSUMER_PROCESS_JOURNEY_REFUSED: %s\n' "$1" >&2
    exit 1
}

run_bounded() {
    local seconds=$1
    shift
    perl -e '
        my $seconds = shift @ARGV;
        $SIG{ALRM} = sub { die "command exceeded ${seconds}s timeout\n" };
        alarm $seconds;
        exec @ARGV or die "exec failed: $!\n";
    ' "$seconds" "$@"
}

cleanup() {
    local recorded_label
    if command -v docker >/dev/null 2>&1 \
        && run_bounded 15 docker container inspect "$CONTAINER_NAME" >/dev/null 2>&1; then
        recorded_label=$(run_bounded 15 docker container inspect \
            --format '{{ index .Config.Labels "ratahq.production-consumer.process" }}' \
            "$CONTAINER_NAME" 2>/dev/null || true)
        if [ "$recorded_label" = "${CONTAINER_LABEL#*=}" ]; then
            run_bounded 30 docker rm --force "$CONTAINER_NAME" >/dev/null 2>&1 || \
                printf 'warning: exact process container cleanup failed: %s\n' \
                    "$CONTAINER_NAME" >&2
        else
            printf 'warning: refusing mismatched container cleanup: %s\n' \
                "$CONTAINER_NAME" >&2
        fi
    fi
    if command -v docker >/dev/null 2>&1 \
        && run_bounded 15 docker volume inspect "$VOLUME_NAME" >/dev/null 2>&1; then
        recorded_label=$(run_bounded 15 docker volume inspect \
            --format '{{ index .Labels "ratahq.production-consumer.process-volume" }}' \
            "$VOLUME_NAME" 2>/dev/null || true)
        if [ "$recorded_label" = "${VOLUME_LABEL#*=}" ]; then
            run_bounded 30 docker volume rm "$VOLUME_NAME" >/dev/null 2>&1 || \
                printf 'warning: exact process volume cleanup failed: %s\n' \
                    "$VOLUME_NAME" >&2
        else
            printf 'warning: refusing mismatched volume cleanup: %s\n' "$VOLUME_NAME" >&2
        fi
    fi
    rm -rf -- "$WORK_DIR"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

command -v docker >/dev/null 2>&1 || refuse 'docker is not installed'
command -v perl >/dev/null 2>&1 || refuse 'perl is required for bounded commands'
run_bounded 30 docker info >/dev/null 2>&1 || refuse 'docker daemon is unavailable'

if run_bounded 15 docker container inspect "$CONTAINER_NAME" >/dev/null 2>&1; then
    refuse "generated container name already exists: $CONTAINER_NAME"
fi
if run_bounded 15 docker volume inspect "$VOLUME_NAME" >/dev/null 2>&1; then
    refuse "generated volume name already exists: $VOLUME_NAME"
fi

run_bounded 30 docker volume create --label "$VOLUME_LABEL" "$VOLUME_NAME" >/dev/null || \
    refuse 'disposable PostgreSQL volume could not be created'
actual_volume_name=$(run_bounded 15 docker volume inspect --format '{{.Name}}' "$VOLUME_NAME")
[ "$actual_volume_name" = "$VOLUME_NAME" ] || \
    refuse "Docker created unexpected volume identity: $actual_volume_name"

choose_loopback_port() {
    perl -MIO::Socket::INET -e '
        my $socket = IO::Socket::INET->new(
            LocalAddr => "127.0.0.1", LocalPort => 0, Listen => 1, ReuseAddr => 0
        ) or die "cannot reserve loopback port: $!\n";
        print $socket->sockport;
    '
}

started=0
for _bind_attempt in $(seq 1 8); do
    published_port=$(choose_loopback_port) || refuse 'could not select a loopback port'
    case "$published_port" in
        '' | *[!0-9]*) refuse 'loopback port selection returned a non-numeric value' ;;
    esac
    if run_bounded 300 docker run --detach \
        --name "$CONTAINER_NAME" \
        --label "$CONTAINER_LABEL" \
        --publish "127.0.0.1:${published_port}:5432" \
        --mount "type=volume,source=$VOLUME_NAME,target=/var/lib/postgresql" \
        --env "POSTGRES_USER=$DATABASE_USER" \
        --env "POSTGRES_PASSWORD=$DATABASE_PASSWORD" \
        --env "POSTGRES_DB=$DATABASE_NAME" \
        "$POSTGRES_IMAGE" -c max_pred_locks_per_transaction=256 >/dev/null 2>&1; then
        started=1
        break
    fi
    if run_bounded 15 docker container inspect "$CONTAINER_NAME" >/dev/null 2>&1; then
        retry_label=$(run_bounded 15 docker container inspect \
            --format '{{ index .Config.Labels "ratahq.production-consumer.process" }}' \
            "$CONTAINER_NAME" 2>/dev/null || true)
        [ "$retry_label" = "${CONTAINER_LABEL#*=}" ] || \
            refuse 'bind-race container has an unexpected ownership label'
        run_bounded 30 docker rm --force "$CONTAINER_NAME" >/dev/null || \
            refuse 'could not remove exact bind-race container'
    fi
done
[ "$started" -eq 1 ] || refuse 'disposable PostgreSQL could not bind after 8 attempts'

expected_endpoint="127.0.0.1:${published_port}"
actual_endpoint=$(run_bounded 15 docker port "$CONTAINER_NAME" 5432/tcp)
[ "$actual_endpoint" = "$expected_endpoint" ] || \
    refuse "Docker published unexpected PostgreSQL endpoint: $actual_endpoint"
mounted_volume=$(run_bounded 15 docker container inspect --format \
    '{{range .Mounts}}{{if eq .Destination "/var/lib/postgresql"}}{{.Name}}{{end}}{{end}}' \
    "$CONTAINER_NAME")
[ "$mounted_volume" = "$VOLUME_NAME" ] || \
    refuse "PostgreSQL mounted unexpected data volume: $mounted_volume"

ready=0
for _attempt in $(seq 1 90); do
    if run_bounded 5 docker exec "$CONTAINER_NAME" pg_isready \
        --host 127.0.0.1 --username "$DATABASE_USER" --dbname "$DATABASE_NAME" >/dev/null 2>&1; then
        ready=1
        break
    fi
    sleep 1
done
[ "$ready" -eq 1 ] || refuse 'PostgreSQL did not become ready within 90 seconds'

migration_database_url="postgres://${DATABASE_USER}:${DATABASE_PASSWORD}@${expected_endpoint}/${DATABASE_NAME}"
runtime_database_url="postgres://${RUNTIME_DATABASE_USER}:${RUNTIME_DATABASE_PASSWORD}@${expected_endpoint}/${DATABASE_NAME}"

(
    cd "$ENGINE_ROOT"
    run_bounded 1200 cargo build --locked -p ratahq-api
) || refuse 'ratahq-api binary build failed before migration'
(
    unset RATAHQ_CONFIG_PATH
    export RATAHQ_DATABASE_URL="$migration_database_url"
    run_bounded 120 "$ENGINE_ROOT/target/debug/ratahq-api" --migrate-only
) || refuse 'migrate-only process failed without service configuration'

run_bounded 30 docker exec "$CONTAINER_NAME" psql \
    --username "$DATABASE_USER" --dbname "$DATABASE_NAME" --set ON_ERROR_STOP=1 \
    --command "CREATE ROLE ${RUNTIME_DATABASE_USER} LOGIN PASSWORD '${RUNTIME_DATABASE_PASSWORD}'" \
    >/dev/null || refuse 'runtime database login could not be created'
run_bounded 30 docker exec "$CONTAINER_NAME" psql \
    --username "$DATABASE_USER" --dbname "$DATABASE_NAME" --set ON_ERROR_STOP=1 \
    --command "REVOKE TEMPORARY ON DATABASE ${DATABASE_NAME} FROM PUBLIC; GRANT CONNECT ON DATABASE ${DATABASE_NAME} TO ${RUNTIME_DATABASE_USER}; GRANT USAGE ON SCHEMA public TO ${RUNTIME_DATABASE_USER}; GRANT SELECT, INSERT ON TABLE public.journal, public.contribution_records, public.snapshots, public.manifests, public.artifacts TO ${RUNTIME_DATABASE_USER}; GRANT SELECT, INSERT, DELETE ON TABLE public.rosters TO ${RUNTIME_DATABASE_USER}; GRANT SELECT, INSERT, UPDATE, DELETE ON TABLE public.service_snapshots, public.operations TO ${RUNTIME_DATABASE_USER}; GRANT SELECT, INSERT, UPDATE ON TABLE public.evidence_records TO ${RUNTIME_DATABASE_USER}; GRANT SELECT, INSERT ON TABLE public.evidence_transitions, public.evidence_deliveries TO ${RUNTIME_DATABASE_USER}; GRANT SELECT, INSERT, UPDATE, DELETE ON TABLE public.continuity_rosters TO ${RUNTIME_DATABASE_USER}; GRANT SELECT, INSERT, DELETE ON TABLE public.business_history TO ${RUNTIME_DATABASE_USER}; GRANT SELECT, INSERT, UPDATE ON TABLE public.business_history_high_water TO ${RUNTIME_DATABASE_USER}; GRANT SELECT, INSERT, UPDATE, DELETE ON TABLE public.registration_archives TO ${RUNTIME_DATABASE_USER}; GRANT SELECT, INSERT, DELETE ON TABLE public.status_challenges TO ${RUNTIME_DATABASE_USER}; GRANT SELECT ON TABLE public._sqlx_migrations TO ${RUNTIME_DATABASE_USER}; REVOKE INSERT, UPDATE, DELETE ON TABLE public._sqlx_migrations FROM ${RUNTIME_DATABASE_USER};" \
    >/dev/null || refuse 'least-privilege runtime grants could not be installed'
run_bounded 30 docker exec "$CONTAINER_NAME" psql \
    --username "$DATABASE_USER" --dbname "$DATABASE_NAME" --set ON_ERROR_STOP=1 \
    --command "GRANT SELECT, INSERT, UPDATE ON TABLE public.contribution_projection_current TO ${RUNTIME_DATABASE_USER}; GRANT SELECT, INSERT ON TABLE public.contribution_projection_partitions TO ${RUNTIME_DATABASE_USER}; GRANT SELECT, INSERT, UPDATE, DELETE ON TABLE public.contribution_projection_counts TO ${RUNTIME_DATABASE_USER}; GRANT SELECT, INSERT, DELETE ON TABLE public.contribution_projection_members TO ${RUNTIME_DATABASE_USER}; GRANT EXECUTE ON FUNCTION public.contribution_partition_id(TEXT, TEXT, TEXT, TEXT, TEXT), public.contribution_projection_apply(TEXT, BIGINT, BIGINT) TO ${RUNTIME_DATABASE_USER}" \
    >/dev/null || refuse 'derived contribution projection grants could not be installed'

if [ "${RATAHQ_PROCESS_GATE_MODE:-journey}" = contribution ]; then
    contribution_output="$WORK_DIR/contribution-process-tests.out"
    set +e
    (
        cd "$ENGINE_ROOT"
        export RATAHQ_PROCESS_DATABASE_URL="$runtime_database_url"
        export RATAHQ_PROCESS_MIGRATION_DATABASE_URL="$migration_database_url"
        export RATAHQ_PROCESS_POSTGRES_CONTAINER="$CONTAINER_NAME"
        export RATAHQ_PROCESS_POSTGRES_ENDPOINT="$expected_endpoint"
        export RATAHQ_PROCESS_POSTGRES_VOLUME="$VOLUME_NAME"
        run_bounded 2400 cargo test --locked -p ratahq-api \
            --test production_consumer_process --test consumer_boundary_process \
            -- --nocapture --test-threads=1
    ) 2>&1 | tee "$contribution_output"
    contribution_status=${PIPESTATUS[0]}
    set -e
    [ "$contribution_status" -eq 0 ] || \
        refuse "contribution process tests failed with status $contribution_status"
    for required_test in \
        process_proves_genesis_onboarding_auth_and_bounded_isolation \
        process_proves_result_retry_conflict_restart_and_recovery \
        process_refuses_all_negative_cases_without_bypass \
        process_proves_backup_restore_into_isolated_database \
        boundary_routes_fixtures_shapes_headers \
        boundary_idempotency_and_parallel_replay \
        boundary_auth_tenants_and_gets \
        boundary_parser_size_and_redaction \
        boundary_valid_json_media_type_parameters_are_accepted; do
        grep -Eq "^test ${required_test}( |\.\.\.)" "$contribution_output" || \
            refuse "required contribution process test did not execute: $required_test"
    done
    if grep -Eiq 'skipp(ed|ing)|database.*unavailable|0 passed;|[1-9][0-9]* ignored;' \
        "$contribution_output"; then
        refuse 'contribution process tests reported a skip or unavailable database'
    fi
    printf 'PRODUCTION_CONSUMER_CONTRIBUTION_PROCESS_OK\n'
    exit 0
fi

if [ "${RATAHQ_PROCESS_GATE_MODE:-journey}" = workspace ]; then
    workspace_output="$WORK_DIR/workspace-tests.out"
    set +e
    (
        cd "$ENGINE_ROOT"
        export RATAHQ_PROCESS_DATABASE_URL="$runtime_database_url"
        export RATAHQ_PROCESS_MIGRATION_DATABASE_URL="$migration_database_url"
        export RATAHQ_PROCESS_POSTGRES_CONTAINER="$CONTAINER_NAME"
        export RATAHQ_PROCESS_POSTGRES_ENDPOINT="$expected_endpoint"
        export RATAHQ_PROCESS_POSTGRES_VOLUME="$VOLUME_NAME"
        export RATAHQ_TEST_DATABASE_URL="$migration_database_url"
        export RATAHQ_REQUIRE_POSTGRES=1
        run_bounded 2400 cargo test --locked --workspace --all-targets --all-features -- --nocapture --test-threads=1
    ) 2>&1 | tee "$workspace_output"
    workspace_status=${PIPESTATUS[0]}
    set -e
    [ "$workspace_status" -eq 0 ] || refuse "locked workspace tests failed with status $workspace_status"
    if grep -Eiq 'skipped:|database.*unavailable|[1-9][0-9]* ignored;' "$workspace_output"; then
        refuse 'locked workspace tests reported an ignored/skip database path'
    fi
    for required_test in \
        process_proves_genesis_onboarding_auth_and_bounded_isolation \
        process_proves_result_retry_conflict_restart_and_recovery \
        process_refuses_all_negative_cases_without_bypass \
        process_proves_backup_restore_into_isolated_database \
        service_snapshot_is_the_only_revision_authority \
        atomic_service_operation_is_concurrent_partitioned_and_restart_durable; do
        # `--nocapture` lets a spawned process write between Cargo's test name and its final
        # `ok`, so same-line matching is not stable. The zero workspace status proves every
        # started test passed; this check proves each required named test actually started.
        grep -Eq "^test ${required_test}( |\.\.\.)" "$workspace_output" || \
            refuse "required workspace test did not execute: $required_test"
    done
    # `set -e` is suspended inside a `( ... ) || ...` list, so the steps must be chained
    # explicitly; otherwise a failing clippy run is masked by a passing fmt check.
    (
        cd "$ENGINE_ROOT" \
            && run_bounded 1200 cargo clippy --locked --workspace --all-targets --all-features -- -D warnings \
            && cargo fmt --all -- --check
    ) || refuse 'strict workspace clippy or formatting failed'
    printf 'PRODUCTION_CONSUMER_WORKSPACE_OK\n'
    exit 0
fi

tests=(
    process_proves_genesis_onboarding_auth_and_bounded_isolation
    process_proves_result_retry_conflict_restart_and_recovery
    process_refuses_all_negative_cases_without_bypass
    process_proves_backup_restore_into_isolated_database
)

if [ "$#" -gt 1 ]; then
    refuse 'usage: process-journey.sh [exact-process-test-name]'
fi
if [ "$#" -eq 1 ]; then
    selected_test=$1
    case "$selected_test" in
        process_proves_genesis_onboarding_auth_and_bounded_isolation | \
        process_proves_result_retry_conflict_restart_and_recovery | \
        process_refuses_all_negative_cases_without_bypass | \
        process_proves_backup_restore_into_isolated_database)
            tests=("$selected_test")
            ;;
        *) refuse "unsupported process test: $selected_test" ;;
    esac
fi

for test_name in "${tests[@]}"; do
    output="$WORK_DIR/${test_name}.out"
    set +e
    (
        cd "$ENGINE_ROOT"
        export RATAHQ_PROCESS_DATABASE_URL="$runtime_database_url"
        export RATAHQ_PROCESS_MIGRATION_DATABASE_URL="$migration_database_url"
        export RATAHQ_PROCESS_POSTGRES_CONTAINER="$CONTAINER_NAME"
        export RATAHQ_PROCESS_POSTGRES_ENDPOINT="$expected_endpoint"
        export RATAHQ_PROCESS_POSTGRES_VOLUME="$VOLUME_NAME"
        run_bounded 1200 cargo test --locked -p ratahq-api \
            --test production_consumer_process "$test_name" -- --exact --nocapture
    ) 2>&1 | tee "$output"
    test_status=${PIPESTATUS[0]}
    set -e
    [ "$test_status" -eq 0 ] || refuse "$test_name failed with status $test_status"
    grep -Eq "test ${test_name}( \.\.\.|\.\.\.) ok" "$output" || \
        refuse "$test_name did not execute successfully"
    grep -Eq 'test result: ok\. 1 passed; 0 failed; 0 ignored;' "$output" || \
        refuse "$test_name emitted no exact non-skipped summary"
    if grep -Eiq 'skipp(ed|ing)|database.*unavailable|0 passed;|[1-9][0-9]* ignored;' "$output"; then
        refuse "$test_name reported a skip or unavailable database"
    fi
done

if rg -n 'RATAHQ_OPERATOR_TOKEN|maintenance[_ -]?token|direct SQL|sqlx::query|psql' \
    "$ENGINE_ROOT/ratahq-api/tests/production_consumer_process.rs"; then
    refuse 'process fixture contains a normal-path bypass or direct SQL'
fi

printf 'PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK\n'
