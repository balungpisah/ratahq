#!/usr/bin/env bash
set -Eeuo pipefail

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
COMPOSE="$ROOT/deploy/development/compose.yaml"
PROMETHEUS="$ROOT/deploy/observability/prometheus.yaml"
ALERTS="$ROOT/deploy/observability/alerts.yaml"
ALERTMANAGER="$ROOT/deploy/observability/alertmanager.yaml"

fail() {
  printf 'PRODUCTION_ADMISSION_ENGINEERING_REFUSED: %s\n' "$*" >&2
  exit 1
}

for file in "$COMPOSE" "$PROMETHEUS" "$ALERTS" "$ALERTMANAGER"; do
  [ -s "$file" ] || fail "missing or empty ${file#$ROOT/}"
done

rg -q 'prometheus:' "$COMPOSE" || fail 'Compose does not define Prometheus'
rg -q 'alertmanager:' "$COMPOSE" || fail 'Compose does not define Alertmanager'
rg -q 'prometheus.yaml:/etc/prometheus/prometheus.yaml:ro' "$COMPOSE" || fail 'Prometheus config is not mounted read-only'
rg -q 'alerts.yaml:/etc/prometheus/rules/alerts.yaml:ro' "$COMPOSE" || fail 'alert rules are not mounted read-only'
rg -q '\$\{ALERTMANAGER_CONFIG:-\.\./observability/alertmanager\.yaml\}:/etc/alertmanager/alertmanager\.yaml:ro' "$COMPOSE" || fail 'Alertmanager config is not mounted read-only with the repository receiver as default'
rg -q 'targets: \["alertmanager:9093"\]' "$PROMETHEUS" || fail 'Prometheus is not routed to Alertmanager'
rg -q 'targets: \["ratahq:8791"\]' "$PROMETHEUS" || fail 'Prometheus does not scrape RataHQ internally'
rg -q 'does not page a human' "$ALERTMANAGER" || fail 'development receiver limitation is missing'

if rg -n '^\s+ports:' "$COMPOSE" | tail -n +2 | rg -q .; then
  fail 'an internal service unexpectedly publishes host ports'
fi

if command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; then
  RATAHQ_MIGRATION_PASSWORD=compose-validation-only \
    RATAHQ_RUNTIME_PASSWORD=compose-validation-only \
    DEVELOPMENT_DOMAIN=validation.invalid \
    docker compose -f "$COMPOSE" config --quiet
  docker run --rm \
    -v "$PROMETHEUS:/etc/prometheus/prometheus.yaml:ro" \
    -v "$ALERTS:/etc/prometheus/rules/alerts.yaml:ro" \
    --entrypoint promtool prom/prometheus:v3.5.0 \
    check config /etc/prometheus/prometheus.yaml >/dev/null
  docker run --rm \
    -v "$ALERTMANAGER:/etc/alertmanager/alertmanager.yaml:ro" \
    --entrypoint amtool prom/alertmanager:v0.28.1 \
    check-config /etc/alertmanager/alertmanager.yaml >/dev/null
else
  fail 'Docker is required; configuration validation may not be silently skipped'
fi

printf 'PRODUCTION_ADMISSION_ENGINEERING_OK\n'
