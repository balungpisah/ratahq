#!/usr/bin/env bash
set -Eeuo pipefail

REPO_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
EXAMPLE="$REPO_ROOT/deploy/config/production-consumer-v1.json.example"
API_SRC="$REPO_ROOT/engine/ratahq-api/src"
SERVICE_AUTH="$REPO_ROOT/engine/ratahq-service/src/client_auth.rs"

fail() {
    printf 'PRODUCTION_CONSUMER_CONFIG_REFUSED: %s\n' "$*" >&2
    exit 1
}

command -v jq >/dev/null 2>&1 || fail 'jq is required'

validate_config() {
    local file=$1
    [ -f "$file" ] || return 1
    [ "$(wc -c <"$file" | tr -d ' ')" -le 32768 ] || return 1
    [ -z "$(jq --stream -r 'select(length == 2) | .[0] | @json' "$file" 2>/dev/null | sort | uniq -d)" ] || return 1
    jq -e '
      type == "object" and
      (keys | sort) == ([
        "assurance_catalog", "config_version", "custody_bundle", "genesis_plan", "instance_id",
        "listen_address", "management_bootstrap", "max_authentication_fact_age_seconds",
        "max_request_bytes", "operator_id", "provider_routes", "public_audience",
        "public_issuer", "shutdown_grace_seconds"
      ] | sort) and
      .config_version == 1 and
      (.listen_address | type == "string" and test("^[^[:space:]]+:[0-9]{1,5}$") and
        (split(":")[-1] | tonumber | . >= 1 and . <= 65535)) and
      (.public_issuer | type == "string" and length <= 255 and
        test("^https://[^/?#@[:space:]]+/?$")) and
      (.public_audience | type == "string" and length >= 1 and length <= 256) and
      (.operator_id | type == "string" and length >= 1 and length <= 256) and
      (.instance_id | type == "string" and length >= 1 and length <= 256) and
      (.max_request_bytes | type == "number" and floor == . and . >= 1 and . <= 1048576) and
      (.shutdown_grace_seconds | type == "number" and floor == . and . >= 1 and . <= 120) and
      (.max_authentication_fact_age_seconds | type == "number" and floor == . and . >= 1) and
      (.provider_routes | type == "array" and length <= 128) and
      (.assurance_catalog | type == "object" and
        (.profiles | type == "object" and length >= 1) and
        (.recovery_assurance_ceiling | type == "string" and length >= 1)) and
      (.custody_bundle | type == "object" and keys == ["path", "sha256"] and
        (.path | type == "string" and startswith("/")) and
        (.sha256 | type == "string" and test("^[0-9a-f]{64}$"))) and
      (.genesis_plan | type == "object" and keys == ["attempt", "path", "sha256"] and
        (.path | type == "string" and startswith("/")) and
        (.sha256 | type == "string" and test("^[0-9a-f]{64}$")) and
        (.attempt | type == "string" and test("^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$"))) and
      (.management_bootstrap | type == "object" and keys == ["path", "sha256"] and
        (.path | type == "string" and startswith("/")) and
        (.sha256 | type == "string" and test("^[0-9a-f]{64}$"))) and
      ([paths(scalars) as $p | ($p | map(tostring) | join(".") | ascii_downcase)] |
        all(test("password|private_key|database_url|secret_value|bearer_token") | not))
    ' "$file" >/dev/null 2>&1
}

validate_config "$EXAMPLE" || fail 'version 1 example is invalid'

tmp_dir=$(mktemp -d)
trap 'rm -rf -- "$tmp_dir"' EXIT

jq '.config_version = 2' "$EXAMPLE" >"$tmp_dir/bad-version.json"
! validate_config "$tmp_dir/bad-version.json" || fail 'unsupported version mutation was accepted'
jq 'del(.custody_bundle.sha256)' "$EXAMPLE" >"$tmp_dir/missing-digest.json"
! validate_config "$tmp_dir/missing-digest.json" || fail 'missing digest mutation was accepted'
jq '.max_request_bytes = 1048577' "$EXAMPLE" >"$tmp_dir/unbounded.json"
! validate_config "$tmp_dir/unbounded.json" || fail 'oversized request limit mutation was accepted'
for issuer_suffix in '/path' '?query=1' '#fragment'; do
    jq --arg suffix "$issuer_suffix" '.public_issuer = (.public_issuer + $suffix)' \
        "$EXAMPLE" >"$tmp_dir/bad-issuer.json"
    ! validate_config "$tmp_dir/bad-issuer.json" || \
        fail "public issuer mutation was accepted: $issuer_suffix"
done
jq '.assurance_catalog.profiles = {}' "$EXAMPLE" >"$tmp_dir/empty-assurance.json"
! validate_config "$tmp_dir/empty-assurance.json" || fail 'empty assurance catalog mutation was accepted'
jq '.database_url = "postgres://must-not-be-here"' "$EXAMPLE" >"$tmp_dir/embedded-secret.json"
! validate_config "$tmp_dir/embedded-secret.json" || fail 'unknown secret-bearing field was accepted'
{
    head -n 1 "$EXAMPLE"
    printf '  "config_version": 1,\n'
    tail -n +2 "$EXAMPLE"
} >"$tmp_dir/duplicate.json"
! validate_config "$tmp_dir/duplicate.json" || fail 'duplicate JSON member mutation was accepted'

rg -q 'RATAHQ_CONFIG_PATH' "$API_SRC" || fail 'binary does not consume RATAHQ_CONFIG_PATH'
rg -q 'RATAHQ_DATABASE_URL' "$API_SRC" || fail 'binary does not consume RATAHQ_DATABASE_URL'
rg -q 'config_version' "$API_SRC" || fail 'binary does not validate config_version'
rg -q 'ProblemTypeBase::from_public_issuer' "$API_SRC/runtime_config.rs" || \
    fail 'runtime config does not use the governed strict issuer validator'
for invalid_component in '/path' '?query=1' '#fragment'; do
    rg -Fq -- "https://api.ratahq.test${invalid_component}" \
        "$REPO_ROOT/engine/ratahq-api/tests/production_consumer_process.rs" || \
        fail "process issuer refusal is missing: $invalid_component"
done
rg -q 'max_request_bytes' "$API_SRC" || fail 'binary does not wire request bound'
rg -q 'shutdown_grace_seconds' "$API_SRC" || fail 'binary does not wire shutdown bound'
for retention_field in idempotency_max_age_seconds idempotency_max_future_skew_seconds \
    replay_horizon_seconds max_operations max_assertion_replays max_tokens; do
    rg -q "$retention_field" "$SERVICE_AUTH" || \
        fail "typed retention policy omits $retention_field"
done
rg -q 'retention_policy: RetentionPolicy' "$API_SRC/runtime_config.rs" || \
    fail 'management bootstrap does not decode the typed retention policy'
rg -q 'approved_packages: Vec<ApprovedConsumerPackageWire>' "$API_SRC/runtime_config.rs" || \
    fail 'management bootstrap does not decode bounded exact onboarding packages'
if rg -q 'RATAHQ_OPERATOR_TOKEN|InMemoryStore::new' "$API_SRC/main.rs"; then
    fail 'production binary still contains operator-token or in-memory fallback'
fi
if rg -n 'RATAHQ_DATABASE_URL.{0,80}(unwrap_or|localhost|127\.0\.0\.1)' "$API_SRC" || \
    rg -n '(println|eprintln|tracing::(info|debug|warn|error)).{0,120}RATAHQ_DATABASE_URL' \
        "$API_SRC"; then
    fail 'database URL is defaulted or sent to a logging call'
fi

printf 'PRODUCTION_CONSUMER_CONFIG_OK\n'
