#!/usr/bin/env bash
# One reconcile tick of the per-run Verification runner pool, run as root on the CI host by
# ratahq-ci-runner-controller.timer.
#
#   0. Sweep: remove gate containers and volumes older than STALE_GATE_SECONDS that a
#      hard-killed job left behind.
#   1. Reap: clean up every per-run runner whose unit is no longer active (its one job is done
#      and the ephemeral registration removed itself).
#   2. Demand: count this repository's jobs that are waiting for a sabrang-ci-ephemeral runner.
#   3. Supply: per-run runners that are active and not busy (idle or still registering).
#   4. Boot the difference, bounded by RATAHQ_CI_MAX_RUNNERS live runners at once.
#
# Credential: a GitHub token in $TOKEN_FILE (root:root 0600) that can mint runner registration
# tokens for this repository (fine-grained: Administration read/write + Actions read on
# sabrang-mdp/ratahq only). The token is passed to curl through a config on stdin and to the
# bootstrap through its environment, never on a command line. Owner decision 2026-09-24; the
# residual (a Docker-capable job can read host files) is named in operations/ci-runner-isolation.md.
#
# Prints one RATAHQ_CI_CONTROLLER line per tick. Exits 0 on a completed tick, 1 on refusal.
set -Eeuo pipefail
umask 077

readonly REPO_SLUG=sabrang-mdp/ratahq
readonly RUNNER_LABEL=sabrang-ci-ephemeral
readonly CONTROL_DIR=${RATAHQ_CI_CONTROL_DIR:-/root/ratahq-ephemeral-control}
readonly TOKEN_FILE=${RATAHQ_CI_TOKEN_FILE:-/etc/ratahq-ci/github-token}
readonly MAX_RUNNERS=${RATAHQ_CI_MAX_RUNNERS:-8}
readonly UNIT_PREFIX=actions.runner.sabrang-mdp-ratahq.sabrang-ci-ephemeral-ratahq-
readonly STALE_GATE_SECONDS=7200

fail() {
  printf 'RATAHQ_CI_CONTROLLER_REFUSED: %s\n' "$*" >&2
  exit 1
}

[[ $(id -u) -eq 0 ]] || fail 'run as root on the CI host'
[[ $MAX_RUNNERS =~ ^[1-9][0-9]?$ ]] || fail 'RATAHQ_CI_MAX_RUNNERS must be 1..99'
command -v jq >/dev/null || fail 'jq is required'

if [[ ! -e $TOKEN_FILE ]]; then
  printf 'RATAHQ_CI_CONTROLLER_IDLE: no token at %s\n' "$TOKEN_FILE"
  exit 0
fi
[[ -f $TOKEN_FILE && ! -L $TOKEN_FILE ]] || fail "token is not a regular file: $TOKEN_FILE"
[[ $(stat -c '%u:%a' "$TOKEN_FILE") == 0:600 ]] || fail "token must be root-owned 0600: $TOKEN_FILE"

github() {
  local method=$1 path=$2 token
  token=$(<"$TOKEN_FILE")
  [[ -n $token && $token != *[[:space:]]* ]] || fail 'token file is empty or malformed'
  printf 'header = "Authorization: Bearer %s"\n' "$token" |
    curl --config - --fail --silent --show-error --max-time 20 -X "$method" \
      -H 'Accept: application/vnd.github+json' -H 'X-GitHub-Api-Version: 2022-11-28' \
      "https://api.github.com/repos/$REPO_SLUG/$path"
}

# 0. Sweep gate leftovers. Gate scripts remove their containers on exit, but a cancelled job
# can be SIGKILLed first, and one leftover RataHQ-named container makes every runner cleanup
# refuse (2026-09-26: 98 unreaped runners filled the disk). Every gate step is time-bounded
# far below STALE_GATE_SECONDS, so an older labelled object has no live owner; an in-use
# volume refuses removal regardless.
stale_before=$(( $(date +%s) - STALE_GATE_SECONDS ))
older_than_cutoff() {
  local created
  created=$(date -d "$1" +%s 2>/dev/null) || return 1
  (( created < stale_before ))
}
swept=0
for label in ratahq.production-consumer.gate ratahq.production-consumer.process \
    ratahq.benchmark-concurrency; do
  for id in $(docker ps -aq --filter "label=$label"); do
    older_than_cutoff "$(docker inspect --format '{{.Created}}' "$id")" || continue
    docker rm -f "$id" >/dev/null 2>&1 && swept=$((swept + 1))
  done
done
for volume in $(docker volume ls -q --filter label=ratahq.production-consumer.process-volume); do
  older_than_cutoff "$(docker volume inspect --format '{{.CreatedAt}}' "$volume")" || continue
  docker volume rm "$volume" >/dev/null 2>&1 && swept=$((swept + 1))
done

# 1. Reap finished per-run runners.
reaped=0
for root in /opt/actions-runner-ratahq-*; do
  [[ -d $root ]] || continue
  stamp=${root#/opt/actions-runner-ratahq-}
  systemctl is-active --quiet "$UNIT_PREFIX$stamp.service" && continue
  if STAMP=$stamp "$CONTROL_DIR/cleanup-ratahq-ephemeral-runner.sh" >/dev/null 2>&1; then
    reaped=$((reaped + 1))
  else
    printf 'RATAHQ_CI_CONTROLLER_WARN: cleanup failed for %s\n' "$stamp" >&2
  fi
done

# 2. Demand: jobs of queued or running workflow runs still waiting for a pool runner.
demand=0
for status in queued in_progress; do
  run_ids=$(github GET "actions/runs?status=$status&per_page=20" | jq -r '.workflow_runs[].id')
  for run in $run_ids; do
    waiting=$(github GET "actions/runs/$run/jobs?filter=latest&per_page=100" | jq --arg label "$RUNNER_LABEL" \
      '[.jobs[] | select((.status == "queued" or .status == "waiting" or .status == "pending")
                         and (.labels | index($label)))] | length')
    demand=$((demand + waiting))
  done
done

# 3. Supply: live per-run units, minus the ones GitHub reports busy.
active=$(systemctl list-units --no-legend --plain --state=active "${UNIT_PREFIX}*" | wc -l)
busy=$(github GET 'actions/runners?per_page=100' |
  jq '[.runners[] | select(.name | startswith("sabrang-ci-ephemeral-ratahq-")) | select(.busy)] | length')
available=$((active - busy))
((available < 0)) && available=0

# 4. Boot what is missing, within the live-runner bound.
want=$((demand - available))
room=$((MAX_RUNNERS - active))
((want > room)) && want=$room
booted=0
if ((want > 0)); then
  registration=$(github POST 'actions/runners/registration-token' | jq -r '.token')
  [[ $registration =~ ^[A-Za-z0-9]+$ ]] || fail 'could not mint a registration token'
  base=$(date -u +%Y%m%d%H%M%S)
  pids=()
  for ((i = 1; i <= want; i++)); do
    RUNNER_TOKEN=$registration STAMP="${base}c$(printf %02d "$i")" \
      RUNNER_URL="https://github.com/$REPO_SLUG" \
      "$CONTROL_DIR/bootstrap-ratahq-ephemeral-runner.sh" >/dev/null 2>&1 &
    pids+=("$!")
  done
  unset registration
  for pid in "${pids[@]}"; do
    if wait "$pid"; then booted=$((booted + 1)); else
      printf 'RATAHQ_CI_CONTROLLER_WARN: a runner bootstrap failed\n' >&2
    fi
  done
fi

printf 'RATAHQ_CI_CONTROLLER_TICK demand=%s active=%s busy=%s reaped=%s booted=%s swept=%s\n' \
  "$demand" "$active" "$busy" "$reaped" "$booted" "$swept"
