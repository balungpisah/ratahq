#!/usr/bin/env bash
# Read-only probe: does a live deployment actually serve the current public consumer
# contract? check-edge-route-contract.py validates the committed Caddyfile offline, and
# check-real-edge-journey.sh builds a disposable chain from this checkout. Neither can see a
# deployed host, which is how the development host ran an image older than
# /api/v1/contribution/typed-claims without any gate noticing.
#
# Every probe is unauthenticated, so a served write route answers 401 and stores nothing.
# This script never sends a credential and never writes.
#
# It separates the three failures that all look like "404" from the outside:
#
#   SERVED      The API answered with its own problem contract and the status is not 404.
#               Unauthenticated writes answer 401 invalid-token; /token answers its own
#               refusal because it issues tokens rather than consuming a bearer. Either way
#               the route exists and the guard in front of it ran.
#   API_STALE   404 carrying a RataHQ problem body with a request_id. The request reached
#               the API and the API has no such route: the deployed image predates it.
#   EDGE_BLIND  404 with no RataHQ problem body. Caddy never forwarded it: the deployed
#               Caddyfile has drifted from deploy/development/Caddyfile.
#
# Usage:
#   scripts/development/check-deployed-contract.sh --self-test
#   scripts/development/check-deployed-contract.sh https://ratahq.internal
#   DEVELOPMENT_EDGE_CA=edge-root.crt scripts/development/check-deployed-contract.sh https://ratahq.internal
set -Eeuo pipefail

tmp_dir=$(mktemp -d)
trap 'rm -rf -- "$tmp_dir"' EXIT

# A RataHQ problem body is the proof the API answered. Caddy's catch-all is a bare
# `respond 404` with no body at all, so request_id is the discriminator.
is_ratahq_problem() {
    grep -q '"request_id"' "$tmp_dir/$1.body" 2>/dev/null
}

# --self-test exercises the discriminator on the three bodies a deployment actually returns,
# so the classifier stays checkable without a host. The fixtures are real captures from the
# disposable T02 chain, including the deployed-host shape recorded in
# audit/2026-09-07/remaining-work/evidence/host-capacity.json.
if [[ ${1-} == --self-test ]]; then
    printf '%s' '{"code":"invalid-token","detail":"the bearer token is not valid","request_id":"rqh-0000000000000005","status":401,"title":"Unauthorized","type":"https://ratahq.internal/problems/v1/invalid-token"}' >"$tmp_dir/served.body"
    printf '%s' '{"code":"not-found","detail":"route not found","request_id":"rqh-000000000000186a","status":404,"title":"Not Found","type":"https://ratahq.internal/problems/v1/not-found"}' >"$tmp_dir/stale.body"
    printf '%s' '' >"$tmp_dir/blind.body"
    is_ratahq_problem served || { printf 'SELF_TEST_FAILED: a served refusal must be recognised as a RataHQ problem\n' >&2; exit 1; }
    is_ratahq_problem stale || { printf 'SELF_TEST_FAILED: an API 404 must be recognised as a RataHQ problem\n' >&2; exit 1; }
    if is_ratahq_problem blind; then
        printf 'SELF_TEST_FAILED: a bare proxy 404 must not be recognised as a RataHQ problem\n' >&2
        exit 1
    fi
    printf 'SELF_TEST_OK\n'
    exit 0
fi

base_url=${1%/}
if [[ ! $base_url =~ ^https://[^/]+$ ]]; then
    printf 'DEPLOYED_CONTRACT_REFUSED: expected one HTTPS origin argument or --self-test\n' >&2
    exit 2
fi

# Same pinning convention as check-edge-policy.sh: the private edge is signed by Caddy's local
# CA. Pin it with DEVELOPMENT_EDGE_CA; never use --insecure. DEVELOPMENT_RESOLVE
# (host:port:address) reaches private names without editing /etc/hosts.
curl() {
    local args=()
    if [[ -n ${DEVELOPMENT_EDGE_CA:-} ]]; then
        args+=(--cacert "$DEVELOPMENT_EDGE_CA")
    fi
    if [[ -n ${DEVELOPMENT_RESOLVE:-} ]]; then
        args+=(--resolve "$DEVELOPMENT_RESOLVE")
    fi
    command curl ${args[@]+"${args[@]}"} "$@"
}

probe() {
    local name=$1 method=$2 path=$3
    local args=(--silent --show-error --output "$tmp_dir/$name.body"
                --dump-header "$tmp_dir/$name.headers" --write-out '%{http_code}'
                --request "$method")
    if [[ $method == POST ]]; then
        args+=(--header 'Content-Type: application/json' --data-binary '{}')
    fi
    curl "${args[@]}" "$base_url$path"
}

failed=0
classify() {
    local name=$1 method=$2 path=$3 status verdict
    status=$(probe "$name" "$method" "$path")
    case $status in
    404)
        if is_ratahq_problem "$name"; then
            verdict="API_STALE (reached the API; deployed image has no such route)"
        else
            verdict="EDGE_BLIND (Caddy did not forward it; deployed Caddyfile has drifted)"
        fi
        failed=1
        ;;
    2*)
        # No probe carries a credential, so a success here means the route is unguarded.
        verdict="UNEXPECTED $status (unauthenticated request was not refused)"
        failed=1
        ;;
    *)
        if is_ratahq_problem "$name"; then
            verdict="SERVED ($status)"
        else
            verdict="UNEXPECTED $status without the RataHQ problem contract"
            failed=1
        fi
        ;;
    esac
    printf '  %-6s %-48s %s\n' "$method" "$path" "$verdict"
}

printf 'deployed public consumer contract at %s\n' "$base_url"
classify token POST /api/v1/token
classify typed_claims POST /api/v1/contribution/typed-claims
classify lifecycle_events POST /api/v1/contribution/lifecycle-events
classify projection GET /api/v1/passport/subjects/example%3A%2F%2Fmember%2Fprobe/projection
classify dispute GET /api/v1/contribution/claims/example%3A%2F%2Fmember%2Fprobe%2Fevent%2F1/dispute-state

# Management must stay off the public edge. A 401 here would mean the route is reachable and
# only authentication stands in the way, which the edge policy forbids.
printf 'management routes must not be reachable\n'
management_status=$(probe management POST /api/v1/management/applications)
if [[ $management_status == 404 ]] && ! is_ratahq_problem management; then
    printf '  %-6s %-48s %s\n' POST /api/v1/management/applications 'DENIED at the edge'
else
    printf '  %-6s %-48s %s\n' POST /api/v1/management/applications \
        "EXPOSED (status $management_status) — the deployed Caddyfile must not proxy management"
    failed=1
fi

if [[ $failed -ne 0 ]]; then
    printf 'DEPLOYED_CONTRACT_REFUSED\n' >&2
    exit 1
fi
printf 'DEPLOYED_CONTRACT_OK\n'
