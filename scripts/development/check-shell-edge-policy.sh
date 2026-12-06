#!/usr/bin/env bash
# Live denial and typed-refusal probe against one HTTPS shell origin. The
# disposable real Caddy→API→shell journey that closes T02 is check-real-edge-journey.sh.
set -Eeuo pipefail

base_url=${1:-}
base_url=${base_url%/}
if [[ ! $base_url =~ ^https://[^/]+$ ]]; then
    printf 'SHELL_EDGE_POLICY_REFUSED: expected one HTTPS origin argument\n' >&2
    exit 2
fi

tmp_dir=$(mktemp -d)
trap 'rm -rf -- "$tmp_dir"' EXIT

# The shell edge is signed by Caddy's local CA. Pin it with DEVELOPMENT_EDGE_CA;
# never use --insecure. DEVELOPMENT_RESOLVE (host:port:address) is passed through
# to curl --resolve so private names work without editing /etc/hosts.
curl() {
    local args=()
    if [[ -n ${DEVELOPMENT_EDGE_CA:-} ]]; then
        args+=(--cacert "$DEVELOPMENT_EDGE_CA")
    fi
    if [[ -n ${DEVELOPMENT_RESOLVE:-} ]]; then
        args+=(--resolve "$DEVELOPMENT_RESOLVE")
    fi
    command curl "${args[@]}" "$@"
}

request() {
    local name=$1 method=$2 path=$3 body=${4-}
    local args=(--silent --show-error --output "$tmp_dir/$name.body" --dump-header "$tmp_dir/$name.headers" --write-out '%{http_code}' --request "$method")
    if [[ -n $body ]]; then
        args+=(--header 'Content-Type: application/json' --data-binary "$body")
    fi
    curl "${args[@]}" "$base_url$path"
}

expect_status() {
    local expected=$1 actual=$2 label=$3
    if [[ $actual != "$expected" ]]; then
        printf 'SHELL_EDGE_POLICY_REFUSED: %s returned %s, expected %s\n' "$label" "$actual" "$expected" >&2
        cat "$tmp_dir/$label.body" >&2
        exit 1
    fi
}

expect_problem_code() {
    local expected=$1 label=$2
    if ! grep -qi '^content-type: application/problem+json' "$tmp_dir/$label.headers"; then
        printf 'SHELL_EDGE_POLICY_REFUSED: %s is not the problem contract\n' "$label" >&2
        exit 1
    fi
    if ! grep -q "\"code\":\"$expected\"\|\"code\": \"$expected\"" "$tmp_dir/$label.body"; then
        printf 'SHELL_EDGE_POLICY_REFUSED: %s has no code %s\n' "$label" "$expected" >&2
        cat "$tmp_dir/$label.body" >&2
        exit 1
    fi
}

# Edge-owned 404 is not problem+json. A handler response is.
expect_reached_handler() {
    local label=$1
    if ! grep -qi '^content-type: application/problem+json' "$tmp_dir/$label.headers"; then
        printf 'SHELL_EDGE_POLICY_REFUSED: %s did not reach the shell handler\n' "$label" >&2
        cat "$tmp_dir/$label.body" >&2
        exit 1
    fi
}

expect_content_type() {
    local expected=$1 label=$2
    if ! grep -Fqi "content-type: $expected" "$tmp_dir/$label.headers"; then
        printf 'SHELL_EDGE_POLICY_REFUSED: %s expected content type %s\n' "$label" "$expected" >&2
        exit 1
    fi
}

expect_status 200 "$(request health GET /healthz)" health
expect_content_type application/json health
expect_status 200 "$(request readiness GET /readyz)" readiness
expect_content_type application/json readiness
for header in \
    'cache-control: no-store' \
    'referrer-policy: no-referrer' \
    'strict-transport-security: max-age=31536000' \
    'x-content-type-options: nosniff'; do
    if ! grep -Fqi "$header" "$tmp_dir/health.headers"; then
        printf 'SHELL_EDGE_POLICY_REFUSED: missing security header: %s\n' "$header" >&2
        exit 1
    fi
done
if grep -qi '^server:' "$tmp_dir/health.headers"; then
    printf 'SHELL_EDGE_POLICY_REFUSED: edge disclosed its server header\n' >&2
    exit 1
fi

expect_status 200 "$(request index GET /)" index
expect_content_type text/html index
expect_status 200 "$(request workbench GET /workbench)" workbench
expect_content_type text/html workbench
expect_status 200 "$(request llms GET /llms.txt)" llms
expect_content_type text/plain llms
expect_status 200 "$(request llms_full GET /llms-full.txt)" llms_full
expect_content_type text/plain llms_full
expect_status 200 "$(request javascript GET /static/runtime.js)" javascript
expect_content_type application/javascript javascript
expect_status 200 "$(request stylesheet GET /static/ratahq.css)" stylesheet
expect_content_type text/css stylesheet

# An empty object is not the declared submit shape: the shell refuses locally.
expect_status 400 "$(request demo_submit POST /demo/contribution/typed-claims '{}')" demo_submit
expect_problem_code malformed-request demo_submit
expect_status 400 "$(request demo_lifecycle POST /demo/contribution/lifecycle-events '{}')" demo_lifecycle
expect_problem_code malformed-request demo_lifecycle

# The new browser history and applicant-proof routes reach the typed BFF, while
# malformed bodies are refused locally and cannot become business mutations.
expect_status 400 "$(request consumer_history POST /consumer/history '{}')" consumer_history
expect_problem_code malformed-request consumer_history
expect_status 400 "$(request consumer_history_detail POST /consumer/history/detail '{}')" consumer_history_detail
expect_problem_code malformed-request consumer_history_detail
expect_status 400 "$(request status_challenge POST /join/status/challenge '{}')" status_challenge
expect_problem_code malformed-request status_challenge
expect_status 400 "$(request applicant_status POST /join/status '{}')" applicant_status
expect_problem_code malformed-request applicant_status
expect_status 404 "$(request history_wrong_method GET /consumer/history)" history_wrong_method
expect_status 404 "$(request status_wrong_method GET /join/status)" status_wrong_method

# Encoded claim ids must match the allowlist. A problem+json response proves the
# shell handler ran; an edge-owned 404 would not carry that content type.
encoded_claim='example:%2F%2Fmember%2Falex%2Fevent%2F3'
request demo_dispute GET "/demo/contribution/claims/${encoded_claim}/dispute-state" >/dev/null
expect_reached_handler demo_dispute

# Missing and invalid query bindings must be shell problems, not edge-owned 404s.
encoded_subject='example:%2F%2Fmember%2Falex'
expect_status 400 "$(request demo_passport GET "/demo/passport/subjects/${encoded_subject}/projection")" demo_passport
expect_problem_code malformed-request demo_passport
expect_status 400 "$(request demo_passport_query GET "/demo/passport/subjects/${encoded_subject}/projection?period_starts_at_unix_seconds=invalid")" demo_passport_query
expect_problem_code malformed-request demo_passport_query

# Retired demo trust routes and the operator surface stay edge-owned 404.
expect_status 404 "$(request retired_demo_submit POST /demo/trust/operations '{}')" retired_demo_submit
expect_status 404 "$(request retired_demo_read GET /demo/trust/operations/$(printf '0%.0s' {1..64}))" retired_demo_read
expect_status 404 "$(request operator GET /operator/status)" operator
expect_status 404 "$(request operator_history GET /operator/history)" operator_history
expect_status 404 "$(request operator_clients GET /operator/clients)" operator_clients
expect_status 404 "$(request metrics GET /metrics)" metrics
expect_status 404 "$(request api_token GET /api/v1/token)" api_token
expect_status 404 "$(request api_token_post POST /api/v1/token '{}')" api_token_post
expect_status 404 "$(request operator_root GET /operator)" operator_root
expect_status 404 "$(request retired_demo_root GET /demo/trust)" retired_demo_root
for page in retired_demo_submit retired_demo_read retired_demo_root operator operator_root operator_history operator_clients history_wrong_method status_wrong_method metrics api_token api_token_post; do
    if grep -qi '^content-type: application/problem+json' "$tmp_dir/$page.headers"; then
        printf 'SHELL_EDGE_POLICY_REFUSED: %s was forwarded instead of denied at the edge\n' "$page" >&2
        exit 1
    fi
done

# GET-only browser routes reject preflight at the edge, without CORS headers.
expect_status 404 "$(request cors OPTIONS /)" cors
if grep -qi '^access-control-allow-origin:' "$tmp_dir/cors.headers"; then
    printf 'SHELL_EDGE_POLICY_REFUSED: browser CORS was enabled\n' >&2
    exit 1
fi
for headers in "$tmp_dir"/*.headers; do
    page=${headers##*/}
    if grep -qi '^access-control-allow-origin:' "$headers"; then
        printf 'SHELL_EDGE_POLICY_REFUSED: browser CORS was enabled on %s\n' "$page" >&2
        exit 1
    fi
done

printf 'SHELL_EDGE_POLICY_OK\n'
