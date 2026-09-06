#!/bin/sh
# Clean-environment developer bootstrap for RataHQ.
#
# This script CHECKS an environment and GUIDES the operator; it never installs,
# upgrades, or mutates anything. Everything it needs is derived from files that
# are versioned in this repository (the two `rust-toolchain.toml` pins and
# `scripts/requirements.txt`), so a clean machine and a warm machine are held
# to the same declared contract.
#
# Exit status:
#   0  every required tool is present at the declared version -> prints BOOTSTRAP_OK
#   1  at least one required tool is missing or mismatched (each one is reported)
#
# Docker is optional and warn-only here. Phase 4/5 workspace verification uses
# a disposable PostgreSQL harness and fails closed if Docker is absent.
#
# Evidence: readiness-evidence/clean-environment-developer-setup/evidence.json
# Gate:     scripts/readiness/clean_environment_setup.sh
set -eu

BOOTSTRAP_VERSION=2

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
engine_pin="$repository_root/engine/rust-toolchain.toml"
oracle_pin="$repository_root/experiments/standing-propagation-oracle/rust-toolchain.toml"

missing=0

report_missing() {
    # report_missing <what> <how-to-install>
    printf 'MISSING: %s\n' "$1" >&2
    printf '  install: %s\n' "$2" >&2
    missing=$((missing + 1))
}

report_warning() {
    printf 'WARNING: %s\n' "$1" >&2
    printf '  install: %s\n' "$2" >&2
}

read_pinned_channel() {
    # Extract the `channel = "..."` value from a rust-toolchain.toml.
    sed -n 's/^[[:space:]]*channel[[:space:]]*=[[:space:]]*"\([^"]*\)".*$/\1/p' "$1" | head -n 1
}

printf 'RataHQ developer bootstrap check (version %s)\n' "$BOOTSTRAP_VERSION"
printf 'repository: %s\n' "$repository_root"

# ---------------------------------------------------------------- versioned pins
for pin in "$engine_pin" "$oracle_pin"; do
    if [ ! -f "$pin" ]; then
        printf 'MISSING: pinned toolchain file %s\n' "$pin" >&2
        printf '  install: restore the file from version control (git checkout -- %s)\n' "$pin" >&2
        missing=$((missing + 1))
    fi
done
if [ "$missing" -ne 0 ]; then
    printf 'BOOTSTRAP_INCOMPLETE: %s required item(s) missing\n' "$missing" >&2
    exit 1
fi

engine_channel=$(read_pinned_channel "$engine_pin")
oracle_channel=$(read_pinned_channel "$oracle_pin")

if [ -z "$engine_channel" ]; then
    printf 'MISSING: no channel declared in %s\n' "$engine_pin" >&2
    exit 1
fi
if [ "$engine_channel" != "$oracle_channel" ]; then
    printf 'MISMATCH: cargo roots pin different toolchains (engine=%s oracle=%s)\n' \
        "$engine_channel" "$oracle_channel" >&2
    printf '  repair: make both rust-toolchain.toml files declare the same channel\n' >&2
    exit 1
fi
printf 'pinned rust toolchain: %s\n' "$engine_channel"

# ---------------------------------------------------------------------- required
if command -v git >/dev/null 2>&1; then
    printf 'ok  git: %s\n' "$(git --version)"
else
    report_missing 'git' 'xcode-select --install  (macOS)  |  apt-get install git  (Debian/Ubuntu)'
fi

if command -v python3 >/dev/null 2>&1; then
    printf 'ok  python3: %s\n' "$(python3 --version 2>&1)"
    if ! python3 "$repository_root/scripts/check_python_dependencies.py" --installed; then
        missing=$((missing + 1))
    fi
else
    report_missing 'python3 (gate scripts plus scripts/requirements.txt)' \
        'brew install python3  (macOS)  |  apt-get install python3  (Debian/Ubuntu)'
fi

if command -v rustup >/dev/null 2>&1; then
    printf 'ok  rustup: %s\n' "$(rustup --version 2>/dev/null | head -n 1)"

    # Toolchain presence is checked against the local rustup inventory so that a
    # correctly provisioned machine never reaches the network.
    if rustup toolchain list | cut -d' ' -f1 | grep -qE "^${engine_channel}(-|$)"; then
        printf 'ok  rust toolchain %s installed\n' "$engine_channel"

        # `component:cargo-subcommand` — rustfmt is driven by `cargo fmt`.
        for pair in rustfmt:fmt clippy:clippy; do
            component=${pair%%:*}
            subcommand=${pair#*:}
            if version=$(rustup run "$engine_channel" cargo "$subcommand" --version 2>/dev/null); then
                printf 'ok  component %s: %s\n' "$component" "$(printf '%s' "$version" | head -n 1)"
            else
                report_missing "rust component ${component} for toolchain ${engine_channel}" \
                    "rustup component add ${component} --toolchain ${engine_channel}"
            fi
        done
    else
        report_missing "rust toolchain ${engine_channel}" \
            "rustup toolchain install ${engine_channel} --profile minimal --component rustfmt --component clippy"
    fi
else
    report_missing 'rustup (required: the toolchain pin is enforced through rustup)' \
        "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
fi

# ---------------------------------------------------------------------- optional
if command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; then
    printf 'ok  docker: %s (database-gated suites can run)\n' \
        "$(docker --version 2>/dev/null | head -n 1)"
else
    report_warning \
        'docker is unavailable — database-gated suites will SKIP, not fail (optional)' \
        'https://docs.docker.com/get-docker/  (then start the daemon)'
fi

# ------------------------------------------------------------------------ result
if [ "$missing" -ne 0 ]; then
    printf 'BOOTSTRAP_INCOMPLETE: %s required item(s) missing\n' "$missing" >&2
    exit 1
fi

printf 'BOOTSTRAP_OK\n'
