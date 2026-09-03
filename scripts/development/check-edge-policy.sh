#!/usr/bin/env bash
set -Eeuo pipefail

base_url=${1%/}
if [[ ! $base_url =~ ^https://[^/]+$ ]]; then
    printf 'DEVELOPMENT_EDGE_POLICY_REFUSED: expected one HTTPS origin argument\n' >&2
    exit 2
fi

tmp_dir=$(mktemp -d)
trap 'rm -rf -- "$tmp_dir"' EXIT

# The private edge is signed by Caddy's local CA. Pin it with DEVELOPMENT_EDGE_CA; never use
# --insecure. Without the variable curl validates against the system trust store as before.
curl() {
    if [[ -n ${DEVELOPMENT_EDGE_CA:-} ]]; then
        command curl --cacert "$DEVELOPMENT_EDGE_CA" "$@"
    else
        command curl "$@"
    fi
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
if ! grep -qi '^content-type: application/problem+json' "$tmp_dir/token.headers"; then
    printf 'DEVELOPMENT_EDGE_POLICY_REFUSED: token refusal is not the RataHQ problem contract\n' >&2
    exit 1
fi

# Only the exact workload surface and methods are public. Management is operator-tunnel only.
expect_status 404 "$(request token_method GET /api/v1/token)" token_method
expect_status 404 "$(request management POST /api/v1/management/applications '{}')" management
expect_status 404 "$(request unknown GET /api/v1/not-a-route)" unknown
expect_status 404 "$(request malformed_trust GET /api/v1/trust/operations/not-an-operation)" malformed_trust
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

# Trust submit and read both reach application authentication; no credential is disclosed here.
expect_status 401 "$(request trust_submit POST /api/v1/trust/operations '{}')" trust_submit
if ! grep -qi '^content-type: application/problem+json' "$tmp_dir/trust_submit.headers"; then
    printf 'DEVELOPMENT_EDGE_POLICY_REFUSED: trust submit refusal is not the RataHQ problem contract\n' >&2
    exit 1
fi
operation_id=$(printf '0%.0s' {1..64})
expect_status 401 "$(request trust_read GET "/api/v1/trust/operations/$operation_id")" trust_read
if ! grep -qi '^content-type: application/problem+json' "$tmp_dir/trust_read.headers"; then
    printf 'DEVELOPMENT_EDGE_POLICY_REFUSED: trust read refusal is not the RataHQ problem contract\n' >&2
    exit 1
fi

printf 'DEVELOPMENT_EDGE_POLICY_OK\n'
