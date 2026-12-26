#!/usr/bin/env bash
# Real-PostgreSQL admission gate for Production Consumer Path v1.
#
# This script deliberately does not accept an already configured database URL. It creates a
# uniquely named, tmpfs-backed PostgreSQL container so the evidence cannot accidentally come
# from a developer database and so teardown removes no persistent database resource.
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
GATE_REFUSAL_PREFIX=PRODUCTION_CONSUMER_POSTGRES_REFUSED
ENGINE_ROOT="$REPO_ROOT/engine"
POSTGRES_IMAGE=$(deployed_postgres_image)
RUN_STAMP=$(date -u +%Y%m%d%H%M%S)
CONTAINER_NAME="ratahq-pcv1-postgres-${RUN_STAMP}-$$"
CONTAINER_LABEL="ratahq.production-consumer.gate=${RUN_STAMP}-$$"
DATABASE_USER=ratahq_gate
DATABASE_NAME=ratahq_gate
DATABASE_PASSWORD=ratahq_gate_only_password
WORK_DIR=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-pcv1-postgres.XXXXXX")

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
            --format '{{ index .Config.Labels "ratahq.production-consumer.gate" }}' \
            "$CONTAINER_NAME" 2>/dev/null || true)
        if [ "$recorded_label" = "${CONTAINER_LABEL#*=}" ]; then
            DOCKER_CLIENT_TIMEOUT=30 run_bounded 30 docker rm --force \
                "$CONTAINER_NAME" >/dev/null 2>&1 || \
                printf 'warning: exact gate container cleanup failed: %s\n' "$CONTAINER_NAME" >&2
        else
            printf 'warning: refusing to remove container with mismatched ownership label: %s\n' \
                "$CONTAINER_NAME" >&2
        fi
    fi
    rm -rf -- "$WORK_DIR"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

command -v docker >/dev/null 2>&1 || fail 'docker is not installed'
command -v perl >/dev/null 2>&1 || fail 'perl is required for bounded commands'
run_bounded 30 docker info >/dev/null 2>&1 || fail 'docker daemon is unavailable'

if run_bounded 15 docker container inspect "$CONTAINER_NAME" >/dev/null 2>&1; then
    fail "generated container name already exists: $CONTAINER_NAME"
fi

# PostgreSQL keeps up to 1 GB of write-ahead log by default, which is more than the
# whole memory disk below. The limit keeps the log from filling it.
# Each database of a test keeps its own connections open, and several tests run at once.
printf '%s\n' "starting disposable PostgreSQL container from $POSTGRES_IMAGE"
run_bounded 300 docker run --detach --rm \
    --name "$CONTAINER_NAME" \
    --label "$CONTAINER_LABEL" \
    --publish 127.0.0.1::5432 \
    --tmpfs /var/lib/postgresql:rw,nosuid,nodev,size=512m \
    --env "POSTGRES_USER=$DATABASE_USER" \
    --env "POSTGRES_PASSWORD=$DATABASE_PASSWORD" \
    --env "POSTGRES_DB=$DATABASE_NAME" \
    "$POSTGRES_IMAGE" -c max_pred_locks_per_transaction=256 \
    -c max_wal_size=128MB -c max_connections=300 >/dev/null \
    || fail 'disposable PostgreSQL container did not start'

ready=0
server_version=
for _attempt in $(seq 1 90); do
    if server_version=$(run_bounded 5 docker exec "$CONTAINER_NAME" psql \
        --host 127.0.0.1 --username "$DATABASE_USER" --dbname "$DATABASE_NAME" \
        --tuples-only --no-align --command 'SHOW server_version;' 2>/dev/null \
        | tr -d '[:space:]') && [ -n "$server_version" ]; then
        ready=1
        break
    fi
    sleep 1
done
if [ "$ready" -ne 1 ]; then
    run_bounded 15 docker logs "$CONTAINER_NAME" >&2 || true
    fail 'PostgreSQL did not become ready within 90 seconds'
fi

published_port=$(run_bounded 15 docker port "$CONTAINER_NAME" 5432/tcp | sed -n '1s/.*://p')
case "$published_port" in
    '' | *[!0-9]*) fail 'Docker did not report a numeric PostgreSQL host port' ;;
esac

printf '%s\n' "PostgreSQL $server_version is ready on an ephemeral loopback port"

database_url="postgres://${DATABASE_USER}:${DATABASE_PASSWORD}@127.0.0.1:${published_port}/${DATABASE_NAME}"
for mode in normal projection-parity; do
    TEST_OUTPUT="$WORK_DIR/postgres-$mode.out"
    printf 'running PostgreSQL adapter suite: %s\n' "$mode"
    set +e
    (
        cd "$ENGINE_ROOT"
        export RATAHQ_TEST_DATABASE_URL="$database_url"
        if [ "$mode" = projection-parity ]; then
            unset CARGO_ENCODED_RUSTFLAGS
            export RUSTFLAGS="${RUSTFLAGS:-} --cfg ratahq_test_projection_parity"
        fi
        run_bounded 1200 cargo test --locked -p ratahq-store-postgres \
            --test postgres_semantics -- --nocapture
    ) 2>&1 | tee "$TEST_OUTPUT"
    test_status=${PIPESTATUS[0]}
    set -e
    [ "$test_status" -eq 0 ] || fail "PostgreSQL adapter suite ($mode) failed with status $test_status"

    if grep -Eq 'test result: ok\. 0 passed|[1-9][0-9]* ignored|[1-9][0-9]* filtered out' "$TEST_OUTPUT"; then
        fail "PostgreSQL adapter suite ($mode) had no executed tests or skipped/filtered coverage"
    fi
    grep -Eq 'test result: ok\. [1-9][0-9]* passed; 0 failed; 0 ignored; 0 measured; 0 filtered out' \
        "$TEST_OUTPUT" || fail "PostgreSQL adapter suite ($mode) emitted no complete nonzero test summary"

    required_tests=(
        service_snapshot_is_the_only_revision_authority
        atomic_service_operation_is_concurrent_partitioned_and_restart_durable
        concurrent_service_snapshot_writers_leave_exactly_one_winner
        fresh_projection_path_matches_reference_without_general_update
    )
    if [ "$mode" = projection-parity ]; then
        required_tests+=(fresh_projection_guard_detects_counts_members_and_journal_drift)
    fi
    for required_test in "${required_tests[@]}"; do
        grep -Eq "test ${required_test}( \.\.\.|\.\.\.) ok" "$TEST_OUTPUT" || \
            fail "required PostgreSQL test ($mode) did not execute successfully: $required_test"
    done
done

# Service-level persistence of dual-control identity proposals through the real adapter: a
# pending proposal sealed into the PostgreSQL snapshot survives a restart and is approvable.
PROPOSAL_OUTPUT="$WORK_DIR/postgres-identity-proposals.out"
printf 'running identity proposal PostgreSQL persistence test\n'
set +e
(
    cd "$ENGINE_ROOT"
    export RATAHQ_TEST_DATABASE_URL="$database_url"
    run_bounded 1200 cargo test --locked -p ratahq-api \
        --test identity_proposals_postgres -- --nocapture
) 2>&1 | tee "$PROPOSAL_OUTPUT"
proposal_status=${PIPESTATUS[0]}
set -e
[ "$proposal_status" -eq 0 ] || fail "identity proposal PostgreSQL test failed with status $proposal_status"
grep -Eq "test a_pending_identity_proposal_persists_in_postgres_across_restart( \.\.\.|\.\.\.) ok" \
    "$PROPOSAL_OUTPUT" || fail 'identity proposal PostgreSQL test did not execute successfully'

# A person's control change recorded by the service leaves rows that the next start accepts.
CONTROL_OUTPUT="$WORK_DIR/postgres-control-change.out"
printf 'running control change PostgreSQL restart test\n'
set +e
(
    cd "$ENGINE_ROOT"
    export RATAHQ_TEST_DATABASE_URL="$database_url"
    export RATAHQ_REQUIRE_POSTGRES=1
    run_bounded 1200 cargo test --locked -p ratahq-service --lib \
        a_control_change_survives_a_postgres_restart -- --nocapture
) 2>&1 | tee "$CONTROL_OUTPUT"
control_status=${PIPESTATUS[0]}
set -e
[ "$control_status" -eq 0 ] || fail "control change PostgreSQL test failed with status $control_status"
grep -Eq 'test result: ok\. 1 passed; 0 failed; 0 ignored' "$CONTROL_OUTPUT" || \
    fail 'control change PostgreSQL test did not execute successfully'

# A split of a mistaken merge ends what was added through the moved sign-in, across restarts.
SPLIT_OUTPUT="$WORK_DIR/postgres-split.out"
printf 'running split PostgreSQL restart test\n'
set +e
(
    cd "$ENGINE_ROOT"
    export RATAHQ_TEST_DATABASE_URL="$database_url"
    export RATAHQ_REQUIRE_POSTGRES=1
    run_bounded 1200 cargo test --locked -p ratahq-service --lib \
        a_split_ends_moved_access_across_a_postgres_restart -- --nocapture
) 2>&1 | tee "$SPLIT_OUTPUT"
split_status=${PIPESTATUS[0]}
set -e
[ "$split_status" -eq 0 ] || fail "split PostgreSQL test failed with status $split_status"
grep -Eq 'test result: ok\. 1 passed; 0 failed; 0 ignored' "$SPLIT_OUTPUT" || \
    fail 'split PostgreSQL test did not execute successfully'

# The return of an account: commands that race, a restart and a crash in between, and backups from
# before it.
RETURNS_OUTPUT="$WORK_DIR/postgres-returns.out"
printf 'running account return PostgreSQL tests\n'
required_tests=(
    returns::restore::postgres::an_objection_and_a_completion_race
    returns::restore::postgres::two_approvals_make_one_return
    returns::restore::postgres::an_approval_races_a_compromise_a_merge_and_a_claim
    returns::restore::postgres::an_approval_and_a_code_recovery_race
    returns::restore::postgres::a_stop_races_an_objection_and_a_completion
    returns::restore::postgres::a_notice_and_an_objection_race
    returns::restore::postgres::a_leave_and_a_compromise_race
    returns::restore::postgres::a_leave_races_an_approval_and_a_completion
    returns::restore::postgres::a_compromise_and_a_completion_race
    returns::restore::postgres::a_completion_sent_twice_makes_one_sign_in
    returns::restore::postgres::a_lost_completion_answer_leaves_a_working_sign_in
    returns::restore::postgres::a_return_survives_a_restart_in_every_state
    returns::restore::postgres::a_crash_before_the_list_is_repaired_at_start_up
    returns::restore::postgres::a_restored_backup_brings_no_return_back
    returns::restore::postgres::a_returned_person_replaces_passkeys_once
    returns::restore::postgres::a_compromise_ends_a_code_recovery_for_good
    returns::restore::postgres::a_restored_backup_keeps_a_compromise
    returns::restore::postgres::a_repeated_split_knows_who_left
    returns::restore::postgres::a_newer_backup_of_another_line_keeps_what_was_closed
    returns::restore::postgres::a_restored_merge_closes_whoever_holds_the_access
    returns::restore::postgres::a_repeated_split_closes_what_waited
    returns::restore::postgres::a_split_does_not_wait_for_the_closed_person
    returns::restore::postgres::a_split_does_not_wait_for_whoever_left
    returns::restore::postgres::a_restore_mixes_up_nobodys_last_sign_in
    returns::restore::postgres::a_restore_fills_no_emptied_account
    returns::restore::postgres::a_product_gives_itself_nothing_after_two_mistakes
    returns::restore::postgres::a_restored_closing_is_applied_once
    returns::restore::postgres::a_later_split_closes_nobody_again
    returns::restore::postgres::a_repeated_split_lists_whom_it_closed
    returns::restore::postgres::a_code_recovery_answers_a_compromise_for_good
    returns::restore::postgres::a_restored_backup_keeps_who_recorded_a_compromise
    returns::restore::postgres::a_restored_backup_keeps_an_unlinked_account_closed
    returns::restore::postgres::no_code_reaches_the_database
)
set +e
(
    cd "$ENGINE_ROOT"
    export RATAHQ_TEST_DATABASE_URL="$database_url"
    export RATAHQ_REQUIRE_POSTGRES=1
    # Each test holds several databases with their connection pools at once.
    run_bounded 1200 cargo test --locked -p ratahq-service --lib -- \
        --exact --test-threads=3 "${required_tests[@]/#/service::proposal_tests::}"
) 2>&1 | tee "$RETURNS_OUTPUT"
returns_status=${PIPESTATUS[0]}
set -e
[ "$returns_status" -eq 0 ] || fail "account return PostgreSQL tests failed with status $returns_status"
grep -Eq "test result: ok\. ${#required_tests[@]} passed; 0 failed; 0 ignored" "$RETURNS_OUTPUT" || \
    fail 'not every account return PostgreSQL test executed successfully'

printf '%s\n' 'PRODUCTION_CONSUMER_POSTGRES_OK'
