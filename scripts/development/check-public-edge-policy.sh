#!/usr/bin/env bash
# Live probe against the public tenant origin (landing, join, console). The
# certificate is public ACME, so plain curl verification applies: no --cacert,
# no --resolve, never --insecure.
set -Eeuo pipefail

base_url=${1:-}
base_url=${base_url%/}
if [[ ! $base_url =~ ^https://[^/]+$ ]]; then
    printf 'PUBLIC_EDGE_POLICY_REFUSED: expected one HTTPS origin argument\n' >&2
    exit 2
fi
host=${base_url#https://}
if [[ $host == www.* ]]; then
    printf 'PUBLIC_EDGE_POLICY_REFUSED: probe the apex origin, not www\n' >&2
    exit 2
fi

tmp_dir=$(mktemp -d)
trap 'rm -rf -- "$tmp_dir"' EXIT

request() {
    local name=$1 method=$2 path=$3 body=${4-}
    local args=(--silent --show-error --output "$tmp_dir/$name.body" --dump-header "$tmp_dir/$name.headers" --write-out '%{http_code}' --request "$method" --max-time 25)
    if [[ -n $body ]]; then
        args+=(--header 'Content-Type: application/json' --data-binary "$body")
    fi
    curl "${args[@]}" "$base_url$path"
}

expect_status() {
    local expected=$1 actual=$2 label=$3
    if [[ $actual != "$expected" ]]; then
        printf 'PUBLIC_EDGE_POLICY_REFUSED: %s returned %s, expected %s\n' "$label" "$actual" "$expected" >&2
        cat "$tmp_dir/$label.body" >&2
        exit 1
    fi
}

expect_content_type() {
    local expected=$1 label=$2
    if ! grep -Fqi "content-type: $expected" "$tmp_dir/$label.headers"; then
        printf 'PUBLIC_EDGE_POLICY_REFUSED: %s expected content type %s\n' "$label" "$expected" >&2
        exit 1
    fi
}

# Friendly edge-owned denial: HTML message, never the shell, never a bare status.
expect_friendly_deny() {
    local label=$1
    expect_content_type 'text/html' "$label"
    if ! grep -q 'Not available here\.' "$tmp_dir/$label.body"; then
        printf 'PUBLIC_EDGE_POLICY_REFUSED: %s lacks the friendly denial page\n' "$label" >&2
        cat "$tmp_dir/$label.body" >&2
        exit 1
    fi
    if grep -qi '^x-request-id:' "$tmp_dir/$label.headers"; then
        printf 'PUBLIC_EDGE_POLICY_REFUSED: %s reached the shell, expected an edge denial\n' "$label" >&2
        exit 1
    fi
}

expect_status 200 "$(request landing GET /)" landing
expect_content_type text/html landing
expect_status 200 "$(request join GET /join)" join
expect_status 200 "$(request console GET /consumer)" console
expect_status 200 "$(request consumer_config GET /consumer/config)" consumer_config
expect_status 200 "$(request llms GET /llms.txt)" llms
expect_content_type text/plain llms
expect_status 200 "$(request llms_full GET /llms-full.txt)" llms_full
expect_content_type text/plain llms_full
expect_status 200 "$(request stylesheet GET /static/ratahq.css)" stylesheet
expect_status 200 "$(request consumer_js GET /static/consumer.js)" consumer_js

# A malformed filing proves POST wiring without writing a ledger row: the
# shell answers 400 malformed-request in the problem contract.
expect_status 400 "$(request filing_shape POST /join/requests '{"application_id": 1}')" filing_shape
if ! grep -qi '^content-type: application/problem+json' "$tmp_dir/filing_shape.headers"; then
    printf 'PUBLIC_EDGE_POLICY_REFUSED: filing_shape is not the problem contract\n' >&2
    exit 1
fi

# Private surfaces and unknown paths share one friendly denial.
expect_status 404 "$(request workbench GET /workbench)" workbench
expect_friendly_deny workbench
expect_status 404 "$(request demo_submit POST /demo/contribution/typed-claims '{}')" demo_submit
expect_friendly_deny demo_submit
expect_status 404 "$(request operator GET /operator)" operator
expect_friendly_deny operator
expect_status 404 "$(request api_token POST /api/v1/token '{}')" api_token
expect_friendly_deny api_token
expect_status 404 "$(request healthz GET /healthz)" healthz
expect_friendly_deny healthz
expect_status 404 "$(request unknown GET /not-a-route)" unknown
expect_friendly_deny unknown

# www exists only to redirect to the apex.
www_code=$(curl --silent --show-error --output /dev/null --write-out '%{http_code}:%{redirect_url}' --max-time 25 "https://www.$host/")
if [[ $www_code != "301:https://$host/" ]]; then
    printf 'PUBLIC_EDGE_POLICY_REFUSED: www redirect returned %s\n' "$www_code" >&2
    exit 1
fi

printf 'PUBLIC_EDGE_POLICY_OK\n'
