#!/usr/bin/env bash
# Composable runner for Production Consumer Path v1 shell gates.
#
# Run named gates independently, or use `all` to run every required release script. Missing
# scripts are reported as PENDING and make the aggregate fail; the parent success sentinel is
# therefore unreachable until every leaf has supplied its executable gate.
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"

usage() {
    cat <<'EOF'
usage: scripts/production-consumer/run-scoped-gates.sh GATE [GATE ...]

GATE is one of:
  postgres  contract  public-contract  surface  config  packaging  runbook
  readiness  reviews  diff-hygiene  process  contract-audit  observability
  documented-examples  account-page  all
EOF
}

script_for_gate() {
    case "$1" in
        postgres) printf '%s\n' postgres-gate.sh ;;
        contract) printf '%s\n' check-contract.sh ;;
        public-contract) printf '%s\n' check-public-contract.sh ;;
        surface) printf '%s\n' check-surface.sh ;;
        config) printf '%s\n' check-config.sh ;;
        packaging) printf '%s\n' check-packaging.sh ;;
        runbook) printf '%s\n' check-runbook.sh ;;
        readiness) printf '%s\n' check-readiness.sh ;;
        reviews) printf '%s\n' check-reviews.sh ;;
        diff-hygiene) printf '%s\n' check-diff-hygiene.sh ;;
        process) printf '%s\n' process-journey.sh ;;
        contract-audit) printf '%s\n' audit-contract.sh ;;
        observability) printf '%s\n' check-observability.sh ;;
        documented-examples) printf '%s\n' check-documented-examples.sh ;;
        account-page) printf '%s\n' check-account-page.sh ;;
        *) return 1 ;;
    esac
}

if [ "$#" -eq 0 ]; then
    usage >&2
    exit 64
fi

selected=()
for requested in "$@"; do
    if [ "$requested" = all ]; then
        selected=(contract-audit postgres contract public-contract surface config packaging runbook readiness reviews diff-hygiene process observability documented-examples account-page)
        break
    fi
    script_for_gate "$requested" >/dev/null || {
        printf 'PRODUCTION_CONSUMER_SCOPED_GATES_REFUSED: unknown gate: %s\n' "$requested" >&2
        usage >&2
        exit 64
    }
    selected+=("$requested")
done

pending=0
for gate in "${selected[@]}"; do
    script_name=$(script_for_gate "$gate")
    script_path="$SCRIPT_DIR/$script_name"
    if [ ! -x "$script_path" ]; then
        printf 'PENDING %s: %s is not yet executable\n' "$gate" "$script_path" >&2
        pending=$((pending + 1))
        continue
    fi
    printf '== Production Consumer Path v1 gate: %s ==\n' "$gate"
    "$script_path"
done

if [ "$pending" -ne 0 ]; then
    printf 'PRODUCTION_CONSUMER_SCOPED_GATES_PENDING: %s selected gate(s) unavailable\n' \
        "$pending" >&2
    exit 2
fi

printf 'PRODUCTION_CONSUMER_SCOPED_GATES_OK (%s selected gates)\n' "${#selected[@]}"
