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

# The disposable databases run the exact image the deployment runs; Compose owns the pin.
deployed_postgres_image() {
    local images
    images=$(sed -n 's/^ *image: \(postgres:[^ ]*@sha256:[0-9a-f]\{64\}\)$/\1/p' \
        "$REPO_ROOT/deploy/development/compose.yaml" | sort -u)
    [ "$(printf '%s\n' "$images" | grep -c .)" -eq 1 ] \
        || fail 'the development Compose file must pin exactly one PostgreSQL image by digest'
    printf '%s\n' "$images"
}
