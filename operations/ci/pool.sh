#!/usr/bin/env bash
# Operate the per-run disposable Verification runner pool from an operator
# checkout. Needs `gh` with admin access to sabrang-mdp/ratahq and root SSH
# to the CI host. Normally the host's controller timer boots and reaps runners
# by itself (runner-controller.sh); `up` and `reap` remain for manual use.
# Tokens are passed over SSH stdin, never in argv.
#
# Usage:
#   operations/ci/pool.sh sync           install lifecycle scripts, tool cache program,
#                                        controller and its timer
#   operations/ci/pool.sh install-token  read a GitHub token on stdin and store it on the host
#                                        as /etc/ratahq-ci/github-token (root 0600)
#   operations/ci/pool.sh up <n>         register <n> one-job runners by hand
#   operations/ci/pool.sh status         runners, per-run units and the controller's last tick
#   operations/ci/pool.sh reap           clean up every per-run runner whose job has finished
set -Eeuo pipefail

readonly REPO_SLUG=sabrang-mdp/ratahq
readonly CI_HOST=${RATAHQ_CI_HOST:-ratahq-ci-contabo-01}
readonly CONTROL_DIR=/root/ratahq-ephemeral-control
readonly TOOL_CACHE_BIN=/usr/local/sbin/ratahq-ci-tool-cache
readonly CONTROLLER_BIN=/usr/local/sbin/ratahq-ci-runner-controller
readonly SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

fail() {
  printf 'RATAHQ_CI_POOL_REFUSED: %s\n' "$*" >&2
  exit 1
}

sync_host() {
  tar -C "$SCRIPT_DIR" -cf - \
    bootstrap-ratahq-ephemeral-runner.sh cleanup-ratahq-ephemeral-runner.sh \
    seed-runner-hot-cache.sh hot-cache-pins.json tool_cache.py runner-controller.sh \
    ratahq-ci-runner-controller.service ratahq-ci-runner-controller.timer |
    ssh "$CI_HOST" "set -e
      install -d -m 0755 -o root -g root $CONTROL_DIR
      tar -C $CONTROL_DIR --no-same-owner --warning=no-unknown-keyword -xf -
      chown root:root $CONTROL_DIR/*
      chmod 0755 $CONTROL_DIR/*.sh $CONTROL_DIR/tool_cache.py
      chmod 0644 $CONTROL_DIR/hot-cache-pins.json
      install -m 0755 -o root -g root $CONTROL_DIR/tool_cache.py $TOOL_CACHE_BIN
      install -m 0755 -o root -g root $CONTROL_DIR/runner-controller.sh $CONTROLLER_BIN
      install -m 0644 -o root -g root $CONTROL_DIR/ratahq-ci-runner-controller.service \
        $CONTROL_DIR/ratahq-ci-runner-controller.timer /etc/systemd/system/
      install -d -m 0700 -o root -g root /etc/ratahq-ci
      systemctl daemon-reload
      systemctl enable --now ratahq-ci-runner-controller.timer
      cd $CONTROL_DIR && sha256sum *.sh *.json tool_cache.py $TOOL_CACHE_BIN $CONTROLLER_BIN"
  printf 'RATAHQ_CI_POOL_SYNC_OK host=%s\n' "$CI_HOST"
}

up() {
  local count=${1:-}
  [[ $count =~ ^[1-9][0-9]?$ ]] || fail 'up needs a runner count between 1 and 99'
  local token base stamp i failed=0
  token=$(gh api -X POST "repos/$REPO_SLUG/actions/runners/registration-token" --jq .token)
  [[ -n $token ]] || fail 'could not mint a registration token'
  base=$(date -u +%Y%m%d%H%M%S)
  local pids=()
  for ((i = 1; i <= count; i++)); do
    stamp="${base}r$(printf %02d "$i")"
    printf '%s\n' "$token" | ssh "$CI_HOST" "set -o pipefail && read -r RUNNER_TOKEN && export RUNNER_TOKEN &&
      STAMP=$stamp RUNNER_URL=https://github.com/$REPO_SLUG \
      $CONTROL_DIR/bootstrap-ratahq-ephemeral-runner.sh 2>&1 | grep -E '^RATAHQ_EPHEMERAL'" &
    pids+=("$!")
  done
  for pid in "${pids[@]}"; do wait "$pid" || failed=$((failed + 1)); done
  unset token
  ((failed == 0)) || fail "$failed of $count runner bootstraps failed"
  printf 'RATAHQ_CI_POOL_UP_OK count=%s\n' "$count"
}

# The token arrives on this script's stdin and leaves on SSH stdin; it is never an argument.
install_token() {
  local token
  IFS= read -r token || true
  [[ -n $token && $token != *[[:space:]]* ]] || fail 'install-token needs one token line on stdin'
  printf '%s\n' "$token" | ssh "$CI_HOST" "set -e
    install -d -m 0700 -o root -g root /etc/ratahq-ci
    umask 077
    tmp=\$(mktemp /etc/ratahq-ci/.github-token.XXXXXX)
    IFS= read -r token && printf '%s' \"\$token\" > \"\$tmp\"
    chown root:root \"\$tmp\" && chmod 0600 \"\$tmp\"
    mv -f \"\$tmp\" /etc/ratahq-ci/github-token
    systemctl start ratahq-ci-runner-controller.service
    journalctl -u ratahq-ci-runner-controller.service -n 3 --no-pager -o cat | grep RATAHQ_CI_CONTROLLER"
  unset token
  printf 'RATAHQ_CI_POOL_TOKEN_INSTALLED host=%s\n' "$CI_HOST"
}

status() {
  gh api "repos/$REPO_SLUG/actions/runners" \
    --jq '.runners[] | "runner \(.name) \(.status) busy=\(.busy)"'
  ssh "$CI_HOST" "systemctl list-units --all --no-legend --plain \
    'actions.runner.sabrang-mdp-ratahq.sabrang-ci-ephemeral-ratahq-*' | awk '{print \"unit\", \$1, \$3, \$4}'
    journalctl -u ratahq-ci-runner-controller.service -n 1 --no-pager -o cat | grep RATAHQ_CI_CONTROLLER || true"
}

# A per-run runner is finished once its unit is no longer active: the
# ephemeral registration removed itself after its one job. Idle runners
# still waiting for a job are left alone.
reap() {
  ssh "$CI_HOST" "set -u -o pipefail
    reaped=0 failed=0
    for root in /opt/actions-runner-ratahq-*; do
      [ -d \"\$root\" ] || continue
      stamp=\${root#/opt/actions-runner-ratahq-}
      unit=actions.runner.sabrang-mdp-ratahq.sabrang-ci-ephemeral-ratahq-\$stamp.service
      if systemctl is-active --quiet \"\$unit\"; then continue; fi
      if STAMP=\$stamp $CONTROL_DIR/cleanup-ratahq-ephemeral-runner.sh 2>&1 | grep -E '^RATAHQ_EPHEMERAL'; then
        reaped=\$((reaped + 1))
      else
        failed=\$((failed + 1))
      fi
    done
    echo RATAHQ_CI_POOL_REAP reaped=\$reaped failed=\$failed
    [ \$failed -eq 0 ]"
}

case ${1:-} in
  sync) sync_host ;;
  install-token) install_token ;;
  up) up "${2:-}" ;;
  status) status ;;
  reap) reap ;;
  *) fail 'usage: pool.sh sync | install-token | up <n> | status | reap' ;;
esac
