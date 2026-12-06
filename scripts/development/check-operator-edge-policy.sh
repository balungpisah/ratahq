#!/usr/bin/env bash
# Live probe against one HTTPS operator origin: document routes, the session
# gate, SSO entry points in the expected mode, and edge-owned denials.
set -Eeuo pipefail

base_url=${1:-}
base_url=${base_url%/}
if [[ ! $base_url =~ ^https://[^/]+$ ]]; then
    printf 'OPERATOR_EDGE_POLICY_REFUSED: expected one HTTPS origin argument\n' >&2
    exit 2
fi
if [[ ${DEVELOPMENT_OIDC_EXPECTED:-} != enabled && ${DEVELOPMENT_OIDC_EXPECTED:-} != disabled ]]; then
    printf 'OPERATOR_EDGE_POLICY_REFUSED: set DEVELOPMENT_OIDC_EXPECTED to enabled or disabled\n' >&2
    exit 2
fi

tmp_dir=$(mktemp -d)
trap 'rm -rf -- "$tmp_dir"' EXIT

# The operator edge is signed by Caddy's local CA. Pin it with DEVELOPMENT_EDGE_CA;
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
    command curl ${args[@]+"${args[@]}"} "$@"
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
        printf 'OPERATOR_EDGE_POLICY_REFUSED: %s returned %s, expected %s\n' "$label" "$actual" "$expected" >&2
        cat "$tmp_dir/$label.body" >&2
        exit 1
    fi
}

expect_problem_code() {
    local expected=$1 label=$2
    if ! grep -qi '^content-type: application/problem+json' "$tmp_dir/$label.headers"; then
        printf 'OPERATOR_EDGE_POLICY_REFUSED: %s is not the problem contract\n' "$label" >&2
        exit 1
    fi
    if ! grep -q "\"code\":\"$expected\"\|\"code\": \"$expected\"" "$tmp_dir/$label.body"; then
        printf 'OPERATOR_EDGE_POLICY_REFUSED: %s has no code %s\n' "$label" "$expected" >&2
        cat "$tmp_dir/$label.body" >&2
        exit 1
    fi
}

expect_content_type() {
    local expected=$1 label=$2
    if ! grep -Fqi "content-type: $expected" "$tmp_dir/$label.headers"; then
        printf 'OPERATOR_EDGE_POLICY_REFUSED: %s expected content type %s\n' "$label" "$expected" >&2
        exit 1
    fi
}

expect_header_contains() {
    local header=$1 needle=$2 label=$3
    if ! grep -Fi "$header" "$tmp_dir/$label.headers" | grep -Fq "$needle"; then
        printf 'OPERATOR_EDGE_POLICY_REFUSED: %s header %s lacks %s\n' "$label" "$header" "$needle" >&2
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
        printf 'OPERATOR_EDGE_POLICY_REFUSED: missing security header: %s\n' "$header" >&2
        exit 1
    fi
done
if grep -qi '^server:' "$tmp_dir/health.headers"; then
    printf 'OPERATOR_EDGE_POLICY_REFUSED: edge disclosed its server header\n' >&2
    exit 1
fi

expect_status 200 "$(request console GET /operator)" console
expect_content_type text/html console
expect_status 200 "$(request stylesheet GET /static/ratahq.css)" stylesheet
expect_content_type text/css stylesheet
expect_status 200 "$(request runtime GET /static/runtime.js)" runtime
expect_content_type application/javascript runtime
expect_status 200 "$(request signing GET /static/signing.js)" signing
expect_content_type application/javascript signing
expect_status 200 "$(request javascript GET /static/operator.js)" javascript
expect_content_type application/javascript javascript

# Naked session read is the gate's 401 and carries the SSO availability flag.
expect_status 401 "$(request session GET /operator/session)" session
expect_problem_code invalid-token session
if ! grep -q '"sso_available":' "$tmp_dir/session.body"; then
    printf 'OPERATOR_EDGE_POLICY_REFUSED: session 401 lacks sso_available\n' >&2
    exit 1
fi

# Trust advisor endpoints require operator authentication.
expect_status 401 "$(request advisor_sim POST /operator/trust-advisor/simulate '{}')" advisor_sim
expect_problem_code invalid-token advisor_sim

# An empty object is not the declared login shape: the shell refuses locally.
expect_status 400 "$(request login POST /operator/session '{}')" login
expect_problem_code malformed-request login

if [[ $DEVELOPMENT_OIDC_EXPECTED == enabled ]]; then
    # Login start redirects out to the provider with PKCE wired; the target is
    # external (never back at this origin) and carries the challenge.
    expect_status 302 "$(request oidc_login GET /operator/oidc/login)" oidc_login
    location=$(grep -Fi 'location:' "$tmp_dir/oidc_login.headers" | tr -d '\r' | head -n 1)
    if [[ $location != location:\ https://* ]]; then
        printf 'OPERATOR_EDGE_POLICY_REFUSED: SSO start did not redirect to https: %s\n' "$location" >&2
        exit 1
    fi
    if [[ $location == location:\ $base_url* ]]; then
        printf 'OPERATOR_EDGE_POLICY_REFUSED: SSO start redirected back at the edge: %s\n' "$location" >&2
        exit 1
    fi
    for needle in 'code_challenge=' 'code_challenge_method=S256' 'response_type=code' 'state=' 'nonce='; do
        if [[ $location != *"$needle"* ]]; then
            printf 'OPERATOR_EDGE_POLICY_REFUSED: SSO start lacks %s: %s\n' "$needle" "$location" >&2
            exit 1
        fi
    done
    # Callback failures render the login error page, never a bare status.
    expect_status 400 "$(request oidc_callback_empty GET /operator/oidc/callback)" oidc_callback_empty
    expect_content_type text/html oidc_callback_empty
    expect_status 400 "$(request oidc_callback_refused GET '/operator/oidc/callback?error=access_denied')" oidc_callback_refused
    if ! grep -q 'access_denied' "$tmp_dir/oidc_callback_refused.body"; then
        printf 'OPERATOR_EDGE_POLICY_REFUSED: provider refusal not rendered\n' >&2
        exit 1
    fi
else
    # SSO disabled: the shell answers its own 404 (or the edge does on an
    # older Caddyfile); either way there is no redirect and no session.
    expect_status 404 "$(request oidc_login GET /operator/oidc/login)" oidc_login
    if grep -qi '^set-cookie:' "$tmp_dir/oidc_login.headers"; then
        printf 'OPERATOR_EDGE_POLICY_REFUSED: disabled SSO set a cookie\n' >&2
        exit 1
    fi
    expect_status 404 "$(request oidc_callback GET '/operator/oidc/callback?code=x&state=y')" oidc_callback
fi

# Wrong methods on SSO routes stay edge-owned 404 (no handler content type).
expect_status 404 "$(request oidc_login_post POST /operator/oidc/login '{}')" oidc_login_post
expect_status 404 "$(request oidc_callback_delete DELETE /operator/oidc/callback)" oidc_callback_delete
for page in oidc_login_post oidc_callback_delete; do
    if grep -qi '^content-type: application/problem+json' "$tmp_dir/$page.headers"; then
        printf 'OPERATOR_EDGE_POLICY_REFUSED: %s was forwarded instead of denied at the edge\n' "$page" >&2
        exit 1
    fi
done

# Demo, API, and unknown routes stay edge-owned 404 on the operator site.
expect_status 404 "$(request root GET /)" root
expect_status 404 "$(request demo POST /demo/contribution/typed-claims '{}')" demo
expect_status 404 "$(request api_token GET /api/v1/token)" api_token
expect_status 404 "$(request metrics GET /metrics)" metrics
expect_status 404 "$(request session_put PUT /operator/session '{}')" session_put
expect_status 404 "$(request trailing GET /operator/)" trailing
for page in root demo api_token metrics session_put trailing; do
    if grep -qi '^content-type: application/problem+json' "$tmp_dir/$page.headers"; then
        printf 'OPERATOR_EDGE_POLICY_REFUSED: %s was forwarded instead of denied at the edge\n' "$page" >&2
        exit 1
    fi
done

# No CORS anywhere on the operator surface.
for headers in "$tmp_dir"/*.headers; do
    page=${headers##*/}
    if grep -qi '^access-control-allow-origin:' "$headers"; then
        printf 'OPERATOR_EDGE_POLICY_REFUSED: browser CORS was enabled on %s\n' "$page" >&2
        exit 1
    fi
done

printf 'OPERATOR_EDGE_POLICY_OK\n'
