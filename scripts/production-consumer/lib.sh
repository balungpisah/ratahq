#!/usr/bin/env bash
# Sourced gate plumbing; callers set GATE_REFUSAL_PREFIX before calling fail.
# Resolve paths from this library, not the caller's working directory.
SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
# REPO_ROOT is consumed by the sourcing gates, not this library.
# shellcheck disable=SC2034
REPO_ROOT=$(CDPATH='' cd -- "$SCRIPT_DIR/../.." && pwd)

fail() {
    printf '%s: %s\n' "$GATE_REFUSAL_PREFIX" "$*" >&2
    exit 1
}
