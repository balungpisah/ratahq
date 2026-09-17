#!/usr/bin/env bash
# Seed one fresh RataHQ runner directory and one fresh RUSTUP_HOME from the
# root-owned hot immutable tool cache (/var/cache/sabrang-ci/ratahq).
#
# Nothing here is shared writable state: every input is a verified snapshot
# (owner, mode, symlinks, manifest, digest and owning repository are checked
# fail-closed by the tool cache program) and every output is a private copy
# owned by the runner user. The cache itself is never written by a runner.
#
# Usage (root):
#   operations/ci/seed-runner-hot-cache.sh \
#     --runner-dir /opt/ephemeral-N --rustup-home /home/<user>/.rustup \
#     --owner <runner-user> [--strict] [--dry-run]
#
# --dry-run resolves and verifies the cache and prints what would be seeded
# without writing anything outside a private temporary directory.
set -Eeuo pipefail
umask 077

readonly SCRIPT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
readonly SABRANG_CI_CACHE_ROOT=${SABRANG_CI_CACHE_ROOT:-/var/cache/sabrang-ci}
readonly SABRANG_CI_TOOL_CACHE=${SABRANG_CI_TOOL_CACHE:-/usr/local/sbin/sabrang-ci-tool-cache}
readonly SABRANG_CI_HOT_CACHE_PINS=${SABRANG_CI_HOT_CACHE_PINS:-$SCRIPT_DIR/hot-cache-pins.json}
readonly PROTECTED_RAKAN_ROOT=/opt/actions-runner-rakan

runner_dir=
rustup_home=
owner=
strict=
dry_run=
tool_cache_args=()

fail() {
  printf 'RATAHQ_HOT_CACHE_SEED_REFUSED: %s\n' "$*" >&2
  exit 1
}

while [[ $# -gt 0 ]]; do
  case $1 in
    --runner-dir) runner_dir=${2:?}; shift 2 ;;
    --rustup-home) rustup_home=${2:?}; shift 2 ;;
    --owner) owner=${2:?}; shift 2 ;;
    --strict) strict=--strict; shift ;;
    --dry-run) dry_run=1; shift ;;
    --expect-uid) tool_cache_args+=(--expect-uid "${2:?}"); shift 2 ;;
    *) fail "unknown argument: $1" ;;
  esac
done

[[ -n $runner_dir || -n $rustup_home ]] || fail 'pass --runner-dir and/or --rustup-home'
[[ -n $owner ]] || fail '--owner is required'
[[ $owner =~ ^[a-z_][a-z0-9_-]*$ ]] || fail 'owner must be a local account name'
id "$owner" >/dev/null 2>&1 || fail "owner account does not exist: $owner"
[[ $owner != root ]] || fail 'runner state must not be owned by root'
owner_group=$(id -gn "$owner")
[[ -f $SABRANG_CI_TOOL_CACHE && ! -L $SABRANG_CI_TOOL_CACHE ]] ||
  fail "tool cache program is absent or a symlink: $SABRANG_CI_TOOL_CACHE"
[[ -f $SABRANG_CI_HOT_CACHE_PINS && ! -L $SABRANG_CI_HOT_CACHE_PINS ]] ||
  fail "pins are absent or a symlink: $SABRANG_CI_HOT_CACHE_PINS"
for path in "$runner_dir" "$rustup_home"; do
  [[ -z $path ]] && continue
  [[ $path == /* ]] || fail "path must be absolute: $path"
  case $path in
    "$PROTECTED_RAKAN_ROOT"|"$PROTECTED_RAKAN_ROOT"/*|/home/rakan-ci|/home/rakan-ci/*|"$SABRANG_CI_CACHE_ROOT"|"$SABRANG_CI_CACHE_ROOT"/*)
      fail "refusing to seed into a protected path: $path" ;;
  esac
done

# Resolve every pinned entry. A present-but-invalid entry refuses; an absent
# one is a miss (cold) unless --strict.
resolved=$(python3 "$SABRANG_CI_TOOL_CACHE" --root "$SABRANG_CI_CACHE_ROOT" "${tool_cache_args[@]}" \
  resolve --repo ratahq --pins "$SABRANG_CI_HOT_CACHE_PINS" $strict) ||
  fail 'hot cache resolution failed closed; inspect TOOL_CACHE_REFUSED above'
RATAHQ_RUNNER_ARCHIVE_SOURCE=
RATAHQ_RUST_TOOLCHAIN_CACHE_SOURCE=
while IFS= read -r line; do
  case $line in
    '# '*) printf 'RATAHQ_HOT_CACHE %s\n' "${line#\# }" ;;
    'export RATAHQ_'[A-Z_]*) eval "$line" ;;
    *) fail "unexpected resolver output: $line" ;;
  esac
done <<< "$resolved"

if [[ -n $dry_run ]]; then
  scratch=$(mktemp -d "${TMPDIR:-/var/tmp}/ratahq-hot-cache-dryrun.XXXXXX")
  trap 'rm -rf -- "$scratch"' EXIT
  [[ -n $runner_dir ]] && runner_dir="$scratch/runner"
  [[ -n $rustup_home ]] && rustup_home="$scratch/rustup"
fi

seeded=0
if [[ -n $runner_dir ]]; then
  [[ -n $RATAHQ_RUNNER_ARCHIVE_SOURCE ]] || fail 'runner archive is not in the hot cache (cold); download and import it first'
  if [[ -e $runner_dir/bin/Runner.Listener || -e $runner_dir/.runner ]]; then
    fail "runner dir already carries a runner; refuse to overwrite: $runner_dir"
  fi
  install -d -o "$owner" -g "$owner_group" -m 0750 "$runner_dir"
  tar -xzf "$RATAHQ_RUNNER_ARCHIVE_SOURCE" -C "$runner_dir"
  chown -R "$owner:$owner_group" "$runner_dir"
  [[ -x $runner_dir/bin/Runner.Listener ]] || fail 'runner extraction did not produce bin/Runner.Listener'
  printf 'RATAHQ_HOT_CACHE_RUNNER_SEEDED dir=%s\n' "$runner_dir"
  seeded=$((seeded + 1))
fi

if [[ -n $rustup_home ]]; then
  [[ -n $RATAHQ_RUST_TOOLCHAIN_CACHE_SOURCE ]] || fail 'Rust component archives are not in the hot cache (cold); download and import them first'
  install -d -o "$owner" -g "$owner_group" -m 0700 "$rustup_home" "$rustup_home/downloads"
  count=0
  for source in "$RATAHQ_RUST_TOOLCHAIN_CACHE_SOURCE"/*; do
    [[ -f $source && ! -L $source ]] || fail "component cache entry is not a regular file: $source"
    digest=$(basename -- "$source")
    [[ $digest =~ ^[0-9a-f]{64}$ ]] || fail "component cache entry is not digest-named: $digest"
    printf '%s  %s\n' "$digest" "$source" | sha256sum -c - >/dev/null ||
      fail "component digest mismatch: $digest"
    install -o "$owner" -g "$owner_group" -m 0600 "$source" "$rustup_home/downloads/$digest"
    count=$((count + 1))
  done
  [[ $count -gt 0 ]] || fail 'no Rust component archives were seeded'
  printf 'RATAHQ_HOT_CACHE_RUST_SEEDED home=%s components=%s\n' "$rustup_home" "$count"
  seeded=$((seeded + 1))
fi

printf 'RATAHQ_HOT_CACHE_SEED_OK targets=%s dry_run=%s\n' "$seeded" "${dry_run:-0}"
