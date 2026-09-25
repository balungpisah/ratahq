#!/usr/bin/env bash
# Live denial and typed-refusal probe against one HTTPS API origin. The disposable
# real Caddy→API→shell journey that closes T02 is check-real-edge-journey.sh.
set -Eeuo pipefail

base_url=${1%/}
if [[ ! $base_url =~ ^https://[^/]+$ ]]; then
    printf 'DEVELOPMENT_EDGE_POLICY_REFUSED: expected one HTTPS origin argument\n' >&2
    exit 2
fi

tmp_dir=$(mktemp -d)
trap 'rm -rf -- "$tmp_dir"' EXIT

# The private edge is signed by Caddy's local CA. Pin it with DEVELOPMENT_EDGE_CA; never use
# --insecure. DEVELOPMENT_RESOLVE (host:port:address) is passed through to curl --resolve so
# private names work without editing /etc/hosts.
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
        printf 'DEVELOPMENT_EDGE_POLICY_REFUSED: %s returned %s, expected %s\n' "$label" "$actual" "$expected" >&2
        cat "$tmp_dir/$label.body" >&2
        exit 1
    fi
}

expect_problem_code() {
    local expected=$1 label=$2
    if ! grep -qi '^content-type: application/problem+json' "$tmp_dir/$label.headers"; then
        printf 'DEVELOPMENT_EDGE_POLICY_REFUSED: %s is not the RataHQ problem contract\n' "$label" >&2
        cat "$tmp_dir/$label.body" >&2
        exit 1
    fi
    if ! grep -q "\"code\":\"$expected\"\|\"code\": \"$expected\"" "$tmp_dir/$label.body"; then
        printf 'DEVELOPMENT_EDGE_POLICY_REFUSED: %s has no code %s\n' "$label" "$expected" >&2
        cat "$tmp_dir/$label.body" >&2
        exit 1
    fi
}

expect_status 200 "$(request health GET /healthz)" health
expect_status 200 "$(request readiness GET /readyz)" readiness
for header in \
    'cache-control: no-store' \
    'referrer-policy: no-referrer' \
    'strict-transport-security: max-age=31536000' \
    'x-content-type-options: nosniff'; do
    if ! grep -Fqi "$header" "$tmp_dir/health.headers"; then
        printf 'DEVELOPMENT_EDGE_POLICY_REFUSED: missing security header: %s\n' "$header" >&2
        exit 1
    fi
done
if grep -qi '^server:' "$tmp_dir/health.headers"; then
    printf 'DEVELOPMENT_EDGE_POLICY_REFUSED: edge disclosed its server header\n' >&2
    exit 1
fi

# A strict JSON refusal proves the token endpoint reached RataHQ rather than an edge placeholder.
expect_status 400 "$(request token POST /api/v1/token '{}')" token
expect_problem_code malformed-request token

# Contribution and passport commands reach application authentication; no credential is disclosed.
expect_status 401 "$(request typed_claim POST /api/v1/contribution/typed-claims '{}')" typed_claim
expect_problem_code invalid-token typed_claim
expect_status 401 "$(request registration_filing POST /api/v1/registration-requests '{}')" registration_filing
expect_problem_code invalid-token registration_filing
expect_status 401 "$(request lifecycle POST /api/v1/contribution/lifecycle-events '{}')" lifecycle
expect_problem_code invalid-token lifecycle

# Encoded subject/claim identifiers must match the allowlist, not the catch-all 404.
# Wire form matches ratahq-consumer-client: colon kept, slashes as %2F.
encoded_subject='example:%2F%2Fmember%2Falex'
encoded_claim='example:%2F%2Fmember%2Falex%2Fevent%2F3'
projection_qs='owner_presentation_grant_id=owner-grant-edge-00001&purpose=living_record&recipient=kegiatan-one&period_starts_at_unix_seconds=1&period_ends_at_unix_seconds=2'
expect_status 401 "$(request projection GET "/api/v1/passport/subjects/${encoded_subject}/projection?${projection_qs}")" projection
expect_problem_code invalid-token projection
expect_status 401 "$(request dispute GET "/api/v1/contribution/claims/${encoded_claim}/dispute-state")" dispute
expect_problem_code invalid-token dispute

# Only the exact workload surface and methods are public. Management is operator-tunnel only.
# Retired trust routes stay denied at the edge (not forwarded to an application 404).
expect_status 404 "$(request token_method GET /api/v1/token)" token_method
expect_status 404 "$(request typed_claim_method GET /api/v1/contribution/typed-claims)" typed_claim_method
expect_status 404 "$(request registration_filing_method GET /api/v1/registration-requests)" registration_filing_method
expect_status 404 "$(request registration_queue POST /api/v1/management/registration-requests '{}')" registration_queue
expect_status 404 "$(request management POST /api/v1/management/applications '{}')" management
expect_status 404 "$(request management_get GET /api/v1/management/operations/$(printf '0%.0s' {1..64}))" management_get
expect_status 404 "$(request metrics GET /metrics)" metrics
expect_status 404 "$(request unknown GET /api/v1/not-a-route)" unknown
expect_status 404 "$(request retired_trust_submit POST /api/v1/trust/operations '{}')" retired_trust_submit
expect_status 404 "$(request retired_trust_read GET /api/v1/trust/operations/$(printf '0%.0s' {1..64}))" retired_trust_read
expect_status 404 "$(request cors OPTIONS /api/v1/token)" cors
if grep -qi '^access-control-allow-origin:' "$tmp_dir/cors.headers"; then
    printf 'DEVELOPMENT_EDGE_POLICY_REFUSED: browser CORS was enabled\n' >&2
    exit 1
fi

# The edge rejects oversized input before the application parser receives it.
head -c 1048577 /dev/zero | tr '\0' a >"$tmp_dir/oversized.input"
oversized_status=$(curl --silent --show-error --output "$tmp_dir/oversized.body" \
    --dump-header "$tmp_dir/oversized.headers" --write-out '%{http_code}' \
    --header 'Content-Type: application/json' --data-binary "@$tmp_dir/oversized.input" \
    "$base_url/api/v1/token")
expect_status 413 "$oversized_status" oversized

printf 'DEVELOPMENT_EDGE_POLICY_OK\n'
