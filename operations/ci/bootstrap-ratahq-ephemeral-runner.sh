#!/usr/bin/env bash
# Register one repository-scoped, one-job RataHQ runner on the shared CI host.
#
# Per-run disposable model: one throwaway user (ratahq-ci-<stamp>) with a
# private home, one runner dir (/opt/actions-runner-ratahq-<stamp>) seeded
# from the hot tool cache, one private RUSTUP_HOME seeded from the cache, one
# --ephemeral registration, full cleanup afterwards via
# operations/ci/cleanup-ratahq-ephemeral-runner.sh with the same STAMP.
#
# The old pool (/opt/actions-runner-ratahq, /opt/ephemeral-2..6,
# /opt/run-ephemeral.sh, user ci-runner) is left untouched; removal needs an
# explicit owner decision.
#
# Usage (root):
#   STAMP=20260918120000 RUNNER_URL=https://github.com/sabrang-mdp/ratahq \
#     RUNNER_TOKEN=<short-lived> operations/ci/bootstrap-ratahq-ephemeral-runner.sh
#
# Dry run (root, proves network-free seeding without registering):
#   unshare --net env DRYRUN=1 STAMP=dryrun1 \
#     RUNNER_URL=https://github.com/sabrang-mdp/ratahq \
#     operations/ci/bootstrap-ratahq-ephemeral-runner.sh
#
# DRYRUN=1 stops before config.sh and removes everything it created.
set -Eeuo pipefail
umask 077

readonly SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
readonly RUNNER_URL_EXPECTED=https://github.com/sabrang-mdp/ratahq
readonly RUNNER_LABELS=sabrang-ci-ephemeral
# Repository-owned rustup-init pin. Deliberately NOT environment overridable:
# kept in lockstep with operations/ci/hot-cache-pins.json (the ephemeral
# contract test enforces it) and verified against the cached file on every run.
readonly RUSTUP_INIT_VERSION=1.29.1
readonly RUSTUP_INIT_SHA256=dda7234360b7f578ca8b0ddcb80145646fa61a67c1720a5abc7051b35c9fcb71
readonly SABRANG_CI_CACHE_ROOT=${SABRANG_CI_CACHE_ROOT:-/var/cache/sabrang-ci}
readonly SABRANG_CI_TOOL_CACHE=${SABRANG_CI_TOOL_CACHE:-/usr/local/sbin/ratahq-ci-tool-cache}
readonly SABRANG_CI_HOT_CACHE_PINS=${SABRANG_CI_HOT_CACHE_PINS:-$SCRIPT_DIR/hot-cache-pins.json}
readonly SEED_SCRIPT=${SABRANG_CI_SEED_SCRIPT:-$SCRIPT_DIR/seed-runner-hot-cache.sh}
readonly DRYRUN=${DRYRUN:-0}
readonly STAMP=${STAMP:-$(date -u +%Y%m%d%H%M%S)}
# Per-run derived names. The RUNNER_* overrides exist only so the contract
# test can prove protected-path refusal; production runs derive everything
# from STAMP and every effective value must still match the per-run pattern.
readonly RUNNER_USER=${RUNNER_USER:-ratahq-ci-$STAMP}
readonly RUNNER_ROOT=${RUNNER_ROOT:-/opt/actions-runner-ratahq-$STAMP}
readonly RUNNER_HOME=${RUNNER_HOME:-/home/$RUNNER_USER}
readonly RUNNER_NAME=${RUNNER_NAME:-sabrang-ci-ephemeral-ratahq-$STAMP}
readonly PROTECTED_RAKAN_ROOT=/opt/actions-runner-rakan
readonly PROTECTED_RAKAN_HOME=/home/rakan-ci
readonly PROTECTED_RATAHQ_ROOT=/opt/actions-runner-ratahq
staging_dir=
HOT_CACHE_HITS=0

fail() {
  printf 'RATAHQ_EPHEMERAL_RUNNER_REFUSED: %s\n' "$*" >&2
  exit 1
}

cleanup_staging() {
  if [[ -n $staging_dir ]]; then
    rm -rf -- "$staging_dir"
    staging_dir=
  fi
}

cleanup_exit() {
  unset RUNNER_TOKEN
  cleanup_staging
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
require_inputs() {
  [[ ${RUNNER_URL:-} == "$RUNNER_URL_EXPECTED" ]] ||
    fail "RUNNER_URL must be exactly $RUNNER_URL_EXPECTED"
  [[ $DRYRUN == 0 || $DRYRUN == 1 ]] || fail 'DRYRUN must be 0 or 1'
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
  if [[ $DRYRUN != 1 ]]; then
    : "${RUNNER_TOKEN:?RUNNER_TOKEN is required in the environment (short-lived registration token)}"
  fi
  [[ -f $SABRANG_CI_TOOL_CACHE && ! -L $SABRANG_CI_TOOL_CACHE ]] ||
    fail "tool cache program is absent or a symlink: $SABRANG_CI_TOOL_CACHE"
  [[ -f $SABRANG_CI_HOT_CACHE_PINS && ! -L $SABRANG_CI_HOT_CACHE_PINS ]] ||
    fail "hot cache pins are absent or a symlink: $SABRANG_CI_HOT_CACHE_PINS"
  [[ -f $SEED_SCRIPT && ! -L $SEED_SCRIPT ]] ||
    fail "seed script is absent or a symlink: $SEED_SCRIPT"
  [[ ! -e $RUNNER_ROOT ]] || fail "$RUNNER_ROOT already exists; use a fresh stamp"
  [[ ! -e $RUNNER_HOME ]] || fail "$RUNNER_HOME already exists; use a fresh stamp"
  ! id "$RUNNER_USER" >/dev/null 2>&1 || fail "$RUNNER_USER already exists; use a fresh stamp"
}

require_root() {
  [[ $(id -u) -eq 0 ]] || fail 'run as root on the shared CI host'
}

require_preinstall_commands() {
  local command
  for command in awk getent id ip python3; do
    command -v "$command" >/dev/null 2>&1 || fail "required host command is unavailable: $command"
  done
}

require_ubuntu() {
  [[ -r /etc/os-release ]] || fail '/etc/os-release is missing'
  # shellcheck disable=SC1091
  source /etc/os-release
  [[ ${ID:-} == ubuntu && ${VERSION_ID:-} == 24.04 ]] ||
    fail "expected Ubuntu 24.04, found ${ID:-unknown} ${VERSION_ID:-unknown}"
  [[ $(uname -m) == x86_64 ]] ||
    fail "expected x86_64 architecture, found $(uname -m)"
}

refuse_application_network() {
  local addresses overlap
  if ! addresses=$(ip -o -4 addr show scope global | awk '{print $4}'); then
    fail 'could not enumerate global IPv4 addresses'
  fi
  [[ -n $addresses ]] || fail 'no global IPv4 address was available for network isolation verification'
  if ! overlap=$(python3 - "10.42.1.0/24" "$addresses" <<'PY'
import ipaddress
import sys

protected = ipaddress.ip_network(sys.argv[1], strict=True)
for raw in sys.argv[2].splitlines():
    try:
        observed = ipaddress.ip_interface(raw).network
    except ValueError:
        raise SystemExit(2)
    if observed.overlaps(protected):
        print(raw)
        break
PY
  ); then
    fail 'global IPv4 address inventory was invalid'
  fi
  [[ -z $overlap ]] || fail "application private network overlap detected: $overlap"
}

shared_host_preflight() {
  local command
  for command in curl docker git gpg jq perl python3 rg runuser sha256sum tar unzip xz; do
    command -v "$command" >/dev/null 2>&1 ||
      fail "shared host is missing required command: $command"
  done
  docker version >/dev/null 2>&1 || fail 'Docker daemon is unavailable'
  # The runner archive's apt-based installdependencies.sh never runs on the
  # shared host; prove the runtime libraries are present instead. Capture
  # first: piping ldconfig straight into grep -q races SIGPIPE under
  # pipefail (grep exits on first match, ldconfig dies with 141).
  local ldconfig_out library
  ldconfig_out=$(ldconfig -p) || fail 'ldconfig inventory failed'
  for library in libicu libkrb5.so libssl.so.3 libz.so.1 liblttng-ust.so; do
    grep -Fq "$library" <<< "$ldconfig_out" ||
      fail "shared host is missing runner runtime library: $library"
  done
}

# Identity of the protected roots, "absent" for one that does not exist:
# Rakan and the old pool may be retired from the host, and a run must then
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

create_runner_user() {
  useradd --system --create-home --home-dir "$RUNNER_HOME" --shell /bin/bash "$RUNNER_USER"
  usermod --append --groups docker "$RUNNER_USER"
  # No pipe into grep -q here: under pipefail an early grep match can
  # SIGPIPE the writer and flip this membership test fail-open.
  if [[ " $(id -nG "$RUNNER_USER") " == *" sudo "* ]]; then
    fail "$RUNNER_USER must not be a sudo member"
  fi
  install -d -o "$RUNNER_USER" -g "$RUNNER_USER" -m 0700 "$RUNNER_HOME/.cargo"
}

ensure_staging() {
  if [[ -z $staging_dir ]]; then
    staging_dir=$(mktemp -d "/var/tmp/ratahq-ephemeral-${STAMP}.XXXXXX")
    chown "$RUNNER_USER:$RUNNER_USER" "$staging_dir"
  fi
}

# Resolve the pinned rustup-init out of the hot cache, fail-closed strict.
resolve_rustup_init() {
  local resolved line
  resolved=$(python3 "$SABRANG_CI_TOOL_CACHE" --root "$SABRANG_CI_CACHE_ROOT" \
    resolve --repo ratahq --pins "$SABRANG_CI_HOT_CACHE_PINS" --strict) ||
    fail 'hot cache resolution failed closed; inspect TOOL_CACHE_REFUSED above'
  RATAHQ_RUSTUP_INIT_SOURCE=
  while IFS= read -r line; do
    case $line in
      '# '*) printf 'RATAHQ_HOT_CACHE %s\n' "${line#\# }" ;;
      'export RATAHQ_'[A-Z_]*) eval "$line" ;;
      *) fail "unexpected resolver output: $line" ;;
    esac
  done <<< "$resolved"
  [[ -n ${RATAHQ_RUSTUP_INIT_SOURCE:-} ]] ||
    fail 'rustup-init is not in the hot cache (cold); download and import it first'
  [[ -f $RATAHQ_RUSTUP_INIT_SOURCE && ! -L $RATAHQ_RUSTUP_INIT_SOURCE ]] ||
    fail 'rustup-init cache source is not a regular non-symlink file'
}

seed_runner_from_cache() {
  local seed_out
  seed_out=$(bash "$SEED_SCRIPT" --strict \
    --runner-dir "$RUNNER_ROOT" --rustup-home "$RUNNER_HOME/.rustup" \
    --owner "$RUNNER_USER") ||
    fail 'hot cache seeding failed; inspect RATAHQ_HOT_CACHE_SEED_REFUSED above'
  printf '%s\n' "$seed_out"
  HOT_CACHE_HITS=$(printf '%s\n' "$seed_out" | grep -c 'TOOL_CACHE_HIT name=' || true)
  [[ $HOT_CACHE_HITS -ge 3 ]] ||
    fail "expected at least 3 hot cache hits (runner, rustup-init, toolchain), got $HOT_CACHE_HITS"
}

install_rustup() {
  ensure_staging
  local rustup_init="$staging_dir/rustup-init"
  local observed_sha
  cp -- "$RATAHQ_RUSTUP_INIT_SOURCE" "$rustup_init"
  observed_sha=$(sha256sum "$rustup_init" | awk '{print $1}')
  [[ $observed_sha == "$RUSTUP_INIT_SHA256" ]] ||
    fail "rustup-init digest mismatch: expected $RUSTUP_INIT_SHA256, got $observed_sha"
  chmod 0755 "$rustup_init"
  # Install rustup for the unprivileged runner user only: no default
  # toolchain, minimal profile, no shell profile mutation. The workflow pins
  # and verifies the exact toolchain separately before installing it.
  runuser --user "$RUNNER_USER" -- env \
    HOME="$RUNNER_HOME" \
    CARGO_HOME="$RUNNER_HOME/.cargo" \
    RUSTUP_HOME="$RUNNER_HOME/.rustup" \
    "$rustup_init" \
      --yes \
      --no-modify-path \
      --default-toolchain none \
      --profile minimal
  [[ -x "$RUNNER_HOME/.cargo/bin/rustup" ]] ||
    fail "rustup was not installed for $RUNNER_USER"
  runuser --user "$RUNNER_USER" -- env \
    HOME="$RUNNER_HOME" \
    CARGO_HOME="$RUNNER_HOME/.cargo" \
    RUSTUP_HOME="$RUNNER_HOME/.rustup" \
    "$RUNNER_HOME/.cargo/bin/rustup" --version >/dev/null
  rm -f -- "$rustup_init"
}

runner_service_unit() {
  printf 'actions.runner.sabrang-mdp-ratahq.%s.service' "$RUNNER_NAME"
}

configure_runner() {
  runuser --user "$RUNNER_USER" -- env \
    RUNNER_ALLOW_RUNASROOT=0 \
    "$RUNNER_ROOT/config.sh" \
      --unattended \
      --url "$RUNNER_URL" \
      --token "$RUNNER_TOKEN" \
      --name "$RUNNER_NAME" \
      --labels "$RUNNER_LABELS" \
      --work _work \
      --ephemeral \
      --disableupdate
  unset RUNNER_TOKEN
  chmod 0750 "$RUNNER_ROOT"
  chown -R "$RUNNER_USER:$RUNNER_USER" "$RUNNER_ROOT"
  cd "$RUNNER_ROOT"
  ./svc.sh install "$RUNNER_USER"
  local service_unit
  service_unit=$(runner_service_unit)
  install -d -m 0755 "/etc/systemd/system/${service_unit}.d"
  cat > "/etc/systemd/system/${service_unit}.d/10-ephemeral-hardening.conf" <<SYSTEMD
[Service]
Environment=HOME=$RUNNER_HOME
Environment=CARGO_HOME=$RUNNER_HOME/.cargo
Environment="PATH=$RUNNER_HOME/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
NoNewPrivileges=true
# No PrivateTmp: verification bind-mounts /tmp workspaces into tool
# containers, and the daemon cannot see a private /tmp. Disposal is the
# per-run cleanup, not tmp namespacing.
ProtectSystem=full
UMask=0077
SYSTEMD
  systemctl daemon-reload
  ./svc.sh start
  ./svc.sh status
}

# DRYRUN=1 proves seeding works with no network and without registering:
# refuse any route, refuse a reachable probe, seed and install from the cache
# only, then remove everything created.
dryrun_prove_no_network() {
  local routes
  routes=$(ip route 2>/dev/null | wc -l)
  [[ $routes -eq 0 ]] || fail "dry run must run under unshare --net, but $routes routes exist"
  if curl --silent --max-time 3 https://github.com >/dev/null 2>&1; then
    fail 'network is reachable inside the dry run'
  fi
  printf 'RATAHQ_EPHEMERAL_DRYRUN_NETWORK_OK routes=0 probe=unreachable\n'
}

dryrun_verify_seeded() {
  [[ -x $RUNNER_ROOT/bin/Runner.Listener ]] || fail 'seeded runner root is missing bin/Runner.Listener'
  [[ -x $RUNNER_HOME/.cargo/bin/rustup ]] || fail 'rustup was not installed for the dry-run user'
  local components
  components=$(find "$RUNNER_HOME/.rustup/downloads" -type f | wc -l)
  [[ $components -eq 5 ]] || fail "Rust component seed count != 5 (got $components)"
  printf 'RATAHQ_EPHEMERAL_DRYRUN_SEEDED root_bytes=%s home_bytes=%s components=%s\n' \
    "$(du -sb "$RUNNER_ROOT" | cut -f1)" "$(du -sb "$RUNNER_HOME" | cut -f1)" "$components"
}

dryrun_cleanup() {
  local rc=$?
  cleanup_staging
  rm -rf -- "$RUNNER_ROOT"
  if id "$RUNNER_USER" >/dev/null 2>&1; then
    pkill -u "$RUNNER_USER" >/dev/null 2>&1 || true
    userdel --remove "$RUNNER_USER" >/dev/null 2>&1 || true
  fi
  if [[ -e $RUNNER_ROOT || -e $RUNNER_HOME ]] || id "$RUNNER_USER" >/dev/null 2>&1; then
    printf 'RATAHQ_EPHEMERAL_DRYRUN_CLEANUP_INCOMPLETE root=%s home=%s\n' "$RUNNER_ROOT" "$RUNNER_HOME" >&2
    exit 1
  fi
  # Capture before grep: a pipe into grep -q races SIGPIPE under pipefail.
  if grep -q "$RUNNER_NAME" <<< "$(systemctl list-unit-files --type=service --no-legend)"; then
    printf 'RATAHQ_EPHEMERAL_DRYRUN_CLEANUP_INCOMPLETE unit remains\n' >&2
    exit 1
  fi
  printf 'RATAHQ_EPHEMERAL_DRYRUN_CLEANUP_OK root_absent=1 home_absent=1 user_absent=1 unit_absent=1\n'
  exit "$rc"
}

main() {
  trap cleanup_exit EXIT
  require_inputs
  require_root
  require_preinstall_commands
  require_ubuntu
  # A dry run lives in an unshared network namespace with no addresses at
  # all, so the overlap check cannot run there; the dry-run branch proves
  # zero routes and an unreachable probe instead.
  if [[ $DRYRUN != 1 ]]; then
    refuse_application_network
  fi
  shared_host_preflight

  local before after
  before=$(protected_identity)

  if [[ $DRYRUN == 1 ]]; then
    trap dryrun_cleanup EXIT
    dryrun_prove_no_network
    create_runner_user
    resolve_rustup_init
    seed_runner_from_cache
    install_rustup
    dryrun_verify_seeded
    printf 'RATAHQ_EPHEMERAL_DRYRUN_OK hits=%s root=%s home=%s registration_attempted=0\n' \
      "$HOT_CACHE_HITS" "$RUNNER_ROOT" "$RUNNER_HOME"
    return 0
  fi

  create_runner_user
  resolve_rustup_init
  seed_runner_from_cache
  install_rustup
  configure_runner
  after=$(protected_identity)
  [[ $before == "$after" ]] || fail 'protected runner identity changed'
  printf 'RATAHQ_EPHEMERAL_RUNNER_OK name=%s root=%s home=%s hot_cache_hits=%s\n' \
    "$RUNNER_NAME" "$RUNNER_ROOT" "$RUNNER_HOME" "$HOT_CACHE_HITS"
}

main "$@"
