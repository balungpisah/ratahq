#!/usr/bin/env bash
# T07: Compose config must render the complete stack without operator secrets.
# Runtime interpolation still refuses missing required passwords/domain, and the
# default shell mount is a tracked nonsecret fixture that Credential::load rejects.
set -Eeuo pipefail

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
COMPOSE="$ROOT/deploy/development/compose.yaml"
FIXTURE="$ROOT/deploy/development/fixtures/shell-credential.compose-config.json"

fail() {
    printf 'DEVELOPMENT_COMPOSE_CONFIG_REFUSED: %s\n' "$*" >&2
    exit 1
}

[ -s "$COMPOSE" ] || fail "missing $COMPOSE"
[ -s "$FIXTURE" ] || fail "missing compose-config shell fixture"

python3 - "$FIXTURE" <<'PY' || fail "compose-config fixture is a usable credential"
import json, sys
path = sys.argv[1]
value = json.loads(open(path, encoding="utf-8").read())
if value.get("not_a_credential") is not True:
    raise SystemExit("fixture is not marked not_a_credential")
if {"client_id", "key_id", "seed"} <= set(value):
    raise SystemExit("fixture looks like a workload credential")
if "seed" in value:
    raise SystemExit("fixture must not contain a seed")
PY

command -v docker >/dev/null 2>&1 || fail "docker is required"
docker info >/dev/null 2>&1 || fail "docker daemon is required"
docker compose version >/dev/null 2>&1 || fail "docker compose is required"

# Same three dummy variables as scripts/production-admission/check-engineering.sh,
# with operator/shell secrets cleared so a populated workstation cannot mask T07.
admission_config() {
    env -u RATAHQ_SHELL_CREDENTIAL \
        -u RATAHQ_SHELL_OPERATOR_TOKEN_FILE \
        -u RATAHQ_SHELL_MANAGEMENT_BASE_URL \
        -u RATAHQ_SHELL_OPERATOR_TOKEN \
        -u ALERTMANAGER_CONFIG \
        RATAHQ_MIGRATION_PASSWORD=compose-validation-only \
        RATAHQ_RUNTIME_PASSWORD=compose-validation-only \
        DEVELOPMENT_DOMAIN=validation.invalid \
        docker compose -f "$COMPOSE" "$@"
}

# Fresh-checkout interpolation: ignore a workstation .env so required-variable
# diagnostics and the fixture default are what a clean tree would see.
fresh_config() {
    env -u RATAHQ_SHELL_CREDENTIAL \
        -u RATAHQ_SHELL_OPERATOR_TOKEN_FILE \
        -u RATAHQ_SHELL_MANAGEMENT_BASE_URL \
        -u RATAHQ_SHELL_OPERATOR_TOKEN \
        -u ALERTMANAGER_CONFIG \
        RATAHQ_MIGRATION_PASSWORD=compose-validation-only \
        RATAHQ_RUNTIME_PASSWORD=compose-validation-only \
        DEVELOPMENT_DOMAIN=validation.invalid \
        docker compose --env-file /dev/null -f "$COMPOSE" "$@"
}

admission_config config --quiet || fail "docker compose config --quiet failed without operator secrets"
fresh_config config --quiet || fail "fresh-checkout docker compose config --quiet failed without a .env file"

rendered=$(admission_config config) || fail "docker compose config failed without operator secrets"
printf '%s\n' "$rendered" | rg -q 'shell-credential\.compose-config\.json' \
    || fail "rendered compose does not mount the nonsecret shell fixture"
printf '%s\n' "$rendered" | rg -q 'invalid spec: :/run/secrets/ratahq-shell' \
    && fail "rendered compose still has an empty shell credential volume"
printf '%s\n' "$rendered" | rg -q '^[[:space:]]+target: shell$' \
    || fail "shell service does not build Dockerfile target shell"
if printf '%s\n' "$rendered" | rg -q 'RATAHQ_SHELL_MANAGEMENT_BASE_URL|RATAHQ_SHELL_OPERATOR_TOKEN'; then
    fail "rendered compose enables the operator role on the public shell service"
fi

# Explicit empty credential must still interpolate the fixture (Compose :- default).
empty_rendered=$(
    env -u RATAHQ_SHELL_OPERATOR_TOKEN_FILE \
        -u RATAHQ_SHELL_MANAGEMENT_BASE_URL \
        RATAHQ_SHELL_CREDENTIAL= \
        RATAHQ_MIGRATION_PASSWORD=compose-validation-only \
        RATAHQ_RUNTIME_PASSWORD=compose-validation-only \
        DEVELOPMENT_DOMAIN=validation.invalid \
        docker compose --env-file /dev/null -f "$COMPOSE" config
) || fail "docker compose config failed with empty RATAHQ_SHELL_CREDENTIAL"
printf '%s\n' "$empty_rendered" | rg -q 'shell-credential\.compose-config\.json' \
    || fail "empty RATAHQ_SHELL_CREDENTIAL did not fall back to the fixture"

err=$(mktemp)
trap 'rm -f -- "$err"' EXIT

# Required variables must fail closed with an actionable diagnostic, not an empty mount.
if env -u RATAHQ_MIGRATION_PASSWORD \
    -u RATAHQ_SHELL_CREDENTIAL \
    RATAHQ_RUNTIME_PASSWORD=compose-validation-only \
    DEVELOPMENT_DOMAIN=validation.invalid \
    docker compose --env-file /dev/null -f "$COMPOSE" config --quiet >/dev/null 2>"$err"; then
    fail "compose config succeeded without RATAHQ_MIGRATION_PASSWORD"
fi
if ! rg -q 'RATAHQ_MIGRATION_PASSWORD' "$err"; then
    cat "$err" >&2
    fail "missing migration password did not name RATAHQ_MIGRATION_PASSWORD"
fi

if env -u DEVELOPMENT_DOMAIN \
    -u RATAHQ_SHELL_CREDENTIAL \
    RATAHQ_MIGRATION_PASSWORD=compose-validation-only \
    RATAHQ_RUNTIME_PASSWORD=compose-validation-only \
    docker compose --env-file /dev/null -f "$COMPOSE" config --quiet >/dev/null 2>"$err"; then
    fail "compose config succeeded without DEVELOPMENT_DOMAIN"
fi
if ! rg -q 'DEVELOPMENT_DOMAIN' "$err"; then
    cat "$err" >&2
    fail "missing domain did not name DEVELOPMENT_DOMAIN"
fi

printf 'DEVELOPMENT_COMPOSE_CONFIG_OK\n'
