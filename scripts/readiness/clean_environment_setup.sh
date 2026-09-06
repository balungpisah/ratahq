#!/bin/sh
# Reproducible gate for the production-readiness row
#   "Delivery / clean-environment developer setup".
#
# Row evidence: versioned bootstrap, pinned toolchain/dependencies, no hidden
# workstation state, clean build/test and secret-free setup.
#
# What this gate proves, in order:
#   1. scripts/requirements.txt is installed into this Python;
#   2. the versioned bootstrap check passes on this machine (BOOTSTRAP_OK),
#      including that every declared Python package is importable;
#   3. both cargo roots carry a rust-toolchain.toml, they pin the SAME channel,
#      and the toolchain cargo actually resolves to is that pinned channel;
#   4. both Cargo.lock files are up to date — `cargo metadata --locked` fails
#      when the lockfile does not already satisfy the manifests, so a stale or
#      absent lock cannot pass;
#   5. no repository gate script imports a third-party module that
#      scripts/requirements.txt does not declare.
#
# On success it prints CLEAN_ENVIRONMENT_OK. Any failure exits nonzero with a
# CLEAN_ENVIRONMENT_REFUSED line naming the specific defect.
#
# Evidence: readiness-evidence/clean-environment-developer-setup/evidence.json
set -eu

GATE_VERSION=2

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$repository_root"

engine_pin="$repository_root/engine/rust-toolchain.toml"
oracle_pin="$repository_root/experiments/standing-propagation-oracle/rust-toolchain.toml"

refuse() {
    printf 'CLEAN_ENVIRONMENT_REFUSED: %s\n' "$1" >&2
    exit 1
}

read_pinned_channel() {
    sed -n 's/^[[:space:]]*channel[[:space:]]*=[[:space:]]*"\([^"]*\)".*$/\1/p' "$1" | head -n 1
}

printf 'clean-environment developer setup gate (version %s)\n' "$GATE_VERSION"

# Scratch space lives outside the repository so the gate never dirties the tree.
work_dir=$(mktemp -d "${TMPDIR:-/tmp}/ratahq-clean-env.XXXXXX")
trap 'rm -rf -- "$work_dir"' EXIT HUP INT TERM

# ----------------------------------------- 1. declared Python packages installed
command -v python3 >/dev/null 2>&1 || refuse 'python3 is required to install scripts/requirements.txt'
if ! python3 -m pip install --disable-pip-version-check \
    -r "$repository_root/scripts/requirements.txt" >"$work_dir/pip.out" 2>&1; then
    if ! python3 -m pip install --disable-pip-version-check --user \
        -r "$repository_root/scripts/requirements.txt" >"$work_dir/pip.out" 2>&1; then
        cat "$work_dir/pip.out" >&2
        refuse 'python3 -m pip install -r scripts/requirements.txt failed'
    fi
fi
printf 'ok  python packages installed from scripts/requirements.txt\n'

# --------------------------------------------------- 2. versioned bootstrap runs
if ! sh "$repository_root/scripts/bootstrap-dev.sh" >"$work_dir/bootstrap.out" 2>&1; then
    cat "$work_dir/bootstrap.out" >&2
    refuse 'scripts/bootstrap-dev.sh did not succeed'
fi
if ! grep -Fxq 'BOOTSTRAP_OK' "$work_dir/bootstrap.out"; then
    cat "$work_dir/bootstrap.out" >&2
    refuse 'scripts/bootstrap-dev.sh did not print BOOTSTRAP_OK'
fi
printf 'ok  versioned bootstrap: BOOTSTRAP_OK\n'

# ------------------------------------------------------- 3. pinned toolchain wins
for pin in "$engine_pin" "$oracle_pin"; do
    [ -f "$pin" ] || refuse "missing pinned toolchain file: ${pin#$repository_root/}"
done

engine_channel=$(read_pinned_channel "$engine_pin")
oracle_channel=$(read_pinned_channel "$oracle_pin")
[ -n "$engine_channel" ] || refuse "engine/rust-toolchain.toml declares no channel"
[ "$engine_channel" = "$oracle_channel" ] ||
    refuse "cargo roots pin different channels (engine=$engine_channel oracle=$oracle_channel)"

for root in engine experiments/standing-propagation-oracle; do
    active=$(cd "$repository_root/$root" && rustup show active-toolchain | cut -d' ' -f1)
    case "$active" in
    "$engine_channel" | "$engine_channel"-*) ;;
    *) refuse "active toolchain in $root is '$active', pinned channel is '$engine_channel'" ;;
    esac
    resolved=$(cd "$repository_root/$root" && rustc --version | cut -d' ' -f2)
    [ "$resolved" = "$engine_channel" ] ||
        refuse "rustc in $root reports $resolved, pinned channel is $engine_channel"
    printf 'ok  %s: active toolchain %s (rustc %s)\n' "$root" "$active" "$resolved"
done

# ----------------------------------------------------------- 4. lockfiles current
# `cargo metadata --locked` exits nonzero when the lockfile would need to change
# to satisfy the manifests, and when Cargo.lock is absent entirely.
#
# `--offline` is deliberately NOT used: it would fail on a cold registry cache
# even with a perfectly current lockfile, which conflates "lock is stale" with
# "this machine has not fetched these crates yet". The gate therefore permits
# registry access here; `--locked` is what makes the check meaningful.
for root in engine experiments/standing-propagation-oracle; do
    [ -f "$repository_root/$root/Cargo.lock" ] || refuse "missing $root/Cargo.lock"
    if ! cargo metadata --locked --format-version 1 \
        --manifest-path "$repository_root/$root/Cargo.toml" >/dev/null 2>"$work_dir/lock.err"; then
        cat "$work_dir/lock.err" >&2
        refuse "$root/Cargo.lock is stale or incomplete (cargo metadata --locked failed)"
    fi
    printf 'ok  %s/Cargo.lock: satisfies manifests under --locked\n' "$root"
done

# ---------------------- 5. python imports match the versioned declaration
if ! python3 "$repository_root/scripts/check_python_dependencies.py" --imports \
    >"$work_dir/imports.out" 2>&1; then
    cat "$work_dir/imports.out" >&2
    refuse 'a repository script imports an undeclared Python module'
fi
cat "$work_dir/imports.out"

printf 'CLEAN_ENVIRONMENT_OK\n'
