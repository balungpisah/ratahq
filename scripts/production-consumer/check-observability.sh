#!/usr/bin/env bash
# Observability and time-health gate for Production Consumer Path v1.
#
# Proves, with executable evidence rather than prose, that the binary emits the telemetry the
# runbook tells operators to monitor: structured request logs bounded to a closed field set, a
# Prometheus exposition whose labels come only from route templates and the closed problem
# vocabulary, readiness gauges per component, a wall-clock step monitor that withdraws readiness
# and exits nonzero, and alert rules that reference only exported metric names.
set -Eeuo pipefail

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/../.." && pwd)
API_SRC="$REPO_ROOT/engine/ratahq-api/src"
ALERTS="$REPO_ROOT/deploy/observability/alerts.yaml"
SCRAPE="$REPO_ROOT/deploy/observability/prometheus.yaml.example"
RUNBOOK="$REPO_ROOT/operations/production-consumer-v1.md"
CADDYFILE="$REPO_ROOT/deploy/development/Caddyfile"

fail() {
    printf 'PRODUCTION_CONSUMER_OBSERVABILITY_REFUSED: %s\n' "$*" >&2
    exit 1
}

require_text() {
    local file=$1 pattern=$2 label=$3
    rg -q -- "$pattern" "$file" || fail "$label"
}

[ -f "$API_SRC/telemetry.rs" ] || fail 'telemetry module missing'
[ -f "$ALERTS" ] || fail 'alert rules missing'
[ -f "$SCRAPE" ] || fail 'scrape example missing'

# 1. The consumer router is observed outermost, so recorded status/code equal what callers saw.
python3 - "$API_SRC/consumer.rs" <<'PY' || exit 1
import pathlib, sys
source = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
harden = source.find("security::harden_consumer_response")
observe = source.find("telemetry::observe_request")
if -1 in (harden, observe) or observe < harden:
    raise SystemExit("PRODUCTION_CONSUMER_OBSERVABILITY_REFUSED: request observation is not the outermost consumer layer")
PY

# 2. Metric labels are closed: unregistered problem codes collapse, and no path value is a label.
require_text "$API_SRC/telemetry.rs" 'consumer_problem_status\(code\)\.is_some\(\)' 'problem-code label is not bounded to the closed vocabulary'
require_text "$API_SRC/telemetry.rs" 'MatchedPath' 'route label does not come from the matched template'
if rg -q 'request\.uri\(\)|\.headers\(\)\.get\(header::AUTHORIZATION\)|"Idempotency-Key"' "$API_SRC/telemetry.rs"; then
    fail 'telemetry reads a request URI or credential-bearing header'
fi

# 3. Readiness gauges exist for every component and the process exposes them.
for component in accepting database service clock; do
    require_text "$API_SRC/telemetry.rs" "\"$component\"" "readiness component $component missing"
done
require_text "$API_SRC/main.rs" '"/metrics"' 'metrics route is not served by the process'
require_text "$API_SRC/main.rs" 'StopReason::ClockStepped' 'clock step does not stop the process'
require_text "$API_SRC/main.rs" 'wall clock stepped beyond tolerance; restart required' 'clock step does not exit nonzero for supervisor restart'
require_text "$API_SRC/main.rs" 'readiness\.clock_healthy\.load' 'readiness ignores clock health'

# 4. Every metric an alert rule references is one the binary exports.
python3 - "$ALERTS" "$API_SRC/telemetry.rs" <<'PY' || exit 1
import pathlib, re, sys
alerts = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
telemetry = pathlib.Path(sys.argv[2]).read_text(encoding="utf-8")
exported = set(re.findall(r"\b(ratahq_[a-z_]+)", telemetry))
exported |= {name + suffix for name in exported for suffix in ("_bucket", "_sum", "_count")}
referenced = set(re.findall(r"\b(ratahq_[a-z_]+)", alerts))
# The contextual probe series are deliberately external: a synthetic prober exports them
# (scripts/development/contextual-abstention-probe.sh), the binary never does.
referenced = {name for name in referenced if not name.startswith("ratahq_contextual_probe_")}
missing = sorted(referenced - exported)
if missing:
    raise SystemExit(f"PRODUCTION_CONSUMER_OBSERVABILITY_REFUSED: alert rules reference unexported metrics: {missing}")
if len(re.findall(r"^\s+- alert: ", alerts, re.M)) < 10:
    raise SystemExit("PRODUCTION_CONSUMER_OBSERVABILITY_REFUSED: fewer than ten alert rules")
for required in ("accepting", "database", "service", "clock", "ratahq_clock_steps_total", "idempotency-conflict", "invalid-client", "payload-too-large", "dependency-unavailable"):
    if required not in alerts:
        raise SystemExit(f"PRODUCTION_CONSUMER_OBSERVABILITY_REFUSED: alert rules do not cover {required}")
PY

# 5. Alert rules parse when a promtool is reachable; otherwise the structural check above stands.
if command -v promtool >/dev/null 2>&1; then
    promtool check rules "$ALERTS" >/dev/null || fail 'promtool rejected the alert rules'
fi

# 6. The edge never forwards metrics, and the runbook names the exported signals.
if rg -q 'metrics' "$CADDYFILE"; then
    fail 'development edge forwards the metrics path'
fi
require_text "$RUNBOOK" 'GET /metrics' 'runbook does not describe the metrics endpoint'
require_text "$RUNBOOK" 'ratahq_http_problems_total' 'runbook does not name the refusal counter'
require_text "$RUNBOOK" 'ratahq_readiness' 'runbook does not name the readiness gauge'
require_text "$RUNBOOK" 'clock-stepped' 'runbook does not describe the clock step event'
require_text "$RUNBOOK" 'deploy/observability/alerts.yaml' 'runbook does not reference the alert rules'

# 7. Mutation controls: the gate must notice the guarantees it claims.
tmp_dir=$(mktemp -d)
trap 'rm -rf -- "$tmp_dir"' EXIT
sed 's/consumer_problem_status(code).is_some()/true/' "$API_SRC/telemetry.rs" >"$tmp_dir/unbounded.rs"
if rg -q 'consumer_problem_status\(code\)\.is_some\(\)' "$tmp_dir/unbounded.rs"; then
    fail 'label-bound mutation self-test is invalid'
fi
sed 's/ratahq_readiness/ratahq_readiness_renamed/' "$ALERTS" >"$tmp_dir/renamed.yaml"
python3 - "$tmp_dir/renamed.yaml" "$API_SRC/telemetry.rs" <<'PY' && fail 'unexported-metric mutation control did not fail'
import pathlib, re, sys
alerts = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
telemetry = pathlib.Path(sys.argv[2]).read_text(encoding="utf-8")
exported = set(re.findall(r"\b(ratahq_[a-z_]+)", telemetry))
referenced = {name for name in re.findall(r"\b(ratahq_[a-z_]+)", alerts) if not name.startswith("ratahq_contextual_probe_")}
raise SystemExit(0 if referenced <= exported else 1)
PY

# 8. Executable evidence: the telemetry, clock and client-refusal units pass exactly.
"$SCRIPT_DIR/run-named-test.sh" ratahq-api lib \
    telemetry::tests::middleware_labels_by_route_template_not_path_value >/dev/null
"$SCRIPT_DIR/run-named-test.sh" ratahq-api lib \
    telemetry::tests::unregistered_problem_codes_collapse_to_one_label >/dev/null
"$SCRIPT_DIR/run-named-test.sh" ratahq-api bin ratahq-api \
    tests::clock_step_stops_the_process_before_server_completion >/dev/null
"$SCRIPT_DIR/run-named-test.sh" ratahq-api bin ratahq-api \
    tests::clock_monitor_rebaselines_and_ignores_slew >/dev/null
"$SCRIPT_DIR/run-named-test.sh" ratahq-consumer-client lib \
    tests::local_input_refusals_name_the_input_not_the_credential >/dev/null

printf 'PRODUCTION_CONSUMER_OBSERVABILITY_OK\n'
