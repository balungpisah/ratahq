#!/usr/bin/env bash
# Remove only the disposable per-run RataHQ runner state from the shared CI host.
#
# Paired with operations/ci/bootstrap-ratahq-ephemeral-runner.sh: pass the same
# STAMP. Removes the systemd unit and drop-in, the runner root, the throwaway
# home and user, and the bootstrap staging. Refuses when the user still has
# processes or when RataHQ-named Docker objects remain, and proves the hot
# tool cache identity did not change.
#
# Never touches the Rakan runner (/opt/actions-runner-rakan, user rakan-ci
# and its cache namespace) or the old pool
# (/opt/actions-runner-ratahq, /opt/ephemeral-2..6, /opt/run-ephemeral.sh,
# user ci-runner): those are explicit protected paths.
#
# Usage (root):
#   STAMP=20260918120000 operations/ci/cleanup-ratahq-ephemeral-runner.sh
set -Eeuo pipefail
umask 077

STAMP_INPUT=${STAMP:-}
readonly STAMP=$STAMP_INPUT
readonly RUNNER_USER=${RUNNER_USER:-ratahq-ci-$STAMP}
readonly RUNNER_ROOT=${RUNNER_ROOT:-/opt/actions-runner-ratahq-$STAMP}
readonly RUNNER_HOME=${RUNNER_HOME:-/home/$RUNNER_USER}
readonly RUNNER_NAME=${RUNNER_NAME:-sabrang-ci-ephemeral-ratahq-$STAMP}
readonly PROTECTED_RAKAN_ROOT=/opt/actions-runner-rakan
readonly PROTECTED_RAKAN_HOME=/home/rakan-ci
readonly PROTECTED_RATAHQ_ROOT=/opt/actions-runner-ratahq
readonly SABRANG_CI_CACHE_ROOT=${SABRANG_CI_CACHE_ROOT:-/var/cache/sabrang-ci}

fail() {
  printf 'RATAHQ_EPHEMERAL_CLEANUP_REFUSED: %s\n' "$*" >&2
  exit 1
}

refuse_protected_path() {
  local path=$1
  case $path in
    "$PROTECTED_RAKAN_ROOT"|"$PROTECTED_RAKAN_ROOT"/*|\
"$PROTECTED_RAKAN_HOME"|"$PROTECTED_RAKAN_HOME"/*|\
"$PROTECTED_RATAHQ_ROOT"|"$PROTECTED_RATAHQ_ROOT"/*|\
/opt/ephemeral-*) \
      fail "refusing protected path: $path" ;;
  esac
  case $path in
    "$SABRANG_CI_CACHE_ROOT"|"$SABRANG_CI_CACHE_ROOT"/*)
      fail "refusing protected path: $path" ;;
  esac
}

# Input validation runs before the root check so misconfiguration fails fast
# and the unprivileged contract test can exercise every refusal.
[[ -n $STAMP ]] || fail 'STAMP is required (same stamp the bootstrap ran with)'
[[ $STAMP =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ ]] ||
  fail 'STAMP must begin alphanumerically and contain only [A-Za-z0-9._-]'
refuse_protected_path "$RUNNER_ROOT"
refuse_protected_path "$RUNNER_HOME"
[[ $RUNNER_USER =~ ^ratahq-ci-[A-Za-z0-9._-]+$ ]] ||
  fail 'RUNNER_USER must match ratahq-ci-<stamp>'
[[ $RUNNER_ROOT =~ ^/opt/actions-runner-ratahq-[A-Za-z0-9._-]+$ ]] ||
  fail 'RUNNER_ROOT must match /opt/actions-runner-ratahq-<stamp>'
[[ $RUNNER_HOME =~ ^/home/ratahq-ci-[A-Za-z0-9._-]+$ ]] ||
  fail 'RUNNER_HOME must match /home/ratahq-ci-<stamp>'
[[ $RUNNER_NAME =~ ^sabrang-ci-ephemeral-ratahq-[A-Za-z0-9._-]+$ ]] ||
  fail 'RUNNER_NAME must match sabrang-ci-ephemeral-ratahq-<stamp>'

[[ $(id -u) -eq 0 ]] || fail 'run as root on the shared CI host'
# Identity of the protected roots, "absent" for one that does not exist:
# Rakan and the old pool may be retired from the host, and cleanup must then
# leave them absent, just as it must leave a present root unchanged.
protected_identity() {
  local path
  for path in "$PROTECTED_RAKAN_ROOT" "$PROTECTED_RATAHQ_ROOT"; do
    if [[ -e $path || -L $path ]]; then
      stat -c '%d:%i:%U:%G:%a' "$path" | tr '\n' ' '
    else
      printf 'absent '
    fi
  done
}
before=$(protected_identity)

# The hot tool cache is root-owned and immutable; cleanup never enters it.
# Its identity (entry inventory with owner and mode) must be unchanged
# afterwards. Same method as the Rakan cleanup.
cache_identity() {
  if [[ -d $SABRANG_CI_CACHE_ROOT/ratahq ]]; then
    find "$SABRANG_CI_CACHE_ROOT/ratahq" -maxdepth 4 -printf '%p %u %m\n' | sort | sha256sum | awk '{print $1}'
  else
    printf 'absent\n'
  fi
}
cache_before=$(cache_identity)

service_unit="actions.runner.sabrang-mdp-ratahq.${RUNNER_NAME}.service"
# Capture before grep throughout: a pipe into grep -q races SIGPIPE under
# pipefail, which flips a match into a miss (fail-open for residue checks).
unit_files=$(systemctl list-unit-files --type=service --no-legend)
if grep -q "^${service_unit}" <<< "$unit_files"; then
  systemctl disable --now "$service_unit" >/dev/null 2>&1 || true
fi
rm -f -- "/etc/systemd/system/$service_unit"
rm -rf -- "/etc/systemd/system/$service_unit.d"
systemctl daemon-reload

# The workflow owns job containers and normally removes them. Refuse hidden
# residue rather than deleting unrelated Docker objects on the shared daemon.
# (Rakan-named objects are never ours; only the listing is shared.)
docker_names=$(docker ps -a --format '{{.Names}}')
if grep -Eq '(^|[-_])ratahq([-_]|$)' <<< "$docker_names"; then
  fail 'RataHQ-named Docker containers remain; inspect before cleanup'
fi
docker_volumes=$(docker volume ls --format '{{.Name}}')
if grep -Eq '(^|[-_])ratahq([-_]|$)' <<< "$docker_volumes"; then
  fail 'RataHQ-named Docker volumes remain; inspect before cleanup'
fi
docker_networks=$(docker network ls --format '{{.Name}}')
if grep -Eq '(^|[-_])ratahq([-_]|$)' <<< "$docker_networks"; then
  fail 'RataHQ-named Docker networks remain; inspect before cleanup'
fi

# Runner root carries the registration (.runner, .credentials*), workspace
# (_work), job-specific logs (_diag) and the seeded tool copies; the home
# carries HOME/CARGO_HOME/RUSTUP_HOME. Bootstrap staging under /var/tmp is
# removed on bootstrap exit, but never trust that on a shared host.
if id "$RUNNER_USER" >/dev/null 2>&1; then
  runner_uid=$(id -u "$RUNNER_USER")
  if pgrep -u "$runner_uid" >/dev/null 2>&1; then
    fail "$RUNNER_USER processes remain after service stop; a job may still be running"
  fi
  find /var/tmp -maxdepth 1 -name "ratahq-ephemeral-${STAMP}.*" -uid "$runner_uid" -exec rm -rf -- {} + 2>/dev/null || true
fi
rm -rf -- "$RUNNER_ROOT"
if id "$RUNNER_USER" >/dev/null 2>&1; then
  userdel --remove "$RUNNER_USER" >/dev/null
fi
[[ ! -e $RUNNER_ROOT && ! -e $RUNNER_HOME ]] || fail 'RataHQ ephemeral runner state remains'
if id "$RUNNER_USER" >/dev/null 2>&1; then
  fail 'RataHQ ephemeral runner user remains'
fi

after=$(protected_identity)
[[ $before == "$after" ]] || fail 'protected runner identity changed'
cache_after=$(cache_identity)
[[ $cache_before == "$cache_after" ]] || fail 'hot tool cache identity changed during cleanup'
printf 'RATAHQ_EPHEMERAL_CLEANUP_OK protected=%s hot_cache=%s\n' "$after" "$cache_after"
